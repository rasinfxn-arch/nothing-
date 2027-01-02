//! The wheel: emotes, poses, words and what one can do with a friend, eight at a time around the middle of the picture. It opens with F2, by
//! holding up on the controller's cross, or with the button next to a friend. The mouse or the right stick picks, a click, the use button or
//! A does it. The hero can walk on all the while. F3 types a line for over the hero's head.
use crate::hud::{self, words};
use crate::inside::now;
use crate::{phone, social};
use egui::epaint::Mesh;
use egui::{pos2, vec2, Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, Vec2};
use look::*;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_BACK, VK_DOWN, VK_ESCAPE, VK_F1, VK_F2, VK_F3, VK_LEFT, VK_RETURN, VK_RIGHT, VK_UP};
use windows_sys::Win32::UI::Input::XboxController::{XINPUT_GAMEPAD, XINPUT_GAMEPAD_A, XINPUT_GAMEPAD_B, XINPUT_GAMEPAD_DPAD_DOWN, XINPUT_GAMEPAD_DPAD_LEFT, XINPUT_GAMEPAD_DPAD_RIGHT, XINPUT_GAMEPAD_DPAD_UP};
use windows_sys::Win32::UI::WindowsAndMessaging::{WM_CHAR, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_RBUTTONDOWN, WM_RBUTTONUP};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Main,
    Emotes(usize),
    Poses(usize),
    Phrases,
    /// A car to drive, right here.
    Cars,
    /// How the hero moves: which part of it, and the ways there are for one, some at a time.
    Styles,
    Style(usize, usize),
    /// What one can do with the friend next to the hero, and with one it holds.
    Friend,
    Holding,
}

#[derive(Clone, PartialEq, Debug)]
enum Does {
    Send(Value),
    /// The same, and the wheel stays: for trying one after the other.
    Pick(Value),
    Open(Page),
    Type,
    Phone,
    Throw(bool),
    Car(&'static str),
    FreeCam,
    Tool,
    Slam,
}

type Slice = (&'static str, &'static str, Does);

struct Wheel {
    page: Page,
    friend: Option<(u64, String)>,
    /// Where the hand points, from the middle.
    points: Vec2,
    since: u64,
}

static NOW: Mutex<Option<Wheel>> = Mutex::new(None);
static OPEN: AtomicBool = AtomicBool::new(false);
/// What is being typed. None: nothing is.
static TYPED: Mutex<Option<String>> = Mutex::new(None);
static TYPES: AtomicBool = AtomicBool::new(false);

const EMOTES: [&[(&str, &str)]; 3] = [
    &[(icon::WAVE, "Wave"), (icon::MUSIC, "Dance"), (icon::CLAP, "Clap"), (icon::SMILE, "Laugh"), (icon::TROPHY, "Cheer"), (icon::FIST, "Flex"), (icon::CROWN, "Bow")],
    &[(icon::SPARKLE, "Happy Dance"), (icon::MASK, "Evil Laugh"), (icon::POINT, "Point"), (icon::RAIN, "Cry"), (icon::PRAY, "Beg"), (icon::TARGET, "Taunt"), (icon::HEART, "Smitten")],
    &[(icon::BELL, "Yell"), (icon::FIST, "Pound Your Chest"), (icon::EYE, "Take a Picture"), (icon::CARD, "Read"), (icon::PHONE, "On the Phone"), (icon::MICROPHONE, "Radio"), (icon::HEART, "Blow a Kiss")],
];
const POSES: [&[(&str, &str)]; 2] = [
    &[(icon::CHAIR, "Sit"), (icon::ARMS, "Hands Up"), (icon::SHIELD, "Cross Your Arms"), (icon::PERSON, "At Ease"), (icon::STAR, "Heroic Pose"), (icon::PRAY, "Kneel"), (icon::DOWN, "Crouch")],
    &[(icon::BED, "Rest on Your Back"), (icon::MOON, "Sleep"), (icon::AID, "Wounded"), (icon::TAI_CHI, "Yoga"), (icon::FIRE, "Meditate (Saint Walker)"), (icon::BOOT, "Superhero Landing"), (icon::SWORD, "Boxing Stance")],
];
const PHRASES: [(&str, &str); 7] = [(icon::WAVE, "Hey!"), (icon::WALK, "Follow me."), (icon::RUN, "Let's go!"), (icon::SIREN, "I need help!"), (icon::CHECK, "Yes."), (icon::CROSS, "No."), (icon::HANDSHAKE, "Thank you.")];

/// What can be picked: the sign, the name, what the server calls it, and the ways there are. The last ones are in the server's lists.
const STANDS: [&str; 18] = ["Batman", "General Zod", "Black Adam", "Darkseid", "The Joker", "Harley Quinn", "Catwoman", "Cheetah", "Lex Luthor", "Big Bruiser (Bane)", "Aquaman", "Cyborg", "Zatanna", "John Constantine", "The Batman Who Laughs", "The Penguin", "Two-Face", "Gorilla Grodd"];
const FLIES: [&str; 9] = ["New Flying Moves", "Sinestro", "Antimon", "Glomulus", "Flight Style 5", "Flight Style 6", "Flight Style 7", "Flight Style 8", "Flight Style 10"];
const PARTS: [(&str, &str, &str); 7] = [(icon::PERSON, "Stance", "stand"), (icon::WALK, "Walk", "walk"), (icon::SHIELD, "Block", "block"), (icon::EYE, "Heat Vision", "eyes"), (icon::LEAPS, "Flying", "style"), (icon::CLOUDS, "Hovering", "hover"), (icon::DOWN, "Landing", "landing")];
/// So many of them are on the wheel at a time, besides what leads on.
const AT_A_TIME: usize = 6;

/// The names of all ways to do one of `PARTS`.
fn ways(part: usize) -> &'static [String] {
    static ALL: std::sync::LazyLock<Vec<Vec<String>>> = std::sync::LazyLock::new(|| {
        let roles: Value = serde_json::from_str(include_str!("../../../server/world/roles.json")).unwrap_or_default();
        let listed = |word: &str| roles[word].as_array().into_iter().flatten().filter_map(|one| one["name"].as_str().map(str::to_owned)).collect::<Vec<_>>();
        let named = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        PARTS.iter().map(|part| match part.2 {
            "stand" => named(&STANDS),
            "walk" => listed("gaits"),
            "block" => listed("blocks"),
            "eyes" => listed("eyes"),
            "style" => named(&FLIES),
            "hover" => listed("hovers"),
            _ => listed("landings"),
        }).collect()
    });
    ALL.get(part).map_or(&[], Vec::as_slice)
}

