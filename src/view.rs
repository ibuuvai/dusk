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
        let hover = self.hit(id, x, y - 16., width, 32.);
        let (fill, text) = if primary {
            (if hover { 0xffc4aa } else { PEACH }, PRIMARY_TEXT)
        } else {
            (if hover { 0x393943 } else { 0x292930 }, INK)
        };
        g.rect(x, y - 16., width, 32., 6., fill);
        if !primary {
            g.outline(x, y - 16., width, 32., 6., 0x42424c);
        }
        let offset = if id == AddApp {
            g.icon("\u{e710}", x + 19., y, 12.5, text);
            18.
        } else {
            0.
        };
        g.text(caption, x + offset, y - 1., width - offset, 13., text, 1, 1);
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
        g.label(value, x + 9., y - 1., width - 36., 13., INK);
        g.icon("\u{e70d}", x + width - 17., y, 11., SUB);
    }

    fn preferences(&mut self, g: &Paint, first: f32, step: f32) {
        let normal = first + step;
        let idle = normal + step;
        let sleep = idle + step;
        let include = !self.cfg.onboarded;
        let rows = if include { 5. } else { 4. };
        g.card(LEFT, first - step / 2., WIDTH, step * rows);

        let sleep_desc: String = match self.sleep_minutes {
            Some(0) => "Already off on your active Windows power plan.".into(),
            Some(mins) => format!("PC sleeps after {mins} min. Turn off so dusk stays active."),
            None => "Keep your PC awake while dusk is enabled.".into(),
        };

        for (y, icon, title, description) in [
            (
                first,
                "\u{e916}",
                "Idle delay",
                "Time without keyboard, mouse or controller input.",
            ),
            (
                normal,
                "\u{e770}",
                "Normal power plan",
                "Active while you’re at your PC.",
            ),
            (
                idle,
                "\u{e945}",
                "Idle power plan",
                "Used while you’re away.",
            ),
            (sleep, "\u{e708}", "Automatic sleep", sleep_desc.as_str()),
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
            g.icon(icon, LEFT + 27., y, 17.5, LILAC);
            g.bold(title, LEFT + 48., y - 9., 310., 13.8, INK);
            g.label(description, LEFT + 48., y + 9., 335., 12., SUB);
        }

        // Row 1: Idle delay
        self.dropdown(
            g,
            SetDelay,
            first,
            128.,
            &format!("{} minutes", self.cfg.minutes),
        );

        // Row 2: Normal power plan
        let normal_name = self
            .options
            .iter()
            .find(|(id, _)| id == &self.active_plan)
            .map(|(_, name)| name.clone())
            .unwrap_or_else(|| "Windows default".into());
        self.dropdown(g, SetNormalPlan, normal, 206., &normal_name);

        // Row 3: Idle power plan
        let idle_name = if self.cfg.idle.is_empty() {
            "Keep current power plan".to_owned()
        } else {
            self.options
                .iter()
                .find(|(id, _)| id == &self.cfg.idle)
                .map(|(_, name)| name.clone())
                .unwrap_or_else(|| "Plan unavailable".into())
        };
        self.dropdown(g, SetPlan, idle, 206., &idle_name);

        // Row 4: Smart automatic sleep status / action
        match self.sleep_minutes {
            Some(0) => {
                let bw = 104.;
                let bx = RIGHT - bw - 16.;
                g.rect(bx, sleep - 14., bw, 28., 6., 0x1e322b);
                g.outline(bx, sleep - 14., bw, 28., 6., 0x325a4c);
                g.icon("\u{e73e}", bx + 16., sleep, 11., GREEN);
                g.text(
                    "Already off",
                    bx + 24.,
                    sleep - 1.,
                    bw - 28.,
                    12.,
                    GREEN,
                    1,
                    1,
                );
            }
            Some(_) => {
                self.button(
                    g,
                    DisableSleep,
                    "Turn off sleep",
                    RIGHT - 134.,
                    sleep,
                    118.,
                    false,
                );
            }
            None => {
                let hover = self.hit(StayAwake, RIGHT - 64., sleep - 17., 52., 34.);
                g.toggle(RIGHT - 51., sleep, self.cfg.stay_awake, hover);
            }
        }

        // Row 5 (onboarding only): Apps to keep open
        if include {
            let y = sleep + step;
            g.line(
                LEFT + 1.,
                y - step / 2.,
                RIGHT - 1.,
                y - step / 2.,
                LINE,
                1.,
            );
            g.icon("\u{e73e}", LEFT + 27., y, 17.5, LILAC);
            g.bold("Apps to keep open", LEFT + 48., y - 9., 310., 13.8, INK);
            let description = match self.cfg.extra.as_slice() {
                [] => "Optional. Add apps or launchers you want kept open.".into(),
                [only] => only.display_name().to_owned(),
                items => format!("{} apps kept open", items.len()),
            };
            g.label(&description, LEFT + 48., y + 9., 335., 12., SUB);
            self.button(g, AddApp, "Add app", RIGHT - 128., y, 112., false);
        }
    }

    fn setup(&mut self, g: &Paint) {
        g.bold("Set up idle mode", LEFT - 2., 82., WIDTH, 22.5, INK);
        g.label(
            "Open apps get a normal close request when you step away.",
            LEFT - 1.,
            109.,
            WIDTH,
            13.2,
            SUB,
        );
        self.preferences(g, 158., 49.);
        let notice = if self.note.is_empty() {
            "Save your work before stepping away. Some apps quit without a prompt."
        } else {
            &self.note
        };
        g.label(
            notice,
            LEFT,
            408.,
            WIDTH,
            12.8,
            if self.note.is_empty() { SUB } else { PEACH },
        );
        self.button(
            g,
            FinishPaused,
            "Finish paused",
            RIGHT - 250.,
            449.,
            124.,
            false,
        );
        self.button(g, EnableDusk, "Enable", RIGHT - 114., 449., 114., true);
    }

    fn settings(&mut self, g: &Paint) {
        g.bold("Idle settings", LEFT - 2., 86., WIDTH, 22.5, INK);
        g.label(
            "You’ll get a Windows notification one minute before idle.",
            LEFT - 1.,
            114.,
            WIDTH,
            13.2,
            SUB,
        );
        self.preferences(g, 174., 60.);

        let show_install = !self.options.iter().any(|(id, _)| id == idle_plan::ID);
        if show_install {
            self.button(
                g,
                InstallPlan,
                "Install dusk plan",
                RIGHT - 146.,
                436.,
                146.,
                false,
            );
        }
        let text = if !self.note.is_empty() {
            &self.note
        } else if show_install {
            "Adds a separate AC plan named dusk for lower power while away."
        } else {
            "The dusk power plan uses AC settings. Changes save automatically."
        };
        g.label(
            text,
            LEFT - 1.,
            435.,
            if show_install { WIDTH - 158. } else { WIDTH },
            13.,
            if self.note.is_empty() { MUTED } else { PEACH },
        );
    }

    fn exclusions(&mut self, g: &Paint) {
        g.bold("Apps to keep open", LEFT - 2., 89., WIDTH - 120., 23., INK);
        g.label(
            "These apps are skipped when dusk closes open windows.",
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
