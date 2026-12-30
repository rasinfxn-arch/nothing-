//! What friends do with each other, on this side: the button next to a friend, throwing and putting down whom one holds, getting away from
//! somebody, and the words over everybody's head. The server's `social` decides; `carried` moves the body; `wheel` has the rest to pick from.
use crate::inside::now;
use crate::life::spot;
use crate::shade::Camera;
use crate::{carried, hud, peers, wheel};
use egui::{pos2, vec2, Align2, Color32, FontId, Rect, Stroke, StrokeKind, Ui};
use look::*;
use serde_json::{json, Value};
use std::sync::Mutex;

/// How near a friend has to be for the button, in the game's units; and from how far away one can read what somebody says.
const REACH: f32 = 330.;
const HEARS: f32 = 3500.;
/// So many milliseconds the button is held to put somebody down; let go before that throws.
const HOLDS: u64 = 350;

#[derive(Clone, Debug, PartialEq)]
struct Word {
    who: u64,
    number: u64,
    kind: String,
    text: String,
    name: String,
    since: u64,
}

#[derive(Default)]
struct Social {
    /// By whom the hero is held, and whom it holds.
    held: Option<String>,
    holds: Option<(u64, String)>,
    closed: bool,
    note: Option<String>,
    words: Vec<Word>,
    /// Which player's hero this is.
    me: u64,
    pressed: Option<u64>,
    tells: Vec<Value>,
}

static NOW: Mutex<Option<Social>> = Mutex::new(None);

fn with<T>(what: impl FnOnce(&mut Social) -> T) -> Option<T> {
    NOW.lock().ok().map(|mut social| what(social.get_or_insert_with(Social::default)))
}

/// As the server says it ten times a second. `me`: which player this is.
pub fn told(said: &Value, me: &Value) {
    if !said.is_object() {
        return;
    }
    carried::told(&said["held"]);
    with(|social| {
        social.me = me.as_u64().unwrap_or(1);
        social.held = said["held"][5].as_str().map(str::to_owned);
        social.holds = said["holds"][0].as_u64().map(|who| (who, said["holds"][2].as_str().unwrap_or("").to_owned()));
        social.closed = said["closed"].as_bool().unwrap_or(false);
        social.note = said["note"].as_str().map(str::to_owned);
        let before = std::mem::take(&mut social.words);
        social.words = said["words"].as_array().into_iter().flatten().filter_map(|one| {
            let (who, number) = (one[0].as_u64()?, one[1].as_u64()?);
            let since = before.iter().find(|word| (word.who, word.number) == (who, number)).map_or_else(now, |word| word.since);
            Some(Word { who, number, kind: one[2].as_str()?.to_owned(), text: one[3].as_str()?.to_owned(), name: one[4].as_str()?.to_owned(), since })
        }).collect();
    });
}

/// Something for the server.
pub fn tell(what: Value) {
    with(|social| social.tells.push(what));
}

pub fn event() -> Option<Value> {
    // The button is still down: then it is no throw.
    if with(|social| social.pressed.take_if(|since| now() - *since >= HOLDS)).flatten().is_some() {
        tell(json!({"do": "put-down"}));
    }
    with(|social| (!social.tells.is_empty()).then(|| social.tells.remove(0))).flatten()
}

/// Which way the hero looks, in radians.
fn way() -> f32 {
    crate::ways::body().map_or(0., |body| unsafe { crate::inside::read::<i32>(body, crate::inside::YAW) } as f32 / 32768. * std::f32::consts::PI)
}

pub fn throw(far: bool) {
    tell(json!({"do": "throw", "way": way(), "far": far}));
}

pub fn slam() {
    tell(json!({"do": "slam", "way": way()}));
}

/// The friend next to the hero.
pub fn near() -> Option<(u64, String)> {
    let hero = crate::ways::body().map(|body| unsafe { crate::inside::read::<[f32; 3]>(body, crate::inside::PLACE) })?;
    let far = |at: [f32; 3]| (at[0] - hero[0]).hypot(at[1] - hero[1]);
    peers::crew().into_iter().filter(|friend| friend.place.is_none() && far(friend.at) < REACH && (friend.at[2] - hero[2]).abs() < 260.).min_by(|a, b| far(a.at).total_cmp(&far(b.at))).map(|friend| (friend.who, friend.name))
}

