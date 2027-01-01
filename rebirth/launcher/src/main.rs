#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! DCUO RP -Dev-: hosts a private roleplay server on this computer and lets friends in, or joins a friend's.
//!
//!     "DCUO RP -Dev-.exe"                  the window
//!     "DCUO RP -Dev-.exe" prepare EXE      for checks: makes the folder the game is started from
//!     "DCUO RP -Dev-.exe" host             for checks: hosts without a window until its input is closed
//!     "DCUO RP -Dev-.exe" join             for checks: joins without a window, and says how that goes
mod crew;
mod extras;
mod game;
mod pad;
mod pages;
mod play;
mod server;
mod settings;
mod songs;
mod sky;
mod ui;
mod update;

use crew::Address;
use eframe::egui::{self, vec2, Rect, Ui, ViewportCommand};
use pad::Controller;
use recorder::locate;
use server::{Character, Running, Start};
use settings::Settings;
use sky::Sky;
use std::path::PathBuf;
use std::process::Child;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use together::build::Build;
use together::host::{Host, Pack};
use together::invite::Invite;
use together::join::{knock, Answer, Session};
use together::Me;
use update::Install;

pub const SIZE: [f32; 2] = [1180.0, 740.0];
const SMALLEST: [f32; 2] = [980.0, 640.0];
/// How long the owner's server may take to load.
const LOADS: Duration = Duration::from_secs(60);
/// How often to look for a new build.
const LOOKS: Duration = Duration::from_secs(120);

#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Play,
    Characters,
    Settings,
}

pub const PAGES: [(Page, &str); 3] = [(Page::Play, "PLAY"), (Page::Characters, "CHARACTERS"), (Page::Settings, "SETTINGS")];

/// On the way into the game.
#[derive(Clone, Copy, PartialEq)]
pub enum Going {
    Nowhere,
    /// The owner's server loads; then the game starts, if it should.
    Loading { since: Instant, plays: bool },
    /// The host was called.
    Knocking,
}

/// The newest build, as far as this launcher knows.
pub enum Newest {
    Unknown,
    /// Nothing newer.
    Same,
    /// The size of what there is to get, and when it was made.
    There { size: u64, made: String },
    Coming { got: Arc<AtomicU64>, size: u64 },
    /// In `.update/new`, waiting for the game to close.
    Ready,
    Opening(Child, Instant),
}

enum Event {
    Marked(Result<(String, bool), String>),
    /// How many sounds were made out of this DCUO, and how many it doesn't have.
    Sounds(std::io::Result<(usize, usize)>),
    /// The crew's own files are there now, and whether they had to be made.
    Ours(std::io::Result<bool>),
    /// So much of the host's pack of the crew's own files has to come.
    PackComes(Arc<AtomicU64>, u64),
    Packed(Result<Pack, String>),
    /// Songs were picked: the names of those that aren't the crew's.
    Songs(std::io::Result<Vec<String>>),
    Built(Build, Option<Pack>),
    Knocked(Result<Box<Answer>, String>),
    /// A look for a new build: none, or its size and when it was made. Nobody answering is no news.
    Looked(Option<Option<(u64, String)>>),
    Coming(Arc<AtomicU64>, u64),
    Fetched(Result<(), String>),
    Swapped(Result<Child, String>),
    Picked(Option<PathBuf>),
    Characters(Result<Vec<Character>, String>),
    Addresses(Vec<Address>),
}

pub struct Launcher {
    pub page: Page,
    pub settings: Settings,
    sky: Sky,
    since: Instant,
    /// Which DCUO is installed, and whether the server knows it.
    pub mark: Option<Result<(String, bool), String>>,
    /// The crew's own animations and characters are being made out of this DCUO.
    pub making: bool,
    /// What they are made from, as it is kept beside the settings.
    pub pack: Option<Pack>,
    /// How much of the host's came already, and how much it is.
    pub packing: Option<(Arc<AtomicU64>, u64)>,
    /// Goes on to join when they are made.
    joins: bool,
    /// The host's couldn't be had: this time without.
    without: bool,
    /// How many of the crew's songs are here, and how many there are.
    pub songs: (usize, usize),
    install: Option<Install>,
    /// This build as friends know it.
    pub build: Option<Build>,
    pub newest: Newest,
    looked: Option<Instant>,
    pub going: Going,
    pub game: Option<game::Running>,
    pub local: Option<Running>,
    pub host: Option<Host>,
    pub session: Option<Session>,
    pub addresses: Vec<Address>,
    pub characters: Option<Vec<Character>>,
    /// Something the player should know, and whether it went wrong.
    pub message: Option<(String, bool)>,
    copied: Option<Instant>,
    /// The window was in front at the last picture.
    front: bool,
    /// A new code locks everybody out who has the old one, so that is asked twice.
    pub sure: bool,
    controller: Controller,
    frames: u32,
    events: (Sender<Event>, Receiver<Event>),
}

