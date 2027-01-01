//! Work the hero took on (the server's `jobs`): where to go, as a light over the place or a ring in the sky, on the map, and as a card
//! under it that says what to do and how much time is left.
use crate::hud::{self, words};
use crate::inside::now;
use crate::life::spot;
use crate::shade::Camera;
use egui::epaint::Mesh;
use egui::{pos2, vec2, Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, StrokeKind, Ui};
use look::*;
use serde_json::Value;
use std::sync::Mutex;

/// Something of a job on the map.
pub struct Mark {
    pub at: [f32; 3],
    pub sign: &'static str,
    pub colour: Color32,
}

#[derive(Clone, Debug, PartialEq)]
struct Work {
    name: String,
    what: String,
    /// In the game's units; and the ring after this one.
    at: [f32; 3],
    ring: bool,
    after: Option<[f32; 3]>,
    clock: Option<f32>,
}

/// The job, a line about it, and when that was heard.
static NOW: Mutex<Option<(Option<Work>, Option<String>, u64)>> = Mutex::new(None);
const COLOUR: Color32 = Color32::from_rgb(255, 186, 64);
/// As wide as the server's rings, in the game's units.
const RING: f32 = 1100.;
/// How high the light over a place is at most.
const HIGH: f32 = 4200.;

fn read(said: &Value) -> Option<Work> {
    let place = |at: &Value| -> Option<[f32; 3]> { at.as_array()?.iter().filter_map(Value::as_f64).map(|part| part as f32 * 100.).collect::<Vec<_>>().try_into().ok() };
    Some(Work { name: said[0].as_str()?.to_owned(), what: said[1].as_str()?.to_owned(), at: place(&said[2])?, ring: said[3].as_bool()?, after: place(&said[4]), clock: said[5].as_f64().map(|left| left as f32) })
}

pub fn told(said: &Value) {
    if let Ok(mut work) = NOW.lock() {
        *work = said.is_object().then(|| (read(&said["job"]), said["note"].as_str().map(str::to_owned), now()));
    }
}

fn work() -> Option<(Option<Work>, Option<String>)> {
    NOW.lock().ok()?.as_ref().filter(|work| now() - work.2 < 2500).map(|work| (work.0.clone(), work.1.clone()))
}

/// What the hero works as, if it does.
pub fn name() -> Option<String> {
    work()?.0.map(|work| work.name)
}

pub fn marks() -> Vec<Mark> {
    let Some((Some(work), _)) = work() else { return Vec::new() };
    let sign = match work.name.as_str() {
        "Courier" => icon::PACKAGE,
        "First Responder" => icon::AID,
        _ => icon::FLAG,
    };
    vec![Mark { at: work.at, sign, colour: COLOUR }]
}

/// A place in the picture. None: it is behind the camera.
fn seen(camera: &Camera, at: [f32; 3], picture: Rect) -> Option<Pos2> {
    let way: [f32; 3] = std::array::from_fn(|n| at[n] - camera.at[n]);
    let along = |axis: [f32; 3]| (0..3).map(|n| way[n] * axis[n]).sum::<f32>();
    let far = along(camera.ahead);
    (far > 40.).then(|| pos2(picture.center().x + along(camera.right) * camera.lens[0] / far * picture.width() / 2., picture.center().y - along(camera.up) * camera.lens[1] / far * picture.height() / 2.))
}

