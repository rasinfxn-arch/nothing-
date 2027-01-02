//! The player's own hero as the game is told about it when a map has loaded: what it looks like, what it can do, its
//! health, bar, bag and journal. Everything comes from the player file; only the parts that are the same for every hero
//! (`avatar-parts.json`) and a new hero's table of attributes (`starter-attributes.bin`) are files.
use crate::cast::Guise;
use crate::character::{Appearance, Character, Label};
use crate::fields::{self, Fields};
use crate::interest::Appear;
use crate::item::Item;
use crate::powers::{self, Power};
use crate::store::{Choices, Location, Pool};
use crate::wire::{Key, Text, Wire, S};
use crate::{data, facing, numbers, skills};
use std::collections::BTreeMap;
use std::sync::LazyLock;

pub const JOIN: u32 = 0x100e_0005;
/// A hero or thing comes into sight, with all its parts.
pub const APPEARS: u32 = 0x1005_0003;
/// One part of a hero or thing changes.
pub const CHANGES: u32 = 0x1005_0002;

/// Every part a hero has, in the order the game takes them.
const PARTS: [i32; 39] = [2, 5, 8, 9, 10, 11, 15, 22, 23, 24, 25, 26, 28, 31, 32, 37, 39, 40, 41, 42, 44, 46, 47, 48, 52, 54, 60, 62, 63, 64, 66, 67, 68, 71, 72, 73, 76, 79, 80];
/// What every new hero knows besides its power: weapon moves, movement, the basics. The last five are the ways acrobatics
/// has in the air: gliding, the second jump, and both and the rockets with something in the hands.
pub const STARTER_KNOWN: [u32; 45] = [
    0x20ef9, 0x3b253, 0x3b266, 0x3b279, 0x79718, 0x7a892, 0x7eebc, 0x7eecc, 0x7eedc, 0x92bac, 0xb2d41, 0xbf980, 0xd7184, 0xe1a20, 0x227b80, 0x2dfacc, 0x4cba18, 0x4cba39, 0x500ea5, 0x58e9b7,
    0x67bdbb, 0x6858a3, 0x6d238a, 0x74ddda, 0x7505b9, 0x75c531, 0x76435c, 0x76435d, 0x76435e, 0x76435f, 0x764360, 0x7644ed, 0x849580, 0x888625, 0xf58, 0xf59, 0x18030, 0x65e2b, 0x742d0, 0xca265,
    0x65e2a, 0x65c7c, 0xff352, 0xff353, 0xff354,
];
const SKIN: usize = 19;
/// Where the pieces for the two hands are.
const WEAPONS: [usize; 2] = [13, 17];
pub const BAG_PLACES: usize = 35;
const NO_ABILITY: u32 = u32::MAX;
/// How long a drawn weapon stays in the hand after the last move, in seconds. Everybody in the recordings has this value;
/// without it the game puts a weapon away in the moment it is drawn.
const WEAPON_STAYS: f32 = 10.;

static EVERYBODYS: LazyLock<BTreeMap<i32, Vec<u8>>> = LazyLock::new(|| data::json::<BTreeMap<String, String>>("avatar-parts.json").into_iter().filter_map(|(part, hex)| Some((part.parse().ok()?, data::hex(&hex)))).collect());
static ATTRIBUTES: LazyLock<Vec<u8>> = LazyLock::new(|| data::bytes("starter-attributes.bin"));
static SETTINGS: LazyLock<Vec<u8>> = LazyLock::new(|| data::bytes("baked/join-settings.bin"));

/// New values in one part of the hero, on the game server's own connection.
pub fn change(key: u64, part: i32, data: Vec<u8>) -> Vec<u8> {
    let mut out = Vec::new();
    crate::interest::Change { key, part, data }.write(&mut out);
    out[..4].copy_from_slice(&CHANGES.to_be_bytes());
    out
}

/// The number a hero has everywhere in the world.
pub fn key(record: &Character) -> u64 {
    record.key()
}

wire! {
    pub struct Proxy { key: Key, i32_08: S, at: [u32; 3], facing: [u32; 3], words_30: [u32; 7], i32_4c: S, u8_50: u8, i32_54: S }
    pub struct ListRecord { word_08: u32, text: Label, flags: [u8; 3], word_64: u32 }
}

/// The answer to joining the world: who the hero is, where it stands, and the game's own switches and limits (without
/// them the game opens a leftover test menu).
pub fn join(record: &Character, location: &Location) -> Vec<u8> {
    let minus_one = (-1f32).to_bits();
    let proxy = Proxy { key: Key(key(record)), i32_08: S(2), at: location.at, facing: location.facing, words_30: [0, minus_one, minus_one, minus_one, minus_one, minus_one, minus_one], i32_4c: S(2), u8_50: 0, i32_54: S(9) };
    let mut out = JOIN.to_be_bytes().to_vec();
    (proxy, Key(key(record)), 0u32).put(&mut out);
    out.extend_from_slice(&SETTINGS);
    (Text::new(), record.world).put(&mut out);
    out
}

/// What the journal, the purse and the bag add to a hero.
#[derive(Default)]
pub struct Carried {
    /// The journal's part (31), when there is one.
    pub journal: Option<Vec<u8>>,
    pub cash: u64,
    /// (place, item)
    pub bag: Vec<(usize, Item)>,
    /// Marks and other things that count but take no place.
    pub tokens: Vec<Item>,
}

