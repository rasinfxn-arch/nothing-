//! The small prompts: what the button does here (a door, a car, the water, somebody who can be arrested), the keys while something is put
//! somewhere, the signs over doors, and where a grappling hook would go. They are of the same family as the big ones (`shout`), each
//! with a colour, a sign and a little life of its own.
use crate::shout::{band, cap, dice, glows, halo, quad, smooth, some, Says};
use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, Vec2};
use look::{icon, icons, square};
use std::f32::consts::{PI, TAU};
use std::sync::Mutex;

/// What moves around it.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Life {
    /// A door of light that opens.
    Opens,
    /// Air that rushes by.
    Rushes,
    /// Bubbles that rise.
    Bubbles,
    /// Red and blue, in turns.
    Police,
    /// Up it goes.
    Rises,
    /// Sparks that come off it.
    Sparks,
}

struct Style {
    small: &'static str,
    sign: &'static str,
    light: Color32,
    deep: Color32,
    life: Life,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// How a prompt looks follows from what it says.
fn style(does: &str) -> Style {
    let begins = |words: &[&str]| words.iter().any(|word| does.starts_with(word));
    let has = |words: &[&str]| { let low = does.to_lowercase(); words.iter().any(|word| low.contains(word)) };
    let (small, sign, light, deep, life) = if begins(&["Arrest"]) {
        ("BEATEN", icon::SIREN, rgb(255, 130, 120), rgb(226, 34, 44), Life::Police)
    } else if begins(&["Dive"]) {
        ("DEEP WATER", icon::WAVES, rgb(130, 240, 255), rgb(0, 130, 220), Life::Bubbles)
    } else if begins(&["Drive"]) {
        ("TAKE THE WHEEL", icon::CAR, rgb(255, 208, 92), rgb(255, 98, 22), Life::Rushes)
    } else if begins(&["Ride"]) {
        ("HOP IN", icon::CAR, rgb(255, 208, 92), rgb(255, 98, 22), Life::Rushes)
    } else if begins(&["Get Out"]) {
        ("THE RIDE ENDS HERE", icon::WALK, rgb(236, 216, 180), rgb(190, 110, 44), Life::Sparks)
    } else if begins(&["Buy"]) || has(&["for sale"]) {
        ("FOR SALE", icon::MONEY, rgb(150, 255, 170), rgb(20, 168, 80), Life::Sparks)
    } else if has(&["elevator", "roof", "floor", "upstairs"]) {
        ("ELEVATOR", icon::UP, rgb(206, 180, 255), rgb(112, 64, 236), Life::Rises)
    } else if has(&["grappl", "hook", "pick up", "take the"]) {
        ("GEAR", icon::GRAB, rgb(150, 236, 255), rgb(20, 130, 235), Life::Sparks)
    } else if begins(&["Leave", "Go back", "Go Back", "Exit"]) {
        ("WAY OUT", icon::RIGHT, rgb(196, 226, 255), rgb(60, 110, 200), Life::Opens)
    } else if begins(&["Enter", "Go", "Open", "Close", "Cross"]) {
        ("DOOR", icon::HOME, rgb(132, 240, 190), rgb(10, 150, 120), Life::Opens)
    } else if begins(&["Sit", "Lie"]) {
        ("TAKE A BREAK", icon::CHAIR, rgb(255, 190, 226), rgb(200, 50, 140), Life::Sparks)
    } else if begins(&["Stand Up", "Get Up"]) {
        ("BACK TO IT", icon::PERSON, rgb(255, 190, 226), rgb(200, 50, 140), Life::Rises)
    } else {
        ("HERE", icon::SPARKLE, rgb(150, 214, 255), rgb(30, 104, 226), Life::Sparks)
    };
    Style { small, sign, light, deep, life }
}

/// What is said now: since when, and when it was drawn last. There can be two at once.
static NOW: Mutex<Vec<(String, f64, f64)>> = Mutex::new(Vec::new());

/// Seconds this has been there. After a while without it, it begins again.
fn age(what: &str, time: f64) -> f32 {
    let Ok(mut now) = NOW.lock() else { return 9. };
    now.retain(|one| (0. ..0.4).contains(&(time - one.2)));
    if let Some(one) = now.iter_mut().find(|one| one.0 == what) {
        one.2 = time;
        return (time - one.1) as f32;
    }
    now.push((what.to_owned(), time, time));
    0.
}

/// It comes in a little too large, and settles.
fn springs(age: f32) -> f32 {
    let x = (age / 0.34).clamp(0., 1.);
    1. + 2.7 * (x - 1.).powi(3) + 1.7 * (x - 1.).powi(2)
}

fn lives(paint: &Painter, place: Rect, style: &Style, age: f32, much: f32) {
    let (wide, high) = (place.width(), place.height());
    match style.life {
        Life::Opens => {
            // Light falls out of it, again and again.
            let beat = (age * 0.45).fract();
            let x = place.left() + wide * (0.12 + 0.76 * beat);
            let lit = (beat * PI).sin() * 0.34 * much;
            let half = 26. + 30. * beat;
            quad(paint, [(pos2(x - half + 10., place.top()), glows(style.light, 0.)), (pos2(x + 10., place.top()), glows(style.light, lit)), (pos2(x - 10., place.bottom()), glows(style.light, lit)), (pos2(x - half - 10., place.bottom()), glows(style.light, 0.))]);
            quad(paint, [(pos2(x + 10., place.top()), glows(style.light, lit)), (pos2(x + half + 10., place.top()), glows(style.light, 0.)), (pos2(x + half - 10., place.bottom()), glows(style.light, 0.)), (pos2(x - 10., place.bottom()), glows(style.light, lit))]);
        }
        Life::Rushes => for n in 0..14u32 {
            let share = (age * (0.9 + dice(n * 5 + 1)) + dice(n * 5 + 2)).fract();
            let (x, y) = (place.right() + 30. - share * (wide + 60.), place.top() - 6. + dice(n * 5 + 3) * (high + 12.));
            let (long, lit) = (28. + 44. * dice(n * 5 + 4), (share * PI).sin() * 0.6 * much);
            quad(paint, [(pos2(x, y - 0.8), glows(style.light, lit)), (pos2(x + long, y - 0.8), glows(style.deep, 0.)), (pos2(x + long, y + 0.8), glows(style.deep, 0.)), (pos2(x, y + 0.8), glows(style.light, lit))]);
        },
        Life::Bubbles => for n in 0..16u32 {
            let share = (age * (0.35 + 0.4 * dice(n * 5 + 1)) + dice(n * 5 + 2)).fract();
            let x = place.left() + wide * (0.08 + 0.84 * dice(n * 5 + 3)) + (age * 3. + n as f32).sin() * 4.;
            let at = pos2(x, place.bottom() + 8. - share * (high + 30.));
            let lit = (share * PI).sin() * much;
            let size = 1.6 + 3.4 * dice(n * 5 + 4);
            paint.circle(at, size, glows(style.deep, 0.35 * lit), Stroke::new(1., glows(style.light, 0.9 * lit)));
        },
        Life::Police => {
            let beat = (age * 1.6).fract();
            for (x, colour, from) in [(place.left() + 0.1 * wide, rgb(255, 40, 50), 0.), (place.right() - 0.1 * wide, rgb(50, 110, 255), 0.5)] {
                let on = (beat + from).fract();
                // Each flashes twice, then it is the other one's turn.
                let lit = if on < 0.5 { (on * 4. * PI).sin().abs() } else { 0. };
                halo(paint, pos2(x, place.center().y), vec2(0.34 * wide, 1.5 * high), glows(colour, 0.75 * lit * much));
            }
        }
        Life::Rises => for n in 0..3 {
            let share = (age * 0.8 + n as f32 / 3.).fract();
            let at = pos2(place.right() - 32., place.bottom() - 6. - share * (high - 8.));
            let lit = (share * PI).sin() * much;
            paint.add(Shape::line(vec![at + vec2(-8., 5.), at + vec2(0., -3.), at + vec2(8., 5.)], Stroke::new(2.6, some(style.light, lit))));
        },
        Life::Sparks => for n in 0..12u32 {
            let share = (age * (0.5 + 0.5 * dice(n * 5 + 1)) + dice(n * 5 + 2)).fract();
            let turn = TAU * dice(n * 5 + 3);
            let out = vec2(turn.cos() * 0.5 * wide, turn.sin() * 0.5 * high) * (0.75 + 0.55 * share);
            let lit = (1. - share) * (share * 6.).min(1.) * much;
            halo(paint, place.center() + out, Vec2::splat(2. + 2.5 * dice(n * 5 + 4)), glows(style.light, lit));
        },
    }
}

/// A button, and what it does here. `down`: how far down the picture.
pub fn draw(ui: &Ui, button: &str, does: &str, down: f32, time: f64) {
    let (all, paint, style, age) = (ui.max_rect(), ui.painter(), style(does), age(does, time));
    let (comes, much) = (springs(age), smooth(age / 0.16));
    let says = Says { small: style.small, large: "", holds: false, down, light: style.light, deep: style.deep };
    let words = paint.layout_no_wrap(does.to_uppercase(), square(19.), Color32::WHITE);
    let small = paint.layout_no_wrap(style.small.to_owned(), square(9.5), Color32::WHITE);
    let long = if button.chars().count() > 1 { 34. } else { 19. };
    let inside = 2. * long + 16. + 34. + words.size().x.max(small.size().x) + if style.life == Life::Rises { 34. } else { 0. };
    let middle = pos2(all.center().x, all.top() + all.height() * down + (1. - comes) * 26.);
    let place = Rect::from_center_size(middle, vec2((inside + 96.) * comes, 50.));
    halo(paint, middle, vec2(0.62 * place.width(), 52.), glows(style.deep, 0.24 * much));
    band(paint, place, &says, age, much);
    lives(&paint.with_clip_rect(place.expand2(vec2(40., 16.)).intersect(paint.clip_rect())), place, &style, age, much);
    // A flash as it comes.
    let flash = (1. - age / 0.3).clamp(0., 1.);
    if flash > 0. {
        halo(paint, middle, vec2(0.6 * place.width(), 34.), glows(Color32::WHITE, 0.5 * flash * flash));
    }
    let at = pos2(middle.x - inside / 2. + long, middle.y);
    cap(paint, at, button, &says, 16., age, much);
    let sign = pos2(at.x + long + 24., middle.y + 1.);
    halo(paint, sign, Vec2::splat(22.), glows(style.deep, 0.55 * much));
    let beats = 1. + 0.07 * (age * 4.2).sin();
    paint.text(sign + vec2(1., 1.5), Align2::CENTER_CENTER, style.sign, icons(23. * beats), some(Color32::BLACK, 0.6 * much));
    paint.text(sign, Align2::CENTER_CENTER, style.sign, icons(23. * beats), some(style.light, much));
    let from = sign.x + 21.;
    paint.galley_with_override_text_color(pos2(from, middle.y - 18.), small, some(style.light, 0.95 * much));
    let line = pos2(from, middle.y - 4.5);
    paint.galley_with_override_text_color(line + vec2(1., 2.), words.clone(), some(Color32::BLACK, 0.7 * much));
    paint.galley_with_override_text_color(line, words, some(Color32::WHITE, much));
}

/// Several keys beside each other, each with a sign and what it does; `title` stands before them.
pub fn row(ui: &Ui, title: &str, keys: &[(&str, &str, &str)], down: f32, time: f64) {
    const LIGHT: Color32 = rgb(255, 208, 92);
    const DEEP: Color32 = rgb(222, 112, 14);
    let (all, paint) = (ui.max_rect(), ui.painter());
    let age = age(&format!("{title}{}", keys.iter().map(|key| key.2).collect::<String>()), time);
    let (comes, much) = (springs(age), smooth(age / 0.16));
    let says = Says { small: "", large: "", holds: false, down, light: LIGHT, deep: DEEP };
    let lay = |text: &str, font: FontId| paint.layout_no_wrap(text.to_owned(), font, Color32::WHITE);
    let all_of: Vec<_> = keys.iter().map(|(key, sign, does)| (lay(key, square(14.)), *sign, lay(does, square(14.)))).collect();
    let wide_of = |one: &(std::sync::Arc<egui::Galley>, &str, std::sync::Arc<egui::Galley>)| if one.0.text().is_empty() { 0. } else { (one.0.size().x + 16.).max(27.) + 9. } + if one.1.is_empty() { 0. } else { 23. } + one.2.size().x;
    const GAP: f32 = 24.;
    let name = lay(title, square(14.));
    let first = if title.is_empty() { 0. } else { name.size().x + 26. };
    let inside = first + all_of.iter().map(wide_of).sum::<f32>() + GAP * all_of.len().saturating_sub(1) as f32;
    let middle = pos2(all.center().x, all.top() + all.height() * down + (1. - comes) * 22.);
    let place = Rect::from_center_size(middle, vec2((inside + 110.) * comes, 44.));
    halo(paint, middle, vec2(0.6 * place.width(), 42.), glows(DEEP, 0.16 * much));
    band(paint, place, &says, age, much);
    let mut x = middle.x - inside / 2.;
    if !title.is_empty() {
        let tag = Rect::from_min_size(pos2(x - 8., middle.y - 11.), vec2(name.size().x + 16., 22.));
        quad(paint, [(tag.left_top() + vec2(5., 0.), some(LIGHT, much)), (tag.right_top() + vec2(5., 0.), some(LIGHT, much)), (tag.right_bottom() - vec2(5., 0.), some(DEEP, much)), (tag.left_bottom() - vec2(5., 0.), some(DEEP, much))]);
        paint.galley_with_override_text_color(pos2(x, middle.y - name.size().y / 2.), name, some(rgb(26, 12, 0), much));
        x += first;
    }
    for (n, one) in all_of.iter().enumerate() {
        // One after the other.
        let much = much * smooth((age - 0.05 * n as f32) / 0.18);
        let mut at = x;
        if !one.0.text().is_empty() {
            let cap = Rect::from_min_size(pos2(at, middle.y - 13.), vec2((one.0.size().x + 16.).max(27.), 26.));
            paint.rect_filled(cap.translate(vec2(0., 3.)), 6., some(DEEP.lerp_to_gamma(Color32::BLACK, 0.6), much));
            paint.rect_filled(cap, 6., some(rgb(16, 26, 46), much));
            paint.rect_stroke(cap, 6., Stroke::new(1.5, some(LIGHT, 0.9 * much)), StrokeKind::Inside);
            paint.galley_with_override_text_color(cap.center() - one.0.size() / 2., one.0.clone(), some(Color32::WHITE, much));
            at = cap.right() + 9.;
        }
        if !one.1.is_empty() {
            paint.text(pos2(at + 8., middle.y), Align2::CENTER_CENTER, one.1, icons(17.), some(LIGHT, much));
            at += 23.;
        }
        paint.galley_with_override_text_color(pos2(at + 1., middle.y - one.2.size().y / 2. + 1.5), one.2.clone(), some(Color32::BLACK, 0.7 * much));
        paint.galley_with_override_text_color(pos2(at, middle.y - one.2.size().y / 2.), one.2.clone(), some(Color32::WHITE, much));
        x += wide_of(one) + GAP;
    }
}

/// The same out of one line of text: "E  Put It Here     X  Stop".
pub fn line(ui: &Ui, title: &str, text: &str, down: f32, time: f64) {
    row(ui, title, &keys_of(text), down, time);
}

fn keys_of(text: &str) -> Vec<(&str, &str, &str)> {
    // Two spaces are between a key and what it does, and more of them before the next.
    text.split("     ").map(str::trim).filter(|part| !part.is_empty()).map(|part| part.split_once("  ").map_or(("", "", part), |(key, does)| (key, "", does.trim()))).collect()
}

/// A sign in the world: what is behind a door.
pub fn sign(paint: &Painter, on: Pos2, text: &str, light: Color32, sale: bool, fade: f32, time: f64) {
    let mut lines = text.split('\n');
    let (name, more) = (lines.next().unwrap_or_default(), lines.next());
    let name = paint.layout_no_wrap(name.to_owned(), square(15.), Color32::WHITE);
    let more = more.map(|more| paint.layout_no_wrap(more.to_owned(), square(10.5), Color32::WHITE));
    let size = vec2(name.size().x.max(more.as_ref().map_or(0., |more| more.size().x)) + 50., if more.is_some() { 42. } else { 28. });
    let on = on + vec2(0., 2. * (time as f32 * 1.8 + on.x * 0.01).sin());
    let (place, lean) = (Rect::from_center_size(on, size), 6.);
    halo(paint, on, vec2(0.7 * size.x, size.y), glows(light, 0.16 * fade));
    let corners = [place.left_top() + vec2(lean, 0.), place.right_top() + vec2(lean, 0.), place.right_bottom() - vec2(lean, 0.), place.left_bottom() - vec2(lean, 0.)];
    quad(paint, [(corners[0], some(rgb(10, 24, 44), 0.86 * fade)), (corners[1], some(rgb(10, 24, 44), 0.86 * fade)), (corners[2], some(rgb(3, 8, 18), 0.90 * fade)), (corners[3], some(rgb(3, 8, 18), 0.90 * fade))]);
    paint.line_segment([corners[3], corners[2]], Stroke::new(2.2, some(light, 0.95 * fade)));
    paint.line_segment([corners[0], corners[1]], Stroke::new(1., some(light, 0.35 * fade)));
    // An arrow under it points to the door.
    let tip = pos2(on.x - lean, place.bottom() + 8. + 1.5 * (time as f32 * 3.).sin());
    paint.add(Shape::convex_polygon(vec![tip, tip + vec2(-6., -6.), tip + vec2(6., -6.)], some(light, 0.95 * fade), Stroke::NONE));
    let from = place.left() + 34.;
    let high = if more.is_some() { on.y - 9. } else { on.y };
    paint.text(pos2(place.left() + 19., on.y), Align2::CENTER_CENTER, if sale { icon::MONEY } else { icon::HOME }, icons(17.), some(light, fade));
    paint.galley_with_override_text_color(pos2(from, high - name.size().y / 2.), name, some(Color32::WHITE, fade));
    if let Some(more) = more {
        let beats = 0.72 + 0.28 * (time as f32 * 4.).sin();
        paint.galley_with_override_text_color(pos2(from, on.y + 10. - more.size().y / 2.), more, some(light, beats * fade));
    }
}

/// Where a grappling hook would go: four corners that close around it once it reaches.
pub fn aim(paint: &Painter, at: Pos2, reach: bool, time: f64) {
    let (light, time) = (rgb(120, 230, 255), time as f32);
    if !reach {
        paint.circle_filled(at, 1.8, Color32::from_white_alpha(110));
        paint.circle_stroke(at, 7., Stroke::new(1.2, Color32::from_white_alpha(70)));
        return;
    }
    let (turn, far) = (time * 0.9, 13. + 1.8 * (time * 6.).sin());
    halo(paint, at, Vec2::splat(26.), glows(light, 0.28));
    paint.circle_filled(at, 2.2, Color32::WHITE);
    for n in 0..4 {
        let arc = |from: f32, to: f32| (0..=6).map(|m| at + Vec2::angled(turn + PI / 2. * n as f32 + from + (to - from) * m as f32 / 6.) * far).collect::<Vec<_>>();
        paint.add(Shape::line(arc(-0.38, 0.38), Stroke::new(5., glows(light, 0.25))));
        paint.add(Shape::line(arc(-0.38, 0.38), Stroke::new(2., light)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_has_its_keys_and_every_prompt_its_own_look() {
        assert_eq!(keys_of("E  Put It Here     R / T  Turn     X  Stop"), [("E", "", "Put It Here"), ("R / T", "", "Turn"), ("X", "", "Stop")]);
        assert_eq!(keys_of("Look at something you placed     X  Done"), [("", "", "Look at something you placed"), ("X", "", "Done")]);
        for (does, life) in [("Arrest", Life::Police), ("Dive", Life::Bubbles), ("Drive the Sports Car", Life::Rushes), ("Enter Gotham Bank", Life::Opens), ("Leave", Life::Opens)] {
            assert_eq!(style(does).life, life, "{does}");
        }
    }

    #[test]
    fn it_begins_again_after_a_while() {
        assert!(age("Dive", 10.) == 0. && age("Dive", 10.3) > 0.2 && age("Open", 10.4) == 0. && age("Dive", 10.5) > 0.4 && age("Open", 12.) == 0.);
        assert!(springs(0.) < 0.01 && springs(0.25) > 1. && (springs(9.) - 1.).abs() < 1e-4);
    }
}
