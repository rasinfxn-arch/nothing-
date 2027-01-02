//! The server's side of the in-game developer menu (F9).
//!
//! The menu sends one JSON object per line to a port on this computer only. Commands run on the game's own clock, for
//! the player who is in the world, and every one is answered with the state the menu shows. Nothing here runs unless
//! somebody uses the menu.
//!
//! ```text
//! {"do": "state"}                              only look
//! {"do": "warp", "place": "metropolis"}        one of `characters::PLACES`
//! {"do": "city"}                              the city from above, and where its villains are
//! {"do": "meet", "who": 2}                    to another player, wherever that one is
//! {"do": "maps"}                              every other map of the game
//! {"do": "map", "map": "GOTHAM/MGOT101/MGOT101"}   go to one of them
//! {"do": "goto", "spot": "name"}               a spot saved with {"do": "save", "spot": "name"}; "forget" drops it
//! {"do": "god" | "power" | "cooldowns", "on": true}
//! {"do": "heal"}
//! {"do": "level", "to": 12}
//! {"do": "weapon", "id": 1479215}             another weapon in the hero's hands
//! {"do": "hero-power", "id": 2666}            another power
//! {"do": "movement", "id": 2562530}           another way to get around
//! {"do": "swim", "in": true, "wet": true}     under water the hero swims, whatever its way to get around is; false: out again
//! {"do": "sea"}                               the water of this city: where, how high, and how far it is to land from there
//! {"do": "style", "name": "Sinestro"}         animations for that; no name: the usual ones
//! {"do": "surf"}                              onto the silver surfboard, or off it: back to the way before
//! {"do": "web"}                               swings on webs, or no longer: back to the way before
//! {"do": "web-swing", "which": 0, "top": [x, y, z], "wall": true}   the hero swings there now; "web-free": the hand let go; "web-air": it flies on;
//!                                             "web-hang", "top"; "web-lands", "hard", "runs"; "web-ends"; "web-wall": it is on a wall; "web-crawl", "to": 0 to 7 (up, and on
//!                                             around to the right) or null; "web-vault": over the edge;
//!                                             "web-at", "t", "at", "yaw", "over": where it was when, for the others
//! {"do": "stance", "part": "stand", "name": "Goon"}   how to stand, or "walk": how to walk and run; no name: as usual
//! {"do": "stance", "part": "hover", "name": "Black Adam"}   how to hang in the air, or "landing": how to come down from flying
//! {"do": "move-over", "move": 732481}         the layer: the hero let go of what it held, a block for one
//! {"do": "role", "name": "Sit"}              one of the moves for playing a role (or "place"), until "role-stop"
//! {"do": "patrol", "on": true}               crimes to stop (patrol.rs); "arrest": whoever lies before the hero
//! {"do": "citizens", "on": true}             people on the street (citizens.rs)
//! {"do": "shine", "colour": 3, "aura": true}  the colour of what the hero shoots, and an aura around it (shots.rs); "shot", "which": 0: one to look at
//! {"do": "bosses", "on": true}               the villains out in the open (bosses.rs); "boss-track", "name": always marked, or none
//! {"do": "smash", "at": [x, y, z], "speed": [x, y, z]}    the hero flew into something at full speed: `life.pierce` says whether through
//! {"do": "ram-grabs", "who": 7, "at": [x, y, z], "speed": [x, y, z]}   the hero flew into an enemy; "ram-goes", "ram-flies": it is there now; "ram-drags", "ram-throws", "ram-walls", "ram-slams", "ram-lands"
//! {"do": "crash", "speed": 60}               the hero dived into the ground so fast
//! {"do": "grab", "who": 2, "how": "lift"}    takes hold of a friend (social.rs: "lift", "arms", "collar", "ride"); "throw", "way": radians, "far": true;
//!                                              "slam", "put-down"; and whoever is held: "break-free"; "closed", "on": nobody may
//! {"do": "give", "who": 2, "cash": 100}      hands cash to a friend; "say", "kind": "say" | "me" | "do" | "roll", "text": over the hero's head
//! {"do": "job", "name": "courier"}         work (jobs.rs: "courier", "medic", "race"); "clock-out": no more of it, nor crimes
//! {"do": "sidekick", "name": "Batman"}      somebody comes along; no name: goes home
//! {"do": "guests"}                            people for the place the hero is at
//! {"do": "look-save", "look": "civilian"}    keeps what the hero wears as that look, or as its "suit"; "look-change": into the other one
//! {"do": "seats"}                             where one can sit on this map
//! {"do": "moves"}                             every stance and every animation there is
//! {"do": "play", "place": 12}                 plays one of them once
//! {"do": "jump-charge"}                       the super jump: gathers ("jump-stop" lets go), "jump-free" can move again, and "jump-go" goes off
//! {"do": "screen"}                          whether the game shows the list of heroes, or makes one
//! {"do": "materials"}                       every material there is; "material", "number", "part": puts one on, or none
//! {"do": "wardrobe"}                        everything the hero can wear, for the layer's Wardrobe; what it wears then comes back with "wear-back"
//! {"do": "body", "woman": 1, "build": 0, "size": 2}   another of DCUO's eighteen bodies; "stretch", "wide": 1.2, "high": 0.9: wider and lower (shape.rs)
//! {"do": "wear", "styles": [7], "bare": [16]}  puts styles on and takes off what is at those places; with "suit": true all of it is one suit
//! {"do": "dye", "at": 0, "colour": [200, 20, 30]}   one of the hero's colours; with "place", "part" and "at": which of them a piece has there
//! {"do": "outfit-save", "name": "Night"}      keeps how the hero looks; "outfit" wears that again, "outfit-drop" throws it away
//! {"do": "boost", "on": true}                 the hero boosts, or stops: faster as long as that lasts
//! {"do": "speed", "times": 2}                 how fast it flies, skims or runs with super speed; 1 is DCUO's own
//! {"do": "pace", "dye": {"color": [255, 0, 0], "rainbow": false, "white": 0.4}}
//!                                             only how fast the hero is right now, for what the picture does with it. `dye`: the colour the
//!                                             player gave the hero's power, for the other players' pictures; none: as DCUO made it
//! {"do": "bar", "place": 2, "ability": 475657} puts an ability on the bar; no ability: takes it off
//! {"do": "skills", "all": true}               buys every skill, or takes every point back
//! {"do": "setup-save", "name": "Tank"}        keeps weapon, power, movement, bar and ways to move; "setup" takes it up, "setup-drop" drops it
//! {"do": "spawn", "model": 7, "sort": "enemy", "strength": 1, "count": 3}   puts somebody of the cast before the hero, or "street": one of the city's
//! {"do": "spawn-clear"}                       and sends them all away, but nobody another player brought
//! {"do": "spar", "on": true}                  friends who switched it on as well can be fought
//! {"do": "defend", "on": true}                the allies fight along, and hurt nobody
//! {"do": "cast"}                              everybody one can play as
//! {"do": "play-as", "carrier": "DCHRNPCICOVIL271", "called": "Somebody"}   one of the player's own, and the next time too
//! {"do": "play-as", "model": 7, "look": 0, "own": false}   be one of them, with its own moves or the hero's; no model: oneself
//! {"do": "reload"}                            the same map once more, at the same spot
//! {"do": "scene", "step": 0}                   restart the current scene, or start it from a later step
//! {"do": "normal"}                             everything as it was before the menu first changed this hero
//! ```
use crate::areas::Areas;
use crate::characters::{self, PLACES};
use crate::conn::Conn;
use crate::store::{Location, Pool, Store, BAR};
use crate::traffic::Traffic;
use crate::avatar;
use crate::cast::{self, Guise};
use crate::character::Label;
use crate::powers::Power;
use crate::citizens::Citizens;
use crate::bosses::{self, Bosses};
use crate::patrol::Patrol;
use crate::jobs::Jobs;
use crate::social::Social;
use crate::{arena, clock, creation, duel, heights, hero, looks, might, peers, ram, roles, sea, skills, shots, spells, wardrobe};
use crate::wardrobe::closet;
use serde_json::{json, Map, Value as Json};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

pub const PORT: u16 = 20790;
const SHIP: &[u8] = b"PLAYROOMS/MPYR0334/MPYR0334";
const TOGGLES: [&str; 3] = ["god", "power", "cooldowns"];
/// What a hero wouldn't have done by playing.
const CHANGES: [&str; 9] = ["level", "warp", "map", "goto", "scene", "weapon", "hero-power", "movement", "setup"];
/// A hero's kept ways to play.
const SETUPS: (&str, &str) = ("setup", "(slot INTEGER NOT NULL, name TEXT NOT NULL, kept TEXT NOT NULL, PRIMARY KEY (slot, name))");
const NO_SETUP: &str = "there is no such setup";

/// The scripted stories of the maps, as far as the menu moves around in them.
pub trait Stories {
    /// (the step the hero is at, how many there are) on a map with a story.
    fn progress(&self, map: &[u8]) -> Option<(i64, usize)>;
    /// Starts the story of a map over, or from a later step with everything before it done. Answers with where the
    /// player stood when that step began in the recording; None: the map's own start.
    fn restart(&mut self, map: &[u8], step: i64) -> Result<Option<[f64; 3]>, String>;
    /// Drops what was still waiting to be sent to the game.
    fn clear(&mut self);
    /// Everybody who can be fought where the hero is, but nothing that only stands there and breaks.
    fn foes(&self) -> Vec<crate::scene::Actor> {
        Vec::new()
    }
    /// How many times as large as anybody one of them is.
    fn large(&self, _ordinal: i64) -> f64 {
        1.
    }
}

type Listeners = Arc<Mutex<Vec<TcpStream>>>;

type Pierce = (u32, bool, Option<([f64; 3], [f64; 3])>, f64);

/// Seconds after which the bar is told again.
const BAR_AGAIN: [f64; 3] = [0.8, 2., 4.];

pub struct Menu {
    store: Rc<Store>,
    waiting: Receiver<Map<String, Json>>,
    /// Kept so the channel stays open when no port is: then nothing ever waits.
    _commands: Sender<Map<String, Json>>,
    listeners: Listeners,
    on: [bool; 3],
    /// Who the hero looks like. Never kept: whoever logs in again is itself.
    pub guise: Option<Guise>,
    /// Abilities the layer asked for; the fight does them.
    pub casts: Vec<u32>,
    /// What it looked like before it became a boss.
    before: Option<Guise>,
    /// An animation that starts as soon as the game has its set.
    playing: Option<(f64, u32)>,
    /// The set the hero was given for it, on which visit to a map, and when it goes back to its own ways.
    borrowed: Option<(&'static str, u64, f64)>,
    pace: Pace,
    /// Speeds of the super jump still to come: (when, how many times as fast; none: back to the hero's own).
    jump: Vec<(f64, Option<f32>)>,
    boosts: bool,
    /// How the hero looked when its Wardrobe opened, and whose that was.
    wore: Option<(i64, (Vec<u8>, u32))>,
    /// The move for playing a role the hero is in the middle of, by its place, and when what goes on of it has to start again.
    role: Option<(usize, f64)>,
    patrol: Patrol,
    citizens: Citizens,
    traffic: Traffic,
    /// Where the hero was when the layer last asked for the pace.
    was: Option<[f64; 3]>,
    /// When the game is told the bar once more. After another power it first has to ask what is on it, and then it often still shows the
    /// one before.
    bar_again: Vec<f64>,
    /// When the hero's aura begins again, and which one burns now.
    aura: (f64, u64),
    bosses: Bosses,
    social: Social,
    jobs: Jobs,
    /// What the hero flew into last: which time that is, whether there was a wall, where one is through it, and when.
    pierce: Option<Pierce>,
    /// The last answer to "stuck": its number, where the hero goes on, whether it is put there at once, and when that was.
    past: Option<(u32, Option<[f64; 3]>, bool, f64)>,
    /// Until then what the others hit is still told to the layer.
    shakes: f64,
    /// When the hero came in as one of the player's own characters, until that has gone well for a while.
    came: Option<f64>,
    /// The map the hero was on: a pose does not go along to another.
    visit: u64,
}

/// Answers of their own: the layer knows them by these names, so nothing in the state for the menu may be called that.
#[cfg(test)]
const APART: [&str; 3] = ["pace", "screen", "ground"];

/// How fast the hero is while it gathers (not at all), and after it went off: (seconds, how many times DCUO's speed).
const GATHERS: f32 = 0.;
const UPWARDS: [(f64, Option<f32>); 4] = [(0., Some(7.5)), (0.9, Some(5.)), (1.4, Some(3.)), (2.2, None)];
/// The game's own boost only changes how the hero flies. So many times as fast as it flies without is ours.
const BOOST: f32 = 1.9;

/// How fast the hero is, from where the game says it is.
#[derive(Default)]
pub struct Pace {
    last: Option<(f64, [f64; 3])>,
    speed: f64,
    moving: bool,
}

/// So many squares of the ground each way the small map gets.
const AROUND: i64 = 160;

/// Nobody is that fast: the hero was put somewhere else.
const A_LEAP: f64 = 260.;

impl Pace {
    pub fn at(&mut self, now: f64, at: [f64; 3], moving: bool) {
        self.moving = moving;
        let Some((before, from)) = self.last else {
            self.last = Some((now, at));
            return;
        };
        let passed = now - before;
        // Reports often come two at a time; so short a time says nothing.
        if passed < 0.06 {
            return;
        }
        let far = (0..3).map(|n| (at[n] - from[n]).powi(2)).sum::<f64>().sqrt();
        let speed = far / passed;
        self.speed = if passed > 1. || speed > A_LEAP { 0. } else { self.speed + (speed - self.speed) * 0.6 };
        self.last = Some((now, at));
    }

