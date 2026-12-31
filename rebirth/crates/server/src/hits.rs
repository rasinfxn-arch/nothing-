//! Hits on whoever can be hurt, written into the player file. Everything one use of a power does is saved together or
//! not at all: the damage, what it costs, the wait until it can be used again, the experience for whoever went down, and
//! what the power leaves behind. The area's server reads the hits (`combat_event`) and the casts (`tutorial_cast`) from
//! the file and shows them.
use crate::store::{no, Cast, Maybe, No, Store};
use crate::{clock, fire, hope, might, numbers, powers, rage, skills, spells};
use rusqlite::params;
use std::collections::BTreeMap;

const HIT: i64 = 5;
const CRITICAL: i64 = 6;

/// Everybody who can be fought right now: number in the player file, full health.
pub type Everybody = BTreeMap<i64, i64>;

/// What a hit took off somebody.
pub struct Change {
    pub actor: i64,
    pub before: i64,
    pub after: i64,
    maximum: i64,
    result: i64,
}

/// The power behind the hits, for what only that power does.
pub enum With<'a> {
    Nothing,
    Rage(&'static powers::Rage),
    /// One second of damage over time that is due.
    Tick(&'a rage::Tick),
    Hope(&'static hope::Move, hope::Step),
    /// An ability of this server's own powers, and which of its hits this is.
    Spell(&'static spells::Spell, usize),
    /// An ability of Ice, and what it cost.
    Ice(u32, i64),
    /// `reached`: everybody the cast got to, hurt or not.
    Fire { power: &'static fire::Row, reached: &'a [i64], might: i64, share: f64 },
}

/// A power is paid and seen when its button is pressed, and hits when its animation gets there.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum When {
    /// Both at once.
    Whole,
    Press,
    Land,
}

/// One use of a power, or one thing that hurts by itself.
pub struct Blow<'a> {
    /// (who, how much), in the order the dice are thrown.
    pub hits: &'a [(i64, i64)],
    pub everybody: &'a Everybody,
    /// Experience for each one that goes down.
    pub xp: i64,
    /// Power it costs.
    pub cost: i64,
    /// (ability, when it is ready again)
    pub cooldown: Option<(u32, f64)>,
    /// What everybody sees of it. Its actor is -1 when it was aimed at nobody.
    pub cast: Option<Cast>,
    pub now: f64,
    pub when: When,
    pub with: With<'a>,
}

impl<'a> Blow<'a> {
    /// Hits and nothing else.
    pub fn plain(hits: &'a [(i64, i64)], everybody: &'a Everybody, xp: i64, now: f64) -> Self {
        Self { hits, everybody, xp, cost: 0, cooldown: None, cast: None, now, when: When::Whole, with: With::Nothing }
    }
}

/// Every hit is a little more or less than its number, and now and then a critical one. `better`: how much more often, and
/// how much harder, the hero's skills make those.
fn roll(damage: i64, better: (f64, f64)) -> (i64, i64) {
    if damage <= 0 {
        return (damage, HIT);
    }
    let spread = numbers::combat("spread");
    let rolled = damage as f64 * clock::between(1. - spread, 1. + spread);
    if clock::roll() < numbers::combat("crit_chance") + better.0 {
        (numbers::round(rolled * (numbers::combat("crit_multiplier") + better.1)).max(1), CRITICAL)
    } else {
        (numbers::round(rolled).max(1), HIT)
    }
}

/// Things that were refused for a reason of the game need no line in the log; things that make no sense get one.
fn done(result: Maybe<()>) -> bool {
    if let Err(No::Other(why)) = result {
        eprintln!("combat: {why}");
    }
    result.is_ok()
}

impl Store {
    /// The health somebody has before a hit. Unhurt ones are not kept.
    fn health_before(&self, slot: i64, actor: i64, maximum: i64) -> Maybe<i64> {
        match self.one::<(i64, i64)>("SELECT current,maximum FROM tutorial_actor WHERE slot=? AND actor=?", params![slot, actor]) {
            None => Ok(maximum),
            Some((current, kept)) if kept == maximum && (0..=kept).contains(&current) => Ok(current),
            Some(_) => no("somebody's full health is not what the player file says"),
        }
    }

    fn all_down(&self, slot: i64, everybody: &Everybody) -> bool {
        let kept: BTreeMap<i64, i64> = self.rows::<(i64, i64)>("SELECT actor,current FROM tutorial_actor WHERE slot=?", [slot]).into_iter().collect();
        everybody.iter().all(|(actor, maximum)| *kept.get(actor).unwrap_or(maximum) == 0)
    }

    /// One hit with the weapon. False: it did not happen.
    pub fn hit(&self, actor: i64, damage: i64, everybody: &Everybody, xp: i64, supercharge: i64) -> bool {
        let slot = self.slot();
        let work = || {
            let Some(&maximum) = everybody.get(&actor) else { return no("a weapon hit on nobody") };
            if !(1..=maximum).contains(&damage) || !(1..=1_000_000).contains(&xp) || everybody.iter().any(|(actor, maximum)| *actor < 0 || *maximum <= 0) {
                return no("a weapon hit that makes no sense");
            }
            if self.vitals().current == 0 {
                return Err(No::Down);
            }
            let before = self.health_before(slot, actor, maximum)?;
            let after = (before - damage).max(0);
            if after != before {
                self.run("INSERT OR REPLACE INTO tutorial_actor VALUES (?,?,?,?)", params![slot, actor, after, maximum]);
                self.gain_supercharge(slot, supercharge);
            }
            if before > 0 && after == 0 {
                self.credit_xp(slot, xp)?;
                if self.all_down(slot, everybody) {
                    self.run("UPDATE tutorial_reward SET combat_complete=1 WHERE slot=?", [slot]);
                }
            }
            Ok(())
        };
        done(self.all(work))
    }

    /// Everything a blow does. False: it did not happen, and nothing of it was kept.
    pub fn hits(&self, blow: &Blow) -> bool {
        done(self.blow(blow))
    }

    fn blow(&self, blow: &Blow) -> Maybe<()> {
        let Blow { hits, everybody, cost, now, .. } = *blow;
        // A cast that hurts nobody is still a cast, when it was aimed at nobody or is one of the powers that hit later.
        let (pressed, landed) = (blow.when != When::Land, blow.when != When::Press);
        let own = blow.when != When::Whole || blow.cast.as_ref().is_some_and(|cast| cast.actor == -1) || (hits.is_empty() && matches!(blow.with, With::Hope(..) | With::Fire { .. }));
        if ((hits.is_empty() || everybody.is_empty()) && !own) || !(1..=1_000_000).contains(&blow.xp) || !(0..=1_000_000).contains(&cost) {
            return no("hits that make no sense");
        }
        if blow.cooldown.is_some_and(|(_, ready)| !(now >= 0. && now <= ready)) {
            return no("an ability that is ready before it was used");
        }
        // What the layer draws itself has no effect of the game's (`looks`).
        let drawn = matches!(blow.with, With::Spell(spell, _) if !spell.look.is_empty());
        if blow.cast.as_ref().is_some_and(|cast| cast.actor < -1 || (cast.primary.is_empty() && !drawn) || cast.primary.len() > 0x1000 || cast.secondary.len() > 0x1000) {
            return no("a cast with nothing to show");
        }
        if hits.iter().any(|(actor, damage)| !everybody.contains_key(actor) || *damage <= 0) || everybody.iter().any(|(actor, maximum)| *actor < 0 || *maximum <= 0) {
            return no("a hit on nobody, or for nothing");
        }
        let slot = self.slot();
        self.all(|| {
            if let Some((ability, _)) = blow.cooldown {
                if now < self.ready_at(ability) {
                    return Err(No::Cooldown);
                }
            }
            if let (With::Rage(power), true) = (&blow.with, pressed) {
                rage::before_cast(self, slot, power, now)?;
            }
            if blow.cast.is_some() && self.vitals().current == 0 {
                return Err(No::Down);
            }
            match &blow.with {
                With::Hope(_, step) => hope::before_cast(self, slot, step)?,
                // Two parts of the server may see the same second come due: only the first one hits.
                With::Tick(tick) if !rage::claim(self, slot, tick, now) => return Ok(()),
                With::Fire { power, .. } if pressed => fire::before_cast(self, slot, power)?,
                With::Spell(spell, _) if pressed => spells::before_cast(self, slot, spell)?,
                _ => {}
            }
            let mut changes = Vec::new();
            // The weapon's own skills count where it swings.
            let stronger = if hits.is_empty() || matches!(blow.with, With::Nothing) { 1. } else { 1. + skills::bonus(self, slot, "power") };
            let stronger = stronger * if hits.is_empty() { 1. } else { might::hits(self) };
            let better = if hits.is_empty() { (0., 0.) } else { (skills::bonus(self, slot, "crit_chance"), skills::bonus(self, slot, "crit_damage")) };
            for &(actor, damage) in hits {
                let maximum = everybody[&actor];
                let before = self.health_before(slot, actor, maximum)?;
                let damage = match blow.with {
                    With::Rage(power) => rage::damage_for(self, slot, power, actor, damage, (before, maximum), now),
                    With::Fire { power, .. } => fire::damage_for(self, slot, power, actor, damage, (before, maximum), now),
                    _ => damage,
                };
                let (damage, result) = roll(numbers::round(damage as f64 * stronger), better);
                let after = (before - damage).max(0);
                if after != before {
                    changes.push(Change { actor, before, after, maximum, result });
                }
            }
            if changes.is_empty() && !own {
                return Ok(());
            }
            if cost != 0 {
                let pool = self.power();
                if pool.current < cost {
                    return Err(No::Power);
                }
                self.run("INSERT OR REPLACE INTO power VALUES (?,?,?)", params![slot, pool.current - cost, pool.maximum]);
            }
            let ability = match (blow.cooldown, &blow.cast, &blow.with) {
                (Some((ability, _)), _, _) => ability,
                (None, Some(cast), _) => cast.ability,
                (None, None, With::Tick(tick)) => tick.ability(),
                (None, None, With::Rage(power)) => power.identifier,
                (None, None, With::Fire { power, .. }) => power.id,
                (None, None, With::Spell(spell, _)) => spell.id,
                (None, None, With::Ice(ability, _)) => *ability,
                _ => 0,
            };
            for change in &changes {
                self.run("INSERT INTO combat_event(slot,created,actor,damage,result,ability) VALUES (?,?,?,?,?,?)", params![slot, clock::now(), change.actor, change.before - change.after, change.result, ability]);
            }
            for change in &changes {
                self.run("INSERT OR REPLACE INTO tutorial_actor VALUES (?,?,?,?)", params![slot, change.actor, change.after, change.maximum]);
            }
            let down = changes.iter().filter(|change| change.before > 0 && change.after == 0).count() as i64;
            if down != 0 {
                self.credit_xp(slot, down * blow.xp)?;
            }
            if !everybody.is_empty() && !changes.is_empty() && self.all_down(slot, everybody) {
                self.run("INSERT INTO tutorial_reward(slot,xp,combat_complete) VALUES (?,0,1) ON CONFLICT(slot) DO UPDATE SET combat_complete=1", [slot]);
            }
            if let Some((ability, ready)) = blow.cooldown {
                self.run("INSERT OR REPLACE INTO ability_cooldown VALUES (?,?,?)", params![slot, ability, ready]);
            }
            if let Some(cast) = &blow.cast {
                let [x, y, z] = cast.vector;
                self.run("INSERT INTO tutorial_cast(slot,created,ability,actor,x,y,z,primary_asset,secondary_asset) VALUES (?,?,?,?,?,?,?,?,?)", params![slot, clock::now(), cast.ability, cast.actor, x, y, z, cast.primary, cast.secondary]);
                if !changes.is_empty() {
                    let own_gain = fire::row(cast.ability).map_or(0, |power| power.supercharge_gain);
                    self.gain_supercharge(slot, if own_gain != 0 { own_gain } else { numbers::power_gain(cost) });
                }
            }
            // A power that hit somebody charges the hero up, by what it cost when its button was pressed.
            if blow.when == When::Land && !changes.is_empty() {
                let gain = match &blow.with {
                    With::Fire { power, .. } if power.supercharge_gain != 0 => power.supercharge_gain,
                    With::Fire { power, .. } => numbers::power_gain(power.cost),
                    With::Rage(power) if power.cost_type == "power" => numbers::power_gain(power.cost),
                    With::Spell(spell, 0) if !spell.supercharge => numbers::power_gain(spell.cost),
                    With::Ice(_, cost) => numbers::power_gain(*cost),
                    _ => 0,
                };
                self.gain_supercharge(slot, gain);
            }
            match &blow.with {
                _ if !landed => {}
                With::Spell(spell, part) => spells::after_cast(self, slot, spell, *part, now, &changes, everybody),
                With::Fire { power, reached, might, share } => {
                    let alive: Vec<i64> = reached.iter().copied().filter(|actor| changes.iter().all(|change| change.actor != *actor || change.after > 0)).collect();
                    fire::after_cast(self, slot, power, now, &alive, *might, *share);
                    fire::control(self, slot, power, now, &alive, everybody);
                }
                With::Rage(power) => rage::after_cast(self, slot, power, now, &changes),
                With::Hope(power, step) => {
                    hope::after_cast(self, slot, power, now, &changes);
                    hope::after_step(self, slot, step);
                }
                _ => {}
            }
            Ok(())
        })
    }
}
