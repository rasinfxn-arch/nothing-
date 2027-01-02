//! The host's end: lets friends in who have the code, opens a server of their own for each, and passes on what their DCUO says.
use crate::fast::{Lane, Lanes};
use crate::build::Build;
use crate::invite::Secret;
use crate::seal::{self, Reader, Writer, LARGEST};
use crate::{clean_name, is_id, talk, Me, Talk, FILE, MENU_CLOSE, MENU_DATA, MENU_OPEN, PACKET, TALK};
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// A friend who says nothing for so long is gone. (Both sides say something every two seconds.)
pub(crate) const SILENT: Duration = Duration::from_secs(20);
/// So much may wait to be sent. A game sends again what gets lost, so when a connection can't keep up its packets are dropped,
/// as any network would.
pub(crate) const WAITING: usize = 768 << 10;
/// Whoever hasn't shown the code yet: more of them at once are sent away.
const STRANGERS: usize = 8;
/// Connections of one game: each of its servers sees one or two.
const SOCKETS: usize = 64;
const MENUS: usize = 16;

/// What opens and closes the friends' servers: the launcher.
pub trait Rooms: Send + Sync {
    /// Starts a server for this friend, waits until it is ready, and says where on this computer it is. The game is told
    /// 127.0.0.`who`.
    fn open(&self, who: u8, me: &Me) -> Result<Ipv4Addr, String>;
    fn close(&self, who: u8);
}

/// What the crew's own animations, characters and effects are made from. It isn't in the builds that GitHub makes, so it goes its own
/// way: whoever comes in with an older one, or with none, gets the host's.
#[derive(Clone, Debug)]
pub struct Pack {
    /// When it was put together, in seconds since 1970.
    pub at: u64,
    pub build: Build,
    pub folder: PathBuf,
}

pub struct Options {
    /// Where to listen: 0.0.0.0 for everybody who can reach this computer.
    pub listen: IpAddr,
    pub port: u16,
    pub secret: Secret,
    /// The host's name, and which DCUO it has.
    pub name: String,
    pub game: String,
    /// The build friends need, and the folder it is in.
    pub build: Build,
    pub folder: PathBuf,
    pub pack: Option<Pack>,
    /// So many friends at once.
    pub most: usize,
    /// The ports that can be reached at a friend's server, and that of the menu.
    pub ports: Vec<u16>,
    pub menu: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Guest {
    pub who: u8,
    pub id: String,
    pub name: String,
    /// Their server is up and they are in.
    pub inside: bool,
    /// How long a word takes there and back, in milliseconds.
    pub ping: Option<u32>,
}

struct Shared {
    options: Options,
    rooms: Arc<dyn Rooms>,
    guests: Mutex<Vec<Guest>>,
    /// One line for each thing that happened, newest last.
    news: Mutex<Vec<String>>,
    strangers: AtomicUsize,
    stop: AtomicBool,
    changed: Box<dyn Fn() + Send + Sync>,
    streams: Mutex<HashMap<u8, TcpStream>>,
    /// The short ways. None: something else has that port.
    lanes: OnceLock<Arc<Lanes>>,
}

pub struct Host {
    shared: Arc<Shared>,
    at: SocketAddr,
}

/// What is written, one after another, by a thread of its own.
#[derive(Clone)]
pub(crate) struct Post {
    send: Sender<Vec<u8>>,
    waits: Arc<AtomicUsize>,
    /// The short way for the game's packets, once there is one.
    lane: Arc<OnceLock<Arc<Lane>>>,
}

impl Post {
    pub(crate) fn new(mut writer: Writer) -> Self {
        let (send, letters) = channel::<Vec<u8>>();
        let waits = Arc::new(AtomicUsize::new(0));
        let post = Self { send, waits: waits.clone(), lane: Arc::default() };
        std::thread::spawn(move || {
            while let Ok(letter) = letters.recv() {
                let done = writer.write(&letter);
                waits.fetch_sub(letter.len(), Relaxed);
                if done.is_err() {
                    break;
                }
            }
            writer.close();
        });
        post
    }