    /// `jumps`: this hero can jump up into flying, from where it stands. `map`: where it is, for the weather there. `times`: how
    /// many times as fast as DCUO's own it wants to be. `poses`: it is in the middle of a move for playing a role.
    /// `strolls`: how many times as fast as it runs it walks.
    fn said(&self, now: f64, jumps: bool, map: &str, times: f32, poses: bool, strolls: f32) -> Json {
        let fresh = self.last.is_some_and(|last| now - last.0 < 0.6);
        // Who stands still says nothing for a long time, and can jump all the same.
        json!({ "pace": [if fresh { (self.speed * 10.).round() / 10. } else { 0. }, fresh && self.moving, !self.moving && jumps, map, times, poses, strolls] })
    }
}

/// Mera's: what the water does where somebody goes in or comes out.
const SPLASH: &str = "ICOHRO_MERA_COMBAT01.WTR_SPLASH_AOE";
/// Seconds the game gets for making the body anew with another set of animations.
const NEW_BODY: f64 = 2.;
/// How long after an animation the hero keeps the set it is in: often another one of it is next.
const KEEPS: f64 = 12.;

fn bits(place: [f64; 3]) -> [u32; 3] {
    place.map(|value| (value as f32).to_bits())
}

fn floats(place: [u32; 3]) -> [f64; 3] {
    place.map(|bits| f64::from(f32::from_bits(bits)))
}

/// One menu that connected: its lines are commands, and from its first one on it hears every answer.
fn serve(client: TcpStream, commands: Sender<Map<String, Json>>, listeners: Listeners) {
    let Ok(lines) = client.try_clone() else { return };
    let mut listening = false;
    for line in BufReader::new(lines).lines() {
        // Anything else, such as a web page trying its luck, is hung up on.
        let Some(command) = line.ok().and_then(|line| serde_json::from_str::<Map<String, Json>>(&line).ok()) else { break };
        if !listening {
            let (Ok(mut all), Ok(copy)) = (listeners.lock(), client.try_clone()) else { break };
            all.push(copy);
            listening = true;
        }
        // Asked for before there is a hero, when nobody works through the commands yet.
        if command.get("do").and_then(Json::as_str) == Some("screen") {
            if let Some(slot) = command.get("only").and_then(Json::as_i64) {
                crate::login::only(slot);
            }
            // One answer at a time: whoever holds the list writes.
            let Ok(_all) = listeners.lock() else { break };
            if (&client).write_all(format!("{}\n", { let on = crate::login::CHOOSES.load(std::sync::atomic::Ordering::Relaxed); json!({"screen": on, "roster": if on { crate::login::ROSTER.lock().map(|all| all.clone()).unwrap_or_default() } else { Vec::new() }}) }).as_bytes()).is_err() {
                break;
            }
            continue;
        }
        if commands.send(command).is_err() {
            break;
        }
    }
    let _ = client.shutdown(std::net::Shutdown::Both);
}

/// What a map is called, for people.
fn title(areas: &Areas, map: &str) -> String {
    PLACES.iter().find(|place| place.2 == map).map_or_else(|| areas.title(map.as_bytes()).unwrap_or("another place"), |place| place.1).to_owned()
}

impl Menu {
    pub fn new(store: Rc<Store>) -> Self {
        store.tables(&[("dev_spot", "(name TEXT PRIMARY KEY, map BLOB NOT NULL, x REAL, y REAL, z REAL, fx REAL, fy REAL, fz REAL)"), SETUPS, ("guise_kept", "(slot INTEGER PRIMARY KEY, carrier TEXT NOT NULL, called TEXT NOT NULL, tries INTEGER NOT NULL DEFAULT 0)")]);
        let (commands, waiting) = channel();
        let (patrol, bosses) = (Patrol::new(store.clone()), Bosses::new(store.clone()));
        let citizens = Citizens::new(store.clone());
        let (social, jobs) = (Social::new(store.clone()), Jobs::new(store.clone()));
        Self { patrol, bosses, social, jobs, citizens, traffic: Traffic::default(), was: None, bar_again: Vec::new(), aura: (0., 0), pierce: None, past: None, shakes: 0., came: None, visit: 0, store, waiting, _commands: commands, listeners: Listeners::default(), on: [false; 3], guise: None, casts: Vec::new(), before: None, playing: None, borrowed: None, pace: Pace::default(), jump: Vec::new(), boosts: false, role: None, wore: None }
    }

    /// The one of the player's own characters this hero is for good: its file, and what it is called.
    fn kept(&self) -> Option<(String, String)> {
        self.store.one::<(String, String)>("SELECT carrier,called FROM guise_kept WHERE slot=?", [self.store.slot()])
    }

    /// Who the hero is when it comes in. A look the game twice did not stay up with is not tried again.
    pub fn comes_as(&mut self) -> Option<Guise> {
        self.store.run("DELETE FROM guise_kept WHERE slot=? AND tries>=2", [self.store.slot()]);
        let guise = cast::guise(cast::carried_by(&self.kept()?.0)?, 0, None);
        self.store.run("UPDATE guise_kept SET tries=tries+1 WHERE slot=?", [self.store.slot()]);
        self.came = Some(clock::now());
        guise
    }

    fn playing_as(&self) -> Option<Json> {
        let mut said = self.guise?.state();
        if let Some((carrier, called)) = self.kept() {
            (said["carrier"], said["name"]) = (json!(carrier), json!(called));
        }
        Some(said)
    }

    /// Opens the port. Without this the menu has nobody to listen to.
    pub fn open(&mut self) -> std::io::Result<()> {
        let server = TcpListener::bind((crate::up::here().as_str(), PORT))?;
        let (commands, listeners) = (self._commands.clone(), self.listeners.clone());
        std::thread::spawn(move || {
            for client in server.incoming().flatten() {
                let (commands, listeners) = (commands.clone(), listeners.clone());
                std::thread::spawn(move || serve(client, commands, listeners));
            }
        });
        Ok(())
    }

    fn answer(&self, reply: &Json) {
        let Ok(mut listeners) = self.listeners.lock() else { return };
        let line = format!("{reply}\n");
        listeners.retain_mut(|client| client.write_all(line.as_bytes()).is_ok());
    }

    /// The game said where its hero is.
    pub fn hero_at(&mut self, at: [u32; 3], moving: bool) {
        self.pace.at(clock::now(), floats(at), moving);
    }

