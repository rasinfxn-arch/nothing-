//! One controller for the game, whichever one the player picks up.
//!
//! On Linux the launcher reads it and hands it over (feed.rs), and what Wine sees doesn't matter. The rest is for Windows,
//! and for when the launcher has none.
//!
//! The game only listens to the first controller. Steam often fills that place with a virtual one that never moves,
//! so the real controller comes second and does nothing. Here the game always gets the controller last used.
use crate::{charge, feed, hooks::OPEN, menu::HOLD, prompts::Kind, sony, things};
use look::sony::State;
use std::sync::{atomic::Ordering::Relaxed, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows_sys::core::{BOOL, PCSTR};
use windows_sys::Win32::Foundation::{ERROR_DEVICE_NOT_CONNECTED, ERROR_SUCCESS};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows_sys::Win32::UI::Input::XboxController::{XINPUT_CAPABILITIES, XINPUT_DEVSUBTYPE_GAMEPAD, XINPUT_DEVTYPE_GAMEPAD, XINPUT_GAMEPAD, XINPUT_GAMEPAD_A, XINPUT_GAMEPAD_B, XINPUT_STATE, XINPUT_VIBRATION};

const SLOTS: usize = 4;
/// The place after those is a PlayStation controller we read ourselves.
const SONY: usize = SLOTS;
/// And after that the launcher's.
const FEED: usize = SLOTS + 1;
/// Looking for a controller in an empty place is slow on Windows, so it is done rarely.
const LOOK_AGAIN: Duration = Duration::from_secs(2);
/// How long the controller in use has to rest before another one can take over.
const REST: Duration = Duration::from_millis(400);

type GetState = unsafe extern "system" fn(u32, *mut XINPUT_STATE) -> u32;
type SetState = unsafe extern "system" fn(u32, *const XINPUT_VIBRATION) -> u32;
type GetCapabilities = unsafe extern "system" fn(u32, u32, *mut XINPUT_CAPABILITIES) -> u32;
type Enable = unsafe extern "system" fn(BOOL);

struct Real {
    state: GetState,
    vibrate: SetState,
    capabilities: GetCapabilities,
    enable: Option<Enable>,
}

/// The system's own controller library.
fn real() -> Option<&'static Real> {
    static REAL: OnceLock<Option<Real>> = OnceLock::new();
    REAL.get_or_init(|| unsafe {
        let mut folder = [0u16; 260];
        let n = GetSystemDirectoryW(folder.as_mut_ptr(), folder.len() as u32) as usize;
        let replaced = std::env::var("DCUO_XINPUT").ok();       // another library to read from, for tests
        ["xinput1_4.dll", "xinput1_3.dll", "xinput9_1_0.dll"].iter().find_map(|name| {
            let path = replaced.clone().unwrap_or_else(|| format!("{}\\{name}", String::from_utf16_lossy(&folder[..n])));
            let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
            let library = LoadLibraryW(wide.as_ptr());
            if library.is_null() {
                return None;
            }
            let get = |name: PCSTR| GetProcAddress(library, name);
            Some(Real {
                state: std::mem::transmute::<unsafe extern "system" fn() -> isize, GetState>(get(c"XInputGetState".as_ptr().cast())?),
                vibrate: std::mem::transmute::<unsafe extern "system" fn() -> isize, SetState>(get(c"XInputSetState".as_ptr().cast())?),
                capabilities: std::mem::transmute::<unsafe extern "system" fn() -> isize, GetCapabilities>(get(c"XInputGetCapabilities".as_ptr().cast())?),
                enable: get(c"XInputEnable".as_ptr().cast()).map(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, Enable>(f)),
            })
        })
    }).as_ref()
}

struct Pads {
    looked: [Option<Instant>; SLOTS],
    present: [bool; SLOTS],
    active: Option<usize>,
    used: Instant,
    packet: u32,
    last: XINPUT_GAMEPAD,
}

static PADS: Mutex<Option<Pads>> = Mutex::new(None);

