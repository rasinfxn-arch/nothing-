//! Draws the picture effects with the game's own Direct3D 9 device: corner shading, light that bounces, glow, colours,
//! smooth edges, sharpness. The shaders are in `shaders/effects.hlsl`; `tools/shaders.py` compiles them.
use crate::{blur, charge, clock, dome, doom, force, rush, space, sprites, water, weather};
use crate::graphics::Look;
use std::ffi::c_void;
use windows::core::{Interface, Result};
use windows::Win32::Foundation::{E_FAIL, HANDLE, RECT};
use windows::Win32::Graphics::Direct3D9::*;

macro_rules! shaders {
    ($($name:ident)*) => {
        #[derive(Clone, Copy, PartialEq)]
        #[allow(non_camel_case_types)]
        enum Ps { $($name),* }
        const NAMES: &[&str] = &[$(stringify!($name)),*];
        const CODE: &[&[u8]] = &[$(include_bytes!(concat!("../shaders/", stringify!($name), ".cso"))),*];
    };
}
shaders!(ps_depth ps_probe ps_gather ps_smaller ps_shade_high ps_shade_low ps_even ps_bright ps_down ps_up ps_soft ps_mix_deep ps_mix_flat ps_eye ps_weather_low ps_weather_high ps_storm ps_doom ps_sprite ps_lies ps_board ps_web ps_car ps_built ps_model ps_room ps_waves ps_film ps_light ps_space ps_around ps_wide ps_night ps_day ps_hour ps_lit ps_rush ps_charge ps_smooth ps_sharp ps_blur ps_force ps_boom ps_water ps_motion ps_deep ps_flipped ps_surface ps_beams ps_haze ps_over ps_floor);
/// Those of the Speed Force and under water: a card that refuses one of them only goes without that one, and keeps everything else.
const EXTRA: [Ps; 20] = [Ps::ps_waves, Ps::ps_film, Ps::ps_deep, Ps::ps_flipped, Ps::ps_surface, Ps::ps_beams, Ps::ps_haze, Ps::ps_over, Ps::ps_floor, Ps::ps_built, Ps::ps_model, Ps::ps_room, Ps::ps_web, Ps::ps_car, Ps::ps_light, Ps::ps_blur, Ps::ps_force, Ps::ps_boom, Ps::ps_water, Ps::ps_motion];
const WHOLE: &[u8] = include_bytes!("../shaders/vs_whole.cso");
const FLAT: &[u8] = include_bytes!("../shaders/vs_flat.cso");
const MODEL: &[u8] = include_bytes!("../shaders/vs_model.cso");

/// The share of the depth the game uses. An Unreal Engine 3 thing.
const USED: f32 = 0.999;
/// How far corner shading looks around, in the game's units: somewhat more than a hero's arm.
const REACH: f32 = 62.;
const GLOWS: usize = 6;
/// Places at which the depth is looked at to see whether it makes sense.
const PROBES: (u32, u32) = (16, 9);

/// A model on the card: its corners, and which of them its triangles have.
struct Brought {
    buffer: IDirect3DVertexBuffer9,
    order: IDirect3DIndexBuffer9,
    many: u32,
}

struct Target {
    texture: IDirect3DTexture9,
    surface: IDirect3DSurface9,
    size: (u32, u32),
}

impl Target {
    unsafe fn new(device: &IDirect3DDevice9, size: (u32, u32), format: D3DFORMAT) -> Result<Self> {
        let mut texture = None;
        device.CreateTexture(size.0.max(1), size.1.max(1), 1, D3DUSAGE_RENDERTARGET as u32, format, D3DPOOL_DEFAULT, &mut texture, std::ptr::null_mut::<HANDLE>())?;
        let texture = texture.ok_or(E_FAIL)?;
        Ok(Self { surface: texture.GetSurfaceLevel(0)?, texture, size })
    }

    /// The best of these formats the card can draw into.
    unsafe fn any(device: &IDirect3DDevice9, size: (u32, u32), formats: &[D3DFORMAT]) -> Result<Self> {
        let mut last = Err(E_FAIL.into());
        for format in formats {
            last = Self::new(device, size, *format);
            if last.is_ok() {
                break;
            }
        }
        last
    }
}

/// What comes and goes: light that gathers for the super jump, and speed.
pub struct More {
    /// Another time of day than DCUO's own.
    pub day: Option<clock::Shown>,
    pub charge: Option<charge::Shown>,
    pub rush: Option<rush::Shown>,
    /// The camera moves, and nobody is fast.
    pub motion: Option<blur::Shown>,
    /// The weather, how much everything reflects without it, and whether reflections are looked for finely.
    pub weather: Option<(weather::Shown, f32, bool)>,
    /// The end of the world, while a boss is about.
    pub doom: Option<doom::Shown>,
    /// Out of the sky: how far.
    pub space: Option<space::Shown>,
    /// Under water.
    pub water: Option<water::Shown>,
    /// The Speed Force: the hero as a blur, or the dome around it.
    pub force: Option<force::Shown>,
    /// What burns and flies about, the farthest first.
    pub flats: Vec<sprites::Flat>,
    /// Cars in the streets, as triangles, the farthest first; and how much light there is.
    pub cars: (Vec<sprites::Corner>, f32),
    /// Surfboards under whoever skims, as triangles.
    pub boards: Vec<sprites::Corner>,
    /// What players built, as triangles in any order; and how much light there is.
    pub built: (Vec<sprites::Corner>, f32, Vec<crate::models::Placed>),
    /// Our lamps near by, as seen from the camera, with how bright each is, and their colors.
    pub lamps: crate::scene::Lamps,
    /// The hero is in a room of ours: how high its floor is.
    pub room: Option<f32>,
    /// Water in the streets, and who stands in the rain.
    pub pond: Option<crate::pond::Shown>,
    /// Webs somebody swings on, as triangles; and how much light there is.
    pub webs: (Vec<sprites::Corner>, f32),
    /// What Lanterns make out of light, as triangles, the farthest first; the time, and how much of it only adds light.
    pub lights: (Vec<sprites::Corner>, [f32; 2]),
    pub camera: Camera,
    /// How the camera moves through the world, in a sixtieth of a second.
    pub moves: [f32; 3],
    /// Where the hero is in the world, if that is known.
    pub hero: Option<[f32; 3]>,
}

/// Where the game looks from, in its units, and which way: sideways, up and ahead. `lens`: how much of the picture's half a
/// thing takes that is as far to the side, or up, as it is away.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Camera {
    pub at: [f32; 3],
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub ahead: [f32; 3],
    pub lens: [f32; 2],
    pub nearest: f32,
}

impl Camera {
    /// What it is taken for as long as the game said nothing: how DCUO's was when it was looked at.
    pub const USUAL: Camera = Camera { at: [0.; 3], right: [1., 0., 0.], up: [0., 0., 1.], ahead: [0., 1., 0.], lens: [1.206, 2.144], nearest: 53. };

    /// Where something of a hero's size is in the picture: across and down (0 to 1), how far away, and how large it is there,
    /// in heights of the picture. None: it isn't in front of the camera.
    pub fn sees(&self, at: [f32; 3]) -> Option<[f32; 4]> {
        let way: [f32; 3] = std::array::from_fn(|n| at[n] - self.at[n]);
        let along = |axis: [f32; 3]| (0..3).map(|n| way[n] * axis[n]).sum::<f32>();
        let far = along(self.ahead);
        // Up to 1.8 m around its middle, with something for the picture between two of the game's.
        (30. ..6000.).contains(&far).then(|| [0.5 + 0.5 * along(self.right) * self.lens[0] / far, 0.5 - 0.5 * along(self.up) * self.lens[1] / far, far, 0.5 * self.lens[1] * 230. / far])
    }

    /// From the numbers the game gives its shaders: how the world, moved so that the camera is its middle, becomes the
    /// picture. None: that is some other camera, such as that of a shadow.
    pub fn read(m: &[f32]) -> Option<Self> {
        let column = |n: usize| [m[n], m[4 + n], m[8 + n]];
        let long = |v: [f32; 3]| v.iter().map(|x| x * x).sum::<f32>().sqrt();
        let (x, y, ahead) = (column(0), column(1), column(3));
        let (sx, sy) = (long(x), long(y));
        // How far the camera is from its own middle is nothing but what the game's numbers lose: two kilometres out in a city that is up to some
        // hundredths, and another amount for every way it looks. Asked for less than one, most pictures had the camera of an earlier one.
        let fine = (long(ahead) - 1.).abs() < 0.01 && m[15].abs() < 1. && m[14] < 0. && (0.2..20.).contains(&sx) && (0.2..20.).contains(&sy);
        fine.then(|| Self { at: [0.; 3], right: x.map(|v| v / sx), up: y.map(|v| v / sy), ahead, lens: [sx, sy], nearest: -m[14] / USED })
    }
}

/// The depth of the scene: a texture, how large it is, and which part of it the game drew on.
pub struct Deep<'a> {
    pub texture: &'a IDirect3DTexture9,
    pub size: (u32, u32),
    pub part: [f32; 4],
}

/// Everything the effects need for one size of the picture.
/// What another time of day takes: light around every place, the new picture, and the skies of night and day.
struct Day {
    around: [Target; 2],
    made: Target,
    skies: [Option<IDirect3DTexture9>; 2],
    houses: Option<IDirect3DTexture9>,
    /// DCUO's own skies (`dome`), or that one isn't there.
    domes: [Option<Option<IDirect3DTexture9>>; 2],
}

/// Where the houses of Metropolis stand (`tools/houses.py`): how many squares wide and tall, where its corner is, and its runs.
static HOUSES: &[u8] = include_bytes!("../assets/houses.bin");

/// The head of that map: wide, tall, and its corner in the game's units.
fn houses_lie() -> (usize, usize, [f32; 2]) {
    let number = |n: usize| i32::from_le_bytes([HOUSES[4 * n], HOUSES[4 * n + 1], HOUSES[4 * n + 2], HOUSES[4 * n + 3]]);
    (number(0) as usize, number(1) as usize, [number(2) as f32 * 300., number(3) as f32 * 300.])
}

/// Its squares, as the card takes them: number, roof, floor.
fn houses() -> Vec<u32> {
    HOUSES[16..].chunks_exact(4).flat_map(|run| std::iter::repeat_n(0xff00_0000 | u32::from(run[1]) << 16 | u32::from(run[2]) << 8 | u32::from(run[3]), run[0].into())).collect()
}

/// Poly Haven, CC0: `tools/skies.py` says which.
static SKIES: [&[u8]; 2] = [include_bytes!("../assets/night.bin"), include_bytes!("../assets/day.bin")];

