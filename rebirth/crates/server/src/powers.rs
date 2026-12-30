//! Which abilities each power has, and from what level. Fire is a numbers file. Rage and Hope are this server's own designs
//! (`baked/powers.json`). Ice and the other powers have no list of ours yet: the game shows them from what was recorded.
use crate::spells;
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Deserialize, Debug)]
pub struct Fire {
    pub id: u32,
    pub name: String,
    pub level: u32,
    #[serde(default)]
    pub supercharge_gain: i64,
}

#[derive(Deserialize)]
struct FireFile {
    abilities: Vec<Fire>,
}

#[derive(Deserialize, Debug)]
pub struct Rage {
    pub identifier: u32,
    pub name: String,
    pub level: u32,
    pub cost: i64,
    pub cooldown_ms: i64,
    pub cost_type: String,
    pub mode: String,
    pub damage: i64,
    pub radius: f64,
    pub asset: String,
    pub duration: f64,
    pub tick_damage: i64,
    pub plasma: bool,
    pub plasma_bonus: i64,
}

#[derive(Deserialize, Debug)]
pub struct Hope {
    pub identifier: u32,
    pub name: String,
    pub level: u32,
    pub cost: i64,
    pub cooldown_ms: i64,
}

#[derive(Deserialize)]
pub struct Set<T> {
    /// Its number in the hero creator.
    #[serde(default)]
    pub creator: u32,
    /// The power the game is told this is, when the game doesn't know ours.
    #[serde(default)]
    pub runs_as: u32,
    pub starter: Vec<u32>,
    #[serde(default)]
    pub first: Vec<u32>,
    #[serde(default)]
    pub bar: Vec<u32>,
    #[serde(default = "Vec::new")]
    pub powers: Vec<T>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Sets {
    pub rage: Set<Rage>,
    pub ice: Set<Fire>,
    pub hope: Set<Hope>,
}

world! {
    static FIRE: FireFile = "fire-numbers.json";
    pub static SETS: Sets = "baked/powers.json";
}

pub const FIRE_STARTER: [u32; 2] = [475657, 707420];

pub fn fire() -> &'static [Fire] {
    &FIRE.abilities
}

pub fn fire_row(ability: u32) -> Option<&'static Fire> {
    FIRE.abilities.iter().find(|row| row.id == ability)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Power {
    Fire,
    Rage,
    Ice,
    Hope,
    /// One of `spells`, by its place there.
    Own(usize),
    Other,
}

/// Ice's recorded abilities and the level each comes with; the rest of Ice is among `spells`.
const ICE: [(u32, u32); 5] = [(2, 64_700), (3, 610_640), (5, 1_808_620), (7, 133_427), (9, 861_013)];
/// What a hero with one of `spells` starts with.
static STARTERS: LazyLock<Vec<Vec<u32>>> = LazyLock::new(|| spells::sets().iter().map(|set| set.abilities.iter().filter(|spell| spell.level <= 1).map(|spell| spell.id).collect()).collect());

fn own(name: &[u8]) -> Option<usize> {
    spells::sets().iter().position(|set| set.name.as_bytes() == name)
}

impl Power {
    /// By the name the hero creator gave it, which is what a hero's record keeps.
    pub fn named(name: &[u8]) -> Power {
        match name {
            b"Fire" => Power::Fire,
            b"Rage" => Power::Rage,
            b"Ice" => Power::Ice,
            b"Hope" => Power::Hope,
            _ => own(name).map_or(Power::Other, Power::Own),
        }
    }

    /// Everything a hero of this level has, in the order it unlocks. None: this power has no list of ours.
    pub fn unlocked(self, level: u32) -> Option<Vec<u32>> {
        match self {
            Power::Fire => Some(fire().iter().filter(|row| row.level <= level).map(|row| row.id).collect()),
            Power::Rage => Some(SETS.rage.powers.iter().filter(|row| row.level <= level).map(|row| row.identifier).collect()),
            Power::Hope => Some(SETS.hope.powers.iter().filter(|row| row.level <= level).map(|row| row.identifier).collect()),
            Power::Ice => {
                let mut all: Vec<(u32, u32)> = ICE.to_vec();
                all.extend(own(b"Ice").into_iter().flat_map(|at| &spells::sets()[at].abilities).map(|spell| (spell.level, spell.id)));
                all.sort_by_key(|one| one.0);
                Some(all.into_iter().filter(|one| one.0 <= level).map(|one| one.1).collect())
            }
            Power::Own(at) => Some(spells::sets()[at].abilities.iter().filter(|spell| spell.level <= level).map(|spell| spell.id).collect()),
            Power::Other => None,
        }
    }

    /// What it keeps whatever its level.
    pub fn starter(self) -> &'static [u32] {
        match self {
            Power::Fire => &FIRE_STARTER,
            Power::Rage => &SETS.rage.starter,
            Power::Hope => &SETS.hope.starter,
            Power::Ice => &SETS.ice.starter,
            Power::Own(at) => &STARTERS[at],
            Power::Other => &[],
        }
    }

    /// What a new hero has on its bar.
    pub fn first_bar(self) -> &'static [u32] {
        match self {
            Power::Fire => &[0x74209, 0xacb5c],
            Power::Rage => &SETS.rage.first,
            Power::Hope => &SETS.hope.starter,
            Power::Ice => &SETS.ice.starter,
            Power::Own(at) => &STARTERS[at],
            Power::Other => &[],
        }
    }
}