pub fn holds() -> Option<(u64, String)> {
    with(|social| social.holds.clone()).flatten()
}

pub fn is_closed() -> bool {
    with(|social| social.closed).unwrap_or(false)
}

/// The player pressed the button for what is near. True: there was something to do, and the game must not hear of it.
pub fn press() -> bool {
    if carried::goes_on() {
        return true;
    }
    if holds().is_some() {
        with(|social| social.pressed = Some(now()));
        return true;
    }
    match near() {
        Some(friend) => {
            wheel::open(wheel::Page::Friend, Some(friend));
            true
        }
        None => false,
    }
}

/// And let go of it.
pub fn release() {
    if with(|social| social.pressed.take()).flatten().is_some() {
        throw(false);
    }
}

/// The one who is held wants to get away. True: it is held.
pub fn breaks_free(wants: bool) -> bool {
    let held = carried::goes_on();
    if held && wants {
        tell(json!({"do": "break-free"}));
    }
    held
}

/// A button and what it does, one beside the other in the middle of the picture.
fn buttons(ui: &Ui, high: f32, all_of: &[(&str, &str, &str)]) {
    let (all, paint) = (ui.max_rect(), ui.painter());
    let made: Vec<_> = all_of.iter().map(|(button, sign, does)| (button, sign, paint.layout_no_wrap((*does).to_owned(), FontId::proportional(16.0), TEXT))).collect();
    let wide = |words: &std::sync::Arc<egui::Galley>| words.size().x + 78.0;
    let mut x = all.center().x - (made.iter().map(|one| wide(&one.2)).sum::<f32>() + 10.0 * (made.len() as f32 - 1.0)) / 2.0;
    for (button, sign, words) in made {
        let place = Rect::from_min_size(pos2(x, all.top() + all.height() * high), vec2(wide(&words), 36.0));
        paint.rect_filled(place, 10.0, Color32::from_rgba_unmultiplied(6, 14, 26, 214));
        paint.rect_stroke(place, 10.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(150, 196, 240, 110)), StrokeKind::Inside);
        let key = Rect::from_center_size(pos2(place.left() + 20.0, place.center().y), vec2(if button.len() > 1 { 32.0 } else { 24.0 }, 24.0));
        paint.rect_filled(key, 7.0, Color32::from_rgb(235, 243, 252));
        paint.text(key.center() + vec2(0.0, 0.5), Align2::CENTER_CENTER, *button, square(if button.len() > 1 { 9.0 } else { 14.0 }), Color32::from_rgb(10, 24, 44));
        paint.text(pos2(place.left() + 50.0, place.center().y), Align2::CENTER_CENTER, *sign, icons(16.0), hud::BLUES[0]);
        let to = pos2(place.left() + 64.0, place.center().y - words.size().y / 2.0);
        x = place.right() + 10.0;
        paint.galley(to, words, TEXT);
    }
}

/// Over the game. `free`: nothing else wants the button.
pub fn draw(ui: &Ui, camera: &Camera, hero: Option<[f32; 3]>, free: bool) {
    let Some((held, holds, note, words, me)) = with(|social| (social.held.clone(), social.holds.clone(), social.note.clone(), social.words.clone(), social.me)) else { return };
    let pad = crate::pad::in_hand();
    let (use_, jump) = match pad {
        None => ("E", "SPACE"),
        Some(crate::prompts::Kind::Xbox) => ("B", "A"),
        Some(_) => ("O", "X"),
    };
    if let Some(by) = &held {
        buttons(ui, 0.8, &[(jump, icon::RUN, &format!("Break Free from {by}"))]);
    } else if holds.is_some() {
        buttons(ui, 0.8, &[(use_, icon::THROW, "Throw"), ("HOLD", icon::DOWN, "Put Down"), (if pad.is_some() { "UP" } else { "F2" }, icon::GRAB, "More")]);
    } else if free && !wheel::is_open() {
        if let Some((_, name)) = near() {
            buttons(ui, 0.8, &[(use_, icon::USERS, &name)]);
        }
    }
    if let Some(note) = note {
        hud::toast(ui, icon::USERS, &note);
    }
    bubbles(ui, camera, hero, &words, me);
}

