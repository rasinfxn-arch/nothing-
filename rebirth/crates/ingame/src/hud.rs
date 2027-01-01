//! The player's own display in the place of DCUO's: who the hero is and how it does, in the upper left, the map in the upper right, and the
//! ability bar below (`bar`). Its chat window goes: nobody is there to read what is typed into it.
//!
//! DCUO draws its display over the finished scene. Right before that (`graphics` knows when) the two corners are kept as they are, and
//! put back when the picture is done: so DCUO's own is gone and nothing has to be covered up. Ours comes only when DCUO's was there. In
//! menus, films and on loading screens it isn't. That is told from a few dots of its frames, which are always the same.
use crate::crew::colour;
use crate::draw::Painter;
use crate::life::Life;
use crate::peers::Friend;
use crate::shade::Camera;
use egui::epaint::{Mesh, Vertex};
use egui::{pos2, vec2, Align2, Color32, ColorImage, FontId, Pos2, Rect, Shape, Stroke, StrokeKind, TextureHandle, TextureId, TextureOptions, Ui, Vec2};
use look::*;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D9::*;

/// DCUO draws its display as large as the picture is wide, whatever its height. All shares here are of this much of the width: that was the
/// height of the picture they were taken from.
pub const WIDE: f32 = 1011. / 1908.;
/// Where DCUO's own are: to the right of the left edge, and to the left of the right one.
const LEFT: [f32; 2] = [0.4180, 0.1085];
const RIGHT: [f32; 2] = [0.2500, 0.2250];
/// The middle of its map from the right and the upper edge, and how big it is without its frame.
const ROUND: [f32; 3] = [0.1328, 0.1142, 0.0872];
/// Dots of its frames that look the same in small and large windows (800x600 to 1920x1080) and before anything: how far from the edges they
/// are, in shares of the width, and their colour. From the left and above, the right and above, and twice from the left and below.
const DOTS: [[([f32; 2], [i32; 3]); 4]; PARTS] = [
    [([0.1983, 0.0372], [49, 88, 120]), ([0.2019, 0.0417], [48, 88, 121]), ([0.1938, 0.0453], [32, 69, 100]), ([0.0417, 0.0435], [36, 71, 100])],
    [([0.1112, 0.0296], [32, 71, 104]), ([0.1214, 0.0530], [33, 72, 105]), ([0.1184, 0.0404], [33, 72, 105]), ([0.0440, 0.0218], [37, 72, 108])],
    [([0.6030, 0.0340], [197, 226, 235]), ([0.3905, 0.0344], [198, 228, 237]), ([0.3410, 0.0344], [194, 224, 234]), ([0.4395, 0.0328], [196, 227, 237])],
    [([0.0272, 0.1968], [88, 138, 185]), ([0.0704, 0.1968], [58, 97, 134]), ([0.0364, 0.0632], [24, 72, 107]), ([0.1596, 0.0664], [29, 79, 115])],
];
/// The upper left, the upper right, the bar and the chat.
const PARTS: usize = 4;
/// Kept as well: where DCUO shows who is aimed at, from the left and above in shares of the width. A boss that fights has its health there.
const AIMED: [f32; 3] = [0.2480, 0.4400, 0.0610];
/// The lent texture with DCUO's bar as it is in the finished picture.
const PICTURES: u64 = PARTS as u64 + 1;
/// So many of each four have to be right. (Another tab of the chat may be in front.)
const RIGHT_ONES: [usize; PARTS] = [3, 3, 3, 2];
const LIKE: i32 = 16;
/// Pictures between two looks at them, and so many later the graphics card has the answer without anybody waiting for it.
const LOOKS: u32 = 9;
const ANSWERS: u32 = 3;

/// The player wants it.
pub static WANTED: AtomicBool = AtomicBool::new(true);

/// The hero as the server says it.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Me {
    pub name: String,
    pub health: [f32; 2],
    pub power: [f32; 2],
    /// Of a whole supercharge, and of the way to the next level of might.
    pub charge: f32,
    pub grows: f32,
    pub might: u32,
    pub cash: i64,
    pub rank: String,
    pub place: String,
    /// The places of the ability bar: seconds until it is ready, and the share of a supercharge it takes. None: nothing is there.
    pub bar: Vec<Option<[f32; 2]>>,
    /// What DCUO casts nothing of, so we ask for it: 1 heals, 2 does something else, 0 is nothing of the kind.
    pub casts: Vec<u64>,
}

static ME: Mutex<Option<(Me, u64)>> = Mutex::new(None);
/// How high everything around the hero is, painted: of which map, the picture, its north-west corner and a point's size in meters.
type Ground = (String, ColorImage, [f32; 2], f32);
static GROUND: Mutex<Option<Ground>> = Mutex::new(None);

fn read(said: &Value) -> Option<Me> {
    let number = |value: &Value| value.as_f64().unwrap_or(0.) as f32;
    let two = |value: &Value| [number(&value[0]), number(&value[1]).max(1.)];
    Some(Me {
        name: said["name"].as_str()?.to_owned(), health: two(&said["health"]), power: two(&said["power"]), charge: number(&said["charge"]), grows: number(&said["grows"]), might: said["might"].as_u64().unwrap_or(1) as u32,
        cash: said["cash"].as_i64().unwrap_or(0), rank: said["rank"].as_str().unwrap_or("").to_owned(), place: said["place"].as_str().unwrap_or("").to_owned(),
        bar: said["bar"].as_array().into_iter().flatten().map(|one| one.is_array().then(|| [number(&one[0]), number(&one[1])])).collect(),
        casts: said["casts"].as_array().into_iter().flatten().map(|one| one.as_u64().unwrap_or(0)).collect(),
    })
}

pub fn told(said: &Value) {
    if let Some(me) = read(said) {
        if let Ok(mut now) = ME.lock() {
            *now = Some((me, crate::inside::now()));
        }
    }
}

pub fn me() -> Option<Me> {
    ME.lock().ok()?.as_ref().filter(|me| crate::inside::now() - me.1 < 2500).map(|me| me.0.clone())
}