pub struct Hero<'a> {
    pub record: &'a Character,
    pub location: &'a Location,
    pub health: Pool,
    pub power: Pool,
    pub choices: Option<Choices>,
    pub tray: &'a [(i64, u32)],
    pub learned: &'a [u32],
    /// The moves of its weapon.
    pub moves: &'a [u32],
    pub xp: i64,
    pub supercharge: (i64, i64),
    /// The points in its skills.
    pub ranks: skills::Ranks,
    pub carried: Carried,
    /// Who it looks like, if not like itself.
    pub guise: Option<Guise>,
    /// The way it stands and moves, where not the usual one.
    pub ways: Ways,
}

struct Build {
    tree: &'static [u8],
    height: f32,
    width: f32,
}
const BUILDS: [Build; 2] = [
    Build { tree: b"DCANIMTREE.ANIMTREEDEF_PLAYERSTRIKERMEDIUM", height: 2.04, width: 0.7 },
    Build { tree: b"DCANIMTREE.ANIMTREEDEF_PLAYERACROBATLARGE", height: 2.0475, width: 0.76 },
];

/// The lists a hero's abilities are in. List 5 is the bar (28 places), 4 what it knows; 3, 7 and 9 are more bars, empty.
pub fn loadout(tray: &[(i64, u32)], known: &[u32]) -> Vec<u8> {
    let empty = vec![NO_ABILITY; 28];
    let mut bar = empty.clone();
    for &(place, ability) in tray {
        if let Some(slot) = bar.get_mut(place as usize) {
            *slot = ability;
        }
    }
    let lists: [&[u32]; 10] = [&[], &[], &[], &empty, known, &bar, &[], &empty, &[], &empty];
    let records: Vec<ListRecord> = (0..10).map(|index| match index {
        4 | 5 => ListRecord { word_08: 18076, text: Label::new(b"Damage"), flags: [1, (index == 5) as u8, 0], word_64: NO_ABILITY },
        _ => ListRecord { word_08: NO_ABILITY, text: Label { i32_04: S(22), ..Label::default() }, flags: [0; 3], word_64: NO_ABILITY },
    }).collect();
    let mut object = Vec::new();
    (lists.map(<[u32]>::to_vec).to_vec(), records, vec![4u32, 5], Text::new()).put(&mut object);
    Fields::new().signed(2, 5).raw(4, &object).done()
}

/// A part that is the same for every hero, as it was recorded.
pub fn everybodys(part: i32) -> Vec<u8> {
    EVERYBODYS.get(&part).cloned().unwrap_or_default()
}

/// Rage's traits are its powers: one each, had when the power is known.
pub fn rage_traits(learned: &[u32]) -> Vec<(u32, bool)> {
    powers::SETS.rage.powers.iter().enumerate().map(|(n, power)| (0xf2_0001 + n as u32, learned.contains(&power.identifier))).collect()
}

/// What the hero carries (part 22): items, the places they can go, and cash. The game calls the bag full without the sizes.
pub fn carried(items: &[Item], cash: u64, bag: &[(usize, Item)]) -> Vec<u8> {
    const KINDS: [u16; 42] = [0, 11, 6, 5, 3, 7, 4, 9, 15, 1, 2, 8, 12, 12, 10, 14, 15, 13, 16, 16, 16, 16, 18, 18, 19, 19, 19, 19, 20, 20, 18, 21, 21, 21, 18, 18, 18, 22, 22, 22, 22, 22];
    let nothing = |count: u16| [&count.to_be_bytes()[..], &vec![0; count as usize * 2]].concat();
    let item = |item: &Item| [&[0, 25][..], &item.bytes()].concat();
    let all: Vec<u8> = (items.len() as u16).to_be_bytes().into_iter().chain(items.iter().flat_map(item)).collect();
    let kinds: Vec<u8> = (KINDS.len() as u16).to_be_bytes().into_iter().chain(KINDS.iter().flat_map(|kind| [0, 4, (kind >> 8) as u8, *kind as u8])).collect();
    let places: Vec<u8> = (BAG_PLACES as u16).to_be_bytes().into_iter().chain((0..BAG_PLACES).flat_map(|place| bag.iter().find(|b| b.0 == place).map_or(vec![0, 0], |b| item(&b.1)))).collect();
    let emptied = fields::changes(0, &[(5, &[])]);
    Fields::new().u8(0, 0).u16(1, 12).u16(2, BAG_PLACES as u16).u16(3, 9).u64(4, 0).u64(5, 0).u64(6, cash)
        .raw(7, &emptied).raw(8, &emptied).all(9, 24, &nothing(12)).all(10, 10, &nothing(10)).all(11, 20, &nothing(20)).all(12, 7, &nothing(42)).raw(13, &emptied)
        .all(14, 0, &places).all(15, 18, &nothing(9)).all(16, 0, &all).all(17, 84, &kinds).all(18, 84, &kinds).raw(19, &emptied).done()
}

/// Level, experience, and where this level starts and ends, for the bar under the health.
pub fn experience(xp: i64) -> Vec<u8> {
    let level = numbers::level_for(xp);
    let ceiling = numbers::threshold(level + 1).max(xp + 1).min(u32::MAX as i64);
    Fields::new().u16(0, level as u16).unsigned(4, xp as u32).unsigned(5, numbers::threshold(level) as u32).unsigned(6, ceiling as u32).done()
}

pub fn supercharge(now: i64, full: i64) -> Vec<u8> {
    Fields::new().signed(1, now as i32).signed(2, full as i32).done()
}

pub fn health(pool: Pool) -> Vec<u8> {
    Fields::new().u64(3, pool.current as u64).u64(4, pool.maximum as u64).done()
}

