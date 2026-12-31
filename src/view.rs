use super::*;

const LEFT: f32 = 24.;
const RIGHT: f32 = W - LEFT;
const WIDTH: f32 = RIGHT - LEFT;
const MUTED: u32 = 0x90909f;
const HOVER: u32 = 0x2a2a31;
const PRIMARY_TEXT: u32 = 0x341e19;

impl Screen {
    pub fn draw(&mut self, g: &Paint) {
        self.hits.clear();
        self.header(g);
        if !self.cfg.onboarded {
            self.setup(g);
        } else if self.tab == Tab::Exclusions {
            self.games(g);
        } else {
            self.settings(g);
        }
        self.chrome(g);

        if self.keyboard {
            if let Some(&(_, x, y, w, h)) = self.hits.iter().find(|r| r.0 == self.focus) {
                g.outline(x - 2., y - 2., w + 4., h + 4., 7., PEACH);
            }
        }
    }

    fn chrome(&mut self, g: &Paint) {
        for (id, x, icon) in [
            (Minimize, W - 62., "\u{e921}"),
            (ClosePanel, W - 24., "\u{e8bb}"),
        ] {
            let hover = self.hit(id, x - 17., 10., 34., 32.);
            if hover {
                g.rect(
                    x - 17.,
                    10.,
                    34.,
                    32.,
                    5.,
                    if id == ClosePanel { 0xc94049 } else { HOVER },
                );
            }
            g.icon(icon, x, 26., 12., if hover { INK } else { SUB });
        }
    }

    fn header(&mut self, g: &Paint) {
        g.logo(34., 25.);
        g.text("dusk", 51., 24., 61., 20., INK, 2, 0);
        g.line(0., HEADER, W, HEADER, LINE, 1.);
        if !self.cfg.onboarded {
            return;
        }
        g.line(115., 17., 115., 35., LINE, 1.);
        for (tab, x, w, icon, name) in [
            (Tab::Exclusions, 132., 112., "\u{e7fc}", "Exclusions"),
            (Tab::Preferences, 252., 100., "\u{e713}", "Settings"),
        ] {
            let hover = self.hit(Navigate(tab), x, 10., w, 32.);
            let active = self.tab == tab;
            if hover {
                g.rect(x, 10., w, 32., 5., HOVER);
            }
            if active {
                g.rect(x + 9., HEADER - 2., w - 18., 2., 1., PEACH);
            }
            let color = if active || hover { INK } else { SUB };
            g.icon(icon, x + 18., 26., 15., if active { PEACH } else { color });
            g.bold(name, x + 30., 25., w - 31., 13.5, color);
        }
        let hovered = self.hit(ToggleDusk, 443., 10., 105., 32.);
        if self.online {
            let label = if self.cfg.enabled {
                "Enabled"
            } else {
                "Paused"
            };
            g.text(
                label,
                443.,
                25.,
                61.,
                13.,
                if hovered { INK } else { SUB },
                1,
                2,
            );
            g.toggle(511., 26., self.cfg.enabled, hovered);
        } else {
            g.rect(443., 10., 105., 32., 5., if hovered { HOVER } else { CARD });
            g.text("Start dusk", 443., 25., 105., 13., PEACH, 1, 1);
        }
        g.line(562., 17., 562., 35., LINE, 1.);
    }

    fn button(
        &mut self,
        g: &Paint,
        id: Action,
        caption: &str,
        x: f32,
        y: f32,
        width: f32,
        primary: bool,
    ) {
        let hover = self.hit(id, x, y - 17., width, 34.);
        let (fill, text) = if primary {
            (if hover { 0xffc4aa } else { PEACH }, PRIMARY_TEXT)
        } else {
            (if hover { 0x393943 } else { 0x292930 }, INK)
        };
        g.rect(x, y - 17., width, 34., 6., fill);
        if !primary {
            g.outline(x, y - 17., width, 34., 6., 0x42424c);
        }
        let offset = if id == AddGame {
            g.icon("\u{e710}", x + 20., y, 13., text);
            18.
        } else {
            0.
        };
        g.text(
            caption,
            x + offset,
            y - 1.,
            width - offset,
            13.5,
            text,
            1,
            1,
        );
    }

    fn dropdown(&mut self, g: &Paint, id: Action, y: f32, width: f32, value: &str) {
        let x = RIGHT - width - 16.;
        let hover = self.hit(id, x, y - 16., width, 32.);
        g.rect(
            x,
            y - 16.,
            width,
            32.,
            5.,
            if hover { 0x34343e } else { 0x27272e },
        );
        g.outline(
            x,
            y - 16.,
            width,
            32.,
            5.,
            if hover { 0x575761 } else { 0x404049 },
        );
        g.label(value, x + 9., y - 1., width - 39., 13., INK);
        g.icon("\u{e70d}", x + width - 17., y, 11., SUB);
    }

