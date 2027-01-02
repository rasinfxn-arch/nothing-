//! What players put into the world, the houses and rooms one can go into, and the cars one can drive: a system of our own, next to DCUO's.
//! The server keeps where things are (`props.rs` there). Here is what each looks like (`KINDS`: made of boxes and round pieces, no files), how it is
//! drawn (`shown`, with `ps_built`), that heroes don't walk through it (`pushes`), how one puts it somewhere (`Edits`), and driving (`drives`).
use crate::inside::{self, read, PLACE, SPEED};
use crate::models::{self, Built, Placed, Coat};
use crate::shade::Camera;
use crate::sprites::Corner;
use crate::{follow, solid, things, walls};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

type Vector = [f32; 3];

/// Group, name, title, how it is made. Without that it is a model others made (`models.rs`). Else a piece is `sort material color x y z a b c`: `b` a box
/// with its sizes (x y are its middle, z its bottom), `c` a round one (a: radius, b: height), `w` a roof (its ridge along x), `r` a ramp (up along x),
/// `@` another kind turned by so many degrees. The front is at +x. `*` is the thing's own color; `-` before the sort: one can walk through it. In cm.
pub const KINDS: &[(&str, &str, &str, &str)] = &[
    ("Street", "bench", "Bench", ""),
    ("Street", "lamp", "Street Lamp", ""),
    ("Street", "lamp-arc", "Curved Lamp", ""),
    ("Street", "trash", "Trash Can", ""),
    ("Street", "trash-park", "Park Trash Can", ""),
    ("Street", "trash-round", "Metal Trash Can", ""),
    ("Street", "trashbag", "Trash Bag", ""),
    ("Street", "dumpster", "Dumpster", ""),
    ("Street", "hydrant", "Fire Hydrant", ""),
    ("Street", "hydrant-red", "Red Hydrant", ""),
    ("Street", "hydrant-yellow", "Yellow Hydrant", ""),
    ("Street", "cone", "Traffic Cone", ""),
    ("Street", "barrel", "Barrel", ""),
    ("Street", "barrier", "Concrete Barrier", ""),
    ("Street", "barrier-red", "Red Barrier", ""),
    ("Street", "barrier-metal", "Metal Barrier", ""),
    ("Street", "traffic-pole", "Traffic Light", ""),
    ("Street", "traffic-arm", "Large Traffic Light", ""),
    ("Street", "sign-street", "Street Sign", ""),
    ("Street", "sign-stop", "Stop Sign", ""),
    ("Street", "sign-warning", "Warning Sign", ""),
    ("Street", "sign-yield", "Yield Sign", ""),
    ("Street", "sign-park", "No Parking Sign", ""),
    ("Street", "fence", "Fence", ""),
    ("Street", "fence-broken", "Broken Fence", ""),
    ("Street", "box", "Box", ""),
    ("Street", "box-wide", "Wide Box", ""),
    ("Street", "box-open", "Open Box", ""),
    ("Street", "box-flat", "Cardboard", ""),
    ("Nature", "tree-wide", "Wide Tree", ""),
    ("Nature", "tree-tall", "Tall Tree", ""),
    ("Nature", "tree-small", "Small Tree", ""),
    ("Nature", "tree", "Pine", ""),
    ("Nature", "bush", "Bush", ""),
    ("Nature", "bush-low", "Low Bush", ""),
    ("Nature", "rock", "Rocks", ""),
    ("Furniture", "sofa", "Sofa", ""),
    ("Furniture", "armchair", "Armchair", ""),
    ("Furniture", "chair", "Chair", ""),
    ("Furniture", "waiting", "Blue Sofa", ""),
    ("Furniture", "table-small", "Small Table", ""),
    ("Furniture", "diner-set", "Diner Table", ""),
    ("Furniture", "desk", "Desk", ""),
    ("Furniture", "bookcase", "Bookcases", ""),
    ("Furniture", "dresser", "Dresser", ""),
    ("Furniture", "tv-stand", "Television", ""),
    ("Furniture", "floor-lamp", "Floor Lamp", ""),
    ("Furniture", "medbed", "Hospital Bed", ""),
    ("Furniture", "iv", "IV Stand", ""),
    ("Furniture", "machine", "Medical Machine", ""),
    ("Furniture", "cabinet", "Glass Cabinet", ""),
    ("Store and Base", "shelf-full", "Full Shelf", ""),
    ("Store and Base", "shelf", "Empty Shelf", ""),
    ("Store and Base", "shelf-wall", "Wall Shelf", ""),
    ("Store and Base", "cooler-full", "Full Cooler", ""),
    ("Store and Base", "cooler", "Empty Cooler", ""),
    ("Store and Base", "fridge-open", "Open Fridge", ""),
    ("Store and Base", "rack", "Storage Rack", ""),
    ("Store and Base", "register", "Cash Register", ""),
    ("Store and Base", "shirts", "Clothes Stand", ""),
    ("Store and Base", "computer", "Giant Computer", ""),
    ("Store and Base", "server", "Server Racks", ""),
    ("Store and Base", "vault", "Bank Vault", ""),
    ("Store and Base", "garage", "Workshop Corner", ""),
    ("Vehicles", "car-bat", "Batmobile", "b 0 0b0c0f 0 0 30 560 150 42;b 0 0d0e12 60 0 30 400 210 34;-b 0 08090b 235 0 34 150 190 22;-w 0 0b0c0f -20 0 72 270 130 46;-b 9 1a2a3a 42 0 74 100 104 26;-b 0 0b0c0f -205 -92 60 190 8 90;-b 0 0b0c0f -205 92 60 190 8 90;-b 0 08090b -262 -92 140 80 6 46;-b 0 08090b -262 92 140 80 6 46;-c 0 202226 -282 0 44 1 1;-b 10 ff7a20 -284 0 42 6 52 34;-b 10 bfe0ff 311 -66 42 3 40 6;-b 10 bfe0ff 311 66 42 3 40 6;-b 10 ff2010 -282 -66 52 3 34 6;-b 10 ff2010 -282 66 52 3 34 6;@wheel-big 185 -100 0 0;@wheel-big 185 100 0 0;@wheel-big -175 -100 0 0;@wheel-big -175 100 0 0"),
    ("Vehicles", "car-sport", "Sports Car", ""),
    ("Vehicles", "car-police", "Police Car", ""),
    ("Vehicles", "car-sedan", "Sedan", ""),
    ("Vehicles", "car-taxi", "Taxi", ""),
    ("Vehicles", "car-suv", "SUV", ""),
    ("Vehicles", "car-pickup", "Pickup Truck", ""),
    ("Vehicles", "car-van", "Van", ""),
    ("Vehicles", "car-fire", "Fire Truck", ""),
    ("Vehicles", "bike", "Motorcycle", ""),
    ("Houses", "house-big", "Large House", ""),
    ("Houses", "house-brick", "Brick House", ""),
    ("Houses", "house-single", "White House", ""),
    ("Houses", "house-porch", "Blue House", ""),
    ("Houses", "mart", "Store", ""),
    ("Houses", "lobby", "Lobby", ""),
    ("Houses", "gallery", "Hall", ""),
    ("Houses", "club", "Club", ""),
    ("Houses", "cafe", "Cafe", ""),
    ("Houses", "studio", "Studio", ""),
    ("Houses", "apartment", "Apartment", ""),
    ("Houses", "duplex", "Two-Floor Apartment", ""),
    ("Tools", "grapple", "Grappling Hook", ""),
    // Not to pick.
    ("", "wheel-big", "", "-o 13 101114 0 0 44 44 44 0"),
    ("", "marker", "", "-c 10 50e0ff 0 0 3 48 3;-c 10 50e0ff 0 0 190 10 12"),
    ("", "ring", "", "-c 10 ffd040 0 0 4 70 2"),
];

/// The colors of whatever has its own.
pub const INKS: [(&str, u32); 10] = [("Red", 0xb01818), ("Blue", 0x1c4fa8), ("Black", 0x16181c), ("White", 0xe8e8e4), ("Green", 0x1f7a3c), ("Yellow", 0xe0a818), ("Purple", 0x6a2aa0), ("Orange", 0xd0600f), ("Gray", 0x7a7f86), ("Pink", 0xe060a0)];

#[derive(Clone, Copy)]
struct Face {
    at: [Vector; 4],
    uv: [[f32; 2]; 4],
    looks: Vector,
    /// How each corner looks, of what is round.
    bends: Option<[Vector; 4]>,
    what: f32,
    ink: Vector,
}

#[derive(Default)]
struct Model {
    faces: Vec<Face>,
    /// What one can't walk through: middle and half its size on the ground, how it is turned, from where up to where.
    solid: Vec<([f32; 2], [f32; 2], f32, [f32; 2])>,
    reach: f32,
    /// What others made (`models.rs`): where in it, and how it is turned.
    parts: Vec<(&'static Built, Vector, f32)>,
}

/// All that is drawn: our own triangles, and what the graphics card has already.
#[derive(Default)]
pub struct Shown {
    pub corners: Vec<Corner>,
    pub placed: Vec<Placed>,
    /// Lamps of those models, as seen from the camera; how bright, and their colors.
    lamps: Vec<([f32; 4], [f32; 4])>,
    pub near: Lamps,
    day: f32,
}

/// The eight lamps that count: where each is, as seen from the camera, and how bright; and its color.
pub type Lamps = [([f32; 4], [f32; 4]); 8];

/// Those nearest to the hero. The last of them are faint, so that none comes or goes all at once.
fn nearest(mut all: Vec<([f32; 4], [f32; 4])>, from: Vector) -> Lamps {
    let away = |lamp: &([f32; 4], [f32; 4])| far([lamp.0[0], lamp.0[1], lamp.0[2]], from);
    all.sort_by(|a, b| away(a).total_cmp(&away(b)));
    let last = all.get(8).map_or(4000., away).clamp(300., 4000.);
    let mut out = Lamps::default();
    for (to, lamp) in out.iter_mut().zip(&all) {
        let much = ((last - away(lamp)) / (0.25 * last)).clamp(0., 1.);
        *to = ([lamp.0[0], lamp.0[1], lamp.0[2], lamp.0[3] * much], lamp.1);
    }
    out
}

fn ink_of(hex: u32) -> Vector {
    // The picture is as the eye sees it: only a little deeper, for the light comes on top.
    [16, 8, 0].map(|by| ((hex >> by & 255) as f32 / 255.).powf(1.15))
}

fn turned(v: Vector, (s, c): (f32, f32)) -> Vector {
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c, v[2]]
}

impl Model {
    fn quad(&mut self, at: [Vector; 4], looks: Vector, what: f32, ink: Vector) {
        let far = |a: Vector, b: Vector| (0..3).map(|n| (a[n] - b[n]).powi(2)).sum::<f32>().sqrt();
        let (wide, high) = (far(at[0], at[1]), far(at[1], at[2]));
        self.faces.push(Face { at, uv: [[0., 0.], [wide, 0.], [wide, high], [0., high]], looks, what, ink, bends: None });
    }

