//! The stage of the hero select: the heroes themselves, not pictures of them. While the game shows one, everything it draws of it is kept: its shapes, its
//! textures, its shaders and how its bones move. All of them are then drawn again together, each where it stands and turned as it should be, seen by a camera of ours.
use crate::shade::Camera;
use crate::things;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use windows::core::{Interface, Result};
use windows::Win32::Foundation::{E_FAIL, HANDLE};
use windows::Win32::Graphics::Direct3D9::*;

type Vector = [f32; 3];
const STATES: [D3DRENDERSTATETYPE; 17] = [D3DRS_ALPHABLENDENABLE, D3DRS_SRCBLEND, D3DRS_DESTBLEND, D3DRS_BLENDOP, D3DRS_SEPARATEALPHABLENDENABLE, D3DRS_ZENABLE, D3DRS_ZWRITEENABLE, D3DRS_ZFUNC, D3DRS_CULLMODE, D3DRS_ALPHATESTENABLE, D3DRS_ALPHAREF, D3DRS_ALPHAFUNC, D3DRS_COLORWRITEENABLE, D3DRS_FILLMODE, D3DRS_STENCILENABLE, D3DRS_SCISSORTESTENABLE, D3DRS_SRGBWRITEENABLE];
const SAMPLES: [D3DSAMPLERSTATETYPE; 7] = [D3DSAMP_ADDRESSU, D3DSAMP_ADDRESSV, D3DSAMP_MAGFILTER, D3DSAMP_MINFILTER, D3DSAMP_MIPFILTER, D3DSAMP_SRGBTEXTURE, D3DSAMP_MAXANISOTROPY];
const TABLE: usize = 256;

/// One thing the game drew of a hero.
struct Part {
    key: [usize; 6],
    corners: IDirect3DVertexDeclaration9,
    streams: Vec<(u32, IDirect3DVertexBuffer9, u32, u32)>,
    order: Option<IDirect3DIndexBuffer9>,
    shaders: (IDirect3DVertexShader9, IDirect3DPixelShader9),
    /// Nothing where the game had one of its own pictures of this moment, such as the shadows on the screen.
    textures: Vec<(u32, Option<IDirect3DBaseTexture9>, [u32; 7])>,
    states: [u32; 17],
    colours: Vec<f32>,
    draw: (D3DPRIMITIVETYPE, i32, u32, u32, u32, u32),
    /// The numbers for its corners, for every picture that was kept: the first ones are the camera, the others mostly bones.
    moves: Vec<Vec<f32>>,
    glows: bool,
}

pub struct Model {
    parts: Vec<Part>,
    /// Where it stood, seen from the camera, and which way it was looked at from.
    root: Vector,
    front: [f32; 2],
}

// Used only by the thread that draws.
unsafe impl Send for Model {}

/// Where somebody stands on the stage, in centimetres, how far it is turned, and where its movement is (0 to 1).
pub struct Stands {
    pub who: usize,
    pub at: Vector,
    pub turn: f32,
    pub moves: f32,
}

static KEEPS: AtomicBool = AtomicBool::new(false);
static TAKES: Mutex<Option<(Model, usize, Vec<[usize; 6]>)>> = Mutex::new(None);
pub static MODELS: Mutex<Vec<(String, Model)>> = Mutex::new(Vec::new());

/// From the next picture on everything of whoever stands there is kept.
pub unsafe fn begins() -> bool {
    let camera = crate::graphics::seen_from();
    let at = spot(&camera);
    let to = [camera.at[0] - at[0], camera.at[1] - at[1]];
    let long = to[0].hypot(to[1]).max(1.);
    if let Ok(mut takes) = TAKES.lock() {
        *takes = Some((Model { parts: vec![], root: std::array::from_fn(|n| at[n] - camera.at[n]), front: [to[0] / long, to[1] / long] }, 0, vec![]));
    }
    KEEPS.store(true, Relaxed);
    true
}

