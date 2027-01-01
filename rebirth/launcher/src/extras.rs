//! What a computer can make for itself out of its own DCUO: the music of the boss fights and the sounds of a city in trouble. They
//! are in DCUO's own files already; `assets/sounds.json.gz` (tools/sounds_recipe.py) only knows where. Nothing of DCUO is sent to
//! anybody, and DCUO's files are only read.
//!
//! The crew's own animations, characters and sky are made here too. They stand on DCUO's bones, so what is passed on is only what is
//! the crew's (the folder `extras`, tools/crew_extras.py), and tools/make.py puts it together with the DCUO that is here.
//!
//! That folder is kept beside the settings, not in the build: the builds GitHub makes don't have it, and whoever unpacked one of them over
//! the launcher lost it, so they and their friends only saw DCUO's own moves. It comes from a build that still has one, or from the host.
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// (which file of DCUO, where in it, how much it is, its fingerprint, how far each piece is from the one before and how long)
type Sound = (String, u64, u64, String, Vec<u64>);
const LIST: &[u8] = include_bytes!("../assets/sounds.json.gz");
/// No sound is longer than this.
const LARGEST: u64 = 64 << 20;

fn list(packed: &[u8]) -> io::Result<BTreeMap<String, Sound>> {
    Ok(serde_json::from_reader(GzDecoder::new(packed))?)
}

/// A file of DCUO, by its place below the folder it is installed in.
fn there(game: &Path, path: &str) -> Option<PathBuf> {
    let plain = path.split('/').all(|part| !part.is_empty() && part != ".." && !part.contains(['\\', ':']));
    plain.then(|| path.split('/').fold(game.to_owned(), |at, part| at.join(part)))
}

fn taken(game: &Path, (path, at, size, sum, steps): &Sound) -> io::Result<Vec<u8>> {
    let wrong = |why: &str| io::Error::other(why.to_owned());
    let mut file = File::open(there(game, path).ok_or_else(|| wrong("no such file"))?)?;
    if *size > LARGEST {
        return Err(wrong("too much"));
    }
    file.seek(SeekFrom::Start(*at))?;
    let mut out = Vec::with_capacity(*size as usize);
    for piece in steps.chunks_exact(2) {
        file.seek_relative(i64::try_from(piece[0]).map_err(io::Error::other)?)?;
        let had = out.len();
        out.resize(had + usize::try_from(piece[1]).ok().filter(|long| had + long <= *size as usize).ok_or_else(|| wrong("too much"))?, 0);
        file.read_exact(&mut out[had..])?;
    }
    let is: String = Sha256::digest(&out).iter().map(|byte| format!("{byte:02x}")).collect();
    if out.len() as u64 == *size && is == *sum { Ok(out) } else { Err(wrong("another version of DCUO")) }
}

/// Makes the sounds that aren't there yet in the folder of our own files. Answers with how many were made, and how many this
/// DCUO doesn't have.
pub fn make(game: &Path, content: &Path) -> io::Result<(usize, usize)> {
    make_from(LIST, game, content)
}

fn make_from(packed: &[u8], game: &Path, content: &Path) -> io::Result<(usize, usize)> {
    let folder = content.join("SOUNDS");
    let (mut made, mut missing) = (0, 0);
    for (name, sound) in list(packed)? {
        let file = folder.join(format!("{name}.MP3"));
        if fs::metadata(&file).is_ok_and(|file| file.len() == sound.2) {
            continue;
        }
        match taken(game, &sound) {
            Ok(data) => {
                fs::create_dir_all(&folder)?;
                // Written beside it first, so a crash never leaves half a file.
                let part = file.with_extension("part");
                fs::write(&part, data)?;
                fs::rename(part, file)?;
                made += 1;
            }
            Err(_) => missing += 1,
        }
    }
    Ok((made, missing))
}

/// What comes out of the folder `extras`: every file with its size and its fingerprint.
#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Debug)]
struct Made {
    id: String,
    /// When it was put together, in seconds since 1970. Lists from before that was written down have 0.
    #[serde(default)]
    at: u64,
    files: BTreeMap<String, (u64, String)>,
}

/// In the folder of our own files: what this launcher made there.
const MADE: &str = ".made";
/// Longer than this no computer takes for it.
const PATIENCE: Duration = Duration::from_secs(900);

