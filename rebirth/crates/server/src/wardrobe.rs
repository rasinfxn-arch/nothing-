//! The Style screen: which styles a hero owns, what the game shows of each, and putting one on. `wardrobe.json` lists
//! every piece of clothing in the game's own files that fits one build (`tools/wardrobe.py` makes it). A hero owns none of
//! it until it is unlocked (`dcuo-server characters unlock SLOT`), and then all of it.
//!
//! The answer that lists owned styles is one the official server sent; the messages for wearing a style and for its
//! colours are as the game itself reads and writes them. What the official server does with a saved look nobody recorded:
//! here a style is worn, and kept, as soon as it is picked.
//!
//! Materials (the game's word is vinyl) are the ninth of the answer's lists: a number, a name, a file and an icon each. A
//! hero has a few of them picked, like its colours, and every piece it wears uses one of those or none.
use crate::character::{Appearance, Label, Piece};
use crate::lookup::Asked;
use crate::store::{note, Store};
use crate::wire::{self, Map, Text, Wire, S};
use crate::fields::Fields;
use crate::{avatar, clock, creation};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

#[path = "closet.rs"]
pub mod closet;
#[path = "closet_words.rs"]
mod closet_words;

pub const STYLES: u32 = 0x100e_00cf;
pub const STYLES_ANSWER: u32 = 0x100e_00d0;
const SELECT: u32 = 0x100e_00a7;
pub const SELECTED: u32 = 0x100e_00a8;
const SAVE: u32 = 0x100e_00aa;
const COLOUR: u32 = 0x100e_00ab;
pub const COLOURED: u32 = 0x100e_00ac;
const LOCK: u32 = 0x100e_00d3;
/// One of the hero's colours is another one now.
const NEW_COLOUR: u32 = 0x100e_00b2;
/// Which materials the hero has picked, all of them at once.
const MATERIALS_PICKED: u32 = 0x100e_00b3;
/// Which of those a piece is made of. The screen says it for every place, also when nothing changed.
const MADE_OF: u32 = 0x100e_00b4;
/// Nothing picked, in the place of a material's number.
const NO_MATERIAL: u32 = u32::MAX;
/// Descriptions of styles are the 23rd list of a lookup's answer, thirty at a time.
const DESCRIPTIONS: usize = 22;
const AT_ONCE: usize = 30;
const SKIN: i32 = 19;
/// Weapons are at two places of the body, one for each hand.
const WEAPON: usize = 13;
const OTHER_HAND: usize = 17;
/// For a piece nobody drew an icon for.
const PLAIN_ICON: &str = "DUIICONSLIBS101/UIICONSLIBS101#027";
/// The look every hero has, as the official server names it.
const DEFAULT_LOOK: u32 = 0x55_839f;
const DEFAULT_ICON: &[u8] = b"DUIICONSLIBS102/UIICONSLIBS102#256";
/// Nothing at a place of the body.
const BARE: u32 = u32::MAX;
/// The table that says whose wardrobe is open.
pub const TABLE: &str = "wardrobe";

wire! {
    pub struct Select { style: u32, place: S, flag: u8 }
    pub struct Selected { style: u32, done: u8 }
    pub struct Colour { place: S, colours: [S; 3] }
    pub struct NewColour { at: S, colour: [u32; 3] }
    pub struct Picked { materials: Vec<u32> }
    pub struct MadeOf { picked: S, place: S }
    /// A material as the Style screen lists it.
    pub struct Listed { number: u32, name: Label, file: Text, icon: Text }
    /// What the game shows of a style.
    pub struct Described { style: u32, integer_a: S, integer_b: S, place: S, icon: Text, description: Label, u8_c: u8, u32_d: u32, name: Label, u8_e: u8 }
}

/// Style, place on the body, model, name, and an icon if it has one of its own.
#[derive(Deserialize)]
pub struct Line(pub u32, pub i32, pub String, pub String, #[serde(default)] pub String);

/// What a weapon can look like: its number, the weapon, the models in the one and in the other hand, and a name.
#[derive(Deserialize)]
struct Look(u32, u32, String, String, String);

/// Number, file and object, name, icon (`tools/materials.py`).
#[derive(Deserialize)]
struct Material(u32, String, String, String);

#[derive(Deserialize)]
struct File {
    icons: HashMap<i32, String>,
    styles: Vec<Line>,
    weapons: Vec<Look>,
}

/// The same clothes for another build (`tools/bodies.py`): how its files end, the pieces with other names, and those it
/// does not have.
#[derive(Deserialize)]
struct Build {
    end: String,
    differs: HashMap<u32, String>,
    lacks: HashSet<u32>,
}

world! {
    static FILE: File = "wardrobe.json";
    static BUILDS: HashMap<u32, Build> = "wardrobe-bodies.json";
    static MATERIALS: Vec<Material> = "materials.json";
}

/// The build of the hero, unless it is the one `wardrobe.json` is for.
fn build(store: &Store) -> Option<&'static Build> {
    BUILDS.get(&creation::build(store.choices()?.body)?)
}

/// The model of a style on the hero's build. None: that build has none.
fn fitted(line: &Line, build: Option<&Build>) -> Option<String> {
    let Some(build) = build else { return Some(line.2.clone()) };
    if build.lacks.contains(&line.0) {
        return None;
    }
    let swapped = |name: &str| match name.len().checked_sub(3).filter(|at| name.is_char_boundary(*at) && name[*at..].eq_ignore_ascii_case("STK")) {
        Some(at) => format!("{}{}", &name[..at], build.end),
        None => name.to_owned(),
    };
    Some(build.differs.get(&line.0).cloned().unwrap_or_else(|| line.2.split('.').map(swapped).collect::<Vec<_>>().join(".")))
}

