//! `spells.json`: powers this server runs by rules of its own (`own-powers.json`), and when the abilities of the other powers
//! do something. The game gets a row for each ability made here, with its name, its icon, its effect and its animation.
use crate::bake::Bake;
use crate::lists;
use crate::rows::Ability;
use crate::sets::{self, Sets};
use serde::Deserialize;
use server::wire::{Wire, S};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

const LIST: &str = "own-powers.json";
/// How often a move that is held hits, in seconds.
const BEAT: f64 = 0.45;
/// Any weapon: what follows an ability, and what only comes as part of a combo, is kept by weapon.
const ANY_WEAPON: u32 = u32::MAX;
/// Which button of the weapon plays a move: melee or ranged, then tapped or held.
const MELEE: i32 = 1;
const RANGED: i32 = 14;
const TAPPED: u32 = 819_690;
const HELD: u32 = 819_688;
/// How the game draws a supercharge, and what it calls a move that goes on while it is held.
const SUPERCHARGE: i32 = 13;
const CHANNEL: u32 = 2;
/// Gliding with rockets is the one way acrobatics moves through the air that a recording has. The game starts the others
/// by these numbers, and without a description of them nothing happens: gliding, the second jump, and both of them and the
/// rockets with something in the hands.
const ROCKETS: u32 = 475_856;
const GLIDE: u32 = 417_322;
const FLIP: u32 = 416_892;
const CARRYING: [u32; 3] = [1_045_330, 1_045_331, 1_045_332];

#[derive(Deserialize)]
struct Animation {
    name: String,
    length: f64,
    hits: Vec<f64>,
}

#[derive(Deserialize)]
struct Animations {
    animations: BTreeMap<u32, Animation>,
}

#[derive(Deserialize)]
struct Spell {
    id: u32,
    name: String,
    icon: String,
    text: String,
    cost: u16,
    #[serde(default)]
    supercharge: bool,
    cooldown: f64,
    #[serde(default)]
    animation: String,
    /// When it does something, for an animation this server cut itself.
    #[serde(default)]
    at: Vec<f64>,
    #[serde(default)]
    channel: Vec<String>,
    #[serde(default)]
    channel_ms: u32,
    /// The button of the weapon that plays it, for a move of a combo.
    #[serde(default)]
    button: String,
    /// The moves that can follow.
    #[serde(default)]
    next: Vec<u32>,
    cast: String,
    shape: String,
    #[serde(default)]
    reach: f32,
}

#[derive(Deserialize)]
struct Power {
    creator: u32,
    name: String,
    #[serde(default)]
    runs_as: u32,
    abilities: Vec<Spell>,
}

#[derive(Deserialize)]
struct File {
    rage: BTreeMap<String, String>,
    rage_next: BTreeMap<String, Vec<u32>>,
    powers: Vec<Power>,
    iconic: Vec<Spell>,
    follow_ups: Vec<Spell>,
    /// Abilities that only play an animation: how a move goes on (`goes_on` in it). Nobody has or presses them.
    #[serde(default)]
    parts: Vec<Spell>,
}

/// The number of the ability every other one is made from that only plays an animation (`spells.rs` of the server).
const PATTERN: u32 = 1_964_999_999;

pub fn pattern() -> Ability {
    let mut row = sets::cast(PATTERN, "Animation", "Plays an animation of the game.", "DUIICONS171.UIICONS171#15", "");
    row.word_10 = 0x44;
    row
}

/// The moves of acrobatics no recording has, each made from the one it is most like.
pub fn acrobatics(rockets: &Ability) -> Vec<Ability> {
    let like = |identifier: u32, animation: u32, name: &str| {
        let mut row = rockets.clone();
        (row.identifier, row.animation, row.word_64, row.shown.name.text) = (identifier, animation, animation, name.as_bytes().to_vec());
        row
    };
    // It is over when its animation is, and leaves no trail.
    let flip = |identifier: u32, animation: u32| Ability { effect: Vec::new(), word_64: u32::MAX, word_7c: 0, ..like(identifier, animation, "Flip") };
    vec![like(GLIDE, 417_277, "Glide"), flip(FLIP, 416_898), like(CARRYING[0], 1_045_380, "Glide"), flip(CARRYING[1], 1_045_382), like(CARRYING[2], 1_045_380, "Rocket-assisted Glide")]
}

