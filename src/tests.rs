use super::*;
use std::{fs, path::Path};

// Test-only fixtures for old documents and interaction tests.
fn populated() -> Book {
    let mut b = Book::default();
    for (color,age,text) in [
        (0,0,"Willkommen bei StickyCraft!\nÖffne einen Zettel mit einem Klick.\nMit Strg + N erstellst du eine Notiz."),
        (1,18,"Einkaufsliste\n☐ Frisches Brot\n☐ Hafermilch\n☑ Kaffeebohnen"),
        (3,74,"Ideen fürs Wochenende\nRadtour am See, danach ein Picknick\nmit Freunden im Park."),
    ] {
        let id=b.create(color);
        let n=b.get_mut(id).unwrap();
        n.doc=Rich::from(text);
        n.edited-=age*60_000;
        n.open=false;
    }
    b
}
fn legacy() -> Book {
    let mut b = populated();
    for n in &mut b.notes {
        n.sample = true;
    }
    b
}
struct Surface {
    ctx: Context,
    s: Sticky,
    clock: f64,
    small: bool,
}
impl Surface {
    fn filtered_ids(&self) -> Vec<u64> {
        self.s
            .book
            .filtered_indices(&self.s.query, self.s.filter)
            .into_iter()
            .map(|index| self.s.book.notes[index].id)
            .collect()
    }
    fn new(book: Book) -> Self {
        let ctx = Context::default();
        ctx.set_embed_viewports(true);
        let s = Sticky::new(&ctx, book, None, None);
        Self {
            ctx,
            s,
            clock: 0.,
            small: false,
        }
    }
    fn draw(&mut self, editor: bool, events: Vec<Event>) -> FullOutput {
        self.clock += 0.05;
        let screen = if editor {
            rect(0., 0., 300., 300.)
        } else {
            rect(0., 0., 360., if self.small { 120. } else { 691. })
        };
        let modifiers = events
            .iter()
            .find_map(|e| {
                if let Event::Key { modifiers, .. } = e {
                    Some(*modifiers)
                } else {
                    None
                }
            })
            .unwrap_or_default();
        let data = RawInput {
            screen_rect: Some(screen),
            time: Some(self.clock),
            events,
            modifiers,
            ..Default::default()
        };
        let t = Theme::new(self.s.book.dark);
        self.ctx.run(data, |c| {
            if editor {
                self.s.windows(c, t);
            } else {
                CentralPanel::default()
                    .frame(Frame::NONE.fill(t.bg))
                    .show(c, |ui| self.s.list(ui, t));
            }
        })
    }
    fn step(&mut self, note: bool) {
        self.draw(note, vec![]);
    }
    fn click(&mut self, note: bool, x: f32, y: f32) {
        let pos = pos2(x, y);
        self.draw(note, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.draw(
                note,
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                }],
            );
        }
        self.step(note);
    }
    fn key(&mut self, note: bool, key: Key, ctrl: bool) {
        let modifiers = Modifiers {
            ctrl,
            command: ctrl,
            ..Default::default()
        };
        for pressed in [true, false] {
            self.draw(
                note,
                vec![Event::Key {
                    key,
                    modifiers,
                    physical_key: Some(key),
                    repeat: false,
                    pressed,
                }],
            );
        }
    }
    fn typein(&mut self, note: bool, s: &str) {
        self.draw(note, vec![Event::Text(s.to_owned())]);
        self.step(note);
    }
}
#[test]
fn gui_create_write_edit_close_reopen() {
    let mut a = Surface::new(Book::default());
    a.step(false);
    a.click(false, 82., 80.);
    assert_eq!(a.s.book.notes.len(), 1);
    a.step(true);
    a.typein(true, "Grüße aus Köln");
    assert_eq!(a.s.book.notes[0].doc.text, "Grüße aus Köln");
    a.key(true, Key::A, true);
    a.key(true, Key::B, true);
    assert!(a.s.book.notes[0].doc.style.iter().all(|m| *m == BOLD));
    a.key(true, Key::Z, true);
    assert_eq!(a.s.book.notes[0].doc.text, "Grüße aus Köln");
    assert!(a.s.book.notes[0].doc.style.iter().all(|m| *m == 0));
    a.key(true, Key::Y, true);
    assert!(a.s.book.notes[0].doc.style.iter().all(|m| *m == BOLD));
    a.click(true, 278., 19.);
    assert!(!a.s.book.notes[0].open);
    a.step(false);
    a.click(false, 100., 220.);
    assert!(a.s.book.notes[0].open);
    a.key(true, Key::W, true);
    assert!(!a.s.book.notes[0].open);
}
#[test]
fn gui_new_search_escape_filter_settings() {
    let mut a = Surface::new(populated());
    a.step(false);
    a.key(false, Key::F, true);
    a.typein(false, "HAFER");
    assert_eq!(a.filtered_ids(), vec![2]);
    a.key(false, Key::Escape, false);
    assert!(a.s.query.is_empty());
    a.click(false, 322., 130.);
    assert!(matches!(a.s.menu, Some((Menu::Filter, _))));
    a.click(false, 151., 175.);
    assert_eq!(a.s.filter, Some(1));
    a.key(false, Key::N, true);
    assert_eq!(a.s.book.notes.last().unwrap().color, 1);
    a.click(false, 255., 26.);
    assert!(a.s.settings);
    a.click(false, 315., 122.);
    assert!(a.s.book.dark);
    a.click(false, 27., 68.);
    assert!(!a.s.settings);
    a.small = true;
    assert!(!a.draw(false, vec![]).shapes.is_empty());
}
#[test]
fn gui_checklist_click_does_not_open_note() {
    let mut a = Surface::new(populated());
    a.step(false);
    a.click(false, 39., 384.);
    assert!(a.s.book.notes[1].doc.text.contains("☑ Frisches"));
    assert!(!a.s.book.notes[1].open);
    assert!(!a.s.book.notes[1].sample);
}
#[test]
fn gui_change_color_and_pin() {
    let mut a = Surface::new(populated());
    a.step(false);
    a.click(false, 320., 221.);
    assert!(matches!(a.s.menu, Some((Menu::Card(1), _))));
    a.click(false, 184., 259.);
    assert_eq!(a.s.book.notes[0].color, 2);
    a.click(false, 140., 220.);
    a.step(true);
    a.click(true, 207., 18.);
    assert!(a.s.book.notes[0].pinned);
    a.click(true, 240., 19.);
    a.click(true, 167., 64.);
    assert_eq!(a.s.book.notes[0].color, 3);
}
#[test]
fn gui_toolbar_typing_checklist_and_delete_shortcut() {
    let mut a = Surface::new(Book::default());
    a.s.book.confirm = false;
    a.step(false);
    a.key(false, Key::N, true);
    a.step(true);
    a.click(true, 28., 277.);
    a.typein(true, "Test");
    assert_eq!(a.s.book.notes[0].doc.style, vec![BOLD; 4]);
    a.click(true, 228., 277.);
    assert_eq!(a.s.book.notes[0].doc.text, "☐ Test");
    a.key(true, Key::Enter, false);
    a.typein(true, "Zwei");
    assert_eq!(a.s.book.notes[0].doc.text, "☐ Test\n☐ Zwei");
    a.key(true, Key::D, true);
    assert!(a.s.book.notes.is_empty());
}
#[test]
fn list_show_hide_and_individual_pin() {
    let mut a = Surface::new(populated());
    a.s.action(&a.ctx, Action::Show);
    assert!(a.s.book.notes.iter().all(|n| n.open));
    a.s.pin(&a.ctx, 3);
    a.s.action(&a.ctx, Action::Hide);
    assert!(a.s.book.notes.iter().all(|n| !n.open));
    assert_eq!(a.filtered_ids()[0], 3);
    a.s.query = "ü".into();
    a.s.filter = Some(3);
    assert_eq!(a.filtered_ids(), vec![3]);
}
#[test]
fn rich_unicode_and_lists() {
    let mut d = Rich::default();
    d.insert_text("Äpfel 🍏\nÖl\n水", 0);
    d.toggle(6..7, STRIKE);
    d.toggle(0..5, BOLD);
    d.toggle(3..8, ITALIC);
    d.toggle(5..9, UNDERLINE);
    assert_eq!(d.style[6], ITALIC | STRIKE | UNDERLINE);
    let initial = d.clone();
    let r = d.toggle(0..d.style.len(), BULLET);
    assert_eq!(d.text, "• Äpfel 🍏\n• Öl\n• 水");
    let r = d.toggle(r, CHECK);
    d.tick(0);
    assert!(d.text.starts_with("☑ Äpfel"));
    d.toggle(r, CHECK);
    assert_eq!(initial, d);
    d.delete_char_range(0..8);
    assert_eq!(d.text, "Öl\n水");
    assert_eq!(d.style.len(), 4);
}
#[test]
fn list_enter_ends_on_blank() {
    let mut d = Rich::from("☑ Grüße");
    let i = d.next_item(7).unwrap();
    assert_eq!(i, 10);
    assert_eq!(d.text, "☑ Grüße\n☐ ");
    assert_eq!(d.next_item(i), Some(8));
    assert_eq!(d.text, "☑ Grüße\n");
}
#[test]
fn marker_count_tracks_arbitrary_edits() {
    let mut d = Rich::default();
    let mut x = 15u64;
    let mut next = || {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
        (x >> 32) as usize
    };
    for _ in 0..2500 {
        let a = next() % (d.style.len() + 1);
        let b = next() % (d.style.len() + 1);
        let r = a.min(b)..a.max(b);
        match next() % 6 {
            0 => d.delete_char_range(r),
            1 => {
                d.toggle(r, BOLD);
            }
            2 => {
                d.toggle(r, if a % 2 == 1 { BULLET } else { CHECK });
            }
            _ => {
                d.insert_text(["a", "ü", "𠮷", "\n", "🍏", "a💧"][next() % 6], a);
            }
        }
        assert_eq!(d.text.chars().count(), d.style.len());
    }
}
#[test]
fn validation_rejects_bad_notes() {
    let mut b = populated();
    b.validate().unwrap();
    b.notes[0].id = b.notes[1].id;
    assert!(b.validate().is_err());
    b.notes[0].id = 1;
    b.notes[0].color = 8;
    assert!(b.validate().is_err());
    b.notes[0].color = 0;
    b.notes[0].doc.style.pop();
    assert!(b.validate().is_err());
}
#[test]
fn export_import_plaintext_new_ids_and_failure_safety() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("backup-{}", std::process::id()));
    fs::create_dir_all(path.join("managed")).unwrap();
    let managed = path.join("managed");
    let mut b = populated();
    let pic = Picture::new(b.take_id(), image::RgbaImage::new(4, 4)).unwrap();
    b.attach(2, pic).unwrap();
    let p = path.join("Notizen.json");
    assert!(write_export(&b, &managed, &managed.join("test.json")).is_err());
    write_export(&b, &managed, &p).unwrap();
    assert!(write_export(&b, &managed, &p).is_err());
    assert_eq!(read_import(&mut b, &p).unwrap(), 3);
    b.validate().unwrap();
    assert_eq!(b.notes.len(), 6);
    assert_ne!(b.notes[1].images[0].id, b.notes[4].images[0].id);
    assert_eq!(b.notes[1].doc, b.notes[4].doc);
    fs::write(&p, b"bad").unwrap();
    assert!(read_import(&mut b, &p).is_err());
    assert_eq!(b.notes.len(), 6);
    fs::remove_file(p).unwrap();
    fs::remove_dir(managed).unwrap();
    fs::remove_dir(path).unwrap();
}