    fn preferences(&mut self, g: &Paint, first: f32, step: f32) {
        let timer = first;
        let power = first + step;
        let awake = power + step;
        let include = !self.cfg.onboarded;
        let rows = if include { 4. } else { 3. };
        g.card(LEFT, first - step / 2., WIDTH, step * rows);
        for (y, icon, title, desc) in [
            (
                timer,
                "\u{e916}",
                "Idle delay",
                "How long to wait without input.",
            ),
            (
                power,
                "\u{e945}",
                "Idle power plan",
                "Your usual plan returns when you’re back.",
            ),
            (
                awake,
                "\u{e708}",
                "Prevent automatic sleep",
                "Keep this PC awake while dusk is enabled.",
            ),
        ] {
            if y != first {
                g.line(
                    LEFT + 1.,
                    y - step / 2.,
                    RIGHT - 1.,
                    y - step / 2.,
                    LINE,
                    1.,
                );
            }
            g.icon(icon, LEFT + 27., y, 18., LILAC);
            g.bold(title, LEFT + 48., y - 10., 310., 14., INK);
            g.label(desc, LEFT + 48., y + 10., 325., 12.5, SUB);
        }
        self.dropdown(
            g,
            SetDelay,
            timer,
            128.,
            &format!("{} minutes", self.cfg.minutes),
        );
        let plan = if self.cfg.idle.is_empty() {
            "Keep current power plan".to_owned()
        } else {
            self.options
                .iter()
                .find(|o| o.0 == self.cfg.idle)
                .map(|o| o.1.clone())
                .unwrap_or_else(|| "Plan unavailable".into())
        };
        self.dropdown(g, SetPlan, power, 196., &plan);
        let hover = self.hit(StayAwake, RIGHT - 64., awake - 17., 52., 34.);
        g.toggle(RIGHT - 51., awake, self.cfg.stay_awake, hover);
        if include {
            let y = awake + step;
            g.line(
                LEFT + 1.,
                y - step / 2.,
                RIGHT - 1.,
                y - step / 2.,
                LINE,
                1.,
            );
            g.icon("\u{e7fc}", LEFT + 27., y, 18., LILAC);
            g.bold("Games to keep open", LEFT + 48., y - 10., 310., 14., INK);
            let desc = match self.cfg.extra.as_slice() {
                [] => "Optional. You can add games later.".into(),
                [name] => name.clone(),
                names => format!("{} games excluded", names.len()),
            };
            g.label(&desc, LEFT + 48., y + 10., 340., 12.5, SUB);
            self.button(g, AddGame, "Add game", RIGHT - 128., y, 112., false);
        }
    }

    fn setup(&mut self, g: &Paint) {
        g.bold("Welcome to dusk", LEFT - 2., 86., WIDTH, 23., INK);
        g.label(
            "When you step away, dusk asks supported games to close. Launchers stay open.",
            LEFT - 1.,
            117.,
            WIDTH,
            13.5,
            SUB,
        );
        self.preferences(g, 171., 62.);
        if self.note.is_empty() {
            g.icon("\u{e946}", LEFT + 9., 412., 14., PEACH);
            g.label(
                "Save before you leave. Some games quit without a prompt.",
                LEFT + 24.,
                411.,
                WIDTH - 24.,
                13.,
                INK,
            );
        } else {
            g.label(&self.note, LEFT, 411., WIDTH, 13., PEACH);
        }
        self.button(
            g,
            FinishPaused,
            "Finish paused",
            RIGHT - 251.,
            449.,
            124.,
            false,
        );
        self.button(g, EnableDusk, "Enable dusk", RIGHT - 115., 449., 115., true);
    }

    fn settings(&mut self, g: &Paint) {
        g.bold("Idle settings", LEFT - 2., 89., WIDTH, 23., INK);
        g.label(
            "dusk warns you one minute before asking supported games to close.",
            LEFT - 1.,
            119.,
            WIDTH,
            13.5,
            SUB,
        );
        self.preferences(g, 185., 80.);
        if self.cfg.enabled && self.online {
            self.button(
                g,
                RestartTimer,
                "Restart idle timer",
                RIGHT - 153.,
                424.,
                153.,
                false,
            );
        }
        let text = if self.note.is_empty() {
            "Changes are saved automatically."
        } else {
            &self.note
        };
        g.label(
            text,
            LEFT - 1.,
            423.,
            WIDTH - 167.,
            13.,
            if self.note.is_empty() { SUB } else { PEACH },
        );
    }

