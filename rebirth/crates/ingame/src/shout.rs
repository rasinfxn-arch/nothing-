//! The big prompts of our own moves: the key that opens the Speed Force, the one that breaks the limit, the one that boosts in flight. They
//! come in with a flash, live while they are there (lightning, light that runs along, a key that shows how it is pressed), and go off
//! when the key is pressed. All of it is drawn by egui, so nothing has to be loaded.
use egui::epaint::{Mesh, PathShape, Vertex, WHITE_UV};
use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, Vec2};
use look::{square, tall};
use std::f32::consts::{PI, TAU};

/// Which one it is, and so how it looks.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// Into the Speed Force: the greatest of them, in the middle.
    Enters,
    /// Past the limit of super speed, on foot.
    Breaks,
    /// The boost in flight.
    Boosts,
    /// Gathering for a launch.
    Launches,
    /// Super speed is off.
    OnFoot,
    /// Somebody hangs in the hero's hands.
    Throws,
}

/// How it is said: what stands small over it, what stands large, whether the key is held, how far down the picture it is.
pub(crate) struct Says {
    pub small: &'static str,
    pub large: &'static str,
    pub holds: bool,
    pub down: f32,
    /// The light of it, and the hot second colour.
    pub light: Color32,
    pub deep: Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

impl Kind {
    fn says(self) -> Says {
        let (small, large, holds, down, light, deep) = match self {
            Kind::Enters => ("THE BARRIER IS OPEN", "ENTER THE SPEED FORCE", false, 0.60, rgb(255, 190, 70), rgb(255, 84, 24)),
            Kind::Breaks => ("HOLD", "BREAK THE LIMIT", true, 0.74, rgb(110, 200, 255), rgb(36, 92, 255)),
            Kind::Boosts => ("HOLD", "SONIC BOOST", true, 0.74, rgb(150, 236, 255), rgb(20, 150, 255)),
            Kind::Launches => ("HOLD, THEN LET GO", "CHARGE A LAUNCH", true, 0.74, rgb(255, 214, 96), rgb(255, 96, 28)),
            Kind::OnFoot => ("SUPER SPEED FIRST, THEN HOLD Q", "TURN ON SUPER SPEED", false, 0.74, rgb(190, 214, 240), rgb(70, 120, 190)),
            Kind::Throws => ("OR FLY INTO A WALL", "THROW", false, 0.74, rgb(255, 150, 96), rgb(230, 40, 30)),
        };
        Says { small, large, holds, down, light, deep }
    }
}

/// Seconds it takes to come and to go.
const COMES: f32 = 0.30;
const GOES: f32 = 0.38;

/// What is on the picture now.
#[derive(Default)]
pub struct Shouts {
    /// Which, its key, since when, and since when it goes.
    now: Option<(Kind, String, f64, Option<f64>)>,
}

pub(crate) fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// 0 to 1, always the same for the same number.
pub(crate) fn dice(n: u32) -> f32 {
    let mut n = n.wrapping_mul(0x9e37_79b1);
    n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
    (n ^ (n >> 13)) as f32 / u32::MAX as f32
}

/// So much of a colour, laid over what is there.
pub(crate) fn some(colour: Color32, much: f32) -> Color32 {
    colour.gamma_multiply(much.clamp(0., 1.))
}

/// So much of it as light, which only makes brighter.
pub(crate) fn glows(colour: Color32, much: f32) -> Color32 {
    some(colour, much).additive()
}

/// A picture of corners with a colour each.
pub(crate) fn quad(paint: &Painter, corners: [(Pos2, Color32); 4]) {
    let mut mesh = Mesh::default();
    mesh.vertices.extend(corners.map(|(pos, color)| Vertex { pos, uv: WHITE_UV, color }));
    mesh.indices.extend([0, 1, 2, 0, 2, 3]);
    paint.add(Shape::mesh(mesh));
}

/// A round light that fades to its edge.
pub(crate) fn halo(paint: &Painter, at: Pos2, size: Vec2, colour: Color32) {
    const PARTS: u32 = 28;
    let mut mesh = Mesh::default();
    mesh.vertices.push(Vertex { pos: at, uv: WHITE_UV, color: colour });
    for ring in 1..=3u32 {
        let share = ring as f32 / 3.;
        let faint = (1. - share).powi(2);
        for n in 0..PARTS {
            let turn = TAU * n as f32 / PARTS as f32;
            let [r, g, b, a] = colour.to_array().map(|part| (part as f32 * faint) as u8);
            mesh.vertices.push(Vertex { pos: at + vec2(turn.cos() * size.x, turn.sin() * size.y) * share, uv: WHITE_UV, color: Color32::from_rgba_premultiplied(r, g, b, a) });
        }
    }
    for n in 0..PARTS {
        let next = (n + 1) % PARTS;
        mesh.indices.extend([0, 1 + n, 1 + next]);
        for ring in 0..2 {
            let (inner, outer) = (1 + ring * PARTS, 1 + (ring + 1) * PARTS);
            mesh.indices.extend([inner + n, outer + n, outer + next, inner + n, outer + next, inner + next]);
        }
    }
    paint.add(Shape::mesh(mesh));
}

/// Lightning from there to there: another one with every `seed`.
fn bolt(paint: &Painter, from: Pos2, to: Pos2, wild: f32, seed: u32, colour: Color32, much: f32) {
    let way = to - from;
    let side = vec2(-way.y, way.x).normalized();
    let many = (way.length() / 13.).clamp(3., 26.) as u32;
    let line: Vec<Pos2> = (0..=many).map(|n| {
        let share = n as f32 / many as f32;
        let free = (share * PI).sin().max(0.).sqrt();
        from + way * share + side * wild * free * (2. * dice(seed.wrapping_add(n * 7 + 1)) - 1.)
    }).collect();
    for (wide, colour) in [(8., glows(colour, 0.10 * much)), (3.4, glows(colour, 0.38 * much)), (1.3, glows(Color32::WHITE, 0.9 * much))] {
        paint.add(Shape::Path(PathShape::line(line.clone(), Stroke::new(wide, colour))));
    }
}

/// Large letters that shine: a glow around them, white above and coloured below.
fn letters(paint: &Painter, at: Pos2, align: Align2, text: &str, font: FontId, light: Color32, deep: Color32, much: f32) -> Rect {
    let place = align.anchor_size(at, paint.layout_no_wrap(text.to_owned(), font.clone(), light).size());
    let say = |paint: &Painter, away: Vec2, colour: Color32| {
        paint.text(place.min + away, Align2::LEFT_TOP, text, font.clone(), colour);
    };
    let round = |far: f32, many: u32, colour: Color32| (0..many).for_each(|n| say(paint, Vec2::angled(TAU * n as f32 / many as f32) * far, colour));
    say(paint, vec2(1.5, 2.5), Color32::from_black_alpha((190. * much) as u8));
    round(4.5, 10, glows(deep, 0.10 * much));
    round(2., 8, glows(deep, 0.20 * much));
    // From white to its colour in steps nobody sees.
    const STEPS: usize = 7;
    let (top, high) = (place.top() + 0.18 * place.height(), 0.64 * place.height());
    for n in 0..STEPS {
        let from = if n == 0 { place.top() - 6. } else { top + high * n as f32 / STEPS as f32 };
        let to = if n + 1 == STEPS { place.bottom() + 6. } else { top + high * (n + 1) as f32 / STEPS as f32 };
        let part = Rect::from_min_max(pos2(place.left() - 6., from), pos2(place.right() + 6., to)).intersect(paint.clip_rect());
        say(&paint.with_clip_rect(part), Vec2::ZERO, some(Color32::WHITE.lerp_to_gamma(light, n as f32 / (STEPS - 1) as f32), much));
    }
    place
}

/// The key: a cap that goes down when it is to be pressed, and a ring around it that fills while it is to be held.
pub(crate) fn cap(paint: &Painter, at: Pos2, key: &str, says: &Says, size: f32, age: f32, much: f32) -> f32 {
    let name = paint.layout_no_wrap(key.to_owned(), if key.chars().count() > 1 { square(0.52 * size) } else { square(size) }, Color32::WHITE);
    let half = vec2((name.size().x / 2. + 0.42 * size).max(0.86 * size), 0.86 * size);
    // It is pressed once a second, or goes down and stays there while the ring fills.
    let (down, filled) = if says.holds {
        let beat = (age / 1.7).fract();
        (smooth(beat / 0.10) * (1. - smooth((beat - 0.86) / 0.08)), ((beat - 0.08) / 0.74).clamp(0., 1.) * (1. - smooth((beat - 0.90) / 0.10)))
    } else {
        let beat = (age / 1.0).fract();
        (smooth(beat / 0.10) * (1. - smooth((beat - 0.16) / 0.16)), 0.)
    };
    halo(paint, at, half * 2.5, glows(says.deep, (0.42 + 0.30 * down) * much));
    let low = Rect::from_center_size(at + vec2(0., 5.), half * 2.);
    paint.rect_filled(low, 9., some(says.deep.lerp_to_gamma(Color32::BLACK, 0.62), much));
    let top = Rect::from_center_size(at + vec2(0., 4. * down - 1.), half * 2.);
    paint.rect_filled(top, 9., some(rgb(10, 20, 38), much));
    let inner = top.shrink(1.5);
    let lit = says.deep.lerp_to_gamma(says.light, 0.35 * down);
    quad(paint, [
        (inner.left_top() + vec2(3., 1.), some(lit, 0.85 * much)), (inner.right_top() + vec2(-3., 1.), some(lit, 0.85 * much)),
        (inner.right_bottom() + vec2(-3., -4.), some(lit.lerp_to_gamma(Color32::BLACK, 0.55), 0.85 * much)), (inner.left_bottom() + vec2(3., -4.), some(lit.lerp_to_gamma(Color32::BLACK, 0.55), 0.85 * much)),
    ]);
    paint.rect_stroke(top, 9., Stroke::new(1.8, some(says.light, much)), StrokeKind::Inside);
    let middle = top.center() - name.size() / 2. + vec2(0., 1.);
    paint.galley_with_override_text_color(middle + vec2(1., 2.), name.clone(), Color32::from_black_alpha((160. * much) as u8));
    paint.galley_with_override_text_color(middle, name, some(Color32::WHITE, much));
    if says.holds {
        // Around the cap, from its top and clockwise.
        let ring = at + vec2(0., 1.);
        let round = half + Vec2::splat(9.);
        let place = |share: f32| {
            let turn = TAU * share - PI / 2.;
            // Neither round nor square, like the cap.
            let bend = |part: f32| part.signum() * part.abs().powf(0.55);
            ring + vec2(bend(turn.cos()) * round.x, bend(turn.sin()) * round.y)
        };
        let part = |to: f32| (0..=(72. * to).ceil() as usize).map(|n| place((n as f32 / 72.).min(to))).collect::<Vec<_>>();
        paint.add(Shape::line(part(1.), Stroke::new(2.5, some(says.light, 0.20 * much))));
        if filled > 0.01 {
            paint.add(Shape::line(part(filled), Stroke::new(8., glows(says.deep, 0.35 * much))));
            paint.add(Shape::line(part(filled), Stroke::new(3., some(says.light, much))));
            halo(paint, place(filled), Vec2::splat(11.), glows(Color32::WHITE, 0.9 * much));
        }
    }
    half.x
}

/// A band of dark glass that fades out to both sides, with a line of light along both edges.
pub(crate) fn band(paint: &Painter, place: Rect, says: &Says, age: f32, much: f32) {
    let dark = |x: f32| some(rgb(4, 9, 20), 0.80 * much * x);
    let xs = [(place.left(), 0.), (place.left() + 0.20 * place.width(), 1.), (place.right() - 0.20 * place.width(), 1.), (place.right(), 0.)];
    // Its ends lean, as if the wind had them.
    let lean = 0.22 * place.height();
    for two in xs.windows(2) {
        let ((a, x), (b, y)) = (two[0], two[1]);
        quad(paint, [(pos2(a + lean, place.top()), dark(x)), (pos2(b + lean, place.top()), dark(y)), (pos2(b - lean, place.bottom()), dark(y)), (pos2(a - lean, place.bottom()), dark(x))]);
        for (edge, lean, high) in [(place.top(), lean, 1.6), (place.bottom(), -lean, 1.6)] {
            let light = |x: f32| some(says.light, 0.75 * much * x);
            quad(paint, [(pos2(a + lean, edge - high / 2.), light(x)), (pos2(b + lean, edge - high / 2.), light(y)), (pos2(b + lean, edge + high / 2.), light(y)), (pos2(a + lean, edge + high / 2.), light(x))]);
        }
    }
    // A spark runs along both, one there and one back.
    for (edge, lean, from) in [(place.top(), lean, 0.), (place.bottom(), -lean, 0.5)] {
        let share = (age * 0.55 + from).fract();
        let share = if from > 0. { 1. - share } else { share };
        halo(paint, pos2(place.left() + lean + share * place.width(), edge), vec2(70., 5.), glows(says.light, 0.95 * (share * PI).sin() * much));
        halo(paint, pos2(place.left() + lean + share * place.width(), edge), vec2(16., 3.), glows(Color32::WHITE, (share * PI).sin() * much));
    }
}

/// Air that rushes by on both sides of the middle.
fn rushes(paint: &Painter, place: Rect, says: &Says, age: f32, many: u32, much: f32) {
    for n in 0..many {
        let (fast, from, high) = (0.7 + 1.1 * dice(n * 5 + 1), dice(n * 5 + 2), dice(n * 5 + 3));
        let share = (age * fast + from).fract();
        let long = place.width() * (0.10 + 0.16 * dice(n * 5 + 4));
        // From the middle outwards: whoever looks at it goes forward.
        let side = if n % 2 == 0 { 1. } else { -1. };
        let x = place.center().x + side * (0.16 + 0.42 * share * share) * place.width();
        let y = place.top() + (high + (high - 0.5) * 0.5 * share) * place.height();
        let bright = (share * PI).sin() * 0.55 * much;
        let (dim, lit) = (glows(says.deep, 0.), glows(if n % 3 == 0 { Color32::WHITE } else { says.light }, bright));
        let thick = 0.7 + 0.9 * dice(n * 5 + 5);
        quad(paint, [(pos2(x, y - thick), dim), (pos2(x + side * long, y - thick), lit), (pos2(x + side * long, y + thick), lit), (pos2(x, y + thick), dim)]);
    }
}

/// Arrows that light up one after the other.
fn arrows(paint: &Painter, at: Pos2, up: bool, says: &Says, age: f32, much: f32) {
    for n in 0..3 {
        let beat = (age * 1.5 - 0.17 * n as f32).fract();
        let lit = 0.22 + 0.78 * (1. - beat).powi(2);
        let place = |along: f32, aside: f32| if up { at + vec2(aside, -along - 12. * n as f32 + 12.) } else { at + vec2(along + 15. * n as f32, aside) };
        let line = vec![place(-5., -10.), place(5., 0.), place(-5., 10.)];
        paint.add(Shape::line(line.clone(), Stroke::new(9., glows(says.deep, 0.30 * lit * much))));
        paint.add(Shape::line(line, Stroke::new(4., some(says.light.lerp_to_gamma(Color32::WHITE, 0.5 * lit), lit * much))));
    }
}

/// The Speed Force's: large, with lightning that jumps from the key to both ends of it.
fn gate(paint: &Painter, all: Rect, key: &str, says: &Says, mph: f32, age: f32, much: f32, wide: f32) {
    let middle = pos2(all.center().x, all.top() + all.height() * says.down);
    let place = Rect::from_center_size(middle + vec2(0., 26.), vec2(640. * wide, 74.));
    let beats = 0.80 + 0.20 * (age * 6.).sin();
    halo(paint, middle + vec2(0., 6.), vec2(400. * wide, 110.), glows(says.deep, 0.30 * beats * much));
    rushes(paint, place.expand2(vec2(60., 46.)), says, age, 34, much);
    band(paint, place, says, age, much);
    let top = pos2(middle.x, place.top() - 26.);
    // Rings go out from the key, one after the other.
    for n in 0..2 {
        let share = (age * 0.9 + 0.5 * n as f32).fract();
        paint.circle_stroke(top, 26. + 62. * share, Stroke::new(3.2 * (1. - share), glows(says.light, 0.75 * (1. - share) * much)));
    }
    // Another picture of the lightning every few hundredths of a second, and now and then none.
    let seed = (age * 17.) as u32;
    for n in 0..5u32 {
        let own = seed.wrapping_mul(31).wrapping_add(n * 1009);
        if dice(own) < 0.32 {
            continue;
        }
        let side = if n % 2 == 0 { 1. } else { -1. };
        let from = top + vec2(side * 26., 6. * (dice(own + 3) - 0.5));
        let to = match n {
            0 | 1 => pos2(middle.x + side * (0.36 + 0.10 * dice(own + 1)) * place.width(), place.top() + 2.),
            2 | 3 => top + vec2(side * (70. + 60. * dice(own + 1)), -34. + 50. * dice(own + 2)),
            _ => pos2(middle.x + (dice(own + 1) - 0.5) * place.width() * 0.8, place.bottom() + 16.),
        };
        let from = if n == 4 { pos2(to.x + 90. * (dice(own + 5) - 0.5), place.bottom()) } else { from };
        bolt(paint, from, to, if n < 2 { 15. } else { 10. }, own, if n == 3 { rgb(120, 190, 255) } else { says.light }, (0.55 + 0.45 * dice(own + 4)) * much);
    }
    let clip = paint.with_clip_rect(place.expand(14.).intersect(paint.clip_rect()));
    letters(&clip, place.center() + vec2(0., 9.), Align2::CENTER_CENTER, says.large, tall(47.), says.light, says.deep, much);
    let small = if mph > 1. { format!("{}   {:.0} MPH", says.small, mph) } else { says.small.to_owned() };
    clip.text(pos2(middle.x, place.top() + 15.), Align2::CENTER_CENTER, small, square(10.5), some(says.light, 0.95 * much));
    cap(paint, top, key, says, 25., age, much);
}

/// The others: the key, the words, and arrows that say where it goes.
fn strip(paint: &Painter, all: Rect, kind: Kind, key: &str, says: &Says, age: f32, much: f32, wide: f32) {
    let middle = pos2(all.center().x, all.top() + all.height() * says.down);
    let words = paint.layout_no_wrap(says.large.to_owned(), tall(35.), Color32::WHITE).size().x.max(paint.layout_no_wrap(says.small.to_owned(), square(10.), Color32::WHITE).size().x);
    let has_arrows = matches!(kind, Kind::Breaks | Kind::Boosts | Kind::Launches);
    let long = if key.chars().count() > 1 { 46. } else { 26. };
    let inside = 2. * long + 24. + words + if has_arrows { 66. } else { 0. };
    let place = Rect::from_center_size(middle, vec2((inside + 170.) * wide, 58.));
    halo(paint, middle, vec2(0.6 * place.width(), 62.), glows(says.deep, 0.22 * much));
    if kind != Kind::OnFoot {
        rushes(paint, place.expand2(vec2(30., 18.)), says, age, 18, much);
    }
    band(paint, place, says, age, much);
    let left = middle.x - inside / 2.;
    let at = pos2(left + long, middle.y);
    let clip = paint.with_clip_rect(place.expand(10.).intersect(paint.clip_rect()));
    let from = at.x + long + 24.;
    letters(&clip, pos2(from, middle.y + 9.), Align2::LEFT_CENTER, says.large, tall(35.), says.light, says.deep, much);
    clip.text(pos2(from + 1., middle.y - 18.), Align2::LEFT_CENTER, says.small, square(10.), some(says.light, 0.95 * much));
    if has_arrows {
        arrows(&clip, pos2(from + words + 26., middle.y + 3.), kind == Kind::Launches, says, age, much);
    }
    if says.holds {
        // A little lightning jumps off the key.
        let seed = (age * 14.) as u32;
        for n in 0..2u32 {
            let own = seed.wrapping_mul(37).wrapping_add(n * 811);
            if dice(own) > 0.5 {
                let turn = TAU * dice(own + 1);
                bolt(paint, at + Vec2::angled(turn) * 26., at + Vec2::angled(turn + 0.5) * (44. + 16. * dice(own + 2)), 8., own, says.light, 0.7 * much);
            }
        }
    }
    cap(paint, at, key, says, 21., age, much);
}

impl Shouts {
    /// Whether something still has to be drawn although nothing is to be said any more.
    pub fn goes(&self) -> bool {
        self.now.is_some()
    }