pub fn power(pool: Pool) -> Vec<u8> {
    Fields::new().u64(5, pool.current as u64).u64(6, pool.maximum as u64).done()
}

pub fn level(level: u32) -> Vec<u8> {
    Fields::new().u16(20, level as u16).done()
}

/// What the hero knows (part 9): every ability it can use, bar included.
pub fn knows(abilities: impl IntoIterator<Item = u32>) -> Vec<u8> {
    let mut sorted: Vec<u32> = abilities.into_iter().collect();
    sorted.sort_unstable();
    sorted.dedup();
    Fields::new().all(0, 0, &fields::numbers(sorted)).done()
}

/// The pieces a hero wears: (place on the body, the piece as the game takes it).
fn worn(look: &Appearance) -> Vec<(u64, Vec<u8>)> {
    look.pieces.iter().enumerate().filter(|(_, piece)| !piece.mesh.is_empty()).map(|(slot, piece)| {
        // A piece takes its colours from the hero's palette when it names three of them.
        let own = [piece.words_10, piece.words_20, piece.words_30];
        let colours = look.colours.get(slot).and_then(|three| Some([*look.palette.get(usize::try_from(three[0].0).ok()?)?, *look.palette.get(usize::try_from(three[1].0).ok()?)?, *look.palette.get(usize::try_from(three[2].0).ok()?)?])).unwrap_or(own);
        let mut out = Vec::new();
        (34u16, piece.style, colours, S(slot as i32), &piece.mesh).put(&mut out);
        // The last number is the material: which of the hero's, or none.
        ([0u8, 1, (slot == SKIN) as u8, 1], piece.u32_64, S(look.material(slot).map_or(-1, |one| one.0 as i32))).put(&mut out);
        (slot as u64, out)
    }).collect()
}

/// A shield in the hand, for the checks of other files.
#[cfg(test)]
pub fn worn_for_checks() -> Vec<u8> {
    let mut look = Appearance { pieces: vec![Default::default(); 20], ..Appearance::default() };
    look.pieces[WEAPONS[0]].mesh = b"DWEAPONSHIELD.WEAPONSHIELD".to_vec();
    worn(&look).remove(0).1
}

/// A text among the values of a table.
const TEXT: u16 = 11;
/// One material over all of the hero, the skin as well, whatever it wears. DCUO has it for those who are turned to stone.
pub const COVER: u8 = 39;
/// What covers the player's hero all the time: the skin of somebody it looks like, who wears the hero's styles.
static UNDER: std::sync::Mutex<&'static str> = std::sync::Mutex::new("");

/// Covers the hero with a material (`materials.json`), or takes that off again. Its clothes keep their own.
pub fn cover(record: &Character, material: &str) -> Vec<u8> {
    let material = if material.is_empty() { UNDER.lock().map_or("", |under| *under) } else { material };
    change(key(record), 5, Fields::new().text(COVER, material.as_bytes()).done())
}

/// What a hero wears, in which colours and of what materials, as three fields of who it is (part 5).
pub fn dress(look: &Appearance, identity: Fields) -> Fields {
    let worn = worn(look);
    let mut wears = (worn.len() as u16).to_be_bytes().to_vec();
    for (slot, piece) in worn {
        slot.put(&mut wears);
        wears.extend(piece);
    }
    let identity = identity.all(56, 0, &wears);
    if look.palette.is_empty() {
        return identity;
    }
    let mut palette = (look.palette.len() as u16).to_be_bytes().to_vec();
    for (index, colour) in look.palette.iter().enumerate() {
        (index as u64, 14u16, *colour).put(&mut palette);
    }
    let mut materials = (look.strings_c0.len() as u16).to_be_bytes().to_vec();
    for (index, (_, file)) in look.strings_c0.iter().enumerate() {
        (index as u64, TEXT, file).put(&mut materials);
    }
    identity.all(58, 0, &palette).all(59, 0, &materials)
}

fn hand(choices: Option<Choices>) -> u8 {
    choices.and_then(|choices| crate::creation::weapon(choices.weapon)).map_or(0, |weapon| weapon.hand)
}

/// How a hero gets around: the number the game has for it, and its tree of animations.
fn way_of(movement: u32) -> Option<(u32, &'static [u8])> {
    Some(match movement {
        0x2719e2 => (0xcf1, &b"DCANIMTREE.ANIMTREE_FLIGHT"[..]),
        0x2719e7 => (0xdc7, &b"DCANIMTREE.ANIMTREE_ACROBATICS"[..]),
        0x2719e8 => (0xcf5, &b"DCANIMTREE.ANIMTREE_SUPERSPEED"[..]),
        0x2719eb => (0xcf1, &b"DCANIMTREE.ANIMTREE_FLIGHT_DISC"[..]),
        _ => return None,
    })
}

/// A way to move: a set of animations that takes the place of the usual ones, or another tree of them (`movement-styles.json`,
/// made by `tools/movement.py`).
#[derive(serde::Deserialize)]
pub struct Style {
    pub name: String,
    set: String,
    #[serde(default)]
    tree: String,
    /// The way to get around it is made for, or "On foot".
    #[serde(rename = "for")]
    pub sort: String,
}

world! {
    pub static STYLES: Vec<Style> = "movement-styles.json";
}

impl Style {
    fn way<'a>(&'a self, usual: &'a [u8]) -> &'a [u8] {
        if self.tree.is_empty() || !usual.ends_with(b"FLIGHT") { usual } else { self.tree.as_bytes() }
    }
}