/// What is around the hero, as the server says it: how high everything is in meters, along x (north) first; 0 is nothing.
pub fn ground(said: &Value) {
    let Some(ground) = painted(said) else { return };
    if let Ok(mut now) = GROUND.lock() {
        *now = Some(ground);
    }
}

/// So much higher than the ground near it is a building.
const HOUSE: i32 = 3;

fn painted(said: &Value) -> Option<Ground> {
    let (x, y, step, wide) = (said["x"].as_f64()? as f32, said["y"].as_f64()? as f32, said["step"].as_f64()? as f32, said["wide"].as_u64()? as usize);
    let of: Vec<i32> = said["of"].as_str()?.as_bytes().chunks_exact(2).filter_map(|two| u8::from_str_radix(std::str::from_utf8(two).ok()?, 16).ok()).map(i32::from).collect();
    if wide == 0 || of.len() < wide || of.len() % wide != 0 {
        return None;
    }
    let long = of.len() / wide;
    let high = |i: i32, k: i32| if (0..wide as i32).contains(&i) && (0..long as i32).contains(&k) { of[k as usize * wide + i as usize] } else { 0 };
    // The ground is the lowest there is near a place: first along one way, then along the other.
    const NEAR: i32 = 7;
    let lowest = |of: &dyn Fn(i32, i32) -> i32, i: i32, k: i32, (di, dk): (i32, i32)| (-NEAR..=NEAR).map(|n| of(i + n * di, k + n * dk)).filter(|high| *high > 0).min().unwrap_or(0);
    let mut row = vec![0; of.len()];
    for k in 0..long as i32 {
        for i in 0..wide as i32 {
            row[k as usize * wide + i as usize] = lowest(&high, i, k, (1, 0));
        }
    }
    let rows = |i: i32, k: i32| if (0..wide as i32).contains(&i) && (0..long as i32).contains(&k) { row[k as usize * wide + i as usize] } else { 0 };
    let above = |i: i32, k: i32| {
        let here = high(i, k);
        if here == 0 { -1 } else { here - lowest(&rows, i, k, (0, 1)) }
    };
    let mut pixels = Vec::with_capacity(of.len());
    // North is up: the largest x comes first.
    for i in (0..wide as i32).rev() {
        for k in 0..long as i32 {
            let here = above(i, k);
            let house = here >= HOUSE;
            // The outline is where a building ends.
            let edge = house && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, b)| above(i + a, k + b) < HOUSE);
            pixels.push(match here {
                -1 => Color32::from_rgb(10, 30, 52),
                _ if edge => Color32::from_rgb(126, 158, 196),
                _ if house => {
                    let light = 58 + here.min(60) as u8;
                    Color32::from_rgb(light, light + 14, light + 34)
                }
                _ => Color32::from_rgb(31, 40, 55),
            });
        }
    }
    Some((said["map"].as_str()?.to_owned(), ColorImage::new([long, wide], pixels), [x + wide as f32 * step, y], step))
}

/// Where the middle of the picture of the ground is, if it is of this map: then the server is only asked again far from it.
pub fn wants_ground(map: &str, hero: [f32; 3]) -> bool {
    GROUND.lock().is_ok_and(|ground| ground.as_ref().is_none_or(|(of, image, corner, step)| {
        let [long, wide] = image.resolution();
        let (x, y) = (corner[0] - wide as f32 * step / 2., corner[1] + long as f32 * step / 2.);
        of != map || (hero[0] / 100. - x).abs().max((hero[1] / 100. - y).abs()) > 60.
    }))
}

// --- DCUO's own goes -------------------------------------------------------------------------------------------

struct Part {
    texture: IDirect3DTexture9,
    surface: IDirect3DSurface9,
    from: RECT,
}

struct Keeps {
    size: (u32, u32),
    format: D3DFORMAT,
    parts: [Part; PARTS + 1],
    /// DCUO's bar with everything on it.
    bar: Part,
    /// Where the dots go, and where they can be read.
    dots: (IDirect3DSurface9, IDirect3DSurface9),
    turn: u32,
    /// The corners are those of this picture; and DCUO's own were there when somebody last looked.
    kept: bool,
    there: [bool; PARTS],
    /// For a photo without any display: the whole picture, and whether it is this one.
    whole: Option<(IDirect3DSurface9, bool)>,
}

// Only ever used behind the lock, with calls the game makes one after the other.
unsafe impl Send for Keeps {}
static KEEPS: Mutex<Option<Keeps>> = Mutex::new(None);

impl Keeps {
    unsafe fn new(device: &IDirect3DDevice9, size: (u32, u32), format: D3DFORMAT) -> windows::core::Result<Self> {
        let (w, h) = (size.0 as i32, size.0 as f32 * WIDE);
        let part = |from: RECT| -> windows::core::Result<Part> {
            let mut texture = None;
            device.CreateTexture((from.right - from.left) as u32, (from.bottom - from.top) as u32, 1, D3DUSAGE_RENDERTARGET as u32, format, D3DPOOL_DEFAULT, &mut texture, std::ptr::null_mut())?;
            let texture = texture.ok_or_else(windows::core::Error::empty)?;
            Ok(Part { surface: texture.GetSurfaceLevel(0)?, texture, from })
        };
        let corner = |[wide, high]: [f32; 2]| (((wide * h).ceil() as i32).min(w), (high * h).ceil() as i32);
        let (left, right) = (corner(LEFT), corner(RIGHT));
        let [bar, chat] = crate::bar::parts(Rect::from_min_size(Pos2::ZERO, vec2(size.0 as f32, size.1 as f32))).map(|at| RECT { left: at.left().round() as i32, top: at.top().round() as i32, right: at.right().round() as i32, bottom: at.bottom().round() as i32 });
        let (mut dots, mut seen) = (None, None);
        device.CreateRenderTarget(4 * PARTS as u32, 1, format, D3DMULTISAMPLE_NONE, 0, false, &mut dots, std::ptr::null_mut())?;
        device.CreateOffscreenPlainSurface(4 * PARTS as u32, 1, format, D3DPOOL_SYSTEMMEM, &mut seen, std::ptr::null_mut())?;
        let dots = dots.zip(seen).ok_or_else(windows::core::Error::empty)?;
        Ok(Self {
            size, format, turn: 0, kept: false, there: [false; PARTS], whole: None, dots, bar: part(bar)?,
            parts: [part(RECT { left: 0, top: 0, right: left.0, bottom: left.1 })?, part(RECT { left: w - right.0, top: 0, right: w, bottom: right.1 })?, part(bar)?, part(chat)?, part(RECT { left: (AIMED[0] * w as f32).round() as i32, top: 0, right: (AIMED[1] * w as f32).round() as i32, bottom: (AIMED[2] * w as f32).round() as i32 })?],
        })
    }

