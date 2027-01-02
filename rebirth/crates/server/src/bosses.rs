//! Bosses out in the open: DCUO's big villains, each with a place of its own in Metropolis or Gotham. They stand there before
//! the hero comes near, or drop from the sky when it is there already; call henchmen when it gets close for them; pay with cash
//! and might (`might`), by their tier; and are back after a while.
//!
//! None of this is DCUO's own (on the official server they are in missions). The fights are `arena`'s; who they are was looked
//! at in the game, one by one.
use crate::arena::{self, Sort};
use crate::styles::{self, MARTIAL};
use crate::villains::{self, Great};
use crate::{avatar, cast, control, entity, entity_report, heights, lineups, peers, shots, spells};
use crate::clock;
use crate::conn::Conn;
use crate::entity_hurt;
use crate::might;
use crate::patrol::{self, far, state, GANGS};
use crate::store::Store;
use crate::world_script::ALIVE;
use rusqlite::params;
use serde_json::{json, Value as Json};
use std::collections::HashMap;
use std::rc::Rc;

/// Its body, what it is called, and its tier.
type Boss = (usize, &'static str, usize);
/// By tier, from one on: times the health of anybody, times as hard as anybody it hits, points of might and cash for beating it,
/// and the level of might it is made for. In the game one plain blow takes about fifty of a hero's 2700, every two seconds; and
/// a hero without might that only punches takes some two hundred a second.
const TIERS: [(i64, i64, i64, i64, i64); 5] = [(12, 1, 300, 1500, 1), (25, 2, 600, 3000, 4), (48, 3, 1200, 6000, 10), (90, 5, 2400, 12000, 20), (170, 7, 5000, 25000, 32)];
const METROPOLIS: [Boss; 23] = [
    (697, "General Zod", 4), (43, "Bizarro", 3), (621, "Lex Luthor", 3), (62, "Metallo", 3), (396, "Brainiac", 5), (10, "Doomsday", 5), (733, "Ursa", 2), (719, "Non", 3), (100, "Gorilla Grodd", 3), (1027, "Jinx", 1), (1026, "Gizmo", 1),
    (959, "Ultraman", 4), (768, "Krona", 5), (760, "Atrocitus", 4), (504, "Arkillo", 3), (805, "The Top", 1), (806, "The Trickster", 1), (1028, "Doctor Light", 2), (1159, "Kalibak", 4), (1160, "Mantis", 2), (1029, "Mammoth", 2), (2249, "Reign", 3),
    (1240, "Hades", 5),
];
const GOTHAM: [Boss; 17] = [
    (4, "The Joker", 2), (1315, "Harley Quinn", 1), (15, "Bane", 4), (5, "Two-Face", 2), (14, "The Riddler", 1), (23, "The Penguin", 1), (22, "Scarecrow", 2), (79, "Clayface", 5), (726, "Ra's al Ghul", 3), (537, "Talia al Ghul", 2),
    (729, "Lady Shiva", 3), (106, "Deathstroke", 4), (1424, "Owlman", 3), (1587, "Dark Robin", 1), (888, "Klarion", 3), (829, "Tala", 2), (210, "Monsieur Mallah", 3),
];
/// What burns around each of them, and what bursts where its blows land: DCUO's own effects, most of them made for these very
/// villains.
const LOOKS: [(&str, &str, &str); 40] = [
    ("General Zod", "ICOHRO_SUPER_COMBAT01.ICONIC_SUPERMAN_SUPERCHARGED", "ICOVIL_ZOD_COMBAT01.ZOD_SUPER_SLAM"), ("Bizarro", "ICOHRO_SUPER_COMBAT01.ICONIC_KRYPTO_CHARGED", "ICOVIL_BIZZ_COMBAT01.BIZZ_SUPERSLAM_NODELAY_01"),
    ("Lex Luthor", "ICOVIL_LEX_CHARGEUP.ICONIC_LEX_LUTHER_CHARGEUP_GREEN", "ICOVIL_LEX_ELEC_EXPL.LEX_ELECTRIC_EXPLOSION01"), ("Metallo", "ICOHRO_SUPER_COMBAT01.ICONIC_KRYPTO_CHARGED", "ICOVIL_METAL_KRYBM.METALLO_FIERY_EXPLOSION"),
    ("Brainiac", "NPCGEN_THEM1_BRN_COMBAT01.BRAINIAC_THEM1_AURA", "POWMEN_GENERIC_01.MENTAL_EXPLOSION_01"), ("Doomsday", "POWRAG_GENERIC_01.RAG_OVERCHARGED", "ICOHRO_SWAMPTHING_COMBAT01.GROUNDSLAM_EARTHQUAKE"),
    ("Ursa", "ICOHRO_SUPER_COMBAT01.ICONIC_SUPERMAN_SUPERCHARGED", "ICOVIL_ZOD_COMBAT01.ZOD_SKY_SLAM_IMPACT"), ("Non", "ICOHRO_SUPER_COMBAT01.ICONIC_SUPERMAN_SUPERCHARGED", "ICOVIL_BIZZ_COMBAT01.BIZZ_SUPERSLAM_02"),
    ("Gorilla Grodd", "ICOVIL_GRODD_TKAURA.ICONIC_GRODD_MENTAL_TKAURA_PERSISTED", "ICOVIL_GRODD_MLE_BAS.GRODD_UNARMED_SLAM"), ("Jinx", "ICOVIL_ABRA_COMBAT.ABRA_EVIL_AURA", "ICOVIL_ABRA_COMBAT.ABRA_EXPLOSION_01"),
    ("Gizmo", "ICOVIL_ABRA_COMBAT.ELECTRIC_AURA_LOOP_BLUE", "ICOVIL_GIZMO_COMBAT.GRENADE_EXPLOSION"), ("Ultraman", "ICOHRO_SUPER_COMBAT01.ICONIC_SUPERMAN_SUPERCHARGED", "ICOVIL_ZOD_COMBAT01.ZOD_SKY_SLAM_IMPACT"),
    ("Krona", "ICOHRO_KRAYNER_UACOMBAT.KRAYNER_EVIL_AURA", "ICOVIL_BIZZ_COMBAT01.BIZZ_SUPERSLAM_NODELAY_01"), ("Atrocitus", "ICOVIL_ATROCITUS_COMBAT01.ATROCITUS_OVERCHARGED", "ICOVIL_ATROCITUS_COMBAT01.ATROCITUS_BUBBLE_EXPLODE_01"),
    ("Arkillo", "ICOHRO_GL_COMBAT01.YELLOW_OVERCHARGED", "ICOVIL_AMONSUR_COMBAT.SIN_EXPLOSION_01_TINT"), ("The Top", "ICOVIL_ABRA_COMBAT.ELECTRIC_AURA_LOOP", "ICOVIL_ABRA_COMBAT.SPEEDFORCE_EXPLOSION"),
    ("The Trickster", "ICOVIL_ABRA_COMBAT.ABRA_CRYSTAL_AURA", "ICOVIL_TRICK_COMBAT01.TRICKSTER_CONFETTI_EXPLOSION_BIG"), ("Doctor Light", "ICOHRO_FATE_TOTEM.FATE_DAMAGE_AURA", "ICOVIL_DOCTOR_LIGHT.PHOTON_BURST_AOE"),
    ("Kalibak", "POWRAG_GENERIC_01.RAG_OVERCHARGED", "ICOHRO_ORION_COMBAT01.ORION_SHOCKWAVE"), ("Mantis", "ICOHRO_GL_COMBAT01.GL_OVERCHARGED", "POWEAR_GENERIC_01.EARTH_SLAM"), ("Mammoth", "ICOHRO_BLKLIGHT_COMBAT.BKLTNG_ELE_AURA_LOOP", "ICOHRO_SWAMPTHING_COMBAT01.GROUNDSLAM_EARTHQUAKE"),
    ("Reign", "POWRAG_GENERIC_01.RAG_VIOLENCE_AURA", "ICOVIL_ZOD_COMBAT01.ZOD_SUPER_SLAM"), ("Hades", "POWCEL_GENERIC_01.CELESTIAL_DEMONIC_AURA", "POWCEL_GENERIC_01.CELESTIAL_DEMONIC_EXPLOSION"),
    ("The Joker", "ICOVIL_ABRA_COMBAT.ABRA_EVIL_AURA_02", "ICOVIL_TRICK_COMBAT01.TRICKSTER_BATS_EXPLOSION_BIG"), ("Harley Quinn", "ICOVIL_ABRA_COMBAT.ABRA_CRYSTAL_AURA", "ICOVIL_TRICK_COMBAT01.TRICKSTER_CONFETTI_EXPLOSION_02"),
    ("Bane", "ICOHRO_GL_COMBAT01.GL_OVERCHARGED", "ICOVIL_BANE_COMBAT_02.BANE_EXPLOSION01"), ("Two-Face", "ICOVIL_SCRCRW_FIRE.FIRE_ONFIRE_AURA", "ICOVIL_2FACE_COMBAT01.2FACE_FIRE_BARREL_EXPLOSION"), ("The Riddler", "ICOHRO_GL_COMBAT01.GL_OVERCHARGED", "ICOVIL_GIZMO_COMBAT.GRENADE_EXPLOSION"),
    ("The Penguin", "POWICE_GENERIC_01.ICE_CHILLING_AURA", "POWICE_GENERIC_01.ICE_EXPLOSION_LARGE01"), ("Scarecrow", "ICOVIL_SCRCRW_FIRE.FIRE_ONFIRE_AURA", "ICOVIL_SCRCRW_THNDRSLM.SCARECROW_THUNDERSLAM"), ("Clayface", "POWCEL_GENERIC_01.CELESTIAL_DEMONIC_AURA", "POWEAR_GENERIC_01.EARTH_SLAM"),
    ("Ra's al Ghul", "ICOVIL_TALIA_COMBAT01.TALIA_AURA", "POWFIR_GENERIC_01.FIRE_FIERY_EXPLOSION"), ("Talia al Ghul", "ICOVIL_TALIA_COMBAT01.TALIA_AURA", "POWFIR_GENERIC_01.FIRE_FIERY_EXPLOSION_MED"), ("Lady Shiva", "ICOHRO_GL_COMBAT01.YELLOW_OVERCHARGED", "ICOHRO_ORION_COMBAT01.ORION_SHOCKWAVE"),
    ("Deathstroke", "ICOVIL_LARF_COMBAT01.ORANGE_OVERCHARGED", "ICOVIL_ZOD_COMBAT01.ZOD_GRENADE_EXPLODE01"), ("Owlman", "ICOHRO_KRAYNER_UACOMBAT.KRAYNER_EVIL_AURA", "ICOVIL_OWLMAN_COMBAT01.UNARMED_EXPLOSION_01"), ("Dark Robin", "NPCGEN_SHADOWKEEPER01.SHADOWKEEPER_AURA", "NPCGEN_SHADOWKEEPER01.SHADOWKEEPER_AURA_EXPLODE"),
    ("Klarion", "ICOHRO_ZAT_COMBAT01.ZATANNA_AURA", "ICOHRO_CONSTANTINE.SORCERY_EXPLOSION_01"), ("Tala", "ICOVIL_ABRA_COMBAT.ABRA_EVIL_AURA", "ICOHRO_CONSTANTINE.SORCERY_EXPLOSION_01"), ("Monsieur Mallah", "ICOVIL_LARF_COMBAT01.ORANGE_OVERCHARGED", "ICOVIL_GRODD_MLE_BAS.GRODD_UNARMED_SLAM"),
];

/// How the world ends when each of them comes: in fire (0), in a storm (1), in a hole in the sky (2), under falling stars (3), in
/// poison (4), under ash (5) or in blood (6); and its colour. The game's layer draws it (`doom.rs` there).
const OMENS: [(&str, u8, [f32; 3]); 40] = [
    ("General Zod", 3, [1., 0.55, 0.25]), ("Bizarro", 2, [0.45, 0.4, 0.95]), ("Lex Luthor", 1, [0.35, 1., 0.45]), ("Metallo", 4, [0.25, 1., 0.35]), ("Brainiac", 2, [0.65, 0.3, 1.]), ("Doomsday", 3, [1., 0.18, 0.08]), ("Ursa", 1, [0.9, 0.4, 1.]),
    ("Non", 5, [0.5, 0.62, 0.85]), ("Gorilla Grodd", 2, [0.3, 0.55, 1.]), ("Jinx", 2, [1., 0.3, 0.7]), ("Gizmo", 1, [0.4, 1., 0.85]), ("Ultraman", 6, [1., 0.28, 0.2]), ("Krona", 2, [0.35, 0.8, 1.]), ("Atrocitus", 6, [1., 0.06, 0.05]),
    ("Arkillo", 1, [1., 0.85, 0.15]), ("The Top", 0, [1., 0.9, 0.25]), ("The Trickster", 5, [1., 0.6, 0.9]), ("Doctor Light", 1, [1., 0.98, 0.85]), ("Kalibak", 0, [1., 0.4, 0.12]), ("Mantis", 4, [0.45, 1., 0.3]), ("Mammoth", 5, [0.75, 0.55, 0.35]),
    ("Reign", 3, [0.85, 0.12, 0.35]), ("Hades", 0, [0.3, 1., 0.6]), ("The Joker", 4, [0.5, 1., 0.2]), ("Harley Quinn", 0, [1., 0.22, 0.4]), ("Bane", 1, [0.3, 1., 0.25]), ("Two-Face", 0, [1., 0.55, 0.25]), ("The Riddler", 2, [0.2, 1., 0.35]),
    ("The Penguin", 5, [0.6, 0.85, 1.]), ("Scarecrow", 4, [1., 0.55, 0.12]), ("Clayface", 5, [0.8, 0.45, 0.22]), ("Ra's al Ghul", 2, [0.4, 1., 0.65]), ("Talia al Ghul", 1, [0.35, 0.85, 0.55]), ("Lady Shiva", 6, [1., 0.12, 0.25]), ("Deathstroke", 3, [1., 0.5, 0.08]),
    ("Owlman", 1, [0.4, 0.42, 0.75]), ("Dark Robin", 2, [0.65, 0.05, 0.15]), ("Klarion", 6, [0.7, 0.2, 1.]), ("Tala", 3, [0.8, 0.3, 1.]), ("Monsieur Mallah", 0, [0.95, 0.7, 0.4]),
];

/// How large they are, by tier: the game's name for that size, and how many meters the body reaches then. A great fight needs a
/// great boss.
const SIZES: [(&str, f64); 5] = [("DCANIMTREE.ANIMTREEDEF_SCALE120", 0.2), ("DCANIMTREE.ANIMTREEDEF_SCALE160", 0.6), ("DCANIMTREE.ANIMTREEDEF_SCALE200", 1.), ("DCANIMTREE.ANIMTREEDEF_GIANT300", 3.2), ("DCANIMTREE.ANIMTREEDEF_GIANT400", 5.)];
/// Those whose bodies are giants' already get along with less.
const SMALLER: [(&str, usize); 6] = [("Brainiac", 2), ("Hades", 2), ("Krona", 3), ("Gorilla Grodd", 1), ("Metallo", 1), ("Clayface", 3)];

fn size(boss: &Boss) -> (&'static str, f64) {
    // Whoever is none of the bosses is as large as DCUO has them.
    if villains::legends::of(boss.1).is_some() {
        return ("", if boss.2 == 5 { 1.5 } else { 0. });
    }
    let (name, own) = SIZES[SMALLER.iter().find(|one| one.0 == boss.1).map_or(boss.2 - 1, |one| one.1)];
    (name, own.max(SIZES[boss.2 - 1].1))
}

/// For what it shoots.
fn shoots(boss: &Boss) -> shots::Villain {
    let legend = villains::legends::of(boss.1).map_or((0, [1., 0.5, 0.2]), |legend| legend.omen);
    let omen = OMENS.iter().find(|omen| omen.0 == boss.1).map_or(legend, |omen| (omen.1, omen.2));
    shots::Villain { wide: size(boss).1, omen: omen.0, colour: omen.1, after: 0., whose: 0 }
}

/// (its aura, its blows), by their names in the game.
fn look(boss: &Boss) -> (String, String) {
    let looks = LOOKS.iter().find(|look| look.0 == boss.1).map(|look| (look.1, look.2)).or_else(|| villains::legends::of(boss.1).map(|legend| legend.looks));
    let whole = |effect: &str| if effect.is_empty() { String::new() } else { format!("DCFX{effect}") };
    looks.map_or_else(Default::default, |looks| (whole(looks.0), whole(looks.1)))
}

const CITIES: [(&str, &[Boss]); 2] = [("METROPOLIS/MMET101/MMET101", &METROPOLIS), ("GOTHAM/MGOT101/MGOT101", &GOTHAM)];

const ROMAN: [&str; 5] = ["I", "II", "III", "IV", "V"];

/// How often a hero beat each of them, and what it wants to know of them.
const WON: (&str, &str) = ("boss_won", "(slot INTEGER NOT NULL, name TEXT NOT NULL, times INTEGER NOT NULL, PRIMARY KEY (slot, name))");
/// The songs that still have their turn, and the last one. Kept: who plays for two fights a day would hear the same few otherwise.
const TURNS: (&str, &str) = ("boss_songs", "(one INTEGER PRIMARY KEY CHECK (one=1), waiting TEXT NOT NULL, last INTEGER)");
const WANTS: (&str, &str) = ("boss_wants", "(slot INTEGER PRIMARY KEY, off INTEGER NOT NULL DEFAULT 0, track TEXT)");

/// Meters: from where on one stands there, long before anybody can see it; how far off it goes again; and from where on it is
/// marked for the player.
const COMES: f64 = 260.;
const GOES: f64 = 340.;
const MARKED: f64 = 450.;
/// Whoever is nearer than that when one comes back sees it drop from the sky, from so high up.
const SEES: f64 = 120.;
const HIGH: f64 = 75.;
/// So near its health is shown.
const FIGHTS: f64 = 55.;
/// Nobody comes for a hero that has just arrived and has not gone this far yet: its player may still be looking for the chair.
const SETTLED: f64 = 12.;
/// On all other maps: so many seconds after one the next may come, and so many meters the hero has walked by then.
const REST: f64 = 45.;
const WALKED: f64 = 26.;
/// Seconds until a beaten one is back.
const BACK: f64 = 600.;
const HENCHMEN: usize = 3;
/// The city lasts so many seconds against one, by its tier; every blow that lands takes a piece of it, in percent, and stopping
/// one gives it a breath. It goes faster while nobody stands against it. If it falls, a share of the hero's cash is gone too.
const HOLDS_OUT: [f64; 5] = [400., 370., 340., 310., 290.];
const BLOW_TAKES: f64 = 1.6;
const STOP_GIVES: f64 = 5.;
const LEFT_ALONE: f64 = 2.2;
const LOOTS: f64 = 0.1;
/// People who run: how many at most, how fast in meters a second, and for how many seconds one is seen.
const CROWD: f64 = 7.;
const RUNS: f64 = 5.8;
const SEEN_FOR: f64 = 11.;
/// So far from the fight one can still feel it.
const FELT: f64 = 130.;
/// Once in every fight a hero that is nearly down gets this share of its health back.
const NEARLY: f64 = 0.25;
const SECOND_WIND: f64 = 0.5;

/// What a boss does besides hitting whoever is near. The player is told, and has a moment to do something about it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Move {
    /// It strikes the ground around it: out of the ring.
    Slam,
    /// It leaps to where the hero is now: away from there.
    Leap,
    /// Blow after blow comes down where the hero is: keep moving.
    Rain,
    /// It gets away and gathers all it has: somebody has to get to it and hit it before it is done.
    Charge,
    /// A wave goes out over the ground: off the ground.
    Wave,
    /// It reaches for the hero and throws it far across the city, and comes after it; or it waits, and charges.
    Toss,
    /// A beam, a breath or bullets, that way and no other: get beside it or behind it.
    Cone,
    /// It runs right through whoever stands on that line.
    Rush,
    /// Blow after blow at whoever is near, and the last one sends them flying.
    Flurry,
}

