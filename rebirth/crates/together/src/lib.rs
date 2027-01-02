//! Playing together on one computer's private server.
//!
//! The host's launcher listens on one port. A friend's launcher calls it, proves with the invite code that it belongs, and
//! then carries everything its DCUO says to the host and back, protected on the way. On the friend's computer the server
//! seems to be right there, at an address that never leaves it (127.0.0.2 and so on); on the host's computer the friend has
//! a server of their own (`room`).
//!
//! invite: the code. seal: the protected connection. fast: the short way beside it for the game's packets. build: which files make a build. host, join: the two ends.
pub mod build;
mod fast;
pub mod host;
pub mod invite;
pub mod join;
pub mod seal;

use serde::{Deserialize, Serialize};

/// Where on the host's computer a friend's server is.
pub fn room(who: u8) -> std::net::Ipv4Addr {
    std::net::Ipv4Addr::new(127, 0, 77, who)
}

/// The port the host listens on.
pub const PORT: u16 = 20780;
/// What the game talks to: the login server, the game server and one server for each of the areas (server/src/up.rs), and
/// the port of the in-game menu. Nothing else on the host's computer can be reached.
pub const GAME_PORTS: [u16; 10] = [7775, 7776, 7777, 7778, 20800, 20900, 20901, 20902, 20903, 20904];
pub const MENU_PORT: u16 = 20790;

/// The first byte of everything that is sent.
pub(crate) const TALK: u8 = 0;
pub(crate) const PACKET: u8 = 1;
pub(crate) const MENU_OPEN: u8 = 2;
pub(crate) const MENU_DATA: u8 = 3;
pub(crate) const MENU_CLOSE: u8 = 4;
pub(crate) const FILE: u8 = 5;

/// Who somebody is. The id is made up once by their launcher and only used to find their heroes again.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Me {
    pub id: String,
    pub name: String,
    /// The build they have (`build::Build::id`), and which DCUO, as `game_mark` says it.
    pub build: String,
    pub game: String,
    /// They have the moves of this server's own, which are made on every computer from its own DCUO (`Extras`).
    #[serde(default)]
    pub extras: bool,
    /// When what those are made from was put together (`host::Pack`), 0 without any. None: a launcher that can't get it.
    #[serde(default)]
    pub pack: Option<u64>,
    /// They only want to know which build is the newest.
    #[serde(default)]
    pub looks: bool,
}

/// What the two launchers say to each other.
#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Talk {
    Hello(Me),
    /// Come in: the last number of the address, and the host's name.
    Welcome { who: u8, host: String },
    /// Another build is needed, or was asked about.
    Build(build::Build),
    /// The host's pack of the crew's own files is newer.
    Pack(build::Build),
    No(String),
    /// Which of the build's files to send.
    Want(usize),
    Ping(u64),
    Pong(u64),
}

pub(crate) fn talk(said: &Talk) -> Vec<u8> {
    let mut out = vec![TALK];
    out.extend(serde_json::to_vec(said).unwrap_or_default());
    out
}

/// An id is used in the name of a file, so it is only what `new_id` makes.
pub fn is_id(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|byte| invite::LETTERS.contains(&byte))
}

pub fn new_id() -> String {
    let mut raw = [0; 16];
    getrandom::fill(&mut raw).expect("the system has no source of randomness");
    raw.iter().map(|byte| invite::LETTERS[usize::from(byte & 31)] as char).collect()
}

/// A name as it may be shown: short, without anything that isn't a letter, a number or in between.
pub fn clean_name(name: &str) -> String {
    let name: String = name.chars().filter(|letter| letter.is_alphanumeric() || " -_.'".contains(*letter)).take(24).collect();
    if name.trim().is_empty() { "Friend".into() } else { name.trim().into() }
}

/// Which DCUO somebody has, without saying anything else about it: two of the same can play together.
pub fn game_mark(exe: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(exe).iter().take(8).map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_and_names_are_harmless() {
        let id = new_id();
        assert!(is_id(&id) && id != new_id());
        for bad in ["", "..\\..\\players", "ABCDEFGHJKMNPQR", "ABCDEFGHJKMNPQR/", "abcdefghjkmnpqrs"] {
            assert!(!is_id(bad), "{bad}");
        }
        assert_eq!(clean_name("  Rob\n\u{202e}in / 7 "), "Robin  7");
        assert_eq!(clean_name("<>"), "Friend");
        assert_eq!(clean_name(&"x".repeat(90)).len(), 24);
    }
}
