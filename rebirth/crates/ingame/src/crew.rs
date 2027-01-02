//! Where the friends are, at all times: under the hero's own health who plays along and how they are, over each of them a mark that is
//! seen through walls and stays at the picture's edge when it is elsewhere, a dot on the game's own small map, and a page of the
//! developer menu with the city from above. Everybody on this server belongs to the crew.
use crate::life::spot;
use crate::peers::Friend;
use crate::shade::Camera;
use crate::waypoint::{self, Way, What};
use egui::{pos2, vec2, Align2, Color32, ColorImage, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui};
use look::*;
use serde_json::Value;

/// Each of them has a colour of its own, everywhere.
const COLOURS: [Color32; 7] = [Color32::from_rgb(64, 224, 208), Color32::from_rgb(255, 170, 60), Color32::from_rgb(172, 232, 70), Color32::from_rgb(255, 120, 190), Color32::from_rgb(120, 170, 255), Color32::from_rgb(250, 235, 90), Color32::from_rgb(196, 140, 255)];
/// Nearer than that, in meters, the game's own name over its head will do.
const CLOSE: f32 = 22.;
/// The game's small map: how far its middle is from the picture's right and upper edge and how big it is, all as shares of the
/// picture's height; and how many meters it shows from the middle to the edge. North is x, east is y.
const SMALL: (f32, f32, f32, f32) = (0.1328, 0.1142, 0.0880, 99.4);

pub fn colour(who: u64) -> Color32 {
    COLOURS[(who.max(1) - 1) as usize % COLOURS.len()]
}

fn meters(from: [f32; 3], to: [f32; 3]) -> f32 {
    (0..3).map(|n| (from[n] - to[n]).powi(2)).sum::<f32>().sqrt() / 100.
}

fn far(meters: f32) -> String {
    if meters < 1000. { format!("{meters:.0} m") } else { format!("{:.1} km", meters / 1000.) }
}

/// Where somebody is on the game's small map, from its middle, as shares of its size: right and down. Beyond its edge it is on it.
fn on_the_small_map(hero: [f32; 3], at: [f32; 3]) -> (f32, f32, bool) {
    let (right, down) = ((at[1] - hero[1]) / 100. / SMALL.3, -(at[0] - hero[0]) / 100. / SMALL.3);
    let long = right.hypot(down);
    if long <= 0.93 { (right, down, true) } else { (right / long, down / long, false) }
}

fn words(paint: &Painter, at: Pos2, side: Align2, text: &str, size: f32, colour: Color32) {
    paint.text(at + vec2(1.2, 1.2), side, text, FontId::proportional(size), Color32::from_black_alpha(220));
    paint.text(at, side, text, FontId::proportional(size), colour);
}

/// The same in the picture, and whether the game's small map shows that far.
pub fn small_dot(all: Rect, hero: [f32; 3], at: [f32; 3]) -> (Pos2, bool) {
    let high = all.height();
    let (right, down, inside) = on_the_small_map(hero, at);
    (pos2(all.right() - SMALL.0 * high, all.top() + SMALL.1 * high) + vec2(right, down) * SMALL.2 * high, inside)
}