/// Where the game's own screen has its hero: always in the same place before its camera, whatever is behind it.
fn spot(camera: &Camera) -> Vector {
    let long = camera.ahead[0].hypot(camera.ahead[1]).max(0.01);
    std::array::from_fn(|n| if n == 2 { camera.at[2] - 101. } else { camera.at[n] + camera.ahead[n] / long * 409. + camera.right[n] * 113. })
}

/// All bodies with bones that the game has, and what is in its list.
unsafe fn bodies() -> (HashSet<usize>, Vec<(usize, usize)>) {
    let all = things::numbered();
    let real: HashSet<usize> = all.iter().map(|one| one.1).collect();
    let mut kinds: HashMap<usize, bool> = HashMap::new();
    let bodies = all.iter().map(|one| one.1).filter(|object| {
        let class = things::class(*object);
        real.contains(&class) && *kinds.entry(class).or_insert_with(|| {
            let kind = things::text(class);
            kind.contains("Skel") && kind.ends_with("Component")
        })
    }).collect();
    (bodies, all)
}

/// Whether somebody stands there by now.
pub unsafe fn there() -> bool {
    let there = TAKES.lock().is_ok_and(|takes| takes.as_ref().is_some_and(|takes| takes.0.parts.iter().filter(|part| part.states[0] == 0).count() > 3));
    if there { ends(""); } else { begins(); }
    there
}

/// Everything of it that plays an animation plays this one, at that moment of it.
pub unsafe fn poses(name: &str, moment: f32) {
    static ASKED: std::sync::OnceLock<Option<(usize, usize)>> = std::sync::OnceLock::new();
    let Some((set, position)) = *ASKED.get_or_init(|| Some((things::native("intUAnimNodeSequenceexecSetAnim")?, things::native("intUAnimNodeSequenceexecSetPosition")?))) else {
        return crate::graphics::note("hero select: the game can't be asked for poses");
    };
    // Looked for once for everybody, and again now and then: there are very many things in the game.
    static FOUND: Mutex<Option<(String, std::time::Instant, u32, Vec<(usize, usize)>)>> = Mutex::new(None);
    let Ok(mut found) = FOUND.lock() else { return };
    {
        let Some(number) = things::names(&[name])[0] else { return };
        let (bodies, all) = bodies();
        let real: HashSet<usize> = all.iter().map(|one| one.1).collect();
        let mut kinds: HashMap<usize, bool> = HashMap::new();
        let nodes: Vec<(usize, usize)> = all.iter().copied().filter(|(_, object)| {
            let class = things::class(*object);
            real.contains(&class) && *kinds.entry(class).or_insert_with(|| things::text(class).ends_with("AnimNodeSequence")) && (0x50..0x1c0).step_by(4).any(|place| bodies.contains(&crate::inside::read::<usize>(*object, place)))
        }).collect();
        if found.as_ref().is_none_or(|found| found.0 != name) {
            crate::graphics::note(&format!("hero select: {} bodies, {} animations, {name}", bodies.len(), nodes.len()));
        }
        *found = Some((name.to_owned(), std::time::Instant::now(), number, nodes));
    }
    let Some((.., number, nodes)) = &*found else { return };
    for node in nodes.iter().filter(|node| things::is_there(**node)) {
        things::call(set, node.1, &[&[0x21][..], &number.to_le_bytes(), &[0; 4]].concat());
        things::call(position, node.1, &[&[0x1e][..], &moment.to_le_bytes(), &[0x28]].concat());
    }
}

/// The game is about to draw something.
pub unsafe fn sees(device: &IDirect3DDevice9, kind: i32, base: i32, least: u32, corners: u32, first: u32, count: u32) {
    if KEEPS.load(Relaxed) && crate::graphics::in_scene() {
        if let Ok(mut takes) = TAKES.lock() {
            if let Some(takes) = &mut *takes {
                let _ = keep(device, takes, (D3DPRIMITIVETYPE(kind), base, least, corners, first, count));
            }
        }
    }
}