/// Seconds between its great moves, by tier; and for each sort the seconds until it lands and how many meters it reaches.
const RESTS: [f64; 5] = [5., 4.4, 3.8, 3.2, 2.6];
const SLAMS: [(f64, f64); 5] = [(2.5, 10.), (2.4, 12.), (2.2, 14.), (2., 16.), (1.9, 19.)];
const LEAPS: [(f64, f64); 5] = [(2., 7.5), (1.9, 8.5), (1.8, 9.5), (1.7, 11.), (1.6, 13.)];
const RAINS: [(f64, f64); 5] = [(1.5, 6.), (1.5, 6.5), (1.4, 7.), (1.35, 7.5), (1.25, 8.)];
const WAVES: [(f64, f64); 5] = [(2.4, 28.), (2.2, 31.), (2., 34.), (1.8, 38.), (1.6, 42.)];
/// Nobody just walks out of this one: it takes a dodge, a sprint or a way into the air in time.
const TOSSES: [(f64, f64); 5] = [(1.4, 11.), (1.3, 13.), (1.2, 15.), (1.1, 18.), (1., 21.)];
const CHARGES: [(f64, f64); 5] = [(7., 24.), (6.5, 24.), (6., 26.), (5.5, 28.), (5., 30.)];
const CONES: [(f64, f64); 5] = [(1.9, 20.), (1.8, 23.), (1.65, 26.), (1.5, 29.), (1.4, 33.)];
const RUSHES: [(f64, f64); 5] = [(1.5, 22.), (1.4, 26.), (1.3, 30.), (1.2, 34.), (1.1, 38.)];
const FLURRIES: [(f64, f64); 5] = [(1., 5.), (0.95, 5.5), (0.9, 6.), (0.85, 6.5), (0.8, 7.)];
/// Half of how wide a cone is, in radians, and of a line, in meters.
const OPENS: f64 = 0.5;
const LINE: f64 = 3.;
/// How often it comes back at once, and how likely it is between two of its great moves.
const BLOWS: usize = 2;
const LIKES: f64 = 0.5;
/// How much of all its health a hero of the might it is made for loses.
const SLAM_HURTS: f64 = 0.3;
const LEAP_HURTS: f64 = 0.28;
const RAIN_HURTS: f64 = 0.16;
const CHARGE_HURTS: f64 = 0.62;
const WAVE_HURTS: f64 = 0.25;
const TOSS_HURTS: f64 = 0.18;
const CONE_HURTS: f64 = 0.24;
const RUSH_HURTS: f64 = 0.24;
const FLURRY_HURTS: f64 = 0.07;
/// How far around it everybody is blown away when it gets stronger: at two thirds of its health, and at one.
const BURSTS: (f64, f64) = (1.3, 22.);
const PHASES: [f64; 2] = [0.66, 0.33];
/// Whom it has an eye on, for so many seconds.
const HUNTS: f64 = 9.;
/// So often in a row it goes after the one it threw. Then it is somebody else's turn, up to so many meters away.
const IN_A_ROW: u32 = 2;
const REACHES: f64 = 190.;
/// From so far away it comes down from above instead of leaping over.
const FROM_ABOVE: f64 = 45.;
/// Meters a hero is thrown, by tier, where the city has room for it (`heights`).
const THROWS: [f64; 5] = [120., 160., 210., 280., 380.];
/// So long it waits for the hero to come down somewhere, and so long it then charges if it doesn't come after it: everybody within
/// a long way is hit, unless somebody flies back and stops it.
const WAITS: f64 = 11.;
const FAR_CHARGE: (f64, f64) = (10., 400.);
/// Off the ground, in meters, and how long ago is still in time.
const JUMPED: f64 = 0.7;
const JUST: f64 = 0.45;
/// A blow from full flight: so fast, in meters a second, and so long ago; what more it takes of all its health; and not again for a while.
const SUPERSONIC: f64 = 24.;
const LATELY: f64 = 1.;
const SUPERSONIC_HURTS: f64 = 0.05;
const AGAIN: f64 = 7.;
const DROPS_IN_RAIN: usize = 4;
/// With so little left it hardly rests any more.
const ANGRY: f64 = 0.3;
/// Meters it gets away before it charges, seconds it takes for a leap, and how near one has to be to stop it.
const BACKS_OFF: f64 = 13.;
const IN_THE_AIR: f64 = 0.5;
const LUNGE: f64 = 7.5;
/// This share of its health taken from near stops it, and then it is out of the fight for so many seconds and takes so much more.
const STOPS: f64 = 0.008;
const STUNNED: f64 = 4.5;
const STUNNED_TAKES: f64 = 0.5;
/// How long before a blow lands it is seen to begin.
const SWINGS: f64 = 0.8;
const GLOWS: &str = "DCFXPOWATM_GENERIC_01.ATOMIC_CHARGEUP";

/// One of them, going on.
struct Act {
    what: Move,
    at: [f64; 3],
    reach: f64,
    began: f64,
    lands: f64,
    /// Its health when it began.
    had: i64,
    swung: bool,
    /// How many more come right after this one.
    more: usize,
    /// Which of its own moves it is, and what the player is told.
    great: Option<&'static Great>,
    says: String,
    /// Which way it goes, for one that goes only one way.
    way: f64,
    /// Everybody who is hit goes flying, whatever it is.
    blasts: bool,
    /// What it gathers is seen (`shots.rs`), under this number.
    seen: Option<u64>,
}

/// Who is there when one of them fights: whom it goes for (where, and which player's hero unless it is this server's own), this
/// server's own hero, and all the others.
struct Fighters<'a> {
    hero: [f64; 3],
    whom: Option<u8>,
    own: [f64; 3],
    others: &'a [(u8, [f64; 3])],
}

struct Here {
    boss: &'static Boss,
    ordinal: i64,
    /// Its henchmen, once they were called; whether the hero had its second wind; and whether it is still in the air.
    called: Option<Vec<i64>>,
    wind: bool,
    falls: bool,
    act: Option<Act>,
    /// When the next one begins, and which that is.
    next: f64,
    turn: usize,
    /// From where to where it leaps, and when.
    leap: Option<([f64; 3], [f64; 3], f64)>,
    /// How high that goes in between.
    hop: f64,
    /// Until when it is stunned, and its health then.
    stunned: Option<(f64, i64)>,
    angry: bool,
    /// Where the fight is: at its home, until it throws the hero somewhere else.
    base: [f64; 3],
    /// It threw the hero, and waits until then for it to land; how often it did; and where it comes down next, and when.
    waits: Option<f64>,
    tosses: u32,
    chase: Option<([f64; 3], f64)>,
    /// It was introduced.
    met: bool,
    /// How much of the city still stands, in percent.
    city: f64,
    /// Its health a moment ago, and when it was hit out of full flight.
    left: i64,
    struck: f64,
    /// Which of the crew's songs the fight has. The least of them have DCUO's own music.
    song: Option<u8>,
    /// Whom it is after, until when: this server's own hero, or another player's.
    prey: Option<(Option<u8>, f64)>,
    /// When it sent somebody flying the last time, whether far across the city, and where that one was seen to stand since when.
    threw: f64,
    far: bool,
    still: ([f64; 3], f64),
    /// How often it has shown off since it was met, and when that was.
    roars: (u32, f64),
    /// Whom it threw last, and how often in a row.
    row: (Option<Option<u8>>, u32),
    /// How often it got stronger.
    phase: usize,
    flurried: bool,
    /// A hero has it in its hands, or just let go of it (`ram`).
    rammed: bool,
}