/// Over the game, while the menu is closed.
/// `small`: DCUO's own small map is there to be drawn on.
pub fn draw(ui: &Ui, crew: &[Friend], hero: Option<[f32; 3]>, camera: &Camera, small: bool) {
    let (all, paint) = (ui.max_rect(), ui.painter());
    for (n, friend) in crew.iter().enumerate() {
        let colour = colour(friend.who);
        let away = hero.filter(|_| friend.place.is_none()).map(|hero| meters(hero, friend.at));
        // Who it is and how it is.
        let row = Rect::from_min_size(pos2(all.left() + 14.0, all.top() + 92.0 + n as f32 * 40.0), vec2(212.0, 35.0));
        paint.rect_filled(row, 6.0, Color32::from_rgba_unmultiplied(5, 14, 28, 176));
        paint.rect_filled(Rect::from_min_size(row.min, vec2(4.0, row.height())), 2.0, colour);
        let where_to = friend.place.clone().or(away.map(far)).unwrap_or_default();
        words(paint, row.left_top() + vec2(12.0, 11.0), Align2::LEFT_CENTER, &friend.name.chars().take(15).collect::<String>(), 14.0, Color32::WHITE);
        words(paint, row.right_top() + vec2(-8.0, 11.0), Align2::RIGHT_CENTER, &where_to.chars().take(16).collect::<String>(), 12.0, SOFT);
        let bar = Rect::from_min_size(row.left_top() + vec2(12.0, 22.0), vec2(row.width() - 20.0, 6.0));
        paint.rect_filled(bar, 3.0, Color32::from_black_alpha(190));
        let full = friend.health.clamp(0.0, 1.0);
        paint.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * full, bar.height())), 3.0, if full > 0.35 { GREEN } else { RED });
        let (Some(hero), Some(away)) = (hero, away) else { continue };
        // On the game's own small map.
        let high = all.height();
        let middle = pos2(all.right() - SMALL.0 * high, all.top() + SMALL.1 * high);
        let (right, down, inside) = on_the_small_map(hero, friend.at);
        let dot = middle + vec2(right, down) * SMALL.2 * high;
        if !small {
            // Ours has them already (`hud`).
        } else if inside {
            paint.circle(dot, 5.0, colour, Stroke::new(1.6, VOID));
        } else {
            // Too far for it: an arrow at its edge says which way.
            let (way, side) = (vec2(right, down), vec2(-down, right));
            paint.add(Shape::convex_polygon(vec![dot + way * 7.0, dot - way * 5.0 + side * 6.5, dot - way * 5.0 - side * 6.5], colour, Stroke::new(1.4, VOID)));
        }
        // And over its head, wherever that is.
        let (at, seen) = spot(camera, [friend.at[0], friend.at[1], friend.at[2] + 250.], all);
        if seen && away < CLOSE {
            continue;
        }
        let much = if seen { 7.0 } else { 11.0 };
        paint.add(Shape::convex_polygon(vec![at + vec2(-much, -much), at + vec2(much, -much), at + vec2(0.0, much)], colour, Stroke::new(1.6, VOID)));
        let text = format!("{}  {}", friend.name, far(away));
        let half = text.chars().count() as f32 * 3.6 + 8.0;
        words(paint, pos2(at.x.clamp(all.left() + half, all.right() - half), at.y - much - 10.0), Align2::CENTER_CENTER, &text, 14.0, colour);
    }
}

/// The city from above.
pub struct City {
    pub map: String,
    /// The picture's upper left corner (north and west), and a point's size, in meters. None: this map has none.
    pub picture: Option<(ColorImage, [f32; 2], f32)>,
    pub bosses: Vec<(String, [f32; 3])>,
    /// How high it is, a byte a point as the server says it, along x first, and how many are in a row; and where the first one is.
    tops: (Vec<u8>, usize, [f32; 2]),
}

impl City {
    /// How high the highest thing at a place is, in the game's units: what the server's `heights::City::picture` made, the other way around.
    fn top(&self, x: f32, y: f32) -> f32 {
        let (of, wide, from) = &self.tops;
        let step = self.picture.as_ref().map_or(1., |picture| picture.2);
        let (i, k) = ((x / 100. - from[0]) / step, (y / 100. - from[1]) / step);
        let high = if i >= 0. && k >= 0. && (i as usize) < *wide { of.get(k as usize * wide + i as usize).copied().unwrap_or(0) } else { 0 };
        if high == 0 { 0. } else { ((f32::from(high - 1) / 254.).powi(2) * 325. - 25.) * 100. }
    }

    /// Everything on it that has a name, the nearest first.
    fn places(&self, crew: &[Friend], hero: Option<[f32; 3]>) -> Vec<Way> {
        let mut all: Vec<Way> = crate::scene::venues().into_iter().map(|(name, at, _)| Way { what: What::Place, name, at }).collect();
        all.extend(self.bosses.iter().map(|(name, at)| Way { what: What::Villain, name: name.clone(), at: *at }));
        all.extend(crew.iter().filter(|friend| friend.place.is_none()).map(|friend| Way { what: What::Friend(friend.who), name: friend.name.clone(), at: friend.at }));
        if let Some(hero) = hero {
            all.sort_by(|a, b| meters(hero, a.at).total_cmp(&meters(hero, b.at)));
        }
        all
    }
}

fn bytes(said: &Value) -> Vec<u8> {
    said["of"].as_str().unwrap_or("").as_bytes().chunks_exact(2).filter_map(|two| u8::from_str_radix(std::str::from_utf8(two).ok()?, 16).ok()).collect()
}