pub struct Shade {
    device: IDirect3DDevice9,
    day: Option<Day>,
    size: (u32, u32),
    vertex: IDirect3DVertexShader9,
    layout: IDirect3DVertexDeclaration9,
    /// The same for what is flat in the world; and its sheets, once they were needed. Empty: there are none.
    flat: (IDirect3DVertexShader9, IDirect3DVertexDeclaration9),
    sheets: Option<Vec<IDirect3DTexture9>>,
    /// DCUO's own streets (`scene::GROUND`), once they were needed. Empty: there are none.
    ground: Option<Vec<IDirect3DTexture9>>,
    /// What others made (`models`): how the card reads it, and all that was needed of it so far.
    model: (IDirect3DVertexShader9, IDirect3DVertexDeclaration9),
    models: std::cell::RefCell<std::collections::HashMap<usize, Option<Brought>>>,
    /// Their pictures, by number. None: the card doesn't take it.
    surfaces: std::cell::RefCell<std::collections::HashMap<usize, Option<IDirect3DTexture9>>>,
    /// That of `energy`, which is drawn here and there for everybody.
    energy: Option<IDirect3DTexture9>,
    /// The stars and the Earth, the same way.
    around_us: Option<Vec<IDirect3DTexture9>>,
    /// How far it is to land in the sea of this city, and which one that is.
    sea: Option<(u32, IDirect3DTexture9)>,
    /// None: an extra one that the card refused.
    pixel: Vec<Option<IDirect3DPixelShader9>>,
    copy: Target,
    steps: [Target; 2],
    shade: Option<(bool, [Target; 2])>,
    /// Light and distance of the scene, at half and at a quarter of the size.
    around: Option<[Target; 2]>,
    /// The glow in halves of halves, on the way down and up again.
    glow: Vec<(Target, Target)>,
    clocks: Vec<Clock>,
    /// Milliseconds the graphics card takes for all of it.
    pub cost: f32,
    pub probe: Option<Vec<f32>>,
    eye: Option<(Target, IDirect3DSurface9)>,
    pictures: u32,
    /// What of our own solid things is before what.
    solid_deep: std::cell::RefCell<Option<IDirect3DSurface9>>,
    /// When the newest effects were made, and the newest there are (`freshen`).
    fresh: Option<std::time::SystemTime>,
    newest: Option<std::time::SystemTime>,
    /// How far away everything is, ours and the game's.
    whole: Option<Target>,
    /// A room of ours as its floor mirrors it, at half the size.
    flipped: Option<(Target, IDirect3DSurface9)>,
    /// Light in the air, at half the size.
    beams: Option<[Target; 2]>,
    /// The water in the streets, as it is and as it was; and which of the two is now.
    pond: Option<[Target; 2]>,
    pond_now: std::cell::Cell<usize>,
    /// This picture has some: then what else is solid asks them too.
    has_solid: std::cell::Cell<bool>,
}

/// Asks the graphics card how long it took. The answer is there some pictures later.
struct Clock {
    all: IDirect3DQuery9,
    rate: IDirect3DQuery9,
    from: IDirect3DQuery9,
    to: IDirect3DQuery9,
    asked: bool,
}

impl Clock {
    unsafe fn new(device: &IDirect3DDevice9) -> Result<Self> {
        Ok(Self {
            all: device.CreateQuery(D3DQUERYTYPE_TIMESTAMPDISJOINT)?, rate: device.CreateQuery(D3DQUERYTYPE_TIMESTAMPFREQ)?, from: device.CreateQuery(D3DQUERYTYPE_TIMESTAMP)?,
            to: device.CreateQuery(D3DQUERYTYPE_TIMESTAMP)?, asked: false,
        })
    }

    unsafe fn read(&mut self) -> Option<f32> {
        let get = |query: &IDirect3DQuery9| -> Option<u64> {
            let mut value = 0u64;
            let size = query.GetDataSize().min(8);
            // S_FALSE: not yet. The value then stays 0.
            query.GetData((&raw mut value).cast::<c_void>(), size, 0).ok()?;
            Some(value)
        };
        let (from, to, rate) = (get(&self.from)?, get(&self.to)?, get(&self.rate)?);
        if from == 0 || to == 0 || rate == 0 {
            return None;
        }
        self.asked = false;
        (to > from).then(|| ((to - from) as f64 * 1000. / rate as f64) as f32).filter(|cost| *cost < 200.)
    }
}

#[repr(C)]
struct Vertex([f32; 5]);
/// One triangle that covers all of it.
const TRIANGLE: [Vertex; 3] = [Vertex([-1., 1., 0., 0., 0.]), Vertex([3., 1., 0., 2., 0.]), Vertex([-1., -3., 0., 0., 2.])];

const PRECISE: &[D3DFORMAT] = &[D3DFMT_A16B16G16R16F, D3DFMT_A2R10G10B10, D3DFMT_A8R8G8B8];

impl Shade {
    pub unsafe fn new(device: &IDirect3DDevice9, size: (u32, u32), format: D3DFORMAT) -> Result<Self> {
        let element = |offset: u16, kind: D3DDECLTYPE, usage: D3DDECLUSAGE| D3DVERTEXELEMENT9 { Stream: 0, Offset: offset, Type: kind.0 as u8, Method: D3DDECLMETHOD_DEFAULT.0 as u8, Usage: usage.0 as u8, UsageIndex: 0 };
        let end = D3DVERTEXELEMENT9 { Stream: 0xff, Offset: 0, Type: D3DDECLTYPE_UNUSED.0 as u8, Method: 0, Usage: 0, UsageIndex: 0 };
        let elements = [element(0, D3DDECLTYPE_FLOAT3, D3DDECLUSAGE_POSITION), element(12, D3DDECLTYPE_FLOAT2, D3DDECLUSAGE_TEXCOORD), end];
        let layout = device.CreateVertexDeclaration(elements.as_ptr())?;
        // Shader code is read in whole numbers, which need a place in memory that fits them.
        let words = |code: &[u8]| code.chunks_exact(4).map(|four| u32::from_le_bytes([four[0], four[1], four[2], four[3]])).collect::<Vec<_>>();
        let vertex = device.CreateVertexShader(words(WHOLE).as_ptr())?;
        let more = |offset: u16, kind: D3DDECLTYPE, n: u8| D3DVERTEXELEMENT9 { UsageIndex: n, ..element(offset, kind, D3DDECLUSAGE_TEXCOORD) };
        let elements = [element(0, D3DDECLTYPE_FLOAT3, D3DDECLUSAGE_POSITION), more(12, D3DDECLTYPE_FLOAT2, 0), more(20, D3DDECLTYPE_FLOAT3, 1), more(32, D3DDECLTYPE_FLOAT4, 2), more(48, D3DDECLTYPE_FLOAT4, 3), end];
        let flat = (device.CreateVertexShader(words(FLAT).as_ptr())?, device.CreateVertexDeclaration(elements.as_ptr())?);
        let elements = [element(0, D3DDECLTYPE_FLOAT3, D3DDECLUSAGE_POSITION), more(12, D3DDECLTYPE_UBYTE4N, 1), more(16, D3DDECLTYPE_FLOAT2, 0), more(24, D3DDECLTYPE_D3DCOLOR, 2), end];
        let model = (device.CreateVertexShader(words(MODEL).as_ptr())?, device.CreateVertexDeclaration(elements.as_ptr())?);
        let pixel = CODE.iter().enumerate().map(|(n, code)| match device.CreatePixelShader(words(code).as_ptr()) {
            Ok(shader) => Ok(Some(shader)),
            Err(why) => {
                crate::graphics::note(&format!("the card refuses {}: {why}", NAMES[n]));
                if EXTRA.iter().any(|extra| *extra as usize == n) { Ok(None) } else { Err(why) }
            }
        }).collect::<Result<Vec<_>>>()?;
        // What the picture is copied into has to be of its own kind.
        let copy = Target::any(device, size, &[format, D3DFMT_A8R8G8B8, D3DFMT_X8R8G8B8])?;
        let steps = [Target::any(device, size, PRECISE)?, Target::any(device, size, PRECISE)?];
        let clocks = (0..5).map_while(|_| Clock::new(device).ok()).collect();
        Ok(Self { device: device.clone(), day: None, size, vertex, layout, flat, model, models: Default::default(), surfaces: Default::default(), sheets: None, ground: None, energy: None, around_us: None, sea: None, pixel, copy, steps, shade: None, around: None, glow: Vec::new(), clocks, cost: 0., probe: None, eye: None, pictures: 0, fresh: None, newest: None, whole: None, flipped: None, beams: None, pond: None, pond_now: Default::default(), solid_deep: Default::default(), has_solid: Default::default() })
    }

    /// A sky: its size, and then as the card has it.
    unsafe fn sky(device: &IDirect3DDevice9, file: &[u8]) -> Result<IDirect3DTexture9> {
        let mut whole = vec![0; 128];
        (whole[12..16].copy_from_slice(&file[4..8]), whole[16..20].copy_from_slice(&file[..4]), whole[28] = 1);
        whole.extend_from_slice(&file[8..]);
        Self::sheet(device, &whole)
    }

    /// The picture of the sea (`water`): grey, a byte a square.
    unsafe fn chart(device: &IDirect3DDevice9, sea: &water::Sea) -> Result<IDirect3DTexture9> {
        Self::map(device, sea.wide, sea.tall, &sea.of.iter().map(|one| 0xff00_0000 | u32::from(*one) * 0x01_0101).collect::<Vec<_>>())
    }

    /// A map of squares.
    unsafe fn map(device: &IDirect3DDevice9, wide: usize, tall: usize, of: &[u32]) -> Result<IDirect3DTexture9> {
        let (mut memory, mut texture) = (None, None);
        device.CreateTexture(wide as u32, tall as u32, 1, 0, D3DFMT_A8R8G8B8, D3DPOOL_SYSTEMMEM, &mut memory, std::ptr::null_mut::<HANDLE>())?;
        device.CreateTexture(wide as u32, tall as u32, 1, 0, D3DFMT_A8R8G8B8, D3DPOOL_DEFAULT, &mut texture, std::ptr::null_mut::<HANDLE>())?;
        let (memory, texture): (IDirect3DTexture9, IDirect3DTexture9) = (memory.ok_or(E_FAIL)?, texture.ok_or(E_FAIL)?);
        let mut locked = D3DLOCKED_RECT::default();
        memory.LockRect(0, &mut locked, std::ptr::null(), 0)?;
        for (n, row) in of.chunks_exact(wide).take(tall).enumerate() {
            std::ptr::copy_nonoverlapping(row.as_ptr().cast::<u8>(), locked.pBits.cast::<u8>().offset(n as isize * locked.Pitch as isize), 4 * wide);
        }
        memory.UnlockRect(0)?;
        device.UpdateTexture(&memory, &texture)?;
        Ok(texture)
    }

    /// The sky of Dakota (`dome`).
    unsafe fn dome(device: &IDirect3DDevice9, picture: &[u8]) -> Result<IDirect3DTexture9> {
        let (mut memory, mut texture) = (None, None);
        device.CreateTexture(dome::SIDE, dome::SIDE, 1, 0, D3DFMT_DXT1, D3DPOOL_SYSTEMMEM, &mut memory, std::ptr::null_mut::<HANDLE>())?;
        device.CreateTexture(dome::SIDE, dome::SIDE, 1, 0, D3DFMT_DXT1, D3DPOOL_DEFAULT, &mut texture, std::ptr::null_mut::<HANDLE>())?;
        let (memory, texture): (IDirect3DTexture9, IDirect3DTexture9) = (memory.ok_or(E_FAIL)?, texture.ok_or(E_FAIL)?);
        let mut locked = D3DLOCKED_RECT::default();
        memory.LockRect(0, &mut locked, std::ptr::null(), 0)?;
        // Four by four dots are eight bytes.
        for (n, row) in picture.chunks_exact(dome::SIDE as usize * 2).take(dome::SIDE as usize / 4).enumerate() {
            std::ptr::copy_nonoverlapping(row.as_ptr(), locked.pBits.cast::<u8>().offset(n as isize * locked.Pitch as isize), row.len());
        }
        memory.UnlockRect(0)?;
        device.UpdateTexture(&memory, &texture)?;
        Ok(texture)
    }