#[test]
fn gui_restart_with_pin_format_and_picture_then_delete() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("user-cycle-{}", std::process::id()));
    let mut a = Surface::new(Book::default());
    a.s.store = Some(Store::open_in(path.clone()).unwrap());
    assert!(a.s.store.as_ref().unwrap().load().unwrap().is_none());
    a.step(false);
    a.click(false, 78., 81.);
    a.step(true);
    a.typein(true, "Einzeltest · ありがとう");
    a.key(true, Key::A, true);
    a.key(true, Key::U, true);
    a.click(true, 207., 18.);
    let pic = Picture::new(
        a.s.book.take_id(),
        image::RgbaImage::from_pixel(17, 19, image::Rgba([1, 2, 3, 255])),
    )
    .unwrap();
    a.s.book.attach(1, pic).unwrap();
    a.s.book.notes[0].pos = Some([40., 65.]);
    assert!(a.s.flush());
    drop(a);
    let sealed = fs::read(path.join("notizen.dat")).unwrap();
    assert!(!sealed.windows(10).any(|s| s == b"Einzeltest"));
    let store = Store::open_in(path.clone()).unwrap();
    let mut b = Surface::new(store.load().unwrap().unwrap());
    b.s.store = Some(store);
    assert_eq!(b.s.book.notes[0].pos, Some([40., 65.]));
    assert!(b.s.book.notes[0].open && b.s.book.notes[0].pinned);
    assert_eq!(b.s.book.notes[0].doc.text, "Einzeltest · ありがとう");
    assert!(b.s.book.notes[0].doc.style.iter().all(|s| *s == UNDERLINE));
    assert_eq!(
        b.s.book.notes[0].images[0].decoded().unwrap().dimensions(),
        (17, 19)
    );
    b.step(true);
    b.s.book.confirm = false;
    b.key(true, Key::D, true);
    assert!(b.s.book.notes.is_empty());
    drop(b);
    let store = Store::open_in(path.clone()).unwrap();
    assert!(store.load().unwrap().unwrap().notes.is_empty());
    store.erase().unwrap();
    drop(store);
    fs::remove_file(path.join("instanz.lock")).unwrap();
    fs::remove_dir(path).unwrap();
}
#[test]
fn gui_large_paste_keeps_selection_text_and_styles() {
    let mut a = Surface::new(Book::default());
    a.step(false);
    a.key(false, Key::N, true);
    a.step(true);
    a.typein(true, "Nicht ersetzen");
    a.key(true, Key::A, true);
    a.key(true, Key::I, true);
    let before = a.s.book.notes[0].doc.clone();
    a.draw(true, vec![Event::Paste("ü".repeat(MAX_TEXT + 1))]);
    assert_eq!(a.s.book.notes[0].doc, before);
}
#[test]
fn gui_german_shortcuts_and_clipboard_events() {
    let mut a = Surface::new(Book::default());
    a.step(false);
    a.key(false, Key::N, true);
    a.step(true);
    a.draw(true, vec![Event::Paste("Grüße\nRésumé".into())]);
    a.key(true, Key::A, true);
    for key in [Key::F, Key::K, Key::U] {
        let m = Modifiers {
            ctrl: true,
            command: true,
            shift: true,
            ..Default::default()
        };
        for pressed in [true, false] {
            a.draw(
                true,
                vec![Event::Key {
                    key,
                    modifiers: m,
                    physical_key: Some(key),
                    repeat: false,
                    pressed,
                }],
            );
        }
    }
    assert!(a.s.book.notes[0]
        .doc
        .style
        .iter()
        .all(|m| *m == (BOLD | ITALIC | UNDERLINE)));
    a.draw(true, vec![Event::Cut]);
    assert!(a.s.book.notes[0].doc.text.is_empty());
    a.key(true, Key::Z, true);
    assert_eq!(a.s.book.notes[0].doc.text, "Grüße\nRésumé");
    assert!(!a.s.search);
}
#[test]
fn gui_undo_redo_after_generic_clipboard_cut() {
    let mut a = Surface::new(Book::default());
    a.step(false);
    a.key(false, Key::N, true);
    a.step(true);
    a.typein(true, "Rot 🍎");
    a.key(true, Key::A, true);
    a.draw(true, vec![Event::Cut]);
    assert_eq!(a.s.book.notes[0].doc.text, "");
    a.key(true, Key::Z, true);
    assert_eq!(a.s.book.notes[0].doc.text, "Rot 🍎");
    a.key(true, Key::Y, true);
    assert!(a.s.book.notes[0].doc.text.is_empty());
}
#[test]
fn gui_card_menu_close_and_show_all() {
    let mut a = Surface::new(populated());
    a.step(false);
    a.click(false, 323., 174.);
    a.click(false, 131., 211.);
    assert!(a.s.book.notes.iter().all(|n| n.open));
    a.click(false, 323., 174.);
    a.click(false, 131., 246.);
    assert!(a.s.book.notes.iter().all(|n| !n.open));
    a.click(false, 319., 221.);
    a.click(false, 72., 90.);
    assert!(a.s.menu.is_none());
}
#[test]
fn no_unbounded_windows_after_restart() {
    let mut b = Book::default();
    for _ in 0..110 {
        b.create(2);
    }
    let mut a = Surface::new(b);
    assert_eq!(
        a.s.book.notes.iter().filter(|n| n.open).count(),
        WINDOW_LIMIT
    );
    a.s.action(&a.ctx, Action::New);
    assert_eq!(a.s.book.notes.len(), 110);
    a.s.action(&a.ctx, Action::Hide);
    assert!(a.s.book.notes.iter().all(|n| !n.open));
}
#[test]
fn serialized_book_prevents_invalid_import_and_keeps_settings() {
    let mut b = populated();
    b.dark = true;
    b.font = 22;
    b.default_color = 5;
    let mut import = populated();
    import.notes[1].size = [f32::INFINITY, 0.];
    assert!(b.merge(import).is_err());
    assert_eq!(b.notes.len(), 3);
    b.merge(populated()).unwrap();
    assert!(b.dark);
    assert_eq!(b.font, 22);
    assert_eq!(b.default_color, 5);
    assert_eq!(b.notes.len(), 6);
}
#[test]
fn continuous_writing_does_not_postpone_save() {
    let mut a = Surface::new(Book::default());
    a.s.changed();
    let start = a.s.dirty.unwrap();
    for _ in 0..10 {
        a.s.changed();
    }
    assert_eq!(a.s.dirty, Some(start));
}

