//! The protected connection. Both sides show that they know the invite's secret before anything else is said, make a key that
//! only this one connection has (X25519), and send everything sealed with it (ChaCha20-Poly1305), counted, so that nothing
//! can be read, changed, repeated or left out on the way. Knowing the code later does not open what was said before.
use crate::invite::Secret;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305, NONCE_LEN};
use ring::rand::SystemRandom;
use ring::{agreement, hkdf, hmac};
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

const HELLO: &[u8; 8] = b"DCRPDEV1";
const PUBLIC: usize = 32;
const PROOF: usize = 32;
/// Nothing that is sent is longer.
pub const LARGEST: usize = 1 << 18;
const SEAL: usize = 16;
/// How long the other side may take to say who it is.
const HANDSHAKE: Duration = Duration::from_secs(5);

fn wrong(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, why.to_owned())
}

fn proof(secret: &Secret, parts: &[&[u8]]) -> hmac::Tag {
    let mut context = hmac::Context::with_key(&hmac::Key::new(hmac::HMAC_SHA256, secret));
    parts.iter().for_each(|part| context.update(part));
    context.sign()
}

fn proven(secret: &Secret, parts: &[&[u8]], tag: &[u8]) -> bool {
    hmac::verify(&hmac::Key::new(hmac::HMAC_SHA256, secret), &parts.concat(), tag).is_ok()
}

struct Mine(agreement::EphemeralPrivateKey, [u8; PUBLIC]);

fn mine() -> io::Result<Mine> {
    let broken = |_| io::Error::other("no key can be made");
    let private = agreement::EphemeralPrivateKey::generate(&agreement::X25519, &SystemRandom::new()).map_err(broken)?;
    let public = private.compute_public_key().map_err(broken)?.as_ref().try_into().map_err(|_| io::Error::other("no key can be made"))?;
    Ok(Mine(private, public))
}

/// The two keys: what the caller seals with, and what the host does.
fn keys(secret: &Secret, private: agreement::EphemeralPrivateKey, other: &[u8], said: &[u8], calls: bool) -> io::Result<([LessSafeKey; 2], Pair)> {
    let shared = agreement::agree_ephemeral(private, &agreement::UnparsedPublicKey::new(&agreement::X25519, other), <[u8]>::to_vec).map_err(|_| wrong("the other side's key is no key"))?;
    let all = hkdf::Salt::new(hkdf::HKDF_SHA256, secret).extract(&shared);
    let key = |whose: &[u8]| -> io::Result<LessSafeKey> {
        let key = UnboundKey::from(all.expand(&[whose, said], &CHACHA20_POLY1305).map_err(|_| io::Error::other("no key can be made"))?);
        Ok(LessSafeKey::new(key))
    };
    let mut name = [0; 32];
    all.expand(&[b"fast name", said], hkdf::HKDF_SHA256).and_then(|name_| name_.fill(&mut name)).map_err(|_| io::Error::other("no key can be made"))?;
    let (caller, host) = (key(b"fast caller")?, key(b"fast host")?);
    let (seals, opens) = if calls { (caller, host) } else { (host, caller) };
    Ok(([key(b"caller")?, key(b"host")?], Pair { id: std::array::from_fn(|n| name[n]), seals, opens }))
}

/// Keys of their own for what goes beside the connection (`fast`), and by which name it is known there.
pub struct Pair {
    pub id: [u8; 8],
    seals: LessSafeKey,
    opens: LessSafeKey,
}

impl Pair {
    fn nonce(count: u64) -> Nonce {
        let mut nonce = [0; NONCE_LEN];
        nonce[NONCE_LEN - 8..].copy_from_slice(&count.to_be_bytes());
        Nonce::assume_unique_for_key(nonce)
    }

    /// Every `count` only once.
    pub fn seal(&self, count: u64, data: &mut Vec<u8>) -> Option<()> {
        self.seals.seal_in_place_append_tag(Self::nonce(count), Aad::from(self.id), data).ok()
    }

    pub fn open<'a>(&self, count: u64, data: &'a mut [u8]) -> Option<&'a [u8]> {
        self.opens.open_in_place(Self::nonce(count), Aad::from(self.id), data).ok().map(|plain| &*plain)
    }
}

