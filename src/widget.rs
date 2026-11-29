//! Состояние виджета: обновление данных (tick) и отрисовка (draw).
use crate::config::{self, WidgetConfig};
use crate::gdi::Painter;
use crate::sysinfo;
use crate::weather::{self, FetchResult, SunFetchResult, SunData, WeatherData};
use crate::win::*;
use std::fs;
use std::path::PathBuf;
use std::process::Child;
use std::ptr;
use std::io::{BufRead, BufReader};
use std::process::Stdio;
use std::sync::{Arc, Mutex};

pub struct Widget {
    pub cfg: WidgetConfig,
    pub hwnd: HWND,
    pub state: State,
}

pub enum State {
    None,
    /// часы / дата
    Text {
        main: String,
        sub: String,
    },
    /// календарь: ключ текущего дня "гггг-мм-дд"
    Calendar {
        today: String,
    },
    /// ЦП / ОЗУ
    System {
        cpu: i32,
        ram: i32,
        used: u64,
        total: u64,
        cooldown: i32,
    },
    /// загрузка GPU и видеопамяти
    Gpu {
        utilization: i32,
        memory_used: u64,
        memory_total: u64,
        available: bool,
        cooldown: i32,
    },
    /// установленные диски
    Disks {
        disks: Vec<sysinfo::DiskSample>,
        cooldown: i32,
    },
    /// заметки
    Notes {
        edit: HWND,
        path: PathBuf,
        pending: bool,
        brush: HBRUSH,
    },
    /// погода
    Weather {
        data: Option<WeatherData>,
        error: Option<String>,
        seconds: i32,
        fetching: bool,
        dirty: bool,
    },
    Moon {
        today: String,
    },
    Sun {
        data: Option<SunData>,
        error: Option<String>,
        seconds: i32,
        fetching: bool,
        dirty: bool,
    },
    Radio {
        station: usize,
        playing: bool,
        process: Option<Child>,
        track: Arc<Mutex<String>>,
    },
}

pub const RADIO_STATIONS: [(&str, &str); 7] = [
    ("Европа Плюс", "https://ep256.hostingradio.ru:8052/europaplus256.mp3"),
    ("Русское Радио", "https://rusradio.hostingradio.ru/rusradio96.aacp"),
    ("Авторадио", "https://cast.radiogroup.com.ua/autofm"),
    ("Energy", "https://pub0101.101.ru:8443/stream/air/aacp/64/96"),
    ("Love Radio", "https://pub0101.101.ru:8443/stream/air/aac/54/1"),
    ("Ретро FM", "https://retroserver.streamr.ru:8043/retro256.mp3"),
    ("Radio Record", "https://radiorecord.hostingradio.ru/rr_main96.aacp"),
];

fn radio_track_from_line(line: &str) -> Option<String> {
    let lower = line.to_ascii_lowercase();
    for marker in ["streamtitle=", "icy-title:", "meta title:", "now playing:", "title:"] {
        if let Some(pos) = lower.find(marker) {
            let value = line[pos + marker.len()..]
                .trim()
                .trim_matches(|c| c == '\'' || c == '"' || c == ';')
                .trim();
            if !value.is_empty() {
                return Some(value
                    .split(" - ")
                    .take(2)
                    .collect::<Vec<_>>()
                    .join(" — "));
            }
        }
    }
    None
}

// ---------- дата и время ----------
const MONTHS_NOM: [&str; 12] = [
    "Январь",
    "Февраль",
    "Март",
    "Апрель",
    "Май",
    "Июнь",
    "Июль",
    "Август",
    "Сентябрь",
    "Октябрь",
    "Ноябрь",
    "Декабрь",
];
const MONTHS_GEN: [&str; 12] = [
    "января",
    "февраля",
    "марта",
    "апреля",
    "мая",
    "июня",
    "июля",
    "августа",
    "сентября",
    "октября",
    "ноября",
    "декабря",
];
const WEEKDAYS_FULL: [&str; 7] = [
    "понедельник",
    "вторник",
    "среда",
    "четверг",
    "пятница",
    "суббота",
    "воскресенье",
];
const WEEKDAYS_SHORT: [&str; 7] = ["ПН", "ВТ", "СР", "ЧТ", "ПТ", "СБ", "ВС"];

pub fn now() -> SYSTEMTIME {
    unsafe {
        let mut st = SYSTEMTIME::default();
        GetLocalTime(&mut st);
        st
    }
}

/// День недели: 0 = понедельник.
fn wd0(st: &SYSTEMTIME) -> usize {
    ((st.wDayOfWeek as usize) + 6) % 7
}

/// Форматирование по маске .NET-стиля: HH, mm, ss, d, dd, ddd, dddd, M, MM, MMMM, yyyy.
pub fn fmt(st: &SYSTEMTIME, pattern: &str) -> String {
    let chars: Vec<char> = pattern.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        let mut n = 0usize;
        while i + n < chars.len() && chars[i + n] == c {
            n += 1;
        }
        match c {
            'H' => {
                if n >= 2 {
                    out.push_str(&format!("{:02}", st.wHour));
                } else {
                    out.push_str(&st.wHour.to_string());
                }
            }
            'm' => {
                if n >= 2 {
                    out.push_str(&format!("{:02}", st.wMinute));
                } else {
                    out.push_str(&st.wMinute.to_string());
                }
            }
            's' => {
                if n >= 2 {
                    out.push_str(&format!("{:02}", st.wSecond));
                } else {
                    out.push_str(&st.wSecond.to_string());
                }
            }
            'd' => match n {
                4 => out.push_str(WEEKDAYS_FULL[wd0(st)]),
                3 => out.push_str(WEEKDAYS_SHORT[wd0(st)]),
                2 => out.push_str(&format!("{:02}", st.wDay)),
                _ => out.push_str(&st.wDay.to_string()),
            },
            'M' => match n {
                4 => out.push_str(MONTHS_GEN[(st.wMonth as usize - 1).min(11)]),
                3 => out.push_str(&MONTHS_GEN[(st.wMonth as usize - 1).min(11)][..3]),
                2 => out.push_str(&format!("{:02}", st.wMonth)),
                _ => out.push_str(&st.wMonth.to_string()),
            },
            'y' => {
                if n >= 4 {
                    out.push_str(&format!("{:04}", st.wYear));
                } else {
                    out.push_str(&format!("{:02}", st.wYear % 100));
                }
            }
            _ => out.push(c),
        }
        i += n;
    }
    out
}

