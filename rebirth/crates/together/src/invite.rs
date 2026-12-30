//! The invite code: where the host is, and the secret that proves somebody was invited. Whoever has the code can come in, so
//! it is as good as a key; a new secret locks everybody out who has the old one.
use sha2::{Digest, Sha256};
use std::net::Ipv4Addr;

/// Letters nobody mistakes for one another.
pub const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const BEGINS: &str = "DCRP";
const VERSION: u8 = 1;
const CHECK: usize = 3;
pub type Secret = [u8; 16];

#[derive(Clone, Debug, PartialEq)]
pub struct Invite {
    pub secret: Secret,
    pub port: u16,
    /// Every address the host may be found at: at home, through a private network, from outside.
    pub addresses: Vec<String>,
}

pub fn new_secret() -> Secret {
    let mut secret = [0; 16];
    getrandom::fill(&mut secret).expect("the system has no source of randomness");
    secret
}

/// Whether this can be the name or the number of a computer.
pub fn is_address(address: &str) -> bool {
    (1..=80).contains(&address.len()) && !address.starts_with('-') && address.bytes().all(|byte| byte.is_ascii_alphanumeric() || b".-".contains(&byte))
}

fn check(data: &[u8]) -> [u8; CHECK] {
    let sum = Sha256::digest(data);
    [sum[0], sum[1], sum[2]]
}

impl Invite {
    pub fn code(&self) -> String {
        let mut data = vec![VERSION];
        data.extend(self.secret);
        data.extend(self.port.to_be_bytes());
        for address in self.addresses.iter().filter(|address| is_address(address)) {
            match address.parse::<Ipv4Addr>() {
                Ok(number) => {
                    data.push(0);
                    data.extend(number.octets());
                }
                Err(_) => {
                    data.push(address.len() as u8);
                    data.extend(address.bytes());
                }
            }
        }
        data.extend(check(&data));
        let (mut letters, mut rest, mut bits) = (String::new(), 0u32, 0);
        for byte in data {
            (rest, bits) = (rest << 8 | u32::from(byte), bits + 8);
            while bits >= 5 {
                bits -= 5;
                letters.push(LETTERS[(rest >> bits & 31) as usize] as char);
            }
            rest &= (1 << bits) - 1;
        }
        if bits > 0 {
            letters.push(LETTERS[(rest << (5 - bits) & 31) as usize] as char);
        }
        let groups: Vec<&str> = (0..letters.len()).step_by(6).map(|at| &letters[at..letters.len().min(at + 6)]).collect();
        format!("{BEGINS}-{}", groups.join("-"))
    }

    /// Reads a code however it was pasted. None: it isn't one, or a letter is missing or wrong.
    pub fn read(code: &str) -> Option<Self> {
        let plain: String = code.chars().filter(char::is_ascii_alphanumeric).map(|letter| letter.to_ascii_uppercase()).collect();
        let (mut data, mut rest, mut bits) = (Vec::new(), 0u32, 0);
        for letter in plain.strip_prefix(BEGINS)?.bytes() {
            let letter = match letter { b'O' => b'0', b'I' | b'L' => b'1', letter => letter };
            let value = LETTERS.iter().position(|one| *one == letter)? as u32;
            (rest, bits) = (rest << 5 | value, bits + 5);
            if bits >= 8 {
                bits -= 8;
                data.push((rest >> bits) as u8);
                rest &= (1 << bits) - 1;
            }
        }
        // What is left over of the last letter says nothing, so it has to be nothing.
        let (data, sum) = data.split_at_checked(data.len().checked_sub(CHECK)?)?;
        if rest != 0 || bits > 4 || sum != check(data) || *data.first()? != VERSION {
            return None;
        }
        let secret = data.get(1..17)?.try_into().ok()?;
        let port = u16::from_be_bytes(data.get(17..19)?.try_into().ok()?);
        let (mut addresses, mut rest) = (Vec::new(), &data[19..]);
        while let Some((kind, more)) = rest.split_first() {
            let size = if *kind == 0 { 4 } else { usize::from(*kind) };
            let (one, after) = more.split_at_checked(size)?;
            let address = if *kind == 0 { Ipv4Addr::new(one[0], one[1], one[2], one[3]).to_string() } else { String::from_utf8(one.to_vec()).ok()? };
            if !is_address(&address) {
                return None;
            }
            addresses.push(address);
            rest = after;
        }
        (!addresses.is_empty() && port > 0).then_some(Self { secret, port, addresses })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_goes_both_ways() {
        let invite = Invite { secret: new_secret(), port: 20780, addresses: vec!["192.168.1.20".into(), "26.1.2.3".into(), "my-pc.example.com".into()] };
        let code = invite.code();
        assert!(code.starts_with("DCRP-") && code.len() < 110, "{code}");
        assert_eq!(Invite::read(&code), Some(invite.clone()));
        // Pasted with a line break, in small letters, with words that mean the same.
        assert_eq!(Invite::read(&format!("  {}\n", code.to_lowercase().replace('-', " "))), Some(invite.clone()));
        assert_eq!(Invite::read(&code.replace('0', "O").replace('1', "l")), Some(invite));
    }

    #[test]
    fn a_wrong_code_is_none() {
        let code = Invite { secret: new_secret(), port: 1, addresses: vec!["10.0.0.1".into()] }.code();
        for at in 5..code.len() {
            let mut other = code.clone().into_bytes();
            if other[at] != b'-' {
                other[at] = if other[at] == b'7' { b'8' } else { b'7' };
                assert_eq!(Invite::read(&String::from_utf8(other).unwrap()), None, "letter {at}");
            }
        }
        for bad in ["", "DCRP", "DCRP-", "hello", &code[..code.len() - 2], &code[2..]] {
            assert_eq!(Invite::read(bad), None, "{bad}");
        }
        assert!(is_address("play.example.com") && !is_address("a b") && !is_address("-x") && !is_address("x\" -y"));
    }
}