/// How somebody of the game stands, walks and runs: a set of animations that takes the place of the usual ones
/// (`stances.json`, made by `tools/stances.py`).
#[derive(serde::Deserialize)]
pub struct Stance {
    pub name: String,
    pub set: String,
    /// The animation it stands with; empty when the set has none.
    pub idle: String,
    /// All of them that would do.
    idles: Vec<String>,
    pub walk: bool,
    pub run: bool,
}

#[derive(serde::Deserialize)]
pub struct Stances {
    pub stances: Vec<Stance>,
    /// By group.
    pub moves: Vec<(String, Vec<Animation>)>,
}

/// The game's number of an animation, its name, the set it is in unless every hero has it, and how it goes on and ends if
/// it has more than one part.
pub type Animation = (u32, String, String, u32, u32);
pub const NO_ANIMATION: u32 = u32::MAX;

world! {
    pub static STANCES: Stances = "stances.json";
}

/// Everything about the way a hero moves that somebody picked.
#[derive(Default, Clone, Copy)]
pub struct Ways {
    pub style: Option<&'static Style>,
    pub stand: Option<&'static Stance>,
    pub walk: Option<&'static Stance>,
    /// The set of an animation that is played once.
    pub playing: &'static str,
    /// How many times as fast as DCUO's own the hero flies, skims or runs with super speed. 0: as DCUO.
    pub pace: f32,
    /// The sets its power needs.
    pub power: &'static [String],
    /// How it hangs in the air, and how it comes down from flying.
    pub hover: Option<&'static Pick>,
    pub landing: Option<&'static Pick>,
    pub block: Option<&'static Pick>,
    pub eyes: Option<&'static Pick>,
    /// It walks as this server's heroes do, any way (`tools/foot_set.py`), unless it walks like somebody.
    pub any_way: bool,
    /// And how it strolls.
    pub gait: Option<&'static Pick>,
    /// It is under water.
    pub swims: bool,
    /// The set of a weapon made of other moves (`arms::style`). Only names nobody else uses are in it, so any free place will do.
    pub fights: &'static str,
}

/// Animations of this server's own (`tools/rebirth_anims.py`): the super jump and the moves of Atomic Re Imagined. They stand
/// under names only one boss used, so every hero can carry them.
const OURS: &str = "DCHRANIMREB02.CHRANIMREB02_ANIMSET";
/// How a hero walks, jogs and sprints ahead. Going aside and back is in `OURS`: whoever it walks like, that is the same.
const OUR_WALK: &str = "DCHRANIMREB03.CHRANIMREB03_ANIMSET";
/// Every body a hero can have, with a tree that has a move for every way to walk (`tools/foot_tree.py`): what DCUO calls it, and
/// what we do. A gorilla walks like one.
const BODIES: (&[u8], &[u8]) = (b"DCANIMTREE.ANIMTREEDEF_PLAYER", b"DCHRANIMREB02.ANIMTREEDEF_REBIRTH");
const GORILLA: &[u8] = b"GORILLA";

/// Meters a second: DCUO's own speed for the ways to get around, and on foot. When the official server slowed a hero down
/// it sent both of them again, each by the same share less.
const TRAVELS: f32 = 16.875;
const RUNS: f32 = 7.5;
/// Strolling, unless its way to walk is slower.
const STROLL: f32 = 2.;
/// As fast as it is unless somebody picks another speed, and what can be picked.
pub const PACE: f32 = 2.;
pub const PACES: std::ops::RangeInclusive<f64> = 1.0..=5.0;
pub const ACROBATICS: u32 = 0x2719e7;
pub const FLIGHT: u32 = 0x2719e2;
pub const SKIMMING: u32 = 0x2719eb;
/// The flying moves of this server's own (`tools/rebirth_anims.py`), which everybody who flies has at first.
const OUR_FLIGHT: &str = "New Flying Moves";
/// And who skims rides a surfboard (`tools/surf.py`; the game's layer draws it).
pub const SURFBOARD: &str = "Silver Surfboard";
/// Swinging on webs, and crawling on walls (`tools/crawl.py`, `tools/swing.py`; the game's layer moves and draws it).
pub const WEBS: &str = "Web Swinging";
/// Flips, wall runs and big jumps out of other games (`tools/borrowed_sets.py`).
pub const TRICKS: &str = "Advanced Acrobatics";

impl Stance {
    /// Whether its set has this way to stand.
    pub fn has_idle(&self, idle: &str) -> bool {
        self.idles.iter().any(|one| one == idle)
    }
}

/// One of the ways to hang in the air or to land: a set with just that in it (`roles.json`).
#[derive(serde::Deserialize)]
pub struct Pick {
    pub name: String,
    pub set: String,
    /// For a way to walk: how fast one strolls with it, in meters a second.
    #[serde(default)]
    pub speed: f32,
}

/// The places for sets of animations, as the game goes through them (DCGAME.EXE 0xF64D40): the sets every hero has, then 24,
/// 25, 26, 28, 29, 32, 27, 45, 33, 30 and 31. Where two have an animation of the same name, the later one counts. 32 is
/// only for women, 27 is a body's own, and a character's special moves are mostly in 30.
///
/// How somebody stands and walks comes early: those sets bring along how that body flies, and would hide the flying moves in 27.
const LOWER: u8 = 28;
const UPPER: u8 = 29;
pub const HOVER: u8 = 45;
const PLAYING: u8 = 33;
const LANDING: u8 = 30;
const BLOCK: u8 = 31;

impl Ways {
    /// How many times as fast as it runs the hero strolls.
    pub fn strolls(&self) -> f32 {
        self.gait.filter(|gait| gait.speed > 0.).map_or(STROLL, |gait| gait.speed) / RUNS
    }