world! {
    /// Who of the cast can wear styles (`tools/bare.py`): the material that lies over the body and shows it without its suit, which is nothing where
    /// DCUO keeps more than one picture of it, and whose clothes fit, 0 for the build `wardrobe.json` is for.
    static BODIES: HashMap<usize, (String, u32)> = "bare.json";
}

/// Whether styles fit somebody of the cast.
pub fn fits(model: usize) -> bool {
    BODIES.contains_key(&model)
}

/// What lies over the body of somebody of the cast who wears styles: its skin, if the files for it were made on this computer.
pub fn skin_of(model: usize) -> &'static str {
    BODIES.get(&model).map(|one| one.0.as_str()).filter(|one| one.split_once('.').is_some_and(|one| avatar::has("REBIRTH", &format!("{}.UPK", one.0)))).unwrap_or("")
}

/// The suit of somebody who wears none: only its plain body is there.
pub const PLAIN: &str = "plain";

/// Places that stay as the body has them: what is below 4 is the head and the hair.
const HEAD: usize = 4;

/// What a hero wears, as it fits somebody of the cast.
pub fn on_somebody(look: &Appearance, model: usize) -> Option<Appearance> {
    let build = BUILDS.get(&BODIES.get(&model)?.1);
    let mut look = Appearance::read(&look.bytes())?;
    for (place, piece) in look.pieces.iter_mut().enumerate().filter(|(place, _)| ![WEAPON, OTHER_HAND].contains(place)) {
        let mesh = (place >= HEAD && place != SKIN as usize).then(|| BY_STYLE.get(&piece.style)).flatten().and_then(|line| fitted(line, build));
        *piece = mesh.map_or_else(Piece::default, |mesh| Piece { mesh: mesh.into_bytes(), ..std::mem::take(piece) });
    }
    Some(look)
}

/// A suit somebody of the cast was given, in three colours, or its own: "7,8,9" or "7,8,9|10,20,30,40,50,60,70,80,90", or `PLAIN`.
pub fn suit_on(suit: &str, model: usize, own: [[u32; 3]; 3]) -> Option<Vec<(u64, Vec<u8>)>> {
    if suit == PLAIN {
        return (!skin_of(model).is_empty()).then(Vec::new);
    }
    let build = BUILDS.get(&BODIES.get(&model)?.1);
    let (styles, colours) = suit.split_once('|').unwrap_or((suit, ""));
    let colours: Vec<u32> = colours.split(',').filter_map(|one| one.parse().ok()).collect();
    let colours = if colours.len() == 9 { std::array::from_fn(|n| std::array::from_fn(|k| colours[3 * n + k])) } else { own };
    let pieces: Vec<_> = styles.split(',').filter_map(|one| BY_STYLE.get(&one.parse().ok()?)).filter(|line| line.1 >= HEAD as i32 && line.1 != SKIN).filter_map(|line| {
        let mut out = Vec::new();
        (34u16, line.0, colours, S(line.1), &fitted(line, build)?.into_bytes()).put(&mut out);
        ([0u8, 1, 0, 1], 0u32, S(-1)).put(&mut out);
        Some((line.1 as u64, out))
    }).collect();
    (!pieces.is_empty()).then_some(pieces)
}

static BY_LOOK: LazyLock<HashMap<u32, &'static Look>> = LazyLock::new(|| FILE.weapons.iter().map(|look| (look.0, look)).collect());

/// The icon of each weapon: that of its usual look, which is the first.
static ICONS: LazyLock<HashMap<u32, &'static str>> = LazyLock::new(|| {
    FILE.weapons.iter().rev().map(|look| (look.1, look)).collect::<HashMap<_, _>>().into_iter().filter_map(|(weapon, look)| Some((weapon, creation::icon_of(&look.2)?))).collect()
});

/// The pieces of a weapon's look have numbers of their own: the look's, and so much more for each hand.
const IN_HAND: [u32; 2] = [1_000_000, 2_000_000];

/// The look a piece belongs to, or the look itself.
fn look_of(style: u32) -> Option<&'static Look> {
    [0, IN_HAND[0], IN_HAND[1]].iter().find_map(|hand| BY_LOOK.get(&style.checked_sub(*hand)?).copied())
}

/// The pieces for both hands. An empty hand has none.
fn hands(look: &Look) -> (Piece, Piece) {
    let hand = |at: usize, place: usize, mesh: &str| {
        let style = if mesh.is_empty() { BARE } else { look.0 + IN_HAND[at] };
        piece(style, place as i32, mesh)
    };
    (hand(0, WEAPON, &look.2), hand(1, OTHER_HAND, &look.3))
}

static BY_STYLE: LazyLock<HashMap<u32, &'static Line>> = LazyLock::new(|| FILE.styles.iter().chain(crate::skins::LINES.iter()).map(|line| (line.0, line)).collect());

fn ensure(store: &Store) {
    store.tables(&[(TABLE, "(slot INTEGER PRIMARY KEY, everything INTEGER NOT NULL)")]);
}

/// Opens the whole wardrobe to a hero.
pub fn unlock(store: &Store, slot: i64) -> usize {
    ensure(store);
    store.run("INSERT OR REPLACE INTO wardrobe VALUES (?,1)", [slot]);
    FILE.styles.len()
}

pub fn open(store: &Store) -> bool {
    ensure(store);
    store.one::<(i64,)>("SELECT everything FROM wardrobe WHERE slot=?", [store.slot()]).is_some_and(|row| row.0 != 0)
}

fn piece(style: u32, place: i32, mesh: &str) -> Piece {
    Piece { style, slot: S(place), mesh: mesh.as_bytes().to_vec(), flags: [0, 0, (place == SKIN) as u8, 1], i32_68: S(-1), ..Piece::default() }
}

