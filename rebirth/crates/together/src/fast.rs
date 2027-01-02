//! The short way for the game's own packets. The protected connection is one long line: when a piece of it gets lost, as happens over the internet and a VPN
//! all the time, everything behind it waits until that came again, a fifth of a second and more, and then the others jump. The game doesn't need that, it
//! sends again itself what has to arrive. So its packets go as datagrams beside the line, over the same port, each together with the one before it: one that
//! is lost is there again with the next. Sealed like everything else, with keys only this connection has.
//!
//! Whether that way is open shows by itself: each side says all the time whether it hears the other. Until then, and where a firewall keeps it shut, or
//! with a launcher that doesn't know it, everything goes the long way as ever.
use crate::seal::Pair;
use std::collections::HashMap;
use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A sign of life goes out this often, and without one for so long the way counts as shut. In milliseconds.
const BEATS: u128 = 300;
const SHUT: u64 = 1600;
/// Longer packets may not fit through somewhere: those go the long way.
const LONGEST: usize = 1200;
/// So many packets back one may come late.
const WINDOW: u32 = 512;
const ID: usize = 8;
const HEARS: u8 = 1;

/// Which packets have come.
#[derive(Default)]
struct Seen {
    newest: u32,
    came: std::collections::HashSet<u32>,
}

impl Seen {
    /// Whether this one is new.
    fn is_new(&mut self, number: u32) -> bool {
        if number == 0 || number.saturating_add(WINDOW) <= self.newest || !self.came.insert(number) {
            return false;
        }
        self.newest = self.newest.max(number);
        if self.came.len() > 2 * WINDOW as usize {
            let newest = self.newest;
            self.came.retain(|one| one.saturating_add(WINDOW) > newest);
        }
        true
    }
}

type Takes = Box<dyn Fn(&[u8]) + Send + Sync>;

/// The short way of one connection.
pub(crate) struct Lane {
    socket: UdpSocket,
    pair: Pair,
    /// Where the other side is: the host learns it from what arrives.
    to: Mutex<Option<SocketAddr>>,
    counts: AtomicU64,
    /// The number of the last packet, and the packet.
    last: Mutex<(u32, Vec<u8>)>,
    seen: Mutex<(u64, Seen)>,
    began: Instant,
    /// When the other side was heard, and when it last said that it hears this one. 0: never.
    heard: AtomicU64,
    known: AtomicU64,
    takes: Mutex<Option<Arc<Takes>>>,
}

impl Lane {
    fn now(&self) -> u64 {
        self.began.elapsed().as_millis() as u64 + 1
    }

    fn lately(&self, when: &AtomicU64) -> bool {
        let when = when.load(Relaxed);
        when > 0 && self.now().saturating_sub(when) < SHUT
    }

    /// What is sent this way arrives.
    pub(crate) fn is_open(&self) -> bool {
        self.lately(&self.known)
    }

    fn sends(&self, number: u32, packets: [&[u8]; 2]) -> Option<()> {
        let to = (*self.to.lock().ok()?)?;
        let mut data = vec![if self.lately(&self.heard) { HEARS } else { 0 }];
        data.extend(number.to_be_bytes());
        for packet in packets {
            data.extend((packet.len() as u16).to_be_bytes());
            data.extend(packet);
        }
        let count = self.counts.fetch_add(1, Relaxed);
        self.pair.seal(count, &mut data)?;
        self.socket.send_to(&[&self.pair.id[..], &count.to_be_bytes(), &data].concat(), to).ok()?;
        Some(())
    }

    /// Takes a packet along. False: it has to go the long way.
    pub(crate) fn packet(&self, packet: &[u8]) -> bool {
        if packet.len() > LONGEST || !self.is_open() {
            return false;
        }
        let Ok(mut last) = self.last.lock() else { return false };
        let number = last.0 + 1;
        let before = std::mem::replace(&mut *last, (number, packet.to_vec()));
        let before = if before.1.len() + packet.len() <= LONGEST { before.1 } else { Vec::new() };
        self.sends(number, [packet, &before]).is_some()
    }

    fn beats(&self) {
        if let Ok(last) = self.last.lock() {
            self.sends(last.0, [&last.1, &[]]);
        }
    }

