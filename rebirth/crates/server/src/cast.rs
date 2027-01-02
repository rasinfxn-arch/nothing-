//! Playing as somebody else: any body from the game's own list of characters (`baked/cast.json.gz`), for a hero that stays
//! who it is. The game has the list already and picks the model, skin and skeleton by the body's number; the hero is only
//! described with another number, and with the size and the animations the list gives that body.
//!
//! Whoever is built like a person can fight and move like the hero. Everybody else gets animations of their own.
//! `cast-names.json` says who is who (`tools/cast.py`).
use crate::avatar::{Ways, HOVER};
use crate::codec::{Read, Write};
use crate::fields::Fields;
use crate::wire::Wire;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

/// Number, model, skin, build, more animations, size, animations, three colours.
#[derive(Deserialize)]
struct Body(u32, usize, usize, #[allow(dead_code)] usize, #[allow(dead_code)] usize, usize, usize, [u32; 3]);

/// How the official server showed somebody with a body.
#[derive(Deserialize)]
struct Seen {
    /// Fields 24 to 33: sets of animations.
    sets: Vec<String>,
    moves: String,
    idle: String,
    way: String,
    /// Pieces it wears, such as a cape, each as its bytes.
    #[serde(default)]
    wears: Vec<String>,
}

#[derive(Deserialize)]
struct Cast {
    models: Vec<String>,
    skins: Vec<String>,
    sizes: Vec<String>,
    sets: Vec<String>,
    bodies: Vec<Body>,
    seen: HashMap<u32, Seen>,
}

/// Name, group, built like a person, how sure the name is.
#[derive(Deserialize)]
struct Name(String, String, u8, u8);

/// An animation: its name and when its hits land.
#[derive(Deserialize)]
struct Animation {
    name: String,
    length: f64,
    hits: Vec<f64>,
}

#[derive(Deserialize)]
struct Animations {
    animations: BTreeMap<u32, Animation>,
    /// Which ones each set has, by name.
    sets: HashMap<String, Vec<String>>,
}

/// Words in the names of animations that go far, and of parts that are nothing by themselves.
const FAR: [&str; 24] = ["PROJECTILE", "BLAST", "BEAM", "CHANNEL", "RANGED", "SPIT", "THROW", "LASER", "LAZER", "EYE", "SPRAY", "VOMIT", "FIREBALL", "ROCKET", "GUN", "PISTOL", "RIFLE", "CANNON", "BOW", "TORPEDO", "TURRET", "FLAME", "CAST", "SUMMON"];
const PARTS: [&str; 9] = ["LOOP", "START", "END", "TELL", "ABILITYSELF", "POSE", "INTO", "DEATH", "DODGE"];

world! {
    static ANIMATIONS: Animations = "animations.json";
    static CAST: Cast = "baked/cast.json.gz";
    static NAMES: HashMap<usize, Name> = "cast-names.json";
    /// Capes, coat tails, wings and the like of each model: (which one, a word a look has to have for it), the usual one first
    /// (`tools/capes.py`). The list of bodies says nothing of them.
    static CAPES: HashMap<usize, Vec<(String, String)>> = "capes.json";
}

/// Different looks of each model that has a name, the usual ones first.
static LOOKS: LazyLock<BTreeMap<usize, Vec<&'static Body>>> = LazyLock::new(|| {
    let mut all: BTreeMap<usize, Vec<&'static Body>> = BTreeMap::new();
    for body in CAST.bodies.iter().filter(|body| NAMES.contains_key(&body.1) && !unusable(&CAST.sizes[body.5])) {
        all.entry(body.1).or_default().push(body);
    }
    for bodies in all.values_mut() {
        let mut usual: HashMap<(usize, usize), usize> = HashMap::new();
        bodies.iter().for_each(|body| *usual.entry((body.5, body.6)).or_default() += 1);
        bodies.sort_by_key(|body| (!CAST.seen.contains_key(&body.0), std::cmp::Reverse(usual[&(body.5, body.6)]), body.0));
        let mut told = HashSet::new();
        bodies.retain(|body| told.insert((body.2, body.7)));
    }
    all
});

