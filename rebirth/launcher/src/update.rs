//! Swaps a new build in beside the running one. The new files wait in `.update/new`, the ones they replace go to
//! `.update/old`, and those come back if the new version doesn't open its window. Heroes and settings are elsewhere.
//!
//! Where a new build comes from: GitHub makes the final one out of everybody's changes. Where the crew's project is, `final.ps1`
//! brings it here, into a folder of the same name with ".new" at its end. Everybody else gets it from the host (together::join).
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use std::{env, fs, io, thread};
use together::build::Build;

pub const PROGRAM: &str = "DCUO RP -Dev-.exe";

/// The build in a folder. What the crew's own files are made from goes its own way (`extras`), so two launchers are the same with or without.
pub fn build(folder: &Path) -> io::Result<Build> {
    Build::without(folder, &["extras"])
}

/// Written last by whoever puts a new build beside this one: without it the build isn't whole yet.
const WHOLE: &str = ".whole";
/// How often GitHub is asked for a newer final build.
const ASK: Duration = Duration::from_secs(5 * 60);
/// How long the new version may take to show its window.
pub const PATIENCE: Duration = Duration::from_secs(60);

fn names(folder: &Path) -> io::Result<Vec<String>> {
    fs::read_dir(folder)?.map(|entry| entry?.file_name().into_string().map_err(|_| io::Error::other("a file name isn't readable"))).collect()
}

/// Windows refuses for a moment while something still reads the file, such as a virus scanner.
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    for _ in 0..20 {
        match fs::rename(from, to) {
            Err(why) if why.kind() == io::ErrorKind::PermissionDenied => thread::sleep(Duration::from_millis(150)),
            done => return done,
        }
    }
    fs::rename(from, to)
}

fn copy(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        if entry.file_name() == WHOLE {
            continue;
        }
        let to = to.join(entry.file_name());
        if entry.file_type()?.is_dir() { copy(&entry.path(), &to)? } else { fs::copy(entry.path(), to).map(drop)? }
    }
    Ok(())
}

/// The folder this launcher is in.
#[derive(Clone)]
pub struct Install(pub PathBuf);

impl Install {
    /// Only a folder that looks like one of ours is ever changed.
    pub fn here() -> Option<Self> {
        let program = env::current_exe().ok()?;
        let folder = program.parent()?;
        (program.file_name()? == PROGRAM && folder.join("ingame.dll").is_file()).then(|| Self(folder.to_owned()))
    }

    /// It came to somebody as a friend's: then it opens for joining, the first time. (`pack_rp.ps1` puts the note into the zip; what
    /// begins with a dot is no part of a build.)
    pub fn is_a_friends(&self) -> bool {
        self.0.join(".friend").is_file()
    }

    pub fn update(&self, name: &str) -> PathBuf {
        self.0.join(".update").join(name)
    }

    /// The script that brings the final build, if this folder lies in the crew's project.
    fn final_script(&self) -> Option<PathBuf> {
        let project = self.0.parent()?;
        let script = project.join("final.ps1");
        (script.is_file() && project.join(".git").exists()).then_some(script)
    }