pub fn try_piece(place: i32, mesh: &str) -> Piece {
    if mesh.is_empty() { Piece::default() } else { piece(1_900_000_001, place, mesh) }
}
pub fn try_material(look: &mut Appearance, number: Option<u32>) {
    let all: Vec<usize> = (0..look.pieces.len()).collect();
    let _ = put_on(look, number.and_then(|number| MATERIALS.iter().find(|one| one.0 == number)), &all);
}

/// What the hero wears, with everything about its places as the official server says it: which can be changed, and that
/// none of them shows something else than what is worn. The creator leaves those out.
fn worn(mut look: Appearance) -> Appearance {
    for (place, piece) in look.pieces.iter_mut().enumerate() {
        let weapon = place == WEAPON || place == OTHER_HAND;
        *piece = Piece { slot: S(place as i32), flags: [0, !weapon as u8, (place as i32 == SKIN) as u8, 1], i32_68: S(-1), ..std::mem::take(piece) };
    }
    look.bytes_80 = (0..look.pieces.len()).map(|place| (place > 2 && place != 18) as u8).collect();
    look.integers_a0 = (0..look.pieces.len()).map(|place| S(look.material(place).map_or(if place == 0 || place > 17 { 0 } else { -1 }, |one| one.0 as i32))).collect();
    look
}

/// What the Style screen lists. A hero without the wardrobe gets thirteen empty lists, which end the screen's loading.
fn styles(store: &Store) -> Vec<u8> {
    let look = worn(store.character(2).appearance);
    let mut out = STYLES_ANSWER.to_be_bytes().to_vec();
    look.put(&mut out);
    if open(store) {
        // What the hero can wear at each place: what it wears now, nothing, and every style there is.
        let mut wearable: BTreeMap<u16, Vec<Piece>> = BTreeMap::new();
        let build = build(store);
        for line in &FILE.styles {
            let Some(mesh) = fitted(line, build) else { continue };
            let (style, place) = (&line.0, line.1 as u16);
            let list = wearable.entry(place).or_insert_with(|| {
                let worn = look.pieces.get(usize::from(place)).filter(|worn| worn.style != BARE && !worn.mesh.is_empty()).cloned();
                let bare = Piece { slot: S(place.into()), flags: [0, 1, 0, 1], i32_68: S(-1), ..Piece::default() };
                worn.into_iter().chain((i32::from(place) != SKIN).then_some(bare)).collect()
            });
            if list[0].style != *style {
                list.push(Piece { flags: [0, 1, (i32::from(place) == SKIN) as u8, 1], ..piece(*style, place.into(), &mesh) });
            }
        }
        Map(wearable.into_iter().collect()).put(&mut out);
        // Then what other heroes of the account have, which this one can have for Replay Badges, and how many: nothing.
        out.extend_from_slice(&[0x10; 2]);
        // The same of the weapon in the hero's hands: the look it has, every other one, and nothing to pay for.
        let held = (look.pieces.get(WEAPON).cloned().unwrap_or_default(), look.pieces.get(OTHER_HAND).cloned().unwrap_or_default());
        let choices = store.choices();
        let mut looks: BTreeMap<u32, (Piece, Piece)> = FILE.weapons.iter().filter(|look| choices.is_some_and(|choices| choices.weapon == look.1)).map(|look| (look.0, hands(look))).collect();
        looks.extend(choices.map(|choices| (choices.weapon_style, held)));
        Map(looks.into_iter().collect()).put(&mut out);
        out.extend_from_slice(&[0x10; 2]);
        // Two empty lists, every material there is, the saved looks, of which there is one, two empty lists, and which
        // look is in use.
        out.extend_from_slice(&[0x10; 2]);
        let listed = |one: &Material| (one.0, Listed { number: one.0, name: Label::new(one.2.as_bytes()), file: one.1.as_bytes().to_vec(), icon: one.3.as_bytes().to_vec() });
        Map(MATERIALS.iter().map(listed).collect()).put(&mut out);
        vec![(DEFAULT_LOOK, Label::new(b"Default"), DEFAULT_ICON.to_vec())].put(&mut out);
        out.extend_from_slice(&[0x10; 2]);
        out.extend_from_slice(&DEFAULT_LOOK.to_be_bytes());
    } else {
        out.extend_from_slice(&[0x10; 13]);
        out.extend_from_slice(&[0; 4]);
    }
    out
}

fn describe(style: u32) -> Described {
    let clothes = BY_STYLE.get(&style).map(|Line(_, place, _, name, icon)| (*place, name.as_str(), icon.as_str()));
    let weapon = || look_of(style).map(|look| (if style == look.0 + IN_HAND[1] { OTHER_HAND } else { WEAPON } as i32, look.4.as_str(), ICONS.get(&look.1).copied().unwrap_or("")));
    let (place, name, icon) = clothes.or_else(weapon).or_else(|| creation::style(style)).unwrap_or((WEAPON as i32, "", ""));
    let icon = Some(icon).filter(|icon| !icon.is_empty()).or_else(|| FILE.icons.get(&place).map(String::as_str)).unwrap_or(PLAIN_ICON);
    // The bodies under the clothes are at the first three places.
    Described {
        style, integer_a: S(-16), integer_b: S((place < 3) as i32), place: S(place), icon: icon.as_bytes().to_vec(), description: Label { u8_01: 0, ..Label::default() },
        u8_c: (clothes.is_none() && look_of(style).is_none()) as u8, u32_d: 0, name: Label::new(if name.is_empty() { "Unnamed" } else { name }.as_bytes()), u8_e: 0,
    }
}