fn styles(part: usize, from: usize) -> Vec<Slice> {
    let (sign, _, word) = PARTS[part.min(PARTS.len() - 1)];
    let picks = |name: Option<&str>| Does::Pick(if word == "style" { json!({"do": "style", "name": name}) } else { json!({"do": "stance", "part": word, "name": name}) });
    let all = ways(part);
    let mut out: Vec<Slice> = vec![(icon::AGAIN, "As Usual", picks(None))];
    out.extend(all.iter().skip(from).take(AT_A_TIME).map(|name| (sign, name.as_str(), picks(Some(name)))));
    if all.len() > AT_A_TIME {
        out.push((icon::RIGHT, "More", Does::Open(Page::Style(part, if from + AT_A_TIME >= all.len() { 0 } else { from + AT_A_TIME }))));
    }
    out
}

/// How far out the wheel begins and ends.
const RING: [f32; 2] = [82., 208.];

fn slices(page: Page, friend: Option<&(u64, String)>) -> Vec<Slice> {
    let role = |all: &[(&'static str, &'static str)]| all.iter().map(|(sign, name)| (*sign, *name, Does::Send(json!({"do": "role", "name": name})))).collect::<Vec<Slice>>();
    let who = friend.map_or(0, |friend| friend.0);
    let grab = |how: &str| Does::Send(json!({"do": "grab", "who": who, "how": how}));
    match page {
        Page::Main => vec![
            (icon::SMILE, "Emotes", Does::Open(Page::Emotes(0))), (icon::PERSON, "Poses", Does::Open(Page::Poses(0))), (icon::CHAT, "Say Something", Does::Open(Page::Phrases)), (icon::DICE, "Roll the Dice", Does::Send(json!({"do": "say", "kind": "roll"}))),
            (icon::PHONE, "Phone", Does::Phone), (icon::AGAIN, "Suit Up / Civilian", Does::Send(json!({"do": "look-change"}))), (icon::STOP, "Stop", Does::Send(json!({"do": "role-stop"}))),
            (icon::TAI_CHI, "Animations", Does::Open(Page::Styles)), (icon::SURFS, "Silver Surfboard", Does::Send(json!({"do": "surf"}))), (icon::SWING, "Web Swinging", Does::Send(json!({"do": "web"}))), (icon::CAR, "Cars", Does::Open(Page::Cars)), (icon::FILM, "Free Cam", Does::FreeCam), (icon::TARGET, if crate::hook::held() { "Put Away Hook" } else { "Grappling Hook" }, Does::Tool),
            if social::holds().is_some() { (icon::GRAB, "Your Friend", Does::Open(Page::Holding)) } else { (icon::USERS, "Your Friend", Does::Open(Page::Friend)) },
        ],
        Page::Emotes(n) => role(EMOTES[n % EMOTES.len()]).into_iter().chain([(icon::RIGHT, "More", Does::Open(Page::Emotes((n + 1) % EMOTES.len())))]).collect(),
        Page::Poses(n) => role(POSES[n % POSES.len()]).into_iter().chain([(icon::RIGHT, "More", Does::Open(Page::Poses((n + 1) % POSES.len())))]).collect(),
        Page::Styles => PARTS.iter().enumerate().map(|(n, (sign, name, _))| (*sign, *name, Does::Open(Page::Style(n, 0)))).chain([(icon::AGAIN, "Everything as Usual", Does::Pick(json!({"do": "stance-none"})))]).collect(),
        Page::Style(part, from) => styles(part, from),
        Page::Phrases => PHRASES.iter().map(|(sign, text)| (*sign, *text, Does::Send(json!({"do": "say", "kind": "say", "text": text})))).chain([(icon::MICROPHONE, "Type Something", Does::Type)]).collect(),
        Page::Cars => crate::scene::KINDS.iter().filter(|one| one.0 == "Vehicles").map(|one| (icon::CAR, one.2, Does::Car(one.1))).collect(),
        Page::Friend => vec![
            (icon::UP, "Lift Overhead", grab("lift")), (icon::HEART, "Carry in Your Arms", grab("arms")), (icon::GRAB, "Grab by the Collar", grab("collar")), (icon::ARMS, "On My Shoulders", grab("ride")),
            (icon::GIVE, "Give $100", Does::Send(json!({"do": "give", "who": who, "cash": 100}))), (icon::COINS, "Give $1,000", Does::Send(json!({"do": "give", "who": who, "cash": 1000}))), (icon::WAVE, "Wave", Does::Send(json!({"do": "role", "name": "Wave"}))),
            (icon::HANDSHAKE, "Hand Something Over", Does::Send(json!({"do": "role", "name": "Hand Over"}))),
        ],
        Page::Holding => vec![
            (icon::THROW, "Throw", Does::Throw(false)), (icon::CITY, "Throw Across the City", Does::Throw(true)), (icon::FIRE, "Slam Down", Does::Slam), (icon::DOWN, "Put Down", Does::Send(json!({"do": "put-down"}))),
            (icon::UP, "Lift Overhead", grab("lift")), (icon::HEART, "Carry in Your Arms", grab("arms")), (icon::GRAB, "Grab by the Collar", grab("collar")), (icon::ARMS, "On My Shoulders", grab("ride")),
        ],
    }
}

