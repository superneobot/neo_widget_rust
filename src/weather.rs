//! Погода через открытый API Open-Meteo (без ключей) + геокодирование города.
//! Работает в отдельном потоке, результат отправляется в окно через PostMessage.
use crate::win::*;
use std::os::raw::c_void;
use std::ptr;

#[derive(Clone, Debug)]
pub struct WeatherData {
    pub city: String,
    pub temp: f64,
    pub feels: f64,
    pub humidity: f64,
    pub wind: f64,
    pub code: i32,
    pub updated: String,
}

#[derive(Debug)]
pub struct FetchResult {
    pub city: String,
    /// новые координаты, если город искали заново
    pub geo: Option<(f64, f64)>,
    pub data: Result<WeatherData, String>,
}

#[derive(Clone, Debug)]
pub struct SunData {
    pub city: String,
    pub sunrise: String,
    pub sunset: String,
}

#[derive(Debug)]
pub struct SunFetchResult {
    pub city: String,
    pub geo: Option<(f64, f64)>,
    pub data: Result<SunData, String>,
}

// ---------- HTTP через WinHTTP ----------
fn http_get(url: &str) -> Result<String, String> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .ok_or_else(|| "не https URL".to_string())?;
    let secure = url.starts_with("https://");
    let (hostpart, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let (host, port) = match hostpart.find(':') {
        Some(i) => (
            &hostpart[..i],
            hostpart[i + 1..].parse::<u16>().unwrap_or(443),
        ),
        None => (hostpart, 443u16),
    };

    unsafe {
        let agent = w("NeoWidget/1.0");
        let session = WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            ptr::null(),
            ptr::null(),
            0,
        );
        if session.is_null() {
            return Err(format!("WinHttpOpen: {}", std::io::Error::last_os_error()));
        }
        WinHttpSetTimeouts(session, 10000, 10000, 10000, 10000);

        let hostw = w(host);
        let connect = WinHttpConnect(session, hostw.as_ptr(), port, 0);
        if connect.is_null() {
            WinHttpCloseHandle(session);
            return Err(format!(
                "WinHttpConnect: {}",
                std::io::Error::last_os_error()
            ));
        }

        let pathw = w(path);
        let verb = w("GET");
        let flags = if secure { WINHTTP_FLAG_SECURE } else { 0 };
        let request = WinHttpOpenRequest(
            connect,
            verb.as_ptr(),
            pathw.as_ptr(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            flags,
        );
        if request.is_null() {
            WinHttpCloseHandle(connect);
            WinHttpCloseHandle(session);
            return Err(format!(
                "WinHttpOpenRequest: {}",
                std::io::Error::last_os_error()
            ));
        }

        let mut ok = WinHttpSendRequest(request, ptr::null(), 0, ptr::null_mut(), 0, 0, 0) != 0
            && WinHttpReceiveResponse(request, ptr::null_mut()) != 0;
        if !ok {
            let e = format!("запрос: {}", std::io::Error::last_os_error());
            WinHttpCloseHandle(request);
            WinHttpCloseHandle(connect);
            WinHttpCloseHandle(session);
            return Err(e);
        }

        let mut out: Vec<u8> = Vec::new();
        loop {
            let mut avail: DWORD = 0;
            if WinHttpQueryDataAvailable(request, &mut avail) == 0 || avail == 0 {
                break;
            }
            let mut buf = vec![0u8; avail as usize];
            let mut read: DWORD = 0;
            if WinHttpReadData(request, buf.as_mut_ptr() as *mut c_void, avail, &mut read) == 0 {
                ok = false;
                break;
            }
            if read == 0 {
                break;
            }
            buf.truncate(read as usize);
            out.extend_from_slice(&buf);
        }

        WinHttpCloseHandle(request);
        WinHttpCloseHandle(connect);
        WinHttpCloseHandle(session);

        if !ok {
            return Err("чтение ответа".into());
        }
        String::from_utf8(out).map_err(|e| e.to_string())
    }
}

/// Процентное кодирование UTF-8 для query-параметра.
fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn json_f64(v: &serde_json::Value, key: &str) -> Result<f64, String> {
    v.get(key)
        .and_then(|x| x.as_f64())
        .ok_or_else(|| format!("нет поля {key}"))
}