    /// A picture as the packing of the card has it, with its smaller ones.
    unsafe fn sheet(device: &IDirect3DDevice9, file: &[u8]) -> Result<IDirect3DTexture9> {
        let number = |at: usize| file.get(at..at + 4).map_or(0, |four| u32::from_le_bytes([four[0], four[1], four[2], four[3]]));
        let (high, wide, levels) = (number(12), number(16), number(28).max(1));
        // Four by four dots are sixteen bytes, or eight.
        let (form, block) = if file.get(84..88) == Some(b"DXT1") { (D3DFMT_DXT1, 8) } else { (D3DFMT_DXT5, 16) };
        let (mut memory, mut texture) = (None, None);
        device.CreateTexture(wide, high, levels, 0, form, D3DPOOL_SYSTEMMEM, &mut memory, std::ptr::null_mut::<HANDLE>())?;
        device.CreateTexture(wide, high, levels, 0, form, D3DPOOL_DEFAULT, &mut texture, std::ptr::null_mut::<HANDLE>())?;
        let (memory, texture): (IDirect3DTexture9, IDirect3DTexture9) = (memory.ok_or(E_FAIL)?, texture.ok_or(E_FAIL)?);
        let mut rest = &file[128..];
        for level in 0..levels {
            let (row, rows) = ((wide >> level).div_ceil(4).max(1) as usize * block, (high >> level).div_ceil(4).max(1) as usize);
            let mut locked = D3DLOCKED_RECT::default();
            memory.LockRect(level, &mut locked, std::ptr::null(), 0)?;
            for n in 0..rows {
                let from = rest.get(n * row..(n + 1) * row).ok_or(E_FAIL)?;
                std::ptr::copy_nonoverlapping(from.as_ptr(), locked.pBits.cast::<u8>().offset(n as isize * locked.Pitch as isize), row);
            }
            memory.UnlockRect(level)?;
            rest = &rest[rows * row..];
        }
        device.UpdateTexture(&memory, &texture)?;
        Ok(texture)
    }

    /// Draws what is flat into the picture as it is by now.
    unsafe fn flats(&self, to: &IDirect3DTexture9, deep: &IDirect3DTexture9, flats: &[sprites::Flat], stands: [f32; 4]) -> Result<()> {
        let device = &self.device;
        device.SetRenderTarget(0, &to.GetSurfaceLevel(0)?)?;
        for (stage, filter, small) in [(0, D3DTEXF_LINEAR, D3DTEXF_LINEAR), (1, D3DTEXF_POINT, D3DTEXF_NONE)] {
            for (what, value) in [(D3DSAMP_MINFILTER, filter.0), (D3DSAMP_MAGFILTER, filter.0), (D3DSAMP_MIPFILTER, small.0), (D3DSAMP_ADDRESSU, D3DTADDRESS_CLAMP.0), (D3DSAMP_ADDRESSV, D3DTADDRESS_CLAMP.0), (D3DSAMP_SRGBTEXTURE, 0), (D3DSAMP_MIPMAPLODBIAS, 0)] {
                device.SetSamplerState(stage, what, value as u32)?;
            }
        }
        device.SetTexture(1, deep)?;
        let size = [1. / self.size.0 as f32, 1. / self.size.1 as f32, self.size.0 as f32, self.size.1 as f32];
        self.four(0, size)?;
        device.SetVertexShaderConstantF(0, size.as_ptr(), 1)?;
        device.SetVertexDeclaration(&self.flat.1)?;
        device.SetVertexShader(&self.flat.0)?;
        // Light comes on top of what is there, smoke hides it: both at once this way.
        for (state, value) in [(D3DRS_ALPHABLENDENABLE, 1), (D3DRS_BLENDOP, D3DBLENDOP_ADD.0 as u32), (D3DRS_SRCBLEND, D3DBLEND_ONE.0 as u32), (D3DRS_DESTBLEND, D3DBLEND_INVSRCALPHA.0 as u32)] {
            device.SetRenderState(state, value)?;
        }
        let mut done = Ok(());
        for some in flats.chunk_by(|a, b| (a.sheet, a.lies, a.over) == (b.sheet, b.lies, b.over)) {
            let sheet = if some[0].sheet == crate::energy::SHEET { self.energy.as_ref() } else { self.sheets.as_ref().and_then(|sheets| sheets.get(some[0].sheet)) };
            let Some(sheet) = sheet else { continue };
            let corners: Vec<sprites::Corner> = some.iter().flat_map(|flat| flat.corners).collect();
            let shader = if some[0].lies { Ps::ps_lies } else { Ps::ps_sprite };
            // What may come over the hero isn't told where that is.
            self.four(22, [stands[0], stands[1], stands[2], if some[0].over { 0. } else { stands[3] }])?;
            done = device.SetTexture(0, sheet).and_then(|()| device.SetPixelShader(self.pixel[shader as usize].as_ref())).and_then(|()| device.DrawPrimitiveUP(D3DPT_TRIANGLELIST, 2 * some.len() as u32, corners.as_ptr().cast::<c_void>(), size_of::<sprites::Corner>() as u32));
            if done.is_err() {
                break;
            }
        }
        device.SetRenderState(D3DRS_ALPHABLENDENABLE, 0)?;
        device.SetVertexDeclaration(&self.layout)?;
        device.SetVertexShader(&self.vertex)?;
        done
    }

    /// Draws what is solid and shines, hidden by whatever is before it.
    unsafe fn solid(&self, shader: Ps, to: &IDirect3DTexture9, deep: &IDirect3DTexture9, corners: &[sprites::Corner]) -> Result<()> {
        let device = &self.device;
        device.SetRenderTarget(0, &to.GetSurfaceLevel(0)?)?;
        for (what, value) in [(D3DSAMP_MINFILTER, D3DTEXF_POINT.0), (D3DSAMP_MAGFILTER, D3DTEXF_POINT.0), (D3DSAMP_MIPFILTER, D3DTEXF_NONE.0), (D3DSAMP_ADDRESSU, D3DTADDRESS_CLAMP.0), (D3DSAMP_ADDRESSV, D3DTADDRESS_CLAMP.0), (D3DSAMP_SRGBTEXTURE, 0)] {
            device.SetSamplerState(1, what, value as u32)?;
        }
        device.SetTexture(1, deep)?;
        let size = [1. / self.size.0 as f32, 1. / self.size.1 as f32, self.size.0 as f32, self.size.1 as f32];
        self.four(0, size)?;
        device.SetVertexShaderConstantF(0, size.as_ptr(), 1)?;
        device.SetVertexDeclaration(&self.flat.1)?;
        device.SetVertexShader(&self.flat.0)?;
        device.SetPixelShader(self.pixel[shader as usize].as_ref())?;
        // Light lets through what is behind it.
        let through = matches!(shader, Ps::ps_light | Ps::ps_car | Ps::ps_web);
        if through {
            for (state, value) in [(D3DRS_ALPHABLENDENABLE, 1), (D3DRS_BLENDOP, D3DBLENDOP_ADD.0 as u32), (D3DRS_SRCBLEND, D3DBLEND_ONE.0 as u32), (D3DRS_DESTBLEND, D3DBLEND_INVSRCALPHA.0 as u32)] {
                device.SetRenderState(state, value)?;
            }
        }
        let builds = matches!(shader, Ps::ps_built);
        let sorts = builds || self.has_solid.get();
        if sorts {
            let mut own = self.solid_deep.borrow_mut();
            if own.is_none() {
                device.CreateDepthStencilSurface(self.size.0, self.size.1, D3DFMT_D24S8, D3DMULTISAMPLE_NONE, 0, true, &mut *own, std::ptr::null_mut::<HANDLE>())?;
            }
            device.SetDepthStencilSurface(own.as_ref())?;
            if builds {
                device.Clear(0, std::ptr::null(), D3DCLEAR_ZBUFFER as u32, 0, 1., 0)?;
                self.has_solid.set(true);
                if let Some(whole) = &self.whole {
                    device.SetRenderTarget(1, &whole.surface)?;
                }
            }
            for (state, value) in [(D3DRS_ZENABLE, 1), (D3DRS_ZWRITEENABLE, u32::from(builds)), (D3DRS_ZFUNC, D3DCMP_LESSEQUAL.0 as u32)] {
                device.SetRenderState(state, value)?;
            }
        }
        let mut done = Ok(());
        // What has a picture of its own comes behind the rest, sorted by that (`scene::shown`).
        let picture = |corner: &sprites::Corner| if builds { crate::scene::picture_of(corner.0[6]) } else { None };
        for some in corners.chunk_by(|a, b| picture(a) == picture(b)).flat_map(|some| some.chunks(3 * 10_000)) {
            if let Some(sheet) = picture(&some[0]).and_then(|n| self.ground.as_ref()?.get(n)) {
                for (what, value) in [(D3DSAMP_MINFILTER, D3DTEXF_ANISOTROPIC.0), (D3DSAMP_MAGFILTER, D3DTEXF_LINEAR.0), (D3DSAMP_MIPFILTER, D3DTEXF_LINEAR.0), (D3DSAMP_ADDRESSU, D3DTADDRESS_WRAP.0), (D3DSAMP_ADDRESSV, D3DTADDRESS_WRAP.0), (D3DSAMP_SRGBTEXTURE, 0), (D3DSAMP_MAXANISOTROPY, 8)] {
                    device.SetSamplerState(0, what, value as u32)?;
                }
                device.SetTexture(0, sheet)?;
            }
            done = done.and_then(|()| device.DrawPrimitiveUP(D3DPT_TRIANGLELIST, some.len() as u32 / 3, some.as_ptr().cast::<c_void>(), size_of::<sprites::Corner>() as u32));
        }
        if sorts {
            device.SetRenderState(D3DRS_ZENABLE, 0)?;
            device.SetRenderState(D3DRS_ZWRITEENABLE, 0)?;
            device.SetDepthStencilSurface(None)?;
            device.SetRenderTarget(1, None)?;
        }
        if through {
            device.SetRenderState(D3DRS_ALPHABLENDENABLE, 0)?;
        }
        device.SetVertexDeclaration(&self.layout)?;
        device.SetVertexShader(&self.vertex)?;
        done
    }

    /// For whoever makes the effects: what `tools/shaders.py` wrote a moment ago is taken at once, while the game runs (DCUO_SHADERS: its folder).
    unsafe fn freshen(&mut self) {
        static FOLDER: std::sync::LazyLock<Option<std::path::PathBuf>> = std::sync::LazyLock::new(|| std::env::var_os("DCUO_SHADERS").map(Into::into));
        let Some(folder) = FOLDER.as_ref().filter(|_| self.pictures % 90 == 0) else { return };
        for (n, name) in NAMES.iter().enumerate() {
            let file = folder.join(format!("{name}.cso"));
            let Some(when) = std::fs::metadata(&file).and_then(|about| about.modified()).ok().filter(|when| self.fresh.is_none_or(|last| *when > last)) else { continue };
            self.newest = self.newest.max(Some(when));
            let Some(code) = std::fs::read(&file).ok().filter(|code| code.len() > 100 && self.fresh.is_some()) else { continue };
            let words: Vec<u32> = code.chunks_exact(4).map(|four| u32::from_le_bytes([four[0], four[1], four[2], four[3]])).collect();
            match self.device.CreatePixelShader(words.as_ptr()) {
                Ok(shader) => self.pixel[n] = Some(shader),
                Err(why) => crate::graphics::note(&format!("the card refuses the new {name}: {why}")),
            }
        }
        self.fresh = self.newest.or(self.fresh);
    }

