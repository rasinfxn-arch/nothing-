//! For checks only: with DCUO_SNAP set to a folder, the picture on screen is written there whenever a file named "now" is
//! put into it. So a check can see the game without its window being in front.
use std::path::PathBuf;
use std::sync::LazyLock;
use windows::core::Result;
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Graphics::Direct3D9::*;

static FOLDER: LazyLock<Option<PathBuf>> = LazyLock::new(|| std::env::var_os("DCUO_SNAP").map(PathBuf::from));

/// What the game's window was told last, and how often the game looked at the controller and saw a button.
static HEARD: std::sync::Mutex<(Vec<String>, u32, u32)> = std::sync::Mutex::new((Vec::new(), 0, 0));

pub fn heard(message: u32, w: usize) {
    // Not what comes all the time: timers, the mouse, asking who is there.
    if wanted() && !matches!(message, 0x113 | 0x200 | 0x20 | 0x84 | 0x7f | 0x0f | 0x14 | 0x443..=0x8443) {
        if let Ok(mut heard) = HEARD.lock() {
            if heard.0.len() > 24 {
                heard.0.remove(0);
            }
            heard.0.push(format!("{message:x}:{w:x}"));
        }
    }
}

pub fn pad_seen(buttons: u16) {
    if wanted() {
        if let Ok(mut heard) = HEARD.lock() {
            heard.1 += 1;
            heard.2 += u32::from(buttons != 0);
        }
    }
}

/// What a check does with what players build (`scene`): it is in the file "scene", once.
pub fn scene() {
    if let Some(file) = FOLDER.as_ref().map(|folder| folder.join("scene")) {
        if let Ok(text) = std::fs::read_to_string(&file) {
            let _ = std::fs::remove_file(&file);
            if let Ok(what) = serde_json::from_str(&text) {
                crate::scene::plays(&what);
            }
        }
    }
}

/// The hour a check wants it to be: it is in the file "hour".
pub fn hour() -> Option<f32> {
    static HOUR: std::sync::Mutex<(Option<std::time::Instant>, Option<f32>)> = std::sync::Mutex::new((None, None));
    let (folder, mut hour) = (FOLDER.as_ref()?, HOUR.lock().ok()?);
    if hour.0.is_none_or(|looked| looked.elapsed() > std::time::Duration::from_millis(200)) {
        *hour = (Some(std::time::Instant::now()), std::fs::read_to_string(folder.join("hour")).ok().and_then(|text| text.trim().parse().ok()));
    }
    hour.1
}

/// The keys a check holds down, by their numbers: they are in the file "keys".
pub fn held() -> Vec<u8> {
    static HELD: std::sync::Mutex<(Option<std::time::Instant>, Vec<u8>)> = std::sync::Mutex::new((None, Vec::new()));
    let (Some(folder), Ok(mut held)) = (std::env::var_os("DCUO_SNAP"), HELD.lock()) else { return Vec::new() };
    if held.0.is_none_or(|looked| looked.elapsed() > std::time::Duration::from_millis(15)) {
        let text = std::fs::read_to_string(std::path::Path::new(&folder).join("keys")).unwrap_or_default();
        *held = (Some(std::time::Instant::now()), text.split_whitespace().filter_map(|word| word.parse().ok()).collect());
    }
    held.1.clone()
}

