//! The login server: the list of heroes, making and deleting one, and sending the game on to the world when Play is pressed.
//! Everything else the game asks here (news, settings, the shop's front page) is answered from the recording.
use crate::character::{self, Character, Label, List, Play};
use crate::conn::Conn;
use crate::creation::{self, Base, CreateAnswer, CreateRequest, DeleteAnswer, DeleteRequest, NameAnswer, NameRequest};
use crate::powers::Power;
use crate::replay::Rules;
use crate::store::{self, Store};
use crate::wire::{self, Text, S, U};
use crate::{characters, clock, data};
use serde_json::{json, Value as Json};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering::Relaxed};
use std::sync::Mutex;

pub const PORTS: [u16; 4] = [7775, 7776, 7777, 7778];
const WORLDS: u32 = 0x1036_000c;
/// Where the game is told to go when Play is pressed: an address, then a port.
const PLAY_ANSWER: u32 = 0x1036_0019;
/// The recording's request that leads to the play answer. A hero made a moment ago never sent it.
const QUEUE: u32 = 0x1036_0030;

wire! {
    /// A server the game can pick. There is one, ours.
    pub struct World { entry: U, region: Text, u16_20: u16, u16_22: u16, u16_24: u16, u8_26: u8, name: Text, u32_44: u32, i32_48: S, u8_4c: u8, values_50: Vec<u32>, i32_78: S }
    pub struct Worlds { worlds: Vec<World>, u8_bc: u8, u32_c0: u32 }
}

impl Default for World {
    fn default() -> Self {
        Self { entry: U(2), region: b"US".to_vec(), u16_20: 0x8918, u16_22: 0x874f, u16_24: 1, u8_26: 0x20, name: b"Local".to_vec(), u32_44: 620263, i32_48: S(2), u8_4c: 0, values_50: Vec::new(), i32_78: S(2) }
    }
}

pub struct Login {
    store: Rc<Store>,
    /// The creator's lists as the official server sent them.
    lists: Vec<u8>,
    play: Vec<Vec<u8>>,
    /// Where the game server is, as the player's game reaches it.
    game: (String, u16),
    /// Which connection looks at the list of heroes.
    at: (u16, u32),
    /// How many connections there are. The first one means: the game comes to its heroes.
    open: u32,
}

impl Login {
    pub fn new(store: Rc<Store>, recorded: &crate::replay::Scope, hope: bool, game: (String, u16)) -> Self {
        let lists = data::bytes(if hope { "baked/create-data-hope.bin.gz" } else { "baked/create-data.bin.gz" });
        Self { store, lists, play: recorded.script(QUEUE).unwrap_or_default().to_vec(), game, at: (0, 0), open: 0 }
    }

    fn list(&self) -> Vec<u8> {
        self.store.character(2);
        // An empty player file begins with a hero nobody designed, who looks like nobody. It is only there for whoever plays it already.
        let designed = |slot: i64| self.store.one::<(i64,)>("SELECT 1 FROM choices WHERE slot=?1 UNION SELECT 1 FROM start WHERE slot=?1", [slot]).is_some();
        let all: Vec<(i64, Character)> = self.store.characters().into_iter().filter(|c| designed(c.0)).collect();
        if let Ok(mut roster) = ROSTER.lock() {
            *roster = all.iter().map(|(slot, c)| {
                let text = |at: usize| c.labels.get(at).map(|label| String::from_utf8_lossy(&label.text).into_owned()).filter(|text| !text.is_empty());
                let about: Vec<String> = [Some(format!("Level {}", c.level.0)), text(1), text(2), text(3)].into_iter().flatten().collect();
                // Where it was last is no part of how it looks, but another picture then is no harm.
                let mut look = std::collections::hash_map::DefaultHasher::new();
                wire::message(character::LIST, &List { characters: vec![c.clone()], ..List::default() }).hash(&mut look);
                json!({"slot": slot, "name": String::from_utf8_lossy(&c.name), "about": about.join("  |  "), "look": format!("{:016x}", look.finish())})
            }).collect();
        }
        let only = ONLY.load(Relaxed);
        let some = all.iter().any(|c| c.0 == only);
        let characters: Vec<Character> = all.into_iter().filter(|c| !some || c.0 == only).map(|c| c.1).collect();
        wire::message(character::LIST, &List { i32_c4: S(1), slots: store::SLOTS_SHOWN.max(characters.len() as u32 + 1), characters, ..List::default() })
    }