    /// Brings one that others made onto the card.
    unsafe fn brought(&self, built: &crate::models::Built) -> Result<Brought> {
        let (corners, numbers, mut buffer, mut order) = (built.corners(), built.numbers(), None, None);
        self.device.CreateVertexBuffer(corners.len() as u32, D3DUSAGE_WRITEONLY as u32, 0, D3DPOOL_DEFAULT, &mut buffer, std::ptr::null_mut::<HANDLE>())?;
        self.device.CreateIndexBuffer(numbers.len() as u32, D3DUSAGE_WRITEONLY as u32, D3DFMT_INDEX32, D3DPOOL_DEFAULT, &mut order, std::ptr::null_mut::<HANDLE>())?;
        let (buffer, order) = (buffer.ok_or(E_FAIL)?, order.ok_or(E_FAIL)?);
        let mut to = std::ptr::null_mut();
        buffer.Lock(0, 0, &mut to, 0)?;
        std::ptr::copy_nonoverlapping(corners.as_ptr(), to.cast::<u8>(), corners.len());
        buffer.Unlock()?;
        order.Lock(0, 0, &mut to, 0)?;
        std::ptr::copy_nonoverlapping(numbers.as_ptr(), to.cast::<u8>(), numbers.len());
        order.Unlock()?;
        Ok(Brought { buffer, order, many: (corners.len() / crate::models::CORNER) as u32 })
    }

    /// Brings what these need onto the card, a little in every picture, or that would stop for a moment.
    unsafe fn brings(&self, all: &[crate::models::Placed]) {
        let (mut there, mut surfaces) = (self.models.borrow_mut(), self.surfaces.borrow_mut());
        let started = std::time::Instant::now();
        for one in all {
            let key = std::ptr::from_ref(one.built) as usize;
            if there.contains_key(&key) {
                continue;
            }
            for n in one.built.parts.iter().flat_map(|part| [part.picture, part.feels]).flatten() {
                if started.elapsed().as_millis() >= 10 {
                    return;
                }
                surfaces.entry(n).or_insert_with(|| Self::sheet(&self.device, crate::models::picture(n)).ok());
            }
            let brought = self.brought(one.built);
            if let Err(why) = &brought {
                crate::graphics::note(&format!("the card doesn't take {}: {why}", one.built.name));
            }
            there.insert(key, brought.ok());
        }
    }

    /// The water in the streets goes on by as many steps as time has passed. Says where it is then.
    unsafe fn waves(&self, more: &More, rain: f32) -> Result<Option<&IDirect3DTexture9>> {
        let (Some(both), Some(pond)) = (&self.pond, &more.pond) else { return Ok(None) };
        let size = crate::pond::SIDE as f32;
        for n in 0..pond.steps.max(u32::from(pond.gone != [0.; 2])) {
            let gone = if n == 0 { pond.gone } else { [0.; 2] };
            self.four(25, [gone[0] / size, gone[1] / size, rain, ((self.pictures * 3 + n) % 283) as f32])?;
            for k in 0..crate::pond::STIRS {
                self.four(32 + k as u32, pond.stirs.get(k).copied().filter(|_| n == 0).unwrap_or([-9., -9., 1e6, 0.]))?;
            }
            let now = self.pond_now.get();
            self.on(Ps::ps_waves, &both[1 - now], &[Some((&both[now].texture, false))])?;
            self.pond_now.set(1 - now);
        }
        Ok(Some(&both[self.pond_now.get()].texture))
    }

    /// Draws models: first all that is solid, or the glass over it. `turned`: which rows bring one before the camera. `plain`: without its surface.
    unsafe fn models(&self, all: &mut dyn Iterator<Item = &crate::models::Placed>, glass: bool, plain: bool, turned: &dyn Fn(&[[f32; 4]; 3]) -> [[f32; 4]; 3]) -> Result<()> {
        use crate::models::{BAKED, CORNER, GLASS, HOLES, WITHIN};
        let device = &self.device;
        let (there, surfaces) = (self.models.borrow(), self.surfaces.borrow());
        let yes = |is: bool| if is { 1. } else { 0. };
        for one in all {
            let Some(Some(brought)) = there.get(&(std::ptr::from_ref(one.built) as usize)) else { continue };
            if glass && one.built.parts.iter().all(|part| part.what & GLASS == 0) {
                continue;
            }
            device.SetStreamSource(0, &brought.buffer, 0, CORNER as u32)?;
            device.SetIndices(&brought.order)?;
            device.SetVertexShaderConstantF(10, turned(&one.rows).as_ptr().cast(), 3)?;
            device.SetVertexShaderConstantF(22, one.turns.as_ptr().cast(), 3)?;
            let wheels = crate::models::wheels(&one.built.name).filter(|_| one.coat.rolls != 0.);
            device.SetVertexShaderConstantF(13, wheels.unwrap_or([0., 0., 0., 1e9]).as_ptr(), 1)?;
            device.SetVertexShaderConstantF(14, [one.coat.rolls.sin(), one.coat.rolls.cos(), 0., 0.].as_ptr(), 1)?;
            let paint = one.coat.paint.zip(crate::models::own_paint(&one.built.name));
            let [was, now] = paint.map_or([[0.; 3]; 2], |(now, was)| [was, now.map(f32::sqrt)]);
            self.four(58, [was[0], was[1], was[2], if one.hurt > 0. { -one.hurt } else { yes(paint.is_some()) }])?;
            self.four(59, [now[0], now[1], now[2], one.coat.there])?;
            for (n, part) in one.built.parts.iter().enumerate().filter(|(_, part)| (part.what & GLASS != 0) == glass && (part.what & WITHIN == 0 || one.away < 4500.)) {
                let whole = [[part.first, part.many]];
                let runs = one.only.as_ref().map_or(&whole[..], |only| only.get(n).map_or(&[][..], Vec::as_slice));
                if runs.is_empty() {
                    continue;
                }
                let of = |n: Option<usize>| n.and_then(|n| surfaces.get(&n)?.as_ref());
                let (picture, feels) = (of(part.picture), of(part.feels).filter(|_| !plain && one.away < 9000.));
                if let Some(picture) = picture {
                    device.SetTexture(0, picture)?;
                }
                if let Some(feels) = feels {
                    device.SetTexture(2, feels)?;
                }
                // Without its surface it is as rough as most are.
                let (rough, metal) = if part.feels.is_some() && feels.is_none() { (0.7, 0.) } else { (part.rough, part.metal) };
                self.four(31, [rough, metal, yes(feels.is_some()), yes(part.what & BAKED != 0)])?;
                self.four(26, [yes(picture.is_some()), yes(part.what & HOLES != 0), yes(glass), if one.indoors { -one.bright } else { one.bright }])?;
                for [first, many] in runs {
                    device.DrawIndexedPrimitive(D3DPT_TRIANGLELIST, 0, 0, brought.many, *first, many / 3)?;
                }
            }
        }
        Ok(())
    }

    /// Draws what others made, with pictures on it: first all that is solid, then glass over it. `clears`: nothing of ours is in this picture yet.
    unsafe fn placed(&self, to: &IDirect3DTexture9, deep: &IDirect3DTexture9, more: &More, clears: bool, mirrors: f32) -> Result<()> {
        let (device, all) = (&self.device, &more.built.2);
        self.brings(all);
        for (n, (at, ink)) in more.lamps.iter().enumerate() {
            self.four(32 + n as u32, *at)?;
            self.four(48 + n as u32, *ink)?;
        }
        for (n, feet) in crate::scene::feet().into_iter().enumerate() {
            self.four(27 + n as u32, feet)?;
        }
        let pictures = |stage: u32, on: bool| -> Result<()> {
            for (what, value) in [(D3DSAMP_MINFILTER, if on { D3DTEXF_ANISOTROPIC.0 } else { D3DTEXF_LINEAR.0 }), (D3DSAMP_MAGFILTER, D3DTEXF_LINEAR.0), (D3DSAMP_MIPFILTER, if on { D3DTEXF_LINEAR.0 } else { D3DTEXF_NONE.0 }), (D3DSAMP_ADDRESSU, if on { D3DTADDRESS_WRAP.0 } else { D3DTADDRESS_CLAMP.0 }),
                (D3DSAMP_ADDRESSV, if on { D3DTADDRESS_WRAP.0 } else { D3DTADDRESS_CLAMP.0 }), (D3DSAMP_SRGBTEXTURE, 0), (D3DSAMP_MAXANISOTROPY, 8), (D3DSAMP_MIPMAPLODBIAS, 0), (D3DSAMP_MAXMIPLEVEL, 0)] {
                device.SetSamplerState(stage, what, value as u32)?;
            }
            Ok(())
        };
        let begins = |size: (u32, u32), shader: Ps| -> Result<()> {
            let size = [1. / size.0 as f32, 1. / size.1 as f32, size.0 as f32, size.1 as f32];
            self.four(0, size)?;
            device.SetVertexShaderConstantF(0, size.as_ptr(), 1)?;
            device.SetVertexDeclaration(&self.model.1)?;
            device.SetVertexShader(&self.model.0)?;
            device.SetPixelShader(self.pixel[shader as usize].as_ref())?;
            for (state, value) in [(D3DRS_ZENABLE, 1), (D3DRS_ZWRITEENABLE, 1), (D3DRS_ZFUNC, D3DCMP_LESSEQUAL.0 as u32)] {
                device.SetRenderState(state, value)?;
            }
            Ok(())
        };
        pictures(0, true)?;
        // A smooth floor: first the room as it hangs below it, with every place turned over at the floor.
        let floor = more.room.map(|high| high - more.camera.at[2]);
        let mirror = self.flipped.as_ref().zip(floor).filter(|_| mirrors > 0. && self.has(Ps::ps_flipped));
        self.four(9, [floor.unwrap_or(-1e9), mirrors, if mirror.is_some() { 1. } else { 0. }, 0.])?;
        if let Some(((below, own), floor)) = mirror {
            device.SetTexture(3, None)?;
            device.SetRenderTarget(0, &below.surface)?;
            device.SetDepthStencilSurface(own)?;
            device.Clear(0, std::ptr::null(), (D3DCLEAR_ZBUFFER | D3DCLEAR_TARGET) as u32, 0xff00_0000, 1., 0)?;
            begins(below.size, Ps::ps_flipped)?;
            let camera = &more.camera;
            let ways = [camera.right[2] * camera.lens[0], camera.up[2] * camera.lens[1], camera.ahead[2]];
            self.models(&mut all.iter().filter(|one| one.indoors), false, true, &|rows| {
                let mut high: [f32; 4] = std::array::from_fn(|k| rows[0][k] / camera.lens[0] * camera.right[2] + rows[1][k] / camera.lens[1] * camera.up[2] + rows[2][k] * camera.ahead[2]);
                high[3] -= floor;
                std::array::from_fn(|n| std::array::from_fn(|k| rows[n][k] - 2. * ways[n] * high[k]))
            })?;
            device.SetTexture(3, &below.texture)?;
            pictures(3, false)?;
        }
        device.SetRenderTarget(0, &to.GetSurfaceLevel(0)?)?;
        for (what, value) in [(D3DSAMP_MINFILTER, D3DTEXF_POINT.0), (D3DSAMP_MAGFILTER, D3DTEXF_POINT.0), (D3DSAMP_MIPFILTER, D3DTEXF_NONE.0), (D3DSAMP_ADDRESSU, D3DTADDRESS_CLAMP.0), (D3DSAMP_ADDRESSV, D3DTADDRESS_CLAMP.0), (D3DSAMP_SRGBTEXTURE, 0)] {
            device.SetSamplerState(1, what, value as u32)?;
        }
        device.SetTexture(1, deep)?;
        pictures(2, true)?;
        if let Some(whole) = &self.whole {
            device.SetRenderTarget(1, &whole.surface)?;
        }
        let mut own = self.solid_deep.borrow_mut();
        if own.is_none() {
            device.CreateDepthStencilSurface(self.size.0, self.size.1, D3DFMT_D24S8, D3DMULTISAMPLE_NONE, 0, true, &mut *own, std::ptr::null_mut::<HANDLE>())?;
        }
        device.SetDepthStencilSurface(own.as_ref())?;
        if clears {
            device.Clear(0, std::ptr::null(), D3DCLEAR_ZBUFFER as u32, 0, 1., 0)?;
        }
        self.has_solid.set(true);
        begins(self.size, Ps::ps_model)?;
        let mut done = self.models(&mut all.iter(), false, false, &|rows| *rows);
        // Glass doesn't count as something that stands there.
        for (state, value) in [(D3DRS_ZWRITEENABLE, 0), (D3DRS_COLORWRITEENABLE1, 0), (D3DRS_ALPHABLENDENABLE, 1), (D3DRS_BLENDOP, D3DBLENDOP_ADD.0 as u32), (D3DRS_SRCBLEND, D3DBLEND_ONE.0 as u32), (D3DRS_DESTBLEND, D3DBLEND_INVSRCALPHA.0 as u32)] {
            device.SetRenderState(state, value)?;
        }
        done = done.and_then(|()| self.models(&mut all.iter().rev().filter(|one| one.away < 12_000.), true, false, &|rows| *rows));
        for (state, value) in [(D3DRS_ALPHABLENDENABLE, 0), (D3DRS_ZENABLE, 0), (D3DRS_ZWRITEENABLE, 0), (D3DRS_COLORWRITEENABLE1, 15)] {
            device.SetRenderState(state, value)?;
        }
        device.SetRenderTarget(1, None)?;
        device.SetDepthStencilSurface(None)?;
        device.SetStreamSource(0, None, 0, 0)?;
        device.SetIndices(None)?;
        device.SetVertexDeclaration(&self.layout)?;
        device.SetVertexShader(&self.vertex)?;
        done
    }

