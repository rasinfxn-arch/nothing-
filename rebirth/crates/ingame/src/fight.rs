//! How a fight with a boss looks on the screen: its health above, the warning before a great blow, the name when it is met, and how much of
//! the city still stands. Thin lines and little of it, so that the fight itself can be seen.
use crate::hud;
use crate::life::Danger;
use egui::epaint::Mesh;
use egui::text::LayoutJob;
use egui::{pos2, vec2, Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, TextFormat, Ui};
use look::*;
use std::sync::Mutex;

pub const ALARM: Color32 = Color32::from_rgb(255, 86, 64);
pub const GOLD: Color32 = Color32::from_rgb(255, 200, 84);
/// A blow that can be stopped.
pub const CHARGE: Color32 = Color32::from_rgb(190, 120, 255);
const INK: Color32 = Color32::from_rgb(6, 9, 16);

/// What is shown moves after what is.
#[derive(Default)]
struct Shown {
    name: String,
    health: f32,
    lost: f32,
    /// Seconds since it was hurt last.
    calm: f32,
    /// When this bar came, when it was drawn last.
    came: u64,
    before: u64,
    /// The banner and the warning, and since when they are there.
    banner: (String, u64),
    says: (String, u64),
}

static SHOWN: Mutex<Option<Shown>> = Mutex::new(None);

pub fn faint(colour: Color32, share: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(colour.r(), colour.g(), colour.b(), (share.clamp(0., 1.) * f32::from(colour.a())) as u8)
}

/// Slows down towards its end.
fn eases(share: f32) -> f32 {
    1. - (1. - share.clamp(0., 1.)).powi(3)
}

/// Letters with room between them.
pub fn spaced(ui: &Ui, at: Pos2, side: Align2, text: &str, font: FontId, gap: f32, colour: Color32) -> Rect {
    let mut job = LayoutJob::single_section(text.to_owned(), TextFormat { font_id: font, extra_letter_spacing: gap, color: colour, ..Default::default() });
    job.wrap.max_width = f32::INFINITY;
    let letters = ui.painter().layout_job(job);
    // The room after the last one doesn't count.
    let place = side.anchor_size(at, letters.size() - vec2(gap, 0.0));
    ui.painter().galley_with_override_text_color(place.min + vec2(1.2, 1.6), letters.clone(), faint(Color32::from_black_alpha(215), f32::from(colour.a()) / 255.));
    ui.painter().galley(place.min, letters, colour);
    place
}