pub fn day_key(st: &SYSTEMTIME) -> String {
    format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay)
}

pub fn time_hm() -> String {
    let st = now();
    format!("{:02}:{:02}", st.wHour, st.wMinute)
}

fn gregorian_julian_day(year: i32, month: i32, day: i32) -> f64 {
    let mut y = year;
    let mut m = month;
    if m <= 2 {
        y -= 1;
        m += 12;
    }
    let a = y / 100;
    let b = 2 - a + a / 4;
    (365.25 * (y + 4716) as f64).floor()
        + (30.6001 * (m + 1) as f64).floor()
        + day as f64
        + b as f64
        - 1524.5
}

fn fraction_of_illumination(fraction: f64) -> f64 {
    let angle = 2.0 * std::f32::consts::PI as f64 * fraction;
    (1.0 - angle.cos()) / 2.0
}

fn moon_phase_name(fraction: f64) -> &'static str {
    if fraction < 0.0625 || fraction >= 0.9375 {
        "Новолуние"
    } else if fraction < 0.1875 {
        "Растущий серп"
    } else if fraction < 0.3125 {
        "Первая четверть"
    } else if fraction < 0.4375 {
        "Растущая Луна"
    } else if fraction < 0.5625 {
        "Полнолуние"
    } else if fraction < 0.6875 {
        "Убывающая Луна"
    } else if fraction < 0.8125 {
        "Последняя четверть"
    } else {
        "Убывающий серп"
    }
}

fn moon_next_phase(fraction: f64) -> f64 {
    for target in [0.25, 0.5, 0.75, 1.0] {
        if target > fraction {
            return target;
        }
    }
    1.25
}

// ---------- инициализация состояния ----------
impl Widget {
    pub fn new(cfg: WidgetConfig, hwnd: HWND) -> Widget {
        let mut w = Widget {
            cfg,
            hwnd,
            state: State::None,
        };
        w.init_state();
        w
    }

    fn init_state(&mut self) {
        let st = now();
        match self.cfg.r#type.as_str() {
            "clock" | "date" => {
                let (df, df2) = defaults_for(self.cfg.r#type.as_str());
                let main = fmt(&st, &self.cfg.s("format", df));
                let sub = fmt(&st, &self.cfg.s("format2", df2));
                self.state = State::Text { main, sub };
            }
            "calendar" => {
                self.state = State::Calendar {
                    today: day_key(&st),
                };
            }
            "system" => {
                self.state = State::System {
                    cpu: 0,
                    ram: 0,
                    used: 0,
                    total: 0,
                    cooldown: 0,
                };
            }
            "gpu" => {
                self.state = State::Gpu {
                    utilization: 0,
                    memory_used: 0,
                    memory_total: 0,
                    available: false,
                    cooldown: 0,
                };
            }
            "disks" => {
                self.state = State::Disks {
                    disks: sysinfo::disks(),
                    cooldown: 0,
                };
            }
            "notes" => {
                let path = config::notes_dir().join(format!("{}.txt", self.cfg.id));
                let text = fs::read_to_string(&path).unwrap_or_default();
                let (_, r, g, b) = config::background_rgba(&self.cfg);
                let brush: HBRUSH = unsafe { CreateSolidBrush(rgb(r, g, b)) };
                let pad = 10.0f32;
                let title = 26.0f32;
                let edit = unsafe {
                    CreateWindowExW(
                        0,
                        w("EDIT").as_ptr(),
                        w(&text).as_ptr(),
                        WS_CHILD
                            | WS_VISIBLE
                            | WS_VSCROLL
                            | ES_MULTILINE
                            | ES_AUTOVSCROLL
                            | ES_WANTRETURN,
                        pad as i32,
                        (pad + title) as i32,
                        (self.cfg.width as f32 - pad * 2.0).max(40.0) as i32,
                        (self.cfg.height as f32 - pad * 2.0 - title).max(40.0) as i32,
                        self.hwnd,
                        1,
                        GetModuleHandleW(std::ptr::null()),
                        std::ptr::null_mut(),
                    )
                };
                unsafe {
                    SendMessageW(edit, EM_SETFONT, crate::edit_font() as WPARAM, 1);
                }
                self.state = State::Notes {
                    edit,
                    path,
                    pending: false,
                    brush,
                };
            }
            "weather" => {
                self.state = State::Weather {
                    data: None,
                    error: None,
                    seconds: 0,
                    fetching: true,
                    dirty: false,
                };
                spawn_fetch(self);
            }
            "moon" => {
                self.state = State::Moon { today: day_key(&st) };
            }
            "sun" => {
                self.state = State::Sun {
                    data: None,
                    error: None,
                    seconds: 0,
                    fetching: true,
                    dirty: false,
                };
                spawn_sun_fetch(self);
            }
            "radio" => {
                let station = self.cfg.fi("station", 0).clamp(0, RADIO_STATIONS.len() as i32 - 1) as usize;
                self.state = State::Radio {
                    station,
                    playing: false,
                    process: None,
                    track: Arc::new(Mutex::new(String::new())),
                };
            }
            _ => {
                self.state = State::None;
            }
        }
    }

    pub fn set_city(&mut self, city: &str) -> bool {
        let city = city.trim();
        if !matches!(self.cfg.r#type.as_str(), "weather" | "sun")
            || city.is_empty()
            || city.eq_ignore_ascii_case(&self.cfg.s("city", "Москва"))
        {
            return false;
        }

        self.cfg.set("city", city.to_string());
        self.cfg.settings.remove("latitude");
        self.cfg.settings.remove("longitude");
        self.cfg.settings.remove("coordsCity");
        if let State::Weather {
            data,
            error,
            seconds,
            fetching,
            dirty,
        } = &mut self.state
        {
            *data = None;
            *error = None;
            *seconds = 0;
            *fetching = true;
            *dirty = true;
        }
        if let State::Sun {
            data,
            error,
            seconds,
            fetching,
            dirty,
        } = &mut self.state
        {
            *data = None;
            *error = None;
            *seconds = 0;
            *fetching = true;
            *dirty = true;
        }
        if self.cfg.r#type == "sun" {
            spawn_sun_fetch(self);
        } else {
            spawn_fetch(self);
        }
        true
    }