/// Bodies whose files carry somebody else's shape (`tools/custom_hero.py`), and how large that one is: the end of a hero's size, and the game's own.
/// The list only says how large the one was whose place it takes.
const CARRIES: [(&str, &str, &str); 3] = [
    ("DCHRNPCICOVIL272", "ACROBAT", "DCANIMTREE.ANIMTREE_MASTER"),
    // The Hulk and Thor.
    ("DCHRNPCICOVIL164", "ACROBAT", "DCANIMTREE.ANIMTREE_MASTER"),
    ("DCHRNPCICOVIL129", "STRIKERLARGE", "DCANIMTREE.ANIMTREEDEF_SCALE113"),
];

const FIRST_GROUPS: [&str; 3] = ["Heroes", "Villains", "Allies and Others"];

/// The game's artists marked some skeletons this way.
fn unusable(size: &str) -> bool {
    size.ends_with("DONOTUSE")
}

/// The number of an animation, by its name.
static NUMBERS: LazyLock<HashMap<&str, u32>> = LazyLock::new(|| ANIMATIONS.animations.iter().rev().map(|(number, one)| (one.name.as_str(), *number)).collect());

/// The number of an animation, by the game's name for it.
pub fn number(name: &str) -> Option<u32> {
    NUMBERS.get(name).copied()
}

/// Whether one of the game's sets has that animation.
pub fn set_has(set: &str, name: &str) -> bool {
    ANIMATIONS.sets.get(set).is_some_and(|names| names.iter().any(|one| one == name))
}

/// What the game calls an animation.
pub fn name_of_move(animation: u32) -> Option<&'static str> {
    ANIMATIONS.animations.get(&animation).map(|one| one.name.as_str())
}

/// When the hits of an animation land.
pub fn lands(animation: u32) -> Vec<f64> {
    ANIMATIONS.animations.get(&animation).map_or(Vec::new(), |one| one.hits.clone())
}

/// Seconds an animation takes.
pub fn length(animation: u32) -> f64 {
    ANIMATIONS.animations.get(&animation).map_or(0., |one| one.length)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Guise {
    pub model: usize,
    pub look: usize,
    /// With its own animations instead of the hero's.
    pub own: bool,
    /// One of the bosses, by its name: as large as that one, and called like it (`bosses::forms`).
    pub boss: Option<&'static str>,
    /// It wears what the hero wears, over its bare body.
    pub styled: bool,
    /// It wears nothing over its plain body (`tools/bare.py`).
    pub plain: bool,
    /// The number of a material that covers all of it (`materials.json`). 0: its own.
    pub material: u32,
}

/// None: there is nobody like that. Without a choice of animations: the hero's for everybody who can have them.
pub fn guise(model: usize, look: usize, own: Option<bool>) -> Option<Guise> {
    let looks = LOOKS.get(&model)?;
    let person = NAMES[&model].2 != 0;
    Some(Guise { model, look: look % looks.len(), own: own.unwrap_or(!person) || !person, boss: None, styled: false, plain: false, material: 0 })
}

/// Everybody there is to pick, by group: [group, [[model, name, how many looks, built like a person, whether its plain body is here], …]].
pub fn list() -> Value {
    let mut groups: BTreeMap<&str, Vec<(&str, usize)>> = BTreeMap::new();
    for model in LOOKS.keys() {
        let Name(name, group, ..) = &NAMES[model];
        groups.entry(group).or_default().push((name, *model));
    }
    // The ones most people look for first, then by name.
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by_key(|(group, _)| FIRST_GROUPS.iter().position(|first| first == group).unwrap_or(FIRST_GROUPS.len()));
    groups.into_iter().map(|(group, mut people)| {
        // Real names first, then the ones that only have a number.
        people.sort_by_key(|(name, model)| (NAMES[model].3 == 0, name.to_lowercase(), *model));
        json!([group, people.into_iter().map(|(name, model)| json!([model, name, LOOKS[&model].len(), NAMES[&model].2, !crate::wardrobe::skin_of(model).is_empty()])).collect::<Vec<_>>()])
    }).collect()
}

/// Everybody one can play as.
pub fn models() -> Vec<usize> {
    LOOKS.keys().copied().collect()
}

/// The one whose model is in that file.
pub fn carried_by(file: &str) -> Option<usize> {
    LOOKS.keys().copied().find(|model| CAST.models[*model].split('.').next().is_some_and(|there| there.eq_ignore_ascii_case(file)))
}

/// Who has this body.
pub fn name_of(body: u32) -> Option<&'static str> {
    let model = CAST.bodies.iter().find(|one| one.0 == body)?.1;
    NAMES.get(&model).map(|name| name.0.as_str())
}