/// Which of so many is meant. None: the hand is in the middle.
fn picked(points: Vec2, many: usize) -> Option<usize> {
    (points.length() > 34. && many > 0).then(|| {
        let turn = points.x.atan2(-points.y) / std::f32::consts::TAU;
        ((turn * many as f32).round() as i32).rem_euclid(many as i32) as usize
    })
}

pub fn is_open() -> bool {
    OPEN.load(Relaxed)
}

/// The wheel is there, or a line is typed.
pub fn is_busy() -> bool {
    is_open() || TYPES.load(Relaxed)
}

/// The mouse belongs to the wheel.
pub fn takes_mouse() -> bool {
    is_open() && !TYPES.load(Relaxed)
}

pub fn open(page: Page, friend: Option<(u64, String)>) {
    phone::close();
    if let Ok(mut wheel) = NOW.lock() {
        let friend = friend.or_else(social::holds).or_else(social::near);
        *wheel = Some(Wheel { page, friend, points: Vec2::ZERO, since: now() });
        OPEN.store(true, Relaxed);
    }
}

pub fn close() {
    OPEN.store(false, Relaxed);
    if let Ok(mut wheel) = NOW.lock() {
        *wheel = None;
    }
}

fn toggle() {
    if is_open() { close() } else { open(Page::Main, None) }
}

