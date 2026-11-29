//! Конфигурация виджетов: модель, загрузка/сохранение, дефолты.
use crate::win::GetTickCount64;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

pub const STANDARD_WIDTH: i32 = 270;
pub const THEMES: [(&str, &str); 5] = [
    ("midnight", "Полночь"),
    ("ocean", "Океан"),
    ("amethyst", "Аметист"),
    ("forest", "Лес"),
    ("sunset", "Закат"),
];

fn def_theme() -> String {
    "midnight".into()
}

fn def_display_mode() -> String {
    "normal".into()
}

pub fn normalize_display_mode(mode: &str) -> &str {
    let _ = mode;
    "normal"
}

pub fn normalize_theme(theme: &str) -> &str {
    THEMES
        .iter()
        .find(|(id, _)| *id == theme)
        .map(|(id, _)| *id)
        .unwrap_or("midnight")
}

fn def_type() -> String {
    "clock".into()
}
fn def_w() -> i32 {
    STANDARD_WIDTH
}
fn def_h() -> i32 {
    120
}
fn def_opacity() -> f64 {
    0.93
}
fn def_true() -> bool {
    true
}
fn def_radius() -> i32 {
    12
}
fn def_bg() -> String {
    "#F0171C28".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetConfig {
    #[serde(default)]
    pub id: String,
    #[serde(default = "def_type")]
    pub r#type: String,
    #[serde(default)]
    pub x: i32,
    #[serde(default)]
    pub y: i32,
    #[serde(default = "def_w")]
    pub width: i32,
    #[serde(default = "def_h")]
    pub height: i32,
    #[serde(default = "def_opacity")]
    pub opacity: f64,
    #[serde(default = "def_true")]
    pub always_on_top: bool,
    #[serde(default)]
    pub click_through: bool,
    #[serde(default)]
    pub lock_move: bool,
    #[serde(default = "def_radius")]
    pub round_radius: i32,
    #[serde(default = "def_bg")]
    pub background: String,
    #[serde(default)]
    pub settings: HashMap<String, String>,
    #[serde(skip)]
    pub theme: String,
}

impl Default for WidgetConfig {
    fn default() -> Self {
        WidgetConfig {
            id: String::new(),
            r#type: def_type(),
            x: 60,
            y: 60,
            width: STANDARD_WIDTH,
            height: 120,
            opacity: 0.93,
            always_on_top: true,
            click_through: false,
            lock_move: false,
            round_radius: 12,
            background: def_bg(),
            settings: HashMap::new(),
            theme: String::new(),
        }
    }
}

impl WidgetConfig {
    pub fn s(&self, key: &str, def: &str) -> String {
        self.settings
            .get(key)
            .filter(|v| !v.is_empty())
            .cloned()
            .unwrap_or_else(|| def.to_string())
    }

    pub fn fi(&self, key: &str, def: i32) -> i32 {
        self.settings
            .get(key)
            .and_then(|v| v.parse().ok())
            .unwrap_or(def)
    }

    pub fn ff(&self, key: &str, def: f32) -> f32 {
        self.settings
            .get(key)
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(def)
    }

    pub fn set(&mut self, key: &str, value: String) {
        self.settings.insert(key.to_string(), value);
    }

    /// Цвет из настройки в формате (a, r, g, b).
    pub fn color(&self, key: &str, def: (u8, u8, u8, u8)) -> (u8, u8, u8, u8) {
        match self.settings.get(key) {
            Some(v) => crate::win::parse_color(v, def),
            None => theme_color(&self.theme, key, def),
        }
    }

    /// Цвет-ключ прозрачности: на один RGB-шаг от цвета панели,
    /// чтобы сглаженный край не отличался от панели.
    pub fn color_key(&self) -> (u8, u8, u8) {
        let (_, r, g, b) = background_rgba(self);
        let r = if r == 255 { 254 } else { r + 1 };
        (r, g, b)
    }
}

pub fn theme_color(theme: &str, key: &str, fallback: (u8, u8, u8, u8)) -> (u8, u8, u8, u8) {
    let colors = match normalize_theme(theme) {
        "ocean" => [
            (240, 18, 33, 42),
            (255, 18, 33, 42),
            (255, 230, 248, 250),
            (255, 132, 188, 195),
            (255, 185, 215, 218),
            (255, 130, 165, 170),
            (255, 77, 205, 190),
            (255, 255, 150, 135),
            (255, 110, 165, 170),
            (255, 39, 68, 75),
        ],
        "amethyst" => [
            (240, 32, 26, 45),
            (255, 32, 26, 45),
            (255, 246, 239, 255),
            (255, 182, 163, 205),
            (255, 207, 190, 224),
            (255, 151, 132, 173),
            (255, 183, 132, 255),
            (255, 255, 160, 194),
            (255, 155, 137, 177),
            (255, 68, 54, 84),
        ],
        "forest" => [
            (240, 22, 35, 30),
            (255, 22, 35, 30),
            (255, 237, 247, 238),
            (255, 157, 184, 162),
            (255, 192, 213, 194),
            (255, 125, 154, 132),
            (255, 112, 207, 151),
            (255, 246, 166, 145),
            (255, 136, 166, 143),
            (255, 43, 66, 53),
        ],
        "sunset" => [
            (240, 43, 30, 27),
            (255, 43, 30, 27),
            (255, 255, 243, 232),
            (255, 208, 174, 157),
            (255, 226, 198, 180),
            (255, 167, 132, 117),
            (255, 255, 164, 99),
            (255, 255, 137, 145),
            (255, 176, 139, 120),
            (255, 77, 52, 44),
        ],
        _ => [
            (240, 23, 28, 40),
            (255, 23, 28, 40),
            (255, 238, 240, 250),
            (255, 150, 158, 178),
            (255, 175, 182, 200),
            (255, 120, 128, 148),
            (255, 90, 140, 255),
            (255, 255, 150, 160),
            (255, 140, 148, 168),
            (255, 45, 52, 68),
        ],
    };
    match key {
        "background" => colors[0],
        "editorBg" => colors[1],
        "color" => colors[2],
        "color2" | "titleColor" => colors[3],
        "colorSub" => colors[4],
        "colorMuted" => colors[5],
        "accent" => colors[6],
        "colorWeekend" => colors[7],
        "colorHead" => colors[8],
        "colorTrack" => colors[9],
        _ => fallback,
    }
}

fn parse_bg(s: &str) -> (u8, u8, u8, u8) {
    crate::win::parse_color(s, (255, 23, 28, 40))
}

pub fn background_rgba(cfg: &WidgetConfig) -> (u8, u8, u8, u8) {
    if cfg.background.eq_ignore_ascii_case("#F0171C28") {
        return theme_color(&cfg.theme, "background", parse_bg(&cfg.background));
    }
    parse_bg(&cfg.background)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RootConfig {
    #[serde(default = "def_theme")]
    pub theme: String,
    #[serde(default = "def_display_mode")]
    pub display_mode: String,
    #[serde(default = "def_true")]
    pub always_on_top: bool,
    #[serde(default)]
    pub click_through: bool,
    #[serde(default)]
    pub widgets: Vec<WidgetConfig>,
}

impl Default for RootConfig {
    fn default() -> Self {
        Self {
            theme: def_theme(),
            display_mode: def_display_mode(),
            always_on_top: true,
            click_through: false,
            widgets: Vec::new(),
        }
    }
}

// ---------- пути ----------
pub fn root() -> PathBuf {
    if let Ok(executable) = std::env::current_exe() {
        if let Some(directory) = executable.parent() {
            let local_config = directory.join("config.json");
            if local_config.is_file() {
                return directory.to_path_buf();
            }
        }
    }
    std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("NeoWidget")
}

pub fn config_path() -> PathBuf {
    root().join("config.json")
}

pub fn notes_dir() -> PathBuf {
    root().join("notes")
}

pub fn log_path() -> PathBuf {
    root().join("error.log")
}

pub fn ensure_dirs() {
    let _ = fs::create_dir_all(root());
    let _ = fs::create_dir_all(notes_dir());
}

pub fn log(msg: &str) {
    ensure_dirs();
    use std::io::Write;
    if let Ok(mut f) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path())
    {
        let _ = writeln!(f, "[{}] {}", chrono_like_now(), msg);
    }
}

/// "2026-11-28 12:00:00" без внешних зависимостей.
fn chrono_like_now() -> String {
    unsafe {
        let mut st = crate::win::SYSTEMTIME::default();
        crate::win::GetLocalTime(&mut st);
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
        )
    }
}