    pub fn set_radio_station(&mut self, station: usize) -> bool {
        if self.cfg.r#type != "radio" || station >= RADIO_STATIONS.len() {
            return false;
        }
        let (playing, track) = match &mut self.state {
            State::Radio {
                playing,
                track,
                process,
                ..
            } => {
                if let Some(child) = process.as_mut() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
                (*playing, track.clone())
            }
            _ => (false, Arc::new(Mutex::new(String::new()))),
        };
        self.cfg.set("station", station.to_string());
        self.state = State::Radio {
            station,
            playing,
            process: None,
            track,
        };
        if playing {
            self.start_radio();
        }
        true
    }

    pub fn toggle_radio(&mut self) -> bool {
        if let State::Radio {
            playing,
            process,
            ..
        } = &mut self.state
        {
            if *playing {
                if let Some(child) = process.as_mut() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
                *process = None;
                *playing = false;
            } else {
                self.start_radio();
            }
            true
        } else {
            false
        }
    }

    fn start_radio(&mut self) {
        let (station, track) = match &self.state {
            State::Radio { station, track, .. } => (*station, track.clone()),
            _ => return,
        };
        let vlc_paths = [
            r"C:\Program Files\VideoLAN\VLC\vlc.exe",
            r"C:\Program Files (x86)\VideoLAN\VLC\vlc.exe",
        ];
        let vlc = vlc_paths
            .iter()
            .map(PathBuf::from)
            .find(|path| path.is_file())
            .or_else(|| {
                std::process::Command::new("where").arg("vlc").output().ok()
                    .and_then(|output| String::from_utf8(output.stdout).ok())
                    .and_then(|text| text.lines().next().map(PathBuf::from))
                    .filter(|path| path.is_file())
            });
        let Some(vlc) = vlc else {
            unsafe {
                ShellExecuteW(
                    0,
                    w("open").as_ptr(),
                    w("https://www.videolan.org/vlc/").as_ptr(),
                    ptr::null(),
                    ptr::null(),
                    1,
                );
            }
            return;
        };
        let mut command = std::process::Command::new(vlc);
        match command
            .arg("--quiet")
            .arg("--intf")
            .arg("dummy")
            .arg("--no-video")
            .arg("--one-instance")
            .arg(RADIO_STATIONS[station].1)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(mut process) => {
                if let Some(stdout) = process.stdout.take() {
                    let track_output = track.clone();
                    std::thread::spawn(move || {
                        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                            if let Some(value) = radio_track_from_line(&line) {
                                *track_output.lock().unwrap() = value;
                            }
                        }
                    });
                }
                if let Some(stderr) = process.stderr.take() {
                    let track_output = track.clone();
                    std::thread::spawn(move || {
                        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                            if let Some(value) = radio_track_from_line(&line) {
                                *track_output.lock().unwrap() = value;
                            }
                        }
                    });
                }
                *track.lock().unwrap() = String::new();
                self.state = State::Radio {
                    station,
                    playing: true,
                    process: Some(process),
                    track,
                };
            }
            Err(_) => {
                self.state = State::Radio {
                    station,
                    playing: false,
                    process: None,
                    track,
                };
            }
        }
    }

    /// Обновление данных, вызывается раз в секунду. true → нужна перерисовка.
    pub fn tick(&mut self) -> bool {
        let mut need_fetch = false;
        let result = match &mut self.state {
            State::Text { main, sub } => {
                let st = now();
                let (df, df2) = defaults_for(self.cfg.r#type.as_str());
                let m = fmt(&st, &self.cfg.s("format", df));
                let s = fmt(&st, &self.cfg.s("format2", df2));
                if *main == m && *sub == s {
                    return false;
                }
                *main = m;
                *sub = s;
                true
            }
            State::Calendar { today } => {
                let k = day_key(&now());
                if *today == k {
                    return false;
                }
                *today = k;
                true
            }
            State::System {
                cpu,
                ram,
                used,
                total,
                cooldown,
            } => {
                if *cooldown > 0 {
                    *cooldown -= 1;
                    return false;
                }
                *cooldown = self.cfg.fi("interval", 2).max(1) - 1;
                let c = sysinfo::cpu_percent().round() as i32;
                let (u, t) = sysinfo::ram();
                let r = if t == 0 { 0 } else { (100 * u / t) as i32 };
                let changed = c != *cpu || r != *ram || u != *used || t != *total;
                *cpu = c;
                *ram = r;
                *used = u;
                *total = t;
                changed
            }
            State::Gpu {
                utilization,
                memory_used,
                memory_total,
                available,
                cooldown,
            } => {
                if *cooldown > 0 {
                    *cooldown -= 1;
                    return false;
                }
                *cooldown = self.cfg.fi("interval", 2).max(1) - 1;
                let sample = sysinfo::gpu();
                let changed = match sample {
                    Some(sample) => {
                        let load = sample.utilization.round() as i32;
                        let changed = !*available
                            || load != *utilization
                            || sample.memory_used != *memory_used
                            || sample.memory_total != *memory_total;
                        *utilization = load;
                        *memory_used = sample.memory_used;
                        *memory_total = sample.memory_total;
                        *available = true;
                        changed
                    }
                    None => {
                        let changed = *available;
                        *available = false;
                        changed
                    }
                };
                changed
            }
            State::Disks { disks, cooldown } => {
                if *cooldown > 0 {
                    *cooldown -= 1;
                    return false;
                }
                *cooldown = self.cfg.fi("interval", 5).max(1) - 1;
                let sample = sysinfo::disks();
                let changed = sample.len() != disks.len()
                    || sample.iter().zip(disks.iter()).any(|(next, prev)| {
                        next.name != prev.name
                            || next.used != prev.used
                            || next.total != prev.total
                    });
                if changed {
                    *disks = sample;
                }
                changed
            }
            State::Notes {
                pending,
                path,
                edit,
                ..
            } => {
                if *pending {
                    *pending = false;
                    save_notes(*edit, path);
                }
                false
            }
            State::Weather {
                seconds,
                fetching,
                dirty,
                data,
                ..
            } => {
                if *dirty {
                    *dirty = false;
                    return true;
                }
                *seconds += 1;
                let interval = self.cfg.fi("intervalMinutes", 30).max(1) * 60;
                if !*fetching && (data.is_none() || *seconds >= interval) {
                    *seconds = 0;
                    *fetching = true;
                    need_fetch = true;
                }
                false
            }
            State::Moon { today } => {
                let k = day_key(&now());
                if *today == k {
                    return false;
                }
                *today = k;
                true
            }
            State::Sun {
                seconds,
                fetching,
                dirty,
                data,
                ..
            } => {
                if *dirty {
                    *dirty = false;
                    return true;
                }
                *seconds += 1;
                let interval = self.cfg.fi("intervalMinutes", 60).max(1) * 60;
                if !*fetching && (data.is_none() || *seconds >= interval) {
                    *seconds = 0;
                    *fetching = true;
                    need_fetch = true;
                }
                false
            }
            State::Radio {
                playing,
                process,
                ..
            } => {
                if *playing {
                    if let Some(child) = process.as_mut() {
                        if child.try_wait().ok().flatten().is_some() {
                            *process = None;
                            *playing = false;
                            return true;
                        }
                    }
                    return true;
                }
                false
            }
            State::None => false,
        };
        if need_fetch {
            if self.cfg.r#type == "sun" {
                spawn_sun_fetch(self);
            } else {
                spawn_fetch(self);
            }
        }
        result
    }

    // ---------- отрисовка ----------
    pub unsafe fn draw(&self, p: &Painter, r: (f32, f32, f32, f32)) {
        match self.cfg.r#type.as_str() {
            "calendar" => self.draw_calendar(p, r),
            "system" => self.draw_system(p, r),
            "gpu" => self.draw_gpu(p, r),
            "disks" => self.draw_disks(p, r),
            "weather" => self.draw_weather(p, r),
            "moon" => self.draw_moon(p, r),
            "sun" => self.draw_sun(p, r),
            "radio" => self.draw_radio(p, r),
            "notes" => self.draw_notes(p, r),
            _ => self.draw_text(p, r),
        }
    }

    fn draw_text(&self, p: &Painter, r: (f32, f32, f32, f32)) {
        let (rx, ry, rw, rh) = r;
        let (main, sub) = match &self.state {
            State::Text { main, sub } => (main.clone(), sub.clone()),
            _ => return,
        };
        let clock = self.cfg.r#type == "clock";
        let main_size = self.cfg.ff("fontSize", if clock { 58.0 } else { 34.0 });
        let sub_size = self.cfg.ff("subFontSize", if clock { 15.0 } else { 17.0 });
        let col_main = self.cfg.color("color", (255, 238, 240, 250));
        let col_sub = self.cfg.color("color2", (255, 150, 158, 178));
        let center = self.cfg.r#type == "clock" || self.cfg.s("align", "left") == "center";

        unsafe {
            let (mw, mh) = p.measure(&main, main_size, true);
            let (_, sh) = p.measure(&sub, sub_size, false);
            let total = mh + 2.0 + sh;
            let y = ry + ((rh - total) / 2.0).max(0.0);

            if center {
                p.text_center(&main, rx, y, rw, main_size, true, to_argb(col_main));
                p.text_center(
                    &sub,
                    rx,
                    y + mh + 2.0,
                    rw,
                    sub_size,
                    false,
                    to_argb(col_sub),
                );
            } else {
                let _ = mw;
                p.text(&main, rx, y, main_size, true, to_argb(col_main));
                p.text(&sub, rx, y + mh + 2.0, sub_size, false, to_argb(col_sub));
            }
        }
    }

    fn draw_calendar(&self, p: &Painter, r: (f32, f32, f32, f32)) {
        let (rx, ry, rw, rh) = r;
        let st = now();
        let title_size = self.cfg.ff("titleSize", 17.0);
        let day_size = self.cfg.ff("daySize", 14.0);
        let head_size = self.cfg.ff("headSize", 11.0);
        let col_title = to_argb(self.cfg.color("color", (255, 238, 240, 250)));
        let col_day = to_argb(self.cfg.color("color2", (255, 205, 210, 225)));
        let col_weekend = to_argb(self.cfg.color("colorWeekend", (255, 255, 150, 160)));
        let col_head = to_argb(self.cfg.color("colorHead", (255, 140, 148, 168)));
        let accent = to_argb(self.cfg.color("accent", (255, 90, 140, 255)));

        unsafe {
            let title = format!(
                "{} {}",
                MONTHS_NOM[(st.wMonth as usize - 1).min(11)],
                st.wYear
            );
            p.text(&title, rx, ry, title_size, true, col_title);

            let head_y = ry + title_size + 10.0;
            let cell_w = rw / 7.0;
            let week_h = head_size + 8.0;
            let grid_top = head_y + week_h;

            for i in 0..7 {
                p.text_center(
                    WEEKDAYS_SHORT[i],
                    rx + i as f32 * cell_w,
                    head_y,
                    cell_w,
                    head_size,
                    true,
                    col_head,
                );
            }

            let rows = 6.0f32;
            let row_h = ((rh - (grid_top - ry)) / rows).max(18.0);

            // день недели первого числа: 0 = понедельник
            let dow_first = first_weekday_of_month(st.wYear, st.wMonth);
            let days_in_month = days_in_month(st.wYear, st.wMonth);

            for d in 1..=days_in_month {
                let idx = dow_first + d - 1;
                let col = idx % 7;
                let row = idx / 7;
                if row as f32 >= rows {
                    break;
                }
                let x = rx + col as f32 * cell_w;
                let y = grid_top + row as f32 * row_h;
                let is_today = d == st.wDay as usize;
                let weekend = col >= 5;

                if is_today {
                    p.fill_round_rect(
                        x + 1.0,
                        y + 1.0,
                        cell_w - 6.0,
                        row_h - 4.0,
                        8.0,
                        argb(230, 90, 140, 255),
                    );
                }
                let _ = accent;
                let color = if is_today {
                    argb(255, 255, 255, 255)
                } else if weekend {
                    col_weekend
                } else {
                    col_day
                };
                let text = d.to_string();
                let (tw, th) = p.measure(&text, day_size, false);
                p.text(
                    &text,
                    x + ((cell_w - 6.0) - tw) / 2.0 + 1.0,
                    y + (row_h - th) / 2.0,
                    day_size,
                    false,
                    color,
                );
            }
        }
    }

    fn draw_system(&self, p: &Painter, r: (f32, f32, f32, f32)) {
        let (rx, ry, rw, rh) = r;
        let (cpu, ram, used, total) = match &self.state {
            State::System {
                cpu,
                ram,
                used,
                total,
                ..
            } => (*cpu, *ram, *used, *total),
            _ => return,
        };
        let col_label = to_argb(self.cfg.color("color2", (255, 150, 158, 178)));
        let col_value = to_argb(self.cfg.color("color", (255, 238, 240, 250)));
        let track = to_argb(self.cfg.color("colorTrack", (255, 45, 52, 68)));
        let block_h = rh / 2.0;

        unsafe {
            let ram_sub = if total == 0 {
                format!("{ram}%")
            } else {
                format!(
                    "{:.1} / {:.1} ГБ",
                    used as f64 / 1073741824.0,
                    total as f64 / 1073741824.0
                )
            };
            block(
                p,
                rx,
                ry,
                rw,
                block_h,
                "ЦП",
                &format!("{cpu}%"),
                cpu,
                &format!("{cpu}% загрузки"),
                col_label,
                col_value,
                track,
            );
            block(
                p,
                rx,
                ry + block_h,
                rw,
                block_h,
                "ОЗУ",
                &format!("{ram}%"),
                ram,
                &ram_sub,
                col_label,
                col_value,
                track,
            );
        }
    }

    fn draw_gpu(&self, p: &Painter, r: (f32, f32, f32, f32)) {
        let (rx, ry, rw, rh) = r;
        let (utilization, memory_used, memory_total, available) = match &self.state {
            State::Gpu {
                utilization,
                memory_used,
                memory_total,
                available,
                ..
            } => (*utilization, *memory_used, *memory_total, *available),
            _ => return,
        };
        let col_label = to_argb(self.cfg.color("color2", (255, 150, 158, 178)));
        let col_value = to_argb(self.cfg.color("color", (255, 238, 240, 250)));
        let track = to_argb(self.cfg.color("colorTrack", (255, 45, 52, 68)));
        let block_h = rh / 2.0;

        unsafe {
            if !available {
                p.text("GPU", rx, ry + 2.0, 13.0, true, col_label);
                p.text_right("н/д", rx, ry + 2.0, rw, 13.0, true, col_value);
                p.text("Счётчики недоступны", rx, ry + 37.0, 13.0, false, col_label);
                p.text("Память GPU", rx, ry + block_h + 2.0, 13.0, true, col_label);
                p.text_right("н/д", rx, ry + block_h + 2.0, rw, 13.0, true, col_value);
                return;
            }
            let memory_percent = if memory_total == 0 {
                0
            } else {
                (100 * memory_used / memory_total).min(100) as i32
            };
            let memory_text = if memory_total == 0 {
                format!("{:.1} ГБ", memory_used as f64 / 1073741824.0)
            } else {
                format!(
                    "{:.1} / {:.1} ГБ",
                    memory_used as f64 / 1073741824.0,
                    memory_total as f64 / 1073741824.0
                )
            };
            let memory_percent_text = if memory_total == 0 {
                "н/д".to_string()
            } else {
                format!("{memory_percent}%")
            };
            block(
                p,
                rx,
                ry,
                rw,
                block_h,
                "GPU",
                &format!("{utilization}%"),
                utilization,
                &format!("{utilization}% загрузки"),
                col_label,
                col_value,
                track,
            );
            block(
                p,
                rx,
                ry + block_h,
                rw,
                block_h,
                "Память GPU",
                &memory_percent_text,
                memory_percent,
                &memory_text,
                col_label,
                col_value,
                track,
            );
        }
    }

    fn draw_disks(&self, p: &Painter, r: (f32, f32, f32, f32)) {
        let (rx, ry, rw, rh) = r;
        let disks = match &self.state {
            State::Disks { disks, .. } => disks,
            _ => return,
        };
        let col_label = to_argb(self.cfg.color("color2", (255, 150, 158, 178)));
        let col_value = to_argb(self.cfg.color("color", (255, 238, 240, 250)));
        let track = to_argb(self.cfg.color("colorTrack", (255, 45, 52, 68)));

        if disks.is_empty() {
            unsafe {
                p.text("Диски", rx, ry + 2.0, 13.0, true, col_label);
                p.text("Нет доступных дисков", rx, ry + 30.0, 13.0, false, col_label);
            }
            return;
        }

        let row_h = (rh / disks.len() as f32).clamp(14.0, 52.0);
        let bar_h = if row_h < 28.0 { 6.0 } else { 8.0 };
        let font = if row_h < 28.0 { 10.0 } else { 13.0 };
        unsafe {
            for (index, disk) in disks.iter().enumerate() {
                let y = ry + index as f32 * row_h;
                let pct = if disk.total == 0 {
                    0
                } else {
                    ((disk.used as f64 / disk.total as f64) * 100.0).round() as i32
                };
                let used = format_disk_size(disk.used);
                let total = format_disk_size(disk.total);
                p.text(&disk.name, rx, y + 1.0, font, true, col_label);
                p.text_right(
                    &format!("{used} / {total}"),
                    rx,
                    y + 1.0,
                    rw,
                    font,
                    true,
                    col_value,
                );

                let bar_y = y + if row_h < 28.0 { 9.0 } else { 17.0 };
                p.fill_round_rect(rx, bar_y + 1.0, rw, bar_h, bar_h / 2.0, argb(125, 8, 12, 20));
                p.fill_round_rect(rx, bar_y, rw, bar_h, bar_h / 2.0, track);
                p.fill_round_rect(
                    rx + 1.0,
                    bar_y + 1.0,
                    (rw - 2.0).max(0.0),
                    (bar_h * 0.25).max(1.0),
                    1.0,
                    argb(28, 255, 255, 255),
                );
                let frac = pct.clamp(0, 100) as f32 / 100.0;
                if frac > 0.02 {
                    let color = if pct < 60 {
                        argb(255, 90, 200, 140)
                    } else if pct < 85 {
                        argb(255, 245, 190, 80)
                    } else {
                        argb(255, 245, 100, 110)
                    };
                    p.fill_round_rect(
                        rx,
                        bar_y,
                        rw * frac,
                        bar_h,
                        bar_h / 2.0,
                        color,
                    );
                    p.fill_round_rect(
                        rx + 1.0,
                        bar_y + 1.0,
                        (rw * frac - 2.0).max(0.0),
                        (bar_h * 0.30).max(1.0),
                        1.0,
                        argb(100, 255, 255, 255),
                    );
                    if rw * frac > bar_h + 6.0 {
                        p.fill_ellipse(
                            rx + rw * frac - bar_h * 0.72,
                            bar_y - bar_h * 0.12,
                            bar_h * 1.25,
                            bar_h * 1.25,
                            argb(42, 255, 255, 255),
                        );
                        p.fill_ellipse(
                            rx + rw * frac - bar_h * 0.42,
                            bar_y + bar_h * 0.18,
                            bar_h * 0.64,
                            bar_h * 0.64,
                            argb(220, 255, 255, 255),
                        );
                    }
                }
            }
        }
    }

    fn draw_moon(&self, p: &Painter, r: (f32, f32, f32, f32)) {
        let (rx, ry, rw, rh) = r;
        let st = now();
        let jd = gregorian_julian_day(st.wYear as i32, st.wMonth as i32, st.wDay as i32)
            + (st.wHour as f64 - 12.0 + st.wMinute as f64 / 60.0) / 24.0;
        let synodic = 29.53058867;
        let known_new_moon = gregorian_julian_day(2000, 1, 6) + 18.14 / 24.0;
        let age = ((jd - known_new_moon) % synodic + synodic) % synodic;
        let fraction = age / synodic;

        let name = moon_phase_name(fraction);
        let next_fraction = moon_next_phase(fraction);
        let next_name = if next_fraction >= 1.0 {
            "Новолуние"
        } else {
            match next_fraction {
                x if x < 0.375 => "Первая четверть",
                x if x < 0.625 => "Полнолуние",
                _ => "Последняя четверть",
            }
        };
        let mut delta = (next_fraction - fraction) * synodic;
        if delta < 0.0 { delta += synodic; }

        let col_main = to_argb(self.cfg.color("color", (255, 238, 240, 250)));
        let col_sub = to_argb(self.cfg.color("colorSub", (255, 175, 182, 200)));
        let col_muted = to_argb(self.cfg.color("colorMuted", (255, 120, 128, 148)));
        let moon = argb(255, 238, 235, 205);
        let shadow = to_argb(self.cfg.color("editorBg", (255, 23, 28, 40)));

        let cx = rx + 38.0;
        let cy = ry + 48.0;
        unsafe {
            p.fill_ellipse(cx - 28.0, cy - 28.0, 56.0, 56.0, shadow);
            p.fill_ellipse(cx - 26.0, cy - 26.0, 52.0, 52.0, moon);

            let crater = argb(255, 205, 203, 178);
            p.fill_ellipse(cx - 9.0, cy - 13.0, 8.0, 7.0, crater);
            p.fill_ellipse(cx + 8.0, cy + 3.0, 7.0, 6.0, crater);
            p.fill_ellipse(cx - 1.0, cy + 12.0, 5.0, 4.0, crater);

            let phase_angle = 2.0 * std::f32::consts::PI * fraction as f32;
            let boundary = phase_angle.cos();
            for row in 0..52 {
                let sy = row as f32 - 26.0;
                let normalized_y = sy / 26.0;
                let disk_width = (1.0 - normalized_y * normalized_y).max(0.0).sqrt();
                let terminator = boundary * disk_width * 26.0;
                if fraction < 0.5 {
                    p.fill_rect(cx - 26.0, cy - 26.0 + row as f32, (cx + terminator) - (cx - 26.0), 1.0, shadow);
                } else {
                    p.fill_rect(cx + terminator, cy - 26.0 + row as f32, cx + 26.0 - (cx + terminator), 1.0, shadow);
                }
            }

            p.text(name, rx + 78.0, ry + 20.0, 17.0, true, col_main);
            p.text(
                &format!("Освещение {:.0}%  •  {age:.1} сут.", fraction_of_illumination(fraction) * 100.0),
                rx + 78.0,
                ry + 47.0,
                10.5,
                false,
                col_sub,
            );
            p.text(
                &format!("Следующее: {} • через {:.0} дн.", next_name, delta.round()),
                rx,
                ry + rh - 24.0,
                11.0,
                true,
                col_muted,
            );
        }
        let _ = rw;
    }

    fn draw_sun(&self, p: &Painter, r: (f32, f32, f32, f32)) {
        let (rx, ry, rw, rh) = r;
        let col_city = to_argb(self.cfg.color("color2", (255, 150, 158, 178)));
        let col_main = to_argb(self.cfg.color("color", (255, 238, 240, 250)));
        let col_sub = to_argb(self.cfg.color("colorSub", (255, 175, 182, 200)));
        let col_muted = to_argb(self.cfg.color("colorMuted", (255, 120, 128, 148)));
        let city = match &self.state {
            State::Sun { data, .. } => data.as_ref().map(|d| d.city.clone()).unwrap_or_else(|| self.cfg.s("city", "Москва")),
            _ => self.cfg.s("city", "Москва"),
        };
        unsafe {
            p.text(&city, rx, ry, 13.0, true, col_city);

            match &self.state {
                State::Sun { data: Some(d), .. } => {
                    let sun = argb(255, 255, 193, 82);
                    p.fill_ellipse(rx + 12.0, ry + 34.0, 38.0, 38.0, sun);
                    p.text("Восход", rx + 62.0, ry + 28.0, 12.0, false, col_sub);
                    p.text(&d.sunrise, rx + 62.0, ry + 43.0, 24.0, true, col_main);
                    p.text("Закат", rx + 62.0, ry + 76.0, 12.0, false, col_sub);
                    p.text(&d.sunset, rx + 62.0, ry + 91.0, 24.0, true, col_main);
                    p.text("местное время", rx, ry + rh - 16.0, 11.0, false, col_muted);
                }
                State::Sun { error, .. } => {
                    p.text(error.as_deref().unwrap_or("Загрузка…"), rx, ry + 38.0, 15.0, false, col_sub);
                    p.text(&format!("обновлено {}", time_hm()), rx, ry + rh - 16.0, 11.0, false, col_muted);
                }
                _ => {}
            }
        }
        let _ = rw;
    }

    fn draw_weather(&self, p: &Painter, r: (f32, f32, f32, f32)) {
        let (rx, ry, _rw, rh) = r;
        let layout_scale = (rh / 140.0).clamp(0.55, 1.0);
        let (data, error) = match &self.state {
            State::Weather { data, error, .. } => (data.clone(), error.clone()),
            _ => return,
        };
        let col_city = to_argb(self.cfg.color("color2", (255, 150, 158, 178)));
        let col_main = to_argb(self.cfg.color("color", (255, 238, 240, 250)));
        let col_sub = to_argb(self.cfg.color("colorSub", (255, 175, 182, 200)));
        let col_muted = to_argb(self.cfg.color("colorMuted", (255, 120, 128, 148)));

        let city = data
            .as_ref()
            .map(|d| d.city.clone())
            .unwrap_or_else(|| self.cfg.s("city", "Москва"));

        unsafe {
            p.text(&city, rx, ry, 13.0, true, col_city);

            let d = match data {
                Some(d) => d,
                None => {
                    p.text(
                        error.as_deref().unwrap_or("Загрузка…"),
                        rx,
                        ry + 34.0,
                        15.0,
                        false,
                        col_sub,
                    );
                    p.text(
                        &format!("обновлено {}", time_hm()),
                        rx,
                        rh + ry - 14.0 * layout_scale,
                        11.0,
                        false,
                        col_muted,
                    );
                    return;
                }
            };

            weather::draw_icon(
                p,
                rx,
                ry + 26.0 * layout_scale,
                44.0 * layout_scale,
                d.code,
            );
            p.text(
                &format!("{}°", d.temp.round() as i32),
                rx + 54.0,
                ry + 20.0 * layout_scale,
                self.cfg.ff("fontSize", 46.0),
                true,
                col_main,
            );
            p.text(
                weather::describe(d.code),
                rx,
                ry + 76.0 * layout_scale,
                15.0,
                false,
                col_sub,
            );
            let details = format!(
                "Ощущ. {}° · Ветер {} м/с · Влажность {}%",
                d.feels.round() as i32,
                d.wind.round() as i32,
                d.humidity.round() as i32
            );
            p.text(
                &details,
                rx,
                ry + rh - 44.0 * layout_scale,
                12.0,
                false,
                col_city,
            );
            p.text(
                &format!("обновлено {}", d.updated),
                rx,
                ry + rh - 14.0 * layout_scale,
                11.0,
                false,
                col_muted,
            );
        }
    }

    fn draw_radio(&self, p: &Painter, r: (f32, f32, f32, f32)) {
        let (rx, ry, rw, rh) = r;
        let col_title = to_argb(self.cfg.color("titleColor", (255, 150, 158, 178)));
        let col_main = to_argb(self.cfg.color("color", (255, 238, 240, 250)));
        let col_sub = to_argb(self.cfg.color("colorSub", (255, 175, 182, 200)));
        let accent = to_argb(self.cfg.color("accent", (255, 90, 140, 255)));
        let compact = rh < 100.0;

        let (station, playing, track) = match &self.state {
            State::Radio {
                station,
                playing,
                track,
                ..
            } => (*station, *playing, track.clone()),
            _ => (0, false, Arc::new(Mutex::new(String::new()))),
        };
        let station_name = RADIO_STATIONS[station].0;
        let track_name = track
            .lock()
            .unwrap()
            .clone();
        let track_name = if track_name.trim().is_empty() {
            "Название трека не получено".to_string()
        } else {
            track_name
        };

        unsafe {
            p.text("ОНЛАЙН РАДИО", rx, ry, if compact { 10.0 } else { 12.0 }, true, col_title);
            p.text(
                station_name,
                rx,
                ry + if compact { 20.0 } else { 30.0 },
                if compact { 17.0 } else { 22.0 },
                true,
                col_main,
            );
            if !compact {
                p.text(
                    if playing { "Воспроизведение" } else { "Нажмите для запуска" },
                    rx,
                    ry + 58.0,
                    12.0,
                    false,
                    col_sub,
                );
            }
            let button_size = if compact { 28.0 } else { 42.0 };
            let button_y = ry + rh - button_size - (if compact { 4.0 } else { 6.0 });
            let icon_scale = if compact { 0.78 } else { 1.0 };
            p.fill_ellipse(rx, button_y, button_size, button_size, argb(255, 32, 38, 52));
            p.fill_ellipse(
                rx + 3.0 * icon_scale,
                button_y + 3.0 * icon_scale,
                button_size - 6.0 * icon_scale,
                button_size - 6.0 * icon_scale,
                accent,
            );
            if playing {
                p.fill_round_rect(rx + 14.0 * icon_scale, button_y + 13.0 * icon_scale, 5.0 * icon_scale, 16.0 * icon_scale, 2.5 * icon_scale, col_main);
                p.fill_round_rect(rx + 23.0 * icon_scale, button_y + 13.0 * icon_scale, 5.0 * icon_scale, 16.0 * icon_scale, 2.5 * icon_scale, col_main);
            } else {
                p.line(rx + 16.0 * icon_scale, button_y + 12.0 * icon_scale, rx + 16.0 * icon_scale, button_y + 30.0 * icon_scale, 3.0 * icon_scale, col_main);
                p.line(rx + 16.0 * icon_scale, button_y + 12.0 * icon_scale, rx + 31.0 * icon_scale, button_y + 21.0 * icon_scale, 3.0 * icon_scale, col_main);
                p.line(rx + 31.0 * icon_scale, button_y + 21.0 * icon_scale, rx + 16.0 * icon_scale, button_y + 30.0 * icon_scale, 3.0 * icon_scale, col_main);
            }
            let track_x = rx + button_size + 8.0;
            let track_width = (rw - button_size - 8.0).max(20.0);
            let track_size = if compact { 10.0 } else { 12.0 };
            let track_name = fit_text(p, &track_name, track_width, track_size, false);
            p.text(&track_name, track_x, button_y + (button_size - track_size) / 2.0, track_size, false, col_sub);
        }
        let _ = rw;
    }

    fn draw_notes(&self, p: &Painter, r: (f32, f32, f32, f32)) {
        let (rx, ry, _, _) = r;
        let col = to_argb(self.cfg.color("titleColor", (255, 140, 148, 168)));
        unsafe {
            p.text("ЗАМЕТКИ", rx, ry + 2.0, 12.0, true, col);
        }
    }
}