/// The recorded move the others are made from.
pub const ACROBATICS_FROM: u32 = ROCKETS;
pub const ACROBATICS: [u32; 5] = [GLIDE, FLIP, CARRYING[0], CARRYING[1], CARRYING[2]];

/// `next` can follow this ability, whatever the weapon.
fn followed(row: &mut Ability, next: &[u32]) {
    if !next.is_empty() {
        row.map_164.0 = vec![(ANY_WEAPON, next.to_vec())];
    }
}

pub struct Own {
    file: File,
    list: Value,
    animations: Animations,
}

impl Animations {
    fn number(&self, name: &str) -> Result<u32, String> {
        self.animations.iter().find(|one| one.1.name == name).map(|one| *one.0).ok_or_else(|| format!("{LIST} names the animation {name}, and the game has none."))
    }

    /// When an ability with this animation does something: where the animation says a hit lands, or somewhat before its middle.
    fn lands(&self, number: u32) -> Option<f64> {
        let one = self.animations.get(&number)?;
        Some(one.hits.first().copied().unwrap_or((one.length * 0.35).clamp(0.25, 0.8)))
    }
}

impl Own {
    pub fn read(bake: &Bake) -> Result<Self, String> {
        let list: Value = lists::read(&bake.world, LIST)?;
        Ok(Self { file: serde_json::from_value(list.clone()).map_err(|why| format!("{LIST}: {why}"))?, list, animations: lists::read(&bake.world, "animations.json")? })
    }

    fn row(&self, spell: &Spell) -> Result<Ability, String> {
        let mut row = sets::cast(spell.id, &spell.name, &spell.text, &spell.icon, &spell.cast);
        (row.cost, row.supercharge) = if spell.supercharge { (0, spell.cost) } else { (spell.cost, 0) };
        row.cooldown_ms = (spell.cooldown * 1000.) as u32;
        row.reach = spell.reach.max(25.).to_bits();
        // As the game's own: aimed at somebody, around the hero, or on the hero alone.
        row.word_10 = match spell.shape.as_str() {
            "one" | "blast" => 0x34,
            "self" => 0x44,
            _ => 0x35,
        };
        if let [first, on, last] = &spell.channel[..] {
            (row.animation, row.word_64, row.word_68) = (self.animations.number(first)?, self.animations.number(on)?, self.animations.number(last)?);
            // Without how long it goes on, the hero takes the first pose and stops.
            (row.word_0c, row.word_7c) = (spell.channel_ms, CHANNEL);
        } else {
            row.animation = self.animations.number(&spell.animation)?;
        }
        if spell.supercharge {
            row.integer_74 = S(SUPERCHARGE);
        }
        if !spell.button.is_empty() {
            let melee = spell.button.ends_with("melee");
            row.integer_74 = S(if melee { MELEE } else { RANGED });
            row.word_70 = if spell.button.starts_with("tap") { TAPPED } else { HELD };
            row.word_10 = if melee { 0x8032 } else { 0x34 };
            row.set_18c = vec![ANY_WEAPON];
        }
        followed(&mut row, &spell.next);
        Ok(row)
    }

    /// The iconic powers, and the moves of all combos.
    pub fn more_rows(&self) -> Result<Vec<Ability>, String> {
        self.file.iconic.iter().chain(&self.file.follow_ups).chain(&self.file.parts).map(|spell| self.row(spell)).collect()
    }