    fn hears(&self, from: SocketAddr, count: u64, sealed: &mut [u8]) -> Option<()> {
        let said = self.pair.open(count, sealed)?;
        let mut new = Vec::new();
        {
            let mut seen = self.seen.lock().ok()?;
            if count >= seen.0 {
                // Only the newest says where the other side is: nobody can send an old one from somewhere else.
                seen.0 = count + 1;
                *self.to.lock().ok()? = Some(from);
                if said.first()? & HEARS != 0 {
                    self.known.store(self.now(), Relaxed);
                }
            }
            self.heard.store(self.now(), Relaxed);
            let number = u32::from_be_bytes(said.get(1..5)?.try_into().ok()?);
            let mut at = 5;
            for number in [number, number.saturating_sub(1)] {
                let long = u16::from_be_bytes(said.get(at..at + 2)?.try_into().ok()?) as usize;
                let packet = said.get(at + 2..at + 2 + long)?;
                at += 2 + long;
                if long > 0 && seen.1.is_new(number) {
                    new.push(packet);
                }
            }
        }
        let takes = self.takes.lock().ok()?.clone()?;
        // The one before it first.
        new.iter().rev().for_each(|packet| takes(packet));
        Some(())
    }
}

/// All short ways over one port.
pub(crate) struct Lanes {
    socket: UdpSocket,
    all: Mutex<HashMap<[u8; ID], Arc<Lane>>>,
}

impl Lanes {
    /// `stop`: until then it listens.
    pub(crate) fn open(at: SocketAddr, stop: impl Fn() -> bool + Send + 'static) -> io::Result<Arc<Self>> {
        let socket = UdpSocket::bind(at)?;
        socket.set_read_timeout(Some(Duration::from_millis(100)))?;
        let lanes = Arc::new(Self { socket, all: Mutex::default() });
        let hears = lanes.clone();
        std::thread::spawn(move || {
            let (mut data, mut beat) = ([0; 4096], Instant::now());
            while !stop() {
                // (Windows says here that somebody else's port is shut. That's no reason to stop.)
                if let Ok((size, from)) = hears.socket.recv_from(&mut data) {
                    hears.hears(from, &mut data[..size]);
                }
                if beat.elapsed().as_millis() >= BEATS {
                    beat = Instant::now();
                    let all: Vec<Arc<Lane>> = hears.all.lock().map(|all| all.values().cloned().collect()).unwrap_or_default();
                    all.iter().for_each(|lane| lane.beats());
                }
            }
        });
        Ok(lanes)
    }

    fn hears(&self, from: SocketAddr, data: &mut [u8]) -> Option<()> {
        let (head, sealed) = data.split_at_mut_checked(ID + 8)?;
        let lane = self.all.lock().ok()?.get(&head[..ID]).cloned()?;
        lane.hears(from, u64::from_be_bytes(head[ID..].try_into().ok()?), sealed)
    }

    /// `to`: where the other side listens, if this one knows. `takes` gets every packet once.
    pub(crate) fn add(&self, pair: Pair, to: Option<SocketAddr>, takes: impl Fn(&[u8]) + Send + Sync + 'static) -> io::Result<Arc<Lane>> {
        let id = pair.id;
        let lane = Arc::new(Lane {
            socket: self.socket.try_clone()?, pair, to: Mutex::new(to), counts: AtomicU64::new(0), last: Mutex::default(), seen: Mutex::default(), began: Instant::now(), heard: AtomicU64::new(0), known: AtomicU64::new(0),
            takes: Mutex::new(Some(Arc::new(Box::new(takes)))),
        });
        if let Ok(mut all) = self.all.lock() {
            all.insert(id, lane.clone());
        }
        Ok(lane)
    }

    /// Lets go of one, and of everything it holds.
    pub(crate) fn ends(&self, lane: &Lane) {
        if let Ok(mut all) = self.all.lock() {
            all.remove(&lane.pair.id);
        }
        if let Ok(mut takes) = lane.takes.lock() {
            *takes = None;
        }
        lane.known.store(0, Relaxed);
    }

    #[cfg(test)]
    pub(crate) fn at(&self) -> SocketAddr {
        self.socket.local_addr().unwrap()
    }
}

