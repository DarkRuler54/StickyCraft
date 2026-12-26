use eframe::egui::{self, *};
use std::sync::Arc;
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
pub fn rgb(n: u32) -> Color32 {
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
pub fn tint(c: Color32, b: Color32, amount: u8) -> Color32 {
    let t = amount as f32 / 255.;
    let ch = |x: u8, y: u8| (x as f32 * (1. - t) + y as f32 * t).round() as u8;
    Color32::from_rgb(ch(c.r(), b.r()), ch(c.g(), b.g()), ch(c.b(), b.b()))
}
pub const NAMES: [&str; 7] = ["Gelb", "Grün", "Rosa", "Blau", "Lila", "Orange", "Grau"];
pub const BITS: [u32; 7] = [
    0xffd340, 0x6ad7a4, 0xff99bb, 0x80caff, 0xbca7fc, 0xffad6b, 0xb6bac2,
];
#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub fg: Color32,
    pub sub: Color32,
    pub bg: Color32,
    pub panel: Color32,
    pub edge: Color32,
    pub active: Color32,
}
impl Theme {
    pub fn new(dark: bool) -> Self {
        let col = |l, d| rgb(if dark { d } else { l });
        Self {
            dark,
            fg: col(0x212126, 0xf5f5f7),
            sub: col(0x666771, 0xbabac3),
            bg: col(0xf8f8fa, 0x1e1e22),
            panel: col(0xffffff, 0x303036),
            edge: col(0xdddddf, 0x494950),
            active: col(0xffd346, 0xffd451),
        }
    }
    pub fn paper(&self, i: usize) -> Color32 {
        rgb(if self.dark {
            [
                0x514729, 0x254638, 0x552f41, 0x243f55, 0x403453, 0x543b27, 0x393a42,
            ]
        } else {
            [
                0xffefac, 0xd1f4df, 0xffdce9, 0xd7edff, 0xe9dfff, 0xffe1c7, 0xe7e8ee,
            ]
        }[i])
    }
    pub fn band(&self, i: usize) -> Color32 {
        tint(
            self.paper(i),
            rgb(BITS[i]),
            if self.dark { 80 } else { 130 },
        )
    }
    pub fn set(&self, ctx: &Context) {
        let mut v = if self.dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        v.panel_fill = self.bg;
        v.window_fill = self.panel;
        v.override_text_color = Some(self.fg);
        v.selection.bg_fill = if self.dark {
            rgb(0x436799)
        } else {
            rgb(0xa6cffa)
        };
        v.selection.stroke = Stroke::new(1.6_f32, self.fg);
        v.text_cursor.stroke = Stroke::new(1.5_f32, self.fg);
        v.window_corner_radius = CornerRadius::same(9);
        v.window_stroke = Stroke::new(1_f32, self.edge);
        ctx.set_visuals(v);
    }
}
pub fn fonts(ctx: &Context) {
    let mut defs = FontDefinitions::default();
    let dir = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into()))
        .join("Fonts");
    let mut fallback = defs.families[&FontFamily::Proportional].clone();
    for file in [
        "segoeui.ttf",
        "seguisb.ttf",
        "segoeuib.ttf",
        "seguisym.ttf",
        "seguiemj.ttf",
        "msyh.ttc",
        "YuGothM.ttc",
        "malgun.ttf",
    ] {
        if let Ok(data) = std::fs::read(dir.join(file)) {
            defs.font_data
                .insert(file.into(), Arc::new(FontData::from_owned(data)));
            if file.starts_with("segui") && (file.ends_with("sb.ttf") || file.ends_with("uib.ttf"))
            {
                continue;
            }
            if file == "segoeui.ttf" {
                fallback.insert(0, file.into());
            } else {
                fallback.push(file.into());
            }
        }
    }
    for (name, file) in [("semi", "seguisb.ttf"), ("bold", "segoeuib.ttf")] {
        let mut fam = fallback.clone();
        if defs.font_data.contains_key(file) {
            fam.insert(0, file.into());
        }
        defs.families.insert(FontFamily::Name(name.into()), fam);
    }
    defs.families.insert(FontFamily::Proportional, fallback);
    ctx.set_fonts(defs);
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
}
pub fn font(size: f32, bold: bool) -> FontId {
    if bold {
        FontId::new(size, FontFamily::Name("semi".into()))
    } else {
        FontId::proportional(size)
    }
}
pub fn txt(ui: &Ui, x: f32, y: f32, s: &str, size: f32, bold: bool, c: Color32) {
    ui.painter()
        .text(pos2(x, y), Align2::LEFT_CENTER, s, font(size, bold), c);
}
pub fn center(ui: &Ui, r: Rect, s: &str, size: f32, bold: bool, c: Color32) {
    ui.painter()
        .text(r.center(), Align2::CENTER_CENTER, s, font(size, bold), c);
}
pub fn reveal(ui: &Ui, r: Rect, id: impl std::hash::Hash, tip: &str) -> Response {
    let resp = ui
        .interact(r, ui.id().with(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, tip));
    resp
}
pub fn highlight(ui: &Ui, resp: &Response, r: Rect, c: Color32) {
    if resp.hovered() || resp.has_focus() || resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(
            r,
            6,
            c.gamma_multiply(if resp.is_pointer_button_down_on() {
                0.16
            } else {
                0.085
            }),
        );
        if resp.has_focus() {
            ui.painter()
                .rect_stroke(r, 6, Stroke::new(1_f32, c), StrokeKind::Inside);
        }
    }
}
pub fn glyph(ui: &Ui, name: &str, at: Pos2, size: f32, c: Color32) {
    let p = ui.painter();
    let k = size / 20.;
    let pos = |x: f32, y: f32| at + vec2(x - 10., y - 10.) * k;
    let s = Stroke::new((1.55 * k).max(1.1), c);
    let path = |a: &[(f32, f32)]| {
        p.add(Shape::line(a.iter().map(|(x, y)| pos(*x, *y)).collect(), s));
    };
    let circle = |x, y, d: f32| {
        p.circle_stroke(pos(x, y), d * k, s);
    };
    let outline = |x, y, w: f32, h: f32, r: u8| {
        p.rect_stroke(
            Rect::from_min_size(pos(x, y), vec2(w * k, h * k)),
            r,
            s,
            StrokeKind::Middle,
        );
    };
    match name {
        "plus" => {
            path(&[(2., 10.), (18., 10.)]);
            path(&[(10., 2.), (10., 18.)]);
        }
        "x" => {
            path(&[(3., 3.), (17., 17.)]);
            path(&[(17., 3.), (3., 17.)]);
        }
        "min" => path(&[(3., 10.), (17., 10.)]),
        "left" => {
            path(&[(9., 3.), (2., 10.), (9., 17.)]);
            path(&[(2., 10.), (18., 10.)]);
        }
        "more" => {
            for x in [3.8, 10., 16.2] {
                p.circle_filled(pos(x, 10.), 1.45 * k, c);
            }
        }
        "search" => {
            circle(8.5, 8.5, 6.1);
            path(&[(13., 13.), (18., 18.)]);
        }
        "camera" => {
            path(&[
                (2., 6.),
                (6., 6.),
                (8., 3.),
                (12., 3.),
                (14., 6.),
                (18., 6.),
                (19., 7.),
                (19., 16.),
                (18., 17.),
                (2., 17.),
                (1., 16.),
                (1., 7.),
                (2., 6.),
            ]);
            circle(10., 11., 3.55);
        }
        "settings" => {
            let mut pts = vec![];
            for i in 0..8 {
                for (d, r) in [
                    (-0.38, 7.15),
                    (-0.27, 7.15),
                    (-0.16, 9.),
                    (0.16, 9.),
                    (0.27, 7.15),
                ] {
                    let a = std::f32::consts::FRAC_PI_4 * i as f32 + d;
                    pts.push(at + Vec2::angled(a) * k * r);
                }
            }
            p.add(Shape::closed_line(pts, s));
            circle(10., 10., 3.);
        }
        "check" => path(&[(2., 10.), (7., 15.), (18., 4.)]),
        "filter" => {
            path(&[(2., 6.), (11., 6.)]);
            path(&[(15., 6.), (18., 6.)]);
            circle(13., 6., 2.);
            path(&[(2., 14.), (5., 14.)]);
            path(&[(9., 14.), (18., 14.)]);
            circle(7., 14., 2.);
        }
        "pin" => {
            path(&[(9., 2.), (18., 11.)]);
            path(&[
                (10., 3.),
                (6., 7.),
                (3., 7.),
                (2., 8.),
                (12., 18.),
                (13., 17.),
                (13., 14.),
                (17., 10.),
            ]);
            path(&[(7., 13.), (1., 19.)]);
        }
        "del" => {
            path(&[(2., 5.), (18., 5.)]);
            path(&[(5., 5.), (6., 18.), (14., 18.), (15., 5.)]);
            path(&[(7., 5.), (8., 2.), (12., 2.), (13., 5.)]);
            path(&[(8., 8.), (8.5, 15.)]);
            path(&[(12., 8.), (11.5, 15.)]);
        }
        "copy" => {
            outline(2., 6., 12., 12., 2);
            path(&[(6., 4.), (6., 2.), (18., 2.), (18., 14.), (16., 14.)]);
        }
        "image" => {
            outline(1.5, 2.5, 17., 15., 2);
            path(&[(2., 14.), (6., 10.), (9., 13.), (14., 8.), (18., 12.)]);
            circle(7., 6.5, 1.35);
        }
        "list" | "tasks" => {
            for y in [4., 10., 16.] {
                if name == "list" {
                    p.circle_filled(pos(3., y), 1.4 * k, c);
                } else {
                    outline(1., y - 1.6, 3.2, 3.2, 1);
                }
                path(&[(7., y), (19., y)]);
            }
        }
        "lock" => {
            outline(4., 8., 12., 10., 2);
            path(&[
                (6., 8.),
                (6., 6.),
                (7., 3.),
                (9., 2.),
                (11., 2.),
                (13., 3.),
                (14., 6.),
                (14., 8.),
            ]);
            path(&[(10., 12.), (10., 14.)]);
        }
        "dock" => {
            outline(1., 3., 18., 14., 2);
            path(&[(12., 3.), (12., 17.)]);
        }
        "expand" => {
            outline(2., 4., 14., 14., 2);
            path(&[(9., 11.), (18., 2.)]);
            path(&[(11., 2.), (18., 2.), (18., 9.)]);
        }
        "note" => {
            path(&[
                (2., 2.),
                (18., 2.),
                (18., 12.),
                (12., 18.),
                (2., 18.),
                (2., 2.),
            ]);
            path(&[(12., 18.), (12., 12.), (18., 12.)]);
        }
        _ => {}
    }
}
pub fn icon(ui: &Ui, name: &str, r: Rect, size: f32, c: Color32, tip: &str) -> bool {
    let res = reveal(ui, r, ("btn", tip), tip);
    highlight(ui, &res, r.shrink(1.), c);
    glyph(ui, name, r.center(), size, c);
    res.on_hover_text(tip).clicked()
}
pub fn button(
    ui: &Ui,
    r: Rect,
    icon: &str,
    label: &str,
    bg: Color32,
    fg: Color32,
    edge: Option<Color32>,
) -> bool {
    let res = reveal(ui, r, ("button", label), label);
    let mut fill = bg;
    if res.hovered() || res.has_focus() {
        fill = tint(
            bg,
            fg,
            if res.is_pointer_button_down_on() {
                50
            } else {
                21
            },
        );
    }
    ui.painter().rect_filled(r, 8, fill);
    if let Some(line) = edge {
        ui.painter()
            .rect_stroke(r, 8, Stroke::new(1_f32, line), StrokeKind::Inside);
    }
    if icon.is_empty() {
        center(ui, r, label, 14., true, fg);
    } else {
        let gal = ui
            .painter()
            .layout_no_wrap(label.into(), font(14., true), fg);
        let x = r.center().x - (gal.size().x + 25.) / 2.;
        glyph(ui, icon, pos2(x + 9., r.center().y), 18., fg);
        ui.painter()
            .galley(pos2(x + 25., r.center().y - gal.size().y * 0.5), gal, fg);
    }
    res.clicked()
}
pub fn row(ui: &Ui, r: Rect, name: &str, label: &str, color: Color32) -> bool {
    let res = reveal(ui, r, label, label);
    highlight(ui, &res, r, color);
    glyph(ui, name, pos2(r.left() + 18., r.center().y), 17., color);
    txt(ui, r.left() + 38., r.center().y, label, 14., false, color);
    res.clicked()
}
pub fn palette(ui: &Ui, r: Rect, choice: Option<usize>) -> Option<usize> {
    let mut out = None;
    let w = r.width() / 7.;
    for i in 0..7 {
        let box_ = rect(r.left() + i as f32 * w, r.top(), w, r.height());
        let res = reveal(ui, box_, ("palette", i), NAMES[i]);
        let rad = (w * 0.38).min(14.);
        ui.painter().circle_filled(box_.center(), rad, rgb(BITS[i]));
        if res.hovered() || res.has_focus() {
            ui.painter()
                .circle_stroke(box_.center(), rad + 1.5, Stroke::new(1_f32, rgb(BITS[i])));
        }
        if choice == Some(i) {
            glyph(ui, "check", box_.center(), 15., rgb(0x202126));
        }
        if res.on_hover_text(NAMES[i]).clicked() {
            out = Some(i);
        }
    }
    out
}
pub fn title_drag(ui: &Ui, r: Rect) {
    let response = ui.interact(r, ui.id().with("drag"), Sense::drag());
    if response.drag_started_by(PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
}
pub fn chrome(ui: &Ui, t: Theme, note: bool) {
    let r = ui.max_rect();
    ui.painter()
        .rect_stroke(r, 0, Stroke::new(1_f32, t.edge), StrokeKind::Inside);
    let Some(pos) = ui.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let x = if note && pos.x < 5. {
        -1
    } else if note && pos.x > r.right() - 5. {
        1
    } else {
        0
    };
    let y = if pos.y < 5. {
        -1
    } else if pos.y > r.bottom() - 5. {
        1
    } else {
        0
    };
    use egui::ResizeDirection::*;
    let (dir, cur) = match (x, y) {
        (-1, -1) => (NorthWest, CursorIcon::ResizeNwSe),
        (1, -1) => (NorthEast, CursorIcon::ResizeNeSw),
        (-1, 1) => (SouthWest, CursorIcon::ResizeNeSw),
        (1, 1) => (SouthEast, CursorIcon::ResizeNwSe),
        (-1, 0) => (West, CursorIcon::ResizeHorizontal),
        (1, 0) => (East, CursorIcon::ResizeHorizontal),
        (0, 1) => (South, CursorIcon::ResizeVertical),
        (0, -1) => (North, CursorIcon::ResizeVertical),
        _ => return,
    };
    ui.ctx().set_cursor_icon(cur);
    if ui.input(|i| i.pointer.primary_pressed()) {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::BeginResize(dir));
    }
}
pub fn enter(ctx: &Context, k: Key) -> bool {
    ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k))
}
pub fn ctrl(ctx: &Context, k: Key) -> bool {
    ctx.input_mut(|i|{
    let len=i.events.len();
    i.events.retain(|e|!matches!(e,Event::Key{key,modifiers,pressed:true,..} if *key==k && modifiers.matches_exact(Modifiers::CTRL)));
    i.events.len()!=len
})
}
pub fn shift(ctx: &Context, k: Key) -> bool {
    ctx.input_mut(|i| i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, k))
}