#[test]
fn format_ten_thousand_lines_without_losing_text() {
    let source = "Hühnerei 🐣\n".repeat(10_000);
    let mut doc = Rich::from(&source);
    let selection = doc.toggle(0..doc.style.len(), CHECK);
    assert_eq!(doc.text.matches('☐').count(), 10_000);
    doc.toggle(selection, CHECK);
    assert_eq!(doc, Rich::from(&source));
}

#[test]
fn separate_viewports_keep_text_and_geometry_isolated() {
    // Exercise the same per-viewport callbacks that the native renderer uses.
    // The test supplies independent input queues and monitor rectangles.
    use std::{cell::RefCell, rc::Rc};
    let mut a = Surface::new(Book::default());
    let queue = Rc::new(RefCell::new(HashMap::<ViewportId, Vec<Event>>::new()));
    let q = queue.clone();
    a.ctx.set_embed_viewports(false);
    Context::set_immediate_viewport_renderer(move |ctx, mut vp| {
        let id = vp.ids.this;
        let mut input = RawInput {
            viewport_id: id,
            screen_rect: Some(rect(0., 0., 310., 315.)),
            events: q.borrow_mut().remove(&id).unwrap_or_default(),
            ..Default::default()
        };
        let x = if id == viewport(1) { 35. } else { 425. };
        input.viewports.insert(
            id,
            ViewportInfo {
                outer_rect: Some(rect(x, 90., 310., 315.)),
                parent: Some(vp.ids.parent),
                ..Default::default()
            },
        );
        let _ = ctx.run(input, |c| (vp.viewport_ui_cb)(c));
    });
    a.s.action(&a.ctx, Action::New);
    a.step(true);
    queue
        .borrow_mut()
        .insert(viewport(1), vec![Event::Text("Erste".to_owned())]);
    a.step(true);
    a.s.action(&a.ctx, Action::Add);
    a.step(true);
    queue
        .borrow_mut()
        .insert(viewport(2), vec![Event::Text("Zweite".to_owned())]);
    a.step(true);
    assert_eq!(a.s.book.notes[0].doc.text, "Erste");
    assert_eq!(a.s.book.notes[1].doc.text, "Zweite");
    assert_eq!(a.s.book.notes[0].pos, Some([35., 90.]));
    assert_eq!(a.s.book.notes[1].pos, Some([425., 90.]));
    assert_eq!(a.s.book.notes[1].size, [310., 315.]);
    queue.borrow_mut().insert(
        viewport(1),
        vec![Event::Key {
            key: Key::W,
            physical_key: Some(Key::W),
            modifiers: Modifiers::CTRL,
            pressed: true,
            repeat: false,
        }],
    );
    a.step(true);
    assert!(!a.s.book.notes[0].open);
    assert!(a.s.book.notes[1].open);
}