/// Answers for the styles among what the game asks to have described, and the questions that are left. The Style screen
/// loads until it has heard about every style it asked for, so in a question about styles what nobody else (`known`)
/// can answer is described as well.
pub fn described(asked: &Asked, known: impl Fn(u32) -> bool) -> (Vec<Vec<u8>>, Asked) {
    let (mut out, mut rest) = (Vec::new(), Asked::new());
    for (name, numbers) in asked {
        let style = |number: u32| BY_STYLE.contains_key(&number) || look_of(number).is_some() || creation::style(number).is_some();
        let about_styles = numbers.iter().any(|number| style(*number));
        let (ours, others): (Vec<u32>, Vec<u32>) = numbers.iter().partition(|number| style(**number) || about_styles && !known(**number));
        for some in ours.chunks(AT_ONCE) {
            let rows: Vec<Described> = some.iter().map(|number| describe(*number)).collect();
            out.push(crate::lookup::answer_with(*name, DESCRIPTIONS, &rows.bytes()));
        }
        if !others.is_empty() || numbers.is_empty() {
            rest.push((*name, others));
        }
    }
    (out, rest)
}

/// Everybody who sees the hero is told what it wears.
pub fn seen(store: &Store) -> Vec<u8> {
    let record = store.character(2);
    // Which look its weapon has is a field of its own.
    let identity = store.choices().map_or(Fields::new(), |choices| Fields::new().u32(22, choices.weapon_style));
    avatar::change(avatar::key(&record), 5, avatar::dress(&record.appearance, identity).done())
}

/// Gives the hero's weapon another look. None: it is no look of this weapon.
fn hold(store: &Store, style: u32) -> Option<()> {
    let look = look_of(style).filter(|look| open(store) && store.choices().is_some_and(|choices| choices.weapon == look.1))?;
    let mut record = store.character(2);
    arm(&mut record.appearance, look);
    store.save_character(&record);
    store.run("UPDATE choices SET weapon_style=? WHERE slot=?", [i64::from(look.0), store.slot()]);
    Some(())
}

fn arm(appearance: &mut Appearance, look: &Look) {
    let (one, other) = hands(look);
    for (place, piece) in [(WEAPON, one), (OTHER_HAND, other)] {
        if let Some(at) = appearance.pieces.get_mut(place) {
            *at = piece;
        }
    }
}

/// Puts a weapon in the hero's hands, and says which look that is: `wanted`, or its usual one.
pub fn take_up(appearance: &mut Appearance, weapon: u32, wanted: u32) -> Option<u32> {
    let of = || FILE.weapons.iter().filter(|look| look.1 == weapon);
    let look = of().find(|look| look.0 == wanted).or_else(|| of().next())?;
    arm(appearance, look);
    Some(look.0)
}

/// Puts a style on, or takes off what is at a place. False: there is no such style, or the hero does not own it.
fn wear(store: &Store, style: u32, place: i32) -> bool {
    // The screen names a weapon's look with the place of the one hand, also when nothing about it changed.
    if place == WEAPON as i32 {
        return hold(store, style).is_some() || store.choices().is_some_and(|choices| choices.weapon_style == style);
    }
    let mut record = store.character(2);
    let found = BY_STYLE.get(&style).filter(|_| open(store)).and_then(|line| Some((line, fitted(line, build(store))?)));
    let (place, new) = match found {
        Some((line, mesh)) => (line.1, piece(line.0, line.1, &mesh)),
        None if style == BARE && place != SKIN => (place, Piece::default()),
        // What it wears already.
        None => return record.appearance.pieces.iter().any(|worn| worn.style == style),
    };
    let Some(at) = usize::try_from(place).ok().and_then(|place| record.appearance.pieces.get_mut(place)) else { return false };
    *at = new;
    store.save_character(&record);
    true
}

/// Changes the clothes for those of another body: the same styles, as that one wears them. What was not made for it comes off; the two
/// halves of the body itself are always there.
pub fn refit(look: &mut Appearance, body: u32) {
    let build = creation::build(body).and_then(|family| BUILDS.get(&family));
    for place in (0..look.pieces.len()).filter(|place| ![WEAPON, OTHER_HAND].contains(place)) {
        let worn = &look.pieces[place];
        if worn.mesh.is_empty() || worn.style == BARE {
            continue;
        }
        let new = match BY_STYLE.get(&worn.style).map(|line| fitted(line, build)) {
            Some(Some(mesh)) => Some((worn.style, mesh)),
            _ => creation::worn_by(worn.style, body).map(|(style, mesh)| (style, mesh.to_owned())),
        };
        look.pieces[place] = new.map_or_else(Piece::default, |(style, mesh)| piece(style, place as i32, &mesh));
    }
    for style in creation::least(body).into_iter().flatten() {
        let (Some((place, ..)), Some((style, mesh))) = (creation::style(style), creation::worn_by(style, body)) else { continue };
        if let Some(at) = look.pieces.get_mut(place as usize).filter(|one| one.mesh.is_empty()) {
            *at = piece(style, place, mesh);
        }
    }
}

/// The screen says these many at a time, one for each place on the body: everybody is told once, when it is done.
pub fn many_at_once(kind: u32) -> bool {
    matches!(kind, COLOUR | NEW_COLOUR | MATERIALS_PICKED | MADE_OF)
}

/// Takes the materials the hero has picked. Who has no wardrobe has none of them.
fn pick_materials(store: &Store, picked: &[u32]) {
    let mut record = store.character(2);
    let look = &mut record.appearance;
    if look.strings_c0.iter().all(|one| one.1.is_empty()) {
        // As long as there were none, what the places said about them meant nothing.
        look.integers_a0 = vec![S(-1); look.pieces.len()];
    }
    let owns = open(store);
    let known = |number: &u32| MATERIALS.iter().find(|one| owns && one.0 == *number).map_or((NO_MATERIAL, Text::new()), |one| (one.0, one.1.as_bytes().to_vec()));
    // The game wants to hear about as many as it had.
    for (one, number) in look.strings_c0.iter_mut().zip(picked) {
        *one = known(number);
    }
    store.save_character(&record);
}

