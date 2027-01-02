//! Ways into the game: its picture, its window and its mouse.
//!
//! The game's own calls are redirected through its import table and through the tables of its Direct3D and
//! DirectInput objects. Every replacement calls the original, so other mods that do the same keep working.
use crate::{charge, engine, force, graphics, inside, launch, menu, pad, quiet, ram, snap, things, tint, toss, ways};
use std::cell::Cell;
use std::ffi::{c_void, CStr};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering::{Acquire, Relaxed, Release}};
use std::sync::{Mutex, OnceLock};
use windows::core::Interface;
use windows::Win32::Graphics::Direct3D9::{IDirect3DDevice9, IDirect3DSwapChain9, D3DCLEAR_ZBUFFER, D3DCREATE_PUREDEVICE, D3DFORMAT, D3DSAMPLERSTATETYPE};
use windows_sys::core::{BOOL, GUID, HRESULT};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::Devices::HumanInterfaceDevice::{DI8DEVTYPE_1STPERSON, DI8DEVTYPE_JOYSTICK, DIDEVICEINSTANCEW};
use windows_sys::Win32::System::Diagnostics::Debug::{IMAGE_DIRECTORY_ENTRY_IMPORT, IMAGE_NT_HEADERS64};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Memory::{VirtualProtect, PAGE_EXECUTE_READWRITE};
use windows_sys::Win32::System::SystemServices::{IMAGE_DOS_HEADER, IMAGE_IMPORT_BY_NAME, IMAGE_IMPORT_DESCRIPTOR};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CAPITAL, VK_F5, VK_F9, VK_NUMLOCK, VK_SCROLL, VK_SPACE};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Whether the menu is on screen. The game gets no keys, clicks or controller while it is.
pub static OPEN: AtomicBool = AtomicBool::new(false);
pub static WINDOW: AtomicIsize = AtomicIsize::new(0);

/// The original functions the game imports, by number.
static ORIGINAL: [AtomicUsize; 11] = [const { AtomicUsize::new(0) }; 11];
const CREATE_D3D: usize = 0;
const SET_CURSOR: usize = 1;
const CLIP_CURSOR: usize = 2;
const CREATE_INPUT: usize = 3;
/// Only for checks (`is_background_check`).
const FRONT: [usize; 3] = [4, 5, 6];
const POINTER: usize = 7;
const KEYS: [usize; 3] = [8, 9, 10];
static WINDOW_PROC: AtomicUsize = AtomicUsize::new(0);

/// The places of the functions replaced here, in the tables of Direct3D's and DirectInput's objects.
const CREATE_DEVICE: usize = 16;
const PRESENT: usize = 17;
const SWAP_PRESENT: usize = 3;
const RESET: usize = 16;
const CREATE_DEPTH: usize = 29;
const SET_TARGET: usize = 37;
const SET_DEPTH: usize = 39;
const CLEAR: usize = 43;
const SET_SAMPLER: usize = 69;
const SET_NUMBERS: usize = 94;
/// Four ways to draw something.
const DRAW: usize = 81;
/// The timer that wakes the engine's part up, on the thread of the window.
const ENGINE_TIMER: usize = 0x4443;
/// Our own message to that thread: what about the jump key?
const LOOK_AT_KEY: u32 = WM_APP + 0x443;
const LOOK_AT_RUN: u32 = WM_APP + 0x444;
/// What the jump key does, and what the game knows of it.
static KEY: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];
const INPUT_DEVICE: usize = 3;
const INPUT_DEVICES: usize = 4;
const MOUSE_STATE: usize = 9;
const MOUSE_DATA: usize = 10;

/// The original function `$n`, as the type of its replacement.
macro_rules! original {
    ($slot:expr, fn($($arg:ty),*) -> $out:ty) => {
        std::mem::transmute::<usize, unsafe extern "system" fn($($arg),*) -> $out>($slot.load(Relaxed))
    };
}

/// A place in an object's table that was taken over.
struct Taken {
    place: usize,
    /// Our function, which is there now, and the one that was there.
    ours: usize,
    original: usize,
}

/// Two objects of one kind can have tables of their own: Steam's overlay hands the game a wrapper around the real object
/// and calls the real one from there. So every place keeps its own original. With one for both, the real object was
/// handed to the wrapper's function, and that closed the game as it set up its picture.
static TAKEN: Mutex<Vec<Taken>> = Mutex::new(Vec::new());

/// What was at place `n` of this object's table before `ours`.
unsafe fn before(object: *mut c_void, n: usize, ours: usize) -> usize {
    let place = (*object.cast::<*mut usize>()).add(n) as usize;
    let taken = TAKEN.lock().unwrap_or_else(|broken| broken.into_inner());
    // A table somebody copied after it was changed has our function at a place nobody noted: the first original is its own.
    let found = taken.iter().find(|t| t.place == place && t.ours == ours).or_else(|| taken.iter().find(|t| t.ours == ours));
    found.expect("only called from a table it was put into").original
}

/// What `$ours` took the place of in this object's table, as the type of its replacement.
macro_rules! before {
    ($object:expr, $n:expr, $ours:expr, fn($($arg:ty),*) -> $out:ty) => {
        std::mem::transmute::<usize, unsafe extern "system" fn($($arg),*) -> $out>(before($object, $n, $ours as *const () as usize))
    };
}

