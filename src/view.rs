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
            self.exclusions(g);
        } else {
            self.settings(g);
        }
        self.chrome(g);

        if let Some(picker) = &self.picker {
            picker.draw(
                g,
                &self.cfg,
                &mut self.icons,
                self.picker_hover,
                self.keyboard,
            );
            return;
        }

        if let Some(menu) = &self.choice {
            let hovered = match self.hover {
                Pick(i) => Some(i),
                _ => None,
            };
            menu.draw(g, hovered, self.keyboard);
            return;
        }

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
        g.logo(&self.logo, 31., 25.);
        g.line(0., HEADER, W, HEADER, LINE, 1.);
        if !self.cfg.onboarded {
            return;
        }
        g.line(57., 17., 57., 35., LINE, 1.);
        for (tab, x, w, icon, name) in [
            (Tab::Exclusions, 69., 110., "\u{e73e}", "Exclusions"),
            (Tab::Preferences, 185., 100., "\u{e713}", "Settings"),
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
            g.icon(icon, x + 18., 26., 14.5, if active { PEACH } else { color });
            g.bold(name, x + 31., 25., w - 32., 13.5, color);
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
            g.text("Start", 443., 25., 105., 13., PEACH, 1, 1);
        }
        g.line(562., 17., 562., 35., LINE, 1.);
    }

    #[allow(clippy::too_many_arguments)]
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
        let offset = if id == AddApp {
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
        let power = first + step;
        let awake = power + step;
        let include = !self.cfg.onboarded;
        let rows = if include { 4. } else { 3. };
        g.card(LEFT, first - step / 2., WIDTH, step * rows);
        for (y, icon, title, description) in [
            (
                first,
                "\u{e916}",
                "Idle delay",
                "Time without keyboard, mouse or controller input.",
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
                "Keep downloads running while enabled.",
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
            g.bold(title, LEFT + 48., y - 9., 310., 14., INK);
            g.label(description, LEFT + 48., y + 9., 345., 12.3, SUB);
        }
        self.dropdown(
            g,
            SetDelay,
            first,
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
        self.dropdown(g, SetPlan, power, 206., &plan);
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
            g.icon("\u{e73e}", LEFT + 27., y, 18., LILAC);
            g.bold("Apps to keep open", LEFT + 48., y - 9., 310., 14., INK);
            let description = match self.cfg.extra.as_slice() {
                [] => "Optional. Launchers stay open automatically.".into(),
                [only] => only.display_name().to_owned(),
                items => format!("{} apps kept open", items.len()),
            };
            g.label(&description, LEFT + 48., y + 9., 340., 12.3, SUB);
            self.button(g, AddApp, "Add app", RIGHT - 128., y, 112., false);
        }
    }

    fn setup(&mut self, g: &Paint) {
        g.bold("Set up idle mode", LEFT - 2., 88., WIDTH, 23., INK);
        g.label(
            "Open apps get a normal close request when you step away.",
            LEFT - 1.,
            116.,
            WIDTH,
            13.5,
            SUB,
        );
        self.preferences(g, 174., 58.);
        let notice = if self.note.is_empty() {
            "Save your work before stepping away. Some apps quit without a prompt."
        } else {
            &self.note
        };
        g.label(
            notice,
            LEFT,
            406.,
            WIDTH,
            13.,
            if self.note.is_empty() { SUB } else { PEACH },
        );
        self.button(
            g,
            FinishPaused,
            "Finish paused",
            RIGHT - 250.,
            448.,
            124.,
            false,
        );
        self.button(g, EnableDusk, "Enable", RIGHT - 114., 448., 114., true);
    }

    fn settings(&mut self, g: &Paint) {
        g.bold("Idle settings", LEFT - 2., 89., WIDTH, 23., INK);
        g.label(
            "You’ll get a Windows notification one minute before idle.",
            LEFT - 1.,
            119.,
            WIDTH,
            13.5,
            SUB,
        );
        self.preferences(g, 184., 68.);

        // Subtle info strip explaining automatic launcher protection
        let info_y = 374.;
        g.rect(LEFT, info_y, WIDTH, 36., 7., 0x1a1a20);
        g.outline(LEFT, info_y, WIDTH, 36., 7., 0x2c2c35);
        g.icon("\u{e946}", LEFT + 22., info_y + 18., 14., LILAC);
        g.label(
            "Game launchers (Steam, Riot, Epic, Battle.net, EA, Ubisoft, GOG, Xbox) always stay open.",
            LEFT + 40.,
            info_y + 17.,
            WIDTH - 52.,
            12.2,
            SUB,
        );

        let show_install = !self.options.iter().any(|(id, _)| id == idle_plan::ID);
        if show_install {
            self.button(
                g,
                InstallPlan,
                "Install idle plan",
                RIGHT - 143.,
                444.,
                143.,
                false,
            );
        }
        let text = if !self.note.is_empty() {
            &self.note
        } else if show_install {
            "Adds a separate AC plan for lower power while you’re away."
        } else {
            "Efficient idle uses AC settings. Changes save automatically."
        };
        g.label(
            text,
            LEFT - 1.,
            443.,
            if show_install { WIDTH - 155. } else { WIDTH },
            13.,
            if self.note.is_empty() { MUTED } else { PEACH },
        );
    }

    fn exclusions(&mut self, g: &Paint) {
        g.bold("Apps to keep open", LEFT - 2., 89., WIDTH - 120., 23., INK);
        g.label(
            "These apps stay open when dusk activates. Launchers stay open automatically.",
            LEFT - 1.,
            119.,
            WIDTH - 124.,
            13.2,
            SUB,
        );

        if self.cfg.extra.is_empty() {
            g.card(LEFT, 148., WIDTH, 278.);
            g.rect(W / 2. - 26., 196., 52., 52., 12., 0x262530);
            g.outline(W / 2. - 26., 196., 52., 52., 12., 0x3b3a4a);
            g.icon("\u{e73e}", W / 2., 222., 22., LILAC);
            g.text("No exclusions yet", LEFT, 274., WIDTH, 16., INK, 1, 1);
            g.text(
                "Add running or installed apps you want to keep open while away.",
                LEFT,
                300.,
                WIDTH,
                13.5,
                SUB,
                0,
                1,
            );
            self.button(g, AddApp, "Add app", W / 2. - 56., 352., 112., true);
        } else {
            self.button(g, AddApp, "Add app", RIGHT - 112., 102., 112., true);
            let pages = self.cfg.extra.len().div_ceil(APPS_PER_PAGE);
            self.page = self.page.min(pages - 1);
            let first = self.page * APPS_PER_PAGE;
            let end = (first + APPS_PER_PAGE).min(self.cfg.extra.len());
            let row_height = 54.;
            g.card(LEFT, 148., WIDTH, (end - first) as f32 * row_height);
            for i in first..end {
                let top = 148. + (i - first) as f32 * row_height;
                let y = top + row_height / 2.;
                if i > first {
                    g.line(LEFT + 1., top, RIGHT - 1., top, LINE, 1.);
                }
                let item = &self.cfg.extra[i];
                let icon_path = self.resolve_icon_path(item);
                let bmp = self.icons.get(&icon_path);
                g.app_icon(bmp, LEFT + 30., y, 28.);

                let display = self.resolve_display_name(item);
                if display.eq_ignore_ascii_case(&item.exe) {
                    g.bold(&display, LEFT + 56., y - 1., WIDTH - 112., 14., INK);
                } else {
                    g.bold(&display, LEFT + 56., y - 8., WIDTH - 112., 14., INK);
                    g.label(&item.exe, LEFT + 56., y + 10., WIDTH - 112., 11.8, MUTED);
                }

                let hover = self.hit(RemoveApp(i), RIGHT - 44., y - 15., 30., 30.);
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
            "Exclusions apply to every app with the same .exe name."
        } else {
            &self.note
        };
        let width = if self.cfg.extra.len() > APPS_PER_PAGE {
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
