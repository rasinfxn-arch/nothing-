//! Playing a role: the moves of the page RP Animations (sitting, talking, sleeping ...), how a hero hangs in the air and lands,
//! and the moves anybody can put on the bar whatever its power is. All of it is in `roles.json`, made by `tools/roles.py`.
use crate::avatar::{Animation, Pick, NO_ANIMATION};
use crate::spells::PLAY;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::LazyLock;

/// One part of a move: the game's number for its animation, and how many seconds it takes.
#[derive(Deserialize, Clone, Copy)]
pub struct Part(pub u32, pub f64);

/// A move: how it begins, what goes on until the hero does something else, and how it ends.
#[derive(Deserialize)]
pub struct Move {
    pub name: String,
    pub first: Option<Part>,
    pub on: Option<Part>,
    pub last: Option<Part>,
}

/// A move for the bar. It does nothing but look good.
#[derive(Deserialize)]
pub struct Shown {
    pub id: u32,
    pub name: String,
    /// The move it is, for one that holds its pose until the hero does something else.
    pub holds: String,
}

#[derive(Deserialize)]
pub struct Roles {
    pub hovers: Vec<Pick>,
    pub landings: Vec<Pick>,
    /// Ways to walk.
    pub gaits: Vec<Pick>,
    /// How to block, and how to stand while light comes out of one's eyes.
    pub blocks: Vec<Pick>,
    pub eyes: Vec<Pick>,
    /// By group.
    pub moves: Vec<(String, Vec<Move>)>,
    /// Which of them is for what: "sit", "open", "roll" ...
    #[serde(rename = "for")]
    pub uses: HashMap<String, String>,
    pub iconic: Vec<Shown>,
}

world! {
    pub static ROLES: Roles = "roles.json";
}

world! {
    /// Where one can sit, by map (`tools/seats.py`): x, y and height, the way one looks in degrees, half the width, 1 with a back,
    /// and how high the ground is there.
    pub static SEATS: HashMap<String, Vec<[f32; 7]>> = "seats.json.gz";
}

/// The abilities that play these moves are numbered from here on, three for each: how it begins, what goes on, how it ends.
/// (The game has moves that go on by themselves, but it ends them for its own hero as nobody holds a button. So what goes on is
/// a long move here, and is started again before it is over.)
pub const FIRST: u32 = PLAY + 10_000;
/// Each part begins this long before the one before it is over, in seconds: they go over into each other.
const OVERLAPS: f64 = 0.2;

/// All of them in one row: what the game plays for each number from `FIRST` on, and how long that takes.
static ALL: LazyLock<Vec<Option<(Animation, f64)>>> = LazyLock::new(|| {
    ROLES.moves.iter().flat_map(|group| &group.1).flat_map(|one| [one.first, one.on, one.last].map(|part| part.map(|part| ((part.0, one.name.clone(), String::new(), NO_ANIMATION, NO_ANIMATION), part.1)))).collect()
});

/// The animation an ability of these plays.
pub fn played(ability: u32) -> Option<&'static Animation> {
    Some(&ALL.get(ability.checked_sub(FIRST)? as usize)?.as_ref()?.0)
}

/// A move by its place in the list: the abilities that play its parts, each with the seconds until the next has to start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Role {
    pub first: Option<(u32, f64)>,
    pub on: Option<(u32, f64)>,
    pub last: Option<(u32, f64)>,
}

pub fn role(place: usize) -> Option<Role> {
    let part = |n: usize| ALL.get(3 * place + n)?.as_ref().map(|part| (FIRST + (3 * place + n) as u32, (part.1 - OVERLAPS).max(0.1)));
    let role = Role { first: part(0), on: part(1), last: part(2) };
    role.first.or(role.on).map(|_| role)
}

/// The last button of the bar that was for a move that holds its pose: the place of that move. The fights hear of the button, and
/// the menu's part of the server keeps moves going.
static HOLDS: std::sync::Mutex<Option<Option<usize>>> = std::sync::Mutex::new(None);

/// The hero used an ability, of the bar or with its weapon. Whatever else it does ends a pose.
pub fn pressed(ability: u32) {
    if let Ok(mut holds) = HOLDS.lock() {
        *holds = Some(ROLES.iconic.iter().find(|one| one.id == ability && !one.holds.is_empty()).and_then(|one| place(&one.holds)));
    }
}

/// What it did, told once: a move that holds its pose, by its place, or anything else.
pub fn held() -> Option<Option<usize>> {
    HOLDS.lock().ok()?.take()
}

/// The group a move is in.
pub fn group(place: usize) -> &'static str {
    let mut all = 0;
    ROLES.moves.iter().find(|group| {
        all += group.1.len();
        place < all
    }).map_or("", |group| group.0.as_str())
}

/// The place of a move that is for something, or has this name.
pub fn place(word: &str) -> Option<usize> {
    let name = ROLES.uses.get(word).map_or(word, String::as_str);
    ROLES.moves.iter().flat_map(|group| &group.1).position(|one| one.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_move_can_be_played_and_ended() {
        crate::data::set_folder(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world"));
        let many: usize = ROLES.moves.iter().map(|group| group.1.len()).sum();
        let mut numbers = Vec::new();
        for place in 0..many {
            let role = role(place).unwrap();
            for (ability, seconds) in [role.first, role.on, role.last].into_iter().flatten() {
                assert!(seconds >= 0.1 && crate::spells::row(ability).is_some_and(|row| row[..4] == ability.to_be_bytes()));
                numbers.push(played(ability).unwrap().0);
            }
            // What goes on is not started all the time.
            assert!(role.on.is_none_or(|on| on.1 > 7.));
        }
        // No animation stands for two moves.
        let all = numbers.len();
        numbers.sort_unstable();
        numbers.dedup();
        assert_eq!(numbers.len(), all);
        assert!(role(many).is_none() && played(FIRST + 3 * many as u32).is_none());
        for word in ["sit", "open", "kick", "barrier", "arrest", "thrown", "crashed", "roll", "slide", "knocked", "button"] {
            assert!(place(word).is_some(), "{word}");
        }
        assert_eq!(place("Serious Crouch").and_then(role).map(|role| role.first.is_none() && role.on.is_some()), Some(true));
        // What holds on the bar is one of the moves, and goes on.
        assert!(ROLES.iconic.iter().filter(|one| !one.holds.is_empty()).all(|one| place(&one.holds).and_then(role).is_some_and(|role| role.on.is_some())));
        println!("roles: {many} moves, {} for the bar", ROLES.iconic.len());
    }
}