    /// What is to be said now, if anything. `time`: seconds of a clock that only goes on.
    pub fn draw(&mut self, ui: &Ui, wants: Option<(Kind, String)>, mph: f32, time: f64) {
        self.step(wants, time);
        let Some((kind, key, since, left)) = &self.now else { return };
        let (paint, all, says) = (ui.painter(), ui.max_rect(), kind.says());
        let age = (time - since) as f32;
        let gone = left.map_or(0., |left| ((time - left) as f32 / GOES).clamp(0., 1.));
        // It snaps open a little too far, and is torn apart when it goes.
        let come = smooth(age / COMES);
        let wide = (0.35 + 0.65 * come + 0.10 * (come * PI).sin()) * (1. + 0.45 * gone * gone);
        let much = come * (1. - smooth(gone));
        if *kind == Kind::Enters {
            gate(paint, all, key, &says, mph, age, much, wide);
        } else {
            strip(paint, all, *kind, key, &says, age, much, wide);
        }
        // The flash as it comes, and a brighter one as it goes.
        let flash = (1. - age / 0.28).max(0.).powi(2) + if left.is_some() { (1. - gone).powi(3) * 0.9 } else { 0. };
        if flash > 0.01 {
            let middle = pos2(all.center().x, all.top() + all.height() * says.down);
            halo(paint, middle, vec2(460. * (0.5 + 0.5 * come + gone), 46.), glows(says.light, 0.85 * flash));
            halo(paint, middle, vec2(620. * (0.4 + 0.6 * come + gone), 7.), glows(Color32::WHITE, flash));
        }
    }

