//! What friends do with each other, for playing a role: one picks another up, carries it about and throws it; cash changes hands; and
//! what somebody says or does stands over its head.
//!
//! Every player's server speaks for its own hero only. So whoever holds somebody says so (`peers::State::holds`), and the server of the
//! one who is held has its hero go along: the layer puts it where it belongs. Whoever does not want to be held gets away by itself
//! (`refuses`). Being thrown is what a boss does to a hero as well (`peers::Strike`).
use crate::clock;
use crate::peers::{self, State, Strike};
use crate::store::Store;
use rusqlite::params;
use serde_json::{json, Value as Json};
use std::rc::Rc;

/// Whether friends may take hold of this hero.
const CLOSED: (&str, &str) = ("social", "(slot INTEGER PRIMARY KEY, closed INTEGER NOT NULL DEFAULT 0)");

/// A way to hold somebody.
pub struct How {
    pub name: &'static str,
    /// The moves of the one who holds and of the one who is held (`roles.json`, "for"). None: it just goes on as it is.
    holds: Option<&'static str>,
    held: &'static str,
    /// Where the held one's feet are: meters ahead of the other, to its left and up; and how far it is turned.
    place: [f64; 3],
    turn: f64,
}

/// (The hands of whoever lifts are 2.1 meters up; whoever hangs in a grip is at the end of an arm; and so on: worked out from the moves.)
pub const HOWS: [How; 4] = [
    How { name: "lift", holds: Some("lifts"), held: "lies", place: [0.12, -0.15, 1.97], turn: std::f64::consts::FRAC_PI_2 },
    How { name: "arms", holds: None, held: "lies", place: [0.44, -0.15, 0.93], turn: std::f64::consts::FRAC_PI_2 },
    How { name: "collar", holds: Some("collars"), held: "dangles", place: [0.76, -0.1, 0.07], turn: std::f64::consts::PI },
    How { name: "ride", holds: None, held: "rides", place: [0.37, 0., 0.97], turn: 0. },
];
const LIFT: u8 = 0;
const ARMS: u8 = 1;
#[cfg(test)]
const COLLAR: u8 = 2;

/// How near one has to be, in meters, and how far away somebody who is held can seem to be before it is let go.
const REACH: f64 = 5.;
const LOST: f64 = 60.;
/// Seconds: until somebody who was taken hold of says so; between the start of a throw or a slam and the moment it lets go; and how
/// long nobody is held again by the one it got away from.
const ANSWERS: f64 = 4.;
const LETS_GO: f64 = 0.55;
const SLAMS: f64 = 0.42;
const FREE: f64 = 2.5;
/// Walking faster than that, in meters a second, nobody keeps somebody over its head: it takes it into its arms.
const WALKS: f64 = 1.2;
/// How far somebody is thrown, and across the city.
const THROWS: [f64; 2] = [38., 170.];
/// How long words stand over a head, and how many letters they have at most.
const SPOKEN: f64 = 8.;
const LETTERS: usize = 120;
/// Nobody gives away more than this at once.
const MOST: i64 = 1_000_000;

/// What is said: (its number, its kind, the words).
pub type Word = (u32, u8, String);
/// Said, done ("/me"), about the place ("/do"), or thrown with dice.
const KINDS: [&str; 4] = ["say", "me", "do", "roll"];

struct Hold {
    whom: u8,
    how: u8,
    since: f64,
    /// It lets go then: what happens to the other one, how far that is, and which way.
    ends: Option<(f64, End, f64)>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum End {
    Thrown(f64),
    Slammed,
}

struct Held {
    by: u8,
    how: u8,
}

pub struct Social {
    store: Rc<Store>,
    hold: Option<Hold>,
    held: Option<Held>,
    refuses: Option<(u8, f64)>,
    words: Vec<(Word, f64)>,
    count: u32,
    note: Option<(String, f64)>,
    looked: f64,
}

/// What is to be done after a tick.
#[derive(Default, PartialEq, Debug)]
pub struct Then {
    /// The move the hero makes now (`roles::place`), or that the one it is in is over.
    pub pose: Option<&'static str>,
    pub over: bool,
    /// Cash that came in.
    pub cash: i64,
}

fn far(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|n| (a[n] - b[n]).powi(2)).sum::<f64>().sqrt()
}