/// Whether somebody is touching it. Sticks at rest are never quite still.
fn touched(g: &XINPUT_GAMEPAD) -> bool {
    let far = |v: i16| v.unsigned_abs() > 9000;
    g.wButtons != 0 || g.bLeftTrigger > 40 || g.bRightTrigger > 40 || far(g.sThumbLX) || far(g.sThumbLY) || far(g.sThumbRX) || far(g.sThumbRY)
}

fn same(a: &XINPUT_GAMEPAD, b: &XINPUT_GAMEPAD) -> bool {
    (a.wButtons, a.bLeftTrigger, a.bRightTrigger, a.sThumbLX, a.sThumbLY, a.sThumbRX, a.sThumbRY)
        == (b.wButtons, b.bLeftTrigger, b.bRightTrigger, b.sThumbLX, b.sThumbLY, b.sThumbRX, b.sThumbRY)
}

pub fn gamepad(s: State) -> XINPUT_GAMEPAD {
    XINPUT_GAMEPAD { wButtons: s.buttons, bLeftTrigger: s.triggers[0], bRightTrigger: s.triggers[1], sThumbLX: s.left[0], sThumbLY: s.left[1], sThumbRX: s.right[0], sThumbRY: s.right[1] }
}

impl Pads {
    fn new() -> Self {
        Self { looked: [None; SLOTS], present: [false; SLOTS], active: None, used: Instant::now(), packet: 0, last: unsafe { std::mem::zeroed() } }
    }

    fn read(&mut self, real: Option<&Real>) -> Option<XINPUT_STATE> {
        let pad = match feed::state() {
            Some(state) => {
                self.active = Some(FEED);
                gamepad(state)
            }
            None => {
                self.active = self.active.filter(|&i| i != FEED);
                self.choose(real?)?
            }
        };
        // The game takes a new number as "something changed", and controllers count separately.
        if !same(&pad, &self.last) {
            (self.packet, self.last) = (self.packet.wrapping_add(1), pad);
        }
        Some(XINPUT_STATE { dwPacketNumber: self.packet, Gamepad: pad })
    }

    /// The one in use of those the system knows.
    fn choose(&mut self, real: &Real) -> Option<XINPUT_GAMEPAD> {
        let now = Instant::now();
        let mut states = [None; SLOTS + 1];
        states[SONY] = sony::state().map(|pad| XINPUT_STATE { dwPacketNumber: 0, Gamepad: pad });
        for (i, state) in states.iter_mut().enumerate().take(SLOTS) {
            if !self.present[i] && self.looked[i].is_some_and(|t| now - t < LOOK_AGAIN) {
                continue;
            }
            self.looked[i] = Some(now);
            let mut s: XINPUT_STATE = unsafe { std::mem::zeroed() };
            self.present[i] = unsafe { (real.state)(i as u32, &mut s) } == ERROR_SUCCESS;
            *state = self.present[i].then_some(s);
        }
        let in_use = self.active.and_then(|i| states[i]);
        if in_use.is_some_and(|s| touched(&s.Gamepad)) {
            self.used = now;
        } else if in_use.is_none() || now - self.used > REST {
            if let Some(i) = (0..=SONY).find(|&i| states[i].is_some_and(|s| touched(&s.Gamepad))) {
                (self.active, self.used) = (Some(i), now);
            } else if in_use.is_none() {
                self.active = (0..=SONY).find(|&i| states[i].is_some());
            }
        }
        Some(states[self.active?]?.Gamepad)
    }
}

/// Which triggers are held, if the player plays with a controller.
pub fn triggers() -> Option<[bool; 2]> {
    let last = PADS.lock().ok()?.as_ref()?.last;
    (TOUCHED[0].load(Relaxed) > TOUCHED[1].load(Relaxed)).then_some([last.bLeftTrigger > 40, last.bRightTrigger > 40])
}

