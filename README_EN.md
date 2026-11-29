# NeoWidget Rust

[Русская версия](README.md)

NeoWidget is a lightweight Windows desktop application with independent widgets. It is written in Rust and uses the Win32 API directly, without a window framework or .NET runtime.

The application runs as a system-tray icon. The main window stays hidden, while each widget is created as a separate desktop window.

## Features

NeoWidget provides 11 widget types:

- **Clock**: current time and an optional secondary text line.
- **Date**: date and weekday name.
- **Calendar**: monthly grid with the current day and weekends highlighted.
- **CPU and memory**: CPU load and RAM usage.
- **GPU and VRAM**: GPU load and dedicated video-memory usage through Windows counters.
- **Disks**: disk usage and storage information.
- **Weather**: temperature, feels-like temperature, wind, humidity, and conditions.
- **Moon phases**: the current phase and lunar information.
- **Sunrise and sunset**: local sunrise and sunset information.
- **Notes**: a multiline text editor with automatic saving.
- **Online radio**: an online radio player.

On the first launch, NeoWidget creates a starter layout containing a clock, CPU and memory, disks, weather, moon, sun, and notes widgets. Widgets can be added or removed from the tray icon menu or each widget's context menu.

### Controls

- Right-click a widget to open its menu.
- The CPU and memory widget menu includes "Release system RAM".
- Left-click and drag a widget to move it.
- Widgets stay within the monitor work area.
- A widget snaps to screen edges and to neighboring widgets with a 10 px gap.
- Widget opacity can be changed in 5% steps.
- A widget can be kept always on top or set to ignore mouse clicks.
- Weather and sunrise/sunset widgets offer city selection.
- Right-click the tray icon to open the application menu.

The application menu lets you select a global theme, add a widget, reload widgets from the configuration, open `config.json`, open the data folder, enable or disable startup with Windows, and quit the application.

The tray menu includes three display-density modes: normal, compact, and ultra-compact. The selected mode changes widget width and text scale and is preserved between launches. The clock, date, and weather widgets allow their large text size to be configured from 8 to 120 px.

The menu can also set the always-on-top and click-through modes globally for all widgets. New widgets inherit the latest global values, while existing widgets can keep individual settings in their context menus.

Available themes:

- Midnight
- Ocean
- Amethyst
- Forest
- Sunset

The theme is applied to widgets that do not have an individual color override.

## Data and Updates

- The main application loop processes Windows messages and updates widgets once per second.
- CPU load is collected through `GetSystemTimes`.
- RAM usage is collected through `GlobalMemoryStatusEx`.
- GPU metrics are collected through PDH counters.
- Total dedicated video memory is detected through DXGI.
- Weather data is loaded from Open-Meteo. When a city is changed, NeoWidget first uses the Open-Meteo Geocoding API and then requests the current forecast.
- Weather HTTP requests use WinHTTP on a worker thread. Results are sent back to the main window through `WM_WEATHER`.
- Weather is refreshed every 30 minutes by default. The interval is configurable in the widget settings.
- Sunrise/sunset information is refreshed according to the widget interval.
- Moon and date information is calculated locally.
- Notes text is saved automatically after edits.

NeoWidget uses a single-instance lock. A second launch reports that NeoWidget is already running.

## Configuration and Files

Application data is stored in:

```text
%APPDATA%\NeoWidget\
```

The application also uses a local `config.json` in the executable directory when that file already exists.

Files:

- `config.json`: widget list, theme, positions, sizes, opacity, flags, and settings.
- `notes\<id>.txt`: text for an individual notes widget.
- `error.log`: configuration, save, and external API error log.

Configuration is loaded at startup. Widget position, size, and option changes are saved automatically after a short debounce period. The configuration file and data folder can be opened from the tray menu.

Startup with Windows is implemented through a per-user registry entry:

```text
HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run
```

Do not run NeoWidget and an older C# version at the same time. Both versions use the same data format and may overwrite `config.json`.

## Build

Requirements:

- Windows
- Rust with the MSVC toolchain
- Windows 10 SDK or Windows 11 SDK
- `rc.exe`, available through the Windows SDK

Build the release executable:

```powershell
cargo build --release
```

Output:

```text
target\release\neowidget.exe
```

Run it:

```powershell
.\target\release\neowidget.exe
```

For a portable build that is independent of an installed Microsoft Visual C++ Redistributable:

```powershell
$env:RUSTFLAGS = "-C target-feature=+crt-static"
cargo build --release
```

This variant still uses Windows system DLLs and is intended for Windows x64.

The build script uses `assets/neowidget.ico`, adds it to the executable, and adds application version and product information.

## Implementation

- `main.rs`: entry point, Win32 windows, system tray, menus, timers, and message loop.
- `widget.rs`: state and rendering for all widget types.
- `config.rs`: configuration schema, themes, defaults, migrations, and file operations.
- `gdi.rs`: GDI+ drawing, double buffering, text, and shape primitives.
- `sysinfo.rs`: system and GPU counters.
- `weather.rs`: WinHTTP requests to Open-Meteo, geocoding, and weather icons.
- `win.rs`: Win32, GDI+, and helper FFI declarations.
- `build.rs`: executable icon and resource compilation through the Windows SDK.

Widget windows use Win32 popup windows and layered transparency. Rendering is performed with GDI+ on a 32-bit DIB with double buffering. Widgets are redrawn only when their state changes.