    /// Runs what is waiting and keeps the switches up. Returns messages for the player.
    pub fn tick(&mut self, conn: &mut Conn, areas: &Areas, stories: &mut dyn Stories) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        looks::take().iter().for_each(|line| self.answer(line));
        while let Ok(command) = self.waiting.try_recv() {
            // What is around the hero, for the small map.
            if command.get("do").and_then(Json::as_str) == Some("ground") {
                if let Some(location) = conn.location.as_ref() {
                    let map = String::from_utf8_lossy(&location.map).into_owned();
                    if let Some(city) = heights::of(&map.to_uppercase()) {
                        let mut said = city.around(floats(location.at), AROUND);
                        said["map"] = json!(map);
                        self.answer(&json!({ "ground": said }));
                    }
                }
                continue;
            }
            // The water around the city, asked for once.
            if command.get("do").and_then(Json::as_str) == Some("sea") {
                let map = conn.location.as_ref().map(|location| String::from_utf8_lossy(&location.map).to_uppercase()).unwrap_or_default();
                self.answer(&json!({ "sea": heights::of(&map).map(|city| sea::said(&map, city)) }));
                continue;
            }
            // Asked for ten times a second, so nothing else is worked out for it.
            if command.get("do").and_then(Json::as_str) == Some("pace") {
                if let Some(on) = command.get("on").and_then(Json::as_array) {
                    self.bosses.footing(on.first() == Some(&json!(true)), on.get(1) != Some(&json!(false)));
                }
                arena::SHOWN.store(command.get("vfx").and_then(Json::as_bool).unwrap_or(false), std::sync::atomic::Ordering::Relaxed);
                let jumps = conn.hero_sent && self.guise.is_none_or(|guise| guise.is_person() && !guise.own) && self.store.choices().is_some_and(|choices| choices.movement == avatar::FLIGHT);
                let map = conn.location.as_ref().map(|location| String::from_utf8_lossy(&location.map).into_owned()).unwrap_or_default();
                let mut said = self.pace.said(clock::now(), jumps, &map, avatar::pace(&self.store), self.role.is_some(), avatar::ways(&self.store).strolls());
                ram::goes(self.pace.speed);
                if let Some(at) = conn.location.as_ref().filter(|_| conn.hero_sent && self.pace.moving).map(|location| floats(location.at)) {
                    said["ram"] = ram::near(&self.store, at, self.pace.speed, &stories.foes(), |ordinal| stories.large(ordinal), heights::of(&map));
                }
                said["swims"] = json!(avatar::swims(None));
                duel::fights(command.get("duel").and_then(Json::as_i64));
                if let Some(at) = conn.location.as_ref().filter(|_| conn.hero_sent && command.get("flies") == Some(&json!(true))).map(|location| floats(location.at)) {
                    said["duel"] = duel::near(&self.store, self.guise.as_ref(), at, &stories.foes());
                }
                if let Some(at) = conn.location.as_ref().filter(|_| conn.hero_sent && self.citizens.wanted()).map(|location| location.at) {
                    self.traffic.tick(clock::now(), &map, floats(at), self.bosses.fights_at(floats(at)), &self.citizens.on_the_road());
                    said["cars"] = self.traffic.said();
                }
                // Whoever is hit by the hero, slower than a ram, or by a car.
                let was = std::mem::take(&mut self.was);
                if let Some(at) = conn.location.as_ref().filter(|_| conn.hero_sent && self.store.vitals().current > 0).map(|location| floats(location.at)) {
                    self.was = Some(at);
                    let fast = self.pace.speed;
                    let mut all = self.traffic.flies();
                    if let Some(from) = was.filter(|from| self.pace.moving && (ram::BUMPING.0..ram::BUMPING.1).contains(&fast) && !ram::is_busy() && (0..3).all(|n| (from[n] - at[n]).abs() < 12.)) {
                        all.push(ram::Goes { from, to: at, wide: 1.3, fast });
                    }
                    // The people of the street fly off at any speed above that.
                    let mut street = self.traffic.flies();
                    street.extend(was.filter(|from| self.pace.moving && fast > ram::BUMPING.0 && (0..3).all(|n| (from[n] - at[n]).abs() < 60.)).map(|from| ram::Goes { from, to: at, wide: 1.5, fast }));
                    self.citizens.hit(street);
                    if !all.is_empty() {
                        if let Some(met) = ram::bumps(&self.store, &stories.foes(), &all, |ordinal| stories.large(ordinal)) {
                            peers::blow(Some(met), 2.2, false);
                        }
                    }
                }
                ram::flies_on(&self.store, || stories.foes(), heights::of(&map.to_uppercase()));
                let past = self.past.filter(|past| clock::now() - past.3 < 1.5);
                if let Some(ordinal) = ram::holds(&self.store) {
                    said["held"] = json!(ordinal);
                }
                let swings = conn.hero_sent && avatar::swings(&self.store);
                said["web"] = json!(swings);
                if let Some(lay) = ram::lay(heights::of(&map), conn.location.as_ref().filter(|_| swings).map(|location| floats(location.at))) {
                    said["lay"] = lay;
                }
                let bosses = self.bosses.said(conn);
                // What is said of a boss is for all who are there. The rest is this hero's own business.
                let of_the_boss = bosses.as_ref().and_then(|bosses| bosses.1.clone());
                let pierce = self.pierce.as_ref().filter(|pierce| clock::now() - pierce.3 < 2.);
                if pierce.is_some() || past.is_some() || clock::now() < self.shakes || !self.patrol.is_quiet() || bosses.as_ref().is_some_and(|bosses| !bosses.0.is_empty() || bosses.1.is_some()) {
                    said["life"] = self.patrol.said(conn);
                    let (bosses, note) = bosses.unwrap_or_default();
                    said["life"]["bosses"] = json!(bosses);
                    said["life"]["past"] = json!(past.map(|past| (past.0, past.1, past.2)));
                    said["life"]["pierce"] = json!(pierce.map(|pierce| (pierce.0, pierce.1, pierce.2)));
                    said["life"]["thuds"] = json!(self.bosses.thuds());
                    said["life"]["danger"] = json!(self.bosses.danger());
                    said["life"]["toss"] = json!(self.bosses.toss());
                    (said["life"]["blows"], said["life"]["burns"]) = self.bosses.scene(conn);
                    said["life"]["banner"] = json!(self.bosses.banner());
                    said["life"]["storm"] = json!(self.bosses.storms());
                    let (doom, city) = self.bosses.doom(conn).unwrap_or_default();
                    (said["life"]["doom"], said["life"]["city"]) = (doom, city);
                    // What is said of the hero itself comes first.
                    if let Some(note) = note.filter(|_| said["life"]["note"].as_str().is_none_or(|note| !note.starts_with("MIGHT"))) {
                        said["life"]["note"] = json!(note);
                    }
                }
                let (mut shot, mut gone) = (shots::mine(), shots::rests());
                if peers::is_open() {
                    shot.extend(peers::shots(&map));
                    gone.extend(peers::gone(&map));
                    said["looks"] = json!(peers::looks(&map));
                    said["webs"] = json!(peers::webs(&map));
                    said["tracks"] = json!(peers::tracks(&map));
                    for id in peers::taken() {
                        crate::props::does(&self.store, json!({"do": "scene-gone", "who": 0, "id": id}).as_object().expect("an object"), &map);
                    }
                    crate::props::told(&self.store, &map, command.get("scene"), &mut said);
                    if command.get("edits") == Some(&json!(true)) {
                        said["people"] = json!(arena::people(&self.store));
                    }
                    peers::fights(command.get("fights") == Some(&json!(true)));
                    said["calm"] = json!(peers::others().iter().filter(|other| other.map == map && !other.fights).map(|other| other.who).collect::<Vec<_>>());
                    peers::follows(command.get("follows").and_then(|whom| serde_json::from_value(whom.clone()).ok()).unwrap_or_default());
                }
                if conn.hero_sent {
                    let (health, power, charge, might, purse) = (self.store.vitals(), self.store.power(), self.store.supercharge(), might::now(&self.store), self.patrol.purse());
                    said["me"] = json!({"name": String::from_utf8_lossy(&self.store.character(2).name), "health": [health.current, health.maximum], "power": [power.current, power.maximum], "charge": charge.0 as f64 / charge.1.max(1) as f64, "might": might.0, "grows": might.1, "cash": purse.0, "rank": purse.1, "place": title(areas, &map), "bar": crate::bar::said(&self.store), "casts": crate::bar::casts(&self.store)});
                }
                said["work"] = self.jobs.said();
                said["time"] = crate::daytime::said(&self.store);
                said["form"] = self.bosses.form_said();
                if let Some(mine) = peers::mine() {
                    said["social"] = self.social.said(&mine, &peers::others());
                }
                (said["shots"], said["gone"], said["you"]) = (json!(shot), json!(gone), json!(peers::who()));
                if let Some(map) = conn.location.as_ref().map(|location| location.map.clone()).filter(|_| peers::is_open()) {
                    const LED: [&str; 7] = ["bosses", "danger", "banner", "storm", "doom", "city", "burns"];
                    if let Some(theirs) = peers::boss(&map) {
                        // Somebody else leads the bosses here: they are shown as that one's layer shows them.
                        if theirs.is_object() {
                            if !said["life"].is_object() {
                                said["life"] = self.patrol.said(conn);
                                said["life"]["thuds"] = json!(self.bosses.thuds());
                                said["life"]["toss"] = json!(self.bosses.toss());
                                said["life"]["blows"] = self.bosses.scene(conn).0;
                            }
                            if let Some(song) = theirs["doom"][4].as_u64() {
                                self.bosses.heard(song as u8);
                            }
                            for name in LED {
                                said["life"][name] = theirs[name].clone();
                            }
                            if !theirs["note"].is_null() {
                                said["life"]["note"] = theirs["note"].clone();
                            }
                        }
                    } else {
                        let led = LED.into_iter().map(|name| (name.to_owned(), said["life"][name].clone())).chain([("note".to_owned(), json!(of_the_boss))]).collect::<Map<_, _>>();
                        peers::leads_with(if said["life"].is_object() { Json::Object(led) } else { Json::Null }, self.bosses.thuds());
                    }
                    let map = String::from_utf8_lossy(&map).into_owned();
                    let power = self.store.choices().map_or(0, |choices| choices.power);
                    peers::dyed(command.get("dye").and_then(|dye| serde_json::from_value(dye.clone()).ok()), command.get("aura").and_then(|aura| serde_json::from_value(aura.clone()).ok()), creation::all_powers().find(|one| one.0 == power).map_or("", |one| one.1));
                    peers::shaped(crate::shape::stretch(&self.store));
                    said["dyes"] = json!(peers::dyes(&map));
                    said["wrecks"] = crate::wrecks::said(&map);
                    said["doors"] = json!(peers::doors(&map));
                    said["others"] = json!(peers::others().iter().map(|other| json!([other.who, other.name, other.at, other.boosts, other.health, (other.map != map).then(|| title(areas, &other.map))])).collect::<Vec<_>>());
                }
                self.answer(&said);
                continue;
            }
            if self.rams(conn, &command, stories) || self.webs(conn, &command) || self.lets_go(&command) || crate::props::does(&self.store, &command, &conn.location.as_ref().map_or(String::new(), |here| String::from_utf8_lossy(&here.map).into_owned())) {
                continue;
            }
            let error = match self.run(conn, &command, areas, stories) {
                Ok(messages) => {
                    out.extend(messages);
                    Json::Null
                }
                Err(why) => {
                    eprintln!("    dev menu: {:?} refused: {why}", command.get("do"));
                    json!(why)
                }
            };
            let mut state = self.state(conn, stories, areas);
            if command.get("do").and_then(Json::as_str) == Some("maps") {
                state.insert("maps".into(), json!(areas.maps));
            }
            state.insert("error".into(), error);
            if command.get("do").and_then(Json::as_str) == Some("seats") {
                let here = conn.location.as_ref().map(|location| String::from_utf8_lossy(&location.map).to_uppercase()).unwrap_or_default();
                state.insert("seats".into(), json!(roles::SEATS.get(&here).into_iter().flatten().map(|seat| &seat[..6]).collect::<Vec<_>>()));
            }
            if command.get("do").and_then(Json::as_str) == Some("materials") {
                state.insert("materials".into(), json!(wardrobe::materials()));
            }
            if command.get("do").and_then(Json::as_str) == Some("wardrobe") {
                state.insert("closet".into(), closet::everything(&self.store));
            }
            if conn.hero_sent && command.get("do").and_then(Json::as_str).is_some_and(|what| ["wardrobe", "wear", "dye", "outfit", "wear-back", "outfit-save", "outfit-drop"].contains(&what)) || command.get("look") == Some(&json!(true)) {
                state.insert("look".into(), closet::now(&self.store));
            }
            state.insert("made_of".into(), if conn.hero_sent { wardrobe::made_of_now(&self.store) } else { Json::Null });
            if command.get("do").and_then(Json::as_str) == Some("city") {
                let here = conn.location.as_ref().map(|location| String::from_utf8_lossy(&location.map).into_owned()).unwrap_or_default();
                state.insert("city".into(), json!({"map": here, "picture": heights::of(&here.to_uppercase()).map(heights::City::picture), "bosses": self.bosses.out_there()}));
            }
            if command.get("do").and_then(Json::as_str) == Some("cast") {
                state.insert("cast".into(), cast::list());
                state.insert("street".into(), json!(arena::street()));
            }
            if command.get("do").and_then(Json::as_str) == Some("moves") {
                let all = &avatar::STANCES;
                let roles: Vec<Json> = roles::ROLES.moves.iter().map(|(group, moves)| json!([group, moves.iter().map(|one| json!([one.name, one.on.is_some()])).collect::<Vec<_>>()])).collect();
                let named = |picks: &[avatar::Pick]| picks.iter().map(|pick| pick.name.clone()).collect::<Vec<_>>();
                let groups: Vec<Json> = all.moves.iter().map(|(group, moves)| json!([group, moves.iter().map(|one| &one.1).collect::<Vec<_>>()])).collect();
                state.insert("moves".into(), json!({"stances": all.stances.iter().map(|one| json!([one.name, !one.idle.is_empty(), one.walk || one.run])).collect::<Vec<_>>(), "groups": groups, "roles": roles, "hovers": named(&roles::ROLES.hovers), "landings": named(&roles::ROLES.landings), "gaits": named(&roles::ROLES.gaits)}));
            }
            self.answer(&Json::Object(state));
        }
        if let Some((_, ability)) = self.playing.take_if(|playing| clock::now() >= playing.0) {
            self.store.run("INSERT INTO tutorial_cast(slot,created,ability,actor,x,y,z,primary_asset,secondary_asset) VALUES (?,?,?,-1,0,0,0,?,?)", (self.store.slot(), clock::now(), ability, Vec::<u8>::new(), Vec::<u8>::new()));
        }
        while self.jump.first().is_some_and(|step| clock::now() >= step.0) {
            let (ways, record) = (avatar::ways(&self.store), self.store.character(2));
            out.push(match self.jump.remove(0).1 {
                Some(pace) if pace <= 0. => avatar::hold_still(&record),
                pace => avatar::take_pace(&record, &avatar::Ways { pace: pace.unwrap_or(if self.boosts { ways.pace * BOOST } else { ways.pace }), ..ways }),
            });
        }
        if let Some((_, visit, _)) = self.borrowed.take_if(|borrowed| clock::now() >= borrowed.2) {
            // A set brings its own way to stand and run along. On another map the hero has its own ways already.
            if visit == conn.visit && conn.hero_sent {
                out.push(self.body(&avatar::ways(&self.store)));
            }
        }
        if conn.hero_sent && self.came.take_if(|came| clock::now() - *came > 25.).is_some() {
            self.store.run("UPDATE guise_kept SET tries=0 WHERE slot=?", [self.store.slot()]);
        }
        if std::mem::replace(&mut self.visit, conn.visit) != conn.visit {
            self.role = None;
        }
        if let Some(map) = conn.location.as_ref().map(|location| location.map.clone()) {
            for (at, reach, fire) in peers::blows(&map) {
                (self.shakes, _) = (clock::now() + 3., self.bosses.blow(at, reach, fire));
            }
        }
        out.extend(self.patrol.tick(conn));
        let won = self.bosses.tick(conn, f64::from(self.pace.speed));
        if self.bosses.is_over() {
            self.is_itself();
            out.push(self.body(&avatar::ways(&self.store)));
            out.extend(hero::abilities(&self.store, conn, self.guise.as_ref()));
            if let Some(place) = roles::place("knocked") {
                self.role(place);
            }
        }
        let fight = conn.location.as_ref().and_then(|location| self.bosses.fights_at(location.at.map(|bits| f64::from(f32::from_bits(bits)))));
        let told = self.bar_again.len();
        self.bar_again.retain(|at| clock::now() < *at);
        if self.bar_again.len() < told && conn.hero_sent {
            out.extend(hero::abilities(&self.store, conn, self.guise.as_ref()));
        }
        shots::burns(&self.store, conn.location.as_ref().filter(|_| conn.hero_sent).map(|location| floats(location.at)), &mut self.aura);
        self.citizens.tick(conn, fight);
        if won.thrown {
            // The layer has to hear of it, also where nothing else goes on.
            self.shakes = clock::now() + 12.;
            if let Some(place) = roles::place("thrown") {
                self.role(place);
            }
        }
        if won.knocked {
            if let Some(place) = roles::place("knocked") {
                self.role(place);
            }
        }
        if won.looted > 0. {
            out.extend(self.patrol.lose(won.looted));
        }
        if won.cash > 0 {
            out.extend(self.patrol.pay(won.cash));
            self.patrol.grow(won.might);
        }
        match roles::held() {
            // The game has begun it already. The same button once more ends it.
            Some(Some(place)) if self.role.is_some_and(|role| role.0 == place) => self.role_over(),
            Some(Some(place)) => self.role = roles::role(place).and_then(|role| Some((place, clock::now() + role.on.and(role.first.or(role.on))?.1))),
            Some(None) => self.role = None,
            None => {}
        }
        if let Some(mine) = peers::mine().filter(|_| conn.hero_sent) {
            let then = self.social.tick(&mine, &peers::others(), f64::from(self.pace.speed));
            if let Some(place) = then.pose.and_then(roles::place) {
                self.role = None;
                self.role(place);
            } else if then.over && !won.thrown {
                self.role_over();
            }
            if then.cash > 0 {
                out.extend(self.patrol.moves(then.cash));
            }
        }
        let paid = self.jobs.tick(conn);
        if let Some(place) = paid.pose.and_then(roles::place) {
            self.role(place);
        }
        if paid.cash > 0 {
            out.extend(self.patrol.pay(paid.cash));
            self.patrol.grow(paid.might);
        }
        self.role_goes_on();
        if self.on[0] {
            self.heal();
        }
        if self.on[1] {
            self.fill();
        }
        if self.on[2] {
            self.store.run("DELETE FROM ability_cooldown WHERE slot=?", [self.store.slot()]);
        }
        out
    }

    /// What the layer says of a ram (`ram`): it is told so often that nothing else is worked out for it. False: it is something else.
    fn rams(&mut self, conn: &Conn, command: &Map<String, Json>, stories: &dyn Stories) -> bool {
        let what = command.get("do").and_then(Json::as_str).unwrap_or_default();
        if !what.starts_with("ram-") {
            return false;
        }
        let three = |name: &str| -> Option<[f64; 3]> { command.get(name)?.as_array()?.iter().map(Json::as_f64).collect::<Option<Vec<_>>>()?.try_into().ok() };
        let (who, at) = (command.get("who").and_then(Json::as_i64).unwrap_or(-1), three("at"));
        // Whoever a beaten hero lets go still comes down.
        if !conn.hero_sent || self.store.vitals().current <= 0 && !matches!(what, "ram-flies" | "ram-lands") {
            return true;
        }
        match (what, at, three("speed")) {
            ("ram-grabs", Some(at), Some(speed)) => ram::grabs(&self.store, &stories.foes(), who, at, speed),
            ("ram-goes", Some(at), Some(speed)) => ram::goes_on(&self.store, || stories.foes(), who, at, speed),
            ("ram-flies", Some(at), Some(speed)) => ram::carry(who, at, speed),
            ("ram-throws", Some(at), Some(speed)) => ram::throws(&self.store, &stories.foes(), who, at, speed),
            ("ram-drags", Some(at), Some(speed)) => ram::drags(&self.store, &stories.foes(), who, at, speed, speed.iter().map(|part| part * part).sum::<f64>().sqrt()),
            ("ram-lands", Some(at), _) => ram::lands(&self.store, &stories.foes(), who, at),
            ("ram-slams" | "ram-walls", Some(at), Some(speed)) => {
                let fast = speed.iter().map(|part| part * part).sum::<f64>().sqrt();
                let reach = (5. + fast / 14.).min(15.);
                ram::slams(&self.store, &stories.foes(), who, at, fast, reach, what == "ram-walls");
                peers::blow(Some(at), reach, fast > 90.);
            }
            _ => {}
        }
        true
    }

    /// The hero is done with a move: one that goes on for as long as its button is held, like a block, would never end for the others.
    fn lets_go(&mut self, command: &Map<String, Json>) -> bool {
        if command.get("do").and_then(Json::as_str) != Some("move-over") {
            return false;
        }
        let number = command.get("move").and_then(Json::as_u64).and_then(|number| u32::try_from(number).ok());
        if number.is_some_and(peers::lets_go) {
            let ends = roles::place("ends").and_then(roles::role).and_then(|role| roles::played(role.first?.0));
            if let Some(shown) = ends.and_then(|ends| crate::entity_report::plays(self.store.character(2).key(), crate::entity::NOBODY, ends.0)) {
                peers::cast(&[crate::entity::frame(&[shown])]);
            }
        }
        true
    }

