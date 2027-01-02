//! Loaded by the game when DCUO Rebirth starts it, under the name of the controller library the game asks for.
//! It is placed beside a linked copy of the game program and never in the player's own game folder.
//!
//! pad: the game gets whichever controller is in use. feed: from the launcher on Linux. sony: PlayStation ones on Windows. hooks: a place in the game's drawing and input.
//! graphics: better pictures, with shade (the effects) and engine (the game's own settings).
//! inside: the game's own movement: flying any way while looking ahead, and whether the hero stands or flies.
//! ways: what all ways to move have in common. things: chairs to sit on and doors to open.
//! charge: the super jump: what the game sees of the jump button, and what gathers around the hero while it is held.
//! crew: where the friends are. custom: the player's own characters. rush: what speed feels like. space: what is above the sky. smash: through a building at full speed. doom: the end of the world around a boss, and sprites: what burns and flies about there. shots: beams, bolts and all that heroes and villains fight with. embers: what is left of an ability.
//! weather: rain, wet streets, wind and lightning; sound: what they sound like, made of noise.
//! speedo: how fast the hero really goes, in miles per hour, in the corner of the picture.
//! force: the Speed Force: past the limit of super speed, and the dome one travels from; limit: the numbers of that.
//! energy: the energy power, whose effects are all our own.
//! ram: into an enemy at more than a hundred miles an hour, and what one can do with it then.
//! shout: the big prompts of the boost, the launch and the Speed Force.
//! prompts: the buttons on screen are those of that controller. menu: the developer menu (F9) on your own server. link: its connection to that server.
#![cfg(windows)]
mod badges;
mod bar;
mod blur;
mod board;
mod bottles;
mod camera;
mod roster;
mod stage;
mod carried;
mod cars;
mod charge;
mod city;
mod clock;
mod constructs;
mod crew;
mod custom;
mod dome;
mod doom;
mod embers;
mod draw;
mod duel;
mod engine;
mod feed;
mod dye;
mod energy;
mod energy_art;
mod energy_sounds;
mod follow;
mod scene;
mod force;
mod fight;
mod form;
mod graphics;
mod hooks;
mod hud;
mod inside;
mod land;
mod launch;
mod life;
mod jobs;
mod limit;
mod link;
mod litter;
mod menu;
mod models;
mod pad;
mod quiet;
mod peers;
mod phone;
mod picks;
mod pond;
mod prompts;
mod ram;
mod rush;
mod shade;
mod shape;
mod shots;
mod shout;
mod firm;
mod hook;
mod smash;
mod snap;
mod social;
mod solid;
mod sony;
mod sound;
mod space;
mod speedo;
mod sprites;
mod crawl;
mod swing;
mod things;
mod tint;
mod toss;
mod unstick;
mod wardrobe;
mod waypoint;
mod water;
mod view;
mod walls;
mod ways;
mod wrecks;
mod weather;
mod webs;
mod wheel;
mod whose;

use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::HINSTANCE;
use windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH;

/// # Safety
/// Called by Windows when the game loads this file.
#[no_mangle]
pub unsafe extern "system" fn DllMain(_: HINSTANCE, reason: u32, _: *mut core::ffi::c_void) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        prompts::install();
        hooks::install_input();
    }
    // The launcher names the server's menu port when the server is the player's own. Without one there is no menu.
    if reason == DLL_PROCESS_ATTACH && std::env::var_os("DCUO_MENU").is_some() {
        hooks::install();
    }
    1
}