unsafe fn block(
    p: &Painter,
    x: f32,
    y: f32,
    w: f32,
    _h: f32,
    label: &str,
    right: &str,
    pct: i32,
    sub: &str,
    col_label: u32,
    col_value: u32,
    track: u32,
) {
    p.text(label, x, y + 2.0, 13.0, true, col_label);
    p.text_right(right, x, y + 2.0, w, 13.0, true, col_value);

    let bar_y = y + 24.0;
    p.fill_round_rect(x, bar_y, w, 7.0, 4.0, track);
    let frac = (pct.clamp(0, 100) as f32) / 100.0;
    if frac > 0.02 {
        let color = if pct < 60 {
            argb(255, 90, 200, 140)
        } else if pct < 85 {
            argb(255, 245, 190, 80)
        } else {
            argb(255, 245, 100, 110)
        };
        p.fill_round_rect(x, bar_y, w * frac, 7.0, 4.0, color);
    }
    p.text(sub, x, y + 37.0, 13.0, false, col_label);
}

fn format_disk_size(bytes: u64) -> String {
    const GIB: f64 = 1073741824.0;
    let gib = bytes as f64 / GIB;
    if gib >= 1024.0 {
        format!("{:.1} ТБ", gib / 1024.0)
    } else if gib >= 10.0 {
        format!("{:.0} ГБ", gib)
    } else {
        format!("{:.1} ГБ", gib)
    }
}