/// The original of a function the game calls thousands of times a picture: looked up once, as there is one device.
struct Quick {
    place: AtomicUsize,
    original: AtomicUsize,
}

impl Quick {
    const NEW: Quick = Quick { place: AtomicUsize::new(0), original: AtomicUsize::new(0) };

    unsafe fn before(&self, object: *mut c_void, n: usize, ours: usize) -> usize {
        let place = (*object.cast::<*mut usize>()).add(n) as usize;
        if self.place.load(Acquire) == place {
            return self.original.load(Relaxed);
        }
        let original = before(object, n, ours);
        self.original.store(original, Relaxed);
        self.place.store(place, Release);
        original
    }
}

/// The same as `before!`, for those.
macro_rules! quick {
    ($object:expr, $n:expr, $ours:expr, fn($($arg:ty),*) -> $out:ty) => {{
        static QUICK: Quick = Quick::NEW;
        std::mem::transmute::<usize, unsafe extern "system" fn($($arg),*) -> $out>(QUICK.before($object, $n, $ours as *const () as usize))
    }};
}

pub unsafe fn write(slot: *mut usize, value: usize) {
    let mut old = 0;
    if VirtualProtect(slot.cast(), 8, PAGE_EXECUTE_READWRITE, &mut old) != 0 {
        slot.write(value);
        VirtualProtect(slot.cast(), 8, old, &mut old);
    }
}

/// Puts `ours` into place `n` of an object's function table. Objects of a kind mostly share one table.
unsafe fn table(object: *mut c_void, n: usize, ours: usize) {
    let slot = (*object.cast::<*mut usize>()).add(n);
    let there = *slot;
    if there == ours {
        return;
    }
    let mut taken = TAKEN.lock().unwrap_or_else(|broken| broken.into_inner());
    match taken.iter().find(|t| t.place == slot as usize) {
        // Somebody else put theirs over ours and calls ours from there. Taking it over again would make a circle.
        Some(known) if known.original != there => return,
        Some(_) => {}
        None => taken.push(Taken { place: slot as usize, ours, original: there }),
    }
    write(slot, ours);
}

/// Redirects one function the game program imports.
unsafe fn import(library: &str, function: &CStr, new: usize, original: &AtomicUsize) {
    let base = GetModuleHandleW(std::ptr::null()) as *const u8;
    let header = base.add((*base.cast::<IMAGE_DOS_HEADER>()).e_lfanew as usize).cast::<IMAGE_NT_HEADERS64>();
    let imports = (*header).OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT as usize].VirtualAddress as usize;
    let mut entry = base.add(imports).cast::<IMAGE_IMPORT_DESCRIPTOR>();
    while (*entry).Name != 0 {
        let name = CStr::from_ptr(base.add((*entry).Name as usize).cast()).to_string_lossy();
        if name.eq_ignore_ascii_case(library) {
            let mut names = base.add((*entry).Anonymous.OriginalFirstThunk as usize).cast::<usize>();
            let mut slots = base.add((*entry).FirstThunk as usize).cast::<usize>() as *mut usize;
            while *names != 0 {
                if *names >> 63 == 0 && CStr::from_ptr((*base.add(*names).cast::<IMAGE_IMPORT_BY_NAME>()).Name.as_ptr().cast()) == function {
                    original.store(*slots, Relaxed);
                    write(slots, new);
                }
                (names, slots) = (names.add(1), slots.add(1));
            }
        }
        entry = entry.add(1);
    }
}

/// Wherever the game program would call one function of ours, it calls another.
unsafe fn redirect(from: usize, to: usize) -> bool {
    let base = GetModuleHandleW(std::ptr::null()) as *const u8;
    let header = base.add((*base.cast::<IMAGE_DOS_HEADER>()).e_lfanew as usize).cast::<IMAGE_NT_HEADERS64>();
    let imports = (*header).OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT as usize].VirtualAddress as usize;
    let (mut entry, mut found) = (base.add(imports).cast::<IMAGE_IMPORT_DESCRIPTOR>(), false);
    while imports != 0 && (*entry).Name != 0 {
        let mut slots = base.add((*entry).FirstThunk as usize).cast::<usize>() as *mut usize;
        while *slots != 0 {
            if *slots == from {
                write(slots, to);
                found = true;
            }
            slots = slots.add(1);
        }
        entry = entry.add(1);
    }
    found
}

/// With or without the menu.
pub unsafe fn install_input() {
    for (known, ours) in pad::ours() {
        redirect(known, ours);
    }
    import("dinput8.dll", c"DirectInput8Create", create_input as *const () as usize, &ORIGINAL[CREATE_INPUT]);
}

pub unsafe fn install() {
    import("d3d9.dll", c"Direct3DCreate9", create_d3d as *const () as usize, &ORIGINAL[CREATE_D3D]);
    import("user32.dll", c"SetCursorPos", set_cursor as *const () as usize, &ORIGINAL[SET_CURSOR]);
    import("user32.dll", c"ClipCursor", clip_cursor as *const () as usize, &ORIGINAL[CLIP_CURSOR]);
    if snap::wanted() {
        // A check plays the game while its window is behind the others: the game still takes itself for the one in use.
        for (function, original) in [c"GetForegroundWindow", c"GetActiveWindow", c"GetFocus"].into_iter().zip(FRONT) {
            import("user32.dll", function, in_front as *const () as usize, &ORIGINAL[original]);
        }
        import("user32.dll", c"GetCursorPos", pointer as *const () as usize, &ORIGINAL[POINTER]);
        import("user32.dll", c"GetAsyncKeyState", async_key as *const () as usize, &ORIGINAL[KEYS[0]]);
        import("user32.dll", c"GetKeyState", key_state as *const () as usize, &ORIGINAL[KEYS[1]]);
        import("user32.dll", c"GetKeyboardState", keyboard as *const () as usize, &ORIGINAL[KEYS[2]]);
    }
    if let Err(why) = inside::install() {
        graphics::note(why);
    }
}

