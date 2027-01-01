//! The end of the world, for as long as the hero fights one of the villains out in the open (the server's `bosses`): what the sky and
//! the air do (`ps_doom` in `shaders/effects.hlsl`), how the ground shakes, and what one hears: a track of its own for every one
//! of them, sirens, people who scream, and houses that come down.
//!
//! The crew has songs of its own (`songs.json`): one for every fight with the mightier ones, which the server picks so that everybody
//! hears the same, and one for the list of heroes and for making a new one. They lie in the folder MY MUSIC; who hasn't got one hears
//! another, or DCUO's.
//!
//! The other sounds are DCUO's own, taken out of its banks on this computer (`tools/boss_sounds.py`); without them there are none. They
//! are played by Windows itself: its players are told what to do by lines of text, all from one thread.
use crate::{force, hooks};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows_sys::Win32::Media::Multimedia::{mciGetErrorStringW, mciSendStringW};
use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

/// What the shader gets.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shown {
    pub colour: [f32; 3],
    /// How near the end is, 0 to 1.
    pub how: f32,
    pub kind: f32,
    pub time: f32,
    pub flash: f32,
}

impl Shown {
    /// The same for a camera so far below the surface of the water: nothing of the villain's sky and its light gets down there, or one
    /// would see neither the water nor the villain in it.
    pub fn under(mut self, deep: f32) -> Option<Self> {
        let share = 1. - ((deep + 60.) / 90.).clamp(0., 1.);
        (self.how, self.flash) = (self.how * share, self.flash * share);
        (self.how > 0.01).then_some(self)
    }
}

/// What the server said last.
#[derive(Clone, PartialEq, Debug)]
struct Said {
    boss: String,
    how: f32,
    kind: u8,
    colour: [f32; 3],
    /// Which of the crew's songs it is fought to.
    song: Option<usize>,
}

struct Doom {
    said: Option<Said>,
    now: Shown,
    /// The ground: how hard it shakes now, and when it does so next.
    quake: f32,
    next: f32,
}

static DOOM: Mutex<Doom> = Mutex::new(Doom { said: None, now: Shown { colour: [1., 0.4, 0.1], how: 0., kind: 0., time: 0., flash: 0. }, quake: 0., next: 4. });

/// The sounds need a thread of their own, from the first one on.
pub fn begin() {
    static BEGAN: AtomicBool = AtomicBool::new(false);
    if !cfg!(test) && !BEGAN.swap(true, Relaxed) {
        std::thread::spawn(sounds);
    }
}