    fn block(&mut self, at: Vector, size: Vector, what: f32, ink: Vector) {
        let (a, b) = ([at[0] - size[0] / 2., at[1] - size[1] / 2., at[2]], [at[0] + size[0] / 2., at[1] + size[1] / 2., at[2] + size[2]]);
        self.quad([[b[0], a[1], a[2]], [b[0], b[1], a[2]], [b[0], b[1], b[2]], [b[0], a[1], b[2]]], [1., 0., 0.], what, ink);
        self.quad([[a[0], b[1], a[2]], [a[0], a[1], a[2]], [a[0], a[1], b[2]], [a[0], b[1], b[2]]], [-1., 0., 0.], what, ink);
        self.quad([[b[0], b[1], a[2]], [a[0], b[1], a[2]], [a[0], b[1], b[2]], [b[0], b[1], b[2]]], [0., 1., 0.], what, ink);
        self.quad([[a[0], a[1], a[2]], [b[0], a[1], a[2]], [b[0], a[1], b[2]], [a[0], a[1], b[2]]], [0., -1., 0.], what, ink);
        self.quad([[a[0], a[1], b[2]], [b[0], a[1], b[2]], [b[0], b[1], b[2]], [a[0], b[1], b[2]]], [0., 0., 1.], what, ink);
        self.quad([[a[0], b[1], a[2]], [b[0], b[1], a[2]], [b[0], a[1], a[2]], [a[0], a[1], a[2]]], [0., 0., -1.], what, ink);
    }