    pub fn fits(&self, device: &IDirect3DDevice9, size: (u32, u32)) -> bool {
        self.size == size && self.device.as_raw() == device.as_raw()
    }

    fn has(&self, shader: Ps) -> bool {
        self.pixel[shader as usize].is_some()
    }

    fn all(&self) -> RECT {
        RECT { left: 0, top: 0, right: self.size.0 as i32, bottom: self.size.1 as i32 }
    }

    unsafe fn four(&self, at: u32, values: [f32; 4]) -> Result<()> {
        self.device.SetPixelShaderConstantF(at, values.as_ptr(), 1)
    }

    /// One step: draws all of `to`. `from`: the pictures it reads, and whether it may read between their pixels.
    unsafe fn step(&self, shader: Ps, to: &IDirect3DSurface9, size: (u32, u32), from: &[Option<(&IDirect3DTexture9, bool)>]) -> Result<()> {
        let device = &self.device;
        device.SetRenderTarget(0, to)?;
        // All of it, or the part of DCUO's picture that is seen.
        device.SetViewport(&D3DVIEWPORT9 { X: 0, Y: 0, Width: size.0, Height: size.1, MinZ: 0., MaxZ: 1. })?;
        for (stage, texture) in from.iter().enumerate() {
            let stage = stage as u32;
            match texture {
                Some((texture, between)) => {
                    let filter = if *between { D3DTEXF_LINEAR } else { D3DTEXF_POINT }.0 as u32;
                    device.SetTexture(stage, *texture)?;
                    for (what, value) in [(D3DSAMP_MINFILTER, filter), (D3DSAMP_MAGFILTER, filter), (D3DSAMP_MIPFILTER, 0), (D3DSAMP_ADDRESSU, D3DTADDRESS_CLAMP.0 as u32), (D3DSAMP_ADDRESSV, D3DTADDRESS_CLAMP.0 as u32), (D3DSAMP_SRGBTEXTURE, 0), (D3DSAMP_MIPMAPLODBIAS, 0)] {
                        device.SetSamplerState(stage, what, value)?;
                    }
                }
                None => device.SetTexture(stage, None)?,
            }
        }
        let size4 = [1. / size.0 as f32, 1. / size.1 as f32, size.0 as f32, size.1 as f32];
        self.four(0, size4)?;
        device.SetVertexShaderConstantF(0, size4.as_ptr(), 1)?;
        device.SetPixelShader(self.pixel[shader as usize].as_ref())?;
        device.DrawPrimitiveUP(D3DPT_TRIANGLELIST, 1, TRIANGLE.as_ptr().cast::<c_void>(), size_of::<Vertex>() as u32)
    }

    unsafe fn on(&self, shader: Ps, to: &Target, from: &[Option<(&IDirect3DTexture9, bool)>]) -> Result<()> {
        self.step(shader, &to.surface, to.size, from)
    }

    unsafe fn states(&self) -> Result<()> {
        let device = &self.device;
        for (state, value) in [
            (D3DRS_ZENABLE, 0), (D3DRS_ZWRITEENABLE, 0), (D3DRS_CULLMODE, D3DCULL_NONE.0), (D3DRS_FILLMODE, D3DFILL_SOLID.0), (D3DRS_STENCILENABLE, 0), (D3DRS_ALPHATESTENABLE, 0),
            (D3DRS_ALPHABLENDENABLE, 0), (D3DRS_SEPARATEALPHABLENDENABLE, 0), (D3DRS_SRGBWRITEENABLE, 0), (D3DRS_COLORWRITEENABLE, 15), (D3DRS_SCISSORTESTENABLE, 0), (D3DRS_CLIPPLANEENABLE, 0),
            (D3DRS_CLIPPING, 1), (D3DRS_FOGENABLE, 0), (D3DRS_LIGHTING, 0), (D3DRS_DEPTHBIAS, 0), (D3DRS_SLOPESCALEDEPTHBIAS, 0), (D3DRS_MULTISAMPLEANTIALIAS, 0),
        ] {
            device.SetRenderState(state, value as u32)?;
        }
        device.SetVertexDeclaration(&self.layout)?;
        device.SetVertexShader(&self.vertex)
    }

    /// Runs `work` and leaves everything about the device as the game had it.
    unsafe fn aside(device: &IDirect3DDevice9, own_scene: bool, work: impl FnOnce() -> Result<()>) -> Result<()> {
        let before = device.CreateStateBlock(D3DSBT_ALL)?;
        let targets: Vec<Option<IDirect3DSurface9>> = (0..4).map(|n| device.GetRenderTarget(n).ok()).collect();
        let depth = device.GetDepthStencilSurface().ok();
        let mut view = D3DVIEWPORT9::default();
        let has_view = device.GetViewport(&mut view).is_ok();
        for n in (1..4).filter(|n| targets[*n as usize].is_some()) {
            device.SetRenderTarget(n, None)?;
        }
        device.SetDepthStencilSurface(None)?;
        if own_scene {
            device.BeginScene()?;
        }
        let done = work();
        if own_scene {
            device.EndScene()?;
        }
        for stage in 0..6 {
            device.SetTexture(stage, None)?;
        }
        for (n, target) in targets.iter().enumerate() {
            if let Some(target) = target {
                device.SetRenderTarget(n as u32, target)?;
            }
        }
        device.SetDepthStencilSurface(depth.as_ref())?;
        before.Apply()?;
        if has_view {
            device.SetViewport(&view)?;
        }
        done
    }

    /// Keeps the depth of the scene as it is now: the game is about to wipe it.
    pub unsafe fn keep_depth(&self, from: &IDirect3DTexture9, to: &IDirect3DTexture9, size: (u32, u32)) -> Result<()> {
        let surface = to.GetSurfaceLevel(0)?;
        Self::aside(&self.device, false, || {
            self.states()?;
            self.step(Ps::ps_depth, &surface, size, &[Some((from, false))])
        })
    }

    unsafe fn parts(&mut self, look: &Look, deep: bool, more: &More) -> Result<()> {
        let device = self.device.clone();
        let half = |size: (u32, u32)| (size.0.div_ceil(2), size.1.div_ceil(2));
        if deep && self.whole.is_none() && self.has(Ps::ps_deep) && !(more.built.0.is_empty() && more.built.2.is_empty()) {
            self.whole = Some(Target::new(&device, self.size, D3DFMT_R32F)?);
        }
        if deep && self.flipped.is_none() && more.room.is_some() && look.reflect > 0. && look.corners == 2 {
            let (size, mut own) = (half(self.size), None);
            device.CreateDepthStencilSurface(size.0, size.1, D3DFMT_D24S8, D3DMULTISAMPLE_NONE, 0, true, &mut own, std::ptr::null_mut::<HANDLE>())?;
            self.flipped = Some((Target::any(&device, size, PRECISE)?, own.ok_or(E_FAIL)?));
        }
        if let (None, Some(pond), true) = (&self.pond, &more.pond, look.corners > 0 && self.has(Ps::ps_waves)) {
            if pond.steps > 0 {
                let size = (crate::pond::SIDE, crate::pond::SIDE);
                let both = [Target::any(&device, size, &[D3DFMT_A16B16G16R16F, D3DFMT_A32B32G32R32F])?, Target::any(&device, size, &[D3DFMT_A16B16G16R16F, D3DFMT_A32B32G32R32F])?];
                for one in &both {
                    device.ColorFill(&one.surface, std::ptr::null(), 0)?;
                }
                self.pond = Some(both);
            }
        }
        if deep && self.beams.is_none() && look.beams > 0. {
            let size = half(self.size);
            self.beams = Some([Target::any(&device, size, PRECISE)?, Target::any(&device, size, PRECISE)?]);
        }
        let fine = look.corners == 2;
        if deep && look.corners > 0 && self.shade.as_ref().is_none_or(|shade| shade.0 != fine) {
            let size = if fine { self.size } else { half(self.size) };
            self.shade = None;
            self.shade = Some((fine, [Target::any(&device, size, PRECISE)?, Target::any(&device, size, PRECISE)?]));
        }
        if deep && look.corners > 0 && self.around.is_none() {
            let size = half(self.size);
            let precise = &[D3DFMT_A16B16G16R16F, D3DFMT_A32B32G32R32F];
            self.around = Some([Target::any(&device, size, precise)?, Target::any(&device, half(size), precise)?]);
        }
        if look.glow > 0. && self.glow.is_empty() {
            let mut size = self.size;
            for _ in 0..GLOWS {
                size = half(size);
                self.glow.push((Target::any(&device, size, PRECISE)?, Target::any(&device, size, PRECISE)?));
            }
        }
        Ok(())
    }