pub struct Reader {
    /// What is needed for the short way beside this, once.
    pub fast: Option<Pair>,
    stream: TcpStream,
    key: LessSafeKey,
    count: u64,
}

pub struct Writer {
    stream: TcpStream,
    key: LessSafeKey,
    count: u64,
}

/// Every message has a number of its own, so no two are sealed alike.
fn nonce(count: &mut u64) -> io::Result<Nonce> {
    let mut nonce = [0; NONCE_LEN];
    nonce[NONCE_LEN - 8..].copy_from_slice(&count.to_be_bytes());
    *count = count.checked_add(1).ok_or_else(|| io::Error::other("too much was said"))?;
    Ok(Nonce::assume_unique_for_key(nonce))
}

fn halves(stream: TcpStream, ([caller, host], fast): ([LessSafeKey; 2], Pair), calls: bool) -> io::Result<(Reader, Writer)> {
    let (reads, writes) = if calls { (host, caller) } else { (caller, host) };
    Ok((Reader { fast: Some(fast), stream: stream.try_clone()?, key: reads, count: 0 }, Writer { stream, key: writes, count: 0 }))
}

fn prepared(stream: &TcpStream) -> io::Result<()> {
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(HANDSHAKE))?;
    stream.set_write_timeout(Some(HANDSHAKE))
}

/// The friend's side: calls the host.
pub fn call(mut stream: TcpStream, secret: &Secret) -> io::Result<(Reader, Writer)> {
    prepared(&stream)?;
    let Mine(private, public) = mine()?;
    let hello = [&HELLO[..], &public].concat();
    stream.write_all(&[&hello[..], proof(secret, &[b"caller", &hello]).as_ref()].concat())?;
    let mut answer = [0; PUBLIC + PROOF];
    stream.read_exact(&mut answer).map_err(|why| if why.kind() == io::ErrorKind::UnexpectedEof { wrong("The host doesn't know this invite code. Ask for the newest one.") } else { why })?;
    let (theirs, tag) = answer.split_at(PUBLIC);
    if !proven(secret, &[b"host", &hello, theirs], tag) {
        return Err(wrong("Whoever answered doesn't know the invite code."));
    }
    let keys = keys(secret, private, theirs, &[&hello, theirs].concat(), true)?;
    halves(stream, keys, true)
}

/// The host's side. Whoever doesn't know the secret is told nothing at all.
pub fn answer(mut stream: TcpStream, secret: &Secret) -> io::Result<(Reader, Writer)> {
    prepared(&stream)?;
    let mut said = [0; HELLO.len() + PUBLIC + PROOF];
    stream.read_exact(&mut said)?;
    let (hello, tag) = said.split_at(HELLO.len() + PUBLIC);
    if !hello.starts_with(HELLO) || !proven(secret, &[b"caller", hello], tag) {
        return Err(wrong("somebody without the invite code"));
    }
    let Mine(private, public) = mine()?;
    stream.write_all(&[&public[..], proof(secret, &[b"host", hello, &public]).as_ref()].concat())?;
    let keys = keys(secret, private, &hello[HELLO.len()..], &[hello, &public].concat(), false)?;
    halves(stream, keys, false)
}

impl Reader {
    /// Where the other side is.
    pub fn peer(&self) -> io::Result<std::net::SocketAddr> {
        self.stream.peer_addr()
    }

    /// How long to wait for the next message before the other side counts as gone.
    pub fn patience(&self, time: Duration) -> io::Result<()> {
        self.stream.set_read_timeout(Some(time))
    }

    pub fn read(&mut self) -> io::Result<Vec<u8>> {
        let mut size = [0; 4];
        self.stream.read_exact(&mut size)?;
        let long = u32::from_be_bytes(size) as usize;
        if !(SEAL..=LARGEST + SEAL).contains(&long) {
            return Err(wrong("something that can't be"));
        }
        let mut data = vec![0; long];
        self.stream.read_exact(&mut data)?;
        let plain = self.key.open_in_place(nonce(&mut self.count)?, Aad::from(size), &mut data).map_err(|_| wrong("something that was changed on the way"))?.len();
        data.truncate(plain);
        Ok(data)
    }

    pub fn close(&self) {
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
    }
}

