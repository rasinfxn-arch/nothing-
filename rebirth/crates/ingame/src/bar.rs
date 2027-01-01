//! The ability bar in the place of DCUO's: the pictures are DCUO's own, taken out of the finished picture (`hud`), the rest is ours. The
//! server says how long each ability needs until it is ready and which ones take a supercharge (`server/src/bar.rs`).
use crate::fight::{faint as fading, spaced};
use crate::form::{self, Form};
use crate::hud::{self, words, Me};
use egui::epaint::{Mesh, Vertex};
use egui::{pos2, vec2, Align2, Color32, Pos2, Rect, Shape, Stroke, StrokeKind, TextureId, Ui, Vec2};
use look::*;

/// Where DCUO's bar is: from the left and from the lower edge, as shares of the picture's width.
/// Over it DCUO has a row of small pictures, of the other loadout: that goes with it.
pub const BAR: [f32; 3] = [0.2210, 0.7880, 0.0830];
/// And its chat window: its right edge, its lower and its upper one.
pub const CHAT: [f32; 3] = [0.2420, 0.0590, 0.2070];
/// The middles of its eight round pictures.
const ACROSS: [f32; 8] = [0.2652, 0.3159, 0.3662, 0.4164, 0.4671, 0.5175, 0.5677, 0.6403];
const UP: f32 = 0.0377;
/// A square with round corners that lies within a round picture; and within one that is on cooldown, which DCUO draws smaller.
const INSIDE: f32 = 0.0147;
const COOLING: f32 = 0.0118;

const SIZE: f32 = 27.0;
const ROUND: f32 = 13.0;
const APART: f32 = 61.0;
/// Between the first four, which the left trigger has, and the last four.
const HALVES: f32 = 20.0;
const GOLD: Color32 = Color32::from_rgb(255, 200, 72);
const RIM: Color32 = Color32::from_rgb(120, 168, 224);
/// X, Y, B and A as they are on the controller.
const BUTTONS: [(&str, Color32); 4] = [("X", Color32::from_rgb(88, 170, 255)), ("Y", Color32::from_rgb(255, 208, 74)), ("B", Color32::from_rgb(255, 98, 88)), ("A", Color32::from_rgb(130, 220, 98))];

#[derive(Default, Clone, Copy)]
struct Place {
    /// When it is ready, in the layer's milliseconds, and how long that takes in all.
    ready: u64,
    takes: f32,
    /// When it was used last, and when it came back.
    used: u64,
    back: u64,
}

#[derive(Default)]
pub struct Bar {
    places: [Place; 8],
    /// How much each half is held, moving after what is.
    held: [f32; 2],
    before: u64,
    /// Whose moves these are: a boss's, or the hero's own.
    whose: Option<String>,
}

fn faint(colour: Color32, share: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(colour.r(), colour.g(), colour.b(), (share.clamp(0., 1.) * 255.) as u8)
}

/// The part of a round square's outline that is still to come: from the top, the way a clock goes, `gone` of it is over.
fn wedge(half: f32, round: f32, gone: f32) -> Vec<Vec2> {
    let outline = hud::rounded(half, round);
    let turn = |p: Vec2| p.x.atan2(-p.y).rem_euclid(std::f32::consts::TAU);
    let from = gone.clamp(0., 1.) * std::f32::consts::TAU;
    // Where the ray that way leaves it.
    let edge = |way: f32| {
        let (s, c) = way.sin_cos();
        let ray = vec2(s, -c);
        (0..outline.len()).filter_map(|n| {
            let (a, b) = (outline[n], outline[(n + 1) % outline.len()]);
            let (side, across) = (b - a, a.x * ray.y - a.y * ray.x);
            let slope = side.x * ray.y - side.y * ray.x;
            let along = -across / slope;
            let at = a + side * along;
            (slope.abs() > 1e-6 && (-1e-4..=1.0001).contains(&along) && at.dot(ray) > 0.).then_some(at)
        }).next().unwrap_or(ray * half)
    };
    let mut rest: Vec<Vec2> = outline.iter().copied().filter(|p| turn(*p) > from + 1e-3).collect();
    rest.sort_by(|a, b| turn(*a).total_cmp(&turn(*b)));
    [edge(from)].into_iter().chain(rest).chain([vec2(0., -half)]).collect()
}

