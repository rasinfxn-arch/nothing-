//! The launcher's own look: dark glass over a city at night, one blue and one red, and big plain words.
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, Context, CursorIcon, FontData, FontDefinitions, FontFamily, FontId, Id, Painter, Pos2, Rect, Response, Role, Sense, Shape, Stroke, StrokeKind, TextEdit, ThemePreference, Ui,
    UiBuilder, WidgetInfo,
};

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub const VOID: Color32 = rgb(4, 6, 14);
pub const BLUE: Color32 = rgb(58, 134, 255);
pub const RED: Color32 = rgb(240, 62, 74);
pub const AMBER: Color32 = rgb(255, 184, 60);
pub const GREEN: Color32 = rgb(74, 214, 138);
pub const WHITE: Color32 = rgb(244, 247, 255);
pub const SOFT: Color32 = rgb(186, 196, 220);
pub const DIM: Color32 = rgb(132, 144, 174);
const GLASS: Color32 = Color32::from_rgba_premultiplied(9, 13, 27, 240);
const LINE: Color32 = Color32::from_rgba_premultiplied(40, 52, 88, 150);

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t)
}

pub fn poster(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("poster".into()))
}
pub fn strong(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("strong".into()))
}
pub fn text(size: f32) -> FontId {
    FontId::proportional(size)
}
pub fn letters(size: f32) -> FontId {
    FontId::monospace(size)
}

pub fn apply(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    for (name, family, data) in [
        ("poster", FontFamily::Name("poster".into()), &include_bytes!("../assets/Anton.ttf")[..]),
        ("strong", FontFamily::Name("strong".into()), &include_bytes!("../../crates/look/assets/LiberationSans-Bold.ttf")[..]),
        ("text", FontFamily::Proportional, &include_bytes!("../../crates/look/assets/LiberationSans-Regular.ttf")[..]),
    ] {
        fonts.font_data.insert(name.into(), FontData::from_static(data).into());
        fonts.families.insert(family, std::iter::once(name.to_owned()).chain(fallback.iter().cloned()).collect());
    }
    ctx.set_fonts(fonts);
    ctx.set_theme(ThemePreference::Dark);
    ctx.all_styles_mut(|style| {
        let v = &mut style.visuals;
        v.override_text_color = Some(WHITE);
        v.panel_fill = VOID;
        v.selection.bg_fill = BLUE.gamma_multiply(0.6);
        v.selection.stroke = Stroke::new(1.0, WHITE);
        (v.extreme_bg_color, v.text_edit_bg_color) = (Color32::TRANSPARENT, None);
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            (w.bg_fill, w.weak_bg_fill, w.bg_stroke) = (Color32::TRANSPARENT, Color32::TRANSPARENT, Stroke::NONE);
        }
    });
}

/// Whether a controller moves through the window: what it is on lights up like something under the mouse.
pub fn set_pad(ctx: &Context, on: bool) {
    ctx.data_mut(|data| data.insert_temp(Id::unique("pad"), on));
}

fn warm(ui: &Ui, r: &Response) -> f32 {
    let pad = ui.data(|data| data.get_temp(Id::unique("pad")).unwrap_or(false));
    ui.ctx().animate_bool_with_time(r.id.with("warm"), ui.is_enabled() && (r.hovered() || (r.has_focus() && pad)), 0.12)
}

/// A pane of dark glass.
pub fn pane(paint: &Painter, at: Rect) {
    paint.rect_filled(at, 14, GLASS);
    paint.rect_stroke(at, 14, Stroke::new(1.0, LINE), StrokeKind::Inside);
}

pub fn write(paint: &Painter, at: Pos2, anchor: Align2, what: &str, font: FontId, color: Color32) -> Rect {
    paint.text(at, anchor, what, font, color)
}

/// Text in lines as wide as there is room. Answers with where it ends.
pub fn lines(paint: &Painter, at: Pos2, wide: f32, what: &str, font: FontId, color: Color32) -> f32 {
    let galley = paint.layout(what.to_owned(), font, color, wide);
    let end = at.y + galley.size().y;
    paint.galley(at, galley, color);
    end
}