/// A piece somebody wears in that place, by the game's name for it, as the official server wrote those of Superman and Grodd.
fn piece(name: &str, place: i32) -> Vec<u8> {
    let mut out = vec![0, 0x22];
    out.extend(HANGS.to_be_bytes());
    // In its own colours.
    out.extend([0; 36]);
    out.signed(place).text(name.as_bytes());
    out.extend([0, 0, 0, 1, 0, 0, 0, 0, 0x61]);
    out
}

/// The places on a body: what hangs from the shoulders, and where there is room for a second and a third piece, such as a skirt.
const PLACES: [i32; 3] = [16, 7, 4];
/// The number of a style: every piece has one, and what is seen goes by its name.
const HANGS: u32 = 0xe4ad;

impl Guise {
    /// What hangs on it: one of each sort, for its look.
    fn capes(&self) -> Vec<&'static str> {
        let body = self.body();
        let look = format!("{} {}", CAST.models[body.1], CAST.skins.get(body.2).map_or("", String::as_str)).to_uppercase().replace("ULTRAVIOLET", "UV");
        let mut out: Vec<&str> = Vec::new();
        for (name, word) in CAPES.get(&self.model).into_iter().flatten() {
            if word.is_empty() {
                out.push(name);
            } else if look.contains(word.as_str()) {
                // In the place of the usual one, which came just before.
                out.pop();
                out.push(name);
            }
        }
        out
    }

    pub fn name(&self) -> &'static str {
        &NAMES[&self.model].0
    }

    fn body(&self) -> &'static Body {
        LOOKS[&self.model][self.look]
    }

    pub fn number(&self) -> u32 {
        self.body().0
    }

    /// Whether the official server gave it something in the place that is only for women.
    pub fn is_woman(&self) -> bool {
        CAST.seen.get(&self.number()).and_then(|seen| seen.sets.get(32 - 24)).is_some_and(|set| !set.is_empty())
    }

    pub fn state(&self) -> Value {
        let Name(name, _, person, _) = &NAMES[&self.model];
        json!({ "model": self.model, "name": name, "look": self.look, "looks": LOOKS[&self.model].len(), "own": self.own, "person": *person != 0, "moves": self.fights(), "fits": crate::wardrobe::fits(self.model), "styled": self.styled, "bare": !crate::wardrobe::skin_of(self.model).is_empty(), "plain": self.plain, "material": self.material })
    }

    /// Whether the official server let it fly.
    pub fn flies(&self) -> bool {
        CAST.seen.get(&self.number()).is_some_and(|seen| seen.way.contains("FLIGHT")) && !self.name().contains("Citizen")
    }

    /// Whether it is built like a person: then it can do what heroes do.
    pub fn is_person(&self) -> bool {
        NAMES[&self.model].2 != 0
    }

    /// Whether the official server gave this body something in one of the places for sets of animations.
    pub fn has_set(&self, field: usize) -> bool {
        CAST.seen.get(&self.number()).and_then(|seen| seen.sets.get(field - 24)).is_some_and(|set| !set.is_empty())
    }

    /// Whether it has attacks of its own.
    pub fn fights(&self) -> bool {
        let (near, far) = self.attacks();
        !near.is_empty() || !far.is_empty()
    }

    /// The attacks among its own animations, melee and ranged ones, each from the shortest to the longest.
    pub fn attacks(&self) -> (Vec<u32>, Vec<u32>) {
        let body = self.body();
        let sets: Vec<String> = CAST.seen.get(&body.0).map_or(&[][..], |seen| &seen.sets).iter().chain([&CAST.sets[body.6]]).map(|set| set.to_uppercase()).collect();
        // The whole ones of each set; the middle of a longer one only where there is nothing else.
        let of = |set: &String| -> Vec<&'static str> {
            let names: Vec<&str> = ANIMATIONS.sets.get(set).into_iter().flatten().map(String::as_str).filter(|name| name.starts_with("ATTACK")).collect();
            let whole: Vec<&str> = names.iter().copied().filter(|name| !PARTS.iter().any(|part| name.contains(part))).collect();
            if whole.is_empty() { names.into_iter().filter(|name| name.contains("LOOP")).collect() } else { whole }
        };
        // A set made for one character says more about it than one that half the city has.
        let (signature, common): (Vec<&String>, Vec<&String>) = sets.iter().partition(|set| set.contains("ICO"));
        let mut names: Vec<&str> = signature.into_iter().flat_map(of).collect();
        if names.is_empty() {
            names = common.into_iter().flat_map(of).collect();
        }
        names.sort_unstable();
        names.dedup();
        let mut all: Vec<(&str, &Animation, u32)> = names.into_iter().filter_map(|name| Some((name, &ANIMATIONS.animations[NUMBERS.get(name)?], NUMBERS[name]))).collect();
        all.sort_by(|a, b| a.1.length.total_cmp(&b.1.length));
        let (far, near): (Vec<_>, Vec<_>) = all.into_iter().partition(|one| FAR.iter().any(|word| one.0.contains(word)));
        let numbers = |some: Vec<(&str, &Animation, u32)>| some.into_iter().map(|one| one.2).collect();
        (numbers(near), numbers(far))
    }

    fn carries(&self) -> Option<&'static (&'static str, &'static str, &'static str)> {
        let file = CAST.models[self.model].split('.').next()?;
        CARRIES.iter().find(|one| one.0.eq_ignore_ascii_case(file))
    }

    /// The skeleton's size, unless the list leaves it open.
    pub fn size(&self) -> Option<&'static [u8]> {
        if let Some(carries) = self.carries() {
            return Some(carries.2.as_bytes());
        }
        Some(CAST.sizes[self.body().5].as_bytes()).filter(|size| !size.is_empty())
    }

    /// Which of the sizes a hero can have comes nearest to this body, by the end of its name. None: it is much smaller or larger than
    /// any hero.
    pub fn near_size(&self) -> Option<&'static str> {
        if let Some(carries) = self.carries() {
            return Some(carries.1);
        }
        let size = CAST.sizes[self.body().5].strip_prefix("DCANIMTREE.ANIMTREEDEF_")?;
        if let Some(player) = size.strip_prefix("PLAYER") {
            return Some(player);
        }
        let scale: u32 = size.strip_prefix("SCALE")?.get(..3)?.parse().ok()?;
        Some(match scale {
            // (As their `BoneScale` in the game's trees has it: 0.85, 0.95, 1, 1.075 and 1.13. ACROBATMEDIUM is 1.2.)
            80..=89 => "THUGSMALL",
            90..=99 => "THUGMEDIUM",
            100..=104 => "ACROBAT",
            105..=109 => "STRIKERMEDIUM",
            110..=122 => "STRIKERLARGE",
            _ => return None,
        })
    }

    /// The fields of who it is (part 5) from the sets of animations up to the way it moves. `way`: the hero's own.
    /// `whole`: also says what it does not have, for a hero who looked like somebody else until now.
    pub fn moves(&self, mut identity: Fields, name: &[u8], way: Option<&[u8]>, size: &[u8], whole: bool, ways: &Ways) -> Fields {
        let (body, seen) = (self.body(), CAST.seen.get(&self.number()));
        // What somebody picked on purpose is also there when the body has its own animations, but those come first.
        // Whoever only looks like somebody moves as the hero does, in everything. The set the body brings along has a way to stand, walk
        // and fly too: it goes where all of the hero's own come after it, for whatever they lack.
        let as_the_hero = !self.own && crate::avatar::has_ours();
        let bodys = seen.and_then(|seen| seen.sets.get(27 - 24)).map(String::as_str).filter(|set| !set.is_empty()).unwrap_or(&CAST.sets[body.6]);
        let spare = [24, 25, 28].into_iter().find(|field| ways.set(*field).is_empty());
        let hover = |identity: Fields| if whole || !ways.set(HOVER).is_empty() { identity.text(HOVER, ways.set(HOVER).as_bytes()) } else { identity };
        for field in 24..=33u8 {
            // What somebody picked on purpose comes before what the body brings along; its own set stays.
            let picked = if field == 27 { "" } else { ways.set(field) };
            let set = match seen {
                _ if as_the_hero && field != 32 => match ways.set(field) {
                    "" if Some(field) == spare => bodys,
                    set => set,
                },
                _ if !picked.is_empty() => picked,
                Some(seen) => seen.sets.get(usize::from(field) - 24).map_or("", String::as_str),
                // The first set that somebody has is always the one of its body.
                None if field == 27 => &CAST.sets[body.6],
                None => "",
            };
            if whole || !set.is_empty() {
                identity = identity.text(field, set.as_bytes());
            }
        }
        identity = identity.text(34, size);
        if self.own {
            let person = NAMES[&self.model].2 != 0;
            let usual = if person { "DCANIMTREE.ANIMTREE_COMBATNPC" } else if CAST.sizes[body.5].contains("GIANT") { "DCANIMTREE.ANIMTREE_COMBATNPC_GIANT" } else { "DCANIMTREE.ANIMTREE_COMBATNPC_ANIMAL" };
            let or = |said: Option<&'static str>, usual: &'static str| said.filter(|said| !said.is_empty()).unwrap_or(usual).as_bytes();
            identity = identity.text(37, or(seen.map(|seen| seen.moves.as_str()), usual)).text(38, if ways.idle().is_empty() { or(seen.map(|seen| seen.idle.as_str()), "IDLEOPENHAND01") } else { ways.idle().as_bytes() }).text(40, name);
            identity = hover(identity);
            let its = seen.map(|seen| seen.way.as_bytes()).filter(|its| !its.is_empty());
            return its.or(way).into_iter().fold(identity, |identity, way| identity.text(49, way));
        }
        let identity = identity.text(37, b"DCANIMTREE.ANIMTREE_COMBAT");
        let identity = hover(if whole || !ways.idle().is_empty() { identity.text(38, ways.idle().as_bytes()) } else { identity }.text(40, name));
        way.into_iter().fold(identity, |identity, way| identity.text(49, way))
    }

    /// What it wears: its own pieces, and in its hands what the hero holds (`weapons`, as `avatar::worn` writes them).
    pub fn dress(&self, identity: Fields, weapons: &[(u64, Vec<u8>)]) -> Fields {
        let shown: Vec<Vec<u8>> = CAST.seen.get(&self.number()).into_iter().flat_map(|seen| &seen.wears).map(|piece| crate::data::hex(piece)).collect();
        let own = if shown.is_empty() { self.capes().into_iter().zip(PLACES).map(|(name, place)| piece(name, place)).collect() } else { shown };
        // The game goes by that number: it has to be the place on the body, or the piece is left out.
        let own = own.into_iter().filter_map(|piece| Some((Read::new(piece.get(42..)?).signed()? as u64, piece)));
        let held = weapons.iter().filter(|_| NAMES[&self.model].2 != 0).cloned();
        self.wears(identity, held.chain(own).collect())
    }

    /// Its own three colours, as red, green and blue.
    pub fn colours(&self) -> [[u32; 3]; 3] {
        self.body().7.map(|colour| [colour & 255, colour >> 8 & 255, colour >> 16 & 255])
    }

    /// It wears these pieces, in its own colours.
    pub fn wears(&self, identity: Fields, all: Vec<(u64, Vec<u8>)>) -> Fields {
        let mut wears = (all.len() as u16).to_be_bytes().to_vec();
        for (key, piece) in all {
            key.put(&mut wears);
            wears.extend(piece);
        }
        // Its three colours are the fifth to the seventh; the first four are the skin's.
        let mut palette = 4u16.to_be_bytes().to_vec();
        for (index, colour) in self.colours().into_iter().chain([[0; 3]]).enumerate() {
            (4 + index as u64, 14u16, colour).put(&mut palette);
        }
        identity.all(56, 0, &wears).all(58, 0, &palette)
    }
}

