//! The player is one of the bosses (`server/src/forms.rs`): its great moves lie on the power bar (`bar`) in the place of the hero's own powers,
//! on the keys 1 to 8, or on X, Y, B and A with a trigger held. DCUO hears nothing of those buttons then.
use look::*;
use serde_json::{json, Value};
use std::sync::Mutex;
use windows_sys::Win32::UI::Input::XboxController::{XINPUT_GAMEPAD, XINPUT_GAMEPAD_A, XINPUT_GAMEPAD_B, XINPUT_GAMEPAD_X, XINPUT_GAMEPAD_Y};
use windows_sys::Win32::UI::WindowsAndMessaging::{WM_KEYDOWN, WM_KEYUP};

#[derive(Clone, Debug, PartialEq)]
pub struct Move {
    pub name: String,
    /// Which sort of move it is, in the order of the server's list.
    pub sort: usize,
    /// Seconds until it can be done again.
    pub left: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Form {
    pub name: String,
    /// How many times as large as a hero.
    pub large: f32,
    /// One of the heroes: villains still come for it.
    pub good: bool,
    pub moves: Vec<Move>,
}

/// What each sort looks like on the bar: slam, ram, throw, leap, beam, wave, falling rocks, flurry, all it has.
pub const SIGNS: [(&str, [u8; 3]); 9] = [
    (icon::EXPLODES, [232, 116, 34]), (icon::RUN, [214, 44, 40]), (icon::THROW, [150, 74, 226]), (icon::LEAPS, [236, 176, 44]), (icon::LIGHTNING, [38, 164, 226]),
    (icon::WAVES, [44, 104, 226]), (icon::METEOR, [240, 84, 30]), (icon::GLOVE, [206, 28, 66]), (icon::ATOM, [196, 60, 210]),
];

/// The bosses there are to become, with their tiers, as the server has them (`bosses.rs`; a test compares both).
pub const ALL: [&[(&str, u8)]; 2] = [
    &[("Brainiac", 5), ("Doomsday", 5), ("Krona", 5), ("Hades", 5), ("General Zod", 4), ("Ultraman", 4), ("Atrocitus", 4), ("Kalibak", 4), ("Bizarro", 3), ("Lex Luthor", 3), ("Metallo", 3), ("Non", 3), ("Gorilla Grodd", 3), ("Arkillo", 3), ("Reign", 3), ("Ursa", 2), ("Doctor Light", 2), ("Mantis", 2), ("Mammoth", 2), ("Jinx", 1), ("Gizmo", 1), ("The Top", 1), ("The Trickster", 1)],
    &[("Clayface", 5), ("Bane", 4), ("Deathstroke", 4), ("Ra's al Ghul", 3), ("Lady Shiva", 3), ("Owlman", 3), ("Klarion", 3), ("Monsieur Mallah", 3), ("The Joker", 2), ("Two-Face", 2), ("Scarecrow", 2), ("Talia al Ghul", 2), ("Tala", 2), ("Harley Quinn", 1), ("The Riddler", 1), ("The Penguin", 1), ("Dark Robin", 1)],
];

static NOW: Mutex<Option<(Form, u64)>> = Mutex::new(None);
/// The move that was asked for last, and when.
static USED: Mutex<Option<(String, u64)>> = Mutex::new(None);

fn read(said: &Value) -> Option<Form> {
    let moves = said["moves"].as_array()?.iter().filter_map(|one| Some(Move { name: one[0].as_str()?.to_owned(), sort: one[1].as_u64()? as usize, left: one[2].as_f64()? as f32 })).collect();
    Some(Form { name: said["name"].as_str()?.to_owned(), large: said["large"].as_f64().map_or(1.01, |large| large.clamp(1.01, 6.) as f32), good: said["good"] == true, moves })
}

pub fn told(said: &Value) {
    if let Ok(mut now) = NOW.lock() {
        *now = read(said).map(|form| (form, crate::inside::now()));
    }
}

pub fn now() -> Option<Form> {
    NOW.lock().ok()?.as_ref().filter(|form| crate::inside::now() - form.1 < 2500).map(|form| form.0.clone())
}

/// The name of the move that was just made, and how many milliseconds ago.
pub fn used() -> Option<(String, u64)> {
    USED.lock().ok()?.clone().map(|(name, when)| (name, crate::inside::now() - when)).filter(|used| used.1 < 1500)
}

fn does(form: &Form, place: usize) {
    let Some(one) = form.moves.get(place) else { return };
    if one.left <= 0.05 {
        if let Ok(mut used) = USED.lock() {
            *used = Some((one.name.clone(), crate::inside::now()));
        }
        crate::social::tell(json!({"do": "boss-move", "n": place}));
    }
}

/// What an ability is drawn as that lies where DCUO has no picture of it: one that heals, and any other.
pub const CASTS: [(&str, [u8; 3]); 2] = [(icon::HEART, [22, 168, 120]), (icon::LIGHTNING, [38, 120, 226])];

/// The last two places are for a trinket and a soda: DCUO casts no ability from there, so the server is asked. The button goes on to
/// DCUO all the same, since a number may be for its chat.
fn casts(place: usize) {
    if crate::hud::me().is_some_and(|me| me.casts.get(place).is_some_and(|what| *what != 0) && me.bar.get(place).copied().flatten().is_some_and(|one| one[0] <= 0.05)) {
        crate::social::tell(json!({"do": "cast-place", "n": place}));
    }
}

/// A key of the player's. True: it was for the boss, and DCUO must not hear of it.
pub fn key(message: u32, w: usize, again: bool) -> bool {
    if !matches!(message, WM_KEYDOWN | WM_KEYUP) || !(usize::from(b'1')..=usize::from(b'8')).contains(&w) {
        return false;
    }
    let Some(form) = now() else {
        if message == WM_KEYDOWN && !again {
            casts(w - usize::from(b'1'));
        }
        return false;
    };
    if message == WM_KEYDOWN && !again {
        does(&form, w - usize::from(b'1'));
    }
    true
}

const BUTTONS: [u16; 4] = [XINPUT_GAMEPAD_X, XINPUT_GAMEPAD_Y, XINPUT_GAMEPAD_B, XINPUT_GAMEPAD_A];

/// The buttons that went down with a trigger held, as places on the bar.
fn pressed(before: u16, pad: &XINPUT_GAMEPAD) -> Vec<usize> {
    let side = if pad.bLeftTrigger > 40 { 0 } else { 4 };
    BUTTONS.iter().enumerate().filter(|(_, button)| pad.wButtons & **button != 0 && before & **button == 0).map(|(n, _)| side + n).collect()
}

/// The controller on its way to DCUO.
pub fn pad(pad: &mut XINPUT_GAMEPAD) {
    static BEFORE: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);
    let before = BEFORE.swap(pad.wButtons, std::sync::atomic::Ordering::Relaxed);
    if pad.bLeftTrigger <= 40 && pad.bRightTrigger <= 40 {
        return;
    }
    let Some(form) = now() else { return pressed(before, pad).into_iter().for_each(casts) };
    pressed(before, pad).into_iter().for_each(|place| does(&form, place));
    (pad.bLeftTrigger, pad.bRightTrigger) = (0, 0);
    pad.wButtons &= !BUTTONS.iter().fold(0, |all, button| all | button);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_what_the_boss_can_do() {
        let form = read(&json!({"name": "Doomsday", "moves": [["HEAD STOMP", 0, 0.0, 5.0], ["DOOMSDAY CHARGE", 1, 2.5, 5.0]]})).unwrap();
        assert_eq!((form.name.as_str(), form.moves.len(), form.moves[1].sort, form.moves[1].left), ("Doomsday", 2, 1, 2.5));
        assert!(read(&Value::Null).is_none());
    }

