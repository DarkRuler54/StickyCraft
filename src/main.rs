#![windows_subsystem = "windows"]
mod editor;
mod list;
mod media;
mod model;
mod snip;
mod storage;
#[cfg(test)]
mod tests;
mod ui;
use eframe::egui::{self, *};
use media::Picture;
use model::*;
use std::{
    collections::{HashMap, VecDeque},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use storage::Store;
use ui::{Theme, *};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::RECT,
        Graphics::Gdi::*,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
};

const BRAND: &str = "StickyCraft";
const WIDTH: f32 = 360.;
const MINH: f32 = 120.;
const SAVE_MS: u64 = 320;
const WINDOW_LIMIT: usize = 32;
const LOGO: &[u8] = include_bytes!("../assets/stickycraft.png");

fn screen() -> Rect {
    let mut r = RECT::default();
    unsafe {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut r as *mut RECT).cast(), 0);
        let scale = (GetDpiForSystem() as f32 / 96.).max(1.);
        if r.bottom <= r.top {
            return rect(0., 0., 1280., 900.);
        }
        rect(
            r.left as f32 / scale,
            r.top as f32 / scale,
            (r.right - r.left) as f32 / scale,
            (r.bottom - r.top) as f32 / scale,
        )
    }
}
fn valid_position(p: Pos2) -> bool {
    unsafe {
        let scale = (GetDpiForSystem() as f32 / 96.).max(1.);
        let mid = windows_sys::Win32::Foundation::POINT {
            x: ((p.x + 85.) * scale) as i32,
            y: ((p.y + 16.) * scale) as i32,
        };
        !MonitorFromPoint(mid, MONITOR_DEFAULTTONULL).is_null()
    }
}
fn activate_existing() -> bool {
    unsafe {
        let h = FindWindowW(std::ptr::null(), w!("StickyCraft"));
        if h.is_null() {
            return false;
        }
        ShowWindow(h, SW_RESTORE);
        SetForegroundWindow(h);
        true
    }
}
fn ask(title: &str, description: &str) -> bool {
    rfd::MessageDialog::new()
        .set_title(title)
        .set_description(description)
        .set_buttons(rfd::MessageButtons::YesNo)
        .set_level(rfd::MessageLevel::Warning)
        .show()
        == rfd::MessageDialogResult::Yes
}
fn err(s: &str) {
    rfd::MessageDialog::new()
        .set_title(BRAND)
        .set_description(s)
        .set_level(rfd::MessageLevel::Error)
        .show();
}
fn shot_arg() -> Option<PathBuf> {
    let mut a = std::env::args_os();
    while let Some(x) = a.next() {
        if x == "--screenshot" {
            return a.next().map(PathBuf::from);
        }
    }
    None
}
fn main() {
    let shot = shot_arg();
    if let Err(e) = launch(shot.clone()) {
        if shot.is_none() {
            err(&e);
        } else {
            eprintln!("{e}");
        }
        std::process::exit(1);
    }
}
fn startup_book(store: Option<&Store>) -> Result<(Book, bool), String> {
    let Some(store) = store else {
        return Ok((Book::default(), false));
    };
    let mut book = store.load()?.unwrap_or_default();
    let migrated = book.clean_legacy_notes();
    Ok((book, migrated))
}