/// A line that ends in nothing.
pub fn fades(ui: &Ui, from: Pos2, to: Pos2, thick: f32, colour: Color32) {
    let mut mesh = Mesh::default();
    for (at, colour) in [(from, colour), (to, Color32::TRANSPARENT)] {
        mesh.colored_vertex(at - vec2(0.0, thick / 2.), colour);
        mesh.colored_vertex(at + vec2(0.0, thick / 2.), colour);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    ui.painter().add(Shape::mesh(mesh));
}

pub fn diamond(ui: &Ui, at: Pos2, half: f32, fill: Color32, line: Stroke) {
    ui.painter().add(Shape::convex_polygon(vec![at - vec2(0.0, half), at + vec2(half, 0.0), at + vec2(0.0, half), at - vec2(half, 0.0)], fill, line));
}

/// A bar with a point at either end, light above and dark below.
fn pointed(ui: &Ui, at: Rect, share: f32, [above, below]: [Color32; 2]) {
    let point = at.height() / 2.;
    let mut mesh = Mesh::default();
    let middle = Color32::from_rgba_premultiplied(((above.r() as u16 + below.r() as u16) / 2) as u8, ((above.g() as u16 + below.g() as u16) / 2) as u8, ((above.b() as u16 + below.b() as u16) / 2) as u8, ((above.a() as u16 + below.a() as u16) / 2) as u8);
    for (p, colour) in [(at.left_center(), middle), (at.left_top() + vec2(point, 0.0), above), (at.right_top() - vec2(point, 0.0), above), (at.right_center(), middle), (at.right_bottom() - vec2(point, 0.0), below), (at.left_bottom() + vec2(point, 0.0), below)] {
        mesh.colored_vertex(p, colour);
    }
    for [a, b, c] in [[0, 1, 5], [1, 2, 5], [2, 4, 5], [2, 3, 4]] {
        mesh.add_triangle(a, b, c);
    }
    let part = Rect::from_min_max(at.min - vec2(2.0, 2.0), pos2(at.left() + at.width() * share.clamp(0., 1.), at.bottom() + 2.0));
    ui.painter().with_clip_rect(part.intersect(ui.clip_rect())).add(Shape::mesh(mesh));
}

/// I to V.
fn tier(said: &str) -> usize {
    ["I", "II", "III", "IV", "V"].iter().position(|one| *one == said).map_or(0, |n| n + 1)
}

/// The health of the boss that fights. `city`: the city at stake, and how much of it still stands.
pub fn health(ui: &Ui, name: &str, share: f32, city: Option<(&str, f32)>) {
    let Ok(mut shown) = SHOWN.lock() else { return };
    let (shown, now) = (shown.get_or_insert_default(), crate::inside::now());
    let seconds = (now.saturating_sub(std::mem::replace(&mut shown.before, now)) as f32 / 1000.).min(0.2);
    if shown.name != name || seconds >= 0.2 {
        (shown.name, shown.health, shown.lost, shown.came) = (name.to_owned(), share, share, now);
    }
    if share < shown.health - 0.002 {
        shown.calm = 0.;
    }
    shown.calm += seconds;
    shown.health += (share - shown.health) * (1. - (-16. * seconds).exp());
    if shown.calm > 0.5 || shown.lost < shown.health {
        shown.lost += (shown.health - shown.lost) * (1. - (-4.5 * seconds).exp());
    }
    // It opens from its middle.
    let open = eases(now.saturating_sub(shown.came) as f32 / 650.);
    let (all, paint) = (ui.max_rect(), ui.painter());
    let (middle, wide) = (all.center().x, 540. * open);
    let bar = Rect::from_center_size(pos2(middle, all.top() + 66.0), vec2(wide.max(12.), 9.0));
    let (who, grade) = name.rsplit_once("  ").unwrap_or((name, ""));
    let grade = tier(grade);
    spaced(ui, pos2(middle, all.top() + 37.0), Align2::CENTER_CENTER, &who.to_uppercase(), tall(36.0), 5.0, faint(Color32::WHITE, open));
    // Its frame: dark, with a line of light around it, and a stone at either end.
    pointed(ui, bar.expand2(vec2(5.0, 3.0)), 1., [faint(INK, 0.86); 2]);
    let edge = bar.expand2(vec2(5.0, 3.0));
    let point = edge.height() / 2.;
    paint.add(Shape::closed_line(vec![edge.left_center(), edge.left_top() + vec2(point, 0.0), edge.right_top() - vec2(point, 0.0), edge.right_center(), edge.right_bottom() - vec2(point, 0.0), edge.left_bottom() + vec2(point, 0.0)], Stroke::new(1.0, faint(Color32::from_rgb(214, 196, 176), 0.42 * open))));
    pointed(ui, bar, shown.lost, [Color32::from_rgb(255, 226, 178), Color32::from_rgb(236, 172, 96)]);
    pointed(ui, bar, shown.health, [Color32::from_rgb(236, 66, 52), Color32::from_rgb(126, 14, 22)]);
    // Where it was just hit it glows, and light lies along its upper edge.
    let light = Rect::from_min_size(bar.min + vec2(4.0, 1.2), vec2((bar.width() - 8.0) * shown.health, 1.6));
    paint.rect_filled(light, 0.0, Color32::from_white_alpha(64));
    let flash = (1. - shown.calm / 0.28).clamp(0., 1.);
    if flash > 0. {
        pointed(ui, bar, shown.health, [Color32::from_white_alpha((170. * flash) as u8), Color32::from_white_alpha((90. * flash) as u8)]);
    }
    for (side, way) in [(edge.left_center(), -1.0f32), (edge.right_center(), 1.0)] {
        fades(ui, side + vec2(10.0 * way, 0.0), side + vec2((26.0 + 110.0 * open) * way, 0.0), 1.2, faint(Color32::from_rgb(214, 196, 176), 0.55));
        diamond(ui, side + vec2(6.0 * way, 0.0), 4.5, ALARM, Stroke::new(1.0, faint(Color32::from_rgb(255, 226, 200), 0.8)));
    }
    // It gets stronger with each third that it loses.
    for third in [1.0 / 3.0f32, 2.0 / 3.0] {
        let at = pos2(bar.left() + bar.width() * third, bar.center().y);
        let still = share > third;
        diamond(ui, at, 5.0, if still { INK } else { Color32::from_rgb(120, 34, 30) }, Stroke::new(1.0, faint(Color32::from_rgb(230, 210, 190), if still { 0.8 } else { 0.35 })));
    }
    // Its tier in stones, its part of the fight, and what is left.
    let below = bar.bottom() + 15.0;
    for n in 0..5 {
        let at = pos2(middle + (n as f32 - 2.) * 13.0, below);
        diamond(ui, at, 4.0, if n < grade { GOLD } else { faint(INK, 0.7) }, Stroke::new(1.0, faint(GOLD, if n < grade { 0.9 } else { 0.35 })));
    }
    let part = if share > 2. / 3. { "PHASE  I" } else if share > 1. / 3. { "PHASE  II" } else { "PHASE  III" };
    spaced(ui, pos2(bar.left() + 2.0, below), Align2::LEFT_CENTER, part, square(9.0), 1.5, faint(if share > 1. / 3. { SOFT } else { ALARM }, 0.9 * open));
    spaced(ui, pos2(bar.right() - 2.0, below), Align2::RIGHT_CENTER, &format!("{:.0}%", (share * 100.).ceil()), square(9.5), 1.0, faint(SOFT, 0.9 * open));
    if let Some((city, stands)) = city {
        let low = stands < 0.35;
        // It blinks when hardly anything is left.
        let colour = if !low { SOFT } else if now / 260 % 2 == 0 { ALARM } else { Color32::WHITE };
        let line = Rect::from_center_size(pos2(middle, below + 32.0), vec2(230.0, 3.0));
        paint.rect_filled(line.expand(1.5), 2.0, faint(INK, 0.8));
        paint.rect_filled(Rect::from_min_size(line.min, vec2(line.width() * stands.clamp(0., 1.), line.height())), 1.5, if low { ALARM } else { hud::BLUES[0] });
        hud::words(ui, line.left_top() + vec2(5.0, -9.0), Align2::CENTER_CENTER, icon::CITY, icons(12.0), colour);
        spaced(ui, line.left_top() + vec2(17.0, -8.5), Align2::LEFT_CENTER, &city.to_uppercase(), square(9.0), 1.8, colour);
        spaced(ui, line.right_top() + vec2(0.0, -8.5), Align2::RIGHT_CENTER, &format!("{:.0}% STANDS", stands * 100.), square(9.0), 1.0, colour);
    }
}

/// The warning: a sign, the time that is left around it, and what to do.
pub fn warning(ui: &Ui, danger: &Danger, left: f32, full: f32) {
    let now = crate::inside::now();
    let since = {
        let Ok(mut shown) = SHOWN.lock() else { return };
        let shown = shown.get_or_insert_default();
        if shown.says.0 != danger.says || now.saturating_sub(shown.says.1) > 12_000 {
            shown.says = (danger.says.clone(), now);
        }
        now.saturating_sub(shown.says.1) as f32 / 1000.
    };
    let colour = if danger.charge { CHARGE } else { ALARM };
    let all = ui.max_rect();
    // It comes from large to small, and beats faster towards the end.
    let comes = eases(since / 0.18);
    let beat = 1. + 0.05 * (0.4 + 0.6 * full) * (now as f32 / (150. - 80. * full)).sin();
    let size = (1.5 - 0.5 * comes) * beat;
    let middle = pos2(all.center().x, all.top() + all.height() * 0.245);
    let paint = ui.painter();
    // Night behind it, so that it can be read before the sky.
    let mut dark = Mesh::default();
    dark.colored_vertex(middle + vec2(0.0, 26.0), Color32::from_black_alpha((120. * comes) as u8));
    for n in 0..=24 {
        let (s, c) = (n as f32 / 24. * std::f32::consts::TAU).sin_cos();
        dark.colored_vertex(middle + vec2(c * 330.0, 26.0 + s * 96.0), Color32::TRANSPARENT);
        if n > 0 {
            dark.add_triangle(0, n, n + 1);
        }
    }
    paint.add(Shape::mesh(dark));
    for way in [-1.0f32, 1.0] {
        fades(ui, middle + vec2(48.0 * way, 0.0), middle + vec2((48.0 + 190.0 * comes) * way, 0.0), 1.6, faint(colour, 0.85 * comes));
        diamond(ui, middle + vec2(45.0 * way, 0.0), 3.4, colour, Stroke::NONE);
    }
    diamond(ui, middle, 33.0 * size, faint(INK, 0.88 * comes), Stroke::new(1.2, faint(colour, 0.45)));
    diamond(ui, middle, 27.0 * size, faint(colour, 0.22 + 0.5 * full * full), Stroke::new(2.2, faint(colour, comes)));
    paint.text(middle + vec2(0.0, 0.5), Align2::CENTER_CENTER, if danger.charge { icon::LIGHTNING } else { icon::WARNING }, icons(27.0 * size), Color32::WHITE);
    // The time that is left, along the edge of the outer sign.
    let corners = [vec2(0.0, -39.0), vec2(39.0, 0.0), vec2(0.0, 39.0), vec2(-39.0, 0.0), vec2(0.0, -39.0)];
    let rest = (1. - full).clamp(0., 1.) * 4.;
    for n in 0..4 {
        let much = (rest - n as f32).clamp(0., 1.);
        if much > 0. {
            paint.line_segment([middle + corners[n], middle + corners[n] + (corners[n + 1] - corners[n]) * much], Stroke::new(3.0, if left < 0.5 { Color32::WHITE } else { faint(colour, comes) }));
        }
    }
    spaced(ui, middle + vec2(0.0, 64.0), Align2::CENTER_CENTER, &danger.says, tall(40.0 * (1.25 - 0.25 * comes)), 3.0, faint(if left < 0.35 && now / 70 % 2 == 0 { colour } else { Color32::WHITE }, comes));
}

/// Who has just been met, or fell.
pub fn banner(ui: &Ui, name: &str, below: &str) {
    let now = crate::inside::now();
    let since = {
        let Ok(mut shown) = SHOWN.lock() else { return };
        let shown = shown.get_or_insert_default();
        if shown.banner.0 != name || now.saturating_sub(shown.banner.1) > 15_000 {
            shown.banner = (name.to_owned(), now);
        }
        now.saturating_sub(shown.banner.1) as f32 / 1000.
    };
    let (all, paint) = (ui.max_rect(), ui.painter());
    let middle = pos2(all.center().x, all.top() + all.height() * 0.38);
    let (comes, opens) = (eases(since / 0.35), eases((since - 0.1) / 0.9));
    // A band of night that ends in nothing on all sides.
    let mut band = Mesh::default();
    let half = all.width() / 2.;
    for (n, (y, much)) in [(-120.0f32, 0.0f32), (-62.0, 1.0), (66.0, 1.0), (124.0, 0.0)].into_iter().enumerate() {
        for (x, side) in [(-half, 0.0), (-half * 0.55, 1.0), (half * 0.55, 1.0), (half, 0.0)] {
            band.colored_vertex(middle + vec2(x, y), Color32::from_rgba_unmultiplied(6, 6, 12, (178. * much * side * comes) as u8));
        }
        if n > 0 {
            for x in 0..3 {
                let from = (n as u32 - 1) * 4 + x;
                band.add_triangle(from, from + 1, from + 5);
                band.add_triangle(from, from + 5, from + 4);
            }
        }
    }
    paint.add(Shape::mesh(band));
    // The letters move apart slowly while it stands there.
    let gap = 7.0 + 5.0 * opens + since.min(6.0) * 0.6;
    let size = if name.chars().count() > 14 { 74.0 } else { 98.0 };
    let words = spaced(ui, middle + vec2(0.0, -14.0), Align2::CENTER_CENTER, &name.to_uppercase(), tall(size * (1.12 - 0.12 * comes)), gap, faint(Color32::WHITE, comes));
    let line = pos2(middle.x, words.bottom() + 5.0);
    for way in [-1.0f32, 1.0] {
        fades(ui, line + vec2(16.0 * way, 0.0), line + vec2((16.0 + 380.0 * opens) * way, 0.0), 1.8, faint(ALARM, comes));
    }
    diamond(ui, line, 6.5, faint(ALARM, comes), Stroke::new(1.2, faint(Color32::from_rgb(255, 220, 200), comes)));
    spaced(ui, line + vec2(0.0, 23.0), Align2::CENTER_CENTER, &below.to_uppercase(), square(13.0), 4.5, faint(Color32::from_rgb(255, 214, 196), opens));
}

/// A chip with a sign on its left, for a crime that was called out.
pub fn chip(ui: &Ui, middle: Pos2, sign: &str, text: &str, more: &str, colour: Color32) {
    let paint = ui.painter();
    let measure = |text: &str, font: FontId, gap: f32| {
        let mut job = LayoutJob::single_section(text.to_owned(), TextFormat { font_id: font, extra_letter_spacing: gap, ..Default::default() });
        job.wrap.max_width = f32::INFINITY;
        paint.layout_job(job).size().x
    };
    let (first, second) = (measure(text, tall(21.0), 1.5), if more.is_empty() { 0. } else { measure(more, square(9.5), 1.0) + 16.0 });
    let place = Rect::from_center_size(middle, vec2(first + second + 58.0, 32.0));
    let skew = 7.0;
    let shape = |at: Rect| vec![at.left_top() + vec2(skew, 0.0), at.right_top() + vec2(skew, 0.0), at.right_bottom(), at.left_bottom()];
    paint.add(Shape::convex_polygon(shape(place), faint(INK, 0.82), Stroke::new(1.0, faint(colour, 0.45))));
    let sign_at = Rect::from_min_size(place.min, vec2(33.0, place.height()));
    paint.add(Shape::convex_polygon(shape(sign_at), colour, Stroke::NONE));
    paint.text(sign_at.center() + vec2(skew / 2., 0.5), Align2::CENTER_CENTER, sign, icons(17.0), INK);
    let words = spaced(ui, pos2(sign_at.right() + 14.0, middle.y + 1.0), Align2::LEFT_CENTER, text, tall(21.0), 1.5, Color32::WHITE);
    if !more.is_empty() {
        spaced(ui, pos2(words.right() + 14.0, middle.y + 0.5), Align2::LEFT_CENTER, more, square(9.5), 1.0, colour);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiers_are_counted() {
        assert_eq!(["I", "II", "III", "IV", "V", "", "X"].map(tier), [1, 2, 3, 4, 5, 0, 0]);
        assert!((eases(0.), eases(1.), eases(4.)) == (0., 1., 1.) && eases(0.5) > 0.8);
    }
}