pub fn read() -> Option<XINPUT_STATE> {
    // (Somebody who plays in a check's window has the real one.)
    if let Some([buttons, lx, ly, rx, ry, lt, rt]) = crate::snap::pad().filter(|_| !crate::hooks::is_looked_at()) {
        let stick = |value: f32| (value * 32767.) as i16;
        let pad = XINPUT_GAMEPAD { wButtons: buttons as u16, bLeftTrigger: (lt * 255.) as u8, bRightTrigger: (rt * 255.) as u8, sThumbLX: stick(lx), sThumbLY: stick(ly), sThumbRX: stick(rx), sThumbRY: stick(ry) };
        let mut pads = PADS.lock().ok()?;
        let pads = pads.get_or_insert_with(Pads::new);
        if !same(&pad, &pads.last) {
            (pads.packet, pads.last) = (pads.packet.wrapping_add(1), pad);
        }
        pads.active = Some(0);
        return Some(XINPUT_STATE { dwPacketNumber: pads.packet, Gamepad: pad });
    }
    PADS.lock().ok()?.get_or_insert_with(Pads::new).read(real())
}

/// For checks: which controller it is (0 to 3: as the system or Steam has it, 4: a PlayStation one read here, 5: the
/// launcher's), and what it does.
pub fn told() -> String {
    PADS.lock().ok().and_then(|pads| pads.as_ref().map(|pads| format!("controller {:?} there {:?} buttons {:x} triggers {} {}", pads.active, pads.present, pads.last.wButtons, pads.last.bLeftTrigger, pads.last.bRightTrigger))).unwrap_or_default()
}

pub fn connected() -> bool {
    active().is_some()
}

/// What the launcher wrote down: which controller it is, and whether the player picked those buttons for good.
fn said() -> (Option<Kind>, bool) {
    static SAID: Mutex<Option<(Instant, Option<Kind>, bool)>> = Mutex::new(None);
    let Ok(mut said) = SAID.lock() else { return (None, false) };
    if said.is_none_or(|(at, ..)| at.elapsed() > Duration::from_secs(1)) {
        let text = std::env::var_os("DCUO_PAD").and_then(|file| std::fs::read_to_string(file).ok()).unwrap_or_default();
        let mut words = text.split_whitespace();
        let kind = match words.next() {
            Some("ps4") => Some(Kind::Ps4),
            Some("ps5") => Some(Kind::Ps5),
            Some("xbox") => Some(Kind::Xbox),
            _ => None,
        };
        *said = Some((Instant::now(), kind, words.next() == Some("always")));
    }
    said.map_or((None, false), |(_, kind, always)| (kind, always))
}

/// Whose buttons to show. None: the keyboard's, because the player wants those even with a controller.
pub fn kind() -> Option<Kind> {
    match said() {
        (kind, true) => kind,
        _ if active() == Some(SONY as u32) => Some(sony::kind()),
        (kind, false) => Some(kind.unwrap_or(Kind::Xbox)),
    }
}

/// When a controller was touched last, and when a key was: the prompts show the buttons of what the player holds.
static TOUCHED: [std::sync::atomic::AtomicU64; 2] = [const { std::sync::atomic::AtomicU64::new(0) }; 2];

pub fn key_touched() {
    TOUCHED[1].store(crate::inside::now(), Relaxed);
}

/// Whose buttons to show for something of ours. None: the keyboard's.
pub fn in_hand() -> Option<Kind> {
    kind().filter(|_| connected() && TOUCHED[0].load(Relaxed) > TOUCHED[1].load(Relaxed))
}

fn active() -> Option<u32> {
    PADS.lock().ok()?.as_ref()?.active.map(|i| i as u32)
}

/// The functions the game knows, and those that do their work. Steam's overlay writes itself into the first ones as soon as it
/// is there: with a controller in Steam's hands the game then never gets here, and nothing of ours sees the jump button. So
/// the game is given the second ones (`hooks::install`). What Steam makes of the controller still counts: the system's own
/// library is asked for it, and Steam sits there as well.
pub fn ours() -> [(usize, usize); 3] {
    [
        (XInputGetState as *const () as usize, get_state as *const () as usize),
        (XInputSetState as *const () as usize, set_state as *const () as usize),
        (XInputGetCapabilities as *const () as usize, get_capabilities as *const () as usize),
    ]
}