/// Text on one line, cut where the room ends.
pub fn short(paint: &Painter, at: Pos2, what: &str, font: FontId, color: Color32, wide: f32) {
    let mut job = egui::text::LayoutJob::simple_singleline(what.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(wide.max(10.0));
    let galley = paint.layout_job(job);
    paint.galley(at - vec2(0.0, galley.size().y / 2.0), galley, color);
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// The one big thing to do.
    Main,
    Stop,
    Plain,
    /// Something new.
    New,
}

/// A button. True in the moment it is pressed.
pub fn button(ui: &Ui, id: &str, at: Rect, label: &str, kind: Kind, enabled: bool) -> bool {
    let on = enabled && ui.is_enabled();
    let r = ui.interact(at, Id::unique(id), if on { Sense::click() } else { Sense::hover() });
    r.widget_info(|| WidgetInfo::labeled(Role::Button, on, label));
    let warm = if on { warm(ui, &r) } else { 0.0 };
    let color = match kind { Kind::Main => BLUE, Kind::Stop => RED, Kind::New => AMBER, Kind::Plain => rgb(36, 47, 80) };
    let color = if on { mix(color, WHITE, warm * 0.18) } else { rgb(24, 31, 52) };
    let paint = ui.painter();
    let down = if r.is_pointer_button_down_on() { 1.5 } else { 0.0 };
    let plate = at.translate(vec2(0.0, down));
    if on && kind != Kind::Plain {
        // Its light on the glass.
        paint.rect_filled(plate.expand(3.0 + 3.0 * warm), 13, color.gamma_multiply(0.16 + 0.12 * warm));
    }
    paint.rect_filled(plate, 10, color);
    if r.has_focus() || warm > 0.01 {
        paint.rect_stroke(plate, 10, Stroke::new(1.6, WHITE.gamma_multiply(warm.max(0.35))), StrokeKind::Outside);
    }
    let words = if !on { DIM.gamma_multiply(0.7) } else if kind == Kind::New { rgb(30, 20, 4) } else { WHITE };
    let size = (at.height() * 0.42).clamp(12.0, 34.0);
    let font = if at.height() >= 48.0 { poster(size) } else { strong((at.height() * 0.4).clamp(12.0, 15.0)) };
    write(paint, plate.center(), Align2::CENTER_CENTER, label, font, words);
    if on {
        r.clone().on_hover_cursor(CursorIcon::PointingHand);
    }
    r.clicked()
}

/// The two sides of a choice next to each other. Answers with the one that was just picked.
pub fn choice(ui: &Ui, id: &str, at: Rect, labels: &[&str], now: usize, enabled: bool) -> Option<usize> {
    ui.painter().rect_filled(at, 12, rgb(12, 17, 34));
    ui.painter().rect_stroke(at, 12, Stroke::new(1.0, LINE), StrokeKind::Inside);
    let wide = at.width() / labels.len() as f32;
    let mut picked = None;
    for (n, label) in labels.iter().enumerate() {
        let one = Rect::from_min_size(pos2(at.left() + wide * n as f32, at.top()), vec2(wide, at.height())).shrink(4.0);
        let r = ui.interact(one, Id::unique(id).with(n), if enabled && ui.is_enabled() { Sense::click() } else { Sense::hover() });
        r.widget_info(|| WidgetInfo::selected(Role::Button, enabled, n == now, *label));
        let warm = warm(ui, &r);
        if n == now {
            ui.painter().rect_filled(one, 9, mix(BLUE, WHITE, warm * 0.12));
        } else if warm > 0.01 {
            ui.painter().rect_filled(one, 9, BLUE.gamma_multiply(0.25 * warm));
        }
        if r.has_focus() {
            ui.painter().rect_stroke(one, 9, Stroke::new(1.4, WHITE.gamma_multiply(0.6)), StrokeKind::Inside);
        }
        write(ui.painter(), one.center(), Align2::CENTER_CENTER, label, strong(13.5), if n == now { WHITE } else if enabled { SOFT } else { DIM });
        if enabled {
            r.clone().on_hover_cursor(CursorIcon::PointingHand);
        }
        if r.clicked() && n != now {
            picked = Some(n);
        }
    }
    picked
}

/// A line to type in. True when it was changed.
pub fn field(ui: &mut Ui, id: &str, at: Rect, text: &mut String, hint: &str, font: FontId, enabled: bool) -> bool {
    let ground = ui.painter().add(Shape::Noop);
    let mut inside = ui.new_child(UiBuilder::new().max_rect(at.shrink2(vec2(12.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    if !enabled {
        inside.disable();
    }
    let r = inside.add(TextEdit::singleline(text).id(Id::unique(id)).font(font).desired_width(at.width() - 24.0).hint_text(hint).char_limit(400));
    let line = if r.has_focus() { BLUE } else { LINE };
    ui.painter().set(ground, Shape::Vec(vec![
        Shape::rect_filled(at, 10, rgb(10, 14, 29)),
        Shape::rect_stroke(at, 10, Stroke::new(if r.has_focus() { 1.8 } else { 1.0 }, line), StrokeKind::Inside),
    ]));
    r.changed()
}

/// A dot that says how something is.
pub fn light(paint: &Painter, at: Pos2, color: Color32) {
    paint.circle_filled(at, 9.0, color.gamma_multiply(0.18));
    paint.circle_filled(at, 4.5, color);
}

/// An entry of the list of pages.
pub fn entry(ui: &Ui, at: Rect, label: &str, here: bool) -> bool {
    let r = ui.interact(at, Id::unique("page").with(label), Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, here, label));
    let warm = warm(ui, &r);
    if here || warm > 0.01 {
        ui.painter().rect_filled(at, 9, BLUE.gamma_multiply(if here { 0.24 } else { 0.14 * warm }));
    }
    if here {
        ui.painter().rect_filled(Rect::from_min_size(at.min + vec2(0.0, 9.0), vec2(3.5, at.height() - 18.0)), 2, BLUE);
    }
    if r.has_focus() {
        ui.painter().rect_stroke(at, 9, Stroke::new(1.2, WHITE.gamma_multiply(0.5)), StrokeKind::Inside);
    }
    write(ui.painter(), at.left_center() + vec2(18.0, 0.0), Align2::LEFT_CENTER, label, strong(15.0), if here { WHITE } else { mix(SOFT, WHITE, warm) });
    r.clone().on_hover_cursor(CursorIcon::PointingHand);
    r.clicked()
}
