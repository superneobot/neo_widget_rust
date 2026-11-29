//! Обёртка над GDI+: запуск, кисти, скруглённые прямоугольники, текст.
use crate::win::*;
use std::os::raw::c_void;
use std::ptr;

static mut TOKEN: ULONG_PTR = 0;

pub unsafe fn startup() {
    let input = GdiplusStartupInput {
        GdiplusVersion: 1,
        DebugEventCallback: ptr::null_mut(),
        SuppressBackgroundThread: 0,
        SuppressExternalCodecs: 0,
    };
    if GdiplusStartup(&raw mut TOKEN, &input, ptr::null_mut()) != STATUS_OK {
        crate::config::log("GdiplusStartup failed");
    }
}

pub unsafe fn shutdown() {
    GdiplusShutdown(TOKEN);
}

/// Рисование в заданный HDC. Все координаты — в пикселях.
pub struct Painter {
    g: *mut c_void,
    family: *mut c_void,
    font_scale: f32,
}

impl Painter {
    pub fn set_font_scale(&mut self, scale: f32) {
        self.font_scale = scale.max(0.1);
    }

    pub fn raw(&self) -> *mut c_void {
        self.g
    }

    pub unsafe fn from_hdc(hdc: HDC) -> Option<Painter> {
        let mut g: *mut c_void = ptr::null_mut();
        if GdipCreateFromHdc(hdc, &mut g) != STATUS_OK || g.is_null() {
            return None;
        }
        GdipSetSmoothingMode(g, SMOOTH_MODE_AA);
        GdipSetTextRenderingHint(g, TEXT_AA);
        GdipSetPixelOffsetMode(g, 0);

        let mut family: *mut c_void = ptr::null_mut();
        let name = w("Segoe UI");
        GdipCreateFontFamilyFromName(name.as_ptr(), ptr::null(), &mut family);
        Some(Painter {
            g,
            family,
            font_scale: 1.0,
        })
    }

    pub unsafe fn clear(&self, color: u32) {
        GdipGraphicsClear(self.g, color);
    }

    unsafe fn brush(&self, color: u32) -> *mut c_void {
        let mut b: *mut c_void = ptr::null_mut();
        GdipCreateSolidFill(color, &mut b);
        b
    }

    pub unsafe fn fill_round_rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, color: u32) {
        let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
        if r < 1.0 {
            self.fill_rect(x, y, w, h, color);
            return;
        }
        let mut path: *mut c_void = ptr::null_mut();
        if GdipCreatePath(FILL_MODE_WINDING, &mut path) != STATUS_OK {
            return;
        }
        let d = r * 2.0;
        GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
        GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
        GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
        GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
        GdipClosePathFigure(path);
        let b = self.brush(color);
        if !b.is_null() {
            GdipFillPath(self.g, b, path);
            GdipDeleteBrush(b);
        }
        GdipDeletePath(path);
    }

    pub unsafe fn fill_rect(&self, x: f32, y: f32, w: f32, h: f32, color: u32) {
        let b = self.brush(color);
        if !b.is_null() {
            GdipFillRectangle(self.g, b, x, y, w, h);
            GdipDeleteBrush(b);
        }
    }

    pub unsafe fn fill_ellipse(&self, x: f32, y: f32, w: f32, h: f32, color: u32) {
        let b = self.brush(color);
        if !b.is_null() {
            GdipFillEllipse(self.g, b, x, y, w, h);
            GdipDeleteBrush(b);
        }
    }

    pub unsafe fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, color: u32) {
        let mut pen: *mut c_void = ptr::null_mut();
        if GdipCreatePen1(color, width, UNIT_PIXEL, &mut pen) != STATUS_OK {
            return;
        }
        GdipSetPenStartCap(pen, LINECAP_ROUND);
        GdipSetPenEndCap(pen, LINECAP_ROUND);
        GdipDrawLine(self.g, pen, x1, y1, x2, y2);
        GdipDeletePen(pen);
    }

    fn font(&self, size: f32, bold: bool) -> *mut c_void {
        let mut font: *mut c_void = ptr::null_mut();
        let style = if bold { FONT_STYLE_BOLD } else { 0 };
        let size = size * self.font_scale;
        if self.family.is_null() || size <= 1.0 {
            return ptr::null_mut();
        }
        unsafe {
            if GdipCreateFont(self.family, size, style, UNIT_PIXEL, &mut font) != STATUS_OK {
                return ptr::null_mut();
            }
        }
        font
    }

    /// Левый верхний угол (x, y).
    pub unsafe fn text(&self, s: &str, x: f32, y: f32, size: f32, bold: bool, color: u32) {
        if s.is_empty() {
            return;
        }
        let font = self.font(size, bold);
        if font.is_null() {
            return;
        }
        let b = self.brush(color);
        if !b.is_null() {
            let wide: Vec<u16> = s.encode_utf16().collect();
            let rect = GF::new(x, y, 20000.0, 20000.0);
            GdipDrawString(
                self.g,
                wide.as_ptr(),
                wide.len() as i32,
                font,
                &rect,
                ptr::null(),
                b,
            );
            GdipDeleteBrush(b);
        }
        GdipDeleteFont(font);
    }

    /// Текст, выровненный по центру в горизонтальном диапазоне [x, x+width].
    pub unsafe fn text_center(
        &self,
        s: &str,
        x: f32,
        y: f32,
        width: f32,
        size: f32,
        bold: bool,
        color: u32,
    ) {
        let (tw, _) = self.measure(s, size, bold);
        self.text(s, x + (width - tw).max(0.0) / 2.0, y, size, bold, color);
    }

    /// Текст, выровненный по правому краю (правый край = x+width).
    pub unsafe fn text_right(
        &self,
        s: &str,
        x: f32,
        y: f32,
        width: f32,
        size: f32,
        bold: bool,
        color: u32,
    ) {
        let (tw, _) = self.measure(s, size, bold);
        self.text(s, x + (width - tw).max(0.0), y, size, bold, color);
    }

    pub unsafe fn measure(&self, s: &str, size: f32, bold: bool) -> (f32, f32) {
        if s.is_empty() {
            return (0.0, 0.0);
        }
        let font = self.font(size, bold);
        if font.is_null() {
            return (0.0, 0.0);
        }
        let wide: Vec<u16> = s.encode_utf16().collect();
        let mut bbox = GF::default();
        GdipMeasureString(
            self.g,
            wide.as_ptr(),
            wide.len() as i32,
            font,
            &GF::new(0.0, 0.0, 20000.0, 20000.0),
            ptr::null(),
            &mut bbox,
            ptr::null_mut(),
            ptr::null_mut(),
        );
        GdipDeleteFont(font);
        (bbox.Width, bbox.Height)
    }
}

impl Drop for Painter {
    fn drop(&mut self) {
        unsafe {
            if !self.family.is_null() {
                GdipDeleteFontFamily(self.family);
            }
            if !self.g.is_null() {
                GdipDeleteGraphics(self.g);
            }
        }
    }
}