fn read(file: &Path) -> Option<Made> {
    let made: Made = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
    made.files.keys().all(|name| together::build::place(Path::new("x"), name).is_some()).then_some(made)
}

fn sum(file: &Path) -> Option<String> {
    together::build::sum(file).ok().map(|(_, sum)| sum)
}

/// The folder `extras` of a build, when it is newer than the one in `home`: then it is kept there. Answers whether it was.
pub fn adopt(app: &Path, home: &Path) -> io::Result<bool> {
    fn copy(from: &Path, to: &Path) -> io::Result<()> {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            let to = to.join(entry.file_name());
            if entry.file_type()?.is_dir() { copy(&entry.path(), &to)? } else { fs::copy(entry.path(), to).map(drop)? }
        }
        Ok(())
    }
    let Some(new) = read(&app.join("extras/LIST.json")) else { return Ok(false) };
    if read(&home.join("extras/LIST.json")).is_some_and(|old| old.at >= new.at) {
        return Ok(false);
    }
    let to = coming(home)?;
    copy(&app.join("extras"), &to)?;
    replace(home).map(|()| true)
}

/// An empty folder for a newer one to come into.
pub fn coming(home: &Path) -> io::Result<PathBuf> {
    let to = home.join("extras.new");
    if to.exists() {
        fs::remove_dir_all(&to)?;
    }
    fs::create_dir_all(&to)?;
    Ok(to)
}

/// What came is whole: it takes the place of the one before.
pub fn replace(home: &Path) -> io::Result<()> {
    let (now, new, old) = (home.join("extras"), home.join("extras.new"), home.join("extras.old"));
    if read(&new.join("LIST.json")).is_none() {
        return Err(io::Error::other("there is no list in it"));
    }
    if old.exists() {
        fs::remove_dir_all(&old)?;
    }
    if now.exists() {
        fs::rename(&now, &old)?;
    }
    fs::rename(&new, &now).inspect_err(|_| drop(fs::rename(&old, &now)))?;
    let _ = fs::remove_dir_all(old);
    Ok(())
}

/// The crew's own files as they are kept in `home`, ready to be passed on.
pub fn pack(home: &Path) -> Option<together::host::Pack> {
    let folder = home.join("extras");
    let list = read(&folder.join("LIST.json"))?;
    // One from before the time was written down is older than any other, but not none.
    Some(together::host::Pack { at: list.at.max(1), build: together::build::Build::of(&folder).ok()?, folder })
}

/// Whether this computer has made the files of the pack in `home`. Without a pack: whether it has any.
pub fn are_there(home: &Path, content: &Path) -> bool {
    match read(&home.join("extras/LIST.json")) {
        Some(list) => read(&content.join(MADE)).is_some_and(|made| made.id == list.id) && list.files.keys().all(|name| content.join(name).is_file()),
        None => content.join("DCGAME/COOKEDPC/CHARACTER/ANIMATION2/REBIRTH/DCHRANIMREB03.UPK").is_file(),
    }
}

/// Makes what is missing of the crew's own files, or came from an older pack. Answers whether anything had to be made.
pub fn make_ours(home: &Path, game: &Path, content: &Path) -> io::Result<bool> {
    make_ours_with(home, content, |out| {
        let extras = home.join("extras");
        let mut maker = Command::new(extras.join("python/python.exe"));
        maker.arg("-B").arg(extras.join("tools/make.py")).arg(game).arg(out).current_dir(out).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut maker, 0x0800_0000 | 0x0000_4000); // no console window, and everything else goes first
        let (mut maker, since) = (maker.spawn()?, Instant::now());
        loop {
            match maker.try_wait()? {
                Some(ended) if ended.success() => return Ok(()),
                Some(ended) => return Err(io::Error::other(format!("they couldn't be made from this DCUO ({ended})"))),
                None if since.elapsed() > PATIENCE => {
                    let _ = maker.kill();
                    let _ = maker.wait();
                    return Err(io::Error::other("making them took too long"));
                }
                None => std::thread::sleep(Duration::from_millis(200)),
            }
        }
    })
}