unsafe fn fit_text(
    p: &Painter,
    text: &str,
    width: f32,
    size: f32,
    bold: bool,
) -> String {
    if p.measure(text, size, bold).0 <= width {
        return text.to_string();
    }
    let ellipsis = "…";
    let ellipsis_width = p.measure(ellipsis, size, bold).0;
    let mut result = String::new();
    for character in text.chars() {
        let mut candidate = result.clone();
        candidate.push(character);
        candidate.push_str(ellipsis);
        if p.measure(&candidate, size, bold).0 > width - ellipsis_width {
            break;
        }
        result.push(character);
    }
    if result.is_empty() {
        ellipsis.to_string()
    } else {
        format!("{result}{ellipsis}")
    }
}

fn to_argb(c: (u8, u8, u8, u8)) -> u32 {
    argb(c.0, c.1, c.2, c.3)
}

fn defaults_for(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "date" => ("d MMMM yyyy", "dddd"),
        _ => ("HH:mm", "dddd, d MMMM"),
    }
}

fn days_in_month(y: u16, m: u16) -> usize {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// День недели первого числа месяца, 0 = понедельник (алгоритм Сакамото).
fn first_weekday_of_month(y: u16, m: u16) -> usize {
    static T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let mut yy = y as i32;
    let mm = m as i32;
    if mm < 3 {
        yy -= 1;
    }
    // 0 = воскресенье
    let dow = (yy + yy / 4 - yy / 100 + yy / 400 + T[(mm - 1) as usize] + 1) % 7;
    ((dow + 6) % 7) as usize // 0 = понедельник
}

fn save_notes(edit: HWND, path: &PathBuf) {
    unsafe {
        let len = GetWindowTextLengthW(edit);
        let mut buf = vec![0u16; len as usize + 1];
        GetWindowTextW(edit, buf.as_mut_ptr(), buf.len() as i32);
        let text = wide_to_string(buf.as_ptr());
        if let Err(e) = fs::write(path, text) {
            config::log(&format!("notes save: {e}"));
        }
    }
}

pub fn spawn_sun_fetch(w: &Widget) {
    let city = w.cfg.s("city", "Москва");
    let lat = w.cfg.settings.get("latitude").and_then(|v| v.parse::<f64>().ok());
    let lon = w.cfg.settings.get("longitude").and_then(|v| v.parse::<f64>().ok());
    let need_geo = lat.is_none() || lon.is_none() || w.cfg.s("coordsCity", "") != city;
    let (lat, lon) = if need_geo { (None, None) } else { (lat, lon) };
    let hwnd = w.hwnd;
    std::thread::spawn(move || {
        let res: SunFetchResult = weather::fetch_sun(&city, lat, lon);
        unsafe {
            PostMessageW(hwnd, WM_WEATHER, 0, Box::into_raw(Box::new(res)) as LPARAM);
        }
    });
}

/// Запуск фоновой загрузки погоды; результат придёт в WM_WEATHER.
pub fn spawn_fetch(w: &Widget) {
    let city = w.cfg.s("city", "Москва");
    let lat = w
        .cfg
        .settings
        .get("latitude")
        .and_then(|v| v.parse::<f64>().ok());
    let lon = w
        .cfg
        .settings
        .get("longitude")
        .and_then(|v| v.parse::<f64>().ok());
    let need_geo = lat.is_none() || lon.is_none() || w.cfg.s("coordsCity", "") != city;
    let (lat, lon) = if need_geo { (None, None) } else { (lat, lon) };
    let hwnd = w.hwnd;
    std::thread::spawn(move || {
        let res: FetchResult = weather::fetch(&city, lat, lon);
        unsafe {
            PostMessageW(hwnd, WM_WEATHER, 0, Box::into_raw(Box::new(res)) as LPARAM);
        }
    });
}