/// What is to be heard once: which of the city's sounds, and how loud, 0 to 1.
static ONCE: Mutex<Vec<(&'static str, f32)>> = Mutex::new(Vec::new());

/// Something breaks: a wall, or the ground.
pub fn plays(sound: &'static str, loud: f32) {
    begin();
    if let Ok(mut once) = ONCE.lock() {
        if once.len() < 3 {
            once.push((sound, loud));
        }
    }
}

/// The server says who is about, how bad it is, and in which way and colour the world ends.
pub fn told(said: &serde_json::Value) {
    let read = || Some(Said { boss: said[0].as_str()?.to_owned(), how: said[1].as_f64()? as f32, kind: said[2].as_u64()? as u8, colour: serde_json::from_value(said[3].clone()).ok()?, song: said[4].as_u64().map(|song| song as usize) });
    let new = read();
    if new.is_some() {
        begin();
    }
    if let Ok(mut doom) = DOOM.lock() {
        doom.said = new;
    }
}

/// Whether the hero fights one of them now.
pub fn fights() -> bool {
    DOOM.lock().is_ok_and(|doom| doom.said.is_some())
}

/// A blow landed.
pub fn flash() {
    if let Ok(mut doom) = DOOM.lock() {
        doom.now.flash = 1.;
        doom.quake = doom.quake.max(0.8);
    }
}

impl Doom {
    fn step(&mut self, seconds: f32) {
        let wanted = self.said.as_ref().map_or(0., |said| said.how.clamp(0., 1.));
        // It comes up in a few seconds, and goes more slowly.
        let pace = if wanted > self.now.how { 0.55 } else { 0.35 };
        self.now.how += (wanted - self.now.how) * (1. - (-pace * seconds).exp());
        if let Some(said) = &self.said {
            // Another one's colours come in while its own are hardly there.
            let share = if self.now.how < 0.08 { 1. } else { 1. - (-1.5 * seconds).exp() };
            self.now.colour = std::array::from_fn(|n| self.now.colour[n] + (said.colour[n] - self.now.colour[n]) * share);
            self.now.kind = f32::from(said.kind);
        }
        self.now.time = (self.now.time + seconds) % 3600.;
        self.now.flash *= (-4.5 * seconds).exp();
        self.next -= seconds;
        if self.next <= 0. && self.now.how > 0.15 {
            // The worse it gets, the more often the ground heaves.
            self.quake = 0.35 + 0.65 * self.now.how;
            self.next = 2. + 4.5 * (1. - self.now.how) + 1.5 * (self.now.time * 1.37).sin().abs();
        }
        self.quake *= (-1.1 * seconds).exp();
    }
}

/// Called once a picture.
pub fn tick(seconds: f32) {
    if let Ok(mut doom) = DOOM.lock() {
        doom.step(seconds);
    }
}

pub fn shown() -> Option<Shown> {
    // For the test program: "r,g,b,how,kind,time".
    static TEST: std::sync::LazyLock<Option<Shown>> = std::sync::LazyLock::new(|| {
        let said = std::env::var("DCUO_DOOM").ok()?;
        let all: Vec<f32> = said.split(',').filter_map(|word| word.parse().ok()).collect();
        let [r, g, b, how, kind, time] = all[..] else { return None };
        Some(Shown { colour: [r, g, b], how, kind, time, flash: 0. })
    });
    (*TEST).or_else(|| DOOM.lock().ok().map(|doom| doom.now).filter(|now| now.how > 0.01))
}

/// How hard the ground shakes: always a little, and in heaves.
pub fn shakes() -> f32 {
    DOOM.lock().map_or(0., |doom| if doom.now.how < 0.05 { 0. } else { 0.10 * doom.now.how + 0.5 * doom.quake })
}

// ---- what one hears

/// How loud, from the menu.
static VOLUME: AtomicU32 = AtomicU32::new(0x3f4c_cccd);

pub fn volume(loud: f32) {
    VOLUME.store(loud.clamp(0., 1.).to_bits(), Relaxed);
}

fn folder() -> Option<PathBuf> {
    let content = std::env::var_os("DCUO_CONTENT").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("APPDATA")?).join("dcuo-rebirth").join("content")))?;
    Some(content.join("SOUNDS")).filter(|folder| folder.is_dir())
}

/// Tells Windows' players something. What it answers, if it could be done.
fn say(words: &str) -> Option<String> {
    let wide: Vec<u16> = words.encode_utf16().chain([0]).collect();
    let mut answer = [0u16; 128];
    let error = unsafe { mciSendStringW(wide.as_ptr(), answer.as_mut_ptr(), answer.len() as u32, std::ptr::null_mut()) };
    if error != 0 && words.contains("doomforce") && ["open", "play"].iter().any(|word| words.starts_with(word)) {
        // Whoever hears nothing finds the reason in `graphics.log`.
        static LINES: AtomicU32 = AtomicU32::new(0);
        if LINES.fetch_add(1, Relaxed) < 6 {
            unsafe { mciGetErrorStringW(error, answer.as_mut_ptr(), answer.len() as u32) };
            crate::graphics::note(&format!("speed force: no music, {words}: {}", String::from_utf16_lossy(&answer).trim_end_matches('\0')));
        }
        return None;
    }
    (error == 0).then(|| String::from_utf16_lossy(&answer).trim_end_matches('\0').to_owned())
}

/// The file of a boss's track.
fn track(boss: &str) -> String {
    format!("BOSS_{}", boss.to_uppercase().chars().filter(|letter| letter.is_ascii_alphanumeric()).collect::<String>())
}

/// The crew's songs by their names: those for fights, and the one for the list of heroes.
static SONGS: std::sync::LazyLock<(Vec<String>, Vec<String>)> = std::sync::LazyLock::new(|| {
    let all: Vec<serde_json::Value> = serde_json::from_str(include_str!("../../../songs.json")).unwrap_or_default();
    let (fights, screens): (Vec<_>, Vec<_>) = all.iter().partition(|song| song["screen"].is_null());
    let names = |some: Vec<&serde_json::Value>| some.iter().filter_map(|song| Some(format!("MY MUSIC\\{}", song["name"].as_str()?))).collect();
    (names(fights), names(screens))
});

/// The one that is played: the player's own with the boss's name, the song the server picked, or DCUO's. Of songs that aren't on
/// this computer the next one there is.
fn played(folder: &std::path::Path, boss: &str, song: Option<usize>) -> String {
    let there = |file: &String| folder.join(format!("{file}.MP3")).is_file();
    let (own, songs) = (format!("MY MUSIC\\{boss}"), &SONGS.0);
    let picked = || song.and_then(|song| (0..songs.len()).map(|n| &songs[(song + n) % songs.len()]).find(|file| there(file)).cloned());
    Some(own).filter(there).or_else(picked).unwrap_or_else(|| track(boss))
}