unsafe fn state(device: &IDirect3DDevice9, what: D3DRENDERSTATETYPE) -> u32 {
    let mut value = 0;
    let _ = device.GetRenderState(what, &mut value);
    value
}

unsafe fn keep(device: &IDirect3DDevice9, (model, picture, seen): &mut (Model, usize, Vec<[usize; 6]>), draw: (D3DPRIMITIVETYPE, i32, u32, u32, u32, u32)) -> Result<()> {
    if state(device, D3DRS_COLORWRITEENABLE) & 7 == 0 {
        return Ok(());
    }
    let corners = device.GetVertexDeclaration()?;
    let (mut all, mut many) = ([D3DVERTEXELEMENT9::default(); 65], 65);
    corners.GetDeclaration(all.as_mut_ptr(), &mut many)?;
    // Only what hangs on bones: the place around it doesn't.
    if !all[..many as usize].iter().any(|one| one.Stream != 0xff && i32::from(one.Usage) == D3DDECLUSAGE_BLENDWEIGHT.0) {
        return Ok(());
    }
    let (Ok(vertex), Ok(pixel)) = (device.GetVertexShader(), device.GetPixelShader()) else { return Ok(()) };
    let (mut buffer, mut offset, mut stride) = (None, 0, 0);
    device.GetStreamSource(0, &mut buffer, &mut offset, &mut stride)?;
    let Some(buffer) = buffer else { return Ok(()) };
    let mut key = [vertex.as_raw() as usize, pixel.as_raw() as usize, buffer.as_raw() as usize, draw.4 as usize, draw.5 as usize, 0];
    key[5] = seen.iter().filter(|one| one[..5] == key[..5]).count();
    seen.push(key);
    let mut moves = vec![0f32; TABLE * 4];
    device.GetVertexShaderConstantF(0, moves.as_mut_ptr(), TABLE as u32)?;
    if Camera::read(&moves[..16]).is_none() {
        return Ok(());
    }
    if *picture > 0 {
        if let Some(part) = model.parts.iter_mut().find(|part| part.key == key) {
            part.moves.push(moves);
        }
        return Ok(());
    }
    let mut streams = vec![(0, buffer, offset, stride)];
    for n in 1..4 {
        let (mut buffer, mut offset, mut stride) = (None, 0, 0);
        if all[..many as usize].iter().any(|one| u32::from(one.Stream) == n) && device.GetStreamSource(n, &mut buffer, &mut offset, &mut stride).is_ok() {
            streams.extend(buffer.map(|buffer| (n, buffer, offset, stride)));
        }
    }
    let mut textures = Vec::new();
    for stage in 0..16 {
        let Ok(texture) = device.GetTexture(stage) else { continue };
        let of_now = texture.cast::<IDirect3DTexture9>().is_ok_and(|texture| {
            let mut about = D3DSURFACE_DESC::default();
            texture.GetLevelDesc(0, &mut about).is_ok() && about.Usage & (D3DUSAGE_RENDERTARGET | D3DUSAGE_DEPTHSTENCIL) as u32 != 0
        });
        textures.push((stage, (!of_now).then_some(texture), SAMPLES.map(|what| {
            let mut value = 0;
            let _ = device.GetSamplerState(stage, what, &mut value);
            value
        })));
    }
    let mut colours = vec![0f32; 224 * 4];
    device.GetPixelShaderConstantF(0, colours.as_mut_ptr(), 224)?;
    model.parts.push(Part { key, corners, streams, order: device.GetIndices().ok(), shaders: (vertex, pixel), textures, states: STATES.map(|what| state(device, what)), colours, draw, moves: vec![moves], glows: false });
    Ok(())
}

/// A picture is finished. How many were kept.
pub fn shown() -> usize {
    let Ok(mut takes) = TAKES.lock() else { return 0 };
    let Some((model, picture, seen)) = &mut *takes else { return 0 };
    seen.clear();
    if !model.parts.is_empty() {
        *picture += 1;
    }
    *picture
}