    fn round(&mut self, at: Vector, round: f32, high: f32, what: f32, ink: Vector, lies: bool) {
        const SIDES: usize = 14;
        let rim = |n: usize, up: f32| { let (s, c) = (n as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos(); if lies { [at[0] + c * round, at[1] + up, at[2] + s * round] } else { [at[0] + c * round, at[1] + s * round, at[2] + up] } };
        let (low, top) = if lies { (-high / 2., high / 2.) } else { (0., high) };
        for n in 0..SIDES {
            let (s, c) = ((n as f32 + 0.5) / SIDES as f32 * std::f32::consts::TAU).sin_cos();
            self.quad([rim(n, low), rim(n + 1, low), rim(n + 1, top), rim(n, top)], if lies { [c, 0., s] } else { [c, s, 0.] }, if lies { 1. } else { what }, ink);
        }
        for (up, sign) in [(top, 1.), (low, -1.)] {
            for n in (0..SIDES).step_by(2) {
                let middle = if lies { [at[0], at[1] + up, at[2]] } else { [at[0], at[1], at[2] + up] };
                self.quad([middle, rim(n, up), rim(n + 1, up), rim(n + 2, up)], if lies { [0., sign, 0.] } else { [0., 0., sign] }, what, ink);
                if lies {
                    // How far from its middle: tire or rim.
                    self.faces.last_mut().unwrap().uv = [[0., 0.], [1., 0.], [1., 1.], [1., 0.]].map(|uv: [f32; 2]| [uv[0].max(uv[1]), 0.]);
                }
            }
        }
    }

    fn takes(&mut self, other: &Model, at: Vector, turn: f32) {
        let way = turn.sin_cos();
        let to = |v: Vector| { let v = turned(v, way); [v[0] + at[0], v[1] + at[1], v[2] + at[2]] };
        self.faces.extend(other.faces.iter().map(|face| Face { at: face.at.map(to), looks: turned(face.looks, way), bends: face.bends.map(|bends| bends.map(|bend| turned(bend, way))), ..*face }));
        self.parts.extend(other.parts.iter().map(|(built, place, yaw)| (*built, to(*place), yaw + turn)));
        self.solid.extend(other.solid.iter().map(|(mid, half, yaw, up)| { let mid = to([mid[0], mid[1], 0.]); ([mid[0], mid[1]], *half, yaw + turn, [up[0] + at[2], up[1] + at[2]]) }));
    }

    fn reads(&mut self, text: &str, own: Vector) {
        for piece in text.split(';').filter(|piece| !piece.is_empty()) {
            let words: Vec<&str> = piece.split(' ').collect();
            let number = |n: usize| words.get(n).and_then(|word| word.parse::<f32>().ok()).unwrap_or(0.);
            if let Some(kind) = words[0].strip_prefix('@') {
                let other = made(kind, 0);
                self.takes(&other, [number(1), number(2), number(3)], number(4).to_radians());
                continue;
            }
            let (sort, walks) = (words[0].trim_start_matches('-'), words[0].starts_with('-'));
            let ink = u32::from_str_radix(words[2], 16).map_or(own, ink_of);
            let (at, size, what) = ([number(3), number(4), number(5)], [number(6), number(7), number(8)], number(1));
            let (a, b, top) = ([at[0] - size[0] / 2., at[1] - size[1] / 2.], [at[0] + size[0] / 2., at[1] + size[1] / 2.], at[2] + size[2]);
            match sort {
                "b" => self.block(at, size, what, ink),
                "c" | "o" => self.round(at, size[0], size[1], what, ink, sort == "o"),
                "w" => {
                    let (long, steep) = (size[1].hypot(2. * size[2]), size[2] / (size[1] / 2.));
                    for side in [1f32, -1.] {
                        let edge = at[1] + side * size[1] / 2.;
                        self.quad([[a[0], edge, at[2]], [b[0], edge, at[2]], [b[0], at[1], top], [a[0], at[1], top]], [0., side * 2. * size[2] / long, size[1] / long], what, ink);
                        let x = if side > 0. { b[0] } else { a[0] };
                        self.quad([[x, a[1], at[2]], [x, b[1], at[2]], [x, at[1], top], [x, at[1], top]], [side, 0., 0.], if what == 4. { 3. } else { what }, ink);
                    }
                    let _ = steep;
                }
                _ => {
                    let long = size[0].hypot(size[2]);
                    self.quad([[a[0], a[1], at[2]], [b[0], a[1], top], [b[0], b[1], top], [a[0], b[1], at[2]]], [-size[2] / long, 0., size[0] / long], what, ink);
                    self.quad([[b[0], a[1], at[2]], [b[0], b[1], at[2]], [b[0], b[1], top], [b[0], a[1], top]], [1., 0., 0.], what, ink);
                    for side in [1f32, -1.] {
                        let y = at[1] + side * size[1] / 2.;
                        self.quad([[a[0], y, at[2]], [b[0], y, at[2]], [b[0], y, top], [b[0], y, top]], [0., side, 0.], what, ink);
                    }
                }
            }
            if !walks && matches!(sort, "b" | "c") {
                let (half, high) = if sort == "c" { ([size[0]; 2], size[1]) } else { ([size[0] / 2., size[1] / 2.], size[2]) };
                self.solid.push(([at[0], at[1]], half, 0., [at[2], at[2] + high]));
            }
        }
    }
}

/// DCUO's own car (`tools/vehicles.py` makes them out of the game on this PC), with the color of each triangle. None: there are none here.
fn real(kind: &str, ink: Option<Vector>) -> Option<Vec<Face>> {
    static CARS: [std::sync::OnceLock<Option<Vec<u8>>>; 2] = [std::sync::OnceLock::new(), std::sync::OnceLock::new()];
    // The crew's own Batmobile comes before the game's.
    let file = |n: usize| CARS[n].get_or_init(|| {
        std::fs::read(content()?.join("VFX").join(["BATCAR.BIN", "CARS.BIN"][n])).ok()
    });
    (0..2).find_map(|n| read_car(file(n).as_ref()?, kind, ink))
}

fn read_car(mut file: &[u8], kind: &str, ink: Option<Vector>) -> Option<Vec<Face>> {
    loop {
        let (name, many) = (file.get(..16)?, u32::from_le_bytes(file.get(16..20)?.try_into().ok()?) as usize);
        let body = file.get(20..20 + many.checked_mul(40)?)?;
        file = &file[20 + 40 * many..];
        if name.split(|byte| *byte == 0).next() != Some(kind.as_bytes()) {
            continue;
        }
        let mut faces: Vec<Face> = body.chunks_exact(40).map(|one| {
            let number = |n: usize| f32::from_le_bytes([one[4 * n], one[4 * n + 1], one[4 * n + 2], one[4 * n + 3]]);
            let [a, b, c]: [Vector; 3] = std::array::from_fn(|n| std::array::from_fn(|k| number(3 * n + k)));
            let (u, v): (Vector, Vector) = (std::array::from_fn(|n| b[n] - a[n]), std::array::from_fn(|n| c[n] - a[n]));
            let looks = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            let own: Vector = std::array::from_fn(|n| (f32::from(one[36 + n]) / 255.).powf(1.15) * 0.85);
            Face { at: [a, b, c, c], uv: [[0.; 2]; 4], looks, what: 0., ink: ink.map_or(own, |ink| std::array::from_fn(|n| ink[n] * own[n] * 2.2)), bends: None }
        }).collect();
        // Which side of them is outside: that of most of them.
        let out: f32 = faces.iter().map(|face| dot(face.looks, [face.at[0][0], face.at[0][1], face.at[0][2] - 80.])).sum();
        for face in &mut faces {
            let long = dot(face.looks, face.looks).sqrt().max(1e-6) * out.signum();
            face.looks = face.looks.map(|part| part / long);
        }
        // Corners at the same place look the same way, where the edge isn't sharp.
        let place = |at: Vector| at.map(|part| (part * 4.).round() as i32);
        let mut around: HashMap<[i32; 3], Vec<Vector>> = HashMap::new();
        faces.iter().for_each(|face| face.at[..3].iter().for_each(|at| around.entry(place(*at)).or_default().push(face.looks)));
        for face in &mut faces {
            face.bends = Some(face.at.map(|at| {
                let sum = around[&place(at)].iter().filter(|other| dot(**other, face.looks) > 0.55).fold([0f32; 3], |sum, other| std::array::from_fn(|n| sum[n] + other[n]));
                let long = dot(sum, sum).sqrt();
                if long < 0.01 { face.looks } else { sum.map(|part| part / long) }
            }));
        }
        return Some(faces);
    }
}

fn make(kind: &str, ink: u8) -> Model {
    let mut model = Model::default();
    if let Some(built) = models::get(kind) {
        model = Model { parts: vec![(built, [0.; 3], 0.)], reach: built.reach, ..model };
        // What isn't solid by its own triangles (`solid.rs`): a car is a box, a tree its trunk.
        let (low, top) = (built.low, built.top);
        if is_ride(kind) || kind == "rock" {
            model.solid.push(([(low[0] + top[0]) / 2., (low[1] + top[1]) / 2.], [(top[0] - low[0]) * 0.46, (top[1] - low[1]) * 0.44], 0., [0., top[2]]));
        } else if kind.starts_with("tree") {
            model.solid.push(([0.; 2], [18.; 2], 0., [0., top[2]]));
        }
        return model;
    }
    if let Some(text) = kind.strip_prefix('=') {
        // The server's list says itself how it is made: streets, signs, walls.
        model.reads(text, [0.; 3]);
    } else if let Some(one) = KINDS.iter().find(|one| one.1 == kind && !one.3.is_empty()) {
        model.reads(one.3, ink_of(INKS[ink as usize % INKS.len()].1));
    } else {
        // Somebody with a newer build has it, or the models aren't on this PC.
        model.reads("b 5 9a7443 0 0 0 100 100 100", [0.; 3]);
    }
    if let Some(faces) = real(kind, (kind == "car-sport").then(|| ink_of(INKS[ink as usize % INKS.len()].1))) {
        model.faces = faces;
    }
    model.reach = model.faces.iter().flat_map(|face| face.at).map(|at| dot(at, at).sqrt()).chain(model.parts.iter().map(|(built, at, _)| dot(*at, *at).sqrt() + built.reach)).fold(1., f32::max);
    model
}

fn made(kind: &str, ink: u8) -> Arc<Model> {
    static MODELS: Mutex<Option<HashMap<(String, u8), Arc<Model>>>> = Mutex::new(None);
    let key = (kind.to_owned(), ink);
    if let Some(model) = MODELS.lock().ok().and_then(|models| models.as_ref()?.get(&key).cloned()) {
        return model;
    }
    let model = Arc::new(make(kind, ink));
    if let Ok(mut models) = MODELS.lock() {
        models.get_or_insert_default().insert(key, model.clone());
    }
    model
}

#[derive(Clone, Debug)]
struct Thing {
    who: u64,
    id: u64,
    kind: String,
    ink: u8,
    at: Vector,
    yaw: f32,
    size: f32,
    /// In which room of ours it stands. 0: outside.
    room: u32,
}

/// A place with a name, for the map, and maybe a sign that takes one somewhere: what it says, and where that is.
#[derive(Clone, Debug)]
struct Venue {
    name: String,
    at: Vector,
    /// How its home is called, if it is one.
    home: Option<String>,
    goes: Option<(String, Vector, f32)>,
}

/// An invisible door: where it is and which way one looks who comes out of it, where it takes one, and in which room that is and it is.
#[derive(Clone, Debug)]
struct Way {
    at: Vector,
    yaw: f32,
    to: Vector,
    turn: f32,
    says: String,
    home: Option<String>,
    room: u32,
    into: u32,
    /// The home is right behind it: one just walks in.
    stays: bool,
}

/// Somebody has that home as long as they play: whose it is, and whether they are in it.
#[derive(Clone, Debug)]
struct Home {
    name: String,
    who: u64,
    of: String,
    there: bool,
}

#[derive(Clone, Debug)]
struct Person {
    id: i64,
    at: Vector,
    stays: bool,
}

/// What is being put somewhere: a new thing, one that stood somewhere, or somebody.
#[derive(Clone, Debug)]
struct Carries {
    kind: String,
    ink: u8,
    yaw: f32,
    size: f32,
    from: Option<(u64, u64)>,
    person: Option<i64>,
}

#[derive(Clone, Debug)]
struct Ride {
    kind: String,
    ink: u8,
    at: Vector,
    yaw: f32,
    speed: f32,
    steer: f32,
    falls: f32,
    pitch: f32,
}

#[derive(Default)]
struct All {
    version: String,
    things: Vec<Thing>,
    /// What belongs to the city, the doors, the rooms (number, model, place, how it is turned, how large), and who has which home.
    fixed: Vec<Thing>,
    venues: Vec<Venue>,
    doors: Vec<Way>,
    rooms: Vec<(u32, String, Vector, f32, f32)>,
    homes: Vec<Home>,
    me: u64,
    /// In which room the hero is, when it came there, and for where `solid` knows what stands around.
    room: u32,
    came: u64,
    solid: Option<(Vector, u32, usize, u64)>,
    changes: u64,
    people: Vec<Person>,
    rides: Vec<(u64, String, u8, [f32; 4])>,
    edits: bool,
    carries: Option<Carries>,
    /// Where the hero looks, and what is nearest to that: a thing, or somebody.
    spot: Option<Vector>,
    picked: Option<usize>,
    meets: Option<i64>,
    ride: Option<Ride>,
    /// With whom the hero rides along, and since when nothing was heard of that car.
    with: Option<(u64, Option<u64>)>,
    /// Whether the own body is hidden, and those of the others that are: who, its number and where it is.
    hidden: bool,
    /// Where the hero waits while the free camera goes around.
    holds: Option<(Vector, f32)>,
    gone: Vec<(u64, (usize, usize))>,
    looked: u64,
    /// What the button does here, and what it was pressed for.
    offers: Option<(String, Does)>,
    wants: Option<Does>,
    /// The hero goes there at the next moment.
    goes: Option<(Vector, f32)>,
    out: Vec<Value>,
    told: u64,
}

#[derive(Clone, Debug)]
enum Does {
    Goes(Vector, f32),
    Rides(Thing),
    /// A tool, into the hand.
    Holds(Thing),
    With(u64),
    /// A new one right before the hero.
    Brings(String, u8),
    /// A home for sale becomes the hero's.
    Takes(String),
    GetsOut,
}

/// What one can have in the hand (`hook`).
const TOOL: &str = "grapple";

/// The doors inside the big house (`door-in` in `tools/models_list.py`), as that is built: where the hinge is, which way a shut one goes from there, and
/// which way it opens, in degrees.
const DOORS: [(Vector, f32, f32); 8] = [([-349.5, -62.9, 22.], -90., -95.), ([-363.5, -225., 22.], 180., 95.), ([-229., 136.9, 324.], 90., 95.), ([-762., 320., 324.], 0., -95.), ([70.5, 320., 324.], 0., -95.), ([-762., 685.8, 324.], 0., 95.), ([70.5, 685.8, 324.], 0., 95.), ([-349.5, 455.2, 22.], -90., -95.)];
/// Half as wide as such a door is.
const DOOR: f32 = 53.5;

/// The doors of a house as they are now. They open for whoever is near, and everybody sees the same: nobody has to be told.
fn doors(house: &Thing, heroes: &[Vector]) -> Vec<(Vector, f32)> {
    let way = house.yaw.sin_cos();
    DOORS.iter().map(|(hinge, shut, opens)| {
        let along = |turn: f32, much: f32| [hinge[0] + turn.cos() * much, hinge[1] + turn.sin() * much, hinge[2]];
        let middle = turned(along(shut.to_radians(), DOOR).map(|part| part * house.size), way);
        let near = heroes.iter().filter(|at| (at[2] - house.at[2] - middle[2]).abs() < 260.).map(|at| (at[0] - house.at[0] - middle[0]).hypot(at[1] - house.at[1] - middle[1])).fold(f32::MAX, f32::min);
        let open = ((330. - near) / 150.).clamp(0., 1.);
        let turn = (shut + opens * open * open * (3. - 2. * open)).to_radians();
        (along(turn, DOOR), turn)
    }).collect()
}

static ALL: Mutex<Option<All>> = Mutex::new(None);
static RIDES: AtomicBool = AtomicBool::new(false);
static EDITS: AtomicBool = AtomicBool::new(false);

fn with<T>(work: impl FnOnce(&mut All) -> T) -> Option<T> {
    ALL.lock().ok().map(|mut all| work(all.get_or_insert_default()))
}

fn cm(at: &Value) -> Option<Vector> {
    let at: Vec<f32> = at.as_array()?.iter().take(3).filter_map(Value::as_f64).map(|part| part as f32 * 100.).collect();
    at.try_into().ok()
}

fn meters(at: Vector) -> Vector {
    at.map(|part| part / 100.)
}

/// What the server says: all that stands here (only if that is new), who rides what, and who is here to be put somewhere.
pub fn told(state: &Value) {
    with(|all| {
        if let Some(scene) = state.get("scene") {
            all.version = scene["version"].as_str().unwrap_or_default().to_owned();
            all.things = scene["things"].as_array().into_iter().flatten().filter_map(|one| {
                let thing = &one[1];
                Some(Thing { who: one[0].as_u64()?, id: thing["id"].as_u64()?, kind: thing["kind"].as_str()?.to_owned(), ink: thing["ink"].as_u64().unwrap_or(0) as u8, at: cm(&thing["at"])?, yaw: thing["yaw"].as_f64()? as f32, size: thing["size"].as_f64()? as f32, room: 0 })
            }).collect();
            all.me = scene["me"].as_u64().unwrap_or(0);
            if scene["venues"].is_array() {
                all.knows(&scene["venues"]);
            }
            // In which room somebody put something.
            let rooms: Vec<u32> = all.things.iter().map(|thing| all.room_at(thing.at)).collect();
            all.things.iter_mut().zip(rooms).for_each(|(thing, room)| thing.room = room);
            all.things.extend(all.fixed.iter().cloned());
            all.changes += 1;
        }
        if let Some(homes) = state["homes"].as_array() {
            all.homes = homes.iter().filter_map(|one| Some(Home { name: one[0].as_str()?.to_owned(), who: one[1].as_u64()?, of: one[2].as_str()?.to_owned(), there: one[3].as_bool()? })).collect();
        }
        all.rides = state["rides"].as_array().into_iter().flatten().filter_map(|one| Some((one[0].as_u64()?, one[1].as_str()?.to_owned(), one[2].as_u64()? as u8, serde_json::from_value(one[3].clone()).ok()?))).collect();
        if let Some(people) = state.get("people") {
            all.people = people.as_array().into_iter().flatten().filter_map(|one| Some(Person { id: one[0].as_i64()?, at: cm(&one[3])?, stays: one[4].as_bool()? })).collect();
        }
    });
}

/// For checks (`snap`): `["begins", "crate", 0]`, `["key", "E"]`, `["press"]`, `["tool"]`, `["ends"]`.
pub fn plays(what: &Value) {
    match what[0].as_str() {
        Some("begins") => begins(what[1].as_str().map(|kind| (kind, what[2].as_u64().unwrap_or(0) as u8))),
        Some("key") => { key(what[1].as_str().and_then(|key| key.bytes().next()).unwrap_or(0)); }
        Some("press") => { press(); }
        Some("tool") => tool(),
        _ => ends(),
    }
}

/// What the server hears with the question how fast the hero is.
pub fn knows() -> (String, bool) {
    with(|all| (all.version.clone(), all.edits)).unwrap_or_default()
}

pub fn says() -> Vec<Value> {
    with(|all| std::mem::take(&mut all.out)).unwrap_or_default()
}

/// The places with a name, for the map. Of a home whose it is, if it is somebody's.
pub fn venues() -> Vec<(String, Vector, Option<Option<String>>)> {
    with(|all| all.venues.iter().filter(|venue| !venue.name.is_empty()).map(|venue| (venue.name.clone(), venue.at, venue.home.as_ref().map(|home| all.homes.iter().find(|one| one.name == *home).map(|one| one.of.clone())))).collect()).unwrap_or_default()
}

/// What stands at the doors near the hero: where, what it says, and whether that is good news.
pub fn labels() -> Vec<(Vector, String, bool)> {
    let Some(hero) = crate::ways::place() else { return Vec::new() };
    with(|all| all.doors.iter().filter(|door| door.room == all.room && all.opens(door) && far(door.at, hero) < if door.room == 0 { 2200. } else { 1500. }).map(|door| {
        let (text, good) = match door.home.as_ref().map(|name| all.homes.iter().find(|one| one.name == *name)) {
            Some(None) => (format!("{}\nFOR SALE", door.home.as_deref().unwrap_or_default()), true),
            Some(Some(home)) if home.who == all.me => ("Your Home".to_owned(), true),
            Some(Some(home)) => (format!("{}'s Home", home.of), false),
            None => (["Enter ", "Go into the ", "Go into an ", "Go into a ", "Go into ", "Go back to the ", "Go back to "].iter().find_map(|word| door.says.strip_prefix(word)).unwrap_or(if door.says.starts_with("Leave") { "Exit" } else { &door.says }).to_owned(), false),
        };
        ([door.at[0], door.at[1], door.at[2] + 235.], text, good)
    }).collect()).unwrap_or_default()
}

/// Whether anything of ours is to be drawn: that needs the depth of the game's picture, whatever else is set.
pub fn any() -> bool {
    crate::wrecks::any() || with(|all| !all.things.is_empty() || all.ride.is_some() || !all.rides.is_empty()).unwrap_or(false)
}

/// Where the nearest four players stand, as seen from the camera: each darkens our floors a little.
pub fn feet() -> [[f32; 4]; 4] {
    FEET.lock().map_or([[0.; 4]; 4], |feet| *feet)
}

static FEET: Mutex<[[f32; 4]; 4]> = Mutex::new([[0.; 4]; 4]);

pub fn rides() -> bool {
    RIDES.load(Relaxed)
}

pub fn edits() -> bool {
    EDITS.load(Relaxed)
}

pub fn carries() -> bool {
    with(|all| all.carries.is_some()).unwrap_or(false)
}

/// The player picked something in the menu to put somewhere. None: what is there already.
pub fn begins(what: Option<(&str, u8)>) {
    EDITS.store(true, Relaxed);
    with(|all| {
        all.edits = true;
        all.carries = what.map(|(kind, ink)| Carries { kind: kind.to_owned(), ink, yaw: 0., size: 1., from: None, person: None });
    });
}

pub fn ends() {
    EDITS.store(false, Relaxed);
    with(|all| (all.edits, all.carries, all.picked, all.meets) = (false, None, None, None));
}

/// What the hero holds goes away, or a new one stands right before it.
pub fn tool() {
    if crate::hook::held() {
        crate::hook::takes(false);
        with(|all| all.out.push(json!({"do": "scene-ride"})));
    } else {
        brings(TOOL, 0);
    }
}

/// A car comes to where the hero looks.
pub fn brings(kind: &str, ink: u8) {
    with(|all| all.wants = (all.ride.is_none() && all.with.is_none()).then(|| Does::Brings(kind.to_owned(), ink)));
}

/// The button for what is here, and what it does.
pub fn offers() -> Option<String> {
    with(|all| all.offers.as_ref().filter(|_| !all.edits).map(|one| one.0.clone())).flatten()
}

/// The player pressed it. True: the game must not hear of that.
pub fn press() -> bool {
    if edits() {
        return key(b'E');
    }
    with(|all| {
        all.wants = all.offers.as_ref().map(|one| one.1.clone());
        all.wants.is_some()
    }).unwrap_or(false)
}

/// How to put things somewhere, for the picture.
pub fn hint(pad: bool) -> Option<String> {
    with(|all| all.edits.then(|| match (&all.carries, all.picked.is_some() || all.meets.is_some(), pad) {
        (Some(_), _, false) => "E  Put It Here     R / T  Turn     + / -  Size     X  Stop".to_owned(),
        (Some(_), _, true) => "B / O  Put It Here     D-Pad  Turn and Size     Y / Triangle  Stop".to_owned(),
        (None, true, false) => format!("E  Pick Up     G  Remove     {}X  Done", if all.meets.is_some() { "R  Follow or Stay     " } else { "" }),
        (None, true, true) => format!("B / O  Pick Up     D-Pad Down  Remove     {}Y / Triangle  Done", if all.meets.is_some() { "D-Pad Right  Follow or Stay     " } else { "" }),
        (None, false, false) => "Look at something you placed     X  Done".to_owned(),
        (None, false, true) => "Look at something you placed     Y / Triangle  Done".to_owned(),
    })).flatten()
}

/// A key while things are put somewhere. True: it was for that.
pub fn key(key: u8) -> bool {
    if !edits() {
        return false;
    }
    let mut done = false;
    let used = with(|all| {
        let (spot, meets) = (all.spot, all.meets);
        if let Some(carries) = &mut all.carries {
            match key {
                b'R' => carries.yaw += 15f32.to_radians(),
                b'T' => carries.yaw -= 15f32.to_radians(),
                b'+' => carries.size = (carries.size * 1.1).min(8.),
                b'-' => carries.size = (carries.size / 1.1).max(0.2),
                b'X' => all.carries = None,
                b'E' => {
                    let Some(at) = spot else { return true };
                    let what = carries.clone();
                    all.out.push(match (what.person, what.from) {
                        (Some(who), _) => json!({"do": "spawn-edit", "who": who, "at": meters(at), "yaw": what.yaw, "follow": false}),
                        (_, from) => json!({"do": if from.is_some() { "scene-move" } else { "scene-put" }, "who": from.map_or(0, |from| from.0), "id": from.map_or(0, |from| from.1), "kind": what.kind, "ink": what.ink, "at": meters(at), "yaw": what.yaw, "size": what.size}),
                    });
                    // Of a new one there can be another right away.
                    if what.person.is_some() || what.from.is_some() {
                        all.carries = None;
                    }
                }
                _ => return false,
            }
            return true;
        }
        let thing = all.picked.and_then(|n| all.things.get(n)).cloned();
        match (key, thing, meets) {
            (b'X', ..) => done = true,
            (b'E', _, Some(who)) => all.carries = Some(Carries { kind: "marker".into(), ink: 0, yaw: 0., size: 1., from: None, person: Some(who) }),
            (b'E', Some(thing), _) => all.carries = Some(Carries { kind: thing.kind, ink: thing.ink, yaw: thing.yaw, size: thing.size, from: Some((thing.who, thing.id)), person: None }),
            (b'G', _, Some(who)) => all.out.push(json!({"do": "spawn-edit", "who": who, "gone": true})),
            (b'G', Some(thing), _) => all.out.push(json!({"do": "scene-gone", "who": thing.who, "id": thing.id})),
            (b'R', _, Some(who)) => {
                let stays = all.people.iter().find(|one| one.id == who).is_some_and(|one| one.stays);
                all.out.push(json!({"do": "spawn-edit", "who": who, "follow": stays}));
            }
            (b'E' | b'G' | b'R' | b'T', ..) => (),
            _ => return false,
        }
        true
    }).unwrap_or(false);
    if done {
        ends();
    }
    used
}

fn far(a: Vector, b: Vector) -> f32 {
    (0..3).map(|n| (a[n] - b[n]).powi(2)).sum::<f32>().sqrt()
}

/// Where somebody of that width is after what stands there pushed him out. `at`: the feet.
fn pushed(things: &[Thing], room: u32, mut at: Vector, wide: f32, high: f32) -> Vector {
    for thing in things.iter().filter(|thing| thing.room == room) {
        if (thing.at[0] - at[0]).hypot(thing.at[1] - at[1]) > 2600. * thing.size.max(1.) {
            continue;
        }
        let model = made(&thing.kind, thing.ink);
        for (mid, half, yaw, up) in &model.solid {
            let (low, top) = (thing.at[2] + up[0] * thing.size, thing.at[2] + up[1] * thing.size);
            // What is as low as a step is none, and under some things one fits through.
            if top < at[2] + 45. || low > at[2] + high {
                continue;
            }
            let mid = turned([mid[0] * thing.size, mid[1] * thing.size, 0.], thing.yaw.sin_cos());
            let (s, c) = (thing.yaw + yaw).sin_cos();
            let from = [at[0] - thing.at[0] - mid[0], at[1] - thing.at[1] - mid[1]];
            let (x, y) = (from[0] * c + from[1] * s, from[1] * c - from[0] * s);
            let (over_x, over_y) = (half[0] * thing.size + wide - x.abs(), half[1] * thing.size + wide - y.abs());
            if over_x <= 0. || over_y <= 0. {
                continue;
            }
            let (x, y) = if over_x < over_y { (over_x.copysign(x), 0.) } else { (0., over_y.copysign(y)) };
            (at[0], at[1]) = (at[0] + x * c - y * s, at[1] + x * s + y * c);
        }
    }
    at
}

/// Whether something of ours that holds stands within reach of a place: the map of the city knows nothing of it (`unstick`).
pub fn holds(at: Vector) -> bool {
    with(|all| pushed(&all.things, all.room, at, 150., 190.) != at).unwrap_or(false)
}

/// Once for every time the game moves the hero, after everything else did.
pub unsafe fn tick(way: usize, body: usize, seconds: f32, stick: [f32; 2]) {
    // Our own land is there from the first step on.
    walls::known();
    if !rides() {
        crate::land::holds(body);
    }
    let at: Vector = read(body, PLACE);
    let controller = read::<usize>(way, inside::CONTROLLER);
    let camera = if controller == 0 { 0 } else { read::<usize>(controller, inside::CAMERA) };
    let looks: Vector = if camera == 0 { [1., 0., 0.] } else { read(camera, inside::FORWARD) };
    with(|all| {
        if let Some((to, yaw)) = all.goes.take() {
            // Its floor has to be there before the hero is.
            all.settles(body, to);
            all.came = inside::now();
            things::place_at(body, to);
            put_still(body);
            things::faces(body, [yaw.cos(), yaw.sin()]);
            return;
        }
        match all.wants.take() {
            Some(Does::Goes(to, yaw)) => match &mut all.ride {
                Some(ride) => (ride.at, ride.yaw, ride.speed, ride.falls) = (to, yaw, 0., 0.),
                None => all.goes = Some((to, yaw)),
            },
            Some(Does::Takes(home)) => all.out.push(json!({"do": "scene-home", "home": home})),
            Some(Does::Rides(thing)) => {
                all.out.push(json!({"do": "scene-gone", "who": thing.who, "id": thing.id}));
                all.things.retain(|one| (one.who, one.id) != (thing.who, thing.id));
                all.ride = Some(Ride { kind: thing.kind, ink: thing.ink, at: thing.at, yaw: thing.yaw, speed: 0., steer: 0., falls: 0., pitch: 0. });
                RIDES.store(true, Relaxed);
            }
            Some(Does::Holds(thing)) => {
                all.out.push(json!({"do": "scene-gone", "who": thing.who, "id": thing.id}));
                all.things.retain(|one| (one.who, one.id) != (thing.who, thing.id));
                all.told = 0;
                crate::hook::takes(true);
            }
            Some(Does::Brings(kind, ink)) => {
                let flat = looks[0].hypot(looks[1]).max(0.05);
                let (ahead, aside) = ([looks[0] / flat, looks[1] / flat], if is_ride(&kind) { 520. } else { 170. });
                let to = [at[0] + ahead[0] * aside, at[1] + ahead[1] * aside, at[2] + 120.];
                let ground = walls::under(to, 1500.).unwrap_or(at[2]);
                // Across the way, so one sees it from the side.
                all.out.push(json!({"do": "scene-put", "kind": kind, "ink": ink, "at": meters([to[0], to[1], ground]), "yaw": ahead[1].atan2(ahead[0]) + std::f32::consts::FRAC_PI_2, "size": 1.}));
            }
            Some(Does::With(who)) => {
                all.with = Some((who, None));
                RIDES.store(true, Relaxed);
            }
            Some(Does::GetsOut) if all.with.is_some() => all.leaves(body, at),
            Some(Does::GetsOut) => {
                if let Some(ride) = all.ride.take() {
                    all.out.push(json!({"do": "scene-put", "kind": ride.kind, "ink": ride.ink, "at": meters(ride.at), "yaw": ride.yaw, "size": 1.}));
                    all.out.push(json!({"do": "scene-ride"}));
                    let (s, c) = ride.yaw.sin_cos();
                    things::aloft(body, false);
                    crate::view::follows(None);
                    all.goes = Some(([ride.at[0] + 210. * s, ride.at[1] - 210. * c, ride.at[2] + 20.], ride.yaw));
                }
                RIDES.store(false, Relaxed);
            }
            None => (),
        }
        all.settles(body, at);
        all.hides(body, at);
        // Whoever has a tool in the hand, here and elsewhere.
        let (own, now) = (crate::hook::held() && all.ride.is_none() && all.with.is_none(), inside::now());
        let holders: Vec<u64> = all.rides.iter().filter(|ride| ride.1 == TOOL).map(|ride| ride.0).chain(own.then_some(0)).collect();
        crate::webs::holders(&holders);
        if own && now > all.told + 4000 {
            all.told = now;
            all.out.push(json!({"do": "scene-ride", "kind": TOOL, "ink": 0, "how": [0., 0., 0., 0.]}));
        }
        if all.ride.is_some() || all.with.is_some() {
            crate::view::sits(all.rides.iter().filter_map(|ride| follow::place_of(ride.0)).map(|place| place.0).collect());
        }
        let free = crate::view::is_free();
        crate::view::moves(stick);
        if free && all.ride.is_none() && all.with.is_none() {
            // The hero stays as it is while the camera goes around.
            let (to, yaw) = *all.holds.get_or_insert_with(|| (at, read::<i32>(body, inside::YAW) as f32 / 65_536. * std::f32::consts::TAU));
            // (The game would turn it with its own camera.)
            things::faces(body, [yaw.cos(), yaw.sin()]);
            things::aloft(body, true);
            put_still(body);
            crate::land::stops(body, at);
            if far(at, to) > 0.5 && !things::shift(body, [to[0] - at[0], to[1] - at[1], to[2] - at[2]]) {
                things::place_at(body, to);
            }
            all.offers = None;
            return;
        }
        if all.holds.take().is_some() {
            things::aloft(body, false);
        }
        if let Some((who, silent)) = all.with {
            let now = inside::now();
            let car = all.rides.iter().any(|ride| ride.0 == who && is_ride(&ride.1)).then(|| follow::place_of(who)).flatten();
            let Some((to, yaw)) = car else {
                // Its driver got out, or left.
                let since = silent.unwrap_or(now);
                all.with = Some((who, Some(since)));
                if now > since + 1200 { all.leaves(body, at) }
                return;
            };
            all.with = Some((who, None));
            // Above the one who drives: two bodies at one place hold each other back.
            let to = [to[0], to[1], to[2] + 190.];
            crate::view::follows(Some(([to[0], to[1], to[2] - SEAT - 190.], yaw, far(at, to) / seconds.max(0.004))));
            sits(body, at, to, yaw);
            if now > all.told + 250 {
                all.told = now;
                all.out.push(json!({"do": "scene-ride", "kind": "with", "ink": 0, "how": [who as f32, 0., 0., 0.]}));
            }
            all.offers = Some(("Get Out".to_owned(), Does::GetsOut));
            return;
        }
        if let Some(mut ride) = all.ride.take() {
            drives(&mut ride, if free { [0.; 2] } else { stick }, seconds, &all.things, all.room);
            sits(body, at, [ride.at[0], ride.at[1], ride.at[2] + SEAT], ride.yaw);
            crate::view::follows(Some((ride.at, ride.yaw, ride.speed)));
            let now = inside::now();
            if now > all.told + 90 {
                all.told = now;
                all.out.push(json!({"do": "scene-ride", "kind": ride.kind, "ink": ride.ink, "how": [ride.steer, ride.speed, ride.pitch, 0.]}));
            }
            // A sign takes the car along; who stops before it can still get out.
            let sign = all.sign(ride.at).filter(|_| ride.speed.abs() > 150.);
            all.offers = sign.or_else(|| (ride.speed.abs() < 900.).then(|| ("Get Out".to_owned(), Does::GetsOut)));
            all.ride = Some(ride);
            return;
        }
        let to = pushed(&all.things, all.room, at, 32., 175.);
        if to != at && !things::shift(body, [to[0] - at[0], to[1] - at[1], 0.]) {
            things::place_at(body, to);
        }
        // What is here for the button.
        let car = all.things.iter().filter(|thing| thing.id != 0 && is_ride(&thing.kind) && far(thing.at, at) < 380.).min_by(|a, b| far(a.at, at).total_cmp(&far(b.at, at)));
        let taken = all.rides.iter().filter(|ride| is_ride(&ride.1)).find(|ride| {
            let seats = if ride.1 == "bike" { 1 } else { 3 };
            follow::place_of(ride.0).is_some_and(|(there, _)| far(there, at) < 480.) && all.rides.iter().filter(|one| one.1 == "with" && one.3[0] as u64 == ride.0).count() < seats
        });
        all.offers = taken.map(|ride| (format!("Ride in {}", title(&ride.1)), Does::With(ride.0))).or_else(|| car.map(|car| (format!("Drive {}", title(&car.kind)), Does::Rides(car.clone())))).or_else(|| all.tool(at)).or_else(|| all.door(at)).or_else(|| all.sign(at));
        // Who walks right into a door goes through it.
        let speed: Vector = read(body, SPEED);
        if !all.edits && inside::now() > all.came + 900 {
            let fast = speed[0].hypot(speed[1]);
            // Somebody's home is shut while they are out.
            if let Some(door) = all.doors.iter().find(|door| door.stays && far(door.at, at) < 130. && door.home.as_ref().is_some_and(|home| all.homes.iter().any(|one| one.name == *home) && !all.may(home))) {
                let (s, c) = door.yaw.sin_cos();
                things::place_at(body, [door.at[0] + c * 150., door.at[1] + s * 150., at[2]]);
                inside::put(body, SPEED, [0f32; 3]);
            }
            let through = all.doors.iter().find(|door| !door.stays && door.room == all.room && (door.at[0] - at[0]).hypot(door.at[1] - at[1]) < 95. && (door.at[2] - at[2]).abs() < 120. && -(speed[0] * door.yaw.cos() + speed[1] * door.yaw.sin()) > 0.6 * fast.max(80.) && all.opens(door) && door.home.as_ref().is_none_or(|home| all.may(home))).map(|door| (door.to, door.turn));
            if through.is_some() {
                all.goes = through;
            }
        }
        if all.edits {
            let eye = [at[0], at[1], at[2] + 110.];
            let flat = looks[0].hypot(looks[1]).max(0.05);
            // A place a few steps ahead: farther if the hero looks up, nearer if it looks down.
            let reach = (520. + 1500. * (looks[2] + 0.25)).clamp(200., 2200.);
            let to = [eye[0] + looks[0] / flat * reach, eye[1] + looks[1] / flat * reach, eye[2]];
            let to = walls::cast(eye, to, 0.).map_or(to, |hit| [hit.at[0] + hit.way[0] * 30., hit.at[1] + hit.way[1] * 30., eye[2]]);
            let spot = [to[0], to[1], walls::under(to, 1500.).unwrap_or(at[2])];
            all.spot = Some(spot);
            (all.picked, all.meets) = (None, None);
            if all.carries.is_none() {
                let near = |there: Vector| (there[0] - spot[0]).hypot(there[1] - spot[1]);
                let thing = (0..all.things.len()).filter(|n| all.things[*n].id != 0).min_by(|a, b| near(all.things[*a].at).total_cmp(&near(all.things[*b].at)));
                let person = all.people.iter().min_by(|a, b| near(a.at).total_cmp(&near(b.at)));
                let (thing, person) = (thing.filter(|n| near(all.things[*n].at) < 320.), person.filter(|one| near(one.at) < 320.));
                match (thing, person) {
                    (Some(n), Some(one)) if near(all.things[n].at) < near(one.at) => all.picked = Some(n),
                    (_, Some(one)) => all.meets = Some(one.id),
                    (thing, None) => all.picked = thing,
                }
            }
        }
    });
}

/// So high over the ground the hidden body of whoever rides is: nothing of the street is in its way there.
const SEAT: f32 = 60.;

/// Holds the body in the car, by the game's own move: the camera comes along only with that.
unsafe fn sits(body: usize, at: Vector, to: Vector, yaw: f32) {
    things::aloft(body, true);
    put_still(body);
    crate::land::stops(body, at);
    if far(at, to) > 2500. || !things::shift(body, [to[0] - at[0], to[1] - at[1], to[2] - at[2]]) || far(read(body, PLACE), to) > 60. || crate::land::strays(body, to) {
        things::place_at(body, to);
    }
    things::faces(body, [yaw.cos(), yaw.sin()]);
}

impl All {
    /// What the server's list says belongs to this city.
    fn knows(&mut self, venues: &Value) {
        (self.fixed, self.venues, self.doors, self.rooms) = Default::default();
        crate::land::knows(venues.as_array().into_iter().flatten().flat_map(|venue| {
            let high = (venue["at"][2].as_f64().unwrap_or(0.) + venue["feet"].as_f64().unwrap_or(0.)) as f32 * 100.;
            venue["land"].as_array().into_iter().flatten().filter_map(move |piece| Some((serde_json::from_value::<[f32; 4]>(piece.clone()).ok()?.map(|part| part * 100.), high)))
        }).collect());
        let turn = |at: &Value| at[3].as_f64().unwrap_or(0.).to_radians() as f32;
        for venue in venues.as_array().into_iter().flatten() {
            let (Some(at), Some(name), Some(kind)) = (cm(&venue["at"]), venue["name"].as_str(), venue["kind"].as_str()) else { continue };
            // `id` 0: it belongs to nobody, and nobody can take it away.
            let fixed = |kind: &str, at: Vector, yaw: f32, room: u32, size: &Value| Thing { who: 0, id: 0, kind: kind.to_owned(), ink: 0, at, yaw, size: size.as_f64().unwrap_or(1.) as f32, room };
            if !kind.is_empty() {
                self.fixed.push(fixed(kind, at, turn(&venue["at"]), 0, &venue["size"]));
            }
            let first = self.rooms.last().map_or(1, |room| room.0 + 1);
            for one in venue["rooms"].as_array().into_iter().flatten() {
                let (Some(kind), Some(at), Some(n)) = (one[0].as_str(), cm(&json!([one[1], one[2], one[3]])), one[5].as_u64()) else { continue };
                let room = first + n as u32;
                let yaw = one[4].as_f64().unwrap_or(0.).to_radians() as f32;
                // The first thing of each is the room itself.
                if self.rooms.last().is_none_or(|last| last.0 != room) {
                    self.rooms.push((room, kind.to_owned(), at, yaw, one[6].as_f64().unwrap_or(1.) as f32));
                }
                self.fixed.push(fixed(kind, at, yaw, room, &one[6]));
            }
            let ways = venue["ways"].as_array().map_or(&[][..], |ways| ways);
            for way in ways {
                let (Some(at), Some(to), Some(says)) = (cm(&way["at"]), cm(&way["to"]), way["says"].as_str()) else { continue };
                self.doors.push(Way { at, yaw: turn(&way["at"]), to, turn: turn(&way["to"]), says: says.to_owned(), home: way["home"].as_str().map(str::to_owned), room: way["room"].as_u64().map_or(0, |n| first + n as u32), into: way["into"].as_u64().map_or(0, |n| first + n as u32), stays: way["stays"] == true });
            }
            let goes = cm(&venue["goes"]).map(|to| (venue["says"].as_str().unwrap_or(name).to_owned(), to, turn(&venue["goes"])));
            if !name.is_empty() || goes.is_some() {
                self.venues.push(Venue { name: name.to_owned(), at, home: ways.first().and_then(|way| way["home"].as_str()).map(str::to_owned), goes });
            }
        }
    }