/// Полный цикл: при необходимости геокодирует город, затем тянет прогноз.
pub fn fetch(city: &str, lat: Option<f64>, lon: Option<f64>) -> FetchResult {
    let request_city = city.to_string();
    let mut geo: Option<(f64, f64)> = None;

    let (lat, lon) = match (lat, lon) {
        (Some(a), Some(b)) => (a, b),
        _ => {
            let url = format!(
                "https://geocoding-api.open-meteo.com/v1/search?count=1&language=ru&format=json&name={}",
                urlencode(city)
            );
            match http_get(&url).and_then(|t| {
                serde_json::from_str::<serde_json::Value>(&t).map_err(|e| e.to_string())
            }) {
                Ok(json) => {
                    let first = json
                        .get("results")
                        .and_then(|r| r.get(0))
                        .ok_or_else(|| "город не найден".to_string());
                    match first {
                        Ok(f) => {
                            let a = json_f64(f, "latitude").unwrap_or(0.0);
                            let b = json_f64(f, "longitude").unwrap_or(0.0);
                            geo = Some((a, b));
                            (a, b)
                        }
                        Err(e) => {
                            return FetchResult {
                                city: request_city,
                                geo: None,
                                data: Err(e),
                            }
                        }
                    }
                }
                Err(e) => {
                    return FetchResult {
                        city: request_city,
                        geo: None,
                        data: Err(e),
                    }
                }
            }
        }
    };

    let sep = "&";
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}{sep}current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m{sep}timezone=auto"
    );

    let parsed = http_get(&url)
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).map_err(|e| e.to_string()));

    let data = match parsed {
        Ok(json) => {
            let cur = json.get("current").ok_or_else(|| "нет current".to_string());
            match cur {
                Ok(cur) => (|| {
                    Ok(WeatherData {
                        city: city.to_string(),
                        temp: json_f64(cur, "temperature_2m")?,
                        feels: json_f64(cur, "apparent_temperature")?,
                        humidity: json_f64(cur, "relative_humidity_2m")?,
                        wind: json_f64(cur, "wind_speed_10m")?,
                        code: cur
                            .get("weather_code")
                            .and_then(|x| x.as_i64())
                            .unwrap_or(-1) as i32,
                        updated: String::new(),
                    })
                })(),
                Err(e) => Err(e),
            }
        }
        Err(e) => Err(e),
    };

    FetchResult {
        city: request_city,
        geo,
        data,
    }
}

pub fn fetch_sun(city: &str, lat: Option<f64>, lon: Option<f64>) -> SunFetchResult {
    let request_city = city.to_string();
    let mut geo: Option<(f64, f64)> = None;

    let (lat, lon) = match (lat, lon) {
        (Some(a), Some(b)) => (a, b),
        _ => {
            let url = format!(
                "https://geocoding-api.open-meteo.com/v1/search?count=1&language=ru&format=json&name={}",
                urlencode(city)
            );
            match http_get(&url).and_then(|text| {
                serde_json::from_str::<serde_json::Value>(&text).map_err(|e| e.to_string())
            }) {
                Ok(json) => match json.get("results").and_then(|r| r.get(0)) {
                    Some(place) => {
                        let a = json_f64(place, "latitude").unwrap_or(0.0);
                        let b = json_f64(place, "longitude").unwrap_or(0.0);
                        geo = Some((a, b));
                        (a, b)
                    }
                    None => return SunFetchResult { city: request_city, geo: None, data: Err("город не найден".into()) },
                },
                Err(e) => return SunFetchResult { city: request_city, geo: None, data: Err(e) },
            }
        }
    };

    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&daily=sunrise,sunset&timezone=auto&forecast_days=2"
    );
    let data = match http_get(&url).and_then(|text| {
        serde_json::from_str::<serde_json::Value>(&text).map_err(|e| e.to_string())
    }) {
        Ok(json) => match json.get("daily") {
            Some(daily) => {
                let sunrise = daily.get("sunrise").and_then(|v| v.get(0)).and_then(|v| v.as_str()).unwrap_or("--:--");
                let sunset = daily.get("sunset").and_then(|v| v.get(0)).and_then(|v| v.as_str()).unwrap_or("--:--");
                let time_part = |value: &str| value.split('T').nth(1).unwrap_or(value).to_string();
                Ok(SunData { city: city.to_string(), sunrise: time_part(sunrise), sunset: time_part(sunset) })
            }
            None => Err("нет данных о восходе и закате".into()),
        },
        Err(e) => Err(e),
    };

    SunFetchResult { city: request_city, geo, data }
}