    /// All effects, on the picture in `screen`.
    pub unsafe fn run(&mut self, screen: &IDirect3DSurface9, deep: Option<Deep>, look: &Look, more: More, own_scene: bool, probe: bool) -> Result<()> {
        self.freshen();
        self.parts(look, deep.is_some(), &more)?;
        if let Some(cost) = self.clocks.iter_mut().filter(|clock| clock.asked).find_map(|clock| clock.read()) {
            self.cost = if self.cost == 0. { cost } else { self.cost * 0.95 + cost * 0.05 };
        }
        let clock = self.clocks.iter().position(|clock| !clock.asked);
        if let Some(clock) = clock {
            let clock = &self.clocks[clock];
            clock.all.Issue(D3DISSUE_BEGIN)?;
            clock.rate.Issue(D3DISSUE_END)?;
            clock.from.Issue(D3DISSUE_END)?;
        }
        let device = self.device.clone();
        self.pictures = self.pictures.wrapping_add(1);
        if more.weather.is_some() && self.eye.is_none() {
            let small = Target::new(&device, PROBES, D3DFMT_A8R8G8B8)?;
            let mut memory = None;
            device.CreateOffscreenPlainSurface(PROBES.0, PROBES.1, D3DFMT_A8R8G8B8, D3DPOOL_SYSTEMMEM, &mut memory, std::ptr::null_mut())?;
            self.eye = Some((small, memory.ok_or(E_FAIL)?));
        }
        // Looked at some pictures after it was drawn: then nobody has to wait for the graphics card.
        if let (Some(eye), 6) = (&self.eye, self.pictures % 12) {
            if self.pictures > 12 {
                self.look_at_sky(eye)?;
            }
        }
        if !more.built.0.is_empty() && self.ground.is_none() {
            self.ground = Some(crate::scene::ground().iter().map(|file| Self::sheet(&device, file)).collect::<Result<Vec<_>>>().unwrap_or_default());
        }
        if !more.flats.is_empty() && self.sheets.is_none() {
            self.sheets = Some(sprites::files().and_then(|files| files.iter().map(|file| Self::sheet(&device, file)).collect::<Result<Vec<_>>>().ok()).unwrap_or_default());
        }
        if self.energy.is_none() && more.flats.iter().any(|flat| flat.sheet == crate::energy::SHEET) {
            self.energy = crate::energy_art::file().and_then(|file| Self::sheet(&device, file).ok());
        }
        if let Some(day) = &more.day {
            if self.day.is_none() {
                let (small, precise) = ((self.size.0.div_ceil(8), self.size.1.div_ceil(8)), &[D3DFMT_A16B16G16R16F, D3DFMT_A32B32G32R32F]);
                self.day = Some(Day { around: [Target::any(&device, small, precise)?, Target::any(&device, small, precise)?], made: Target::any(&device, self.size, PRECISE)?, skies: [None, None], houses: None, domes: [None, None] });
            }
            if let Some(parts) = &mut self.day {
                let which = usize::from(!day.night);
                if parts.skies[which].is_none() {
                    parts.skies[which] = Some(Self::sky(&device, SKIES[which])?);
                }
                if day.hours.is_none() && parts.domes[which].is_none() {
                    parts.domes[which] = dome::picture(which).map(|picture| Self::dome(&device, picture?).ok());
                }
                if day.night && parts.houses.is_none() {
                    let (wide, tall, _) = houses_lie();
                    parts.houses = Some(Self::map(&device, wide, tall, &houses())?);
                }
            }
        }
        if more.space.is_some() && self.around_us.is_none() {
            self.around_us = Some(space::files().and_then(|files| files.iter().map(|file| Self::sheet(&device, file)).collect::<Result<Vec<_>>>().ok()).unwrap_or_default());
        }
        if let Some(water) = more.water.as_ref().filter(|water| self.sea.as_ref().is_none_or(|sea| sea.0 != water.sea.number)) {
            self.sea = Some((water.sea.number, Self::chart(&device, &water.sea)?));
        }
        let mut seen = None;
        let me = &*self;
        Self::aside(&device, own_scene, || {
            if let (Some((small, _)), 0, Some(deep)) = (&me.eye, me.pictures % 12, &deep) {
                me.four(1, [more.camera.nearest, USED, 1., 1.])?;
                me.four(2, deep.part)?;
                device.StretchRect(screen, &me.all(), &me.copy.surface, std::ptr::null(), D3DTEXF_NONE)?;
                me.states()?;
                me.on(Ps::ps_eye, small, &[Some((&me.copy.texture, true)), Some((deep.texture, false))])?;
            }
            me.effects(screen, deep.as_ref(), look, &more)?;
            if let (true, Some(deep)) = (probe, &deep) {
                me.four(2, deep.part)?;
                seen = me.look_at_depth(deep, PROBES).ok();
            }
            Ok(())
        })?;
        if seen.is_some() {
            self.probe = seen;
        }
        if let Some(clock) = clock {
            let clock = &mut self.clocks[clock];
            clock.to.Issue(D3DISSUE_END)?;
            clock.all.Issue(D3DISSUE_END)?;
            clock.asked = true;
        }
        Ok(())
    }