/// For `stop`.
pub(crate) fn until(over: &Arc<AtomicBool>) -> impl Fn() -> bool + Send + 'static {
    let over = over.clone();
    move || over.load(Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seal;
    use std::net::{TcpListener, TcpStream};

    fn pairs() -> [Pair; 2] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = listener.local_addr().unwrap();
        let calling = std::thread::spawn(move || seal::call(TcpStream::connect(at).unwrap(), &[3; 16]).unwrap().0.fast.take().unwrap());
        let answered = seal::answer(listener.accept().unwrap().0, &[3; 16]).unwrap().0.fast.take().unwrap();
        [calling.join().unwrap(), answered]
    }

    /// A bad way between the two: every fifth datagram is lost, every seventh comes twice. All packets arrive, once, in both directions.
    #[test]
    fn what_gets_lost_comes_with_the_next() {
        let over = Arc::new(AtomicBool::new(false));
        let here: SocketAddr = "127.0.0.1:0".parse().unwrap();
        let (friend, host) = (Lanes::open(here, until(&over)).unwrap(), Lanes::open(here, until(&over)).unwrap());
        let way = UdpSocket::bind(here).unwrap();
        way.set_read_timeout(Some(Duration::from_millis(50))).unwrap();
        let (middle, ends, to) = (way.local_addr().unwrap(), over.clone(), host.at());
        std::thread::spawn(move || {
            let (mut data, mut friend, mut n) = ([0; 4096], None, 0);
            while !ends.load(Relaxed) {
                let Ok((size, from)) = way.recv_from(&mut data) else { continue };
                if from != to {
                    friend = Some(from);
                }
                let Some(to) = (if from == to { friend } else { Some(to) }) else { continue };
                n += 1;
                for _ in 0..if n % 5 == 0 { 0 } else if n % 7 == 0 { 2 } else { 1 } {
                    way.send_to(&data[..size], to).unwrap();
                }
            }
        });
        let [caller, answerer] = pairs();
        let got: [Arc<Mutex<Vec<Vec<u8>>>>; 2] = Default::default();
        let keeps = |n: usize| { let got = got[n].clone(); move |packet: &[u8]| got.lock().unwrap().push(packet.to_vec()) };
        let (calls, answers) = (friend.add(caller, Some(middle), keeps(0)).unwrap(), host.add(answerer, None, keeps(1)).unwrap());
        assert!(!calls.packet(b"too early") && !answers.packet(b"too early"));
        for _ in 0..200 {
            if calls.is_open() && answers.is_open() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let said: Vec<Vec<u8>> = (0..400u32).map(|n| [&n.to_be_bytes()[..], &vec![n as u8; n as usize]].concat()).collect();
        for packet in &said {
            assert!(calls.packet(packet) && answers.packet(packet));
            std::thread::sleep(Duration::from_micros(300));
        }
        std::thread::sleep(Duration::from_millis(900));
        for got in &got {
            let mut got = got.lock().unwrap().clone();
            let inorder = got.windows(2).filter(|two| two[0] < two[1]).count();
            got.sort();
            assert!(got == said, "{} of {}", got.len(), said.len());
            assert!(inorder > 380, "{inorder}");
        }
        assert!(!calls.packet(&[0; LONGEST + 1]), "the long way");
        // The other side is gone: the long way again.
        host.ends(&answers);
        std::thread::sleep(Duration::from_millis(SHUT + 200));
        assert!(!calls.packet(b"nobody hears this"));
        over.store(true, Relaxed);
    }

    #[test]
    fn nobody_else_gets_in() {
        let over = Arc::new(AtomicBool::new(false));
        let host = Lanes::open("127.0.0.1:0".parse().unwrap(), until(&over)).unwrap();
        let [caller, answerer] = pairs();
        let (id, [stranger, _]) = (answerer.id, pairs());
        let heard = Arc::new(Mutex::new(Vec::new()));
        let keeps = heard.clone();
        let lane = host.add(answerer, None, move |packet| keeps.lock().unwrap().push(packet.to_vec())).unwrap();
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let sealed = |pair: &Pair, count: u64, text: &[u8]| {
            let mut data = [&[HEARS][..], &7u32.to_be_bytes(), &(text.len() as u16).to_be_bytes(), text, &[0, 0]].concat();
            pair.seal(count, &mut data).unwrap();
            [&id[..], &count.to_be_bytes(), &data].concat()
        };
        for wrong in [vec![], vec![0; 9], id.to_vec(), vec![1; 300], sealed(&stranger, 0, b"let me in")] {
            socket.send_to(&wrong, host.at()).unwrap();
        }
        std::thread::sleep(Duration::from_millis(150));
        assert!(heard.lock().unwrap().is_empty() && !lane.is_open() && lane.to.lock().unwrap().is_none());
        // The right one gets in, and the same again does nothing.
        let right = sealed(&caller, 0, b"hello");
        (0..3).for_each(|_| drop(socket.send_to(&right, host.at())));
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(*heard.lock().unwrap(), [b"hello".to_vec()]);
        over.store(true, Relaxed);
    }

    #[test]
    fn each_packet_counts_once() {
        let mut seen = Seen::default();
        assert!(seen.is_new(5) && !seen.is_new(5) && seen.is_new(4) && !seen.is_new(0));
        assert!((6..5000).all(|n| seen.is_new(n)) && !seen.is_new(4000) && !seen.is_new(4990) && seen.came.len() <= 2 * WINDOW as usize + 1);
    }
}