    fn travels(&self) -> f32 {
        TRAVELS * if self.pace > 0. { self.pace } else { 1. }
    }

    /// Which one covers the other, for a hero that stands like one and walks like another.
    fn order(&self) -> [&'static str; 2] {
        let set = |stance: Option<&'static Stance>| stance.map_or("", |stance| stance.set.as_str());
        if self.any_way && self.walk.is_none() {
            return [self.gait.map_or(OUR_WALK, |gait| gait.set.as_str()), set(self.stand)];
        }
        match (self.stand, self.walk) {
            // Sets for standing often have a run too, so the walk covers it; unless it would cover how the hero stands.
            (Some(stand), Some(walk)) if walk.idles.iter().any(|idle| *idle == self.idle()) => [set(Some(stand)), set(Some(walk))],
            (Some(_), Some(_)) => [set(self.walk), set(self.stand)],
            _ => [set(self.stand.or(self.walk)), ""],
        }
    }

    /// The set for one of the places.
    pub fn set(&self, field: u8) -> &'static str {
        if !self.fights.is_empty() && field == self.place_to_fight() {
            return self.fights;
        }
        self.picked(field)
    }

    /// Where the moves of a borrowed weapon go: the first place nothing else has, or the one a block was picked for.
    fn place_to_fight(&self) -> u8 {
        [BLOCK, LANDING, HOVER, 25, 24].into_iter().find(|field| self.picked(*field).is_empty()).unwrap_or(BLOCK)
    }

    fn picked(&self, field: u8) -> &'static str {
        match field {
            24 | 25 => self.power.get(usize::from(field - 24)).map_or("", String::as_str),
            26 => OURS,
            27 => self.style.map_or("", |style| style.set.as_str()),
            UPPER => self.order()[0],
            LOWER => self.order()[1],
            // How one stands with light in the eyes is there while no other move is played.
            PLAYING if self.playing.is_empty() => self.eyes.map_or("", |pick| pick.set.as_str()),
            PLAYING => self.playing,
            HOVER => self.hover.map_or("", |pick| pick.set.as_str()),
            LANDING => self.landing.map_or("", |pick| pick.set.as_str()),
            BLOCK => self.block.map_or("", |pick| pick.set.as_str()),
            _ => "",
        }
    }

    pub fn idle(&self) -> &'static str {
        let Some(stand) = self.stand.filter(|stand| !stand.idle.is_empty()) else { return "" };
        let taken = |idle: &String| self.walk.is_some_and(|walk| walk.idles.contains(idle));
        std::iter::once(&stand.idle).chain(&stand.idles).find(|idle| !taken(idle)).unwrap_or(&stand.idle)
    }
}

/// The hero is under water (`sea`). Whatever way to get around it has, there it swims, which for the game is a way to fly: with the moves
/// DCUO made for Atlanteans.
static SWIMS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
const SWIMMING: &str = "DCHRANIMBA141.CHRANIMBA141_ANIMSET";
/// How many times as fast as DCUO's flying that is.
const STROKES: f32 = 0.62;

/// Whether it swims now; and from now on, if that is said.
pub fn swims(now: Option<bool>) -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    if let Some(now) = now {
        SWIMS.store(now, Relaxed);
    }
    SWIMS.load(Relaxed)
}

/// What a hero picked, or how it swims.
pub fn ways(store: &crate::store::Store) -> Ways {
    let ways = picks(store);
    if !swims(None) {
        return ways;
    }
    Ways { style: STYLES.iter().find(|style| style.set == SWIMMING), hover: None, pace: STROKES, swims: true, ..ways }
}

fn picks(store: &crate::store::Store) -> Ways {
    store.tables(&[("stance", "(slot INTEGER, part TEXT, name TEXT NOT NULL, PRIMARY KEY (slot, part))")]);
    let of = |part: &str| {
        let name = picked(store, part)?;
        STANCES.stances.iter().find(|stance| stance.name == name)
    };
    let pick = |part: &str, all: &'static [Pick]| {
        let name = picked(store, part)?;
        all.iter().find(|pick| pick.name == name)
    };
    Ways { style: style(store), stand: of("stand"), walk: of("walk"), playing: "", pace: pace(store), power: crate::spells::carried(store.character(2).power_name()),
        hover: pick("hover", &crate::roles::ROLES.hovers), landing: pick("landing", &crate::roles::ROLES.landings), block: pick("block", &crate::roles::ROLES.blocks), eyes: pick("eyes", &crate::roles::ROLES.eyes), any_way: has_ours() && picked(store, "walk").is_none_or(|name| !name.is_empty()), gait: pick("walk", &crate::roles::ROLES.gaits), swims: false, fights: crate::arms::style(store).map_or("", |one| one.set.as_str()) }
}

/// What somebody picked for a part of how the hero moves: a name, or nothing on purpose.
fn picked(store: &crate::store::Store, part: &str) -> Option<String> {
    Some(store.one::<(String,)>("SELECT name FROM stance WHERE slot=? AND part=?", rusqlite::params![store.slot(), part])?.0)
}

/// Whether the files with this server's own moves are on this computer: they are made here and never sent to anybody. Without
/// them the game could not find the trees a hero is told to use.
pub fn has_ours() -> bool {
    static HAS: LazyLock<bool> = LazyLock::new(|| {
        has_file("DCHRANIMREB03.UPK")
    });
    *HAS
}

/// Whether that one of them is here: some came later than others.
pub fn has_file(name: &str) -> bool {
    has("ANIMATION2/REBIRTH", name)
}