    unsafe fn effects(&self, screen: &IDirect3DSurface9, deep: Option<&Deep>, look: &Look, more: &More) -> Result<()> {
        let device = &self.device;
        device.StretchRect(screen, &self.all(), &self.copy.surface, std::ptr::null(), D3DTEXF_NONE)?;
        self.states()?;
        let camera = more.camera;
        self.four(1, [camera.nearest, USED, 1. / camera.lens[0], 1. / camera.lens[1]])?;
        self.four(2, deep.map_or([1., 1., 0., 0.], |deep| deep.part))?;
        self.four(3, [REACH, look.corner_strength, if look.bounce { 1. } else { 0. }, 0.])?;
        self.four(4, [look.glow, look.colour, look.contrast, look.ink])?;
        self.four(5, [look.sharp, look.edges, if look.soft { 0.011 } else { 0. }, 1400.])?;
        // Which way is up, for what lies flat (`calm`).
        for (at, axis) in [(10, camera.right), (11, camera.up), (12, camera.ahead)] {
            self.four(at, [axis[0], axis[1], axis[2], 0.])?;
        }
        let mut now = &self.copy.texture;
        let mut depth = deep.map(|deep| (deep.texture, false));
        // Another time of day comes first: everything else is then done with that picture.
        if let (Some(day), Some(parts), Some(_)) = (&more.day, &self.day, depth) {
            let near = camera.at.map(|v| v.rem_euclid(81920.));
            self.four(13, [near[0], near[1], near[2], 0.])?;
            let stands: [f32; 3] = std::array::from_fn(|n| more.hero.map_or(0., |hero| hero[n] - camera.at[n]));
            self.four(22, [stands[0], stands[1], stands[2], if more.hero.is_some() { 1. } else { 0. }])?;
            let (rain, time) = more.weather.map_or((0., 0.), |sky| (sky.0.rain, sky.0.time));
            self.four(25, [day.much, day.turn, rain, time])?;
            self.four(26, day.from)?;
            let (wide, tall, corner) = houses_lie();
            let (wide, tall) = (wide as f32 * 600., tall as f32 * 600.);
            self.four(27, [(camera.at[0] - corner[0]) / wide, (camera.at[1] - corner[1]) / tall, 1. / wide, 1. / tall])?;
            let dome = parts.domes[usize::from(!day.night)].as_ref().and_then(Option::as_ref).filter(|_| day.hours.is_none());
            self.four(29, [if dome.is_some() { 1. } else { 0. }, 0., 0., 0.])?;
            self.four(28, match day.hours {
                _ if day.night => [camera.at[0], camera.at[1], camera.at[2], if day.houses { 1. } else { 0. }],
                Some([noon, morning]) => [noon, morning, 0., 0.],
                None => [day.low, 0., 0., 0.],
            })?;
            for (n, lamp) in day.lamps.iter().enumerate() {
                self.four(32 + n as u32, *lamp)?;
            }
            let [one, two] = &parts.around;
            self.four(6, [1. / self.size.0 as f32, 1. / self.size.1 as f32, 0., 0.])?;
            self.on(Ps::ps_around, one, &[Some((now, true)), depth])?;
            for (from, to, way) in [(one, two, [1. / one.size.0 as f32, 0., 0., 0.]), (two, one, [0., 1. / one.size.1 as f32, 0., 0.])] {
                self.four(6, way)?;
                self.on(Ps::ps_wide, to, &[Some((&from.texture, true))])?;
            }
            let sky = parts.skies[usize::from(!day.night)].as_ref().map(|sky| (sky, true));
            self.on(if day.night { Ps::ps_night } else if day.hours.is_some() { Ps::ps_hour } else if day.much > 0.004 { Ps::ps_day } else { Ps::ps_lit }, &parts.made, &[Some((now, false)), depth, sky, Some((&one.texture, true)), parts.houses.as_ref().filter(|_| day.night).map(|map| (map, false)), dome.map(|dome| (dome, true))])?;
            now = &parts.made.texture;
        }
        let mut next = 0;
        let mut then = |shader: Ps, now: &mut &'_ IDirect3DTexture9, more: [Option<(&IDirect3DTexture9, bool)>; 3]| -> Result<()> {
            let to = &self.steps[next];
            self.on(shader, to, &[Some((*now, true)), more[0], more[1], more[2]])?;
            // The two take turns, so no step reads what it writes.
            *now = std::mem::transmute::<&IDirect3DTexture9, &IDirect3DTexture9>(&to.texture);
            next = 1 - next;
            Ok(())
        };
        // Where the light comes from by now: the moon, the sun over Gotham, or where DCUO's own stands over Metropolis.
        let sun = more.day.as_ref().filter(|day| day.hours.is_none()).map_or([0.53, -0.648, 0.547, 1.], |day| [day.from[0], day.from[1], day.from[2], day.much]);
        let bright = more.built.1;
        let glare = if more.day.as_ref().is_some_and(|day| day.night) { [0.10, 0.15, 0.27] } else { [0.35 + 0.65 * bright, 0.32 + 0.56 * bright, 0.30 + 0.42 * bright] };
        let rain = more.weather.map_or((0., 0., 0.), |(sky, ..)| (sky.rain * sky.outside, sky.wet * (0.25 + 0.75 * sky.outside), sky.time));
        let near = camera.at.map(|v| v.rem_euclid(81920.));
        self.four(13, [near[0], near[1], near[2], look.reflect])?;
        self.four(57, [rain.1, rain.0, rain.2, 0.])?;
        for n in 0..crate::pond::BODIES {
            self.four(60 + n as u32, more.pond.as_ref().map_or([0., 0., 1e9, 1000.], |pond| pond.bodies[n]))?;
        }
        for (n, (at, ink)) in more.lamps.iter().enumerate() {
            self.four(32 + n as u32, *at)?;
            self.four(48 + n as u32, *ink)?;
        }
        if look.surface > 0. && depth.is_some() && more.room.is_none() && self.has(Ps::ps_surface) {
            // What shone in the picture before this one: its light falls on what is near it now.
            let shone = self.glow.get(2).filter(|_| look.glow > 0. && self.pictures > 2);
            self.four(25, [look.surface, bright, if more.lamps.iter().any(|one| one.0[3] > 0.) { 1. } else { 0. }, 0.])?;
            self.four(26, sun)?;
            self.four(27, [glare[0], glare[1], glare[2], if shone.is_some() { 1. } else { 0. }])?;
            then(Ps::ps_surface, &mut now, [depth, shone.map(|one| (&one.1.texture, true)), None])?;
        }
        if more.room.is_some() && depth.is_some() && self.has(Ps::ps_room) {
            // Who is in a room stands in the light of its lamps, not in that of the sky: the game doesn't know of the room.
            then(Ps::ps_room, &mut now, [depth, None, None])?;
        }
        // Our own things come before all the rest, and into the depth: then light, shade, rain and mirrors take them for a part of the world.
        self.has_solid.set(false);
        if let (Some((theirs, _)), false) = (depth, more.built.0.is_empty() && more.built.2.is_empty()) {
            if let Some(whole) = &self.whole {
                self.on(Ps::ps_deep, whole, &[None, depth])?;
            }
            if !more.built.0.is_empty() && self.has(Ps::ps_built) {
                self.four(25, [more.built.1, if self.ground.as_ref().is_some_and(|all| all.len() == crate::scene::GROUND) { 1. } else { 0. }, 0., 0.])?;
                self.solid(Ps::ps_built, now, theirs, &more.built.0)?;
            }
            if !more.built.2.is_empty() && self.has(Ps::ps_model) {
                self.four(25, [more.built.1, crate::view::cut(), 0., 0.])?;
                self.placed(now, theirs, more, !self.has_solid.get(), if look.corners == 2 { look.reflect.min(1.2) } else { 0. })?;
            }
            if let Some(whole) = &self.whole {
                depth = Some((&whole.texture, false));
                self.four(2, [1., 1., 0., 0.])?;
            }
        }
        if let (false, Some((deep, _)), true) = (more.cars.0.is_empty(), depth, self.has(Ps::ps_car)) {
            for (at, axis) in [(10, camera.right), (11, camera.up), (12, camera.ahead)] {
                self.four(at, [axis[0], axis[1], axis[2], 0.])?;
            }
            self.four(25, [more.cars.1, 0., 0., 0.])?;
            self.solid(Ps::ps_car, now, deep, &more.cars.0)?;
        }
        // The shading is worked out from the untouched picture.
        let shade = match (&self.shade, &self.around, depth) {
            (Some((fine, [one, two])), Some([close, wide]), Some(_)) if look.corners > 0 => {
                self.four(6, [1. / self.size.0 as f32, 1. / self.size.1 as f32, 0., 0.])?;
                self.on(Ps::ps_gather, close, &[Some((now, true)), depth])?;
                self.four(6, [1. / close.size.0 as f32, 1. / close.size.1 as f32, 0., 0.])?;
                self.on(Ps::ps_smaller, wide, &[Some((&close.texture, false))])?;
                self.on(if *fine { Ps::ps_shade_high } else { Ps::ps_shade_low }, one, &[None, depth, Some((&close.texture, false)), Some((&wide.texture, false))])?;
                for (from, to, way) in [(one, two, [1. / one.size.0 as f32, 0., 0., 0.]), (two, one, [0., 1. / one.size.1 as f32, 0., 0.])] {
                    self.four(6, way)?;
                    self.on(Ps::ps_even, to, &[None, depth, Some((&from.texture, true))])?;
                }
                Some((&one.texture, true))
            }
            _ => None,
        };
        let mut glow = None;
        if look.glow > 0. {
            for (n, (down, _)) in self.glow.iter().enumerate() {
                let from = if n == 0 { now } else { &self.glow[n - 1].0.texture };
                self.four(6, [1. / down.size.0 as f32, 1. / down.size.1 as f32, if n == 0 && depth.is_some() { 1. } else { 0. }, 0.])?;
                self.on(if n == 0 { Ps::ps_bright } else { Ps::ps_down }, down, &[Some((from, true)), depth.filter(|_| n == 0)])?;
            }
            for n in (0..self.glow.len() - 1).rev() {
                let smaller = if n + 2 == self.glow.len() { &self.glow[n + 1].0 } else { &self.glow[n + 1].1 };
                self.four(6, [0.5 / smaller.size.0 as f32, 0.5 / smaller.size.1 as f32, 0.62, 0.])?;
                self.on(Ps::ps_up, &self.glow[n].1, &[Some((&self.glow[n].0.texture, true)), None, None, Some((&smaller.texture, true))])?;
            }
            glow = Some((&self.glow[0].1.texture, true));
        }
        if look.soft && depth.is_some() {
            then(Ps::ps_soft, &mut now, [depth, None, None])?;
        }
        if shade.is_some() || look.glow > 0. || look.colour != 0. || look.contrast != 0. || look.ink > 0. && depth.is_some() {
            // Without shading, a white picture stands for "open everywhere": the flat shader does without it.
            let deep_mix = shade.is_some();
            then(if deep_mix { Ps::ps_mix_deep } else { Ps::ps_mix_flat }, &mut now, [depth, shade, glow])?;
        }
        if let (Some((sky, reflect, fine)), Some(_)) = (more.weather, depth) {
            let three = |v: [f32; 3], last: f32| [v[0], v[1], v[2], last];
            self.four(10, three(camera.right, sky.time))?;
            self.four(11, three(camera.up, sky.rain * sky.outside))?;
            self.four(12, three(camera.ahead, sky.wet * (0.25 + 0.75 * sky.outside)))?;
            // Kept small: far from the world's middle a number has no room left for a centimetre.
            self.four(13, three(camera.at.map(|v| v.rem_euclid(81920.)), reflect))?;
            self.four(14, [sky.wind[0], sky.wind[1], sky.flash, sky.outside])?;
            // What is mirrored is the sky that is there now.
            let new = more.day.as_ref().map_or(([0.; 3], 0.), |day| (if day.night { [0.014, 0.019, 0.036] } else { [0.36, 0.50, 0.74] }, day.much));
            self.four(15, three(std::array::from_fn(|n| sky.sky[n] + (new.0[n] - sky.sky[n]) * new.1), 0.))?;
            self.four(16, [sky.bolt[0], sky.bolt[1], sky.bolt[2], sky.strike * sky.outside])?;
            self.four(18, [sky.blown[0], sky.blown[1], sky.blown[2], 0.])?;
            let water = self.waves(more, sky.rain * sky.outside)?;
            let pond = more.pond.as_ref().map_or([0.; 2], |pond| pond.middle);
            self.four(56, [pond[0], pond[1], crate::pond::SHARE, if water.is_some() { 1. } else { 0. }])?;
            // The nearest lamps: ours, and those of the city at night.
            let city = more.day.as_ref().filter(|day| day.night).map(|day| day.lamps.iter().filter(|lamp| lamp[3] > 0.).map(|lamp| ([lamp[0], lamp[1], lamp[2], 2.4 * lamp[3] * day.much], [1., 0.75, 0.48, 0.])).collect::<Vec<_>>()).unwrap_or_default();
            let hero = more.hero.map_or([0.; 3], |hero| std::array::from_fn(|n| hero[n] - camera.at[n]));
            let mut all: Vec<([f32; 4], [f32; 4])> = more.lamps.iter().filter(|one| one.0[3] > 0.).copied().chain(city).collect();
            all.sort_by(|a, b| { let far = |one: &[f32; 4]| (0..3).map(|n| (one[n] - hero[n]).powi(2)).sum::<f32>(); far(&a.0).total_cmp(&far(&b.0)) });
            for n in 0..4 {
                let (at, ink) = all.get(n).copied().unwrap_or(([0., 0., 1e6, 0.], [0.; 4]));
                self.four(72 + n as u32, at)?;
                self.four(76 + n as u32, ink)?;
            }
            then(if fine { Ps::ps_weather_high } else { Ps::ps_weather_low }, &mut now, [depth, water.map(|water| (water, true)), None])?;
            if sky.rain * sky.outside > 0.005 || sky.strike > 0.003 {
                then(Ps::ps_storm, &mut now, [depth, None, None])?;
            }
        }
        if let (Some(room), Some(_), Some(theirs), true) = (more.room, depth, deep, look.reflect > 0. && self.has(Ps::ps_floor)) {
            self.four(6, theirs.part)?;
            self.four(9, [room - camera.at[2], look.reflect.min(1.2), 0., 0.])?;
            then(Ps::ps_floor, &mut now, [depth, Some((theirs.texture, false)), None])?;
        }
        if let (Some([one, two]), Some(_), true) = (&self.beams, depth, look.beams > 0. && [Ps::ps_beams, Ps::ps_haze, Ps::ps_over].iter().all(|shader| self.has(*shader))) {
            for (at, axis) in [(10, camera.right), (11, camera.up), (12, camera.ahead)] {
                self.four(at, [axis[0], axis[1], axis[2], 0.])?;
            }
            for (n, (at, ink)) in more.lamps.iter().enumerate() {
                self.four(32 + n as u32, *at)?;
                self.four(48 + n as u32, *ink)?;
            }
            // Rain and clouds take the sun away, and in a room there is none.
            let open = if more.room.is_some() { 0. } else { more.weather.map_or(1., |sky| sky.0.outside * (1. - 0.85 * sky.0.rain)) };
            self.four(26, [sun[0], sun[1], sun[2], look.beams * open * if sun[3] > 0. { 1. } else { 0. }])?;
            self.four(27, [0.9 * glare[0], 0.85 * glare[1], 0.8 * glare[2], look.beams * if more.room.is_some() { 1.9 } else { 2.4 }])?;
            self.on(Ps::ps_beams, one, &[Some((now, true)), depth])?;
            for (from, to, way) in [(one, two, [1. / one.size.0 as f32, 0., 0., 0.]), (two, one, [0., 1. / one.size.1 as f32, 0., 0.])] {
                self.four(6, way)?;
                self.on(Ps::ps_haze, to, &[Some((&from.texture, true))])?;
            }
            let night = more.day.as_ref().is_some_and(|day| day.night);
            let (air, far) = if more.room.is_some() { ([0.; 3], 0.) } else if night { ([0.020, 0.030, 0.066], 1. / 150_000.) } else { ([0.30 * (0.25 + 0.75 * bright), 0.41 * (0.25 + 0.75 * bright), 0.57 * (0.3 + 0.7 * bright)], 1. / 210_000.) };
            self.four(28, [air[0], air[1], air[2], far * look.beams * (1. + 0.5 * rain.0)])?;
            self.four(29, [0.9 * glare[0], 0.78 * glare[1], 0.60 * glare[2], if night { 0.5 } else { 0.75 * (1. - 0.7 * rain.0) }])?;
            then(Ps::ps_over, &mut now, [depth, None, Some((&one.texture, true))])?;
        }
        if let (Some(high), Some(_)) = (more.space, depth) {
            for (at, axis) in [(10, camera.right), (11, camera.up), (12, camera.ahead)] {
                self.four(at, [axis[0], axis[1], axis[2], 0.])?;
            }
            let stands: [f32; 3] = std::array::from_fn(|n| more.hero.map_or(0., |hero| hero[n] - camera.at[n]));
            self.four(22, [stands[0], stands[1], stands[2], if more.hero.is_some() { 1. } else { 0. }])?;
            let (s, c) = high.earth.to_radians().sin_cos();
            self.four(23, [high.much, c, s, high.time])?;
            let there = self.around_us.as_ref().filter(|some| some.len() == 2);
            // Over the shoulder of whoever looks at the Earth, a little above its edge.
            self.four(24, [0.62, -0.68, 0.391, if there.is_some() { 1. } else { 0. }])?;
            then(Ps::ps_space, &mut now, [depth, there.map(|some| (&some[0], true)), there.map(|some| (&some[1], true))])?;
        }
        if let (Some(water), Some(_), Some((_, chart)), true) = (&more.water, depth, &self.sea, self.has(Ps::ps_water)) {
            for (at, axis) in [(10, camera.right), (11, camera.up), (12, camera.ahead)] {
                self.four(at, [axis[0], axis[1], axis[2], 0.])?;
            }
            let near = camera.at.map(|v| v.rem_euclid(81920.));
            self.four(13, [near[0], near[1], near[2], 0.])?;
            self.four(25, water.how)?;
            self.four(26, water.chart)?;
            self.four(27, [water.much, water.splash, 0., 0.])?;
            for (n, bubble) in water.bubbles.iter().enumerate() {
                self.four(32 + n as u32, *bubble)?;
            }
            then(Ps::ps_water, &mut now, [depth, Some((chart, true)), None])?;
        }
        if let (Some(end), Some(_)) = (more.doom, depth) {
            for (at, axis, last) in [(10, camera.right, end.time), (11, camera.up, 0.), (12, camera.ahead, 0.)] {
                self.four(at, [axis[0], axis[1], axis[2], last])?;
            }
            self.four(20, [end.colour[0], end.colour[1], end.colour[2], end.how])?;
            self.four(21, [end.kind, end.time, end.flash, 0.])?;
            then(Ps::ps_doom, &mut now, [depth, None, None])?;
        }
        if more.force.is_some() {
            force::drawn(self.has(Ps::ps_force) && depth.is_some(), more.hero.is_some(), more.flats.len());
        }
        if let (Some(force), Some(_), Some(hero)) = (more.force, depth, more.hero) {
            for (at, axis) in [(10, camera.right), (11, camera.up), (12, camera.ahead)] {
                self.four(at, [axis[0], axis[1], axis[2], 0.])?;
            }
            let stands: [f32; 3] = std::array::from_fn(|n| hero[n] - camera.at[n]);
            self.four(22, [stands[0], stands[1], stands[2], 1.])?;
            self.four(25, [force.dome, force.time, force.flash, force.blur])?;
            self.four(26, [stands[0], stands[1], stands[2], force::Shown::RADIUS * force.dome.max(0.001)])?;
            self.four(27, [force.way[0], force.way[1], force.way[2], force.smear])?;
            if force.blur > 0.01 && self.has(Ps::ps_blur) {
                then(Ps::ps_blur, &mut now, [depth, None, None])?;
            }
            if force.is_dome() && self.has(Ps::ps_force) {
                then(Ps::ps_force, &mut now, [depth, None, None])?;
            }
        }
        if let (false, Some((deep, _))) = (more.boards.is_empty(), depth) {
            for (at, axis) in [(10, camera.right), (11, camera.up), (12, camera.ahead)] {
                self.four(at, [axis[0], axis[1], axis[2], 0.])?;
            }
            self.solid(Ps::ps_board, now, deep, &more.boards)?;
        }
        if let (false, Some((deep, _)), true) = (more.webs.0.is_empty(), depth, self.has(Ps::ps_web)) {
            for (at, axis) in [(10, camera.right), (11, camera.up), (12, camera.ahead)] {
                self.four(at, [axis[0], axis[1], axis[2], 0.])?;
            }
            self.four(25, [more.webs.1, 0., 0., 0.])?;
            self.solid(Ps::ps_web, now, deep, &more.webs.0)?;
        }
        if let (false, Some((deep, _)), true) = (more.lights.0.is_empty(), depth, self.has(Ps::ps_light)) {
            for (at, axis) in [(10, camera.right), (11, camera.up), (12, camera.ahead)] {
                self.four(at, [axis[0], axis[1], axis[2], 0.])?;
            }
            let near = camera.at.map(|v| v.rem_euclid(81920.));
            self.four(13, [near[0], near[1], near[2], 0.])?;
            self.four(25, [more.lights.1[0], more.lights.1[1], 0., 0.])?;
            self.solid(Ps::ps_light, now, deep, &more.lights.0)?;
        }
        if let (false, Some((deep, _))) = (more.flats.is_empty(), depth) {
            for (at, axis) in [(10, camera.right), (11, camera.up), (12, camera.ahead)] {
                self.four(at, [axis[0], axis[1], axis[2], 0.])?;
            }
            let stands: [f32; 3] = std::array::from_fn(|n| more.hero.map_or(0., |hero| hero[n] - camera.at[n]));
            self.flats(now, deep, &more.flats, [stands[0], stands[1], stands[2], if more.hero.is_some() { 1. } else { 0. }])?;
        }
        if look.film > 0. && self.has(Ps::ps_film) {
            self.four(25, [look.film.min(1.), 1.06, 0.016, (self.pictures % 61) as f32])?;
            then(Ps::ps_film, &mut now, [None, None, None])?;
        }
        if let (Some(motion), Some(_), true) = (more.motion, depth, self.has(Ps::ps_motion)) {
            for (at, axis) in [(10, camera.right), (11, camera.up), (12, camera.ahead)] {
                self.four(at, [axis[0], axis[1], axis[2], 0.])?;
            }
            let stands: [f32; 3] = std::array::from_fn(|n| more.hero.map_or(0., |hero| hero[n] - camera.at[n]));
            self.four(22, [stands[0], stands[1], stands[2], if more.hero.is_some() { 1. } else { 0. }])?;
            for (n, axis) in [motion.before.right, motion.before.up, motion.before.ahead].into_iter().enumerate() {
                self.four(25 + n as u32, [axis[0], axis[1], axis[2], motion.gone[n]])?;
            }
            self.four(28, [motion.much, 0., 0., 0.])?;
            then(Ps::ps_motion, &mut now, [depth, None, None])?;
        }
        if let Some(fast) = more.rush {
            self.four(8, [fast.level, fast.ring, fast.way, if depth.is_some() { 1. } else { 0. }])?;
            self.four(9, [fast.shake[0], fast.shake[1], fast.shake[2].cos(), fast.shake[2].sin()])?;
            for (at, axis) in [(10, camera.right), (11, camera.up), (12, camera.ahead)] {
                self.four(at, [axis[0], axis[1], axis[2], 0.])?;
            }
            self.four(17, [more.moves[0], more.moves[1], more.moves[2], 0.])?;
            self.four(19, more.hero.and_then(|at| camera.sees(at)).unwrap_or_default())?;
            then(Ps::ps_rush, &mut now, [depth, None, None])?;
        }
        if let Some(now_shown) = more.charge {
            self.four(7, [now_shown.charge, now_shown.flash, now_shown.time, if depth.is_some() { 1. } else { 0. }])?;
            then(Ps::ps_charge, &mut now, [depth, None, None])?;
        }
        if let Some(force) = more.force.filter(|force| force.is_wide() && self.has(Ps::ps_boom)) {
            // The boom comes from the hero, wherever in the picture that is.
            let [x, y, ..] = more.hero.and_then(|at| camera.sees(at)).unwrap_or([0.5, 0.55, 0., 0.]);
            self.four(28, [force.wide.min(0.34), force.boom.0, force.boom.1, 0.])?;
            self.four(29, [x, y, 0., 0.])?;
            then(Ps::ps_boom, &mut now, [None; 3])?;
        }
        if look.smooth {
            then(Ps::ps_smooth, &mut now, [None; 3])?;
        }
        self.step(Ps::ps_sharp, screen, self.size, &[Some((now, false))])
    }

    /// The colour of the sky, and whether there is room around the hero.
    unsafe fn look_at_sky(&self, (small, memory): &(Target, IDirect3DSurface9)) -> Result<()> {
        self.device.GetRenderTargetData(&small.surface, memory)?;
        let mut locked = D3DLOCKED_RECT::default();
        memory.LockRect(&mut locked, std::ptr::null(), D3DLOCK_READONLY as u32)?;
        let (mut sky, mut many, mut open) = ([0f32; 3], 0f32, 0f32);
        for y in 0..PROBES.1 as usize {
            for x in 0..PROBES.0 as usize {
                let [b, g, r, far] = locked.pBits.cast::<u8>().offset(y as isize * locked.Pitch as isize).cast::<[u8; 4]>().add(x).read_unaligned();
                open += f32::from(u8::from(far > 90));
                if far > 200 && y < 5 {
                    many += 1.;
                    for (sum, value) in sky.iter_mut().zip([r, g, b]) {
                        *sum += (f32::from(value) / 255.).powi(2);
                    }
                }
            }
        }
        memory.UnlockRect()?;
        weather::seen((many > 2.).then(|| sky.map(|sum| sum / many)), open / (PROBES.0 * PROBES.1) as f32);
        Ok(())
    }

    /// The distance at a few places, back from the graphics card. It has to finish first, so this is rarely done.
    unsafe fn look_at_depth(&self, deep: &Deep, size: (u32, u32)) -> Result<Vec<f32>> {
        let small = Target::new(&self.device, size, D3DFMT_R32F)?;
        self.on(Ps::ps_probe, &small, &[None, Some((deep.texture, false))])?;
        let mut memory = None;
        self.device.CreateOffscreenPlainSurface(size.0, size.1, D3DFMT_R32F, D3DPOOL_SYSTEMMEM, &mut memory, std::ptr::null_mut())?;
        let memory: IDirect3DSurface9 = memory.ok_or(E_FAIL)?;
        self.device.GetRenderTargetData(&small.surface, &memory)?;
        let mut locked = D3DLOCKED_RECT::default();
        memory.LockRect(&mut locked, std::ptr::null(), D3DLOCK_READONLY as u32)?;
        let values = (0..size.1).flat_map(|y| (0..size.0).map(move |x| (x, y))).map(|(x, y)| locked.pBits.cast::<u8>().offset(y as isize * locked.Pitch as isize).cast::<f32>().add(x as usize).read_unaligned()).collect();
        memory.UnlockRect()?;
        Ok(values)
    }
}