/// What a material can be put on, for the menu: a name, and the places on the body.
/// (Trinkets are not among the clothes: many are an aura, which would become a lump of gold as large as the hero.)
pub const PARTS: [(&str, &[usize]); 15] = [
    ("Everything", &[5, 6, 8, 9, 10, 11, 12, 14, 15, 16]), ("Head", &[5]), ("Face", &[6]), ("Shoulders", &[8]), ("Chest", &[14]), ("Emblem", &[9]), ("Hands", &[10]), ("Waist", &[11]), ("Legs", &[15]), ("Feet", &[12]),
    ("Back", &[16]), ("Hair", &[3]), ("Skin", &[SKIN as usize]), ("Weapon", &[WEAPON, OTHER_HAND]), ("Trinket", &[7, 4]),
];
/// So many materials a hero can wear at once.
const AT_A_TIME: usize = 3;

/// Every material there is: its number and its name.
pub fn materials() -> Vec<(u32, &'static str)> {
    MATERIALS.iter().map(|one| (one.0, one.2.as_str())).collect()
}

/// The game's name of a material.
pub fn material_called(number: u32) -> Option<&'static str> {
    MATERIALS.iter().find(|one| one.0 == number).map(|one| one.1.as_str())
}

/// What each part of the hero is made of, for the menu.
pub fn made_of_now(store: &Store) -> serde_json::Value {
    let look = store.character(2).appearance;
    let name = |place: usize| look.material(place).and_then(|(at, _)| MATERIALS.iter().find(|one| one.0 == look.strings_c0[at].0)).map(|one| one.2.as_str());
    PARTS.iter().map(|(part, places)| {
        let first = name(places[0]);
        serde_json::json!([part, first.filter(|_| places.iter().all(|place| name(*place) == first))])
    }).collect()
}

/// Puts a material on a part of the hero, or takes off what is there. The hero carries it from then on.
pub fn put_material(store: &Store, number: Option<u32>, part: &str) -> Result<(), &'static str> {
    if !open(store) {
        return Err("this hero's wardrobe is not open");
    }
    let places = PARTS.iter().find(|one| one.0 == part).ok_or("there is no such part")?.1;
    let material = number.map(|number| MATERIALS.iter().find(|one| one.0 == number).ok_or("there is no such material")).transpose()?;
    let mut record = store.character(2);
    // To have none at all means none anywhere.
    let all: Vec<usize> = (0..record.appearance.pieces.len()).collect();
    put_on(&mut record.appearance, material, if material.is_none() && part == PARTS[0].0 { &all } else { places })?;
    store.save_character(&record);
    Ok(())
}

fn put_on(look: &mut Appearance, material: Option<&Material>, places: &[usize]) -> Result<(), &'static str> {
    if look.strings_c0.iter().all(|one| one.1.is_empty()) {
        look.integers_a0 = vec![S(-1); look.pieces.len()];
    }
    look.integers_a0.resize(look.pieces.len(), S(-1));
    if look.strings_c0.len() < AT_A_TIME {
        look.strings_c0.resize(AT_A_TIME, (NO_MATERIAL, Text::new()));
    }
    let before = look.integers_a0.clone();
    places.iter().filter_map(|place| Some(*place).filter(|place| *place < before.len())).for_each(|place| look.integers_a0[place] = S(-1));
    let used = |look: &Appearance, slot: usize| look.integers_a0.iter().any(|one| one.0 == slot as i32);
    if let Some(material) = material {
        // The slot it is in already, or one nobody needs any more.
        let slot = look.strings_c0.iter().position(|one| one.0 == material.0).or_else(|| (0..look.strings_c0.len()).find(|slot| !used(look, *slot)));
        let Some(slot) = slot else {
            look.integers_a0 = before;
            return Err("a hero can wear three materials at a time. Take one off first");
        };
        look.strings_c0[slot] = (material.0, material.1.as_bytes().to_vec());
        for place in places.iter().filter(|place| **place < before.len()) {
            look.integers_a0[*place] = S(slot as i32);
        }
    }
    for slot in 0..look.strings_c0.len() {
        if !used(look, slot) {
            look.strings_c0[slot] = (NO_MATERIAL, Text::new());
        }
    }
    Ok(())
}

/// The Style screen is saved. It only puts a material on what was lit up while it was applied, which hardly anybody finds: one that
/// was picked and is on nothing goes on all the clothes. True: the hero looks different now.
fn wears_what_it_picked(store: &Store) -> bool {
    let mut record = store.character(2);
    let look = &mut record.appearance;
    let picked = look.strings_c0.iter().rev().find(|one| !one.1.is_empty()).and_then(|one| MATERIALS.iter().find(|material| material.0 == one.0));
    let Some(picked) = picked.filter(|_| open(store) && (0..look.pieces.len()).all(|place| look.material(place).is_none())) else { return false };
    let done = put_on(look, Some(picked), PARTS[0].1).is_ok();
    if done {
        store.save_character(&record);
    }
    done
}

fn made_of(store: &Store, MadeOf { picked, place }: MadeOf) {
    let mut record = store.character(2);
    let look = &mut record.appearance;
    let most = look.strings_c0.len() as i32;
    let Some(at) = usize::try_from(place.0).ok().and_then(|place| look.integers_a0.get_mut(place)) else { return };
    let new = S(if (0..most).contains(&picked.0) { picked.0 } else { -1 });
    if *at != new {
        *at = new;
        store.save_character(&record);
    }
}

