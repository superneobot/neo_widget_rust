//! Сырые FFI-объявления Win32 / GDI / GDI+ / WinHTTP.
#![allow(
    non_snake_case,
    non_upper_case_globals,
    non_camel_case_types,
    dead_code
)]

use std::os::raw::c_void;

pub type HWND = isize;
pub type HDC = isize;
pub type HINSTANCE = isize;
pub type HICON = isize;
pub type HCURSOR = isize;
pub type HBRUSH = isize;
pub type HMENU = isize;
pub type HFONT = isize;
pub type HGDIOBJ = isize;
pub type HKEY = isize;
pub type HINTERNET = *mut c_void;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type LRESULT = isize;
pub type UINT = u32;
pub type DWORD = u32;
pub type BOOL = i32;
pub type COLORREF = u32;
pub type UINT_PTR = usize;
pub type ULONG_PTR = usize;
pub type GpStatus = i32;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
pub struct MONITORINFO {
    pub cbSize: DWORD,
    pub rcMonitor: RECT,
    pub rcWork: RECT,
    pub dwFlags: DWORD,
}

impl RECT {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SIZE {
    pub cx: i32,
    pub cy: i32,
}

#[repr(C)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: UINT,
    pub _pad: u32,
    pub wParam: WPARAM,
    pub lParam: LPARAM,
    pub time: DWORD,
    pub pt: POINT,
}

#[repr(C)]
pub struct WNDCLASSEXW {
    pub cbSize: UINT,
    pub style: UINT,
    pub lpfnWndProc: WNDPROC,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: HINSTANCE,
    pub hIcon: HICON,
    pub hCursor: HCURSOR,
    pub hbrBackground: HBRUSH,
    pub lpszMenuName: *const u16,
    pub lpszClassName: *const u16,
    pub hIconSm: HICON,
}

pub type WNDPROC = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;

#[repr(C)]
pub struct PAINTSTRUCT {
    pub hdc: HDC,
    pub fErase: BOOL,
    pub _pad: u32,
    pub rcPaint: RECT,
    pub fRestore: BOOL,
    pub fIncUpdate: BOOL,
    pub rgbReserved: [u8; 32],
}

#[repr(C)]
pub struct BITMAPINFOHEADER {
    pub biSize: DWORD,
    pub biWidth: i32,
    pub biHeight: i32,
    pub biPlanes: u16,
    pub biBitCount: u16,
    pub biCompression: DWORD,
    pub biSizeImage: DWORD,
    pub biXPelsPerMeter: i32,
    pub biYPelsPerMeter: i32,
    pub biClrUsed: DWORD,
    pub biClrImportant: DWORD,
}

#[repr(C)]
pub struct BITMAPINFO {
    pub bmiHeader: BITMAPINFOHEADER,
    pub bmiColors: [DWORD; 1],
}