// Isolated test profiles. No production profile is opened or modified.
struct Profile(PathBuf);
impl Profile {
    fn new() -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
        fs::create_dir_all(&root).unwrap();
        loop {
            let path = root.join(format!(
                "Profiltest-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("Profiltest: {e}"),
            }
        }
    }
    fn store(&self) -> Store {
        Store::open_profile(&self.0).unwrap()
    }
    fn launch(&self) -> Surface {
        let store = self.store();
        let (book, changed) = startup_book(Some(&store)).unwrap();
        let mut a = Surface::new(book);
        a.s.store = Some(store);
        if changed {
            a.s.changed();
            assert!(a.s.flush());
        }
        a
    }
}
impl Drop for Profile {
    fn drop(&mut self) {
        let dir = self.0.join("StickyCraft");
        for name in ["notizen.dat", "notizen.tmp", "instanz.lock"] {
            let _ = fs::remove_file(dir.join(name));
        }
        let _ = fs::remove_dir(dir);
        let _ = fs::remove_file(self.0.join("backup.json"));
        let _ = fs::remove_dir(&self.0);
    }
}
#[test]
fn fresh_start_screenshot_and_first_click_are_empty() {
    let profile = Profile::new();
    let mut a = profile.launch();
    let (screen, changed) = startup_book(None).unwrap();
    assert!(screen.notes.is_empty() && !changed);
    assert_eq!(
        a.s.store.as_ref().unwrap().dir(),
        profile.0.join("StickyCraft")
    );
    assert_eq!(a.s.book.next, 1);
    a.step(false);
    assert!(a.s.book.notes.is_empty() && a.s.editors.is_empty());
    a.click(false, 180., 365.);
    assert_eq!(a.s.book.notes.len(), 1);
    assert!(a.s.book.notes[0].empty());
    a.step(true);
    a.typein(true, "Mein erster eigener Zettel");
    a.key(true, Key::W, true);
    drop(a);
    let b = profile.launch();
    assert_eq!(b.s.book.notes.len(), 1);
    assert_eq!(b.s.book.notes[0].doc.text, "Mein erster eigener Zettel");
    assert!(!b.s.book.notes[0].open);
}
#[test]
fn legacy_upgrade_cleans_originals_once_and_preserves_settings() {
    let profile = Profile::new();
    let mut b = legacy();
    b.font = 20;
    b.remember = false;
    b.dark = true;
    b.notes[0].open = true;
    b.notes[1].pos = Some([100., 190.]);
    profile.store().save(&b).unwrap();
    {
        let a = profile.launch();
        assert!(a.s.book.notes.is_empty());
        assert!(a.s.book.dark && !a.s.book.remember);
        assert_eq!(a.s.book.font, 20);
    }
    let store = profile.store();
    let (book, changed) = startup_book(Some(&store)).unwrap();
    assert!(!changed && book.notes.is_empty());
    assert!(store.load().unwrap().unwrap().notes.is_empty());
}
#[test]
fn upgrade_preserves_custom_notes_checklists_and_user_images() {
    let profile = Profile::new();
    let mut b = legacy();
    let clone = b.create(0);
    b.get_mut(clone).unwrap().doc = b.notes[0].doc.clone();
    b.notes[1].doc.tick("Einkaufsliste\n".chars().count());
    b.notes[1].touch();
    let picture = Picture::new(b.take_id(), image::RgbaImage::new(7, 11)).unwrap();
    b.attach(3, picture).unwrap();
    let expected = serde_json::to_value(&b.notes[1..]).unwrap();
    profile.store().save(&b).unwrap();
    for _ in 0..2 {
        let a = profile.launch();
        assert_eq!(serde_json::to_value(&a.s.book.notes).unwrap(), expected);
        assert_eq!(
            a.s.book.get(3).unwrap().images[0]
                .decoded()
                .unwrap()
                .dimensions(),
            (7, 11)
        );
    }
}
#[test]
fn legacy_marker_never_deletes_altered_or_unmarked_content() {
    for case in 0..7 {
        let mut b = legacy();
        match case {
            0 => b.notes[0].doc = Rich::from("Eigenes"),
            1 => b.notes[0].doc.style[2] = ITALIC,
            2 => b.notes[0].color = 5,
            3 => b.notes[0].pinned = true,
            4 => b.notes[0].sample = false,
            5 => {
                b.notes[0].id = b.take_id();
            }
            _ => {
                let pic = Picture::new(b.take_id(), image::RgbaImage::new(2, 2)).unwrap();
                b.notes[0].images.push(pic);
            }
        }
        let keep = serde_json::to_value(&b.notes[0]).unwrap();
        b.validate().unwrap();
        assert!(b.clean_legacy_notes());
        assert_eq!(b.notes.len(), 1);
        assert_eq!(serde_json::to_value(&b.notes[0]).unwrap(), keep);
        assert!(!b.clean_legacy_notes());
    }
}
#[test]
fn legacy_backup_import_does_not_restore_examples() {
    let profile = Profile::new();
    let dir = profile.store().dir().to_owned();
    let mut old = legacy();
    let id = old.create(2);
    old.get_mut(id).unwrap().doc = Rich::from("Mein Archiv");
    let path = profile.0.join("backup.json");
    write_export(&old, &dir, &path).unwrap();
    let mut current = Book::default();
    let personal = current.create(1);
    current.get_mut(personal).unwrap().doc = Rich::from("Behalten");
    assert_eq!(read_import(&mut current, &path).unwrap(), 1);
    assert_eq!(current.notes.len(), 2);
    assert_eq!(current.notes[0].doc.text, "Behalten");
    assert_eq!(current.notes[1].doc.text, "Mein Archiv");
    assert_eq!(current.merge(legacy()).unwrap(), 0);
    current.validate().unwrap();
}
#[test]
fn last_keystroke_and_paste_survive_immediate_close() {
    for event in [Event::Text("Ende".into()), Event::Paste("Ende".into())] {
        let profile = Profile::new();
        let mut a = profile.launch();
        a.step(false);
        a.key(false, Key::N, true);
        a.step(true);
        a.typein(true, "Anfang ");
        a.draw(
            true,
            vec![
                event,
                Event::Key {
                    key: Key::W,
                    physical_key: Some(Key::W),
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::CTRL,
                },
            ],
        );
        assert!(!a.s.book.notes[0].open);
        drop(a);
        let b = profile.launch();
        assert_eq!(b.s.book.notes[0].doc.text, "Anfang Ende");
    }
}
#[test]
fn failed_delete_keeps_the_note_visible_and_retryable() {
    let profile = Profile::new();
    let mut a = profile.launch();
    a.s.book.confirm = false;
    let id = a.s.book.create(4);
    a.s.book.get_mut(id).unwrap().doc = Rich::from("Wichtiger Inhalt");
    a.s.changed();
    assert!(a.s.flush());
    let dir = a.s.store.as_ref().unwrap().dir().to_path_buf();
    let data = fs::read(dir.join("notizen.dat")).unwrap();
    fs::write(dir.join("notizen.tmp"), b"occupied").unwrap();
    a.s.delete(&a.ctx, id);
    assert_eq!(a.s.book.get(id).unwrap().doc.text, "Wichtiger Inhalt");
    assert!(a.s.save_error.is_some());
    assert_eq!(fs::read(dir.join("notizen.dat")).unwrap(), data);
    fs::remove_file(dir.join("notizen.tmp")).unwrap();
    a.s.delete(&a.ctx, id);
    assert!(a.s.book.notes.is_empty() && a.s.save_error.is_none());
    drop(a);
    assert!(profile.launch().s.book.notes.is_empty());
}
#[test]
fn reset_clears_search_history_and_stays_empty_after_restart() {
    let profile = Profile::new();
    let mut a = profile.launch();
    a.step(false);
    a.key(false, Key::N, true);
    a.step(true);
    a.typein(true, "Geheimer Text");
    a.key(true, Key::W, true);
    a.step(false);
    a.key(false, Key::F, true);
    a.typein(false, "Geheim");
    assert_eq!(a.s.query, "Geheim");
    a.s.book.dark = true;
    a.s.filter = Some(0);
    a.s.menu = Some((Menu::All, pos2(30., 65.)));
    a.s.reset_profile(&a.ctx).unwrap();
    assert!(a.s.menu.is_none() && a.s.filter.is_none() && a.s.focus.is_none());
    assert!(a.s.editors.is_empty() && a.s.query.is_empty() && a.s.textures.0.is_empty());
    assert_eq!(
        serde_json::to_value(&a.s.book).unwrap(),
        serde_json::to_value(Book::default()).unwrap()
    );
    a.step(false);
    a.key(false, Key::F, true);
    a.key(false, Key::Z, true);
    assert!(a.s.query.is_empty());
    drop(a);
    assert!(profile.launch().s.book.notes.is_empty());
}
#[test]
fn corrupted_profile_is_not_mistaken_for_first_run() {
    let profile = Profile::new();
    let store = profile.store();
    let p = store.dir().join("notizen.dat");
    fs::write(&p, b"bad data").unwrap();
    assert!(startup_book(Some(&store)).is_err());
    assert_eq!(fs::read(&p).unwrap(), b"bad data");
}
#[test]
fn repeat_create_close_delete_relaunch_with_no_demo_data() {
    let profile = Profile::new();
    let mut a = profile.launch();
    a.s.book.confirm = false;
    for index in 0..25 {
        a.step(false);
        a.key(false, Key::N, true);
        a.step(true);
        a.typein(true, &format!("Zettel {index} · Übung"));
        a.key(true, Key::W, true);
    }
    drop(a);
    let mut b = profile.launch();
    assert_eq!(b.s.book.notes.len(), 25);
    for id in 1..=25 {
        assert_eq!(
            b.s.book.get(id).unwrap().doc.text,
            format!("Zettel {} · Übung", id - 1)
        );
        b.s.delete(&b.ctx, id);
    }
    drop(b);
    assert!(profile.launch().s.book.notes.is_empty());
}