pub fn handle(store: &Store, request: &[u8]) -> Option<Vec<Vec<u8>>> {
    let kind = wire::kind(request);
    if matches!(kind, STYLES | SAVE | LOCK | SELECT | NEW_COLOUR | MATERIALS_PICKED | MADE_OF) {
        note(store, clock::now(), &format!("style screen {kind:08x} {}", request.iter().skip(4).map(|byte| format!("{byte:02x}")).collect::<String>()));
    }
    match kind {
        STYLES => Some(vec![styles(store)]),
        SELECT => {
            let Select { style, place, .. } = wire::open::<Select>(SELECT, request)?;
            let done = wear(store, style, place.0);
            let answer = wire::message(SELECTED, &Selected { style, done: done as u8 });
            Some(std::iter::once(answer).chain(done.then(|| seen(store))).collect())
        }
        COLOUR => {
            let Colour { place, colours } = wire::open::<Colour>(COLOUR, request)?;
            let mut record = store.character(2);
            let known = colours.iter().all(|colour| usize::try_from(colour.0).is_ok_and(|colour| colour < record.appearance.palette.len()));
            let at = usize::try_from(place.0).ok().and_then(|place| record.appearance.colours.get_mut(place)).filter(|_| known);
            let done = at.map(|at| *at = colours).is_some();
            if done {
                store.save_character(&record);
            }
            Some(vec![wire::message(COLOURED, &(done as u8))])
        }
        NEW_COLOUR => {
            let NewColour { at, colour } = wire::open::<NewColour>(NEW_COLOUR, request)?;
            let mut record = store.character(2);
            if let Some(old) = usize::try_from(at.0).ok().and_then(|at| record.appearance.palette.get_mut(at)).filter(|old| **old != colour) {
                *old = colour;
                store.save_character(&record);
            }
            Some(Vec::new())
        }
        MATERIALS_PICKED => {
            pick_materials(store, &wire::open::<Picked>(MATERIALS_PICKED, request)?.materials);
            Some(Vec::new())
        }
        MADE_OF => {
            made_of(store, wire::open::<MadeOf>(MADE_OF, request)?);
            Some(Vec::new())
        }
        // It is kept already, but for a material that is on nothing yet.
        SAVE => Some(if wears_what_it_picked(store) { vec![seen(store)] } else { Vec::new() }),
        LOCK => Some(Vec::new()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::Read;

    fn built() -> bool {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        crate::data::set_folder(world.clone());
        world.join("wardrobe.json").is_file()
    }

    fn store(name: &str) -> (Store, std::path::PathBuf) {
        let path = std::env::temp_dir().join(format!("wardrobe-{name}-{}.sqlite3", std::process::id()));
        (Store::open(&path).unwrap(), path)
    }

    fn gone(store: Store, path: std::path::PathBuf) {
        drop(store);
        ["", "-wal", "-shm"].iter().for_each(|end| drop(std::fs::remove_file(format!("{}{end}", path.display()))));
    }

    #[test]
    fn the_list_is_one_the_game_can_use() {
        if !built() {
            return;
        }
        assert_eq!(BY_STYLE.len(), FILE.styles.len() + crate::skins::LINES.len(), "a style is in it twice");
        assert!(FILE.styles.iter().all(|line| (3..20).contains(&line.1) && line.2.contains('.') && !line.3.is_empty()));
        assert!(FILE.styles.iter().all(|line| !line.4.is_empty() || FILE.icons.contains_key(&line.1)), "a place has no icon");
    }

    #[test]
    fn only_an_open_wardrobe_has_everything_in_it() {
        if !built() {
            return;
        }
        let (store, path) = store("owned");
        store.character(2);
        store.run("INSERT INTO choices(slot,weapon,weapon_style) VALUES (?,1479215,1546612)", [store.slot()]);
        let read = |answer: &[u8]| {
            let mut r = Read::new(&answer[4..]);
            let look = Appearance::take(&mut r).unwrap();
            assert_eq!(look.bytes_80, [0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 1]);
            let wearable = Map::<u16, Vec<Piece>>::take(&mut r).unwrap();
            assert!(Map::<u16, Vec<Piece>>::take(&mut r).unwrap().0.is_empty() && Map::<u32, u32>::take(&mut r).unwrap().0.is_empty(), "something costs Replay Badges");
            let looks = Map::<u32, (Piece, Piece)>::take(&mut r).unwrap();
            assert!(looks.0.len() > 50 && looks.0[0].0 == 1_546_612, "what a shield can look like");
            assert!(Map::<u32, Map<u32, (Piece, Piece)>>::take(&mut r).unwrap().0.is_empty() && Map::<u32, u32>::take(&mut r).unwrap().0.is_empty(), "a weapon's look costs Replay Badges");
            // The rest is what the official server sent to a hero without looks for its weapon, but for the materials.
            assert_eq!(r.raw(2), Some(&[0x10u8; 2][..]));
            let materials = Map::<u32, Listed>::take(&mut r).unwrap().0;
            assert!(materials.len() > 800 && materials.iter().all(|(number, one)| *number == one.number && one.file.starts_with(b"D") && one.file.contains(&b'.') && one.icon.starts_with(b"DUI") && !one.name.text.is_empty()));
            let end = [&[0x11, 0, 0x55, 0x83, 0x9f, 0, 1, 0x12, 0x17][..], b"Default", &[0, 2, 0x22], DEFAULT_ICON, &[0x10, 0x10, 0, 0x55, 0x83, 0x9f]].concat();
            assert_eq!(r.rest, end);
            wearable
        };
        assert!(styles(&store).ends_with(&[&[0x10u8; 13][..], &[0; 4]].concat()));
        unlock(&store, store.slot());
        let wearable = read(&styles(&store));
        let mut all: Vec<u32> = wearable.0.iter().flat_map(|place| &place.1).map(|piece| piece.style).filter(|style| *style != BARE).collect();
        println!("wardrobe: {} styles to wear, the answer has {} bytes", all.len(), styles(&store).len());
        all.sort_unstable();
        all.dedup();
        assert!(FILE.styles.iter().all(|line| all.binary_search(&line.0).is_ok()), "a style can't be worn");
        // Taking something off is a choice at every place but the skin.
        assert!(wearable.0.iter().all(|(place, list)| i32::from(*place) == SKIN || list.iter().any(|piece| piece.style == BARE)));
        assert!(wearable.0.iter().flat_map(|place| &place.1).all(|piece| piece.flags[1] == 1));
        gone(store, path);
    }

    #[test]
    fn a_style_is_worn_and_kept() {
        if !built() {
            return;
        }
        let (store, path) = store("worn");
        store.character(2);
        let Line(style, place, mesh, ..) = FILE.styles.iter().find(|line| line.1 == 14).unwrap();
        let ask = |style, place| handle(&store, &wire::message(SELECT, &Select { style, place: S(place), flag: 0 })).unwrap();
        assert_eq!(ask(*style, *place).len(), 1, "worn without owning it");
        unlock(&store, store.slot());
        let said = ask(*style, *place);
        assert_eq!((wire::open::<Selected>(SELECTED, &said[0]).unwrap().done, wire::kind(&said[1])), (1, avatar::CHANGES));
        assert_eq!(store.character(2).appearance.pieces[14].mesh, mesh.as_bytes());
        ask(BARE, 14);
        assert!(store.character(2).appearance.pieces[14].mesh.is_empty());
        gone(store, path);
    }

    #[test]
    fn pieces_are_made_of_what_was_picked() {
        if !built() {
            return;
        }
        let (store, path) = store("materials");
        store.character(2);
        // As the game says it: the materials it has picked, then every place on the body, and which of them it uses.
        let pick = |numbers: Vec<u32>| assert!(handle(&store, &wire::message(MATERIALS_PICKED, &Picked { materials: numbers })).unwrap().is_empty());
        let of = |picked, place| assert!(handle(&store, &wire::message(MADE_OF, &MadeOf { picked: S(picked), place: S(place) })).unwrap().is_empty());
        assert_eq!(wire::message(MADE_OF, &MadeOf { picked: S(-1), place: S(8) }), [0x10, 0x0e, 0, 0xb4, 0x61, 0x18], "the user's game, 2026-12-29");
        let stone = MATERIALS.iter().find(|one| one.2 == "Stone").unwrap();
        let gold = MATERIALS.iter().find(|one| one.2 == "Gold").unwrap();
        pick(vec![stone.0, gold.0, NO_MATERIAL]);
        assert!(store.character(2).appearance.material(5).is_none(), "nobody has a material without the wardrobe");
        unlock(&store, store.slot());
        pick(vec![stone.0, gold.0, NO_MATERIAL]);
        let look = || store.character(2).appearance;
        assert!((0..20).all(|place| look().material(place).is_none()), "picked, but not put on anything yet");
        (of(0, 5), of(1, 14), of(2, 6), of(9, 8));
        let made = |place| look().material(place).map(|one| one.1.to_vec());
        assert_eq!((made(5), made(14), made(6), made(8)), (Some(stone.1.as_bytes().to_vec()), Some(gold.1.as_bytes().to_vec()), None, None));
        // Everybody hears it, and so does the screen when it opens again.
        let said = seen(&store);
        let holds = |bytes: &[u8]| said.windows(bytes.len()).any(|here| here == bytes);
        let mut entry = Vec::new();
        (1u64, 11u16, gold.1.as_bytes().to_vec()).put(&mut entry);
        assert!(holds(&entry) && holds(stone.1.as_bytes()));
        let again = Appearance::take(&mut Read::new(&styles(&store)[4..])).unwrap();
        assert_eq!((again.strings_c0[1].0, again.integers_a0[14], again.integers_a0[6], again.integers_a0[0]), (gold.0, S(1), S(-1), S(0)));
        of(-1, 14);
        assert_eq!(made(14), None);
        // Another colour in the palette.
        let colour = [1f32.to_bits(), 0, 0];
        handle(&store, &wire::message(NEW_COLOUR, &NewColour { at: S(1), colour })).unwrap();
        assert_eq!(look().palette[1], colour);
        gone(store, path);
    }

    #[test]
    fn every_build_wears_its_own_clothes() {
        if !built() {
            return;
        }
        let (store, path) = store("builds");
        store.character(2);
        unlock(&store, store.slot());
        for (body, end) in [(1_304_293u32, "STK"), (25_006, "THG"), (1_304_303, "ACR"), (1_304_306, "MON"), (103_709, "SPR"), (1_304_315, "MES")] {
            store.run("INSERT OR REPLACE INTO choices(slot,weapon,body) VALUES (?,1479215,?)", (store.slot(), body));
            let build = build(&store);
            let (fits, plain): (Vec<_>, usize) = (FILE.styles.iter().filter_map(|line| fitted(line, build)).collect(), FILE.styles.iter().filter(|line| line.2.to_uppercase().ends_with("STK_SKMESH") || line.2.split('.').next().unwrap().to_uppercase().ends_with("STK")).count());
            let ours = fits.iter().filter(|mesh| mesh.split('.').next().unwrap().to_uppercase().ends_with(end)).count();
            println!("wardrobe: {end} wears {} of {} styles", fits.len(), FILE.styles.len());
            assert!(fits.len() > 7000 && ours * 10 > plain * 9, "{end}: {ours} of {plain}");
            // Putting one on gives this build's model.
            let line = FILE.styles.iter().find(|line| line.1 == 14 && line.2.split('.').next().unwrap().ends_with("STK") && fitted(line, build).is_some()).unwrap();
            assert!(wear(&store, line.0, 14));
            assert_eq!(store.character(2).appearance.pieces[14].mesh, fitted(line, build).unwrap().as_bytes());
        }
        gone(store, path);
    }

    #[test]
    fn a_weapon_gets_another_look_and_every_weapon_has_one() {
        if !built() {
            return;
        }
        let (store, path) = store("held");
        store.character(2);
        store.run("INSERT INTO choices(slot,weapon,weapon_style) VALUES (?,1479215,1546612)", [store.slot()]);
        let ask = |style| wire::open::<Selected>(SELECTED, &handle(&store, &wire::message(SELECT, &Select { style, place: S(13), flag: 1 })).unwrap()[0]).unwrap().done;
        assert_eq!(ask(1_546_612), 1, "the look it has");
        unlock(&store, store.slot());
        let shield = FILE.weapons.iter().filter(|look| look.1 == 1_479_215).nth(5).unwrap();
        assert_eq!(ask(shield.0), 1);
        assert_eq!((store.character(2).appearance.pieces[13].mesh.as_slice(), store.choices().unwrap().weapon_style), (shield.2.as_bytes(), shield.0));
        let bow = FILE.weapons.iter().find(|look| look.1 == 3314).unwrap();
        assert_eq!(ask(bow.0), 0, "a bow is no shield");
        for weapon in creation::weapons() {
            let mut look = Appearance { pieces: vec![Piece::default(); 20], ..Appearance::default() };
            assert!(take_up(&mut look, weapon.id, 0).is_some() && look.pieces[13].mesh.contains(&b'.'), "{}", weapon.name);
        }
        // Everything the screen can ask about has an answer.
        let all: Vec<u32> = FILE.weapons.iter().flat_map(|look| [look.0, look.0 + IN_HAND[0], look.0 + IN_HAND[1]]).collect();
        assert_eq!(described(&vec![(1, all)], |_| false).1, vec![]);
        gone(store, path);
    }

    #[test]
    fn styles_are_described_and_the_rest_is_left_to_others() {
        if !built() {
            return;
        }
        // Seventy pieces of clothing, a shield's look, one that nobody has heard of, and one that others know.
        let some: Vec<u32> = FILE.styles.iter().map(|line| line.0).take(70).chain([1_546_517, 6, 5]).collect();
        let (answers, rest) = described(&vec![(9, some)], |number| number == 5);
        assert_eq!((answers.len(), rest), (3, vec![(9, vec![5])]));
        assert_eq!(described(&vec![(9, vec![6])], |_| false), (vec![], vec![(9, vec![6])]), "a question about something else");
        let shield = describe(1_546_517);
        assert_eq!((shield.place.0, shield.name.text.as_slice(), shield.icon.is_empty()), (13, &b"Shined Brass"[..], false));
        let mut r = Read::new(&answers[0][12..]);
        (0..DESCRIPTIONS).for_each(|_| assert_eq!(r.unsigned(), Some(0)));
        assert_eq!(Vec::<Described>::take(&mut r).unwrap().len(), AT_ONCE);
        assert_eq!(r.rest, [0x10; 32 - DESCRIPTIONS]);
    }

    #[test]
    fn a_material_goes_on_at_once() {
        if !built() {
            return;
        }
        let (store, path) = store("put-on");
        store.character(2);
        let named = |name: &str| MATERIALS.iter().find(|one| one.2 == name).unwrap().0;
        let (stone, gold) = (named("Stone"), named("Gold"));
        assert!(put_material(&store, Some(stone), "Chest").is_err(), "the wardrobe is closed");
        unlock(&store, store.slot());
        let now = |part: &str| made_of_now(&store).as_array().unwrap().iter().find(|one| one[0] == part).unwrap()[1].clone();
        put_material(&store, Some(stone), "Everything").unwrap();
        assert!(now("Everything") == "Stone" && now("Chest") == "Stone" && now("Skin").is_null() && now("Weapon").is_null());
        // It is in what everybody is told of the hero.
        let told = seen(&store);
        let file = MATERIALS.iter().find(|one| one.0 == stone).unwrap().1.as_bytes().to_vec();
        assert!(told.windows(file.len()).any(|window| window == file));
        assert!(now("Trinket").is_null());
        put_material(&store, Some(stone), "Trinket").unwrap();
        put_material(&store, Some(gold), "Chest").unwrap();
        assert!(now("Chest") == "Gold" && now("Legs") == "Stone" && now("Everything").is_null());
        put_material(&store, Some(materials()[0].0), "Legs").unwrap();
        // Three are all there is room for; one that nothing uses any more makes room.
        assert!(put_material(&store, Some(materials()[1].0), "Feet").is_err() && now("Feet") == "Stone");
        put_material(&store, Some(materials()[1].0), "Legs").unwrap();
        put_material(&store, None, "Everything").unwrap();
        assert!(PARTS.iter().all(|part| now(part.0).is_null()) && store.character(2).appearance.strings_c0.iter().all(|one| one.1.is_empty()));
        assert!(put_material(&store, Some(7), "Chest").is_err() && put_material(&store, None, "Tail").is_err());
        // Picked in the Style screen, put on nothing, and saved: it goes on all the clothes, as the game shows it at once.
        let save = [&SAVE.to_be_bytes()[..], &[1]].concat();
        assert!(handle(&store, &save).unwrap().is_empty());
        handle(&store, &wire::message(MATERIALS_PICKED, &Picked { materials: vec![gold, NO_MATERIAL, NO_MATERIAL] })).unwrap();
        (3..18).for_each(|place| drop(handle(&store, &wire::message(MADE_OF, &MadeOf { picked: S(-1), place: S(place) }))));
        assert!(now("Everything").is_null());
        assert_eq!(handle(&store, &save).unwrap().len(), 1);
        assert_eq!(now("Everything"), "Gold");
        gone(store, path);
    }
}