// ---------- пиктограммы ----------
/// Рисует погодную иконку в квадрате (x, y, size).
pub unsafe fn draw_icon(p: &crate::gdi::Painter, x: f32, y: f32, size: f32, code: i32) {
    let clear = code == 0 || code == 1;
    let fog = code == 45 || code == 48;
    let snow = (71..=77).contains(&code) || code == 85 || code == 86;
    let thunder = code >= 95;
    let rain = (51..=67).contains(&code) || (80..=82).contains(&code);

    let sun = argb(255, 255, 205, 80);
    let cloud = argb(255, 215, 220, 232);
    let drop = argb(255, 110, 175, 255);
    let bolt = argb(255, 255, 215, 90);

    if fog {
        for i in 0..3 {
            p.fill_rect(
                x + 2.0,
                y + 8.0 + i as f32 * 10.0,
                size - 8.0 - i as f32 * 4.0,
                5.0,
                cloud,
            );
        }
        return;
    }

    if clear {
        draw_sun(p, x, y, size, sun);
        return;
    }

    if code == 1 {
        draw_sun(p, x + size / 3.0, y, size * 2.0 / 3.0, sun);
    }

    draw_cloud(p, x, y, size, cloud);

    if snow {
        for i in 0..3 {
            p.fill_ellipse(
                x + 8.0 + i as f32 * 11.0,
                y + size - 8.0,
                5.0,
                5.0,
                argb(255, 240, 244, 255),
            );
        }
    } else if rain {
        for i in 0..3 {
            let px = x + 10.0 + i as f32 * 11.0;
            p.line(px, y + size - 10.0, px - 3.0, y + size - 2.0, 2.4, drop);
        }
    } else if thunder {
        let s = size;
        let pts = [
            (x + 22.0, y + s - 16.0),
            (x + 13.0, y + s - 3.0),
            (x + 19.0, y + s - 3.0),
            (x + 14.0, y + s + 2.0),
            (x + 26.0, y + s - 6.0),
            (x + 20.0, y + s - 6.0),
        ];
        fill_polygon(p, &pts, bolt);
    }
}

unsafe fn draw_sun(p: &crate::gdi::Painter, x: f32, y: f32, size: f32, color: u32) {
    let d = size * 0.5;
    let cx = x + size / 2.0;
    let cy = y + size / 2.0;
    p.fill_ellipse(cx - d / 2.0, cy - d / 2.0, d, d, color);
    let rad = d / 2.0 + 5.0;
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::FRAC_PI_4;
        let (sa, ca) = a.sin_cos();
        p.line(
            cx + ca * (rad - 3.0),
            cy + sa * (rad - 3.0),
            cx + ca * rad,
            cy + sa * rad,
            2.2,
            color,
        );
    }
}

unsafe fn draw_cloud(p: &crate::gdi::Painter, x: f32, y: f32, size: f32, color: u32) {
    let (w, h) = (size, size * 0.45);
    let cy = y + size * 0.30;
    p.fill_ellipse(x + w * 0.05, cy + h * 0.35, w * 0.45, h * 0.75, color);
    p.fill_ellipse(x + w * 0.28, cy - h * 0.15, w * 0.48, h * 1.05, color);
    p.fill_ellipse(x + w * 0.55, cy + h * 0.30, w * 0.42, h * 0.80, color);
    p.fill_rect(x + w * 0.10, cy + h * 0.62, w * 0.80, h * 0.45, color);
}

unsafe fn fill_polygon(p: &crate::gdi::Painter, pts: &[(f32, f32)], color: u32) {
    use crate::win::{
        GdipAddPathLine, GdipClosePathFigure, GdipCreatePath, GdipDeletePath, GdipFillPath,
        FILL_MODE_WINDING,
    };
    if pts.len() < 3 {
        return;
    }
    let mut path: *mut c_void = ptr::null_mut();
    if GdipCreatePath(FILL_MODE_WINDING, &mut path) != STATUS_OK {
        return;
    }
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        GdipAddPathLine(path, a.0, a.1, b.0, b.1);
    }
    GdipClosePathFigure(path);
    let mut brush: *mut c_void = ptr::null_mut();
    if GdipCreateSolidFill(color, &mut brush) == STATUS_OK {
        GdipFillPath(p.raw(), brush, path);
        GdipDeleteBrush(brush);
    }
    GdipDeletePath(path);
}

/// Текстовое описание кода погоды (WMO).
pub fn describe(code: i32) -> &'static str {
    match code {
        0 => "Ясно",
        1 => "Малооблачно",
        2 => "Переменная облачность",
        3 => "Пасмурно",
        45 | 48 => "Туман",
        51 | 53 | 55 => "Морось",
        56 | 57 => "Ледяная морось",
        61 => "Дождь",
        63 => "Умеренный дождь",
        65 => "Сильный дождь",
        66 | 67 => "Ледяной дождь",
        71 | 73 | 75 => "Снег",
        77 => "Снежные зёрна",
        80 => "Кратковременный дождь",
        81 => "Дождь",
        82 => "Ливень",
        85 | 86 => "Снегопад",
        95 => "Гроза",
        96 | 99 => "Гроза с градом",
        _ => "—",
    }
}
