//! DCUO's own music is quiet while the crew's plays (`doom.rs`). The game's sounds are in groups, each with a volume, and it has one
//! function that fades a group: what it is told counts on top of what the player set in DCUO's menu, so 1 is always as it was.
//!
//! Only in the version of DCGAME.EXE this was written for, and only with the game's own device for sounds.
use crate::{doom, engine, snap};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

/// Where the game keeps the device, the table of that kind of device, and the function with its first bytes.
const DEVICE: usize = 0x216_55d0;
const TABLE: usize = 0x1dc_6768;
const FADE: usize = 0x117_9700;
const FADE_BEGINS: [u8; 24] = [0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x08, 0x48, 0x89, 0x70, 0x10, 0x48, 0x89, 0x78, 0x18, 0x4c, 0x89, 0x60, 0x20, 0x55, 0x41, 0x56, 0x41, 0x57];

/// Finds a group by its name, for checks: how loud it is now, its own table says at this place.
const FIND: usize = 0x117_9030;
const HOW_LOUD: usize = 0x48;

/// Text as the game has it: how long it is, and how much room there is, both with the end.
#[repr(C)]
struct Text {
    letters: *const u16,
    count: i32,
    room: i32,
}

/// How often the music was looked at while it is quiet. 0: it is as the game has it.
static QUIET: AtomicU32 = AtomicU32::new(0);

/// How loud DCUO's music is, for checks. Less than nothing: nobody looked.
static LOUD: AtomicU32 = AtomicU32::new(0xbf80_0000);

pub fn said() -> String {
    format!("DCUO's music at {:.3}", f32::from_bits(LOUD.load(Relaxed)))
}

/// A few times a second, on the thread that runs the game.
pub unsafe fn tick() {
    let (quiet, was) = (doom::own_music(), QUIET.load(Relaxed));
    if !quiet && was == 0 && !snap::wanted() {
        return;
    }
    let base = GetModuleHandleW(std::ptr::null()) as *const u8;
    let device = base.add(DEVICE).cast::<*const *const u8>().read();
    if !engine::check(base) || std::slice::from_raw_parts(base.add(FADE), FADE_BEGINS.len()) != FADE_BEGINS || device.is_null() || *device != base.add(TABLE) {
        return;
    }
    let letters: [u16; 6] = [b'm', b'u', b's', b'i', b'c', 0].map(u16::from);
    let name = Text { letters: letters.as_ptr(), count: 6, room: 6 };
    if snap::wanted() {
        let find = std::mem::transmute::<*const u8, unsafe extern "system" fn(*const *const u8, *const Text) -> *const *const usize>(base.add(FIND));
        let group = find(device, &name);
        if !group.is_null() {
            let mut loud = 0f32;
            std::mem::transmute::<usize, unsafe extern "system" fn(*const *const usize, *mut f32) -> i32>(*(*group).byte_add(HOW_LOUD))(group, &mut loud);
            LOUD.store(loud.to_bits(), Relaxed);
        }
        if !quiet && was == 0 {
            return;
        }
    }
    QUIET.store(if quiet { was + 1 } else { 0 }, Relaxed);
    // It fades once. After that it is only seen to that it stays: the game sets it anew when its own menu is used.
    if quiet && was > 0 && (was < 12 || was % 8 != 0) {
        return;
    }
    let fade = std::mem::transmute::<*const u8, unsafe extern "system" fn(*const *const u8, *const Text, f32, f32)>(base.add(FADE));
    fade(device, &name, if quiet { 0. } else { 1. }, if quiet && was > 0 { 0. } else { 0.8 });
}