    fn find(&self, world: u32, number: u32, extra: u32, name: &[u8]) -> Option<i64> {
        self.store.characters().into_iter().find(|(_, c)| (c.world.0, c.number, c.u32_08.0, c.name.as_slice()) == (world, number, extra, name)).map(|c| c.0)
    }

    fn play(&mut self, request: &[u8], first: bool) -> Option<Vec<Vec<u8>>> {
        let Some(play) = wire::open::<Play>(character::PLAY, request) else { return Some(Vec::new()) };
        let Some(slot) = self.find(play.world.0, play.number, play.u32_cc.0, &play.name) else { return Some(Vec::new()) };
        if self.store.select(slot).is_err() {
            return Some(Vec::new());
        }
        creation::mend_power(&self.store);
        // Nobody is left behind: whoever was made before everybody got everything gets it now, once.
        if !crate::wardrobe::open(&self.store) {
            characters::everything(&self.store, slot);
        }
        if let Err(why) = self.store.sync_progression() {
            eprintln!("level numbers left alone: {why:?}");
        }
        self.store.new_moves();
        self.store.mark_played(slot, play.tutorial.0 != 0);
        chooses(false);
        // The recording answers the first Play itself. Any other gets its last step, which is all that matters.
        if first { None } else { Some(self.play.clone()) }
    }

    fn delete(&mut self, request: &[u8]) -> Vec<Vec<u8>> {
        let Some(wanted) = wire::open::<DeleteRequest>(creation::DELETE_REQUEST, request) else { return Vec::new() };
        let Some(slot) = self.find(wanted.world.0, wanted.number, wanted.u32_d0.0, &wanted.name) else { return Vec::new() };
        if self.store.delete(slot).is_err() {
            return Vec::new();
        }
        let answer = DeleteAnswer { base: Base::default(), ok: 1, world: wanted.world, number: wanted.number, u32_d0: wanted.u32_d0, text: Label::default(), raw_128: Vec::new() };
        vec![wire::message(creation::DELETE, &answer), self.list()]
    }

    fn name(&mut self, request: &[u8]) -> Vec<Vec<u8>> {
        let Some(asked) = wire::open::<NameRequest>(creation::NAME_REQUEST, request) else { return Vec::new() };
        let taken: Vec<Vec<u8>> = self.store.characters().into_iter().map(|c| c.1.name.to_ascii_lowercase()).collect();
        let free = |name: &[u8]| store::valid_name(name) && !taken.contains(&name.to_ascii_lowercase());
        let answer = if asked.name.is_empty() {
            // The dice button: an empty name asks for one.
            const PARTS: [&str; 16] = ["ka", "zor", "el", "vex", "tor", "mi", "ra", "dax", "no", "vi", "thal", "ix", "or", "an", "qu", "ro"];
            let suggestion = loop {
                let mut name: Vec<u8> = (0..3).flat_map(|_| clock::pick(&PARTS).bytes()).collect();
                name[0] = name[0].to_ascii_uppercase();
                if free(&name) {
                    break name;
                }
            };
            NameAnswer { base: Base::default(), name: Vec::new(), ok: S(1), suggestion }
        } else {
            NameAnswer { base: Base::default(), ok: S(free(&asked.name) as i32), name: asked.name, suggestion: Vec::new() }
        };
        vec![wire::message(creation::NAME, &answer)]
    }

    fn create(&mut self, request: &[u8]) -> Vec<Vec<u8>> {
        let made = wire::open::<CreateRequest>(creation::CREATE_REQUEST, request).ok_or(store::No::Other("not a request the creator sends"))
            .and_then(|wanted| creation::resolve(&wanted))
            .and_then(|(choices, character)| self.store.create_from_request(request, character, &choices));
        let (slot, character) = match made {
            Ok(made) => made,
            Err(why) => {
                eprintln!("no hero made: {why:?}");
                return vec![wire::message(creation::CREATE, &CreateAnswer { base: Base::default(), ok: 0, character: Character::default(), text: Label::default() })];
            }
        };
        let _ = self.store.select(slot);
        let power = Power::named(character.power_name());
        self.store.set_tray(slot, power.first_bar());
        if matches!(power, Power::Rage | Power::Hope | Power::Ice | Power::Own(_)) {
            for ability in power.first_bar() {
                self.store.learn(*ability);
            }
        }
        // On this server nobody begins small: everybody has all there is, and is out in the city with the others at once.
        characters::everything(&self.store, slot);
        self.store.mark_played(slot, false);
        let character = self.store.record(slot).unwrap_or(character);
        let mut out = vec![wire::message(creation::CREATE, &CreateAnswer { base: Base::default(), ok: 1, character, text: Label::default() })];
        out.extend(self.play.iter().cloned());
        out
    }
}