#[test]
fn card_click_uses_exact_line_endings_after_unicode() {
    for (text, expected) in [
        (
            " \n🎒 Tour\r\n☐ Füße\r\n☐ Bär\n☐ Eis",
            " \n🎒 Tour\r\n☐ Füße\r\n☑ Bär\n☐ Eis",
        ),
        ("🌴\nMorgen\r\n☑ Termin", "🌴\nMorgen\r\n☐ Termin"),
    ] {
        let mut book = Book::default();
        let id = book.create(1);
        let note = book.get_mut(id).unwrap();
        note.doc = Rich::from(text);
        note.open = false;
        let old_style = note.doc.style.clone();
        let mut a = Surface::new(book);
        a.step(false);
        a.click(false, 39., 272.);
        let note = a.s.book.get(id).unwrap();
        assert_eq!(note.doc.text, expected);
        assert_eq!(note.doc.style, old_style);
        assert!(!note.open);
    }
}

#[test]
fn first_line_tasks_use_exact_offsets_after_windows_line_breaks() {
    let mut book = Book::default();
    let id = book.create(2);
    book.get_mut(id).unwrap().doc = Rich::from("\t☑ Kirschen 🍒\r\n☐ Äpfel\r\n☐ Melone");
    let mut a = Surface::new(book);
    a.step(false);
    a.click(false, 39., 268.);
    assert_eq!(
        a.s.book.notes[0].doc.text,
        "\t☑ Kirschen 🍒\r\n☐ Äpfel\r\n☑ Melone"
    );
}