// ---------- загрузка/сохранение ----------
pub fn load() -> RootConfig {
    ensure_dirs();
    if let Ok(text) = fs::read_to_string(config_path()) {
        match serde_json::from_str::<RootConfig>(&text) {
            Ok(mut cfg) if !cfg.widgets.is_empty() => {
                let theme = normalize_theme(&cfg.theme).to_string();
                let mut changed = cfg.theme != theme;
                cfg.theme = theme;
                let old_scale = match cfg.display_mode.as_str() {
                    "compact" => 0.82,
                    "ultraCompact" => 0.64,
                    _ => 1.0,
                };
                let display_mode = normalize_display_mode(&cfg.display_mode).to_string();
                changed |= cfg.display_mode != display_mode;
                cfg.display_mode = display_mode;
                if old_scale != 1.0 {
                    for widget in &mut cfg.widgets {
                        widget.height =
                            ((widget.height as f32 / old_scale).round() as i32).max(90);
                    }
                    changed = true;
                }
                for widget in &mut cfg.widgets {
                    widget.theme = cfg.theme.clone();
                }
                changed |= migrate_compact_defaults(&mut cfg);
                if changed {
                    save(&cfg);
                }
                return cfg;
            }
            Ok(_) => {}
            Err(e) => log(&format!("config parse: {e}")),
        }
    }
    let fresh = starter_config();
    save(&fresh);
    fresh
}