/// That is enough of it. False: there was nothing to keep.
pub fn ends(name: &str) -> bool {
    KEEPS.store(false, Relaxed);
    let Some((mut model, ..)) = TAKES.lock().ok().and_then(|mut takes| takes.take()) else { return false };
    let most = model.parts.iter().map(|part| part.moves.len()).max().unwrap_or(0);
    // What was there only for a moment is none of it.
    model.parts.retain(|part| part.moves.len() * 2 > most);
    // What lies on top and is no second light on something solid is a glow around it, such as an aura.
    let solid: Vec<(usize, u32, u32)> = model.parts.iter().filter(|part| part.states[0] == 0).map(|part| (part.key[2], part.draw.4, part.draw.5)).collect();
    for part in &mut model.parts {
        part.glows = part.states[0] != 0 && !solid.contains(&(part.key[2], part.draw.4, part.draw.5));
    }
    // A glow all around it that asks the screen what is behind it: here that is nothing.
    model.parts.retain(|part| {
        let asks = part.textures.iter().any(|texture| texture.1.is_none());
        part.states[0] == 0 || part.states[1] == D3DBLEND_ONE.0 as u32 && part.states[2] == D3DBLEND_ONE.0 as u32 && part.states[6] == 0 && !asks || part.states[2] == D3DBLEND_INVSRCALPHA.0 as u32 && !asks && part.states[6] != 0
    });
    let blends = model.parts.iter().filter(|part| part.states[0] != 0).count();
    crate::graphics::note(&format!("hero select: {name} has {} parts, {blends} of them on top, {most} pictures, root {:?}", model.parts.len(), model.root));
    let there = model.parts.len() > blends;
    if let (true, false, Ok(mut models)) = (there, name.is_empty(), MODELS.lock()) {
        models.retain(|one| one.0 != name);
        models.push((name.to_owned(), model));
    }
    there
}

pub fn has(name: &str) -> bool {
    MODELS.lock().is_ok_and(|models| models.iter().any(|one| one.0 == name))
}

/// The card is set up anew, or the heroes are in the world: nothing of them may be held any more.
pub fn clears() {
    KEEPS.store(false, Relaxed);
    if let Ok(mut takes) = TAKES.lock() {
        *takes = None;
    }
    if let Ok(mut models) = MODELS.lock() {
        models.clear();
    }
    if let Ok(mut room) = ROOM.lock() {
        *room = None;
    }
}

/// Our camera: low, looking up a little. Centimetres, towards the players is +z.
const EYE: Vector = [0., 104., 420.];
const UP: f32 = 0.145;
const LENS: f32 = 4.15;
const NEAREST: f32 = 20.;

/// Across, down (0 to 1) and how far: where a place on the stage is in the picture.
pub fn seen(at: Vector, shape: f32) -> [f32; 3] {
    let [x, y, _, w] = lens(at, shape);
    [0.5 + 0.5 * x / w, 0.5 - 0.5 * y / w, w]
}

fn lens(at: Vector, shape: f32) -> [f32; 4] {
    let (y, z) = (at[1] - EYE[1], at[2] - EYE[2]);
    let (far, high) = (y * UP.sin() - z * UP.cos(), y * UP.cos() + z * UP.sin());
    [(at[0] - EYE[0]) * LENS / shape, high * LENS, far - NEAREST, far]
}