/// # Safety
/// Called by the game with a valid pointer, as documented for XInput.
#[no_mangle]
pub unsafe extern "system" fn XInputGetState(user: u32, out: *mut XINPUT_STATE) -> u32 {
    get_state(user, out)
}

unsafe extern "system" fn get_state(user: u32, out: *mut XINPUT_STATE) -> u32 {
    if user == 0 {
        charge::on_the_games_time();
        crate::toss::on_the_games_time();
        crate::carried::on_the_games_time();
        crate::ways::on_the_games_time();
    }
    match (user, read()) {
        (0, Some(mut state)) if !out.is_null() => {
            if state.Gamepad.wButtons == 0 {
                HOLD.store(false, Relaxed);
            }
            if OPEN.load(Relaxed) || HOLD.load(Relaxed) || crate::toss::goes_on() {       // the developer menu has the controller, or nobody
                state = std::mem::zeroed();
            } else {
                if touched(&state.Gamepad) {
                    TOUCHED[0].store(crate::inside::now(), Relaxed);
                }
                crate::wheel::pad(&mut state.Gamepad);
                crate::form::pad(&mut state.Gamepad);
            }
            // Whoever is held can only get away.
            if crate::carried::goes_on() {
                static WANTS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
                let wants = state.Gamepad.wButtons & XINPUT_GAMEPAD_A != 0;
                crate::social::breaks_free(wants && !WANTS.swap(wants, Relaxed));
                WANTS.store(wants, Relaxed);
                state = std::mem::zeroed();
            }
            // In the Speed Force the hero runs on.
            if crate::force::runs_on() {
                state.Gamepad.sThumbLY = i16::MAX;
            }
            // The button for chairs and doors, and getting up from a chair by wanting to go.
            {
                static DOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
                static OURS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
                let pad = &mut state.Gamepad;
                if touched(pad) {
                    TOUCHED[0].store(crate::inside::now(), Relaxed);
                }
                crate::view::right(pad.sThumbRX, pad.sThumbRY);
                let down = pad.wButtons & XINPUT_GAMEPAD_B != 0;
                if down && !DOWN.swap(down, Relaxed) {
                    OURS.store(crate::scene::press() || crate::ram::throws() || things::press() || crate::water::press() || crate::social::press() || crate::ways::slides(), Relaxed);
                }
                DOWN.store(down, Relaxed);
                if OURS.load(Relaxed) {
                    // The game would block or dodge.
                    pad.wButtons &= !XINPUT_GAMEPAD_B;
                }
                if !down && OURS.swap(false, Relaxed) {
                    crate::social::release();
                }
                if crate::scene::edits() {
                    use windows_sys::Win32::UI::Input::XboxController::{XINPUT_GAMEPAD_DPAD_DOWN as DOWN, XINPUT_GAMEPAD_DPAD_LEFT as LEFT, XINPUT_GAMEPAD_DPAD_RIGHT as RIGHT, XINPUT_GAMEPAD_DPAD_UP as UP, XINPUT_GAMEPAD_Y as Y};
                    static WAS: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);
                    let new = pad.wButtons & !WAS.swap(pad.wButtons, Relaxed);
                    let carries = crate::scene::carries();
                    for (button, key) in [(LEFT, b'T'), (RIGHT, b'R'), (UP, b'+'), (DOWN, if carries { b'-' } else { b'G' }), (Y, b'X')] {
                        if new & button != 0 {
                            crate::scene::key(key);
                        }
                        pad.wButtons &= !button;
                    }
                }
                let far = |v: i16| v.unsigned_abs() > 14000;
                if things::leaves(far(pad.sThumbLX) || far(pad.sThumbLY) || pad.wButtons & XINPUT_GAMEPAD_A != 0) {
                    (pad.sThumbLX, pad.sThumbLY) = (0, 0);
                    pad.wButtons &= !XINPUT_GAMEPAD_A;
                }
            }
            // The game sees of the jump button what the super jump lets it, and the hero stands still while it gathers.
            let pad = &mut state.Gamepad;
            {
                use windows_sys::Win32::UI::Input::XboxController::XINPUT_GAMEPAD_LEFT_THUMB as STICK;
                let down = pad.wButtons & STICK != 0;
                if crate::hook::presses(charge::By::Pad, down) {
                    pad.wButtons &= !STICK;
                } else {
                    crate::swing::presses(charge::By::Pad, down);
                }
            }
            let sees = charge::see(charge::By::Pad, pad.wButtons & XINPUT_GAMEPAD_A != 0);
            pad.wButtons = pad.wButtons & !XINPUT_GAMEPAD_A | if sees { XINPUT_GAMEPAD_A } else { 0 };
            if charge::holds_still() {
                (pad.sThumbLX, pad.sThumbLY) = (0, 0);
            }
            // What the game compares to know whether anything is new: this is not always what the controller did.
            static LAST: Mutex<Option<XINPUT_STATE>> = Mutex::new(None);
            if let Ok(mut last) = LAST.lock() {
                let before = last.unwrap_or(state);
                state.dwPacketNumber = if same(&before.Gamepad, &state.Gamepad) { before.dwPacketNumber } else { before.dwPacketNumber.wrapping_add(1) };
                *last = Some(state);
            }
            *out = state;
            crate::snap::pad_seen(state.Gamepad.wButtons);
            ERROR_SUCCESS
        }
        _ => ERROR_DEVICE_NOT_CONNECTED,
    }
}

