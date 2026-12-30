use super::*;
impl Screen {
    pub fn draw(&mut self, g: &Paint) {
        self.hits.clear();
        g.logo(42., 32.);
        g.text("dusk", 62., 31., 105., 29., INK, 2, 0);
        for (i, (x, w, name)) in [
            (228., 100., "overview"),
            (337., 106., "keep open"),
            (452., 89., "activity"),
        ]
        .into_iter()
        .enumerate()
        {
            let sel = self.tab == i;
            let h = self.hit(10 + i, x, 13., w, 38.);
            if sel || h {
                g.rect(x, 14., w, 36., 12., if sel { 0x302637 } else { CARD });
            }
            g.text(
                name,
                x,
                31.,
                w,
                15.,
                if sel {
                    PEACH
                } else if h {
                    INK
                } else {
                    SUB
                },
                1,
                1,
            );
        }
        for (id, x, ch) in [(1, 720., "\u{e921}"), (2, 761., "\u{e8bb}")] {
            if self.hit(id, x - 18., 12., 36., 36.) {
                g.rect(
                    x - 18.,
                    12.,
                    36.,
                    36.,
                    9.,
                    if id == 2 { 0x923e54 } else { LINE },
                );
            }
            g.icon(ch, x, 30., 13., INK);
        }
        match self.tab {
            0 => self.overview(g),
            1 => self.keep(g),
            _ => self.activity(g),
        }
        g.line(27., 590., 773., 590., LINE, 1.);
        if !self.note.is_empty() {
            g.bold(&self.note, 26., 612., 490., 13., PEACH);
        } else {
            g.icon("\u{e7fc}", 36., 613., 14., SUB);
            g.label(
                concat!(
                    "dusk ",
                    env!("CARGO_PKG_VERSION"),
                    "   /   by dusk contributors"
                ),
                51.,
                612.,
                425.,
                13.,
                SUB,
            );
        }
        if self.tab == 0 {
            let h = self.hit(37, 602., 594., 176., 36.);
            let col = if h { PEACH } else { SUB };
            g.icon("\u{e72c}", 631., 613., 13., col);
            g.text("restart idle timer", 641., 612., 134., 13.5, col, 1, 1);
        } else {
            let h = self.hit(38, 640., 594., 136., 36.);
            g.text(
                "open log file   ↗",
                640.,
                612.,
                136.,
                13.5,
                if h { PEACH } else { SUB },
                1,
                2,
            );
        }
        if self.keyboard {
            if let Some(r) = self.hits.iter().find(|r| r.0 == self.focus) {
                g.line(
                    r.1 + 5.,
                    r.2 + r.4 - 2.,
                    r.1 + r.3 - 5.,
                    r.2 + r.4 - 2.,
                    LILAC,
                    2.,
                );
            }
        }
    }
    fn overview(&mut self, g: &Paint) {
        g.hero(&self.sky);
        let enabled = self.cfg.enabled && self.online;
        let sleep = self.state & 65536 != 0;
        let state = if !self.online {
            "offline"
        } else if !enabled {
            "paused"
        } else if sleep {
            "idle"
        } else {
            "awake"
        };
        let color = if enabled { MINT } else { PEACH };
        g.dot(55., 103., 4., color);
        g.bold(
            if !self.online {
                "helper offline"
            } else if enabled {
                "automation on"
            } else {
                "automation paused"
            },
            66.,
            102.,
            210.,
            14.,
            color,
        );
        g.text(state, 41., 143., 320., 46., INK, 2, 0);
        g.label(&self.plan, 49., 180., 311., 15., 0xe2dcea);
        let h = self.hit(20, 51., 203., 133., 34.);
        g.rect(51., 203., 133., 34., 11., if h { 0xffc9ac } else { PEACH });
        g.icon(
            if enabled { "\u{e769}" } else { "\u{e768}" },
            73.,
            220.,
            13.,
            0x271625,
        );
        g.text(
            if !self.online {
                "start dusk"
            } else if enabled {
                "pause"
            } else {
                "resume"
            },
            85.,
            219.,
            83.,
            15.,
            0x271625,
            2,
            1,
        );
        g.card(24., 274., 438., 300.);
        g.bold("idle settings", 43., 301., 240., 19., INK);
        for (i, (ch, label)) in [
            ("\u{e823}", "idle after"),
            ("\u{e945}", "idle power plan"),
            ("\u{e73e}", "keep open"),
            ("\u{e740}", "force exit after 60s"),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 355. + i as f32 * 61.;
            let h = self.hit(21 + i, 37., y - 22., 412., 44.);
            if h {
                g.rect(37., y - 22., 412., 44., 9., 0x262332);
            }
            if i != 0 {
                g.line(46., y - 30., 439., y - 30., LINE, 1.);
            }
            g.icon(ch, 56., y, 17., LILAC);
            let sub = i == 3 && self.cfg.force;
            g.label(
                label,
                76.,
                if sub { y - 8. } else { y - 1. },
                307.,
                15.,
                INK,
            );
            if sub {
                g.label("unsaved work can be lost", 76., y + 10., 319., 11.8, SUB);
            }
            if i < 2 {
                let text = if i == 0 {
                    format!("{} min", self.cfg.minutes)
                } else {
                    self.options
                        .iter()
                        .find(|t| t.0 == self.cfg.idle)
                        .map(|t| t.1.clone())
                        .unwrap_or(if self.cfg.idle.is_empty() {
                            "no change".into()
                        } else {
                            "unavailable".into()
                        })
                };
                let w = if i == 0 { 97. } else { 194. };
                g.rect(440. - w, y - 16., w, 32., 9., 0x302c3d);
                g.text(&text, 445. - w, y - 1., w - 35., 13.5, INK, 1, 1);
                g.icon("\u{e70d}", 422., y, 11., SUB);
            } else if i == 2 {
                let count = self.cfg.extra.len();
                g.text(
                    &format!("{count} {}", if count == 1 { "app" } else { "apps" }),
                    283.,
                    y - 1.,
                    121.,
                    14.,
                    PEACH,
                    1,
                    2,
                );
                g.icon("\u{e72a}", 422., y, 13., PEACH);
            } else {
                g.toggle(398., y, self.cfg.force, h)
            }
        }
        g.card(478., 274., 298., 300.);
        g.bold("while away", 497., 301., 215., 19., INK);
        for (i, (ic, title, hint)) in [
            (
                "\u{e823}",
                format!("after {} minutes", self.cfg.minutes),
                "One minute warning before idle",
            ),
            (
                "\u{e8a7}",
                "close other windows".to_string(),
                if self.cfg.force {
                    "Force remaining apps after 60s"
                } else {
                    "Leave your keep list running"
                },
            ),
            (
                "\u{e72c}",
                "on your return".to_string(),
                if self.cfg.idle.is_empty() {
                    "Restart the idle timer"
                } else {
                    "Restore the previous plan"
                },
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 354. + i as f32 * 62.;
            g.rect(500., y - 17., 34., 34., 11., 0x322c43);
            g.icon(ic, 517., y, 16., LILAC);
            g.bold(&title, 544., y - 11., 216., 15., INK);
            g.label(hint, 544., y + 10., 216., 12.6, SUB);
        }
        let h = self.hit(26, 498., 522., 258., 36.);
        g.rect(
            498.,
            522.,
            258.,
            36.,
            10.,
            if h { 0x433244 } else { 0x302637 },
        );
        g.bold("view activity", 510., 539., 211., 14., PEACH);
        g.icon("\u{e72a}", 734., 540., 13., PEACH);
    }
    fn keep(&mut self, g: &Paint) {
        g.text("keep open", 25., 97., 480., 31., INK, 2, 0);
        g.label(
            "Everything else with an eligible window gets a close request at idle.",
            26.,
            136.,
            710.,
            15.,
            SUB,
        );
        let h = self.hit(40, 629., 89., 146., 38.);
        g.rect(629., 89., 146., 38., 11., if h { 0xffc9ac } else { PEACH });
        g.text("+   add app", 629., 107., 146., 15., BG, 2, 1);
        g.card(24., 166., 752., 408.);
        g.bold(
            &format!("protected apps   ·   {}", self.cfg.extra.len()),
            44.,
            195.,
            370.,
            18.,
            INK,
        );
        g.line(47., 223., 754., 223., LINE, 1.);
        if self.cfg.extra.is_empty() {
            g.icon("\u{e73e}", 400., 333., 34., LILAC);
            g.text("Your list is empty", 100., 378., 600., 20., INK, 1, 1);
            g.text(
                "Open an app, then choose add app to keep it running.",
                80.,
                413.,
                640.,
                15.,
                SUB,
                0,
                1,
            );
        } else {
            let h = self.hit(41, 598., 177., 154., 37.);
            g.text(
                "remove app  ▾",
                598.,
                194.,
                154.,
                14.,
                if h { INK } else { PEACH },
                1,
                2,
            );
            for (i, n) in self.cfg.extra.iter().take(12).enumerate() {
                let x = 48. + (i % 2) as f32 * 357.;
                let y = 253. + (i / 2) as f32 * 48.;
                g.rect(x, y - 16., 32., 32., 9., 0x322c43);
                g.icon("\u{e73e}", x + 16., y, 15., MINT);
                g.label(
                    &if i == 11 && self.cfg.extra.len() > 12 {
                        format!("{} more in remove app", self.cfg.extra.len() - 11)
                    } else {
                        n.clone()
                    },
                    x + 44.,
                    y - 1.,
                    296.,
                    15.,
                    INK,
                );
            }
        }
        g.label(
            "Matches by executable name. System windows are excluded automatically.",
            44.,
            544.,
            701.,
            13.,
            SUB,
        );
    }
    fn activity(&mut self, g: &Paint) {
        g.text("activity", 25., 99., 460., 31., INK, 2, 0);
        g.label(
            "Recent idle sessions on this PC.",
            26.,
            139.,
            570.,
            15.,
            SUB,
        );
        let h = self.hit(42, 650., 101., 124., 36.);
        g.rect(650., 101., 124., 36., 10., if h { LINE } else { CARD });
        g.text("↻   refresh", 650., 118., 124., 14., INK, 1, 1);
        g.card(24., 170., 752., 403.);
        if self.events.is_empty() {
            g.label("No activity recorded yet.", 50., 211., 580., 16., SUB);
        }
        for (i, (stamp, msg)) in self.events.iter().take(8).enumerate() {
            let y = 196. + i as f32 * 49.8;
            if i != 0 {
                g.line(46., y - 25., 753., y - 25., LINE, 1.);
            }
            let col = if msg.contains("alert") {
                PEACH
            } else if msg.contains("Idle") {
                LILAC
            } else {
                MINT
            };
            g.dot(52., y, 4., col);
            g.label(stamp, 68., y - 1., 153., 13., SUB);
            g.label(msg, 221., y - 1., 530., 14., INK);
        }
    }
}