    /// In which of the rooms over the city that is.
    fn room_at(&self, at: Vector) -> u32 {
        self.rooms.iter().find(|(_, kind, from, yaw, size)| {
            // (None of them reaches farther than that.)
            far(at, *from) < 6000. && models::get(kind).is_some_and(|built| {
                let inner = turned(std::array::from_fn(|n| at[n] - from[n]), (-yaw).sin_cos()).map(|part| part / size);
                (0..3).all(|n| (built.low[n] - 60. ..built.top[n] + 60.).contains(&inner[n]))
            })
        }).map_or(0, |room| room.0)
    }

    /// Whether what is behind a door is on this PC: else one would fall down from there.
    fn opens(&self, door: &Way) -> bool {
        door.into == 0 || solid::works() && self.rooms.iter().find(|room| room.0 == door.into).is_some_and(|room| models::get(&room.1).is_some())
    }

    /// Into a home goes whose it is, and others as long as they are there.
    fn may(&self, home: &str) -> bool {
        self.homes.iter().any(|one| one.name == home && (one.who == self.me || one.there))
    }

    /// The door the hero stands before, and what it does.
    fn tool(&self, at: Vector) -> Option<(String, Does)> {
        let one = self.things.iter().filter(|thing| thing.kind == TOOL && thing.id != 0 && !crate::hook::held() && far(thing.at, at) < 230.).min_by(|a, b| far(a.at, at).total_cmp(&far(b.at, at)))?;
        Some(("Pick Up Grappling Hook".to_owned(), Does::Holds(one.clone())))
    }

