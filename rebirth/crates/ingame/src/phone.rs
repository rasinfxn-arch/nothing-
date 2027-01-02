//! The hero's phone, for playing a role: friends, work, the bank, places to go out to, somebody to come along. It opens with F1, by holding
//! down on the controller's cross, or from the wheel. The arrow keys or the cross pick, Enter, E or A does it, and Esc or B goes back.
use crate::hud::{self, thousands, words};
use crate::inside::now;
use crate::{clock, form, graphics, jobs, life, peers, picks, social, wheel};
use egui::{pos2, vec2, Align2, Color32, FontId, Rect, Shape, Stroke, StrokeKind, Ui};
use look::*;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

const CITIES: [&str; 2] = ["Metropolis", "Gotham"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum App {
    Home,
    Contacts,
    /// One of the friends.
    Friend(u64),
    Work,
    Bank,
    Places,
    /// One sort of place.
    Sort(usize),
    Company,
    Style,
    Weather,
    /// What time it is in both cities, and one of them.
    Time,
    City(usize),
    Villains,
    /// Who one can become: the bosses, the heroes or the villains (`picks::PAGES`).
    Select(usize),
    Settings,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Does,
    Back,
}

#[derive(Clone, PartialEq, Debug)]
enum Does {
    Nothing,
    Open(App),
    /// The phone goes away after this, or stays.
    Send(Value, bool),
    Wheel,
    Display,
    Photo,
    Wardrobe,
}

struct Row {
    sign: &'static str,
    name: String,
    note: String,
    colour: Color32,
    does: Does,
}

struct Phone {
    app: App,
    /// The way back: where one was, and what was picked there.
    before: Vec<(App, usize)>,
    pick: usize,
    since: u64,
}

static NOW: Mutex<Option<Phone>> = Mutex::new(None);
static OPEN: AtomicBool = AtomicBool::new(false);
/// Until then nothing of ours is in the picture.
static PHOTO: AtomicU64 = AtomicU64::new(0);

const PLACES: [(&str, &str, &[(&str, &str)]); 5] = [
    (icon::CITY, "Cities", &[("Metropolis", "METROPOLIS/MMET101/MMET101"), ("Gotham City", "GOTHAM/MGOT101/MGOT101"), ("Bludhaven", "ADVENTUREZONES/MADV109/MADV109"), ("Coast City", "ADVENTUREZONES/MADV114/MADV114"), ("Dakota", "ADVENTUREZONES/MADV143/MADV143"), ("Khandaq", "ADVENTUREZONES/MADV111/MADV111")]),
    (icon::MUSIC, "Food, Drinks and Music", &[("Diner", "PLAYROOMS/MPYR0235/MPYR0235"), ("Night Club", "PLAYROOMS/MPYR0105/MPYR0105"), ("Iceberg Lounge", "PLAYROOMS/MPYR0254/MPYR0254"), ("Taproom", "PLAYROOMS/MPYR0134/MPYR0134"), ("Symphony Hall", "PLAYROOMS/MPYR0116/MPYR0116"), ("Art Museum", "PLAYROOMS/MPYR0201/MPYR0201")]),
    (icon::SIREN, "Work and the Law", &[("Front Desk", "PLAYROOMS/MPYR0153/MPYR0153"), ("Prison", "LOCALES/MLOC139/MLOC139"), ("Arkham Asylum", "LOCALES/MLOC107/MLOC107"), ("Medical Wing", "PLAYROOMS/MPYR0213/MPYR0213"), ("Parking Garage", "PLAYROOMS/MPYR0216/MPYR0216"), ("Cathedral", "PLAYROOMS/MPYR0343/MPYR0343")]),
    (icon::HOME, "Homes", &[("Penthouse", "HIDEOUTS/MHDT0110/MHDT0110"), ("Mansion with a Cave", "HIDEOUTS/MHDT0126/MHDT0126"), ("Cabin", "PLAYROOMS/MPYR0275/MPYR0275")]),
    (icon::SHIELD, "Headquarters", &[("League Hall", "HIDEOUTS/MHDT0120/MHDT0120"), ("Batcave", "LOCALES/MLOC109/MLOC109")]),
];
const COMPANY: [&str; 10] = ["Black Canary", "Green Arrow", "Supergirl", "Batman", "Huntress", "Hawkgirl", "The Flash", "Superman", "Kilowog", "Superboy"];
/// How many lines there is room for, and how many apps are beside each other.
const LINES: usize = 7;
const ACROSS: usize = 4;
/// Rows of faces on a page to pick somebody.
const DEEP: usize = 5;

const TEAL_: Color32 = Color32::from_rgb(52, 199, 176);
const BLUE: Color32 = Color32::from_rgb(74, 144, 255);
const PINK: Color32 = Color32::from_rgb(255, 98, 146);
const ORANGE: Color32 = Color32::from_rgb(255, 159, 64);
const VIOLET: Color32 = Color32::from_rgb(160, 120, 255);
const LEAF: Color32 = Color32::from_rgb(88, 204, 110);
const GREY: Color32 = Color32::from_rgb(120, 136, 160);

fn row(sign: &'static str, name: impl Into<String>, note: impl Into<String>, colour: Color32, does: Does) -> Row {
    Row { sign, name: name.into(), note: note.into(), colour, does }
}

fn rows(app: App) -> Vec<Row> {
    let friends = || peers::crew();
    let cash = hud::me().map_or(0, |me| me.cash);
    let send = |what: Value| Does::Send(what, true);
    match app {
        App::Home => vec![
            row(icon::USERS, "Contacts", "", LEAF, Does::Open(App::Contacts)), row(icon::WORK, "Jobs", "", ORANGE, Does::Open(App::Work)), row(icon::BANK, "Bank", "", TEAL_, Does::Open(App::Bank)),
            row(icon::MAP, "Places", "", BLUE, Does::Open(App::Places)), row(icon::SMILE, "Emotes", "", PINK, Does::Wheel), row(icon::SHIELD, "Company", "", VIOLET, Does::Open(App::Company)),
            row(icon::AGAIN, "Style", "", PINK, Does::Open(App::Style)), row(icon::SKULL, "Boss Select", "", hud::REDS[0], Does::Open(App::Select(0))),
            row(icon::SHIELD, "Hero Select", "", BLUE, Does::Open(App::Select(1))), row(icon::MASK, "Villain Select", "", Color32::from_rgb(142, 52, 196), Does::Open(App::Select(2))), row(icon::FIST, "Boss Fights", "", ORANGE, Does::Open(App::Villains)), row(icon::RAIN, "Weather", "", BLUE, Does::Open(App::Weather)),
            row(icon::EYE, "Photo", "", GREY, Does::Photo), row(icon::DICE, "Dice", "", ORANGE, send(json!({"do": "say", "kind": "roll"}))), row(icon::GEAR, "Settings", "", GREY, Does::Open(App::Settings)),
        ],
        App::Contacts => {
            let all: Vec<Row> = friends().into_iter().map(|friend| row(icon::USERS, friend.name, friend.place.unwrap_or_else(|| "On this map".into()), LEAF, Does::Open(App::Friend(friend.who)))).collect();
            if all.is_empty() { vec![row(icon::USERS, "Nobody is online", "Friends show up by themselves", GREY, Does::Nothing)] } else { all }
        }
        App::Friend(who) => {
            let gives = |much: i64| row(icon::GIVE, format!("Give ${}", thousands(much)), if cash >= much { "Right away" } else { "You don't have that much" }, TEAL_, if cash >= much { Does::Send(json!({"do": "give", "who": who, "cash": much}), false) } else { Does::Nothing });
            vec![row(icon::MAP_PIN, "Go to Them", "Wherever they are", BLUE, send(json!({"do": "meet", "who": who}))), gives(100), gives(1000), gives(10_000), row(icon::WAVE, "Wave", "", PINK, send(json!({"do": "role", "name": "Wave"})))]
        }
        App::Work => {
            let job = |sign, name: &str, title: &str, note: &str| row(sign, title, if jobs::name().as_deref() == Some(title) { "Your job right now" } else { note }, ORANGE, send(json!({"do": "job", "name": name})));
            vec![
                job(icon::PACKAGE, "courier", "Courier", "Parcels, against the clock"), job(icon::AID, "medic", "First Responder", "Help hurt citizens"), job(icon::FLAG, "race", "Sky Race", "Ten rings over the roofs"),
                row(icon::SIREN, "City Patrol", "Stop crimes as they happen", hud::REDS[0], send(json!({"do": "patrol", "on": true}))), row(icon::STOP, "Clock Out", "No more work for today", GREY, send(json!({"do": "clock-out"}))),
            ]
        }
        App::Bank => {
            let mut all = vec![row(icon::WALLET, format!("${}", thousands(cash)), "In your account", TEAL_, Does::Nothing)];
            all.extend(friends().into_iter().map(|friend| row(icon::GIVE, format!("Send {} $500", friend.name), if cash >= 500 && friend.place.is_none() { "Right away" } else { "Not possible right now" }, LEAF, if cash >= 500 && friend.place.is_none() { Does::Send(json!({"do": "give", "who": friend.who, "cash": 500}), false) } else { Does::Nothing })));
            all
        }
        App::Places => PLACES.iter().enumerate().map(|(n, (sign, name, all))| row(sign, *name, format!("{} places", all.len()), BLUE, Does::Open(App::Sort(n)))).collect(),
        App::Sort(n) => PLACES.get(n).into_iter().flat_map(|sort| sort.2.iter().map(|(name, map)| row(sort.0, *name, "Go there now", BLUE, send(json!({"do": "map", "map": map}))))).collect(),
        App::Company => std::iter::once(row(icon::HOME, "Send Them Home", "You are on your own again", GREY, send(json!({"do": "sidekick"})))).chain(std::iter::once(row(icon::USERS, "Fill This Place", "People come and sit down", LEAF, send(json!({"do": "guests"})))))
            .chain(COMPANY.iter().map(|name| row(icon::SHIELD, *name, "Comes along with you", VIOLET, send(json!({"do": "sidekick", "name": name}))))).collect(),
        App::Style => vec![
            row(icon::STAR, "Wardrobe", "Suits, clothes, colors, outfits (or press F5)", hud::GOLD, Does::Wardrobe),
            row(icon::AGAIN, "Change Clothes", "Suit or civilian", PINK, send(json!({"do": "look-change"}))), row(icon::SHIELD, "Keep This as My Suit", "What you wear right now", BLUE, Does::Send(json!({"do": "look-save", "look": "suit"}), false)),
            row(icon::PERSON, "Keep This as Civilian", "What you wear right now", LEAF, Does::Send(json!({"do": "look-save", "look": "civilian"}), false)), row(icon::USERS, "Be Yourself Again", "After playing as somebody", GREY, send(json!({"do": "play-as"}))),
        ],
        App::Weather => {
            let (host, is) = clock::said().map_or((false, 0), |said| (said.host, said.weather));
            let (hour, minute) = hud::clock();
            let mut all = vec![row(icon::MOON, "Time of Day", format!("{hour:02}:{minute:02} here"), Color32::from_rgb(92, 74, 190), Does::Open(App::Time))];
            all.extend([(icon::CLOUDS, "Changes by Itself"), (icon::SUN, "Clear"), (icon::RAIN, "Rain"), (icon::STORM, "Storm")].into_iter().enumerate().map(|(n, (sign, name))| {
                let note = if usize::from(is) == n { "Now" } else if host { "For everybody" } else { "Only the host can change it" };
                row(sign, name, note, BLUE, if host { Does::Send(json!({"do": "weather", "kind": n}), false) } else { Does::Nothing })
            }));
            all
        }
        App::Time => (0..2).map(|city| {
            let (hour, stands) = (clock::hour_in(city), clock::said().is_some_and(|said| said.cities[city].1));
            let note = format!("{:02}:{:02}{}", hour as u32, (hour.fract() * 60.) as u32, if stands { ", time stands still" } else { "" });
            row(if clock::light(hour) > 0.5 { icon::SUN } else { icon::MOON }, CITIES[city], note, [BLUE, Color32::from_rgb(92, 74, 190)][city], Does::Open(App::City(city)))
        }).collect(),
        App::City(city) => {
            let said = clock::said();
            if !said.is_some_and(|said| said.host) {
                return vec![row(icon::USERS, "Only the Host", "can change the time of day", GREY, Does::Nothing)];
            }
            let stands = said.is_some_and(|said| said.cities[city.min(1)].1);
            let mut all: Vec<Row> = [(icon::SUN, "Morning", 7.5), (icon::SUN, "Noon", 13.), (icon::MOON, "Evening", 19.3), (icon::MOON, "Night", 23.5), (icon::MOON, "Before Dawn", 4.)].into_iter()
                .map(|(sign, name, hour)| row(sign, name, format!("{:02}:{:02}, for everybody", hour as u32, (hour % 1. * 60.) as u32), if hour > 6. && hour < 18. { hud::GOLD } else { Color32::from_rgb(92, 74, 190) }, Does::Send(json!({"do": "time", "city": city, "hour": hour}), false))).collect();
            all.push(row(if stands { icon::AGAIN } else { icon::STOP }, if stands { "Let Time Go On" } else { "Stop Time" }, if stands { "It stands still now" } else { "It stays as it is for a scene" }, GREY, Does::Send(json!({"do": "time", "city": city, "stands": !stands}), false)));
            all
        }
        App::Select(page) => {
            const TIERS: [&str; 5] = ["I", "II", "III", "IV", "V"];
            let tier = |name: &str| form::ALL.iter().flat_map(|city| city.iter()).find(|boss| boss.0 == name).map(|boss| format!("Tier {}", TIERS[usize::from(boss.1) - 1]));
            let note = ["", "On everybody's side", "Your friends can fight you"][page.min(2)];
            let is = form::now().map(|form| form.name);
            let back = is.iter().map(|name| row(icon::PERSON, "Yourself", format!("You are {name} now"), LEAF, Does::Send(json!({"do": "become", "name": null}), true)));
            back.chain(picks::PAGES[page.min(2)].1.iter().map(|(name, sign, colour)| {
                let note = if is.as_deref() == Some(*name) { "This is you now".to_owned() } else { tier(name).unwrap_or(note.to_owned()) };
                row(sign, *name, note, Color32::from_rgb(colour[0], colour[1], colour[2]), Does::Send(json!({"do": "become", "name": name}), true))
            })).collect()
        }
        App::Villains => {
            let near = life::now().map(|life| life.bosses).unwrap_or_default();
            // To be one of them comes first.
            let mut all: Vec<Row> = match form::now() {
                Some(form) => vec![row(icon::PERSON, "Be Yourself Again", format!("You are {} now", form.name), LEAF, Does::Send(json!({"do": "become", "name": null}), true))],
                None => vec![row(icon::MASK, "Be the Boss Yourself", "Their moves, their song, your fight", Color32::from_rgb(142, 52, 196), Does::Open(App::Select(0)))],
            };
            let nobody = near.is_empty();
            all.extend(near.into_iter().map(|(name, _, share)| row(icon::SKULL, name, share.map_or("Seen near you".into(), |share| format!("Fighting, {:.0}% left", share * 100.)), hud::REDS[0], Does::Nothing)));
            if nobody {
                all.push(row(icon::CHECK, "All Quiet", "No villain was seen near you", LEAF, Does::Nothing));
            }
            all.extend([row(icon::SKULL, "Villains May Come", "Boss fights on", hud::REDS[0], Does::Send(json!({"do": "bosses", "on": true}), false)), row(icon::PEACE, "Leave Me in Peace", "No boss fights: only roleplay", LEAF, Does::Send(json!({"do": "bosses", "on": false}), false))]);
            all
        }
        App::Settings => vec![
            row(icon::GRAB, "Friends May Grab Me", if social::is_closed() { "Off" } else { "On" }, VIOLET, Does::Send(json!({"do": "closed", "on": !social::is_closed()}), false)),
            row(icon::HEART, "New Health Bar and Map", if graphics::set().hud { "On" } else { "Off" }, TEAL_, Does::Display),
        ],
    }
}

pub fn is_open() -> bool {
    OPEN.load(Relaxed)
}

/// Nothing of ours belongs in the picture right now.
pub fn takes_photo() -> bool {
    now() < PHOTO.load(Relaxed)
}

pub fn open() {
    wheel::close();
    if let Ok(mut phone) = NOW.lock() {
        *phone = Some(Phone { app: App::Home, before: Vec::new(), pick: 0, since: now() });
        OPEN.store(true, Relaxed);
    }
}

pub fn close() {
    OPEN.store(false, Relaxed);
    if let Ok(mut phone) = NOW.lock() {
        *phone = None;
    }
}

pub fn toggle() {
    if is_open() { close() } else { open() }
}

/// How many there are beside each other.
fn across(app: App) -> usize {
    if matches!(app, App::Home | App::Select(_)) { ACROSS } else { 1 }
}

/// Which one is picked after a key, of so many.
fn goes(pick: usize, many: usize, key: Key, across: usize) -> usize {
    let (pick, many) = (pick as i32, many.max(1) as i32);
    let step = match key {
        Key::Up => -(across as i32),
        Key::Down => across as i32,
        Key::Left => -1,
        Key::Right => 1,
        _ => 0,
    };
    (pick + step).rem_euclid(many) as usize
}

pub fn key(key: Key) {
    let what = {
        let Ok(mut phone) = NOW.lock() else { return };
        let Some(phone) = phone.as_mut() else { return };
        let all = rows(phone.app);
        phone.pick = phone.pick.min(all.len().saturating_sub(1));
        match key {
            Key::Back => match phone.before.pop() {
                Some(before) => {
                    (phone.app, phone.pick) = before;
                    return;
                }
                None => None,
            },
            Key::Does => all.get(phone.pick).map(|row| row.does.clone()),
            // In a list there is only up and down.
            Key::Left | Key::Right if across(phone.app) == 1 => return,
            _ => {
                phone.pick = goes(phone.pick, all.len(), key, across(phone.app));
                return;
            }
        }
    };
    match what {
        Some(Does::Wardrobe) => {
            close();
            crate::menu::wardrobe();
        }
        None | Some(Does::Photo) => {
            if what.is_some() {
                PHOTO.store(now() + 8000, Relaxed);
            }
            close();
        }
        Some(Does::Open(app)) => {
            if let Some(phone) = NOW.lock().ok().as_mut().and_then(|phone| phone.as_mut()) {
                phone.before.push((phone.app, phone.pick));
                (phone.app, phone.pick) = (app, 0);
            }
        }
        Some(Does::Send(command, goes)) => {
            match command["do"].as_str() {
                Some("look-save") => hud::say(icon::CHECK, "Kept. Change into it any time."),
                Some("bosses") => hud::say(icon::SKULL, if command["on"] == true { "Villains may come for you." } else { "No villain will come for you." }),
                _ => {}
            }
            social::tell(command);
            if goes {
                close();
            }
        }
        Some(Does::Wheel) => {
            close();
            wheel::open(wheel::Page::Emotes(0), None);
        }
        Some(Does::Display) => graphics::change(|set| set.hud = !set.hud),
        Some(Does::Nothing) => {}
    }
}

pub fn draw(ui: &Ui) {
    let Ok(phone) = NOW.lock() else { return };
    let Some(phone) = phone.as_ref().filter(|_| is_open()) else { return };
    let (all, paint) = (ui.max_rect(), ui.painter());
    let comes = 1. - (1. - ((now() - phone.since) as f32 / 190.).min(1.)).powi(3);
    let size = vec2(258.0, 472.0);
    let place = Rect::from_min_size(pos2(all.right() - size.x - 26.0, all.bottom() - (size.y + 26.0) * comes), size);
    // The case, its edge, and the glass.
    paint.rect_filled(place.expand(9.0), 36.0, Color32::from_black_alpha(90));
    paint.rect_filled(place.expand(6.0), 34.0, Color32::from_rgb(16, 18, 24));
    paint.rect_stroke(place.expand(6.0), 34.0, Stroke::new(1.6, Color32::from_rgb(96, 108, 128)), StrokeKind::Inside);
    let mut glass = egui::epaint::Mesh::default();
    let edge: Vec<egui::Pos2> = [(0.0f32, 1.0f32, -1.0f32), (1.0, 1.0, 1.0), (2.0, -1.0, 1.0), (3.0, -1.0, -1.0)].into_iter().flat_map(|(corner, x, y)| {
        (0..=8).map(move |n| {
            let (s, c) = ((corner - 1. + n as f32 / 8.) * std::f32::consts::FRAC_PI_2).sin_cos();
            place.center() + vec2(x * (size.x / 2.0 - 28.0) + c * 28.0, y * (size.y / 2.0 - 28.0) + s * 28.0)
        })
    }).collect();
    let tint = |at: egui::Pos2| {
        let share = ((at.y - place.top()) / size.y).clamp(0., 1.);
        let mix = |a: f32, b: f32| (a + (b - a) * share) as u8;
        if phone.app == App::Home { Color32::from_rgb(mix(38., 104.), mix(56., 44.), mix(126., 132.)) } else { Color32::from_rgb(mix(16., 10.), mix(24., 14.), mix(40., 24.)) }
    };
    glass.colored_vertex(place.center(), tint(place.center()));
    edge.iter().for_each(|at| glass.colored_vertex(*at, tint(*at)));
    for n in 0..edge.len() as u32 {
        glass.add_triangle(0, n + 1, (n + 1) % edge.len() as u32 + 1);
    }
    paint.add(Shape::mesh(glass));
    paint.rect_filled(Rect::from_center_size(pos2(place.center().x, place.top() + 15.0), vec2(76.0, 19.0)), 9.5, Color32::from_rgb(8, 9, 12));
    let (hour, minute) = hud::clock();
    words(ui, pos2(place.left() + 24.0, place.top() + 16.0), Align2::LEFT_CENTER, &format!("{hour}:{minute:02}"), square(11.0), TEXT);
    words(ui, pos2(place.right() - 22.0, place.top() + 16.0), Align2::RIGHT_CENTER, &format!("{} online", peers::crew().len() + 1), FontId::proportional(10.0), TEXT);
    let some = rows(phone.app);
    let pick = phone.pick.min(some.len().saturating_sub(1));
    if phone.app == App::Home {
        let me = hud::me().unwrap_or_default();
        words(ui, pos2(place.center().x, place.top() + 58.0), Align2::CENTER_CENTER, &format!("{hour:02}:{minute:02}"), square(38.0), TEXT);
        words(ui, pos2(place.center().x, place.top() + 88.0), Align2::CENTER_CENTER, &format!("{}   ${}", me.place, thousands(me.cash)), FontId::proportional(12.0), SOFT);
        for (n, one) in some.iter().enumerate() {
            let middle = pos2(place.left() + 38.0 + (n % ACROSS) as f32 * 60.7, place.top() + 138.0 + (n / ACROSS) as f32 * 78.0);
            let on = n == pick;
            let tile = Rect::from_center_size(middle, egui::Vec2::splat(if on { 49.0 } else { 44.0 }));
            if on {
                paint.rect_filled(tile.expand(5.0), 19.0, Color32::from_white_alpha(70));
            }
            paint.rect_filled(tile, 14.0, one.colour);
            paint.rect_filled(Rect::from_min_size(tile.min, vec2(tile.width(), tile.height() * 0.5)), egui::CornerRadius { nw: 14, ne: 14, sw: 0, se: 0 }, Color32::from_white_alpha(26));
            paint.text(tile.center(), Align2::CENTER_CENTER, one.sign, icons(if on { 27.0 } else { 24.0 }), Color32::WHITE);
            words(ui, middle + vec2(0.0, 34.0), Align2::CENTER_CENTER, &one.name, FontId::proportional(if one.name.len() > 11 { 9.0 } else { 10.0 }), TEXT);
        }
    } else if let App::Select(page) = phone.app {
        // Whoever is picked, large, and all the others below.
        words(ui, pos2(place.left() + 22.0, place.top() + 46.0), Align2::LEFT_CENTER, icon::BACK, icons(16.0), hud::BLUES[0]);
        words(ui, pos2(place.left() + 44.0, place.top() + 46.0), Align2::LEFT_CENTER, picks::PAGES[page.min(2)].0, square(16.0), TEXT);
        if let Some(one) = some.get(pick) {
            let card = Rect::from_min_size(pos2(place.left() + 12.0, place.top() + 62.0), vec2(size.x - 24.0, 58.0));
            paint.rect_filled(card, 14.0, one.colour);
            paint.rect_filled(card, 14.0, Color32::from_black_alpha(70));
            paint.text(pos2(card.left() + 32.0, card.center().y), Align2::CENTER_CENTER, one.sign, icons(34.0), Color32::WHITE);
            paint.text(pos2(card.left() + 62.0, card.center().y - 8.0), Align2::LEFT_CENTER, one.name.to_uppercase(), look::tall(if one.name.len() > 15 { 19.0 } else { 24.0 }), Color32::WHITE);
            words(ui, pos2(card.left() + 62.0, card.center().y + 14.0), Align2::LEFT_CENTER, &one.note, FontId::proportional(10.5), TEXT);
        }
        let deep = some.len().div_ceil(ACROSS);
        let first = (pick / ACROSS).saturating_sub(DEEP - 2).min(deep.saturating_sub(DEEP));
        for (n, one) in some.iter().enumerate().skip(first * ACROSS).take(DEEP * ACROSS) {
            let middle = pos2(place.left() + 38.0 + (n % ACROSS) as f32 * 60.7, place.top() + 150.0 + (n / ACROSS - first) as f32 * 63.0);
            let on = n == pick;
            let round = if on { 23.0 } else { 20.0 };
            if on {
                paint.circle_filled(middle, round + 4.0, Color32::from_white_alpha(80));
            }
            paint.circle_filled(middle, round, one.colour);
            paint.circle_stroke(middle, round, Stroke::new(1.4, Color32::from_white_alpha(if on { 230 } else { 70 })));
            paint.text(middle, Align2::CENTER_CENTER, one.sign, icons(if on { 24.0 } else { 21.0 }), Color32::WHITE);
            words(ui, middle + vec2(0.0, 30.0), Align2::CENTER_CENTER, &one.name.chars().take(14).collect::<String>(), FontId::proportional(8.6), if on { TEXT } else { SOFT });
        }
        if deep > DEEP {
            let long = DEEP as f32 * 63.0;
            let bar = Rect::from_min_size(pos2(place.right() - 7.0, place.top() + 128.0 + long * first as f32 / deep as f32), vec2(3.0, long * DEEP as f32 / deep as f32));
            paint.rect_filled(bar, 1.5, Color32::from_white_alpha(90));
        }
    } else {
        let title = match phone.app {
            App::Friend(who) => peers::crew().into_iter().find(|friend| friend.who == who).map_or("Friend".into(), |friend| friend.name),
            App::Sort(n) => PLACES.get(n).map_or("", |sort| sort.1).to_owned(),
            App::Work => "Jobs".into(),
            App::Weather => "Weather & Time".into(),
            App::City(n) => CITIES[n.min(1)].to_owned(),
            App::Villains => "Boss Fights".into(),
            app => format!("{app:?}"),
        };
        words(ui, pos2(place.left() + 22.0, place.top() + 50.0), Align2::LEFT_CENTER, icon::BACK, icons(16.0), hud::BLUES[0]);
        words(ui, pos2(place.left() + 44.0, place.top() + 50.0), Align2::LEFT_CENTER, &title, square(17.0), TEXT);
        let first = pick.saturating_sub(LINES - 1);
        for (n, one) in some.iter().enumerate().skip(first).take(LINES) {
            let line = Rect::from_min_size(pos2(place.left() + 12.0, place.top() + 74.0 + (n - first) as f32 * 52.0), vec2(size.x - 24.0, 47.0));
            let on = n == pick;
            paint.rect_filled(line, 12.0, if on { Color32::from_rgba_unmultiplied(62, 120, 220, 190) } else { Color32::from_white_alpha(13) });
            let tile = Rect::from_center_size(pos2(line.left() + 25.0, line.center().y), egui::Vec2::splat(33.0));
            paint.rect_filled(tile, 10.0, one.colour);
            paint.text(tile.center(), Align2::CENTER_CENTER, one.sign, icons(19.0), Color32::WHITE);
            let up = if one.note.is_empty() { 0.0 } else { 8.0 };
            words(ui, pos2(line.left() + 50.0, line.center().y - up), Align2::LEFT_CENTER, &one.name.chars().take(25).collect::<String>(), FontId::proportional(13.5), TEXT);
            words(ui, pos2(line.left() + 50.0, line.center().y + 9.0), Align2::LEFT_CENTER, &one.note.chars().take(32).collect::<String>(), FontId::proportional(10.5), SOFT);
        }
        if some.len() > LINES {
            let (long, share) = ((LINES * 52) as f32, LINES as f32 / some.len() as f32);
            let bar = Rect::from_min_size(pos2(place.right() - 7.0, place.top() + 74.0 + long * first as f32 / some.len() as f32), vec2(3.0, long * share));
            paint.rect_filled(bar, 1.5, Color32::from_white_alpha(90));
        }
    }
    paint.rect_filled(Rect::from_center_size(pos2(place.center().x, place.bottom() - 9.0), vec2(92.0, 4.0)), 2.0, Color32::from_white_alpha(150));
    let help = if crate::pad::in_hand().is_some() { "CROSS: pick    A: open    B: back" } else { "ARROWS: pick    ENTER: open    ESC: back" };
    words(ui, pos2(place.center().x, place.top() - 20.0), Align2::CENTER_CENTER, help, FontId::proportional(11.0), SOFT);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_gets_around_in_it() {
        assert_eq!((goes(0, 12, Key::Right, 3), goes(0, 12, Key::Down, 3), goes(0, 12, Key::Up, 3), goes(11, 12, Key::Right, 3)), (1, 3, 9, 0));
        assert_eq!((goes(0, 5, Key::Up, 1), goes(4, 5, Key::Down, 1), goes(0, 0, Key::Down, 1)), (4, 0, 0));
        open();
        key(Key::Right);
        key(Key::Does);
        let app = || NOW.lock().unwrap().as_ref().map(|phone| (phone.app, phone.pick));
        assert_eq!(app(), Some((App::Work, 0)));
        key(Key::Down);
        key(Key::Back);
        assert_eq!(app(), Some((App::Home, 1)), "back where it was");
        key(Key::Back);
        assert!(!is_open() && app().is_none());
    }

    #[test]
    fn every_app_has_something_in_it() {
        for app in [App::Home, App::Contacts, App::Friend(2), App::Work, App::Bank, App::Places, App::Sort(0), App::Sort(4), App::Company, App::Style, App::Weather, App::Time, App::City(1), App::Villains, App::Select(0), App::Select(1), App::Select(2), App::Settings] {
            assert!(!rows(app).is_empty(), "{app:?}");
        }
        assert_eq!((rows(App::Home).len(), rows(App::Select(0)).len()), (15, 40));
    }
}