/// A ring that stands in the sky across the way to it.
fn ring(ui: &Ui, camera: &Camera, at: [f32; 3], from: [f32; 3], colour: Color32, thick: f32) {
    const SIDES: usize = 40;
    let way = [at[0] - from[0], at[1] - from[1]];
    let long = way[0].hypot(way[1]).max(1.);
    let side = [-way[1] / long, way[0] / long];
    let dots: Vec<Option<Pos2>> = (0..=SIDES).map(|n| {
        let (s, c) = (n as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
        seen(camera, [at[0] + side[0] * c * RING, at[1] + side[1] * c * RING, at[2] + s * RING], ui.max_rect())
    }).collect();
    for (wide, much) in [(thick * 4.0, 0.16), (thick * 2.2, 0.3), (thick, 1.0)] {
        for two in dots.windows(2) {
            if let [Some(a), Some(b)] = two {
                ui.painter().line_segment([*a, *b], Stroke::new(wide, colour.gamma_multiply(much)));
            }
        }
    }
}

/// A light that stands on a place, up into the sky, no higher than that. One that is higher than usual is as wide from far away as from near.
pub fn light(ui: &Ui, camera: &Camera, at: [f32; 3], colour: Color32, highest: f32) {
    let all = ui.max_rect();
    let away = (at[0] - camera.at[0]).hypot(at[1] - camera.at[1]);
    let wide = if highest > HIGH { (away / 7000.).max(1.) } else { 1. };
    let ground: Vec<Option<Pos2>> = (0..=32).map(|n| {
        let (s, c) = (n as f32 / 32. * std::f32::consts::TAU).sin_cos();
        seen(camera, [at[0] + c * 260., at[1] + s * 260., at[2] + 12.], all)
    }).collect();
    for two in ground.windows(2) {
        if let [Some(a), Some(b)] = two {
            ui.painter().line_segment([*a, *b], Stroke::new(3.0, colour));
        }
    }
    let foot = |aside: f32, up: f32| seen(camera, [at[0] + camera.right[0] * aside, at[1] + camera.right[1] * aside, at[2] + up], all);
    // Brightest in its middle and near the ground, and nothing at its sides.
    // From close up its upper end is behind the camera: then it is as high as there is room.
    let top = (away * 1.1).clamp(420., highest);
    let high = [(0., 0.5), (top * 0.3, 0.26), (top, 0.)];
    const WIDE: [(f32, f32); 5] = [(-170., 0.), (-60., 0.45), (0., 1.), (60., 0.45), (170., 0.)];
    let dots: Option<Vec<(Pos2, f32)>> = high.iter().flat_map(|(up, much)| WIDE.iter().map(move |(aside, share)| (*aside, *up, much * share))).map(|(aside, up, much)| Some((foot(aside * wide, up)?, much))).collect();
    if let Some(dots) = dots {
        let mut mesh = Mesh::default();
        dots.iter().for_each(|(at, much)| mesh.colored_vertex(*at, colour.gamma_multiply(*much)));
        for (row, n) in (0..high.len() as u32 - 1).flat_map(|row| (0..WIDE.len() as u32 - 1).map(move |n| (row, n))) {
            let a = row * WIDE.len() as u32 + n;
            let above = a + WIDE.len() as u32;
            mesh.add_triangle(a, a + 1, above + 1);
            mesh.add_triangle(a, above + 1, above);
        }
        ui.painter().add(Shape::mesh(mesh));
    }
}

/// Over the game: where to go, and the card at the right edge.
pub fn draw(ui: &Ui, camera: &Camera, hero: Option<[f32; 3]>) {
    let Some((work, note)) = work() else { return };
    if let Some(note) = &note {
        hud::toast(ui, icon::WORK, note);
    }
    let (Some(work), Some(hero)) = (work, hero) else { return };
    let (all, paint) = (ui.max_rect(), ui.painter());
    if work.ring {
        if let Some(after) = work.after {
            ring(ui, camera, after, work.at, Color32::from_rgb(120, 190, 255).gamma_multiply(0.5), 2.0);
        }
        ring(ui, camera, work.at, hero, COLOUR, 5.0);
    } else {
        light(ui, camera, work.at, COLOUR, HIGH);
    }
    let far = (0..3).map(|n| (hero[n] - work.at[n]).powi(2)).sum::<f32>().sqrt() / 100.;
    let (at, _) = spot(camera, [work.at[0], work.at[1], work.at[2] + if work.ring { 0. } else { 230. }], all);
    paint.circle(at, 13.0, Color32::from_rgba_unmultiplied(6, 14, 26, 220), Stroke::new(1.6, COLOUR));
    paint.text(at, Align2::CENTER_CENTER, marks().first().map_or(icon::FLAG, |mark| mark.sign), icons(15.0), COLOUR);
    words(ui, at + vec2(0.0, 22.0), Align2::CENTER_CENTER, &format!("{far:.0} m"), square(12.0), TEXT);
    // The card.
    let place = Rect::from_min_size(pos2(all.right() - 14.0 - 194.0, all.top() + 288.0), vec2(194.0, 58.0));
    paint.rect_filled(place, 9.0, Color32::from_rgba_unmultiplied(6, 14, 26, 205));
    paint.rect_stroke(place, 9.0, Stroke::new(1.0, COLOUR.gamma_multiply(0.5)), StrokeKind::Inside);
    paint.rect_filled(Rect::from_min_size(place.min, vec2(4.0, place.height())), 2.0, COLOUR);
    words(ui, place.min + vec2(14.0, 14.0), Align2::LEFT_CENTER, &work.name.to_uppercase(), square(12.0), COLOUR);
    words(ui, place.min + vec2(14.0, 31.0), Align2::LEFT_CENTER, &work.what, FontId::proportional(12.5), TEXT);
    words(ui, place.min + vec2(14.0, 47.0), Align2::LEFT_CENTER, &format!("{far:.0} m away"), FontId::proportional(11.0), SOFT);
    if let Some(clock) = work.clock {
        let low = !work.ring && clock < 10.;
        words(ui, pos2(place.right() - 10.0, place.top() + 14.0), Align2::RIGHT_CENTER, &format!("{clock:.1} s"), square(13.0), if low { hud::REDS[0] } else { TEXT });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_knows_where_to_go() {
        let work = read(&serde_json::json!(["Sky Race", "Ring 2 of 10", [1., 2., 3.], true, [4., 5., 6.], 12.5])).unwrap();
        assert_eq!((work.at, work.after, work.clock, work.ring), ([100., 200., 300.], Some([400., 500., 600.]), Some(12.5), true));
        assert!(read(&Value::Null).is_none());
        told(&serde_json::json!({"job": ["Courier", "Pick up the parcel", [1., 2., 3.], false, null, null], "note": "New order"}));
        assert_eq!((name().as_deref(), marks()[0].sign), (Some("Courier"), icon::PACKAGE));
        told(&Value::Null);
        assert!(marks().is_empty());
    }
}