/// One of the city's people, who runs for its life.
struct Runner {
    ordinal: i64,
    at: [f64; 3],
    way: f64,
    until: f64,
    /// When the game was told last.
    told: f64,
}

/// What beating one brings.
#[derive(Default, Debug, PartialEq)]
pub struct Won {
    pub cash: i64,
    pub might: i64,
    /// The city fell: this share of the hero's cash is gone.
    pub looted: f64,
    /// The hero is knocked off its feet, or thrown across the city.
    pub knocked: bool,
    pub thrown: bool,
}

pub struct Bosses {
    store: Rc<Store>,
    here: Vec<Here>,
    /// Who was beaten, and when it is back.
    down: HashMap<&'static str, f64>,
    map: Vec<u8>,
    /// Where the hero came in, until it went off from there.
    came: Option<[f64; 3]>,
    /// Where each of this map lives.
    homes: Vec<(&'static Boss, [f64; 3])>,
    /// On all other maps: who comes, whose turn it is and from when on, and where the hero has walked.
    line: Vec<&'static Boss>,
    turn: usize,
    comes: f64,
    trail: lineups::Trail,
    /// The hero is on its feet, and there is a sky over this map: only the layer knows.
    footing: (bool, bool),
    note: Option<(String, f64)>,
    looked: f64,
    /// How often something hit the ground: the player's picture shakes with it.
    thuds: u32,
    /// The last throw: which one it is, and the way the hero goes.
    toss: (u32, Option<heights::Arc>),
    /// The last blows on the ground, for the picture: which one, where, how far around, and whether with fire.
    blows: Vec<(u32, [f64; 3], f64, bool)>,
    /// Where it burns, around which place.
    burns: ([f64; 3], Vec<[f64; 4]>),
    /// Where the hero came down from it.
    landed: Option<[f64; 3]>,
    /// When the hero was last off the ground, and at full speed.
    jumped: f64,
    fast: f64,
    /// What stands across the picture, and until when.
    banner: Option<(String, String, f64)>,
    crowd: Vec<Runner>,
    /// When the next of them comes, and when all of this was last looked at.
    next_runner: f64,
    last: f64,
    /// Somebody else's boss threw the hero: until then it is on its way.
    flies: f64,
    /// The songs that have their turn before any comes again.
    songs: Vec<u8>,
    last_song: Option<u8>,
    /// The player is one of them (`forms`).
    form: Option<forms::Form>,
}

world! {
    /// Places in the open for each city, far from each other (`tools/arenas.py`).
    static ARENAS: HashMap<String, Vec<[f64; 3]>> = "arenas.json";
}

/// How many songs the crew has for these fights (`songs.json`); the player's own layer has the same list and plays them.
static SONGS: std::sync::LazyLock<u8> = std::sync::LazyLock::new(|| {
    let all: Vec<Json> = serde_json::from_str(include_str!("../../../songs.json")).expect("the list of songs is broken");
    all.iter().filter(|song| song["screen"].is_null()).count() as u8
});

world! {
    /// What the maps are called: groups of (name, map).
    static MAPS: Vec<(String, Vec<Named>)> = "maps.json";
}

#[derive(serde::Deserialize)]
struct Named {
    map: String,
    name: String,
}

/// Who comes to a map that is none of the two open cities.
fn line(map: &str) -> Vec<&'static Boss> {
    let named = |bosses: &'static [Boss]| bosses.iter().map(|boss| (boss.1, boss.2)).collect::<Vec<_>>();
    let all = || CITIES.iter().flat_map(|city| city.1);
    lineups::of(map, [&named(CITIES[0].1), &named(CITIES[1].1)]).into_iter().flatten().filter_map(|name| all().find(|boss| boss.1 == name)).collect()
}

fn spread(map: &str, many: usize) -> Vec<[f64; 3]> {
    ARENAS.get(map).into_iter().flatten().take(many).copied().collect()
}

/// One of its own moves of that sort, if it has one.
fn of(boss: &Boss, what: Move) -> Option<&'static Great> {
    villains::kit(boss.1)?.greats.iter().find(|great| great.0 == what)
}

fn they(boss: &Boss) -> &'static str {
    if ["Ursa", "Jinx", "Reign", "Harley Quinn", "Talia al Ghul", "Lady Shiva", "Tala"].contains(&boss.1) { "SHE " } else { "HE " }
}

/// What the player is told about a move: what it is, and what to do.
fn warns(boss: &Boss, what: Move, great: Option<&Great>) -> String {
    let what_to_do = match what {
        Move::Slam => "GET OUT OF THE RING!",
        Move::Leap => "MOVE!",
        Move::Rain => "KEEP MOVING!",
        Move::Charge => "GET IN AND HIT IT!",
        Move::Wave => "JUMP!",
        Move::Toss => "GET AWAY!",
        Move::Cone => "GET BEHIND IT!",
        Move::Rush => "GET OFF THE LINE!",
        Move::Flurry => return format!("{} GOES ALL OUT: DODGE!", boss.1.to_uppercase()),
    };
    format!("{}: {what_to_do}", great.map_or(boss.1.to_uppercase(), |great| great.1.to_owned()))
}

/// How many meters whoever is hit goes flying. Nothing: they stay on the ground.
fn flies(act: &Act, tier: usize) -> f64 {
    let far = match act.what {
        Move::Toss => return THROWS[tier - 1],
        _ if act.blasts => 45.,
        Move::Rush => 55.,
        Move::Cone => 32.,
        Move::Slam => 26.,
        Move::Leap => 22.,
        Move::Flurry if act.more == 0 => 24.,
        _ => return 0.,
    };
    far * (0.85 + 0.15 * tier as f64)
}

/// The share of all its health a hero loses to it.
fn hurts(what: Move) -> f64 {
    match what {
        Move::Slam => SLAM_HURTS,
        Move::Leap => LEAP_HURTS,
        Move::Rain => RAIN_HURTS,
        Move::Charge => CHARGE_HURTS,
        Move::Wave => WAVE_HURTS,
        Move::Toss => TOSS_HURTS,
        Move::Cone => CONE_HURTS,
        Move::Rush => RUSH_HURTS,
        Move::Flurry => FLURRY_HURTS,
    }
}

/// Whether somebody stands where it hits. `wide`: how large the boss is.
fn is_in(act: &Act, wide: f64, there: [f64; 3]) -> bool {
    let to = [there[0] - act.at[0], there[1] - act.at[1]];
    let away = to[0].hypot(to[1]);
    let (ahead, aside) = (to[0] * act.way.cos() + to[1] * act.way.sin(), (to[1] * act.way.cos() - to[0] * act.way.sin()).abs());
    match act.what {
        // Whoever stands on its toes is hit whichever way it looks.
        Move::Cone => away < act.reach && (away < 2. + wide || aside.atan2(ahead) < OPENS),
        Move::Rush => (-1. ..act.reach + 1.).contains(&ahead) && aside < LINE + wide,
        _ => away < act.reach,
    }
}

/// One of DCUO's effects bursts at somebody.
fn bursts_at(store: &Store, ordinal: i64, effect: &str, now: f64) {
    store.run("INSERT INTO tutorial_cast(slot,created,ability,actor,x,y,z,primary_asset,secondary_asset) VALUES (?,?,?,?,0,0,0,?,?)", params![store.slot(), now, spells::IMPACT, ordinal, effect.as_bytes(), Vec::<u8>::new()]);
}

fn tier(boss: &Boss) -> (i64, i64, i64, i64, i64) {
    TIERS[boss.2 - 1]
}

impl Bosses {
    pub fn new(store: Rc<Store>) -> Self {
        store.tables(&[WON, WANTS, TURNS]);
        forms::begins(&store);
        let (waiting, last_song) = store.one::<(String, Option<i64>)>("SELECT waiting,last FROM boss_songs WHERE one=1", []).unwrap_or_default();
        let mut songs: Vec<u8> = serde_json::from_str(&waiting).unwrap_or_default();
        songs.retain(|song| *song < *SONGS);
        let last_song = last_song.map(|song| song as u8);
        Self { store, here: Vec::new(), down: HashMap::new(), map: Vec::new(), came: None, homes: Vec::new(), line: Vec::new(), turn: 0, comes: 0., trail: lineups::Trail::default(), footing: (false, true), note: None, looked: 0., thuds: 0, toss: (0, None), blows: Vec::new(), burns: ([0.; 3], Vec::new()), landed: None, jumped: 0., fast: 0., banner: None, crowd: Vec::new(), next_runner: 0., last: 0., songs, last_song, flies: 0., form: None }
    }

    /// (whether there are any, the one that is always marked)
    fn wants(&self) -> (bool, Option<String>) {
        self.store.one::<(i64, Option<String>)>("SELECT off,track FROM boss_wants WHERE slot=?", [self.store.slot()]).map_or((true, None), |row| (row.0 == 0, row.1))
    }

    pub fn on(&mut self, yes: bool) {
        self.store.run("INSERT OR IGNORE INTO boss_wants(slot) VALUES (?)", [self.store.slot()]);
        self.store.run("UPDATE boss_wants SET off=? WHERE slot=?", params![i64::from(!yes), self.store.slot()]);
        if !yes {
            self.leave();
        }
    }

    /// Marks one of them wherever it is. None: only those that are near.
    pub fn track(&mut self, name: Option<&str>) -> Result<(), String> {
        if name.is_some_and(|name| !CITIES.iter().flat_map(|city| city.1).any(|boss| boss.1 == name)) {
            return Err("there is no such boss".into());
        }
        self.store.run("INSERT OR IGNORE INTO boss_wants(slot) VALUES (?)", [self.store.slot()]);
        self.store.run("UPDATE boss_wants SET track=? WHERE slot=?", params![name, self.store.slot()]);
        Ok(())
    }

    fn leave(&mut self) {
        for here in std::mem::take(&mut self.here) {
            self.go(here);
        }
    }

    fn go(&self, here: Here) {
        for ordinal in here.called.into_iter().flatten().chain([here.ordinal]) {
            patrol::remove(&self.store, ordinal);
        }
    }

    fn tell(&mut self, what: String, seconds: f64) {
        self.note = Some((what, clock::now() + seconds));
    }

    fn is_back(&self, boss: &Boss, now: f64) -> bool {
        self.down.get(boss.1).is_none_or(|back| now >= *back)
    }

    /// The hero that was thrown came down there.
    pub fn came_down(&mut self, at: [f64; 3]) {
        self.landed = Some(at);
    }

