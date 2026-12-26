use super::*;
use egui::text::{CCursor, CCursorRange, LayoutJob};
use std::ops::Range;

#[derive(Default)]
pub struct Edit {
    undo: VecDeque<(Rich, Range<usize>)>,
    redo: Vec<(Rich, Range<usize>)>,
    selected: Range<usize>,
    last_typed: Option<Instant>,
    menu: bool,
    focus: bool,
    pending: Option<Event>,
    notice: Option<(&'static str, Instant)>,
}

impl Edit {
    pub fn remember(&mut self, doc: &Rich) {
        self.last_typed = None;
        if self.undo.len() >= 60 {
            self.undo.pop_front();
        }
        self.undo.push_back((doc.clone(), self.selected.clone()));
        self.redo.clear();
    }
    fn typed(&mut self, doc: &Rich) {
        if self
            .last_typed
            .is_none_or(|t| t.elapsed() > Duration::from_millis(650))
        {
            self.remember(doc);
        }
        self.redo.clear();
        self.last_typed = Some(Instant::now());
    }
    fn restore(&mut self, doc: &mut Rich, redo: bool) -> bool {
        let change = if redo {
            self.redo.pop()
        } else {
            self.undo.pop_back()
        };
        if let Some((old, range)) = change {
            let current = (
                std::mem::replace(doc, old),
                std::mem::replace(&mut self.selected, range),
            );
            if redo {
                self.undo.push_back(current);
            } else {
                self.redo.push(current);
            }
            self.last_typed = None;
            return true;
        }
        false
    }
}
enum Cmd {
    None,
    OpenList,
    New,
    Close,
    Pin,
    Delete,
    Image,
    File(PathBuf),
    Pasted(image::RgbaImage),
    Remove(u64),
    View(u64),
    Search,
    Save,
}

fn paste_image(c: &mut arboard::Clipboard) -> Option<image::RgbaImage> {
    let img = c.get_image().ok()?;
    image::RgbaImage::from_raw(img.width as u32, img.height as u32, img.bytes.into_owned())
}
fn editor_id(id: u64) -> Id {
    Id::new(("doc", id))
}
fn select(ctx: &Context, id: Id, range: Range<usize>) {
    let mut state = TextEdit::load_state(ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(CCursorRange::two(
        CCursor::new(range.start),
        CCursor::new(range.end),
    )));
    state.store(ctx, id);
    ctx.memory_mut(|m| m.request_focus(id));
    ctx.request_repaint();
}
fn rich_layout(text: &str, styles: &[u8], size: f32, fg: Color32, width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    let mut start = 0;
    let mut mark = styles.first().copied().unwrap_or_default();
    let mut append = |s: &str, m: u8| {
        let font_id = if m & BOLD != 0 {
            FontId::new(size, FontFamily::Name("bold".into()))
        } else {
            font(size, false)
        };
        let line = Stroke::new(1.0_f32, fg);
        job.append(
            s,
            0.,
            TextFormat {
                font_id,
                color: fg,
                italics: m & ITALIC != 0,
                line_height: Some(size * 1.42),
                underline: if m & UNDERLINE != 0 {
                    line
                } else {
                    Stroke::NONE
                },
                strikethrough: if m & STRIKE != 0 { line } else { Stroke::NONE },
                ..Default::default()
            },
        );
    };
    for (i, (byte, _)) in text.char_indices().enumerate() {
        let next = styles.get(i).copied().unwrap_or_default();
        if mark != next {
            append(&text[start..byte], mark);
            start = byte;
            mark = next;
        }
    }
    append(&text[start..], mark);
    job
}
fn tool(ui: &Ui, r: Rect, flag: u8, tip: &str, on: bool, t: Theme) -> bool {
    let response = reveal(ui, r, ("format", flag), tip);
    if on {
        ui.painter()
            .rect_filled(r.shrink(1.), 5, t.fg.gamma_multiply(0.13));
    }
    highlight(ui, &response, r.shrink(1.), t.fg);
    if flag == BULLET || flag == CHECK {
        glyph(
            ui,
            if flag == CHECK { "tasks" } else { "list" },
            r.center(),
            18.,
            t.fg,
        );
    } else {
        let s = match flag {
            BOLD => "B",
            ITALIC => "I",
            UNDERLINE => "U",
            _ => "S",
        };
        let job = rich_layout(s, &[flag], 17., t.fg, 30.);
        let g = ui.fonts(|f| f.layout_job(job));
        ui.painter().galley(r.center() - g.size() * 0.5, g, t.fg);
    }
    response.on_hover_text(tip).clicked()
}
fn body(
    ui: &mut Ui,
    n: &mut Note,
    ed: &mut Edit,
    t: Theme,
    size: f32,
    cache: &mut Textures,
    cmd: &mut Cmd,
) -> bool {
    let ctx = ui.ctx().clone();
    let id = editor_id(n.id);
    let r = ui.max_rect();
    let mut changed = false;
    let mut action = None;
    let over = ed.menu;
    let focus = std::mem::take(&mut ed.focus);
    if focus {
        ctx.memory_mut(|m| m.request_focus(id));
    }
    let active = n.doc.active(ed.selected.clone());
    let tools = [
        (BOLD, "Fett · Strg+B"),
        (ITALIC, "Kursiv · Strg+I"),
        (UNDERLINE, "Unterstreichen · Strg+U"),
        (STRIKE, "Durchstreichen · Strg+T"),
        (BULLET, "Aufzählung · Strg+Umschalt+L"),
        (CHECK, "Checkliste"),
    ];
    let bar = rect(1., r.bottom() - 45., r.width() - 2., 44.);
    ui.painter()
        .rect_filled(bar, 0, t.panel.gamma_multiply(0.29));
    ui.painter().hline(
        1.0..=r.width() - 1.,
        bar.top(),
        Stroke::new(1.0_f32, t.fg.gamma_multiply(0.12)),
    );
    let step = ((bar.width() - 14.) / 7.).min(43.);
    for (i, (f, tip)) in tools.into_iter().enumerate() {
        if tool(
            ui,
            rect(7. + step * i as f32, bar.top() + 5., step - 1., 34.),
            f,
            tip,
            active & f != 0,
            t,
        ) {
            action = Some(f);
        }
    }
    if icon(
        ui,
        "image",
        rect(bar.right() - step - 5., bar.top() + 5., step, 34.),
        19.,
        t.fg,
        "Bild hinzufügen",
    ) {
        *cmd = Cmd::Image;
    }
    if !over {
        if shift(&ctx, Key::F) || ctrl(&ctx, Key::B) {
            action = Some(BOLD);
        }
        if shift(&ctx, Key::K) || ctrl(&ctx, Key::I) {
            action = Some(ITALIC);
        }
        if shift(&ctx, Key::U) || ctrl(&ctx, Key::U) {
            action = Some(UNDERLINE);
        }
        if ctrl(&ctx, Key::T) {
            action = Some(STRIKE);
        }
        if shift(&ctx, Key::L) {
            action = Some(BULLET);
        }
        let redo = shift(&ctx, Key::Z) || ctrl(&ctx, Key::Y);
        if (redo || ctrl(&ctx, Key::Z)) && ed.restore(&mut n.doc, redo) {
            changed = true;
            select(&ctx, id, ed.selected.clone());
        }
        if let Some(event) = ed.pending.take() {
            ctx.input_mut(|i| i.events.push(event));
        }
        if ctx.input(|i| {
            i.events.iter().any(
                |e| matches!(e,Event::Key{key:Key::V,modifiers,pressed:false,..} if modifiers.ctrl),
            )
        }) {
            if let Ok(mut clipboard) = arboard::Clipboard::new() {
                if clipboard.get_text().map_or(true, |s| s.is_empty()) {
                    if let Some(img) = paste_image(&mut clipboard) {
                        *cmd = Cmd::Pasted(img);
                    }
                }
            }
        }
        let limit = MAX_TEXT.saturating_sub(n.doc.style.len().saturating_sub(ed.selected.len()));
        ctx.input_mut(|i| {
            i.events.retain(|e| {
                if matches!(e,Event::Paste(s)|Event::Text(s) if s.chars().count()>limit) {
                    ed.notice = Some(("Zu lang · Limit 160.000 Zeichen", Instant::now()));
                    return false;
                }
                true
            });
        });
        if let Some(p) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone())) {
            *cmd = Cmd::File(p);
        }
        if ed.selected.is_empty()
            && ctx.input(|i| i.key_pressed(Key::Enter) && i.modifiers.is_none())
            && ed.selected.start <= n.doc.style.len()
        {
            let old = n.doc.clone();
            if n.doc.style.len() + 3 <= MAX_TEXT {
                if let Some(p) = n.doc.next_item(ed.selected.start) {
                    enter(&ctx, Key::Enter);
                    ed.remember(&old);
                    ed.selected = p..p;
                    select(&ctx, id, ed.selected.clone());
                    changed = true;
                }
            }
        }
    }
    if let Some(flag) = action {
        ed.remember(&n.doc);
        let old = ed.selected.clone();
        let original = n.doc.clone();
        ed.selected = n.doc.toggle(ed.selected.clone(), flag);
        if n.doc.style.len() > MAX_TEXT {
            n.doc = original;
            ed.selected = old;
            ed.notice = Some(("Zu lang · Limit 160.000 Zeichen", Instant::now()));
        }
        select(&ctx, id, ed.selected.clone());
        changed = true;
    }
    let contents = rect(10., 46., r.width() - 20., bar.top() - 51.);
    ui.scope_builder(UiBuilder::new().max_rect(contents), |ui| {
        ScrollArea::vertical()
            .id_salt(("editor", n.id))
            .auto_shrink(false)
            .drag_to_scroll(false)
            .min_scrolled_height(30.)
            .show(ui, |ui| {
                let old = n.doc.clone();
                let mut lay = |ui: &Ui, s: &str, width: f32| {
                    ui.fonts(|f| f.layout_job(rich_layout(s, &old.style, size, t.fg, width)))
                };
                let h = if n.images.is_empty() {
                    contents.height() - 5.
                } else {
                    60.
                };
                let output = TextEdit::multiline(&mut n.doc)
                    .id(id)
                    .frame(false)
                    .char_limit(MAX_TEXT)
                    .margin(Margin::symmetric(5, 3))
                    .hint_text("Notiz schreiben …")
                    .desired_rows(1)
                    .desired_width(contents.width() - 10.)
                    .min_size(vec2(contents.width() - 11., h))
                    .font(font(size, false))
                    .layouter(&mut lay)
                    .show(ui);
                let mut sel = output
                    .cursor_range
                    .map(|c| c.as_sorted_char_range())
                    .unwrap_or_else(|| ed.selected.clone());
                if output.response.changed() {
                    ed.typed(&old);
                    changed = true;
                    ctx.request_repaint();
                } else if ed.selected != sel && action.is_none() {
                    n.doc.typing = None;
                    ed.last_typed = None;
                }
                sel.start = sel.start.min(n.doc.style.len());
                sel.end = sel.end.min(n.doc.style.len());
                ed.selected = sel;
                if output.response.hovered() {
                    if let Some(pointer) = ctx.pointer_hover_pos() {
                        let offset = pointer - output.galley_pos;
                        let cc = output
                            .galley
                            .cursor_from_pos(offset)
                            .ccursor
                            .index
                            .min(n.doc.style.len());
                        let start = cc - n.doc.line(cc);
                        let tag = n.doc.prefix(start);
                        let bounds = output.galley.pos_from_ccursor(CCursor::new(start));
                        if matches!(tag, "☐ " | "☑ ")
                            && offset.x >= bounds.left() - 2.
                            && offset.x < bounds.left() + size + 3.
                            && offset.y >= bounds.top()
                            && offset.y <= bounds.bottom()
                        {
                            ctx.set_cursor_icon(CursorIcon::PointingHand);
                            if output.response.clicked() {
                                ed.remember(&n.doc);
                                n.doc.tick(start);
                                changed = true;
                            }
                        }
                    }
                }
                output.response.context_menu(|ui| {
                    for (s, event) in [("Ausschneiden", Event::Cut), ("Kopieren", Event::Copy)] {
                        if ui.button(s).clicked() {
                            ed.pending = Some(event);
                            ed.focus = true;
                            ui.close_menu();
                            ctx.request_repaint();
                        }
                    }
                    if ui.button("Einfügen").clicked() {
                        if let Ok(text) = arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                            ed.pending = Some(Event::Paste(text.replace("\r\n", "\n")));
                        } else if let Some(img) = arboard::Clipboard::new()
                            .ok()
                            .and_then(|mut c| paste_image(&mut c))
                        {
                            *cmd = Cmd::Pasted(img);
                        }
                        ed.focus = true;
                        ui.close_menu();
                        ctx.request_repaint();
                    }
                    if ui.button("Bild aus Zwischenablage").clicked() {
                        if let Some(img) = arboard::Clipboard::new()
                            .ok()
                            .and_then(|mut c| paste_image(&mut c))
                        {
                            *cmd = Cmd::Pasted(img);
                        } else {
                            ed.notice = Some(("Kein Bild in der Zwischenablage", Instant::now()));
                        }
                        ed.focus = true;
                        ui.close_menu();
                        ctx.request_repaint();
                    }
                    if ui.button("Alles markieren").clicked() {
                        select(&ctx, id, 0..n.doc.style.len());
                        ui.close_menu();
                    }
                });
                for pic in &n.images {
                    let b = ui.available_width() - 12.;
                    let (r, _) = ui.allocate_exact_size(vec2(b, 107.), Sense::hover());
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    let Some(texture) = cache.fetch(&ctx, pic) else {
                        continue;
                    };
                    let dims = texture.size_vec2();
                    let sz = dims * ((b - 8.) / dims.x).min(100. / dims.y);
                    let dst = Rect::from_min_size(r.min + vec2(4., 2.), sz);
                    ui.painter()
                        .image(texture.id(), dst, rect(0., 0., 1., 1.), Color32::WHITE);
                    if reveal(ui, dst, ("picture", pic.id), "Bild vergrößern").clicked() {
                        *cmd = Cmd::View(pic.id);
                    }
                    let rem = rect(dst.right() - 27., dst.top() + 2., 25., 25.);
                    ui.painter().rect_filled(rem, 5, t.panel);
                    ui.push_id(pic.id, |ui| {
                        if icon(ui, "x", rem, 12., t.fg, "Bild entfernen") {
                            *cmd = Cmd::Remove(pic.id);
                        }
                    });
                }
            });
    });
    changed
}
fn note_ui(
    ctx: &Context,
    n: &mut Note,
    ed: &mut Edit,
    t: Theme,
    font_size: f32,
    cache: &mut Textures,
) -> (Cmd, bool) {
    let mut cmd = Cmd::None;
    let mut changed = false;
    let info = ctx.input(|i| i.viewport().clone());
    // Consume pending input before closing, even if the shortcut arrived in the same frame.
    let closing = info.close_requested() || ctrl(ctx, Key::W);
    if ctrl(ctx, Key::N) {
        cmd = Cmd::New;
    }
    if ctrl(ctx, Key::D) {
        cmd = Cmd::Delete;
    }
    if ctrl(ctx, Key::F) {
        cmd = Cmd::Search;
    }
    if ctrl(ctx, Key::S) {
        cmd = Cmd::Save;
    }
    if ctrl(ctx, Key::H) {
        cmd = Cmd::OpenList;
    }
    let paper = t.paper(n.color);
    CentralPanel::default()
        .frame(Frame::NONE.fill(paper))
        .show(ctx, |ui| {
            let w = ui.max_rect().width();
            ui.painter()
                .rect_filled(rect(0., 0., w, 39.), 0, t.band(n.color));
            title_drag(ui, rect(40., 5., w - 151., 33.));
            if icon(
                ui,
                "plus",
                rect(6., 4., 34., 32.),
                18.,
                t.fg,
                "Neue Notiz · Strg+N",
            ) {
                cmd = Cmd::New;
            }
            let pin = rect(w - 109., 4., 34., 32.);
            if n.pinned {
                ui.painter()
                    .rect_filled(pin.shrink(1.), 5, t.fg.gamma_multiply(0.16));
            }
            if icon(
                ui,
                "pin",
                pin,
                17.,
                t.fg,
                if n.pinned {
                    "Anheften lösen"
                } else {
                    "Immer im Vordergrund"
                },
            ) {
                cmd = Cmd::Pin;
            }
            if icon(
                ui,
                "more",
                rect(w - 75., 4., 35., 32.),
                18.,
                t.fg,
                "Weitere Optionen",
            ) {
                ed.menu = !ed.menu;
            }
            if icon(
                ui,
                "x",
                rect(w - 40., 4., 34., 32.),
                15.,
                t.fg,
                "Zettel schließen · Strg+W",
            ) {
                cmd = Cmd::Close;
            }
            changed |= body(ui, n, ed, t, font_size, cache, &mut cmd);
            if let Some((msg, time)) = ed.notice {
                if time.elapsed() < Duration::from_secs(3) {
                    let r = rect(9., ui.max_rect().bottom() - 85., w - 18., 34.);
                    ui.painter().rect_filled(r, 6, t.fg);
                    center(ui, r, msg, 13., true, t.bg);
                    ctx.request_repaint_after(Duration::from_millis(250));
                } else {
                    ed.notice = None;
                }
            }
            chrome(ui, t, true);
            if ed.menu {
                let close = list::popup(
                    ctx,
                    Id::new(("note-menu", n.id)),
                    pos2(w - 255., 40.),
                    248.,
                    163.,
                    t,
                    |ui, p| {
                        let r = |i: f32| rect(p.x + 6., p.y + 6. + 36. * i, 236., 36.);
                        if let Some(i) = palette(ui, r(0.), Some(n.color)) {
                            n.color = i;
                            changed = true;
                            return true;
                        }
                        if row(ui, r(1.15), "note", "Notizliste öffnen", t.fg) {
                            cmd = Cmd::OpenList;
                            return true;
                        }
                        if row(ui, r(2.15), "copy", "Text kopieren", t.fg) {
                            ctx.copy_text(n.doc.text.clone());
                            return true;
                        }
                        if row(
                            ui,
                            r(3.15),
                            "del",
                            "Notiz löschen",
                            if t.dark { rgb(0xff9396) } else { rgb(0xb32533) },
                        ) {
                            cmd = Cmd::Delete;
                            return true;
                        }
                        false
                    },
                );
                if close {
                    ed.menu = false;
                    ed.focus = true;
                }
            }
        });
    if changed {
        n.touch();
    }
    if info.minimized != Some(true) {
        if let Some(r) = info
            .outer_rect
            .filter(|r| r.width() >= 240. && r.height() >= 165. && r.top() > -30000.)
        {
            if n.pos != Some(r.min.into()) || n.size != [r.width(), r.height()] {
                n.pos = Some(r.min.into());
                n.size = [r.width(), r.height()];
                changed = true;
            }
        }
    }
    (if closing { Cmd::Close } else { cmd }, changed)
}
impl Sticky {
    pub fn windows(&mut self, ctx: &Context, t: Theme) {
        let open: Vec<_> = self
            .book
            .notes
            .iter()
            .filter(|n| n.open)
            .map(|n| n.id)
            .collect();
        let size = self.book.font as f32;
        let root = ctx
            .input(|i| i.viewport().outer_rect)
            .unwrap_or_else(|| rect(0., 0., WIDTH, 600.));
        let work = screen();
        for (index, id) in open.into_iter().enumerate() {
            let Some(note) = self.book.get_mut(id) else {
                continue;
            };
            let ed = self.editors.entry(id).or_default();
            let focus_note = self.focus == Some(id);
            if focus_note {
                ed.focus = true;
                self.focus = None;
            }
            let dx = (index % 9) as f32 * 25.;
            let anchor = if root.right() + note.size[0] + 28. < work.right() {
                root.right() + 16.
            } else {
                root.left() - note.size[0] - 16.
            };
            let p = note.pos.map(Pos2::from).unwrap_or_else(|| {
                pos2(
                    (anchor + dx)
                        .clamp(work.left(), (work.right() - note.size[0]).max(work.left())),
                    (root.top() + dx).clamp(work.top(), (work.bottom() - 70.).max(work.top())),
                )
            });
            let vp = ViewportBuilder::default()
                .with_title("StickyCraft · Notiz")
                .with_decorations(false)
                .with_inner_size(note.size)
                .with_min_inner_size([254., 180.])
                .with_position(p)
                .with_window_level(level(note.pinned))
                .with_active(false);
            let (mut cmd, changed) = ctx.show_viewport_immediate(viewport(id), vp, |c, _| {
                if focus_note && c.viewport_id() != ViewportId::ROOT {
                    focus(c, c.viewport_id());
                }
                note_ui(c, note, ed, t, size, &mut self.textures)
            });
            if changed {
                self.changed();
                ctx.request_repaint();
            }
            if matches!(cmd, Cmd::Image) {
                cmd = rfd::FileDialog::new()
                    .add_filter("Bild", &["png", "jpg", "jpeg", "webp"])
                    .pick_file()
                    .map(Cmd::File)
                    .unwrap_or(Cmd::None);
            }
            match cmd {
                Cmd::None => continue,
                Cmd::New => self.action(ctx, Action::Add),
                Cmd::Pin => self.pin(ctx, id),
                Cmd::Search | Cmd::OpenList => {
                    focus(ctx, ViewportId::ROOT);
                    self.settings = false;
                    self.search = matches!(cmd, Cmd::Search);
                }
                Cmd::Delete => {
                    self.delete(ctx, id);
                    if !self.book.notes.iter().any(|n| n.open)
                        && ctx.input(|i| i.viewport().minimized == Some(true))
                    {
                        focus(ctx, ViewportId::ROOT);
                    }
                }
                Cmd::Save => {
                    self.changed();
                    if !self.flush() {
                        err(self.save_error.as_deref().unwrap_or_default());
                    }
                }
                Cmd::Close => {
                    self.book.get_mut(id).unwrap().open = false;
                    self.editors.remove(&id);
                    self.changed();
                    self.flush();
                    if !self.book.notes.iter().any(|n| n.open)
                        && ctx.input(|i| i.viewport().minimized == Some(true))
                    {
                        focus(ctx, ViewportId::ROOT);
                    }
                }
                Cmd::Remove(pic) => {
                    if !self.book.confirm
                        || ask("Bild entfernen?", "Dieses Bild aus der Notiz löschen?")
                    {
                        let n = self.book.get_mut(id).unwrap();
                        n.images.retain(|p| p.id != pic);
                        n.touch();
                        self.textures.0.retain(|x| x.0 != pic);
                        self.changed();
                    }
                }
                Cmd::View(pic) => self.gallery = Some(pic),
                Cmd::File(ref path) => {
                    let pic = Picture::from_path(self.book.take_id(), path);
                    self.add_picture(id, pic);
                }
                Cmd::Pasted(img) => {
                    let pic = Picture::new(self.book.take_id(), img);
                    self.add_picture(id, pic);
                }
                Cmd::Image => {}
            }
            ctx.request_repaint();
        }
        if let Some(id) = self.gallery {
            let Some(pic) = self
                .book
                .notes
                .iter()
                .flat_map(|n| n.images.iter())
                .find(|pic| pic.id == id)
            else {
                self.gallery = None;
                return;
            };
            if let Some(tex) = self.textures.fetch(ctx, pic) {
                let vp = ViewportBuilder::default()
                    .with_title("StickyCraft · Bild")
                    .with_inner_size([690., 510.])
                    .with_min_inner_size([400., 300.]);
                let done =
                    ctx.show_viewport_immediate(ViewportId::from_hash_of("preview"), vp, |c, _| {
                        CentralPanel::default()
                            .frame(Frame::NONE.fill(rgb(0x19191b)))
                            .show(c, |ui| {
                                let r = ui.max_rect().shrink(6.);
                                let scale = (r.width() / tex.size_vec2().x)
                                    .min(r.height() / tex.size_vec2().y);
                                ui.painter().image(
                                    tex.id(),
                                    Rect::from_center_size(r.center(), tex.size_vec2() * scale),
                                    rect(0., 0., 1., 1.),
                                    Color32::WHITE,
                                );
                            });
                        c.input(|i| i.viewport().close_requested() || i.key_pressed(Key::Escape))
                    });
                if done {
                    self.gallery = None;
                    ctx.request_repaint();
                }
            }
        }
    }
    fn add_picture(&mut self, id: u64, pic: Result<Picture, String>) {
        match pic.and_then(|p| self.book.attach(id, p)) {
            Ok(()) => self.changed(),
            Err(e) => err(&e),
        }
    }
}