/// A texture the card can use as a depth buffer and that shaders can read afterwards. Not every card has it.
pub unsafe fn readable_depth(device: &IDirect3DDevice9, size: (u32, u32)) -> Result<IDirect3DTexture9> {
    let mut texture = None;
    device.CreateTexture(size.0, size.1, 1, D3DUSAGE_DEPTHSTENCIL as u32, D3DFORMAT(u32::from_le_bytes(*b"INTZ")), D3DPOOL_DEFAULT, &mut texture, std::ptr::null_mut::<HANDLE>())?;
    texture.ok_or(E_FAIL.into())
}

/// A place to keep a depth picture in.
pub unsafe fn kept_depth(device: &IDirect3DDevice9, size: (u32, u32)) -> Result<IDirect3DTexture9> {
    Target::new(device, size, D3DFMT_R32F).map(|target| target.texture)
}

/// How many still hold on to an object.
pub fn holders(object: &IDirect3DTexture9) -> u32 {
    let raw = object.as_raw();
    unsafe {
        let table = *raw.cast::<*const [usize; 3]>();
        let (add, release): (unsafe extern "system" fn(*mut c_void) -> u32, unsafe extern "system" fn(*mut c_void) -> u32) = (std::mem::transmute((*table)[1]), std::mem::transmute((*table)[2]));
        add(raw);
        release(raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_map_of_houses_is_whole_and_has_houses_and_streets() {
        let (wide, tall, corner) = houses_lie();
        let of = houses();
        assert_eq!(of.len(), wide * tall);
        assert!(corner[0] < 0. && corner[1] < 0.);
        let share = of.iter().filter(|one| *one & 0xff_0000 != 0).count() as f32 / of.len() as f32;
        assert!((0.05..0.4).contains(&share), "{share}");
    }

    /// Two kilometres from the middle of a city the game's own numbers are some hundredths off: that is still its camera.
    #[test]
    fn the_camera_is_known_far_out_in_a_city() {
        for off in [0., 0.0078, 0.0156, -0.0313, 0.0625] {
            let m = [0., 0., 1., 1., -1.127, 0., 0., 0., 0., 2.144, 0., 0., off, off, off - 53., off];
            let seen = Camera::read(&m).expect("a camera");
            assert!(seen.ahead == [1., 0., 0.] && (seen.nearest - 53.).abs() < 0.5);
        }
        // Somewhere else is no camera of a picture.
        assert!(Camera::read(&[0., 0., 1., 1., -1.127, 0., 0., 0., 0., 2.144, 0., 0., 9., 9., -44., 9.]).is_none());
    }

    #[test]
    fn the_camera_sees_the_hero_where_it_is() {
        let camera = Camera { at: [100., 200., 50.], ..Camera::USUAL };
        let [x, y, far, size] = camera.sees([100., 700., 50.]).unwrap();
        assert!((x - 0.5).abs() < 1e-5 && (y - 0.5).abs() < 1e-5 && far == 500. && (0.2..0.7).contains(&size));
        // To the right and up is to the right and up.
        let [x, y, ..] = camera.sees([200., 700., 150.]).unwrap();
        assert!(x > 0.6 && y < 0.4);
        assert!(camera.sees([100., 100., 50.]).is_none());
    }
}

/// Something of ours with the card all to itself, outside the game's scene.
pub unsafe fn aside(device: &IDirect3DDevice9, work: impl FnOnce() -> Result<()>) -> Result<()> {
    Shade::aside(device, true, work)
}