    /// Ten times a second. What the hero won just now. `speed`: how fast it is, in meters a second.
    pub fn tick(&mut self, conn: &Conn, speed: f64) -> Won {
        let (now, mut won) = (clock::now(), Won::default());
        if now - self.looked < 0.09 {
            return won;
        }
        self.looked = now;
        if self.note.as_ref().is_some_and(|note| now >= note.1) {
            self.note = None;
        }
        let Some(location) = conn.location.as_ref().filter(|_| conn.hero_sent) else { return won };
        let at = location.at.map(|bits| f64::from(f32::from_bits(bits)));
        if self.map != location.map {
            self.map = location.map.clone();
            self.came = Some(at);
            self.leave();
            let map = self.map_name();
            self.homes = CITIES.iter().find(|city| city.0 == map).map_or(Vec::new(), |city| city.1.iter().zip(spread(&map, city.1.len())).collect());
            self.line = if self.homes.is_empty() { line(&map) } else { Vec::new() };
            (self.turn, self.comes, self.trail) = (0, now + 6., lineups::Trail::default());
            self.moved_on();
        }
        // Friends throw each other on every map.
        self.from_others(at, now, &mut won);
        let looks = location.facing.map(|bits| f64::from(f32::from_bits(bits)));
        if self.is_good() {
            // One of the heroes: villains come for it as for everybody.
            self.plays(at, looks[1].atan2(looks[0]), now);
        } else if self.form.is_some() {
            // The player is the boss here, and nobody else comes.
            self.leave();
            std::mem::take(&mut self.crowd).iter().for_each(|one| patrol::remove(&self.store, one.ordinal));
            self.banner = self.banner.take().filter(|banner| now < banner.2);
            self.plays(at, looks[1].atan2(looks[0]), now);
            return won;
        }
        if self.homes.is_empty() && self.line.is_empty() || !self.wants().0 {
            return won;
        }
        if speed > SUPERSONIC {
            self.fast = now;
        }
        self.banner = self.banner.take().filter(|banner| now < banner.2);
        let passed = (now - std::mem::replace(&mut self.last, now)).clamp(0., 0.5);
        if !peers::leads(&self.map) {
            // Of all who are on a map one server leads its bosses. This one only shows them (`arena::Abroad`).
            self.leave();
            // Whoever still runs from the last fight goes with them.
            std::mem::take(&mut self.crowd).iter().for_each(|one| patrol::remove(&self.store, one.ordinal));
            return won;
        }
        let others = peers::heroes(&self.map);
        let own_down = self.store.vitals().current <= 0;
        self.next_in_line(at, &others, now);
        // How far the nearest hero is from somewhere.
        let near = |place: [f64; 3]| others.iter().map(|hero| far(place, hero.1)).fold(far(place, at), f64::min);
        self.run_for_it(at, now, passed);
        for mut here in std::mem::take(&mut self.here) {
            // Taken along by a hero it fights on wherever that leaves it.
            if let Some((at, _)) = crate::ram::carries(here.ordinal) {
                (here.base, here.rammed) = (at, true);
            }
            let home = here.base;
            match state(&self.store, here.ordinal) {
                // Everybody was sent away: the hero went to another map, or wanted it so.
                None => continue,
                Some(ALIVE) if near(home) > GOES && !here.rammed && here.waits.is_none() && here.chase.is_none() => {
                    self.go(here);
                    continue;
                }
                Some(ALIVE) => {}
                Some(_) => {
                    arena::shows(entity::effect_off(arena::key_of(here.ordinal)));
                    // Beaten. Its henchmen fight on, and whoever lies there is taken away by the arena.
                    let (_, _, might, cash, _) = tier(here.boss);
                    self.down.insert(here.boss.1, now + BACK);
                    self.store.run("INSERT INTO boss_won VALUES (?,?,1) ON CONFLICT(slot,name) DO UPDATE SET times=times+1", params![self.store.slot(), here.boss.1]);
                    peers::wins(here.boss.1, cash, might);
                    self.tell(format!("{} is beaten! +${cash}, +{might} might", here.boss.1), 7.);
                    if here.met {
                        self.banner = Some((format!("{} IS SAVED", self.city()), format!("{:.0}% OF IT STILL STANDS", here.city), now + 5.));
                    }
                    (won.cash, won.might) = (won.cash + cash, won.might + might);
                    continue;
                }
            }
            if here.falls && !arena::falls(&self.store, here.ordinal) {
                here.falls = false;
                self.thuds += 1;
                self.blows_all(here.base, 7. + 2.5 * here.boss.2 as f64, false);
            }
            // Down to its half it calls for help, from above.
            if here.called.is_none() && arena::share(&self.store, here.ordinal).is_some_and(|share| share < 0.5) {
                let (called, bodies) = GANGS[here.ordinal as usize % GANGS.len()];
                let it = patrol::place(&self.store, here.ordinal).unwrap_or(home);
                let some: Vec<i64> = (0..HENCHMEN).filter_map(|n| {
                    let angle = n as f64 * std::f64::consts::TAU / HENCHMEN as f64;
                    arena::place(&self.store, (bodies[n % bodies.len()], 0), Sort::Enemy, 1, [it[0] + 3. * angle.cos(), it[1] + 3. * angle.sin(), it[2]], angle, called).ok()
                }).collect();
                some.iter().enumerate().for_each(|(n, ordinal)| arena::drop_from(&self.store, *ordinal, HIGH * (0.5 + 0.2 * n as f64)));
                here.called = Some(some);
                self.tell(format!("{} calls for backup!", here.boss.1), 4.);
            }
            // It goes for whom it has an eye on, such as whoever it just threw; or for the nearest one. Always for one who is on their feet.
            let it = patrol::place(&self.store, here.ordinal).unwrap_or(home);
            let all: Vec<([f64; 3], Option<u8>)> = others.iter().map(|hero| (hero.1, Some(hero.0))).chain((!own_down || others.is_empty()).then_some((at, None))).collect();
            let prey = here.prey.filter(|prey| now < prey.1).and_then(|prey| all.iter().find(|one| one.1 == prey.0));
            let (hero, whom) = prey.or_else(|| all.iter().min_by(|a, b| far(it, a.0).total_cmp(&far(it, b.0)))).copied().unwrap_or((at, None));
            arena::hunts(here.ordinal, here.met.then_some(whom));
            self.fight(&mut here, &Fighters { hero, whom, own: at, others: &others }, now, &mut won);
            if here.met {
                let alone = near(here.base) > FELT || own_down && others.is_empty();
                here.city -= 100. / HOLDS_OUT[here.boss.2 - 1] * passed * if alone && here.waits.is_none() && here.chase.is_none() { LEFT_ALONE } else { 1. };
                if here.city <= 0. {
                    self.falls(here, at, now, &mut won);
                    continue;
                }
            }
            let vitals = self.store.vitals();
            if !here.wind && (far(home, at) < FIGHTS || here.act.is_some()) && vitals.current > 0 && (vitals.current as f64) < NEARLY * vitals.maximum as f64 {
                here.wind = true;
                let current = (vitals.current + (SECOND_WIND * vitals.maximum as f64) as i64).min(vitals.maximum);
                self.store.save_vitals(crate::store::Pool { current, maximum: vitals.maximum });
                self.tell("Second wind! Don't give up.".into(), 4.);
            }
            self.here.push(here);
        }
        if self.came.is_some_and(|came| far(came, at) < SETTLED) {
            return won;
        }
        self.came = None;
        let new: Vec<(&'static Boss, [f64; 3])> = self.homes.iter().filter(|home| near(home.1) < COMES && self.is_back(home.0, now) && self.here.iter().all(|here| here.boss.1 != home.0 .1)).copied().collect();
        for (boss, home) in new {
            let angle = (at[1] - home[1]).atan2(at[0] - home[0]);
            let Ok(ordinal) = arena::place(&self.store, (boss.0, 0), Sort::Enemy, tier(boss).1, home, angle, boss.1) else { continue };
            arena::toughen(&self.store, ordinal, tier(boss).0);
            arena::learns(&self.store, ordinal, &villains::kit(boss.1).map_or(Vec::new(), |kit| villains::numbers(kit.near)));
            let grown = self.grown(boss);
            arena::grows(&self.store, ordinal, grown.0, grown.1);
            // It stands there before anybody can see it, or comes from where nobody looked.
            let falls = near(home) < SEES;
            if falls {
                let sky = self.footing.1;
                arena::drop_from(&self.store, ordinal, if sky { HIGH } else { 5. });
                self.tell(if sky { format!("{} drops from the sky!", boss.1) } else { format!("{} has found you!", boss.1) }, 4.);
            }
            self.here.push(Here { boss, ordinal, called: None, wind: false, falls, act: None, next: now + 4., turn: 0, leap: None, stunned: None, angry: false, base: home, waits: None, tosses: 0, chase: None, met: false, city: 100., left: i64::MAX, struck: 0., song: None, hop: 2.5, prey: None, threw: 0., far: false, still: ([0.; 3], 0.), phase: 0, roars: (0, 0.), row: (None, 0), flurried: false, rammed: false });
        }
        won
    }

    /// Where the hero is, as the layer knows it: whether it is on its feet, and whether there is a sky.
    pub fn footing(&mut self, stands: bool, sky: bool) {
        self.footing = (stands, sky);
    }

    /// On a map that nobody measured the next one gets its place: on the hero's own trail, once it has walked a bit.
    fn next_in_line(&mut self, at: [f64; 3], others: &[(u8, [f64; 3])], now: f64) {
        if self.line.is_empty() {
            return;
        }
        if self.footing.0 {
            self.trail.walks(at);
        }
        if let Some((boss, _)) = self.homes.first() {
            if self.is_back(boss, now) {
                return;
            }
            // It is beaten, or has won: it is somebody else's turn, after a while.
            self.homes.clear();
            (self.turn, self.comes, self.trail.went) = (self.turn + 1, now + REST, 0.);
        }
        if now < self.comes || self.trail.went < WALKED {
            return;
        }
        let heads: Vec<[f64; 3]> = others.iter().map(|hero| hero.1).collect();
        let Some(spot) = self.trail.spot(at, &heads) else { return };
        let boss = self.line[self.turn % self.line.len()];
        self.down.remove(boss.1);
        self.homes = vec![(boss, spot)];
    }

    /// How large it is here: under a roof there is no room for a giant.
    fn grown(&self, boss: &Boss) -> (&'static str, f64) {
        let whole = size(boss);
        if self.footing.1 || whole.1 <= SIZES[1].1 { whole } else { SIZES[1] }
    }

    /// One of DCUO's effects bursts at somebody.
    fn bursts(&self, ordinal: i64, effect: &str, now: f64) {
        bursts_at(&self.store, ordinal, effect, now);
    }

    /// What the bosses another server leads did to the hero here, and what was won with them.
    fn from_others(&mut self, at: [f64; 3], now: f64, won: &mut Won) {
        let news = peers::news(&self.map);
        self.thuds += news.thuds;
        for strike in news.strikes {
            if strike.beat {
                self.tell("You won the fight!".into(), 5.);
                continue;
            }
            let vitals = self.store.vitals();
            if vitals.current <= 0 {
                continue;
            }
            let much = strike.points as f64 + vitals.maximum as f64 * strike.share * if strike.level > 0 { might::at(strike.level) } else { 1. };
            // Being thrown is bad enough: nobody dies of it.
            let much = if strike.thrown.is_some() { much.min(vitals.current as f64 * 0.5) } else { much };
            if much >= 1. {
                entity_hurt::receive(&self.store, much as i64, now);
            }
            won.knocked |= strike.knocked;
            if let Some(way) = strike.thrown {
                self.throw(at, way, if strike.far > 0. { strike.far } else { THROWS[THROWS.len() - 1] });
                self.flies = now + WAITS;
                won.thrown = true;
            }
        }
        for (name, cash, might) in news.wins {
            self.store.run("INSERT INTO boss_won VALUES (?,?,1) ON CONFLICT(slot,name) DO UPDATE SET times=times+1", params![self.store.slot(), name]);
            self.tell(format!("{name} is beaten! +${cash}, +{might} might"), 7.);
            (won.cash, won.might) = (won.cash + cash, won.might + might);
        }
    }

    /// Off goes the hero, over the roofs that way. Where there is no room at all it only goes up and comes down again.
    fn throw(&mut self, hero: [f64; 3], way: f64, goes: f64) {
        let arc = heights::of(&self.map_name()).and_then(|city| city.throw(hero, way, goes));
        // Under a roof nobody flies far.
        let up = if self.footing.1 { (8. + goes / 4.).min(40.) } else { 2.5 };
        self.toss = (self.toss.0 + 1, Some(arc.unwrap_or(heights::Arc { from: hero, to: hero, up, seconds: 1.2 + up / 28. })));
        self.landed = None;
    }

    /// The song of the next fight: all of them have their turn, in another order every time, and never one twice in a row.
    fn next_song(&mut self) -> u8 {
        if self.songs.is_empty() {
            self.songs = (0..*SONGS).collect();
            for n in (1..self.songs.len()).rev() {
                self.songs.swap(n, (clock::roll() * (n + 1) as f64) as usize % (n + 1));
            }
            if self.songs.last().copied() == self.last_song {
                self.songs.rotate_left(1);
            }
        }
        self.last_song = self.songs.pop();
        self.keep_songs();
        self.last_song.unwrap_or(0)
    }

    /// The song of a fight that somebody else leads: it had its turn here as well.
    pub fn heard(&mut self, song: u8) {
        if self.last_song != Some(song) {
            self.last_song = Some(song);
            self.songs.retain(|one| *one != song);
            self.keep_songs();
        }
    }

    fn keep_songs(&self) {
        let waiting = serde_json::to_string(&self.songs).unwrap_or_default();
        self.store.run("INSERT OR REPLACE INTO boss_songs(one,waiting,last) VALUES (1,?,?)", params![waiting, self.last_song.map(i64::from)]);
    }

    /// A moment of the fight with one of them.
    fn fight(&mut self, here: &mut Here, who: &Fighters, now: f64, won: &mut Won) {
        let hero = who.hero;
        let (key, me) = (arena::key_of(here.ordinal), who.whom.map_or_else(|| avatar::key(&self.store.character(2)), peers::key_of));
        let (Some(at), Some((left, whole))) = (patrol::place(&self.store, here.ordinal), arena::health_of(&self.store, here.ordinal)) else { return };
        let grade = here.boss.2 - 1;
        let (aura, blow) = look(here.boss);
        let glows = |effect: &str| arena::shows(entity::effect_on(key, effect.as_bytes()));
        if !here.met && far(at, hero) < FIGHTS && !here.falls {
            here.met = true;
            here.song = (here.boss.2 >= 2).then(|| self.next_song());
            here.next = now + 3.;
            self.banner = Some((here.boss.1.to_uppercase(), format!("TIER {}   THE CITY IS AT STAKE", ROMAN[here.boss.2 - 1]), now + 3.8));
            self.thuds += 1;
            glows(&aura);
            here.roars = (0, now + 0.1);
        }
        // Whoever it is, it shows what it has before it begins. The game loads somebody's moves when it makes the first one, and
        // shows nothing of that; so it makes one more.
        if here.met && here.roars.0 < 2 && now >= here.roars.1 && here.act.is_none() {
            here.roars = (here.roars.0 + 1, now + 1.1);
            let greats = villains::kit(here.boss.1).map_or(&[][..], |kit| kit.greats);
            if let Some(play) = greats.iter().find(|great| great.0 == Move::Charge).or(greats.last()).and_then(villains::plays) {
                entity_report::makes(key, me, play).into_iter().for_each(arena::shows);
            }
        }
        // A hero has it in its hands (`ram`): it does nothing of its own, and begins anew after that.
        if crate::ram::carries(here.ordinal).is_some() {
            if here.act.take().is_some() || here.chase.is_some() || here.waits.is_some() {
                arena::busy(&self.store, here.ordinal, false);
            }
            (here.leap, here.chase, here.waits, here.left) = (None, None, None, left);
            here.next = here.next.max(now + 3.);
            return;
        }
        // Thrown so far that nobody would find it any more, it comes back by itself.
        if std::mem::take(&mut here.rammed) && here.met && far(at, hero) > REACHES {
            self.tell(format!("{} COMES BACK FOR YOU!", here.boss.1.to_uppercase()), 2.5);
            self.goes_after(here, at, [hero[0], hero[1], if self.footing.0 { hero[2] } else { at[2] }], now);
            return;
        }
        // A leap goes on whatever else happens.
        if let Some((from, to, began)) = here.leap.filter(|leap| now >= leap.2) {
            let t = ((now - began) / IN_THE_AIR).min(1.);
            let place: [f64; 3] = std::array::from_fn(|n| from[n] + (to[n] - from[n]) * t + if n == 2 { 4. * here.hop * t * (1. - t) } else { 0. });
            let speed = if t < 1. { std::array::from_fn(|n| (to[n] - from[n]) / IN_THE_AIR) } else { [0.; 3] };
            let [x, y, z] = place;
            self.store.run("UPDATE arena_npc SET x=?, y=?, z=? WHERE npc=?", params![x, y, z, here.ordinal]);
            arena::moves(here.ordinal, place, speed);
            if t >= 1. {
                (here.leap, here.hop) = (None, 2.5);
            }
        }
        let was = std::mem::replace(&mut here.left, left);
        if who.own[2] - here.base[2] > JUMPED {
            self.jumped = now;
        }
        // Out of the sky, right into it.
        if left < was && was != i64::MAX && now - self.fast < LATELY && now - here.struck > AGAIN && far(at, who.own) < 10. && left > 0 {
            here.struck = now;
            here.left = (left - (whole as f64 * SUPERSONIC_HURTS) as i64).max(1);
            self.store.set_actor_health(here.ordinal, here.left, whole);
            self.bursts(here.ordinal, &blow, now);
            self.thuds += 1;
            self.tell("SUPERSONIC HIT!".into(), 2.);
            self.blows_all(at, 8., false);
            if here.act.is_none() && here.stunned.is_none() && here.waits.is_none() {
                let _ = self.store.all(|| {
                    control::knock(&self.store, self.store.slot(), here.ordinal, now, 1.2, spells::IMPACT);
                    Ok(())
                });
            }
        }
        if let Some((until, had)) = here.stunned {
            // Whatever hurts it now hurts it more.
            let more = ((had - left).max(0) as f64 * STUNNED_TAKES) as i64;
            if more > 0 {
                self.store.set_actor_health(here.ordinal, (left - more).max(1), whole);
            }
            here.stunned = (now < until).then_some((until, (left - more).max(1)));
            if here.stunned.is_none() {
                glows(&aura);
            }
            here.next = here.next.max(now + 2.);
            return;
        }
        let share = left as f64 / whole as f64;
        if share < ANGRY && !here.angry {
            here.angry = true;
            self.thuds += 1;
            self.bursts(here.ordinal, &blow, now);
            self.tell(format!("{} is furious!", here.boss.1), 3.);
        }
        let down = who.whom.is_none() && self.store.vitals().current <= 0;
        // It comes down where it threw the hero.
        if let Some((spot, when)) = here.chase {
            if now >= when {
                here.chase = None;
                let place = [hero[0], hero[1], spot[2]];
                (here.base, here.leap, here.falls) = (spot, None, true);
                let [x, y, z] = place;
                for table in ["UPDATE arena_npc SET x=?, y=?, z=? WHERE npc=?", "UPDATE arena_who SET x=?, y=?, z=? WHERE ordinal=?"] {
                    self.store.run(table, params![x, y, z, here.ordinal]);
                }
                arena::drop_from(&self.store, here.ordinal, HIGH);
                here.act = Some(Act { what: Move::Leap, at: place, reach: LEAPS[grade].1 + 1.5, began: now, lands: now + HIGH / arena::DROPS, had: left, swung: true, more: 0, great: of(here.boss, Move::Leap), says: format!("{} COMES DOWN ON YOU: MOVE!", here.boss.1.to_uppercase()), way: 0., blasts: false, seen: None });
            }
            return;
        }
        if let Some(until) = here.waits {
            // Another player's hero has come down when it moves no more.
            let landed = if who.whom.is_none() {
                self.landed.take()
            } else {
                if (0..3).any(|n| (here.still.0[n] - hero[n]).abs() > 0.6) {
                    here.still = (hero, now);
                }
                (now - here.threw > 1.2 && now - here.still.1 > 0.4).then_some(hero)
            };
            let Some(there) = landed.or((now >= until).then_some([hero[0], hero[1], here.base[2]])) else { return };
            here.waits = None;
            if !here.far && !down {
                // Right after it, and on it goes.
                let away = far(at, there);
                let share = ((away - 3. - size(here.boss).1) / away.max(0.1)).max(0.);
                let to = [at[0] + (there[0] - at[0]) * share, at[1] + (there[1] - at[1]) * share, there[2]];
                (here.base, here.leap, here.hop) = (there, Some((at, to, now)), (away / 6.).clamp(1.5, 12.));
                here.next = now + IN_THE_AIR + 0.5;
                arena::busy(&self.store, here.ordinal, false);
                return;
            }
            here.tosses += 1;
            if down {
                arena::busy(&self.store, here.ordinal, false);
            } else if here.tosses % 3 != 0 {
                // Up and after it.
                here.leap = Some((at, [at[0], at[1], at[2] + 60.], now));
                here.chase = Some((there, now + IN_THE_AIR + 0.4));
                self.thuds += 1;
                self.bursts(here.ordinal, &blow, now);
                self.tell(format!("{} COMES AFTER YOU!", here.boss.1.to_uppercase()), 2.5);
            } else {
                let (takes, reach) = FAR_CHARGE;
                glows(GLOWS);
                here.act = Some(Act { what: Move::Charge, at, reach, began: now, lands: now + takes, had: left, swung: false, more: 0, great: of(here.boss, Move::Charge), says: format!("FLY BACK AND STOP {}!", here.boss.1.to_uppercase()), way: 0., blasts: false, seen: None });
            }
            return;
        }
        // It gets stronger: everybody around it is blown away, and from then on it rests less.
        let phase = PHASES.iter().filter(|less| share < **less).count();
        if phase > here.phase && here.act.is_none() && !here.falls && !down {
            here.phase = phase;
            let (takes, reach) = BURSTS;
            arena::busy(&self.store, here.ordinal, true);
            arena::moves(here.ordinal, at, [0.; 3]);
            glows(GLOWS);
            self.thuds += 1;
            self.banner = Some((here.boss.1.to_uppercase(), if phase == 1 { "HE HAS ONLY BEEN PLAYING" } else { "THIS IS ALL HE HAS" }.replace("HE ", they(here.boss)), now + 2.6));
            here.act = Some(Act { what: Move::Slam, at, reach: reach + size(here.boss).1, began: now, lands: now + takes, had: left, swung: false, more: 0, great: of(here.boss, Move::Charge), says: "GET AWAY FROM IT!".into(), way: 0., blasts: true, seen: None });
            return;
        }
        let Some(act) = &mut here.act else {
            // It begins one when somebody is there to fight. A hero that hangs in the air is fetched from there.
            let above = hero[2] - at[2];
            if now < here.next || down || here.falls || !(-9. ..40.).contains(&above) {
                return;
            }
            // Whoever runs from it doesn't get far.
            if far(at, hero) > 30. {
                if here.met && here.leap.is_none() && far(at, hero) < REACHES && self.fast < 60. {
                    self.goes_after(here, at, hero, now);
                }
                return;
            }
            let Some(kit) = villains::kit(here.boss.1) else { return };
            // Between two of its great moves it goes at whoever is near with all it has.
            let near = !here.flurried && above <= 4. && far(at, hero) < 7. + size(here.boss).1 && here.turn > 0 && clock::roll() < LIKES;
            let great = &kit.greats[here.turn % kit.greats.len()];
            let (what, great) = match above {
                // Who can't fly throws things at a hero that is too high up.
                above if above > 15. && !kit.flies => (Move::Rain, of(here.boss, Move::Rain)),
                above if above > 4. => (Move::Leap, of(here.boss, Move::Leap)),
                _ if near => (Move::Flurry, None),
                _ => (great.0, Some(great)),
            };
            here.flurried = what == Move::Flurry;
            if !here.flurried {
                here.turn += 1;
            }
            let (takes, reach) = match what {
                Move::Slam => SLAMS,
                Move::Leap => LEAPS,
                Move::Rain => RAINS,
                Move::Charge => CHARGES,
                Move::Wave => WAVES,
                Move::Toss => TOSSES,
                Move::Cone => CONES,
                Move::Rush => RUSHES,
                Move::Flurry => FLURRIES,
            }[grade];
            // A giant reaches further.
            let reach = reach + size(here.boss).1;
            let mut place = at;
            let way = (hero[1] - at[1]).atan2(hero[0] - at[0]);
            // It turns to whom it means.
            arena::faces(here.ordinal, at, way);
            match what {
                Move::Slam | Move::Wave | Move::Cone | Move::Rush | Move::Flurry => {}
                Move::Toss => {
                    // It jumps right up to the hero for it.
                    let away = far(at, hero);
                    if away > 5. + size(here.boss).1 {
                        let share = (away - 3. - size(here.boss).1) / away;
                        place = [at[0] + (hero[0] - at[0]) * share, at[1] + (hero[1] - at[1]) * share, at[2]];
                        here.leap = Some((at, place, now));
                    }
                }
                Move::Leap | Move::Rain => place = [hero[0], hero[1], if above > 4. { hero[2] } else { at[2] }],
                Move::Charge => {
                    // Away from the hero, but not far from where the fight is: there is room there.
                    let to = if far(here.base, hero) > 6. { [here.base[0] - hero[0], here.base[1] - hero[1]] } else { [at[0] - hero[0], at[1] - hero[1]] };
                    let long = to[0].hypot(to[1]).max(0.1);
                    place = [hero[0] + to[0] / long * BACKS_OFF, hero[1] + to[1] / long * BACKS_OFF, here.base[2]];
                    here.leap = Some((at, place, now));
                    glows(GLOWS);
                }
            }
            arena::busy(&self.store, here.ordinal, true);
            if here.leap.is_none() {
                arena::faces(here.ordinal, at, way);
            }
            let says = warns(here.boss, what, great);
            here.act = Some(Act { what, at: place, reach, began: now, lands: now + takes, had: left, swung: false, more: match what {
                Move::Rain => DROPS_IN_RAIN - 1,
                Move::Flurry => BLOWS,
                _ => 0,
            }, great, says, way, blasts: false, seen: None });
            return;
        };
        if act.seen.is_none() {
            act.seen = Some(shoots(here.boss).begins(act.what, at, act.at, act.way, (act.lands - now).max(0.2)));
        }
        if down {
            shots::ends(act.seen.unwrap_or(0));
            here.act = None;
            here.next = now + 6.;
            arena::busy(&self.store, here.ordinal, false);
            glows(&aura);
            return;
        }
        // Somebody got to it in time.
        if act.what == Move::Charge && far(at, hero) < LUNGE + size(here.boss).1 && (act.had - left) as f64 >= STOPS * whole as f64 {
            shots::ends(act.seen.unwrap_or(0));
            here.act = None;
            here.city = (here.city + STOP_GIVES).min(100.);
            here.stunned = Some((now + STUNNED, here.left));
            here.next = now + STUNNED + RESTS[grade];
            arena::busy(&self.store, here.ordinal, false);
            let _ = self.store.all(|| {
                control::hold(&self.store, self.store.slot(), here.ordinal, now, STUNNED, spells::IMPACT);
                Ok(())
            });
            arena::shows(entity::effect_off(key));
            self.bursts(here.ordinal, &blow, now);
            self.thuds += 1;
            self.tell(format!("STOPPED! {} is stunned. Go all out!", here.boss.1), STUNNED);
            return;
        }
        if act.what == Move::Charge && far(at, hero) >= LUNGE + size(here.boss).1 {
            // What hurts it from afar doesn't count.
            act.had = left;
        }
        // Its move begins so early that it hits when it is said to.
        let near = villains::kit(here.boss.1).map_or(Vec::new(), |kit| villains::numbers(kit.near));
        let play = act.great.and_then(villains::plays).or_else(|| near.get((here.turn + act.more) % near.len().max(1)).map(|one| [*one, u32::MAX, u32::MAX]));
        let lead = play.and_then(|play| cast::lands(play[0]).first().copied()).unwrap_or(SWINGS).clamp(0.35, (act.lands - act.began - 0.1).max(0.35));
        if !act.swung && now >= act.lands - lead {
            act.swung = true;
            if let Some(play) = play {
                entity_report::makes(key, me, play).into_iter().for_each(arena::shows);
            }
            if let Some(effect) = act.great.filter(|_| !act.blasts).and_then(|great| villains::shown(great.3)) {
                bursts_at(&self.store, here.ordinal, &effect, now);
            }
            if act.what == Move::Rush {
                // To the end of its line, along the ground.
                let long = act.reach - 2.;
                let to = [act.at[0] + long * act.way.cos(), act.at[1] + long * act.way.sin(), act.at[2]];
                (here.leap, here.hop) = (Some((at, to, act.lands - IN_THE_AIR * 0.8)), 0.);
            }
            if act.what == Move::Leap {
                here.leap = Some((at, act.at, act.lands - IN_THE_AIR));
            }
        }
        if now < act.lands {
            return;
        }
        // It lands. Whoever is high enough above the ground is out of it.
        shoots(here.boss).lands(act.what, act.great, if act.what == Move::Flurry { at } else { act.at }, if act.what == Move::Flurry { (hero[1] - at[1]).atan2(hero[0] - at[0]) } else { act.way }, act.reach, act.blasts);
        let hurts = hurts(act.what);
        let blow = act.great.and_then(|great| villains::shown(great.4)).unwrap_or(blow);
        self.thuds += 1;
        // A charge goes off all around, however far it reaches.
        let fire = matches!(act.what, Move::Rain | Move::Charge) || !matches!(act.what, Move::Toss | Move::Flurry) && here.boss.2 >= 4;
        match act.what {
            // All along the way it goes.
            Move::Cone | Move::Rush => {
                for share in [0.35, 0.65, 0.95] {
                    let long = share * act.reach;
                    self.blows_all([act.at[0] + long * act.way.cos(), act.at[1] + long * act.way.sin(), act.at[2]], if act.what == Move::Cone { 2.5 + 4. * share } else { 4. }, fire);
                }
            }
            Move::Flurry => self.blows_all(act.at, 3., false),
            _ => self.blows_all(act.at, act.reach.min(24.), fire),
        }
        here.city -= if act.what == Move::Flurry { 0.3 } else { BLOW_TAKES };
        if act.what != Move::Wave || act.great.is_some() {
            self.bursts(here.ordinal, &blow, now);
        } else if let Some(cracks) = arena::cracks() {
            self.bursts(here.ordinal, cracks, now);
        }
        let above = who.own[2] - act.at[2];
        let high = match act.what {
            Move::Charge => 60.,
            // It reaches up.
            Move::Toss => 5. + 3. * size(here.boss).1,
            Move::Cone => 9.,
            _ => 3.5,
        };
        let away = act.what == Move::Wave && now - self.jumped < JUST;
        // The others who are in it. Whoever is in the air when a wave comes is out of it.
        // The last blow of a flurry counts, and whatever has weight behind it.
        let goes = flies(act, here.boss.2);
        let from = if act.what == Move::Rush { act.at } else { at };
        let off = |there: [f64; 3]| (there[1] - from[1]).atan2(there[0] - from[0]) + (clock::roll() - 0.5) * 0.7;
        let mut thrown: Vec<Option<u8>> = Vec::new();
        for (other, there) in who.others.iter().filter(|(_, there)| is_in(act, size(here.boss).1, *there)) {
            let above = there[2] - act.at[2];
            if !(-6. ..high).contains(&above) || act.what == Move::Wave && above > 0.7 {
                continue;
            }
            let way = (goes > 0.).then(|| off(*there));
            if way.is_some() {
                thrown.push(Some(*other));
            }
            peers::strikes(*other, peers::Strike { share: hurts, level: tier(here.boss).4, knocked: way.is_none() && !matches!(act.what, Move::Rain | Move::Flurry), thrown: way, far: goes, ..Default::default() });
        }
        if is_in(act, size(here.boss).1, who.own) && (-6. ..high).contains(&above) && !away && self.store.vitals().current > 0 {
            let much = self.store.vitals().maximum as f64 * hurts * might::at(tier(here.boss).4);
            // Being thrown is bad enough: nobody dies of it.
            let much = if goes > 0. { much.min(self.store.vitals().current as f64 * 0.6) } else { much };
            entity_hurt::receive(&self.store, much as i64, now);
            won.knocked = goes <= 0. && !matches!(act.what, Move::Rain | Move::Flurry);
            if goes > 0. {
                // Away from it, a little to one side or the other.
                self.throw(who.own, off(who.own), goes);
                won.thrown = true;
                thrown.push(None);
            }
        }
        if !thrown.is_empty() {
            // After one of those it threw; after another one the next time.
            let prey = thrown[(clock::roll() * thrown.len() as f64) as usize % thrown.len()];
            here.row = (Some(prey), if here.row.0 == Some(prey) { here.row.1 + 1 } else { 1 });
            // Whoever was thrown twice gets a breath: a friend who only watches is next.
            let watch: Vec<(Option<u8>, [f64; 3])> = who.others.iter().map(|(other, there)| (Some(*other), *there)).chain((!(who.whom.is_none() && down)).then_some((None, who.own))).filter(|one| !thrown.contains(&one.0) && far(at, one.1) < REACHES).collect();
            if here.row.1 >= IN_A_ROW && !watch.is_empty() && act.what != Move::Toss {
                let (next, there) = watch[(clock::roll() * watch.len() as f64) as usize % watch.len()];
                if act.what == Move::Charge || act.blasts {
                    glows(&aura);
                }
                (here.act, here.waits, here.row, here.prey) = (None, None, (None, 0), Some((next, now + WAITS + HUNTS)));
                self.landed = None;
                self.tell(format!("{} TURNS ON {}!", here.boss.1.to_uppercase(), peers::name(next).to_uppercase()), 2.5);
                self.goes_after(here, at, there, now);
                return;
            }
            (here.prey, here.threw, here.far, here.still) = (Some((prey, now + WAITS + HUNTS)), now, act.what == Move::Toss, ([f64::MAX; 3], now));
            self.landed = None;
            if act.what == Move::Charge || act.blasts {
                glows(&aura);
            }
            (here.waits, here.act) = (Some(now + WAITS), None);
            return;
        }
        if act.more > 0 {
            let (takes, _) = if act.what == Move::Flurry { FLURRIES[grade] } else { RAINS[grade] };
            // One blow after the other, right at the hero.
            let next = if act.what == Move::Flurry { at } else { [hero[0], hero[1], act.at[2]] };
            (act.more, act.at, act.began, act.lands, act.swung, act.seen) = (act.more - 1, next, now, now + if act.what == Move::Flurry { takes * 0.75 } else { takes }, false, None);
            return;
        }
        if act.what == Move::Charge || act.blasts {
            glows(&aura);
        }
        if act.at[2] > here.base[2] + 1.5 {
            // It fetched somebody from the air, and comes down again.
            here.leap = Some((act.at, [act.at[0], act.at[1], here.base[2]], now));
        }
        here.act = None;
        here.next = now + if here.flurried { 0.9 } else { RESTS[grade] } * [1., 0.8, 0.6][here.phase.min(2)] * if here.angry { 0.8 } else { 1. };
        // Nobody can just watch: now it goes for somebody else.
        let near: Vec<Option<u8>> = who.others.iter().filter(|(_, there)| far(at, *there) < REACHES).map(|(other, _)| Some(*other)).chain((far(at, who.own) < REACHES && !(who.whom.is_none() && down)).then_some(None)).filter(|one| *one != who.whom).collect();
        if !near.is_empty() && here.prey.is_none_or(|prey| now >= prey.1) {
            here.prey = Some((near[(clock::roll() * near.len() as f64) as usize % near.len()], now + HUNTS));
        }
        arena::busy(&self.store, here.ordinal, false);
    }

    /// Over to somebody who is farther away than it can hit: with one leap, or up and down on them from above.
    fn goes_after(&mut self, here: &mut Here, at: [f64; 3], there: [f64; 3], now: f64) {
        let away = far(at, there);
        arena::busy(&self.store, here.ordinal, true);
        if away < FROM_ABOVE {
            let share = ((away - 3. - size(here.boss).1) / away.max(0.1)).max(0.);
            let to = [at[0] + (there[0] - at[0]) * share, at[1] + (there[1] - at[1]) * share, there[2]];
            (here.base, here.leap, here.hop) = (there, Some((at, to, now)), (away / 6.).clamp(1.5, 12.));
            here.next = now + IN_THE_AIR + 0.5;
            arena::busy(&self.store, here.ordinal, false);
        } else {
            here.leap = Some((at, [at[0], at[1], at[2] + 60.], now));
            here.chase = Some((there, now + IN_THE_AIR + 0.4));
            self.thuds += 1;
        }
    }

    /// Something heavy hits the ground there, for everybody who is on this map.
    fn blows_all(&mut self, at: [f64; 3], reach: f64, fire: bool) {
        peers::blow(Some(at), reach, fire);
        self.blow(at, reach, fire);
    }

    /// The same, for this hero's own picture.
    pub fn blow(&mut self, at: [f64; 3], reach: f64, fire: bool) {
        let ground = heights::of(&self.map_name()).and_then(|city| city.ground(at, 3.)).unwrap_or(at[2]);
        let number = self.blows.last().map_or(1, |blow| blow.0 + 1);
        self.blows.push((number, [at[0], at[1], ground], reach, fire));
        // Told more than once: nobody asks that often.
        if self.blows.len() > 6 {
            self.blows.remove(0);
        }
    }

    /// The same for the layer: the last ones, and where it burns.
    pub fn scene(&mut self, conn: &Conn) -> (Json, Json) {
        let at = conn.location.as_ref().map(|location| location.at.map(|bits| f64::from(f32::from_bits(bits))));
        if let Some(base) = at.and_then(|at| self.fought(at)).map(|here| here.base) {
            if self.burns.1.is_empty() || self.burns.0 != base {
                self.burns = (base, heights::of(&self.map_name()).map_or(Vec::new(), |city| city.burns(base)));
            }
        }
        (json!(self.blows), json!(self.burns.1))
    }

    fn map_name(&self) -> String {
        String::from_utf8_lossy(&self.map).to_uppercase()
    }

    /// What the city is called.
    fn city(&self) -> String {
        let map = self.map_name();
        MAPS.iter().flat_map(|group| &group.1).find(|one| one.map == map && !one.name.starts_with("Map ")).map_or_else(|| if map.starts_with("GOTHAM") { "GOTHAM" } else if map.starts_with("METROPOLIS") { "METROPOLIS" } else { "THIS PLACE" }.to_owned(), |one| one.name.to_uppercase())
    }

    /// Nobody stopped it in time.
    fn falls(&mut self, here: Here, hero: [f64; 3], now: f64, won: &mut Won) {
        let (_, blow) = look(here.boss);
        self.bursts(here.ordinal, &blow, now);
        self.thuds += 2;
        if far(here.base, hero) < FELT {
            let vitals = self.store.vitals();
            self.store.save_vitals(crate::store::Pool { current: (vitals.current / 10).max(1).min(vitals.current), maximum: vitals.maximum });
            won.knocked = true;
        }
        won.looted = LOOTS;
        self.down.insert(here.boss.1, now + BACK);
        self.banner = Some((format!("{} HAS FALLEN", self.city()), format!("{} WON", here.boss.1.to_uppercase()), now + 7.));
        self.go(here);
    }

    /// How near the end is, 0 to 1: with the mightier ones from the start, and with everything they lose and the city does.
    fn omen(&self, here: &Here) -> f64 {
        let share = arena::share(&self.store, here.ordinal).unwrap_or(1.);
        (0.34 + 0.08 * here.boss.2 as f64 + 0.34 * (1. - share) + 0.30 * (1. - here.city / 100.)).clamp(0., 1.)
    }

    /// For a look at one of them: it stands there and does nothing, until it is told to (`performs`).
    pub fn stands(&self, name: &str, at: [f64; 3], angle: f64) -> Result<i64, String> {
        let boss = CITIES.iter().flat_map(|city| city.1).find(|boss| boss.1 == name).ok_or("there is no such boss")?;
        let ordinal = arena::place(&self.store, (boss.0, 0), Sort::Dummy, 1, at, angle, boss.1)?;
        arena::toughen(&self.store, ordinal, 1);
        arena::learns(&self.store, ordinal, &villains::kit(boss.1).map_or(Vec::new(), |kit| villains::numbers(kit.near)));
        arena::grows(&self.store, ordinal, size(boss).0, size(boss).1);
        Ok(ordinal)
    }

    /// One of its great moves, by its place among them, with all that is seen of it; beyond the last its usual blows.
    pub fn performs(&self, ordinal: i64, name: &str, which: usize, hero: [f64; 3]) -> Result<&'static str, String> {
        let kit = villains::kit(name).ok_or("there is no such boss")?;
        let (key, me) = (arena::key_of(ordinal), avatar::key(&self.store.character(2)));
        let Some(great) = kit.greats.get(which) else {
            let near = villains::numbers(kit.near);
            let one = near.get(which - kit.greats.len()).ok_or("it has no more of them")?;
            entity_report::makes(key, me, [*one, u32::MAX, u32::MAX]).into_iter().for_each(arena::shows);
            return Ok("blow");
        };
        let play = villains::plays(great).ok_or("that is no move of DCUO")?;
        if let Some((boss, at)) = CITIES.iter().flat_map(|city| city.1).find(|boss| boss.1 == name).zip(patrol::place(&self.store, ordinal)) {
            let (grade, way) = (boss.2 - 1, (hero[1] - at[1]).atan2(hero[0] - at[0]));
            let reach = match great.0 {
                Move::Wave => WAVES,
                Move::Cone => CONES,
                Move::Rush => RUSHES,
                Move::Rain => RAINS,
                Move::Charge => CHARGES,
                _ => SLAMS,
            }[grade].1;
            let after = cast::lands(play[0]).first().copied().unwrap_or(SWINGS);
            let villain = shots::Villain { after, ..shoots(boss) };
            villain.begins(great.0, at, if great.0 == Move::Rain { hero } else { at }, way, after);
            villain.lands(great.0, Some(great), at, way, reach, false);
        }
        entity_report::makes(key, me, play).into_iter().for_each(arena::shows);
        for effect in [great.3, great.4].into_iter().filter_map(villains::shown) {
            bursts_at(&self.store, ordinal, &effect, clock::now());
        }
        Ok(great.1)
    }