    /// What the layer says of a hero on webs (`swing` there). Everybody sees its moves, and the line. False: it is something else.
    fn webs(&mut self, conn: &Conn, command: &Map<String, Json>) -> bool {
        let Some(what) = command.get("do").and_then(Json::as_str).and_then(|what| what.strip_prefix("web-")) else { return false };
        if !conn.hero_sent {
            return true;
        }
        if what == "at" {
            let number = |name: &str| command.get(name).and_then(Json::as_f64).unwrap_or(0.);
            if let Some(at) = command.get("at").and_then(|at| serde_json::from_value::<[f64; 3]>(at.clone()).ok()) {
                peers::track((number("t"), at, number("yaw")), command.get("over") == Some(&json!(true)));
            }
            return true;
        }
        let top = command.get("top").and_then(|top| serde_json::from_value::<[f64; 3]>(top.clone()).ok());
        let is = |name: &str| command.get(name) == Some(&json!(true));
        let which = command.get("which").and_then(Json::as_u64).unwrap_or(0).min(3);
        // Who arrived with a grappling hook hangs on the same rope.
        let rope = (what == "hook-hang").then(peers::own_web).flatten();
        peers::web(match what {
            "hook-hang" => rope,
            "hook" => top.map(|top| (2, top, true, false)),
            "swing" => top.map(|top| ((which % 2) as u8, top, is("wall"), false)),
            "hang" => top.map(|top| (1, top, false, true)),
            _ => None,
        });
        let plays = match what {
            "swing" => ["web-1", "web-2", "web-3", "web-4"][which as usize],
            "hang" => "web-hang",
            "air" => "web-air",
            "lands" if is("hard") => "web-lands",
            "lands" if is("runs") => "web-rolls",
            "lands" => "ends",
            "wall" => "web-wall",
            "crawl" => match command.get("to").and_then(Json::as_u64) {
                Some(to) => ["web-way-0", "web-way-1", "web-way-2", "web-way-3", "web-way-4", "web-way-5", "web-way-6", "web-way-7"][to.min(7) as usize],
                None => "web-clings",
            },
            "vault" | "hook-over" => "web-vault",
            "hook" => ["hook-low", "hook-mid", "hook-high"][which.min(2) as usize],
            "hook-hang" => "hook-hang",
            _ => "",
        };
        if what == "lands" && is("hard") {
            peers::blow(None, 4., false);
        }
        match roles::place(plays) {
            Some(place) => self.role(place),
            None if what == "ends" => self.role = None,
            None => {}
        }
        true
    }

    /// The super jump: the hero holds still on the ground and gathers, then flies and shoots up, slower and slower, until it has its own speed again.
    fn jump(&mut self, conn: &Conn, what: &str) -> Vec<Vec<u8>> {
        if !conn.hero_sent || conn.moving && what == "jump-charge" {
            return Vec::new();
        }
        if what == "jump-free" {
            // It is about to go off: the game needs a moment to take in that nothing holds the hero any more.
            self.jump = vec![(clock::now(), UPWARDS[0].1), (clock::now() + 2.5, None)];
            return Vec::new();
        }
        let (move_, effect) = match what {
            "jump-charge" => ("GLUTTONYMELEECOMBO01", ""),
            // No move: during one the hero can't start to fly. On its way up it has the one of its flying.
            "jump-go" => ("", if arena::cracks().is_some() { "DCFXPOWEAR_GENERIC_01.EARTH_SLAM_IMPACT" } else { "" }),
            _ => ("GLUTTONYMELEECOMBO03", ""),
        };
        let now = clock::now();
        if what == "jump-go" {
            // The ground gives where it pushed off: its own layer shows that by itself, the others' are told.
            peers::blow(None, 4., false);
        }
        if let Some(ability) = spells::plays(move_) {
            self.store.run("INSERT INTO tutorial_cast(slot,created,ability,actor,x,y,z,primary_asset,secondary_asset) VALUES (?,?,?,-1,0,0,0,?,?)", (self.store.slot(), now, ability, Vec::<u8>::new(), Vec::<u8>::new()));
        }
        if !effect.is_empty() {
            spells::shows_on_hero(&self.store, effect, 0.);
        }
        self.jump = match what {
            // Whatever happens to the game in between, the hero gets its speed back.
            "jump-charge" => vec![(now, Some(GATHERS)), (now + 5., None)],
            "jump-go" => UPWARDS.iter().map(|(after, pace)| (now + after, *pace)).collect(),
            _ => vec![(now, None)],
        };
        Vec::new()
    }

    /// Plays a move for playing a role: it goes on until something ends it.
    fn role(&mut self, place: usize) {
        let Some(role) = roles::role(place) else { return };
        // Whoever sits already doesn't sit down again to do something else there.
        let sits = self.role.is_some_and(|now| roles::group(now.0) == "Sitting") && roles::group(place) == "Sitting";
        let begins = if sits { role.on.or(role.first) } else { role.first.or(role.on) };
        if let Some((ability, _)) = begins {
            self.cast(ability);
        }
        self.role = role.on.and(begins).map(|(_, seconds)| (place, clock::now() + seconds));
    }

    /// What goes on starts again before it is over.
    fn role_goes_on(&mut self) {
        let Some((place, _)) = self.role.filter(|role| clock::now() >= role.1) else { return };
        if let Some((ability, seconds)) = roles::role(place).and_then(|role| role.on) {
            self.cast(ability);
            self.role = Some((place, clock::now() + seconds));
        }
    }

    /// Ends it, with the move that belongs to that: whoever sat gets up.
    fn role_over(&mut self) {
        let Some((place, _)) = self.role.take() else { return };
        // One without an end of its own would go on for seconds.
        if let Some((ends, _)) = roles::role(place).and_then(|role| role.last).or_else(|| roles::role(roles::place("ends")?)?.first) {
            self.cast(ends);
        }
    }

    /// The hero plays an animation, and everybody sees it.
    fn cast(&self, ability: u32) {
        self.store.run("INSERT INTO tutorial_cast(slot,created,ability,actor,x,y,z,primary_asset,secondary_asset) VALUES (?,?,?,-1,0,0,0,?,?)", (self.store.slot(), clock::now(), ability, Vec::<u8>::new(), Vec::<u8>::new()));
    }

    /// What can go on the bar: (number, name, whether skill points bought it).
    fn abilities(&self) -> Vec<Json> {
        let bought = skills::taught(&self.store);
        let mut all: Vec<(bool, &str, u32)> = self.store.learned().into_iter().filter_map(|ability| Some((bought.contains(&ability), characters::ability_name(ability)?, ability))).collect();
        all.sort_unstable();
        all.into_iter().map(|(bought, name, ability)| json!([ability, name, bought])).collect()
    }

    /// Tells the game how the hero looks and moves now.
    fn body(&self, ways: &avatar::Ways) -> Vec<u8> {
        avatar::become_somebody(&self.store.character(2), self.store.choices(), self.guise.as_ref(), ways)
    }

    /// No boss any more: it looks as it did before.
    fn is_itself(&mut self) {
        self.bosses.is_itself();
        self.guise = self.before.take();
    }

    fn heal(&self) {
        let now = self.store.vitals();
        if now.current < now.maximum {
            self.store.save_vitals(Pool { current: now.maximum, maximum: now.maximum });
        }
    }

    fn fill(&self) {
        let pool = self.store.power();
        if pool.current < pool.maximum {
            self.store.save_power(Pool { current: pool.maximum, maximum: pool.maximum });
        }
    }

