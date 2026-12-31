//! A hero's abilities as everybody around sees them: the move itself, what burns or glows on the hero while it lasts,
//! what flashes on whoever is hit. The game server writes every cast into the player file (`tutorial_cast`); the
//! area the hero is in takes them out and shows them. `baked/area-casts.json.gz` says how each ability looks.
use crate::conn::Conn;
use crate::entity::{self, pair, NOBODY};
use crate::entity_report::{Activate, Activation};
use crate::store::Store;
use crate::wire::{self, S, U};
use crate::world_push::{is_hope, tick_of};
use crate::{avatar, clock};
use serde::{Deserialize, Deserializer};
use std::collections::HashMap;

const ACTIVATE: u32 = 0x100e_0010;
/// Somebody is done with an ability: what the game shows for it stops. It only does that by itself for what ends by itself.
const DEACTIVATE: u32 = 0x100e_0011;
/// Seconds after connecting until the Hope ring lights up: the hero has to be on screen first.
const RING_AFTER: f64 = 5.;
/// Seconds a flash on somebody who was hit stays.
const FLASH: f64 = 0.8;

fn exact<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    u64::deserialize(d).map(f64::from_bits)
}

/// The fields of an ability's definition that go into the announcement of a cast.
#[derive(Deserialize)]
struct Definition {
    first: String,
    second: String,
    words: [u32; 3],
    i32_40: i32,
    u32_44: u32,
    i32_48: i32,
    i32_54: i32,
    halves: [u16; 2],
    /// What flashes on whoever it hits.
    impact: Option<String>,
    /// What glows on the hero meanwhile, and would for ever.
    #[serde(default)]
    glow: Option<String>,
}

#[derive(Deserialize)]
struct Layer {
    /// Seconds into the move.
    #[serde(deserialize_with = "exact")]
    delay: f64,
    on_target: bool,
    effect: String,
}

#[derive(Deserialize)]
struct Hope {
    aura: Option<String>,
    #[serde(deserialize_with = "exact")]
    seconds: f64,
    #[serde(deserialize_with = "exact")]
    delay: f64,
    /// A move in several beats, each with its own effect.
    layers: Vec<Layer>,
    caster: Vec<String>,
    target: Vec<String>,
}

#[derive(Deserialize)]
struct Fire {
    caster: Option<String>,
    target: Option<String>,
}

fn seconds<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    Option::<u64>::deserialize(d).map(|bits| bits.map(f64::from_bits))
}

#[derive(Deserialize)]
struct Look {
    definition: Option<Definition>,
    hope: Option<Hope>,
    /// Seconds a Rage power's sign stays on the hero.
    #[serde(default, deserialize_with = "seconds")]
    rage: Option<f64>,
    fire: Option<Fire>,
}

#[derive(Deserialize)]
struct Looks {
    /// The ring a Hope hero wears whenever nothing else glows on it.
    ring: String,
    abilities: HashMap<u32, Look>,
}

world! {
    static LOOKS: Looks = "baked/area-casts.json.gz";
    /// DCUO's effects that go on until they are stopped.
    static NEVER_END: std::collections::HashSet<String> = "effects.json";
    /// The particles each effect of an ability is made of.
    static PARTS: HashMap<String, Vec<String>> = "effect-parts.json";
}

/// What one game is being shown of its hero's powers.
#[derive(Default)]
pub struct Shown {
    /// Flashes on those who were hit, and when each ends.
    flashes: Vec<(u64, f64)>,
    ring_at: Option<f64>,
    ring_sent: bool,
    /// When the Hope effect on the hero ends and the ring comes back.
    hope_until: Option<f64>,
    /// When the sign of a Rage power ends.
    sign_until: Option<f64>,
    aura: Option<String>,
    aura_until: f64,
    /// When the material that covers the hero comes off.
    cover_until: Option<f64>,
    /// Beats of a Hope move still to come: (when, the command).
    beats: Vec<(f64, Vec<u8>)>,
    /// Abilities that are still being shown and have to be ended: (when, which one, whose).
    ends: Vec<(f64, u32, u64)>,
    /// What the layer has to put out: (when, how near to the hero, the particles).
    rests: Vec<(f64, f64, Vec<&'static str>)>,
    /// A Hope effect that starts a moment after the move: (when, the frame, who it flashes on).
    pending: Option<(f64, Vec<u8>, Vec<u64>)>,
}

/// Seconds after which an effect is stopped that would go on for ever by itself, when it was only meant to flash.
const STOPPED: f64 = 2.5;

/// How long the last of an effect may hang there when its ability is over, by itself, and if it is one that would never end. Around the hero
/// and around whoever it hit, in meters.
const FADES: f64 = 1.3;
const FADES_SOON: f64 = 0.2;
const NEAR_HERO: f64 = 9.;
const NEAR_HIT: f64 = 70.;

fn parts(effect: &str) -> impl Iterator<Item = &'static str> {
    let name = effect.to_uppercase();
    PARTS.get(&name).or_else(|| PARTS.get(&format!("DCFX{name}"))).into_iter().flatten().map(String::as_str)
}