    /// Everybody who is out there now, wherever they are, for the map: the name and the place.
    pub fn out_there(&self) -> Vec<Json> {
        let now = clock::now();
        if !self.wants().0 {
            return Vec::new();
        }
        self.homes.iter().filter(|home| self.is_back(home.0, now)).map(|(boss, home)| {
            let place = self.here.iter().find(|here| here.boss.1 == boss.1).and_then(|here| patrol::place(&self.store, here.ordinal)).unwrap_or(*home);
            json!([boss.1, place])
        }).collect()
    }

    /// Where somebody fights near there: people run from that.
    pub fn fights_at(&self, at: [f64; 3]) -> Option<[f64; 3]> {
        self.form_fights(at).or_else(|| self.fought(at).map(|here| here.base))
    }

    /// The one the hero fights now.
    fn fought(&self, at: [f64; 3]) -> Option<&Here> {
        self.here.iter().filter(|here| here.met && (here.waits.is_some() || here.chase.is_some() || far(here.base, at) < FELT)).min_by(|a, b| far(a.base, at).total_cmp(&far(b.base, at)))
    }

    /// The city's people around a fight: they come out of the streets nearby, run away from it, and are gone. More and more of them.
    fn run_for_it(&mut self, hero: [f64; 3], now: f64, passed: f64) {
        let fight = self.fought(hero).filter(|here| here.waits.is_none() && here.chase.is_none() && !here.falls).map(|here| (here.base, self.omen(here)));
        let gone: Vec<Runner> = self.crowd.extract_if(.., |one| now >= one.until || fight.is_none()).collect();
        gone.iter().for_each(|one| patrol::remove(&self.store, one.ordinal));
        let Some((base, how)) = fight else { return };
        let city = heights::of(&self.map_name());
        for one in &mut self.crowd {
            // Round whatever stands in the way: as little aside as will do.
            let (from, way) = (one.at, one.way);
            let free = |way: f64| {
                let ahead = [from[0] + 5. * way.cos(), from[1] + 5. * way.sin(), from[2]];
                city.is_none_or(|city| city.ground(ahead, 0.8).is_some())
            };
            if !free(way) {
                if let Some(turn) = [0.5, -0.5, 1., -1., 1.6, -1.6, 2.4, -2.4].into_iter().find(|turn| free(way + turn)) {
                    (one.way, one.told) = (way + turn, 0.);
                }
            }
            let speed = [RUNS * one.way.cos(), RUNS * one.way.sin(), 0.];
            one.at = [one.at[0] + speed[0] * passed, one.at[1] + speed[1] * passed, one.at[2]];
            if let Some(ground) = city.and_then(|city| city.ground(one.at, 0.8)) {
                one.at[2] = ground;
            }
            // The game runs them on by itself in between.
            if now - one.told > 0.5 {
                one.told = now;
                self.store.run("UPDATE arena_npc SET x=?, y=?, z=? WHERE npc=?", params![one.at[0], one.at[1], one.at[2], one.ordinal]);
                arena::moves(one.ordinal, one.at, speed);
            }
        }
        if now >= self.next_runner && (self.crowd.len() as f64) < CROWD * how {
            self.next_runner = now + 0.35 + 1.2 * (1. - how) * clock::roll();
            // Between the hero and the fight, or beside it; and off, away from it.
            let turn = clock::roll() * std::f64::consts::TAU;
            let start = [base[0] + (5. + 9. * clock::roll()) * turn.cos(), base[1] + (5. + 9. * clock::roll()) * turn.sin(), base[2]];
            let way = turn + (clock::roll() - 0.5) * 0.9;
            if city.is_some_and(|city| city.ground(start, 0.8).is_none()) {
                return;
            }
            let Some(body) = patrol::somebody() else { return };
            if let Ok(ordinal) = arena::place(&self.store, (body, 0), Sort::Dummy, 1, start, way, " ") {
                arena::flees(&self.store, ordinal);
                // With the moves come those for standing and running: these bodies have none.
                arena::learns(&self.store, ordinal, &styles::hits(&[MARTIAL]));
                self.crowd.push(Runner { ordinal, at: start, way, until: now + SEEN_FOR, told: now - 0.2 });
            }
        }
    }