/// The text in the clipboard, if that is what is in it.
fn clipboard() -> Option<String> {
    arboard::Clipboard::new().ok()?.get_text().ok().filter(|text| !text.trim().is_empty())
}

impl Launcher {
    fn new(ctx: &egui::Context) -> Self {
        ui::apply(ctx);
        let install = Install::here();
        let first = !settings::are_there();
        let mut settings = Settings::load();
        if first && install.as_ref().is_some_and(Install::is_a_friends) {
            settings.hosts = false;
        }
        if settings.game.as_ref().is_none_or(|game| !locate::exe(game).is_file()) {
            settings.game = locate::find();
        }
        if server::folder().is_none() {
            settings.hosts = false;
        }
        let prompts = settings.prompts;
        if let Some(install) = install.as_ref().filter(|install| install.half_done()) {
            let _ = install.restore();
        }
        let mut launcher = Self {
            page: Page::Play, settings, sky: Sky::new(), since: Instant::now(), mark: None, making: false, pack: None, packing: None, joins: false, without: false, songs: (0, 0), install, build: None, newest: Newest::Unknown, looked: None, going: Going::Nowhere, game: None, local: None, host: None, session: None,
            addresses: Vec::new(), characters: None, message: None, copied: None, front: false, sure: false, controller: Controller::new(ctx, prompts), frames: 0, events: channel(),
        };
        launcher.save();
        if let Some(page) = std::env::var("DCRP_PAGE").ok().and_then(|name| PAGES.iter().find(|page| page.1.eq_ignore_ascii_case(&name))) {
            launcher.show_page(ctx, page.0);
        }
        if let Some(content) = settings::folder().map(|folder| folder.join("content")) {
            let _ = songs::look(&content);
            launcher.songs = songs::have(&content);
        }
        launcher.look_at_game(ctx);
        launcher.background(ctx, || Some(Event::Addresses(crew::addresses())));
        if let Some(folder) = launcher.install.as_ref().map(|install| install.0.clone()) {
            launcher.background(ctx, move || {
                let home = settings::folder()?;
                if let Err(why) = extras::adopt(&folder, &home) {
                    eprintln!("the crew's own files can't be kept: {why}");
                }
                update::build(&folder).ok().map(|build| Event::Built(build, extras::pack(&home)))
            });
        }
        launcher
    }

    pub fn save(&mut self) {
        if let Err(why) = self.settings.save() {
            self.message = Some((format!("Couldn't save your settings: {why}"), true));
        }
    }

    /// Runs slow work off the window's thread and wakes the window when it is done.
    fn background(&self, ctx: &egui::Context, work: impl FnOnce() -> Option<Event> + Send + 'static) {
        let (send, ctx) = (self.events.0.clone(), ctx.clone());
        std::thread::spawn(move || {
            if let Some(event) = work() {
                let _ = send.send(event);
                ctx.request_repaint();
            }
        });
    }

    fn look_at_game(&mut self, ctx: &egui::Context) {
        self.mark = None;
        if let Some(game) = self.settings.game.clone() {
            self.background(ctx, move || Some(Event::Marked(game::mark(&game).map(|mark| (mark, game::is_known(&game))).map_err(|why| why.to_string()))));
        }
    }

    pub fn pick_game(&self, ctx: &egui::Context) {
        self.background(ctx, || Some(Event::Picked(rfd::FileDialog::new().set_title("Where is DC Universe Online installed?").pick_folder())));
    }

    pub fn pick_songs(&self, ctx: &egui::Context) {
        let Some(content) = settings::folder().map(|folder| folder.join("content")) else { return };
        self.background(ctx, move || {
            let files = rfd::FileDialog::new().set_title("Your copies of the crew's songs").add_filter("Songs", &["mp3"]).pick_files()?;
            Some(Event::Songs(songs::add(&files, &content)))
        });
    }

    pub fn list_characters(&self, ctx: &egui::Context) {
        if server::folder().is_some() {
            self.background(ctx, || Some(Event::Characters(server::characters().map_err(|why| why.to_string()))));
        }
    }

    pub fn can_host(&self) -> bool {
        server::folder().is_some()
    }

    pub fn hosts(&self) -> bool {
        self.local.is_some()
    }

    /// Something of ours runs, so its files can't be replaced.
    fn is_busy(&self) -> bool {
        self.game.is_some() || self.local.is_some() || self.session.is_some() || self.making || self.packing.is_some() || self.going != Going::Nowhere
    }

    pub fn is_swapping(&self) -> bool {
        matches!(self.newest, Newest::Opening(..))
    }