    fn step(&mut self, wants: Option<(Kind, String)>, time: f64) {
        // A clock that jumped, or a game that stood still: it is as good as new.
        if self.now.as_ref().is_some_and(|now| time < now.2) {
            self.now = None;
        }
        match (&mut self.now, wants) {
            (Some(now), Some(wanted)) if now.0 == wanted.0 => {
                // Back before it was gone.
                if now.3.take().is_some() {
                    now.2 = time - f64::from(COMES);
                }
                now.1 = wanted.1;
            }
            (now, Some(wanted)) => *now = Some((wanted.0, wanted.1, time, None)),
            (Some(now), None) => {
                let left = *now.3.get_or_insert(time);
                if time - left > f64::from(GOES) {
                    self.now = None;
                }
            }
            (None, None) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_comes_stays_and_goes() {
        let mut shouts = Shouts::default();
        let boost = || Some((Kind::Boosts, "Q".to_owned()));
        shouts.step(boost(), 1.);
        shouts.step(boost(), 9.);
        assert!(shouts.now.as_ref().is_some_and(|now| now.2 == 1. && now.3.is_none()));
        shouts.step(None, 9.1);
        assert!(shouts.goes());
        shouts.step(boost(), 9.2);
        assert!(shouts.now.as_ref().is_some_and(|now| now.3.is_none()), "it comes back while it goes");
        shouts.step(Some((Kind::Enters, "T".to_owned())), 9.3);
        assert!(shouts.now.as_ref().is_some_and(|now| now.0 == Kind::Enters && now.2 == 9.3), "another one takes its place at once");
        shouts.step(None, 10.);
        shouts.step(None, 10. + f64::from(GOES) + 0.01);
        assert!(!shouts.goes());
    }
}