pub fn moved(x: i32, y: i32) {
    if let Some(wheel) = NOW.lock().ok().as_mut().and_then(|wheel| wheel.as_mut()) {
        wheel.points += vec2(x as f32, y as f32) * 0.8;
        if wheel.points.length() > 130. {
            wheel.points = wheel.points.normalized() * 130.;
        }
    }
}

fn type_something() {
    close();
    phone::close();
    if let Ok(mut typed) = TYPED.lock() {
        *typed = Some(String::new());
        TYPES.store(true, Relaxed);
    }
}

fn does(what: Does, friend: Option<(u64, String)>) {
    match what {
        Does::Send(command) => {
            close();
            social::tell(command);
        }
        Does::Pick(command) => {
            hud::say(icon::CHECK, &command["name"].as_str().map_or("As usual again.".to_owned(), |name| format!("{name}.")));
            social::tell(command);
        }
        Does::Open(Page::Friend) if friend.is_none() => {
            close();
            hud::say(icon::USERS, "None of your friends is close enough.");
        }
        Does::Open(page) => open(page, friend),
        Does::Type => type_something(),
        Does::Phone => {
            close();
            phone::open();
        }
        Does::Throw(far) => {
            close();
            social::throw(far);
        }
        Does::Car(kind) => {
            close();
            crate::scene::brings(kind, 0);
        }
        Does::Tool => {
            close();
            crate::scene::tool();
        }
        Does::FreeCam => {
            close();
            crate::view::frees(!crate::view::is_free());
        }
        Does::Slam => {
            close();
            social::slam();
        }
    }
}

fn confirm(which: Option<usize>) {
    let picks = NOW.lock().ok().and_then(|wheel| {
        let wheel = wheel.as_ref()?;
        let all = slices(wheel.page, wheel.friend.as_ref());
        let which = which.or_else(|| picked(wheel.points, all.len()))?;
        Some((all.get(which)?.2.clone(), wheel.friend.clone()))
    });
    if let Some((what, friend)) = picks {
        does(what, friend);
    }
}

fn back() {
    let page = NOW.lock().ok().and_then(|wheel| wheel.as_ref().map(|wheel| wheel.page));
    match page {
        Some(Page::Main | Page::Friend) | None => close(),
        Some(Page::Style(..)) => open(Page::Styles, None),
        _ => open(Page::Main, None),
    }
}

/// What was typed is said: "/me waves", "/do the door is open", "/roll", or just so.
fn spoken(line: &str) -> Option<Value> {
    let line = line.trim();
    let (kind, text) = match line.split_once(' ').unwrap_or((line, "")) {
        ("/me", rest) => ("me", rest),
        ("/do", rest) => ("do", rest),
        ("/roll" | "/dice", _) => return Some(json!({"do": "say", "kind": "roll"})),
        _ => ("say", line),
    };
    (!text.trim().is_empty()).then(|| json!({"do": "say", "kind": kind, "text": text.trim()}))
}

/// Something else has the picture now.
pub fn closes_all() {
    close();
    phone::close();
}