    /// The end of the world, for the layer: who brings it, how near it is, in which way, and in which colour; and the city with what is
    /// left of it.
    pub fn doom(&self, conn: &Conn) -> Option<(Json, Json)> {
        if self.is_boss() && !self.is_good() {
            return Some((self.form_doom()?, Json::Null));
        }
        let at = conn.location.as_ref()?.at.map(|bits| f64::from(f32::from_bits(bits)));
        let here = self.fought(at)?;
        let omen = OMENS.iter().find(|omen| omen.0 == here.boss.1)?;
        Some((json!([here.boss.1, self.omen(here), omen.1, omen.2, here.song]), json!([self.city(), (here.city / 100. * 1000.).round() / 1000.])))
    }

    /// The hero is thrown: which throw it is, where it comes down, how high it goes in between, and how long it takes.
    pub fn toss(&self) -> Option<Json> {
        let arc = self.toss.1.filter(|_| clock::now() < self.flies || self.here.iter().any(|here| here.waits.is_some()))?;
        Some(json!([self.toss.0, arc.to, arc.up, arc.seconds]))
    }

    /// What stands across the picture for a moment: a line, and a smaller one below.
    pub fn banner(&self) -> Option<Json> {
        // Whoever switched them off right then would see it whenever something else is shown.
        self.banner.as_ref().filter(|banner| clock::now() < banner.2).map(|(name, below, _)| json!([name, below]))
    }