impl Bar {
    fn follows(&mut self, said: &[Option<[f32; 2]>], now: u64) {
        for (place, said) in self.places.iter_mut().zip(said) {
            let left = said.map_or(0., |said| said[0]);
            let ready = if left > 0.02 { now + (left * 1000.) as u64 } else { 0 };
            if ready > place.ready.max(now) + 350 {
                // It was just used.
                (place.takes, place.used, place.back) = (left, now, 0);
                place.ready = ready;
            } else if ready == 0 && place.ready != 0 && place.back == 0 {
                (place.ready, place.back) = (0, now);
            } else if ready != 0 && ready.abs_diff(place.ready) > 350 {
                place.ready = ready;
            }
        }
    }

    /// `picture`: which lent texture has DCUO's bar as it is now, and which part of the screen that is.
    pub fn draw(&mut self, ui: &Ui, me: &Me, power: f32, charge: f32, (picture, part): (u64, Rect)) {
        let form = form::now();
        let there: Vec<Option<[f32; 2]>> = form.as_ref().map_or_else(|| me.bar.clone(), |form| form.moves.iter().map(|one| Some([one.left, 0.])).collect());
        let whose = form.as_ref().map(|form| form.name.clone());
        if self.whose != whose {
            (self.whose, self.places) = (whose, Default::default());
        }
        let now = crate::inside::now();
        let seconds = (now.saturating_sub(std::mem::replace(&mut self.before, now)) as f32 / 1000.).min(0.2);
        self.follows(&there, now);
        let pad = crate::pad::triggers();
        for (held, is) in self.held.iter_mut().zip(pad.unwrap_or_default()) {
            *held += (if is { 1. } else { 0. } - *held) * (1. - (-18. * seconds).exp());
        }
        let (all, paint) = (ui.max_rect(), ui.painter());
        let (middle, line) = (all.center().x, all.bottom() - 53.0);
        // Night comes up from the lower edge, so that white letters can be read on anything.
        let half = 4. * APART + 90.;
        let mut shadow = Mesh::default();
        for (up, dark) in [(118., 0), (52., 120), (0., 200)] {
            for (across, much) in [(-half, 0.), (-half * 0.62, 1.), (half * 0.62, 1.), (half, 0.)] {
                shadow.colored_vertex(pos2(middle + across, all.bottom() - up), Color32::from_rgba_unmultiplied(4, 10, 20, (dark as f32 * much) as u8));
            }
        }
        for n in [0, 1, 2, 4, 5, 6] {
            shadow.add_triangle(n, n + 1, n + 5);
            shadow.add_triangle(n, n + 5, n + 4);
        }
        paint.add(Shape::mesh(shadow));
        let place_of = |n: usize| pos2(middle + (n as f32 - 3.5) * APART + if n < 4 { -HALVES / 2. } else { HALVES / 2. }, line);
        // Which trigger has them.
        if pad.is_some() {
            for (side, name) in ["LT", "RT"].into_iter().enumerate() {
                let held = self.held[side];
                let (from, to) = (place_of(side * 4).x - SIZE, place_of(side * 4 + 3).x + SIZE);
                let y = line - SIZE - 13.0 - 3.0 * held;
                let (centre, colour) = ((from + to) / 2., if held > 0.05 { faint(Color32::WHITE, 0.55 + 0.45 * held) } else { faint(RIM, 0.55) });
                for (a, b, down) in [(from, centre - 19., from), (centre + 19., to, to)] {
                    paint.line_segment([pos2(a, y), pos2(b, y)], Stroke::new(1.4, colour));
                    paint.line_segment([pos2(down, y), pos2(down, y + 5.0)], Stroke::new(1.4, colour));
                }
                let chip = Rect::from_center_size(pos2(centre, y), vec2(30.0, 16.0));
                paint.rect_filled(chip, 5.0, if held > 0.5 { Color32::WHITE } else { Color32::from_rgba_unmultiplied(8, 16, 30, 220) });
                paint.rect_stroke(chip, 5.0, Stroke::new(1.2, colour), StrokeKind::Inside);
                paint.text(chip.center() + vec2(0.0, 0.8), Align2::CENTER_CENTER, name, square(9.5), if held > 0.5 { VOID } else { SOFT });
            }
        }
        for n in 0..8 {
            let sign = match &form {
                Some(form) => form.moves.get(n).map(|one| form::SIGNS[one.sort.min(form::SIGNS.len() - 1)]),
                None => me.casts.get(n).filter(|what| **what != 0).map(|what| form::CASTS[(*what as usize - 1).min(1)]),
            };
            self.place(ui, there.get(n).copied().flatten(), sign, charge, (picture, part), n, place_of(n), pad, now);
        }
        if let Some(form) = &form {
            self.names(ui, form, place_of, pad.is_some());
        }
        // Power and supercharge below them, where the eyes are in a fight.
        let y = all.bottom() - 9.0;
        let (first, last) = (place_of(0).x - SIZE, place_of(7).x + SIZE);
        let left = Rect::from_min_max(pos2(first, y - 2.0), pos2(middle - 5.0, y + 2.5));
        let right = Rect::from_min_max(pos2(middle + 5.0, y - 2.0), pos2(last, y + 2.5));
        for (bar, share, colours) in [(left, power, hud::BLUES), (right, charge, [Color32::from_rgb(255, 226, 130), GOLD])] {
            hud::leaning(ui, bar.expand(1.2), 1., [Color32::from_rgba_unmultiplied(6, 12, 22, 230); 2]);
            hud::leaning(ui, bar, share, colours);
        }
        for n in 1..4 {
            let x = right.left() + right.width() * n as f32 / 4.;
            paint.line_segment([pos2(x + 2.0, right.top()), pos2(x, right.bottom())], Stroke::new(1.5, Color32::from_black_alpha(200)));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn place(&self, ui: &Ui, there: Option<[f32; 2]>, sign: Option<(&str, [u8; 3])>, charge: f32, (picture, part): (u64, Rect), n: usize, at: Pos2, pad: Option<[bool; 2]>, now: u64) {
        let (paint, place) = (ui.painter(), self.places[n]);
        let left = place.ready.saturating_sub(now) as f32 / 1000.;
        let cools = left > 0.;
        // Pressed: it gives way for a moment. Back again: it comes forward.
        let since = |when: u64| if when == 0 { 9. } else { now.saturating_sub(when) as f32 / 1000. };
        let (used, back) = ((1. - since(place.used) / 0.22).max(0.), (1. - since(place.back) / 0.45).max(0.));
        let (held, other) = (self.held[n / 4], self.held[1 - n / 4]);
        let half = SIZE * (1. - 0.10 * used + 0.10 * back * back + 0.05 * held - 0.04 * other);
        let round = ROUND * half / SIZE;
        let at = at - vec2(0.0, 2.0 * held);
        let shape = |half: f32| -> Vec<Pos2> { hud::rounded(half, round * half / SIZE).into_iter().map(|p| at + p).collect() };
        for (grow, dark) in [(4.5, 50), (2.5, 110)] {
            paint.add(Shape::convex_polygon(shape(half + grow).into_iter().map(|p| p + vec2(0.0, 1.5)).collect(), Color32::from_black_alpha(dark), Stroke::NONE));
        }
        let Some([_, takes]) = there else {
            // Nothing is there.
            paint.add(Shape::convex_polygon(shape(half), Color32::from_rgba_unmultiplied(10, 20, 36, 190), Stroke::new(1.2, faint(RIM, 0.30))));
            for way in [vec2(5.0, 0.0), vec2(0.0, 5.0)] {
                paint.line_segment([at - way, at + way], Stroke::new(1.6, faint(RIM, 0.28)));
            }
            return self.key(ui, n, at + vec2(0.0, half), pad, 0.45);
        };
        let short = takes > 0. && charge + 0.0005 < takes;
        // DCUO's own picture of it.
        let screen = ui.max_rect();
        let middle = pos2(screen.left() + ACROSS[n] * screen.width(), screen.bottom() - UP * screen.width());
        let much = if cools || short { COOLING } else { INSIDE } * screen.width() / half;
        let mut mesh = Mesh::with_texture(TextureId::User(picture));
        let light = if short { 110 } else if cools { 150 } else { 255 - (55. * other) as u8 };
        let outline = hud::rounded(half, round);
        for p in [Vec2::ZERO].into_iter().chain(outline.iter().copied()) {
            let from = middle + p * much;
            mesh.vertices.push(Vertex { pos: at + p, uv: pos2((from.x - part.left()) / part.width(), (from.y - part.top()) / part.height()), color: Color32::from_gray(light) });
        }
        let many = outline.len() as u32;
        for k in 0..many {
            mesh.add_triangle(0, k + 1, (k + 1) % many + 1);
        }
        match sign {
            // A move of a boss, or what lies where DCUO has no picture of it.
            Some((sign, [r, g, b])) => {
                let light = f32::from(light) / 255.;
                let shade = |much: f32| Color32::from_rgb((f32::from(r) * much * light) as u8, (f32::from(g) * much * light) as u8, (f32::from(b) * much * light) as u8);
                let mut back = Mesh::default();
                back.colored_vertex(at - vec2(0.0, half * 0.25), shade(0.95));
                outline.iter().for_each(|p| back.colored_vertex(at + *p, shade(0.46 - 0.24 * (p.y / half))));
                for k in 0..many {
                    back.add_triangle(0, k + 1, (k + 1) % many + 1);
                }
                paint.add(Shape::mesh(back));
                paint.text(at + vec2(1.0, 2.0), Align2::CENTER_CENTER, sign, icons(half * 1.12), Color32::from_black_alpha(120));
                paint.text(at, Align2::CENTER_CENTER, sign, icons(half * 1.12), Color32::from_white_alpha((235. * light) as u8));
            }
            None => drop(paint.add(Shape::mesh(mesh))),
        }
        // Glass: light from above, dark below.
        let mut glass = Mesh::default();
        for p in &outline {
            let down = (p.y / half + 1.) / 2.;
            glass.colored_vertex(at + *p, if down < 0.5 { Color32::from_white_alpha(((0.5 - down) * 2. * 62.) as u8) } else { Color32::from_black_alpha(((down - 0.5) * 2. * 130.) as u8) });
        }
        glass.colored_vertex(at, Color32::TRANSPARENT);
        for k in 0..many {
            glass.add_triangle(many, k, (k + 1) % many);
        }
        paint.add(Shape::mesh(glass));
        let fan = |points: Vec<Vec2>, colour: Color32| {
            let mut mesh = Mesh::default();
            mesh.colored_vertex(at, colour);
            points.iter().for_each(|p| mesh.colored_vertex(at + *p, colour));
            (1..points.len() as u32).for_each(|k| mesh.add_triangle(0, k, k + 1));
            paint.add(Shape::mesh(mesh));
        };
        if cools {
            let gone = 1. - left / place.takes.max(0.1);
            fan(wedge(half, round, gone), Color32::from_rgba_unmultiplied(4, 8, 18, 178));
            // The hand of the clock.
            let (s, c) = (gone * std::f32::consts::TAU).sin_cos();
            paint.line_segment([at, at + vec2(s, -c) * half * 0.94], Stroke::new(1.6, Color32::from_rgba_unmultiplied(190, 220, 255, 150)));
            let text = if left >= 3. { format!("{:.0}", left.ceil()) } else { format!("{left:.1}") };
            words(ui, at + vec2(0.0, 1.0), Align2::CENTER_CENTER, &text, square(if left >= 3. { 21.0 } else { 17.0 }), TEXT);
        } else if short {
            // How much of the supercharge it takes is there: it fills up from below.
            let full = (charge / takes).clamp(0., 1.);
            let top = at.y + half - 2. * half * full;
            let clip = Rect::from_min_max(pos2(at.x - half, top), at + vec2(half, half));
            let filled = ui.painter().with_clip_rect(clip.intersect(ui.clip_rect()));
            filled.add(Shape::convex_polygon(shape(half), Color32::from_rgba_unmultiplied(255, 180, 40, 74), Stroke::NONE));
            filled.line_segment([pos2(at.x - half, top + 0.8), pos2(at.x + half, top + 0.8)], Stroke::new(1.6, faint(GOLD, 0.9)));
            words(ui, at + vec2(0.0, 0.5), Align2::CENTER_CENTER, &format!("{:.0}%", (full * 100.).floor()), square(13.0), GOLD);
        }
        let ready = takes > 0. && !short && !cools;
        let beat = 0.5 + 0.5 * (now as f32 / 260.).sin();
        if ready {
            for (grow, much) in [(5.0, 0.18), (2.8, 0.34)] {
                paint.add(Shape::closed_line(shape(half + grow), Stroke::new(3.0, faint(GOLD, much * (0.45 + 0.55 * beat)))));
            }
        }
        let rim = if ready { GOLD } else if short { faint(GOLD, 0.45) } else if cools { faint(RIM, 0.55) } else if held > 0.3 { Color32::WHITE } else { faint(RIM, 0.95) };
        paint.add(Shape::closed_line(shape(half), Stroke::new(if ready || held > 0.3 { 2.2 } else { 1.7 }, rim)));
        for (much, colour, far) in [(used, Color32::WHITE, 7.), (back, Color32::from_rgb(150, 210, 255), 12.)] {
            if much > 0. {
                paint.add(Shape::closed_line(shape(half + far * (1. - much)), Stroke::new(3.0 * much, faint(colour, much))));
            }
        }
        if back > 0. {
            fan(outline.iter().copied().chain([outline[0]]).collect(), Color32::from_white_alpha((90. * back) as u8));
        }
        self.key(ui, n, at + vec2(0.0, half), pad, if other > 0.3 { 0.5 } else { 1. });
    }

    /// What a boss's moves are called: of the half that is held, and in large the one it just made.
    fn names(&self, ui: &Ui, form: &Form, place_of: impl Fn(usize) -> Pos2, pad: bool) {
        for (n, one) in form.moves.iter().enumerate().take(8) {
            let much = if pad { self.held[n / 4] } else { 0.8 };
            if much > 0.05 {
                let text = ui.painter().layout(one.name.clone(), tall(13.0), fading(TEXT, much), 58.0);
                let at = place_of(n) - vec2(text.size().x / 2.0, SIZE + if pad { 26.0 } else { 6.0 } + text.size().y);
                ui.painter().galley_with_override_text_color(at + vec2(0.8, 1.2), text.clone(), fading(Color32::BLACK, 0.85 * much));
                ui.painter().galley(at, text, TEXT);
            }
        }
        if let Some((name, ago)) = form::used() {
            let (comes, goes) = ((ago as f32 / 130.).min(1.), ((1500. - ago as f32) / 450.).clamp(0., 1.));
            let middle = pos2(ui.max_rect().center().x, ui.max_rect().bottom() - 168.0);
            spaced(ui, middle, Align2::CENTER_CENTER, &name, tall(46.0 - 10.0 * comes), 4.0 + 2.0 * comes, fading(Color32::WHITE, comes * goes));
        }
    }

    /// The key or button that does it, on the lower edge.
    fn key(&self, ui: &Ui, n: usize, at: Pos2, pad: Option<[bool; 2]>, much: f32) {
        let paint = ui.painter();
        let at = at + vec2(0.0, 1.0);
        let (text, colour) = if pad.is_some() { BUTTONS[n % 4] } else { (["1", "2", "3", "4", "5", "6", "7", "8"][n], SOFT) };
        if pad.is_some() {
            paint.circle(at, 8.5, Color32::from_rgba_unmultiplied(8, 14, 26, 240), Stroke::new(1.4, faint(colour, 0.85 * much)));
            paint.text(at + vec2(0.0, 0.8), Align2::CENTER_CENTER, text, square(10.5), faint(colour, much));
        } else {
            let chip = Rect::from_center_size(at, vec2(18.0, 14.0));
            paint.rect(chip, 4.5, Color32::from_rgba_unmultiplied(8, 14, 26, 240), Stroke::new(1.1, faint(RIM, 0.7 * much)), StrokeKind::Inside);
            paint.text(at + vec2(0.0, 0.8), Align2::CENTER_CENTER, text, square(10.0), faint(colour, much));
        }
    }
}

/// Where DCUO's bar and its chat are on the screen.
pub fn parts(screen: Rect) -> [Rect; 2] {
    let (w, low) = (screen.width(), screen.bottom());
    [Rect::from_min_max(pos2(screen.left() + BAR[0] * w, low - BAR[2] * w), pos2(screen.left() + BAR[1] * w, low)),
     Rect::from_min_max(pos2(screen.left(), low - CHAT[2] * w), pos2(screen.left() + CHAT[0] * w, low - CHAT[1] * w))]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clock_runs_down_on_a_round_square() {
        // Nothing gone: all the way around. All gone: nothing is left of it.
        let area = |points: &[Vec2]| points.windows(2).map(|two| (two[0].x * two[1].y - two[0].y * two[1].x) / 2.).sum::<f32>().abs();
        let whole = area(&wedge(27., 13., 0.));
        assert!((whole - (54. * 54. - 0.8584 * 13. * 13.)).abs() < 30., "{whole}");
        let half = area(&wedge(27., 13., 0.5));
        assert!((half - whole / 2.).abs() < 12., "{half}");
        assert!(area(&wedge(27., 13., 1.)) < 1.);
        // The second half is on the left.
        assert!(wedge(27., 13., 0.5).iter().all(|p| p.x < 0.5));
    }

    #[test]
    fn an_ability_that_was_used_counts_down_and_comes_back() {
        let mut bar = Bar::default();
        let me = |left: f32| vec![Some([left, 0.]), None];
        bar.follows(&me(6.), 1000);
        assert_eq!((bar.places[0].ready, bar.places[0].takes, bar.places[0].used), (7000, 6., 1000));
        // Told again a little later: it goes on evenly.
        bar.follows(&me(5.8), 1250);
        assert_eq!((bar.places[0].ready, bar.places[0].used), (7000, 1000));
        bar.follows(&me(0.), 7100);
        assert_eq!((bar.places[0].ready, bar.places[0].back), (0, 7100));
        bar.follows(&me(0.), 7200);
        assert_eq!(bar.places[0].back, 7100);
    }

    #[test]
    fn dcuos_pictures_are_inside_of_what_is_kept() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1908., 1011.));
        let [bar, chat] = parts(screen);
        for across in ACROSS {
            assert!(bar.contains(pos2((across - 0.021) * 1908., 1011. - (UP + 0.021) * 1908.)) && bar.contains(pos2((across + 0.021) * 1908., 1011. - (UP - 0.021) * 1908.)));
        }
        assert!(chat.contains(pos2(455., 690.)));
    }
}