/// Whether an effect is something in somebody's hands, made of light: that is gone at once.
fn is_solid(effect: &str) -> bool {
    effect.to_uppercase().contains("POWLIT")
}

/// How long an effect that would never end flashes on whoever was hit.
fn flashes(effect: &str) -> f64 {
    if is_solid(effect) { 0.6 } else { STOPPED }
}

impl Shown {
    /// These go at that time. The same ones that were to go before then don't: they burn again.
    fn leaves(&mut self, when: f64, near: f64, names: Vec<&'static str>) {
        self.rests.iter_mut().filter(|rest| rest.1 == near).for_each(|rest| rest.2.retain(|name| !names.contains(name)));
        self.rests.push((when, near, names));
    }
}

/// Whether an effect goes on until somebody stops it (`tools/effects.py`).
pub fn never_ends(effect: &[u8]) -> bool {
    let name = String::from_utf8_lossy(effect).to_uppercase();
    NEVER_END.contains(name.as_str()) || NEVER_END.contains(format!("DCFX{name}").as_str())
}

/// The end of an ability, as the official server says it: whose, which one, at nobody, and nothing more.
fn over(caster: u64, ability: u32) -> Vec<u8> {
    wire::message(DEACTIVATE, &Over { source: pair(caster), ability, bytes: [1, 0], one: S(1), target: pair(NOBODY), nothing: [0; 6], frame: S(0) })
}

crate::wire! {
    pub struct Over { source: (S, S), ability: u32, bytes: [u8; 2], one: S, target: (S, S), nothing: [u32; 6], frame: S }
}

impl Definition {
    fn held(&self) -> bool {
        self.words[1] != u32::MAX && crate::cast::length(self.words[1]) > 0.
    }
}

/// Whether an ability goes on while its button is held.
pub fn held(ability: u32) -> bool {
    LOOKS.abilities.get(&ability).and_then(|look| look.definition.as_ref()).is_some_and(Definition::held)
}

/// Seconds until an ability is over, if somebody has to say so: a beam that is held, or an effect that knows no end.
fn ends_after(ability: u32, definition: &Definition) -> Option<f64> {
    let held = definition.held();
    if !held && definition.glow.is_none() {
        return None;
    }
    let moves: f64 = definition.words.iter().map(|part| crate::cast::length(*part)).sum();
    Some(crate::spells::shown_for(ability, held, moves))
}

/// How the files of materials begin (`materials.json`), and how long one covers the hero if nobody says.
const MATERIAL: &[u8] = b"DVINYL";
const COVERED: f64 = 10.;

/// Somebody the hero can aim at, by its number in the player file.
pub type Target<'a> = &'a dyn Fn(i64) -> Option<u64>;

fn announcement(caster: u64, ability: u32, target: u64, first: &[u8], second: &[u8], vector: [u32; 3]) -> Activate {
    let activation = Activation {
        source: pair(caster), ability, target: pair(target), bytes_14: [0; 4], u32_18: u32::MAX, integers_1c: [S(-1); 4], words_2c: [u32::MAX; 5], i32_40: S(0), u32_44: U(10),
        i32_48: S(0), u16_4c: 0, u16_4e: 0, u32_50: 0, i32_54: S(-1), first: first.to_vec(), second: second.to_vec(), vector,
    };
    Activate { activation, frame: S(0) }
}

