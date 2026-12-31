use super::*;
use chrono::{DateTime, Local};

pub fn stamp(t: i64) -> String {
    let Some(date) = DateTime::from_timestamp_millis(t).map(|d| d.with_timezone(&Local)) else {
        return String::new();
    };
    let diff = Local::now()
        .date_naive()
        .signed_duration_since(date.date_naive())
        .num_days();
    match diff {
        0 => date.format("%H:%M").to_string(),
        1 => "Gestern".into(),
        _ => date.format("%d.%m.%Y").to_string(),
    }
}
fn snippet(ui: &Ui, r: Rect, s: &str, size: f32, c: Color32, strike: bool, max_rows: usize) -> f32 {
    let bold = size >= 16.;
    let mut job = egui::text::LayoutJob::simple(s.into(), font(size, bold), c, r.width());
    job.wrap.max_rows = max_rows;
    job.wrap.break_anywhere = max_rows == 1;
    for section in &mut job.sections {
        section.format.line_height = Some(size + 6.);
        if strike {
            section.format.strikethrough = Stroke::new(1_f32, c);
        }
    }
    let g = ui.fonts(|f| f.layout_job(job));
    let h = g.size().y;
    ui.painter().galley(r.min, g, c);
    h
}
pub fn popup(
    ctx: &Context,
    key: Id,
    pos: Pos2,
    w: f32,
    h: f32,
    t: Theme,
    f: impl FnOnce(&mut Ui, Pos2) -> bool,
) -> bool {
    let area = ctx.screen_rect();
    let height = h.min(area.height() - 10.);
    let pos = pos2(
        pos.x.clamp(5., (area.width() - w - 5.).max(5.)),
        pos.y.clamp(5., (area.height() - height - 5.).max(5.)),
    );
    let out = Area::new(key)
        .order(Order::Foreground)
        .fixed_pos(pos)
        .movable(false)
        .fade_in(false)
        .default_size(vec2(w, height))
        .show(ctx, |ui| {
            let r = Rect::from_min_size(ui.min_rect().min, vec2(w, height));
            ui.set_min_size(r.size());
            ui.set_max_size(r.size());
            for i in [3., 6., 9.] {
                ui.painter().rect_filled(
                    r.expand(i).translate(vec2(0., 3.)),
                    12,
                    Color32::from_black_alpha(9),
                );
            }
            ui.painter().rect(
                r,
                9,
                t.panel,
                Stroke::new(1_f32, t.edge),
                StrokeKind::Inside,
            );
            ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| {
                    let p = ui.cursor().min;
                    ui.allocate_space(vec2(w, h));
                    f(ui, p)
                })
                .inner
        });
    out.inner
        || ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !out.response.rect.contains(p))
        })
        || enter(ctx, Key::Escape)
}
/// A blank sheet and pencil, drawn without loading any note data.
fn blank_paper(ui: &Ui, center: Pos2, t: Theme, hover: bool) {
    let paint = ui.painter();
    let rotation = egui::emath::Rot2::from_angle(-0.115);
    let at = |x, y| center + rotation * vec2(x - 4., y);
    let fill = |points: Vec<Pos2>, color: Color32| {
        paint.add(Shape::convex_polygon(points, color, Stroke::NONE));
    };
    let sheet = [
        (-35., -41.),
        (33., -41.),
        (37., -40.),
        (40., -37.),
        (41., -33.),
        (41., 19.),
        (19., 41.),
        (-35., 41.),
        (-39., 40.),
        (-42., 37.),
        (-43., 33.),
        (-43., -33.),
        (-42., -37.),
        (-39., -40.),
    ];
    for i in [3., 6., 9.] {
        fill(
            sheet
                .iter()
                .map(|&(x, y)| at(x, y) + vec2(0., i) + vec2(x, y) * (i / 140.))
                .collect(),
            Color32::from_black_alpha(if t.dark { 16 } else { 6 }),
        );
    }
    fill(
        sheet.iter().map(|&(x, y)| at(x, y)).collect(),
        if hover { rgb(0xffdf6c) } else { rgb(0xffea95) },
    );
    fill(
        vec![
            at(-43., -25.),
            at(-43., -33.),
            at(-42., -37.),
            at(-39., -40.),
            at(-35., -41.),
            at(33., -41.),
            at(37., -40.),
            at(40., -37.),
            at(41., -33.),
            at(41., -25.),
        ],
        t.active,
    );
    fill(
        vec![
            at(19., 41.),
            at(19., 24.),
            at(20., 21.),
            at(23., 19.),
            at(41., 19.),
        ],
        rgb(0xf5b622),
    );
    let pencil =
        |x: f32, y: f32| center + vec2(7., 19.) + egui::emath::Rot2::from_angle(-0.81) * vec2(x, y);
    let strip = |start, end, top, bottom, color| {
        fill(
            vec![
                pencil(start, top),
                pencil(end, top),
                pencil(end, bottom),
                pencil(start, bottom),
            ],
            rgb(color),
        )
    };
    strip(12., 60., -7., 7., 0x424757);
    strip(12., 60., -7., -1., 0x60677a);
    strip(60., 64., -7., 7., 0xe9ebf2);
    strip(64., 72., -7., 7., 0xff8584);
    fill(
        vec![pencil(-3., 0.), pencil(12., -7.), pencil(12., 7.)],
        rgb(0xe8b076),
    );
    fill(
        vec![pencil(-3., 0.), pencil(3., -3.), pencil(3., 3.)],
        rgb(0x343744),
    );
    for (x, y, s) in [(-55., -36., 6.), (-45., -49., 3.), (47., 31., 4.)] {
        let c = center + vec2(x, y);
        for d in [vec2(s, 0.), vec2(0., s)] {
            paint.line_segment([c - d, c + d], Stroke::new(2.0_f32, rgb(0xf3bd35)));
        }
    }
}