    fn me(&self, looks: bool) -> Option<Me> {
        let mark = self.mark.as_ref()?.as_ref().ok()?.0.clone();
        // The moves of this server's own are made on every PC and never sent: whoever has none sees DCUO's.
        let extras = settings::folder().is_some_and(|folder| extras::are_there(&folder, &folder.join("content")));
        let pack = Some(if self.without { u64::MAX } else { self.pack.as_ref().map_or(0, |pack| pack.at) });
        Some(Me { id: self.settings.id.clone(), name: self.settings.name().into(), build: self.build.as_ref()?.id.clone(), game: mark, extras, pack, looks })
    }

    /// Makes the crew's own files where they are missing. Answers whether there is something to wait for.
    fn make_ours(&mut self, ctx: &egui::Context) -> bool {
        let (Some(_), Some(Ok(_)), Some(game), Some(home)) = (&self.build, &self.mark, self.settings.game.clone(), settings::folder()) else { return false };
        let content = home.join("content");
        if self.game.is_some() || self.making || extras::are_there(&home, &content) {
            return self.making;
        }
        self.making = true;
        self.background(ctx, move || Some(Event::Ours(extras::make_ours(&home, &game, &content))));
        true
    }

    /// Gets the host's pack of the crew's own files: only what this one doesn't have.
    fn get_pack(&mut self, ctx: &egui::Context, update: together::join::Update) {
        let (have, got, send) = (self.pack.take(), Arc::new(AtomicU64::new(0)), self.events.0.clone());
        let have = have.map(|pack| pack.build).unwrap_or_default();
        self.packing = Some((got.clone(), update.size(&have)));
        self.background(ctx, move || {
            let work = || -> std::io::Result<Pack> {
                let home = settings::folder().ok_or_else(|| std::io::Error::other("there is no folder for them"))?;
                let to = extras::coming(&home)?;
                let _ = send.send(Event::PackComes(got.clone(), update.size(&have)));
                update.fetch(&have, &home.join("extras"), &to, &got)?;
                extras::replace(&home)?;
                extras::pack(&home).ok_or_else(|| std::io::Error::other("they can't be read"))
            };
            Some(Event::Packed(work().map_err(|why| why.to_string())))
        });
    }

    fn say(&mut self, what: impl Into<String>) {
        self.message = Some((what.into(), true));
    }

    /// Starts to host, and the game with it if it should.
    pub fn start_hosting(&mut self, ctx: &egui::Context, plays: bool) {
        self.message = None;
        let Some(game) = self.settings.game.clone() else { return self.say("DCUO wasn't found on this PC. Pick its folder in Settings.") };
        if self.local.is_some() {
            if plays {
                self.launch("127.0.0.1");
            }
            return;
        }
        let wake = ctx.clone();
        let started = server::players().and_then(|players| Running::start(Start { exe: &locate::exe(&game), who: 1, at: crew::owner(), players, extras: true }, move || wake.request_repaint()));
        match started {
            Ok(server) => (self.local, self.going) = (Some(server), Going::Loading { since: Instant::now(), plays }),
            Err(why) => self.say(format!("Your server didn't start: {why}")),
        }
    }

    pub fn stop_hosting(&mut self) {
        // Friends first: their servers talk to this one.
        self.host = None;
        (self.local, self.going) = (None, Going::Nowhere);
    }

    /// Opens the door for friends, or shuts it.
    pub fn open_door(&mut self, ctx: &egui::Context) {
        self.host = None;
        if !self.settings.open || self.local.as_ref().is_none_or(|server| !server.ready()) {
            return;
        }
        let (Some(game), Some(Ok((mark, _))), Some(build), Some(install)) = (&self.settings.game, &self.mark, &self.build, &self.install) else {
            // Not everything is known yet: tried again as soon as it is.
            return;
        };
        let wake = ctx.clone();
        match crew::open(&self.settings, &locate::exe(game), mark, build, &install.0, self.pack.clone(), move || wake.request_repaint()) {
            Ok(host) => self.host = Some(host),
            Err(why) => self.say(format!("Friends can't join: port {} can't be opened. {why}", self.settings.port)),
        }
    }

    /// Calls the host.
    pub fn join(&mut self, ctx: &egui::Context) {
        self.message = None;
        if self.settings.game.is_none() {
            return self.say("DCUO wasn't found on this PC. It's free on Steam. If you have it, pick its folder in Settings.");
        }
        if let Some(session) = self.session.as_ref().filter(|session| !session.is_over()) {
            let address = session.address();
            return self.launch(&address);
        }
        let Some(invite) = Invite::read(&self.settings.invite) else { return self.say("That invite code isn't complete. Copy all of it, from DCRP to the end.") };
        let Some(me) = self.me(false) else { return self.say("One moment: this launcher is still looking at your DCUO.") };
        self.going = Going::Knocking;
        self.background(ctx, move || Some(Event::Knocked(knock(&invite, &me, &together::GAME_PORTS, together::MENU_PORT).map(Box::new).map_err(|why| why.to_string()))));
    }