    /// False: the connection is gone.
    pub(crate) fn send(&self, letter: Vec<u8>) -> bool {
        self.waits.fetch_add(letter.len(), Relaxed);
        self.send.send(letter).is_ok()
    }

    pub(crate) fn talk(&self, said: &Talk) -> bool {
        self.send(talk(said))
    }

    /// One of the game's own packets, which may get lost.
    pub(crate) fn packet(&self, port: u16, from: u16, packet: &[u8]) -> bool {
        let whole = [&[PACKET][..], &port.to_be_bytes(), &from.to_be_bytes(), packet].concat();
        if self.lane.get().is_some_and(|lane| lane.packet(&whole)) || self.waits.load(Relaxed) > WAITING {
            return true;
        }
        self.send(whole)
    }

    pub(crate) fn has_lane(&self, lane: &Arc<Lane>) {
        let _ = self.lane.set(lane.clone());
    }

    /// Waits until there is room for more of something that must arrive.
    pub(crate) fn has_room(&self, stop: &AtomicBool) -> bool {
        while self.waits.load(Relaxed) > WAITING {
            if stop.load(Relaxed) {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        true
    }
}

pub(crate) fn two(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(data.get(at..at + 2)?.try_into().ok()?))
}

impl Host {
    pub fn start(options: Options, rooms: Arc<dyn Rooms>, changed: impl Fn() + Send + Sync + 'static) -> io::Result<Self> {
        let listener = TcpListener::bind((options.listen, options.port))?;
        let at = listener.local_addr()?;
        let shared = Arc::new(Shared { options, rooms, guests: Mutex::default(), news: Mutex::default(), strangers: AtomicUsize::new(0), stop: AtomicBool::new(false), changed: Box::new(changed), streams: Mutex::default(), lanes: OnceLock::new() });
        let ends = Arc::downgrade(&shared);
        if let Ok(lanes) = Lanes::open(at, move || ends.upgrade().is_none_or(|shared| shared.stop.load(Relaxed))) {
            let _ = shared.lanes.set(lanes);
        }
        let all = shared.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if all.stop.load(Relaxed) {
                    return;
                }
                let Ok(stream) = stream else { continue };
                if all.strangers.fetch_add(1, Relaxed) >= STRANGERS {
                    all.strangers.fetch_sub(1, Relaxed);
                    continue;
                }
                let all = all.clone();
                std::thread::spawn(move || {
                    let copy = stream.try_clone();
                    let known = seal::answer(stream, &all.options.secret);
                    all.strangers.fetch_sub(1, Relaxed);
                    if let (Ok((reader, writer)), Ok(copy)) = (known, copy) {
                        all.receive(reader, writer, copy);
                    }
                });
            }
        });
        Ok(Self { shared, at })
    }

    pub fn at(&self) -> SocketAddr {
        self.at
    }

    pub fn guests(&self) -> Vec<Guest> {
        self.shared.guests.lock().map(|guests| guests.clone()).unwrap_or_default()
    }

    pub fn news(&self) -> Vec<String> {
        self.shared.news.lock().map(|news| news.clone()).unwrap_or_default()
    }

    /// Sends somebody away.
    pub fn part(&self, who: u8) {
        if let Some(stream) = self.shared.streams.lock().ok().and_then(|mut streams| streams.remove(&who)) {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.shared.stop.store(true, Relaxed);
        if let Ok(mut streams) = self.shared.streams.lock() {
            streams.drain().for_each(|(_, stream)| drop(stream.shutdown(Shutdown::Both)));
        }
        // Wakes the one that waits for the next friend.
        let here = if self.at.ip().is_unspecified() { SocketAddr::new(Ipv4Addr::LOCALHOST.into(), self.at.port()) } else { self.at };
        let _ = TcpStream::connect_timeout(&here, Duration::from_millis(300));
        // Their servers are gone before this is.
        for _ in 0..100 {
            if self.guests().is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Shared {
    fn say(&self, what: String) {
        if let Ok(mut news) = self.news.lock() {
            news.push(what);
            let extra = news.len().saturating_sub(100);
            news.drain(..extra);
        }
        (self.changed)();
    }

    fn change(&self, who: u8, how: impl FnOnce(&mut Guest)) {
        if let Ok(mut guests) = self.guests.lock() {
            guests.iter_mut().find(|guest| guest.who == who).map(how);
        }
        (self.changed)();
    }

    /// The number for a friend who comes in. The host itself is the first.
    fn seat(&self, me: &Me) -> Result<u8, String> {
        let mut guests = self.guests.lock().map_err(|_| "Something broke on the host's side.")?;
        if guests.iter().any(|guest| guest.id == me.id) {
            return Err("You're already in from another launcher. Close it, or wait a few seconds.".into());
        }
        if guests.len() >= self.options.most {
            return Err("The server is full.".into());
        }
        let who = (2..=u8::MAX).find(|who| guests.iter().all(|guest| guest.who != *who)).ok_or("The server is full.")?;
        guests.push(Guest { who, id: me.id.clone(), name: me.name.clone(), inside: false, ping: None });
        Ok(who)
    }

    fn receive(&self, mut reader: Reader, writer: Writer, stream: TcpStream) {
        let post = Post::new(writer);
        let hello = reader.read().ok().filter(|said| said.first() == Some(&TALK)).and_then(|said| serde_json::from_slice(&said[1..]).ok());
        let Some(Talk::Hello(mut me)) = hello else { return };
        me.name = clean_name(&me.name);
        if !is_id(&me.id) {
            let _ = post.talk(&Talk::No("This launcher is too old. Ask the host for the newest one.".into()));
            return;
        }
        let _ = reader.patience(SILENT);
        if me.looks || me.build != self.options.build.id {
            if !me.looks {
                self.say(format!("{} has an older build and is told to update.", me.name));
            }
            if post.talk(&Talk::Build(self.options.build.clone())) {
                self.give(&mut reader, &post, &self.options.build, &self.options.folder);
            }
            return;
        }
        if me.game != self.options.game {
            self.say(format!("{} has another version of DCUO.", me.name));
            let _ = post.talk(&Talk::No("Your DCUO is a different version than the host's. Steam only gets an old one: open DCUO from Steam, let its own launcher finish updating, then close this launcher and open it again.".into()));
            return;
        }
        if let Some(pack) = self.options.pack.as_ref().filter(|pack| me.pack.is_some_and(|theirs| theirs != pack.at && theirs != u64::MAX)) {
            self.say(format!("{} gets the crew's animations first.", me.name));
            if post.talk(&Talk::Pack(pack.build.clone())) {
                self.give(&mut reader, &post, &pack.build, &pack.folder);
            }
            return;
        }
        let who = match self.seat(&me) {
            Ok(who) => who,
            Err(why) => {
                let _ = post.talk(&Talk::No(why));
                return;
            }
        };
        self.say(format!("{} is joining.", me.name));
        if let Ok(mut streams) = self.streams.lock() {
            streams.insert(who, stream);
        }
        // Their launcher is told that it takes a moment, or it would think nobody is there.
        let waits = Arc::new(AtomicBool::new(true));
        let (still, wakes) = (waits.clone(), post.clone());
        let keeps = std::thread::spawn(move || while still.load(Relaxed) && wakes.talk(&Talk::Ping(0)) {
            std::thread::sleep(Duration::from_millis(1000));
        });
        // Whatever breaks in there, the friend is told and the seat is free again.
        let opened = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.rooms.open(who, &me))).unwrap_or_else(|_| Err("it broke".into()));
        waits.store(false, Relaxed);
        let _ = keeps.join();
        match opened {
            Ok(server) if !self.stop.load(Relaxed) => {
                self.change(who, |guest| guest.inside = true);
                self.say(format!("{} is in.", me.name));
                if post.talk(&Talk::Welcome { who, host: self.options.name.clone() }) {
                    self.carry(&mut reader, &post, who, server);
                }
                self.say(format!("{} left.", me.name));
            }
            Ok(_) => {}
            Err(why) => {
                self.say(format!("{}'s server didn't start: {why}", me.name));
                let _ = post.talk(&Talk::No("The host's PC couldn't start a server for you.".into()));
                std::thread::sleep(Duration::from_millis(300));
            }
        }
        self.rooms.close(who);
        reader.close();
        if let Ok(mut streams) = self.streams.lock() {
            streams.remove(&who);
        }
        if let Ok(mut guests) = self.guests.lock() {
            guests.retain(|guest| guest.who != who);
        }
        (self.changed)();
    }

    /// Sends the files of the build that are asked for. Only those: they are named by their place in its list.
    fn give(&self, reader: &mut Reader, post: &Post, build: &Build, folder: &std::path::Path) {
        while let Ok(said) = reader.read() {
            let Some(Talk::Want(which)) = said.split_first().filter(|said| *said.0 == TALK).and_then(|said| serde_json::from_slice(said.1).ok()) else { continue };
            let Some(piece) = build.pieces.get(which) else { return };
            let Some(mut file) = crate::build::place(folder, &piece.path).and_then(|at| std::fs::File::open(at).ok()) else { return };
            let (mut left, mut part) = (piece.size, vec![0; LARGEST / 2]);
            part[0] = FILE;
            while left > 0 {
                let Ok(many) = file.read(&mut part[1..]) else { return };
                if many == 0 || !post.has_room(&self.stop) || !post.send(part[..=many].to_vec()) {
                    return;
                }
                left = left.saturating_sub(many as u64);
            }
        }
    }

    /// Passes everything on between a friend's launcher and its server, until one of them is gone.
    fn carry(&self, reader: &mut Reader, post: &Post, who: u8, server: Ipv4Addr) {
        let over = Arc::new(AtomicBool::new(false));
        let sockets = Arc::new(Sockets { server, ports: self.options.ports.clone(), post: post.clone(), over: over.clone(), all: Mutex::default() });
        let lane = self.lanes.get().zip(reader.fast.take()).and_then(|(lanes, pair)| {
            let sockets = sockets.clone();
            lanes.add(pair, None, move |said| { sockets.packet(said); }).ok()
        });
        if let Some(lane) = &lane {
            post.has_lane(lane);
        }
        let menus: Arc<Mutex<HashMap<u16, TcpStream>>> = Arc::default();
        let (began, asks, stops) = (Instant::now(), post.clone(), over.clone());
        std::thread::spawn(move || while !stops.load(Relaxed) && asks.talk(&Talk::Ping(began.elapsed().as_millis() as u64 + 1)) {
            std::thread::sleep(Duration::from_secs(2));
        });
        while let Ok(said) = reader.read() {
            match said.first() {
                Some(&TALK) => match serde_json::from_slice(&said[1..]) {
                    Ok(Talk::Ping(sent)) => {
                        let _ = post.talk(&Talk::Pong(sent));
                    }
                    Ok(Talk::Pong(sent)) if sent > 0 => {
                        let ping = (began.elapsed().as_millis() as u64 + 1).saturating_sub(sent) as u32;
                        self.change(who, |guest| guest.ping = Some(ping));
                    }
                    _ => {}
                },
                Some(&PACKET) => if sockets.packet(&said).is_none() { break },
                Some(&MENU_OPEN) => {
                    let Some(number) = two(&said, 1) else { break };
                    let room = menus.lock().is_ok_and(|menus| menus.len() < MENUS);
                    let stream = room.then(|| TcpStream::connect_timeout(&SocketAddr::new(server.into(), self.options.menu), Duration::from_secs(1)).ok()).flatten();
                    match stream.and_then(|stream| Some((stream.try_clone().ok()?, stream))) {
                        Some((copy, stream)) => hear_menu(number, copy, stream, &menus, post),
                        None => {
                            let _ = post.send([&[MENU_CLOSE][..], &number.to_be_bytes()].concat());
                        }
                    }
                }
                Some(&MENU_DATA) => {
                    let Some(number) = two(&said, 1) else { break };
                    if let Some(stream) = menus.lock().ok().and_then(|menus| menus.get(&number)?.try_clone().ok()) {
                        let _ = (&stream).write_all(&said[3..]);
                    }
                }
                Some(&MENU_CLOSE) => close_menu(two(&said, 1), &menus),
                _ => {}
            }
        }
        over.store(true, Relaxed);
        if let (Some(lanes), Some(lane)) = (self.lanes.get(), &lane) {
            lanes.ends(lane);
        }
        if let Ok(mut menus) = menus.lock() {
            menus.drain().for_each(|(_, stream)| drop(stream.shutdown(Shutdown::Both)));
        };
    }
}

/// A friend's game, as its server sees it: one socket for each of its connections.
struct Sockets {
    server: Ipv4Addr,
    ports: Vec<u16>,
    post: Post,
    over: Arc<AtomicBool>,
    all: Mutex<HashMap<(u16, u16), UdpSocket>>,
}

impl Sockets {
    /// One of the game's packets, whichever way it came. None: that is none.
    fn packet(&self, said: &[u8]) -> Option<()> {
        let (port, from) = (two(said, 1)?, two(said, 3)?);
        if said[0] != PACKET || !self.ports.contains(&port) {
            return Some(());
        }
        let mut all = self.all.lock().ok()?;
        if !all.contains_key(&(port, from)) {
            if all.len() >= SOCKETS {
                all.clear();
            }
            let Some(socket) = listen(self.server, port, from, &self.post, &self.over) else { return Some(()) };
            all.insert((port, from), socket);
        }
        let _ = all[&(port, from)].send(&said[5..]);
        Some(())
    }
}

/// A socket that is the friend's game for its server: what the server answers goes back.
fn listen(server: Ipv4Addr, port: u16, from: u16, post: &Post, over: &Arc<AtomicBool>) -> Option<UdpSocket> {
    let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).ok()?;
    socket.connect((server, port)).ok()?;
    socket.set_read_timeout(Some(Duration::from_millis(400))).ok()?;
    let (hears, post, over) = (socket.try_clone().ok()?, post.clone(), over.clone());
    std::thread::spawn(move || {
        let (mut packet, mut heard) = ([0; 4096], Instant::now());
        // A map that was left says nothing any more.
        while !over.load(Relaxed) && heard.elapsed() < Duration::from_secs(150) {
            if let Ok(size) = hears.recv(&mut packet) {
                heard = Instant::now();
                if !post.packet(port, from, &packet[..size]) {
                    break;
                }
            }
        }
    });
    Some(socket)
}

type Menus = Arc<Mutex<HashMap<u16, TcpStream>>>;

/// Passes on what a menu's connection says, from either end.
pub(crate) fn hear_menu(number: u16, mut from: TcpStream, stream: TcpStream, menus: &Menus, post: &Post) {
    static NEVER: AtomicBool = AtomicBool::new(false);
    let _ = stream.set_nodelay(true);
    if let Ok(mut menus) = menus.lock() {
        menus.insert(number, stream);
    }
    let (menus, post) = (menus.clone(), post.clone());
    std::thread::spawn(move || {
        let mut part = vec![0; 32 << 10];
        while let Ok(many) = from.read(&mut part) {
            if many == 0 || !post.has_room(&NEVER) || !post.send([&[MENU_DATA][..], &number.to_be_bytes(), &part[..many]].concat()) {
                break;
            }
        }
        let _ = post.send([&[MENU_CLOSE][..], &number.to_be_bytes()].concat());
        close_menu(Some(number), &menus);
    });
}

pub(crate) fn close_menu(number: Option<u16>, menus: &Menus) {
    if let Some(stream) = number.and_then(|number| menus.lock().ok()?.remove(&number)) {
        let _ = stream.shutdown(Shutdown::Both);
    }
}