/// A key or a mouse button. True: it was for this, and the game must not hear of it.
pub fn key(message: u32, w: usize, again: bool) -> bool {
    if TYPES.load(Relaxed) {
        return types(message, w);
    }
    let press = message == WM_KEYDOWN && !again;
    if is_open() && matches!(message, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP) {
        match message {
            WM_LBUTTONDOWN => confirm(None),
            WM_RBUTTONDOWN => back(),
            _ => {}
        }
        return true;
    }
    if !matches!(message, WM_KEYDOWN | WM_KEYUP) {
        return false;
    }
    let ours = [VK_F1, VK_F2, VK_F3].map(usize::from).contains(&w);
    if ours {
        if press {
            match w as u16 {
                VK_F1 => {
                    close();
                    phone::toggle();
                }
                VK_F2 => {
                    phone::close();
                    toggle();
                }
                _ => type_something(),
            }
        }
        return true;
    }
    if phone::is_open() {
        let known = [VK_UP, VK_DOWN, VK_LEFT, VK_RIGHT, VK_RETURN, VK_ESCAPE, VK_BACK].map(usize::from).contains(&w) || w == usize::from(b'E');
        if known && message == WM_KEYDOWN {
            phone::key(match w as u16 {
                VK_UP => phone::Key::Up,
                VK_DOWN => phone::Key::Down,
                VK_LEFT => phone::Key::Left,
                VK_RIGHT => phone::Key::Right,
                VK_ESCAPE | VK_BACK => phone::Key::Back,
                _ => phone::Key::Does,
            });
        }
        return known;
    }
    if is_open() {
        let digit = (usize::from(b'1')..=usize::from(b'8')).contains(&w).then(|| w - usize::from(b'1'));
        let known = digit.is_some() || w == usize::from(b'E') || [VK_RETURN, VK_ESCAPE, VK_BACK].map(usize::from).contains(&w);
        if known && press {
            match w as u16 {
                VK_ESCAPE | VK_BACK => back(),
                _ => confirm(digit),
            }
        }
        return known;
    }
    false
}

/// Letters for what the hero says.
fn types(message: u32, w: usize) -> bool {
    let Ok(mut typed) = TYPED.lock() else { return false };
    let Some(line) = typed.as_mut() else { return false };
    match message {
        WM_CHAR => {
            if let Some(letter) = u8::try_from(w).ok().filter(|letter| (32..127).contains(letter) || *letter >= 160).map(char::from) {
                if line.chars().count() < 120 {
                    line.push(letter);
                }
            }
            true
        }
        WM_KEYDOWN => {
            match w as u16 {
                VK_BACK => drop(line.pop()),
                VK_RETURN | VK_ESCAPE => {
                    if let Some(said) = spoken(line).filter(|_| w == usize::from(VK_RETURN)) {
                        social::tell(said);
                    }
                    *typed = None;
                    TYPES.store(false, Relaxed);
                }
                _ => {}
            }
            // What makes a letter has to go on, or there never is one: whoever asks for the letter is this very window.
            true
        }
        // A key that was down before is let go.
        _ => false,
    }
}