// --- the picture ---------------------------------------------------------------------------------------------

unsafe extern "system" fn create_d3d(version: u32) -> *mut c_void {
    let d3d = original!(ORIGINAL[CREATE_D3D], fn(u32) -> *mut c_void)(version);
    if !d3d.is_null() {
        table(d3d, CREATE_DEVICE, create_device as *const () as usize);
    }
    d3d
}

unsafe extern "system" fn create_device(this: *mut c_void, adapter: u32, kind: u32, focus: HWND, flags: u32, settings: *mut c_void, out: *mut *mut c_void) -> HRESULT {
    let better = graphics::wanted();
    // A "pure" device does not answer what state it is in, and that has to be put back after drawing something else.
    let flags = if better { flags & !(D3DCREATE_PUREDEVICE as u32) } else { flags };
    let result = before!(this, CREATE_DEVICE, create_device, fn(*mut c_void, u32, u32, HWND, u32, *mut c_void, *mut *mut c_void) -> HRESULT)(
        this, adapter, kind, focus, flags, settings, out);
    if result >= 0 && !out.is_null() && !(*out).is_null() {
        WINDOW.store(focus as isize, Relaxed);
        table(*out, PRESENT, present as *const () as usize);
        if let Some(chain) = IDirect3DDevice9::from_raw_borrowed(&*out).and_then(|d| d.GetSwapChain(0).ok()) {
            table(chain.as_raw(), SWAP_PRESENT, swap_present as *const () as usize);
        }
        if better {
            for (n, ours) in [
                (RESET, reset as *const () as usize), (CREATE_DEPTH, create_depth as *const () as usize), (SET_TARGET, set_target as *const () as usize), (SET_DEPTH, set_depth as *const () as usize),
                (CLEAR, clear as *const () as usize), (SET_SAMPLER, set_sampler as *const () as usize), (DRAW, draw as *const () as usize), (DRAW + 1, draw_indexed as *const () as usize),
                (SET_NUMBERS, set_numbers as *const () as usize), (DRAW + 2, draw_up as *const () as usize), (DRAW + 3, draw_indexed_up as *const () as usize),
            ] {
                table(*out, n, ours);
            }
            graphics::made(flags);
        }
    }
    result
}

/// Direct3D puts its own functions for setting things back into the table whenever a state block is made or applied, which
/// happens for every picture here. Without this nothing of that is heard after the first one.
pub unsafe fn again(device: &IDirect3DDevice9) {
    for (n, ours) in [(SET_SAMPLER, set_sampler as *const () as usize), (SET_NUMBERS, set_numbers as *const () as usize)] {
        table(device.as_raw(), n, ours);
    }
}

/// Runs something of the graphics. Whatever goes wrong in it, the game goes on.
unsafe fn watched<T: Default>(this: *mut c_void, work: impl FnOnce(&IDirect3DDevice9) -> T) -> T {
    let Some(device) = IDirect3DDevice9::from_raw_borrowed(&this) else { return T::default() };
    catch_unwind(AssertUnwindSafe(|| work(device))).unwrap_or_default()
}

unsafe extern "system" fn reset(this: *mut c_void, settings: *mut c_void) -> HRESULT {
    let _ = catch_unwind(graphics::lost);
    before!(this, RESET, reset, fn(*mut c_void, *mut c_void) -> HRESULT)(this, settings)
}

#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn create_depth(this: *mut c_void, width: u32, height: u32, format: u32, samples: i32, quality: u32, discard: BOOL, out: *mut *mut c_void, shared: *mut c_void) -> HRESULT {
    if !out.is_null() {
        if let Some(ours) = watched(this, |device| graphics::depth_wanted(device, (width, height), D3DFORMAT(format), samples)) {
            *out = ours.into_raw();
            return 0;
        }
    }
    before!(this, CREATE_DEPTH, create_depth, fn(*mut c_void, u32, u32, u32, i32, u32, BOOL, *mut *mut c_void, *mut c_void) -> HRESULT)(this, width, height, format, samples, quality, discard, out, shared)
}

unsafe extern "system" fn set_target(this: *mut c_void, n: u32, surface: *mut c_void) -> HRESULT {
    let result = quick!(this, SET_TARGET, set_target, fn(*mut c_void, u32, *mut c_void) -> HRESULT)(this, n, surface);
    if n == 0 && result >= 0 {
        graphics::target_set(surface as usize);
    }
    result
}

unsafe extern "system" fn set_depth(this: *mut c_void, surface: *mut c_void) -> HRESULT {
    let result = quick!(this, SET_DEPTH, set_depth, fn(*mut c_void, *mut c_void) -> HRESULT)(this, surface);
    if result >= 0 {
        graphics::depth_set(surface as usize);
    }
    result
}

