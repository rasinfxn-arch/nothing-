//! A friend's end: calls the host, gets the newest build if theirs is another one, and stands in for the server: their DCUO talks
//! to an address on their own computer, and everything goes on to the host from there.
use crate::fast::{self, Lanes};
use crate::build::{self, Build};
use crate::host::{close_menu, hear_menu, two, Post, SILENT};
use crate::invite::Invite;
use crate::seal::{self, Reader, Writer};
use crate::{clean_name, Me, Talk, FILE, MENU_CLOSE, MENU_DATA, MENU_OPEN, PACKET, TALK};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const ANSWERS: Duration = Duration::from_secs(4);
/// The host may have to load a server first.
const OPENS: Duration = Duration::from_secs(90);

/// What became of knocking at the host's door.
pub enum Answer {
    In(Session),
    /// The host has another build.
    Update(Update),
    /// The same build, but the crew's own files have to come first (`host::Pack`).
    Pack(Update),
}

fn call(invite: &Invite) -> io::Result<(Reader, Writer)> {
    // All its addresses at once: only one of them is right from where this computer is.
    let (send, answers) = channel();
    for address in invite.addresses.clone() {
        let (send, invite) = (send.clone(), invite.clone());
        std::thread::spawn(move || {
            let called = (address.as_str(), invite.port).to_socket_addrs().and_then(|mut all| all.find(SocketAddr::is_ipv4).ok_or_else(|| io::Error::other("no such address")))
                .and_then(|at| TcpStream::connect_timeout(&at, ANSWERS)).and_then(|stream| seal::call(stream, &invite.secret));
            let _ = send.send(called);
        });
    }
    drop(send);
    let mut why = None;
    while let Ok(called) = answers.recv() {
        match called {
            Ok(both) => return Ok(both),
            // Somebody who answered and didn't know the code says more than an address where nobody is.
            Err(new) => if why.is_none() || new.kind() == io::ErrorKind::PermissionDenied { why = Some(new) },
        }
    }
    Err(match why {
        Some(why) if why.kind() == io::ErrorKind::PermissionDenied => why,
        _ => io::Error::other("The host isn't answering. Is their launcher open and hosting?"),
    })
}

/// The next word that is not just a sign of life. Those come while the host's server loads, but not for ever.
fn heard(reader: &mut Reader, since: Instant, patience: Duration) -> io::Result<Talk> {
    loop {
        let said = reader.read()?;
        if since.elapsed() > patience {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "The host took too long. Ask them to host again."));
        }
        if let Some((&TALK, said)) = said.split_first() {
            match serde_json::from_slice(said).map_err(io::Error::other)? {
                Talk::Ping(_) | Talk::Pong(_) => {}
                other => return Ok(other),
            }
        }
    }
}

/// Knocks. With `me.looks` the answer is always the newest build.
pub fn knock(invite: &Invite, me: &Me, ports: &[u16], menu: u16) -> io::Result<Answer> {
    let (mut reader, writer) = call(invite)?;
    let post = Post::new(writer);
    post.talk(&Talk::Hello(Me { name: clean_name(&me.name), ..me.clone() }));
    reader.patience(SILENT)?;
    let since = Instant::now();
    loop {
        match heard(&mut reader, since, OPENS) {
            Ok(Talk::Welcome { who, host }) if who > 1 => return Session::start(reader, post, who, clean_name(&host), ports, menu).map(Answer::In),
            Ok(Talk::Build(build)) if build.is_sound() => return Ok(Answer::Update(Update { build, reader, post })),
            Ok(Talk::Pack(build)) if build.is_sound() => return Ok(Answer::Pack(Update { build, reader, post })),
            Ok(Talk::No(why)) => return Err(io::Error::other(why.chars().take(300).collect::<String>())),
            Ok(_) => {}
            Err(why) if why.kind() == io::ErrorKind::TimedOut && since.elapsed() > OPENS => return Err(why),
            Err(_) => return Err(io::Error::other("The host hung up.")),
        }
    }
}

/// The host's build, and the way to get it.
pub struct Update {
    pub build: Build,
    reader: Reader,
    post: Post,
}