/// Whether something of ours is in that folder of the game's characters.
pub fn has(folder: &str, name: &str) -> bool {
    let place = folder;
    let folder = std::env::var_os("DCUO_CONTENT").map(std::path::PathBuf::from).or_else(|| Some(std::path::PathBuf::from(std::env::var_os("APPDATA")?).join("dcuo-rebirth").join("content")));
    cfg!(test) || folder.is_some_and(|folder| folder.join("DCGAME/COOKEDPC/CHARACTER").join(place).join(name).is_file())
}

/// How fast the hero gets around. Acrobatics is made of climbing and jumps and stays as it is.
pub fn pace(store: &crate::store::Store) -> f32 {
    store.tables(&[("travel_pace", "(slot INTEGER PRIMARY KEY, times REAL NOT NULL)")]);
    if store.choices().is_some_and(|choices| choices.movement == ACROBATICS) {
        return 1.;
    }
    store.one::<(f64,)>("SELECT times FROM travel_pace WHERE slot=?", [store.slot()]).map_or(PACE, |row| row.0 as f32)
}

/// Tells the game how fast its hero is now.
pub fn take_pace(record: &Character, ways: &Ways) -> Vec<u8> {
    change(key(record), 2, Fields::new().float(6, ways.travels()).float(7, RUNS).done())
}

/// The hero can hardly move, neither on foot nor in its own way.
pub fn hold_still(record: &Character) -> Vec<u8> {
    change(key(record), 2, Fields::new().float(6, 0.3).float(7, 0.1).done())
}

/// The style a hero picked.
pub fn style(store: &crate::store::Store) -> Option<&'static Style> {
    // Every way to get around keeps a style of its own. One for skimming once stayed when a hero took up flying, and hid
    // the flying moves. The older table has one for all of them: that one only counts where it belongs.
    store.tables(&[("movement_style", "(slot INTEGER PRIMARY KEY, name TEXT NOT NULL)"), ("way_style", "(slot INTEGER, movement INTEGER, name TEXT NOT NULL, PRIMARY KEY (slot, movement))")]);
    let movement = store.choices().map_or(0, |choices| choices.movement);
    let way = crate::creation::movement().iter().find(|way| way.0 == movement).map_or("", |way| way.1.as_str());
    let named = |name: &str| STYLES.iter().find(|style| style.name == name && [way, "On foot"].contains(&style.sort.as_str()));
    if let Some((picked,)) = store.one::<(String,)>("SELECT name FROM way_style WHERE slot=? AND movement=?", [store.slot(), i64::from(movement)]) {
        return named(&picked);
    }
    let before = store.one::<(String,)>("SELECT name FROM movement_style WHERE slot=?", [store.slot()]).and_then(|row| named(&row.0));
    before.or_else(|| named(OUR_FLIGHT).filter(|_| has_ours())).or_else(|| named(SURFBOARD).filter(|_| has_file("DCHRANIMREB60.UPK")))
}

/// The hero swings on webs.
pub fn swings(store: &crate::store::Store) -> bool {
    store.choices().is_some_and(|choices| choices.movement == ACROBATICS) && style(store).is_some_and(|style| style.name == WEBS) && has_file("DCHRANIMREB61.UPK")
}

/// Picks a style for the way the hero gets around now. None: the usual one.
pub fn pick_style(store: &crate::store::Store, name: Option<&str>) {
    let _ = style(store);
    let movement = store.choices().map_or(0, |choices| choices.movement);
    store.run("INSERT OR REPLACE INTO way_style VALUES (?,?,?)", rusqlite::params![store.slot(), movement, name.unwrap_or("")]);
}

/// The skeleton of a hero: the one of its body in the creator.
fn skeleton(record: &Character) -> std::borrow::Cow<'_, [u8]> {
    let theirs = if record.tree.starts_with(BODIES.0) { &record.tree[..] } else { BUILDS[0].tree };
    match &theirs[BODIES.0.len()..] {
        size if has_ours() && size != GORILLA => [BODIES.1, size].concat().into(),
        _ => theirs.into(),
    }
}

/// The sizes of a hero's body there is a tree of ours for (`tools/foot_tree.py`).
const OUR_SIZES: [&str; 19] = [
    "ACROBAT", "ACROBATLARGE", "ACROBATMEDIUM", "ENLARGEDACROBAT", "ENLARGEDTHUG", "MESA", "MESAMEDIUM", "MESASMALL", "MONARCHLARGE", "MONARCHMEDIUM", "MONARCHREGULAR", "SPRITE", "SPRITELARGE", "SPRITEMEDIUM",
    "STRIKERLARGE", "STRIKERMEDIUM", "THUG", "THUGMEDIUM", "THUGSMALL",
];

/// The skeleton of somebody the hero plays as. With the hero's own moves it is the one of ours that is as large, or nobody could walk
/// any way with it.
fn tree<'a>(record: &'a Character, guise: &Guise) -> std::borrow::Cow<'a, [u8]> {
    if let Some(size) = guise.boss.and_then(crate::bosses::forms::body_of) {
        return size.as_bytes().into();
    }
    let near = guise.near_size().filter(|size| !guise.own && has_ours() && OUR_SIZES.contains(size));
    match (near, guise.size()) {
        (Some(size), _) => [BODIES.1, size.as_bytes()].concat().into(),
        (None, Some(size)) => size.into(),
        (None, None) => skeleton(record),
    }
}