/// Where somebody is who is held so by a hero there, and which way it looks.
pub fn place(how: u8, at: [f64; 3], looks: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let how = &HOWS[usize::from(how).min(HOWS.len() - 1)];
    let way = looks[1].atan2(looks[0]);
    let (s, c) = way.sin_cos();
    let [ahead, left, up] = how.place;
    // The game's y goes to the right of its x: left is the other way.
    let turned = way - how.turn;
    ([at[0] + c * ahead + s * left, at[1] + s * ahead - c * left, at[2] + up], [turned.cos(), turned.sin(), 0.])
}

/// Everybody who is held by somebody is there where that one has it, for everybody who looks on. `mine`: this server's own hero, which
/// knows best where it is itself.
pub fn put_in_place(state: &mut State, mine: &State, others: &[State]) {
    let holder = std::iter::once(mine).chain(others).find(|one| one.map == state.map && one.who != state.who && one.holds.is_some_and(|holds| holds.0 == state.who));
    let Some((holder, how)) = holder.and_then(|holder| Some((holder, holder.holds?.1))) else { return };
    if state.refuses == Some(holder.who) {
        return;
    }
    (state.at, state.facing) = place(how, holder.at, holder.facing);
    state.speed = holder.speed;
    // What its own game says of how it moves is that it stands: it goes as fast as whoever has it.
    if state.input.len() >= 8 && holder.input.len() >= 4 {
        state.input[1..4].copy_from_slice(&holder.input[1..4]);
        // It hangs in the air there, and the game would lean and turn somebody who flies.
        for (place, stands) in [(4, 3), (6, 1), (7, 16)] {
            state.input[place] = stands;
        }
    }
}

impl Social {
    pub fn new(store: Rc<Store>) -> Self {
        store.tables(&[CLOSED]);
        Self { store, hold: None, held: None, refuses: None, words: Vec::new(), count: 0, note: None, looked: 0. }
    }

    fn closed(&self) -> bool {
        self.store.one::<(i64,)>("SELECT closed FROM social WHERE slot=?", [self.store.slot()]).is_some_and(|row| row.0 != 0)
    }

    pub fn close(&mut self, yes: bool) {
        self.store.run("INSERT OR REPLACE INTO social(slot,closed) VALUES (?,?)", params![self.store.slot(), i64::from(yes)]);
    }

    fn tell(&mut self, what: String, seconds: f64) {
        self.note = Some((what, clock::now() + seconds));
    }