    /// Looks whether DCUO's own frames are in the finished picture.
    unsafe fn looks(&mut self, device: &IDirect3DDevice9, screen: &IDirect3DSurface9) -> windows::core::Result<()> {
        self.turn = (self.turn + 1) % LOOKS;
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        if self.turn == 0 {
            for (n, ([across, down], _)) in DOTS.iter().flatten().enumerate() {
                let (x, y) = match n / 4 {
                    0 => ((across * w) as i32, (down * w) as i32),
                    1 => ((w - across * w) as i32, (down * w) as i32),
                    _ => ((across * w) as i32, h as i32 - 1 - (down * w) as i32),
                };
                let to = RECT { left: n as i32, top: 0, right: n as i32 + 1, bottom: 1 };
                device.StretchRect(screen, &RECT { left: x, top: y, right: x + 1, bottom: y + 1 }, &self.dots.0, &to, D3DTEXF_NONE)?;
            }
        }
        if self.turn == ANSWERS {
            device.GetRenderTargetData(&self.dots.0, &self.dots.1)?;
            let mut locked = D3DLOCKED_RECT::default();
            self.dots.1.LockRect(&mut locked, std::ptr::null(), D3DLOCK_READONLY as u32)?;
            let seen: [u32; 4 * PARTS] = std::array::from_fn(|n| locked.pBits.cast::<u32>().add(n).read_unaligned());
            self.dots.1.UnlockRect()?;
            self.there = there(seen);
        }
        Ok(())
    }
}

fn there(seen: [u32; 4 * PARTS]) -> [bool; PARTS] {
    std::array::from_fn(|side| {
        (0..4).filter(|n| {
            let (want, is) = (DOTS[side][*n].1, seen[side * 4 + n]);
            (0..3).all(|part| (((is >> (16 - 8 * part)) & 255) as i32 - want[part]).abs() <= LIKE)
        }).count() >= RIGHT_ONES[side]
    })
}

/// DCUO is about to draw its texts: the corners are kept as they are now.
pub unsafe fn keep(device: &IDirect3DDevice9) {
    if !WANTED.load(Relaxed) || me().is_none() {
        return;
    }
    let Ok(mut keeps) = KEEPS.lock() else { return };
    let _ = (|| -> windows::core::Result<()> {
        let (screen, size, format) = crate::graphics::picture(device)?;
        let all = RECT { left: 0, top: 0, right: size.0 as i32, bottom: size.1 as i32 };
        if keeps.as_ref().is_none_or(|keeps| keeps.size != size || keeps.format != format) {
            *keeps = None;
            *keeps = Some(Keeps::new(device, size, format)?);
        }
        if let Some(keeps) = keeps.as_mut() {
            for part in &keeps.parts {
                device.StretchRect(&screen, &part.from, &part.surface, std::ptr::null(), D3DTEXF_NONE)?;
            }
            keeps.kept = true;
            if crate::phone::takes_photo() || crate::menu::dresses() {
                if keeps.whole.is_none() {
                    let mut made = None;
                    device.CreateRenderTarget(size.0, size.1, format, D3DMULTISAMPLE_NONE, 0, false, &mut made, std::ptr::null_mut())?;
                    keeps.whole = made.map(|made| (made, false));
                }
                if let Some(whole) = &mut keeps.whole {
                    device.StretchRect(&screen, &all, &whole.0, std::ptr::null(), D3DTEXF_NONE)?;
                    whole.1 = true;
                }
            } else {
                keeps.whole = None;
            }
        }
        Ok(())
    })();
}

/// The device is about to be made anew.
pub fn lost() {
    if let Ok(mut keeps) = KEEPS.lock() {
        *keeps = None;
    }
}

/// For a photo, and in the Wardrobe: the picture as it was before anybody wrote on it. True: that is it.
pub unsafe fn photo(device: &IDirect3DDevice9) -> bool {
    if !crate::phone::takes_photo() && !crate::menu::dresses() {
        return false;
    }
    let Ok(mut keeps) = KEEPS.lock() else { return false };
    let Some(keeps) = keeps.as_mut() else { return false };
    let all = RECT { left: 0, top: 0, right: keeps.size.0 as i32, bottom: keeps.size.1 as i32 };
    let Some(whole) = keeps.whole.as_mut() else { return false };
    std::mem::take(&mut whole.1) && device.GetBackBuffer(0, 0, D3DBACKBUFFER_TYPE_MONO).and_then(|screen| device.StretchRect(&whole.0, std::ptr::null(), &screen, &all, D3DTEXF_NONE)).is_ok()
}

/// The picture is done. Which of them was there, and is to be replaced now.
pub unsafe fn ready(device: &IDirect3DDevice9, painter: &mut Painter) -> There {
    let Ok(mut keeps) = KEEPS.lock() else { return [false; PARTS] };
    let Some(keeps) = keeps.as_mut() else { return [false; PARTS] };
    if !std::mem::take(&mut keeps.kept) || !WANTED.load(Relaxed) {
        keeps.there = [false; PARTS];
        return [false; PARTS];
    }
    let looked = device.GetBackBuffer(0, 0, D3DBACKBUFFER_TYPE_MONO).and_then(|screen| {
        keeps.looks(device, &screen)?;
        if keeps.there[2] { device.StretchRect(&screen, &keeps.bar.from, &keeps.bar.surface, std::ptr::null(), D3DTEXF_NONE) } else { Ok(()) }
    });
    if looked.is_err() {
        return [false; PARTS];
    }
    painter.lend(PICTURES, keeps.bar.texture.clone());
    for (n, part) in keeps.parts.iter().enumerate() {
        painter.lend(n as u64, part.texture.clone());
    }
    keeps.there
}