    pub fn leave(&mut self) {
        (self.session, self.going, self.joins) = (None, Going::Nowhere, false);
    }

    fn launch(&mut self, host: &str) {
        self.going = Going::Nowhere;
        let Some(folder) = &self.settings.game else { return };
        if self.game.is_some() {
            return;
        }
        match game::start(folder, host, &self.settings.player_key) {
            Ok(game) => self.game = Some(game),
            Err(why) => self.say(format!("DCUO didn't start: {why}")),
        }
    }

    pub fn close_game(&mut self) {
        if let Some(mut game) = self.game.take() {
            game.stop();
        }
        if !self.settings.hosts {
            self.leave();
        }
        self.characters = None;
    }

    /// The code friends need.
    pub fn code(&self) -> String {
        crew::invite(&self.settings, &self.addresses)
    }

    pub fn copy_code(&mut self, ctx: &egui::Context) {
        let _ = ctx;
        // It only says so when it is true.
        match arboard::Clipboard::new().and_then(|mut clipboard| clipboard.set_text(self.code())) {
            Ok(()) => self.copied = Some(Instant::now()),
            Err(why) => self.say(format!("The code couldn't be copied: {why}. Try it again.")),
        }
    }

    /// Takes the invite code out of the clipboard.
    pub fn paste_code(&mut self, ctx: &egui::Context) {
        match clipboard() {
            Some(text) => {
                self.settings.invite = text.trim().chars().take(400).collect();
                self.code_changed(ctx);
            }
            None => self.say("There is no text to paste. Copy the invite code first."),
        }
    }

    pub fn code_changed(&mut self, ctx: &egui::Context) {
        self.settings.invite = self.settings.invite.trim().to_owned();
        self.message = None;
        if Invite::read(&self.settings.invite).is_some() {
            self.save();
            self.look_for_build(ctx);
        }
    }

    pub fn just_copied(&self) -> bool {
        self.copied.is_some_and(|since| since.elapsed() < Duration::from_secs(3))
    }

    /// Everybody needs the new code afterwards.
    pub fn new_code(&mut self, ctx: &egui::Context) {
        self.settings.secret = together::invite::new_secret();
        self.sure = false;
        self.save();
        self.open_door(ctx);
        self.message = Some(("New invite code made. The old one doesn't work anymore.".into(), false));
    }

    /// Whom to ask for a newer build: the host, for whoever joins one.
    fn asks(&self) -> Option<(Invite, Me)> {
        if self.settings.hosts { None } else { Invite::read(&self.settings.invite).zip(self.me(true)) }
    }

    /// Asks for a newer build: beside this folder where builds are made, or the host.
    pub fn look_for_build(&mut self, ctx: &egui::Context) {
        self.looked = Some(Instant::now());
        if matches!(self.newest, Newest::Coming { .. } | Newest::Ready | Newest::Opening(..)) {
            return;
        }
        let Some(install) = self.install.clone() else { return };
        // Whoever joins gets it from the host, unless a newer one waits right here.
        let asks = self.asks();
        self.background(ctx, move || {
            install.bring_final();
            let now = update::build(&install.0).ok()?;
            if let Some(new) = newer(&install, &now) {
                return Some(Event::Looked(Some(Some((new.missing_from(&now).iter().map(|at| new.pieces[*at].size).sum(), new.made)))));
            }
            let Some((invite, me)) = asks else { return Some(Event::Looked(Some(None))) };
            Some(Event::Looked(match knock(&invite, &me, &[], 0) {
                Ok(Answer::Update(update)) => Some((update.build.id != now.id).then(|| (update.size(&now), update.build.made.clone()))),
                _ => None,
            }))
        });
    }

    /// The Update button.
    pub fn update(&mut self, ctx: &egui::Context) {
        match &self.newest {
            Newest::There { .. } => self.fetch(ctx),
            Newest::Ready if self.is_busy() => self.say("The new build is ready. Close DCUO and stop hosting, then press UPDATE again."),
            Newest::Ready => self.swap(ctx),
            Newest::Coming { .. } | Newest::Opening(..) => {}
            Newest::Unknown | Newest::Same => {
                self.message = (!self.settings.hosts && Invite::read(&self.settings.invite).is_none()).then(|| ("Paste the host's invite code first: updates come from them.".into(), true));
                self.newest = Newest::Unknown;
                self.look_for_build(ctx);
            }
        }
    }