/// For checks: what somebody's part 5 says in one of its texts.
pub fn told(part: &crate::part::Part, field: u8) -> String {
    part.0.iter().find(|one| one.0 == field).and_then(|one| Read::new(one.1).text()).map(|text| String::from_utf8_lossy(text).into_owned()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn built() -> bool {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        crate::data::set_folder(world.clone());
        world.join("cast-names.json").is_file() && world.join("baked/cast.json.gz").is_file()
    }

    #[test]
    fn there_is_somebody_to_pick_in_every_group() {
        if !built() {
            return;
        }
        let all = list();
        let groups = all.as_array().unwrap();
        let people: usize = groups.iter().map(|group| group[1].as_array().unwrap().len()).sum();
        let looks: usize = LOOKS.values().map(Vec::len).sum();
        println!("cast: {people} characters in {} groups, {looks} looks, the list has {} bytes", groups.len(), all.to_string().len());
        assert!(people > 1500 && groups.iter().all(|group| !group[1].as_array().unwrap().is_empty()));
        // Whoever can be picked can be made, in every look.
        for (model, looks) in LOOKS.iter() {
            for look in 0..looks.len() {
                let one = guise(*model, look, None).unwrap();
                assert!(CAST.models[one.model].contains('.') && !one.moves(Fields::new(), b"X", None, one.size().unwrap_or(b"A.B"), true, &Ways::default()).done().is_empty());
            }
        }
        assert_eq!(guise(usize::MAX, 0, None), None);
        // Most of them have attacks of their own.
        let fighters = LOOKS.keys().filter(|model| guise(**model, 0, Some(true)).unwrap().fights()).count();
        println!("cast: {fighters} of {} characters fight with animations of their own", LOOKS.len());
        assert!(fighters > 800);
    }

    #[test]
    fn whoever_has_a_cape_wears_it() {
        if !built() {
            return;
        }
        // Written like the ones the official server sent.
        let mut same = 0;
        for wears in CAST.seen.values().flat_map(|seen| &seen.wears) {
            let there = crate::data::hex(wears);
            // Those on the back, in their own colours.
            if there[6..44] == piece("", PLACES[0])[6..44] {
                let name = String::from_utf8_lossy(Read::new(&there[44..]).text().unwrap()).into_owned();
                let mut mine = piece(&name, PLACES[0]);
                mine[2..6].copy_from_slice(&there[2..6]);
                assert_eq!(mine, there, "{name}");
                same += 1;
            }
        }
        assert_eq!(same, 2);
        let wears = |model: usize, look: usize| {
            let part = guise(model, look, Some(true)).unwrap().dress(Fields::new(), &[]).done();
            let part = crate::part::Part::read(5, &part).unwrap();
            String::from_utf8_lossy(part.0.iter().find(|field| field.0 == 56).unwrap().1).into_owned()
        };
        // Batman in his newer suit has the cape of that one. Robin, Owlman, Ra's al Ghul, Doctor Light, Krona, Reign; and Lex Luthor has none.
        for (model, name) in [(0, "HER182_V2_CAPE"), (1, "ICONICBACKROBIN"), (1424, "OWLMAN"), (726, "RASALGHUL"), (1028, "DOCTORLIGHT"), (768, "VIL216_CAPE"), (2249, "VIL357_CAPE")] {
            assert!(wears(model, 0).contains(name), "{model}: {}", wears(model, 0));
        }
        assert!(!wears(621, 0).contains("CHR") && !wears(621, 0).contains("BACK"));
        let (mut all, mut looks) = (0, 0);
        for model in LOOKS.keys().filter(|model| CAPES.contains_key(model)) {
            all += 1;
            for look in 0..LOOKS[model].len() {
                looks += 1;
                assert!(!guise(*model, look, None).unwrap().capes().is_empty());
            }
        }
        println!("cast: {all} characters in {looks} looks wear a cape or the like");
        assert!(all > 200);
    }

    #[test]
    fn superman_is_described_like_the_official_one() {
        if !built() {
            return;
        }
        let (model, look) = LOOKS.iter().find_map(|(model, looks)| Some((*model, looks.iter().position(|body| body.0 == 6_661_025)?))).unwrap();
        let one = guise(model, look, Some(true)).unwrap();
        let bytes = one.dress(one.moves(Fields::new(), b"Hero", None, one.size().unwrap(), false, &Ways::default()), &[]).done();
        let part = crate::part::Part::read(5, &bytes).unwrap();
        assert_eq!(["DCANIMTREE.ANIMTREEDEF_SCALE113", "DCANIMTREE.ANIMTREE_COMBATNPC", "IDLEHEAD01", "DCHRANIMBO120.CHRANIMBO120_ANIMSET", "DCHRANIMICO102.CHRANIMICO102_ANIMSET", "DCANIMTREE.ANIMTREE_FLIGHT"].map(str::to_owned),
                   [34, 37, 38, 27, 30, 49].map(|field| told(&part, field)));
        let field = |number: u8| part.0.iter().find(|field| field.0 == number).unwrap().1;
        // Blue, red and yellow, as recorded.
        assert!(field(58).windows(12).any(|three| three == [0, 0, 0, 0x43, 0, 0, 0, 0x5c, 0, 0, 0, 0x9e]));
        assert!(String::from_utf8_lossy(field(56)).contains("IconicBackSupermanReborn"), "his cape");
        // With the hero's moves he keeps his size, and a shield in his hand.
        let one = guise(model, look, None).unwrap();
        assert!(!one.own);
        let bytes = one.dress(one.moves(Fields::new(), b"Hero", Some(b"DCANIMTREE.ANIMTREE_ACROBATICS"), one.size().unwrap(), false, &Ways::default()), &[(13, crate::avatar::worn_for_checks())]).done();
        let part = crate::part::Part::read(5, &bytes).unwrap();
        assert_eq!(["DCANIMTREE.ANIMTREEDEF_SCALE113", "DCANIMTREE.ANIMTREE_COMBAT", "", "DCANIMTREE.ANIMTREE_ACROBATICS"].map(str::to_owned), [34, 37, 38, 49].map(|field| told(&part, field)));
        assert!(String::from_utf8_lossy(part.0.iter().find(|field| field.0 == 56).unwrap().1).contains("WEAPONSHIELD"));
    }
}