/// Which of DCUO's own were in the picture.
pub type There = [bool; PARTS];

// --- ours comes ------------------------------------------------------------------------------------------------

/// What is shown moves after what is.
#[derive(Default)]
pub struct Display {
    health: f32,
    /// What was just lost is seen for a moment, and since when the hero has not been hurt.
    lost: f32,
    hurt: f32,
    power: f32,
    charge: f32,
    cash: f32,
    /// Cash that just came or went: how much, and for how long it is shown.
    change: (i64, f32),
    had: Option<i64>,
    /// How many meters the map shows from its middle to its edge.
    wide: f32,
    ground: Option<(String, [f32; 2], TextureHandle)>,
    bar: crate::bar::Bar,
    before: u64,
}

const GREENS: [Color32; 2] = [Color32::from_rgb(88, 214, 141), Color32::from_rgb(30, 160, 108)];
pub const REDS: [Color32; 2] = [Color32::from_rgb(255, 110, 92), Color32::from_rgb(190, 34, 40)];
pub const BLUES: [Color32; 2] = [Color32::from_rgb(98, 190, 255), Color32::from_rgb(30, 110, 214)];
pub const GOLD: Color32 = Color32::from_rgb(255, 200, 72);
const BACK: Color32 = Color32::from_rgba_premultiplied(5, 9, 16, 196);
const SKEW: f32 = 7.;