    fn fetch(&mut self, ctx: &egui::Context) {
        let Some(install) = self.install.clone() else { return };
        let got = Arc::new(AtomicU64::new(0));
        self.newest = Newest::Coming { got: got.clone(), size: 0 };
        self.message = None;
        let (send, asks) = (self.events.0.clone(), self.asks());
        self.background(ctx, move || {
            let work = || -> std::io::Result<()> {
                install.begin().map_err(|why| std::io::Error::other(format!("This folder can't be changed ({why}). Move the launcher to your Desktop or Documents and try again.")))?;
                let have = update::build(&install.0)?;
                if let Some(waiting) = newer(&install, &have).and_then(|_| install.waiting()) {
                    return install.take(&waiting);
                }
                let (invite, me) = asks.ok_or_else(|| std::io::Error::other("The new build is gone."))?;
                let Answer::Update(update) = knock(&invite, &me, &[], 0)? else { return Err(std::io::Error::other("The host has no build to give.")) };
                let _ = send.send(Event::Coming(got.clone(), update.size(&have)));
                update.fetch(&have, &install.0, &install.update("new"), &got).map(drop)
            };
            Some(Event::Fetched(work().map_err(|why| why.to_string())))
        });
    }

    fn swap(&mut self, ctx: &egui::Context) {
        let Some(install) = self.install.clone() else { return };
        self.newest = Newest::Unknown;
        self.background(ctx, move || {
            let opened = install.swap().and_then(|()| install.open().inspect_err(|_| drop(install.restore())));
            Some(Event::Swapped(opened.map_err(|why| why.to_string())))
        });
    }

    fn handle(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.events.1.try_recv() {
            match event {
                Event::Marked(mark) => {
                    // The boss music and the city's sounds are made on every PC out of its own DCUO.
                    if let (Ok(_), Some(game), Some(folder)) = (&mark, self.settings.game.clone(), settings::folder()) {
                        self.background(ctx, move || Some(Event::Sounds(extras::make(&game, &folder.join("content")))));
                    }
                    self.mark = Some(mark);
                    self.make_ours(ctx);
                    if self.host.is_none() && self.local.is_some() {
                        self.open_door(ctx);
                    }
                }
                Event::Built(build, pack) => {
                    (self.build, self.pack) = (Some(build), pack);
                    self.make_ours(ctx);
                    if self.host.is_none() && self.local.is_some() {
                        self.open_door(ctx);
                    }
                }
                Event::Sounds(Ok((made, missing))) => {
                    if made > 0 && self.message.is_none() {
                        self.message = Some((format!("{made} sounds for the boss fights were made from your own DCUO."), false));
                    } else if missing > 0 {
                        eprintln!("{missing} sounds are not in this DCUO");
                    }
                }
                Event::Songs(done) => {
                    let had = self.songs.0;
                    self.songs = settings::folder().map_or((0, 0), |folder| songs::have(&folder.join("content")));
                    match done {
                        Ok(others) if others.is_empty() => self.message = Some((format!("The songs are in: {} of {}.", self.songs.0, self.songs.1), false)),
                        Ok(others) => self.say(format!("{} added. Not one of the crew's songs: {}", self.songs.0.saturating_sub(had), others.join(", "))),
                        Err(why) => self.say(format!("The songs couldn't be added: {why}")),
                    }
                }
                Event::PackComes(got, size) => self.packing = Some((got, size)),
                Event::Packed(done) => {
                    self.packing = None;
                    match done {
                        Ok(pack) => {
                            self.pack = Some(pack);
                            if !self.make_ours(ctx) && std::mem::take(&mut self.joins) {
                                self.join(ctx);
                            }
                        }
                        Err(why) => {
                            (self.pack, self.joins, self.without) = (settings::folder().and_then(|home| extras::pack(&home)), false, true);
                            self.say(format!("The crew's own animations didn't come: {why} Press PLAY to join without them, or open this launcher again to get them."));
                        }
                    }
                }
                Event::Ours(done) => {
                    self.making = false;
                    let joins = std::mem::take(&mut self.joins);
                    match done {
                        Ok(_) if joins => self.join(ctx),
                        Ok(true) => self.message = Some(("The crew's own animations, effects and characters are ready.".into(), false)),
                        Ok(false) => {}
                        Err(why) => self.say(format!("The crew's own animations aren't there: {why}. You can play, with DCUO's own moves.")),
                    }
                }
                Event::Sounds(Err(why)) => eprintln!("the sounds can't be made: {why}"),
                Event::Addresses(addresses) => self.addresses = addresses,
                Event::Characters(Ok(list)) => self.characters = Some(list),
                Event::Characters(Err(why)) => {
                    self.characters = Some(Vec::new());
                    self.say(format!("Your heroes can't be read: {why}"));
                }
                Event::Picked(None) => {}
                Event::Picked(Some(folder)) => match locate::from_picked(&folder) {
                    Some(game) => {
                        self.settings.game = Some(game);
                        self.message = None;
                        self.save();
                        self.look_at_game(ctx);
                    }
                    None => self.say("DCUO isn't in that folder. Pick the one it's installed in."),
                },
                Event::Knocked(answer) => {
                    let wanted = std::mem::replace(&mut self.going, Going::Nowhere) == Going::Knocking;
                    match answer.map(|answer| *answer) {
                        // Whoever changed their mind meanwhile is out again as soon as this is dropped.
                        Ok(Answer::In(session)) if wanted => {
                            let address = session.address();
                            self.session = Some(session);
                            self.launch(&address);
                        }
                        Ok(Answer::Pack(update)) => if wanted {
                            self.joins = true;
                            self.get_pack(ctx, update);
                        },
                        Ok(Answer::Update(update)) => {
                            let size = self.build.as_ref().map_or(0, |build| update.size(build));
                            self.newest = Newest::There { size, made: update.build.made.clone() };
                            self.say("The host has a newer build. Press UPDATE, then join again.");
                        }
                        Err(why) if wanted => self.say(why),
                        _ => {}
                    }
                }
                Event::Looked(found) => {
                    if matches!(self.newest, Newest::Unknown | Newest::Same | Newest::There { .. }) {
                        self.newest = match found {
                            Some(Some((size, made))) => Newest::There { size, made },
                            Some(None) => Newest::Same,
                            None => Newest::Unknown,
                        };
                    }
                }
                Event::Coming(got, size) => self.newest = Newest::Coming { got, size },
                Event::Fetched(Ok(())) => {
                    self.newest = Newest::Ready;
                    self.update(ctx);
                }
                Event::Fetched(Err(why)) => {
                    self.newest = Newest::Unknown;
                    self.say(format!("The update didn't work, so nothing changed. {why}"));
                }
                Event::Swapped(Ok(child)) => self.newest = Newest::Opening(child, Instant::now()),
                Event::Swapped(Err(why)) => {
                    self.newest = Newest::Unknown;
                    self.say(format!("The update couldn't be put in, so nothing changed. {why}"));
                }
            }
        }
    }