/// What everybody says, over their heads: the newest lowest.
fn bubbles(ui: &Ui, camera: &Camera, hero: Option<[f32; 3]>, words: &[Word], me: u64) {
    let (Some(hero), all) = (hero, ui.max_rect()) else { return };
    let crew = peers::crew();
    let mut high: std::collections::HashMap<u64, f32> = std::collections::HashMap::new();
    for word in words.iter().rev() {
        let at = if word.who == me { [hero[0], hero[1], hero[2] + 235.] } else {
            let Some(friend) = crew.iter().find(|friend| friend.who == word.who) else { continue };
            [friend.at[0], friend.at[1], friend.at[2] + 235.]
        };
        let (at, seen) = spot(camera, at, all);
        let far = (0..3).map(|n| (at_of(&crew, word, hero, me)[n] - hero[n]).powi(2)).sum::<f32>().sqrt();
        if !seen || far > HEARS {
            continue;
        }
        let age = (now() - word.since) as f32 / 1000.;
        let fade = (age / 0.15).min(1.) * ((8.2 - age) / 0.6).clamp(0., 1.);
        let (text, colour, sign) = match word.kind.as_str() {
            "me" => (format!("{} {}", word.name, word.text), Color32::from_rgb(214, 170, 255), icon::MASK),
            "do" => (word.text.clone(), Color32::from_rgb(120, 226, 214), icon::EYE),
            "roll" => (format!("{} {}", word.name, word.text), Color32::from_rgb(255, 210, 96), icon::DICE),
            _ => (word.text.clone(), Color32::WHITE, icon::CHAT),
        };
        let paint = ui.painter();
        let words = paint.layout(text, FontId::proportional(15.0), colour.gamma_multiply(fade), 300.0);
        let size = words.size() + vec2(42.0, 14.0);
        let above = high.entry(word.who).or_insert(0.);
        let place = Rect::from_min_size(pos2((at.x - size.x / 2.0).clamp(8.0, all.right() - size.x - 8.0), (at.y - size.y - *above).max(8.0)), size);
        *above += size.y + 5.0;
        paint.rect_filled(place, 11.0, Color32::from_rgba_unmultiplied(6, 14, 26, 212).gamma_multiply(fade));
        paint.rect_stroke(place, 11.0, Stroke::new(1.0, colour.gamma_multiply(0.45 * fade)), StrokeKind::Inside);
        paint.text(pos2(place.left() + 17.0, place.center().y), Align2::CENTER_CENTER, sign, icons(15.0), colour.gamma_multiply(fade));
        paint.galley(place.min + vec2(31.0, 7.0), words, colour.gamma_multiply(fade));
    }
}

fn at_of(crew: &[peers::Friend], word: &Word, hero: [f32; 3], me: u64) -> [f32; 3] {
    if word.who == me { hero } else { crew.iter().find(|friend| friend.who == word.who).map_or(hero, |friend| friend.at) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_keep_the_moment_they_were_first_heard() {
        let said = json!({"held": null, "holds": [2, "lift", "Friend"], "words": [[2, 7, "me", "waves", "Friend"]], "closed": true, "note": "Hello"});
        told(&said, &json!(1));
        let first = with(|social| social.words[0].since).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        told(&said, &json!(1));
        assert_eq!(with(|social| (social.words.len(), social.words[0].since, social.note.clone())).unwrap(), (1, first, Some("Hello".into())));
        assert!(holds() == Some((2, "Friend".into())) && is_closed());
        // Pressed and let go at once: a throw. Held: put down.
        assert!(press());
        release();
        assert_eq!(event().unwrap()["do"], "throw");
        press();
        with(|social| social.pressed = social.pressed.map(|_| 0));
        std::thread::sleep(std::time::Duration::from_millis(HOLDS + 20));
        assert_eq!(event().unwrap()["do"], "put-down");
        release();
        assert!(event().is_none());
    }
}