impl Update {
    /// Gets every piece that `have` lacks into `to`, and copies the others there from `from`: afterwards the whole build is in `to`.
    /// Whatever doesn't match its fingerprint is refused.
    pub fn fetch(mut self, have: &Build, from: &Path, to: &Path, got: &AtomicU64) -> io::Result<Build> {
        let missing = self.build.missing_from(have);
        for (at, piece) in self.build.pieces.iter().enumerate() {
            let outside = || io::Error::other("The update has a file that doesn't belong.");
            let file = build::place(to, &piece.path).ok_or_else(outside)?;
            fs::create_dir_all(file.parent().ok_or_else(outside)?)?;
            if !missing.contains(&at) {
                fs::copy(build::place(from, &piece.path).ok_or_else(outside)?, &file)?;
                continue;
            }
            self.post.talk(&Talk::Want(at));
            let (mut out, mut sum, mut size) = (File::create(&file)?, Sha256::new(), 0);
            while size < piece.size {
                let part = self.reader.read().map_err(|_| io::Error::other("The host hung up in the middle of the update."))?;
                let Some((&FILE, part)) = part.split_first() else { continue };
                size += part.len() as u64;
                if size > piece.size {
                    break;
                }
                sum.update(part);
                out.write_all(part)?;
                got.fetch_add(part.len() as u64, Relaxed);
            }
            let sum: String = sum.finalize().iter().map(|byte| format!("{byte:02x}")).collect();
            if size != piece.size || sum != piece.sha256 {
                return Err(io::Error::other("The update came in damaged. Try again."));
            }
        }
        let whole = Build::of(to)?;
        if whole.id != self.build.id {
            return Err(io::Error::other("The update came in damaged. Try again."));
        }
        Ok(whole)
    }

    /// How much there is to get.
    pub fn size(&self, have: &Build) -> u64 {
        self.build.missing_from(have).iter().map(|at| self.build.pieces[*at].size).sum()
    }
}

/// Being on the host's server. Ends when this is dropped, or when the host is gone.
pub struct Session {
    pub who: u8,
    pub host: String,
    over: Arc<AtomicBool>,
    ping: Arc<AtomicU32>,
    end: TcpEnd,
}

/// Ends the connection from another thread.
struct TcpEnd(Post);

impl Session {
    /// The address the game is told.
    pub fn address(&self) -> String {
        format!("127.0.0.{}", self.who)
    }

    pub fn is_over(&self) -> bool {
        self.over.load(Relaxed)
    }

    /// How long a word takes to the host and back, in milliseconds.
    pub fn ping(&self) -> Option<u32> {
        Some(self.ping.load(Relaxed)).filter(|ping| *ping > 0)
    }

