//! NeoWidget (Rust): лёгкие виджеты для рабочего стола.
//! Один поток, один таймер на 1 секунду, перерисовка только при изменении данных.
#![windows_subsystem = "windows"]
#![allow(dangerous_implicit_autorefs)]
mod config;
mod gdi;
mod sysinfo;
mod weather;
mod widget;
mod win;

use crate::config::WidgetConfig;
use crate::gdi::Painter;
use crate::weather::{FetchResult, SunFetchResult};
use crate::widget::{State, Widget};
use crate::win::*;
use std::os::raw::c_void;
use std::ptr;
use std::sync::atomic::{AtomicIsize, Ordering};

const CLASS_MAIN: &str = "NeoWidgetMainWnd";
const CLASS_WIDGET: &str = "NeoWidgetWidgetWnd";
const CLASS_CITY_DIALOG: &str = "NeoWidgetCityDialogWnd";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "NeoWidget";
const WM_NULL: UINT = 0x0000;
const WM_LBUTTONDBLCLK: UINT = 0x0203;
const SW_SHOWNORMAL: i32 = 1;

const TYPES: [(&str, &str); 11] = [
    ("clock", "Часы"),
    ("date", "Дата"),
    ("calendar", "Календарь"),
    ("system", "Процессор и память"),
    ("gpu", "GPU и видеопамять"),
    ("disks", "Диски"),
    ("notes", "Заметки"),
    ("weather", "Погода"),
    ("moon", "Фазы Луны"),
    ("sun", "Восход и закат"),
    ("radio", "Онлайн радио"),
];

struct App {
    cfg: config::RootConfig,
    hinstance: HINSTANCE,
    main: HWND,
    widgets: Vec<Widget>,
    icon: HICON,
    /// идём по конфигу только когда все окна созданы (нет транзиентных Resize)
    created: bool,
}

struct TextPromptState {
    done: bool,
    value: Option<String>,
}

static mut APP: *mut App = std::ptr::null_mut();
static EDIT_FONT: AtomicIsize = AtomicIsize::new(0);

#[inline]
unsafe fn app() -> *mut App {
    APP
}

/// Текущий шрифт поля заметок.
pub fn edit_font() -> HFONT {
    EDIT_FONT.load(Ordering::Relaxed) as HFONT
}

fn create_edit_font(scale: f32) -> HFONT {
    unsafe {
        CreateFontW(
            -((15.0 * scale).round() as i32),
            0,
            0,
            0,
            FW_NORMAL,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            DEFAULT_PITCH | FF_DONTCARE,
            w("Segoe UI").as_ptr(),
        )
    }
}

fn main() {
    unsafe {
        SetProcessDPIAware();

        let mutex = CreateMutexW(ptr::null_mut(), 1, w("NeoWidget.Rust.Single").as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            MessageBoxW(
                0,
                w("NeoWidget уже запущен — иконка в трее.").as_ptr(),
                w("NeoWidget").as_ptr(),
                MB_OK | MB_ICONINFORMATION,
            );
            return;
        }
        let _ = mutex;

        gdi::startup();
        config::ensure_dirs();
        let cfg = config::load();
        let hinstance = GetModuleHandleW(ptr::null());

        let app = Box::into_raw(Box::new(App {
            cfg,
            hinstance,
            main: 0,
            widgets: Vec::new(),
            icon: 0,
            created: false,
        }));
        APP = app;

        EDIT_FONT.store(
            create_edit_font(1.0) as isize,
            Ordering::Relaxed,
        );

        register_classes(hinstance);

        (*app).main = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w(CLASS_MAIN).as_ptr(),
            w("NeoWidget").as_ptr(),
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            hinstance,
            ptr::null_mut(),
        );
        (*app).icon = make_icon(hinstance);
        tray_icon(app, true);

        let list = (*app).cfg.widgets.clone();
        for c in list {
            create_widget(app, c);
        }
        (*app).created = true;

        SetTimer((*app).main, TIMER_TICK, 1000, ptr::null_mut());

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        // завершение
        save_app_config();
        tray_icon(app, false);
        let widgets = std::mem::take(&mut (*app).widgets);
        for wd in widgets {
            destroy_widget(wd);
        }
        let font = EDIT_FONT.load(Ordering::Relaxed) as HFONT;
        if font != 0 {
            DeleteObject(font);
        }
        let _ = Box::from_raw(app);
        gdi::shutdown();
        let _ = mutex;
    }
}

// ---------- оконные классы ----------
unsafe fn register_classes(hinstance: HINSTANCE) {
    let class_main = w(CLASS_MAIN);
    let class_widget = w(CLASS_WIDGET);
    let main_wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(main_wndproc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: make_icon(hinstance),
        hCursor: LoadCursorW(0, IDC_ARROW as *const u16),
        hbrBackground: 0,
        lpszMenuName: ptr::null(),
        lpszClassName: class_main.as_ptr(),
        hIconSm: make_icon(hinstance),
    };
    RegisterClassExW(&main_wc);

    let widget_wc = WNDCLASSEXW {
        lpfnWndProc: Some(widget_wndproc),
        lpszClassName: class_widget.as_ptr(),
        ..main_wc
    };
    RegisterClassExW(&widget_wc);

    let city_class = w(CLASS_CITY_DIALOG);
    let city_wc = WNDCLASSEXW {
        lpfnWndProc: Some(city_dialog_wndproc),
        hbrBackground: (COLOR_BTNFACE + 1) as HBRUSH,
        lpszClassName: city_class.as_ptr(),
        ..main_wc
    };
    RegisterClassExW(&city_wc);
}