#[repr(C)]
pub struct NOTIFYICONDATAW {
    pub cbSize: DWORD,
    pub hWnd: HWND,
    pub uID: UINT,
    pub uFlags: UINT,
    pub uCallbackMessage: UINT,
    pub hIcon: HICON,
    pub uVersion: UINT,
    pub szTip: [u16; 128],
    pub dwState: DWORD,
    pub dwStateMask: DWORD,
    pub szInfo: [u16; 256],
    pub uTimeout: UINT,
    pub szInfoTitle: [u16; 64],
    pub dwInfoFlags: DWORD,
    pub guidItem: [u8; 16],
    pub hBalloonIcon: HICON,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FILETIME {
    pub dwLowDateTime: DWORD,
    pub dwHighDateTime: DWORD,
}

#[repr(C)]
pub struct MEMORYSTATUSEX {
    pub dwLength: DWORD,
    pub dwMemoryLoad: DWORD,
    pub ullTotalPhys: u64,
    pub ullAvailPhys: u64,
    pub ullTotalPageFile: u64,
    pub ullAvailPageFile: u64,
    pub ullTotalVirtual: u64,
    pub ullAvailVirtual: u64,
    pub ullAvailExtendedVirtual: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SYSTEMTIME {
    pub wYear: u16,
    pub wMonth: u16,
    pub wDayOfWeek: u16,
    pub wDay: u16,
    pub wHour: u16,
    pub wMinute: u16,
    pub wSecond: u16,
    pub wMilliseconds: u16,
}

#[repr(C)]
pub struct GdiplusStartupInput {
    pub GdiplusVersion: u32,
    pub DebugEventCallback: *mut c_void,
    pub SuppressBackgroundThread: BOOL,
    pub SuppressExternalCodecs: BOOL,
}

// ---------- константы ----------
pub const WM_CREATE: UINT = 0x0001;
pub const WM_DESTROY: UINT = 0x0002;
pub const WM_MOVE: UINT = 0x0003;
pub const WM_SIZE: UINT = 0x0005;
pub const WM_SETFOCUS: UINT = 0x0007;
pub const WM_PAINT: UINT = 0x000F;
pub const WM_ERASEBKGND: UINT = 0x0014;
pub const WM_COMMAND: UINT = 0x0111;
pub const WM_TIMER: UINT = 0x0113;
pub const WM_MOUSEMOVE: UINT = 0x0200;
pub const WM_LBUTTONDOWN: UINT = 0x0201;
pub const WM_LBUTTONUP: UINT = 0x0202;
pub const WM_RBUTTONUP: UINT = 0x0204;
pub const WM_NCLBUTTONDOWN: UINT = 0x00A1;
pub const WM_CONTEXTMENU: UINT = 0x007B;
pub const WM_CTLCOLOREDIT: UINT = 0x0133;
pub const WM_CTLCOLORSTATIC: UINT = 0x0137;
pub const WM_CLOSE: UINT = 0x0010;
pub const WM_MOVING: UINT = 0x0216;
pub const WM_EXITSIZEMOVE: UINT = 0x0232;
pub const WM_APP: UINT = 0x8000;
pub const WM_WEATHER: UINT = WM_APP + 1;
pub const WM_TRAY: UINT = WM_APP + 2;

pub const HTCAPTION: WPARAM = 0x0002;
pub const GWL_STYLE: i32 = -16;
pub const GWL_EXSTYLE: i32 = -20;
pub const GWLP_USERDATA: i32 = -21;

pub const WS_CHILD: DWORD = 0x4000_0000;
pub const WS_VISIBLE: DWORD = 0x1000_0000;
pub const WS_POPUP: DWORD = 0x8000_0000;
pub const WS_CLIPCHILDREN: DWORD = 0x0200_0000;
pub const WS_VSCROLL: DWORD = 0x0020_0000;
pub const WS_TABSTOP: DWORD = 0x0001_0000;
pub const WS_BORDER: DWORD = 0x0080_0000;
pub const WS_CAPTION: DWORD = 0x00C0_0000;
pub const WS_SYSMENU: DWORD = 0x0008_0000;
pub const ES_AUTOHSCROLL: DWORD = 0x0080;
pub const BS_DEFPUSHBUTTON: DWORD = 0x0001;

pub const WS_EX_DLGMODALFRAME: DWORD = 0x0000_0001;
pub const WS_EX_TRANSPARENT: DWORD = 0x0000_0020;
pub const WS_EX_TOOLWINDOW: DWORD = 0x0000_0080;
pub const WS_EX_LAYERED: DWORD = 0x0008_0000;
pub const WS_EX_TOPMOST: DWORD = 0x0000_0008;

pub const ES_MULTILINE: DWORD = 0x0004;
pub const ES_AUTOVSCROLL: DWORD = 0x0040;
pub const ES_WANTRETURN: DWORD = 0x1000;

pub const LWA_COLORKEY: DWORD = 0x0000_0001;
pub const LWA_ALPHA: DWORD = 0x0000_0002;

pub const SW_SHOW: i32 = 5;
pub const CW_USEDEFAULT: i32 = i32::MIN;
pub const SWP_NOSIZE: UINT = 0x0001;
pub const SWP_NOMOVE: UINT = 0x0002;
pub const SWP_NOZORDER: UINT = 0x0004;
pub const SWP_NOACTIVATE: UINT = 0x0010;
pub const HWND_TOPMOST: HWND = -1;
pub const HWND_NOTOPMOST: HWND = -2;

pub const PM_REMOVE: UINT = 0x0001;
pub const MB_OK: UINT = 0x0000;
pub const MB_ICONINFORMATION: UINT = 0x0000_0040;
pub const MB_ICONERROR: UINT = 0x0000_0010;

pub const MF_STRING: UINT = 0x0000;
pub const MF_POPUP: UINT = 0x0010;
pub const MF_SEPARATOR: UINT = 0x0800;
pub const MF_CHECKED: UINT = 0x0008;
pub const MF_BYPOSITION: UINT = 0x0400;

pub const TPM_RIGHTBUTTON: UINT = 0x0002;
pub const TPM_RETURNCMD: UINT = 0x0100;
pub const TPM_NONOTIFY: UINT = 0x0080;

pub const NIM_ADD: UINT = 0x0000_0000;
pub const NIM_DELETE: UINT = 0x0000_0002;
pub const NIF_MESSAGE: UINT = 0x0000_0001;
pub const NIF_ICON: UINT = 0x0000_0002;
pub const NIF_TIP: UINT = 0x0000_0004;

pub const IDI_APPLICATION: usize = 32512;
pub const IDC_ARROW: usize = 32512;
pub const SM_CXSCREEN: i32 = 0;
pub const SM_CYSCREEN: i32 = 1;
pub const SPI_GETWORKAREA: UINT = 0x0030;
pub const MONITOR_DEFAULTTONEAREST: DWORD = 0x0000_0002;
pub const COLOR_BTNFACE: isize = 15;

pub const EN_CHANGE: UINT = 0x0300;
pub const EM_SETFONT: UINT = 0x0030;
pub const WM_GETTEXT: UINT = 0x000D;

// ID команд меню (UINT_PTR)
pub const ID_ADD_BASE: usize = 100; // 100..=105 — типы виджетов
pub const ID_RELOAD: usize = 110;
pub const ID_OPEN_CFG: usize = 111;
pub const ID_OPEN_FOLDER: usize = 112;
pub const ID_AUTOSTART: usize = 113;
pub const ID_EXIT: usize = 114;
pub const ID_THEME_BASE: usize = 120;
pub const ID_GLOBAL_TOPMOST: usize = 140;
pub const ID_GLOBAL_CLICK_THROUGH: usize = 141;

pub const ID_W_SETTINGS: usize = 200;
pub const ID_W_BRIGHTER: usize = 201;
pub const ID_W_DARKER: usize = 202;
pub const ID_W_TOPMOST: usize = 203;
pub const ID_W_CLICK: usize = 204;
pub const ID_W_CLOSE: usize = 205;
pub const ID_W_CITY: usize = 206;
pub const ID_W_FONT_SIZE: usize = 207;
pub const ID_W_RADIO_PLAY: usize = 208;
pub const ID_W_RADIO_BASE: usize = 210;
pub const ID_W_LOCK_MOVE: usize = 209;
pub const ID_W_CLEAR_RAM: usize = 211;

pub const TIMER_TICK: UINT_PTR = 1;
pub const TIMER_SAVE: UINT_PTR = 2;

pub const ERROR_ALREADY_EXISTS: DWORD = 183;

// ---------- winmm ----------
#[link(name = "winmm")]
extern "system" {
    pub fn mciSendStringW(
        lpstrCommand: *const u16,
        lpstrReturnString: *mut u16,
        uReturnLength: UINT,
        hwndCallback: HWND,
    ) -> DWORD;
}

// ---------- user32 ----------
#[link(name = "user32")]
extern "system" {
    pub fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> u16;
    pub fn CreateWindowExW(
        dwExStyle: DWORD,
        lpClassName: *const u16,
        lpWindowName: *const u16,
        dwStyle: DWORD,
        x: i32,
        y: i32,
        nWidth: i32,
        nHeight: i32,
        hWndParent: HWND,
        hMenu: HMENU,
        hInstance: HINSTANCE,
        lpParam: *mut c_void,
    ) -> HWND;
    pub fn DefWindowProcW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    pub fn DestroyWindow(hWnd: HWND) -> BOOL;
    pub fn ShowWindow(hWnd: HWND, nCmdShow: i32) -> BOOL;
    pub fn UpdateWindow(hWnd: HWND) -> BOOL;
    pub fn GetMessageW(
        lpMsg: *mut MSG,
        hWnd: HWND,
        wMsgFilterMin: UINT,
        wMsgFilterMax: UINT,
    ) -> BOOL;
    pub fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    pub fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    pub fn PostMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> BOOL;
    pub fn PostQuitMessage(nExitCode: i32);
    pub fn InvalidateRect(hWnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    pub fn BeginPaint(hWnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    pub fn EndPaint(hWnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
    pub fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    pub fn GetWindowRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    pub fn SetTimer(
        hWnd: HWND,
        nIDEvent: UINT_PTR,
        uElapse: UINT,
        lpTimerFunc: *mut c_void,
    ) -> UINT_PTR;
    pub fn KillTimer(hWnd: HWND, uIDEvent: UINT_PTR) -> BOOL;
    pub fn SetWindowLongPtrW(hWnd: HWND, nIndex: i32, dwNewLong: LPARAM) -> LPARAM;
    pub fn GetWindowLongPtrW(hWnd: HWND, nIndex: i32) -> LPARAM;
    pub fn SetLayeredWindowAttributes(
        hWnd: HWND,
        crKey: COLORREF,
        bAlpha: u8,
        dwFlags: DWORD,
    ) -> BOOL;
    pub fn SetWindowPos(
        hWnd: HWND,
        hWndInsertAfter: HWND,
        X: i32,
        Y: i32,
        cx: i32,
        cy: i32,
        uFlags: UINT,
    ) -> BOOL;
    pub fn ReleaseCapture() -> BOOL;
    pub fn SendMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    pub fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: *const u16) -> HCURSOR;
    pub fn LoadIconW(hInstance: HINSTANCE, lpIconName: *const u16) -> HICON;
    pub fn CreatePopupMenu() -> HMENU;
    pub fn AppendMenuW(
        hMenu: HMENU,
        uFlags: UINT,
        uIDNewItem: UINT_PTR,
        lpNewItem: *const u16,
    ) -> BOOL;
    pub fn DestroyMenu(hMenu: HMENU) -> BOOL;
    pub fn TrackPopupMenu(
        hMenu: HMENU,
        uFlags: UINT,
        x: i32,
        y: i32,
        nReserved: i32,
        hWnd: HWND,
        prcRect: *const RECT,
    ) -> UINT;
    pub fn GetCursorPos(lpPoint: *mut POINT) -> BOOL;
    pub fn SetForegroundWindow(hWnd: HWND) -> BOOL;
    pub fn GetWindowTextW(hWnd: HWND, lpString: *mut u16, nMaxCount: i32) -> i32;
    pub fn GetWindowTextLengthW(hWnd: HWND) -> i32;
    pub fn SetWindowTextW(hWnd: HWND, lpString: *const u16) -> BOOL;
    pub fn GetDlgItem(hDlg: HWND, nIDDlgItem: i32) -> HWND;
    pub fn EnableWindow(hWnd: HWND, bEnable: BOOL) -> BOOL;
    pub fn IsDialogMessageW(hDlg: HWND, lpMsg: *mut MSG) -> BOOL;
    pub fn SetFocus(hWnd: HWND) -> HWND;
    pub fn MessageBoxW(hWnd: HWND, lpText: *const u16, lpCaption: *const u16, uType: UINT) -> i32;
    pub fn GetSystemMetrics(nIndex: i32) -> i32;
    pub fn MonitorFromRect(lprc: *const RECT, dwFlags: DWORD) -> isize;
    pub fn GetMonitorInfoW(hMonitor: isize, lpmi: *mut MONITORINFO) -> BOOL;
    pub fn SystemParametersInfoW(
        uiAction: UINT,
        uiParam: UINT,
        pvParam: *mut c_void,
        fWinIni: UINT,
    ) -> BOOL;
    pub fn CreateIconIndirect(piconinfo: *const ICONINFO) -> HICON;
    pub fn SetProcessDPIAware() -> BOOL;
    pub fn DrawIconEx(
        hdc: HDC,
        xLeft: i32,
        yTop: i32,
        hIcon: HICON,
        cxWidth: i32,
        cyWidth: i32,
        istepIfAniCur: UINT,
        hbrFlickerDraw: HBRUSH,
        diFlags: UINT,
    ) -> BOOL;
}

// ---------- gdi32 ----------
#[link(name = "gdi32")]
extern "system" {
    pub fn CreateCompatibleDC(hdc: HDC) -> HDC;
    pub fn CreateDIBSection(
        hdc: HDC,
        pbmi: *const BITMAPINFO,
        iUsage: UINT,
        ppvBits: *mut *mut c_void,
        hSection: isize,
        dwOffset: DWORD,
    ) -> HGDIOBJ;
    pub fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    pub fn DeleteObject(ho: HGDIOBJ) -> BOOL;
    pub fn DeleteDC(hdc: HDC) -> BOOL;
    pub fn BitBlt(
        hdc: HDC,
        nXDest: i32,
        nYDest: i32,
        nWidth: i32,
        nHeight: i32,
        hdcSrc: HDC,
        nXSrc: i32,
        nYSrc: i32,
        dwRop: DWORD,
    ) -> BOOL;
    pub fn CreateSolidBrush(color: COLORREF) -> HBRUSH;
    pub fn SetTextColor(hdc: HDC, color: COLORREF) -> COLORREF;
    pub fn SetBkColor(hdc: HDC, color: COLORREF) -> COLORREF;
    pub fn CreateFontW(
        cHeight: i32,
        cWidth: i32,
        cEscapement: i32,
        cOrientation: i32,
        cWeight: i32,
        bItalic: DWORD,
        bUnderline: DWORD,
        bStrikeOut: DWORD,
        iCharSet: DWORD,
        iOutPrecision: DWORD,
        iClipPrecision: DWORD,
        iQuality: DWORD,
        iPitchAndFamily: DWORD,
        pszFaceName: *const u16,
    ) -> HFONT;
    pub fn GetDeviceCaps(hdc: HDC, index: i32) -> i32;
    pub fn CreateBitmap(
        nWidth: i32,
        nHeight: i32,
        nPlanes: u32,
        nBitsPerPixel: u32,
        lpBits: *const c_void,
    ) -> HGDIOBJ;
}

pub const SRCCOPY: DWORD = 0x00CC_0020;
pub const DIB_RGB_COLORS: UINT = 0;
pub const LOGPIXELSY: i32 = 90;
pub const TRANSPARENT: u32 = 1;
pub const OPAQUE: u32 = 2;
pub const FW_NORMAL: i32 = 400;
pub const FW_BOLD: i32 = 700;
pub const DEFAULT_CHARSET: DWORD = 1;
pub const OUT_DEFAULT_PRECIS: DWORD = 0;
pub const CLIP_DEFAULT_PRECIS: DWORD = 0;
pub const CLEARTYPE_QUALITY: DWORD = 5;
pub const DEFAULT_PITCH: DWORD = 0;
pub const FF_DONTCARE: DWORD = 0;

// ---------- kernel32 ----------
#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleW(lpModuleName: *const u16) -> HINSTANCE;
    pub fn OpenProcess(
        dwDesiredAccess: u32,
        bInheritHandle: i32,
        dwProcessId: u32,
    ) -> isize;
    pub fn CloseHandle(hObject: isize) -> i32;
    pub fn GetSystemTimes(
        lpIdleTime: *mut FILETIME,
        lpKernelTime: *mut FILETIME,
        lpUserTime: *mut FILETIME,
    ) -> BOOL;
    pub fn GlobalMemoryStatusEx(lpBuffer: *mut MEMORYSTATUSEX) -> BOOL;
    pub fn GetLogicalDrives() -> DWORD;
    pub fn GetDiskFreeSpaceExW(
        lpDirectoryName: *const u16,
        lpFreeBytesAvailableToCaller: *mut u64,
        lpTotalNumberOfBytes: *mut u64,
        lpTotalNumberOfFreeBytes: *mut u64,
    ) -> BOOL;
    pub fn GetLocalTime(lpSystemTime: *mut SYSTEMTIME);
    pub fn CreateMutexW(
        lpMutexAttributes: *mut c_void,
        bInitialOwner: BOOL,
        lpName: *const u16,
    ) -> isize;
    pub fn GetLastError() -> DWORD;
    pub fn GetTickCount64() -> u64;
    pub fn GetModuleFileNameW(hModule: HINSTANCE, lpFilename: *mut u16, nSize: DWORD) -> DWORD;
    pub fn SetThreadExecutionState(esFlags: u32) -> u32;
}

#[link(name = "psapi")]
extern "system" {
    pub fn EmptyWorkingSet(hProcess: isize) -> i32;
    pub fn SetProcessWorkingSetSizeEx(
        hProcess: isize,
        dwMinimumWorkingSetSize: usize,
        dwMaximumWorkingSetSize: usize,
        flags: u32,
    ) -> i32;
    pub fn EnumProcesses(
        lpidProcess: *mut u32,
        cb: u32,
        lpcbNeeded: *mut u32,
    ) -> i32;
}

#[link(name = "ntdll")]
extern "system" {
    pub fn RtlAdjustPrivilege(
        privilege: u32,
        enable: i32,
        current_thread: i32,
        enabled: *mut i8,
    ) -> i32;
    pub fn NtSetSystemInformation(
        system_information_class: u32,
        system_information: *mut std::ffi::c_void,
        system_information_length: u32,
    ) -> i32;
}

#[repr(C)]
pub struct ICONINFO {
    pub fIcon: BOOL,
    pub xHotspot: DWORD,
    pub yHotspot: DWORD,
    pub hbmMask: HGDIOBJ,
    pub hbmColor: HGDIOBJ,
}

// ---------- shell32 ----------
#[link(name = "shell32")]
extern "system" {
    pub fn Shell_NotifyIconW(dwMessage: DWORD, lpData: *mut NOTIFYICONDATAW) -> BOOL;
    pub fn ShellExecuteW(
        hwnd: HWND,
        lpOperation: *const u16,
        lpFile: *const u16,
        lpParameters: *const u16,
        lpDirectory: *const u16,
        nShowCmd: i32,
    ) -> isize;
}

// ---------- advapi32 ----------
#[link(name = "advapi32")]
extern "system" {
    pub fn RegOpenKeyExW(
        hKey: HKEY,
        lpSubKey: *const u16,
        ulOptions: DWORD,
        samDesired: DWORD,
        phkResult: *mut HKEY,
    ) -> i32;
    pub fn RegSetValueExW(
        hKey: HKEY,
        lpValueName: *const u16,
        Reserved: DWORD,
        dwType: DWORD,
        lpData: *const u8,
        cbData: DWORD,
    ) -> i32;
    pub fn RegDeleteValueW(hKey: HKEY, lpValueName: *const u16) -> i32;
    pub fn RegQueryValueExW(
        hKey: HKEY,
        lpValueName: *const u16,
        lpReserved: *mut DWORD,
        lpType: *mut DWORD,
        lpData: *mut u8,
        lpcbData: *mut DWORD,
    ) -> i32;
    pub fn RegCloseKey(hKey: HKEY) -> i32;
}

pub const HKEY_CURRENT_USER: HKEY = 0xFFFF_FFFF_8000_0001u64 as HKEY;
pub const KEY_SET_VALUE: DWORD = 0x0002;
pub const REG_SZ: DWORD = 1;

// ---------- winhttp ----------
#[link(name = "winhttp")]
extern "system" {
    pub fn WinHttpOpen(
        pszAgentW: *const u16,
        dwAccessType: DWORD,
        pszProxyW: *const u16,
        pszProxyBypassW: *const u16,
        dwFlags: DWORD,
    ) -> HINTERNET;
    pub fn WinHttpConnect(
        hSession: HINTERNET,
        pswzServerName: *const u16,
        nServerPort: u16,
        dwReserved: DWORD,
    ) -> HINTERNET;
    pub fn WinHttpOpenRequest(
        hConnect: HINTERNET,
        pwszVerb: *const u16,
        pwszObjectName: *const u16,
        pwszVersion: *const u16,
        pwszReferrer: *const u16,
        ppwszAcceptTypes: *const *const u16,
        dwFlags: DWORD,
    ) -> HINTERNET;
    pub fn WinHttpSendRequest(
        hRequest: HINTERNET,
        lpszHeaders: *const u16,
        dwHeadersLength: DWORD,
        lpOptional: *mut c_void,
        dwOptionalLength: DWORD,
        dwTotalLength: DWORD,
        dwContext: usize,
    ) -> BOOL;
    pub fn WinHttpReceiveResponse(hRequest: HINTERNET, lpReserved: *mut c_void) -> BOOL;
    pub fn WinHttpQueryDataAvailable(
        hRequest: HINTERNET,
        lpdwNumberOfBytesAvailable: *mut DWORD,
    ) -> BOOL;
    pub fn WinHttpReadData(
        hRequest: HINTERNET,
        lpBuffer: *mut c_void,
        dwNumberOfBytesToRead: DWORD,
        lpdwNumberOfBytesRead: *mut DWORD,
    ) -> BOOL;
    pub fn WinHttpSetTimeouts(
        hInternet: HINTERNET,
        dwResolveTimeout: i32,
        dwConnectTimeout: i32,
        dwSendTimeout: i32,
        dwReceiveTimeout: i32,
    ) -> BOOL;
    pub fn WinHttpCloseHandle(hInternet: HINTERNET) -> BOOL;
}

pub const WINHTTP_ACCESS_TYPE_DEFAULT_PROXY: DWORD = 0;
pub const WINHTTP_FLAG_SECURE: DWORD = 0x0080_0000;
pub const INTERNET_PORT_DEFAULT: u16 = 0;

// ---------- gdiplus ----------
#[link(name = "gdiplus")]
extern "system" {
    pub fn GdiplusStartup(
        token: *mut ULONG_PTR,
        input: *const GdiplusStartupInput,
        output: *mut c_void,
    ) -> GpStatus;
    pub fn GdiplusShutdown(token: ULONG_PTR);
    #[link_name = "GdipCreateFromHDC"]
    pub fn GdipCreateFromHdc(hdc: HDC, graphics: *mut *mut c_void) -> GpStatus;
    pub fn GdipDeleteGraphics(graphics: *mut c_void) -> GpStatus;
    pub fn GdipGraphicsClear(graphics: *mut c_void, color: u32) -> GpStatus;
    pub fn GdipSetSmoothingMode(graphics: *mut c_void, smoothingMode: i32) -> GpStatus;
    pub fn GdipSetTextRenderingHint(graphics: *mut c_void, hint: i32) -> GpStatus;
    pub fn GdipSetPixelOffsetMode(graphics: *mut c_void, mode: i32) -> GpStatus;
    pub fn GdipCreatePath(fillMode: i32, path: *mut *mut c_void) -> GpStatus;
    pub fn GdipDeletePath(path: *mut c_void) -> GpStatus;
    pub fn GdipAddPathArc(
        path: *mut c_void,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        startAngle: f32,
        sweepAngle: f32,
    ) -> GpStatus;
    pub fn GdipClosePathFigure(path: *mut c_void) -> GpStatus;
    pub fn GdipAddPathLine(path: *mut c_void, x1: f32, y1: f32, x2: f32, y2: f32) -> GpStatus;
    pub fn GdipFillPath(graphics: *mut c_void, brush: *mut c_void, path: *mut c_void) -> GpStatus;
    pub fn GdipCreateSolidFill(color: u32, brush: *mut *mut c_void) -> GpStatus;
    pub fn GdipDeleteBrush(brush: *mut c_void) -> GpStatus;
    pub fn GdipFillRectangle(
        graphics: *mut c_void,
        brush: *mut c_void,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> GpStatus;
    pub fn GdipFillEllipse(
        graphics: *mut c_void,
        brush: *mut c_void,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> GpStatus;
    pub fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut *mut c_void) -> GpStatus;
    pub fn GdipDeletePen(pen: *mut c_void) -> GpStatus;
    pub fn GdipSetPenStartCap(pen: *mut c_void, cap: i32) -> GpStatus;
    pub fn GdipSetPenEndCap(pen: *mut c_void, cap: i32) -> GpStatus;
    pub fn GdipDrawLine(
        graphics: *mut c_void,
        pen: *mut c_void,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
    ) -> GpStatus;
    pub fn GdipCreateFontFamilyFromName(
        name: *const u16,
        fontCollection: *const c_void,
        family: *mut *mut c_void,
    ) -> GpStatus;
    pub fn GdipDeleteFontFamily(family: *mut c_void) -> GpStatus;
    pub fn GdipCreateFont(
        family: *mut c_void,
        emSize: f32,
        style: i32,
        unit: i32,
        font: *mut *mut c_void,
    ) -> GpStatus;
    pub fn GdipDeleteFont(font: *mut c_void) -> GpStatus;
    pub fn GdipDrawString(
        graphics: *mut c_void,
        string: *const u16,
        length: i32,
        font: *const c_void,
        layoutRect: *const GF,
        stringFormat: *const c_void,
        brush: *const c_void,
    ) -> GpStatus;
    pub fn GdipMeasureString(
        graphics: *mut c_void,
        string: *const u16,
        length: i32,
        font: *const c_void,
        layoutRect: *const GF,
        stringFormat: *const c_void,
        boundingBox: *mut GF,
        codepointsFilled: *mut i32,
        linesFilled: *mut i32,
    ) -> GpStatus;
}

/// RectF из GDI+ (4 × f32, без выравнивания).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct GF {
    pub X: f32,
    pub Y: f32,
    pub Width: f32,
    pub Height: f32,
}

impl GF {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> GF {
        GF {
            X: x,
            Y: y,
            Width: w,
            Height: h,
        }
    }
}

// GDI+ перечисления
pub const SMOOTH_MODE_AA: i32 = 4; // SmoothingModeAntiAlias
pub const SMOOTH_MODE_NONE: i32 = 3;
pub const TEXT_AA: i32 = 4; // TextRenderingHintAntiAlias
pub const TEXT_AA_GRID: i32 = 3;
pub const UNIT_PIXEL: i32 = 2;
pub const FONT_STYLE_BOLD: i32 = 1;
pub const LINECAP_ROUND: i32 = 2;
pub const FILL_MODE_WINDING: i32 = 1;
pub const STATUS_OK: GpStatus = 0;

// ---------- вспомогательное ----------
pub fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub unsafe fn wide_to_string(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *p.add(len) != 0 {
        len += 1;
        if len > 1 << 20 {
            break;
        }
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
}

/// COLORREF = 0x00BBGGRR
pub fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as COLORREF) | ((g as COLORREF) << 8) | ((b as COLORREF) << 16)
}

/// ARGB для GDI+ = 0xAARRGGBB
pub fn argb(a: u8, r: u8, g: u8, b: u8) -> u32 {
    ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | b as u32
}

/// Разбор "#AARRGGBB" / "#RRGGBB" → (a, r, g, b)
pub fn parse_color(s: &str, def: (u8, u8, u8, u8)) -> (u8, u8, u8, u8) {
    let t = s.trim().trim_start_matches('#');
    let hex = |a: usize| u8::from_str_radix(&t[a..a + 2], 16).unwrap_or(0);
    match t.len() {
        6 => (255, hex(0), hex(2), hex(4)),
        8 => (hex(0), hex(2), hex(4), hex(6)),
        _ => def,
    }
}
