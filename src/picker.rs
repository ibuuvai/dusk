//! In-window modal picker for adding running or installed apps with real icons and live search.

use crate::apps::{AppEntry, IconCache};
use crate::draw::{Paint, GREEN, INK, PEACH, SUB};
use crate::settings::Settings;
use crate::{H, W};

pub const MODAL_X: f32 = 46.;
pub const MODAL_Y: f32 = 34.;
pub const MODAL_W: f32 = 556.;
pub const MODAL_H: f32 = 418.;

const LIST_X: f32 = MODAL_X + 18.;
const LIST_Y: f32 = MODAL_Y + 104.;
const LIST_W: f32 = MODAL_W - 36.;
const ROW_H: f32 = 50.;
const VISIBLE_ROWS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickerFilter {
    Running,
    Installed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickerHit {
    Backdrop,
    ModalBody,
    Close,
    ClearSearch,
    Filter(PickerFilter),
    Row(usize),
    Browse,
    Done,
}

pub struct AppPicker {
    pub apps: Vec<AppEntry>,
    pub filter: PickerFilter,
    pub query: String,
    pub scroll: usize,
    pub cursor: usize,
    filtered: Vec<usize>,
}

impl AppPicker {
    pub fn new(apps: Vec<AppEntry>) -> Self {
        let has_running = apps.iter().any(|a| a.running);
        let filter = if has_running {
            PickerFilter::Running
        } else {
            PickerFilter::Installed
        };
        let mut picker = Self {
            apps,
            filter,
            query: String::new(),
            scroll: 0,
            cursor: 0,
            filtered: Vec::new(),
        };
        picker.rebuild();
        picker
    }

    pub fn running_count(&self) -> usize {
        self.apps.iter().filter(|a| a.running).count()
    }

    pub fn installed_count(&self) -> usize {
        self.apps.len()
    }

    pub fn set_filter(&mut self, filter: PickerFilter) {
        if self.filter != filter {
            self.filter = filter;
            self.scroll = 0;
            self.cursor = 0;
            self.rebuild();
        }
    }

    pub fn push_char(&mut self, ch: char) {
        if self.query.len() < 64 && !ch.is_control() {
            self.query.push(ch);
            self.scroll = 0;
            self.cursor = 0;
            self.rebuild();
        }
    }

    pub fn backspace(&mut self) {
        if self.query.pop().is_some() {
            self.scroll = 0;
            self.cursor = 0;
            self.rebuild();
        }
    }

    pub fn clear_query(&mut self) {
        if !self.query.is_empty() {
            self.query.clear();
            self.scroll = 0;
            self.cursor = 0;
            self.rebuild();
        }
    }

    pub fn scroll_by(&mut self, delta: isize) {
        let max_scroll = self.filtered.len().saturating_sub(VISIBLE_ROWS);
        self.scroll = self.scroll.saturating_add_signed(delta).min(max_scroll);
        if self.cursor < self.scroll {
            self.cursor = self.scroll;
        } else if self.cursor >= self.scroll + VISIBLE_ROWS {
            self.cursor = (self.scroll + VISIBLE_ROWS).saturating_sub(1);
        }
    }

    pub fn move_cursor(&mut self, delta: isize) {
        if self.filtered.is_empty() {
            return;
        }
        self.cursor = self
            .cursor
            .saturating_add_signed(delta)
            .min(self.filtered.len() - 1);
        if self.cursor < self.scroll {
            self.scroll = self.cursor;
        } else if self.cursor >= self.scroll + VISIBLE_ROWS {
            self.scroll = self.cursor + 1 - VISIBLE_ROWS;
        }
    }

    pub fn selected_entry(&self, filtered_index: usize) -> Option<&AppEntry> {
        self.filtered
            .get(filtered_index)
            .and_then(|&idx| self.apps.get(idx))
    }

    pub fn cursor_entry(&self) -> Option<&AppEntry> {
        self.selected_entry(self.cursor)
    }

    fn rebuild(&mut self) {
        let q = self.query.trim().to_ascii_lowercase();
        self.filtered.clear();
        for (idx, app) in self.apps.iter().enumerate() {
            let matches_tab = if !q.is_empty() {
                true
            } else {
                match self.filter {
                    PickerFilter::Running => app.running,
                    PickerFilter::Installed => true,
                }
            };
            if !matches_tab {
                continue;
            }
            if !q.is_empty() {
                let matches_query = app.name.to_ascii_lowercase().contains(&q)
                    || app.exe.contains(&q)
                    || app.source.label().to_ascii_lowercase().contains(&q);
                if !matches_query {
                    continue;
                }
            }
            self.filtered.push(idx);
        }
        let max_scroll = self.filtered.len().saturating_sub(VISIBLE_ROWS);
        self.scroll = self.scroll.min(max_scroll);
        if self.filtered.is_empty() {
            self.cursor = 0;
        } else {
            self.cursor = self.cursor.min(self.filtered.len() - 1);
        }
    }

    pub fn hit(&self, x: f32, y: f32) -> PickerHit {
        if !(MODAL_X..MODAL_X + MODAL_W).contains(&x) || !(MODAL_Y..MODAL_Y + MODAL_H).contains(&y)
        {
            return PickerHit::Backdrop;
        }
        // Close button
        if in_rect(x, y, MODAL_X + MODAL_W - 44., MODAL_Y + 12., 32., 30.) {
            return PickerHit::Close;
        }
        // Clear search button
        if !self.query.is_empty() && in_rect(x, y, LIST_X + 298., MODAL_Y + 56., 26., 34.) {
            return PickerHit::ClearSearch;
        }
        // Segmented filter buttons
        let tab_x = LIST_X + 334.;
        let tab_y = MODAL_Y + 56.;
        if in_rect(x, y, tab_x, tab_y, 92., 34.) {
            return PickerHit::Filter(PickerFilter::Running);
        }
        if in_rect(x, y, tab_x + 92., tab_y, 94., 34.) {
            return PickerHit::Filter(PickerFilter::Installed);
        }
        // Footer buttons
        let footer_y = MODAL_Y + MODAL_H - 48.;
        if in_rect(x, y, LIST_X, footer_y, 138., 34.) {
            return PickerHit::Browse;
        }
        if in_rect(x, y, LIST_X + LIST_W - 92., footer_y, 92., 34.) {
            return PickerHit::Done;
        }
        // App rows
        let list_h = VISIBLE_ROWS as f32 * ROW_H;
        if in_rect(x, y, LIST_X, LIST_Y, LIST_W - 8., list_h) {
            let row = ((y - LIST_Y) / ROW_H) as usize;
            let idx = self.scroll + row;
            if idx < self.filtered.len() {
                return PickerHit::Row(idx);
            }
        }
        PickerHit::ModalBody
    }

    pub fn draw(
        &self,
        g: &Paint,
        cfg: &Settings,
        icons: &mut IconCache,
        hover: Option<PickerHit>,
        keyboard: bool,
    ) {
        // Dimmed backdrop
        g.rect_argb(0., 0., W, H, 0., 0xb80b_0b0e);

        // Modal shadow & surface
        g.rect_argb(
            MODAL_X + 2.,
            MODAL_Y + 6.,
            MODAL_W,
            MODAL_H,
            11.,
            0x8800_0000,
        );
        g.rect(MODAL_X, MODAL_Y, MODAL_W, MODAL_H, 10., 0x1b1b21);
        g.outline(MODAL_X, MODAL_Y, MODAL_W, MODAL_H, 10., 0x3c3c47);

        // Header
        g.bold(
            "Add apps to keep open",
            LIST_X,
            MODAL_Y + 27.,
            360.,
            16.,
            INK,
        );
        let close_hover = hover == Some(PickerHit::Close);
        if close_hover {
            g.rect(
                MODAL_X + MODAL_W - 44.,
                MODAL_Y + 12.,
                32.,
                30.,
                5.,
                0x2f2f39,
            );
        }
        g.icon(
            "\u{e8bb}",
            MODAL_X + MODAL_W - 28.,
            MODAL_Y + 27.,
            11.5,
            if close_hover { INK } else { SUB },
        );

        // Search input
        let search_w = 324.;
        let search_y = MODAL_Y + 56.;
        g.rect(LIST_X, search_y, search_w, 34., 6., 0x131317);
        g.outline(
            LIST_X,
            search_y,
            search_w,
            34.,
            6.,
            if self.query.is_empty() {
                0x3a3a45
            } else {
                0x6e554c
            },
        );
        g.icon("\u{e721}", LIST_X + 18., search_y + 17., 13., SUB);
        if self.query.is_empty() {
            g.label(
                "Search apps…",
                LIST_X + 34.,
                search_y + 16.,
                search_w - 46.,
                13.,
                0x757584,
            );
            // Subtle caret indicator at start of search input
            g.rect(LIST_X + 35., search_y + 9., 1.5, 16., 0., PEACH);
        } else {
            g.label(
                &self.query,
                LIST_X + 34.,
                search_y + 16.,
                search_w - 64.,
                13.,
                INK,
            );
            let tw = g.measure_text(&self.query, 13., 0).min(search_w - 66.);
            g.rect(LIST_X + 34. + tw, search_y + 9., 1.5, 16., 0., PEACH);

            let clear_hover = hover == Some(PickerHit::ClearSearch);
            g.icon(
                "\u{e8bb}",
                LIST_X + search_w - 14.,
                search_y + 17.,
                10.,
                if clear_hover { INK } else { SUB },
            );
        }

        // Segmented filter: Running | Installed
        let tab_x = LIST_X + 334.;
        let tab_w = 186.;
        g.rect(tab_x, search_y, tab_w, 34., 6., 0x131317);
        g.outline(tab_x, search_y, tab_w, 34., 6., 0x33333d);
        let showing_all_search = !self.query.trim().is_empty();
        for (filter, fx, fw, label) in [
            (
                PickerFilter::Running,
                tab_x + 3.,
                89.,
                format!("Running ({})", self.running_count()),
            ),
            (
                PickerFilter::Installed,
                tab_x + 94.,
                89.,
                format!("All ({})", self.installed_count()),
            ),
        ] {
            let active = !showing_all_search && self.filter == filter;
            let hovered = hover == Some(PickerHit::Filter(filter));
            if active {
                g.rect(fx, search_y + 3., fw, 28., 4.5, 0x2c2c36);
            } else if hovered {
                g.rect(fx, search_y + 3., fw, 28., 4.5, 0x212129);
            }
            g.text(
                &label,
                fx,
                search_y + 16.,
                fw,
                12.,
                if active { INK } else { SUB },
                if active { 1 } else { 0 },
                1,
            );
        }

        // List container
        let list_h = VISIBLE_ROWS as f32 * ROW_H;
        g.rect(LIST_X, LIST_Y, LIST_W, list_h, 8., 0x16161b);
        g.outline(LIST_X, LIST_Y, LIST_W, list_h, 8., 0x2d2d36);

        if self.filtered.is_empty() {
            let (title, subtitle) = if !self.query.trim().is_empty() {
                (
                    "No matching apps",
                    "Try another name or use Browse .exe… below.",
                )
            } else if self.filter == PickerFilter::Running {
                (
                    "No open apps to add right now",
                    "Switch to All to pick installed apps, or browse for an .exe.",
                )
            } else {
                (
                    "No apps found",
                    "Use Browse .exe… below to pick any executable.",
                )
            };
            g.icon(
                "\u{e721}",
                MODAL_X + MODAL_W / 2.,
                LIST_Y + 86.,
                24.,
                0x5c5c6b,
            );
            g.text(title, LIST_X, LIST_Y + 124., LIST_W, 14.5, INK, 1, 1);
            g.text(subtitle, LIST_X, LIST_Y + 148., LIST_W, 12.5, SUB, 0, 1);
        } else {
            let has_scroll = self.filtered.len() > VISIBLE_ROWS;
            let row_w = if has_scroll {
                LIST_W - 14.
            } else {
                LIST_W - 8.
            };
            let end = (self.scroll + VISIBLE_ROWS).min(self.filtered.len());
            for (slot, fi) in (self.scroll..end).enumerate() {
                let app = &self.apps[self.filtered[fi]];
                let top = LIST_Y + slot as f32 * ROW_H;
                let cy = top + ROW_H / 2.;
                let is_added = cfg.has_exe(&app.exe);
                let is_hover = hover == Some(PickerHit::Row(fi)) || (keyboard && self.cursor == fi);

                if slot > 0 {
                    g.line(LIST_X + 10., top, LIST_X + row_w - 2., top, 0x25252e, 1.);
                }
                if is_hover {
                    g.rect(LIST_X + 4., top + 3., row_w, ROW_H - 6., 6., 0x25252f);
                }

                // Real Windows app icon
                let bmp = icons.get(app.icon_source());
                g.app_icon(bmp, LIST_X + 28., cy, 28.);

                // Friendly display name
                g.bold(&app.name, LIST_X + 52., cy - 8., row_w - 146., 13.5, INK);

                // Subtitle: exe + source/running tag
                let tag = if app.running && app.source.label() == "Running" {
                    "Running".to_owned()
                } else if app.running {
                    format!("{} · Running", app.source.label())
                } else {
                    app.source.label().to_owned()
                };
                let subtitle = format!("{}  ·  {}", app.exe, tag);
                if app.running {
                    g.dot(LIST_X + 56., cy + 10., 3., GREEN);
                    g.label(
                        &subtitle,
                        LIST_X + 64.,
                        cy + 9.,
                        row_w - 158.,
                        11.5,
                        0x8e8e9d,
                    );
                } else {
                    g.label(
                        &subtitle,
                        LIST_X + 52.,
                        cy + 9.,
                        row_w - 146.,
                        11.5,
                        0x8e8e9d,
                    );
                }

                // Right action pill: "+ Add" or "✓ Added"
                let pill_w = 78.;
                let pill_h = 28.;
                let pill_x = LIST_X + row_w - pill_w - 8.;
                let pill_y = cy - pill_h / 2.;
                if is_added {
                    g.rect(pill_x, pill_y, pill_w, pill_h, 6., 0x352826);
                    g.outline(pill_x, pill_y, pill_w, pill_h, 6., 0x6a493f);
                    g.icon("\u{e73e}", pill_x + 16., cy, 11., PEACH);
                    g.text(
                        "Added",
                        pill_x + 22.,
                        cy - 1.,
                        pill_w - 26.,
                        12.,
                        PEACH,
                        1,
                        1,
                    );
                } else {
                    g.rect(
                        pill_x,
                        pill_y,
                        pill_w,
                        pill_h,
                        6.,
                        if is_hover { 0x363643 } else { 0x262630 },
                    );
                    g.outline(
                        pill_x,
                        pill_y,
                        pill_w,
                        pill_h,
                        6.,
                        if is_hover { 0x525264 } else { 0x3b3b48 },
                    );
                    g.icon("\u{e710}", pill_x + 18., cy, 10.5, INK);
                    g.text("Add", pill_x + 22., cy - 1., pill_w - 28., 12., INK, 1, 1);
                }
            }

            if has_scroll {
                let track_h = list_h - 16.;
                let thumb_h = (track_h * VISIBLE_ROWS as f32 / self.filtered.len() as f32).max(24.);
                let max_scroll = (self.filtered.len() - VISIBLE_ROWS) as f32;
                let thumb_y = LIST_Y + 8. + (track_h - thumb_h) * (self.scroll as f32 / max_scroll);
                g.rect(
                    LIST_X + LIST_W - 6.,
                    LIST_Y + 8.,
                    3.,
                    track_h,
                    1.5,
                    0x272730,
                );
                g.rect(LIST_X + LIST_W - 6., thumb_y, 3., thumb_h, 1.5, 0x5e5e6e);
            }
        }

        // Footer divider & buttons
        let footer_top = MODAL_Y + MODAL_H - 60.;
        g.line(
            MODAL_X + 1.,
            footer_top,
            MODAL_X + MODAL_W - 1.,
            footer_top,
            0x2c2c35,
            1.,
        );

        let footer_btn_y = MODAL_Y + MODAL_H - 48.;
        let browse_hover = hover == Some(PickerHit::Browse);
        g.rect(
            LIST_X,
            footer_btn_y,
            138.,
            34.,
            6.,
            if browse_hover { 0x363642 } else { 0x26262f },
        );
        g.outline(LIST_X, footer_btn_y, 138., 34., 6., 0x40404c);
        g.icon("\u{e8da}", LIST_X + 20., footer_btn_y + 17., 13., INK);
        g.text(
            "Browse .exe…",
            LIST_X + 30.,
            footer_btn_y + 16.,
            102.,
            13.,
            INK,
            1,
            1,
        );

        let done_x = LIST_X + LIST_W - 92.;
        let done_hover = hover == Some(PickerHit::Done);
        g.rect(
            done_x,
            footer_btn_y,
            92.,
            34.,
            6.,
            if done_hover { 0xffc4aa } else { PEACH },
        );
        g.text(
            "Done",
            done_x,
            footer_btn_y + 16.,
            92.,
            13.5,
            0x341e19,
            1,
            1,
        );
    }
}

fn in_rect(x: f32, y: f32, rx: f32, ry: f32, rw: f32, rh: f32) -> bool {
    x >= rx && y >= ry && x < rx + rw && y < ry + rh
}