unsafe extern "system" fn clear(this: *mut c_void, count: u32, areas: *const c_void, what: u32, colour: u32, depth: f32, stencil: u32) -> HRESULT {
    if what & D3DCLEAR_ZBUFFER as u32 != 0 {
        watched(this, |device| graphics::wiped(device));
    }
    quick!(this, CLEAR, clear, fn(*mut c_void, u32, *const c_void, u32, u32, f32, u32) -> HRESULT)(this, count, areas, what, colour, depth, stencil)
}

unsafe extern "system" fn set_sampler(this: *mut c_void, stage: u32, what: i32, value: u32) -> HRESULT {
    quick!(this, SET_SAMPLER, set_sampler, fn(*mut c_void, u32, i32, u32) -> HRESULT)(this, stage, what, graphics::sampler(stage, D3DSAMPLERSTATETYPE(what), value))
}

/// Numbers for the shaders that place things: the first ones are the camera.
unsafe extern "system" fn set_numbers(this: *mut c_void, first: u32, numbers: *const f32, count: u32) -> HRESULT {
    graphics::numbers(first, numbers, count);
    quick!(this, SET_NUMBERS, set_numbers, fn(*mut c_void, u32, *const f32, u32) -> HRESULT)(this, first, numbers, count)
}

unsafe extern "system" fn draw(this: *mut c_void, kind: i32, first: u32, count: u32) -> HRESULT {
    let undo = watched(this, |device| {
        graphics::draws(device);
        tint::before(device, 0, None, count)
    });
    let result = quick!(this, DRAW, draw, fn(*mut c_void, i32, u32, u32) -> HRESULT)(this, kind, first, count);
    if let Some(undo) = undo {
        watched(this, |device| tint::after(device, undo));
    }
    result
}

unsafe extern "system" fn draw_indexed(this: *mut c_void, kind: i32, base: i32, least: u32, vertices: u32, first: u32, count: u32) -> HRESULT {
    let undo = watched(this, |device| {
        graphics::draws(device);
        crate::stage::sees(device, kind, base, least, vertices, first, count);
        tint::before(device, 1, None, count)
    });
    let result = quick!(this, DRAW + 1, draw_indexed, fn(*mut c_void, i32, i32, u32, u32, u32, u32) -> HRESULT)(this, kind, base, least, vertices, first, count);
    if let Some(undo) = undo {
        watched(this, |device| tint::after(device, undo));
    }
    result
}

unsafe extern "system" fn draw_up(this: *mut c_void, kind: i32, count: u32, vertices: *const c_void, size: u32) -> HRESULT {
    let undo = watched(this, |device| {
        graphics::draws(device);
        tint::before(device, 2, Some(tint::Loose { first: vertices as usize, size }), count)
    });
    let result = quick!(this, DRAW + 2, draw_up, fn(*mut c_void, i32, u32, *const c_void, u32) -> HRESULT)(this, kind, count, vertices, size);
    if let Some(undo) = undo {
        watched(this, |device| tint::after(device, undo));
    }
    result
}

#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn draw_indexed_up(this: *mut c_void, kind: i32, least: u32, vertices: u32, count: u32, indices: *const c_void, format: u32, data: *const c_void, size: u32) -> HRESULT {
    let undo = watched(this, |device| {
        graphics::draws(device);
        tint::before(device, 3, Some(tint::Loose { first: data as usize + least as usize * size as usize, size }), count)
    });
    let result = quick!(this, DRAW + 3, draw_indexed_up, fn(*mut c_void, i32, u32, u32, u32, *const c_void, u32, *const c_void, u32) -> HRESULT)(this, kind, least, vertices, count, indices, format, data, size);
    if let Some(undo) = undo {
        watched(this, |device| tint::after(device, undo));
    }
    result
}

thread_local! {
    static INSIDE: Cell<bool> = const { Cell::new(false) };
}

/// Draws the menu unless this call came from another one that already did.
unsafe fn before_present(device: &IDirect3DDevice9) -> bool {
    if INSIDE.replace(true) {
        return false;
    }
    let window = WINDOW.load(Relaxed) as HWND;
    if WINDOW_PROC.load(Relaxed) == 0 && !window.is_null() {
        WINDOW_PROC.store(SetWindowLongPtrW(window, GWLP_WNDPROC, window_proc as *const () as isize) as usize, Relaxed);
    }
    // Whatever goes wrong in the menu, the game goes on.
    if graphics::wanted() {
        let _ = catch_unwind(AssertUnwindSafe(|| graphics::shown(device)));
    }
    let _ = catch_unwind(AssertUnwindSafe(|| menu::frame(device)));
    let _ = catch_unwind(AssertUnwindSafe(|| snap::look(device)));
    if graphics::wanted() {
        again(device);
    }
    true
}

unsafe extern "system" fn present(this: *mut c_void, from: *const RECT, to: *const RECT, window: HWND, dirty: *const c_void) -> HRESULT {
    if !INSIDE.get() {
        graphics::shows(from.cast());
    }
    let first = IDirect3DDevice9::from_raw_borrowed(&this).is_some_and(|d| before_present(d));
    let result = before!(this, PRESENT, present, fn(*mut c_void, *const RECT, *const RECT, HWND, *const c_void) -> HRESULT)(this, from, to, window, dirty);
    if first {
        INSIDE.set(false);
    }
    result
}