/// The controller. What is left of it is for the game.
pub fn pad(pad: &mut XINPUT_GAMEPAD) {
    struct Held {
        up: Option<u64>,
        down: Option<u64>,
        last: u16,
        waits: bool,
        /// A short press the game gets after all, until then.
        again: (u16, u64),
    }
    static HELD: Mutex<Held> = Mutex::new(Held { up: None, down: None, last: 0, waits: false, again: (0, 0) });
    const LONG: u64 = 320;
    let Ok(mut held) = HELD.lock() else { return };
    let (now, buttons) = (now(), pad.wButtons);
    let fresh = buttons & !std::mem::replace(&mut held.last, buttons);
    let stick = vec2(f32::from(pad.sThumbRX), -f32::from(pad.sThumbRY)) / 32767.;
    let quiet = |pad: &mut XINPUT_GAMEPAD| (pad.wButtons, pad.bLeftTrigger, pad.bRightTrigger, pad.sThumbRX, pad.sThumbRY) = (0, 0, 0, 0, 0);
    if is_open() {
        if stick.length() > 0.4 {
            if let Some(wheel) = NOW.lock().ok().as_mut().and_then(|wheel| wheel.as_mut()) {
                wheel.points = stick * 120.;
            }
        }
        if fresh & XINPUT_GAMEPAD_A != 0 {
            confirm(None);
        } else if fresh & XINPUT_GAMEPAD_B != 0 {
            back();
        } else if fresh & XINPUT_GAMEPAD_DPAD_UP != 0 {
            close();
        }
        (held.waits, held.up, held.down) = (true, None, None);
        return quiet(pad);
    }
    if phone::is_open() {
        for (button, key) in [(XINPUT_GAMEPAD_DPAD_UP, phone::Key::Up), (XINPUT_GAMEPAD_DPAD_DOWN, phone::Key::Down), (XINPUT_GAMEPAD_DPAD_LEFT, phone::Key::Left), (XINPUT_GAMEPAD_DPAD_RIGHT, phone::Key::Right), (XINPUT_GAMEPAD_A, phone::Key::Does), (XINPUT_GAMEPAD_B, phone::Key::Back)] {
            if fresh & button != 0 {
                phone::key(key);
            }
        }
        (held.waits, held.up, held.down) = (true, None, None);
        // The hero may look about and walk while it holds its phone.
        let (rx, ry) = (pad.sThumbRX, pad.sThumbRY);
        quiet(pad);
        return (pad.sThumbRX, pad.sThumbRY) = (rx, ry);
    }
    if held.waits {
        // The button that picked something is no order for the game.
        held.waits = buttons != 0;
        pad.wButtons = 0;
        return;
    }
    for (button, wheel) in [(XINPUT_GAMEPAD_DPAD_UP, true), (XINPUT_GAMEPAD_DPAD_DOWN, false)] {
        let since = if wheel { held.up } else { held.down };
        let next = match (buttons & button != 0, since) {
            (true, None) => Some(now),
            (true, Some(since)) if now - since >= LONG => {
                held.waits = true;
                if wheel { open(if social::holds().is_some() { Page::Holding } else { Page::Main }, None) } else { phone::open() }
                None
            }
            (true, since) => since,
            (false, Some(_)) => {
                held.again = (button, now + 90);
                None
            }
            (false, None) => None,
        };
        if wheel { held.up = next } else { held.down = next }
        pad.wButtons &= !button;
    }
    if now < held.again.1 {
        pad.wButtons |= held.again.0;
    }
}

/// A piece of the ring from one turn to another, a little apart from the next.
fn piece(middle: Pos2, [from, to]: [f32; 2], [a, b]: [f32; 2], [inner, outer]: [Color32; 2]) -> Mesh {
    let mut mesh = Mesh::default();
    const STEPS: usize = 14;
    for n in 0..=STEPS {
        let share = n as f32 / STEPS as f32;
        for (far, colour) in [(from, inner), (to, outer)] {
            // As far apart inside as outside.
            let gap = 2.2 / far;
            let turn = (a + gap) + (b - a - 2. * gap) * share;
            mesh.colored_vertex(middle + vec2(turn.sin(), -turn.cos()) * far, colour);
        }
        if n > 0 {
            let k = 2 * n as u32;
            mesh.add_triangle(k - 2, k - 1, k + 1);
            mesh.add_triangle(k - 2, k + 1, k);
        }
    }
    mesh
}

