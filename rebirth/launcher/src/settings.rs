//! What the launcher remembers.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::{env, fs, io};
use together::invite::{new_secret, Secret};

/// The buttons the game shows for a controller.
#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Prompts {
    /// Those of the controller in use.
    #[default]
    Automatic,
    Ps5,
    Ps4,
    Xbox,
    Keyboard,
}

pub const PROMPTS: [(Prompts, &str, &str); 5] = [
    (Prompts::Automatic, "automatic", "Automatic"), (Prompts::Ps5, "ps5", "PS5"), (Prompts::Ps4, "ps4", "PS4"), (Prompts::Xbox, "xbox", "Xbox"), (Prompts::Keyboard, "keyboard", "Keyboard"),
];

impl Prompts {
    pub fn name(self) -> &'static str {
        PROMPTS.iter().find(|one| one.0 == self).map_or("automatic", |one| one.1)
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// This player for good: their heroes on a friend's PC are found by it.
    pub id: String,
    pub name: String,
    /// Whether this PC hosts. Otherwise it joins.
    pub hosts: bool,
    pub game: Option<PathBuf>,
    /// 16 characters the game is started with.
    pub player_key: String,
    /// The code of the host to join.
    pub invite: String,
    /// What makes this host's own code a key.
    pub secret: Secret,
    pub port: u16,
    /// Where this PC is found from outside, if its owner opened it there.
    pub outside: String,
    /// Friends may come in while this PC hosts.
    pub open: bool,
    pub prompts: Prompts,
    pub size: [f32; 2],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            id: together::new_id(), name: String::new(), hosts: true, game: None, player_key: together::new_id(), invite: String::new(), secret: new_secret(), port: together::PORT,
            outside: String::new(), open: true, prompts: Prompts::Automatic, size: crate::SIZE,
        }
    }
}

/// Where settings and heroes are kept. The heroes of the launcher before this one are there too.
pub fn folder() -> Option<PathBuf> {
    // For checks: another place.
    env::var_os("DCRP_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(env::var_os("APPDATA")?).join("dcuo-rebirth")))
}

fn path() -> Option<PathBuf> {
    Some(folder()?.join("rp-dev.json"))
}

/// Whether this launcher was open before.
pub fn are_there() -> bool {
    path().is_some_and(|path| path.is_file())
}

impl Settings {
    pub fn load() -> Self {
        match path().and_then(|path| fs::read(path).ok()) {
            Some(saved) => Self::read(&saved),
            None => Self { game: before(), ..Self::default() },
        }
    }

    fn read(saved: &[u8]) -> Self {
        let mut settings = serde_json::from_slice::<Self>(saved).unwrap_or_default();
        if !together::is_id(&settings.id) {
            settings.id = together::new_id();
        }
        if settings.port == 0 {
            settings.port = together::PORT;
        }
        settings
    }

    pub fn save(&self) -> io::Result<()> {
        let path = path().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no settings folder"))?;
        fs::create_dir_all(path.parent().unwrap_or(&path))?;
        // Written beside it first, so a crash never leaves half a file.
        let part = path.with_extension("tmp");
        fs::write(&part, serde_json::to_vec_pretty(self)?)?;
        fs::rename(part, path)
    }

    pub fn name(&self) -> &str {
        if self.name.trim().is_empty() { "Hero" } else { self.name.trim() }
    }
}

/// Where the launcher before this one found DCUO.
fn before() -> Option<PathBuf> {
    #[derive(Deserialize)]
    struct Before {
        game: Option<PathBuf>,
    }
    serde_json::from_slice::<Before>(&fs::read(folder()?.join("settings.json")).ok()?).ok()?.game
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_saved_is_read_again() {
        let settings = Settings { name: "Robin".into(), hosts: false, invite: "DCRP-X".into(), ..Settings::default() };
        let read = Settings::read(&serde_json::to_vec(&settings).unwrap());
        assert_eq!((read.id, read.name, read.hosts, read.secret, read.invite), (settings.id, settings.name, false, settings.secret, settings.invite));
        // Nothing, or nonsense, gives settings that work.
        for saved in [&b""[..], b"{}", br#"{"id": "../../x", "port": 0}"#] {
            let read = Settings::read(saved);
            assert!(together::is_id(&read.id) && read.port == together::PORT && read.name() == "Hero");
        }
    }
}