    fn start(mut reader: Reader, post: Post, who: u8, host: String, ports: &[u16], menu: u16) -> io::Result<Self> {
        let here = Ipv4Addr::new(127, 0, 0, who);
        let taken = |port: u16| move |why: io::Error| io::Error::other(format!("Port {port} is in use on this PC. Close other private servers and try again. ({why})"));
        let over = Arc::new(AtomicBool::new(false));
        let mut sockets = HashMap::new();
        // Where the game said something from, by its port.
        let games: Arc<Mutex<HashMap<(u16, u16), SocketAddr>>> = Arc::default();
        for &port in ports {
            let socket = UdpSocket::bind((here, port)).map_err(taken(port))?;
            socket.set_read_timeout(Some(Duration::from_millis(400)))?;
            sockets.insert(port, socket);
        }
        let menu_door = TcpListener::bind((here, menu)).map_err(taken(menu))?;
        menu_door.set_nonblocking(true)?;
        for (&port, socket) in &sockets {
            let (socket, post, over, games) = (socket.try_clone()?, post.clone(), over.clone(), games.clone());
            std::thread::spawn(move || {
                let mut packet = [0; 4096];
                while !over.load(Relaxed) {
                    // Windows reports a game that was closed as an error on the next read. That's no reason to stop.
                    let Ok((size, from)) = socket.recv_from(&mut packet) else { continue };
                    if !from.ip().is_loopback() {
                        continue;
                    }
                    if let Ok(mut games) = games.lock() {
                        games.insert((port, from.port()), from);
                    }
                    if !post.packet(port, from.port(), &packet[..size]) {
                        break;
                    }
                }
            });
        }
        let menus: Arc<Mutex<HashMap<u16, TcpStream>>> = Arc::default();
        {
            let (post, over, menus) = (post.clone(), over.clone(), menus.clone());
            std::thread::spawn(move || {
                let mut number = 0u16;
                while !over.load(Relaxed) {
                    let Ok((stream, _)) = menu_door.accept() else {
                        std::thread::sleep(Duration::from_millis(60));
                        continue;
                    };
                    number = number.wrapping_add(1);
                    let _ = stream.set_nonblocking(false);
                    if let Ok(copy) = stream.try_clone() {
                        post.send([&[MENU_OPEN][..], &number.to_be_bytes()].concat());
                        hear_menu(number, copy, stream, &menus, &post);
                    }
                }
            });
        }
        let (began, ping) = (Instant::now(), Arc::new(AtomicU32::new(0)));
        {
            let (post, over) = (post.clone(), over.clone());
            std::thread::spawn(move || while !over.load(Relaxed) && post.talk(&Talk::Ping(began.elapsed().as_millis() as u64 + 1)) {
                std::thread::sleep(Duration::from_secs(2));
            });
        }
        // What came for the game, whichever way.
        let arrives = Arc::new(move |said: &[u8]| -> Option<()> {
            let (port, to) = (two(said, 1)?, two(said, 3)?);
            let game = games.lock().ok().and_then(|games| games.get(&(port, to)).copied());
            if let Some((socket, game)) = sockets.get(&port).zip(game) {
                let _ = socket.send_to(&said[5..], game);
            }
            Some(())
        });
        // The short way, if there is one: from any port here to the one the host listens on.
        let lane = reader.fast.take().zip(reader.peer().ok()).and_then(|(pair, to)| {
            let lanes = Lanes::open((Ipv4Addr::UNSPECIFIED, 0).into(), fast::until(&over)).ok()?;
            let arrives = arrives.clone();
            let lane = lanes.add(pair, Some(to), move |said| if said.first() == Some(&PACKET) { arrives(said); }).ok()?;
            post.has_lane(&lane);
            Some((lanes, lane))
        });
        let (says, stops, pings) = (post.clone(), over.clone(), ping.clone());
        std::thread::spawn(move || {
            while let Ok(said) = reader.read() {
                if stops.load(Relaxed) {
                    break;
                }
                match said.first() {
                    Some(&TALK) => match serde_json::from_slice(&said[1..]) {
                        Ok(Talk::Ping(sent)) => {
                            let _ = says.talk(&Talk::Pong(sent));
                        }
                        Ok(Talk::Pong(sent)) if sent > 0 => pings.store(((began.elapsed().as_millis() as u64 + 1).saturating_sub(sent) as u32).max(1), Relaxed),
                        _ => {}
                    },
                    Some(&PACKET) => if arrives(&said).is_none() { break },
                    Some(&MENU_DATA) => {
                        if let Some(stream) = two(&said, 1).and_then(|number| menus.lock().ok()?.get(&number)?.try_clone().ok()) {
                            let _ = (&stream).write_all(&said[3..]);
                        }
                    }
                    Some(&MENU_CLOSE) => close_menu(two(&said, 1), &menus),
                    _ => {}
                }
            }
            stops.store(true, Relaxed);
            if let Some((lanes, lane)) = &lane {
                lanes.ends(lane);
            }
            reader.close();
            if let Ok(mut menus) = menus.lock() {
                menus.drain().for_each(|(_, stream)| drop(stream.shutdown(Shutdown::Both)));
            }
        });
        Ok(Self { who, host, over, ping, end: TcpEnd(post) })
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.over.store(true, Relaxed);
        // The next word from the host, at most two seconds away, wakes the one that listens; this one asks for it now.
        let _ = self.end.0.talk(&Talk::Ping(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::{Host, Options, Pack, Rooms};
    use crate::invite::new_secret;
    use crate::new_id;
    use std::io::{BufRead, BufReader};

    /// A server that says everything back, and a menu that does the same with lines.
    #[derive(Default)]
    struct Echo {
        port: u16,
        menu: u16,
        rooms: Mutex<HashMap<u8, Arc<AtomicBool>>>,
        fails: bool,
    }

    impl Rooms for Echo {
        fn open(&self, who: u8, me: &Me) -> Result<Ipv4Addr, String> {
            if self.fails {
                return Err("no".into());
            }
            assert_eq!(me.name, "Robin");
            let at = crate::room(who);
            let (socket, menu, over) = (UdpSocket::bind((at, self.port)).unwrap(), TcpListener::bind((at, self.menu)).unwrap(), Arc::new(AtomicBool::new(false)));
            socket.set_read_timeout(Some(Duration::from_millis(50))).unwrap();
            self.rooms.lock().unwrap().insert(who, over.clone());
            std::thread::spawn(move || {
                let mut packet = [0; 4096];
                while !over.load(Relaxed) {
                    if let Ok((size, from)) = socket.recv_from(&mut packet) {
                        let _ = socket.send_to(&packet[..size], from);
                    }
                }
            });
            menu.set_nonblocking(true).unwrap();
            let ends = self.rooms.lock().unwrap()[&who].clone();
            std::thread::spawn(move || {
                let stream = loop {
                    if ends.load(Relaxed) {
                        return;
                    }
                    if let Ok((stream, _)) = menu.accept() {
                        break stream;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                };
                stream.set_nonblocking(false).unwrap();
                for line in BufReader::new(stream.try_clone().unwrap()).lines().map_while(Result::ok) {
                    let _ = writeln!(&stream, "heard {line}");
                }
            });
            Ok(at)
        }
        fn close(&self, who: u8) {
            if let Some(over) = self.rooms.lock().unwrap().remove(&who) {
                over.store(true, Relaxed);
                // Like the launcher, it only comes back when the server has let go of its ports.
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }

    fn folder(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
        let at = std::env::temp_dir().join(format!("together-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&at);
        for (name, text) in files {
            fs::create_dir_all(at.join(name).parent().unwrap()).unwrap();
            fs::write(at.join(name), text).unwrap();
        }
        at
    }

    fn host(rooms: Echo, build: &Path) -> (Host, Invite, Arc<Echo>) {
        host_with(rooms, build, None)
    }

    fn host_with(rooms: Echo, build: &Path, pack: Option<Pack>) -> (Host, Invite, Arc<Echo>) {
        let (secret, rooms) = (new_secret(), Arc::new(rooms));
        let options = Options { listen: Ipv4Addr::LOCALHOST.into(), port: 0, secret, name: "Host".into(), game: "same".into(), build: Build::of(build).unwrap(), folder: build.into(), pack, most: 1, ports: vec![rooms.port], menu: rooms.menu };
        let host = Host::start(options, rooms.clone(), || {}).unwrap();
        let invite = Invite { secret, port: host.at().port(), addresses: vec!["127.0.0.9".into(), "127.0.0.1".into()] };
        (host, invite, rooms)
    }

    fn until(what: impl Fn() -> bool) -> bool {
        (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(30));
            what()
        })
    }

    #[test]
    fn a_friend_gets_the_newest_build_first() {
        let (new, old, to) = (folder("new", &[("a.exe", "a newer program"), ("x/same.txt", "same")]), folder("old", &[("a.exe", "old"), ("x/same.txt", "same")]), folder("to", &[]));
        // More than fits into one message.
        fs::write(new.join("big.dll"), (0..700_000u32).map(|n| (n * n >> 3) as u8).collect::<Vec<_>>()).unwrap();
        let (_host, invite, _) = host(Echo { port: 41_811, menu: 41_812, ..Echo::default() }, &new);
        let have = Build::of(&old).unwrap();
        let me = Me { id: new_id(), name: "Robin".into(), build: have.id.clone(), game: "same".into(), extras: false, pack: None, looks: false };
        let Answer::Update(update) = knock(&invite, &me, &[], 0).unwrap() else { panic!("let in with an old build") };
        let (got, size) = (AtomicU64::new(0), update.size(&have));
        let whole = update.fetch(&have, &old, &to, &got).unwrap();
        assert_eq!((whole.id, got.load(Relaxed), size), (Build::of(&new).unwrap().id, 700_015, 700_015));
        assert_eq!(fs::read_to_string(to.join("a.exe")).unwrap(), "a newer program");
        // Only looking says the same.
        assert!(matches!(knock(&invite, &Me { looks: true, build: "x".into(), ..me.clone() }, &[], 0), Ok(Answer::Update(_))));
        // Another DCUO, or another secret, and nobody comes in.
        let fresh = Me { build: Build::of(&new).unwrap().id, ..me };
        assert!(knock(&invite, &Me { game: "other".into(), ..fresh.clone() }, &[], 0).is_err_and(|why| why.to_string().contains("different version")));
        assert!(knock(&Invite { secret: new_secret(), ..invite }, &fresh, &[], 0).is_err_and(|why| why.to_string().contains("invite code")));
        [new, old, to].iter().for_each(|folder| fs::remove_dir_all(folder).unwrap());
    }

    #[test]
    fn the_crews_own_files_come_with_any_launcher() {
        let (build, pack, had, to) = (folder("pack-app", &[("a.exe", "it")]), folder("pack", &[("LIST.json", "new"), ("ours/move.anim", "jump"), ("ours/old.anim", "walk")]), folder("pack-had", &[("LIST.json", "old"), ("ours/old.anim", "walk")]), folder("pack-to", &[]));
        let whole = Build::of(&pack).unwrap();
        let (_host, invite, _) = host_with(Echo { port: 41_851, menu: 41_852, ..Echo::default() }, &build, Some(Pack { at: 50, build: whole.clone(), folder: pack.clone() }));
        let me = Me { id: new_id(), name: "Robin".into(), build: Build::of(&build).unwrap().id, game: "same".into(), extras: false, pack: Some(0), looks: false };
        let Answer::Pack(update) = knock(&invite, &me, &[], 0).unwrap() else { panic!("let in without the crew's files") };
        let (have, got) = (Build::of(&had).unwrap(), AtomicU64::new(0));
        assert_eq!(update.fetch(&have, &had, &to, &got).unwrap().id, whole.id);
        // Only what is new travels.
        assert_eq!((got.load(Relaxed), fs::read_to_string(to.join("ours/move.anim")).unwrap()), (7, "jump".into()));
        // A newer one is not the host's: its moves could be others than the ones the host's server asks for.
        assert!(matches!(knock(&invite, &Me { id: new_id(), pack: Some(51), ..me.clone() }, &[], 0), Ok(Answer::Pack(_))));
        // Whoever has the same one, couldn't get it, or has a launcher that can't, just comes in.
        for pack in [Some(50), Some(u64::MAX), None] {
            let Answer::In(session) = knock(&invite, &Me { id: new_id(), pack, ..me.clone() }, &[41_851], 41_852).unwrap() else { panic!("{pack:?} isn't let in") };
            drop(session);
            std::thread::sleep(Duration::from_millis(600));
        }
        [build, pack, had, to].iter().for_each(|folder| fs::remove_dir_all(folder).unwrap());
    }

    #[test]
    fn everything_goes_there_and_back() {
        let build = folder("play", &[("a.exe", "it")]);
        let (host, invite, rooms) = host(Echo { port: 41_821, menu: 41_822, ..Echo::default() }, &build);
        let me = Me { id: new_id(), name: "Robin".into(), build: Build::of(&build).unwrap().id, game: "same".into(), extras: false, pack: None, looks: false };
        // Something else is at that port on the friend's computer: it says which one instead of staying silent.
        let other = UdpSocket::bind("127.0.0.2:41821").unwrap();
        let why = knock(&invite, &me, &[41_821], 41_822).err().expect("two at one address").to_string();
        assert!(why.contains("41821"), "{why}");
        drop(other);
        assert!(until(|| host.guests().is_empty() && rooms.rooms.lock().unwrap().is_empty()));

        let Answer::In(session) = knock(&invite, &me, &[41_821, 41_823], 41_822).unwrap() else { panic!("not let in") };
        assert_eq!((session.who, session.host.as_str(), session.address().as_str()), (2, "Host", "127.0.0.2"));
        assert!(host.guests()[0].inside && host.guests()[0].name == "Robin");
        // A second one doesn't fit, and the same one doesn't come twice.
        assert!(knock(&invite, &me, &[], 0).is_err_and(|why| why.to_string().contains("already")));
        assert!(knock(&invite, &Me { id: new_id(), ..me }, &[], 0).is_err_and(|why| why.to_string().contains("full")));
        // Two connections of a game to its server, each with its own answers.
        let games = [(); 2].map(|()| UdpSocket::bind("127.0.0.1:0").unwrap());
        for round in 0..40u32 {
            for (n, game) in games.iter().enumerate() {
                game.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                let said: Vec<u8> = (0..1100u32).map(|at| (at * (round + 1) + n as u32) as u8).collect();
                game.send_to(&said, "127.0.0.2:41821").unwrap();
                let mut got = [0; 4096];
                let (size, from) = game.recv_from(&mut got).unwrap();
                assert!(got[..size] == said && from.to_string() == "127.0.0.2:41821");
            }
        }
        // A port nobody may reach stays shut: nothing comes back.
        let game = UdpSocket::bind("127.0.0.1:0").unwrap();
        game.set_read_timeout(Some(Duration::from_millis(300))).unwrap();
        game.send_to(b"hello", "127.0.0.2:41823").unwrap();
        assert!(game.recv(&mut [0; 64]).is_err());
        assert!(until(|| session.ping().is_some() && host.guests()[0].ping.is_some()));
        // The menu.
        let menu = TcpStream::connect("127.0.0.2:41822").unwrap();
        menu.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        writeln!(&menu, "{{\"do\":\"state\"}}").unwrap();
        let mut line = String::new();
        BufReader::new(&menu).read_line(&mut line).unwrap();
        assert_eq!(line, "heard {\"do\":\"state\"}\n");
        // Whoever leaves is gone on both sides.
        drop(session);
        assert!(until(|| host.guests().is_empty() && rooms.rooms.lock().unwrap().is_empty()), "{:?}", host.news());
        fs::remove_dir_all(build).unwrap();
    }

    #[test]
    fn a_host_that_stops_ends_it() {
        let build = folder("stop", &[("a.exe", "it")]);
        let (host, invite, rooms) = host(Echo { port: 41_831, menu: 41_832, ..Echo::default() }, &build);
        let me = Me { id: new_id(), name: "Robin".into(), build: Build::of(&build).unwrap().id, game: "same".into(), extras: false, pack: None, looks: false };
        let Answer::In(session) = knock(&invite, &me, &[41_831], 41_832).unwrap() else { panic!("not let in") };
        drop(host);
        assert!(until(|| session.is_over()) && rooms.rooms.lock().unwrap().is_empty());
        assert!(knock(&invite, &me, &[], 0).is_err_and(|why| why.to_string().contains("isn't answering")));
        fs::remove_dir_all(build).unwrap();
    }

    #[test]
    fn nobody_waits_for_ever() {
        let (listener, secret) = (TcpListener::bind("127.0.0.1:0").unwrap(), new_secret());
        let at = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let (_reader, mut writer) = seal::answer(listener.accept().unwrap().0, &secret).unwrap();
            while writer.write(&crate::talk(&Talk::Ping(0))).is_ok() {
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        let (mut reader, _writer) = seal::call(TcpStream::connect(at).unwrap(), &secret).unwrap();
        assert!(heard(&mut reader, Instant::now(), Duration::from_millis(300)).is_err_and(|why| why.kind() == io::ErrorKind::TimedOut));
    }

    #[test]
    fn a_server_that_does_not_start_is_said() {
        let build = folder("fails", &[("a.exe", "it")]);
        let (host, invite, _) = host(Echo { port: 41_841, menu: 41_842, fails: true, ..Echo::default() }, &build);
        let me = Me { id: new_id(), name: "Robin".into(), build: Build::of(&build).unwrap().id, game: "same".into(), extras: false, pack: None, looks: false };
        assert!(knock(&invite, &me, &[], 0).is_err_and(|why| why.to_string().contains("couldn't start")));
        assert!(until(|| host.guests().is_empty()));
        fs::remove_dir_all(build).unwrap();
    }
}