/// A flash on somebody ends at `until`; one that is already on only lasts longer.
fn lit(flashes: &mut Vec<(u64, f64)>, key: u64, until: f64) {
    match flashes.iter_mut().find(|flash| flash.0 == key) {
        Some(flash) => flash.1 = until,
        None => flashes.push((key, until)),
    }
}

fn flash(key: u64, effect: &str, other: u64) -> Option<Vec<u8>> {
    (!effect.is_empty() && key != NOBODY).then(|| entity::effect(key, effect.as_bytes(), other))
}

/// A flash on whoever was hit; one that knows no end is put out again.
fn burns(shown: &mut Shown, key: u64, effect: &str, other: u64, now: f64) -> Option<Vec<u8>> {
    if never_ends(effect.as_bytes()) && key != NOBODY {
        lit(&mut shown.flashes, key, now + flashes(effect));
        shown.leaves(now + flashes(effect) + FADES_SOON, NEAR_HIT, parts(effect).collect());
        return Some(entity::effect_on(key, effect.as_bytes()));
    }
    flash(key, effect, other)
}

/// The same, and the other players are told too.
pub fn frames(store: &Store, conn: &Conn, shown: &mut Shown, target_of: Target) -> Vec<Vec<u8>> {
    let out = shows(store, conn, shown, target_of);
    // What changes a part of the hero is passed on where every answer goes by.
    let theirs: Vec<Vec<u8>> = out.iter().filter(|frame| !frame.starts_with(&avatar::CHANGES.to_be_bytes())).cloned().collect();
    crate::peers::cast(&theirs);
    if !theirs.is_empty() {
        crate::peers::acts();
    }
    out
}