/// As the server says it: every point's height, along x first.
pub fn city(said: &Value) -> Option<City> {
    let place = |at: &Value| -> Option<[f32; 3]> { at.as_array()?.iter().filter_map(Value::as_f64).map(|part| part as f32 * 100.).collect::<Vec<_>>().try_into().ok() };
    let bosses = said["bosses"].as_array().into_iter().flatten().filter_map(|one| Some((one[0].as_str()?.to_owned(), place(&one[1])?))).collect();
    Some(City { map: said["map"].as_str()?.to_owned(), picture: painted(&said["picture"]), bosses, tops: {
        let picture = &said["picture"];
        (bytes(picture), picture["wide"].as_u64().unwrap_or(0) as usize, [picture["x"].as_f64().unwrap_or(0.) as f32, picture["y"].as_f64().unwrap_or(0.) as f32])
    } })
}

fn painted(said: &Value) -> Option<(ColorImage, [f32; 2], f32)> {
    let (x, y, step, wide) = (said["x"].as_f64()? as f32, said["y"].as_f64()? as f32, said["step"].as_f64()? as f32, said["wide"].as_u64()? as usize);
    let of = bytes(said);
    if wide == 0 || of.len() < wide {
        return None;
    }
    let long = of.len() / wide;
    // Only as much as there is something of.
    let there: Vec<(usize, usize)> = of.iter().enumerate().filter(|one| *one.1 > 0).map(|(at, _)| (at % wide, at / wide)).collect();
    let (i0, i1) = (there.iter().map(|one| one.0).min()?, there.iter().map(|one| one.0).max()?);
    let (k0, k1) = (there.iter().map(|one| one.1).min()?, there.iter().map(|one| one.1).max()?);
    let high = |i: usize, k: usize| if i < wide && k < long { of[k * wide + i] } else { 0 };
    let mut pixels = Vec::with_capacity((i1 - i0 + 1) * (k1 - k0 + 1));
    // North is up: the largest x comes first.
    for i in (i0..=i1).rev() {
        for k in k0..=k1 {
            let here = high(i, k);
            let edge = f32::from(here) - f32::from(high(i + 1, k).min(high(i, k.wrapping_sub(1))));
            let light = 0.16 + f32::from(here) / 255. * 0.62 + (edge / 255.).clamp(-0.25, 0.35);
            let part = |much: f32| (light.clamp(0.08, 1.) * much) as u8;
            pixels.push(if here == 0 { Color32::from_rgb(9, 24, 44) } else { Color32::from_rgb(part(150.), part(186.), part(222.)) });
        }
    }
    Some((ColorImage::new([k1 - k0 + 1, i1 - i0 + 1], pixels), [x + (i1 + 1) as f32 * step, y + k0 as f32 * step], step))
}