    fn door(&self, at: Vector) -> Option<(String, Does)> {
        let door = self.doors.iter().filter(|door| door.room == self.room && (!door.stays || self.homes.iter().all(|one| Some(&one.name) != door.home.as_ref())) && (door.at[0] - at[0]).hypot(door.at[1] - at[1]) < 260. && (door.at[2] - at[2]).abs() < 200. && self.opens(door)).min_by(|a, b| far(a.at, at).total_cmp(&far(b.at, at)))?;
        let goes = Does::Goes(door.to, door.turn);
        let Some(name) = &door.home else { return Some((door.says.clone(), goes)) };
        match self.homes.iter().find(|one| one.name == *name) {
            None => Some((format!("Make {name} Your Home"), Does::Takes(name.clone()))),
            Some(home) if home.who == self.me => Some(("Enter Your Home".to_owned(), goes)),
            Some(home) if home.there => Some((format!("Visit {}", home.of), goes)),
            Some(_) => None,
        }
    }

    /// Where the hero is, or is about to be: in which room, and what stands around there is solid.
    unsafe fn settles(&mut self, body: usize, at: Vector) {
        // (Who only looks out of the room's wall for a moment is still in it.)
        let room = self.room_at(at);
        // Who gets out of a room through a gap, high over the city, comes out at the entrance of that building.
        if room == 0 && self.room != 0 && at[2] > HIGH {
            // (The rooms of a building follow each other, and the first of them has the way out.)
            if let Some(door) = self.doors.iter().filter(|door| door.room != 0 && door.into == 0 && door.room <= self.room).max_by_key(|door| door.room) {
                inside::put(body, SPEED, [0f32; 3]);
                self.goes = Some((door.to, door.turn));
            }
        }
        self.room = room;
        solid::mine(body, self.room != 0);
        let now = (at, self.room, self.things.len(), self.changes);
        if models::ready() && self.solid.is_none_or(|last| far(last.0, at) > 2500. || (last.1, last.2, last.3) != (now.1, now.2, now.3)) {
            self.solid = Some(now);
            solid::here(self.things.iter().filter(|thing| (thing.room == self.room || thing.room == 0) && far(thing.at, at) < 14_000.).flat_map(|thing| {
                let model = made(&thing.kind, thing.ink);
                let (at, yaw, size, room) = (thing.at, thing.yaw, thing.size, thing.room != 0);
                let shell = thing.kind.starts_with("house-") || thing.kind == "mart" || self.rooms.iter().any(|one| one.0 == thing.room && one.1 == thing.kind);
                model.parts.iter().filter(|part| !part.0.solid.is_empty()).map(|(built, place, turn)| {
                    let to = turned(place.map(|part| part * size), yaw.sin_cos());
                    solid::Stands { solid: solid::Held::Of(&built.solid), at: [at[0] + to[0], at[1] + to[1], at[2] + to[2]], yaw: yaw + turn, size, room, shell }
                }).collect::<Vec<_>>()
            }).collect());
        }
    }

