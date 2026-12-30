//! The private servers on this computer: starting, watching and stopping them, and the owner's heroes.
//!
//! A server is the program `dcuo-server` in the `server` folder beside this one, with everything it knows about the game as
//! files in `server/world`. It ends by itself when this program does, because it watches the pipe it was started with.
use serde::Deserialize;
use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Read};
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::{env, fs};

const KEPT_LINES: usize = 300;
const PROGRAM: &str = if cfg!(windows) { "dcuo-server.exe" } else { "dcuo-server" };

/// A hero as `dcuo-server characters` tells it.
#[derive(Clone, Default, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Character {
    pub slot: i64,
    pub name: String,
    pub level: u32,
    pub power: String,
    pub weapon: String,
    pub movement: String,
    pub place: String,
    pub team: String,
    pub last: bool,
}

#[derive(Default)]
struct Output {
    lines: VecDeque<String>,
    ready: bool,
    /// The last thing it said to whoever started it. What it only writes down is not that.
    last: Option<String>,
}

impl Output {
    fn add(&mut self, line: &str, said: bool) {
        if line == "READY" {
            self.ready = true;
        } else if !line.is_empty() {
            if self.lines.len() == KEPT_LINES {
                self.lines.pop_front();
            }
            self.lines.push_back(line.into());
            if said && !line.starts_with("NEWS ") {
                self.last = Some(line.into());
            }
        }
    }
}

pub struct Running {
    child: Child,
    output: Arc<Mutex<Output>>,
}

/// The folder with the server, or DCUO_SERVER_DIR for people working on it. Friends' launchers have none.
pub fn folder() -> Option<PathBuf> {
    let beside = env::current_exe().ok().and_then(|program| Some(program.parent()?.join("server")));
    env::var_os("DCUO_SERVER_DIR").map(PathBuf::from).into_iter().chain(beside).find(|folder| folder.join(PROGRAM).is_file() && folder.join("world").is_dir())
}

/// The owner's heroes. They are kept with the settings, so a new build doesn't lose them.
pub fn players() -> io::Result<PathBuf> {
    Ok(crate::settings::folder().ok_or_else(|| io::Error::other("no folder for saved heroes"))?.join("players.sqlite3"))
}

fn command(what: &str, players: &Path) -> io::Result<Command> {
    let server = folder().ok_or_else(|| io::Error::other("This launcher can only join: the server isn't in its folder."))?;
    fs::create_dir_all(players.parent().unwrap_or(players))?;
    let mut command = Command::new(server.join(PROGRAM));
    command.arg(what).arg("--players").arg(players).arg("--world").arg(server.join("world")).current_dir(&server);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // no console window
    }
    Ok(command)
}

pub fn characters() -> io::Result<Vec<Character>> {
    let done = command("characters", &players()?)?.stdin(Stdio::null()).output()?;
    if !done.status.success() {
        return Err(io::Error::other(String::from_utf8_lossy(&done.stderr).lines().last().unwrap_or("the server program failed").to_owned()));
    }
    Ok(serde_json::from_slice(&done.stdout)?)
}

pub struct Start<'a> {
    /// The owner's DCGAME.EXE.
    pub exe: &'a Path,
    /// Which player it is for: 1 is the owner, whose game finds it where it listens. A friend's game is told 127.0.0.`who`.
    pub who: u8,
    /// Where it listens.
    pub at: Ipv4Addr,
    pub players: PathBuf,
    /// This player's computer has the moves of this server's own.
    pub extras: bool,
}

impl Running {
    pub fn start(start: Start, wake: impl Fn() + Send + Sync + 'static) -> io::Result<Self> {
        let mut command = command("up", &start.players)?;
        command.env("DCUO_GAME_EXE", start.exe).env("DCUO_HOST", start.at.to_string()).env("DCUO_TOLD", if start.who == 1 { start.at.to_string() } else { format!("127.0.0.{}", start.who) }).env("DCUO_PEERS", start.who.to_string());
        if !start.extras {
            // The server looks there for what the player's game has.
            command.env("DCUO_CONTENT", start.players.with_file_name("none"));
        }
        let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        let output = Arc::new(Mutex::new(Output::default()));
        let wake = Arc::new(wake);
        let pipes: [Option<Box<dyn Read + Send>>; 2] = [child.stdout.take().map(|pipe| Box::new(pipe) as _), child.stderr.take().map(|pipe| Box::new(pipe) as _)];
        for (from, said) in pipes.into_iter().zip([true, false]).filter_map(|(from, said)| Some((from?, said))) {
            let (to, wake) = (output.clone(), wake.clone());
            std::thread::spawn(move || {
                for line in BufReader::new(from).split(b'\n').map_while(Result::ok) {
                    let line = String::from_utf8_lossy(&line).trim_end().to_owned();
                    let Ok(mut out) = to.lock() else { return };
                    out.add(&line, said);
                    drop(out);
                    if line == "READY" {
                        wake();
                    }
                }
                wake();
            });
        }
        Ok(Self { child, output })
    }

    pub fn ready(&self) -> bool {
        self.output.lock().is_ok_and(|output| output.ready)
    }

    pub fn log(&self) -> String {
        self.output.lock().map(|output| output.lines.iter().map(String::as_str).collect::<Vec<_>>().join("\n")).unwrap_or_default()
    }

    /// Why it ended, once it has.
    pub fn ended(&mut self) -> Option<String> {
        self.child.try_wait().ok().flatten()?;
        Some(self.output.lock().ok().and_then(|output| output.last.clone()).unwrap_or_else(|| "it didn't say why".into()))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // Closing its input asks it to stop.
        drop(self.child.stdin.take());
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_it_says_is_a_reason() {
        let mut out = Output::default();
        out.add("    door: somewhere", false);
        out.add("NEWS 22:41 Loading the world.", true);
        assert!(out.last.is_none() && !out.ready);
        out.add("Another server is already running on this PC.", true);
        out.add("    mission: The Awakening", false);
        assert_eq!(out.last.as_deref(), Some("Another server is already running on this PC."));
        out.add("READY", true);
        assert!(out.ready && out.lines.len() == 4);
    }
}