fn migrate_compact_defaults(cfg: &mut RootConfig) -> bool {
    let mut changed = false;
    for widget in &mut cfg.widgets {
        let sizes = match widget.r#type.as_str() {
            "clock" => Some(((300, 150), (STANDARD_WIDTH, 120))),
            "date" => Some(((320, 128), (STANDARD_WIDTH, 100))),
            "calendar" => Some(((300, 320), (STANDARD_WIDTH, 292))),
            "system" | "gpu" => Some(((300, 168), (STANDARD_WIDTH, 148))),
            "disks" => Some(((300, 240), (STANDARD_WIDTH, 220))),
            "notes" => Some(((330, 360), (STANDARD_WIDTH, 320))),
            "weather" => Some(((300, 180), (STANDARD_WIDTH, 160))),
            "moon" | "sun" => Some(((300, 180), (STANDARD_WIDTH, 160))),
            _ => None,
        };
        if let Some((old, new)) = sizes {
            if (widget.width, widget.height) == old {
                widget.height = new.1;
                if widget.round_radius == 16 {
                    widget.round_radius = 12;
                }
                match widget.r#type.as_str() {
                    "clock" => {
                        if widget.s("fontSize", "") == "58" {
                            widget.set("fontSize", "46".into());
                        }
                        if widget.s("subFontSize", "") == "15" {
                            widget.set("subFontSize", "14".into());
                        }
                    }
                    "date" => {
                        if widget.s("fontSize", "") == "34" {
                            widget.set("fontSize", "29".into());
                        }
                        if widget.s("subFontSize", "") == "17" {
                            widget.set("subFontSize", "14".into());
                        }
                    }
                    _ => {}
                }
                changed = true;
            }
        }
    }
    changed
}

pub fn save(cfg: &RootConfig) {
    ensure_dirs();
    match serde_json::to_string_pretty(cfg) {
        Ok(text) => {
            if let Err(e) = fs::write(config_path(), text) {
                log(&format!("config save: {e}"));
            }
        }
        Err(e) => log(&format!("config serialize: {e}")),
    }
}

// ---------- дефолты ----------
fn new_id(kind: &str) -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{kind}-{:x}{:x}", unsafe { GetTickCount64() } & 0xffff, n)
}