    #[test]
    fn a_trigger_and_a_button_are_a_place_on_the_bar() {
        let mut pad: XINPUT_GAMEPAD = unsafe { std::mem::zeroed() };
        (pad.bLeftTrigger, pad.wButtons) = (255, XINPUT_GAMEPAD_Y);
        assert_eq!((pressed(0, &pad), pressed(XINPUT_GAMEPAD_Y, &pad)), (vec![1], vec![]));
        (pad.bLeftTrigger, pad.bRightTrigger, pad.wButtons) = (0, 255, XINPUT_GAMEPAD_X | XINPUT_GAMEPAD_A);
        assert_eq!(pressed(0, &pad), vec![4, 7]);
    }

    #[test]
    fn everybody_the_server_has_can_be_picked() {
        let source = include_str!("../../server/src/bosses.rs");
        let part = &source[source.find("const METROPOLIS").unwrap()..source.find("const LOOKS").unwrap_or(source.find("const SIZES").unwrap())];
        let mut there: Vec<(String, u8)> = Vec::new();
        for one in part.split("), (").flat_map(|one| one.split("\n    (")) {
            let mut words = one.split(", ");
            let (Some(_), Some(name), Some(tier)) = (words.next(), words.next(), words.next()) else { continue };
            if let (Some(name), Some(tier)) = (name.strip_prefix('"').and_then(|name| name.strip_suffix('"')), tier.chars().next().and_then(|tier| tier.to_digit(10))) {
                there.push((name.to_owned(), tier as u8));
            }
        }
        there.sort();
        let mut here: Vec<(String, u8)> = ALL.iter().flat_map(|city| city.iter()).map(|(name, tier)| ((*name).to_owned(), *tier)).collect();
        here.sort();
        assert_eq!(here, there);
    }
}