/// How a hero comes from its place in the game to its place on the stage and into the picture, and where the eye is for it.
fn through(model: &Model, stands: &Stands, shape: f32) -> ([f32; 16], Vector) {
    let (f, (sin, cos)) = (model.front, stands.turn.sin_cos());
    // Right, as the camera has it that looks at its front.
    let r = [f[1], -f[0]];
    let to = |p: Vector| {
        let q: Vector = std::array::from_fn(|n| p[n] - model.root[n]);
        let (a, c) = (q[0] * r[0] + q[1] * r[1], q[0] * f[0] + q[1] * f[1]);
        lens([stands.at[0] + a * cos + c * sin, stands.at[1] + q[2], stands.at[2] - a * sin + c * cos], shape)
    };
    let zero = to([0.; 3]);
    let mut out = [0f32; 16];
    for (row, axis) in [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]].into_iter().enumerate() {
        let there = to(axis);
        (0..4).for_each(|n| out[4 * row + n] = there[n] - zero[n]);
    }
    out[12..].copy_from_slice(&zero);
    let (x, z) = (EYE[0] - stands.at[0], EYE[2] - stands.at[2]);
    let (a, c) = (x * cos - z * sin, x * sin + z * cos);
    (out, [model.root[0] + a * r[0] + c * f[0], model.root[1] + a * r[1] + c * f[1], model.root[2] + EYE[1] - stands.at[1]])
}

struct Room {
    size: (u32, u32),
    picture: IDirect3DSurface9,
    depth: IDirect3DSurface9,
    white: IDirect3DTexture9,
}
unsafe impl Send for Room {}
static ROOM: Mutex<Option<Room>> = Mutex::new(None);

/// Draws everybody onto the picture.
pub unsafe fn draw(device: &IDirect3DDevice9, all: &[Stands]) -> Result<()> {
    let (screen, size, format) = crate::graphics::picture(device)?;
    let (Ok(models), Ok(mut room)) = (MODELS.lock(), ROOM.lock()) else { return Ok(()) };
    if room.as_ref().is_none_or(|room| room.size != size) {
        *room = None;
        let (mut picture, mut depth, mut white) = (None, None, None);
        let smooth = [D3DMULTISAMPLE_4_SAMPLES, D3DMULTISAMPLE_NONE];
        let fits = smooth.into_iter().find(|many| device.CreateRenderTarget(size.0, size.1, format, *many, 0, false, &mut picture, std::ptr::null_mut()).is_ok() && device.CreateDepthStencilSurface(size.0, size.1, D3DFMT_D24S8, *many, 0, true, &mut depth, std::ptr::null_mut()).is_ok());
        fits.ok_or(E_FAIL)?;
        device.CreateTexture(1, 1, 1, D3DUSAGE_DYNAMIC as u32, D3DFMT_A8R8G8B8, D3DPOOL_DEFAULT, &mut white, std::ptr::null_mut::<HANDLE>())?;
        let white = white.ok_or(E_FAIL)?;
        let mut locked = D3DLOCKED_RECT::default();
        white.LockRect(0, &mut locked, std::ptr::null(), 0)?;
        locked.pBits.cast::<u32>().write(u32::MAX);
        white.UnlockRect(0)?;
        *room = Some(Room { size, picture: picture.ok_or(E_FAIL)?, depth: depth.ok_or(E_FAIL)?, white });
    }
    let Some(room) = &*room else { return Ok(()) };
    let shape = size.0 as f32 / size.1 as f32;
    crate::shade::aside(device, || {
        device.SetRenderTarget(0, &room.picture)?;
        device.SetDepthStencilSurface(&room.depth)?;
        device.SetViewport(&D3DVIEWPORT9 { X: 0, Y: 0, Width: size.0, Height: size.1, MinZ: 0., MaxZ: 1. })?;
        device.Clear(0, std::ptr::null(), (D3DCLEAR_TARGET | D3DCLEAR_ZBUFFER | D3DCLEAR_STENCIL) as u32, 0xff00_0000, 1., 0)?;
        // The solid things of everybody first, then what lies on top of them: light, glass, glows.
        for on_top in [false, true] {
            for stands in all {
                let Some((_, model)) = models.get(stands.who) else { continue };
                let (way, eye) = through(model, stands, shape);
                for part in model.parts.iter().filter(|part| (part.states[0] != 0) == on_top) {
                    part.draw(device, &way, eye, stands.moves, &room.white)?;
                }
            }
        }
        device.StretchRect(&room.picture, std::ptr::null(), &screen, std::ptr::null(), D3DTEXF_NONE)
    })
}