/// Which of the game's input devices is the keyboard.
static KEYBOARD: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub fn device(device: usize, keyboard: bool) {
    if wanted() {
        println!("input device {device:x} keyboard {keyboard}");
        if keyboard {
            KEYBOARD.store(device, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

pub fn is_keyboard(device: usize) -> bool {
    KEYBOARD.load(std::sync::atomic::Ordering::Relaxed) == device
}

/// Keys that went down or up since this was asked last.
pub fn changed(most: usize) -> Vec<(u8, bool)> {
    static BEFORE: std::sync::Mutex<Vec<u8>> = std::sync::Mutex::new(Vec::new());
    let (now, Ok(mut before)) = (held(), BEFORE.lock()) else { return Vec::new() };
    let mut out: Vec<(u8, bool)> = now.iter().filter(|key| !before.contains(key)).map(|key| (*key, true)).chain(before.iter().filter(|key| !now.contains(key)).map(|key| (*key, false))).collect();
    out.truncate(most);
    for (key, down) in &out {
        if *down { before.push(*key) } else { before.retain(|one| one != key) }
    }
    out
}

pub fn holds(key: i32) -> bool {
    u8::try_from(key).is_ok_and(|key| held().contains(&key))
}

pub fn wanted() -> bool {
    FOLDER.is_some()
}

/// A controller for checks: the file "pad" holds buttons, the sticks (left x y, right x y, -1 to 1) and the triggers.
pub fn pad() -> Option<[f32; 7]> {
    static LAST: std::sync::Mutex<(Option<std::time::Instant>, Option<[f32; 7]>)> = std::sync::Mutex::new((None, None));
    let folder = FOLDER.as_ref()?;
    let mut last = LAST.lock().ok()?;
    if last.0.is_none_or(|at| at.elapsed().as_millis() > 25) {
        let text = std::fs::read_to_string(folder.join("pad")).unwrap_or_default();
        let all: Vec<f32> = text.split_whitespace().filter_map(|word| word.parse().ok()).collect();
        *last = (Some(std::time::Instant::now()), all.try_into().ok().or(last.1));
    }
    last.1
}

/// Where the menu's arrow is, where the system's pointer, and the movement the game was told of: only what changed.
pub fn arrow(system: (i32, i32), moved: (i32, i32), arrow: egui::Pos2) {
    static LAST: std::sync::Mutex<Option<((i32, i32), [i32; 2])>> = std::sync::Mutex::new(None);
    let Some(folder) = FOLDER.as_ref() else { return };
    let now = (system, [arrow.x.round() as i32, arrow.y.round() as i32]);
    if LAST.lock().is_ok_and(|mut last| last.replace(now) != Some(now)) || moved != (0, 0) {
        use std::io::Write;
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_millis() % 10_000_000);
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(folder.join("arrow.txt")) {
            let _ = writeln!(file, "{at} {} {} {} {} {} {}", system.0, system.1, moved.0, moved.1, now.1[0], now.1[1]);
        }
    }
}

/// A pointer for checks: the file "mouse" says where it is in the game's window.
pub fn pointer() -> Option<[i32; 2]> {
    let text = std::fs::read_to_string(FOLDER.as_ref()?.join("mouse")).ok()?;
    let mut two = text.split_whitespace().map(|word| word.parse().ok());
    Some([two.next()??, two.next()??])
}

pub unsafe fn look(device: &IDirect3DDevice9) {
    let Some(folder) = &*FOLDER else { return };
    // Other settings of the picture, for a look at the difference: the file "look" holds those that change.
    if let Ok(text) = std::fs::read_to_string(folder.join("look")) {
        let _ = std::fs::remove_file(folder.join("look"));
        crate::graphics::try_out(&serde_json::from_str(&text).unwrap_or_default());
    }
    let asked = folder.join("now");
    if !asked.is_file() {
        return;
    }
    let _ = std::fs::remove_file(&asked);
    {
        let mut told = crate::graphics::TOLD.lock().unwrap_or_else(|broken| broken.into_inner());
        let mut text: Vec<String> = told.iter().map(|((first, count), (times, last))| format!("c{first} x{count}: {times} times {last:?}")).collect();
        text.push(format!("calls {:?}", crate::graphics::CALLS));
        let camera = crate::graphics::seen_from();
        text.push(format!("seen from {:?} {:?} {:?} {:?} {:?}", camera.at, camera.right, camera.up, camera.ahead, camera.lens));
        text.push(crate::inside::told());
        text.push(crate::pad::told());
        text.push([crate::things::told(), crate::embers::said(), crate::bottles::said(), crate::doom::heard()].join("\n"));
        text.push(format!("heard {:?} menu open {:?}", HEARD.lock().map(|heard| heard.clone()).unwrap_or_default(), crate::hooks::OPEN));
        if let Err(why) = std::fs::write(folder.join(format!("numbers-{}.txt", std::time::UNIX_EPOCH.elapsed().map_or(0, |since| since.as_millis()))), text.join("\n")) {
            let _ = std::fs::write(folder.join("failed-numbers.txt"), why.to_string());
        }
        told.clear();
    }
    if let Err(why) = save(device, folder) {
        let _ = std::fs::write(folder.join("failed.txt"), why.to_string());
    }
}

unsafe fn save(device: &IDirect3DDevice9, folder: &std::path::Path) -> Result<()> {
    let (screen, (w, h), _) = crate::graphics::picture(device)?;
    let mut about = D3DSURFACE_DESC::default();
    screen.GetDesc(&mut about)?;
    let mut memory = None;
    device.CreateOffscreenPlainSurface(about.Width, about.Height, about.Format, D3DPOOL_SYSTEMMEM, &mut memory, std::ptr::null_mut())?;
    let memory: IDirect3DSurface9 = memory.ok_or(E_FAIL)?;
    device.GetRenderTargetData(&screen, &memory)?;
    let mut locked = D3DLOCKED_RECT::default();
    memory.LockRect(&mut locked, std::ptr::null(), D3DLOCK_READONLY as u32)?;
    let (w, h) = (w as usize, h as usize);
    let mut out = Vec::with_capacity(8 + w * h * 4);
    out.extend((w as u32).to_le_bytes());
    out.extend((h as u32).to_le_bytes());
    for y in 0..h {
        out.extend_from_slice(std::slice::from_raw_parts(locked.pBits.cast::<u8>().offset(y as isize * locked.Pitch as isize), w * 4));
    }
    memory.UnlockRect()?;
    // Whole or not at all: somebody waits for it.
    let part = folder.join("picture.part");
    let _ = std::fs::write(&part, out);
    let _ = std::fs::rename(part, folder.join("picture.raw"));
    Ok(())
}
