//! The folder the game is started from: links to the player's own installed game, plus our in-game layer.
//!
//! Nothing is ever written to the installed game, so the official one never loads anything of ours.
use std::path::{Path, PathBuf};
use std::{env, fs, io};

/// The controller library the game asks for. Ours goes in under this name and passes on what it doesn't handle.
const LAYER: &str = "xinput1_3.dll";

/// The in-game layer from the download, or DCUO_INGAME for people working on it.
fn layer() -> Option<PathBuf> {
    let beside = env::current_exe().ok().and_then(|p| Some(p.parent()?.join("ingame.dll")));
    env::var_os("DCUO_INGAME").map(PathBuf::from).into_iter().chain(beside).find(|p| p.is_file())
}

/// Makes or refreshes the folder and returns the game program in it. Without the layer, the installed program is used.
pub fn prepare(exe: &Path) -> io::Result<PathBuf> {
    let (Some(layer), Some(base)) = (layer(), crate::settings::folder()) else { return Ok(exe.to_owned()) };
    let missing = || io::Error::other("the game folder looks incomplete");
    // <game>/UNREAL3/BINARIES/WIN64/DCGAME.EXE, and the game looks for its content from there.
    let programs = exe.parent().ok_or_else(missing)?;
    let binaries = programs.parent().ok_or_else(missing)?;
    let content = binaries.parent().ok_or_else(missing)?;
    let name = |p: &Path| p.file_name().map(PathBuf::from).ok_or_else(missing);
    let to = base.join("play").join(name(content)?);
    // Files of our own beside the game's: what is in this folder stands where the same path is in the game's.
    let own = env::var_os("DCUO_CONTENT").map(PathBuf::from).unwrap_or_else(|| base.join("content"));
    overlay(content, &to, &own, Some(binaries))?;
    let to = to.join(name(binaries)?);
    mirror(binaries, &to, Some(programs))?;
    let to = to.join(name(programs)?);
    mirror(programs, &to, None)?;
    // More files for beside the program, such as a graphics mod.
    if let Some(extra) = env::var_os("DCUO_GAME_FILES") {
        for entry in fs::read_dir(extra)?.flatten() {
            link(&entry.path(), &to.join(entry.file_name()))?;
        }
    }
    let ours = to.join(LAYER);
    let new = fs::read(layer)?;
    if fs::read(&ours).ok().as_ref() != Some(&new) {
        let _ = fs::remove_file(&ours);
        fs::write(&ours, new)?;
    }
    Ok(to.join(name(exe)?))
}

/// Links everything in `from` into `to`, except one folder that gets its own copy, and drops links to things that are gone.
fn mirror(from: &Path, to: &Path, except: Option<&Path>) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for old in fs::read_dir(to)?.flatten() {
        if fs::symlink_metadata(from.join(old.file_name())).is_err() && !old.file_name().eq_ignore_ascii_case(LAYER) {
            unlink(&old.path());
        }
    }
    for entry in fs::read_dir(from)?.flatten() {
        if Some(entry.path().as_path()) != except && !entry.file_name().eq_ignore_ascii_case(LAYER) {
            link(&entry.path(), &to.join(entry.file_name()))?;
        }
    }
    Ok(())
}

/// Whether this is a link to a folder. Nothing may ever be written behind one: that is the player's game.
fn is_link(at: &Path) -> bool {
    #[cfg(windows)]
    return fs::symlink_metadata(at).is_ok_and(|m| std::os::windows::fs::MetadataExt::file_attributes(&m) & 0x400 != 0);
    #[cfg(not(windows))]
    fs::symlink_metadata(at).is_ok_and(|m| m.is_symlink())
}

/// Takes away a folder made here, with the links in it. What they point to stays.
fn clear(at: &Path) -> io::Result<()> {
    if !is_link(at) && at.is_dir() {
        for entry in fs::read_dir(at)?.flatten() {
            clear(&entry.path())?;
        }
    }
    unlink(at);
    Ok(())
}

/// Like `mirror`, but where `ours` has something at the same place, that is there instead, or as well. Folders on the way
/// to it become real ones with links in them.
fn overlay(from: &Path, to: &Path, ours: &Path, except: Option<&Path>) -> io::Result<()> {
    if is_link(to) {
        unlink(to);
    }
    fs::create_dir_all(to)?;
    let theirs = |name: &std::ffi::OsStr| fs::symlink_metadata(from.join(name)).is_ok();
    for old in fs::read_dir(to)?.flatten() {
        if !theirs(&old.file_name()) && !ours.join(old.file_name()).exists() {
            clear(&old.path())?;
        }
    }
    for entry in fs::read_dir(from).into_iter().flatten().flatten() {
        let (name, at) = (entry.file_name(), to.join(entry.file_name()));
        if Some(entry.path().as_path()) == except || ours.join(&name).exists() {
            continue;
        }
        if at.is_dir() && !is_link(&at) {
            clear(&at)?;
        }
        link(&entry.path(), &at)?;
    }
    for entry in fs::read_dir(ours).into_iter().flatten().flatten() {
        let (name, at) = (entry.file_name(), to.join(entry.file_name()));
        if entry.path().is_dir() {
            overlay(&from.join(&name), &at, &entry.path(), None)?;
        } else {
            let new = fs::read(entry.path())?;
            if fs::read(&at).ok().as_ref() != Some(&new) {
                // Never into the file that is there: it can be a second name of the game's own.
                unlink(&at);
                fs::write(&at, new)?;
            }
        }
    }
    Ok(())
}