/// The city in the menu: everybody on it. `near`: only what is around the hero. What it draws into is as wide as there is room.
/// A click on a place or on a spot of it makes that the waypoint.
pub fn page(ui: &mut Ui, high: f32, city: &City, texture: Option<&TextureHandle>, crew: &[Friend], hero: Option<[f32; 3]>, looks: Option<f32>, near: bool) {
    // Not for the directions of a pad: those have the places below the map (`ways`).
    let (room, touch) = ui.allocate_exact_size(vec2(ui.available_width(), high), egui::Sense::CLICK);
    let paint = ui.painter().with_clip_rect(room);
    paint.rect_filled(room, 8.0, Color32::from_rgb(9, 24, 44));
    let (Some((image, corner, step)), Some(texture)) = (&city.picture, texture) else {
        words(&paint, room.center(), Align2::CENTER_CENTER, "There is no map of this place. Your friends are listed below.", 14.0, SOFT);
        return;
    };
    let size = vec2(image.resolution()[0] as f32, image.resolution()[1] as f32) * *step;
    // Pixels a meter, and which place of the city is in the middle.
    let scale = if near { room.height() / 900. } else { (room.width() / size.x).min(room.height() / size.y) };
    let middle = match hero.filter(|_| near) {
        Some(hero) => vec2(hero[1] / 100. - corner[1], corner[0] - hero[0] / 100.),
        None => size / 2.,
    };
    let on = |at: [f32; 3]| room.center() + (vec2(at[1] / 100. - corner[1], corner[0] - at[0] / 100.) - middle) * scale;
    let place = Rect::from_min_size(room.center() - middle * scale, size * scale);
    // What the pointer is on, and the way there.
    let pointed = touch.hover_pos().map(|at| {
        let named = city.places(crew, hero).into_iter().filter_map(|way| {
            let from = at - on(way.at);
            // Or on its name beside it.
            let name = matches!(way.what, What::Place | What::Villain) && (0.0..14.0 + way.name.chars().count() as f32 * 5.4).contains(&from.x) && from.y.abs() < 7.0;
            (from.length() < 13.0 || name).then_some((if name { from.y.abs() } else { from.length() }, way))
        }).min_by(|a, b| a.0.total_cmp(&b.0));
        named.map_or_else(|| {
            let v = (at - room.center()) / scale + middle;
            let (x, y) = ((corner[0] - v.y) * 100., (corner[1] + v.x) * 100.);
            Way { what: What::Spot, name: "Your mark".into(), at: [x, y, city.top(x, y)] }
        }, |way| way.1)
    });
    if let Some(way) = pointed.clone().filter(|way| touch.clicked() && (way.what != What::Spot || place.contains(on(way.at)))) {
        waypoint::pick(&city.map, way);
    }
    paint.image(texture.id(), place, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
    let inside = room.shrink(12.0);
    for (name, at) in &city.bosses {
        let at = on(*at);
        if inside.contains(at) {
            paint.add(Shape::convex_polygon(vec![at + vec2(0.0, -5.0), at + vec2(5.0, 0.0), at + vec2(0.0, 5.0), at + vec2(-5.0, 0.0)], Color32::from_rgb(255, 196, 60), Stroke::new(1.2, VOID)));
            words(&paint, at + vec2(8.0, 0.0), Align2::LEFT_CENTER, name, if near { 12.0 } else { 10.0 }, Color32::from_rgb(255, 214, 130));
        }
    }
    // Where one can go in: a small house.
    for (name, at, home) in crate::scene::venues() {
        let at = on(at);
        if inside.contains(at) {
            // A home: for sale, or somebody's. There are many, so their names only show from near.
            let green = match &home { Some(Some(_)) => Color32::from_rgb(150, 160, 190), Some(None) => Color32::from_rgb(120, 200, 255), None => Color32::from_rgb(110, 230, 150) };
            let name = match home { Some(_) if !near => String::new(), Some(Some(of)) => format!("{name} ({of})"), Some(None) => format!("{name} (For Sale)"), None => name };
            paint.add(Shape::convex_polygon(vec![at + vec2(0.0, -6.5), at + vec2(5.5, -1.0), at + vec2(5.5, 5.0), at + vec2(-5.5, 5.0), at + vec2(-5.5, -1.0)], green, Stroke::new(1.2, VOID)));
            words(&paint, at + vec2(8.0, 0.0), Align2::LEFT_CENTER, &name, if near { 12.0 } else { 10.0 }, green);
        }
    }
    for friend in crew.iter().filter(|friend| friend.place.is_none()) {
        let there = on(friend.at);
        let at = there.clamp(inside.min, inside.max);
        paint.circle(at, 7.0, colour(friend.who), Stroke::new(2.0, Color32::WHITE));
        words(&paint, pos2(at.x.clamp(inside.left() + 40.0, inside.right() - 40.0), at.y + if at.y < inside.top() + 14.0 { 16.0 } else { -15.0 }), Align2::CENTER_CENTER, &friend.name, 14.0, colour(friend.who));
    }
    if let Some(way) = pointed.filter(|way| way.what != What::Spot) {
        paint.circle_stroke(on(way.at), 12.0, Stroke::new(2.0, Color32::WHITE));
        touch.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    if let Some(way) = waypoint::on(&city.map) {
        let at = on(way.at);
        if let Some(hero) = hero {
            paint.add(Shape::dashed_line(&[on(hero), at], Stroke::new(2.5, waypoint::COLOUR), 9.0, 6.0));
        }
        let at = at.clamp(inside.min + vec2(0.0, 14.0), inside.max);
        waypoint::pin(&paint, at, 8.0);
        if let Some(hero) = hero {
            let side = if at.x > inside.right() - 70.0 { (Align2::RIGHT_CENTER, -13.0) } else { (Align2::LEFT_CENTER, 13.0) };
            words(&paint, at + vec2(side.1, -12.0), side.0, &waypoint::far(hero, way.at), 14.0, Color32::WHITE);
        }
    }
    if let Some(hero) = hero {
        let at = on(hero).clamp(inside.min, inside.max);
        // An arrow the way the hero looks.
        let (s, c) = looks.unwrap_or(0.).sin_cos();
        let (way, side) = (vec2(s, -c), vec2(c, s));
        paint.add(Shape::convex_polygon(vec![at + way * 11.0, at - way * 7.0 + side * 7.5, at - way * 7.0 - side * 7.5], Color32::WHITE, Stroke::new(1.6, VOID)));
        words(&paint, at + vec2(0.0, 18.0), Align2::CENTER_CENTER, "You", 13.0, Color32::WHITE);
    }
    paint.rect_stroke(room, 8.0, Stroke::new(1.2, EDGE), StrokeKind::Inside);
}

pub fn texture(ctx: &egui::Context, city: &City) -> Option<TextureHandle> {
    city.picture.as_ref().map(|picture| ctx.load_texture("city", picture.0.clone(), TextureOptions::LINEAR))
}

/// Every place of the map as a button, the nearest first: another way to pick the waypoint.
pub fn ways(ui: &mut Ui, city: &City, crew: &[Friend], hero: Option<[f32; 3]>) {
    let now = waypoint::on(&city.map);
    egui::ScrollArea::horizontal().id_salt("ways").max_height(40.0).show(ui, |ui| {
        ui.horizontal(|ui| {
            for way in city.places(crew, hero) {
                let is = now.as_ref().is_some_and(|now| now.what == way.what && now.name == way.name);
                let label = match hero { Some(hero) => format!("{}  {}", way.name, waypoint::far(hero, way.at)), None => way.name.clone() };
                if small_button(ui, &label, label.chars().count() as f32 * 7.6 + 26.0, true, if is { PICKED } else { TEAL }) {
                    waypoint::pick(&city.map, way);
                }
            }
        });
    });
}

/// One line a friend, and the way to it. The one to go to, if any was picked.
pub fn list(ui: &mut Ui, crew: &[Friend], hero: Option<[f32; 3]>) -> Option<u64> {
    let mut goes = None;
    if crew.is_empty() {
        ui.label(egui::RichText::new("Nobody else is here right now. Friends show up by themselves as soon as they are in the world.").size(13.0).color(MUTED));
    }
    for friend in crew {
        ui.horizontal(|ui| {
            let (room, _) = ui.allocate_exact_size(vec2(ui.available_width() - 130.0, 30.0), egui::Sense::hover());
            let paint = ui.painter();
            paint.circle(room.left_center() + vec2(10.0, 0.0), 6.0, colour(friend.who), Stroke::new(1.5, Color32::WHITE));
            let away = friend.place.clone().or(hero.map(|hero| far(meters(hero, friend.at)))).unwrap_or_default();
            words(paint, room.left_center() + vec2(26.0, 0.0), Align2::LEFT_CENTER, &format!("{}    {:.0}% health    {away}", friend.name, friend.health * 100.0), 14.0, TEXT);
            if small_button(ui, "Go to Them", ui.available_width(), true, TEAL) {
                goes = Some(friend.who);
            }
        });
    }
    goes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_small_map_has_north_on_top() {
        // As measured in the game: 16.4 m south and 64.9 m west is 58 pixels to the left and 15 down, of the 89 to its edge.
        let (right, down, inside) = on_the_small_map([-12840., -6510., 0.], [-14480., -13000., 0.]);
        assert!(inside && (right * 89. + 58.).abs() < 1.5 && (down * 89. - 15.).abs() < 1.5, "{right} {down}");
        // Farther than it shows: on its edge, the same way.
        let (right, down, inside) = on_the_small_map([0.; 3], [0., 90000., 0.]);
        assert!(!inside && (right - 1.).abs() < 1e-4 && down.abs() < 1e-4);
    }

    #[test]
    fn the_city_is_painted_north_up() {
        // Three points along x, two along y; the house stands in the north-west.
        let said = serde_json::json!({"map": "A", "bosses": [["Bane", [1., 2., 0.]]], "picture": {"x": 0., "y": 100., "step": 10., "wide": 3, "of": "0a0aff0a0a0a"}});
        let city = city(&said).unwrap();
        let (image, corner, step) = city.picture.as_ref().unwrap();
        assert_eq!((image.resolution(), *corner, *step, city.bosses.len()), ([2, 3], [30., 100.], 10., 1));
        assert!(image.pixels()[0].b() > image.pixels()[5].b());
        // The house is as high as there is, and around it is the ground (9/254 squared of 325 m, less 25).
        assert!((city.top(2500., 10500.) - 30000.).abs() < 1. && (city.top(2500., 11500.) + 2459.).abs() < 1. && city.top(-500., 0.) == 0.);
        assert!(super::city(&serde_json::json!({"map": "B", "bosses": [], "picture": null})).unwrap().picture.is_none());
    }
}