/// 12345 as 12,345.
pub fn thousands(number: i64) -> String {
    let digits = number.abs().to_string();
    let mut out = String::new();
    for (n, digit) in digits.chars().enumerate() {
        if n > 0 && (digits.len() - n) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    if number < 0 { format!("-{out}") } else { out }
}

pub fn words(ui: &Ui, at: Pos2, side: Align2, text: &str, font: FontId, colour: Color32) -> Rect {
    ui.painter().text(at + vec2(1.0, 1.2), side, text, font.clone(), Color32::from_black_alpha(210));
    ui.painter().text(at, side, text, font, colour)
}

/// A bar that leans, lighter above than below.
pub fn leaning(ui: &Ui, at: Rect, share: f32, [above, below]: [Color32; 2]) {
    let wide = at.width() * share.clamp(0., 1.);
    if wide < 0.5 {
        return;
    }
    let mut mesh = Mesh::default();
    let skew = SKEW * at.height() / 16.;
    for (x, y, colour) in [(at.left() + skew, at.top(), above), (at.left() + skew + wide, at.top(), above), (at.left() + wide, at.bottom(), below), (at.left(), at.bottom(), below)] {
        mesh.colored_vertex(pos2(x, y), colour);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(Shape::mesh(mesh));
}

fn arc(ui: &Ui, middle: Pos2, size: f32, share: f32, stroke: Stroke) {
    let steps = (48. * share.clamp(0., 1.)).ceil() as usize;
    if steps < 1 {
        return;
    }
    let points = (0..=steps).map(|n| {
        let (s, c) = (n as f32 / steps as f32 * share.clamp(0., 1.) * std::f32::consts::TAU).sin_cos();
        middle + vec2(s, -c) * size
    }).collect();
    ui.painter().add(Shape::line(points, stroke));
}

/// The corner as it was before DCUO drew on it, without a round hole in it if there is one.
fn put_back(ui: &Ui, part: usize, at: Rect, hole: Option<(Pos2, f32)>) {
    let mut mesh = Mesh::with_texture(TextureId::User(part as u64));
    let uv = |p: Pos2| pos2((p.x - at.left()) / at.width(), (p.y - at.top()) / at.height());
    let mut dot = |p: Pos2| {
        mesh.vertices.push(Vertex { pos: p, uv: uv(p), color: Color32::WHITE });
        mesh.vertices.len() as u32 - 1
    };
    let mut threes = Vec::new();
    match hole {
        None => {
            let four = [at.left_top(), at.right_top(), at.right_bottom(), at.left_bottom()].map(&mut dot);
            threes.extend([[four[0], four[1], four[2]], [four[0], four[2], four[3]]]);
        }
        Some((middle, size)) => {
            // Around the hole: from its edge out to the edge of the corner, with every corner of it met.
            let mut ways: Vec<f32> = (0..96).map(|n| n as f32 / 96. * std::f32::consts::TAU).collect();
            ways.extend([at.left_top(), at.right_top(), at.right_bottom(), at.left_bottom()].map(|p| (p.y - middle.y).atan2(p.x - middle.x).rem_euclid(std::f32::consts::TAU)));
            ways.sort_by(f32::total_cmp);
            let pairs: Vec<[u32; 2]> = ways.iter().map(|way| {
                let (s, c) = way.sin_cos();
                let far = |to: f32, from: f32, along: f32| if along.abs() < 1e-6 { f32::MAX } else { (to - from) / along };
                let out = far(if c > 0. { at.right() } else { at.left() }, middle.x, c).min(far(if s > 0. { at.bottom() } else { at.top() }, middle.y, s));
                [dot(middle + vec2(c, s) * size), dot(middle + vec2(c, s) * out)]
            }).collect();
            for n in 0..pairs.len() {
                let (a, b) = (pairs[n], pairs[(n + 1) % pairs.len()]);
                threes.extend([[a[0], a[1], b[1]], [a[0], b[1], b[0]]]);
            }
        }
    }
    for [a, b, c] in threes {
        mesh.add_triangle(a, b, c);
    }
    ui.painter().add(Shape::mesh(mesh));
}

/// The edge of a square with round corners, from its middle.
pub fn rounded(half: f32, round: f32) -> Vec<Vec2> {
    let mut out = Vec::new();
    for (corner, x, y) in [(0, 1., -1.), (1, 1., 1.), (2, -1., 1.), (3, -1., -1.)] {
        for n in 0..=8 {
            let (s, c) = ((corner as f32 - 1. + n as f32 / 8.) * std::f32::consts::FRAC_PI_2).sin_cos();
            out.push(vec2(x * (half - round) + c * round, y * (half - round) + s * round));
        }
    }
    out
}

/// What of the world is on the map: which way is up on it, and how many points a meter is.
#[derive(Clone, Copy)]
struct View {
    hero: [f32; 3],
    up: [f32; 2],
    scale: f32,
    middle: Pos2,
    half: f32,
}

impl View {
    /// Where a place is on it, in the game's units, and whether it is on it at all: otherwise at its edge.
    fn on(&self, at: [f32; 3]) -> (Pos2, bool) {
        let d = [(at[0] - self.hero[0]) / 100., (at[1] - self.hero[1]) / 100.];
        // North is x and east is y: with north ahead, east is to the right.
        let v = vec2(d[1] * self.up[0] - d[0] * self.up[1], -(d[0] * self.up[0] + d[1] * self.up[1])) * self.scale;
        let much = v.x.abs().max(v.y.abs()) / (self.half - 9.);
        if much <= 1. { (self.middle + v, true) } else { (self.middle + v / much, false) }
    }

    /// The place at a spot of it, in meters.
    fn at(&self, v: Vec2) -> [f32; 2] {
        let (right, ahead) = (v.x / self.scale, -v.y / self.scale);
        [self.hero[0] / 100. + self.up[0] * ahead - self.up[1] * right, self.hero[1] / 100. + self.up[1] * ahead + self.up[0] * right]
    }
}

pub struct Around<'a> {
    pub crew: &'a [Friend],
    pub life: Option<&'a Life>,
    pub hero: Option<[f32; 3]>,
    /// Which way it looks, in radians.
    pub looks: Option<f32>,
    pub camera: &'a Camera,
    pub map: &'a str,
}

impl Display {
    pub fn draw(&mut self, ui: &Ui, there: There, me: &Me, around: &Around) {
        let now = crate::inside::now();
        let seconds = (now.saturating_sub(std::mem::replace(&mut self.before, now)) as f32 / 1000.).min(0.2);
        self.follows(me, seconds);
        let (all, high) = (ui.max_rect(), ui.max_rect().width() * WIDE);
        // In windows of DCUO's own its bar is there without the hero's health: abilities are put on it there, and it stays as it is.
        if there[0] {
            let [bar, chat] = crate::bar::parts(all);
            if there[3] {
                put_back(ui, 3, chat, None);
            }
            if around.life.is_some_and(|life| life.bosses.iter().any(|boss| boss.2.is_some())) {
                put_back(ui, PARTS, Rect::from_min_max(pos2(all.left() + AIMED[0] * all.width(), all.top()), pos2(all.left() + AIMED[1] * all.width(), all.top() + AIMED[2] * all.width())), None);
            }
            if there[2] {
                put_back(ui, 2, bar, None);
                self.bar.draw(ui, me, self.power, self.charge, (PICTURES, bar));
            }
            put_back(ui, 0, Rect::from_min_size(all.min, vec2((LEFT[0] * high * 1.).min(all.width()), LEFT[1] * high)), None);
            self.hero(ui, me, all);
        }
        if there[1] {
            let corner = Rect::from_min_size(pos2(all.right() - RIGHT[0] * high, all.top()), vec2(RIGHT[0], RIGHT[1]) * high);
            let ground = self.ground(ui, around.map);
            let round = (pos2(all.right() - ROUND[0] * high, all.top() + ROUND[1] * high), ROUND[2] * high);
            put_back(ui, 1, corner, ground.is_none().then_some(round));
            let below = match (ground, around.hero) {
                (Some(ground), Some(hero)) => self.map(ui, ground, hero, around, all),
                _ => self.ring(ui, round, around),
            };
            self.info(ui, me, below);
        }
    }

    fn follows(&mut self, me: &Me, seconds: f32) {
        let to = |now: &mut f32, to: f32, fast: f32| *now += (to - *now) * (1. - (-fast * seconds).exp());
        let health = (me.health[0] / me.health[1]).clamp(0., 1.);
        self.hurt = if health < self.health - 0.004 { 0. } else { self.hurt + seconds };
        to(&mut self.health, health, 14.);
        if self.hurt > 0.45 || self.lost < self.health {
            let fast = if self.lost < self.health { 60. } else { 5. };
            to(&mut self.lost, self.health, fast);
        }
        to(&mut self.power, (me.power[0] / me.power[1]).clamp(0., 1.), 12.);
        to(&mut self.charge, me.charge.clamp(0., 1.), 8.);
        let had = self.had.replace(me.cash).unwrap_or(me.cash);
        if had != me.cash {
            self.change = (if self.change.1 > 0. { self.change.0 } else { 0 } + me.cash - had, 3.5);
        }
        self.change.1 -= seconds;
        if (self.cash - me.cash as f32).abs() < 1. || self.before == 0 {
            self.cash = me.cash as f32;
        }
        to(&mut self.cash, me.cash as f32, 7.);
    }

    /// Who the hero is and how it does.
    fn hero(&self, ui: &Ui, me: &Me, all: Rect) {
        let paint = ui.painter();
        let corner = all.min + vec2(14.0, 10.0);
        // A shadow that ends in nothing, so white letters can be read before a white sky.
        let mut shadow = Mesh::default();
        const DARK: [[u8; 4]; 3] = [[185, 150, 90, 0], [175, 140, 80, 0], [0, 0, 0, 0]];
        for (down, row) in [-10., 34., 104.].into_iter().zip(DARK) {
            for (across, dark) in [-14., 120., 250., 420.].into_iter().zip(row) {
                shadow.colored_vertex(corner + vec2(across, down), Color32::from_rgba_unmultiplied(4, 10, 20, dark));
            }
        }
        for n in [0, 1, 2, 4, 5, 6] {
            shadow.add_triangle(n, n + 1, n + 5);
            shadow.add_triangle(n, n + 5, n + 4);
        }
        paint.add(Shape::mesh(shadow));
        let low = self.health < 0.35;
        let beat = if low { 0.5 + 0.5 * (crate::inside::now() as f32 / 160.).sin() } else { 0. };
        let round = corner + vec2(32.0, 33.0);
        paint.circle_filled(round, 30.0, BACK);
        paint.circle_stroke(round, 28.0, Stroke::new(3.5, Color32::from_rgba_unmultiplied(120, 160, 210, 60)));
        arc(ui, round, 28.0, me.grows, Stroke::new(3.5, GOLD));
        if low {
            paint.circle_stroke(round, 32.0, Stroke::new(2.0, Color32::from_rgba_unmultiplied(255, 70, 60, (beat * 220.) as u8)));
        }
        words(ui, round + vec2(0.0, -13.0), Align2::CENTER_CENTER, "MIGHT", square(7.5), MUTED);
        words(ui, round + vec2(0.0, 4.0), Align2::CENTER_CENTER, &me.might.to_string(), square(23.0), TEXT);
        let left = corner.x + 74.0;
        let name = words(ui, pos2(left, corner.y + 9.0), Align2::LEFT_CENTER, &me.name.chars().take(22).collect::<String>(), square(15.0), TEXT);
        words(ui, pos2(name.right() + 9.0, corner.y + 10.0), Align2::LEFT_CENTER, &me.rank.to_uppercase(), square(9.0), GOLD);
        let bar = Rect::from_min_size(pos2(left, corner.y + 20.0), vec2(272.0, 16.0));
        leaning(ui, bar.expand(1.5), 1., [Color32::from_rgba_unmultiplied(6, 12, 22, 235); 2]);
        leaning(ui, bar, self.lost, [Color32::from_rgb(255, 236, 214); 2]);
        leaning(ui, bar, self.health, if low { REDS } else { GREENS });
        // Light along its upper half.
        leaning(ui, Rect::from_min_size(bar.min + vec2(3.7, 1.0), vec2(bar.width() - 1.0, 5.0)), self.health, [Color32::from_white_alpha(70), Color32::from_white_alpha(8)]);
        words(ui, bar.left_center() + vec2(12.0, 0.5), Align2::LEFT_CENTER, icon::HEART, icons(12.0), TEXT);
        words(ui, bar.right_center() + vec2(-5.0, 0.5), Align2::RIGHT_CENTER, &format!("{} / {}", thousands(me.health[0].round() as i64), thousands(me.health[1].round() as i64)), square(11.0), TEXT);
        // As long as this: a piece of DCUO's own is there before anybody can keep the picture, and lies under it.
        let bar = Rect::from_min_size(pos2(left - 3.0, corner.y + 39.0), vec2(268.0, 8.5));
        leaning(ui, bar.expand(1.2), 1., [Color32::from_rgba_unmultiplied(6, 12, 22, 235); 2]);
        leaning(ui, bar, self.power, BLUES);
        words(ui, bar.right_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, icon::LIGHTNING, icons(11.0), BLUES[0]);
        // The supercharge in four quarters: a full one glows.
        for n in 0..4 {
            let part = Rect::from_min_size(pos2(left - 6.0 + n as f32 * 46.0, corner.y + 52.0), vec2(43.0, 5.0));
            let full = (self.charge * 4. - n as f32).clamp(0., 1.);
            leaning(ui, part.expand(1.0), 1., [Color32::from_rgba_unmultiplied(6, 12, 22, 220); 2]);
            leaning(ui, part, full, if full >= 1. { [Color32::from_rgb(255, 226, 130), GOLD] } else { [Color32::from_rgb(206, 140, 50), Color32::from_rgb(170, 100, 30)] });
        }
        words(ui, pos2(left + 182.0, corner.y + 54.5), Align2::LEFT_CENTER, icon::STAR, icons(10.0), if self.charge >= 0.999 { GOLD } else { MUTED });
    }

    /// The picture of what is around the hero, if it is there for this map.
    fn ground(&mut self, ui: &Ui, map: &str) -> Option<(TextureHandle, [f32; 2], Vec2)> {
        if let Some((of, image, corner, step)) = GROUND.lock().ok()?.as_ref() {
            if self.ground.as_ref().is_none_or(|had| had.0 != *of || had.1 != *corner) {
                self.ground = Some((of.clone(), *corner, ui.ctx().load_texture("ground", image.clone(), TextureOptions::LINEAR)));
            }
            let [long, wide] = image.resolution();
            return self.ground.as_ref().filter(|had| had.0 == map).map(|had| (had.2.clone(), had.1, vec2(long as f32, wide as f32) * *step));
        }
        None
    }

    fn map(&mut self, ui: &Ui, (texture, corner, size): (TextureHandle, [f32; 2], Vec2), hero: [f32; 3], around: &Around, all: Rect) -> Rect {
        const HALF: f32 = 97.0;
        let paint = ui.painter();
        let place = Rect::from_min_size(pos2(all.right() - 14.0 - 2.0 * HALF, all.top() + 14.0), Vec2::splat(2.0 * HALF));
        // Whoever is fast sees farther.
        let to = if crate::ways::sprints() || crate::inside::hero().is_some_and(|hero| hero.0) { 170. } else { 110. };
        self.wide = if self.wide == 0. { to } else { self.wide + (to - self.wide) * 0.03 };
        let level = around.camera.ahead[0].hypot(around.camera.ahead[1]).max(1e-3);
        let view = View { hero, up: [around.camera.ahead[0] / level, around.camera.ahead[1] / level], scale: HALF / self.wide, middle: place.center(), half: HALF };
        let edge = rounded(HALF, 16.0);
        paint.add(Shape::convex_polygon(edge.iter().map(|v| view.middle + *v * 1.045).collect(), Color32::from_rgba_unmultiplied(4, 10, 20, 170), Stroke::NONE));
        let mut mesh = Mesh::with_texture(texture.id());
        let uv = |v: Vec2| {
            let at = view.at(v);
            pos2((at[1] - corner[1]) / size.x, (corner[0] - at[0]) / size.y)
        };
        mesh.vertices.push(Vertex { pos: view.middle, uv: uv(Vec2::ZERO), color: Color32::from_white_alpha(250) });
        mesh.vertices.extend(edge.iter().map(|v| Vertex { pos: view.middle + *v, uv: uv(*v), color: Color32::from_white_alpha(250) }));
        for n in 0..edge.len() as u32 {
            mesh.add_triangle(0, n + 1, (n + 1) % edge.len() as u32 + 1);
        }
        paint.add(Shape::mesh(mesh));
        self.marks(ui, &view, around);
        paint.add(Shape::closed_line(edge.iter().map(|v| view.middle + *v).collect(), Stroke::new(2.0, Color32::from_rgba_unmultiplied(150, 196, 240, 190))));
        // Where north is.
        let north = view.on([hero[0] + 1e7, hero[1], 0.]).0;
        paint.circle(north, 8.5, Color32::from_rgb(12, 26, 46), Stroke::new(1.4, Color32::WHITE));
        paint.text(north, Align2::CENTER_CENTER, "N", square(10.0), Color32::WHITE);
        place
    }

    fn marks(&self, ui: &Ui, view: &View, around: &Around) {
        let paint = ui.painter();
        let sign = |at: [f32; 3], what: &str, colour: Color32, size: f32, always: bool| {
            let (at, inside) = view.on(at);
            if inside || always {
                paint.circle(at, size * 0.78, Color32::from_rgba_unmultiplied(8, 16, 28, 235), Stroke::new(1.3, colour));
                paint.text(at, Align2::CENTER_CENTER, what, icons(size), colour);
            }
        };
        for mark in crate::jobs::marks() {
            sign(mark.at, mark.sign, mark.colour, 12.0, true);
        }
        if let Some(way) = crate::waypoint::on(around.map) {
            sign(way.at, way.sign(), crate::waypoint::COLOUR, 13.0, true);
        }
        if let Some(life) = around.life {
            for (_, at, share) in &life.bosses {
                sign(*at, icon::SKULL, if share.is_some() { Color32::from_rgb(255, 92, 72) } else { GOLD }, 13.0, share.is_some());
            }
            if let Some(call) = &life.call {
                sign(call.at, icon::SIREN, Color32::from_rgb(255, 92, 72), 13.0, true);
            }
        }
        for friend in around.crew.iter().filter(|friend| friend.place.is_none()) {
            let (at, _) = view.on(friend.at);
            paint.circle(at, 5.5, colour(friend.who), Stroke::new(1.6, Color32::WHITE));
        }
        // The hero, and what its player sees.
        let mut cone = Mesh::default();
        cone.colored_vertex(view.middle, Color32::from_white_alpha(70));
        for side in [-0.62f32, 0.62] {
            cone.colored_vertex(view.middle + vec2(side.sin(), -side.cos()) * 58.0, Color32::TRANSPARENT);
        }
        cone.add_triangle(0, 1, 2);
        paint.add(Shape::mesh(cone));
        let turn = around.looks.map_or(0., |looks| looks - view.up[1].atan2(view.up[0]));
        let (s, c) = turn.sin_cos();
        let (way, side) = (vec2(s, -c), vec2(c, s));
        paint.add(Shape::convex_polygon(vec![view.middle + way * 9.5, view.middle - way * 6.5 + side * 6.5, view.middle - way * 3.0], Color32::WHITE, Stroke::new(1.2, VOID)));
        paint.add(Shape::convex_polygon(vec![view.middle + way * 9.5, view.middle - way * 3.0, view.middle - way * 6.5 - side * 6.5], Color32::from_rgb(206, 224, 244), Stroke::new(1.2, VOID)));
    }

    /// A map nobody measured: DCUO's own stays, in a frame of ours.
    fn ring(&self, ui: &Ui, (middle, size): (Pos2, f32), around: &Around) -> Rect {
        let paint = ui.painter();
        paint.circle_stroke(middle, size + 3.0, Stroke::new(6.0, Color32::from_rgba_unmultiplied(4, 10, 20, 200)));
        paint.circle_stroke(middle, size, Stroke::new(2.0, Color32::from_rgba_unmultiplied(150, 196, 240, 220)));
        let north = middle - vec2(0.0, size);
        paint.circle(north, 8.5, Color32::from_rgb(12, 26, 46), Stroke::new(1.4, Color32::WHITE));
        paint.text(north, Align2::CENTER_CENTER, "N", square(10.0), Color32::WHITE);
        if let Some(hero) = around.hero {
            // It shows less than a hundred meters, with north above.
            let view = View { hero, up: [1., 0.], scale: size / 99.4, middle, half: size * 0.75 };
            for (_, at, share) in around.life.iter().flat_map(|life| &life.bosses) {
                let (at, _) = view.on(*at);
                paint.circle(at, 9.0, Color32::from_rgba_unmultiplied(8, 16, 28, 235), Stroke::new(1.3, if share.is_some() { Color32::from_rgb(255, 92, 72) } else { GOLD }));
                paint.text(at, Align2::CENTER_CENTER, icon::SKULL, icons(12.0), GOLD);
            }
        }
        Rect::from_center_size(middle, Vec2::splat(2.0 * size)).expand2(vec2(16.0, 6.0))
    }

    /// Under the map: where one is, what time it is, how the weather is, and the hero's cash.
    fn info(&self, ui: &Ui, me: &Me, above: Rect) {
        let paint = ui.painter();
        let place = Rect::from_min_size(pos2(above.left(), above.bottom() + 7.0), vec2(above.width(), 42.0));
        paint.rect_filled(place, 9.0, Color32::from_rgba_unmultiplied(6, 14, 26, 200));
        paint.rect_stroke(place, 9.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(150, 196, 240, 70)), StrokeKind::Inside);
        let (left, right) = (place.left() + 10.0, place.right() - 10.0);
        words(ui, pos2(left, place.top() + 12.0), Align2::LEFT_CENTER, icon::MAP_PIN, icons(12.0), GOLD);
        words(ui, pos2(left + 16.0, place.top() + 12.5), Align2::LEFT_CENTER, &me.place.chars().take(24).collect::<String>(), FontId::proportional(12.5), TEXT);
        let (hour, minute) = clock();
        let day = (6..19).contains(&hour);
        let weather = crate::weather::now();
        let sky = if weather.flash > 0. || crate::weather::is_storm() { icon::STORM } else if weather.rain > 0.05 { icon::RAIN } else if day { icon::SUN } else { icon::MOON };
        words(ui, pos2(left, place.top() + 30.0), Align2::LEFT_CENTER, sky, icons(12.0), SOFT);
        words(ui, pos2(left + 16.0, place.top() + 30.5), Align2::LEFT_CENTER, &format!("{hour:02}:{minute:02}"), square(12.0), SOFT);
        let cash = words(ui, pos2(right, place.top() + 30.5), Align2::RIGHT_CENTER, &format!("${}", thousands(self.cash.round() as i64)), square(14.0), GREENS[0]);
        if self.change.1 > 0. && self.change.0 != 0 {
            let fade = |colour: Color32| colour.gamma_multiply(self.change.1.min(1.));
            let text = format!("{}${}", if self.change.0 > 0 { "+" } else { "-" }, thousands(self.change.0.abs()));
            paint.text(pos2(cash.right(), place.bottom() + 12.0), Align2::RIGHT_CENTER, text, square(14.0), fade(if self.change.0 > 0 { GREENS[0] } else { REDS[0] }));
        }
    }
}