pub fn draw(ui: &Ui) {
    if TYPES.load(Relaxed) {
        return line(ui);
    }
    let Ok(wheel) = NOW.lock() else { return };
    let Some(wheel) = wheel.as_ref().filter(|_| is_open()) else { return };
    let (all, paint) = (ui.max_rect(), ui.painter());
    let (middle, some) = (all.center(), slices(wheel.page, wheel.friend.as_ref()));
    let grows = 1. - (1. - ((now() - wheel.since) as f32 / 130.).min(1.)).powi(3);
    let which = picked(wheel.points, some.len());
    let ring = [RING[0] * grows, RING[1] * grows];
    paint.circle_filled(middle, ring[1] + 9.0, Color32::from_black_alpha((70. * grows) as u8));
    let wide = std::f32::consts::TAU / some.len().max(1) as f32;
    for (n, (sign, name, _)) in some.iter().enumerate() {
        let (turn, on) = (n as f32 * wide, which == Some(n));
        let colours = if on { [Color32::from_rgba_unmultiplied(28, 104, 206, 235), Color32::from_rgba_unmultiplied(84, 176, 255, 245)] } else { [Color32::from_rgba_unmultiplied(8, 18, 32, 226), Color32::from_rgba_unmultiplied(16, 34, 58, 214)] };
        paint.add(Shape::mesh(piece(middle, if on { [ring[0] - 2., ring[1] + 7.] } else { ring }, [turn - wide / 2., turn + wide / 2.], colours)));
        let at = middle + vec2(turn.sin(), -turn.cos()) * (ring[0] + ring[1]) / 2.0;
        words(ui, at + vec2(0.0, -10.0), Align2::CENTER_CENTER, sign, icons(if on { 32.0 } else { 27.0 }), if on { Color32::WHITE } else { SOFT });
        // Long names in two lines.
        let lines: Vec<&str> = match name.len() > 12 {
            true => name.char_indices().filter(|one| one.1 == ' ').min_by_key(|one| one.0.abs_diff(name.len() / 2)).map_or(vec![*name], |space| vec![&name[..space.0], &name[space.0 + 1..]]),
            false => vec![*name],
        };
        for (k, part) in lines.iter().enumerate() {
            words(ui, at + vec2(0.0, 17.0 + 12.5 * k as f32), Align2::CENTER_CENTER, part, FontId::proportional(11.5), if on { Color32::WHITE } else { SOFT });
        }
    }
    paint.circle(middle, ring[0] - 8.0, Color32::from_rgba_unmultiplied(6, 14, 26, 232), Stroke::new(1.5, Color32::from_rgba_unmultiplied(150, 196, 240, 120)));
    if let Some(which) = which {
        let turn = which as f32 * wide;
        let (way, side) = (vec2(turn.sin(), -turn.cos()), vec2(turn.cos(), turn.sin()));
        let tip = middle + way * (ring[0] - 4.0);
        paint.add(Shape::convex_polygon(vec![tip, tip - way * 11.0 + side * 8.0, tip - way * 11.0 - side * 8.0], hud::BLUES[0], Stroke::NONE));
    }
    let title = match wheel.page {
        Page::Main => "ROLEPLAY",
        Page::Emotes(_) => "EMOTES",
        Page::Poses(_) => "POSES",
        Page::Styles => "ANIMATIONS",
        Page::Style(part, _) => PARTS[part.min(PARTS.len() - 1)].1,
        Page::Phrases => "SAY", Page::Cars => "CARS",
        Page::Friend | Page::Holding => "FRIEND",
    };
    words(ui, middle + vec2(0.0, -20.0), Align2::CENTER_CENTER, title, square(12.0), hud::BLUES[0]);
    let below = match (&wheel.page, &wheel.friend) {
        (Page::Friend | Page::Holding, Some(friend)) => friend.1.chars().take(14).collect(),
        _ => which.and_then(|which| some.get(which)).map_or("Pick one", |one| one.1).chars().take(16).collect::<String>(),
    };
    words(ui, middle + vec2(0.0, 1.0), Align2::CENTER_CENTER, &below, FontId::proportional(13.0), TEXT);
    let (yes, no) = if crate::pad::in_hand().is_some() { ("A", "B") } else { ("CLICK", "ESC") };
    words(ui, middle + vec2(0.0, 25.0), Align2::CENTER_CENTER, &format!("{yes}: do it   {no}: back"), FontId::proportional(9.5), MUTED);
}