/// Since when the game shows its list of heroes, as far as the server knows: said twice a second.
static CHOOSES: Mutex<Option<Instant>> = Mutex::new(None);

pub fn chooses(on: bool) {
    if on {
        begin();
    }
    if let Ok(mut chooses) = CHOOSES.lock() {
        *chooses = on.then(Instant::now);
    }
}

/// Whether the game shows its list of heroes, or makes one: nobody is in the world yet.
pub fn choosing() -> bool {
    CHOOSES.lock().is_ok_and(|chooses| chooses.is_some_and(|since| since.elapsed().as_secs() < 3))
}

/// Music of ours can be heard, so the game's own has to be quiet.
static OWN: AtomicBool = AtomicBool::new(false);

pub fn own_music() -> bool {
    OWN.load(Relaxed)
}

/// One sound that goes on: how loud it is and should be.
struct Loop {
    name: &'static str,
    file: String,
    open: bool,
    loud: f32,
    told: i32,
}

impl Loop {
    const fn new(name: &'static str) -> Self {
        Self { name, file: String::new(), open: false, loud: 0., told: -1 }
    }

    /// A moment further towards how loud it should be with this file. One that can't be heard any more is closed.
    fn step(&mut self, folder: &std::path::Path, file: &str, wanted: f32, pace: f32) {
        let same = self.open && self.file == file;
        let wanted = if same || !self.open { wanted } else { 0. };
        self.loud += (wanted - self.loud).clamp(-pace, pace);
        if self.open && self.loud < 0.004 {
            say(&format!("close {}", self.name));
            (self.open, self.told) = (false, -1);
        }
        if !self.open && wanted > 0.01 {
            self.file = file.to_owned();
            // One that isn't there is not looked for again and again.
            self.open = say(&format!("open \"{}\" type mpegvideo alias {}", folder.join(format!("{file}.MP3")).display(), self.name)).is_some();
            if self.open {
                self.loud = 0.01;
                say(&format!("setaudio {} volume to 10", self.name));
                say(&format!("play {} repeat", self.name));
            }
        }
        let told = (self.loud * 1000.) as i32;
        if self.open && (told - self.told).abs() > 6 {
            say(&format!("setaudio {} volume to {told}", self.name));
            self.told = told;
        }
    }
}

/// Where the sound of an MP3 begins, behind the words and pictures many of them carry in front.
fn begins(data: &[u8]) -> usize {
    let mut at = 0;
    while data.len() > at + 10 && data[at..].starts_with(b"ID3") {
        at += 10 + data[at + 6..at + 10].iter().fold(0, |size, byte| size << 7 | usize::from(byte & 0x7f)) + if data[at + 5] & 0x10 != 0 { 10 } else { 0 };
    }
    if at == 0 { 0 } else { at + data.get(at..).and_then(|rest| rest.windows(2).position(|two| two[0] == 0xff && two[1] & 0xe0 == 0xe0)).unwrap_or(0) }
}

/// The file Windows' player gets for a song: it stumbles over what stands in front of the sound, so for a song with such a thing it is
/// a copy without, among the computer's temporary files. The song itself stays as it is.
fn playable(folder: &std::path::Path, file: &str) -> String {
    let Ok(data) = std::fs::read(folder.join(format!("{file}.MP3"))) else { return file.to_owned() };
    let from = begins(&data);
    if from == 0 || from >= data.len() {
        return file.to_owned();
    }
    let there = std::env::temp_dir().join("dcuo-rebirth");
    let bare = there.join(std::path::Path::new(&file.replace('\\', "/")).file_name().unwrap_or_default());
    let copy = there.join(format!("{}.MP3", bare.file_name().unwrap_or_default().to_string_lossy()));
    let _ = std::fs::create_dir_all(&there);
    // A second game on this computer may be playing it right now: then it is there already.
    let done = std::fs::write(&copy, &data[from..]).is_ok() || std::fs::metadata(&copy).is_ok_and(|copy| copy.len() == (data.len() - from) as u64);
    crate::graphics::note(&format!("speed force: {from} bytes in front of the music are skipped{}", if done { "" } else { ", but the copy could not be written" }));
    if done { bare.to_string_lossy().into_owned() } else { file.to_owned() }
}

/// What is heard now, for checks.
static HEARD: Mutex<String> = Mutex::new(String::new());