impl Writer {
    pub fn write(&mut self, plain: &[u8]) -> io::Result<()> {
        if plain.len() > LARGEST {
            return Err(io::Error::other("too long"));
        }
        let size = ((plain.len() + SEAL) as u32).to_be_bytes();
        let mut data = plain.to_vec();
        self.key.seal_in_place_append_tag(nonce(&mut self.count)?, Aad::from(size), &mut data).map_err(|_| io::Error::other("can't be sealed"))?;
        self.stream.write_all(&[&size[..], &data].concat())
    }

    pub fn close(&self) {
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    const SECRET: Secret = [7; 16];

    fn both(caller: Secret, host: Secret) -> (io::Result<(Reader, Writer)>, io::Result<(Reader, Writer)>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = listener.local_addr().unwrap();
        let calling = std::thread::spawn(move || call(TcpStream::connect(at).unwrap(), &caller));
        let answered = answer(listener.accept().unwrap().0, &host);
        (calling.join().unwrap(), answered)
    }

    #[test]
    fn what_is_said_arrives() {
        let (Ok((mut heard, mut says)), Ok((mut host_heard, mut host_says))) = both(SECRET, SECRET) else { panic!("no connection") };
        for size in [0, 1, 1200, LARGEST] {
            let said: Vec<u8> = (0..size).map(|n| (n * 7) as u8).collect();
            says.write(&said).unwrap();
            host_says.write(&said).unwrap();
            assert!(host_heard.read().unwrap() == said && heard.read().unwrap() == said);
        }
        assert!(says.write(&vec![0; LARGEST + 1]).is_err());
    }

    #[test]
    fn nobody_comes_in_without_the_code() {
        let (caller, host) = both([8; 16], SECRET);
        assert!(caller.is_err() && host.is_err());
        // Something else altogether, such as a browser.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        stream.write_all(&[b"GET / HTTP/1.1\r\n".to_vec(), vec![b'x'; 100]].concat()).unwrap();
        assert!(answer(listener.accept().unwrap().0, &SECRET).is_err());
    }

    /// Between the two: passes on what is said and can change it. The hello and its answer go through as they are.
    fn tampered(change: impl Fn(Vec<u8>) -> Vec<Vec<u8>> + Send + 'static) -> io::Result<Vec<Vec<u8>>> {
        let (outside, inside) = (TcpListener::bind("127.0.0.1:0").unwrap(), TcpListener::bind("127.0.0.1:0").unwrap());
        let (out_at, in_at) = (outside.local_addr().unwrap(), inside.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut from, mut to) = (outside.accept().unwrap().0, TcpStream::connect(in_at).unwrap());
            let (mut hello, mut answer) = (vec![0; HELLO.len() + PUBLIC + PROOF], vec![0; PUBLIC + PROOF]);
            from.read_exact(&mut hello).unwrap();
            to.write_all(&hello).unwrap();
            to.read_exact(&mut answer).unwrap();
            from.write_all(&answer).unwrap();
            for _ in 0..2 {
                let mut size = [0; 4];
                from.read_exact(&mut size).unwrap();
                let mut data = vec![0; u32::from_be_bytes(size) as usize];
                from.read_exact(&mut data).unwrap();
                for data in change([&size[..], &data].concat()) {
                    let _ = to.write_all(&data);
                }
            }
        });
        let calling = std::thread::spawn(move || {
            let (_, mut says) = call(TcpStream::connect(out_at).unwrap(), &SECRET).unwrap();
            says.write(b"one").unwrap();
            says.write(b"two").unwrap();
            std::thread::sleep(Duration::from_millis(200));
        });
        let (mut heard, _) = answer(inside.accept().unwrap().0, &SECRET)?;
        let got = (0..2).map(|_| heard.read()).collect();
        calling.join().unwrap();
        got
    }

    #[test]
    fn nothing_can_be_changed_or_repeated_on_the_way() {
        assert_eq!(tampered(|data| vec![data]).unwrap(), [b"one".to_vec(), b"two".to_vec()]);
        assert!(tampered(|mut data| {
            *data.last_mut().unwrap() ^= 1;
            vec![data]
        }).is_err());
        assert!(tampered(|data| vec![data.clone(), data]).is_err(), "the same twice");
    }
}