#[test]
fn full_book_rejects_new_notes_without_breaking_save_or_existing_windows() {
    let mut b = Book::default();
    for i in 0..MAX_NOTES {
        b.create(i % 7);
        b.notes.last_mut().unwrap().open = false;
    }
    let mut a = Surface::new(b);
    let next = a.s.book.next;
    a.s.action(&a.ctx, Action::New);
    assert_eq!(a.s.book.next, next);
    assert!(a.s.book.validate().is_ok());
    a.s.action(&a.ctx, Action::Snip);
    assert!(a.s.snipping.is_none());
    a.s.open(&a.ctx, 1);
    assert!(a.s.book.notes[0].open);
}

#[test]
fn large_list_renders_and_opens_the_first_matching_pinned_note() {
    let mut book = Book::default();
    for i in 0..10_000 {
        let id = book.create(i % 7);
        let n = book.notes.last_mut().unwrap();
        n.doc = Rich::from(&format!("Termin {id}\nEinkauf\n☐ Brot"));
        n.pinned = id == 501;
        n.open = false;
    }
    let mut a = Surface::new(book);
    let start = Instant::now();
    a.step(false);
    eprintln!("10k list, first frame: {:?}", start.elapsed());
    a.key(false, Key::F, true);
    a.typein(false, "TERMIN 50");
    a.key(false, Key::Enter, false);
    assert!(a.s.book.get(501).unwrap().open);
    assert_eq!(a.s.book.notes.iter().filter(|n| n.open).count(), 1);
}

