use super::*;
use windows_sys::Win32::Graphics::GdiPlus::*;

pub const BG: u32 = 0x151518;
pub const CARD: u32 = 0x1d1d22;
pub const LINE: u32 = 0x34343c;
pub const INK: u32 = 0xf4f3f7;
pub const SUB: u32 = 0xb2b1bf;
pub const PEACH: u32 = 0xffb18f;
pub const LILAC: u32 = 0xb8a9ff;
pub const GREEN: u32 = 0x6ee7b7;
const ARGB: i32 = 0x26200a;

pub struct Paint(pub *mut GpGraphics);

pub struct Logo(*mut GpBitmap);

impl Logo {
    pub fn load() -> Self {
        let mut bitmap = null_mut();
        unsafe {
            let icon = LoadImageW(
                null_mut(),
                wide(&sibling("dusk.ico").to_string_lossy()).as_ptr(),
                IMAGE_ICON,
                64,
                64,
                LR_LOADFROMFILE,
            );
            if !icon.is_null() {
                GdipCreateBitmapFromHICON(icon, &mut bitmap);
                DestroyIcon(icon);
            }
        }
        Self(bitmap)
    }
}

impl Drop for Logo {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                GdipDisposeImage(self.0.cast());
            }
        }
    }
}

unsafe fn brush(c: u32) -> *mut GpBrush {
    brush_argb(0xff00_0000 | c)
}

unsafe fn brush_argb(argb: u32) -> *mut GpBrush {
    let mut b = null_mut();
    GdipCreateSolidFill(argb, &mut b);
    b.cast()
}

impl Paint {
    pub unsafe fn init(&self, k: f32) {
        GdipSetSmoothingMode(self.0, SmoothingModeAntiAlias);
        GdipSetTextRenderingHint(self.0, TextRenderingHintAntiAliasGridFit);
        GdipScaleWorldTransform(self.0, k, k, 0);
        GdipGraphicsClear(self.0, BG | 0xff00_0000);
    }

    pub fn line(&self, x: f32, y: f32, u: f32, v: f32, c: u32, t: f32) {
        unsafe {
            let mut p = null_mut();
            GdipCreatePen1(c | 0xff00_0000, t, UnitWorld, &mut p);
            GdipDrawLine(self.0, p, x, y, u, v);
            GdipDeletePen(p);
        }
    }

    pub fn dot(&self, x: f32, y: f32, r: f32, c: u32) {
        unsafe {
            let b = brush(c);
            GdipFillEllipse(self.0, b, x - r, y - r, r * 2., r * 2.);
            GdipDeleteBrush(b);
        }
    }