    /// Takes hold of a friend.
    pub fn grab(&mut self, who: u8, how: &str, mine: &State, others: &[State]) -> Result<&'static str, String> {
        let how = HOWS.iter().position(|one| one.name == how).ok_or("there is no such way to hold somebody")? as u8;
        if self.held.is_some() {
            return Err("somebody holds you".into());
        }
        let friend = others.iter().find(|other| other.who == who && other.map == mine.map && other.alive).ok_or("your friend is not here")?;
        let changes = self.hold.as_ref().is_some_and(|hold| hold.whom == who);
        if !changes && far(friend.at, mine.at) > REACH {
            return Err("your friend is too far away".into());
        }
        if friend.holds.is_some() || others.iter().any(|other| other.holds.is_some_and(|holds| holds.0 == who)) {
            return Err("your friend has its hands full".into());
        }
        self.hold = Some(Hold { whom: who, how, since: clock::now(), ends: None });
        Ok(HOWS[usize::from(how)].holds.unwrap_or(""))
    }

    /// Puts down whom it holds.
    pub fn puts_down(&mut self) -> bool {
        self.hold.take().is_some()
    }

    /// Throws whom it holds that way: `long` across the city. Or slams it into the ground.
    pub fn throw(&mut self, way: f64, long: bool) -> Result<&'static str, String> {
        self.ends(End::Thrown(THROWS[usize::from(long)]), LETS_GO, way).map(|()| "throws")
    }

    pub fn slam(&mut self, way: f64) -> Result<&'static str, String> {
        self.ends(End::Slammed, SLAMS, way).map(|()| "slams")
    }

    fn ends(&mut self, how: End, after: f64, way: f64) -> Result<(), String> {
        let hold = self.hold.as_mut().ok_or("you hold nobody")?;
        if hold.ends.is_none() {
            hold.ends = Some((clock::now() + after, how, way));
        }
        Ok(())
    }

    /// The hero gets away from whoever holds it.
    pub fn breaks_free(&mut self) {
        if let Some(held) = self.held.take() {
            self.refuses = Some((held.by, clock::now() + FREE));
        }
    }

    /// Hands cash to a friend.
    pub fn gives(&mut self, who: u8, cash: i64, has: i64, mine: &State, others: &[State]) -> Result<i64, String> {
        let friend = others.iter().find(|other| other.who == who && other.map == mine.map).ok_or("your friend is not here")?;
        if !(1..=MOST).contains(&cash) || cash > has {
            return Err("you don't have that much".into());
        }
        peers::gives(who, cash);
        let name = friend.name.clone();
        self.tell(format!("You gave {name} ${cash}"), 4.);
        Ok(cash)
    }

    /// Something to stand over the hero's head.
    pub fn says(&mut self, kind: &str, words: &str) -> Result<(), String> {
        let kind = KINDS.iter().position(|one| *one == kind).ok_or("there is no such way to say something")? as u8;
        let words: String = if kind == 3 { format!("rolls {} of 100", 1 + (clock::roll() * 100.) as u32 % 100) } else { words.trim().chars().filter(|letter| !letter.is_control()).take(LETTERS).collect() };
        if words.is_empty() {
            return Err("there is nothing to say".into());
        }
        self.count += 1;
        self.words.push(((self.count, kind, words), clock::now() + SPOKEN));
        if self.words.len() > 3 {
            self.words.remove(0);
        }
        Ok(())
    }

    /// Ten times a second. `speed`: how fast the hero is, in meters a second.
    pub fn tick(&mut self, mine: &State, others: &[State], speed: f64) -> Then {
        let (now, mut then) = (clock::now(), Then::default());
        if now - self.looked < 0.09 {
            return then;
        }
        self.looked = now;
        self.words.retain(|word| now < word.1);
        self.note = self.note.take().filter(|note| now < note.1);
        self.refuses = self.refuses.filter(|refuses| now < refuses.1);
        self.holds(mine, others, speed, now, &mut then);
        self.is_held(mine, others, now, &mut then);
        for (name, cash) in peers::gifts() {
            then.cash += cash;
            self.tell(format!("{name} gave you ${cash}"), 5.);
        }
        peers::is_social(self.hold.as_ref().map(|hold| (hold.whom, hold.how)), self.refuses.map(|refuses| refuses.0), self.words.iter().map(|word| word.0.clone()).collect());
        then
    }

    fn holds(&mut self, mine: &State, others: &[State], speed: f64, now: f64, then: &mut Then) {
        let Some(hold) = self.hold.as_mut() else { return };
        let friend = others.iter().find(|other| other.who == hold.whom && other.map == mine.map && other.alive);
        // Somebody says it does not want to; it went away; or its server is another build that knows nothing of this.
        let gone = friend.is_none_or(|friend| friend.refuses == Some(mine.who) || now - hold.since > ANSWERS && far(friend.at, mine.at) > LOST);
        if gone || !mine.alive || self.held.is_some() {
            self.hold = None;
            then.over = true;
            if gone {
                self.tell("Your friend got away.".into(), 2.5);
            }
            return;
        }
        if hold.how == LIFT && hold.ends.is_none() && speed > WALKS && now - hold.since > 0.6 {
            hold.how = ARMS;
        }
        let Some((_, how, way)) = hold.ends.filter(|ends| now >= ends.0) else { return };
        let whom = hold.whom;
        self.hold = None;
        match how {
            End::Thrown(goes) => peers::strikes(whom, Strike { thrown: Some(way), far: goes, ..Strike::default() }),
            End::Slammed => {
                peers::strikes(whom, Strike { share: 0.04, knocked: true, ..Strike::default() });
                let at = [mine.at[0] + 1.6 * way.cos(), mine.at[1] + 1.6 * way.sin(), mine.at[2]];
                peers::blow(Some(at), 4.5, false);
            }
        }
    }

    fn is_held(&mut self, mine: &State, others: &[State], now: f64, then: &mut Then) {
        let by = others.iter().find(|other| other.map == mine.map && other.holds.is_some_and(|holds| holds.0 == mine.who)).and_then(|other| Some((other.who, other.holds?.1, other.name.clone())));
        match by {
            Some((who, _, _)) if self.refuses.is_some_and(|refuses| refuses.0 == who) => self.held = None,
            Some((who, _, _)) if self.closed() || !mine.alive => {
                self.refuses = Some((who, now + FREE));
                self.held = None;
            }
            Some((who, how, name)) => {
                let how = how.min(HOWS.len() as u8 - 1);
                if self.held.as_ref().is_none_or(|held| (held.by, held.how) != (who, how)) {
                    if self.held.is_none() {
                        self.tell(format!("{name} {}", ["lifts you up!", "takes you in its arms!", "grabs you!", "takes you on its shoulders!"][usize::from(how)]), 3.);
                    }
                    self.held = Some(Held { by: who, how });
                    then.pose = Some(HOWS[usize::from(how)].held);
                }
            }
            None => {
                if self.held.take().is_some() {
                    then.over = true;
                }
            }
        }
    }

    /// What the layer shows and does: who holds the hero, and where that has it; whom it holds; and what everybody here says.
    pub fn said(&self, mine: &State, others: &[State]) -> Json {
        let held = self.held.as_ref().and_then(|held| {
            let by = others.iter().find(|other| other.who == held.by)?;
            let (at, looks) = place(held.how, by.at, by.facing);
            let speed = peers::speed(by);
            Some(json!([held.by, held.how, at, looks[1].atan2(looks[0]), speed, by.name]))
        });
        let holds = self.hold.as_ref().map(|hold| json!([hold.whom, HOWS[usize::from(hold.how)].name, others.iter().find(|other| other.who == hold.whom).map_or("", |other| &other.name)]));
        let words: Vec<Json> = others.iter().filter(|other| other.map == mine.map).map(|other| (other.who, &other.name, other.words.clone())).chain([(mine.who, &mine.name, self.words.iter().map(|word| word.0.clone()).collect())])
            .flat_map(|(who, name, words)| words.into_iter().map(move |word| json!([who, word.0, KINDS[usize::from(word.1).min(3)], word.2, name]))).collect();
        json!({"held": held, "holds": holds, "words": words, "closed": self.closed(), "note": self.note.as_ref().map(|note| &note.0)})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn somebody(who: u8, at: [f64; 3]) -> State {
        State { who, name: format!("Hero {who}"), map: "A".into(), at, facing: [1., 0., 0.], alive: true, input: vec![0; 8], ..State::default() }
    }

    fn social(name: &str) -> (Social, std::path::PathBuf) {
        let path = std::env::temp_dir().join(format!("social-{name}-{}.sqlite3", std::process::id()));
        let store = Rc::new(Store::open(&path).unwrap());
        store.character(2);
        (Social::new(store), path)
    }

    fn tick(social: &mut Social, mine: &State, others: &[State], speed: f64) -> Then {
        social.looked = 0.;
        social.tick(mine, others, speed)
    }

    fn gone(social: Social, path: std::path::PathBuf) {
        drop(social);
        ["", "-wal", "-shm"].iter().for_each(|end| drop(std::fs::remove_file(format!("{}{end}", path.display()))));
    }

    #[test]
    fn whoever_is_held_is_in_the_others_hands() {
        let close = |a: [f64; 3], b: [f64; 3]| far(a, b) < 1e-9;
        // It looks along x: ahead is x, and left is against y.
        let (at, looks) = place(COLLAR, [10., 20., 5.], [1., 0., 0.]);
        assert!(close(at, [10.76, 20.1, 5.07]) && close(looks, [-1., 0., 0.]), "{at:?} {looks:?}");
        let (at, looks) = place(LIFT, [0.; 3], [0., 1., 0.]);
        assert!(close(at, [-0.15, 0.12, 1.97]) && close(looks, [1., 0., 0.]), "{at:?} {looks:?}");
        // For everybody who looks on, whatever its own game says.
        let (mut held, mut holder) = (somebody(2, [50., 50., 0.]), somebody(1, [10., 20., 5.]));
        (holder.holds, holder.speed, holder.input[1]) = (Some((2, COLLAR)), [3., 0., 0.], 77);
        put_in_place(&mut held, &somebody(3, [0.; 3]), &[holder.clone(), somebody(4, [1.; 3])]);
        assert!(close(held.at, [10.76, 20.1, 5.07]) && held.speed == [3., 0., 0.] && held.input[1] == 77);
        let mut free = State { refuses: Some(1), ..somebody(2, [50., 50., 0.]) };
        put_in_place(&mut free, &holder, &[]);
        assert_eq!(free.at, [50., 50., 0.], "it got away");
    }

    #[test]
    fn one_holds_and_throws() {
        let (mut one, path) = social("holds");
        let (me, mut friend) = (somebody(1, [0.; 3]), somebody(2, [2., 0., 0.]));
        assert!(one.grab(2, "lift", &me, &[somebody(2, [20., 0., 0.])]).is_err(), "too far away");
        assert!(one.grab(3, "lift", &me, &[friend.clone()]).is_err() && one.grab(2, "by the hair", &me, &[friend.clone()]).is_err());
        assert_eq!(one.grab(2, "lift", &me, &[friend.clone()]), Ok("lifts"));
        assert_eq!(tick(&mut one, &me, &[friend.clone()], 0.), Then::default());
        assert_eq!(one.said(&me, &[friend.clone()])["holds"], json!([2, "lift", "Hero 2"]));
        // Off it walks: the friend is in its arms now.
        one.hold.as_mut().unwrap().since -= 1.;
        tick(&mut one, &me, &[friend.clone()], 4.);
        assert_eq!(one.hold.as_ref().unwrap().how, ARMS);
        assert_eq!(one.throw(0.5, false), Ok("throws"));
        tick(&mut one, &me, &[friend.clone()], 0.);
        assert!(one.hold.is_some(), "not before the arms are out");
        one.hold.as_mut().unwrap().ends.as_mut().unwrap().0 = 0.;
        tick(&mut one, &me, &[friend.clone()], 0.);
        assert!(one.hold.is_none() && one.throw(0., true).is_err());
        // It gets away: that is told.
        one.grab(2, "collar", &me, &[friend.clone()]).unwrap();
        friend.refuses = Some(1);
        assert!(tick(&mut one, &me, &[friend.clone()], 0.).over && one.hold.is_none() && one.said(&me, &[])["note"] == "Your friend got away.");
        gone(one, path);
    }

    #[test]
    fn the_other_goes_along_or_gets_away() {
        let (mut two, path) = social("held");
        let (me, mut friend) = (somebody(2, [2., 0., 0.]), somebody(1, [0.; 3]));
        friend.holds = Some((2, LIFT));
        assert_eq!(tick(&mut two, &me, &[friend.clone()], 0.), Then { pose: Some("lies"), ..Then::default() });
        assert_eq!(tick(&mut two, &me, &[friend.clone()], 0.), Then::default(), "once is enough");
        let said = two.said(&me, &[friend.clone()]);
        assert!(said["held"][0] == 1 && said["held"][2][2] == 1.97 && said["held"][5] == "Hero 1");
        friend.holds = Some((2, COLLAR));
        assert_eq!(tick(&mut two, &me, &[friend.clone()], 0.).pose, Some("dangles"));
        // It wants to be free, and is for a moment, whatever the other says.
        two.breaks_free();
        assert!(tick(&mut two, &me, &[friend.clone()], 0.).pose.is_none() && two.said(&me, &[friend.clone()])["held"].is_null());
        two.refuses = None;
        tick(&mut two, &me, &[friend.clone()], 0.);
        friend.holds = None;
        assert!(tick(&mut two, &me, &[friend.clone()], 0.).over);
        // Whoever wants none of this is never held.
        two.close(true);
        friend.holds = Some((2, COLLAR));
        assert!(tick(&mut two, &me, &[friend.clone()], 0.).pose.is_none() && two.refuses.unwrap().0 == 1);
        gone(two, path);
    }

    #[test]
    fn words_stand_for_a_while() {
        let (mut one, path) = social("words");
        let me = somebody(1, [0.; 3]);
        assert!(one.says("sing", "la").is_err() && one.says("say", " \n ").is_err());
        one.says("me", &"opens the door ".repeat(20)).unwrap();
        one.says("roll", "").unwrap();
        let said = one.said(&me, &[State { words: vec![(4, 0, "Hello".into())], ..somebody(2, [1.; 3]) }]);
        assert_eq!((&said["words"][0], said["words"].as_array().unwrap().len()), (&json!([2, 4, "say", "Hello", "Hero 2"]), 3));
        assert!(said["words"][1][3].as_str().unwrap().len() <= LETTERS && said["words"][2][3].as_str().unwrap().starts_with("rolls "));
        one.words.iter_mut().for_each(|word| word.1 = 0.);
        tick(&mut one, &me, &[], 0.);
        assert!(one.words.is_empty());
        gone(one, path);
    }
}