struct Preview<'a> {
    first: &'a str,
    rows: [&'a str; 3],
    is_check: bool,
    preview: bool,
}
impl<'a> Preview<'a> {
    fn new(n: &'a Note) -> Self {
        let body = n.doc.text.trim();
        let mut lines = body.lines();
        let first = lines.next().unwrap_or(if n.images.is_empty() {
            "Leere Notiz"
        } else {
            "Bild"
        });
        let is_check = first.starts_with("☐ ") || first.starts_with("☑ ");
        if is_check {
            lines = body.lines();
        }
        let rows = std::array::from_fn(|_| lines.next().unwrap_or_default());
        let preview = rows.iter().all(|s| s.is_empty()) && first.chars().nth(40).is_some();
        Self {
            first,
            rows,
            is_check,
            preview,
        }
    }
    fn row_count(rows: &[&str; 3]) -> usize {
        rows.iter()
            .rposition(|s| !s.is_empty())
            .map_or(0, |i| i + 1)
    }
    fn height(&self, n: &Note) -> f32 {
        let base = if self.is_check {
            55.
        } else if self.preview {
            119.
        } else {
            77.
        };
        base + 23. * Self::row_count(&self.rows) as f32 + if n.images.is_empty() { 0. } else { 80. }
    }
}

impl Sticky {
    pub fn list(&mut self, ui: &mut Ui, t: Theme) {
        let ctx = ui.ctx().clone();
        let h = ui.max_rect().height();
        if ctrl(&ctx, Key::N) {
            self.action(&ctx, Action::New);
        }
        if ctrl(&ctx, Key::S) && self.shot.is_none() {
            if self.save_error.is_some() {
                self.changed();
            }
            self.flush();
        }
        if ctrl(&ctx, Key::F) {
            self.search = true;
            self.settings = false;
            self.menu = None;
        }
        if self.menu.is_none() && enter(&ctx, Key::Escape) {
            if self.settings {
                self.settings = false;
            } else {
                self.query.clear();
                self.filter = None;
                self.reset_scroll = true;
            }
        }
        if !self.book.dock {
            title_drag(ui, rect(5., 5., 228., 42.));
        }
        ui.painter().image(
            self.logo.id(),
            rect(15., 14., 25., 25.),
            rect(0., 0., 1., 1.),
            Color32::WHITE,
        );
        txt(ui, 48., 26., BRAND, 19., true, t.fg);
        if icon(
            ui,
            "settings",
            rect(237., 7., 37., 37.),
            18.,
            t.fg,
            "Einstellungen",
        ) {
            self.settings = !self.settings;
            self.menu = None;
        }
        if icon(ui, "min", rect(278., 7., 35., 37.), 15., t.fg, "Minimieren") {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
        if icon(ui, "x", rect(317., 7., 35., 37.), 15., t.fg, "Schließen") {
            if self.book.notes.iter().any(|n| n.open) {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            } else {
                self.exit_requested = true;
            }
        }
        let mut area = rect(2., 52., 356., h - 55.);
        if h >= 440. && !self.settings && self.save_error.is_none() {
            area.max.y -= 34.;
            ui.painter()
                .hline(16.0..=344., h - 36., Stroke::new(1.0_f32, t.edge));
            glyph(ui, "lock", pos2(24., h - 18.), 14., t.sub);
            txt(
                ui,
                39.,
                h - 18.,
                if self.dirty.is_some() && self.shot.is_none() {
                    "Wird gespeichert …"
                } else {
                    "Lokal gespeichert"
                },
                12.,
                false,
                t.sub,
            );
            if icon(
                ui,
                "dock",
                rect(312., h - 33., 32., 29.),
                16.,
                t.sub,
                if self.book.dock {
                    "Abdocken"
                } else {
                    "Rechts andocken"
                },
            ) {
                self.set_dock(&ctx);
            }
        }
        if self.save_error.is_some() {
            if button(
                ui,
                rect(14., 52., 332., 34.),
                "",
                "Speicherfehler · Erneut versuchen",
                rgb(0xb42334),
                Color32::WHITE,
                None,
            ) {
                self.changed();
                if !self.flush() {
                    err(self.save_error.as_deref().unwrap_or_default());
                }
            }
            area.min.y += 40.;
        }
        if self.settings {
            ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
                ScrollArea::vertical()
                    .id_salt("settings")
                    .min_scrolled_height(20.)
                    .auto_shrink(false)
                    .show(ui, |ui| self.preferences(ui, t));
            });
        } else {
            let compact = h < 330.;
            let search_id = Id::new("search");
            let mut indices = Vec::new();
            if !compact {
                let base = area.top() + 6.;
                indices = self.actions(ui, base, t, search_id);
                area.min.y = base + 139.;
            }
            let mut scroll = ScrollArea::vertical()
                .id_salt("cards")
                .auto_shrink(false)
                .min_scrolled_height(20.);
            if std::mem::take(&mut self.reset_scroll) {
                scroll = scroll.vertical_scroll_offset(0.);
            }
            ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
                scroll.show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.;
                    if compact {
                        let (r, _) = ui.allocate_exact_size(vec2(350., 139.), Sense::hover());
                        indices = self.actions(ui, r.top(), t, search_id);
                    }
                    if indices.is_empty() {
                        let top = ui.cursor().min.y;
                        let available = (ui.clip_rect().bottom() - top).max(0.);
                        let empty = self.book.notes.is_empty();
                        let group_height = if empty { 192. } else { 144. };
                        let height = available.max(group_height);
                        let y = top + ((height - group_height) * 0.43).floor();
                        ui.allocate_space(vec2(350., group_height));
                        if empty {
                            let art = rect(115., y, 130., 116.);
                            let new = reveal(ui, art, "first-note", "Neue Notiz anlegen");
                            blank_paper(ui, art.center(), t, new.hovered() || new.has_focus());
                            if new.clicked() {
                                self.action(&ctx, Action::New);
                            }
                            center(
                                ui,
                                rect(8., y + 124., 344., 30.),
                                "Noch keine Notizen",
                                19.,
                                true,
                                t.fg,
                            );
                            center(
                                ui,
                                rect(8., y + 157., 344., 23.),
                                "Mit Strg + N erstellst du deine erste Notiz.",
                                14.,
                                false,
                                t.sub,
                            );
                        } else {
                            glyph(ui, "search", pos2(180., y + 23.), 32., t.sub);
                            center(
                                ui,
                                rect(10., y + 50., 340., 32.),
                                "Keine Treffer",
                                18.,
                                true,
                                t.fg,
                            );
                            if button(
                                ui,
                                rect(90., y + 92., 180., 36.),
                                "",
                                "Suche zurücksetzen",
                                t.panel,
                                t.fg,
                                Some(t.edge),
                            ) {
                                self.query.clear();
                                self.filter = None;
                                self.reset_scroll = true;
                            }
                        }
                    }
                    // Only visible cards need widgets, text layout and textures.
                    let mut y = ui.cursor().min.y;
                    for &index in &indices {
                        let n = &self.book.notes[index];
                        let height = Preview::new(n).height(n);
                        let r = rect(16., y, 328., height);
                        if ui.is_rect_visible(r) {
                            ui.push_id(n.id, |ui| self.card(ui, index, r, t));
                        }
                        y += height + 12.;
                    }
                    if !indices.is_empty() {
                        ui.allocate_space(vec2(348., (y - ui.cursor().min.y).max(0.)));
                    }
                });
            });
        }
        if let Some((kind, at)) = self.menu {
            let h = match kind {
                Menu::All => 194.,
                Menu::Filter => 90.,
                Menu::Card(_) => 201.,
            };
            if popup(&ctx, Id::new("list-menu"), at, 250., h, t, |ui, p| {
                self.menu_content(ui, p, kind, t)
            }) {
                self.menu = None;
            }
        }
        if let Some((s, at)) = &self.toast {
            if at.elapsed().as_secs_f32() < 2.5 {
                let r = rect(25., h - 50., 310., 36.);
                ui.painter().rect_filled(r, 9, t.fg);
                center(ui, r, s, 14., true, t.bg);
                ctx.request_repaint_after(Duration::from_millis(250));
            } else {
                self.toast = None;
            }
        }
    }
    fn actions(&mut self, ui: &mut Ui, top: f32, t: Theme, search_id: Id) -> Vec<usize> {
        let ctx = ui.ctx().clone();
        if button(
            ui,
            rect(16., top, 161., 40.),
            "plus",
            "Neue Notiz",
            t.active,
            rgb(0x282212),
            None,
        ) {
            self.action(&ctx, Action::New);
        }
        if button(
            ui,
            rect(185., top, 159., 40.),
            "camera",
            "Screenshot",
            t.panel,
            t.fg,
            Some(t.edge),
        ) {
            self.action(&ctx, Action::Snip);
        }
        let r = rect(16., top + 52., 328., 38.);
        let focus = ui.memory(|m| m.has_focus(search_id));
        ui.painter().rect(
            r,
            8,
            t.panel,
            Stroke::new(1_f32, if focus { rgb(0xd79c0c) } else { t.edge }),
            StrokeKind::Inside,
        );
        glyph(ui, "search", pos2(36., r.center().y), 17., t.sub);
        let search = ui.put(
            rect(52., top + 61., 226., 21.),
            TextEdit::singleline(&mut self.query)
                .id(search_id)
                .font(font(14., false))
                .frame(false)
                .margin(0.)
                .hint_text("Notizen durchsuchen")
                .desired_width(226.),
        );
        if search.changed() && ctx.screen_rect().height() >= 330. {
            self.reset_scroll = true;
        }
        let focus_search = std::mem::take(&mut self.search);
        if focus_search {
            search.request_focus();
            ctx.request_repaint();
        }
        if (focus_search || search.changed()) && ctx.screen_rect().height() < 330. {
            search.scroll_to_me(Some(Align::Center));
        }
        if !self.query.is_empty()
            && icon(
                ui,
                "x",
                rect(274., top + 55., 28., 32.),
                13.,
                t.sub,
                "Suche löschen",
            )
        {
            self.query.clear();
            self.reset_scroll = true;
            self.search = true;
        }
        if let Some(i) = self.filter {
            ui.painter()
                .rect_filled(rect(307., top + 56., 32., 30.), 6, rgb(BITS[i]));
        }
        if icon(
            ui,
            "filter",
            rect(305., top + 54., 36., 34.),
            17.,
            if self.filter.is_some() {
                rgb(0x24242b)
            } else {
                t.fg
            },
            "Nach Farbe filtern",
        ) {
            self.menu = Some((Menu::Filter, pos2(94., r.bottom() + 4.)));
        }
        let indices = self.book.filtered_indices(&self.query, self.filter);
        if search.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter)) {
            if let Some(&index) = indices.first() {
                self.open(&ctx, self.book.notes[index].id);
            }
        }
        let total = indices.len();
        let title = if self.query.trim().is_empty() && self.filter.is_none() {
            "Meine Notizen"
        } else {
            "Suchergebnisse"
        };
        let label = ui.painter().text(
            pos2(16., top + 115.),
            Align2::LEFT_CENTER,
            title,
            font(17., true),
            t.fg,
        );
        txt(
            ui,
            label.right() + 9.,
            top + 116.,
            &total.to_string(),
            14.,
            false,
            t.sub,
        );
        if icon(
            ui,
            "more",
            rect(309., top + 99., 36., 32.),
            18.,
            t.fg,
            "Weitere Optionen",
        ) {
            self.menu = Some((Menu::All, pos2(94., top + 130.)));
        }
        indices
    }
    fn card(&mut self, ui: &mut Ui, index: usize, r: Rect, t: Theme) {
        let n = &self.book.notes[index];
        let id = n.id;
        let Preview {
            first,
            rows,
            is_check,
            preview,
        } = Preview::new(n);
        let top = r.top();
        let response = reveal(ui, r, "open", "Notiz öffnen");
        let paper = t.paper(n.color);
        let fg = t.fg;
        let sub = tint(paper, fg, 183);
        let fill = if response.hovered() {
            tint(paper, fg, 9)
        } else {
            paper
        };
        ui.painter().rect_filled(
            r.translate(vec2(0., 1.5)),
            10,
            Color32::from_black_alpha(10),
        );
        ui.painter().rect_filled(r, 10, fill);
        let band = CornerRadius {
            nw: 10,
            ne: 10,
            sw: 0,
            se: 0,
        };
        ui.painter()
            .with_clip_rect(ui.clip_rect().intersect(rect(16., top, 328., 6.)))
            .rect_filled(rect(16., top, 328., 19.), band, t.band(n.color));
        if response.has_focus() || n.open {
            ui.painter().rect_stroke(
                r,
                10,
                Stroke::new(1.5_f32, rgb(BITS[n.color])),
                StrokeKind::Inside,
            );
        }
        let mut y = top + 15.;
        let mut tick = None;
        if !is_check {
            snippet(
                ui,
                rect(31., y, 264., 24.),
                &first.chars().take(200).collect::<String>(),
                16.,
                fg,
                false,
                if preview { 3 } else { 1 },
            );
            y += 27.;
        }
        for (i, line) in rows[..Preview::row_count(&rows)].iter().enumerate() {
            let checked = line.starts_with("☑ ");
            let task = checked || line.starts_with("☐ ");
            let x = if task { 54. } else { 31. };
            let text = if task { &line[4..] } else { line };
            if task {
                let b = rect(32., y + 3., 14., 14.);
                if checked {
                    ui.painter().rect_filled(b, 3, sub);
                    glyph(ui, "check", b.center(), 11., paper);
                } else {
                    ui.painter()
                        .rect_stroke(b, 3, Stroke::new(1.4_f32, sub), StrokeKind::Inside);
                }
                if reveal(ui, b.expand(4.), ("tick", i), "Aufgabe abhaken").clicked() {
                    // str::lines strips CRLF. Count the original characters
                    // only on click so mixed line endings keep exact offsets.
                    let body = n.doc.text.trim_start();
                    let leading = n.doc.text[..n.doc.text.len() - body.len()].chars().count();
                    let before: usize = body
                        .split_inclusive('\n')
                        .take(i + usize::from(!is_check))
                        .map(|line| line.chars().count())
                        .sum();
                    tick = Some(leading + before);
                }
            }
            snippet(
                ui,
                rect(x, y, if i == 0 && is_check { 294. } else { 326. } - x, 22.),
                &text.chars().take(150).collect::<String>(),
                14.5,
                if checked { sub } else { fg },
                checked,
                1,
            );
            y += 23.;
        }
        if let Some(pic) = n.images.first() {
            if let Some(texture) = self.textures.fetch(ui.ctx(), pic) {
                let dst = Rect::from_min_size(
                    pos2(31., r.bottom() - 111.),
                    texture.size_vec2()
                        * f32::min(290. / texture.size_vec2().x, 72. / texture.size_vec2().y),
                );
                ui.painter()
                    .image(texture.id(), dst, rect(0., 0., 1., 1.), Color32::WHITE);
            }
        }
        let foot = r.bottom() - 18.;
        txt(ui, 31., foot, &stamp(n.edited), 12., false, sub);
        if n.pinned {
            glyph(ui, "pin", pos2(319., foot), 15., sub);
        }
        if !n.images.is_empty() {
            glyph(ui, "image", pos2(287., foot), 14., sub);
            txt(ui, 298., foot, &n.images.len().to_string(), 12., false, sub);
        }
        let more = icon(
            ui,
            "more",
            rect(302., top + 10., 34., 29.),
            17.,
            sub,
            "Notizoptionen",
        );
        if more || response.secondary_clicked() {
            self.menu = Some((Menu::Card(id), pos2(94., top + 39.)));
        } else if let Some(i) = tick {
            let note = self.book.get_mut(id).unwrap();
            self.editors.entry(id).or_default().remember(&note.doc);
            note.doc.tick(i);
            note.touch();
            self.changed();
        } else if response.clicked() {
            self.open(ui.ctx(), id);
        }
    }
    fn menu_content(&mut self, ui: &mut Ui, p: Pos2, kind: Menu, t: Theme) -> bool {
        let ctx = ui.ctx().clone();
        let rr = |i: f32| rect(p.x + 6., p.y + 6. + i * 36., 238., 36.);
        match kind {
            Menu::Filter => {
                if let Some(i) = palette(ui, rr(0.), self.filter) {
                    self.filter = if self.filter == Some(i) {
                        None
                    } else {
                        Some(i)
                    };
                    self.reset_scroll = true;
                    return true;
                }
                if row(ui, rr(1.1), "filter", "Alle Farben", t.fg) {
                    self.filter = None;
                    self.reset_scroll = true;
                    return true;
                }
            }
            Menu::All => {
                if row(ui, rr(0.), "expand", "Alle Notizen anzeigen", t.fg) {
                    self.action(&ctx, Action::Show);
                    return true;
                }
                if row(ui, rr(1.), "min", "Alle Notizen ausblenden", t.fg) {
                    self.action(&ctx, Action::Hide);
                    return true;
                }
                if row(
                    ui,
                    rr(2.),
                    "pin",
                    if self.book.top {
                        "Liste lösen"
                    } else {
                        "Liste im Vordergrund"
                    },
                    t.fg,
                ) {
                    self.book.top = !self.book.top;
                    self.changed();
                    return true;
                }
                if row(
                    ui,
                    rr(3.),
                    "dock",
                    if self.book.dock {
                        "Abdocken"
                    } else {
                        "Rechts andocken"
                    },
                    t.fg,
                ) {
                    self.set_dock(&ctx);
                    return true;
                }
                if row(ui, rr(4.), "x", "StickyCraft beenden", t.fg) {
                    self.exit_requested = true;
                    return true;
                }
            }
            Menu::Card(id) => {
                let Some(n) = self.book.get(id) else {
                    return true;
                };
                if let Some(i) = palette(ui, rr(0.), Some(n.color)) {
                    let n = self.book.get_mut(id).unwrap();
                    n.color = i;
                    n.touch();
                    self.changed();
                    return true;
                }
                if row(
                    ui,
                    rr(1.15),
                    "expand",
                    if n.open {
                        "Zettel schließen"
                    } else {
                        "Notiz öffnen"
                    },
                    t.fg,
                ) {
                    if n.open {
                        self.close_note(&ctx, id);
                    } else {
                        self.open(&ctx, id);
                    }
                    return true;
                }
                if row(
                    ui,
                    rr(2.15),
                    "pin",
                    if n.pinned {
                        "Anheften lösen"
                    } else {
                        "Notiz anheften"
                    },
                    t.fg,
                ) {
                    self.pin(&ctx, id);
                    return true;
                }
                if row(ui, rr(3.15), "copy", "Text kopieren", t.fg) {
                    ctx.copy_text(n.doc.text.clone());
                    self.say("Text kopiert");
                    return true;
                }
                if row(
                    ui,
                    rr(4.15),
                    "del",
                    "Notiz löschen",
                    if t.dark { rgb(0xff9396) } else { rgb(0xae2631) },
                ) {
                    self.delete(&ctx, id);
                    return true;
                }
            }
        }
        false
    }
    fn preferences(&mut self, ui: &mut Ui, t: Theme) {
        let y = ui.cursor().min.y;
        ui.allocate_space(vec2(350., 650.));
        if icon(ui, "left", rect(10., y, 34., 36.), 18., t.fg, "Zurück") {
            self.settings = false;
        }
        txt(ui, 52., y + 18., "Einstellungen", 20., true, t.fg);
        let opts = [
            "Dunkles Design",
            "Löschen bestätigen",
            "Offene Zettel wiederherstellen",
        ];
        for (i, label) in opts.into_iter().enumerate() {
            let row = rect(16., y + 51. + i as f32 * 43., 328., 38.);
            let val = match i {
                0 => self.book.dark,
                1 => self.book.confirm,
                _ => self.book.remember,
            };
            let res = reveal(ui, row, label, label);
            highlight(ui, &res, row, t.fg);
            txt(ui, 20., row.center().y, label, 14., false, t.fg);
            let toggle = rect(300., row.top() + 8., 40., 22.);
            ui.painter()
                .rect_filled(toggle, 11, if val { t.active } else { t.edge });
            ui.painter().circle_filled(
                toggle.center() + vec2(if val { 9. } else { -9. }, 0.),
                8.,
                if val { rgb(0x202126) } else { t.panel },
            );
            if res.clicked() {
                match i {
                    0 => self.book.dark = !val,
                    1 => self.book.confirm = !val,
                    _ => self.book.remember = !val,
                }
                self.changed();
            }
        }
        txt(ui, 20., y + 201., "Farbe für neue Notizen", 14., true, t.fg);
        if let Some(col) = palette(
            ui,
            rect(11., y + 220., 336., 39.),
            Some(self.book.default_color),
        ) {
            self.book.default_color = col;
            self.changed();
        }
        txt(ui, 20., y + 287., "Schriftgröße", 14., false, t.fg);
        if icon(
            ui,
            "min",
            rect(223., y + 271., 32., 32.),
            15.,
            t.fg,
            "Kleiner",
        ) {
            self.book.font = (self.book.font - 1).max(12);
            self.changed();
        }
        center(
            ui,
            rect(255., y + 271., 50., 32.),
            &self.book.font.to_string(),
            15.,
            true,
            t.fg,
        );
        if icon(
            ui,
            "plus",
            rect(305., y + 271., 32., 32.),
            15.,
            t.fg,
            "Größer",
        ) {
            self.book.font = (self.book.font + 1).min(28);
            self.changed();
        }
        txt(
            ui,
            20.,
            y + 340.,
            "Datenschutz und Sicherung",
            16.,
            true,
            t.fg,
        );
        for (i, s) in [
            "Deine Notizen bleiben auf diesem PC. Windows",
            "verschlüsselt sie für dein Benutzerkonto.",
            "Exportierte Dateien sind unverschlüsselt.",
        ]
        .iter()
        .enumerate()
        {
            txt(ui, 20., y + 369. + i as f32 * 20., s, 13., false, t.sub);
        }
        let profile = rect(16., y + 429., 328., 38.);
        ui.painter().rect_filled(profile, 7, t.panel);
        glyph(ui, "lock", pos2(34., profile.center().y), 16., t.sub);
        txt(
            ui,
            51.,
            profile.center().y,
            r"%LOCALAPPDATA%\StickyCraft",
            13.,
            false,
            t.fg,
        );
        if icon(
            ui,
            "copy",
            rect(306., profile.top() + 3., 32., 32.),
            16.,
            t.sub,
            "Speicherort kopieren",
        ) {
            ui.ctx().copy_text(r"%LOCALAPPDATA%\StickyCraft".into());
            self.say("Speicherort kopiert");
        }
        if button(
            ui,
            rect(16., y + 483., 160., 38.),
            "",
            "Exportieren",
            t.panel,
            t.fg,
            Some(t.edge),
        ) {
            if let Err(e) = self.export() {
                err(&e);
            }
        }
        if button(
            ui,
            rect(184., y + 483., 160., 38.),
            "",
            "Importieren",
            t.panel,
            t.fg,
            Some(t.edge),
        ) {
            if let Err(e) = self.import() {
                err(&e);
            }
        }
        let bottom = y + 536.;
        if button(
            ui,
            rect(16., bottom, 328., 38.),
            "",
            "Alle Daten löschen",
            t.panel,
            if t.dark { rgb(0xff9396) } else { rgb(0xad202a) },
            Some(t.edge),
        ) {
            self.erase(ui.ctx());
        }
        center(
            ui,
            rect(16., bottom + 57., 328., 25.),
            concat!(
                "StickyCraft  ",
                env!("CARGO_PKG_VERSION"),
                "   ·   Freeware"
            ),
            13.,
            false,
            t.sub,
        );
    }
}