/// Removes a link, and only the link: what it points to is the player's game.
fn unlink(at: &Path) {
    // This only takes a link or an empty folder. (junction::exists says no when the folder behind it is gone.)
    #[cfg(windows)]
    if fs::symlink_metadata(at).is_ok_and(|m| std::os::windows::fs::MetadataExt::file_attributes(&m) & 0x10 != 0) {
        let _ = fs::remove_dir(at);
        return;
    }
    let _ = fs::remove_file(at);
}

#[cfg(not(windows))]
fn link(from: &Path, to: &Path) -> io::Result<()> {
    if fs::read_link(to).is_ok_and(|now| now == from) {
        return Ok(());
    }
    unlink(to);
    std::os::unix::fs::symlink(from, to)
}

/// Windows lets only administrators make symbolic links, but anyone can make a junction or a second name for a file.
#[cfg(windows)]
fn link(from: &Path, to: &Path) -> io::Result<()> {
    if from.is_dir() {
        if junction::get_target(to).is_ok_and(|now| now == from) {
            return Ok(());
        }
        unlink(to);
        return junction::create(from, to);
    }
    let same = |a: &fs::Metadata, b: &fs::Metadata| a.len() == b.len() && a.modified().ok() == b.modified().ok();
    if fs::metadata(to).is_ok_and(|now| fs::metadata(from).is_ok_and(|f| same(&now, &f))) {
        return Ok(());
    }
    unlink(to);
    // A second name only works on the same drive.
    fs::hard_link(from, to).or_else(|_| fs::copy(from, to).map(drop))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirrors_a_game_and_leaves_it_alone() {
        let base = env::temp_dir().join(format!("dcuo-play-test-{}", std::process::id()));
        let (game, copy) = (base.join("game"), base.join("copy"));
        fs::create_dir_all(game.join("CONTENT")).unwrap();
        fs::create_dir_all(game.join("BINARIES")).unwrap();
        fs::write(game.join("CONTENT/a.upk"), "a").unwrap();
        fs::write(game.join("GAME.EXE"), "one").unwrap();
        for _ in 0..2 {
            mirror(&game, &copy, Some(&game.join("BINARIES"))).unwrap();
            assert_eq!(fs::read_to_string(copy.join("CONTENT/a.upk")).unwrap(), "a");
            assert_eq!(fs::read_to_string(copy.join("GAME.EXE")).unwrap(), "one");
            assert!(!copy.join("BINARIES").exists());
        }
        // Files of ours: one more, and one in place of the game's. The game itself stays as it was, also when they go again.
        let ours = base.join("ours");
        fs::create_dir_all(game.join("CONTENT/SOUND")).unwrap();
        fs::write(game.join("CONTENT/SOUND/s.upk"), "s").unwrap();
        fs::create_dir_all(ours.join("CONTENT/NEW")).unwrap();
        fs::write(ours.join("CONTENT/NEW/n.upk"), "n").unwrap();
        fs::write(ours.join("CONTENT/a.upk"), "ours").unwrap();
        let read = |at: PathBuf| fs::read_to_string(at).unwrap_or_default();
        for _ in 0..2 {
            overlay(&game, &copy, &ours, Some(&game.join("BINARIES"))).unwrap();
            assert_eq!((read(copy.join("CONTENT/a.upk")), read(copy.join("CONTENT/NEW/n.upk")), read(copy.join("CONTENT/SOUND/s.upk"))), ("ours".into(), "n".into(), "s".into()));
            assert!(read(game.join("CONTENT/a.upk")) == "a" && !game.join("CONTENT/NEW").exists());
        }
        overlay(&game, &copy, &base.join("nothing"), Some(&game.join("BINARIES"))).unwrap();
        assert!(read(copy.join("CONTENT/a.upk")) == "a" && !copy.join("CONTENT/NEW").exists() && read(game.join("CONTENT/SOUND/s.upk")) == "s");
        fs::remove_dir_all(game.join("CONTENT")).unwrap();
        mirror(&game, &copy, None).unwrap();
        assert!(fs::symlink_metadata(copy.join("CONTENT")).is_err(), "a link to a removed folder stays behind");
        unlink(&copy.join("GAME.EXE"));
        assert_eq!(fs::read_to_string(game.join("GAME.EXE")).unwrap(), "one");
        fs::remove_dir_all(base).unwrap();
    }
}