/// # Safety
/// Called by the game with a valid pointer, as documented for XInput.
#[no_mangle]
pub unsafe extern "system" fn XInputSetState(user: u32, vibration: *const XINPUT_VIBRATION) -> u32 {
    set_state(user, vibration)
}

unsafe extern "system" fn set_state(user: u32, vibration: *const XINPUT_VIBRATION) -> u32 {
    match (user, real(), active()) {
        (0, _, Some(pad)) if pad == SONY as u32 => ERROR_SUCCESS,        // no rumble for these yet
        (0, _, Some(pad)) if pad == FEED as u32 && !vibration.is_null() => {
            feed::shake([(*vibration).wLeftMotorSpeed, (*vibration).wRightMotorSpeed]);
            ERROR_SUCCESS
        }
        (0, Some(real), Some(pad)) if !vibration.is_null() => (real.vibrate)(pad, vibration),
        _ => ERROR_DEVICE_NOT_CONNECTED,
    }
}

/// # Safety
/// Called by the game with a valid pointer, as documented for XInput.
#[no_mangle]
pub unsafe extern "system" fn XInputGetCapabilities(user: u32, flags: u32, out: *mut XINPUT_CAPABILITIES) -> u32 {
    get_capabilities(user, flags, out)
}

unsafe extern "system" fn get_capabilities(user: u32, flags: u32, out: *mut XINPUT_CAPABILITIES) -> u32 {
    if user == 0 && active().is_none() {
        read();
    }
    match (user, real(), active()) {
        (0, _, Some(pad)) if pad >= SONY as u32 && !out.is_null() => {
            *out = std::mem::zeroed();
            ((*out).Type, (*out).SubType) = (XINPUT_DEVTYPE_GAMEPAD, XINPUT_DEVSUBTYPE_GAMEPAD);
            (*out).Gamepad = XINPUT_GAMEPAD { wButtons: 0xf3ff, bLeftTrigger: 255, bRightTrigger: 255, sThumbLX: -1, sThumbLY: -1, sThumbRX: -1, sThumbRY: -1 };
            ERROR_SUCCESS
        }
        (0, Some(real), Some(pad)) if !out.is_null() => (real.capabilities)(pad, flags, out),
        _ => ERROR_DEVICE_NOT_CONNECTED,
    }
}

/// # Safety
/// Safe to call at any time.
#[no_mangle]
pub unsafe extern "system" fn XInputEnable(on: BOOL) {
    if let Some(enable) = real().and_then(|r| r.enable) {
        enable(on);
    }
}