    /// The sky goes dark over the mightiest of them.
    pub fn storms(&self) -> bool {
        self.form_storms() || self.here.iter().any(|here| here.met && here.boss.2 >= 4)
    }

    /// What the player has to look out for: where, how far it reaches, seconds left and seconds in all, whether it is a charge
    /// that can be stopped, and what to do.
    pub fn danger(&self) -> Option<Json> {
        let now = clock::now();
        let (boss, act) = self.form_act().or_else(|| self.here.iter().find_map(|here| Some((here.boss, here.act.as_ref()?))))?;
        // What only goes one way: which way, and half of how wide it is, in radians or in meters.
        let goes = match act.what {
            Move::Cone => json!(["cone", act.way, OPENS]),
            Move::Rush => json!(["line", act.way, LINE + size(boss).1]),
            _ => Json::Null,
        };
        Some(json!([act.at, act.reach, (act.lands - now).max(0.), act.lands - act.began, act.what == Move::Charge, act.says, goes]))
    }

    /// What the layer shows: those that are near or tracked (name with its tier, where, how healthy or nothing while nobody fights it), and a line.
    pub fn said(&self, conn: &Conn) -> Option<(Vec<Json>, Option<String>)> {
        let at = conn.location.as_ref()?.at.map(|bits| f64::from(f32::from_bits(bits)));
        if let Some(bar) = self.form_bar(at) {
            return Some((vec![bar], self.note.as_ref().map(|note| note.0.clone())));
        }
        let ((on, track), now) = (self.wants(), clock::now());
        if self.homes.is_empty() && self.line.is_empty() || !on {
            return None;
        }
        let mut some: Vec<(f64, Json)> = self.homes.iter().filter(|home| self.is_back(home.0, now)).filter_map(|(boss, home)| {
            let here = self.here.iter().find(|here| here.boss.1 == boss.1);
            let place = here.and_then(|here| patrol::place(&self.store, here.ordinal)).unwrap_or(*home);
            let away = far(place, at);
            let tracked = track.as_deref() == Some(boss.1);
            let share = here.filter(|_| away < FIGHTS).and_then(|here| arena::share(&self.store, here.ordinal));
            (tracked || away < MARKED).then(|| (if tracked { -1. } else { away }, json!([format!("{}  {}", boss.1, ROMAN[boss.2 - 1]), place, share])))
        }).collect();
        some.sort_by(|a, b| a.0.total_cmp(&b.0));
        some.truncate(3);
        Some((some.into_iter().map(|one| one.1).collect(), self.note.as_ref().map(|note| note.0.clone())))
    }

    /// How often something hit the ground.
    pub fn thuds(&self) -> u32 {
        self.thuds
    }

    /// For the menu's page: (name, meters away, times beaten, seconds until it is back, tier, level of might for it) of all of this city.
    pub fn state(&self, conn: &Conn) -> Json {
        let at = conn.location.as_ref().map(|location| location.at.map(|bits| f64::from(f32::from_bits(bits))));
        let won: HashMap<String, i64> = self.store.rows::<(String, i64)>("SELECT name,times FROM boss_won WHERE slot=?", [self.store.slot()]).into_iter().collect();
        let (now, (on, track)) = (clock::now(), self.wants());
        let waiting = self.line.iter().filter(|boss| self.homes.iter().all(|home| home.0 .1 != boss.1)).map(|boss| (*boss, at.unwrap_or_default()));
        let list: Vec<Json> = self.homes.iter().copied().chain(waiting).map(|(boss, home)| (boss, home)).map(|(boss, home)| json!([boss.1, at.map_or(0, |at| far(home, at) as i64), won.get(boss.1).unwrap_or(&0), self.down.get(boss.1).map_or(0, |back| (back - now).max(0.) as i64), ROMAN[boss.2 - 1], tier(boss).4])).collect();
        json!({ "on": on, "track": track, "list": list, "won": won.values().sum::<i64>() })
    }
}