fn shows(store: &Store, conn: &Conn, shown: &mut Shown, target_of: Target) -> Vec<Vec<u8>> {
    let (now, mut out) = (clock::now(), Vec::new());
    let casts = store.pop_casts(None);
    let hero = || avatar::key(&store.character(2));
    let ring = |out: &mut Vec<Vec<u8>>| out.push(entity::frame(&[entity::effect_on(hero(), LOOKS.ring.as_bytes())]));
    shown.flashes.retain(|&(key, until)| {
        if now >= until {
            out.push(entity::frame(&[entity::effect_off(key)]));
        }
        now < until
    });
    shown.ends.retain(|&(until, ability, whose)| {
        if now >= until {
            out.push(entity::frame(&[over(whose, ability)]));
        }
        now < until
    });
    shown.rests.retain(|(when, near, names)| {
        if now >= *when {
            crate::shots::puts_out(*near, names);
        }
        now < *when
    });
    if now >= *shown.ring_at.get_or_insert(now + RING_AFTER) && !shown.ring_sent && shown.hope_until.is_none() && shown.sign_until.is_none() && is_hope(store) {
        // The place for such an effect keeps it until it is told to stop: always lit.
        shown.ring_sent = true;
        ring(&mut out);
    }
    if shown.hope_until.is_some_and(|until| now >= until) {
        ring(&mut out);
        (shown.hope_until, shown.aura, shown.ring_sent) = (None, None, true);
    }
    if shown.cover_until.take_if(|until| now >= *until).is_some() {
        out.push(avatar::cover(&store.character(2), ""));
    }
    if shown.sign_until.is_some_and(|until| now >= until) {
        out.push(entity::frame(&[entity::effect_off(hero())]));
        shown.sign_until = None;
    }
    for cast in casts {
        // A game without this server's own files would let the hero stand there stiff.
        if !avatar::has_ours() && crate::spells::is_ours(cast.ability) {
            continue;
        }
        let caster = hero();
        let aimed = target_of(cast.actor);
        if cast.ability == crate::spells::IMPACT && cast.actor == crate::spells::ON_HERO {
            let seconds = std::str::from_utf8(&cast.secondary).ok().and_then(|said| said.parse::<f64>().ok()).or(never_ends(&cast.primary).then_some(STOPPED));
            if cast.primary.starts_with(MATERIAL) {
                out.push(avatar::cover(&store.character(2), &String::from_utf8_lossy(&cast.primary)));
                shown.cover_until = Some(now + seconds.unwrap_or(COVERED));
            } else if let Some(seconds) = seconds {
                // It takes the place of whatever glowed on the hero before.
                out.push(entity::frame(&[entity::effect_on(caster, &cast.primary)]));
                (shown.sign_until, shown.hope_until, shown.pending) = (Some(now + seconds), None, None);
            } else {
                out.extend(flash(caster, &String::from_utf8_lossy(&cast.primary), NOBODY).map(|flash| entity::frame(&[flash])));
            }
            continue;
        }
        if aimed.is_none() && cast.actor != -1 {
            eprintln!("a cast at somebody who is not here was not shown");
            continue;
        }
        let target = aimed.unwrap_or(NOBODY);
        if cast.ability == crate::spells::IMPACT {
            if let Some(key) = aimed.filter(|_| never_ends(&cast.primary)) {
                out.push(entity::frame(&[entity::effect_on(key, &cast.primary)]));
                let effect = String::from_utf8_lossy(&cast.primary);
                lit(&mut shown.flashes, key, now + flashes(&effect));
                shown.leaves(now + flashes(&effect) + FADES_SOON, NEAR_HIT, parts(&effect).collect());
                continue;
            }
            out.extend(aimed.and_then(|key| flash(key, &String::from_utf8_lossy(&cast.primary), caster)).map(|flash| entity::frame(&[flash])));
            continue;
        }
        let played = crate::spells::played(cast.ability);
        let look = LOOKS.abilities.get(&played.map_or(cast.ability, |_| crate::spells::PATTERN));
        let definition = look.and_then(|look| look.definition.as_ref());
        let mut activate = announcement(caster, cast.ability, target, &cast.primary, &cast.secondary, cast.vector);
        if let (Some(d), Some(choices)) = (definition, store.choices()) {
            // The game plays the move from the ability's own definition, with the hero's weapon and way of moving.
            activate = announcement(caster, cast.ability, target, d.first.as_bytes(), d.second.as_bytes(), cast.vector);
            let a = &mut activate.activation;
            (a.bytes_14, a.words_2c) = ([1, 0, 1, 0], [d.words[0], d.words[1], d.words[2], choices.weapon, choices.movement]);
            (a.i32_40, a.u32_44, a.i32_48, a.i32_54, a.u16_4c, a.u16_4e) = (S(d.i32_40), U(d.u32_44), S(d.i32_48), S(d.i32_54), d.halves[0], d.halves[1]);
            if let Some(&(animation, _, _, goes_on, end)) = played {
                a.words_2c[0] = animation;
                if goes_on != avatar::NO_ANIMATION {
                    ([a.words_2c[1], a.words_2c[2]], a.u32_44) = ([goes_on, end], U(crate::spells::CHANNEL));
                }
            }
            if conn.anchor.is_some() {
                activate.frame = S(tick_of(conn) as i32);
            }
            // The same ability once more goes on from here.
            shown.ends.retain(|end| end.1 != cast.ability);
            if let (Some(seconds), None, true) = (ends_after(cast.ability, d), played, d.held()) {
                shown.ends.push((now + seconds, cast.ability, caster));
            }
        }
        if let Some(d) = definition.filter(|_| played.is_none()) {
            let glow = d.glow.as_deref().unwrap_or("");
            let moves: f64 = d.words.iter().map(|part| crate::cast::length(*part)).sum();
            let soon = !glow.is_empty() || is_solid(&d.first);
            let names: Vec<&str> = [glow, &d.first, &d.second].into_iter().flat_map(parts).collect();
            shown.leaves(now + crate::spells::shown_for(cast.ability, d.held(), moves) + if soon { FADES_SOON } else { FADES }, NEAR_HERO, names);
        }
        let wire = wire::message(ACTIVATE, &activate);
        if let Some(hope) = look.and_then(|look| look.hope.as_ref()) {
            if !hope.layers.is_empty() {
                // A move in beats: the aura burns under all of it (sent only when it changes) and each beat goes out
                // on its own moment. A newer move drops what the one before had not shown yet.
                let mut frame = vec![wire];
                if let Some(aura) = hope.aura.as_ref().filter(|&aura| shown.aura.as_ref() != Some(aura) || now >= shown.aura_until) {
                    frame.push(entity::effect_on(caster, aura.as_bytes()));
                    (shown.aura, shown.aura_until) = (Some(aura.clone()), now + 3.);
                }
                shown.beats.clear();
                for layer in &hope.layers {
                    let beat = match (layer.on_target, aimed) {
                        (true, None) => continue,
                        (true, Some(key)) => flash(key, &layer.effect, caster),
                        (false, _) => flash(caster, &layer.effect, target),
                    };
                    let Some(beat) = beat else { continue };
                    if layer.delay != 0. {
                        shown.beats.push((now + layer.delay, beat));
                    } else {
                        frame.push(beat);
                    }
                }
                (shown.hope_until, shown.pending, shown.sign_until) = (Some(now + hope.seconds), None, None);
                out.push(entity::frame(&frame));
                continue;
            }
            shown.beats.clear();
            shown.aura = None;
            // The attack reaches its throw or kick before the construct starts. One effect can wait at a time, the
            // newest cast's, like the one place on the hero that holds it.
            let mut effects: Vec<Vec<u8>> = hope.caster.first().map(|first| entity::effect_on(caster, first.as_bytes())).into_iter().collect();
            effects.extend(hope.caster.iter().skip(1).filter_map(|effect| flash(caster, effect, target)));
            let mut flashed = Vec::new();
            if let Some(key) = aimed {
                effects.extend(hope.target.iter().map(|effect| entity::effect_on(key, effect.as_bytes())));
                if !hope.target.is_empty() {
                    flashed.push(key);
                }
            }
            let due = now + hope.delay;
            shown.hope_until = Some(due + hope.seconds);
            shown.sign_until = None;
            if hope.delay != 0. {
                shown.pending = Some((due, entity::frame(&effects), flashed));
                out.push(entity::frame(&[wire]));
            } else {
                shown.pending = None;
                flashed.iter().for_each(|&key| lit(&mut shown.flashes, key, due + FLASH));
                out.push(entity::frame(&[vec![wire], effects].concat()));
            }
            continue;
        }
        let mut effects = vec![wire];
        let drawn = crate::shots::draws(cast.ability);
        // An effect that would never end is switched on, and off again when the ability is over; unless the layer draws all of it.
        let glow = definition.filter(|_| !drawn && played.is_none()).and_then(|d| Some((d.glow.as_ref()?, ends_after(cast.ability, d)?)));
        if let Some(lasts) = look.and_then(|look| look.rage).filter(|_| !(drawn && never_ends(&cast.primary))) {
            // The sign takes the place of whatever glowed on the hero before.
            effects.push(entity::effect_on(caster, &cast.primary));
            (shown.sign_until, shown.hope_until, shown.pending) = (Some(now + lasts), None, None);
        } else if let Some(fire) = look.and_then(|look| look.fire.as_ref()) {
            effects.extend(fire.caster.as_ref().filter(|effect| !never_ends(effect.as_bytes())).and_then(|effect| flash(caster, effect, target)));
            if let Some((effect, key)) = fire.target.as_ref().zip(aimed) {
                effects.extend(burns(shown, key, effect, caster, now));
            }
        } else if !cast.primary.is_empty() && !never_ends(&cast.primary) {
            effects.push(entity::effect(caster, &cast.primary, target));
        }
        if let Some((glow, seconds)) = glow.filter(|_| look.is_none_or(|look| look.rage.is_none())) {
            effects.push(entity::effect_on(caster, glow.as_bytes()));
            (shown.sign_until, shown.hope_until, shown.pending) = (Some(now + seconds), None, None);
        }
        if let (Some(impact), Some(key), true) = (definition.and_then(|d| d.impact.as_ref()), aimed, look.is_some_and(|look| look.fire.is_none())) {
            effects.extend(burns(shown, key, impact, caster, now));
        }
        out.push(entity::frame(&effects));
    }
    let ready: Vec<Vec<u8>> = shown.beats.iter().filter(|beat| beat.0 <= now).map(|beat| beat.1.clone()).collect();
    if !ready.is_empty() {
        out.push(entity::frame(&ready));
        shown.beats.retain(|beat| beat.0 > now);
    }
    if let Some((_, frame, flashed)) = shown.pending.take_if(|pending| now >= pending.0) {
        if shown.hope_until.is_some_and(|until| now < until) {
            out.push(frame);
            flashed.iter().for_each(|&key| lit(&mut shown.flashes, key, now + FLASH));
        }
    }
    out
}