/// Стартовый набор при первом запуске: колонка у правого края.
pub fn starter_config() -> RootConfig {
    let mut list = vec![
        create_default("clock"),
        create_default("system"),
        create_default("disks"),
        create_default("weather"),
        create_default("moon"),
        create_default("sun"),
        create_default("notes"),
    ];

    // раскладка колонкой с отступами
    let (wx, wy, ww, wh) = work_area();
    let max_w = list.iter().map(|c| c.width).max().unwrap_or(300);
    let mut x = wx + ww - max_w - 60;
    let mut y = wy + 60;
    for c in list.iter_mut() {
        if y + c.height > wy + wh - 10 {
            // не влезает по вертикали — новый столбец
            x -= max_w + 24;
            y = wy + 60;
        }
        c.x = x;
        c.y = y;
        y += c.height + 20;
    }

    RootConfig {
        theme: def_theme(),
        display_mode: def_display_mode(),
        always_on_top: true,
        click_through: false,
        widgets: list,
    }
}

pub fn create_default(kind: &str) -> WidgetConfig {
    let mut c = WidgetConfig {
        id: new_id(kind),
        r#type: kind.to_string(),
        ..Default::default()
    };

    match kind {
        "clock" => {
            c.width = STANDARD_WIDTH;
            c.height = 120;
            c.set("format", "HH:mm".into());
            c.set("format2", "dddd, d MMMM".into());
            c.set("fontSize", "46".into());
            c.set("subFontSize", "14".into());
        }
        "date" => {
            c.width = STANDARD_WIDTH;
            c.height = 100;
            c.set("format", "d MMMM yyyy".into());
            c.set("format2", "dddd".into());
            c.set("fontSize", "29".into());
            c.set("subFontSize", "14".into());
        }
        "calendar" => {
            c.width = STANDARD_WIDTH;
            c.height = 292;
        }
        "system" => {
            c.width = STANDARD_WIDTH;
            c.height = 148;
            c.set("interval", "2".into());
        }
        "gpu" => {
            c.width = STANDARD_WIDTH;
            c.height = 148;
            c.set("interval", "2".into());
        }
        "disks" => {
            c.width = STANDARD_WIDTH;
            c.height = 220;
            c.set("interval", "5".into());
        }
        "notes" => {
            c.width = STANDARD_WIDTH;
            c.height = 320;
        }
        "weather" => {
            c.width = STANDARD_WIDTH;
            c.height = 160;
            c.set("city", "Москва".into());
            c.set("latitude", "55.7552".into());
            c.set("longitude", "37.6173".into());
            c.set("coordsCity", "Москва".into());
            c.set("intervalMinutes", "30".into());
        }
        "moon" => {
            c.width = STANDARD_WIDTH;
            c.height = 160;
        }
        "sun" => {
            c.width = STANDARD_WIDTH;
            c.height = 160;
            c.set("city", "Москва".into());
            c.set("latitude", "55.7552".into());
            c.set("longitude", "37.6173".into());
            c.set("coordsCity", "Москва".into());
            c.set("intervalMinutes", "60".into());
        }
        "radio" => {
            c.width = STANDARD_WIDTH;
            c.height = 150;
            c.set("station", "0".into());
        }
        _ => {}
    }

    // позиция: новые виджеты — слева сверху, базовые — справа
    let (wx, wy, ww, wh) = work_area();
    c.x = wx + ww - c.width - 60;
    c.y = wy + 60;
    let _ = (wh,);
    c
}

/// Размещение нового виджета (когда окон уже много).
pub fn place_new(cfg: &mut WidgetConfig, cascade: usize) {
    let (wx, wy, ww, wh) = work_area();
    let offset = (cascade as i32) * 44;
    cfg.x = (wx + 40 + offset).min(wx + ww - cfg.width - 40);
    cfg.y = wy + 60 + offset;
    let _ = wh;
}

fn work_area() -> (i32, i32, i32, i32) {
    use crate::win::{
        GetSystemMetrics, SystemParametersInfoW, RECT, SM_CXSCREEN, SM_CYSCREEN, SPI_GETWORKAREA,
    };
    unsafe {
        let mut area = RECT::default();
        if SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            &mut area as *mut RECT as *mut std::ffi::c_void,
            0,
        ) != 0
        {
            return (area.left, area.top, area.width(), area.height());
        }
        let w = GetSystemMetrics(SM_CXSCREEN);
        let h = GetSystemMetrics(SM_CYSCREEN);
        // рабочая область ≈ экран минус панель задач (~40 px) — достаточно для раскладки
        (0, 0, w, h - 40)
    }
}