pub fn heard() -> String {
    let now = DOOM.lock().map(|doom| format!("{:?} quake {:.2} said {:?}", doom.now, doom.quake, doom.said)).unwrap_or_default();
    format!("doom: {now}; {}; {}", crate::quiet::said(), HEARD.lock().map(|heard| heard.clone()).unwrap_or_default())
}

fn sounds() {
    let Some(folder) = folder() else { return };
    let (mut music, mut panic, mut quake, mut wind, mut siren, mut far) = (Loop::new("doommusic"), Loop::new("doompanic"), Loop::new("doomquake"), Loop::new("doomwind"), Loop::new("doomsiren"), Loop::new("doomfar"));
    let (mut who, mut file) = ((String::new(), None), String::new());
    let mut theme = Loop::new("doomtheme");
    // The Speed Force's, while its key is held and in the dome: the player's own file, as it is. Without it there is only the game's music.
    const FORCE: &str = "MY MUSIC\\SPEED FORCE";
    let (mut inside, mut told) = (Loop::new("doomforce"), false);
    let is_there = || folder.join(format!("{FORCE}.MP3")).is_file();
    let mut own = is_there().then(|| playable(&folder, FORCE));
    let before = SONGS.1.iter().find(|file| folder.join(format!("{file}.MP3")).is_file()).cloned();
    let mut hits = 0usize;
    let (mut next, mut turn, mut looked) = (Instant::now() + Duration::from_secs(4), 0usize, Instant::now());
    loop {
        std::thread::sleep(Duration::from_millis(60));
        let Some((said, how)) = DOOM.lock().ok().map(|doom| (doom.said.clone(), doom.now.how)) else { return };
        let window = hooks::WINDOW.load(Relaxed);
        // Silent while somebody does something else, like the game itself.
        let here = window != 0 && unsafe { GetForegroundWindow() } as isize == window;
        let loud = if here { f32::from_bits(VOLUME.load(Relaxed)) } else { 0.02 };
        let on = said.is_some();
        for (sound, share) in ONCE.lock().map(|mut once| std::mem::take(&mut *once)).unwrap_or_default() {
            hits += 1;
            let name = format!("doomhit{}", hits % 4);
            say(&format!("close {name}"));
            if say(&format!("open \"{}\" type mpegvideo alias {name}", folder.join(format!("CITY_{sound}.MP3")).display())).is_some() {
                say(&format!("setaudio {name} volume to {}", (share * loud * 1000.) as i32));
                say(&format!("play {name}"));
            }
        }
        // Looked up once for each of them: that reads files.
        if let Some(said) = said.as_ref().filter(|said| (&said.boss, said.song) != (&who.0, who.1)) {
            (who, file) = ((said.boss.clone(), said.song), played(&folder, &said.boss, said.song));
        }
        if own.is_none() && force::plays() && is_there() {
            own = Some(playable(&folder, FORCE));
        }
        let forced = force::plays() && own.is_some();
        inside.step(&folder, own.as_deref().unwrap_or(FORCE), if forced { loud } else { 0. }, if forced { 0.2 } else { 0.12 });
        if inside.open && !told && inside.loud > 0.2 {
            told = true;
            crate::graphics::note(&format!("speed force: the music is {} at {} of {} ms", say("status doomforce mode").unwrap_or("?".into()), say("status doomforce position").unwrap_or_default(), say("status doomforce length").unwrap_or_default()));
        }
        told &= inside.open;
        music.step(&folder, &file, if on && !forced { loud } else { 0. }, 0.035);
        let chooses = !on && CHOOSES.lock().is_ok_and(|chooses| chooses.is_some_and(|since| since.elapsed() < Duration::from_secs(5)));
        if let Some(before) = &before {
            theme.step(&folder, before, if chooses { loud } else { 0. }, 0.035);
        }
        OWN.store(forced && inside.open || on && music.open || chooses && theme.open, Relaxed);
        let much = if on { how * loud } else { 0. };
        for (sound, file, share, from) in [(&mut quake, "CITY_QUAKE", 0.75, 0.05), (&mut wind, "CITY_WIND", 0.6, 0.1), (&mut panic, "CITY_PANIC", 0.7, 0.2), (&mut far, "CITY_SIRENS", 0.5, 0.25), (&mut siren, "CITY_SIREN", 0.42, 0.6)] {
            sound.step(&folder, file, if how > from { much * share } else { 0. }, 0.02);
        }
        if on && Instant::now() >= next && how > 0.2 {
            // Something happens somewhere in the city; the worse it is the more often.
            const SHOTS: [&str; 7] = ["SCREAM", "BLAST", "FLEE", "CRUMBLE", "BLAST", "KLAXON", "FALL"];
            let (name, file) = (format!("doomshot{}", turn % 4), SHOTS[(turn * 5 + 1) % SHOTS.len()]);
            turn += 1;
            say(&format!("close {name}"));
            if say(&format!("open \"{}\" type mpegvideo alias {name}", folder.join(format!("CITY_{file}.MP3")).display())).is_some() {
                say(&format!("setaudio {name} volume to {}", (much * 700.) as i32));
                say(&format!("play {name}"));
            }
            next = Instant::now() + Duration::from_millis((2200. + 7000. * (1. - how)) as u64);
        }
        if looked.elapsed() > Duration::from_secs(1) {
            looked = Instant::now();
            // One whose length Windows got wrong stops at its end instead of going round.
            for one in [&music, &theme, &inside] {
                if one.open && one.loud > 0.01 && say(&format!("status {} mode", one.name)).is_some_and(|mode| mode == "stopped") {
                    say(&format!("play {} from 0 repeat", one.name));
                }
            }
            if let Ok(mut heard) = HEARD.lock() {
                *heard = format!("theme {} {} at {} of {}, volume {:.2}; track {} {} at {} of {}, volume {:.2}, shots {turn}", before.as_deref().unwrap_or("none"), say("status doomtheme mode").unwrap_or("none".into()), say("status doomtheme position").unwrap_or_default(), say("status doomtheme length").unwrap_or_default(), theme.loud, file, say("status doommusic mode").unwrap_or("none".into()), say("status doommusic position").unwrap_or_default(), say("status doommusic length").unwrap_or_default(), music.loud);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_comes_up_in_seconds_and_goes_again() {
        let mut doom = Doom { said: None, now: Shown { colour: [0.; 3], how: 0., kind: 0., time: 0., flash: 0. }, quake: 0., next: 1. };
        doom.step(1.);
        assert_eq!(doom.now.how, 0.);
        doom.said = Some(Said { boss: "Hades".into(), how: 0.9, kind: 2, colour: [0.2, 1., 0.5], song: None });
        let mut heaves = 0;
        for _ in 0..600 {
            let before = doom.quake;
            doom.step(1. / 60.);
            heaves += usize::from(doom.quake > before + 0.2);
        }
        assert!(doom.now.how > 0.85 && (0..3).all(|n| (doom.now.colour[n] - [0.2, 1., 0.5][n]).abs() < 0.01) && doom.now.kind == 2. && heaves >= 2, "{:?} {heaves}", doom.now);
        doom.said = None;
        (0..1200).for_each(|_| doom.step(1. / 60.));
        assert!(doom.now.how < 0.01 && doom.quake < 0.05);
    }

    #[test]
    fn nothing_of_it_is_under_water() {
        let shown = Shown { colour: [0.2, 1., 0.5], how: 0.8, kind: 2., time: 1., flash: 0.5 };
        assert_eq!(shown.under(f32::MIN), Some(shown));
        assert!(shown.under(-20.).is_some_and(|one| one.how < 0.8 && one.how > 0.1));
        assert_eq!(shown.under(100.), None);
    }

    #[test]
    fn a_track_is_called_like_its_boss() {
        assert_eq!((track("Ra's al Ghul"), track("Two-Face")), ("BOSS_RASALGHUL".to_owned(), "BOSS_TWOFACE".to_owned()));
        // The player's own music comes first.
        let folder = std::env::temp_dir().join(format!("doom-check-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("MY MUSIC")).unwrap();
        for file in ["MY MUSIC\\HERO.MP3", "MY MUSIC\\5G.MP3", "MY MUSIC\\BANE.MP3"] {
            std::fs::write(folder.join(file), b"").unwrap();
        }
        // Then the song of the fight, or the next one that is there; and for the least of them DCUO's.
        assert_eq!([("Doomsday", Some(0)), ("Bane", Some(0)), ("Tala", Some(1)), ("Hades", Some(9)), ("Gizmo", None)].map(|(boss, song)| played(&folder, boss, song)), ["MY MUSIC\\HERO", "MY MUSIC\\Bane", "MY MUSIC\\5G", "MY MUSIC\\HERO", "BOSS_GIZMO"]);
        assert_eq!((SONGS.0.len(), SONGS.1.as_slice()), (10, ["MY MUSIC\\IF LOOKS COULD KILL".to_owned()].as_slice()));
        assert_eq!(played(&folder.join("none"), "Tala", Some(3)), "BOSS_TALA");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