/// The game has a few animations only women use, and looks for them when a body is one's.
fn woman(choices: Option<Choices>, guise: Option<&Guise>) -> i32 {
    guise.map_or_else(|| choices.is_some_and(|choices| crate::creation::is_woman(choices.body)), Guise::is_woman) as i32
}

/// Who is one of the bosses has that one's own sets of moves too, and stands like it.
fn like_a_boss(identity: Vec<u8>, guise: Option<&Guise>) -> Vec<u8> {
    let Some(kit) = guise.and_then(|guise| guise.boss).and_then(crate::villains::kit) else { return identity };
    let sets = [28u8, 29, 30].into_iter().zip(kit.sets).fold(Fields::new(), |fields, (field, number)| fields.text(field, crate::villains::set(number).as_bytes()));
    crate::arena::with(5, &identity, &sets.text(38, kit.idle.as_bytes()).done()).unwrap_or(identity)
}

/// The fields about the skeleton, the animations, the clothes and the colours: the hero's own or somebody else's.
fn shape(record: &Character, way: Option<&[u8]>, guise: Option<&Guise>, ways: &Ways, mut identity: Fields, whole: bool) -> Fields {
    if let Some(guise) = guise {
        return clothes(record, Some(guise), guise.moves(identity, guise.boss.map_or(&record.name, |name| name.as_bytes()), way, &tree(record, guise), whole, ways));
    }
    // The first set somebody has is the one of its body; a hero's place for it is free.
    for field in 24..=33 {
        let set = ways.set(field);
        if whole || !set.is_empty() {
            identity = identity.text(field, set.as_bytes());
        }
    }
    identity = identity.text(34, &skeleton(record)).text(37, b"DCANIMTREE.ANIMTREE_COMBAT");
    if whole || !ways.idle().is_empty() {
        identity = identity.text(38, ways.idle().as_bytes());
    }
    // In the order of their numbers, as the game reads them.
    if whole {
        identity = identity.text(COVER, skin(guise).as_bytes());
    }
    identity = identity.text(40, &record.name);
    if whole || !ways.set(HOVER).is_empty() {
        identity = identity.text(HOVER, ways.set(HOVER).as_bytes());
    }
    clothes(record, None, way.into_iter().fold(identity, |identity, way| identity.text(49, way)))
}

/// What covers whoever somebody looks like: the material the player picked, or the bare skin under the styles.
fn skin(guise: Option<&Guise>) -> &'static str {
    if let Some(name) = guise.and_then(|guise| crate::wardrobe::material_called(guise.material)) {
        return name;
    }
    guise.filter(|guise| guise.styled || guise.plain).map_or("", |guise| crate::wardrobe::skin_of(guise.model))
}

fn clothes(record: &Character, guise: Option<&Guise>, identity: Fields) -> Fields {
    let Some(guise) = guise else { return dress(&record.appearance, identity) };
    if let Some(look) = guise.styled.then(|| crate::wardrobe::on_somebody(&record.appearance, guise.model)).flatten() {
        return dress(&look, identity);
    }
    let held: Vec<_> = worn(&record.appearance).into_iter().filter(|(slot, _)| WEAPONS.contains(&(*slot as usize))).collect();
    if guise.plain { guise.wears(identity, held) } else { guise.dress(identity, &held) }
}

/// The hero looks like somebody else from now on, or like itself again, or gets around in another way. The game makes its
/// body anew at once.
pub fn become_somebody(record: &Character, choices: Option<Choices>, guise: Option<&Guise>, ways: &Ways) -> Vec<u8> {
    let mut choices = choices.unwrap_or_default();
    if ways.swims {
        choices.movement = FLIGHT;
    }
    let way = way_of(choices.movement);
    let mut identity = Fields::new().signed(6, woman(Some(choices), guise));
    if let Some((mode, _)) = way {
        identity = identity.u32(10, mode).u32(11, choices.movement);
    }
    identity = identity.u32(12, guise.map_or(choices.body, Guise::number));
    if let Some((mode, _)) = way {
        identity = identity.u32(17, mode).u32(18, choices.movement);
    }
    let way = way.map(|(_, usual)| ways.style.map_or(usual, |style| style.way(usual)));
    if let Ok(mut under) = UNDER.lock() {
        *under = skin(guise);
    }
    change(key(record), 5, like_a_boss(shape(record, way, guise, ways, identity, true).done(), guise))
}

/// The hero has another weapon in its hands.
pub fn take_weapon(record: &Character, choices: Choices, guise: Option<&Guise>) -> Vec<u8> {
    let identity = Fields::new().u8(1, hand(Some(choices))).u32(13, choices.weapon).u32(14, choices.weapon).u32(21, choices.weapon).u32(22, choices.weapon_style);
    change(key(record), 5, clothes(record, guise, identity).done())
}

/// The hero has another power.
pub fn take_power(record: &Character, choices: Choices) -> Vec<u8> {
    change(key(record), 5, Fields::new().u32(23, crate::creation::shown(choices.power)).done())
}

/// The moves of Hand Blast among the basics. A hero who fights with other numbers must not know them, or the game would
/// have two moves for one button.
const FIRST_MOVES: [u32; 9] = [242_259, 242_278, 242_297, 501_906, 519_868, 519_900, 519_884, 2_259_840, 497_432];

