//! Which files make a build, so that everybody has the same one. A build is known by what is in its files, not by a number
//! somebody has to remember to change.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

/// More than this no build is, nor any file of one.
const MOST: usize = 4000;
const LARGEST: u64 = 1 << 30;

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Piece {
    /// Below the folder, with "/" between its parts.
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Default)]
pub struct Build {
    pub id: String,
    /// When it was made, for people to read.
    pub made: String,
    pub pieces: Vec<Piece>,
}

fn hex(sum: impl AsRef<[u8]>) -> String {
    sum.as_ref().iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The fingerprint of a file.
pub fn sum(file: &Path) -> io::Result<(u64, String)> {
    let (mut from, mut sum, mut part, mut size) = (File::open(file)?, Sha256::new(), vec![0; 1 << 16], 0);
    loop {
        let many = from.read(&mut part)?;
        if many == 0 {
            return Ok((size, hex(sum.finalize())));
        }
        sum.update(&part[..many]);
        size += many as u64;
    }
}

/// Where a piece goes below a folder. None: it would leave the folder, or it can't be the name of a file.
pub fn place(folder: &Path, path: &str) -> Option<PathBuf> {
    let parts: Vec<&str> = path.split('/').collect();
    let fine = |part: &&str| {
        let name = part.split('.').next().unwrap_or("").to_ascii_uppercase();
        let taken = ["CON", "PRN", "AUX", "NUL"].contains(&name.as_str()) || (name.len() == 4 && (name.starts_with("COM") || name.starts_with("LPT")));
        !part.is_empty() && !part.starts_with('.') && !part.ends_with(['.', ' ']) && !taken && part.chars().all(|letter| letter.is_ascii_alphanumeric() || " -_.()+".contains(letter))
    };
    (parts.len() <= 12 && parts.iter().all(fine)).then(|| parts.iter().fold(folder.to_owned(), |at, part| at.join(part)))
}

impl Build {
    /// The build in a folder.
    pub fn of(folder: &Path) -> io::Result<Self> {
        Self::without(folder, &[])
    }

    /// The same without some of what lies in it: friends don't need the server.
    pub fn without(folder: &Path, skipped: &[&str]) -> io::Result<Self> {
        fn walk(at: &Path, below: &str, out: &mut Vec<(String, PathBuf)>) -> io::Result<()> {
            for entry in fs::read_dir(at)? {
                let entry = entry?;
                let name = entry.file_name().to_string_lossy().into_owned();
                // What an update leaves behind while it works.
                if name.starts_with('.') {
                    continue;
                }
                let path = if below.is_empty() { name } else { format!("{below}/{name}") };
                if entry.path().is_dir() { walk(&entry.path(), &path, out)? } else { out.push((path, entry.path())) }
            }
            Ok(())
        }
        let mut files = Vec::new();
        walk(folder, "", &mut files)?;
        files.retain(|(path, _)| !skipped.contains(&path.split('/').next().unwrap_or("")));
        files.sort();
        let pieces = files.iter().map(|(path, file)| sum(file).map(|(size, sha256)| Piece { path: path.clone(), size, sha256 })).collect::<io::Result<Vec<_>>>()?;
        let newest = files.iter().filter_map(|(_, file)| fs::metadata(file).ok()?.modified().ok()).max();
        let made = newest.and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok()).map_or(String::new(), |since| day(since.as_secs()));
        Ok(Self { id: Self::name(&pieces), made, pieces })
    }

    fn name(pieces: &[Piece]) -> String {
        let mut sum = Sha256::new();
        pieces.iter().for_each(|piece| sum.update(format!("{}\n{}\n{}\n", piece.path, piece.size, piece.sha256)));
        hex(&sum.finalize()[..8])
    }

    /// A build that was told is only believed if it is one: its name fits its files, and they all stay in their folder.
    pub fn is_sound(&self) -> bool {
        let known = |sum: &str| sum.len() == 64 && sum.bytes().all(|byte| byte.is_ascii_hexdigit());
        !self.pieces.is_empty() && self.pieces.len() <= MOST && self.id == Self::name(&self.pieces)
            && self.pieces.iter().all(|piece| piece.size <= LARGEST && known(&piece.sha256) && place(Path::new("x"), &piece.path).is_some())
    }

    pub fn size(&self) -> u64 {
        self.pieces.iter().map(|piece| piece.size).sum()
    }

    /// The pieces this build has that another one lacks or has differently.
    pub fn missing_from(&self, other: &Build) -> Vec<usize> {
        (0..self.pieces.len()).filter(|at| !other.pieces.contains(&self.pieces[*at])).collect()
    }
}

/// Seconds since 1970 as a day and a time (UTC): "2026-12-29 21:40".
fn day(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // Counted in years that begin in March (Howard Hinnant's days_from_civil, backwards).
    let z = days as i64 + 719_468;
    let (era, of_era) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let (day, month) = (of_year - (153 * month + 2) / 5 + 1, if month < 10 { month + 3 } else { month - 9 });
    format!("{}-{month:02}-{day:02} {:02}:{:02}", year + era * 400 + i64::from(month <= 2), rest / 3600, rest / 60 % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_is_what_is_in_it() {
        let folder = std::env::temp_dir().join(format!("together-build-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("more/.update")).unwrap();
        fs::write(folder.join("a.exe"), "one").unwrap();
        fs::write(folder.join("more/b.dll"), "two").unwrap();
        fs::write(folder.join("more/.update/c"), "not this").unwrap();
        let build = Build::of(&folder).unwrap();
        assert_eq!(build.pieces.iter().map(|piece| piece.path.as_str()).collect::<Vec<_>>(), ["a.exe", "more/b.dll"]);
        assert!(build.is_sound() && build.size() == 6 && build.id == Build::of(&folder).unwrap().id);
        fs::write(folder.join("a.exe"), "new").unwrap();
        let newer = Build::of(&folder).unwrap();
        assert!(newer.id != build.id && newer.missing_from(&build) == [0] && newer.missing_from(&newer).is_empty());
        assert_eq!(Build::without(&folder, &["more"]).unwrap().pieces.len(), 1);
        // One that was tampered with.
        let mut wrong = newer.clone();
        wrong.pieces[0].path = "../a.exe".into();
        assert!(!wrong.is_sound());
        wrong.id = Build::name(&wrong.pieces);
        assert!(!wrong.is_sound(), "it leaves the folder");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn nothing_leaves_the_folder() {
        let folder = Path::new("x");
        assert_eq!(place(folder, "licenses/a b.txt"), Some(folder.join("licenses").join("a b.txt")));
        for bad in ["", "../a", "a/../b", "/a", "C:/a", "a\\b", "a//b", ".update/x", "nul", "a/COM1.txt", "a.", "a:b"] {
            assert_eq!(place(folder, bad), None, "{bad}");
        }
    }

    #[test]
    fn days_are_right() {
        assert_eq!([day(0), day(951_827_696), day(1_798_602_074)], ["1970-01-01 00:00", "2000-02-29 12:34", "2026-12-30 03:41"]);
    }
}