/// The game shows its heroes, or makes a new one: for the music there (`devmenu`).
pub static CHOOSES: AtomicBool = AtomicBool::new(false);
/// Everybody there is, for our own hero select.
pub static ROSTER: Mutex<Vec<Json>> = Mutex::new(Vec::new());
/// The game is shown only this one, so that its picture can be taken or its Play pressed. 0: everybody.
static ONLY: AtomicI64 = AtomicI64::new(0);
static AGAIN: AtomicBool = AtomicBool::new(false);

pub fn only(slot: i64) {
    ONLY.store(slot, Relaxed);
    AGAIN.store(true, Relaxed);
}

fn chooses(on: bool) {
    CHOOSES.store(on, Relaxed);
    if !on {
        ONLY.store(0, Relaxed);
    }
}

impl Rules for Login {
    /// Our hero select is there before the game's own, which nobody should see.
    fn joined(&mut self, _: &mut Conn) {
        self.open += 1;
        if self.open == 1 {
            self.list();
            chooses(true);
        }
    }

    fn left(&mut self, _: &mut Conn) {
        self.open = self.open.saturating_sub(1);
        if self.open == 0 {
            chooses(false);
        }
    }

    fn tick(&mut self, conn: &mut Conn) -> Vec<Vec<u8>> {
        if self.at == (conn.port, conn.id) && CHOOSES.load(Relaxed) && AGAIN.swap(false, Relaxed) { vec![self.list()] } else { Vec::new() }
    }

    fn handle(&mut self, _: &mut Conn, request: &[u8], first: Option<&[Vec<u8>]>) -> Option<Vec<Vec<u8>>> {
        match wire::kind(request) {
            character::PLAY => self.play(request, first.is_some()),
            creation::DELETE_REQUEST => Some(self.delete(request)),
            creation::LISTS_REQUEST => Some(creation::lists(&self.lists, request).into_iter().collect()),
            creation::NAME_REQUEST => Some(self.name(request)),
            creation::CREATE_REQUEST => Some(self.create(request)),
            _ => None,
        }
    }

    fn answer(&mut self, conn: &mut Conn, answer: Vec<u8>, _: bool) -> Option<Vec<u8>> {
        Some(match wire::kind(&answer) {
            // A hero belongs to a world: the list has to offer the one the heroes are in, or the game says the world is down.
            WORLDS => {
                let recorded = wire::open::<Worlds>(WORLDS, &answer).and_then(|w| w.worlds.into_iter().next()).unwrap_or_default();
                let entry = self.store.character(recorded.entry.0).world;
                wire::message(WORLDS, &Worlds { worlds: vec![World { entry, name: b"Local".to_vec(), ..recorded }], u8_bc: 1, u32_c0: 3 })
            }
            character::LIST => {
                chooses(true);
                self.at = (conn.port, conn.id);
                self.list()
            }
            _ => answer,
        })
    }

    fn readdress(&self, answer: Vec<u8>) -> Vec<u8> {
        if wire::kind(&answer) != PLAY_ANSWER {
            return answer;
        }
        let Some((start, end)) = address(&answer).filter(|&(start, end)| start >= 1 && answer[start - 1] as usize == 0x10 | (end - start) && end + 2 <= answer.len()) else { return answer };
        let host = self.game.0.as_bytes();
        [&answer[..start - 1], &[0x10 | host.len() as u8], host, &self.game.1.to_be_bytes(), &answer[end + 2..]].concat()
    }
}

/// Where the first address like 69.174.192.132 is.
pub fn address(data: &[u8]) -> Option<(usize, usize)> {
    let digits = |at: usize| data[at..].iter().take(4).take_while(|c| c.is_ascii_digit()).count();
    (0..data.len()).find_map(|start| {
        let mut at = start;
        for part in 0..4 {
            let count = digits(at);
            if part == 3 {
                return (count >= 1).then_some((start, at + count.min(3)));
            }
            if !(1..=3).contains(&count) || data.get(at + count) != Some(&b'.') {
                return None;
            }
            at += count + 1;
        }
        None
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_an_address() {
        assert_eq!(address(b"\x1e69.174.192.132\x2b\x06"), Some((1, 15)));
        assert_eq!(address(b"1234.1.1.1"), Some((1, 10)), "four digits are not a part, the last three are");
        assert_eq!(address(b"1.2.3"), None);
    }
}