unsafe extern "system" fn swap_present(this: *mut c_void, from: *const RECT, to: *const RECT, window: HWND, dirty: *const c_void, flags: u32) -> HRESULT {
    let device = IDirect3DSwapChain9::from_raw_borrowed(&this).and_then(|c| c.GetDevice().ok());
    if !INSIDE.get() {
        graphics::shows(from.cast());
    }
    let first = device.is_some_and(|d| before_present(&d));
    let result = before!(this, SWAP_PRESENT, swap_present, fn(*mut c_void, *const RECT, *const RECT, HWND, *const c_void, u32) -> HRESULT)(this, from, to, window, dirty, flags);
    if first {
        INSIDE.set(false);
    }
    result
}

// --- keys, mouse ---------------------------------------------------------------------------------------------

/// Asks the thread of the window to look at the jump key again: something may be due without it being touched.
pub fn look_at_key() {
    let window = WINDOW.load(Relaxed) as HWND;
    if !window.is_null() {
        unsafe { PostMessageW(window, LOOK_AT_KEY, 0, 0) };
    }
}

/// Somebody holds one of the keys to go somewhere.
pub fn goes_keys() -> bool {
    [b'W', b'A', b'S', b'D'].iter().any(|key| unsafe { GetAsyncKeyState(i32::from(*key)) } < 0)
}

/// The hero runs on in the Speed Force, or no longer does; `press`: nobody holds a key for that, so the game has to hear of one.
pub fn look_at_run(press: bool) {
    let window = WINDOW.load(Relaxed) as HWND;
    if !window.is_null() {
        unsafe { PostMessageW(window, LOOK_AT_RUN, usize::from(press), 0) };
    }
}

/// While the hero runs on the game does not hear that the keys for that are let go: whoever picks a place needs that hand. Afterwards it
/// hears of those that are not held any more. True: the message is done with.
unsafe fn run_key(window: HWND, message: u32, w: WPARAM) -> bool {
    const GOES: [(u8, isize); 4] = [(b'W', 0x11), (b'A', 0x1e), (b'S', 0x1f), (b'D', 0x20)];
    static KEPT: [AtomicBool; 4] = [const { AtomicBool::new(false) }; 4];
    let lets_go = |all: bool| {
        for ((key, scan), kept) in GOES.iter().zip(&KEPT) {
            if kept.swap(false, Relaxed) && (all || GetAsyncKeyState(i32::from(*key)) >= 0) {
                pass_on(window, WM_KEYUP, usize::from(*key), 1 | scan << 16 | 0b11 << 30);
            }
        }
    };
    match message {
        WM_KEYUP if force::runs_on() => {
            let which = GOES.iter().position(|(key, _)| usize::from(*key) == w);
            if let Some(n) = which {
                KEPT[n].store(true, Relaxed);
            }
            which.is_some()
        }
        LOOK_AT_RUN => {
            if !force::runs_on() {
                lets_go(false);
            } else if w == 1 {
                KEPT[0].store(true, Relaxed);
                pass_on(window, WM_KEYDOWN, usize::from(b'W'), 1 | 0x11 << 16);
            }
            true
        }
        WM_KILLFOCUS => {
            lets_go(true);
            false
        }
        _ => false,
    }
}

