use crate::draw::{Paint, INK, LINE, PEACH, SUB};
use crate::{H, W};

#[derive(Clone)]
pub enum Value {
    Delay(u32),
    Plan(String),
    InstallPlan,
    Scope(bool),
    Browse,
    Exclude(String),
}

pub struct Item {
    pub title: String,
    pub value: Value,
}

impl Item {
    pub fn new(title: impl Into<String>, value: Value) -> Self {
        Self {
            title: title.into(),
            value,
        }
    }
}

pub struct Choices {
    pub items: Vec<Item>,
    pub cursor: usize,
    selected: Option<usize>,
    first: usize,
    x: f32,
    y: f32,
    w: f32,
}

const ROW: f32 = 32.;
const PAD: f32 = 5.;
const ROWS: usize = 7;

impl Choices {
    pub fn new(
        items: Vec<Item>,
        selected: Option<usize>,
        anchor: (f32, f32, f32, f32),
        min_width: f32,
    ) -> Self {
        let (x, y, width, height) = anchor;
        let w = width.max(min_width);
        let x = (x + width - w).clamp(8., W - w - 8.);
        let menu_height = items.len().min(ROWS) as f32 * ROW + PAD * 2.;
        let below = y + height + 4.;
        let y = if below + menu_height <= H - 8. {
            below
        } else {
            (y - menu_height - 4.).max(8.)
        };
        let cursor = selected.filter(|&index| index < items.len()).unwrap_or(0);
        let mut menu = Self {
            items,
            cursor,
            selected,
            first: 0,
            x,
            y,
            w,
        };
        menu.reveal();
        menu
    }

    pub fn at(&self, x: f32, y: f32) -> Option<usize> {
        if !(self.x..self.x + self.w).contains(&x) || y < self.y + PAD {
            return None;
        }
        let row = ((y - self.y - PAD) / ROW) as usize;
        (row < self.visible()).then_some(self.first + row)
    }

    fn visible(&self) -> usize {
        self.items.len().min(ROWS)
    }

    fn reveal(&mut self) {
        if self.cursor < self.first {
            self.first = self.cursor;
        } else if self.cursor >= self.first + self.visible() {
            self.first = self.cursor + 1 - self.visible();
        }
    }

    pub fn follow(&mut self, offset: isize) {
        self.cursor = self
            .cursor
            .saturating_add_signed(offset)
            .min(self.items.len().saturating_sub(1));
        self.reveal();
    }

    pub fn jump(&mut self, last: bool) {
        self.cursor = if last {
            self.items.len().saturating_sub(1)
        } else {
            0
        };
        self.reveal();
    }

    pub fn search(&mut self, letter: char) {
        for offset in 1..=self.items.len() {
            let index = (self.cursor + offset) % self.items.len();
            if self.items[index]
                .title
                .starts_with(|c: char| c.eq_ignore_ascii_case(&letter))
            {
                self.cursor = index;
                self.reveal();
                break;
            }
        }
    }

    pub fn draw(&self, g: &Paint, hovered: Option<usize>, keyboard: bool) {
        let h = self.visible() as f32 * ROW + PAD * 2.;
        g.rect(self.x + 1., self.y + 3., self.w, h, 8., 0x101012);
        g.rect(self.x, self.y, self.w, h, 7., 0x25252c);
        g.outline(self.x, self.y, self.w, h, 7., 0x494951);
        let highlight = hovered.or(keyboard.then_some(self.cursor));
        for (row, i) in (self.first..self.first + self.visible()).enumerate() {
            let top = self.y + PAD + row as f32 * ROW;
            let marked = self.selected == Some(i);
            if highlight == Some(i) || marked {
                g.rect(
                    self.x + 4.,
                    top + 1.,
                    self.w - 8.,
                    ROW - 2.,
                    4.,
                    if highlight == Some(i) {
                        0x3c3235
                    } else {
                        0x312a2c
                    },
                );
            }
            if marked {
                g.icon("\u{e73e}", self.x + 17., top + ROW / 2., 12., PEACH);
            }
            g.label(
                &self.items[i].title,
                self.x + 30.,
                top + ROW / 2. - 1.,
                self.w - 47.,
                13.,
                if marked { PEACH } else { INK },
            );
        }
        if self.items.len() > self.visible() {
            let track = h - 14.;
            let thumb = track * self.visible() as f32 / self.items.len() as f32;
            let y = self.y
                + 7.
                + (track - thumb) * self.first as f32 / (self.items.len() - self.visible()) as f32;
            g.rect(self.x + self.w - 5., self.y + 7., 2., track, 1., LINE);
            g.rect(self.x + self.w - 5., y, 2., thumb, 1., SUB);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_scroll_follows_keyboard_and_stays_inside_window() {
        let items = (0..12)
            .map(|i| Item::new(i.to_string(), Value::Delay(i)))
            .collect();
        let mut menu = Choices::new(items, Some(11), (500., H - 45., 100., 35.), 180.);
        assert!(menu.y > 0. && menu.y + 7. * ROW < H);
        assert_eq!(
            menu.at(menu.x + 40., menu.y + PAD + 6. * ROW + 3.),
            Some(11)
        );
        menu.jump(false);
        assert_eq!(menu.at(menu.x + 40., menu.y + PAD + 3.), Some(0));
        menu.follow(500);
        assert_eq!(menu.cursor, 11);
    }
}
