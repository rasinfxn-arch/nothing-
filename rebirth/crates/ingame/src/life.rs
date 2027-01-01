//! What goes on in the city, over the game's picture: the crime the police scanner called out, where it is and how far, and a line
//! about what just happened. The server makes all of it up (`patrol.rs`); here it is only shown.
use crate::fight::{self, ALARM, CHARGE, GOLD};
use crate::hud;
use crate::shade::Camera;
use egui::epaint::Mesh;
use egui::{pos2, vec2, Align2, Color32, Pos2, Rect, Shape, Stroke, Ui};
use look::*;
use serde_json::Value;
use std::sync::Mutex;

#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub title: String,
    /// In the game's units.
    pub at: [f32; 3],
    /// How many of them still stand. None are there before the hero comes.
    pub left: u64,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Life {
    pub call: Option<Call>,
    pub note: Option<String>,
    /// Somebody lies here who can be arrested.
    pub arrest: bool,
    /// Villains out in the open: name, where, and how healthy while it fights.
    pub bosses: Vec<(String, [f32; 3], Option<f32>)>,
    /// A blow that is about to land.
    pub danger: Option<Danger>,
    /// Who has just been met: its name and its tier.
    pub banner: Option<(String, String)>,
    /// The city that is at stake, and how much of it still stands.
    pub city: Option<(String, f32)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Danger {
    pub at: [f32; 3],
    /// How far it reaches.
    pub reach: f32,
    /// When it lands, in the layer's milliseconds, and how long that takes in all.
    pub lands: u64,
    pub takes: f32,
    /// It can be stopped.
    pub charge: bool,
    pub says: String,
    pub goes: Goes,
}

/// What of the ring around it is in danger. Ways are in radians.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Goes {
    #[default]
    Everywhere,
    /// That way, and so much to either side.
    Cone(f32, f32),
    /// That way, and so far to either side, in the game's units.
    Line(f32, f32),
}

static LIFE: Mutex<Option<(Life, u64)>> = Mutex::new(None);

/// The last blow that landed: where, how far it reached, and when.
static LANDED: Mutex<Option<([f32; 3], f32, Goes, u64)>> = Mutex::new(None);
/// So many milliseconds it is seen.
const SHOWS: u64 = 450;

fn landed() -> Option<([f32; 3], f32, Goes, f32)> {
    let (at, reach, goes, when) = (*LANDED.lock().ok()?)?;
    let gone = crate::inside::now() - when;
    (gone < SHOWS).then_some((at, reach, goes, gone as f32 / SHOWS as f32))
}

fn read(said: &Value) -> Option<Life> {
    said.is_object().then(|| {
        let place = |at: &Value| -> Option<[f32; 3]> { at.as_array()?.iter().filter_map(Value::as_f64).map(|part| part as f32 * 100.).collect::<Vec<_>>().try_into().ok() };
        let bosses = said["bosses"].as_array().into_iter().flatten().filter_map(|one| Some((one[0].as_str()?.to_owned(), place(&one[1])?, one[2].as_f64().map(|share| share as f32)))).collect();
        let call = said["call"].as_array().and_then(|call| {
            Some(Call { title: call.first()?.as_str()?.to_owned(), at: place(call.get(1)?)?, left: call.get(2).and_then(Value::as_u64).unwrap_or(0) })
        });
        let danger = said["danger"].as_array().and_then(|one| {
            let goes = match (one.get(6).and_then(|goes| goes[0].as_str()), one.get(6).and_then(|goes| Some((goes[1].as_f64()? as f32, goes[2].as_f64()? as f32)))) {
                (Some("cone"), Some((way, half))) => Goes::Cone(way, half),
                (Some("line"), Some((way, half))) => Goes::Line(way, half * 100.),
                _ => Goes::Everywhere,
            };
            let lands = crate::inside::now() + (one.get(2)?.as_f64()? * 1000.) as u64;
            Some(Danger { at: place(one.first()?)?, reach: one.get(1)?.as_f64()? as f32 * 100., lands, takes: one.get(3)?.as_f64()? as f32, charge: one.get(4)?.as_bool()?, says: one.get(5)?.as_str()?.to_owned(), goes })
        });
        let banner = said["banner"].as_array().and_then(|one| Some((one.first()?.as_str()?.to_owned(), one.get(1)?.as_str()?.to_owned())));
        let city = said["city"].as_array().and_then(|one| Some((one.first()?.as_str()?.to_owned(), one.get(1)?.as_f64()? as f32)));
        Life { city, banner, danger, call, note: said["note"].as_str().map(str::to_owned), arrest: said["arrest"].as_bool().unwrap_or(false), bosses }
    })
}

