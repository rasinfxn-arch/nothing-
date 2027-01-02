//! Houses, cars, rooms and props with pictures on them, that others made and share (`tools/models.py` makes the file; who made what is in
//! `tools/models_list.py`). Here they are read; `shade.rs` draws them and `solid.rs` keeps heroes from walking through them.
use crate::solid::Solid;
use std::ops::Range;
use std::sync::OnceLock;

type Vector = [f32; 3];

/// A corner: place (cm), which way it looks and how open it is there, where on the picture, color. As `tools/models.py` writes it.
pub const CORNER: usize = 28;
/// Of a piece: its picture has holes, it is glass, it is inside of a house and only seen from near, its light is painted on.
pub const HOLES: u32 = 1;
pub const GLASS: u32 = 2;
pub const WITHIN: u32 = 4;
pub const BAKED: u32 = 8;

/// A piece of one surface: its picture, and how it feels (bumps, how rough, how much of a metal), both among all of the file.
pub struct Part {
    pub picture: Option<usize>,
    pub feels: Option<usize>,
    pub what: u32,
    pub first: u32,
    pub many: u32,
    pub rough: f32,
    pub metal: f32,
}

/// A lamp of a model: where, its color, how strong.
#[derive(Clone, Copy, Debug)]
pub struct Lamp {
    pub at: Vector,
    pub ink: Vector,
    pub strong: f32,
}

/// Its corners and their numbers: a part of the file, or made here (`wrecks`).
pub enum Data {
    File(Range<usize>),
    Own(Vec<u8>),
}

impl Data {
    fn bytes(&self) -> &[u8] {
        match self {
            Data::File(at) => bytes(at),
            Data::Own(all) => all,
        }
    }
}

pub struct Built {
    pub name: String,
    pub reach: f32,
    pub low: Vector,
    pub top: Vector,
    pub parts: Vec<Part>,
    corners: Data,
    numbers: Data,
    pub solid: Solid,
    pub lamps: Vec<Lamp>,
}

/// What is different about one of several that are the same.
#[derive(Clone, Copy, Debug)]
pub struct Coat {
    /// How far its wheels have turned.
    pub rolls: f32,
    /// Painted in this color, as light, and not in that it was made with.
    pub paint: Option<Vector>,
    /// How much of it is there, 0 to 1: nothing comes or goes all at once.
    pub there: f32,
}

impl Default for Coat {
    fn default() -> Self {
        Self { rolls: 0., paint: None, there: 1. }
    }
}

/// The wheels of those that drive: how far ahead the front and the rear ones turn, how large they are, and how far beside the middle they begin.
pub fn wheels(name: &str) -> Option<[f32; 4]> {
    Some(match name {
        "car-police" => [140., -125., 30., 60.], "car-sedan" => [143., -122., 30., 60.], "car-pickup" => [174., -127., 34.5, 55.], "car-taxi" => [178., -141., 35.5, 65.], "car-van" => [178., -136., 34.5, 67.],
        "car-suv" => [136., -131., 32., 58.], "car-sport" => [128., -135., 35.5, 60.], "car-fire" => [219., -304., 49., 76.], "bike" => [76., -72., 30., -1.],
        _ => return None,
    })
}

/// What paint those came in that can have another one, as the picture on them has it.
pub fn own_paint(name: &str) -> Option<Vector> {
    Some(match name { "car-sedan" => [0.40, 0.13, 0.17], "car-sport" => [0.86, 0.80, 0.02], "car-suv" => [0.91, 0.45, 0.02], "car-pickup" => [0.66, 0.64, 0.58], _ => return None })
}

/// Of every part of a model the triangles that are drawn: first number, and how many.
pub type Runs = std::sync::Arc<Vec<Vec<[u32; 2]>>>;

/// One of them as it stands in this picture: three rows that bring its corners before the camera, three that turn where they look, how bright.
pub struct Placed {
    /// Only these of its triangles, piece by piece: first number, and how many.
    pub only: Option<Runs>,
    /// How much it is cracked, 0 to 1.
    pub hurt: f32,
    pub coat: Coat,
    pub built: &'static Built,
    pub rows: [[f32; 4]; 3],
    pub turns: [[f32; 4]; 3],
    pub bright: f32,
    /// It stands in a room, where no sun comes.
    pub indoors: bool,
    pub away: f32,
}

struct File {
    bytes: Vec<u8>,
    pictures: Vec<Range<usize>>,
    all: Vec<Built>,
}

static FILE: OnceLock<File> = OnceLock::new();

/// Whether it was read already. The first question starts that; until then nothing of it is there.
pub fn ready() -> bool {
    static STARTS: std::sync::Once = std::sync::Once::new();
    STARTS.call_once(|| {
        let reads = || {
            let bytes = if cfg!(test) { Vec::new() } else { crate::scene::content().and_then(|content| std::fs::read(content.join("VFX").join("MODELS.BIN")).ok()).unwrap_or_default() };
            let (pictures, all) = read(&bytes).unwrap_or_default();
            crate::graphics::note(&format!("{} models of others are there, with {} pictures", all.len(), pictures.len()));
            let _ = FILE.set(File { bytes, pictures, all });
        };
        if cfg!(test) { reads() } else { std::thread::spawn(reads); }
    });
    FILE.get().is_some()
}

pub fn get(name: &str) -> Option<&'static Built> {
    FILE.get()?.all.iter().find(|one| one.name == name)
}

fn bytes(at: &Range<usize>) -> &'static [u8] {
    FILE.get().and_then(|file| file.bytes.get(at.clone())).unwrap_or_default()
}