/// Everything a hero knows: the basics first, then the moves of its weapon, then what it learned.
pub fn known(learned: &[u32], moves: &[u32]) -> Vec<u32> {
    let theirs = moves.is_empty() || moves.contains(&FIRST_MOVES[0]);
    let mut known: Vec<u32> = STARTER_KNOWN.iter().copied().filter(|ability| theirs || !FIRST_MOVES.contains(ability)).collect();
    for ability in moves.iter().chain(learned) {
        if !known.contains(ability) {
            known.push(*ability);
        }
    }
    known
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::Read;
    use crate::part::Part;

    #[test]
    fn a_drawn_weapon_stays_in_the_hand() {
        data::set_folder(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world"));
        let hero = Hero {
            record: &Character::default(), location: &Location { map: Vec::new(), at: [0; 3], facing: [0; 3] }, health: Pool { current: 1, maximum: 1 }, power: Pool { current: 1, maximum: 1 },
            choices: None, tray: &[], learned: &[], moves: &[], xp: 0, supercharge: (0, 0), ranks: skills::Ranks::new(), carried: Carried::default(), guise: None, ways: Ways::default(),
        };
        let said = hero.write();
        let body = Appear::read(&mut Read::new(&said[4..])).unwrap();
        let combat = Part::read(15, &body.parts.iter().find(|part| part.0 == 15).unwrap().1).unwrap();
        assert_eq!(combat.0.iter().map(|field| (field.0, field.1.to_vec())).collect::<Vec<_>>(), [(27, 10f32.to_bits().to_be_bytes().to_vec())]);
    }
}

impl Hero<'_> {
    pub fn write(&self) -> Vec<u8> {
        let (record, choices) = (self.record, self.choices.filter(|c| *c != Choices::default()));
        let build = BUILDS.iter().find(|b| b.tree == record.tree).unwrap_or(&BUILDS[0]);
        let height = choices.filter(|c| c.height_bits != 0).map_or(build.height, |c| f32::from_bits(c.height_bits));
        let physics = Fields::new().float(5, height).float(6, self.ways.travels()).float(7, RUNS).float(8, 3.).float(9, build.width).float(10, 1.)
            .halves(13, facing::to_half(self.location.facing)).u8(15, 9).float(18, 200.).three(22, self.location.at).done();

        // Who it is (part 5): numbers of the creator's choices, then names, then what it wears.
        let mut ids: BTreeMap<u8, u32> = BTreeMap::new();
        let mut movement = None;
        if let Some(c) = choices {
            let shown = crate::creation::shown(c.power);
            ids.extend([(8, c.faction), (11, c.movement), (12, c.body), (13, c.weapon), (14, c.weapon), (18, c.movement), (19, c.origin), (21, c.weapon), (22, c.weapon_style), (23, shown)]);
            movement = way_of(c.movement);
            if let Some((mode, _)) = movement {
                ids.extend([(10, mode), (17, mode), (9, 0x55839f), (16, 0x55839f), (15, u32::MAX), (20, u32::MAX), (64, u32::MAX), (65, 0x898), (66, u32::MAX)]);
            }
        }
        if let Some(guise) = &self.guise {
            ids.insert(12, guise.number());
        }
        // Which hand holds the weapon. Without it every weapon is in the right one, a shield and a bow too.
        let mut identity = Fields::new().u8(1, hand(choices)).signed(6, woman(choices, self.guise.as_ref()));
        for (&field, &value) in ids.range(..24) {
            identity = identity.u32(field, value);
        }
        let way = movement.map(|(_, name)| self.ways.style.map_or(name, |style| style.way(name)));
        identity = shape(record, way, self.guise.as_ref(), &self.ways, identity, false);
        for (&field, &value) in ids.range(59..) {
            identity = identity.u32(field, value);
        }

        let mut parts = EVERYBODYS.clone();
        parts.insert(2, physics);
        parts.insert(5, like_a_boss(identity.done(), self.guise.as_ref()));
        parts.insert(15, Fields::new().float(27, WEAPON_STAYS).done());
        match choices.map(|c| c.faction) {
            Some(0x91a) => drop(parts.insert(39, Fields::new().u32(0, 0x65c2).done())),
            Some(0x91b) => drop(parts.insert(39, Fields::new().u32(0, 0x65c3).done())),
            _ => {}
        }
        let known = known(self.learned, self.moves);
        parts.insert(9, knows(known.iter().copied().chain(self.tray.iter().map(|t| t.1))));
        let items: Vec<Item> = [Item::default(), Item::default()].into_iter().chain(self.carried.tokens.iter().cloned()).collect();
        parts.insert(22, carried(&items, self.carried.cash, &self.carried.bag));
        parts.insert(46, level(record.level.0));
        parts.insert(24, fields::merge(&Fields::new().raw(7, &ATTRIBUTES).done(), &experience(self.xp)));
        parts.insert(32, loadout(self.tray, &known));
        let own = if Power::named(record.power_name()) == Power::Rage { rage_traits(self.learned) } else { Vec::new() };
        parts.insert(skills::PART, skills::part(&self.ranks, &own));
        let pools = Fields::new().signed(0, 1).u64(3, self.health.current as u64).u64(4, self.health.maximum as u64).u64(5, self.power.current as u64).u64(6, self.power.maximum as u64).done();
        parts.insert(8, fields::merge(&pools, &supercharge(self.supercharge.0, self.supercharge.1)));
        if let Some(journal) = &self.carried.journal {
            let had = parts.remove(&31).unwrap_or_else(|| vec![0]);
            parts.insert(31, fields::merge(&had, journal));
        }
        let appear = Appear { number: 0, key: key(record), parts: PARTS.iter().map(|part| (*part, parts.get(part).cloned().unwrap_or_else(|| vec![0]))).collect(), since: 0 };
        let mut out = Vec::new();
        appear.write(&mut out);
        out[..4].copy_from_slice(&APPEARS.to_be_bytes());
        out
    }
}