/// What the server said, ten times a second; nothing while nothing goes on.
pub fn told(said: &Value) {
    static THUDS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    if let Some(thuds) = said["thuds"].as_u64() {
        if THUDS.swap(thuds, std::sync::atomic::Ordering::Relaxed) < thuds {
            crate::rush::thud();
        }
    }
    crate::weather::storms(said["storm"].as_bool().unwrap_or(false));
    crate::weather::gale(said["doom"][1].as_f64().unwrap_or(0.) as f32);
    crate::doom::told(&said["doom"]);
    crate::sprites::told(said);
    crate::unstick::told(&said["past"]);
    if let Ok((number, wall, out)) = serde_json::from_value(said["pierce"].clone()) {
        crate::smash::answer(number, wall, out);
    }
    if let Ok((number, to, up, seconds)) = serde_json::from_value(said["toss"].clone()) {
        crate::toss::told(number, to, up, seconds);
    }
    if let Ok(mut life) = LIFE.lock() {
        let new = read(said);
        // Where a blow just landed the ground still shows it for a moment.
        let was = life.as_ref().and_then(|life| life.0.danger.clone());
        if let (Some(was), Ok(mut landed)) = (was, LANDED.lock()) {
            let same = |danger: &Danger| danger.at == was.at;
            if !new.as_ref().and_then(|life| life.danger.as_ref()).is_some_and(same) && was.lands < crate::inside::now() + 250 {
                *landed = Some((was.at, was.reach, was.goes, crate::inside::now()));
            }
        }
        *life = new.map(|life| (life, crate::inside::now()));
    }
}

/// Whether there is anything to draw.
pub fn shows(life: &Life) -> bool {
    life.call.is_some() || life.note.is_some() || !life.bosses.is_empty() || life.danger.is_some() || life.banner.is_some()
}

/// None: nothing goes on, or the server is gone.
pub fn now() -> Option<Life> {
    LIFE.lock().ok()?.as_ref().filter(|life| crate::inside::now() - life.1 < 3000).map(|life| life.0.clone())
}

pub fn arrests() -> bool {
    now().is_some_and(|life| life.arrest)
}

/// Where a place of the world is in the picture, and whether it can be seen there: otherwise it is the way to it, at the edge.
pub fn spot(camera: &Camera, at: [f32; 3], picture: Rect) -> (Pos2, bool) {
    let way: [f32; 3] = std::array::from_fn(|n| at[n] - camera.at[n]);
    let along = |axis: [f32; 3]| (0..3).map(|n| way[n] * axis[n]).sum::<f32>();
    let far = along(camera.ahead);
    let (mut x, mut y) = (along(camera.right) * camera.lens[0] / far.abs().max(1.), along(camera.up) * camera.lens[1] / far.abs().max(1.));
    let seen = far > 1. && x.abs() < 0.92 && (-0.7..0.8).contains(&y);
    if !seen {
        if far <= 1. {
            // Behind: to the side it is nearer to, and low.
            (x, y) = (if x >= 0. { x.max(1.) } else { x.min(-1.) }, y.min(0.) - 0.2);
        }
        let much = (x.abs() / 0.92).max(if y > 0. { y / 0.8 } else { -y / 0.7 }).max(1.);
        (x, y) = (x / much, y / much);
    }
    (pos2(picture.center().x + x * picture.width() / 2., picture.center().y - y * picture.height() / 2.), seen)
}

/// A place on the ground in the picture. None: it is behind the camera.
fn seen(camera: &Camera, at: [f32; 3], picture: Rect) -> Option<Pos2> {
    let way: [f32; 3] = std::array::from_fn(|n| at[n] - camera.at[n]);
    let along = |axis: [f32; 3]| (0..3).map(|n| way[n] * axis[n]).sum::<f32>();
    let far = along(camera.ahead);
    (far > 40.).then(|| pos2(picture.center().x + along(camera.right) * camera.lens[0] / far * picture.width() / 2., picture.center().y - along(camera.up) * camera.lens[1] / far * picture.height() / 2.))
}

/// A strip on the ground that way, filled up to `full` of its length.
#[allow(clippy::too_many_arguments)]
fn strip(ui: &Ui, camera: &Camera, at: [f32; 3], reach: f32, (way, half): (f32, f32), full: f32, line: Stroke, fill: Color32) {
    const PARTS: usize = 24;
    let (paint, all, (s, c)) = (ui.painter(), ui.max_rect(), way.sin_cos());
    // So far along it, and that far to the left.
    let place = |along: f32, aside: f32| seen(camera, [at[0] + c * along - s * aside, at[1] + s * along + c * aside, at[2] + 6.], all);
    for n in 0..PARTS {
        let (from, to) = (reach * n as f32 / PARTS as f32, reach * (n + 1) as f32 / PARTS as f32);
        let corners = [place(from, -half), place(from, half), place(to, half), place(to, -half)];
        if let [Some(a), Some(b), Some(c), Some(d)] = corners {
            if to <= reach * full + 1. {
                paint.add(Shape::convex_polygon(vec![a, b, c, d], fill, Stroke::NONE));
            }
            paint.line_segment([a, d], line);
            paint.line_segment([b, c], line);
            if n == 0 {
                paint.line_segment([a, b], line);
            }
            // Arrows along it: there it goes.
            if n % 4 == 2 {
                if let Some(tip) = place(to, 0.) {
                    paint.line_segment([a.lerp(b, 0.25), tip], line);
                    paint.line_segment([a.lerp(b, 0.75), tip], line);
                }
            }
            if n + 1 == PARTS {
                paint.line_segment([c, d], line);
            }
        }
    }
}