/// One of the pictures, for the graphics card.
pub fn picture(n: usize) -> &'static [u8] {
    if n >= crate::wrecks::PICTURES {
        return crate::wrecks::picture(n - crate::wrecks::PICTURES);
    }
    FILE.get().and_then(|file| file.pictures.get(n)).map(bytes).unwrap_or_default()
}

impl Built {
    /// One that is put together here.
    pub fn of(name: &str, low: Vector, top: Vector, parts: Vec<Part>, corners: Vec<u8>, numbers: Vec<u8>) -> Self {
        let reach = (0..3).map(|n| low[n].abs().max(top[n].abs()).powi(2)).sum::<f32>().sqrt();
        Self { name: name.to_owned(), reach, low, top, parts, corners: Data::Own(corners), numbers: Data::Own(numbers), solid: Solid::new(Vec::new()), lamps: Vec::new() }
    }

    pub fn corners(&self) -> &[u8] {
        self.corners.bytes()
    }

    /// Which corners its triangles have, three numbers each.
    pub fn numbers(&self) -> &[u8] {
        self.numbers.bytes()
    }
}

/// The pictures, and the models.
pub fn read(file: &[u8]) -> Option<(Vec<Range<usize>>, Vec<Built>)> {
    let word = |at: usize| Some(u32::from_le_bytes(file.get(at..at + 4)?.try_into().ok()?));
    let number = |at: usize| word(at).map(f32::from_bits);
    let three = |at: usize| Some([number(at)?, number(at + 4)?, number(at + 8)?]);
    if file.get(..4)? != b"MDL2" {
        return None;
    }
    let (mut at, mut out) = (12, Vec::new());
    let pictures = (0..word(4)?).map(|_| {
        let long = word(at)? as usize;
        at += 4 + long;
        (at <= file.len()).then(|| at - long..at)
    }).collect::<Option<Vec<_>>>()?;
    let one_of = |n: u32| usize::try_from(n as i32).ok().filter(|n| *n < pictures.len());
    for _ in 0..word(8)? {
        let name = String::from_utf8_lossy(file.get(at..at + 32)?).trim_end_matches('\0').to_owned();
        let (reach, low, top) = (number(at + 32)?, three(at + 36)?, three(at + 48)?);
        let [parts, corners, numbers, solid, lamps] = [60, 64, 68, 72, 76].map(|n| word(at + n).unwrap_or(0) as usize);
        at += 80;
        let parts: Vec<Part> = (0..parts).map(|n| {
            let at = at + 28 * n;
            Some(Part { picture: one_of(word(at)?), feels: one_of(word(at + 4)?), what: word(at + 8)?, first: word(at + 12)?, many: word(at + 16)?, rough: number(at + 20)?, metal: number(at + 24)? })
        }).collect::<Option<_>>()?;
        at += 28 * parts.len();
        let places = at..at + CORNER * corners;
        let numbers = places.end..places.end + 4 * numbers;
        at = numbers.end;
        let triangles = file.get(at..at + 36 * solid)?.chunks_exact(36).map(|one| std::array::from_fn(|n| std::array::from_fn(|k| f32::from_le_bytes(one[12 * n + 4 * k..][..4].try_into().unwrap())))).collect();
        at += 36 * solid;
        let lamps = (0..lamps).map(|n| Some(Lamp { at: three(at + 28 * n)?, ink: three(at + 28 * n + 12)?, strong: number(at + 28 * n + 24)? })).collect::<Option<Vec<_>>>()?;
        at += 28 * lamps.len();
        if parts.iter().any(|part| (part.first + part.many) as usize > numbers.len() / 4) || file.get(numbers.clone())?.chunks_exact(4).any(|n| u32::from_le_bytes([n[0], n[1], n[2], n[3]]) as usize >= corners) {
            return None;
        }
        out.push(Built { name, reach, low, top, parts, corners: Data::File(places), numbers: Data::File(numbers), solid: Solid::new(triangles), lamps });
    }
    Some((pictures, out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_tool_writes_is_read_and_half_of_it_is_not() {
        let words = |file: &mut Vec<u8>, some: &[u32]| some.iter().for_each(|part| file.extend(part.to_le_bytes()));
        let parts = |file: &mut Vec<u8>, some: &[f32]| some.iter().for_each(|part| file.extend(part.to_le_bytes()));
        let mut file = b"MDL2\x01\0\0\0\x01\0\0\0".to_vec();
        file.extend([4u32.to_le_bytes(), [7; 4]].concat());
        file.extend([b"house-a".as_slice(), &[0; 25]].concat());
        parts(&mut file, &[10., 0., 0., 0., 10., 10., 0.]);
        words(&mut file, &[1, 3, 3, 1, 1]);
        words(&mut file, &[0, u32::MAX, WITHIN, 0, 3]);
        parts(&mut file, &[0.5, 0.]);
        file.extend([0; 3 * CORNER]);
        let numbers = file.len();
        words(&mut file, &[0, 1, 2]);
        parts(&mut file, &[0., 0., 0., 10., 0., 0., 0., 10., 0., 1., 2., 3., 1., 0.9, 0.8, 1.]);
        let (pictures, all) = read(&file).unwrap();
        let one = &all[0];
        assert!(all.len() == 1 && one.name == "house-a" && one.parts[0].picture == Some(0) && one.parts[0].feels.is_none() && one.top == [10., 10., 0.] && file[pictures[0].clone()] == [7; 4]);
        assert!(one.lamps[0].at == [1., 2., 3.] && one.parts[0].rough == 0.5 && one.parts[0].many == 3);
        assert!(read(&file[..file.len() - 1]).is_none() && read(b"no").is_none());
        // A corner that isn't there.
        file[numbers] = 3;
        assert!(read(&file).is_none());
    }
}