    /// Lets that script look whether GitHub made a newer final build, and waits until it lies beside this one. Nothing happens on
    /// a PC without the project, and nothing goes wrong without the internet: then there is just no newer one.
    pub fn bring_final(&self) {
        static ASKED: Mutex<Option<Instant>> = Mutex::new(None);
        let Some(script) = self.final_script() else { return };
        // One at a time: whoever asks in the meantime waits for the same answer.
        let mut asked = ASKED.lock().unwrap_or_else(|broken| broken.into_inner());
        if asked.is_some_and(|since| since.elapsed() < ASK) {
            return;
        }
        let mut shell = Command::new("powershell.exe");
        shell.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(script).arg("-Quiet").arg("-Beside").arg(&self.0);
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut shell, 0x0800_0000); // no window
        let _ = shell.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        *asked = Some(Instant::now());
    }

    /// The new build that waits beside this one, on a PC with the project.
    pub fn waiting(&self) -> Option<PathBuf> {
        let beside = self.0.with_file_name(format!("{}.new", self.0.file_name()?.to_str()?));
        (beside.join(WHOLE).is_file() && beside.join(PROGRAM).is_file()).then_some(beside)
    }

    /// Starts with an empty `.update`. Fails when the folder can't be written to.
    pub fn begin(&self) -> io::Result<()> {
        match fs::remove_dir_all(self.0.join(".update")) {
            Err(why) if why.kind() != io::ErrorKind::NotFound => return Err(why),
            _ => fs::create_dir(self.0.join(".update"))?,
        }
        // Everything is replaced by renaming inside this folder, so this is the permission that counts.
        fs::write(self.update("test"), "")?;
        rename(&self.update("test"), &self.0.join(".update-test"))?;
        fs::remove_file(self.0.join(".update-test"))
    }

    /// Takes the build that waits beside this one.
    pub fn take(&self, waiting: &Path) -> io::Result<()> {
        copy(waiting, &self.update("new"))?;
        if build(&self.update("new"))?.id != build(waiting)?.id {
            return Err(io::Error::other("The new build couldn't be copied."));
        }
        Ok(())
    }

    /// Puts the new files in place, the program last.
    pub fn swap(&self) -> io::Result<()> {
        let mut list = names(&self.update("new"))?;
        if !list.iter().any(|name| name == PROGRAM) {
            return Err(io::Error::other("The new build has no launcher in it."));
        }
        list.sort_by_key(|name| name == PROGRAM);
        fs::create_dir_all(self.update("old"))?;
        fs::write(self.update("names"), serde_json::to_vec(&list)?)?;
        let moved = list.iter().try_for_each(|name| {
            let now = self.0.join(name);
            if fs::symlink_metadata(&now).is_ok() {
                rename(&now, &self.update("old").join(name))?;
            }
            rename(&self.update("new").join(name), &now)
        });
        moved.inspect_err(|_| drop(self.restore()))
    }

    /// Undoes `swap`, however far it got.
    pub fn restore(&self) -> io::Result<()> {
        let list: Vec<String> = serde_json::from_slice(&fs::read(self.update("names"))?)?;
        for name in &list {
            let (now, new, old) = (self.0.join(name), self.update("new").join(name), self.update("old").join(name));
            if fs::symlink_metadata(&new).is_err() && fs::symlink_metadata(&now).is_ok() {
                rename(&now, &new)?;
            }
            if fs::symlink_metadata(&old).is_ok() {
                rename(&old, &now)?;
            }
        }
        fs::remove_file(self.update("names"))
    }

    /// The power went out in the middle of a swap.
    pub fn half_done(&self) -> bool {
        self.update("names").is_file() && names(&self.update("new")).is_ok_and(|names| !names.is_empty())
    }

    /// Opens the new version, which says with a file that its window is there.
    pub fn open(&self) -> io::Result<Child> {
        Command::new(self.0.join(PROGRAM)).current_dir(&self.0).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()
    }

    pub fn has_opened(&self) -> bool {
        // Its cleaning up may already have taken the note away again.
        self.update("started").is_file() || !self.update("names").is_file()
    }

    /// The window is there: the old version is not needed any more.
    pub fn finish(&self) {
        if !self.0.join(".update").is_dir() {
            return;
        }
        let _ = fs::write(self.update("started"), "");
        let _ = fs::remove_file(self.update("names"));
        // The old program can't be deleted until it has closed.
        for _ in 0..40 {
            if fs::remove_dir_all(self.0.join(".update")).is_ok() {
                break;
            }
            thread::sleep(Duration::from_millis(250));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(at: &Path, files: &[(&str, &str)]) {
        for (name, text) in files {
            fs::create_dir_all(at.join(name).parent().unwrap()).unwrap();
            fs::write(at.join(name), text).unwrap();
        }
    }

    fn read(at: PathBuf) -> String {
        fs::read_to_string(at).unwrap_or_else(|_| "-".into())
    }

    /// An installed old version, and a new one beside it.
    fn ready(name: &str) -> (PathBuf, Install) {
        let all = env::temp_dir().join(format!("dcrp-update-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&all);
        put(&all.join("it"), &[(PROGRAM, "old"), ("server/world/a.json", "old"), ("notes.txt", "mine"), ("ingame.dll", "old")]);
        put(&all.join("it.new"), &[(PROGRAM, "new"), ("server/world/a.json", "new"), ("ingame.dll", "new")]);
        let install = Install(all.join("it"));
        assert!(install.waiting().is_none(), "it isn't whole yet");
        put(&all.join("it.new"), &[(WHOLE, "")]);
        install.begin().unwrap();
        install.take(&install.waiting().unwrap()).unwrap();
        (all, install)
    }

    fn state(install: &Install) -> [String; 4] {
        [PROGRAM, "server/world/a.json", "ingame.dll", "notes.txt"].map(|name| read(install.0.join(name)))
    }

    #[test]
    fn a_new_build_goes_in_and_back_out() {
        let (all, install) = ready("swap");
        install.swap().unwrap();
        assert_eq!(state(&install), ["new", "new", "new", "mine"]);
        assert!(!install.half_done() && !install.0.join(WHOLE).exists());
        install.restore().unwrap();
        assert_eq!(state(&install), ["old", "old", "old", "mine"]);
        install.swap().unwrap();
        assert!(!install.has_opened());
        install.finish();
        assert!(install.has_opened() && !install.0.join(".update").exists());
        assert_eq!(state(&install), ["new", "new", "new", "mine"]);
        fs::remove_dir_all(all).unwrap();
    }

    #[test]
    fn only_a_folder_in_the_project_asks_github() {
        let (all, install) = ready("final");
        assert!(install.final_script().is_none());
        put(&all, &[("final.ps1", "")]);
        assert!(install.final_script().is_none(), "a script alone could be anybody's");
        fs::create_dir(all.join(".git")).unwrap();
        assert_eq!(install.final_script(), Some(all.join("final.ps1")));
        fs::remove_dir_all(all).unwrap();
    }

    #[test]
    fn a_swap_that_breaks_off_is_undone() {
        let (all, install) = ready("broken");
        // The power goes out with only the server moved.
        fs::create_dir(install.update("old")).unwrap();
        fs::write(install.update("names"), serde_json::to_vec(&["server", "ingame.dll", PROGRAM]).unwrap()).unwrap();
        fs::rename(install.0.join("server"), install.update("old/server")).unwrap();
        assert!(install.half_done());
        install.restore().unwrap();
        assert_eq!(state(&install), ["old", "old", "old", "mine"]);
        // Half a build is not taken at all.
        fs::remove_file(install.update("new").join(PROGRAM)).unwrap();
        assert!(install.swap().is_err());
        assert_eq!(state(&install), ["old", "old", "old", "mine"]);
        fs::remove_dir_all(all).unwrap();
    }
}