/// What is in danger on the ground, and all of it filled up to `full` of the way out.
#[allow(clippy::too_many_arguments)]
fn ring(ui: &Ui, camera: &Camera, at: [f32; 3], reach: f32, goes: Goes, full: f32, line: Stroke, fill: Color32) {
    const SIDES: usize = 56;
    let (paint, all) = (ui.painter(), ui.max_rect());
    let (from, wide) = match goes {
        Goes::Line(way, half) => return strip(ui, camera, at, reach, (way, half), full, line, fill),
        Goes::Cone(way, half) => (way - half, 2. * half),
        Goes::Everywhere => (0., std::f32::consts::TAU),
    };
    if let Goes::Cone(..) = goes {
        let place = |turn: f32, much: f32| seen(camera, [at[0] + turn.cos() * reach * much, at[1] + turn.sin() * reach * much, at[2] + 6.], all);
        for turn in [from, from + wide] {
            for n in 0..12 {
                if let (Some(a), Some(b)) = (place(turn, n as f32 / 12.), place(turn, (n + 1) as f32 / 12.)) {
                    paint.line_segment([a, b], line);
                }
            }
        }
    }
    let around = |reach: f32| -> Vec<Option<Pos2>> {
        (0..=SIDES).map(|n| {
            let (s, c) = (from + n as f32 * wide / SIDES as f32).sin_cos();
            seen(camera, [at[0] + c * reach, at[1] + s * reach, at[2] + 6.], all)
        }).collect()
    };
    if let (Some(middle), true) = (seen(camera, [at[0], at[1], at[2] + 6.], all), full > 0.01) {
        let faint = |share: f32| fight::faint(fill, share);
        let mut glow = Mesh::default();
        for (pair, inner) in around(reach * full).windows(2).zip(around(reach * full * 0.55).windows(2)) {
            if let ([Some(a), Some(b)], [Some(c), Some(d)]) = (pair, inner) {
                let from = glow.vertices.len() as u32;
                for (at, share) in [(middle, 0.12), (*c, 0.4), (*d, 0.4), (*a, 1.), (*b, 1.)] {
                    glow.colored_vertex(at, faint(share));
                }
                for [a, b, c] in [[0, 1, 2], [1, 3, 4], [1, 4, 2]] {
                    glow.add_triangle(from + a, from + b, from + c);
                }
            }
        }
        paint.add(Shape::mesh(glow));
    }
    let edge = around(reach);
    for (thick, share) in [(line.width * 2.6, 0.22), (line.width * 0.6, 1.)] {
        for some in edge.split(Option::is_none).filter(|some| some.len() > 1) {
            paint.add(Shape::line(some.iter().flatten().copied().collect(), Stroke::new(thick, fight::faint(line.color, share))));
        }
    }
}