    fn games(&mut self, g: &Paint) {
        g.bold("Games to keep open", LEFT - 2., 89., WIDTH - 120., 23., INK);
        g.label(
            "dusk always leaves these games running.",
            LEFT - 1.,
            119.,
            WIDTH - 120.,
            13.5,
            SUB,
        );

        if self.cfg.extra.is_empty() {
            g.card(LEFT, 147., WIDTH, 280.);
            avatar(g, "empty", W / 2., 221., 2.);
            g.text("No exclusions yet", LEFT, 274., WIDTH, 16., INK, 1, 1);
            g.text(
                "Pick a running game or browse for its .exe file.",
                LEFT,
                300.,
                WIDTH,
                13.5,
                SUB,
                0,
                1,
            );
            self.button(g, AddGame, "Add game", W / 2. - 56., 349., 112., true);
        } else {
            self.button(g, AddGame, "Add game", RIGHT - 112., 102., 112., true);
            let pages = self.cfg.extra.len().div_ceil(GAMES_PER_PAGE);
            self.page = self.page.min(pages - 1);
            let first = self.page * GAMES_PER_PAGE;
            let end = (first + GAMES_PER_PAGE).min(self.cfg.extra.len());
            let row_height = 47.;
            g.card(LEFT, 147., WIDTH, (end - first) as f32 * row_height);
            for i in first..end {
                let top = 147. + (i - first) as f32 * row_height;
                let y = top + row_height / 2.;
                if i > first {
                    g.line(LEFT + 1., top, RIGHT - 1., top, LINE, 1.);
                }
                let name = &self.cfg.extra[i];
                avatar(g, name, LEFT + 30., y, 1.);
                g.bold(name, LEFT + 55., y - 1., WIDTH - 112., 14., INK);
                let hover = self.hit(RemoveGame(i), RIGHT - 44., y - 15., 30., 30.);
                if hover {
                    g.rect(RIGHT - 44., y - 15., 30., 30., 5., 0x42282f);
                }
                g.icon(
                    "\u{e74d}",
                    RIGHT - 29.,
                    y,
                    15.,
                    if hover { 0xff9ca7 } else { SUB },
                );
            }
            if pages > 1 {
                g.text(
                    &format!("{} / {pages}", self.page + 1),
                    RIGHT - 95.,
                    454.,
                    65.,
                    13.,
                    SUB,
                    1,
                    1,
                );
                for (id, x, icon, available) in [
                    (PreviousPage, RIGHT - 111., "\u{e76b}", self.page > 0),
                    (NextPage, RIGHT - 15., "\u{e76c}", self.page + 1 < pages),
                ] {
                    let color = if !available {
                        0x51515c
                    } else if self.hit(id, x - 15., 440., 30., 30.) {
                        PEACH
                    } else {
                        INK
                    };
                    g.icon(icon, x, 455., 12., color);
                }
            }
        }
        let hint = if self.note.is_empty() {
            "Exclusions apply to every game with the same .exe name."
        } else {
            &self.note
        };
        let width = if self.cfg.extra.len() > GAMES_PER_PAGE {
            WIDTH - 135.
        } else {
            WIDTH
        };
        g.label(
            hint,
            LEFT - 1.,
            454.,
            width,
            13.,
            if self.note.is_empty() { MUTED } else { PEACH },
        );
    }
}

// Local pixel art keeps the list recognisable without opening any game files.
fn avatar(g: &Paint, name: &str, x: f32, y: f32, k: f32) {
    let seed = name
        .bytes()
        .fold(0_u8, |n, c| n.wrapping_mul(31).wrapping_add(c));
    let (fill, ink, pixels) = match seed % 4 {
        0 => (
            0x39304c,
            0xc6abff,
            [0x022, 0x014, 0x07c, 0x0d6, 0x1ff, 0x155, 0x082],
        ),
        1 => (
            0x263c39,
            0x8fe2bd,
            [0x038, 0x07c, 0x0fe, 0x092, 0x0fe, 0x07c, 0x0aa],
        ),
        2 => (
            0x47312e,
            0xffb691,
            [0x0c6, 0x1ef, 0x1ff, 0x1ff, 0x0fe, 0x07c, 0x038],
        ),
        _ => (
            0x27384d,
            0x91c7ff,
            [0x010, 0x038, 0x038, 0x07c, 0x0d6, 0x1ff, 0x111],
        ),
    };
    g.rect(x - 15. * k, y - 15. * k, 30. * k, 30. * k, 6. * k, fill);
    g.pixels(x, y, k, &pixels, ink);
}