    /// Where the sign next to there takes one. It counts on the bridge above it as well.
    fn sign(&self, at: Vector) -> Option<(String, Does)> {
        self.venues.iter().find_map(|venue| {
            let (says, to, yaw) = venue.goes.as_ref()?;
            ((venue.at[0] - at[0]).hypot(venue.at[1] - at[1]) < 1600. && (-400. ..4800.).contains(&(at[2] - venue.at[2]))).then(|| (says.clone(), Does::Goes(*to, *yaw)))
        })
    }

    /// Out of somebody else's car, beside it.
    unsafe fn leaves(&mut self, body: usize, at: Vector) {
        let yaw = self.with.take().and_then(|with| follow::place_of(with.0)).map_or(0., |place| place.1);
        let (s, c) = yaw.sin_cos();
        things::aloft(body, false);
        self.out.push(json!({"do": "scene-ride"}));
        crate::view::follows(None);
        self.goes = Some(([at[0] - 230. * s, at[1] + 230. * c, at[2] - SEAT - 190. + 30.], yaw));
        RIDES.store(false, Relaxed);
    }

    /// Whoever is in a car isn't seen, on every screen.
    unsafe fn hides(&mut self, body: usize, at: Vector) {
        let now = inside::now();
        let inside = self.ride.is_some() || self.with.is_some();
        if inside != self.hidden || now > self.looked + 400 {
            if inside || self.hidden {
                things::hides(body, inside);
            }
            self.hidden = inside;
        }
        if now <= self.looked + 400 {
            return;
        }
        self.looked = now;
        let here = things::numbered();
        let riding: Vec<u64> = self.rides.iter().map(|ride| ride.0).collect();
        self.gone.retain(|(who, one)| {
            let there = here.contains(one);
            if there && !riding.contains(who) {
                things::hides(one.1, false);
            }
            there && riding.contains(who)
        });
        for who in riding {
            let known = self.gone.iter().find(|one| one.0 == who).map(|one| one.1);
            let taken: Vec<usize> = self.gone.iter().map(|one| one.1.1).chain([body]).collect();
            let found = known.or_else(|| follow::place_of(who).filter(|place| far(place.0, at) < 20_000.).and_then(|place| follow::body_of(body, place.0, &taken)));
            if let Some(one) = found {
                things::hides(one.1, true);
                if known.is_none() {
                    self.gone.push((who, one));
                }
            }
        }
    }
}

unsafe fn put_still(body: usize) {
    inside::put(body, SPEED, [0f32; 3]);
}

/// The paint somebody picked for what can have one.
fn painted(kind: &str, ink: u8) -> Option<Vector> {
    models::own_paint(kind).filter(|_| ink != 0).map(|_| ink_of(INKS[ink as usize % INKS.len()].1))
}

/// How far the wheels of somebody's ride have turned: by as much as it went on since the last picture. 0 is the own one.
fn rolled(who: u64, at: Vector, yaw: f32, kind: &str) -> f32 {
    static ROLLS: Mutex<[Option<(Vector, f32)>; 16]> = Mutex::new([None; 16]);
    let Some([_, _, round, _]) = models::wheels(kind) else { return 0. };
    let Ok(mut all) = ROLLS.lock() else { return 0. };
    let one = &mut all[who as usize % 16];
    let (was, angle) = one.unwrap_or((at, 0.));
    let (s, c) = yaw.sin_cos();
    let went = (at[0] - was[0]) * c + (at[1] - was[1]) * s;
    let angle = if went.abs() < 500. { (angle + went / round) % std::f32::consts::TAU } else { angle };
    *one = Some((at, angle));
    angle
}

/// Where the wheels of what people drive near that place roll, and how fast.
pub fn wheels(hero: Vector) -> Vec<(Vector, f32)> {
    with(|all| {
        let own = all.ride.iter().map(|ride| (ride.kind.as_str(), ride.at, ride.yaw, ride.speed.abs()));
        let others = all.rides.iter().filter_map(|(who, kind, ..)| follow::place_of(*who).map(|(at, yaw)| (kind.as_str(), [at[0], at[1], at[2] - SEAT], yaw, 900.)));
        own.chain(others).filter(|one| far(one.1, hero) < 1600.).flat_map(|(kind, at, yaw, fast)| models::wheels(if kind == "car-bat" { "car-van" } else { kind }).into_iter().flat_map(move |wheels| crate::cars::under_wheels(wheels, at, yaw)).map(move |at| (at, fast))).collect()
    }).unwrap_or_default()
}

pub fn is_ride(kind: &str) -> bool {
    kind.starts_with("car-") || kind == "bike"
}

fn title(kind: &str) -> &'static str {
    KINDS.iter().find(|one| one.1 == kind).map_or("", |one| one.2)
}