    pub fn iconic_rows(&self) -> Result<Vec<Ability>, String> {
        self.file.iconic.iter().map(|spell| self.row(spell)).collect()
    }

    /// (the power, its name, its rows)
    pub fn rows(&self) -> Result<Vec<(u32, &str, Vec<Ability>)>, String> {
        self.file.powers.iter().map(|power| Ok((if power.runs_as != 0 { power.runs_as } else { power.creator }, power.name.as_str(), power.abilities.iter().map(|spell| self.row(spell)).collect::<Result<_, String>>()?))).collect()
    }

    /// Rage's rows, each with the animation this list gives it.
    pub fn rage(&self, mut rows: Vec<Ability>) -> Result<Vec<Ability>, String> {
        for row in &mut rows {
            if let Some(name) = self.file.rage.get(&row.name()).filter(|name| !name.is_empty()) {
                row.animation = self.animations.number(name)?;
            }
            if let Some(next) = self.file.rage_next.get(&row.name()) {
                followed(row, next);
            }
        }
        Ok(rows)
    }

    pub fn numbers(&self) -> impl Iterator<Item = u32> + '_ {
        self.file.powers.iter().flat_map(|power| &power.abilities).chain(&self.file.iconic).chain(&self.file.follow_ups).chain(&self.file.parts).map(|spell| spell.id).chain(ACROBATICS)
    }

    /// The names of the powers the game never had, by their numbers.
    pub fn new_powers(&self) -> impl Iterator<Item = (u32, &str)> {
        self.file.powers.iter().filter(|power| power.runs_as != 0).map(|power| (power.creator, power.name.as_str()))
    }
}

pub fn bake(bake: &Bake) -> Result<(), String> {
    let (own, sets) = (Own::read(bake)?, Sets::read(bake)?);
    let (mut lands, mut after) = (Map::new(), Map::new());
    for row in own.rage(sets.rage.rows())?.iter().chain(&sets.fire_rows).chain(&sets.ice_rows) {
        if let Some((_, next)) = row.map_164.0.iter().find(|entry| entry.0 == ANY_WEAPON) {
            after.insert(row.identifier.to_string(), json!(next));
        }
        if let Some(at) = own.animations.lands(row.animation) {
            lands.insert(row.identifier.to_string(), json!(at));
        }
    }
    let mut powers = own.list["powers"].clone();
    let (mut iconic, mut follow_ups) = (own.list["iconic"].clone(), own.list["follow_ups"].clone());
    let lists = powers.as_array_mut().into_iter().flatten().map(|power| &mut power["abilities"]).zip(own.file.powers.iter().map(|power| &power.abilities));
    for (list, read) in lists.chain([(&mut iconic, &own.file.iconic), (&mut follow_ups, &own.file.follow_ups)]) {
        for (spell, read) in list.as_array_mut().into_iter().flatten().zip(read) {
            let at = if !read.at.is_empty() {
                read.at.clone()
            } else if let Some(first) = read.channel.first() {
                let start = own.animations.animations[&own.animations.number(first)?].length;
                let beats = (f64::from(read.channel_ms) / 1000. / BEAT) as u32;
                (0..beats.max(1)).map(|beat| start + BEAT * f64::from(beat)).collect()
            } else {
                let number = own.animations.number(&read.animation)?;
                let marked = own.animations.animations[&number].hits.clone();
                if marked.is_empty() { own.animations.lands(number).into_iter().collect() } else { marked }
            };
            spell["lands"] = json!(at);
            for only_for_the_bake in ["text", "animation", "channel", "channel_ms", "at"] {
                spell.as_object_mut().map(|spell| spell.remove(only_for_the_bake));
            }
        }
    }
    let mut wire = Vec::new();
    pattern().put(&mut wire);
    bake.write("spells.json", json!({ "pattern": lists::hexed(&wire), "lands": lands, "after": after, "powers": powers, "iconic": iconic, "follow_ups": follow_ups }).to_string().as_bytes())
}