impl Part {
    unsafe fn draw(&self, device: &IDirect3DDevice9, way: &[f32; 16], eye: Vector, moves: f32, white: &IDirect3DTexture9) -> Result<()> {
        for (what, value) in STATES.into_iter().zip(self.states) {
            device.SetRenderState(what, value)?;
        }
        device.SetRenderState(D3DRS_ZENABLE, 1)?;
        device.SetRenderState(D3DRS_ZFUNC, D3DCMP_LESSEQUAL.0 as u32)?;
        device.SetRenderState(D3DRS_ZWRITEENABLE, u32::from(self.states[0] == 0))?;
        device.SetRenderState(D3DRS_STENCILENABLE, 0)?;
        device.SetRenderState(D3DRS_SCISSORTESTENABLE, 0)?;
        device.SetRenderState(D3DRS_SRGBWRITEENABLE, 1)?;
        if self.glows && self.states[1] == D3DBLEND_ONE.0 as u32 {
            // In the world it is thin air around the hero. Here it must not wash out whoever stands beside it.
            device.SetRenderState(D3DRS_SRCBLEND, D3DBLEND_BLENDFACTOR.0 as u32)?;
            device.SetRenderState(D3DRS_BLENDFACTOR, 0xff1c_1c1c)?;
        }
        device.SetVertexDeclaration(&self.corners)?;
        for (n, buffer, offset, stride) in &self.streams {
            device.SetStreamSource(*n, buffer, *offset, *stride)?;
        }
        device.SetIndices(self.order.as_ref())?;
        device.SetVertexShader(&self.shaders.0)?;
        device.SetPixelShader(&self.shaders.1)?;
        for (stage, texture, samples) in &self.textures {
            match texture {
                Some(texture) => device.SetTexture(*stage, texture)?,
                None => device.SetTexture(*stage, white)?,
            }
            for (what, value) in SAMPLES.into_iter().zip(samples) {
                device.SetSamplerState(*stage, what, *value)?;
            }
        }
        // Between two of the pictures that were kept.
        let at = moves.clamp(0., 1.) * (self.moves.len() - 1) as f32;
        let (from, to, part) = (&self.moves[at as usize], &self.moves[(at as usize + 1).min(self.moves.len() - 1)], at.fract());
        let mut numbers: Vec<f32> = from.iter().zip(to).map(|(a, b)| a + (b - a) * part).collect();
        numbers[..16].copy_from_slice(way);
        (0..3).for_each(|n| numbers[16 + n] += eye[n]);
        device.SetVertexShaderConstantF(0, numbers.as_ptr(), TABLE as u32)?;
        device.SetPixelShaderConstantF(0, self.colours.as_ptr(), 224)?;
        let (kind, base, least, corners, first, count) = self.draw;
        device.DrawIndexedPrimitive(kind, base, least, corners, first, count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hero_stands_where_it_should_and_turns_there() {
        let model = Model { parts: vec![], root: [300., 40., -90.], front: [-1., 0.] };
        let see = |turn: f32, p: Vector| {
            let (m, _) = through(&model, &Stands { who: 0, at: [50., 0., 20.], turn, moves: 0. }, 16. / 9.);
            let c: [f32; 4] = std::array::from_fn(|n| p[0] * m[n] + p[1] * m[4 + n] + p[2] * m[8 + n] + m[12 + n]);
            [0.5 + 0.5 * c[0] / c[3], 0.5 - 0.5 * c[1] / c[3], c[3]]
        };
        let (feet, head) = (see(0., [300., 40., -90.]), see(0.7, [300., 40., 100.]));
        assert!(feet.iter().zip(seen([50., 0., 20.], 16. / 9.)).all(|(a, b)| (a - b).abs() < 0.01));
        assert!((0.15..0.5).contains(&head[1]), "its head is in the picture: {head:?}");
        assert!(feet[1] > 1., "its feet are not");
        assert!(see(0., [290., 40., 0.])[2] < see(0., [310., 40., 0.])[2], "its front is nearer");
    }
}