#[path = "forms.rs"]
pub mod forms;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Location;
    use crate::entity_cast::never_ends;

    fn conn_at(at: [f64; 3]) -> Conn {
        let mut conn = Conn::new(20904, 1, 0.);
        conn.location = Some(Location { map: CITIES[0].0.as_bytes().to_vec(), at: at.map(|part| (part as f32).to_bits()), facing: [1f32.to_bits(), 0, 0] });
        conn
    }

    use crate::world_script::DEAD;

    #[test]
    fn a_boss_from_far_away_to_the_reward() {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        crate::data::set_folder(world.clone());
        if !world.join("baked/cast.json.gz").is_file() {
            return;
        }
        for (city, bosses) in CITIES {
            let places = spread(city, bosses.len());
            assert_eq!(places.len(), bosses.len(), "{city}");
            // None stands on another's toes.
            let nearest = places.iter().enumerate().flat_map(|(n, a)| places[..n].iter().map(|b| far(*a, *b))).fold(f64::MAX, f64::min);
            assert!(nearest > 90., "{city} {nearest}");
            for boss in bosses {
                assert!(!look(boss).0.is_empty() && OMENS.iter().any(|omen| omen.0 == boss.1), "{} has no aura or omen", boss.1);
                assert!(!never_ends(look(boss).1.as_bytes()) && !never_ends(arena::CRACKS.as_bytes()), "the blow of {} goes on for ever", boss.1);
                assert!(villains::kit(boss.1).is_some(), "{} has no moves", boss.1);
            }
            println!("bosses: {} in {city}, at least {nearest:.0} m apart", bosses.len());
        }
        let path = std::env::temp_dir().join(format!("boss-check-{}.sqlite3", std::process::id()));
        let store = Rc::new(Store::open(&path).unwrap());
        store.character(2);
        let (mut bosses, mut conn) = (Bosses::new(store.clone()), Conn::new(20904, 1, 0.));
        let home = spread(CITIES[0].0, METROPOLIS.len())[3];
        let mut go = |bosses: &mut Bosses, at: [f64; 3]| {
            conn.location = Some(Location { map: CITIES[0].0.as_bytes().to_vec(), at: at.map(|part| (part as f32).to_bits()), facing: [1f32.to_bits(), 0, 0] });
            conn.hero_sent = true;
            bosses.looked = 0.;
            (bosses.tick(&conn, 0.), bosses.said(&conn).unwrap(), bosses.state(&conn))
        };
        let metallo = |bosses: &Bosses| bosses.here.iter().find(|here| here.boss.1 == "Metallo").map(|here| here.ordinal);
        // From a way off it is marked, and is not there yet.
        let off = [home[0] + COMES + 30., home[1], home[2]];
        go(&mut bosses, off);
        let (_, (marked, _), list) = go(&mut bosses, [off[0] + SETTLED + 1., off[1], off[2]]);
        assert!(marked.iter().any(|one| one[0] == "Metallo  III" && one[2].is_null()) && metallo(&bosses).is_none() && list["list"].as_array().unwrap().len() == METROPOLIS.len());
        // It stands there before anybody can see it: on the ground, with all its health.
        go(&mut bosses, [home[0] + SEES + 40., home[1], home[2]]);
        let ordinal = metallo(&bosses).unwrap();
        assert!(!arena::falls(&store, ordinal) && patrol::place(&store, ordinal).unwrap()[2] == home[2]);
        let (_, (marked, _), _) = go(&mut bosses, [home[0] + 20., home[1], home[2]]);
        assert!(marked[0][0] == "Metallo  III" && marked[0][2] == 1., "{marked:?}");
        // At its half it calls for help, once, and that comes from above.
        let whole = arena::health_of(&store, ordinal).unwrap().1;
        assert_eq!(whole, arena::HEALTH * TIERS[2].0);
        store.set_actor_health(ordinal, whole / 3, whole);
        go(&mut bosses, home);
        go(&mut bosses, home);
        let called = bosses.here.iter().find(|here| here.ordinal == ordinal).unwrap().called.clone().unwrap();
        assert!(called.len() == HENCHMEN && called.iter().all(|one| arena::falls(&store, *one)));
        // A hero that is nearly down gets up again, once.
        let maximum = store.vitals().maximum;
        for (left, then) in [(maximum / 10, maximum * 6 / 10), (maximum / 10, maximum / 10)] {
            store.save_vitals(crate::store::Pool { current: left, maximum });
            go(&mut bosses, home);
            assert!((store.vitals().current - then).abs() < 5, "{} {then}", store.vitals().current);
        }
        // It strikes: whoever stays in the ring is hurt and off its feet, whoever goes is not.
        let ready = |bosses: &mut Bosses, turn: usize| {
            store.save_vitals(crate::store::Pool { current: maximum, maximum });
            store.set_actor_health(ordinal, whole, whole);
            let here = bosses.here.iter_mut().find(|here| here.ordinal == ordinal).unwrap();
            (here.next, here.turn, here.act, here.wind, here.flurried, here.waits) = (0., turn, None, true, true, None);
        };
        let land = |bosses: &mut Bosses| bosses.here.iter_mut().find(|here| here.ordinal == ordinal).unwrap().act.as_mut().unwrap().lands = 0.;
        let its = |what: Move| villains::kit("Metallo").unwrap().greats.iter().position(|great| great.0 == what).unwrap();
        let slam = its(Move::Slam);
        for (stays, hurt) in [(true, true), (false, false)] {
            ready(&mut bosses, slam);
            go(&mut bosses, home);
            assert!(bosses.danger().unwrap()[1] == SLAMS[2].1 + SIZES[2].1 && !go(&mut bosses, home).0.knocked);
            land(&mut bosses);
            let won = go(&mut bosses, if stays { home } else { [home[0] + SLAMS[2].1 + 2.5, home[1], home[2]] }).0;
            assert!(won.thrown == hurt && (store.vitals().current < maximum) == hurt && bosses.danger().is_none(), "{stays}");
        }
        // A wave goes by under whoever jumped.
        let wave = its(Move::Wave);
        for jumps in [false, true] {
            ready(&mut bosses, wave);
            bosses.jumped = 0.;
            go(&mut bosses, home);
            go(&mut bosses, if jumps { [home[0], home[1], home[2] + 1.5] } else { home });
            land(&mut bosses);
            assert_eq!(go(&mut bosses, home).0.knocked, !jumps);
        }
        // Thrown away: it comes after the hero, and the fight goes on there; every third time it charges where it is.
        let toss = its(Move::Toss);
        let there = [home[0] + 80., home[1], home[2] + 9.];
        let before = bosses.toss.0;
        for turn in 1..=3 {
            ready(&mut bosses, toss);
            let its = patrol::place(&store, ordinal).unwrap();
            go(&mut bosses, its);
            land(&mut bosses);
            assert!(go(&mut bosses, its).0.thrown && bosses.toss().unwrap()[0] == before + turn && store.vitals().current > maximum / 2);
            go(&mut bosses, there);
            bosses.came_down(there);
            go(&mut bosses, there);
            assert!(bosses.toss().is_none());
            let mine = bosses.here.iter_mut().find(|here| here.ordinal == ordinal).unwrap();
            if turn == 3 {
                assert!(mine.act.as_ref().is_some_and(|act| act.what == Move::Charge && act.reach > 100.));
                continue;
            }
            mine.chase.as_mut().unwrap().1 = 0.;
            go(&mut bosses, there);
            let now = patrol::place(&store, ordinal).unwrap();
            let ring = bosses.danger().unwrap();
            assert!(far(now, there) < 1. && now[2] > there[2] + 50. && (ring[0][0].as_f64().unwrap() - there[0]).abs() < 0.1, "{now:?} {there:?} {ring}");
            store.run("UPDATE arena_npc SET z=? WHERE npc=?", params![there[2], ordinal]);
            store.run("UPDATE arena_more SET lands=NULL WHERE ordinal=?", [ordinal]);
            land(&mut bosses);
            go(&mut bosses, [there[0] + 30., there[1], there[2]]);
        }
        // A hero flies off with it, much farther than it would ever follow: the fight goes with it. Let go near the hero it stays.
        {
            let _alone = crate::ram::TESTS.lock().unwrap_or_else(|held| held.into_inner());
            let mine = |bosses: &mut Bosses| bosses.here.iter().find(|here| here.ordinal == ordinal).map(|here| (here.base, here.chase.is_some(), here.act.is_some())).expect("it went away");
            bosses.here.iter_mut().for_each(|here| (here.next, here.act, here.chase, here.leap, here.waits, here.met) = (f64::MAX, None, None, None, None, true));
            let away = [home[0] + 700., home[1], home[2]];
            let mut takes = |bosses: &mut Bosses, hero: [f64; 3]| {
                crate::ram::carry(ordinal, away, [0.; 3]);
                store.run("UPDATE arena_npc SET x=?, y=?, z=? WHERE npc=?", params![away[0], away[1], away[2], ordinal]);
                go(bosses, hero);
                assert!(far(mine(bosses).0, away) < 1. && !mine(bosses).2);
                crate::ram::lets_go();
                go(bosses, hero);
            };
            takes(&mut bosses, away);
            assert!(!mine(&mut bosses).1);
            // Thrown that far away from the hero it comes back.
            takes(&mut bosses, home);
            assert!(mine(&mut bosses).1);
        }
        // Back to where it was, for the rest.
        let mine = bosses.here.iter_mut().find(|here| here.ordinal == ordinal).unwrap();
        (mine.base, mine.act, mine.leap, mine.chase) = (home, None, None, None);
        store.run("UPDATE arena_npc SET x=?, y=?, z=? WHERE npc=?", params![home[0], home[1], home[2], ordinal]);
        // Every blow was told to the picture, and there is fire around it.
        let (blows, _) = bosses.scene(&conn_at(home));
        assert!(blows.as_array().is_some_and(|some| some.len() == 6), "{blows}");
        // Out of full flight it hurts more, and not twice at once.
        ready(&mut bosses, slam);
        bosses.here.iter_mut().for_each(|here| (here.next, here.left) = (f64::MAX, whole));
        go(&mut bosses, home);
        bosses.fast = clock::now();
        store.set_actor_health(ordinal, whole - 100, whole);
        go(&mut bosses, home);
        assert_eq!(arena::health_of(&store, ordinal).unwrap().0, whole - 100 - (whole as f64 * SUPERSONIC_HURTS) as i64);
        // Its charge is stopped by whoever gets near and hits it; not from afar.
        let charge = its(Move::Charge);
        ready(&mut bosses, charge);
        go(&mut bosses, home);
        assert!(bosses.danger().unwrap()[4] == true);
        bosses.here.iter_mut().for_each(|here| here.leap = None);
        store.set_actor_health(ordinal, whole * 9 / 10, whole);
        let its = patrol::place(&store, ordinal).unwrap();
        go(&mut bosses, [its[0] + LUNGE + 4., its[1], its[2]]);
        go(&mut bosses, its);
        assert!(bosses.danger().is_some(), "stopped from afar");
        store.set_actor_health(ordinal, whole * 8 / 10, whole);
        let (_, (_, note), _) = go(&mut bosses, its);
        assert!(bosses.danger().is_none() && note.unwrap().starts_with("STOPPED") && control::held(&store, clock::now()).contains_key(&ordinal));
        // Stunned it takes more.
        store.set_actor_health(ordinal, whole * 7 / 10, whole);
        go(&mut bosses, its);
        assert!((arena::share(&store, ordinal).unwrap() - 0.65).abs() < 0.02);
        // Sent away by somebody it is not beaten. Whoever is there when it comes sees it drop from the sky.
        arena::clear(&store);
        assert_eq!(go(&mut bosses, home).0.cash, 0);
        go(&mut bosses, home);
        let ordinal = metallo(&bosses).expect("it is still there");
        assert!(arena::falls(&store, ordinal) && patrol::place(&store, ordinal).unwrap()[2] > home[2] + 50.);
        // People run from the fight, and are gone after a while. The city falls when nobody stops it.
        store.run("UPDATE arena_more SET lands=NULL", ());
        store.save_vitals(crate::store::Pool { current: maximum, maximum });
        for _ in 0..3 {
            bosses.next_runner = 0.;
            go(&mut bosses, home);
        }
        let mine = bosses.here.iter().find(|here| here.ordinal == ordinal).unwrap();
        assert!(mine.met && bosses.crowd.len() >= 2 && bosses.omen(mine) > 0.5, "{} {}", mine.met, bosses.crowd.len());
        let (runner, from) = (bosses.crowd[0].ordinal, bosses.crowd[0].at);
        bosses.last = clock::now() - 0.4;
        go(&mut bosses, home);
        assert!(far(bosses.crowd[0].at, from) > 1.5 && far(bosses.crowd[0].at, home) > far(from, home));
        bosses.crowd[0].until = 0.;
        go(&mut bosses, home);
        assert!(state(&store, runner).is_none());
        bosses.here.iter_mut().for_each(|here| here.city = 0.);
        let lost = go(&mut bosses, home).0;
        assert!(lost.looted == LOOTS && lost.cash == 0 && metallo(&bosses).is_none() && bosses.banner().unwrap()[0] == "METROPOLIS HAS FALLEN" && store.vitals().current < maximum / 5);
        store.save_vitals(crate::store::Pool { current: maximum, maximum });
        bosses.down.clear();
        go(&mut bosses, home);
        let ordinal = metallo(&bosses).unwrap();
        // Beaten: the cash and the might, once, and it is gone for a while.
        store.run("UPDATE arena_npc SET state=? WHERE npc=?", params![DEAD, ordinal]);
        let won = go(&mut bosses, home).0;
        assert_eq!((won.cash, won.might), (TIERS[2].3, TIERS[2].2));
        let (won, (marked, _), list) = go(&mut bosses, home);
        assert!(won.cash == 0 && marked.iter().all(|one| one[0] != "Metallo  III") && list["won"] == 1 && list["list"][3][3].as_i64().unwrap() > 500);
        // Who arrives right next to one is left alone until it goes somewhere.
        bosses.map.clear();
        bosses.down.clear();
        go(&mut bosses, home);
        go(&mut bosses, home);
        assert!(metallo(&bosses).is_none());
        // Tracked ones are marked from anywhere; and there can be none at all.
        bosses.track(Some("Hades")).unwrap();
        assert!(bosses.track(Some("Nobody")).is_err() && go(&mut bosses, home).1 .0[0][0] == "Hades  V");
        bosses.on(false);
        bosses.looked = 0.;
        assert!(bosses.tick(&conn, 0.) == Won::default() && bosses.said(&conn).is_none() && bosses.here.is_empty());
        drop((bosses, store));
        ["", "-wal", "-shm"].iter().for_each(|end| drop(std::fs::remove_file(format!("{}{end}", path.display()))));
    }

    #[test]
    fn on_other_maps_they_come_on_the_heros_trail() {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        crate::data::set_folder(world.clone());
        if !world.join("baked/cast.json.gz").is_file() {
            return;
        }
        // Everybody who is named for a map is one of ours.
        let maps: Vec<&str> = MAPS.iter().flat_map(|group| &group.1).map(|one| one.map.as_str()).filter(|map| ["GOTHAM/", "METROPOLIS/", "ADVENTUREZONES/"].iter().any(|group| map.starts_with(group))).collect();
        assert!(maps.len() >= 58 && maps.iter().all(|map| line(map).len() == 4 || CITIES.iter().any(|city| city.0 == *map)), "{}", maps.len());
        let path = std::env::temp_dir().join(format!("boss-trail-{}.sqlite3", std::process::id()));
        let store = Rc::new(Store::open(&path).unwrap());
        store.character(2);
        let (mut bosses, mut conn) = (Bosses::new(store.clone()), Conn::new(20904, 1, 0.));
        conn.hero_sent = true;
        let mut walk = |bosses: &mut Bosses, stands: bool, to: f64| {
            conn.location = Some(Location { map: b"ADVENTUREZONES/MADV110/MADV110".to_vec(), at: [to as f32, 5., 1.].map(f32::to_bits), facing: [1f32.to_bits(), 0, 0] });
            bosses.looked = 0.;
            bosses.footing(stands, true);
            bosses.tick(&conn, 0.)
        };
        walk(&mut bosses, true, 0.);
        bosses.comes = 0.;
        (0..80).for_each(|n| drop(walk(&mut bosses, false, n as f64)));
        assert!(bosses.homes.is_empty(), "nobody comes to somebody who flies");
        (0..40).for_each(|n| drop(walk(&mut bosses, true, 80. + n as f64)));
        let (boss, spot) = bosses.homes[0];
        assert!(boss.1 == "The Trickster" && (90.0..115.).contains(&spot[0]) && bosses.here.len() == 1 && arena::falls(&store, bosses.here[0].ordinal), "{spot:?}");
        assert_eq!(bosses.city(), "SUBURBAN HOUSES");
        // Beaten: the next one waits a while, and for the hero to go on.
        store.run("UPDATE arena_npc SET state=? WHERE npc=?", params![DEAD, bosses.here[0].ordinal]);
        assert!(walk(&mut bosses, true, 119.).cash > 0);
        walk(&mut bosses, true, 119.);
        assert!(bosses.homes.is_empty() && bosses.comes > clock::now() + 30.);
        bosses.comes = 0.;
        (0..40).for_each(|n| drop(walk(&mut bosses, true, 120. + n as f64)));
        assert_eq!(bosses.homes[0].0 .1, "Harley Quinn");
        drop((bosses, store));
        ["", "-wal", "-shm"].iter().for_each(|end| drop(std::fs::remove_file(format!("{}{end}", path.display()))));
    }

    #[test]
    fn every_song_has_its_turn() {
        let path = std::env::temp_dir().join(format!("bosses-songs-{}.sqlite3", std::process::id()));
        let store = Rc::new(Store::open(&path).unwrap());
        let mut last = None;
        for _ in 0..20 {
            // The game is started anew for every single fight.
            let mut round: Vec<u8> = (0..*SONGS).map(|_| {
                let song = Bosses::new(store.clone()).next_song();
                assert_ne!(last.replace(song), Some(song));
                song
            }).collect();
            round.sort_unstable();
            assert_eq!(round, (0..*SONGS).collect::<Vec<u8>>());
        }
        assert_eq!(*SONGS, 10);
        // What was heard in a friend's fight doesn't come again before the others.
        let mut bosses = Bosses::new(store.clone());
        bosses.next_song();
        let theirs = bosses.songs[0];
        bosses.heard(theirs);
        assert!((0..8).all(|_| bosses.next_song() != theirs) && bosses.songs.is_empty());
        drop((bosses, store));
        let _ = std::fs::remove_file(path);
    }
}
