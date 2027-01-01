//! Where the friends are, at all times: under the hero's own health who plays along and how they are, over each of them a mark that is
//! seen through walls and stays at the picture's edge when it is elsewhere, a dot on the game's own small map, and a page of the
//! developer menu with the city from above. Everybody on this server belongs to the crew.
use crate::life::spot;
use crate::peers::Friend;
use crate::shade::Camera;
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
}

/// As the server says it: every point's height, along x first.
pub fn city(said: &Value) -> Option<City> {
    let place = |at: &Value| -> Option<[f32; 3]> { at.as_array()?.iter().filter_map(Value::as_f64).map(|part| part as f32 * 100.).collect::<Vec<_>>().try_into().ok() };
    let bosses = said["bosses"].as_array().into_iter().flatten().filter_map(|one| Some((one[0].as_str()?.to_owned(), place(&one[1])?))).collect();
    Some(City { map: said["map"].as_str()?.to_owned(), picture: painted(&said["picture"]), bosses })
}

fn painted(said: &Value) -> Option<(ColorImage, [f32; 2], f32)> {
    let (x, y, step, wide) = (said["x"].as_f64()? as f32, said["y"].as_f64()? as f32, said["step"].as_f64()? as f32, said["wide"].as_u64()? as usize);
    let of: Vec<u8> = said["of"].as_str()?.as_bytes().chunks_exact(2).filter_map(|two| u8::from_str_radix(std::str::from_utf8(two).ok()?, 16).ok()).collect();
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
pub fn page(ui: &mut Ui, high: f32, city: &City, texture: Option<&TextureHandle>, crew: &[Friend], hero: Option<[f32; 3]>, looks: Option<f32>, near: bool) {
    let (room, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), egui::Sense::hover());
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
    for (name, at) in crate::scene::venues() {
        let at = on(at);
        if inside.contains(at) {
            let green = Color32::from_rgb(110, 230, 150);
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
        assert!(super::city(&serde_json::json!({"map": "B", "bosses": [], "picture": null})).unwrap().picture.is_none());
    }
}
