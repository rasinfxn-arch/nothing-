//! A waypoint: a place picked on the crew's map. Until the hero is there, a light stands over it that can be seen from across the city, a
//! sign with its name and how far it is stays in the picture, and it is on the small map. Only this player sees it.
use crate::hud::{self, words};
use crate::life::spot;
use crate::peers::Friend;
use crate::shade::Camera;
use egui::{pos2, vec2, Align2, Color32, Pos2, Shape, Stroke, Ui};
use look::*;
use std::sync::Mutex;

pub const COLOUR: Color32 = Color32::from_rgb(255, 92, 214);
/// This near, in meters over the ground and up or down, the hero is there.
const THERE: (f32, f32) = (20., 45.);

/// What it stands for. Villains and friends move, and it goes with them.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Place,
    Villain,
    Friend(u64),
    /// A spot of the map without a name.
    Spot,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    pub what: What,
    pub name: String,
    /// In the game's units.
    pub at: [f32; 3],
}

impl Way {
    pub fn sign(&self) -> &'static str {
        match self.what {
            What::Place => icon::HOME,
            What::Villain => icon::SKULL,
            What::Friend(_) => icon::PERSON,
            What::Spot => icon::MAP_PIN,
        }
    }

    fn same(&self, other: &Way) -> bool {
        self.what == other.what && self.name == other.name && self.what != What::Spot
    }
}

/// It, and the map it is on.
static NOW: Mutex<Option<(String, Way)>> = Mutex::new(None);

/// The way there from now on; what already is the waypoint is none any more.
pub fn pick(map: &str, way: Way) {
    if let Ok(mut now) = NOW.lock() {
        *now = if now.as_ref().is_some_and(|now| now.0.eq_ignore_ascii_case(map) && now.1.same(&way)) { None } else { Some((map.to_owned(), way)) };
    }
}

pub fn clear() {
    if let Ok(mut now) = NOW.lock() {
        *now = None;
    }
}

/// The waypoint of this map, if there is one.
pub fn on(map: &str) -> Option<Way> {
    NOW.lock().ok()?.as_ref().filter(|now| now.0.eq_ignore_ascii_case(map)).map(|now| now.1.clone())
}

/// Whoever it stands for is somewhere else now.
pub fn moves(map: &str, villains: &[(String, [f32; 3])], crew: &[Friend]) {
    let Ok(mut now) = NOW.lock() else { return };
    let Some((_, way)) = now.as_mut().filter(|now| now.0.eq_ignore_ascii_case(map)) else { return };
    let to = match way.what {
        What::Villain => villains.iter().find(|one| one.0 == way.name).map(|one| one.1),
        What::Friend(who) => crew.iter().find(|one| one.who == who && one.place.is_none()).map(|one| one.at),
        _ => None,
    };
    way.at = to.unwrap_or(way.at);
}

/// Meters over the ground, and up or down.
fn off(hero: [f32; 3], at: [f32; 3]) -> (f32, f32) {
    ((hero[0] - at[0]).hypot(hero[1] - at[1]) / 100., (hero[2] - at[2]).abs() / 100.)
}

fn is_there(hero: [f32; 3], way: &Way) -> bool {
    let (far, up) = off(hero, way.at);
    // A spot of the map is as high as the roof there: in the street below is there as well.
    far < THERE.0 && (up < THERE.1 || way.what == What::Spot && hero[2] < way.at[2])
}

pub fn far(hero: [f32; 3], at: [f32; 3]) -> String {
    let (along, up) = off(hero, at);
    let meters = along.hypot(up);
    if meters < 1000. { format!("{meters:.0} m") } else { format!("{:.1} km", meters / 1000.) }
}

