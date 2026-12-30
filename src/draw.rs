use super::*;
use windows_sys::Win32::Graphics::GdiPlus::*;
pub const BG: u32 = 0x100f17;
pub const CARD: u32 = 0x1b1925;
pub const LINE: u32 = 0x322e40;
pub const INK: u32 = 0xf6f1f7;
pub const SUB: u32 = 0xb5afc6;
pub const PEACH: u32 = 0xffad89;
pub const MINT: u32 = 0x87ddc0;
pub const LILAC: u32 = 0xb4a1ff;
const ARGB: i32 = 0x26200a;
pub struct Paint(pub *mut GpGraphics);
unsafe fn brush(c: u32) -> *mut GpBrush {
    let mut b = null_mut();
    GdipCreateSolidFill(0xff000000 | c, &mut b);
    b.cast()
}
impl Paint {
    pub unsafe fn init(&self, k: f32) {
        GdipSetSmoothingMode(self.0, SmoothingModeAntiAlias);
        GdipSetTextRenderingHint(self.0, TextRenderingHintAntiAliasGridFit);
        GdipScaleWorldTransform(self.0, k, k, 0);
        GdipGraphicsClear(self.0, BG | 0xff000000);
    }
    pub fn line(&self, x: f32, y: f32, u: f32, v: f32, c: u32, t: f32) {
        unsafe {
            let mut p = null_mut();
            GdipCreatePen1(c | 0xff000000, t, UnitWorld, &mut p);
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
        let d = 2. * r;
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
        unsafe {
            let b = brush(c);
            if r == 0. {
                GdipFillRectangle(self.0, b, x, y, w, h);
            } else {
                let p = self.path(x, y, w, h, r);
                GdipFillPath(self.0, b, p);
                GdipDeletePath(p);
            }
            GdipDeleteBrush(b);
        }
    }
    pub fn card(&self, x: f32, y: f32, w: f32, h: f32) {
        self.rect(x, y, w, h, 16., LINE);
        self.rect(x + 1., y + 1., w - 2., h - 2., 15., CARD)
    }
    pub fn hero(&self, sky: &art::Sky) {
        unsafe {
            let mut b = null_mut();
            GdipCreateBitmapFromScan0(1504, 368, 6016, ARGB, sky.0.as_ptr().cast(), &mut b);
            let p = self.path(24., 72., 752., 184., 17.);
            GdipSetClipPath(self.0, p, 0);
            GdipDrawImageRectI(self.0, b.cast(), 24, 72, 752, 184);
            GdipResetClip(self.0);
            GdipDeletePath(p);
            GdipDisposeImage(b.cast());
        }
    }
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
                4 => "Georgia",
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
        self.rect(
            x,
            y - 11.,
            40.,
            22.,
            11.,
            match (on, hover) {
                (true, true) => 0xffc29f,
                (true, false) => PEACH,
                (false, true) => 0x716980,
                _ => 0x514b64,
            },
        );
        self.dot(
            x + if on { 29. } else { 11. },
            y,
            8.,
            if on { 0x2a1d28 } else { INK },
        );
    }
    pub fn logo(&self, x: f32, y: f32) {
        self.dot(x, y, 12., PEACH);
        self.rect(x - 14., y, 28., 14., 0., BG);
        for (dy, w, c) in [(2., 30., PEACH), (7., 22., 0xf4848c), (12., 12., 0xb78eda)] {
            self.rect(x - w / 2., y + dy, w, 2.6, 1.3, c)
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