    fn step(&mut self, ctx: &egui::Context) {
        self.handle(ctx);
        // Ctrl+V pastes what the window itself keeps, so it gets what was copied elsewhere as soon as somebody comes back to it.
        let front = ctx.input(|input| input.viewport().focused == Some(true));
        if front && !self.front {
            if let Some(text) = clipboard().filter(|text| text.len() < 2000) {
                ctx.copy_text(text);
            }
        }
        self.front = front;
        if self.game.as_mut().is_some_and(game::Running::has_ended) {
            let short = self.game.take().is_some_and(|game| game.since.elapsed() < Duration::from_secs(20));
            if short {
                self.say("DCUO closed right away. Open it once from Steam so it can finish setting up, then try again.");
            }
            if !self.settings.hosts {
                self.leave();
            }
            self.characters = None;
        }
        if let Some(why) = self.local.as_mut().and_then(Running::ended) {
            if let Some(server) = &self.local {
                eprintln!("{}", server.log());
            }
            self.stop_hosting();
            self.say(format!("Your server stopped: {why}"));
        }
        if let Going::Loading { since, plays } = self.going {
            if self.local.as_ref().is_some_and(Running::ready) {
                self.going = Going::Nowhere;
                self.open_door(ctx);
                if plays {
                    self.launch("127.0.0.1");
                }
            } else if since.elapsed() > LOADS {
                self.stop_hosting();
                self.say("Your server is taking too long to load.");
            }
        }
        if self.session.as_ref().is_some_and(Session::is_over) {
            self.session = None;
            self.say(if self.game.is_some() { "The host is gone. Close DCUO and join again when they're back." } else { "The host is gone." });
        }
        if let Newest::Opening(child, since) = &mut self.newest {
            let install = self.install.clone();
            if install.as_ref().is_some_and(Install::has_opened) {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            } else if since.elapsed() > update::PATIENCE || !matches!(child.try_wait(), Ok(None)) {
                let _ = child.kill();
                let _ = child.wait();
                let back = install.map(|install| install.restore());
                self.newest = Newest::Unknown;
                self.say(match back {
                    Some(Ok(())) => "The new build didn't open, so you're still on the old one.",
                    _ => "The new build didn't open, and going back failed. Ask the host for the launcher again.",
                });
            }
        }
        // For checks: presses the Update button as soon as there is something to get.
        if std::env::var_os("DCRP_PRESS").is_some_and(|what| what == "update") && matches!(self.newest, Newest::There { .. }) {
            self.update(ctx);
        }
        // The same for the invite code, on the side of the host and on that of the friend.
        if self.frames == 20 {
            match std::env::var("DCRP_PRESS").as_deref() {
                Ok("copy") => self.copy_code(ctx),
                Ok("paste") => self.paste_code(ctx),
                _ => {}
            }
        }
        // The third frame proves that the window opened and drew something.
        self.frames = self.frames.saturating_add(1);
        if let Some(install) = self.install.clone().filter(|_| self.frames == 3) {
            std::thread::spawn(move || install.finish());
        }
        if self.build.is_some() && self.mark.is_some() && self.game.is_none() && self.looked.is_none_or(|looked| looked.elapsed() > LOOKS) {
            self.look_for_build(ctx);
        }
        ctx.request_repaint_after(if self.frames < 4 { Duration::ZERO } else if self.is_busy() || matches!(self.newest, Newest::Coming { .. } | Newest::Opening(..)) { Duration::from_millis(200) } else { Duration::from_secs(5) });
    }