/// The line that is being typed.
fn line(ui: &Ui) {
    let typed = TYPED.lock().ok().and_then(|typed| typed.clone()).unwrap_or_default();
    let (all, paint) = (ui.max_rect(), ui.painter());
    let place = Rect::from_center_size(pos2(all.center().x, all.top() + all.height() * 0.76), vec2(560.0, 44.0));
    paint.rect_filled(place, 12.0, Color32::from_rgba_unmultiplied(6, 14, 26, 232));
    paint.rect_stroke(place, 12.0, Stroke::new(1.3, hud::BLUES[0]), StrokeKind::Inside);
    words(ui, pos2(place.left() + 24.0, place.center().y), Align2::CENTER_CENTER, icon::CHAT, icons(20.0), hud::BLUES[0]);
    let blinks = if now() / 450 % 2 == 0 { "|" } else { " " };
    let shown: String = typed.chars().rev().take(62).collect::<Vec<_>>().into_iter().rev().collect();
    if typed.is_empty() {
        words(ui, pos2(place.left() + 46.0, place.center().y), Align2::LEFT_CENTER, &format!("{blinks} Say something over your head"), FontId::proportional(16.0), MUTED);
    } else {
        words(ui, pos2(place.left() + 46.0, place.center().y), Align2::LEFT_CENTER, &format!("{shown}{blinks}"), FontId::proportional(16.0), TEXT);
    }
    words(ui, pos2(place.center().x, place.bottom() + 12.0), Align2::CENTER_CENTER, "/me does something     /do describes something     /roll throws dice     ENTER says it     ESC leaves", FontId::proportional(11.0), SOFT);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hand_points_at_the_right_one() {
        assert_eq!(picked(Vec2::ZERO, 8), None);
        // Up is the first, then around by the clock.
        for (way, which) in [(vec2(0., -100.), 0), (vec2(100., -100.), 1), (vec2(100., 0.), 2), (vec2(0., 100.), 4), (vec2(-100., 0.), 6), (vec2(-30., -100.), 0), (vec2(-100., -90.), 7)] {
            assert_eq!(picked(way, 8), Some(which), "{way:?}");
        }
    }

    #[test]
    fn a_line_is_said_the_way_it_begins() {
        assert_eq!(spoken("/me waves at you").unwrap(), json!({"do": "say", "kind": "me", "text": "waves at you"}));
        assert_eq!(spoken(" Hello there ").unwrap(), json!({"do": "say", "kind": "say", "text": "Hello there"}));
        assert_eq!(spoken("/roll").unwrap()["kind"], "roll");
        assert!(spoken("/me ").is_none() && spoken("  ").is_none());
    }

    #[test]
    fn every_page_has_something_for_all_eight() {
        let friend = (2, "Friend".to_owned());
        for page in [Page::Main, Page::Emotes(0), Page::Emotes(1), Page::Emotes(2), Page::Poses(0), Page::Poses(1), Page::Phrases, Page::Cars, Page::Friend, Page::Holding] {
            assert_eq!(slices(page, Some(&friend)).len(), match page { Page::Main => 14, Page::Cars => 10, _ => 8 }, "{page:?}");
        }
        assert_eq!(slices(Page::Friend, Some(&friend))[0].2, Does::Send(json!({"do": "grab", "who": 2, "how": "lift"})));
    }

    #[test]
    fn every_way_to_move_can_be_reached() {
        for (part, (_, name, _)) in PARTS.iter().enumerate() {
            let (all, mut from, mut met) = (ways(part), 0, Vec::new());
            assert!(!all.is_empty(), "nothing to pick for {name}");
            loop {
                let page = styles(part, from);
                assert!(page.len() <= 8 && page[0].1 == "As Usual");
                met.extend(page.iter().filter(|one| matches!(&one.2, Does::Pick(command) if command["name"].is_string())).map(|one| one.1));
                match page.last().map(|one| one.2.clone()) {
                    Some(Does::Open(Page::Style(_, next))) if next != 0 => from = next,
                    _ => break,
                }
            }
            assert_eq!(met, all.iter().map(String::as_str).collect::<Vec<_>>(), "{name}");
        }
        assert!(ways(2).len() >= 6 && ways(3).len() >= 5);
    }

    #[test]
    fn a_short_press_is_the_games_and_a_long_one_ours() {
        let mut up = unsafe { std::mem::zeroed::<XINPUT_GAMEPAD>() };
        up.wButtons = XINPUT_GAMEPAD_DPAD_UP;
        let sees = |pad: &XINPUT_GAMEPAD| {
            let mut pad = *pad;
            super::pad(&mut pad);
            pad.wButtons
        };
        let none = unsafe { std::mem::zeroed::<XINPUT_GAMEPAD>() };
        assert_eq!(sees(&none), 0);
        assert_eq!(sees(&up), 0, "nobody knows yet");
        assert_eq!(sees(&none), XINPUT_GAMEPAD_DPAD_UP, "it was a short one");
        std::thread::sleep(std::time::Duration::from_millis(120));
        assert_eq!(sees(&none), 0);
        sees(&up);
        std::thread::sleep(std::time::Duration::from_millis(340));
        assert_eq!((sees(&up), is_open()), (0, true));
        close();
        assert_eq!((sees(&up), is_open()), (0, false), "still down from before");
        sees(&none);
    }
}