/// Over the game. `small`: DCUO's own small map is there to be drawn on.
pub fn draw(ui: &Ui, map: &str, crew: &[Friend], hero: Option<[f32; 3]>, camera: &Camera, small: bool) {
    let Some(hero) = hero else { return };
    let near: Vec<(String, [f32; 3])> = crate::life::now().map(|life| life.bosses.into_iter().map(|boss| (boss.0, boss.1)).collect()).unwrap_or_default();
    moves(map, &near, crew);
    let Some(way) = on(map) else { return };
    if is_there(hero, &way) {
        clear();
        hud::say(icon::CHECK, &format!("You made it: {}", way.name));
        return;
    }
    let (all, paint) = (ui.max_rect(), ui.painter());
    crate::jobs::light(ui, camera, way.at, COLOUR, 30_000.);
    if small {
        let (at, _) = crate::crew::small_dot(all, hero, way.at);
        pin(paint, at, 7.0);
    }
    let (at, seen) = spot(camera, [way.at[0], way.at[1], way.at[2] + 300.], all);
    if !seen {
        // Out of the picture: an arrow beside the sign says where to turn.
        let to = (at - all.center()).normalized();
        let (tip, side) = (at + to * 27.0, vec2(-to.y, to.x));
        paint.add(Shape::convex_polygon(vec![tip, tip - to * 11.0 + side * 8.0, tip - to * 11.0 - side * 8.0], COLOUR, Stroke::new(1.2, VOID)));
    }
    paint.circle(at, 14.0, Color32::from_rgba_unmultiplied(20, 8, 26, 226), Stroke::new(1.8, COLOUR));
    paint.text(at, Align2::CENTER_CENTER, way.sign(), icons(16.0), COLOUR);
    let half = way.name.chars().count() as f32 * 4.6 + 8.0;
    let middle = at.x.clamp(all.left() + half, (all.right() - half).max(all.left() + half));
    words(ui, pos2(middle, at.y + 24.0), Align2::CENTER_CENTER, &way.name, square(13.0), TEXT);
    words(ui, pos2(at.x, at.y + 40.0), Align2::CENTER_CENTER, &far(hero, way.at), square(12.0), COLOUR);
}

/// The sign for it on a map: its tip is the place.
pub fn pin(paint: &egui::Painter, at: Pos2, size: f32) {
    let middle = at - vec2(0.0, size * 1.5);
    paint.circle(middle, size, COLOUR, Stroke::new(1.5, Color32::WHITE));
    paint.add(Shape::convex_polygon(vec![middle + vec2(-size * 0.82, size * 0.55), middle + vec2(size * 0.82, size * 0.55), at], COLOUR, Stroke::NONE));
    paint.circle_filled(middle, size * 0.38, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All in one: there is only one waypoint.
    #[test]
    fn one_waypoint_that_ends_where_it_is() {
        let bank = Way { what: What::Place, name: "Gotham Bank".into(), at: [1000., 2000., 0.] };
        pick("GOTHAM/A", bank.clone());
        assert_eq!((on("Gotham/a"), on("METROPOLIS/A")), (Some(bank.clone()), None));
        // The same once more takes it away, another one takes its place.
        pick("GOTHAM/A", bank.clone());
        assert_eq!(on("GOTHAM/A"), None);
        pick("GOTHAM/A", bank.clone());
        pick("GOTHAM/A", Way { what: What::Villain, name: "Bane".into(), at: [0.; 3] });
        // It goes where the villain goes, and stays where that was last.
        moves("GOTHAM/A", &[("Bane".into(), [500., 0., 0.])], &[]);
        moves("GOTHAM/A", &[], &[]);
        moves("METROPOLIS/A", &[("Bane".into(), [900., 0., 0.])], &[]);
        assert_eq!(on("GOTHAM/A").unwrap().at, [500., 0., 0.]);
        // And with a friend, unless that one is on another map.
        let friend = |place: Option<String>| Friend { who: 2, name: "Nova".into(), at: [700., 0., 0.], health: 1., place };
        pick("GOTHAM/A", Way { what: What::Friend(2), name: "Nova".into(), at: [0.; 3] });
        moves("GOTHAM/A", &[], &[friend(Some("Metropolis".into()))]);
        assert_eq!(on("GOTHAM/A").unwrap().at, [0.; 3]);
        moves("GOTHAM/A", &[], &[friend(None)]);
        assert_eq!(on("GOTHAM/A").unwrap().at, [700., 0., 0.]);
        clear();
        assert_eq!(on("GOTHAM/A"), None);
        // High over it is not there yet.
        assert!(is_there([2000., 2000., 300.], &bank) && !is_there([1000., 2000., 9000.], &bank) && !is_there([4000., 2000., 0.], &bank));
        let roof = Way { what: What::Spot, name: "Your mark".into(), at: [1000., 2000., 20_000.] };
        assert!(is_there([1000., 2000., 0.], &roof) && !is_there([1000., 2000., 30_000.], &roof));
        assert_eq!((far([0.; 3], [0., 30_000., 40_000.]), far([0.; 3], [0., 150_000., 0.])), ("500 m".into(), "1.5 km".into()));
    }
}