    pub fn show_page(&mut self, ctx: &egui::Context, page: Page) {
        (self.page, self.sure) = (page, false);
        if page == Page::Characters {
            self.list_characters(ctx);
        }
        if page == Page::Settings {
            self.background(ctx, || Some(Event::Addresses(crew::addresses())));
        }
    }

    pub fn set_prompts(&mut self, prompts: settings::Prompts) {
        self.settings.prompts = prompts;
        self.controller.prompts(prompts);
        self.save();
    }

    /// The one big button.
    pub fn go(&mut self, ctx: &egui::Context) {
        if self.game.is_some() {
            self.close_game();
        } else if self.going != Going::Nowhere {
            // Changed their mind.
            if self.settings.hosts { self.stop_hosting() } else { self.leave() }
        } else if self.settings.hosts {
            self.start_hosting(ctx, true);
        } else {
            self.join(ctx);
        }
    }
}

/// The build that waits beside this one, if it is another.
fn newer(install: &Install, now: &Build) -> Option<Build> {
    update::build(&install.waiting()?).ok().filter(|new| new.id != now.id)
}

/// For checks (DCRP_SNAP=FILE, with DCRP_PAGE for another page than the first): the window opens where nobody sees it, writes a
/// picture of itself and closes.
fn snap(ctx: &egui::Context, frames: u32) {
    let Some(file) = std::env::var_os("DCRP_SNAP") else { return };
    ctx.request_repaint();
    if frames == std::env::var("DCRP_FRAMES").ok().and_then(|frames| frames.parse().ok()).unwrap_or(40) {
        let window = ctx.clone();
        ctx.request_screenshot(move |picture| {
            let bytes: Vec<u8> = picture.pixels().iter().flat_map(|pixel| [pixel.r(), pixel.g(), pixel.b()]).collect();
            let _ = image::save_buffer(&file, &bytes, picture.resolution()[0] as u32, picture.resolution()[1] as u32, image::ExtendedColorType::Rgb8);
            window.send_viewport_cmd(ViewportCommand::Close);
        });
    }
}
impl eframe::App for Launcher {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.step(ctx);
        snap(ctx, self.frames);
        let minimized = ctx.input(|input| input.viewport().minimized == Some(true));
        let size = ctx.content_rect().size() * ctx.zoom_factor();
        if !minimized && size.x >= SMALLEST[0] && size.y >= SMALLEST[1] {
            self.settings.size = size.into();
        }
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        self.controller.playing(self.game.is_some());
        let pressed = self.controller.step(input.focused && self.game.is_none() && !self.is_swapping(), &mut input.events);
        ui::set_pad(ctx, self.controller.in_use());
        if pressed.previous || pressed.next {
            let at = PAGES.iter().position(|page| page.0 == self.page).unwrap_or(0);
            let to = (at + PAGES.len() + usize::from(pressed.next) - usize::from(pressed.previous)) % PAGES.len();
            self.show_page(ctx, PAGES[to].0);
        }
        if pressed.back {
            (self.message, self.sure) = (None, false);
            self.show_page(ctx, Page::Play);
        }
        if pressed.start {
            self.show_page(ctx, Page::Play);
            self.go(ctx);
        }
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let all: Rect = ui.max_rect();
        if self.is_swapping() {
            ui.disable();
        }
        let watched = self.game.is_none() && ui.input(|input| input.viewport().focused.unwrap_or(true) && input.viewport().minimized != Some(true));
        self.sky.show(ui.painter(), all, self.since.elapsed().as_secs_f32());
        self.draw(ui, all);
        // Everything stands still when nobody is looking, and while the game needs the computer.
        if watched {
            ui.ctx().request_repaint_after(Duration::from_millis(40));
        }
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        // Friends are told, and all heroes are saved, before the window is gone.
        self.session = None;
        self.stop_hosting();
        let _ = self.settings.save();
    }
}