    unsafe fn path(&self, x: f32, y: f32, w: f32, h: f32, r: f32) -> *mut GpPath {
        let mut p = null_mut();
        GdipCreatePath(FillModeWinding, &mut p);
        let d = (2. * r).min(w).min(h);
        for (a, b, ang) in [
            (x, y, 180.),
            (x + w - d, y, 270.),
            (x + w - d, y + h - d, 0.),
            (x, y + h - d, 90.),
        ] {
            GdipAddPathArc(p, a, b, d, d, ang, 90.);
        }
        GdipClosePathFigure(p);
        p
    }

    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, c: u32) {
        self.rect_argb(x, y, w, h, r, 0xff00_0000 | c);
    }

    pub fn rect_argb(&self, x: f32, y: f32, w: f32, h: f32, r: f32, argb: u32) {
        unsafe {
            let b = brush_argb(argb);
            if r <= 0. {
                GdipFillRectangle(self.0, b, x, y, w, h);
            } else {
                let p = self.path(x, y, w, h, r);
                GdipFillPath(self.0, b, p);
                GdipDeletePath(p);
            }
            GdipDeleteBrush(b);
        }
    }

    pub fn outline(&self, x: f32, y: f32, w: f32, h: f32, r: f32, c: u32) {
        unsafe {
            let path = self.path(x, y, w, h, r);
            let mut pen = null_mut();
            GdipCreatePen1(c | 0xff00_0000, 1., UnitWorld, &mut pen);
            GdipDrawPath(self.0, pen, path);
            GdipDeletePen(pen);
            GdipDeletePath(path);
        }
    }

    pub fn card(&self, x: f32, y: f32, w: f32, h: f32) {
        self.rect(x, y, w, h, 8., CARD);
        self.outline(x, y, w, h, 8., LINE);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &self,
        s: &str,
        x: f32,
        y: f32,
        w: f32,
        size: f32,
        c: u32,
        weight: i32,
        align: i32,
    ) {
        unsafe {
            let mut family = null_mut();
            let face = match weight {
                1 => "Segoe UI Semibold",
                2 => "Segoe UI",
                3 => "Segoe Fluent Icons",
                _ => "Segoe UI",
            };
            if GdipCreateFontFamilyFromName(wide(face).as_ptr(), null_mut(), &mut family) != 0 {
                GdipCreateFontFamilyFromName(w!("Segoe UI"), null_mut(), &mut family);
            }
            let mut font = null_mut();
            GdipCreateFont(
                family,
                size,
                if weight == 2 { 1 } else { 0 },
                UnitPixel,
                &mut font,
            );
            let mut fmt = null_mut();
            GdipCreateStringFormat(0x1000, 0, &mut fmt);
            GdipSetStringFormatAlign(fmt, align);
            GdipSetStringFormatLineAlign(fmt, 1);
            GdipSetStringFormatTrimming(fmt, 3);
            let b = brush(c);
            let r = RectF {
                X: x,
                Y: y - size * 0.9,
                Width: w,
                Height: size * 1.8,
            };
            let v = wide(s);
            GdipDrawString(self.0, v.as_ptr(), -1, font, &r, fmt, b);
            GdipDeleteStringFormat(fmt);
            GdipDeleteFont(font);
            GdipDeleteFontFamily(family);
            GdipDeleteBrush(b);
        }
    }

    pub fn measure_text(&self, s: &str, size: f32, weight: i32) -> f32 {
        if s.is_empty() {
            return 0.;
        }
        unsafe {
            let mut family = null_mut();
            let face = if weight == 1 {
                "Segoe UI Semibold"
            } else {
                "Segoe UI"
            };
            if GdipCreateFontFamilyFromName(wide(face).as_ptr(), null_mut(), &mut family) != 0 {
                GdipCreateFontFamilyFromName(w!("Segoe UI"), null_mut(), &mut family);
            }
            let mut font = null_mut();
            GdipCreateFont(family, size, 0, UnitPixel, &mut font);
            let mut fmt = null_mut();
            GdipCreateStringFormat(0x1000, 0, &mut fmt);
            let layout = RectF {
                X: 0.,
                Y: 0.,
                Width: 2000.,
                Height: size * 2.,
            };
            let mut bounds: RectF = zeroed();
            let v = wide(s);
            GdipMeasureString(
                self.0,
                v.as_ptr(),
                -1,
                font,
                &layout,
                fmt,
                &mut bounds,
                null_mut(),
                null_mut(),
            );
            GdipDeleteStringFormat(fmt);
            GdipDeleteFont(font);
            GdipDeleteFontFamily(family);
            bounds.Width
        }
    }

    pub fn label(&self, s: &str, x: f32, y: f32, w: f32, size: f32, c: u32) {
        self.text(s, x, y, w, size, c, 0, 0)
    }

    pub fn bold(&self, s: &str, x: f32, y: f32, w: f32, size: f32, c: u32) {
        self.text(s, x, y, w, size, c, 1, 0)
    }

    pub fn icon(&self, ch: &str, x: f32, y: f32, size: f32, c: u32) {
        self.text(ch, x - 17., y, 34., size, c, 3, 1)
    }

    pub fn toggle(&self, x: f32, y: f32, on: bool, hover: bool) {
        let color = match (on, hover) {
            (true, true) => 0xffc4a9,
            (true, false) => PEACH,
            (false, true) => 0x696975,
            _ => 0x44444f,
        };
        self.rect(x, y - 9., 34., 18., 9., color);
        self.dot(
            x + if on { 25. } else { 9. },
            y,
            6.,
            if on { 0x351e1b } else { INK },
        );
    }

    pub fn logo(&self, logo: &Logo, x: f32, y: f32) {
        if logo.0.is_null() {
            self.icon("\u{e708}", x, y, 24., PEACH);
        } else {
            unsafe {
                GdipSetInterpolationMode(self.0, InterpolationModeHighQualityBicubic);
                GdipDrawImageRect(self.0, logo.0.cast(), x - 16., y - 16., 32., 32.);
            }
        }
    }

    /// Draw a real extracted Windows application icon, or a clean minimal glyph if unavailable.
    pub fn app_icon(&self, bitmap: *mut GpBitmap, cx: f32, cy: f32, size: f32) {
        let half = size / 2.;
        if !bitmap.is_null() {
            unsafe {
                GdipSetInterpolationMode(self.0, InterpolationModeHighQualityBicubic);
                GdipSetPixelOffsetMode(self.0, PixelOffsetModeHighQuality);
                GdipDrawImageRect(self.0, bitmap.cast(), cx - half, cy - half, size, size);
            }
        } else {
            self.rect(cx - half, cy - half, size, size, 6., 0x2a2a33);
            self.outline(cx - half, cy - half, size, size, 6., 0x3e3e4a);
            self.icon("\u{e74c}", cx, cy, size * 0.52, SUB);
        }
    }
}

pub unsafe fn snapshot(screen: &mut Screen, name: &str, k: f32) {
    let mut b = null_mut();
    let mut gr = null_mut();
    GdipCreateBitmapFromScan0((W * k) as i32, (H * k) as i32, 0, ARGB, null(), &mut b);
    GdipGetImageGraphicsContext(b.cast(), &mut gr);
    let p = Paint(gr);
    p.init(k);
    screen.draw(&p);
    GdipDeleteGraphics(gr);
    let encoder = windows_sys::core::GUID::from_u128(0x557cf4061a0411d39a730000f81ef32e);
    GdipSaveImageToFile(b.cast(), wide(name).as_ptr(), &encoder, null());
    GdipDisposeImage(b.cast());
}