pub fn draw(ui: &Ui, life: &Life, hero: Option<[f32; 3]>, camera: &Camera) {
    let all = ui.max_rect();
    if let Some((at, reach, goes, gone)) = landed() {
        let faint = |much: f32| (much * (1. - gone)) as u8;
        ring(ui, camera, at, reach * (1. + 0.35 * gone), goes, 1., Stroke::new(9.0 * (1.0 - gone) + 1.0, Color32::from_rgba_unmultiplied(255, 214, 150, faint(255.))), Color32::from_rgba_unmultiplied(255, 120, 40, faint(120.)));
    }
    if let Some(danger) = &life.danger {
        let left = danger.lands.saturating_sub(crate::inside::now()) as f32 / 1000.;
        let full = (1. - left / danger.takes.max(0.1)).clamp(0., 1.);
        let colour = if danger.charge { CHARGE } else { ALARM };
        ring(ui, camera, danger.at, danger.reach, danger.goes, if danger.charge { 0. } else { full }, Stroke::new(4.0, colour), Color32::from_rgba_unmultiplied(255, 50, 30, 74));
        // Whoever is the boss knows what it does.
        if crate::form::now().is_none_or(|form| form.good) {
            fight::warning(ui, danger, left, full);
        }
    }
    let mark = |place: [f32; 3], high: f32, name: &str, colour: Color32| {
        // Over their heads.
        let (at, seen) = spot(camera, [place[0], place[1], place[2] + high], all);
        let far = hero.map_or(String::new(), |hero| format!("{:.0} m", (0..3).map(|n| (hero[n] - place[n]).powi(2)).sum::<f32>().sqrt() / 100.));
        fight::diamond(ui, at, if seen { 8.0 } else { 10.5 }, colour, Stroke::new(1.5, Color32::from_rgba_unmultiplied(14, 10, 12, 230)));
        fight::diamond(ui, at, 3.0, Color32::from_rgba_unmultiplied(14, 10, 12, 220), Stroke::NONE);
        let half = 20.0 + 4.6 * name.chars().count() as f32;
        let below = pos2(at.x.clamp(all.left() + half, all.right() - half), at.y + 20.0);
        if name.is_empty() {
            fight::spaced(ui, below, Align2::CENTER_CENTER, &far, square(10.0), 0.8, Color32::WHITE);
        } else {
            let who = fight::spaced(ui, below, Align2::CENTER_CENTER, &name.to_uppercase(), tall(17.0), 1.4, Color32::WHITE);
            fight::spaced(ui, who.center_bottom() + vec2(0.0, 5.0), Align2::CENTER_CENTER, &far, square(8.5), 0.8, colour);
        }
    };
    for (name, at, share) in &life.bosses {
        match share {
            // While it fights its health is at the top, for all to see.
            Some(share) => fight::health(ui, name, *share, life.city.as_ref().map(|(city, stands)| (city.as_str(), *stands))),
            None => mark(*at, 260., name.rsplit_once("  ").map_or(name.as_str(), |name| name.0), GOLD),
        }
    }
    if let Some(call) = &life.call {
        mark(call.at, 230., "", ALARM);
        // Below a boss, if one fights.
        let down = if life.bosses.iter().any(|boss| boss.2.is_some()) { 158.0 } else { 34.0 };
        fight::chip(ui, pos2(all.center().x, all.top() + down), icon::SIREN, &call.title.to_uppercase(), &if call.left > 0 { format!("{} LEFT", call.left) } else { String::new() }, ALARM);
    }
    if let Some((name, below)) = &life.banner {
        fight::banner(ui, name, below);
    }
    if let Some(note) = &life.note {
        hud::toast(ui, icon::BELL, note);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn it_reads_what_the_server_says() {
        let life = read(&json!({"call": ["Store robbery", [1.0, -2.0, 3.5], 4], "arrest": true, "note": "Hello", "bosses": [["Bane", [1.0, 1.0, 0.0], 0.5], ["Metallo", [2.0, 0.0, 0.0], null]]})).unwrap();
        assert_eq!(life, Life { call: Some(Call { title: "Store robbery".into(), at: [100., -200., 350.], left: 4 }), note: Some("Hello".into()), arrest: true, bosses: vec![("Bane".into(), [100., 100., 0.], Some(0.5)), ("Metallo".into(), [200., 0., 0.], None)], danger: None, banner: None, city: None });
        assert_eq!(read(&json!({"call": null, "arrest": false, "note": null})), Some(Life::default()));
        assert_eq!(read(&Value::Null), None);
        let danger = read(&json!({"danger": [[1.0, 2.0, 0.0], 8.0, 1.5, 2.2, false, "MOVE!"]})).unwrap().danger.unwrap();
        let goes = |goes: Value| read(&json!({"danger": [[1.0, 2.0, 0.0], 8.0, 1.5, 2.2, false, "MOVE!", goes]})).unwrap().danger.unwrap().goes;
        assert_eq!((goes(Value::Null), goes(json!(["cone", 1.5, 0.5])), goes(json!(["line", -1.0, 3.0]))), (Goes::Everywhere, Goes::Cone(1.5, 0.5), Goes::Line(-1., 300.)));
        assert!(danger.reach == 800. && danger.at == [100., 200., 0.] && danger.lands > crate::inside::now() + 1000 && !danger.charge);
    }

    #[test]
    fn a_crime_is_marked_where_it_is_or_at_the_edge() {
        let (camera, picture) = (Camera::USUAL, Rect::from_min_size(Pos2::ZERO, vec2(1600., 900.)));
        // Straight ahead, to the right, far to the right, and behind to the left.
        assert_eq!(spot(&camera, [0., 5000., 0.], picture), (pos2(800., 450.), true));
        let right = spot(&camera, [1000., 5000., 0.], picture);
        assert!(right.1 && right.0.x > 900.);
        let edge = spot(&camera, [9000., 100., 0.], picture);
        assert!(!edge.1 && (edge.0.x - (800. + 0.92 * 800.)).abs() < 1.);
        let behind = spot(&camera, [-300., -5000., 0.], picture);
        assert!(!behind.1 && behind.0.x < 100. && behind.0.y > 450. && picture.contains(behind.0));
    }
}