#[test]
fn retry_and_shortcut_save_from_list_after_a_write_error() {
    let profile = Profile::new();
    let mut a = profile.launch();
    a.s.book.create(3);
    let temp = a.s.store.as_ref().unwrap().dir().join("notizen.tmp");
    fs::write(&temp, b"blocked").unwrap();
    a.s.changed();
    assert!(!a.s.flush());
    fs::remove_file(temp).unwrap();
    a.key(false, Key::S, true);
    assert!(a.s.save_error.is_none());
    drop(a);
    assert_eq!(profile.launch().s.book.notes.len(), 1);
}

#[test]
fn application_exit_waits_for_pending_multiline_input() {
    let profile = Profile::new();
    let mut a = profile.launch();
    a.s.action(&a.ctx, Action::New);
    a.step(true);
    let enter = Event::Key {
        key: Key::Enter,
        physical_key: Some(Key::Enter),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    a.draw(
        true,
        vec![
            Event::Text("☐ Eins".into()),
            enter.clone(),
            Event::Text("Zwei".into()),
            enter,
            Event::Text("Drei".into()),
        ],
    );
    a.s.close(&a.ctx);
    assert!(a.s.exit_requested && !a.s.exiting);
    for _ in 0..4 {
        if a.s.exit_requested {
            a.step(true);
            a.s.close(&a.ctx);
        }
    }
    assert!(a.s.exiting && !a.s.exit_requested);
    drop(a);
    assert_eq!(
        profile.launch().s.book.notes[0].doc.text,
        "☐ Eins\n☐ Zwei\n☐ Drei"
    );
}

#[test]
fn compact_search_stays_visible_when_typing() {
    let mut a = Surface::new(populated());
    a.small = true;
    a.step(false);
    a.key(false, Key::F, true);
    for _ in 0..12 {
        a.step(false);
    }
    a.typein(false, "milch");
    for _ in 0..12 {
        a.step(false);
    }
    let search = a.ctx.read_response(Id::new("search")).unwrap();
    assert!(
        search.rect.top() >= 52. && search.rect.bottom() <= 117.,
        "{:?}",
        search.rect
    );
    assert_eq!(a.filtered_ids(), [2]);
    a.key(false, Key::Enter, false);
    assert!(a.s.book.get(2).unwrap().open);
}

#[test]
fn scrolled_cards_keep_hit_targets_after_clearing_filter() {
    let mut book = Book::default();
    for i in 1..=90 {
        book.create(0);
        let note = book.notes.last_mut().unwrap();
        note.doc = Rich::from(&format!("Zettel {i}"));
        note.open = false;
        note.edited = i;
    }
    let mut a = Surface::new(book);
    a.step(false);
    let scroll = || {
        vec![
            Event::PointerMoved(pos2(80., 300.)),
            Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0., -890.),
                modifiers: Modifiers::NONE,
            },
        ]
    };
    a.draw(false, scroll());
    for _ in 0..24 {
        a.step(false);
    }
    a.click(false, 100., 224.);
    assert!(a.s.book.get(80).unwrap().open);
    a.key(false, Key::F, true);
    a.typein(false, "Zettel");
    a.draw(false, scroll());
    for _ in 0..24 {
        a.step(false);
    }
    a.key(false, Key::Escape, false);
    a.step(false);
    a.click(false, 100., 224.);
    assert!(a.s.book.get(90).unwrap().open);
}

