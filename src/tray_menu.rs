//! Crisp, HiDPI-aware dark popup menu for the system tray icon.

use crate::wide;
use std::{
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    sync::OnceLock,
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::DwmSetWindowAttribute, Gdi::*, GdiPlus::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::GetDpiForSystem, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayChoice {
    None,
    Open,
    Toggle,
    Exit,
}

const MENU_W: f32 = 196.;
const HEADER_H: f32 = 34.;
const ROW_H: f32 = 34.;
const PAD: f32 = 6.;
const DIV_H: f32 = 9.;

struct MenuItem {
    id: TrayChoice,
    icon: &'static str,
    label: &'static str,
    danger: bool,
    top: f32,
}

struct MenuState {
    items: Vec<MenuItem>,
    dividers: Vec<f32>,
    status_label: &'static str,
    active: bool,
    height: f32,
    scale: f32,
    hover: Option<usize>,
    result: TrayChoice,
    done: bool,
}

impl MenuState {
    fn new(onboarded: bool, enabled: bool, scale: f32) -> Self {
        let mut y = PAD + HEADER_H;
        let mut dividers = vec![y + 4.];
        y += DIV_H;

        let mut items = Vec::new();
        items.push(MenuItem {
            id: TrayChoice::Open,
            icon: "\u{e713}",
            label: "Open dusk",
            danger: false,
            top: y,
        });
        y += ROW_H;

        if onboarded {
            items.push(MenuItem {
                id: TrayChoice::Toggle,
                icon: if enabled { "\u{e769}" } else { "\u{e768}" },
                label: if enabled { "Pause dusk" } else { "Resume dusk" },
                danger: false,
                top: y,
            });
            y += ROW_H;
        }

        dividers.push(y + 4.);
        y += DIV_H;

        items.push(MenuItem {
            id: TrayChoice::Exit,
            icon: "\u{e7e8}",
            label: "Exit dusk",
            danger: true,
            top: y,
        });
        y += ROW_H + PAD;

        Self {
            items,
            dividers,
            status_label: if onboarded && enabled {
                "dusk · Active"
            } else {
                "dusk · Paused"
            },
            active: onboarded && enabled,
            height: y,
            scale,
            hover: None,
            result: TrayChoice::None,
            done: false,
        }
    }

    fn hit(&self, x: f32, y: f32) -> Option<usize> {
        if !(PAD..MENU_W - PAD).contains(&x) {
            return None;
        }
        self.items
            .iter()
            .position(|item| y >= item.top && y < item.top + ROW_H)
    }

    unsafe fn paint(&self, hw: HWND) {
        let mut ps: PAINTSTRUCT = zeroed();
        let dc = BeginPaint(hw, &mut ps);
        let back = CreateCompatibleDC(dc);
        let mut rc: RECT = zeroed();
        GetClientRect(hw, &mut rc);
        let bmp = CreateCompatibleBitmap(dc, rc.right, rc.bottom);
        let prev = SelectObject(back, bmp);

        let mut gr: *mut GpGraphics = null_mut();
        if GdipCreateFromHDC(back, &mut gr) == 0 && !gr.is_null() {
            GdipSetSmoothingMode(gr, SmoothingModeAntiAlias);
            GdipSetTextRenderingHint(gr, TextRenderingHintAntiAliasGridFit);
            GdipScaleWorldTransform(gr, self.scale, self.scale, 0);
            GdipGraphicsClear(gr, 0xff1e_1e25);

            // Subtle outer border
            draw_outline(gr, 0.5, 0.5, MENU_W - 1., self.height - 1., 8., 0x3f3f4b);

            // Status header
            let dot_color = if self.active { 0x6ee7b7 } else { 0x90909f };
            fill_dot(gr, 20., PAD + HEADER_H / 2., 3.5, dot_color);
            draw_text(
                gr,
                self.status_label,
                32.,
                PAD + HEADER_H / 2. - 0.5,
                MENU_W - 44.,
                12.2,
                0xb2b1bf,
                1,
                0,
            );

            // Dividers
            for &dy in &self.dividers {
                draw_line(gr, 10., dy, MENU_W - 10., dy, 0x32323d);
            }

            // Menu items
            for (idx, item) in self.items.iter().enumerate() {
                let hovered = self.hover == Some(idx);
                let cy = item.top + ROW_H / 2.;
                if hovered {
                    let bg = if item.danger { 0x42282f } else { 0x362e31 };
                    fill_round_rect(
                        gr,
                        PAD,
                        item.top + 1.,
                        MENU_W - PAD * 2.,
                        ROW_H - 2.,
                        5.,
                        bg,
                    );
                }
                let (icon_col, text_col) = if item.danger {
                    if hovered {
                        (0xff9ca7, 0xff9ca7)
                    } else {
                        (0xb2b1bf, 0xf4f3f7)
                    }
                } else if hovered {
                    (0xffb18f, 0xf4f3f7)
                } else {
                    (0xb2b1bf, 0xf4f3f7)
                };
                draw_text(gr, item.icon, 10., cy, 24., 13., icon_col, 3, 1);
                draw_text(
                    gr,
                    item.label,
                    38.,
                    cy - 0.5,
                    MENU_W - 48.,
                    13.2,
                    text_col,
                    0,
                    0,
                );
            }

            GdipDeleteGraphics(gr);
        }

        BitBlt(dc, 0, 0, rc.right, rc.bottom, back, 0, 0, SRCCOPY);
        SelectObject(back, prev);
        DeleteObject(bmp);
        DeleteDC(back);
        EndPaint(hw, &ps);
    }
}

unsafe fn make_brush(rgb: u32) -> *mut GpBrush {
    let mut b = null_mut();
    GdipCreateSolidFill(0xff00_0000 | rgb, &mut b);
    b.cast()
}

unsafe fn rounded_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> *mut GpPath {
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

unsafe fn fill_round_rect(gr: *mut GpGraphics, x: f32, y: f32, w: f32, h: f32, r: f32, rgb: u32) {
    let b = make_brush(rgb);
    let p = rounded_path(x, y, w, h, r);
    GdipFillPath(gr, b, p);
    GdipDeletePath(p);
    GdipDeleteBrush(b);
}

unsafe fn draw_outline(gr: *mut GpGraphics, x: f32, y: f32, w: f32, h: f32, r: f32, rgb: u32) {
    let p = rounded_path(x, y, w, h, r);
    let mut pen = null_mut();
    GdipCreatePen1(0xff00_0000 | rgb, 1., UnitWorld, &mut pen);
    GdipDrawPath(gr, pen, p);
    GdipDeletePen(pen);
    GdipDeletePath(p);
}

unsafe fn draw_line(gr: *mut GpGraphics, x: f32, y: f32, u: f32, v: f32, rgb: u32) {
    let mut pen = null_mut();
    GdipCreatePen1(0xff00_0000 | rgb, 1., UnitWorld, &mut pen);
    GdipDrawLine(gr, pen, x, y, u, v);
    GdipDeletePen(pen);
}

unsafe fn fill_dot(gr: *mut GpGraphics, x: f32, y: f32, r: f32, rgb: u32) {
    let b = make_brush(rgb);
    GdipFillEllipse(gr, b, x - r, y - r, r * 2., r * 2.);
    GdipDeleteBrush(b);
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_text(
    gr: *mut GpGraphics,
    s: &str,
    x: f32,
    y: f32,
    w: f32,
    size: f32,
    rgb: u32,
    weight: i32,
    align: i32,
) {
    let mut family = null_mut();
    let face = match weight {
        1 => "Segoe UI Semibold",
        3 => "Segoe Fluent Icons",
        _ => "Segoe UI",
    };
    if GdipCreateFontFamilyFromName(wide(face).as_ptr(), null_mut(), &mut family) != 0 {
        GdipCreateFontFamilyFromName(w!("Segoe UI"), null_mut(), &mut family);
    }
    let mut font = null_mut();
    GdipCreateFont(family, size, 0, UnitPixel, &mut font);
    let mut fmt = null_mut();
    GdipCreateStringFormat(0x1000, 0, &mut fmt);
    GdipSetStringFormatAlign(fmt, align);
    GdipSetStringFormatLineAlign(fmt, 1);
    GdipSetStringFormatTrimming(fmt, 3);
    let b = make_brush(rgb);
    let r = RectF {
        X: x,
        Y: y - size * 0.9,
        Width: w,
        Height: size * 1.8,
    };
    let v = wide(s);
    GdipDrawString(gr, v.as_ptr(), -1, font, &r, fmt, b);
    GdipDeleteStringFormat(fmt);
    GdipDeleteFont(font);
    GdipDeleteFontFamily(family);
    GdipDeleteBrush(b);
}

unsafe extern "system" fn menu_wnd(hw: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hw, GWLP_USERDATA) as *mut MenuState;
    if msg == WM_ERASEBKGND {
        return 1;
    }
    if ptr.is_null() {
        return DefWindowProcW(hw, msg, wp, lp);
    }
    let state = &mut *ptr;
    match msg {
        WM_PAINT => {
            state.paint(hw);
            0
        }
        WM_ACTIVATE if (wp as u16) == (WA_INACTIVE as u16) => {
            state.done = true;
            0
        }
        WM_MOUSEMOVE => {
            let x = (lp as i16) as f32 / state.scale;
            let y = ((lp >> 16) as i16) as f32 / state.scale;
            let next = state.hit(x, y);
            SetCursor(LoadCursorW(
                null_mut(),
                if next.is_some() { IDC_HAND } else { IDC_ARROW },
            ));
            if next != state.hover {
                state.hover = next;
                InvalidateRect(hw, null(), 0);
            }
            0
        }
        WM_LBUTTONUP => {
            let x = (lp as i16) as f32 / state.scale;
            let y = ((lp >> 16) as i16) as f32 / state.scale;
            if let Some(idx) = state.hit(x, y) {
                state.result = state.items[idx].id;
            }
            state.done = true;
            0
        }
        WM_KEYDOWN => {
            match wp as u16 {
                VK_ESCAPE => state.done = true,
                VK_UP => {
                    let n = state.items.len();
                    state.hover = Some(state.hover.map_or(n - 1, |i| (i + n - 1) % n));
                    InvalidateRect(hw, null(), 0);
                }
                VK_DOWN => {
                    let n = state.items.len();
                    state.hover = Some(state.hover.map_or(0, |i| (i + 1) % n));
                    InvalidateRect(hw, null(), 0);
                }
                VK_RETURN => {
                    if let Some(idx) = state.hover {
                        state.result = state.items[idx].id;
                        state.done = true;
                    }
                }
                _ => {}
            }
            0
        }
        _ => DefWindowProcW(hw, msg, wp, lp),
    }
}

pub unsafe fn show(owner: HWND, onboarded: bool, enabled: bool) -> TrayChoice {
    static REGISTERED: OnceLock<bool> = OnceLock::new();
    let cls = w!("DuskTrayMenu");
    let instance = GetModuleHandleW(null());
    REGISTERED.get_or_init(|| {
        let wc = WNDCLASSW {
            lpfnWndProc: Some(menu_wnd),
            hInstance: instance,
            lpszClassName: cls,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            style: CS_DROPSHADOW,
            ..zeroed()
        };
        RegisterClassW(&wc) != 0
    });

    let mut token = 0usize;
    let mut gdi: GdiplusStartupInput = zeroed();
    gdi.GdiplusVersion = 1;
    if GdiplusStartup(&mut token, &gdi, null_mut()) != 0 {
        return TrayChoice::None;
    }

    let mut cursor: POINT = zeroed();
    GetCursorPos(&mut cursor);

    let scale = (GetDpiForSystem() as f32 / 96.).max(1.0);
    let mut state = MenuState::new(onboarded, enabled, scale);
    let pw = (MENU_W * scale).round() as i32;
    let ph = (state.height * scale).round() as i32;

    let mut work: RECT = zeroed();
    let mon = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    if !mon.is_null() && GetMonitorInfoW(mon, &mut mi) != 0 {
        work = mi.rcWork;
    } else {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut RECT).cast(), 0);
    }

    let margin = (8. * scale).round() as i32;
    let mut px = cursor.x;
    if px + pw + margin > work.right {
        px = (cursor.x - pw).max(work.left + margin);
    }
    let mut py = cursor.y - ph - margin;
    if py < work.top + margin {
        py = (cursor.y + margin).min(work.bottom - ph - margin);
    }

    let hw = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        cls,
        w!(""),
        WS_POPUP,
        px,
        py,
        pw,
        ph,
        owner,
        null_mut(),
        instance,
        null(),
    );

    let choice = if !hw.is_null() {
        SetWindowLongPtrW(hw, GWLP_USERDATA, (&mut state as *mut MenuState) as isize);
        DwmSetWindowAttribute(hw, 33, (&2i32 as *const i32).cast(), 4);
        ShowWindow(hw, SW_SHOWNORMAL);
        SetForegroundWindow(hw);

        let mut msg: MSG = zeroed();
        while !state.done && GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let chosen = state.result;
        SetWindowLongPtrW(hw, GWLP_USERDATA, 0);
        DestroyWindow(hw);
        PostMessageW(owner, WM_NULL, 0, 0);
        chosen
    } else {
        TrayChoice::None
    };

    GdiplusShutdown(token);
    choice
}