/// Notices of the layer's own: the sign, the words, and until when.
static SAYS: Mutex<Vec<(&'static str, String, u64)>> = Mutex::new(Vec::new());
/// How far down the notices of this picture have come.
static DOWN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// A notice for a few seconds.
pub fn say(sign: &'static str, what: &str) {
    if let Ok(mut says) = SAYS.lock() {
        says.push((sign, what.to_owned(), crate::inside::now() + 3500));
    }
}

/// Before anything else of a picture: the notices begin above again.
pub fn begin(ui: &Ui) {
    DOWN.store(0, Relaxed);
    let says = SAYS.lock().map(|mut says| {
        says.retain(|one| crate::inside::now() < one.2);
        says.clone()
    }).unwrap_or_default();
    says.iter().for_each(|(sign, what, _)| toast(ui, sign, what));
}

/// One notice, below those that are there already.
pub fn toast(ui: &Ui, sign: &str, what: &str) {
    let (all, paint) = (ui.max_rect(), ui.painter());
    let text = paint.layout(what.to_owned(), FontId::proportional(15.5), TEXT, 460.0);
    let size = text.size() + vec2(58.0, 16.0);
    let down = DOWN.fetch_add(size.y as u32 + 7, Relaxed) as f32;
    let place = Rect::from_min_size(pos2(all.center().x - size.x / 2.0, all.top() + 146.0 + down), size);
    paint.rect_filled(place, 11.0, Color32::from_rgba_unmultiplied(6, 14, 26, 218));
    paint.rect_stroke(place, 11.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(150, 196, 240, 100)), StrokeKind::Inside);
    paint.circle_filled(pos2(place.left() + 22.0, place.center().y), 12.5, BLUES[1]);
    paint.text(pos2(place.left() + 22.0, place.center().y), Align2::CENTER_CENTER, sign, icons(14.0), Color32::WHITE);
    paint.galley(pos2(place.left() + 43.0, place.center().y - text.size().y / 2.0), text, TEXT);
}