/// The game hears about the jump key what the super jump lets it. True: the message was about that and is done with.
/// What is typed comes by another message and is left alone.
unsafe fn jump_key(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> bool {
    let [down, known] = &KEY;
    match message {
        WM_KEYDOWN | WM_KEYUP if w == VK_SPACE as usize => down.store(message == WM_KEYDOWN, Relaxed),
        WM_KILLFOCUS => {
            launch::ends();
            down.store(false, Relaxed);
        }
        LOOK_AT_KEY => charge::on_the_games_time(),
        _ => return false,
    }
    let sees = charge::see(charge::By::Key, down.load(Relaxed));
    let changed = known.swap(sees, Relaxed) != sees;
    if message == WM_KILLFOCUS {
        return false;
    }
    if changed || sees && message == WM_KEYDOWN {
        // The scan code of the space bar; let go it was down before.
        let l = if message == LOOK_AT_KEY { 1 | 0x39 << 16 | if sees { 0 } else { 0b11 << 30 } } else { l };
        pass_on(window, if sees { WM_KEYDOWN } else { WM_KEYUP }, VK_SPACE as usize, l);
    }
    true
}

unsafe fn pass_on(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match WINDOW_PROC.load(Relaxed) {
        0 => DefWindowProcW(window, message, w, l),
        original => CallWindowProcW(std::mem::transmute::<usize, WNDPROC>(original), window, message, w, l),
    }
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    static TIMER: AtomicBool = AtomicBool::new(false);
    snap::heard(message, w);
    if !TIMER.swap(true, Relaxed) && graphics::wanted() {
        SetTimer(window, ENGINE_TIMER, 250, None);
    }
    if message == WM_TIMER && w == ENGINE_TIMER {
        static TURN: AtomicUsize = AtomicUsize::new(0);
        let _ = catch_unwind(|| quiet::tick());
        if TURN.fetch_add(1, Relaxed) % 4 == 0 {
            let _ = catch_unwind(|| engine::tick());
        }
        return 0;
    }
    if message == WM_CLOSE || message == WM_DESTROY {
        graphics::Try::closes();
    }
    if message == WM_KEYDOWN && w == VK_F9 as usize {
        if l & (1 << 30) == 0 {
            menu::toggle();
        }
        return 0;
    }
    if message == WM_KEYDOWN && w == VK_F5 as usize {
        if l & (1 << 30) == 0 {
            menu::wardrobe_key();
        }
        return 0;
    }
    if is_made_up(message, w) {
        return 0;
    }
    if run_key(window, message, w) {
        return 0;
    }
    if OPEN.load(Relaxed) {
        match message {
            WM_KEYDOWN | WM_SYSKEYDOWN | WM_CHAR => {
                menu::key(message, w);
                return 0;
            }
            WM_MOUSEWHEEL => {
                menu::scroll((w >> 16) as i16 as f32 / WHEEL_DELTA as f32);
                return 0;
            }
            // Ours, for the game's own Play.
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP if crate::roster::clicks().is_some_and(|[x, y]| l as u32 == x as u32 | (y as u32) << 16) => {}
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN | WM_RBUTTONUP | WM_MBUTTONDOWN | WM_MBUTTONUP => return 0,
            _ => {}
        }
    }
    if !OPEN.load(Relaxed) && (crate::wheel::key(message, w, l & (1 << 30) != 0) || crate::form::key(message, w, l & (1 << 30) != 0)) {
        return 0;
    }
    if matches!(message, WM_KEYDOWN | WM_KEYUP) && w == usize::from(b'F') {
        if crate::hook::presses(charge::By::Key, message == WM_KEYDOWN) {
            pad::key_touched();
            return 0;
        }
        crate::swing::presses(charge::By::Key, message == WM_KEYDOWN);
    }
    if matches!(message, WM_KEYDOWN | WM_KEYUP | WM_KILLFOCUS) && force::key(message, w, l & (1 << 30) != 0) {
        return 0;
    }
    if matches!(message, WM_KEYDOWN | WM_KEYUP) && our_key(message, w, l) {
        return 0;
    }
    if jump_key(window, message, w, l) {
        return 0;
    }
    pass_on(window, message, w, l)
}

/// E for chairs and doors, and getting up from a chair by wanting to go. True: the game must not hear of it.
unsafe fn our_key(message: u32, w: WPARAM, l: LPARAM) -> bool {
    static OURS: AtomicBool = AtomicBool::new(false);
    pad::key_touched();
    if w == usize::from(b'E') {
        if message == WM_KEYUP {
            crate::social::release();
            return OURS.swap(false, Relaxed);
        }
        if l & (1 << 30) == 0 {
            OURS.store(crate::scene::press() || things::press() || crate::water::press() || crate::social::press() || ways::slides(), Relaxed);
        }
        return OURS.load(Relaxed);
    }
    if w == usize::from(ram::THROWS) {
        static THROWS: AtomicBool = AtomicBool::new(false);
        if message == WM_KEYUP {
            return THROWS.swap(false, Relaxed);
        }
        if l & (1 << 30) == 0 {
            THROWS.store(ram::throws(), Relaxed);
        }
        return THROWS.load(Relaxed);
    }
    if crate::scene::edits() {
        // + and - are two keys each.
        let key = match w { 0xbb | 0x6b => b'+', 0xbd | 0x6d => b'-', _ => w as u8 };
        if [b'R', b'T', b'G', b'X', b'+', b'-'].contains(&key) {
            return message == WM_KEYUP || crate::scene::key(key) || true;
        }
    }
    // Whatever the hero plays is over.
    if w == usize::from(b'X') && message == WM_KEYDOWN && l & (1 << 30) == 0 && !crate::scene::rides() {
        if crate::view::is_free() {
            crate::view::frees(false);
        } else {
            things::tell("role-stop");
        }
    }
    let goes = [usize::from(b'W'), usize::from(b'A'), usize::from(b'S'), usize::from(b'D'), VK_SPACE as usize].contains(&w);
    // Letting go is always told: the game must not think that a key is still down.
    goes && message == WM_KEYDOWN && (things::leaves(true) || toss::goes_on() || crate::social::breaks_free(w == VK_SPACE as usize && l & (1 << 30) == 0))
}

/// Somebody has the game's window in front now.
pub fn is_looked_at() -> bool {
    unsafe { GetForegroundWindow() as isize == WINDOW.load(Relaxed) }
}

/// A check plays the game, and somebody else uses the computer: their mouse is left alone.
unsafe fn is_background_check() -> bool {
    snap::wanted() && GetForegroundWindow() as isize != WINDOW.load(Relaxed)
}

/// A check has a pointer of its own, so nobody's mouse has to move.
unsafe extern "system" fn pointer(out: *mut POINT) -> BOOL {
    match crate::roster::clicks().or_else(snap::pointer) {
        Some([x, y]) if !out.is_null() => {
            out.write_unaligned(POINT { x, y });
            ClientToScreen(WINDOW.load(Relaxed) as HWND, out)
        }
        _ => original!(ORIGINAL[POINTER], fn(*mut POINT) -> BOOL)(out),
    }
}

/// What somebody types in another window is not for a game that only plays a check.
unsafe extern "system" fn async_key(key: i32) -> i16 {
    if is_background_check() { if snap::holds(key) { i16::MIN } else { 0 } } else { original!(ORIGINAL[KEYS[0]], fn(i32) -> i16)(key) }
}

unsafe extern "system" fn key_state(key: i32) -> i16 {
    if is_background_check() { if snap::holds(key) { i16::MIN } else { 0 } } else { original!(ORIGINAL[KEYS[1]], fn(i32) -> i16)(key) }
}

unsafe extern "system" fn keyboard(out: *mut u8) -> BOOL {
    if is_background_check() && !out.is_null() {
        std::ptr::write_bytes(out, 0, 256);
        snap::held().into_iter().for_each(|key| *out.add(usize::from(key)) = 0x80);
        return 1;
    }
    original!(ORIGINAL[KEYS[2]], fn(*mut u8) -> BOOL)(out)
}

unsafe extern "system" fn in_front() -> HWND {
    WINDOW.load(Relaxed) as HWND
}

/// The game keeps pulling the mouse back to the middle, which would make the menu unusable.
unsafe extern "system" fn set_cursor(x: i32, y: i32) -> BOOL {
    if OPEN.load(Relaxed) || is_background_check() { 1 } else { original!(ORIGINAL[SET_CURSOR], fn(i32, i32) -> BOOL)(x, y) }
}

unsafe extern "system" fn clip_cursor(area: *const RECT) -> BOOL {
    original!(ORIGINAL[CLIP_CURSOR], fn(*const RECT) -> BOOL)(if OPEN.load(Relaxed) || is_background_check() { std::ptr::null() } else { area })
}

pub unsafe fn free_cursor() {
    if ORIGINAL[CLIP_CURSOR].load(Relaxed) != 0 {
        original!(ORIGINAL[CLIP_CURSOR], fn(*const RECT) -> BOOL)(std::ptr::null());
    }
}

unsafe extern "system" fn create_input(instance: *mut c_void, version: u32, id: *const GUID, out: *mut *mut c_void, outer: *mut c_void) -> HRESULT {
    let result = original!(ORIGINAL[CREATE_INPUT], fn(*mut c_void, u32, *const GUID, *mut *mut c_void, *mut c_void) -> HRESULT)(instance, version, id, out, outer);
    if result >= 0 && !out.is_null() && !(*out).is_null() {
        table(*out, INPUT_DEVICE, input_device as *const () as usize);
        table(*out, INPUT_DEVICES, input_devices as *const () as usize);
    }
    result
}

type EachDevice = unsafe extern "system" fn(*const DIDEVICEINSTANCEW, *mut c_void) -> BOOL;

struct Asked {
    each: EachDevice,
    theirs: *mut c_void,
}

/// The game also looks for joysticks here. It would find the same controller a second time, with its motion sensors or
/// triggers taken for a stick that is always held: the character runs or turns by itself. Controllers only come through pad.rs.
unsafe extern "system" fn input_devices(this: *mut c_void, class: u32, each: EachDevice, theirs: *mut c_void, flags: u32) -> HRESULT {
    let mut asked = Asked { each, theirs };
    before!(this, INPUT_DEVICES, input_devices, fn(*mut c_void, u32, EachDevice, *mut c_void, u32) -> HRESULT)(this, class, no_controllers, (&raw mut asked).cast(), flags)
}

unsafe extern "system" fn no_controllers(device: *const DIDEVICEINSTANCEW, asked: *mut c_void) -> BOOL {
    let asked = &*asked.cast::<Asked>();
    if (DI8DEVTYPE_JOYSTICK..=DI8DEVTYPE_1STPERSON).contains(&((*device).dwDevType & 0xff)) { 1 } else { (asked.each)(device, asked.theirs) }
}

unsafe extern "system" fn input_device(this: *mut c_void, id: *const GUID, out: *mut *mut c_void, outer: *mut c_void) -> HRESULT {
    let result = before!(this, INPUT_DEVICE, input_device, fn(*mut c_void, *const GUID, *mut *mut c_void, *mut c_void) -> HRESULT)(this, id, out, outer);
    if result >= 0 && !out.is_null() && !id.is_null() {
        // The keyboard and the mouse of the system have fixed names.
        const KEYBOARD: u32 = 0x6f1d_2b61;
        snap::device(*out as usize, id.cast::<u32>().read_unaligned() == KEYBOARD);
    }
    if result >= 0 && !out.is_null() && !(*out).is_null() {
        table(*out, MOUSE_STATE, mouse_state as *const () as usize);
        table(*out, MOUSE_DATA, mouse_data as *const () as usize);
    }
    result
}

unsafe fn on_wine() -> bool {
    static WINE: OnceLock<bool> = OnceLock::new();
    *WINE.get_or_init(|| GetProcAddress(GetModuleHandleA(c"ntdll.dll".as_ptr().cast()), c"wine_get_version".as_ptr().cast()).is_some())
}

/// Wine takes some pointer jumps of the desktop, such as a window changing size, for a movement of tens of thousands: the
/// place on the screen instead of the distance. No hand moves a mouse that far between two frames.
unsafe fn is_nonsense(distance: i32) -> bool {
    distance.unsigned_abs() > 3000 && on_wine()
}

/// When the desktop has Num Lock on and Wine thinks it is off, Wine presses it before every other key. In this game Num Lock
/// is auto-run, so every key made the character start or stop running by itself. A press Wine made up is already followed by
/// the key it was made up for, sent at the very same moment. One from a real keyboard comes alone.
unsafe fn is_made_up(message: u32, key: WPARAM) -> bool {
    if !matches!(message, WM_KEYDOWN | WM_KEYUP) || !matches!(key as u16, VK_NUMLOCK | VK_CAPITAL | VK_SCROLL) || !on_wine() {
        return false;
    }
    let mut next: MSG = std::mem::zeroed();
    PeekMessageW(&mut next, std::ptr::null_mut(), WM_KEYFIRST, WM_KEYLAST, PM_NOREMOVE) != 0 && next.time == GetMessageTime() as u32
}

/// The menu or the wheel is open: the mouse is not for the game.
fn mouse_is_ours() -> bool {
    OPEN.load(Relaxed) || crate::wheel::takes_mouse()
}

fn mouse_moved(x: i32, y: i32) {
    if OPEN.load(Relaxed) { menu::moved(x, y) } else { crate::wheel::moved(x, y) }
}

unsafe extern "system" fn mouse_state(this: *mut c_void, size: u32, out: *mut c_void) -> HRESULT {
    let mut result = before!(this, MOUSE_STATE, mouse_state, fn(*mut c_void, u32, *mut c_void) -> HRESULT)(this, size, out);
    // Windows gives a keyboard only to the window in front. A check has its own.
    if size == 256 && !out.is_null() && is_background_check() {
        result = 0;
    }
    if result >= 0 && !out.is_null() && (size == 16 || size == 20) {
        let moved = out.cast::<[i32; 2]>();
        let [x, y] = moved.read_unaligned();
        if is_nonsense(x) || is_nonsense(y) {
            moved.write_unaligned([0, 0]);
        } else if !mouse_is_ours() {
            crate::view::mouse(x, y);
        }
    }
    if result >= 0 && !out.is_null() && !mouse_is_ours() && is_background_check() {
        std::ptr::write_bytes(out.cast::<u8>(), 0, size as usize);
        if size == 256 {
            // A keyboard, by the places of its keys.
            snap::held().into_iter().for_each(|key| *out.cast::<u8>().add(windows_sys::Win32::UI::Input::KeyboardAndMouse::MapVirtualKeyW(u32::from(key), 0) as usize & 255) = 0x80);
        }
    }
    if result >= 0 && mouse_is_ours() && !out.is_null() {
        if size == 16 || size == 20 {           // a mouse: movement, wheel, buttons
            let moved = out.cast::<[i32; 3]>().read_unaligned();
            mouse_moved(moved[0], moved[1]);
        }
        std::ptr::write_bytes(out.cast::<u8>(), 0, size as usize);
    }
    result
}

unsafe extern "system" fn mouse_data(this: *mut c_void, size: u32, out: *mut c_void, count: *mut u32, flags: u32) -> HRESULT {
    let room = if count.is_null() { 0 } else { *count };
    let read = before!(this, MOUSE_DATA, mouse_data, fn(*mut c_void, u32, *mut c_void, *mut u32, u32) -> HRESULT);
    let result = read(this, size, out, count, flags);
    if is_background_check() && !out.is_null() && !count.is_null() && size as usize >= 16 && snap::is_keyboard(this as usize) {
        // What changed since it was asked last: which key, whether it is down.
        let new = snap::changed(room as usize);
        for (i, (key, down)) in new.iter().enumerate() {
            let entry = out.cast::<u8>().add(i * size as usize);
            std::ptr::write_bytes(entry, 0, size as usize);
            entry.cast::<[u32; 2]>().write_unaligned([windows_sys::Win32::UI::Input::KeyboardAndMouse::MapVirtualKeyW(u32::from(*key), 0), if *down { 0x80 } else { 0 }]);
        }
        *count = new.len() as u32;
        return 0;
    }
    if result >= 0 && !out.is_null() && !count.is_null() {
        // X and Y (0 and 4) arrive one after the other: if one is nonsense, so is the other.
        let entry = |i: usize| out.cast::<u8>().add(i * size as usize).cast::<[i32; 2]>();
        let entries = 0..*count as usize;
        if entries.clone().any(|i| { let [what, amount] = entry(i).read_unaligned(); matches!(what, 0 | 4) && is_nonsense(amount) }) {
            for i in entries.filter(|&i| matches!(entry(i).read_unaligned()[0], 0 | 4)) {
                entry(i).cast::<i32>().add(1).write_unaligned(0);
            }
        } else if flags & 1 == 0 && !mouse_is_ours() && !snap::is_keyboard(this as usize) {
            for i in entries {
                match entry(i).read_unaligned() {
                    [0, by] => crate::view::mouse(by, 0),
                    [4, by] => crate::view::mouse(0, by),
                    _ => {}
                }
            }
        }
    }
    if result >= 0 && mouse_is_ours() && !count.is_null() {
        // The game reads a few at a time until there is nothing left. It is told that at once, so the rest is taken here: left in the
        // queue it came out one by one, and the arrow (or the camera, after the menu) went on for seconds after the hand had stopped.
        const PEEK: u32 = 1;
        for _ in 0..2048 {
            if out.is_null() || *count == 0 {
                break;
            }
            for i in 0..*count as usize {
                let [what, amount] = out.cast::<u8>().add(i * size as usize).cast::<[i32; 2]>().read_unaligned();
                match what {
                    0 => mouse_moved(amount, 0),
                    4 => mouse_moved(0, amount),
                    _ => {}
                }
            }
            *count = room;
            if flags & PEEK != 0 || read(this, size, out, count, flags) < 0 {
                break;
            }
        }
        *count = 0;
    }
    result
}
