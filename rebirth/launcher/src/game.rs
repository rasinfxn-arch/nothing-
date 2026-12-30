//! Starts the player's own installed DCUO against a private server. Its files are only ever read.
use recorder::locate::exe;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Instant;
use std::{fs, io};

const APP_ID: &str = "24200";

/// Which DCUO is installed: the same mark means the same game.
pub fn mark(game: &Path) -> io::Result<String> {
    Ok(together::game_mark(&fs::read(exe(game))?))
}

/// Whether the server knows this version.
pub fn is_known(game: &Path) -> bool {
    fs::read(exe(game)).is_ok_and(|exe| recorder::session::is_tested(&exe))
}

pub struct Running {
    child: Child,
    pub since: Instant,
}

impl Running {
    pub fn has_ended(&mut self) -> bool {
        !matches!(self.child.try_wait(), Ok(None))
    }

    pub fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        // Closed on purpose: the game's layer must not take it for a crash, and leave its effects out the next time.
        if let Some(folder) = crate::settings::folder() {
            for fresh in ["trying-effects", "trying-engine"] {
                let _ = fs::remove_file(folder.join(fresh));
            }
        }
    }
}

fn args(host: &str, session: &str) -> Vec<String> {
    vec![
        "-installed".into(),
        "-language=en_US".into(),
        "-sessiontype=31".into(),
        format!("-sessionid={session}"),
        // The crash reporter would otherwise call the official one.
        "-recapserverip=127.0.0.1".into(),
        format!("-loginserver={host}:7775-7778"),
        "-STEAM_ENABLED".into(),
    ]
}

/// `host`: an address of this computer, where the server is, or the friend's launcher in its place.
pub fn start(game: &Path, host: &str, session: &str) -> io::Result<Running> {
    let exe = crate::play::prepare(&exe(game))?;
    let mut command = Command::new(&exe);
    command.env("DCUO_MENU", format!("{host}:{}", together::MENU_PORT));
    if let Some(file) = crate::pad::file() {
        command.env("DCUO_PAD", file);
    }
    command.args(args(host, session)).current_dir(exe.parent().unwrap_or(game)).env("SteamAppId", APP_ID).env("SteamGameId", APP_ID)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    Ok(Running { child: command.spawn()?, since: Instant::now() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_only_hears_of_the_private_server() {
        let line = args("127.0.0.2", "ABCDEFGHJKMNPQRS").join(" ");
        assert!(line.contains("-loginserver=127.0.0.2:7775-7778") && line.contains("-recapserverip=127.0.0.1"));
        assert!(!line.to_lowercase().contains("daybreak"));
    }
}