/// How fast it gets, in cm a second, and how fast it gets there.
fn strong(kind: &str) -> (f32, f32) {
    match kind { "car-bat" => (6200., 2600.), "car-sport" => (5400., 2100.), "bike" => (5000., 2300.), "car-van" => (3300., 1100.), _ => (4600., 1700.) }
}

/// One step of the way: how the stick is held, over the real ground and along real walls.
fn rolls(ride: &mut Ride, [aside, ahead]: [f32; 2], seconds: f32) {
    let (fast, pulls) = strong(&ride.kind);
    let pull = if ahead.abs() < 0.1 { -ride.speed * 0.55 } else if ahead * ride.speed < 0. { ahead * pulls * 2.6 } else if ahead > 0. { ahead * pulls * (1. - (ride.speed / fast).clamp(0., 1.).powi(2)) } else { ahead * pulls * (1. + ride.speed / (fast * 0.3)).max(0.) };
    ride.speed += pull * seconds;
    if ahead.abs() < 0.1 && ride.speed.abs() < 25. {
        ride.speed = 0.;
    }
    // The faster, the less it steers; and it only turns while it rolls.
    let wants = if aside.abs() < 0.1 { 0. } else { aside };
    ride.steer += (wants - ride.steer) * (seconds * 9.).min(1.);
    let turn = ride.steer * (ride.speed / 700.).clamp(-1., 1.) * 1.9 / (1. + ride.speed.abs() / 4200.);
    ride.yaw += turn * seconds;
}

unsafe fn drives(ride: &mut Ride, stick: [f32; 2], seconds: f32, things: &[Thing], room: u32) {
    rolls(ride, stick, seconds);
    let (s, c) = ride.yaw.sin_cos();
    let by = [c * ride.speed * seconds, s * ride.speed * seconds, 0.];
    let (half, nose) = (95., if ride.speed < 0. { -170. } else { 170. });
    let middle = [ride.at[0], ride.at[1], ride.at[2] + 95.];
    let front = [middle[0] + by[0] + c * nose, middle[1] + by[1] + s * nose, middle[2]];
    // A wall before it: it stops there, or goes along it with what is left.
    let mut to = [ride.at[0] + by[0], ride.at[1] + by[1], ride.at[2]];
    if by[0] != 0. || by[1] != 0. {
        if let Some(hit) = walls::cast(middle, front, half * 0.55).filter(|hit| hit.way[2] < 0.6) {
            let into = (by[0] * hit.way[0] + by[1] * hit.way[1]).min(0.);
            to = [ride.at[0] + by[0] - into * hit.way[0], ride.at[1] + by[1] - into * hit.way[1], ride.at[2]];
            let long = by[0].hypot(by[1]).max(0.01);
            ride.speed *= (1. - 1.6 * (into / long).abs()).clamp(-0.15, 1.);
            if walls::cast(middle, [to[0], to[1], middle[2]], half * 0.5).is_some_and(|hit| hit.way[2] < 0.6) {
                to = ride.at;
            }
        }
    }
    let out = pushed(things, room, to, half, 150.);
    if far(out, to) > 1. {
        ride.speed *= 0.4f32.powf(seconds * 8.);
        to = out;
    }
    // The ground under its front and its back.
    let under = |along: f32| walls::under([to[0] + c * along, to[1] + s * along, to[2] + 60.], 900.);
    let floor = match (under(140.), under(-140.)) {
        (Some(front), Some(back)) if (front - back).abs() < 220. => { ride.pitch += (((front - back) / 280.).atan() - ride.pitch) * (seconds * 10.).min(1.); Some((front + back) / 2.) }
        (Some(one), None) | (None, Some(one)) => Some(one),
        (Some(front), Some(back)) => Some(front.max(back)),
        _ => None,
    };
    match floor {
        Some(floor) if to[2] <= floor + 12. && ride.falls <= 0. => {
            // Up a kerb it goes softly.
            to[2] += (floor - to[2]) * (seconds * 16.).min(1.);
            ride.falls = 0.;
        }
        Some(floor) => {
            ride.falls -= 2400. * seconds;
            to[2] = (to[2] + ride.falls * seconds).max(floor);
            if to[2] <= floor {
                ride.falls = 0.;
            }
        }
        // Nothing is known of the ground: it stays as high as it is.
        None => (),
    }
    ride.at = to;
}

/// All of it as the camera sees it, as triangles for the graphics card. What hides what is for the card to find out.
pub fn shown(camera: &Camera, day: f32) -> Shown {
    crate::snap::scene();
    if !models::ready() {
        return Shown::default();
    }
    let mut out = Shown { day, ..Shown::default() };
    let mut heroes = Vec::new();
    if let Ok(mut feet) = FEET.lock() {
        let mut all: Vec<Vector> = crate::ways::place().into_iter().chain(crate::peers::crew().iter().filter(|friend| friend.place.is_none()).map(|friend| friend.at)).collect();
        all.sort_by(|a, b| far(*a, camera.at).total_cmp(&far(*b, camera.at)));
        heroes.clone_from(&all);
        *feet = std::array::from_fn(|n| all.get(n).map_or([0.; 4], |at| [at[0] - camera.at[0], at[1] - camera.at[1], at[2] - camera.at[2], 1.]));
    }
    with(|all| {
        let mut some: Vec<(f32, &Thing, f32)> = all.things.iter().enumerate().filter(|(_, one)| one.room == all.room).filter(|(_, one)| all.carries.as_ref().and_then(|carries| carries.from) != Some((one.who, one.id)) || one.id == 0).map(|(n, one)| (far(one.at, camera.at), one, if all.picked == Some(n) { 1.7 } else { 1. })).collect();
        some.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (away, thing, bright) in some {
            draws(camera, thing.room != 0, &made(&thing.kind, thing.ink), thing.at, [thing.yaw, 0.], thing.size, bright, &mut out);
            if let Some(door) = (thing.kind == "house-big" && away < 6000.).then(|| models::get("door-in")).flatten() {
                let model = Model { parts: doors(thing, &heroes).into_iter().map(|(at, turn)| (door, at, turn)).collect(), reach: 1400., ..Model::default() };
                draws(camera, thing.room != 0, &model, thing.at, [thing.yaw, 0.], thing.size, bright, &mut out);
            }
            // So many triangles are enough for one picture: the nearest ones.
            if out.corners.len() > 3 * 90_000 {
                break;
            }
        }
        if all.room == 0 {
            crate::wrecks::shown(camera, &mut out.placed);
            // What drives through the streets by itself.
            for car in crate::cars::drive(camera, day) {
                let middle = [car.at[0] - camera.at[0], car.at[1] - camera.at[1], car.at[2] - camera.at[2]];
                places(camera, car.built, middle, car.axes, 1., 1., false, (dot(middle, middle).sqrt() - car.built.reach).max(0.), car.coat, &mut out);
                out.lamps.extend(car.shines.map(|(at, strong)| ([at[0] - camera.at[0], at[1] - camera.at[1], at[2] - camera.at[2], strong], [1., 0.90, 0.72, 0.])));
            }
        }
        for (who, kind, ink, how) in &all.rides {
            if let Some((at, yaw)) = follow::place_of(*who) {
                if is_ride(kind) {
                    wears(camera, all.room != 0, &made(kind, *ink), [at[0], at[1], at[2] - SEAT], [yaw, how[2]], 1., 1., Coat { rolls: rolled(*who, at, yaw, kind), paint: painted(kind, *ink), there: 1. }, &mut out);
                }
            }
        }
        if let Some(built) = models::get(TOOL) {
            for (at, axes) in crate::webs::held(camera) {
                let middle = [at[0] - camera.at[0], at[1] - camera.at[1], at[2] - camera.at[2]];
                if dot(middle, camera.ahead) > 0. {
                    places(camera, built, middle, axes, crate::webs::TOOL, 1., all.room != 0, dot(middle, middle).sqrt(), Coat::default(), &mut out);
                }
            }
        }
        if let Some(ride) = &all.ride {
            wears(camera, all.room != 0, &made(&ride.kind, ride.ink), ride.at, [ride.yaw, ride.pitch], 1., 1., Coat { rolls: rolled(0, ride.at, ride.yaw, &ride.kind), paint: painted(&ride.kind, ride.ink), there: 1. }, &mut out);
        }
        if let (Some(carries), Some(spot)) = (&all.carries, all.spot) {
            draws(camera, all.room != 0, &made(&carries.kind, carries.ink), spot, [carries.yaw, 0.], carries.size, 1.35, &mut out);
            draws(camera, all.room != 0, &made("ring", 0), spot, [0., 0.], 1., 1., &mut out);
        }
        if let Some(person) = all.meets.and_then(|who| all.people.iter().find(|one| one.id == who)) {
            draws(camera, all.room != 0, &made("marker", 0), person.at, [0., 0.], 1., 1., &mut out);
        }
    });
    // Around the hero, or around what one looks at.
    let from = crate::ways::place().map_or(camera.ahead.map(|part| 300. * part), |at| [at[0] - camera.at[0], at[1] - camera.at[1], at[2] - camera.at[2] + 120.]);
    let near = nearest(std::mem::take(&mut out.lamps), from);
    // What has a picture of its own goes behind the rest, each kind together.
    let (mut plain, mut more) = (Vec::with_capacity(out.corners.len()), vec![Vec::new(); GROUND]);
    for three in out.corners.chunks_exact(3) {
        picture_of(three[0].0[6]).map_or(&mut plain, |n| &mut more[n]).extend_from_slice(three);
    }
    more.iter().for_each(|some| plain.extend_from_slice(some));
    Shown { corners: plain, placed: out.placed, near, ..Shown::default() }
}

/// So many pictures of DCUO's own streets there are (`tools/ground.py`).
pub const GROUND: usize = 6;
/// Above this there are only rooms (`tools/interiors.py`).
const HIGH: f32 = 55_000.;

/// Which of them something is made of: lane (two ways), crossing, curb, slab, paving, lawn, wall, zebra (two ways).
pub fn picture_of(what: f32) -> Option<usize> {
    (what > 19.5).then(|| [0, 0, 0, 1, 2, 3, 4, 5, 1, 1].get((what - 19.5) as usize).copied()).flatten()
}

/// Those pictures, made on this computer out of its DCUO. Empty: there are none.
pub fn ground() -> Vec<Vec<u8>> {
    let Some(content) = content() else { return Vec::new() };
    let file = std::fs::read(content.join("VFX").join("GROUND.BIN")).unwrap_or_default();
    let (mut rest, mut out) = (&file[..], Vec::new());
    while let Some(size) = rest.get(16..20).map(|four| u32::from_le_bytes([four[0], four[1], four[2], four[3]]) as usize) {
        let Some(one) = rest.get(20..20 + size) else { break };
        out.push(one.to_vec());
        rest = &rest[20 + size..];
    }
    out
}