fn make_ours_with(home: &Path, content: &Path, make: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<bool> {
    let Some(list) = read(&home.join("extras/LIST.json")) else { return Ok(false) };
    if are_there(home, content) {
        return Ok(false);
    }
    let before = read(&content.join(MADE)).unwrap_or_default();
    // What somebody made on this computer by hand is theirs, and stays.
    let is_ours = |name: &str| match sum(&content.join(name)) {
        None => true,
        now => now == before.files.get(name).map(|file| file.1.clone()),
    };
    let wanted: Vec<&String> = list.files.iter().filter(|(name, file)| sum(&content.join(name)).as_ref() != Some(&file.1) && is_ours(name)).map(|file| file.0).collect();
    let mut made = Made { id: list.id.clone(), at: list.at, files: list.files.iter().filter(|(name, _)| !wanted.contains(name)).map(|(name, file)| (name.clone(), file.clone())).collect() };
    fs::create_dir_all(content)?;
    if !wanted.is_empty() {
        // Beside it, and moved over when all of it is there: whatever goes wrong, the game never finds half of it.
        let out = content.with_file_name("content.making");
        if out.exists() {
            fs::remove_dir_all(&out)?;
        }
        fs::create_dir_all(&out)?;
        let done = make(&out).and_then(|()| {
            for name in &wanted {
                let (from, to) = (out.join(name), content.join(name));
                // Another version of DCUO may give another file. It is as good, but this one has to be known again.
                made.files.insert((*name).clone(), together::build::sum(&from)?);
                fs::create_dir_all(to.parent().unwrap_or(content))?;
                fs::rename(from, to)?;
            }
            Ok(())
        });
        let _ = fs::remove_dir_all(&out);
        done?;
    }
    // What an older build had and this one hasn't.
    for (name, _) in before.files.iter().filter(|(name, _)| !list.files.contains_key(*name) && is_ours(name)) {
        let _ = fs::remove_file(content.join(name));
    }
    fs::write(content.join(MADE), serde_json::to_vec(&made)?)?;
    Ok(!wanted.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn the_crews_files_are_made_once_and_nobody_elses_are_touched() {
        let all = std::env::temp_dir().join(format!("dcrp-ours-{}", std::process::id()));
        let _ = fs::remove_dir_all(&all);
        let (app, content) = (all.join("app"), all.join("content"));
        let sum = |text: &str| Sha256::digest(text).iter().map(|byte| format!("{byte:02x}")).collect::<String>();
        let build = |id: &str, files: &[(&str, &str)]| {
            fs::create_dir_all(app.join("extras")).unwrap();
            let files: BTreeMap<_, _> = files.iter().map(|(name, text)| (name.to_string(), (text.len() as u64, sum(text)))).collect();
            fs::write(app.join("extras/LIST.json"), serde_json::to_vec(&Made { id: id.into(), at: 0, files }).unwrap()).unwrap();
        };
        let made = |files: &'static [(&str, &str)]| move |out: &Path| files.iter().try_for_each(|(name, text)| fs::create_dir_all(out.join(name).parent().unwrap()).and_then(|()| fs::write(out.join(name), text)));
        let has = |name: &str| fs::read_to_string(content.join(name)).unwrap_or_else(|_| "-".into());
        // A build without any.
        assert!(!make_ours_with(&app, &content, |_| panic!()).unwrap() && !are_there(&app, &content));
        build("1", &[("A/one.upk", "one"), ("two", "two")]);
        // It goes wrong: nothing is there, and it is tried again the next time.
        assert!(make_ours_with(&app, &content, |_| Err(io::Error::other("no"))).is_err());
        assert!(!are_there(&app, &content) && has("two") == "-" && !all.join("content.making").exists());
        assert!(make_ours_with(&app, &content, made(&[("A/one.upk", "one"), ("two", "two")])).unwrap());
        assert!(are_there(&app, &content) && has("A/one.upk") == "one");
        assert!(!make_ours_with(&app, &content, |_| panic!("it is there")).unwrap());
        // A newer build changes one, drops one and brings one.
        build("2", &[("A/one.upk", "new one"), ("three", "three")]);
        assert!(!are_there(&app, &content));
        assert!(make_ours_with(&app, &content, made(&[("A/one.upk", "new one"), ("three", "three")])).unwrap());
        assert_eq!((has("A/one.upk"), has("two"), has("three")), ("new one".into(), "-".into(), "three".into()));
        // The one who makes the builds changed something by hand: that is kept.
        fs::write(content.join("three"), "mine").unwrap();
        build("3", &[("A/one.upk", "new one"), ("three", "3")]);
        assert!(!make_ours_with(&app, &content, |_| panic!("nothing to make")).unwrap());
        assert_eq!((has("A/one.upk"), has("three")), ("new one".into(), "mine".into()));
        // A list that leads out of the folder is none.
        build("4", &[("../out", "x")]);
        assert!(!make_ours_with(&app, &content, |_| panic!()).unwrap());
        fs::remove_dir_all(all).unwrap();
    }

    #[test]
    fn the_pack_stays_when_the_launcher_is_replaced() {
        let all = std::env::temp_dir().join(format!("dcrp-pack-{}", std::process::id()));
        let _ = fs::remove_dir_all(&all);
        let (app, home) = (all.join("app"), all.join("home"));
        let build = |at: u64, id: &str| {
            fs::create_dir_all(app.join("extras/ours")).unwrap();
            fs::write(app.join("extras/ours/a.anim"), id).unwrap();
            fs::write(app.join("extras/LIST.json"), serde_json::to_vec(&Made { id: id.into(), at, files: BTreeMap::new() }).unwrap()).unwrap();
        };
        let has = || fs::read_to_string(home.join("extras/ours/a.anim")).unwrap_or_default();
        // A build of GitHub's has none: nothing happens, and nobody gets one.
        fs::create_dir_all(&app).unwrap();
        assert!(!adopt(&app, &home).unwrap() && pack(&home).is_none());
        build(7, "seven");
        assert!(adopt(&app, &home).unwrap() && has() == "seven" && pack(&home).unwrap().at == 7);
        // The same one again, or an older one, and one that isn't whole.
        build(6, "six");
        assert!(!adopt(&app, &home).unwrap() && has() == "seven");
        fs::write(coming(&home).unwrap().join("half"), "").unwrap();
        assert!(replace(&home).is_err() && has() == "seven");
        build(8, "eight");
        assert!(adopt(&app, &home).unwrap() && has() == "eight" && !home.join("extras.old").exists() && !home.join("extras.new").exists());
        fs::remove_dir_all(all).unwrap();
    }

    #[test]
    fn sounds_come_out_of_the_games_own_files() {
        let all = std::env::temp_dir().join(format!("dcrp-extras-{}", std::process::id()));
        let _ = fs::remove_dir_all(&all);
        fs::create_dir_all(all.join("game/UNREAL3")).unwrap();
        fs::write(all.join("game/UNREAL3/A.FSB"), b"....one--two---three").unwrap();
        let sum = |text: &str| Sha256::digest(text).iter().map(|byte| format!("{byte:02x}")).collect::<String>();
        let list = serde_json::json!({
            "BOSS_X": ["UNREAL3/A.FSB", 4, 11, sum("onetwothree"), [0, 3, 2, 3, 3, 5]], "OTHER": ["UNREAL3/A.FSB", 4, 3, sum("two"), [0, 3]],
            "GONE": ["UNREAL3/B.FSB", 0, 3, sum("one"), [0, 3]], "OUT": ["../A.FSB", 0, 3, sum("one"), [0, 3]],
        });
        let mut packed = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        packed.write_all(list.to_string().as_bytes()).unwrap();
        let packed = packed.finish().unwrap();
        assert_eq!(make_from(&packed, &all.join("game"), &all.join("content")).unwrap(), (1, 3));
        assert_eq!(fs::read_to_string(all.join("content/SOUNDS/BOSS_X.MP3")).unwrap(), "onetwothree");
        // What is there already is left alone.
        assert_eq!(make_from(&packed, &all.join("game"), &all.join("content")).unwrap(), (0, 3));
        fs::remove_dir_all(all).unwrap();
    }

    #[test]
    fn the_list_only_says_where() {
        let list = list(LIST).unwrap();
        assert!(list.len() > 40 && list.values().all(|sound| there(Path::new("x"), &sound.0).is_some() && sound.4.len() % 2 == 0 && sound.4.iter().skip(1).step_by(2).sum::<u64>() == sound.2));
    }
}