fn window() -> eframe::Result {
    let last = Settings::load();
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("DCUO RP -Dev-").with_app_id("dcuo-rp-dev").with_inner_size(vec2(last.size[0].max(SMALLEST[0]), last.size[1].max(SMALLEST[1]))).with_min_inner_size(SMALLEST)
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).expect("the icon is a valid picture")),
        ..Default::default()
    };
    if std::env::var_os("DCRP_SNAP").is_some() || std::env::var_os("DCRP_AWAY").is_some() {
        options.viewport = options.viewport.with_position([-4000.0, 100.0]).with_active(false).with_taskbar(false);
    }
    eframe::run_native("dcuo-rp-dev", options, Box::new(|cc| Ok(Box::new(Launcher::new(&cc.egui_ctx)))))
}

/// For checks: what the window does, without one. `DCRP_HOME` says whose settings and heroes, `DCRP_BUILD` which folder is the build.
fn without_window(hosts: bool) -> Result<(), String> {
    let settings = Settings::load();
    let _ = settings.save();
    let game = settings.game.clone().or_else(locate::find).ok_or("DCUO isn't installed")?;
    let (mark, exe) = (game::mark(&game).map_err(|why| why.to_string())?, locate::exe(&game));
    let home = std::env::var_os("DCRP_BUILD").map(PathBuf::from).ok_or("DCRP_BUILD says which folder is the build")?;
    let build = update::build(&home).map_err(|why| why.to_string())?;
    let own = settings::folder().ok_or("there is no folder for the settings")?;
    extras::adopt(&home, &own).map_err(|why| why.to_string())?;
    let pack = extras::pack(&own);
    let wait = || drop(std::io::Read::read_to_end(&mut std::io::stdin().lock(), &mut Vec::new()));
    if hosts {
        let players = server::players().map_err(|why| why.to_string())?;
        let mut local = Running::start(Start { exe: &exe, who: 1, at: crew::owner(), players, extras: true }, || {}).map_err(|why| why.to_string())?;
        while !local.ready() {
            if let Some(why) = local.ended() {
                return Err(why);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let host = crew::open(&settings, &exe, &mark, &build, &home, pack, || {}).map_err(|why| why.to_string())?;
        println!("hosting at {} with {}", host.at(), crew::invite(&settings, &[]));
        wait();
        println!("{}", host.news().join("\n"));
        return Ok(());
    }
    let invite = Invite::read(&settings.invite).ok_or("no invite code")?;
    let me = Me { id: settings.id.clone(), name: settings.name().into(), build: build.id.clone(), game: mark, extras: std::env::var_os("DCRP_EXTRAS").is_some(), pack: pack.as_ref().map(|pack| pack.at).or(Some(0)), looks: false };
    match knock(&invite, &me, &together::GAME_PORTS, together::MENU_PORT).map_err(|why| why.to_string())? {
        Answer::Pack(update) => {
            let (have, got) = (pack.map(|pack| pack.build).unwrap_or_default(), AtomicU64::new(0));
            let to = extras::coming(&own).map_err(|why| why.to_string())?;
            update.fetch(&have, &own.join("extras"), &to, &got).and_then(|_| extras::replace(&own)).map_err(|why| why.to_string())?;
            println!("the crew's own files came: {} bytes", got.into_inner());
        }
        Answer::Update(update) => println!("another build: {} of {} bytes to get", update.size(&build), update.build.size()),
        Answer::In(session) => {
            println!("in at {} with {}", session.address(), session.host);
            wait();
            println!("ping {:?}", session.ping());
        }
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        ["prepare", exe] => play::prepare(exe.as_ref()).map(|made| println!("{}", made.display())).map_err(|why| why.to_string()),
        // For checks: only the sounds, out of the DCUO in GAME into the folder CONTENT.
        ["sounds", game, content] => extras::make(game.as_ref(), content.as_ref()).map(|(made, missing)| println!("{made} made, {missing} missing")).map_err(|why| why.to_string()),
        // Songs from files, as the button in Settings does it: into the folder CONTENT.
        ["songs", content, ref files @ ..] => songs::add(&files.iter().map(PathBuf::from).collect::<Vec<_>>(), content.as_ref()).map(|others| println!("{:?}; not known: {others:?}", songs::have(content.as_ref()))).map_err(|why| why.to_string()),
        // For checks: the crew's own files, with the folder extras in HOME.
        ["ours", home, game, content] => extras::make_ours(home.as_ref(), game.as_ref(), content.as_ref()).map(|made| println!("{}", if made { "made" } else { "nothing to make" })).map_err(|why| why.to_string()),
        ["host"] => without_window(true),
        ["join"] => without_window(false),
        _ => window().map_err(|why| why.to_string()),
    };
    if let Err(why) = done {
        println!("{why}");
        std::process::exit(1);
    }
}