#[test]
fn closing_from_list_also_keeps_unsaved_editor_on_error() {
    let profile = Profile::new();
    let mut a = profile.launch();
    a.s.action(&a.ctx, Action::New);
    a.step(true);
    a.typein(true, "Noch nicht gespeichert");
    let temp = a.s.store.as_ref().unwrap().dir().join("notizen.tmp");
    fs::write(&temp, b"blocked").unwrap();
    a.step(false);
    a.click(false, 319., 221.);
    a.click(false, 158., 300.);
    assert!(a.s.save_error.is_some());
    assert!(a.s.book.notes[0].open);
    fs::remove_file(temp).unwrap();
    a.key(false, Key::S, true);
    assert!(a.s.save_error.is_none());
    drop(a);
    let b = profile.launch();
    assert!(b.s.book.notes[0].open);
    assert_eq!(b.s.book.notes[0].doc.text, "Noch nicht gespeichert");
}

#[test]
fn card_close_and_hide_all_finish_queued_edits_before_exit() {
    for hide_all in [false, true] {
        let profile = Profile::new();
        let mut a = profile.launch();
        a.s.action(&a.ctx, Action::New);
        a.step(true);
        a.draw(
            true,
            vec![
                Event::Text("☐ Apfel".into()),
                Event::Key {
                    key: Key::Enter,
                    physical_key: Some(Key::Enter),
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                },
                Event::Text("Birne".into()),
            ],
        );
        if hide_all {
            a.s.action(&a.ctx, Action::Hide);
        } else {
            a.s.close_note(&a.ctx, 1);
        }
        a.s.close(&a.ctx);
        for _ in 0..4 {
            if a.s.exit_requested {
                a.step(true);
                a.s.close(&a.ctx);
            }
        }
        assert!(a.s.exiting);
        drop(a);
        let b = profile.launch();
        assert_eq!(b.s.book.notes[0].doc.text, "☐ Apfel\n☐ Birne");
        assert!(!b.s.book.notes[0].open);
    }
}