    fn run(&mut self, conn: &mut Conn, command: &Map<String, Json>, areas: &Areas, stories: &mut dyn Stories) -> Result<Vec<Vec<u8>>, String> {
        let what = command.get("do").and_then(Json::as_str).unwrap_or_default();
        if matches!(what, "state" | "cast" | "moves" | "maps" | "seats" | "city") {
            return Ok(Vec::new());
        }
        if what == "wardrobe" {
            self.wore = Some((self.store.slot(), closet::look(&self.store)));
            return Ok(Vec::new());
        }
        eprintln!("    dev menu: {}", Json::Object(command.clone()));
        let (store, slot) = (self.store.clone(), self.store.slot());
        if CHANGES.contains(&what) && !characters::is_testing(&store, slot) {
            if let Some(location) = &conn.location {
                store.save_location(location);
            }
            characters::remember(&store, slot);
        }
        if matches!(what, "stance" | "style" | "play-as" | "movement" | "surf" | "web") {
            // The hero gets its own ways back with these.
            self.borrowed = None;
        }
        let text = |name: &str| command.get(name).and_then(Json::as_str).ok_or(format!("the command needs \"{name}\""));
        if let Some(switch) = TOGGLES.iter().position(|toggle| *toggle == what) {
            self.on[switch] = command.get("on").and_then(Json::as_bool).ok_or("the command needs \"on\"")?;
            return Ok(Vec::new());
        }
        match what {
            "heal" => {
                self.heal();
                let pool = store.power();
                store.save_power(Pool { current: pool.maximum, maximum: pool.maximum });
            }
            "level" => {
                let level = command.get("to").and_then(Json::as_u64).filter(|level| (1..=30).contains(level)).ok_or("levels go from 1 to 30")?;
                store.set_level(level as u32).map_err(|why| format!("{why:?}"))?;
                return Ok(self.show_level(conn));
            }
            "warp" => {
                let place = PLACES.iter().find(|place| Some(place.0) == command.get("place").and_then(Json::as_str)).ok_or("there is no such place")?;
                let spot = place.3.map(|(at, facing)| {
                    let length = facing[0].hypot(facing[1]).hypot(facing[2]);
                    Location { map: place.2.as_bytes().to_vec(), at: bits(at), facing: bits(facing.map(|value| value / length)) }
                });
                return self.enter(conn, areas, place.2.as_bytes(), spot);
            }
            "map" => {
                let map = text("map")?;
                areas.title(map.as_bytes()).ok_or("there is no such map")?;
                return self.enter(conn, areas, map.as_bytes(), None);
            }
            "save" => {
                let name: String = text("spot")?.trim().chars().take(40).collect();
                let here = conn.location.as_ref().filter(|_| !name.is_empty()).ok_or("the spot needs a name")?;
                let (at, facing) = (floats(here.at), floats(here.facing));
                store.run("INSERT OR REPLACE INTO dev_spot VALUES (?,?,?,?,?,?,?,?)", (&name, &here.map, at[0], at[1], at[2], facing[0], facing[1], facing[2]));
            }
            "forget" => drop(store.run("DELETE FROM dev_spot WHERE name=?", [text("spot")?])),
            "meet" => {
                let who = command.get("who").and_then(Json::as_u64).ok_or("the command needs \"who\"")?;
                let other = peers::others().into_iter().find(|other| u64::from(other.who) == who && !other.map.is_empty()).ok_or("they are not in the world right now")?;
                // Two steps behind them, looking the same way.
                let long = other.facing[0].hypot(other.facing[1]).max(0.01);
                let facing = [other.facing[0] / long, other.facing[1] / long, 0.];
                let at = [other.at[0] - 2. * facing[0], other.at[1] - 2. * facing[1], other.at[2] + 0.3];
                return self.enter(conn, areas, other.map.as_bytes(), Some(Location { map: other.map.as_bytes().to_vec(), at: bits(at), facing: bits(facing) }));
            }
            "goto" => {
                let row = store.one::<(Vec<u8>, f64, f64, f64, f64, f64, f64)>("SELECT map,x,y,z,fx,fy,fz FROM dev_spot WHERE name=?", [text("spot")?]).ok_or("that spot is gone")?;
                let spot = Location { map: row.0.clone(), at: bits([row.1, row.2, row.3]), facing: bits([row.4, row.5, row.6]) };
                return self.enter(conn, areas, &row.0, Some(spot));
            }
            "weapon" => {
                let id = command.get("id").and_then(Json::as_u64).unwrap_or(0) as u32;
                // One made of other moves runs as one of the game's.
                let borrowed = crate::arms::borrowed().find(|one| one.id == id);
                let (named, id) = (id, borrowed.map_or(id, |one| one.r#as));
                let weapon = creation::weapon(id).ok_or("there is no such weapon")?;
                let mut record = store.character(2);
                let had = avatar::ways(&store).fights;
                let look = wardrobe::take_up(&mut record.appearance, id, borrowed.map_or(0, |one| one.look)).ok_or("that weapon has no model")?;
                if let Some(label) = record.labels.get_mut(2) {
                    *label = Label::new(weapon.name.as_bytes());
                }
                record.idle = weapon.idle;
                store.save_character(&record);
                store.run("UPDATE choices SET weapon=?, weapon_style=? WHERE slot=?", (id, look, slot));
                crate::arms::pick_style(&store, borrowed.map(|_| named));
                let mut out: Vec<Vec<u8>> = store.choices().map(|choices| avatar::take_weapon(&record, choices, self.guise.as_ref())).into_iter().collect();
                // With a borrowed one come its animations, and they go again with it.
                let ways = avatar::ways(&store);
                if ways.fights != had {
                    out.push(avatar::become_somebody(&record, store.choices(), self.guise.as_ref(), &ways));
                }
                out.extend(hero::abilities(&store, conn, self.guise.as_ref()));
                return Ok(out);
            }
            "hero-power" => {
                let id = command.get("id").and_then(Json::as_u64).unwrap_or(0) as u32;
                let (_, name) = creation::all_powers().find(|power| power.0 == id).ok_or("there is no such power")?;
                let mut record = store.character(2);
                if let Some(label) = record.labels.get_mut(1) {
                    *label = Label::new(name.as_bytes());
                }
                record.power = creation::shown(id);
                store.save_character(&record);
                store.run("UPDATE choices SET power=? WHERE slot=?", (id, slot));
                store.new_powers(slot).map_err(|why| format!("{why:?}"))?;
                let mut out: Vec<Vec<u8>> = store.choices().map(|choices| avatar::take_power(&record, choices)).into_iter().collect();
                // With it come the sets its moves are in: without them the hero stood there stiff in the middle of one, and it never ended.
                out.push(avatar::become_somebody(&record, store.choices(), self.guise.as_ref(), &avatar::ways(&store)));
                out.extend(hero::abilities(&store, conn, self.guise.as_ref()));
                self.bar_again = BAR_AGAIN.map(|after| clock::now() + after).to_vec();
                return Ok(out);
            }
            "movement" => {
                let id = command.get("id").and_then(Json::as_u64).unwrap_or(0) as u32;
                let (_, name) = creation::movement().iter().find(|way| way.0 == id).ok_or("there is no such movement")?;
                let mut record = store.character(2);
                if let Some(label) = record.labels.get_mut(3) {
                    *label = Label::new(name.as_bytes());
                }
                store.save_character(&record);
                store.run("UPDATE choices SET movement=? WHERE slot=?", (id, slot));
                let ways = avatar::ways(&store);
                return Ok(vec![avatar::become_somebody(&record, store.choices(), self.guise.as_ref(), &ways), avatar::take_pace(&record, &ways)]);
            }
            // Under water, or out of it again; `wet`: with a splash.
            "swim" => {
                avatar::swims(Some(command.get("in") == Some(&json!(true))));
                if command.get("wet") == Some(&json!(true)) {
                    spells::shows_on_hero(&store, SPLASH, 2.5);
                }
                let (record, ways) = (store.character(2), avatar::ways(&store));
                return Ok(vec![avatar::become_somebody(&record, store.choices(), self.guise.as_ref(), &ways), avatar::take_pace(&record, &ways)]);
            }
            // Onto the board or the webs, or off: back to how the hero got around before.
            "surf" | "web" => {
                let (way, name) = if what == "surf" { (avatar::SKIMMING, avatar::SURFBOARD) } else { (avatar::ACROBATICS, avatar::WEBS) };
                store.tables(&[("before_surfing", "(slot INTEGER PRIMARY KEY, movement INTEGER NOT NULL)")]);
                let now = store.choices().map_or(0, |choices| choices.movement);
                let rides = now == way && avatar::style(&store).is_some_and(|style| style.name == name);
                let id = if rides {
                    store.one::<(u32,)>("SELECT movement FROM before_surfing WHERE slot=?", [slot]).map_or(avatar::FLIGHT, |row| row.0)
                } else {
                    if now != way {
                        store.run("INSERT OR REPLACE INTO before_surfing VALUES (?,?)", (slot, now));
                    }
                    way
                };
                let Json::Object(command) = json!({"do": "movement", "id": id}) else { return Ok(Vec::new()) };
                let said = self.run(conn, &command, areas, stories)?;
                if rides || avatar::style(&store).is_some_and(|style| style.name == name) {
                    return Ok(said);
                }
                let Json::Object(command) = json!({"do": "style", "name": name}) else { return Ok(said) };
                return self.run(conn, &command, areas, stories);
            }
            "jump-charge" | "jump-free" | "jump-go" | "jump-stop" => {
                // Asked for by the game's layer, not by somebody's click: it never counts as an error.
                return Ok(self.jump(conn, what));
            }
            "materials" => {}
            "wear" | "dye" | "outfit" | "wear-back" => {
                let numbers = |name: &str| command.get(name).and_then(Json::as_array).into_iter().flatten().filter_map(Json::as_u64).map(|number| number as u32).collect::<Vec<_>>();
                let number = |name: &str| command.get(name).and_then(Json::as_u64).map(|number| number as usize);
                match what {
                    "wear" if command.get("suit") == Some(&json!(true)) => closet::suit(&store, &numbers("styles"))?,
                    "wear" if command.get("skin") == Some(&json!(true)) => closet::skin(&store, &numbers("styles"))?,
                    "wear" => closet::put_on(&store, &numbers("styles"), &numbers("bare").into_iter().map(|place| place as usize).collect::<Vec<_>>())?,
                    "outfit" => closet::wear_kept(&store, text("name")?)?,
                    "dye" => match (&numbers("colour")[..], number("at"), number("place"), number("part")) {
                        ([r, g, b], Some(at), None, None) => closet::colour(&store, at, [*r, *g, *b].map(|one| one.min(255) as u8))?,
                        ([], Some(at), Some(place), Some(part)) => closet::uses(&store, place, part, at)?,
                        _ => return Err("the command needs \"at\" and \"colour\", or \"place\" and \"part\"".into()),
                    },
                    _ => self.wore.as_ref().filter(|wore| wore.0 == slot).and_then(|wore| closet::look_again(&store, &wore.1)).ok_or("there is nothing to go back to")?,
                }
                // Whoever looks like somebody else sees it when it is itself again, or at once if that one wears the hero's styles.
                return Ok(match &self.guise {
                    None => vec![wardrobe::seen(&store)],
                    Some(guise) if guise.styled => vec![avatar::become_somebody(&store.character(2), store.choices(), Some(guise), &avatar::ways(&store))],
                    Some(_) => Vec::new(),
                });
            }
            "body" => {
                let number = |name: &str| command.get(name).and_then(Json::as_u64).map(|number| number as usize);
                crate::shape::becomes(&store, number("woman"), number("build"), number("size"))?;
                return Ok(vec![avatar::become_somebody(&store.character(2), store.choices(), self.guise.as_ref(), &avatar::ways(&store))]);
            }
            "try-pieces" => {
                let mut record = store.character(2);
                let mut look = record.appearance.clone();
                for one in command.get("pieces").and_then(Json::as_array).into_iter().flatten() {
                    let place = one[0].as_u64().unwrap_or(0) as usize;
                    look.pieces[place] = crate::wardrobe::try_piece(place as i32, one[1].as_str().unwrap_or(""));
                }
                let number = command.get("number").and_then(Json::as_u64).map(|number| number as u32);
                crate::wardrobe::try_material(&mut look, number);
                record.appearance = look;
                return Ok(vec![avatar::become_somebody(&record, store.choices(), None, &avatar::ways(&store))]);
            }
            "stretch" => {
                let part = |name: &str| command.get(name).and_then(Json::as_f64).unwrap_or(1.);
                crate::shape::stretches(&store, [part("wide"), part("high")]);
                return Ok(Vec::new());
            }
            "outfit-save" => closet::keep(&store, text("name")?)?,
            "outfit-drop" => closet::drop_kept(&store, text("name")?),
            "material" => {
                let number = command.get("number").and_then(Json::as_u64).map(|number| number as u32);
                wardrobe::put_material(&store, number, &text("part")?)?;
                // Whoever looks like somebody else sees it when it is itself again, or at once if that one wears the hero's styles.
                return Ok(match &self.guise {
                    None => vec![wardrobe::seen(&store)],
                    Some(guise) if guise.styled => vec![avatar::become_somebody(&store.character(2), store.choices(), Some(guise), &avatar::ways(&store))],
                    Some(_) => Vec::new(),
                });
            }
            "boost" => {
                // Said by the game's layer as well: the hero boosts, or no longer.
                self.boosts = command.get("on").and_then(Json::as_bool).unwrap_or_default();
                peers::boosts(self.boosts);
                if self.jump.is_empty() {
                    self.jump.push((clock::now(), None));
                }
                return Ok(Vec::new());
            }
            "speed" => {
                let times = command.get("times").and_then(Json::as_f64).filter(|times| avatar::PACES.contains(times)).ok_or("a hero can't be that fast")?;
                let _ = avatar::ways(&store);
                store.run("INSERT OR REPLACE INTO travel_pace VALUES (?,?)", (slot, times));
                return Ok(vec![avatar::take_pace(&store.character(2), &avatar::ways(&store))]);
            }
            // Everything about how the hero moves is DCUO's own again.
            "stance-none" => {
                let _ = avatar::ways(&store);
                store.run("DELETE FROM stance WHERE slot=?", [slot]);
                return Ok(vec![avatar::become_somebody(&store.character(2), store.choices(), self.guise.as_ref(), &avatar::ways(&store))]);
            }
            "stance" => {
                let part = text("part")?;
                let name = command.get("name").and_then(Json::as_str);
                let _ = avatar::ways(&store);
                let fits = |stance: &avatar::Stance| Some(stance.name.as_str()) == name && if part == "stand" { !stance.idle.is_empty() } else { stance.walk || stance.run };
                let among = |picks: &[avatar::Pick]| picks.iter().any(|pick| Some(pick.name.as_str()) == name);
                let known = match part {
                    "stand" => avatar::STANCES.stances.iter().any(fits),
                    // No name at all is DCUO's own way to walk; without a row it is this server's.
                    "walk" => name == Some("") || avatar::STANCES.stances.iter().any(fits) || among(&roles::ROLES.gaits),
                    "hover" => among(&roles::ROLES.hovers),
                    "landing" => among(&roles::ROLES.landings),
                    "block" => among(&roles::ROLES.blocks),
                    "eyes" => among(&roles::ROLES.eyes),
                    _ => return Err("there is no such part of how a hero moves".into()),
                };
                if name.is_some() && !known {
                    return Err("there is no such way to do that".into());
                }
                store.run("DELETE FROM stance WHERE slot=? AND part=?", (slot, part));
                if let Some(name) = name {
                    store.run("INSERT INTO stance VALUES (?,?,?)", (slot, part, name));
                }
                return Ok(vec![avatar::become_somebody(&store.character(2), store.choices(), self.guise.as_ref(), &avatar::ways(&store))]);
            }
            "play" => {
                let ability = spells::PLAY + command.get("place").and_then(Json::as_u64).unwrap_or(u64::from(u32::MAX - spells::PLAY)) as u32;
                let animation = spells::played(ability).ok_or("there is no such animation")?;
                let (set, now) = (animation.2.as_str(), clock::now());
                let has_it = set.is_empty() || self.borrowed.is_some_and(|borrowed| borrowed.0 == set && borrowed.1 == conn.visit);
                let starts = if has_it { now } else { now + NEW_BODY };
                self.playing = Some((starts, ability));
                let until = starts + spells::takes(animation) + KEEPS;
                self.borrowed = if set.is_empty() { self.borrowed.map(|borrowed| (borrowed.0, borrowed.1, until)) } else { Some((set, conn.visit, until)) };
                return Ok(if has_it { Vec::new() } else { vec![self.body(&avatar::Ways { playing: set, ..avatar::ways(&store) })] });
            }
            "role" => {
                let place = command.get("place").and_then(Json::as_u64).map(|place| place as usize).or_else(|| roles::place(command.get("name")?.as_str()?));
                let place = place.filter(|place| roles::role(*place).is_some()).ok_or("there is no such move")?;
                self.role(place);
            }
            "role-stop" => {
                // Whoever walks off is up already.
                if command.get("walks").and_then(Json::as_bool).unwrap_or(false) { self.role = None } else { self.role_over() }
            }
            "door" => {
                // Said by the game's layer: the hero opened or shut one, and so it is for everybody.
                let at = command.get("at").and_then(|at| serde_json::from_value::<[f64; 3]>(at.clone()).ok()).ok_or("the command needs \"at\"")?;
                peers::door(at, command.get("open").and_then(Json::as_bool).unwrap_or(true));
            }
            "landed" => {
                // Said by the game's layer: the hero came down from flying.
                if let Some(place) = avatar::ways(&store).landing.and_then(|pick| roles::place(&format!("landing {}", pick.name))) {
                    self.role(place);
                }
            }
            "style" => {
                let name = command.get("name").and_then(Json::as_str);
                if let Some(name) = name {
                    avatar::STYLES.iter().find(|style| style.name == name).ok_or("there is no such style")?;
                }
                avatar::pick_style(&store, name);
                return Ok(vec![avatar::become_somebody(&store.character(2), store.choices(), self.guise.as_ref(), &avatar::ways(&store))]);
            }
            // The player is one of the bosses from now on, or itself again.
            "become" => {
                if self.bosses.is_boss() {
                    self.is_itself();
                }
                if let Some(name) = command.get("name").and_then(Json::as_str) {
                    let model = self.bosses.becomes(name)?;
                    self.before = self.guise;
                    let guise = cast::guise(model, 0, None).ok_or("there is nobody like that")?;
                    self.guise = Some(Guise { boss: bosses::forms::played().map(|played| played.name), ..guise });
                }
                let mut out = vec![avatar::become_somebody(&store.character(2), store.choices(), self.guise.as_ref(), &avatar::ways(&store))];
                out.extend(hero::abilities(&store, conn, self.guise.as_ref()));
                return Ok(out);
            }
            "boss-move" => {
                let here = conn.location.as_ref().ok_or("the hero is nowhere")?;
                let (at, looks) = (floats(here.at), floats(here.facing));
                self.bosses.does(command.get("n").and_then(Json::as_u64).unwrap_or(99) as usize, at, looks[1].atan2(looks[0]))?;
            }
            // An ability that lies where DCUO casts nothing.
            "cast-place" => {
                let place = command.get("n").and_then(Json::as_i64).filter(|place| (BAR as i64..8).contains(place)).ok_or("the game casts that itself")?;
                if !self.bosses.is_boss() {
                    self.casts.extend(store.tray().iter().find(|one| one.0 == place).map(|one| one.1));
                }
            }
            "play-as" => {
                if self.bosses.is_boss() {
                    self.is_itself();
                }
                let number = |name: &str| command.get(name).and_then(Json::as_u64).map(|number| number as usize);
                // The player's own characters are asked for by the file they stand in, and are kept for the next time.
                let carrier = command.get("carrier").and_then(Json::as_str);
                let called = command.get("called").and_then(Json::as_str);
                store.run("DELETE FROM guise_kept WHERE slot=?", [store.slot()]);
                if let Some(carrier) = carrier {
                    store.run("INSERT INTO guise_kept(slot,carrier,called) VALUES (?,?,?)", (store.slot(), carrier, called.unwrap_or(carrier)));
                }
                let model = match carrier {
                    Some(carrier) => Some(cast::carried_by(carrier).ok_or("there is nobody in that file")?),
                    None => number("model"),
                };
                let (styled, plain) = (command.get("styled") == Some(&json!(true)), command.get("plain") == Some(&json!(true)));
                self.guise = match model {
                    Some(model) if styled && !wardrobe::fits(model) => return Err("no hero is built like that, so styles don't fit".into()),
                    Some(model) if plain && wardrobe::skin_of(model).is_empty() => return Err("there is no plain body of that one".into()),
                    Some(model) => Some(Guise { styled, plain: plain && !styled, material: number("material").unwrap_or(0) as u32, ..cast::guise(model, number("look").unwrap_or(0), command.get("own").and_then(Json::as_bool)).ok_or("there is nobody like that")? }),
                    None => None,
                };
                let mut out = vec![avatar::become_somebody(&store.character(2), store.choices(), self.guise.as_ref(), &avatar::ways(&store))];
                out.extend(hero::abilities(&store, conn, self.guise.as_ref()));
                return Ok(out);
            }
            "bar" => {
                let place = command.get("place").and_then(Json::as_u64).filter(|place| *place < BAR as u64).ok_or("the bar has no such place")? as i64;
                let ability = command.get("ability").and_then(Json::as_u64).map(|ability| ability as u32);
                if ability.is_some_and(|ability| !store.learned().contains(&ability)) {
                    return Err("your hero doesn't know that ability".into());
                }
                let bar = store.tray();
                // What was in its place goes where the new one was.
                let (was, from) = (bar.iter().find(|one| one.0 == place).map(|one| one.1), bar.iter().find(|one| Some(one.1) == ability).map(|one| one.0));
                let rest = bar.iter().copied().filter(|one| one.0 != place && Some(one.0) != from);
                store.put_bar(slot, rest.chain(ability.map(|ability| (place, ability))).chain(from.filter(|from| *from != place).zip(was)));
                return Ok(hero::abilities(&store, conn, self.guise.as_ref()));
            }
            "time" => {
                let city = command.get("city").and_then(Json::as_u64).ok_or("which city?")?;
                crate::daytime::change(&store, city as usize, command.get("hour").and_then(Json::as_f64), command.get("stands").and_then(Json::as_bool))?;
            }
            "weather" => crate::daytime::change_weather(&store, command.get("kind").and_then(Json::as_u64).ok_or("which weather?")?.min(255) as u8)?,
            "skills" => {
                if command.get("all").and_then(Json::as_bool).unwrap_or(false) { skills::buy_everything(&store) } else { skills::reset(&store) }
                let own = if Power::named(store.character(2).power_name()) == Power::Rage { avatar::rage_traits(&store.learned()) } else { Vec::new() };
                let mut out = vec![avatar::change(avatar::key(&store.character(2)), skills::PART, skills::part(&skills::ranks(&store, slot), &own))];
                out.extend(hero::abilities(&store, conn, self.guise.as_ref()));
                return Ok(out);
            }
            "setup-save" => {
                let name: String = text("name")?.trim().chars().take(24).collect();
                let choices = store.choices().filter(|_| !name.is_empty()).ok_or("there is nothing to keep yet")?;
                let ways = avatar::ways(&store);
                let kept = json!({"weapon": crate::arms::number_of(&store), "power": choices.power, "movement": choices.movement, "bar": store.tray(),
                    "style": ways.style.map(|style| &style.name), "stand": ways.stand.map(|stance| &stance.name), "walk": ways.walk.map(|stance| &stance.name)});
                store.run("INSERT OR REPLACE INTO setup VALUES (?,?,?)", (slot, name, kept.to_string()));
            }
            "setup-drop" => drop(store.run("DELETE FROM setup WHERE slot=? AND name=?", (slot, text("name")?))),
            "setup" => {
                let (kept,) = store.one::<(String,)>("SELECT kept FROM setup WHERE slot=? AND name=?", (slot, text("name")?)).ok_or(NO_SETUP)?;
                let kept: Json = serde_json::from_str(&kept).map_err(|_| NO_SETUP)?;
                let mut out = Vec::new();
                let steps = [("movement", "movement"), ("weapon", "weapon"), ("hero-power", "power")].map(|(what, of)| json!({"do": what, "id": kept[of]}));
                let ways = ["stand", "walk"].map(|part| json!({"do": "stance", "part": part, "name": kept[part]}));
                for step in steps.iter().chain(&ways).chain([&json!({"do": "style", "name": kept["style"]})]) {
                    if let Some(step) = step.as_object() {
                        out.extend(self.run(conn, step, areas, stories)?);
                    }
                }
                let learned = store.learned();
                let bar: Vec<(i64, u32)> = serde_json::from_value(kept["bar"].clone()).unwrap_or_default();
                store.put_bar(slot, bar.into_iter().filter(|one| learned.contains(&one.1)));
                out.extend(hero::abilities(&store, conn, self.guise.as_ref()));
                return Ok(out);
            }
            "spawn" => {
                let number = |name: &str| command.get(name).and_then(Json::as_u64);
                let here = conn.location.as_ref().filter(|_| conn.ready).ok_or("nobody is in the world")?;
                let model = number("model").map(|model| (model as usize, number("look").unwrap_or(0) as usize));
                let sort = arena::Sort::named(command.get("sort").and_then(Json::as_str).unwrap_or("enemy")).ok_or("there is no such sort")?;
                let count = arena::spawn(&store, number("street").map(|kind| kind as u32), model, sort, number("strength").unwrap_or(1).clamp(1, 1000) as i64, number("count").unwrap_or(1).clamp(1, 30) as usize, floats(here.at), {
                    // Where to, in degrees from where the hero looks.
                    let ([x, y, z], (s, c)) = (floats(here.facing), command.get("turn").and_then(Json::as_f64).unwrap_or(0.).to_radians().sin_cos());
                    [x * c - y * s, x * s + y * c, z]
                })?;
                if let Some(suit) = suit_of(&store, command).filter(|_| model.is_some_and(|model| wardrobe::fits(model.0))) {
                    arena::dresses(&store, count, &suit);
                }
            }
            // For checks: one of the villains for a look, and one of its moves.
            "villain" => {
                let name = text("name")?;
                let here = conn.location.as_ref().filter(|_| conn.ready).ok_or("nobody is in the world")?;
                if let Some(which) = command.get("does").and_then(Json::as_u64) {
                    let ordinal = store.one::<(i64,)>("SELECT ordinal FROM arena_more WHERE called=?", [name]).ok_or("it is not here")?.0;
                    self.bosses.performs(ordinal, name, which as usize, floats(here.at))?;
                } else {
                    let ([x, y, z], [fx, fy, _]) = (floats(here.at), floats(here.facing));
                    let part = |name: &str, usual: f64| command.get(name).and_then(Json::as_f64).unwrap_or(usual);
                    let (far, aside) = (part("far", 6.), part("aside", 0.));
                    self.bosses.stands(name, [x + far * fx - aside * fy, y + far * fy + aside * fx, z], (-fy).atan2(-fx))?;
                }
            }
            "spawn-clear" => arena::sends_away(&store),
            "spar" => crate::spar::switch(command.get("on").and_then(Json::as_bool).ok_or("the command needs \"on\"")?),
        "defend" => arena::defend(command.get("on").and_then(Json::as_bool).ok_or("the command needs \"on\"")?),
            // One of those the player brought, by "who", or all of them: "follow", "moves" (its own way to move), "at" and "yaw", "sort", "gone".
            "spawn-edit" => {
                let mut command = command.clone();
                if command.contains_key("styles") || command.contains_key("plain") {
                    command.insert("suit".into(), json!(suit_of(&store, &command)));
                }
                arena::edits(&store, command.get("who").and_then(Json::as_i64), &command)?
            }
            "patrol" => self.patrol.on_duty(command.get("on").and_then(Json::as_bool).ok_or("the command needs \"on\"")?),
            "citizens" => self.citizens.on(command.get("on").and_then(Json::as_bool).ok_or("the command needs \"on\"")?),
            "bosses" => self.bosses.on(command.get("on").and_then(Json::as_bool).ok_or("the command needs \"on\"")?),
            "shine" => {
                shots::wish(&store, command.get("colour").and_then(Json::as_u64).map(|n| n as usize), command.get("aura").and_then(Json::as_bool));
                shots::again(&mut self.aura);
            }
            "shot" => {
                let here = conn.location.as_ref().filter(|_| conn.ready).ok_or("nobody is in the world")?;
                shots::shows(&store, floats(here.at), floats(here.facing), command.get("which").and_then(Json::as_u64).ok_or("the command needs \"which\"")? as usize)?;
            }
            "boss-track" => self.bosses.track(command.get("name").and_then(Json::as_str))?,
            "crash" => {
                // Said by the game's layer: the hero dived into the ground, that fast.
                let speed = command.get("speed").and_then(Json::as_f64).unwrap_or(0.);
                for effect in arena::cracks().into_iter().chain((speed > 45. && arena::cracks().is_some()).then_some("DCFXICOVIL_ZOD_COMBAT01.ZOD_SUPER_SLAM")) {
                    spells::shows_on_hero(&store, effect, 0.);
                }
                peers::blow(None, (speed / 9.).clamp(3., 9.), false);
                if let Some(at) = conn.location.as_ref().map(|location| floats(location.at)) {
                    ram::bursts(&self.store, &stories.foes(), at, (speed / 7.).clamp(4., 11.));
                    self.citizens.blown(at, (speed / 7.).clamp(4., 11.));
                }
                if let Some(place) = roles::place("landing Black Adam") {
                    self.role(place);
                }
            }
            "stuck" => {
                // Said by the game's layer: the hero wants to go that way and doesn't get on, or it falls and falls. The answer comes with the pace.
                let three = |name: &str| -> Option<[f64; 3]> { command.get(name)?.as_array()?.iter().map(Json::as_f64).collect::<Option<Vec<_>>>()?.try_into().ok() };
                let (at, way) = three("at").zip(three("way")).filter(|both| both.0.iter().chain(&both.1).all(|part| part.is_finite())).ok_or("the command needs \"at\" and \"way\"")?;
                let map = conn.location.as_ref().map(|location| String::from_utf8_lossy(&location.map).to_uppercase()).unwrap_or_default();
                let falls = command.get("falls") == Some(&json!(true));
                let to = heights::of(&map).and_then(|city| if falls { city.up_again(at) } else { city.past(at, way, command.get("flies") == Some(&json!(true))) });
                self.past = Some((self.past.map_or(1, |past| past.0 + 1), to, falls, clock::now()));
            }
            "smash" => {
                // Said by the game's layer: the hero flew into something at full speed. Whether it gets through, it reads with the pace.
                let three = |name: &str| -> Option<[f64; 3]> { command.get(name)?.as_array()?.iter().map(Json::as_f64).collect::<Option<Vec<_>>>()?.try_into().ok() };
                let (at, speed) = three("at").zip(three("speed")).ok_or("the command needs \"at\" and \"speed\"")?;
                let map = conn.location.as_ref().map(|location| String::from_utf8_lossy(&location.map).to_uppercase()).unwrap_or_default();
                // Of other maps nobody knows how high things are: there every wall holds.
                let through = heights::of(&map).map_or(Some(None), |city| city.pierce(at, speed));
                let number = self.pierce.as_ref().map_or(1, |pierce| pierce.0 + 1);
                self.pierce = Some((number, through.is_some(), through.flatten(), clock::now()));
                if through.is_some() {
                    let fast = speed.iter().map(|part| part * part).sum::<f64>().sqrt();
                    peers::blow(Some(at), (1.5 + fast / 9.).clamp(3., 9.), fast > 40.);
                }
            }
            "wreck" => {
                // Said by the game's layer: the hero broke something of a building.
                let map = conn.location.as_ref().map(|location| String::from_utf8_lossy(&location.map).into_owned()).unwrap_or_default();
                let down = crate::wrecks::hit(&map, &Json::Object(command.clone())).ok_or("the command needs \"which\"")?;
                let at: Option<[f64; 3]> = command.get("at").and_then(|at| serde_json::from_value(at.clone()).ok());
                if let Some(at) = at {
                    let reach = if down { 30. } else { 9. };
                    self.citizens.blown(at, reach);
                    ram::bursts(&self.store, &stories.foes(), at, if down { 24. } else { 5. });
                }
            }
            "tossed" => {
                // Said by the game's layer: the hero that was thrown came down there.
                let at: Vec<f64> = command.get("at").and_then(Json::as_array).into_iter().flatten().filter_map(Json::as_f64).collect();
                self.bosses.came_down(at.try_into().map_err(|_| "the command needs \"at\"")?);
                peers::blow(None, 7., false);
                if let Some(at) = conn.location.as_ref().map(|location| floats(location.at)) {
                    ram::bursts(&self.store, &stories.foes(), at, 8.);
                    self.citizens.blown(at, 8.);
                }
                if let Some(cracks) = arena::cracks() {
                    spells::shows_on_hero(&store, cracks, 0.);
                }
                if let Some(place) = roles::place("crashed") {
                    self.role(place);
                }
            }
            "grab" | "throw" | "slam" | "put-down" | "break-free" => {
                let mine = peers::mine().filter(|_| conn.hero_sent).ok_or("nobody else plays here")?;
                let way = command.get("way").and_then(Json::as_f64).unwrap_or(0.);
                let pose = match what {
                    "grab" => self.social.grab(command.get("who").and_then(Json::as_u64).unwrap_or(0) as u8, text("how")?, &mine, &peers::others())?,
                    "throw" => self.social.throw(way, command.get("far").and_then(Json::as_bool).unwrap_or(false))?,
                    "slam" => self.social.slam(way)?,
                    "put-down" => {
                        if self.social.puts_down() {
                            self.role_over();
                        }
                        ""
                    }
                    _ => {
                        self.social.breaks_free();
                        self.role = None;
                        ""
                    }
                };
                match roles::place(pose).filter(|_| !pose.is_empty()) {
                    Some(place) => self.role(place),
                    // Both arms are full: no other pose goes on.
                    None if what == "grab" => self.role_over(),
                    None => {}
                }
            }
            "give" => {
                let (mine, who) = (peers::mine().ok_or("nobody else plays here")?, command.get("who").and_then(Json::as_u64).unwrap_or(0) as u8);
                let cash = self.social.gives(who, command.get("cash").and_then(Json::as_i64).unwrap_or(0), self.patrol.purse().0, &mine, &peers::others())?;
                if let Some(place) = roles::place("gives") {
                    self.role(place);
                }
                return Ok(self.patrol.moves(-cash));
            }
            "job" => self.jobs.take(Some(text("name")?), conn)?,
            "clock-out" => {
                self.jobs.take(None, conn)?;
                self.patrol.on_duty(false);
            }
            "say" => self.social.says(command.get("kind").and_then(Json::as_str).unwrap_or("say"), command.get("text").and_then(Json::as_str).unwrap_or(""))?,
            "closed" => self.social.close(command.get("on").and_then(Json::as_bool).ok_or("the command needs \"on\"")?),
            "arrest" => {
                let out = self.patrol.arrest(conn)?;
                if let Some(place) = roles::place("arrest") {
                    self.role(place);
                }
                return Ok(out);
            }
            "sidekick" => {
                let here = conn.location.as_ref().filter(|_| conn.ready).ok_or("nobody is in the world")?;
                self.patrol.sidekick(command.get("name").and_then(Json::as_str), floats(here.at), floats(here.facing))?;
            }
            "guests" => {
                let here = conn.location.as_ref().filter(|_| conn.ready).ok_or("nobody is in the world")?;
                self.patrol.guests(&here.map, floats(here.at))?;
            }
            "look-save" => self.patrol.keep(text("look")?)?,
            "look-change" => {
                self.patrol.change()?;
                spells::shows_on_hero(&store, "DCFXPOWMUN_GENERIC_01.MUN_POW_SMOKEGRENADE_AOE", 0.);
                return Ok(vec![self.patrol.body(self.guise.as_ref(), &avatar::ways(&store))]);
            }
            "reload" => return self.again(conn, areas),
            "scene" => {
                let here = conn.location.clone().ok_or("nobody is in the world")?;
                let step = command.get("step").map_or(Some(0), Json::as_i64).ok_or("there is no such step")?;
                let spot = stories.restart(&here.map, step)?;
                return self.enter(conn, areas, &here.map, spot.map(|at| Location { map: here.map.clone(), at: bits(at), facing: here.facing }));
            }
            "normal" => {
                characters::back_to_normal(&store, slot).map_err(|_| "the dev menu has not changed this character")?;
                self.bosses.is_itself();
                (self.on, self.guise, self.before) = ([false; 3], None, None);
                stories.clear();
                let back = store.location();
                return self.enter(conn, areas, &back.as_ref().map_or(SHIP.to_vec(), |location| location.map.clone()), back);
            }
            other => return Err(format!("unknown command '{other}'")),
        }
        Ok(Vec::new())
    }

    /// Tells the game about a new level without opening the map again.
    fn show_level(&self, conn: &mut Conn) -> Vec<Vec<u8>> {
        let (record, xp, health) = (self.store.character(2), self.store.rewards().xp, self.store.vitals());
        (conn.xp_sent, conn.health_sent) = (Some(xp), Some((health.current, health.maximum)));
        let key = avatar::key(&record);
        vec![avatar::change(key, 24, avatar::experience(xp)), avatar::change(key, 46, avatar::level(record.level.0)), avatar::change(key, 8, avatar::health(health))]
    }

    /// Opens the map the player is on once more, at the same spot: what a hero is, the game only learns then.
    fn again(&self, conn: &mut Conn, areas: &Areas) -> Result<Vec<Vec<u8>>, String> {
        let here = conn.location.clone().ok_or("nobody is in the world")?;
        self.enter(conn, areas, &here.map.clone(), Some(here))
    }

    /// Opens a map for the player, standing at `spot`, or at the map's own start.
    fn enter(&self, conn: &mut Conn, areas: &Areas, map: &[u8], spot: Option<Location>) -> Result<Vec<Vec<u8>>, String> {
        if areas.open(map).is_none() {
            return Err("that area is not loaded".into());
        }
        Ok(areas.travel(&self.store, conn, map, spot))
    }

    fn state(&self, conn: &Conn, stories: &dyn Stories, areas: &Areas) -> Map<String, Json> {
        let (store, here) = (&self.store, conn.location.as_ref());
        let (record, health, power) = (store.character(2), store.vitals(), store.power());
        let map: String = here.map_or(String::new(), |here| here.map.iter().map(|&byte| byte as char).collect());
        let progress = here.and_then(|here| stories.progress(&here.map));
        let state = json!({
            "name": String::from_utf8_lossy(&record.name), "level": record.level.0, "power_name": record.power_name().iter().map(|&byte| byte as char).collect::<String>(),
            "health": [health.current, health.maximum], "power": [power.current, power.maximum],
            "map_title": PLACES.iter().find(|place| here.is_some() && place.2 == map).map_or_else(|| areas.title(map.as_bytes()).unwrap_or("Spot"), |place| place.1), "map": map,
            "facing": here.map(|here| floats(here.facing)),
        "at": here.map(|here| floats(here.at).map(|value| (value * 100.).round() / 100.)),
            "weapon": store.choices().map(|_| crate::arms::number_of(store)),
            "weapons": creation::weapons().iter().map(|weapon| json!([weapon.id, weapon.name])).chain(crate::arms::borrowed().map(|one| json!([one.id, one.name]))).collect::<Vec<_>>(),
            "hero_power": store.choices().map(|choices| choices.power), "powers": creation::all_powers().map(|power| json!([power.0, power.1, !Power::named(power.1.as_bytes()).first_bar().is_empty()])).collect::<Vec<_>>(),
            "movement": store.choices().map(|choices| choices.movement), "movements": creation::movement().iter().map(|way| json!([way.0, way.1])).collect::<Vec<_>>(),
            // The map is loaded and the hero stands in it.
            "there": conn.ready && conn.hero_sent, "moving": conn.moving,
            "speed": avatar::pace(store),
            "style": avatar::style(store).map(|style| style.name.as_str()), "styles": avatar::STYLES.iter().map(|style| json!([style.name, style.sort])).collect::<Vec<_>>(),
            "stand": avatar::ways(store).stand.map(|stance| stance.name.as_str()), "walk": avatar::ways(store).walk.map(|stance| stance.name.as_str()),
            "hover": avatar::ways(store).hover.map(|pick| pick.name.as_str()), "landing": avatar::ways(store).landing.map(|pick| pick.name.as_str()), "any_way": avatar::ways(store).any_way,
            "role": self.role.map(|role| role.0), "life": self.patrol.state(), "citizens": self.citizens.wanted(), "bosses": self.bosses.state(conn),
            "bar": (0..BAR as i64).map(|place| store.tray().iter().find(|one| one.0 == place).map(|one| json!([one.1, characters::ability_name(one.1).unwrap_or("?")]))).collect::<Vec<_>>(),
            "abilities": self.abilities(), "skills": skills::count(store), "setups": store.rows::<(String,)>("SELECT name FROM setup WHERE slot=? ORDER BY name", [store.slot()]).into_iter().map(|row| row.0).collect::<Vec<_>>(),
            "around": arena::count(store),
            "playing_as": self.playing_as(),
            "testing": characters::is_testing(store, store.slot()),
            "on": {"god": self.on[0], "power": self.on[1], "cooldowns": self.on[2]},
            "places": PLACES.iter().map(|place| [place.0, place.1]).collect::<Vec<_>>(),
            "spots": store.rows::<(String,)>("SELECT name FROM dev_spot ORDER BY name", ()).into_iter().map(|row| row.0).collect::<Vec<_>>(),
            "step": progress.map(|progress| progress.0), "steps": progress.map_or(0, |progress| progress.1),
        });
        match state {
            Json::Object(mut state) => {
                let (colour, aura) = shots::wants(store);
                state.insert("shine".into(), json!({"colour": colour, "aura": aura, "all": shots::COLOURS}));
                state.insert("body".into(), crate::shape::said(store));
                state
            }
            _ => Map::new(),
        }
    }
}

/// The styles somebody is to wear, in the hero's own colours if "mine" says so, or none at all with "plain" (`wardrobe::suit_on`).
fn suit_of(store: &Store, command: &serde_json::Map<String, Json>) -> Option<String> {
    if command.get("plain") == Some(&json!(true)) {
        return Some(wardrobe::PLAIN.to_owned());
    }
    let styles: Vec<String> = command.get("styles")?.as_array()?.iter().filter_map(Json::as_u64).map(|style| style.to_string()).collect();
    let mine = (command.get("mine") == Some(&json!(true))).then(|| closet::colours(store)).flatten();
    let colours: Vec<String> = mine.iter().flatten().flatten().map(u8::to_string).collect();
    (!styles.is_empty()).then(|| if colours.is_empty() { styles.join(",") } else { format!("{}|{}", styles.join(","), colours.join(",")) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_hears_how_fast_the_hero_is() {
        let mut pace = Pace::default();
        // 34 m/s, told ten times a second, sometimes twice at once.
        for n in 0..30 {
            pace.at(f64::from(n) * 0.1, [f64::from(n) * 3.4, 0., 5.], true);
            pace.at(f64::from(n) * 0.1 + 0.004, [f64::from(n) * 3.4, 0., 5.], true);
        }
        assert_eq!(pace.said(2.95, true, "GOTHAM/X", 2., true, 0.25), json!({"pace": [34.0, true, false, "GOTHAM/X", 2.0, true, 0.25]}), "who flies cannot jump up into flying");
        // Nothing heard for a while, and another place all at once.
        assert_eq!(pace.said(9., true, "", 1., false, 0.25), json!({"pace": [0.0, false, false, "", 1.0, false, 0.25]}));
        pace.at(3.0, [9000., 0., 5.], true);
        assert_eq!(pace.said(3., true, "", 1., false, 0.25), json!({"pace": [0.0, true, false, "", 1.0, false, 0.25]}));
        // On the ground it can.
        pace.at(3.2, [9000., 0., 5.], false);
        assert_eq!(pace.said(3.2, true, "", 1., false, 0.25)["pace"][2], json!(true));
        assert_eq!(pace.said(60., true, "", 1., false, 0.25)["pace"], json!([0.0, false, true, "", 1.0, false, 0.25]), "also after standing still for a minute");
    }

    #[test]
    fn a_new_speed_is_told_as_the_official_server_did() {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        crate::data::set_folder(world);
        let record = crate::character::Character::default();
        let part = |pace: f32| Change::read(&mut Read::new(&avatar::take_pace(&record, &avatar::Ways { pace, ..Default::default() })[4..])).unwrap();
        // Both as recorded on 2026-12-28: 16.875 and 7.5.
        assert_eq!((part(1.).part, &part(1.).data[..]), (2, &crate::data::hex("020641870000").into_iter().chain(crate::data::hex("0740f00000")).collect::<Vec<u8>>()[..]));
        assert_eq!(part(2.).data[2..6], 33.75f32.to_be_bytes());
    }
    use crate::cast::told;
    use crate::codec::Read;
    use crate::interest::Change;
    use crate::part::Part;

    struct Nothing;
    impl Stories for Nothing {
        fn progress(&self, _: &[u8]) -> Option<(i64, usize)> { None }
        fn restart(&mut self, _: &[u8], _: i64) -> Result<Option<[f64; 3]>, String> { Err("no story".into()) }
        fn clear(&mut self) {}
    }

    /// Everything the menu can change about a hero reaches the game at once, in the fields the game reads it from.
    #[test]
    fn what_the_menu_changes_is_told_at_once() {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        if !world.join("baked/areas.json").is_file() {
            println!("menu: the world is not built");
            return;
        }
        crate::data::set_folder(world);
        let path = std::env::temp_dir().join(format!("menu-check-{}.sqlite3", std::process::id()));
        let store = Rc::new(Store::open(&path).unwrap());
        store.character(2);
        store.run("INSERT INTO choices(slot,weapon,weapon_style,power,body,movement,faction) VALUES (?,1479215,1546612,2666,1304293,2562530,2330)", [store.slot()]);
        let (areas, mut menu, mut conn) = (Areas::load("127.0.0.1"), Menu::new(store.clone()), Conn::new(1, 1, 0.));
        // The layer takes these for something else, and the menu would stay empty.
        let state = menu.state(&conn, &Nothing, &areas);
        assert!(state.contains_key("name") && APART.iter().all(|name| !state.contains_key(*name)), "{:?}", state.keys());
        // The game has learned the shield's moves already.
        let first = crate::arms::knows(&store, &mut conn, None);
        let mut run = |command: Json| -> Vec<(i32, Vec<u8>)> {
            let said = menu.run(&mut conn, command.as_object().unwrap(), &areas, &mut Nothing).unwrap_or_else(|why| panic!("{command}: {why}"));
            said.iter().map(|message| Change::read(&mut Read::new(&message[4..])).map(|change| (change.part, change.data)).unwrap()).collect()
        };
        let number = |part: &Part, field: u8| part.0.iter().find(|one| one.0 == field).map(|one| u32::from_be_bytes(one.1[..4].try_into().unwrap()));
        let holds = |bytes: &[u8], some: &[u8]| bytes.windows(some.len()).any(|here| here == some);
        let part = |said: &[(i32, Vec<u8>)], wanted: i32| said.iter().find(|one| one.0 == wanted).unwrap_or_else(|| panic!("nothing about part {wanted}")).1.clone();

        for weapon in creation::weapons() {
            let said = run(json!({"do": "weapon", "id": weapon.id}));
            let who = part(&said, 5);
            let fields = Part::read(5, &who).unwrap();
            assert_eq!([13, 14, 21].map(|field| number(&fields, field)), [Some(weapon.id); 3], "{}", weapon.name);
            assert_eq!(fields.0.iter().find(|one| one.0 == 1).unwrap().1, [weapon.hand], "{}", weapon.name);
            let mesh = store.character(2).appearance.pieces[13].mesh.clone();
            assert!(mesh.contains(&b'.') && holds(&who, &mesh), "{} is not seen", weapon.name);
            // Its moves have numbers the game has not learned as another weapon's.
            let knows = part(&said, 9);
            let moves = crate::arms::of(&store);
            if weapon.id != 1_479_215 {
                assert!(first.iter().filter(|old| moves.moves.contains_key(old)).all(|old| !holds(&knows, &[&[0, 7][..], &old.to_be_bytes()].concat())), "{} keeps the shield's moves", weapon.name);
            }
            assert!(!said.is_empty() && said.iter().any(|one| one.0 == 32));
        }
        for (id, name) in creation::all_powers() {
            let said = run(json!({"do": "hero-power", "id": id}));
            assert_eq!(number(&Part::read(5, &part(&said, 5)).unwrap(), 23), Some(creation::shown(id)), "{name}");
            let bar = store.tray();
            assert!(!bar.is_empty(), "{name} has nothing on its bar");
            let knows = part(&said, 9);
            assert!(bar.iter().all(|place| holds(&knows, &place.1.to_be_bytes())), "{name}: the game does not know what is on the bar");
        }
        for (id, name) in creation::movement() {
            let who = part(&run(json!({"do": "movement", "id": id})), 5);
            let fields = Part::read(5, &who).unwrap();
            assert_eq!([11, 18].map(|field| number(&fields, field)), [Some(*id); 2], "{name}");
            // Flying has a tree of this server's own, with a slot for every direction (`tools/flight_tree.py`).
            let tree = told(&fields, 49);
            assert!(if *id == avatar::FLIGHT { tree == "DCHRANIMREB01.ANIMTREE_FLIGHTREBIRTH" } else { tree.starts_with("DCANIMTREE.ANIMTREE_") }, "{name}: {tree}");
        }
        for style in avatar::STYLES.iter() {
            assert!(!run(json!({"do": "style", "name": style.name})).is_empty());
        }
        run(json!({"do": "style"}));
        // Flying is new for everybody, also for a hero that once picked a style for skimming, as the user's had on
        // 2026-12-29. Each way to get around keeps its own, and the usual one can be picked as well.
        let flying = |said: &[(i32, Vec<u8>)]| told(&Part::read(5, &part(said, 5)).unwrap(), 27);
        store.run("DELETE FROM way_style", ());
        store.run("INSERT OR REPLACE INTO movement_style VALUES (?,'Skimming Style 2')", [store.slot()]);
        const OURS: &str = "DCHRANIMREB01.CHRANIMREB01_ANIMSET";
        assert_eq!(flying(&run(json!({"do": "movement", "id": 2_562_530}))), OURS);
        let skims = flying(&run(json!({"do": "movement", "id": 2_562_539})));
        assert!(!skims.is_empty() && skims != OURS, "{skims}");
        assert_eq!(flying(&run(json!({"do": "movement", "id": 2_562_536}))), "");
        assert_eq!(flying(&run(json!({"do": "movement", "id": 2_562_530}))), OURS);
        let usual = run(json!({"do": "style"}));
        assert_eq!((flying(&usual), told(&Part::read(5, &part(&usual, 5)).unwrap(), 49).as_str()), (String::new(), "DCANIMTREE.ANIMTREE_FLIGHT"), "the game's own tree only plays with the game's own moves");
        run(json!({"do": "movement", "id": 2_562_539}));
        assert_eq!(flying(&run(json!({"do": "movement", "id": 2_562_530}))), "", "the usual one was picked for flying");
        assert_eq!(flying(&run(json!({"do": "style", "name": "New Flying Moves"}))), OURS);
        // The surfboard is what skimming is, unless another style was picked for it; the wheel brings it back, and takes it away again.
        const BOARD: &str = "DCHRANIMREB60.CHRANIMREB60_ANIMSET";
        store.run("DELETE FROM way_style", ());
        store.run("DELETE FROM movement_style", ());
        assert_eq!(flying(&run(json!({"do": "movement", "id": avatar::SKIMMING}))), BOARD);
        run(json!({"do": "style"}));
        assert_eq!(flying(&run(json!({"do": "movement", "id": 2_562_536}))), "");
        assert_eq!(flying(&run(json!({"do": "surf"}))), BOARD);
        assert_eq!(flying(&run(json!({"do": "surf"}))), "");
        assert_eq!(store.choices().map(|choices| choices.movement), Some(2_562_536), "off the board it runs again");
        // And webs: a style of acrobatics, which nobody has who didn't ask for it.
        const WEB: &str = "DCHRANIMREB61.CHRANIMREB61_ANIMSET";
        assert_ne!(flying(&run(json!({"do": "movement", "id": avatar::ACROBATICS}))), WEB);
        run(json!({"do": "movement", "id": 2_562_536}));
        assert!(!avatar::swings(&store));
        assert_eq!(flying(&run(json!({"do": "web"}))), WEB);
        assert!(avatar::swings(&store));
        assert_eq!(flying(&run(json!({"do": "web"}))), "");
        assert_eq!((store.choices().map(|choices| choices.movement), avatar::swings(&store)), (Some(2_562_536), false));
        // Under water it swims like an Atlantean, for the game that is flying; what was picked stays, and is back above.
        let swims = part(&run(json!({"do": "swim", "in": true, "wet": true})), 5);
        let fields = Part::read(5, &swims).unwrap();
        assert_eq!((number(&fields, 11), told(&fields, 27).as_str()), (Some(avatar::FLIGHT), "DCHRANIMBA141.CHRANIMBA141_ANIMSET"));
        assert_eq!(avatar::swims(None), true);
        let out = run(json!({"do": "swim", "in": false}));
        assert_eq!((number(&Part::read(5, &part(&out, 5)).unwrap(), 11), flying(&out), avatar::swims(None)), (Some(2_562_536), String::new(), false));
        run(json!({"do": "movement", "id": avatar::FLIGHT}));
        // The game goes through the places for sets in this order, and the last one that has an animation is asked for it.
        const ORDER: [u8; 11] = [24, 25, 26, 28, 29, 27, 45, 33, 30, 31, 47];
        let set_of = |fields: &Part, of: &dyn Fn(&avatar::Stance) -> bool| -> String {
            let sets = ORDER.map(|field| told(fields, field));
            sets.iter().rev().find(|set| avatar::STANCES.stances.iter().any(|stance| stance.set == **set && of(stance))).cloned().unwrap_or_default()
        };
        let ways: Vec<&avatar::Stance> = avatar::STANCES.stances.iter().collect();
        let (mut both, mut hidden) = (0, 0);
        for stand in ways.iter().filter(|stance| !stance.idle.is_empty()) {
            run(json!({"do": "stance", "part": "stand", "name": stand.name}));
            run(json!({"do": "stance", "part": "walk"}));
            for walk in ways.iter().filter(|stance| stance.walk || stance.run).step_by(9) {
                let who = part(&run(json!({"do": "stance", "part": "walk", "name": walk.name})), 5);
                let fields = Part::read(5, &who).unwrap();
                let idle = told(&fields, 38);
                assert_eq!(set_of(&fields, &|stance| stance.has_idle(&idle)), stand.set, "{} walking like {}", stand.name, walk.name);
                let walks = set_of(&fields, &|stance| stance.walk || stance.run);
                both += 1;
                hidden += usize::from(walks != walk.set);
            }
        }
        println!("menu: {both} pairs of standing and walking, in {hidden} of them the walk is the stance's own");
        assert!(hidden * 4 < both, "{hidden} of {both}");
        // Playing as somebody else keeps how the hero stands, and going back to the usual way takes it away.
        let stands = |fields: &Part| [28, 29].map(|field| told(fields, field));
        let who = part(&run(json!({"do": "play-as", "model": 7})), 5);
        assert!(stands(&Part::read(5, &who).unwrap()).iter().any(|set| !set.is_empty()));
        run(json!({"do": "play-as"}));
        run(json!({"do": "stance", "part": "walk"}));
        let who = part(&run(json!({"do": "stance", "part": "stand"})), 5);
        let fields = Part::read(5, &who).unwrap();
        // It stands as DCUO has it, and walks as this server's heroes do.
        assert_eq!([28, 33, 45, 30, 38].map(|field| told(&fields, field)), [""; 5]);
        assert_eq!(told(&fields, 29), "DCHRANIMREB03.CHRANIMREB03_ANIMSET");
        // The flying moves stay on top of whoever it stands like: with the sets of a stance after them, only one stance had them.
        for stand in ways.iter().filter(|stance| !stance.idle.is_empty()) {
            let who = part(&run(json!({"do": "stance", "part": "stand", "name": stand.name})), 5);
            let fields = Part::read(5, &who).unwrap();
            let last = ORDER.iter().rposition(|field| told(&fields, *field) == OURS).unwrap();
            assert!(ORDER[last + 1..].iter().all(|field| told(&fields, *field).is_empty()), "{} hides the flying moves", stand.name);
        }
        run(json!({"do": "stance", "part": "stand"}));
        // DCUO's own walk can be picked, and so can ways to hang in the air and to land; those come after the flying moves.
        assert_eq!(told(&Part::read(5, &part(&run(json!({"do": "stance", "part": "walk", "name": ""})), 5)).unwrap(), 28), "");
        run(json!({"do": "stance", "part": "walk"}));
        for (what, field, picks) in [("hover", 45, &roles::ROLES.hovers), ("landing", 30, &roles::ROLES.landings), ("block", 31, &roles::ROLES.blocks), ("eyes", 33, &roles::ROLES.eyes)] {
            for pick in picks {
                assert_eq!(told(&Part::read(5, &part(&run(json!({"do": "stance", "part": what, "name": pick.name})), 5)).unwrap(), field), pick.set);
            }
            run(json!({"do": "stance", "part": what}));
        }
        // The places are told in the order of their numbers, as the game reads them.
        assert!(fields.0.windows(2).all(|pair| pair[0].0 < pair[1].0));
        // The bar, place by place: one put where another is changes places with it.
        run(json!({"do": "hero-power", "id": 2666}));
        let bar = store.tray();
        let told_bar = run(json!({"do": "bar", "place": 0, "ability": bar[1].1}));
        assert!(told_bar.iter().any(|one| one.0 == 32) && store.tray()[..2] == [(0, bar[1].1), (1, bar[0].1)]);
        run(json!({"do": "bar", "place": 0}));
        assert_eq!(store.tray()[0], (1, bar[0].1));
        // Everything bought: the iconic powers can go on the bar, and a setup brings all of it back.
        assert!(run(json!({"do": "skills", "all": true})).iter().any(|one| one.0 == skills::PART));
        let iconic = skills::taught(&store)[0];
        run(json!({"do": "bar", "place": 5, "ability": iconic}));
        run(json!({"do": "stance", "part": "stand", "name": avatar::STANCES.stances[0].name}));
        let (kept, weapon) = (store.tray(), store.choices().unwrap().weapon);
        // The layer's Wardrobe: everybody is told at once, and there is a way back.
        wardrobe::unlock(&store, store.slot());
        assert!(run(json!({"do": "wardrobe"})).is_empty());
        let before = store.character(2).appearance.pieces[14].style;
        let shirt = closet::everything(&store)["pieces"].as_array().unwrap().iter().find(|one| one[1] == json!(14)).unwrap()[0].as_u64().unwrap();
        assert!(!part(&run(json!({"do": "wear", "styles": [shirt]})), 5).is_empty() && u64::from(store.character(2).appearance.pieces[14].style) == shirt);
        assert!(!part(&run(json!({"do": "dye", "at": 0, "colour": [9, 8, 7]})), 5).is_empty() && !part(&run(json!({"do": "dye", "place": 14, "part": 2, "at": 0})), 5).is_empty());
        assert!(run(json!({"do": "outfit-save", "name": "Mine"})).is_empty() && !run(json!({"do": "wear-back"})).is_empty());
        assert_eq!(store.character(2).appearance.pieces[14].style, before);
        assert!(!run(json!({"do": "outfit", "name": "Mine"})).is_empty() && run(json!({"do": "outfit-drop", "name": "Mine"})).is_empty());
        run(json!({"do": "setup-save", "name": "Mine"}));
        run(json!({"do": "hero-power", "id": 2324}));
        run(json!({"do": "weapon", "id": 2336}));
        run(json!({"do": "stance", "part": "stand"}));
        run(json!({"do": "setup", "name": "Mine"}));
        assert_eq!((store.tray(), store.choices().unwrap().weapon, avatar::ways(&store).stand.is_some()), (kept, weapon, true));
        run(json!({"do": "skills", "all": false}));
        assert!(!store.learned().contains(&iconic) && store.tray().iter().all(|one| one.1 != iconic));
        // An animation of somebody else's set: the set first, and the move once the game had time to load it.
        let all: Vec<&avatar::Animation> = avatar::STANCES.moves.iter().flat_map(|group| &group.1).collect();
        let theirs = all.iter().position(|one| !one.2.is_empty()).unwrap();
        let who = part(&run(json!({"do": "play", "place": theirs})), 5);
        assert_eq!(told(&Part::read(5, &who).unwrap(), 33), all[theirs].2);
        // The same set again is there already; one that every hero has needs none.
        assert!(run(json!({"do": "play", "place": theirs})).is_empty());
        assert!(run(json!({"do": "play", "place": all.iter().position(|one| one.2.is_empty()).unwrap()})).is_empty());
        assert_eq!(menu.playing.map(|playing| playing.1 >= spells::PLAY), Some(true));
        println!("menu: {} weapons, {} powers, {} stances told right", creation::weapons().len(), creation::all_powers().count(), avatar::STANCES.stances.len());
        drop((menu, store));
        ["", "-wal", "-shm"].iter().for_each(|end| drop(std::fs::remove_file(format!("{}{end}", path.display()))));
    }
}