fn launch(shot: Option<PathBuf>) -> Result<(), String> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    // The automatic picture check never touches any profile.
    let store = if shot.is_none() {
        match Store::open() {
            Ok(s) => Some(s),
            Err(e) if e.contains("bereits geöffnet") && activate_existing() => return Ok(()),
            Err(e) => return Err(e),
        }
    } else {
        None
    };
    let (mut book, migrated) = startup_book(store.as_ref())?;
    let monitor = screen();
    if !book.remember {
        for n in &mut book.notes {
            n.open = false;
        }
    }
    let h = book
        .list_height
        .unwrap_or(monitor.height() * 0.60)
        .clamp(MINH, monitor.height().max(MINH));
    let init_pos = book
        .list_pos
        .map(Pos2::from)
        .filter(|p| valid_position(*p))
        .unwrap_or(monitor.center() - vec2(WIDTH, h) / 2.);
    let (h, p) = if book.dock {
        (monitor.height(), monitor.right_top() - vec2(WIDTH, 0.))
    } else {
        (h, init_pos)
    };
    let mut viewport = ViewportBuilder::default()
        .with_title(BRAND)
        .with_decorations(false)
        .with_icon(eframe::icon_data::from_png_bytes(LOGO).map_err(|e| e.to_string())?)
        .with_min_inner_size([WIDTH, MINH])
        .with_max_inner_size([WIDTH, monitor.height().max(MINH)])
        .with_inner_size([WIDTH, h])
        .with_position(p)
        .with_window_level(level(book.top));
    if shot.is_some() {
        viewport = viewport
            .with_active(false)
            .with_window_level(WindowLevel::AlwaysOnBottom);
    }
    let options = eframe::NativeOptions {
        viewport,
        vsync: true,
        ..Default::default()
    };
    eframe::run_native(
        BRAND,
        options,
        Box::new(move |cc| {
            let mut app = Sticky::new(&cc.egui_ctx, book, store, shot);
            if migrated {
                app.changed();
                app.flush();
            }
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| e.to_string())
}
fn level(top: bool) -> WindowLevel {
    if top {
        WindowLevel::AlwaysOnTop
    } else {
        WindowLevel::Normal
    }
}
fn viewport(id: u64) -> ViewportId {
    ViewportId::from_hash_of(("sticky", id))
}
fn focus(ctx: &Context, id: ViewportId) {
    ctx.send_viewport_cmd_to(id, ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd_to(id, ViewportCommand::Focus);
    ctx.request_repaint_of(id);
}
#[derive(Clone, Copy, PartialEq)]
enum Menu {
    All,
    Filter,
    Card(u64),
}
#[derive(Clone, Copy)]
#[repr(u8)]
enum Action {
    New = 9,
    Add = 10,
    Snip = 12,
    Show = 13,
    Hide = 14,
    Restore = 63,
}
#[derive(Default)]
struct Textures(VecDeque<(u64, TextureHandle)>);
impl Textures {
    fn fetch(&mut self, ctx: &Context, p: &Picture) -> Option<TextureHandle> {
        if let Some(i) = self.0.iter().position(|(id, _)| *id == p.id) {
            let t = self.0.remove(i)?;
            self.0.push_front(t);
        } else {
            let img = p.decoded().ok()?;
            let tex = ctx.load_texture(
                format!("Bild {}", p.id),
                ColorImage::from_rgba_unmultiplied(
                    [img.width() as usize, img.height() as usize],
                    img.as_raw(),
                ),
                TextureOptions::LINEAR,
            );
            self.0.push_front((p.id, tex));
            self.0.truncate(8);
        }
        Some(self.0.front()?.1.clone())
    }
}
struct Sticky {
    book: Book,
    store: Option<Store>,
    shot: Option<PathBuf>,
    frames: u32,
    logo: TextureHandle,
    dirty: Option<Instant>,
    save_error: Option<String>,
    toast: Option<(String, Instant)>,
    query: String,
    filter: Option<usize>,
    menu: Option<(Menu, Pos2)>,
    settings: bool,
    editors: HashMap<u64, editor::Edit>,
    textures: Textures,
    gallery: Option<u64>,
    focus: Option<u64>,
    search: bool,
    reset_scroll: bool,
    snipping: Option<Instant>,
    exiting: bool,
}
impl Sticky {
    fn new(ctx: &Context, book: Book, store: Option<Store>, shot: Option<PathBuf>) -> Self {
        fonts(ctx);
        Theme::new(book.dark).set(ctx);
        let icon = image::load_from_memory(LOGO).unwrap().to_rgba8();
        let logo = ctx.load_texture(
            "StickyCraft",
            ColorImage::from_rgba_unmultiplied([256, 256], &icon),
            TextureOptions::LINEAR,
        );
        let mut s = Self {
            book,
            store,
            shot,
            frames: 0,
            logo,
            dirty: None,
            save_error: None,
            toast: None,
            query: String::new(),
            filter: None,
            menu: None,
            settings: false,
            editors: HashMap::new(),
            textures: Textures::default(),
            gallery: None,
            focus: None,
            search: false,
            reset_scroll: false,
            snipping: None,
            exiting: false,
        };
        s.action(ctx, Action::Restore);
        s
    }
    fn changed(&mut self) {
        self.dirty.get_or_insert_with(Instant::now);
    }
    fn say(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), Instant::now()));
    }
    fn flush(&mut self) -> bool {
        if self.dirty.is_none() {
            return self.save_error.is_none();
        }
        if let Some(store) = &self.store {
            if let Err(e) = store.save(&self.book) {
                self.save_error = Some(e);
                self.dirty = None;
                return false;
            }
        }
        self.dirty = None;
        self.save_error = None;
        true
    }
    fn close(&mut self, ctx: &Context) {
        if self.exiting {
            return;
        }
        if self.save_error.is_some() {
            self.changed();
        }
        if !self.flush()
            && !ask(
                "Änderungen nicht gespeichert",
                &format!(
                    "{}\n\nTrotzdem beenden und die letzten Änderungen verlieren?",
                    self.save_error.as_deref().unwrap_or_default()
                ),
            )
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        } else {
            self.exiting = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }
    fn action(&mut self, ctx: &Context, action: Action) {
        self.menu = None;
        match action {
            Action::New | Action::Add => {
                if !self.can_open() {
                    return;
                }
                let color = self.filter.unwrap_or(self.book.default_color);
                let id = self.book.create(color);
                self.settings = false;
                self.query.clear();
                self.reset_scroll = true;
                self.open(ctx, id);
            }
            Action::Snip => {
                if self.shot.is_some() || !self.can_open() {
                    return;
                }
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                self.snipping = Some(Instant::now());
                ctx.request_repaint_after(Duration::from_millis(180));
            }
            Action::Show | Action::Hide | Action::Restore => {
                let opening = matches!(action, Action::Show);
                if matches!(action, Action::Restore) {
                    let mut count = 0;
                    let max = screen().size();
                    for note in &mut self.book.notes {
                        if note.pos.is_some_and(|p| !valid_position(p.into())) {
                            note.pos = None;
                        }
                        note.size[0] = note.size[0].clamp(254., max.x.max(254.));
                        note.size[1] = note.size[1].clamp(180., max.y.max(180.));
                        if note.open {
                            count += 1;
                            note.open = count <= WINDOW_LIMIT;
                        }
                    }
                    return;
                }
                if opening && self.book.notes.len() > WINDOW_LIMIT {
                    self.say("Maximal 32 Zettel gleichzeitig");
                    return;
                }
                for n in &mut self.book.notes {
                    n.open = opening;
                    if opening {
                        ctx.send_viewport_cmd_to(viewport(n.id), ViewportCommand::Minimized(false));
                    }
                }
                self.changed();
            }
        }
        ctx.request_repaint();
    }
    fn can_open(&mut self) -> bool {
        if self.book.notes.iter().filter(|n| n.open).count() >= WINDOW_LIMIT {
            self.say("Maximal 32 Zettel gleichzeitig");
            return false;
        }
        true
    }
    fn open(&mut self, ctx: &Context, id: u64) {
        if self.book.get(id).is_some_and(|n| !n.open) && !self.can_open() {
            return;
        }
        if let Some(n) = self.book.get_mut(id) {
            if n.open {
                focus(ctx, viewport(id));
            }
            n.open = true;
            self.focus = Some(id);
            self.menu = None;
            self.changed();
            ctx.request_repaint();
        }
    }
    fn pin(&mut self, ctx: &Context, id: u64) {
        if let Some(n) = self.book.get_mut(id) {
            n.pinned = !n.pinned;
            n.sample = false;
            if n.open {
                ctx.send_viewport_cmd_to(
                    viewport(id),
                    ViewportCommand::WindowLevel(level(n.pinned)),
                );
            }
            self.changed();
        }
    }
    fn delete(&mut self, ctx: &Context, id: u64) {
        if self.book.get(id).is_some_and(|n| n.empty())
            || !self.book.confirm
            || ask(
                "Notiz löschen?",
                "Die Notiz und ihre Bilder werden dauerhaft gelöscht. Fortfahren?",
            )
        {
            let mut updated = self.book.clone();
            updated.notes.retain(|n| n.id != id);
            if let Some(store) = &self.store {
                if let Err(e) = store.save(&updated) {
                    self.save_error = Some(e);
                    self.dirty = None;
                    self.say("Löschen fehlgeschlagen · Notiz bleibt erhalten");
                    focus(ctx, ViewportId::ROOT);
                    return;
                }
            }
            self.book = updated;
            self.dirty = None;
            self.save_error = None;
            ctx.data_mut(|d| d.remove::<egui::text_edit::TextEditState>(Id::new(("doc", id))));
            self.editors.remove(&id);
            self.textures.0.clear();
            if self.book.notes.is_empty() {
                self.query.clear();
                self.filter = None;
                self.reset_scroll = true;
            }
        }
    }
    fn set_dock(&mut self, ctx: &Context) {
        self.book.dock = !self.book.dock;
        let area = screen();
        let (p, h) = if self.book.dock {
            (area.right_top() - vec2(WIDTH, 0.), area.height())
        } else {
            let h = self.book.list_height.unwrap_or(area.height() * 0.60);
            (
                self.book
                    .list_pos
                    .map(Pos2::from)
                    .filter(|p| valid_position(*p))
                    .unwrap_or(area.center() - vec2(WIDTH, h) / 2.),
                h,
            )
        };
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(WIDTH, h)));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(p));
        self.changed();
    }
    fn import(&mut self) -> Result<(), String> {
        let Some(p) = rfd::FileDialog::new()
            .add_filter("StickyCraft", &["json"])
            .pick_file()
        else {
            return Ok(());
        };
        let mut candidate = self.book.clone();
        let count = read_import(&mut candidate, &p)?;
        if let Some(store) = &self.store {
            store.save(&candidate)?;
        }
        self.book = candidate;
        self.changed();
        self.query.clear();
        self.filter = None;
        self.settings = false;
        self.reset_scroll = true;
        self.say(format!("Notizen hinzugefügt · {count}"));
        Ok(())
    }
    fn export(&mut self) -> Result<(), String> {
        if !ask("Notizen exportieren?","Der Export enthält deine Texte und Bilder unverschlüsselt. Wähle einen geschützten Speicherort. Fortfahren?"){return Ok(());}
        let Some(p) = rfd::FileDialog::new()
            .add_filter("StickyCraft", &["json"])
            .set_file_name(format!(
                "StickyCraft-{}.json",
                chrono::Local::now().format("%Y-%m-%d-%H%M%S")
            ))
            .save_file()
        else {
            return Ok(());
        };
        let Some(s) = &self.store else { return Ok(()) };
        write_export(&self.book, s.dir(), &p)?;
        self.say("Notizen exportiert");
        Ok(())
    }
    fn erase(&mut self, ctx: &Context) {
        if !ask("Alle Notizen löschen?","Alle Zettel, Bilder und Einstellungen dieses Windows-Kontos werden aus StickyCraft entfernt. Eigene Exporte bleiben bestehen. Diese Aktion ist endgültig. Fortfahren?"){return;}
        if let Err(e) = self.reset_profile(ctx) {
            err(&e);
        }
    }

    fn reset_profile(&mut self, ctx: &Context) -> Result<(), String> {
        if let Some(s) = &self.store {
            s.erase()?;
        }
        ctx.data_mut(|d| d.remove_by_type::<egui::text_edit::TextEditState>());
        if self.book.dock {
            self.set_dock(ctx);
        }
        self.book = Book::default();
        self.query.clear();
        self.filter = None;
        self.gallery = None;
        self.editors.clear();
        self.textures.0.clear();
        self.settings = false;
        self.menu = None;
        self.focus = None;
        self.search = false;
        self.reset_scroll = true;
        self.dirty = None;
        self.save_error = None;
        self.say("Alle Notizen wurden gelöscht");
        Ok(())
    }
    fn shot_frame(&mut self, ctx: &Context) {
        let Some(path) = &self.shot else {
            return;
        };
        self.frames += 1;
        if self.frames == 120 {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        }
        let image = ctx.input(|i| {
            i.events.iter().find_map(|e| {
                if let Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        if let Some(im) = image {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let data: Vec<u8> = im.pixels.iter().flat_map(Color32::to_array).collect();
            if image::save_buffer_with_format(
                path,
                &data,
                im.width() as _,
                im.height() as _,
                image::ColorType::Rgba8,
                image::ImageFormat::Png,
            )
            .is_err()
            {
                std::process::exit(2);
            }
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        if self.frames > 360 {
            std::process::exit(3);
        }
        ctx.request_repaint();
    }
    fn snip(&mut self, ctx: &Context) {
        if let Some(at) = self.snipping {
            if at.elapsed() < Duration::from_millis(180) {
                ctx.request_repaint_after(Duration::from_millis(40));
                return;
            }
            self.snipping = None;
            let result = snip::select();
            focus(ctx, ViewportId::ROOT);
            match result {
                Ok(Some(img)) => {
                    let result = Picture::new(self.book.take_id(), img).and_then(|pic| {
                        let id = self.book.create(self.book.default_color);
                        if let Err(e) = self.book.attach(id, pic) {
                            self.book.notes.pop();
                            return Err(e);
                        }
                        self.query.clear();
                        self.filter = None;
                        self.reset_scroll = true;
                        self.open(ctx, id);
                        Ok(())
                    });
                    if let Err(e) = result {
                        err(&e);
                    }
                }
                Ok(None) => {}
                Err(e) => err(&e),
            }
        }
    }
}
fn read_import(book: &mut Book, p: &Path) -> Result<usize, String> {
    const LIMIT: u64 = 256 * 1024 * 1024;
    let f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    if f.metadata().map_err(|e| e.to_string())?.len() > LIMIT {
        return Err("Die Datei ist größer als 256 MiB.".into());
    }
    let mut buf = Vec::new();
    f.take(LIMIT + 1)
        .read_to_end(&mut buf)
        .map_err(|e| e.to_string())?;
    if buf.len() > LIMIT as usize {
        return Err("Die Datei ist zu groß.".into());
    }
    let other: Book =
        serde_json::from_slice(&buf).map_err(|_| "Ungültige StickyCraft-Sicherung.")?;
    book.merge(other)
}
fn write_export(book: &Book, managed: &Path, p: &Path) -> Result<(), String> {
    let dir = p
        .parent()
        .ok_or("Ungültiges Ziel.")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if dir.starts_with(managed.canonicalize().map_err(|e| e.to_string())?)
        || p.extension()
            .and_then(|s| s.to_str())
            .is_none_or(|s| !s.eq_ignore_ascii_case("json"))
    {
        return Err("Bitte eine neue JSON-Datei außerhalb des App-Datenordners wählen.".into());
    }
    let data = serde_json::to_vec(book).map_err(|e| e.to_string())?;
    let mut output = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(p)
        .map_err(|e| format!("Bitte einen neuen Dateinamen wählen. {e}"))?;
    if let Err(e) = output.write_all(&data).and_then(|_| output.sync_all()) {
        drop(output);
        let _ = std::fs::remove_file(p);
        return Err(e.to_string());
    }
    Ok(())
}
impl eframe::App for Sticky {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.snip(ctx);
        let theme = Theme::new(self.book.dark);
        let before = (self.book.dark, self.book.top);
        let info = ctx.input(|i| i.viewport().clone());
        if !self.book.dock && info.minimized != Some(true) {
            if let Some(r) = info
                .outer_rect
                .filter(|r| r.height() >= MINH && r.top() > -30000.)
            {
                if self.book.list_pos != Some(r.min.into())
                    || self.book.list_height != Some(r.height())
                {
                    self.book.list_pos = Some(r.min.into());
                    self.book.list_height = Some(r.height());
                    self.changed();
                }
            }
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(theme.bg))
            .show(ctx, |ui| {
                self.list(ui, theme);
                chrome(ui, theme, false);
            });
        if before.0 != self.book.dark {
            Theme::new(self.book.dark).set(ctx);
            ctx.request_repaint();
        }
        if before.1 != self.book.top {
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level(self.book.top)));
        }
        self.windows(ctx, Theme::new(self.book.dark));
        if info.close_requested() {
            self.close(ctx);
            if self.exiting {
                return;
            }
        }
        if let Some(at) = self.dirty {
            let time = Duration::from_millis(SAVE_MS).saturating_sub(at.elapsed());
            if time.is_zero() {
                self.flush();
                ctx.request_repaint();
            } else {
                ctx.request_repaint_after(time);
            }
        }
        self.shot_frame(ctx);
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.flush();
    }
}
