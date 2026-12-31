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
    pending: Vec<Event>,
    closing: bool,
    notice: Option<(&'static str, Instant)>,
}

impl Edit {
    pub fn has_pending_input(&self) -> bool {
        !self.pending.is_empty()
    }

    pub fn defer_close(&mut self) -> bool {
        if self.has_pending_input() {
            self.closing = true;
            return true;
        }
        false
    }

    // TextEdit updates the selection only when rendered. A shortcut that
    // depends on a preceding edit must see that updated selection, even when
    // Windows delivers both events before a single repaint.
    fn prepare_input(&mut self, ctx: &Context) {
        ctx.input_mut(|input| {
            let events = &mut input.events;
            if self.has_pending_input() {
                self.pending.append(events);
                *events = std::mem::take(&mut self.pending);
            }
            let mut edited = false;
            let mut selection_pending = false;
            for (i, event) in events.iter().enumerate() {
                let (separate, selection) = match event {
                    Event::Paste(_) | Event::Cut => (true, true),
                    Event::Text(_) => (selection_pending, false),
                    Event::Ime(_) => (false, false),
                    Event::Key {
                        key,
                        modifiers,
                        pressed: true,
                        ..
                    } => {
                        use Key::*;
                        let command = *key == Enter
                            || (modifiers.ctrl && matches!(key, B | I | U | T | Y | Z | L | K | F));
                        let movement = matches!(key, ArrowUp | ArrowDown | ArrowLeft | ArrowRight)
                            || matches!(key, Home | End | Backspace | Delete | PageUp | PageDown)
                            || (*key == A && modifiers.ctrl);
                        if !command && !movement {
                            continue;
                        }
                        (command, movement)
                    }
                    _ => continue,
                };
                if edited && separate {
                    self.pending = events.split_off(i);
                    break;
                }
                selection_pending |= selection;
                edited = true;
            }
        });
        if self.has_pending_input() {
            ctx.request_repaint();
        }
    }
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

// egui-winit consumes a paste keypress, even if the clipboard contains
// only an image. Observe the shortcut on key-down in our own event loop.
// The user may release Ctrl before V or switch windows before key-up.
thread_local! {
    static PASTE: std::cell::Cell<Option<(usize, u32, Instant)>> = const { std::cell::Cell::new(None) };
}

pub(super) fn observe_paste(msg: &MSG) {
    use windows_sys::Win32::{
        System::DataExchange::GetClipboardSequenceNumber,
        UI::Input::KeyboardAndMouse::{
            GetKeyState, VK_CONTROL, VK_INSERT, VK_MENU, VK_SHIFT, VK_V,
        },
    };
    if msg.message != WM_KEYDOWN || msg.lParam & (1 << 30) != 0 {
        return;
    }
    let modifier = match msg.wParam as u16 {
        VK_V => VK_CONTROL,
        VK_INSERT => VK_SHIFT,
        _ => return,
    };
    // SAFETY: only inspect the modifier state of the current UI thread.
    unsafe {
        if GetKeyState(modifier.into()) < 0
            && GetKeyState(VK_MENU.into()) >= 0
            && !msg.hwnd.is_null()
            && GetForegroundWindow() == msg.hwnd
        {
            PASTE.set(Some((
                msg.hwnd as usize,
                GetClipboardSequenceNumber(),
                Instant::now(),
            )));
        }
    }
}

fn take_image_paste(ctx: &Context) -> bool {
    if !ctx.input(|i| i.focused) {
        return false;
    }
    PASTE.take().is_some_and(|(window, sequence, at)| {
        // Never paste from a changed clipboard or into a newly focused window.
        at.elapsed() < Duration::from_secs(2)
            && unsafe {
                GetForegroundWindow() as usize == window
                    && windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber()
                        == sequence
            }
            && !ctx.input(|i| i.events.iter().any(|e| matches!(e, Event::Paste(_))))
    })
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
        if take_image_paste(&ctx) {
            if let Ok(mut clipboard) = arboard::Clipboard::new() {
                if clipboard.get_text().map_or(true, |s| s.is_empty()) {
                    if let Some(img) = paste_image(&mut clipboard) {
                        *cmd = Cmd::Pasted(img);
                    }
                }
            }
        }
        if let Some(p) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone())) {
            *cmd = Cmd::File(p);
        }
        let plain_enter = ctx.input(|i| {
            i.events.iter().any(|event| {
                matches!(event, Event::Key { key: Key::Enter, pressed: true, modifiers, .. }
                    if modifiers.is_none())
            })
        });
        if ed.selected.is_empty() && plain_enter && ed.selected.start <= n.doc.style.len() {
            let old = n.doc.clone();
            if let Some(p) = n.doc.next_item(ed.selected.start) {
                enter(&ctx, Key::Enter);
                if n.doc.style.len() > MAX_TEXT {
                    n.doc = old;
                    ed.notice = Some(("Zu lang · Limit 160.000 Zeichen", Instant::now()));
                } else {
                    ed.remember(&old);
                    ed.selected = p..p;
                    select(&ctx, id, ed.selected.clone());
                    changed = true;
                }
            }
        }
    }
    if let Some(flag) = action {
        let old = ed.selected.clone();
        let original = n.doc.clone();
        let selection = n.doc.toggle(old, flag);
        if n.doc.style.len() > MAX_TEXT {
            n.doc = original;
            ed.notice = Some(("Zu lang · Limit 160.000 Zeichen", Instant::now()));
        } else {
            ed.remember(&original);
            ed.selected = selection;
            changed = true;
        }
        select(&ctx, id, ed.selected.clone());
    }
    let mut limit = MAX_TEXT.saturating_sub(n.doc.style.len().saturating_sub(ed.selected.len()));
    ctx.input_mut(|i| {
        i.events.retain(|e| {
            let count = match e {
                Event::Paste(s) | Event::Text(s) => s.chars().count(),
                Event::Key {
                    key: Key::Enter,
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.is_none() => 1,
                _ => return true,
            };
            if count > limit {
                ed.notice = Some(("Zu lang · Limit 160.000 Zeichen", Instant::now()));
                return false;
            }
            limit -= count;
            true
        });
    });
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
                // TextEdit removes the selection before inserting its replacement.
                // Inherit common styling before that information disappears.
                let replacing = !ed.selected.is_empty()
                    && ctx.input(|i| {
                        i.events
                            .iter()
                            .any(|e| matches!(e, Event::Text(_) | Event::Paste(_)))
                    });
                if replacing {
                    n.doc.typing = Some(old.active(ed.selected.clone()));
                }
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
                if replacing {
                    n.doc.typing = old.typing;
                }
                let mut sel = output
                    .cursor_range
                    .map(|c| c.as_sorted_char_range())
                    .unwrap_or_else(|| ed.selected.clone());
                if output.response.changed() && old != n.doc {
                    if ctx.input(|i| {
                        i.events
                            .iter()
                            .any(|e| matches!(e, Event::Paste(_) | Event::Cut))
                    }) {
                        ed.remember(&old);
                    } else {
                        ed.typed(&old);
                    }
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
                            ed.pending.push(event);
                            ed.focus = true;
                            ui.close_menu();
                            ctx.request_repaint();
                        }
                    }
                    if ui.button("Einfügen").clicked() {
                        if let Ok(text) = arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                            ed.pending.push(Event::Paste(text.replace("\r\n", "\n")));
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
    ed.prepare_input(ctx);
    ed.closing |= ctrl(ctx, Key::W) || info.close_requested();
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
                ed.closing = true;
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
    (cmd, changed)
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
            let closing = !ed.has_pending_input() && std::mem::take(&mut ed.closing);
            if changed {
                self.changed();
                ctx.request_repaint();
            }
            // A drop or image paste in this frame is part of the final edit.
            if closing && !matches!(cmd, Cmd::File(_) | Cmd::Pasted(_)) {
                cmd = Cmd::None;
            }
            if matches!(cmd, Cmd::Image) {
                cmd = modal(|| {
                    rfd::FileDialog::new()
                        .add_filter("Bild", &["png", "jpg", "jpeg", "webp"])
                        .pick_file()
                })
                .map(Cmd::File)
                .unwrap_or(Cmd::None);
            }
            match cmd {
                Cmd::None if !closing => continue,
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
                    if !self.add_picture(id, pic) {
                        continue;
                    }
                }
                Cmd::Pasted(img) => {
                    let pic = Picture::new(self.book.take_id(), img);
                    if !self.add_picture(id, pic) {
                        continue;
                    }
                }
                Cmd::None | Cmd::Image => {}
            }
            if closing {
                self.close_note(ctx, id);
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
    pub(super) fn close_note(&mut self, ctx: &Context, id: u64) {
        if self.editors.get_mut(&id).is_some_and(Edit::defer_close) {
            ctx.request_repaint();
            return;
        }
        self.book.get_mut(id).unwrap().open = false;
        self.changed();
        if !self.flush() {
            self.book.get_mut(id).unwrap().open = true;
            let ed = self.editors.entry(id).or_default();
            ed.notice = Some(("Nicht gespeichert · Zettel bleibt offen", Instant::now()));
            ed.focus = true;
            ctx.send_viewport_cmd_to(viewport(id), ViewportCommand::CancelClose);
            return;
        }
        self.editors.remove(&id);
        if !self.book.notes.iter().any(|n| n.open)
            && ctx.input(|i| i.viewport().minimized == Some(true))
        {
            focus(ctx, ViewportId::ROOT);
        }
    }
    fn add_picture(&mut self, id: u64, pic: Result<Picture, String>) -> bool {
        if let Err(e) = pic.and_then(|p| self.book.attach(id, p)) {
            err(&e);
            return false;
        }
        self.changed();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn key(key: Key) -> Event {
        Event::Key {
            key,
            modifiers: if key == Key::Enter {
                Modifiers::NONE
            } else {
                Modifiers::CTRL | Modifiers::COMMAND
            },
            physical_key: Some(key),
            repeat: false,
            pressed: true,
        }
    }

    struct Editor {
        ctx: Context,
        app: Sticky,
    }
    impl Editor {
        fn new() -> Self {
            let ctx = Context::default();
            ctx.set_embed_viewports(true);
            let mut app = Sticky::new(&ctx, Book::default(), None, None);
            app.action(&ctx, Action::New);
            let mut this = Self { ctx, app };
            this.draw(vec![]);
            this
        }
        fn draw(&mut self, events: Vec<Event>) {
            self.input(RawInput {
                events,
                ..Default::default()
            });
        }
        fn input(&mut self, mut data: RawInput) {
            data.screen_rect = Some(rect(0., 0., 300., 300.));
            let _ = self
                .ctx
                .run(data, |ctx| self.app.windows(ctx, Theme::new(false)));
        }
        fn doc(&self) -> &Rich {
            &self.app.book.notes[0].doc
        }
    }

    #[test]
    fn quick_typing_enter_and_close_preserve_checklist_order() {
        let mut a = Editor::new();
        a.draw(vec![Event::Text("☐ ".into())]);
        a.draw(vec![
            Event::Text("Köln".into()),
            key(Key::Enter),
            Event::Text("Bonn".into()),
            key(Key::W),
        ]);
        a.draw(vec![]);
        assert_eq!(a.doc().text, "☐ Köln\n☐ Bonn");
        assert!(!a.app.book.notes[0].open);
    }

    #[test]
    fn rapid_select_all_then_bold_formats_the_selected_text() {
        let mut a = Editor::new();
        a.draw(vec![Event::Text("Größe".into())]);
        a.draw(vec![key(Key::A), key(Key::B)]);
        a.draw(vec![]);
        assert_eq!(a.doc().style, [BOLD; 5]);
    }

    #[test]
    fn undo_after_paste_preserves_the_preceding_typing() {
        let mut a = Editor::new();
        a.draw(vec![Event::Text("Ziel ".into())]);
        a.draw(vec![Event::Paste("Wien".into())]);
        a.draw(vec![key(Key::Z)]);
        assert_eq!(a.doc().text, "Ziel ");
        a.draw(vec![key(Key::Y)]);
        assert_eq!(a.doc().text, "Ziel Wien");
    }

    #[test]
    fn replacing_formatted_unicode_text_preserves_styles_and_undo() {
        let mut a = Editor::new();
        a.draw(vec![Event::Text("Übung".into())]);
        a.draw(vec![key(Key::A)]);
        a.draw(vec![key(Key::I)]);
        a.draw(vec![key(Key::U)]);
        let before = a.doc().clone();
        a.draw(vec![Event::Paste("雪🍏".into())]);
        assert_eq!(a.doc().style, [ITALIC | UNDERLINE; 2]);
        a.draw(vec![key(Key::Z)]);
        assert_eq!(*a.doc(), before);
        a.draw(vec![key(Key::Y)]);
        assert_eq!(a.doc().text, "雪🍏");
        assert_eq!(a.doc().style, [ITALIC | UNDERLINE; 2]);
    }

    #[test]
    fn plain_enter_counts_towards_the_limit_and_warns_without_truncating() {
        let mut a = Editor::new();
        a.draw(vec![Event::Paste("x".repeat(MAX_TEXT - 1))]);
        a.draw(vec![key(Key::Enter), Event::Text("y".into())]);
        assert_eq!(a.doc().style.len(), MAX_TEXT);
        assert!(a.doc().text.ends_with('\n'));
        assert!(a.app.editors[&1].notice.is_some());
        a.app.editors.get_mut(&1).unwrap().notice = None;
        a.draw(vec![key(Key::Enter)]);
        assert!(a.app.editors[&1].notice.is_some());
        assert_eq!(a.doc().style.len(), MAX_TEXT);
    }

    #[test]
    fn full_note_rejects_longer_list_without_losing_redo() {
        let mut a = Editor::new();
        let full = "x".repeat(MAX_TEXT);
        a.draw(vec![Event::Paste(full.clone())]);
        a.draw(vec![key(Key::A)]);
        a.draw(vec![Event::Text("Entwurf".into())]);
        a.draw(vec![key(Key::Z)]);
        let mut bullet = key(Key::L);
        if let Event::Key { modifiers, .. } = &mut bullet {
            modifiers.shift = true;
        }
        a.draw(vec![bullet]);
        assert_eq!(a.doc().text.len(), MAX_TEXT);
        assert!(a.doc().text == full);
        assert!(a.app.editors[&1].notice.is_some());
        a.draw(vec![key(Key::Y)]);
        assert_eq!(a.doc().text, "Entwurf");
    }

    #[test]
    fn an_empty_task_can_be_removed_at_the_character_limit() {
        let mut a = Editor::new();
        let prefix = format!("{}\n", "ü".repeat(MAX_TEXT - 3));
        a.draw(vec![Event::Paste(format!("{prefix}☐ "))]);
        a.draw(vec![key(Key::Enter)]);
        assert_eq!(a.doc().style.len(), MAX_TEXT - 2);
        assert!(a.doc().text == prefix);
    }

    #[test]
    fn dropped_picture_is_applied_before_quick_close() {
        let mut a = Editor::new();
        a.input(RawInput {
            events: vec![key(Key::W)],
            dropped_files: vec![DroppedFile {
                path: Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/stickycraft.png")),
                ..Default::default()
            }],
            ..Default::default()
        });
        assert_eq!(a.app.book.notes[0].images.len(), 1);
        assert!(!a.app.book.notes[0].open);
    }

    #[test]
    fn unsaved_editor_keeps_text_and_history_until_close_succeeds() {
        use std::fs;
        let mut a = Editor::new();
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("editor-retry-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        a.app.store = Some(Store::open_in(path.clone()).unwrap());
        assert!(a.app.flush());
        let temp = path.join("notizen.tmp");
        fs::write(&temp, b"busy").unwrap();
        a.draw(vec![Event::Text("Behalten".into()), key(Key::W)]);
        assert!(a.app.book.notes[0].open && a.app.save_error.is_some());
        assert_eq!(a.doc().text, "Behalten");
        assert!(!a.app.editors[&1].undo.is_empty());
        assert!(a.app.editors[&1].notice.is_some());
        fs::remove_file(temp).unwrap();
        a.draw(vec![key(Key::W)]);
        assert!(!a.app.book.notes[0].open && a.app.save_error.is_none());
        drop(a);
        let store = Store::open_in(path.clone()).unwrap();
        let book = store.load().unwrap().unwrap();
        assert_eq!(book.notes[0].doc.text, "Behalten");
        assert!(!book.notes[0].open);
        store.erase().unwrap();
        drop(store);
        fs::remove_file(path.join("instanz.lock")).unwrap();
        fs::remove_dir(path).unwrap();
    }
}