/// The game's own time, the same for everybody.
pub fn clock() -> (u32, u32) {
    crate::clock::now()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn north_east_is_where_it_should_be() {
        let mut view = View { hero: [0.; 3], up: [1., 0.], scale: 1., middle: pos2(100., 100.), half: 97. };
        // Fifty meters north and thirty east.
        assert_eq!(view.on([5000., 3000., 0.]), (pos2(130., 50.), true));
        // Whoever looks east has north on the left.
        view.up = [0., 1.];
        assert_eq!(view.on([5000., 3000., 0.]), (pos2(50., 70.), true));
        let at = view.at(vec2(-50., -30.));
        assert!((at[0] - 50.).abs() < 1e-4 && (at[1] - 30.).abs() < 1e-4);
        let (edge, inside) = view.on([1e6, 0., 0.]);
        assert!(!inside && (edge.x - 12.).abs() < 1e-3 && (edge.y - 100.).abs() < 1e-3);
    }

    #[test]
    fn a_house_has_an_outline_and_water_is_water() {
        // Nine by nine on the ground, a house of three by three in the middle, and nothing at one corner.
        let mut of = vec![5u8; 81];
        for (i, k) in (3..6).flat_map(|i| (3..6).map(move |k| (i, k))) {
            of[k * 9 + i] = 30;
        }
        of[0] = 0;
        let said = serde_json::json!({"map": "A", "x": 0., "y": 0., "step": 3., "wide": 9, "of": of.iter().map(|high| format!("{high:02x}")).collect::<String>()});
        let (map, image, corner, step) = painted(&said).unwrap();
        assert_eq!((map.as_str(), image.resolution(), corner, step), ("A", [9, 9], [27., 0.], 3.));
        let pixel = |down: usize, right: usize| image.pixels()[down * 9 + right];
        assert!(pixel(4, 4) != pixel(3, 4) && pixel(3, 4) != pixel(2, 4), "house, its outline and the street all differ");
        // The smallest x is south, so below.
        assert_eq!(pixel(8, 0), Color32::from_rgb(10, 30, 52));
        assert!(painted(&serde_json::json!({"map": "A", "x": 0., "y": 0., "step": 3., "wide": 0, "of": ""})).is_none());
    }

    #[test]
    fn dcuos_own_frames_are_known() {
        let as_seen = |n: usize| DOTS[n / 4][n % 4].1.iter().fold(0xff, |all, part| all << 8 | *part as u32);
        assert_eq!(there(std::array::from_fn(as_seen)), [true; PARTS]);
        assert_eq!(there([0xff00_0000; 4 * PARTS]), [false; PARTS], "a black picture is no frame");
        assert_eq!(there(std::array::from_fn(|n| if n < 4 { as_seen(n) } else { 0xffff_ffff })), [true, false, false, false]);
    }

    #[test]
    fn it_reads_the_hero() {
        let me = read(&serde_json::json!({"name": "Hero", "health": [1200, 2700], "power": [10, 100], "charge": 0.5, "grows": 0.25, "might": 7, "cash": 12345, "rank": "Icon", "place": "Metropolis"})).unwrap();
        assert_eq!((me.health, me.might, thousands(me.cash), thousands(-1234567), thousands(12)), ([1200., 2700.], 7, "12,345".into(), "-1,234,567".into(), "12".into()));
        assert!(read(&Value::Null).is_none());
    }
}