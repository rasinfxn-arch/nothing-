//! The crew's songs for the great fights and for the list of heroes (`songs.json`). They belong to the artists, so they are in no build
//! and are never sent to anybody: everybody picks the files they have themselves, and this makes them ready for the game.
use serde::Deserialize;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct Song {
    name: String,
    /// What the name of its file has in it.
    words: Vec<String>,
    /// So many seconds of it are left out at the beginning.
    #[serde(default)]
    start: f64,
}

const LARGEST: u64 = 100 << 20;

fn all() -> Vec<Song> {
    serde_json::from_str(include_str!("../../songs.json")).unwrap_or_default()
}

fn folder(content: &Path) -> PathBuf {
    content.join("SOUNDS").join("MY MUSIC")
}

fn place(content: &Path, song: &Song) -> PathBuf {
    folder(content).join(format!("{}.MP3", song.name))
}

/// How many of them are on this computer, and how many there are.
pub fn have(content: &Path) -> (usize, usize) {
    let all = all();
    (all.iter().filter(|song| place(content, song).is_file()).count(), all.len())
}

/// Only small letters and numbers, with one space between words and around all of it.
fn plain(name: &str) -> String {
    let letters: String = name.to_lowercase().replace(['\'', '\u{2019}'], "").chars().map(|letter| if letter.is_alphanumeric() { letter } else { ' ' }).collect();
    format!(" {} ", letters.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn known<'a>(all: &'a [Song], file: &Path) -> Option<&'a Song> {
    let name = plain(file.file_stem()?.to_str()?);
    all.iter().find(|song| song.words.iter().all(|word| name.contains(&plain(word))))
}

/// Makes the files ready that are songs of the crew. Answers with the names of those that weren't any.
pub fn add(files: &[PathBuf], content: &Path) -> io::Result<Vec<String>> {
    let (all, mut others) = (all(), Vec::new());
    for file in files {
        let name = file.file_name().map_or(String::new(), |name| name.to_string_lossy().into_owned());
        let Some(song) = known(&all, file).filter(|_| fs::metadata(file).is_ok_and(|file| file.len() < LARGEST)) else {
            others.push(name);
            continue;
        };
        let sound = sound(&fs::read(file)?, song.start);
        if sound.is_empty() {
            others.push(name);
            continue;
        }
        let to = place(content, song);
        fs::create_dir_all(folder(content))?;
        let part = to.with_extension("part");
        fs::write(&part, sound)?;
        fs::rename(part, to)?;
    }
    Ok(others)
}

/// Whoever puts their files right into the folder needs no button.
pub fn look(content: &Path) -> io::Result<()> {
    let all = all();
    let Ok(there) = fs::read_dir(folder(content)) else { return Ok(()) };
    let new: Vec<PathBuf> = there.flatten().map(|file| file.path()).filter(|file| {
        file.extension().is_some_and(|sort| sort.eq_ignore_ascii_case("mp3")) && known(&all, file).is_some_and(|song| !place(content, song).is_file())
    }).collect();
    add(&new, content).map(drop)
}

/// Thousands of bits a second, by the number in the head of a frame: MPEG 1 and 2, layers II and III.
const RATES: [[usize; 15]; 3] = [
    [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320], [0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384], [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
];

/// Only the sound of an MP3, from so many seconds on: Windows' player stumbles over the pictures some files carry in front.
fn sound(data: &[u8], start: f64) -> Vec<u8> {
    let (mut out, mut at, mut seconds) = (Vec::with_capacity(data.len()), 0, 0.0);
    if data.len() > 10 && data.starts_with(b"ID3") {
        at = 10 + data[6..10].iter().fold(0, |size, byte| size << 7 | usize::from(byte & 0x7f));
    }
    while at + 4 <= data.len() {
        let (sort, layer) = (data[at + 1] >> 3 & 3, data[at + 1] >> 1 & 3);
        let (rate, hertz, pad) = (usize::from(data[at + 2] >> 4), usize::from(data[at + 2] >> 2 & 3), usize::from(data[at + 2] >> 1 & 1));
        let table = match (sort, layer) {
            (3, 1) => 0,
            (3, 2) => 1,
            (2, 1) => 2,
            _ => 3,
        };
        if data[at] != 0xff || data[at + 1] & 0xe0 != 0xe0 || table == 3 || rate == 0 || rate == 15 || hertz == 3 {
            at += 1;
            continue;
        }
        let samples = if table == 2 { 576 } else { 1152 };
        let speed = if table == 2 { [22050, 24000, 16000] } else { [44100, 48000, 32000] }[hertz];
        let size = samples / 8 * RATES[table][rate] * 1000 / speed + pad;
        let frame = &data[at..(at + size).min(data.len())];
        if seconds >= start && frame.len() == size {
            out.extend_from_slice(frame);
        }
        seconds += samples as f64 / speed as f64;
        at += size;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_known_by_their_names() {
        let all = all();
        let name = |file: &str| known(&all, Path::new(file)).map_or("-", |song| song.name.as_str());
        assert_eq!([
            "Skillet - Monster (Official Video).mp3", "Skillet - Hero (Official Video).mp3", "if looks could kill- destroy lonely GUITAR LOOP.mp3", "nowayback + kurffew - i dont wanna cry (official audio).mp3", "I Don't Wanna Cry.mp3",
            "5G (Instrumental) - Homixide Gang (prod. DJ Moon).mp3", "timeless x menace - The Weeknd \u{266a} mashup \u{266a}.mp3", "darkness.mp3", "HERO.MP3",
        ].map(name), ["MONSTER", "HERO", "IF LOOKS COULD KILL", "I DONT WANNA CRY", "I DONT WANNA CRY", "5G", "TIMELESS X MENACE", "-", "-"]);
        assert_eq!(all.len(), 11);
    }

    #[test]
    fn only_the_sound_is_kept_from_where_it_begins() {
        // 128 kbit/s at 44100: 417 bytes and 26 ms a frame. In front a picture, and in between something that is no sound.
        let frame = |n: u8| [&[0xff, 0xfb, 0x90, 0x00][..], &[n; 413]].concat();
        let song = [b"ID3\x03\0\0\0\0\x01\x00".to_vec(), vec![0xff; 128], frame(1), vec![0; 7], frame(2), frame(3), vec![0xff, 0xfb, 0x90]].concat();
        assert_eq!(sound(&song, 0.), [frame(1), frame(2), frame(3)].concat());
        assert_eq!(sound(&song, 0.05), frame(3));
        assert!(sound(b"no sound at all", 0.).is_empty());
        let content = std::env::temp_dir().join(format!("dcrp-songs-{}", std::process::id()));
        let _ = fs::remove_dir_all(&content);
        fs::create_dir_all(folder(&content)).unwrap();
        for name in ["Skillet - Hero.mp3", "mine.mp3"] {
            fs::write(folder(&content).join(name), &song).unwrap();
        }
        assert_eq!(have(&content), (0, 11));
        look(&content).unwrap();
        assert_eq!(have(&content), (1, 11));
        assert_eq!(fs::read(folder(&content).join("HERO.MP3")).unwrap().len(), 3 * 417);
        assert_eq!(add(&[folder(&content).join("mine.mp3")], &content).unwrap(), ["mine.mp3"]);
        fs::remove_dir_all(content).unwrap();
    }
}
