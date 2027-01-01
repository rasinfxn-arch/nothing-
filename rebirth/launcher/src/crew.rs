//! Hosting: the server of this PC's owner, one more for every friend, and the addresses friends can find this PC at.
use crate::server::{Running, Start};
use crate::settings::{folder, Settings};
use std::collections::HashMap;
use std::io;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use together::build::Build;
use together::host::{Host, Options, Pack, Rooms};
use together::invite::{is_address, Invite};
use together::Me;

/// So many friends at once. Every server takes some memory, and the people in the city see each other (server/src/peers.rs).
pub const MOST: usize = 7;
/// How long a friend's server may take to load.
const LOADS: Duration = Duration::from_secs(60);

/// The friends' servers.
pub struct Servers {
    exe: PathBuf,
    running: Mutex<HashMap<u8, Running>>,
}

/// Where the owner's own server listens. For checks beside another one: another address of this PC.
pub fn owner() -> Ipv4Addr {
    std::env::var("DCRP_OWNER").ok().and_then(|at| at.parse().ok()).filter(Ipv4Addr::is_loopback).unwrap_or(Ipv4Addr::LOCALHOST)
}

impl Rooms for Servers {
    fn open(&self, who: u8, me: &Me) -> Result<Ipv4Addr, String> {
        // The id was looked at before (`together::is_id`): it is only letters and numbers.
        let players = folder().ok_or("no folder for their heroes")?.join("crew").join(format!("{}.sqlite3", me.id));
        let at = together::room(who);
        let mut server = Running::start(Start { exe: &self.exe, who, at, players, extras: me.extras }, || {}).map_err(|why| why.to_string())?;
        let since = Instant::now();
        while !server.ready() {
            if let Some(why) = server.ended() {
                return Err(why);
            }
            if since.elapsed() > LOADS {
                return Err("it took too long".into());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        self.running.lock().map_err(|_| "broken")?.insert(who, server);
        Ok(at)
    }

    fn close(&self, who: u8) {
        let server = self.running.lock().ok().and_then(|mut running| running.remove(&who));
        // Waits until it has ended and its heroes are saved.
        drop(server);
    }
}

pub fn open(settings: &Settings, exe: &Path, mark: &str, build: &Build, home: &Path, pack: Option<Pack>, changed: impl Fn() + Send + Sync + 'static) -> io::Result<Host> {
    // For checks: only this PC itself can call.
    let listen = if std::env::var_os("DCRP_ONLY_HERE").is_some() { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
    let options = Options {
        listen: listen.into(), port: settings.port, secret: settings.secret, name: settings.name().into(), game: mark.into(), build: build.clone(), folder: home.into(), pack, most: MOST,
        ports: together::GAME_PORTS.to_vec(), menu: together::MENU_PORT,
    };
    Host::start(options, Arc::new(Servers { exe: exe.into(), running: Mutex::default() }), changed)
}

/// One of this PC's addresses, and the name of the network it is in.
#[derive(Clone, Debug, PartialEq)]
pub struct Address {
    pub network: String,
    pub number: String,
    /// There is a way out from there: the network at home, usually.
    pub main: bool,
}

/// The code for friends: every address of this PC, and the one from outside.
pub fn invite(settings: &Settings, addresses: &[Address]) -> String {
    let mut all: Vec<String> = addresses.iter().map(|address| address.number.clone()).collect();
    let outside = settings.outside.trim();
    if is_address(outside) && !all.iter().any(|address| address == outside) {
        all.push(outside.into());
    }
    if all.is_empty() {
        all.push("127.0.0.1".into());
    }
    all.truncate(8);
    Invite { secret: settings.secret, port: settings.port, addresses: all }.code()
}

/// Whether others can reach this PC at a number like that: not one that only means "me" or "I have none".
fn is_good(number: Ipv4Addr) -> bool {
    !number.is_loopback() && !number.is_link_local() && !number.is_unspecified() && !number.is_multicast()
}

/// What people call the network an address is in: the known private network apps have numbers of their own.
fn called(number: Ipv4Addr, adapter: &str, main: bool) -> String {
    match number.octets() {
        [26, ..] => "Radmin VPN".into(),
        [25, ..] => "Hamachi".into(),
        [100, 64..=127, ..] => "Tailscale".into(),
        _ if main && number.is_private() => "Home network".into(),
        _ => adapter.into(),
    }
}

/// The addresses of this PC in the networks it is in right now.
#[cfg(windows)]
pub fn addresses() -> Vec<Address> {
    use windows_sys::Win32::NetworkManagement::IpHelper::{GetAdaptersAddresses, GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST, IP_ADAPTER_ADDRESSES_LH};
    use windows_sys::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};
    const UP: i32 = 1;
    let mut size = 64 * 1024u32;
    // A list of structures that point at each other: it has to lie as they do.
    let mut room = vec![0u64; size as usize / 8];
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER | GAA_FLAG_INCLUDE_GATEWAYS;
    let mut out = Vec::new();
    unsafe {
        if GetAdaptersAddresses(u32::from(AF_INET), flags, std::ptr::null(), room.as_mut_ptr().cast(), &mut size) != 0 {
            return out;
        }
        let mut at: *const IP_ADAPTER_ADDRESSES_LH = room.as_ptr().cast();
        while !at.is_null() {
            let adapter = &*at;
            let mut name = Vec::new();
            while name.len() < 200 && !adapter.FriendlyName.is_null() && *adapter.FriendlyName.add(name.len()) != 0 {
                name.push(*adapter.FriendlyName.add(name.len()));
            }
            let mut one = adapter.FirstUnicastAddress;
            while !one.is_null() {
                let address = (*one).Address.lpSockaddr;
                if !address.is_null() && (*address).sa_family == AF_INET && adapter.OperStatus as i32 == UP {
                    let number = Ipv4Addr::from((*address.cast::<SOCKADDR_IN>()).sin_addr.S_un.S_addr.to_ne_bytes());
                    if is_good(number) {
                        let main = !adapter.FirstGatewayAddress.is_null();
                        out.push(Address { network: called(number, &String::from_utf16_lossy(&name), main), number: number.to_string(), main: main && number.is_private() });
                    }
                }
                one = (*one).Next;
            }
            at = adapter.Next;
        }
    }
    out.sort_by_key(|address| !address.main);
    out
}

#[cfg(not(windows))]
pub fn addresses() -> Vec<Address> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code_has_every_address() {
        let at = |number: &str| Address { network: "x".into(), number: number.into(), main: true };
        let settings = Settings { outside: " play.example.com ".into(), ..Settings::default() };
        let read = |code: &str| Invite::read(code).unwrap();
        let invite_ = read(&invite(&settings, &[at("192.168.1.5"), at("100.64.0.7")]));
        assert_eq!((invite_.addresses, invite_.secret, invite_.port), (vec!["192.168.1.5".to_owned(), "100.64.0.7".into(), "play.example.com".into()], settings.secret, 20780));
        // Nonsense from outside is left out, and there is always a code.
        assert_eq!(read(&invite(&Settings { outside: "my house".into(), ..settings }, &[])).addresses, ["127.0.0.1"]);
    }

    #[test]
    fn networks_have_names() {
        let name = |number: &str, main: bool| called(number.parse().unwrap(), "Ethernet 3", main);
        assert_eq!([name("192.168.1.5", true), name("26.1.2.3", true), name("100.101.0.1", false), name("172.16.0.2", false)], ["Home network", "Radmin VPN", "Tailscale", "Ethernet 3"]);
    }

    #[test]
    fn this_pc_knows_where_it_is() {
        let all = addresses();
        println!("addresses: {}", all.len());
        assert!(all.iter().all(|address| is_address(&address.number) && !address.number.starts_with("127.") && !address.number.starts_with("169.254.")));
    }
}