unsafe extern "system" fn city_dialog_wndproc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let command = wparam & 0xFFFF;
            if command == 1 || command == 2 {
                let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TextPromptState;
                if !state.is_null() {
                    if command == 1 {
                        let edit = GetDlgItem(hwnd, 300);
                        let length = GetWindowTextLengthW(edit).max(0) as usize;
                        let mut text = vec![0u16; length + 1];
                        GetWindowTextW(edit, text.as_mut_ptr(), text.len() as i32);
                        (*state).value = Some(wide_to_string(text.as_ptr()));
                    }
                    (*state).done = true;
                }
                DestroyWindow(hwnd);
                return 0;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_CLOSE => {
            let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TextPromptState;
            if !state.is_null() {
                (*state).done = true;
            }
            DestroyWindow(hwnd);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn prompt_text(owner: HWND, title: &str, label_text: &str, current: &str) -> Option<String> {
    let mut state = TextPromptState {
        done: false,
        value: None,
    };
    EnableWindow(owner, 0);

    let dialog = CreateWindowExW(
        WS_EX_DLGMODALFRAME,
        w(CLASS_CITY_DIALOG).as_ptr(),
        w(title).as_ptr(),
        WS_POPUP | WS_CAPTION | WS_SYSMENU,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        370,
        155,
        owner,
        0,
        GetModuleHandleW(ptr::null()),
        ptr::null_mut(),
    );
    if dialog == 0 {
        EnableWindow(owner, 1);
        MessageBoxW(
            owner,
            w("Не удалось открыть окно настроек.").as_ptr(),
            w("NeoWidget").as_ptr(),
            MB_OK | MB_ICONERROR,
        );
        return None;
    }
    SetWindowLongPtrW(
        dialog,
        GWLP_USERDATA,
        (&mut state as *mut TextPromptState) as LPARAM,
    );

    let label = CreateWindowExW(
        0,
        w("STATIC").as_ptr(),
        w(label_text).as_ptr(),
        WS_CHILD | WS_VISIBLE,
        14,
        14,
        330,
        20,
        dialog,
        0,
        GetModuleHandleW(ptr::null()),
        ptr::null_mut(),
    );
    let edit = CreateWindowExW(
        0,
        w("EDIT").as_ptr(),
        ptr::null(),
        WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL,
        14,
        40,
        328,
        25,
        dialog,
        300,
        GetModuleHandleW(ptr::null()),
        ptr::null_mut(),
    );
    let ok = CreateWindowExW(
        0,
        w("BUTTON").as_ptr(),
        w("ОК").as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_DEFPUSHBUTTON,
        184,
        80,
        75,
        27,
        dialog,
        1,
        GetModuleHandleW(ptr::null()),
        ptr::null_mut(),
    );
    let cancel = CreateWindowExW(
        0,
        w("BUTTON").as_ptr(),
        w("Отмена").as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP,
        267,
        80,
        75,
        27,
        dialog,
        2,
        GetModuleHandleW(ptr::null()),
        ptr::null_mut(),
    );
    if label == 0 || edit == 0 || ok == 0 || cancel == 0 {
        DestroyWindow(dialog);
        EnableWindow(owner, 1);
        MessageBoxW(
            owner,
            w("Не удалось создать элементы окна настроек.").as_ptr(),
            w("NeoWidget").as_ptr(),
            MB_OK | MB_ICONERROR,
        );
        return None;
    }

    SetWindowTextW(edit, w(current).as_ptr());
    ShowWindow(dialog, SW_SHOW);
    SetForegroundWindow(dialog);
    SetFocus(edit);

    let mut message: MSG = std::mem::zeroed();
    while !state.done {
        let result = GetMessageW(&mut message, 0, 0, 0);
        if result <= 0 {
            if result == 0 {
                PostQuitMessage(message.wParam as i32);
            }
            state.done = true;
            break;
        }
        if IsDialogMessageW(dialog, &mut message) == 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    DestroyWindow(dialog);
    EnableWindow(owner, 1);
    SetForegroundWindow(owner);
    state
        .value
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

unsafe fn prompt_city(owner: HWND, current: &str) -> Option<String> {
    prompt_text(
        owner,
        "Город для погоды",
        "Введите название города:",
        current,
    )
}

// ---------- главное окно (трей, таймеры, меню) ----------
unsafe extern "system" fn main_wndproc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TRAY => {
            if lparam as u32 == WM_RBUTTONUP {
                show_tray_menu(hwnd);
            } else if lparam as u32 == WM_LBUTTONDBLCLK {
                open_path(&config::config_path().to_string_lossy());
            }
            0
        }
        WM_TIMER => {
            if wparam == TIMER_TICK as WPARAM {
                tick_all();
            } else if wparam == TIMER_SAVE as WPARAM {
                KillTimer(hwnd, TIMER_SAVE);
                save_app_config();
            }
            0
        }
        WM_WEATHER => {
            apply_weather(hwnd, lparam);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn tick_all() {
    let a = app();
    let sample_gpu = (*a).widgets.iter().any(|widget| widget.cfg.r#type == "gpu");
    sysinfo::sample(sample_gpu);
    for i in 0..(*a).widgets.len() {
        let need = (*a).widgets[i].tick();
        if need {
            InvalidateRect((*a).widgets[i].hwnd, ptr::null(), 0);
        }
    }
}

unsafe fn apply_weather(hwnd: HWND, lparam: LPARAM) {
    if lparam == 0 {
        return;
    }
    let a = app();
    let idx = match find_widget(hwnd) {
        Some(i) => i,
        None => return, // окно закрыто — бокс уже освобождён
    };

    if (*a).widgets[idx].cfg.r#type == "sun" {
        let res = unsafe { Box::from_raw(lparam as *mut SunFetchResult) };
        if res.city != (*a).widgets[idx].cfg.s("city", "Москва") {
            return;
        }
        if let Some((la, lo)) = res.geo {
            let city = (*a).widgets[idx].cfg.s("city", "");
            (*a).widgets[idx].cfg.set("latitude", format!("{la}"));
            (*a).widgets[idx].cfg.set("longitude", format!("{lo}"));
            (*a).widgets[idx].cfg.set("coordsCity", city);
        }
        if let State::Sun { data, error, fetching, dirty, seconds } = &mut (*a).widgets[idx].state {
            *fetching = false;
            *seconds = 0;
            *dirty = true;
            match res.data {
                Ok(d) => { *data = Some(d); *error = None; }
                Err(e) => { *error = Some(e); }
            }
        }
        InvalidateRect(hwnd, ptr::null(), 0);
        schedule_save();
        return;
    }

    let res = unsafe { Box::from_raw(lparam as *mut FetchResult) };

    if res.city != (*a).widgets[idx].cfg.s("city", "Москва") {
        return;
    }

    if let Some((la, lo)) = res.geo {
        let city = (*a).widgets[idx].cfg.s("city", "");
        (*a).widgets[idx].cfg.set("latitude", format!("{la}"));
        (*a).widgets[idx].cfg.set("longitude", format!("{lo}"));
        (*a).widgets[idx].cfg.set("coordsCity", city);
    }

    if let State::Weather {
        data,
        error,
        fetching,
        dirty,
        seconds,
    } = &mut (*a).widgets[idx].state
    {
        *fetching = false;
        *seconds = 0;
        *dirty = true;
        match res.data {
            Ok(mut d) => {
                d.updated = widget::time_hm();
                *data = Some(d);
                *error = None;
            }
            Err(e) => {
                *error = Some(e);
            }
        }
    }
    InvalidateRect(hwnd, ptr::null(), 0);
    schedule_save();
}

fn schedule_save() {
    unsafe {
        SetTimer((*app()).main, TIMER_SAVE, 700, ptr::null_mut());
    }
}

unsafe fn save_app_config() {
    let a = app();
    (*a).cfg.widgets = (*a)
        .widgets
        .iter()
        .map(|widget| widget.cfg.clone())
        .collect();
    config::save(&(*a).cfg);
}

fn find_widget(hwnd: HWND) -> Option<usize> {
    unsafe { (*app()).widgets.iter().position(|w| w.hwnd == hwnd) }
}

// ---------- создание и удаление виджетов ----------
unsafe fn create_widget(a: *mut App, mut cfg: WidgetConfig) {
    cfg.theme = (*a).cfg.theme.clone();
    cfg.width = cfg.width.max(140);
    cfg.height = cfg.height.max(90);
    let original_bounds = (cfg.x, cfg.y, cfg.width, cfg.height);
    let mut bounds = RECT {
        left: cfg.x,
        top: cfg.y,
        right: cfg.x + cfg.width,
        bottom: cfg.y + cfg.height,
    };
    if constrain_to_work_area(&mut bounds) {
        cfg.x = bounds.left;
        cfg.y = bounds.top;
        cfg.width = bounds.width();
        cfg.height = bounds.height();
    }
    let was_clamped = original_bounds != (cfg.x, cfg.y, cfg.width, cfg.height);

    let ex = WS_EX_TOOLWINDOW | WS_EX_LAYERED;
    let hwnd = CreateWindowExW(
        ex,
        w(CLASS_WIDGET).as_ptr(),
        w("NeoWidget").as_ptr(),
        WS_POPUP | WS_CLIPCHILDREN,
        cfg.x,
        cfg.y,
        cfg.width,
        cfg.height,
        0,
        0,
        (*a).hinstance,
        ptr::null_mut(),
    );
    if hwnd == 0 {
        config::log(&format!(
            "create window failed: {}",
            std::io::Error::last_os_error()
        ));
        return;
    }

    let (kr, kg, kb) = cfg.color_key();
    let alpha = (cfg.opacity.clamp(0.15, 1.0) * 255.0) as u8;
    SetLayeredWindowAttributes(hwnd, rgb(kr, kg, kb), alpha, LWA_COLORKEY | LWA_ALPHA);

    if cfg.always_on_top {
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
    if cfg.click_through {
        let ex2 = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 | WS_EX_TRANSPARENT;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex2 as LPARAM);
    }

    (*a).widgets.push(Widget::new(cfg, hwnd));
    ShowWindow(hwnd, SW_SHOW);
    if was_clamped {
        schedule_save();
    }
}

unsafe fn constrain_to_work_area(bounds: &mut RECT) -> bool {
    let monitor = MonitorFromRect(bounds, MONITOR_DEFAULTTONEAREST);
    if monitor == 0 {
        return false;
    }
    let mut info: MONITORINFO = std::mem::zeroed();
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(monitor, &mut info) == 0 {
        return false;
    }

    let area = info.rcWork;
    let width = bounds.width().max(1).min(area.width().max(1));
    let height = bounds.height().max(1).min(area.height().max(1));
    bounds.left = bounds.left.clamp(area.left, area.right - width);
    bounds.top = bounds.top.clamp(area.top, area.bottom - height);
    bounds.right = bounds.left + width;
    bounds.bottom = bounds.top + height;
    true
}

fn consider_snap(origin: i32, target: i32, best: &mut i32, result: &mut i32) {
    let distance = (target - origin).abs();
    if distance <= 14 && distance < *best {
        *best = distance;
        *result = target;
    }
}

unsafe fn clamp_moving_window(bounds_ptr: *mut RECT) {
    if bounds_ptr.is_null() {
        return;
    }
    constrain_to_work_area(&mut *bounds_ptr);
}

unsafe fn snap_window_after_move(hwnd: HWND) {
    let mut bounds = RECT::default();
    if GetWindowRect(hwnd, &mut bounds) == 0 {
        return;
    }
    let monitor = MonitorFromRect(&bounds, MONITOR_DEFAULTTONEAREST);
    if monitor == 0 {
        return;
    }
    let mut info: MONITORINFO = std::mem::zeroed();
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(monitor, &mut info) == 0 {
        return;
    }

    let area = info.rcWork;
    let width = bounds.width().max(1).min(area.width().max(1));
    let height = bounds.height().max(1).min(area.height().max(1));
    let x = bounds.left.clamp(area.left, area.right - width);
    let y = bounds.top.clamp(area.top, area.bottom - height);
    let mut snapped_x = x;
    let mut snapped_y = y;
    let mut best_x = 15;
    let mut best_y = 15;
    consider_snap(x, area.left, &mut best_x, &mut snapped_x);
    consider_snap(x, area.right - width, &mut best_x, &mut snapped_x);
    consider_snap(y, area.top, &mut best_y, &mut snapped_y);
    consider_snap(y, area.bottom - height, &mut best_y, &mut snapped_y);

    let moving = RECT {
        left: x,
        top: y,
        right: x + width,
        bottom: y + height,
    };
    for peer in &(*app()).widgets {
        if peer.hwnd == hwnd {
            continue;
        }
        let mut other = RECT::default();
        if GetWindowRect(peer.hwnd, &mut other) == 0
            || MonitorFromRect(&other, MONITOR_DEFAULTTONEAREST) != monitor
        {
            continue;
        }
        if moving.bottom > other.top && moving.top < other.bottom {
            consider_snap(x, other.right + 10, &mut best_x, &mut snapped_x);
            consider_snap(x, other.left - 10 - width, &mut best_x, &mut snapped_x);
        }
        if moving.right > other.left && moving.left < other.right {
            consider_snap(y, other.bottom + 10, &mut best_y, &mut snapped_y);
            consider_snap(y, other.top - 10 - height, &mut best_y, &mut snapped_y);
        }
    }

    bounds.left = snapped_x.clamp(area.left, area.right - width);
    bounds.top = snapped_y.clamp(area.top, area.bottom - height);
    bounds.right = bounds.left + width;
    bounds.bottom = bounds.top + height;
    SetWindowPos(
        hwnd,
        0,
        bounds.left,
        bounds.top,
        bounds.width(),
        bounds.height(),
        SWP_NOACTIVATE | SWP_NOZORDER,
    );
}

fn destroy_widget(wd: Widget) {
    unsafe {
        match wd.state {
            State::Radio { process, .. } => {
                if let Some(mut child) = process {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
            State::Notes { brush, .. } => {
                if brush != 0 {
                    DeleteObject(brush);
                }
            }
            _ => {}
        }
        if wd.hwnd != 0 {
            DestroyWindow(wd.hwnd);
        }
    }
}

unsafe fn remove_widget(hwnd: HWND) {
    let a = app();
    if let Some(i) = find_widget(hwnd) {
        let wd = (*a).widgets.remove(i);
        (*a).cfg.widgets.retain(|c| c.id != wd.cfg.id);
        destroy_widget(wd);
        schedule_save();
    }
}

unsafe fn add_widget(kind: &str) {
    let a = app();
    let mut cfg = config::create_default(kind);
    cfg.always_on_top = (*a).cfg.always_on_top;
    cfg.click_through = (*a).cfg.click_through;
    config::place_new(&mut cfg, (*a).widgets.len());
    (*a).cfg.widgets.push(cfg.clone());
    create_widget(a, cfg);
    schedule_save();
}

unsafe fn reload_widgets() {
    let a = app();
    let widgets = std::mem::take(&mut (*a).widgets);
    for wd in widgets {
        destroy_widget(wd);
    }
    (*a).cfg = config::load();
    let list = (*a).cfg.widgets.clone();
    for c in list {
        create_widget(a, c);
    }
}

// ---------- отрисовка ----------
unsafe extern "system" fn widget_wndproc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            if let Some(i) = find_widget(hwnd) {
                paint_widget(i);
            } else {
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
            0
        }
        WM_LBUTTONDOWN => {
            if let Some(i) = find_widget(hwnd) {
                let x = (lparam & 0xFFFF) as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i32;
                if (*app()).widgets[i].cfg.r#type == "radio"
                    && x >= 10
                    && x <= 46
                    && y >= (*app()).widgets[i].cfg.height - 52
                    && y <= (*app()).widgets[i].cfg.height - 16
                {
                    if (*app()).widgets[i].toggle_radio() {
                        schedule_save();
                        InvalidateRect(hwnd, ptr::null(), 0);
                    }
                    return 0;
                }
                if (*app()).widgets[i].cfg.lock_move {
                    return 0;
                }
            }
            ReleaseCapture();
            SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION, 0);
            0
        }
        WM_MOVING => {
            clamp_moving_window(lparam as *mut RECT);
            1
        }
        WM_EXITSIZEMOVE => {
            snap_window_after_move(hwnd);
            0
        }
        WM_RBUTTONUP => {
            show_widget_menu(hwnd);
            0
        }
        WM_MOVE | WM_SIZE => {
            if (*app()).created {
                if let Some(i) = find_widget(hwnd) {
                    let a = app();
                    if msg == WM_MOVE {
                        let mut rc = RECT::default();
                        GetWindowRect(hwnd, &mut rc);
                        (*a).widgets[i].cfg.x = rc.left;
                        (*a).widgets[i].cfg.y = rc.top;
                    } else {
                        let width = (lparam & 0xFFFF) as i32;
                        let height = ((lparam >> 16) & 0xFFFF) as i32;
                        (*a).widgets[i].cfg.width = width;
                        (*a).widgets[i].cfg.height = height;
                        if let State::Notes { edit, .. } = &(*a).widgets[i].state {
                            SetWindowPos(
                                *edit,
                                0,
                                10,
                                36,
                                (width - 20).max(40),
                                (height - 46).max(40),
                                SWP_NOZORDER | SWP_NOACTIVATE,
                            );
                        }
                    }
                    schedule_save();
                }
            }
            0
        }
        WM_COMMAND => {
            let code = ((wparam >> 16) & 0xFFFF) as UINT;
            if code == EN_CHANGE && lparam != 0 {
                if let Some(i) = find_widget(hwnd) {
                    if let State::Notes { pending, .. } = &mut (*app()).widgets[i].state {
                        *pending = true;
                    }
                }
            }
            0
        }
        WM_WEATHER => {
            apply_weather(hwnd, lparam);
            0
        }
        WM_DESTROY => 0,
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            if let Some(i) = find_widget(hwnd) {
                if let State::Notes { brush, .. } = (*app()).widgets[i].state {
                    let cfg = &(*app()).widgets[i].cfg;
                    let tr = cfg.color("color", (255, 225, 228, 240));
                    let (_, r, g, b) = config::background_rgba(cfg);
                    SetTextColor(wparam as HDC, rgb(tr.1, tr.2, tr.3));
                    SetBkColor(wparam as HDC, rgb(r, g, b));
                    return brush as LRESULT;
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn paint_widget(idx: usize) {
    let a = app();
    let hwnd = (*a).widgets[idx].hwnd;
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    if hdc != 0 {
        let mut rc = RECT::default();
        GetClientRect(hwnd, &mut rc);
        let (cw, ch) = (rc.width(), rc.height());
        if cw > 0 && ch > 0 {
            let mem = CreateCompatibleDC(hdc);
            if mem != 0 {
                let bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: 40,
                        biWidth: cw,
                        biHeight: -ch,
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: 0,
                        biSizeImage: 0,
                        biXPelsPerMeter: 0,
                        biYPelsPerMeter: 0,
                        biClrUsed: 0,
                        biClrImportant: 0,
                    },
                    bmiColors: [0],
                };
                let mut bits: *mut c_void = ptr::null_mut();
                let dib = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, 0, 0);
                if dib != 0 && !bits.is_null() {
                    let old = SelectObject(mem, dib);
                    render_widget(idx, mem, cw, ch);
                    BitBlt(hdc, 0, 0, cw, ch, mem, 0, 0, SRCCOPY);
                    SelectObject(mem, old);
                    DeleteObject(dib);
                }
                DeleteDC(mem);
            }
        }
    }
    EndPaint(hwnd, &ps);
}

unsafe fn render_widget(idx: usize, hdc: HDC, cw: i32, ch: i32) {
    let a = app();
    let wd = &(*a).widgets[idx];
    let mut p = match Painter::from_hdc(hdc) {
        Some(p) => p,
        None => return,
    };
    p.set_font_scale(1.0);
    let (kr, kg, kb) = wd.cfg.color_key();
    p.clear(argb(255, kr, kg, kb));

    let (al, r, g, b) = config::background_rgba(&wd.cfg);
    p.fill_round_rect(
        0.0,
        0.0,
        cw as f32,
        ch as f32,
        wd.cfg.round_radius as f32,
        argb(al, r, g, b),
    );

    let pad = 10.0f32;
    let rect = (
        pad,
        pad,
        (cw as f32 - pad * 2.0).max(10.0),
        (ch as f32 - pad * 2.0).max(10.0),
    );
    wd.draw(&p, rect);
}

// ---------- меню ----------
unsafe fn show_tray_menu(owner: HWND) {
    let menu = CreatePopupMenu();
    let add = CreatePopupMenu();
    for (i, (_, title)) in TYPES.iter().enumerate() {
        AppendMenuW(add, MF_STRING, ID_ADD_BASE + i, w(title).as_ptr());
    }
    AppendMenuW(
        menu,
        MF_POPUP | MF_STRING,
        add as UINT_PTR,
        w("Добавить виджет").as_ptr(),
    );
    AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
    let themes = CreatePopupMenu();
    for (i, (id, title)) in config::THEMES.iter().enumerate() {
        let checked = if (*app()).cfg.theme == *id {
            MF_CHECKED
        } else {
            0
        };
        AppendMenuW(
            themes,
            MF_STRING | checked,
            ID_THEME_BASE + i,
            w(title).as_ptr(),
        );
    }
    AppendMenuW(
        menu,
        MF_POPUP | MF_STRING,
        themes as UINT_PTR,
        w("Тема оформления").as_ptr(),
    );
    let a = app();
    let all_topmost = if (*a).widgets.is_empty() {
        (*a).cfg.always_on_top
    } else {
        (*a).widgets.iter().all(|widget| widget.cfg.always_on_top)
    };
    let all_click_through = if (*a).widgets.is_empty() {
        (*a).cfg.click_through
    } else {
        (*a).widgets.iter().all(|widget| widget.cfg.click_through)
    };
    AppendMenuW(
        menu,
        MF_STRING | if all_topmost { MF_CHECKED } else { 0 },
        ID_GLOBAL_TOPMOST,
        w("Все виджеты поверх окон").as_ptr(),
    );
    AppendMenuW(
        menu,
        MF_STRING | if all_click_through { MF_CHECKED } else { 0 },
        ID_GLOBAL_CLICK_THROUGH,
        w("Все виджеты пропускают клики").as_ptr(),
    );
    AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
    AppendMenuW(menu, MF_STRING, ID_RELOAD, w("Обновить виджеты").as_ptr());
    AppendMenuW(
        menu,
        MF_STRING,
        ID_OPEN_CFG,
        w("Открыть настройки…").as_ptr(),
    );
    AppendMenuW(menu, MF_STRING, ID_OPEN_FOLDER, w("Папка данных").as_ptr());
    let auto = if autostart_enabled() { MF_CHECKED } else { 0 };
    AppendMenuW(
        menu,
        MF_STRING | auto,
        ID_AUTOSTART,
        w("Запускать с Windows").as_ptr(),
    );
    AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
    AppendMenuW(menu, MF_STRING, ID_EXIT, w("Выход").as_ptr());

    let mut pt = POINT::default();
    GetCursorPos(&mut pt);
    SetForegroundWindow(owner);
    let cmd = TrackPopupMenu(
        menu,
        TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
        pt.x,
        pt.y,
        0,
        owner,
        ptr::null(),
    );
    PostMessageW(owner, WM_NULL, 0, 0);
    DestroyMenu(menu);
    tray_command(cmd as usize);
}

unsafe fn tray_command(cmd: usize) {
    match cmd {
        _ if (ID_THEME_BASE..ID_THEME_BASE + config::THEMES.len()).contains(&cmd) => {
            let theme = config::THEMES[cmd - ID_THEME_BASE].0;
            set_theme(theme);
        }
        ID_GLOBAL_TOPMOST => {
            let a = app();
            let enabled = if (*a).widgets.is_empty() {
                !(*a).cfg.always_on_top
            } else {
                !(*a).widgets.iter().all(|widget| widget.cfg.always_on_top)
            };
            set_all_topmost(enabled);
        }
        ID_GLOBAL_CLICK_THROUGH => {
            let a = app();
            let enabled = if (*a).widgets.is_empty() {
                !(*a).cfg.click_through
            } else {
                !(*a).widgets.iter().all(|widget| widget.cfg.click_through)
            };
            set_all_click_through(enabled);
        }
        ID_RELOAD => reload_widgets(),
        ID_OPEN_CFG => open_path(&config::config_path().to_string_lossy()),
        ID_OPEN_FOLDER => open_path(&config::root().to_string_lossy()),
        ID_AUTOSTART => {
            let on = !autostart_enabled();
            set_autostart(on);
        }
        ID_EXIT => {
            DestroyWindow((*app()).main);
        }
        _ if (ID_ADD_BASE..ID_ADD_BASE + TYPES.len()).contains(&cmd) => {
            let kind = TYPES[cmd - ID_ADD_BASE].0;
            add_widget(kind);
        }
        _ => {}
    }
}

unsafe fn set_theme(theme: &str) {
    let theme = config::normalize_theme(theme).to_string();
    let a = app();
    if (*a).cfg.theme == theme {
        return;
    }
    (*a).cfg.theme = theme.clone();
    for widget in &mut (*a).widgets {
        widget.cfg.theme = theme.clone();
        let (r, g, b) = widget.cfg.color_key();
        let alpha = (widget.cfg.opacity.clamp(0.15, 1.0) * 255.0) as u8;
        SetLayeredWindowAttributes(widget.hwnd, rgb(r, g, b), alpha, LWA_COLORKEY | LWA_ALPHA);
        InvalidateRect(widget.hwnd, ptr::null(), 0);
        if let State::Notes { edit, .. } = widget.state {
            InvalidateRect(edit, ptr::null(), 0);
        }
    }
    schedule_save();
}

unsafe fn set_all_topmost(enabled: bool) {
    let a = app();
    (*a).cfg.always_on_top = enabled;
    for widget in &mut (*a).widgets {
        widget.cfg.always_on_top = enabled;
        SetWindowPos(
            widget.hwnd,
            if enabled {
                HWND_TOPMOST
            } else {
                HWND_NOTOPMOST
            },
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
    schedule_save();
}

unsafe fn set_all_click_through(enabled: bool) {
    let a = app();
    (*a).cfg.click_through = enabled;
    for widget in &mut (*a).widgets {
        widget.cfg.click_through = enabled;
        let ex = GetWindowLongPtrW(widget.hwnd, GWL_EXSTYLE) as u32;
        let updated = if enabled {
            ex | WS_EX_TRANSPARENT
        } else {
            ex & !WS_EX_TRANSPARENT
        };
        SetWindowLongPtrW(widget.hwnd, GWL_EXSTYLE, updated as LPARAM);
    }
    schedule_save();
}

unsafe fn show_widget_menu(hwnd: HWND) {
    let Some(i) = find_widget(hwnd) else {
        return;
    };
    let cfg = &(*app()).widgets[i].cfg;
    let top = if cfg.always_on_top { MF_CHECKED } else { 0 };
    let click = if cfg.click_through { MF_CHECKED } else { 0 };
    let lock_move = if cfg.lock_move { MF_CHECKED } else { 0 };

    let menu = CreatePopupMenu();
    AppendMenuW(menu, MF_STRING, ID_W_SETTINGS, w("Настройки…").as_ptr());
    if matches!(cfg.r#type.as_str(), "clock" | "date" | "weather") {
        AppendMenuW(
            menu,
            MF_STRING,
            ID_W_FONT_SIZE,
            w("Размер крупного текста…").as_ptr(),
        );
    }
    if matches!(cfg.r#type.as_str(), "weather" | "sun") {
        AppendMenuW(menu, MF_STRING, ID_W_CITY, w("Выбрать город…").as_ptr());
    }
    if cfg.r#type == "radio" {
        let stations = CreatePopupMenu();
        let station = match &(*app()).widgets[i].state {
            State::Radio { station, .. } => *station,
            _ => cfg.fi("station", 0) as usize,
        };
        for (index, (name, _)) in crate::widget::RADIO_STATIONS.iter().enumerate() {
            let checked = if station == index { MF_CHECKED } else { 0 };
            AppendMenuW(
                stations,
                MF_STRING | checked,
                ID_W_RADIO_BASE + index,
                w(name).as_ptr(),
            );
        }
        AppendMenuW(
            menu,
            MF_POPUP | MF_STRING,
            stations as UINT_PTR,
            w("Радиостанция").as_ptr(),
        );
        AppendMenuW(
            menu,
            MF_STRING,
            ID_W_RADIO_PLAY,
            w("Запустить / остановить").as_ptr(),
        );
    }
    AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
    AppendMenuW(menu, MF_STRING, ID_W_BRIGHTER, w("Ярче (+5%)").as_ptr());
    AppendMenuW(menu, MF_STRING, ID_W_DARKER, w("Темнее (−5%)").as_ptr());
    if cfg.r#type == "system" {
        AppendMenuW(
            menu,
            MF_SEPARATOR,
            0,
            ptr::null(),
        );
        AppendMenuW(
            menu,
            MF_STRING,
            ID_W_CLEAR_RAM,
            w("Высвободить общую оперативную память").as_ptr(),
        );
    }
    AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
    AppendMenuW(
        menu,
        MF_STRING | top,
        ID_W_TOPMOST,
        w("Всегда поверх").as_ptr(),
    );
    AppendMenuW(
        menu,
        MF_STRING | click,
        ID_W_CLICK,
        w("Пропускать клики").as_ptr(),
    );
    AppendMenuW(
        menu,
        MF_STRING | lock_move,
        ID_W_LOCK_MOVE,
        w("Запретить перетаскивание").as_ptr(),
    );
    AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
    AppendMenuW(menu, MF_STRING, ID_W_CLOSE, w("Закрыть виджет").as_ptr());

    let mut pt = POINT::default();
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(
        menu,
        TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
        pt.x,
        pt.y,
        0,
        hwnd,
        ptr::null(),
    );
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(menu);
    widget_command(hwnd, cmd as usize);
}

unsafe fn widget_command(hwnd: HWND, cmd: usize) {
    let Some(i) = find_widget(hwnd) else {
        return;
    };
    let a = app();
    match cmd {
        ID_W_SETTINGS => open_path(&config::config_path().to_string_lossy()),
        ID_W_RADIO_PLAY => {
            if (*a).widgets[i].toggle_radio() {
                schedule_save();
                InvalidateRect(hwnd, ptr::null(), 0);
            }
        }
        cmd if (ID_W_RADIO_BASE..ID_W_RADIO_BASE + crate::widget::RADIO_STATIONS.len()).contains(&cmd) => {
            let station = cmd - ID_W_RADIO_BASE;
            if (*a).widgets[i].set_radio_station(station) {
                schedule_save();
                InvalidateRect(hwnd, ptr::null(), 0);
            }
        }
        ID_W_FONT_SIZE => {
            let wcfg = &(*a).widgets[i].cfg;
            let default_size = match wcfg.r#type.as_str() {
                "clock" => 46,
                "date" => 29,
                "weather" => 46,
                _ => 34,
            };
            let current = wcfg.fi("fontSize", default_size);
            if let Some(value) = prompt_text(
                hwnd,
                "Размер крупного текста",
                "Размер шрифта в пикселях (8–120):",
                &current.to_string(),
            ) {
                match value.parse::<i32>() {
                    Ok(size) if (8..=120).contains(&size) => {
                        if let Some(current_index) = find_widget(hwnd) {
                            (*a).widgets[current_index]
                                .cfg
                                .set("fontSize", size.to_string());
                            InvalidateRect(hwnd, ptr::null(), 0);
                            schedule_save();
                        }
                    }
                    _ => {
                        MessageBoxW(
                            hwnd,
                            w("Укажите целое число от 8 до 120.").as_ptr(),
                            w("NeoWidget").as_ptr(),
                            MB_OK | MB_ICONERROR,
                        );
                    }
                }
            }
        }
        ID_W_CITY => {
            let current = (*a).widgets[i].cfg.s("city", "Москва");
            if let Some(city) = prompt_city(hwnd, &current) {
                if let Some(current_index) = find_widget(hwnd) {
                    if (*a).widgets[current_index].set_city(&city) {
                        InvalidateRect(hwnd, ptr::null(), 0);
                        schedule_save();
                    }
                }
            }
        }
        ID_W_BRIGHTER | ID_W_DARKER => {
            let delta = if cmd == ID_W_BRIGHTER { 0.05 } else { -0.05 };
            let wcfg = &mut (*a).widgets[i].cfg;
            wcfg.opacity = (wcfg.opacity + delta).clamp(0.15, 1.0);
            let alpha = (wcfg.opacity * 255.0) as u8;
            let (kr, kg, kb) = wcfg.color_key();
            SetLayeredWindowAttributes(hwnd, rgb(kr, kg, kb), alpha, LWA_COLORKEY | LWA_ALPHA);
            schedule_save();
        }
        ID_W_TOPMOST => {
            let wcfg = &mut (*a).widgets[i].cfg;
            wcfg.always_on_top = !wcfg.always_on_top;
            let top = if wcfg.always_on_top {
                HWND_TOPMOST
            } else {
                HWND_NOTOPMOST
            };
            SetWindowPos(
                hwnd,
                top,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
            schedule_save();
        }
        ID_W_CLICK => {
            let wcfg = &mut (*a).widgets[i].cfg;
            wcfg.click_through = !wcfg.click_through;
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            let ex2 = if wcfg.click_through {
                ex | WS_EX_TRANSPARENT
            } else {
                ex & !WS_EX_TRANSPARENT
            };
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex2 as LPARAM);
            schedule_save();
        }
        ID_W_LOCK_MOVE => {
            let wcfg = &mut (*a).widgets[i].cfg;
            wcfg.lock_move = !wcfg.lock_move;
            schedule_save();
        }
        ID_W_CLEAR_RAM => {
            if crate::sysinfo::release_ram() {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
        }
        ID_W_CLOSE => remove_widget(hwnd),
        _ => {}
    }
}

// ---------- трей ----------
unsafe fn tray_icon(a: *mut App, add: bool) {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = (*a).main;
    nid.uID = 1;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY;
    nid.hIcon = (*a).icon;
    let tip = "NeoWidget — виджеты рабочего стола";
    for (i, ch) in tip.encode_utf16().take(127).enumerate() {
        nid.szTip[i] = ch;
    }
    Shell_NotifyIconW(if add { NIM_ADD } else { NIM_DELETE }, &mut nid);
}

unsafe fn make_icon(hinstance: HINSTANCE) -> HICON {
    let icon = LoadIconW(hinstance, 1 as *const u16);
    if icon != 0 {
        icon
    } else {
        LoadIconW(0, IDI_APPLICATION as *const u16)
    }
}

// ---------- вспомогательное ----------
fn open_path(path: &str) {
    unsafe {
        ShellExecuteW(
            0,
            w("open").as_ptr(),
            w(path).as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

fn autostart_enabled() -> bool {
    unsafe {
        let mut key: HKEY = 0;
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w(RUN_KEY).as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut key,
        ) != 0
        {
            return false;
        }
        // ключ существует — проверяем наличие значения через RegSetValueEx? проще: RegDeleteValue не годится.
        // Используем открытие на чтение.
        RegCloseKey(key);
        let mut key2: HKEY = 0;
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w(RUN_KEY).as_ptr(),
            0,
            0x0001, /* KEY_QUERY_VALUE */
            &mut key2,
        ) != 0
        {
            return false;
        }
        // читаем значение
        let mut buf = [0u16; 520];
        let mut typ: DWORD = 0;
        let mut len = (buf.len() * 2) as DWORD;
        let r = RegQueryValueExW(
            key2,
            w(RUN_VALUE).as_ptr(),
            ptr::null_mut(),
            &mut typ,
            buf.as_mut_ptr() as *mut u8,
            &mut len,
        );
        RegCloseKey(key2);
        r == 0
    }
}

fn set_autostart(on: bool) {
    unsafe {
        let mut key: HKEY = 0;
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w(RUN_KEY).as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut key,
        ) != 0
        {
            return;
        }
        if on {
            let mut path = [0u16; 520];
            let n = GetModuleFileNameW(0, path.as_mut_ptr(), path.len() as DWORD);
            let exe = wide_to_string(path.as_ptr());
            let _ = n;
            if exe.is_empty() {
                RegCloseKey(key);
                return;
            }
            let value = format!("\"{exe}\"");
            let mut v: Vec<u16> = value.encode_utf16().collect();
            v.push(0);
            RegSetValueExW(
                key,
                w(RUN_VALUE).as_ptr(),
                0,
                REG_SZ,
                v.as_ptr() as *const u8,
                (v.len() * 2) as u32,
            );
        } else {
            RegDeleteValueW(key, w(RUN_VALUE).as_ptr());
        }
        RegCloseKey(key);
    }
}