pub fn content() -> Option<std::path::PathBuf> {
    std::env::var_os("DCUO_CONTENT").map(std::path::PathBuf::from).or_else(|| Some(std::path::PathBuf::from(std::env::var_os("APPDATA")?).join("dcuo-rebirth").join("content")))
}

fn dot(a: Vector, b: Vector) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// A model for the graphics card: its middle as seen from the camera, and the ways it lies.
#[allow(clippy::too_many_arguments)]
fn places(camera: &Camera, built: &'static Built, middle: Vector, axes: [Vector; 3], size: f32, bright: f32, indoors: bool, away: f32, coat: Coat, out: &mut Shown) {
    let row = |way: Vector, lens: f32| [dot(axes[0], way) * size * lens, dot(axes[1], way) * size * lens, dot(axes[2], way) * size * lens, dot(middle, way) * lens];
    out.placed.push(Placed { only: None, hurt: 0., built, rows: [row(camera.right, camera.lens[0]), row(camera.up, camera.lens[1]), row(camera.ahead, 1.)], turns: std::array::from_fn(|n| [axes[0][n], axes[1][n], axes[2][n], 0.]), bright, indoors, away, coat });
}

#[allow(clippy::too_many_arguments)]
fn draws(camera: &Camera, indoors: bool, model: &Model, at: Vector, [yaw, pitch]: [f32; 2], size: f32, bright: f32, out: &mut Shown) {
    wears(camera, indoors, model, at, [yaw, pitch], size, bright, Coat::default(), out);
}

#[allow(clippy::too_many_arguments)]
fn wears(camera: &Camera, indoors: bool, model: &Model, at: Vector, [yaw, pitch]: [f32; 2], size: f32, bright: f32, coat: Coat, out: &mut Shown) {
    const NEAREST: f32 = 14.;
    let from = [at[0] - camera.at[0], at[1] - camera.at[1], at[2] - camera.at[2]];
    let (reach, away) = (model.reach * size, dot(from, from).sqrt());
    let deep = dot(from, camera.ahead);
    if away > 9000. + 30. * reach || deep < -reach || [(camera.right, camera.lens[0]), (camera.up, camera.lens[1])].iter().any(|(axis, lens)| dot(from, *axis).abs() * lens > deep.max(0.) + reach * (lens + 1.)) {
        return;
    }
    let (way, (ps, pc)) = (yaw.sin_cos(), pitch.sin_cos());
    let turn = |v: Vector| turned([v[0] * pc - v[2] * ps, v[1], v[0] * ps + v[2] * pc], way);
    for (built, place, more) in &model.parts {
        let to = turn(place.map(|part| part * size));
        let spun = (*more).sin_cos();
        let axis = |v: Vector| turn(turned(v, spun));
        let axes = [axis([1., 0., 0.]), axis([0., 1., 0.]), axis([0., 0., 1.])];
        let middle = [from[0] + to[0], from[1] + to[1], from[2] + to[2]];
        places(camera, built, middle, axes, size, bright, indoors, (away - built.reach * size).max(0.), coat, out);
        if away < 3500. + built.reach * size {
            // Lamps of the street only shine at night.
            let shines = if built.name.starts_with("lamp") { 1.3 * (1. - out.day) } else { 1. };
            out.lamps.extend(built.lamps.iter().filter(|_| shines > 0.05).map(|lamp| {
                let at: Vector = std::array::from_fn(|n| middle[n] + (0..3).map(|k| axes[k][n] * lamp.at[k]).sum::<f32>() * size);
                ([at[0], at[1], at[2], lamp.strong * shines], [lamp.ink[0], lamp.ink[1], lamp.ink[2], 0.])
            }));
        }
    }
    for face in &model.faces {
        let looks = turn(face.looks);
        let places = face.at.map(|v| { let v = turn(v.map(|part| part * size)); [v[0] + from[0], v[1] + from[1], v[2] + from[2]] });
        if dot(looks, places[0]) >= 0. {
            continue;
        }
        let seen = places.map(|place| [dot(place, camera.right) * camera.lens[0], dot(place, camera.up) * camera.lens[1], dot(place, camera.ahead)]);
        if [0, 1].iter().any(|n| seen.iter().all(|seen| seen[*n] > seen[2]) || seen.iter().all(|seen| seen[*n] < -seen[2])) || seen.iter().all(|seen| seen[2] < NEAREST) {
            continue;
        }
        // What reaches behind the camera is cut off right before it.
        let mut all: [([f32; 3], [f32; 2]); 8] = [([0.; 3], [0.; 2]); 8];
        let mut many = 0;
        for n in 0..4 {
            let (a, b) = ((seen[n], face.uv[n]), (seen[(n + 1) % 4], face.uv[(n + 1) % 4]));
            if a.0[2] >= NEAREST {
                all[many] = a;
                many += 1;
            }
            if (a.0[2] >= NEAREST) != (b.0[2] >= NEAREST) {
                let much = (NEAREST - a.0[2]) / (b.0[2] - a.0[2]);
                all[many] = (std::array::from_fn(|k| a.0[k] + (b.0[k] - a.0[k]) * much), std::array::from_fn(|k| a.1[k] + (b.1[k] - a.1[k]) * much));
                many += 1;
            }
        }
        let bends = face.bends.filter(|_| many == 4 && seen.iter().all(|seen| seen[2] >= NEAREST)).map(|bends| bends.map(turn));
        for n in 2..if bends.is_some() { 3 } else { many } {
            for (v, uv, looks) in [0, n - 1, n].map(|n| (all[n].0, all[n].1, bends.map_or(looks, |bends| bends[n]))) {
                out.corners.push(Corner([v[0], v[1], v[2], uv[0], uv[1], 0., face.what, if indoors { 1. } else { 0. }, face.ink[0] * bright, face.ink[1] * bright, face.ink[2] * bright, 0.98, looks[0], looks[1], looks[2], 0.]));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_car_of_the_game_is_read() {
        let mut file = b"car-bat\0\0\0\0\0\0\0\0\0".to_vec();
        file.extend(1u32.to_le_bytes());
        [0f32, 0., 90., 10., 0., 90., 0., 10., 90.].iter().for_each(|part| file.extend(part.to_le_bytes()));
        file.extend([255, 0, 0, 0]);
        let faces = read_car(&file, "car-bat", None).unwrap();
        assert!(faces.len() == 1 && faces[0].looks[2] > 0.99 && faces[0].ink[0] > 0.84);
        assert!(read_car(&file, "bike", None).is_none() && read_car(&file[..30], "car-bat", None).is_none());
    }

    #[test]
    fn everything_can_be_made() {
        for (n, one) in KINDS.iter().enumerate() {
            let model = make(one.1, 0);
            assert!(!model.faces.is_empty() && model.faces.iter().flat_map(|face| face.at).flatten().all(f32::is_finite), "{}", one.1);
            assert!(KINDS[..n].iter().all(|other| other.1 != one.1) && (one.0.is_empty() || !one.2.is_empty()), "{}", one.1);
        }
    }

    #[test]
    fn nobody_walks_through_what_stands_in_the_same_room() {
        let crate_ = Thing { who: 0, id: 0, kind: "box".into(), ink: 0, at: [0.; 3], yaw: std::f32::consts::FRAC_PI_2, size: 1., room: 3 };
        let walks = |room: u32| { let mut at = [0., 300., 0.]; for _ in 0..200 { at = pushed(std::slice::from_ref(&crate_), room, [at[0], at[1] - 4., 0.], 32., 175.); } at };
        assert!(walks(3)[1] > 80. && walks(0)[1] < -400.);
    }

    #[test]
    fn a_door_opens_for_whoever_comes_and_shuts_again() {
        let house = Thing { who: 0, id: 0, kind: "house-big".into(), ink: 0, at: [10_000., 500., 0.], yaw: 1.5708, size: 1.3, room: 0 };
        let shut = doors(&house, &[]);
        assert!(shut.iter().zip(DOORS).all(|(one, door)| (one.1 - door.1.to_radians()).abs() < 0.001) && (shut[3].0[0] + 708.5).abs() < 0.1);
        // Somebody right at the fourth door, upstairs; and under it.
        let at = plus_all(house.at, turned(shut[3].0.map(|part| part * 1.3), house.yaw.sin_cos()));
        let open = doors(&house, &[at]);
        assert!((open[3].1.to_degrees() + 95.).abs() < 0.1 && open[7].1 == shut[7].1);
        assert!(doors(&house, &[[at[0], at[1], at[2] - 400.]])[3].1 == shut[3].1);
    }

    fn plus_all(a: Vector, b: Vector) -> Vector {
        std::array::from_fn(|n| a[n] + b[n])
    }

    #[test]
    fn a_home_is_for_sale_until_somebody_has_it() {
        let mut all = All { me: 2, ..All::default() };
        all.knows(&json!([{"name": "1 Oak Street", "kind": "", "at": [1., 2., 0., 90.], "rooms": [["studio", 1., 2., 600., 0, 0]], "ways": [{"at": [1., 2., 0., 90.], "to": [1., 2., 600., 0], "says": "Enter 1 Oak Street", "home": "1 Oak Street", "into": 0}, {"at": [1., 1., 600., 0], "to": [1., 3.5, 0., 90.], "says": "Leave 1 Oak Street", "room": 0}]}]));
        assert!(all.rooms == [(1, "studio".to_owned(), [100., 200., 60_000.], 0., 1.)] && all.fixed.len() == 1 && all.fixed[0].room == 1 && (all.doors[0].room, all.doors[0].into, all.doors[1].room, all.doors[1].into) == (0, 1, 1, 0));
        // Its room isn't on this PC: nobody gets there.
        assert!(all.door([100., 250., 0.]).is_none());
        all.doors[0].into = 0;
        assert!(matches!(all.door([100., 250., 0.]), Some((_, Does::Takes(name))) if name == "1 Oak Street") && !all.may("1 Oak Street"));
        all.homes = vec![Home { name: "1 Oak Street".into(), who: 1, of: "Hero".into(), there: false }];
        assert!(all.door([100., 250., 0.]).is_none() && !all.may("1 Oak Street"));
        all.homes[0].there = true;
        assert!(all.may("1 Oak Street") && matches!(all.door([100., 250., 0.]), Some((_, Does::Goes(..)))));
        assert!(all.door([100., 600., 0.]).is_none());
    }

    #[test]
    fn a_car_gets_fast_stops_and_goes_back() {
        let mut ride = Ride { kind: "car-bat".into(), ink: 0, at: [0.; 3], yaw: 0., speed: 0., steer: 0., falls: 0., pitch: 0. };
        for _ in 0..300 { rolls(&mut ride, [0., 1.], 1. / 60.); }
        assert!(ride.speed > 4500. && ride.speed < 6300., "{}", ride.speed);
        for _ in 0..90 { rolls(&mut ride, [1., 0.], 1. / 60.); }
        assert!(ride.yaw > 0.5, "{}", ride.yaw);
        for _ in 0..300 { rolls(&mut ride, [0., -1.], 1. / 60.); }
        assert!(ride.speed < -500. && ride.speed > -2200., "{}", ride.speed);
    }
}
