//! The Wardrobe: our own Style screen. The hero stands in the middle and wears at once what is picked, everybody sees it live, and one can
//! turn it with the mouse. On the left everything there is to wear, whole suits first; on the right colours, finishes and outfits.
//! What there is and what the hero wears comes from the server (`closet.rs` there); this file only draws and says what is wanted, so it
//! knows nothing of the game.
use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{pos2, vec2, Align2, Color32, CursorIcon, Event, Key, Painter, Pos2, Rect, Response, ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder};
use look::{icon, icons, square, tall, AMBER, MUTED, RED, SOFT, TEXT};
use serde_json::{json, Value};
use std::sync::Arc;

const SHIRT: &str = "\u{e670}";
const TROUSERS: &str = "\u{ec88}";
const BELT: &str = "\u{ea2c}";
const SCISSORS: &str = "\u{eae0}";
const COLOURS: &str = "\u{e6c8}";
const GLASSES: &str = "\u{e7ba}";
const CAP: &str = "\u{ea28}";
const LOOKS_FOR: &str = "\u{e30c}";
const SHUFFLE: &str = "\u{e422}";
const TRASH: &str = "\u{e4a6}";
const HANGER: &str = "\u{e7fe}";
const BACK: &str = "\u{e038}";
const SWATCHES: &str = "\u{e5b8}";
const WAND: &str = "\u{e6b6}";
const COAT: &str = "\u{ecd0}";
const KEEPS: &str = "\u{e248}";

/// What stands on the left: its sign, its name, the place on the body (0: whole suits, 13: the weapon), and the part for a finish.
const SECTIONS: [(&str, &str, i32, &str); 17] = [
    (icon::PERSON, "Body", FIGURE, "Everything"),
    (HANGER, "Suits", 0, "Everything"), (CAP, "Head", 5, "Head"), (GLASSES, "Face", 6, "Face"), (SCISSORS, "Hair", 3, "Hair"), (icon::SHIELD, "Shoulders", 8, "Shoulders"), (SHIRT, "Chest", 14, "Chest"),
    (icon::STAR, "Emblem", 9, "Emblem"), (icon::GLOVE, "Hands", 10, "Hands"), (BELT, "Waist", 11, "Waist"), (TROUSERS, "Legs", 15, "Legs"), (icon::BOOT, "Feet", 12, "Feet"), (COAT, "Back", 16, "Back"),
    (icon::SPARKLE, "Aura", 7, "Trinket"), (icon::CROWN, "Trinket", 4, "Trinket"), (icon::SWORD, "Weapon", 13, "Weapon"), (icon::PERSON, "Skin", 19, "Skin"),
];
/// No place on the body, but the body itself.
const FIGURE: i32 = -1;
/// Whole characters of the game, as clothes.
// Not among the places above yet: changing them fast closes the game for everybody near.
const SKINS: i32 = -2;
const WEAPON: i32 = 13;
const SKIN: i32 = 19;
const HAIR: i32 = 3;
/// The colours of the body a hero from DCUO's creator has, in their order. The last is what special skins have besides: a leopard's fur, scales.
const BODY: [&str; 4] = ["Skin", "Hair", "Eyes", "Skin 2"];
/// Colours a hero looks good in, for one click.
const INKS: [[u8; 3]; 24] = [
    [214, 28, 38], [255, 92, 32], [255, 176, 22], [255, 226, 64], [122, 206, 48], [18, 150, 72], [12, 168, 164], [40, 176, 255], [24, 92, 220], [66, 56, 200], [138, 58, 214], [226, 60, 170],
    [120, 12, 20], [126, 62, 20], [196, 150, 62], [240, 214, 150], [54, 76, 28], [8, 60, 40], [10, 34, 78], [22, 20, 58], [255, 255, 255], [168, 176, 188], [74, 80, 92], [12, 12, 16],
];
const LINE: f32 = 36.;
/// Seconds: how long a piece one stops at waits until it is put on, and how often a colour is told while it is mixed.
const RESTS: f64 = 0.22;
const MIXES: f64 = 0.2;

pub struct Piece {
    pub style: u32,
    pub name: String,
    plain: String,
}

pub struct Suit {
    pub name: String,
    plain: String,
    pub styles: Vec<u32>,
}

/// Everything there is to wear.
#[derive(Default)]
pub struct Closet {
    /// By place on the body.
    places: Vec<Vec<Piece>>,
    suits: Vec<Suit>,
    skins: Vec<Suit>,
}

impl Closet {
    pub fn read(said: &Value) -> Option<Self> {
        let mut places: Vec<Vec<Piece>> = (0..20).map(|_| Vec::new()).collect();
        let piece = |style: &Value, name: &Value| Some(Piece { style: style.as_u64()? as u32, name: name.as_str()?.to_owned(), plain: name.as_str()?.to_lowercase() });
        for one in said["pieces"].as_array()? {
            if let (Some(all), Some(piece)) = (places.get_mut(one[1].as_u64()? as usize), piece(&one[0], &one[2])) {
                all.push(piece);
            }
        }
        places[WEAPON as usize] = said["weapons"].as_array().into_iter().flatten().filter_map(|one| piece(&one[0], &one[1])).collect();
        let whole = |what: &str| said[what].as_array().into_iter().flatten().filter_map(|one| {
            let name = one[0].as_str()?.to_owned();
            Some(Suit { plain: name.to_lowercase(), name, styles: one[1].as_array()?.iter().filter_map(Value::as_u64).map(|style| style as u32).collect() })
        }).collect();
        said["suits"].as_array()?;
        Some(Self { places, suits: whole("suits"), skins: whole("skins") })
    }

    /// The whole suits whose names have all of these words: number, name.
    pub fn suits_like(&self, words: &str) -> Vec<(usize, &str)> {
        self.suits.iter().enumerate().filter(|one| words.split(' ').all(|word| one.1.plain.contains(word))).map(|(at, one)| (at, one.name.as_str())).collect()
    }

    pub fn suit(&self, at: usize) -> Option<(String, Vec<u32>)> {
        self.suits.get(at).map(|one| (one.name.clone(), one.styles.clone()))
    }

    /// The whole looks of a page that has such ones.
    fn whole(&self, place: i32) -> Option<&[Suit]> {
        match place {
            0 => Some(&self.suits),
            SKINS => Some(&self.skins),
            _ => None,
        }
    }

    fn many(&self, place: i32) -> usize {
        self.whole(place).map_or_else(|| self.places.get(place as usize).map_or(0, Vec::len), <[Suit]>::len)
    }

    fn name(&self, place: i32, at: usize) -> &str {
        match self.whole(place) { Some(all) => &all[at].name, None => &self.places[place as usize][at].name }
    }

    fn plain(&self, place: i32, at: usize) -> &str {
        match self.whole(place) { Some(all) => &all[at].plain, None => &self.places[place as usize][at].plain }
    }
}

/// How the hero looks now.
#[derive(Default, Clone, PartialEq)]
pub struct Look {
    pub open: bool,
    wears: Vec<Option<u32>>,
    names: Vec<String>,
    palette: Vec<[u8; 3]>,
    uses: Vec<[usize; 3]>,
    weapon: u32,
    outfits: Vec<String>,
}

impl Look {
    pub fn read(said: &Value) -> Self {
        let mut look = Self { open: said["open"] == json!(true), wears: vec![None; 20], names: vec![String::new(); 20], ..Self::default() };
        for (place, one) in said["wears"].as_object().into_iter().flatten() {
            if let Some(place) = place.parse::<usize>().ok().filter(|place| *place < 20) {
                (look.wears[place], look.names[place]) = (one[0].as_u64().map(|style| style as u32), one[1].as_str().unwrap_or("").to_owned());
            }
        }
        look.palette = serde_json::from_value(said["palette"].clone()).unwrap_or_default();
        look.uses = said["uses"].as_array().into_iter().flatten().map(|three| [0, 1, 2].map(|part| three[part].as_u64().unwrap_or(0) as usize)).collect();
        look.weapon = said["weapon"].as_u64().unwrap_or(0) as u32;
        look.outfits = serde_json::from_value(said["outfits"].clone()).unwrap_or_default();
        look
    }

    /// DCUO's creator gives a hero four colours for its body and then those of its clothes; what wears nothing names some of the clothes'
    /// colours all the same, and so do the hair and the skin, which don't take them.
    /// The styles it wears, without what is in its hands and its hair.
    pub fn worn(&self) -> Vec<u32> {
        self.wears.iter().enumerate().filter(|(place, _)| *place > 3 && ![13, 17, 19].contains(place)).filter_map(|one| *one.1).collect()
    }

    fn made_by_dcuo(&self) -> bool {
        self.palette.len() > BODY.len() + 2
    }

    /// Whether a colour is the body's.
    fn body(&self, at: usize) -> bool {
        if self.made_by_dcuo() { at < BODY.len() } else { [HAIR, SKIN].iter().any(|place| self.uses.get(*place as usize).is_some_and(|three| three.contains(&at))) }
    }

    /// What the hero wears that has this colour, from the top down; weapon and trinkets last.
    fn clothes_in(&self, at: usize) -> impl Iterator<Item = &'static str> + use<'_> {
        let worn = move |place: i32| {
            let place = place as usize;
            self.wears.get(place).is_some_and(Option::is_some) && !self.names[place].eq_ignore_ascii_case("none") && self.uses.get(place).is_some_and(|three| three.contains(&at))
        };
        SECTIONS.iter().filter(move |one| one.2 > 0 && ![HAIR, SKIN].contains(&one.2) && worn(one.2)).map(|one| one.1)
    }

    /// What a colour changes: in a word or two for under it, and all of it.
    fn changes(&self, at: usize) -> (String, String) {
        let clothes: Vec<&str> = self.clothes_in(at).collect();
        let mut all: Vec<&str> = Vec::new();
        if self.body(at) {
            all.extend(if self.made_by_dcuo() { Some(BODY[at]) } else { None });
            if !self.made_by_dcuo() {
                all.extend([(SKIN, "Skin"), (HAIR, "Hair")].into_iter().filter(|(place, _)| self.uses.get(*place as usize).is_some_and(|three| three.contains(&at))).map(|one| one.1));
            }
        }
        let body = all.len();
        all.extend(&clothes);
        let short = match (body, clothes.as_slice()) {
            (1.., _) => all[..body].join(" + "),
            (0, []) => "NOT USED".to_owned(),
            (0, [one]) => (*one).to_owned(),
            (0, [one, other]) if one.len() + other.len() < 9 => format!("{one} + {other}"),
            (0, [one, rest @ ..]) if rest.len() < 3 => format!("{one} +{}", rest.len()),
            // So much of it is the suit; which of its colours it is says the number.
            _ => format!("Suit {}", 1 + (0..at).filter(|other| !self.body(*other) && self.clothes_in(*other).count() > 3).count()),
        };
        (short.to_uppercase(), if all.is_empty() { "nothing you wear now".to_owned() } else { all.join(", ") })
    }

    fn has(&self, closet: &Closet, place: i32, at: usize) -> bool {
        match place {
            0 | SKINS => closet.whole(place).unwrap_or_default()[at].styles.iter().all(|style| self.wears.contains(&Some(*style))),
            WEAPON => closet.places[WEAPON as usize][at].style == self.weapon,
            _ => self.wears.get(place as usize).copied().flatten() == Some(closet.places[place as usize][at].style),
        }
    }
}

/// What the player wants.
#[derive(Clone, PartialEq, Debug)]
pub enum Wants {
    /// To tell the server.
    Tells(Value),
    /// To turn the hero, by so much of a circle.
    Turns(f32),
    /// To see it from nearer (less than 1) or farther away.
    Zooms(f32),
    Closes,
}

/// All it needs to know.
pub struct Knows<'a> {
    pub closet: Option<&'a Arc<Closet>>,
    pub look: Option<&'a Look>,
    pub materials: Option<&'a [(u64, String, String)]>,
    /// Part and material, as the server says it.
    pub made_of: &'a Value,
    /// Man or woman, build, size, and how it is stretched, as the server says it; and whether the hero is somebody else just now.
    pub body: &'a Value,
    pub guised: bool,
    pub hero: &'a str,
    pub error: Option<&'a str>,
    /// What was typed since the last picture. The Backspace key is '\u{8}'.
    pub typed: &'a str,
    pub pad: bool,
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Page {
    #[default]
    Colours,
    Finish,
    Outfits,
}

#[derive(Default)]
pub struct Wardrobe {
    since: Option<f64>,
    section: usize,
    opened: bool,
    page: Page,
    search: String,
    /// The same for the finishes, and the name of an outfit that is being typed.
    finds: String,
    name: Option<String>,
    /// Only those that glow.
    bling: bool,
    /// What is in the list: for which section, what was looked for, and whether only bling.
    listed: Option<(usize, String, bool, usize)>,
    list: Vec<usize>,
    /// The one that is picked with the keys, and when it is put on.
    pick: Option<usize>,
    rests: Option<f64>,
    follows: bool,
    /// The colour that is changed, what it is mixed to (hue, how strong, how bright), and when that was told last.
    colour: usize,
    mixed: Option<[f32; 3]>,
    told: f64,
    waits: bool,
    /// How wide and how high it is pulled just now and since when, and when that was told.
    pulls: Option<([f32; 2], f64)>,
    pulled: f64,
    /// What the player did last, for the picture: its name and when.
    put_on: Option<(String, f64)>,
    /// How far each line is lit, by its place in the list.
    lit: std::collections::HashMap<u64, f32>,
    throws: Option<(String, f64)>,
    dice: u32,
    was: Look,
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

fn ink(colour: [u8; 3]) -> Color32 {
    Color32::from_rgb(colour[0], colour[1], colour[2])
}

fn mix(a: Color32, b: Color32, much: f32) -> Color32 {
    a.lerp_to_gamma(b, much.clamp(0., 1.))
}

fn thin(colour: Color32, much: f32) -> Color32 {
    colour.gamma_multiply(much.clamp(0., 1.))
}

/// Hue, how strong and how bright, each 0 to 1.
fn parts([r, g, b]: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = [r, g, b].map(|one| f32::from(one) / 255.);
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let wide = most - least;
    let hue = if wide < 1e-5 { 0. } else if most == r { ((g - b) / wide).rem_euclid(6.) } else if most == g { (b - r) / wide + 2. } else { (r - g) / wide + 4. } / 6.;
    [hue, if most > 0. { wide / most } else { 0. }, most]
}

fn whole([hue, strong, bright]: [f32; 3]) -> [u8; 3] {
    let part = |n: f32| {
        let k = (n + hue * 6.).rem_euclid(6.);
        let much = bright - bright * strong * k.min(4. - k).clamp(0., 1.);
        (much * 255.).round() as u8
    };
    [part(5.), part(3.), part(1.)]
}

/// The hero's own colour for everything that is lit: its first one, bright enough to be light.
fn accent(look: &Look) -> Color32 {
    let first = look.palette.iter().map(|colour| parts(*colour)).find(|colour| colour[1] > 0.35 && colour[2] > 0.12);
    ink(whole(first.map_or([0.58, 0.82, 1.], |[hue, strong, _]| [hue, strong.clamp(0.55, 0.85), 1.])))
}

fn shape(paint: &Painter, points: &[Pos2], colours: &[Color32]) {
    let mut mesh = Mesh::default();
    for (point, colour) in points.iter().zip(colours) {
        mesh.vertices.push(Vertex { pos: *point, uv: WHITE_UV, color: *colour });
    }
    for at in 2..points.len() as u32 {
        mesh.indices.extend([0, at - 1, at]);
    }
    paint.add(Shape::mesh(mesh));
}

/// A box whose sides lean, from one colour on the left to another on the right.
fn slab(paint: &Painter, place: Rect, lean: f32, from: Color32, to: Color32) {
    shape(paint, &[place.left_top() + vec2(lean, 0.), place.right_top() + vec2(lean, 0.), place.right_bottom(), place.left_bottom()], &[from, to, to, from]);
}

fn slab_line(paint: &Painter, place: Rect, lean: f32, line: Stroke) {
    paint.add(Shape::closed_line(vec![place.left_top() + vec2(lean, 0.), place.right_top() + vec2(lean, 0.), place.right_bottom(), place.left_bottom()], line));
}

/// Dots as in a printed comic, larger toward one corner.
fn dots(paint: &Painter, place: Rect, from: Pos2, reach: f32, colour: Color32) {
    const APART: f32 = 11.;
    let paint = paint.with_clip_rect(place.intersect(paint.clip_rect()));
    for row in 0..(place.height() / APART) as usize + 2 {
        for column in 0..(place.width() / APART) as usize + 2 {
            let at = place.min + vec2((column as f32 + if row % 2 == 0 { 0. } else { 0.5 }) * APART, row as f32 * APART);
            let size = (1. - at.distance(from) / reach) * APART * 0.52;
            if size > 0.6 {
                paint.circle_filled(at, size, colour);
            }
        }
    }
}

/// Glass one can read on, with two corners cut off and a bright edge.
fn glass(paint: &Painter, place: Rect, light: Color32) {
    const CUT: f32 = 20.;
    let (l, t, r, b) = (place.left(), place.top(), place.right(), place.bottom());
    let points = [pos2(l + CUT, t), pos2(r, t), pos2(r, b - CUT), pos2(r - CUT, b), pos2(l, b), pos2(l, t + CUT)];
    let (top, bottom) = (Color32::from_rgba_unmultiplied(14, 20, 36, 226), Color32::from_rgba_unmultiplied(5, 8, 16, 240));
    shape(paint, &points, &points.map(|point| mix(top, bottom, (point.y - t) / place.height())));
    dots(paint, place.shrink(3.), pos2(r, b), 170., thin(light, 0.10));
    paint.add(Shape::closed_line(points.to_vec(), Stroke::new(1.2, thin(light, 0.42))));
    paint.line_segment([pos2(l + CUT, t), pos2(l + CUT + place.width() * 0.42, t)], Stroke::new(3., light));
    paint.line_segment([pos2(l + CUT, t), pos2(l, t + CUT)], Stroke::new(3., light));
}

/// Text with a hard shadow of another colour, as on a comic's cover.
fn shout(paint: &Painter, at: Pos2, align: Align2, text: &str, size: f32, colour: Color32, shade: Color32, apart: f32) -> Rect {
    paint.text(at + vec2(apart, apart), align, text, tall(size), shade);
    paint.text(at, align, text, tall(size), colour)
}

/// A button in this screen's own way: a slab that lights up. `strong`: how much it draws the eye.
fn button(ui: &mut Ui, place: Rect, sign: &str, label: &str, light: Color32, strong: f32, on: bool) -> Response {
    let answer = ui.interact(place, ui.scope_id().with(("button", label, place.min.x as i32, place.min.y as i32)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let over = ui.ctx().animate_bool_with_time(answer.id, answer.hovered(), 0.12);
    let paint = ui.painter();
    // Its top leans to the right, and stays inside all the same.
    let body = Rect::from_min_max(place.min, pos2(place.right() - 7., place.bottom())).translate(vec2(0., if answer.is_pointer_button_down_on() { 1.5 } else { 0. }));
    let much = (if on { 0.95 } else { 0.18 + 0.62 * strong }) + 0.2 * over;
    let dark = Color32::from_rgba_unmultiplied(12, 18, 32, 235);
    slab(paint, body, 7., mix(dark, light, much * 0.95), mix(dark, light, much * 0.6));
    slab_line(paint, body, 7., Stroke::new(1.2, thin(light, 0.45 + 0.55 * over.max(if on { 1. } else { 0. }))));
    let bright = much > 0.62 && light.r() as u32 * 3 + light.g() as u32 * 6 + light.b() as u32 > 1500;
    let text = if bright { Color32::from_rgb(8, 10, 18) } else { TEXT };
    let words = paint.layout_no_wrap(label.to_owned(), tall((place.height() * 0.62).min(21.)), text);
    let mark = (!sign.is_empty()).then(|| paint.layout_no_wrap(sign.to_owned(), icons((place.height() * 0.56).min(18.)), text));
    let gap = if label.is_empty() { 0. } else { 7. };
    let wide = words.size().x + mark.as_ref().map_or(0., |mark| mark.size().x + gap);
    let mut x = body.center().x + 3.5 - wide / 2.;
    if let Some(mark) = mark {
        let high = mark.size();
        paint.galley(pos2(x, body.center().y - high.y / 2.), mark, text);
        x += high.x + gap;
    }
    paint.galley(pos2(x, body.center().y - words.size().y / 2. + 1.), words, text);
    answer
}

impl Wardrobe {
    /// It opens: everything comes in anew.
    pub fn opens(&mut self) {
        // The first time it shows the suits, and after that what was there last.
        if !std::mem::replace(&mut self.opened, true) {
            self.section = 1;
        }
        (self.since, self.pick, self.rests, self.name, self.mixed, self.put_on, self.throws) = (None, None, None, None, None, None, None);
        self.search.clear();
        self.finds.clear();
    }

    fn roll(&mut self, most: usize) -> usize {
        self.dice = self.dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.dice >> 8) as usize % most.max(1)
    }

    /// Puts together what is in the list now.
    fn finds(&mut self, closet: &Closet) {
        let place = SECTIONS[self.section].2;
        let wanted = (self.section, self.search.to_lowercase(), self.bling, closet.many(place));
        if self.listed.as_ref() == Some(&wanted) {
            return;
        }
        let words: Vec<&str> = wanted.1.split_whitespace().collect();
        self.list = (0..closet.many(place)).filter(|at| {
            let plain = closet.plain(place, *at);
            words.iter().all(|word| plain.contains(word)) && (!self.bling || plain.contains("bling"))
        }).collect();
        (self.listed, self.pick, self.rests, self.follows) = (Some(wanted), None, None, true);
        self.lit.clear();
    }

    /// Says what puts one of the list on.
    fn wears(&mut self, closet: &Closet, at: usize, now: f64) -> Wants {
        let place = SECTIONS[self.section].2;
        self.put_on = Some((closet.name(place, at).to_owned(), now));
        Wants::Tells(match place {
            0 => json!({"do": "wear", "suit": true, "styles": closet.suits[at].styles}),
            SKINS => json!({"do": "wear", "skin": true, "styles": closet.skins[at].styles}),
            _ => json!({"do": "wear", "styles": [closet.places[place as usize][at].style]}),
        })
    }

    /// Colours that go together: one, its neighbour or its opposite, and something dark, light or metal.
    fn colours_that_go_together(&mut self) -> [[u8; 3]; 3] {
        let hue = self.roll(1000) as f32 / 1000.;
        let other = (hue + [0.5, 0.08, 0.33, 0.58, 0.42][self.roll(5)]).fract();
        let first = whole([hue, 0.72 + self.roll(26) as f32 / 100., 0.45 + self.roll(45) as f32 / 100.]);
        let second = match self.roll(5) {
            0 => [236, 238, 244],
            1 => [16, 16, 22],
            2 => [212, 168, 60],
            _ => whole([other, 0.7 + self.roll(28) as f32 / 100., 0.6 + self.roll(38) as f32 / 100.]),
        };
        let third = [[14, 14, 20], [238, 240, 246], [120, 128, 142], [208, 164, 58], whole([other, 0.85, 0.32])][self.roll(5)];
        [first, second, third]
    }

    /// The hero's colours that are for clothes: not those of its skin and its hair.
    fn cloths(look: &Look) -> Vec<usize> {
        (0..look.palette.len()).filter(|at| !look.body(*at) && look.clothes_in(*at).next().is_some()).collect()
    }

    /// A new look out of nothing: a suit, now and then with something of another one, in colours that go together.
    fn surprises(&mut self, closet: &Closet, look: &Look, now: f64) -> Vec<Wants> {
        if closet.suits.is_empty() {
            return Vec::new();
        }
        let first = self.roll(closet.suits.len());
        let mut out = vec![Wants::Tells(json!({"do": "wear", "suit": true, "styles": closet.suits[first].styles}))];
        let mut name = closet.suits[first].name.clone();
        if self.roll(3) > 0 {
            // Head, shoulders, hands or cape of somebody else.
            let place = [5usize, 8, 10, 16][self.roll(4)];
            let second = self.roll(closet.suits.len());
            let theirs = &closet.suits[second];
            if let Some(style) = theirs.styles.iter().find(|style| closet.places[place].iter().any(|piece| piece.style == **style)) {
                out.push(Wants::Tells(json!({"do": "wear", "styles": [style]})));
                name = format!("{name} + {}", theirs.name);
            }
        }
        let colours = self.colours_that_go_together();
        out.extend(Self::cloths(look).into_iter().zip(colours).map(|(at, colour)| Wants::Tells(json!({"do": "dye", "at": at, "colour": colour}))));
        self.put_on = Some((name, now));
        out
    }

    pub fn show(&mut self, ui: &mut Ui, knows: Knows) -> Vec<Wants> {
        let now = ui.input(|input| input.time);
        let since = *self.since.get_or_insert(now);
        self.dice = self.dice.wrapping_add((now * 1000.) as u32 | 1);
        let comes = smooth(((now - since) / 0.35) as f32);
        let mut out = Vec::new();
        let nothing = Look { wears: vec![None; 20], names: vec![String::new(); 20], ..Look::default() };
        let look = knows.look.unwrap_or(&nothing);
        let light = accent(look);
        let all = ui.max_rect();
        ui.ctx().request_repaint();

        // Dark at both sides, so that the hero stands in the light.
        let night = Color32::from_rgba_unmultiplied(3, 5, 12, (215. * comes) as u8);
        for (from, to) in [(all.left(), all.left() + 640.), (all.right(), all.right() - 520.)] {
            shape(ui.painter(), &[pos2(from, all.top()), pos2(to, all.top()), pos2(to, all.bottom()), pos2(from, all.bottom())], &[night, Color32::TRANSPARENT, Color32::TRANSPARENT, night]);
        }
        self.title(ui.painter(), all, light, comes, now, knows.hero);

        let slide = (1. - comes) * 120.;
        let rail = Rect::from_min_max(pos2(all.left() + 30. - slide, all.top() + 104.), pos2(all.left() + 166. - slide, all.bottom() - 34.));
        let list = Rect::from_min_max(pos2(rail.right() + 12., rail.top()), pos2(rail.right() + 12. + 330., rail.bottom()));
        let right = Rect::from_min_max(pos2(all.right() - 30. - 320. + slide, all.top() + 104.), pos2(all.right() - 30. + slide, all.bottom() - 34.));

        // The keys: up and down try on one after the other, left and right go to another part of the body.
        self.typing(knows.typed);
        let keys: Vec<Key> = ui.input(|input| input.events.iter().filter_map(|event| if let Event::Key { key, pressed: true, .. } = event { Some(*key) } else { None }).collect());
        self.rail(ui, rail, look, light, knows.closet.map(Arc::as_ref));
        if let Some(closet) = knows.closet.filter(|_| knows.look.is_some()) {
            self.finds(closet);
            for key in keys {
                match key {
                    Key::ArrowLeft | Key::ArrowRight => {
                        self.goes_to((self.section + if key == Key::ArrowRight { 1 } else { SECTIONS.len() - 1 }) % SECTIONS.len());
                        self.finds(closet);
                    }
                    Key::ArrowUp | Key::ArrowDown if !self.list.is_empty() => {
                        let place = SECTIONS[self.section].2;
                        let from = self.pick.or_else(|| self.list.iter().position(|at| look.has(closet, place, *at)));
                        self.pick = Some(match (from, key) {
                            (None, _) => 0,
                            (Some(from), Key::ArrowDown) => (from + 1).min(self.list.len() - 1),
                            (Some(from), _) => from.saturating_sub(1),
                        });
                        (self.rests, self.follows) = (Some(now + RESTS), true);
                    }
                    Key::Enter => {
                        if let Some(name) = self.name.take() {
                            out.push(self.keeps(name, look));
                        } else if self.pick.is_some() {
                            self.rests = Some(now);
                        }
                    }
                    _ => {}
                }
            }
            if self.rests.is_some_and(|rests| now >= rests) {
                self.rests = None;
                if let Some(at) = self.pick.and_then(|pick| self.list.get(pick).copied()) {
                    out.push(self.wears(closet, at, now));
                }
            }
            if SECTIONS[self.section].2 == FIGURE {
                self.figure(ui, list, &knows, light, now, &mut out);
            } else {
                self.list(ui, list, closet, look, light, now, &mut out);
            }
            self.right(ui, right, &knows, look, light, now, &mut out);
        } else {
            glass(ui.painter(), list, light);
            let dot = ".".repeat(1 + (now * 3.) as usize % 3);
            ui.painter().text(list.center(), Align2::CENTER_CENTER, format!("Opening your closet{dot}"), square(15.), SOFT);
        }

        // The middle is the hero's.
        let middle = Rect::from_min_max(pos2(list.right() + 14., all.top() + 90.), pos2(right.left() - 14., all.bottom() - 40.));
        let hero = ui.interact(middle, ui.scope_id().with("hero"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::Grab);
        if hero.dragged() && hero.drag_delta().x != 0. {
            out.push(Wants::Turns(hero.drag_delta().x / 380.));
        }
        if hero.hovered() {
            let wheel = ui.input(|input| input.events.iter().map(|event| if let Event::MouseWheel { delta, .. } = event { delta.y } else { 0. }).sum::<f32>());
            if wheel != 0. {
                out.push(Wants::Zooms(0.88f32.powf(wheel)));
            }
        }
        self.shines(ui.painter(), middle, light, now);
        if let Some(error) = knows.error {
            shout(ui.painter(), pos2(middle.center().x, all.bottom() - 84.), Align2::CENTER_CENTER, error, 19., AMBER, Color32::BLACK, 1.5);
        }
        let hint = if knows.pad { "UP / DOWN  try on      LEFT / RIGHT  body part      LB / RB  colors, finish, outfits      B  done" } else { "DRAG  turn      WHEEL  zoom      TYPE  search      ARROWS  try on      ESC  done" };
        ui.painter().text(pos2(middle.center().x, all.bottom() - 18.), Align2::CENTER_CENTER, hint, square(11.5), thin(SOFT, 0.8 * comes));
        let done = Rect::from_min_size(pos2(all.right() - 30. - 128., all.top() + 38.), vec2(120., 40.));
        if button(ui, done, icon::CHECK, "DONE", light, 1., false).clicked() {
            out.push(Wants::Closes);
        }
        self.was = look.clone();
        out
    }

    /// The other page on the right, for a controller's shoulders.
    pub fn turns_page(&mut self, on: bool) {
        self.page = match (self.page, on) {
            (Page::Colours, true) | (Page::Outfits, false) => Page::Finish,
            (Page::Finish, true) | (Page::Colours, false) => Page::Outfits,
            _ => Page::Colours,
        };
    }

    /// The body itself: man or woman, build, size, and how wide and high it is.
    fn figure(&mut self, ui: &mut Ui, place: Rect, knows: &Knows, light: Color32, now: f64, out: &mut Vec<Wants>) {
        glass(ui.painter(), place, light);
        let room = place.shrink2(vec2(14., 12.));
        shout(ui.painter(), room.left_top() + vec2(12., 14.), Align2::LEFT_CENTER, "BODY", 32., TEXT, thin(light, 0.6), 2.);
        let mut y = room.top() + 46.;
        for (title, key, choices) in [("I AM A", "woman", &["MAN", "WOMAN"][..]), ("BUILD", "build", &["SLIM", "ATHLETIC", "BULKY"]), ("SIZE", "size", &["SMALL", "MEDIUM", "LARGE"])] {
            ui.painter().text(pos2(room.left() + 2., y + 8.), Align2::LEFT_CENTER, title, square(12.), SOFT);
            let wide = (room.width() - 8. * (choices.len() - 1) as f32) / choices.len() as f32;
            for (n, name) in choices.iter().enumerate() {
                let at = Rect::from_min_size(pos2(room.left() + n as f32 * (wide + 8.), y + 20.), vec2(wide, 36.));
                if button(ui, at, "", name, light, 0.15, knows.body[key].as_u64() == Some(n as u64)).clicked() {
                    self.put_on = Some(((*name).to_owned(), now));
                    out.push(Wants::Tells(json!({"do": "body", key: n})));
                }
            }
            y += 74.;
        }
        if knows.guised {
            ui.painter().text(pos2(room.left() + 2., y), Align2::LEFT_CENTER, "You look like somebody else: these show when you are you.", square(10.5), AMBER);
        }
        y += 18.;
        let said = ["wide", "high"].map(|part| knows.body[part].as_f64().unwrap_or(1.) as f32);
        // What was pulled counts until the server has had time to say the same.
        let mut shape = self.pulls.filter(|pulls| now - pulls.1 < 1.5).map_or(said, |pulls| pulls.0);
        let (mut moved, mut let_go) = (false, false);
        for (n, title) in [(1, "HEIGHT"), (0, "WIDTH")] {
            ui.painter().text(pos2(room.left() + 2., y + 8.), Align2::LEFT_CENTER, title, square(12.), SOFT);
            ui.painter().text(pos2(room.right(), y + 8.), Align2::RIGHT_CENTER, format!("{:.0} %", shape[n] * 100.), square(13.), light);
            let line = Rect::from_min_max(pos2(room.left() + 8., y + 34.), pos2(room.right() - 8., y + 40.));
            let answer = ui.interact(line.expand2(vec2(8., 13.)), ui.scope_id().with(("stretch", n)), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeHorizontal);
            // Half as much is at the left end, as it is in the middle, twice as much at the right end.
            if let Some(at) = answer.interact_pointer_pos().filter(|_| answer.dragged() || answer.clicked()) {
                let to = ((at.x - line.left()) / line.width()).clamp(0., 1.);
                let to = if (to - 0.5).abs() < 0.02 { 1. } else { 2f32.powf(2. * to - 1.) };
                (shape[n], moved) = ((to * 100.).round() / 100., true);
            }
            let_go |= answer.drag_stopped() || answer.clicked();
            let x = line.left() + line.width() * (shape[n].log2() + 1.) / 2.;
            let paint = ui.painter();
            paint.rect_filled(line, 3., thin(TEXT, 0.22));
            let middle = line.center().x;
            paint.rect_filled(Rect::from_min_max(pos2(x.min(middle), line.top()), pos2(x.max(middle), line.bottom())), 3., light);
            paint.vline(middle, (line.top() - 5.)..=(line.bottom() + 5.), Stroke::new(1.5, thin(TEXT, 0.5)));
            paint.circle(pos2(x, line.center().y), if answer.hovered() || answer.dragged() { 11. } else { 9. }, TEXT, Stroke::new(3., light));
            y += 64.;
        }
        let back = Rect::from_min_size(pos2(room.left(), y + 4.), vec2(room.width(), 34.));
        if button(ui, back, BACK, "NORMAL HEIGHT AND WIDTH", light, 0.12, false).clicked() {
            (shape, moved, let_go) = ([1.; 2], true, true);
        }
        if moved {
            self.pulls = Some((shape, now));
            crate::shape::tries(shape);
        }
        if let_go || moved && now > self.pulled + MIXES {
            self.pulled = now;
            out.push(Wants::Tells(json!({"do": "stretch", "wide": shape[0], "high": shape[1]})));
        }
        ui.painter().text(pos2(room.left() + 2., back.bottom() + 20.), Align2::LEFT_CENTER, "Your friends see it too.", square(11.), MUTED);
    }

    fn goes_to(&mut self, section: usize) {
        self.section = section;
        self.search.clear();
        (self.pick, self.rests, self.follows) = (None, None, true);
    }

    fn typing(&mut self, typed: &str) {
        let into = match &mut self.name {
            Some(name) => name,
            None if self.page == Page::Finish => &mut self.finds,
            None => &mut self.search,
        };
        for letter in typed.chars() {
            if letter == '\u{8}' {
                into.pop();
            } else if into.chars().count() < 24 {
                into.push(letter);
            }
        }
    }

    fn title(&self, paint: &Painter, all: Rect, light: Color32, comes: f32, now: f64, hero: &str) {
        let at = pos2(all.left() + 40. - (1. - comes) * 200., all.top() + 54.);
        // Slashes that fly in behind it.
        for n in 0..5 {
            let n = n as f32;
            let far = smooth(comes * 1.6 - n * 0.12) * (430. - n * 46.);
            let y = at.y - 26. + n * 13.;
            let place = Rect::from_min_max(pos2(all.left() - 20., y), pos2(all.left() - 20. + far, y + 7. - n * 0.7));
            slab(paint, place, 9., thin(light, 0.55 - n * 0.08), Color32::TRANSPARENT);
        }
        let title = shout(paint, at, Align2::LEFT_CENTER, "WARDROBE", 66., thin(TEXT, comes), thin(mix(light, Color32::BLACK, 0.45), comes), 4.);
        // A light runs over the letters every few seconds.
        let run = ((now * 0.22).fract() * 4.) as f32;
        if run < 1. {
            let x = title.left() - 40. + run * (title.width() + 80.);
            let place = Rect::from_min_max(pos2(x, title.top() + 6.), pos2(x + 26., title.bottom() - 6.));
            slab(paint, place, 16., Color32::TRANSPARENT, thin(light, 0.35).additive());
        }
        if !hero.is_empty() {
            let who = paint.layout_no_wrap(hero.to_uppercase(), tall(24.), Color32::from_rgb(8, 10, 18));
            let place = Rect::from_min_size(pos2(title.right() + 22., at.y - 14.), who.size() + vec2(24., 4.));
            slab(paint, place, 8., thin(light, comes), thin(light, comes * 0.8));
            paint.galley(place.min + vec2(15., 3.), who, Color32::BLACK);
        }
    }

    fn rail(&mut self, ui: &mut Ui, place: Rect, look: &Look, light: Color32, closet: Option<&Closet>) {
        let high = (place.height() / SECTIONS.len() as f32).min(48.);
        for (n, (sign, name, at, _)) in SECTIONS.into_iter().enumerate() {
            let line = Rect::from_min_size(pos2(place.left(), place.top() + n as f32 * high), vec2(place.width(), high - 5.));
            let answer = ui.interact(line, ui.scope_id().with(("rail", n)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let over = ui.ctx().animate_bool_with_time(answer.id, answer.hovered(), 0.12);
            let on = ui.ctx().animate_bool_with_time(answer.id.with("on"), self.section == n, 0.16);
            let line = line.translate(vec2(5. * over + 8. * on, 0.));
            let dark = Color32::from_rgba_unmultiplied(10, 15, 28, 222);
            let paint = ui.painter();
            slab(paint, line, 8., mix(mix(dark, light, 0.22 * over), light, on), mix(dark, mix(light, Color32::BLACK, 0.35), on));
            slab_line(paint, line, 8., Stroke::new(1., thin(light, 0.22 + 0.4 * over + 0.4 * on)));
            let colour = mix(TEXT, Color32::from_rgb(8, 10, 18), on);
            paint.text(pos2(line.left() + 25., line.center().y), Align2::CENTER_CENTER, sign, icons(20.), mix(light, Color32::from_rgb(8, 10, 18), on));
            paint.text(pos2(line.left() + 45., line.center().y + 1.), Align2::LEFT_CENTER, name.to_uppercase(), tall(20.), colour);
            // A dot: something is worn there.
            if at > 0 && look.wears.get(at as usize).copied().flatten().is_some() {
                paint.circle_filled(pos2(line.right() - 9., line.center().y), 3., mix(light, Color32::from_rgb(8, 10, 18), on));
            }
            if answer.clicked() && closet.is_some() {
                self.goes_to(n);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn list(&mut self, ui: &mut Ui, place: Rect, closet: &Closet, look: &Look, light: Color32, now: f64, out: &mut Vec<Wants>) {
        glass(ui.painter(), place, light);
        let (_, name, at, _) = SECTIONS[self.section];
        let room = place.shrink2(vec2(14., 12.));
        shout(ui.painter(), room.left_top() + vec2(12., 14.), Align2::LEFT_CENTER, &name.to_uppercase(), 32., TEXT, thin(light, 0.6), 2.);
        let many = if self.list.len() == closet.many(at) { format!("{} TO TRY ON", self.list.len()) } else { format!("{} OF {}", self.list.len(), closet.many(at)) };
        ui.painter().text(room.right_top() + vec2(0., 9.), Align2::RIGHT_CENTER, many, square(11.5), light);
        let wears = if at <= 0 { String::new() } else { look.names.get(at as usize).cloned().unwrap_or_default() };
        if !wears.is_empty() && at != WEAPON {
            ui.painter().with_clip_rect(room).text(room.right_top() + vec2(0., 25.), Align2::RIGHT_CENTER, format!("wears {wears}"), square(10.), MUTED);
        }

        // What one types looks for it; next to it what glows.
        let field = Rect::from_min_size(room.left_top() + vec2(0., 38.), vec2(room.width() - 88., 30.));
        let types = self.name.is_none() && self.page != Page::Finish;
        search(ui, field, &self.search, "TYPE TO SEARCH", types, light, now);
        if ui.interact(field, ui.scope_id().with("search"), Sense::click()).clicked() {
            (self.name, self.page) = (None, if self.page == Page::Finish { Page::Colours } else { self.page });
        }
        let bling = Rect::from_min_size(pos2(field.right() + 8., field.top()), vec2(74., 30.));
        if button(ui, bling, icon::SPARKLE, "BLING", AMBER, 0.15, self.bling).clicked() {
            self.bling = !self.bling;
        }

        let bottom = room.bottom() - 38.;
        let inside = Rect::from_min_max(pos2(room.left(), field.bottom() + 8.), pos2(room.right(), bottom - 8.));
        let mut wanted = None;
        if self.list.is_empty() {
            ui.painter().text(inside.center(), Align2::CENTER_CENTER, "Nothing is called like that.", square(13.), MUTED);
        }
        let mut area = ScrollArea::vertical().id_salt(("closet", self.section, self.search.len(), self.bling)).auto_shrink(false).animated(false);
        if std::mem::take(&mut self.follows) {
            let to = self.pick.or_else(|| self.list.iter().position(|one| look.has(closet, at, *one)));
            area = area.vertical_scroll_offset(to.map_or(0., |to| (to as f32 * LINE - inside.height() / 2. + LINE / 2.).clamp(0., (self.list.len() as f32 * LINE - inside.height()).max(0.))));
        }
        let seconds = ui.input(|input| input.stable_dt).min(0.1);
        ui.scope_builder(UiBuilder::new().max_rect(inside), |ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            area.show_rows(ui, LINE, self.list.len(), |ui, rows| {
                for row in rows {
                    let one = self.list[row];
                    let (_, line) = ui.allocate_space(vec2(ui.available_width(), LINE));
                    let answer = ui.interact(line, ui.scope_id().with(("piece", row)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                    let (worn, picked) = (look.has(closet, at, one), self.pick == Some(row));
                    let lit = self.lit.entry(row as u64).or_insert(0.);
                    *lit += (f32::from(u8::from(answer.hovered() || picked)) - *lit) * (seconds * 16.).min(1.);
                    let suit = closet.whole(at).map(|all| all[one].styles.len());
                    row_of(ui.painter(), line.shrink2(vec2(2., 2.)), closet.name(at, one), suit, worn, *lit, light, now);
                    if answer.clicked() {
                        wanted = Some(row);
                    }
                }
            });
        });
        if let Some(row) = wanted {
            (self.pick, self.rests) = (Some(row), None);
            out.push(self.wears(closet, self.list[row], now));
        }

        let half = (room.width() - 8.) / 2.;
        let (dice, off) = (Rect::from_min_size(pos2(room.left(), bottom), vec2(half, 34.)), Rect::from_min_size(pos2(room.left() + half + 8., bottom), vec2(half, 34.)));
        if button(ui, dice, icon::DICE, "RANDOM", light, 0.25, false).clicked() && !self.list.is_empty() {
            let row = self.roll(self.list.len());
            (self.pick, self.rests, self.follows) = (Some(row), None, true);
            out.push(self.wears(closet, self.list[row], now));
        }
        if at == 0 {
            if button(ui, off, WAND, "SURPRISE ME", light, 0.9, false).clicked() {
                out.extend(self.surprises(closet, look, now));
                (self.pick, self.rests) = (None, None);
            }
        } else if at != SKIN && at != WEAPON && button(ui, off, icon::CROSS, "TAKE OFF", RED, 0.2, false).clicked() {
            (self.pick, self.rests) = (None, None);
            out.push(Wants::Tells(if at == SKINS { json!({"do": "wear", "skin": true, "styles": []}) } else { json!({"do": "wear", "styles": [], "bare": [at]}) }));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn right(&mut self, ui: &mut Ui, place: Rect, knows: &Knows, look: &Look, light: Color32, now: f64, out: &mut Vec<Wants>) {
        glass(ui.painter(), place, light);
        let room = place.shrink2(vec2(14., 12.));
        let third = (room.width() - 16.) / 3.;
        for (n, (page, sign, name)) in [(Page::Colours, COLOURS, "COLORS"), (Page::Finish, SWATCHES, "FINISH"), (Page::Outfits, KEEPS, "OUTFITS")].into_iter().enumerate() {
            let tab = Rect::from_min_size(room.left_top() + vec2(n as f32 * (third + 8.), 6.), vec2(third, 34.));
            if button(ui, tab, sign, name, light, 0.1, self.page == page).clicked() {
                (self.page, self.name) = (page, None);
            }
        }
        let back = Rect::from_min_size(pos2(room.left(), room.bottom() - 34.), vec2(room.width(), 34.));
        let inside = Rect::from_min_max(room.left_top() + vec2(0., 54.), pos2(room.right(), back.top() - 10.));
        match self.page {
            Page::Colours => self.colours(ui, inside, look, light, now, out),
            Page::Finish => self.finish(ui, inside, knows, light, now, out),
            Page::Outfits => self.outfits(ui, inside, look, light, now, out),
        }
        if button(ui, back, BACK, "BACK TO HOW I CAME IN", light, 0.12, false).clicked() {
            (self.pick, self.rests, self.mixed) = (None, None, None);
            out.push(Wants::Tells(json!({"do": "wear-back"})));
        }
    }

    fn colours(&mut self, ui: &mut Ui, room: Rect, look: &Look, light: Color32, now: f64, out: &mut Vec<Wants>) {
        let cloths = Self::cloths(look);
        let many = look.palette.len().min(10);
        if many == 0 {
            ui.painter().text(room.center(), Align2::CENTER_CENTER, "This hero has no colors of its own.", square(13.), MUTED);
            return;
        }
        self.colour = self.colour.min(many - 1);
        let paint = ui.painter().clone();
        let mut y = room.top();
        shout(&paint, pos2(room.left() + 2., y + 10.), Align2::LEFT_CENTER, "YOUR COLORS", 21., TEXT, thin(light, 0.5), 1.5);
        y += 26.;
        // Each of them as a chip; five in a line.
        let wide = (room.width() - 4. * 6.) / 5.;
        for at in 0..many {
            let chip = Rect::from_min_size(pos2(room.left() + (at % 5) as f32 * (wide + 6.), y + (at / 5) as f32 * 58.), vec2(wide - 5., 38.));
            let answer = ui.interact(chip, ui.scope_id().with(("chip", at)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let on = self.colour == at;
            let is = if on { self.mixed.map_or(look.palette[at], whole) } else { look.palette[at] };
            slab(&paint, chip.shrink(if on { 0. } else { 2. }), 7., ink(is), mix(ink(is), Color32::BLACK, 0.18));
            slab_line(&paint, chip.shrink(if on { 0. } else { 2. }), 7., Stroke::new(if on { 2.6 } else { 1. }, if on { TEXT } else if answer.hovered() { light } else { thin(SOFT, 0.35) }));
            paint.text(chip.center_bottom() + vec2(0., 9.), Align2::CENTER_CENTER, look.changes(at).0, square(9.5), if on { TEXT } else { MUTED });
            if answer.clicked() {
                (self.colour, self.mixed) = (at, None);
            }
        }
        y += many.div_ceil(5) as f32 * 58. + 2.;
        // And all that changes with the one that is picked, for whoever wonders.
        let says = paint.layout(format!("Changes: {}{}", look.changes(self.colour).1, if look.made_by_dcuo() && self.colour == 3 { ", the pattern of special skins" } else { "" }), square(11.), light, room.width() - 4.);
        let high = says.size().y.min(30.);
        paint.with_clip_rect(Rect::from_min_size(pos2(room.left(), y), vec2(room.width(), high))).galley(pos2(room.left() + 2., y), says, light);
        y += high + 8.;

        // Mixing: how strong and how bright in the field, the hue beside it.
        let was = self.mixed.unwrap_or_else(|| parts(look.palette[self.colour]));
        let mut is = was;
        let high = (room.bottom() - y - 246.).clamp(100., 230.);
        let field = Rect::from_min_size(pos2(room.left(), y), vec2(room.width() - 34., high));
        let hues = Rect::from_min_size(pos2(field.right() + 10., y), vec2(24., high));
        let full = ink(whole([is[0], 1., 1.]));
        shape(&paint, &[field.left_top(), field.right_top(), field.right_bottom(), field.left_bottom()], &[Color32::WHITE, full, full, Color32::WHITE]);
        shape(&paint, &[field.left_top(), field.right_top(), field.right_bottom(), field.left_bottom()], &[Color32::TRANSPARENT, Color32::TRANSPARENT, Color32::BLACK, Color32::BLACK]);
        paint.rect_stroke(field, 0., Stroke::new(1.2, thin(light, 0.7)), StrokeKind::Outside);
        for n in 0..12 {
            let (from, to) = (n as f32 / 12., (n + 1) as f32 / 12.);
            let part = Rect::from_min_max(pos2(hues.left(), hues.top() + from * hues.height()), pos2(hues.right(), hues.top() + to * hues.height()));
            let (a, b) = (ink(whole([from, 1., 1.])), ink(whole([to.fract(), 1., 1.])));
            shape(&paint, &[part.left_top(), part.right_top(), part.right_bottom(), part.left_bottom()], &[a, a, b, b]);
        }
        paint.rect_stroke(hues, 0., Stroke::new(1.2, thin(light, 0.7)), StrokeKind::Outside);
        let mixes = ui.interact(field, ui.scope_id().with("field"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::Crosshair);
        let hue = ui.interact(hues, ui.scope_id().with("hues"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical);
        if let Some(at) = mixes.interact_pointer_pos().filter(|_| mixes.dragged() || mixes.clicked() || mixes.is_pointer_button_down_on()) {
            (is[1], is[2]) = (((at.x - field.left()) / field.width()).clamp(0., 1.), 1. - ((at.y - field.top()) / field.height()).clamp(0., 1.));
        }
        if let Some(at) = hue.interact_pointer_pos().filter(|_| hue.dragged() || hue.clicked() || hue.is_pointer_button_down_on()) {
            is[0] = ((at.y - hues.top()) / hues.height()).clamp(0., 0.999);
            // Grey has no hue: whoever picks one wants to see it.
            (is[1], is[2]) = (is[1].max(0.25), is[2].max(0.25));
        }
        let spot = pos2(field.left() + is[1] * field.width(), field.bottom() - is[2] * field.height());
        paint.circle_filled(spot, 7., ink(whole(is)));
        paint.circle_stroke(spot, 7.5, Stroke::new(2., if is[2] > 0.6 && is[1] < 0.6 { Color32::BLACK } else { Color32::WHITE }));
        let level = hues.top() + is[0] * hues.height();
        paint.rect_stroke(Rect::from_center_size(pos2(hues.center().x, level), vec2(30., 7.)), 2., Stroke::new(2., Color32::WHITE), StrokeKind::Middle);
        y = field.bottom() + 10.;

        // Ready ones.
        let small = (room.width() - 11. * 4.) / 12.;
        for (n, colour) in INKS.into_iter().enumerate() {
            let drop = Rect::from_min_size(pos2(room.left() + (n % 12) as f32 * (small + 4.), y + (n / 12) as f32 * (small + 4.)), vec2(small, small));
            let answer = ui.interact(drop, ui.scope_id().with(("ink", n)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            paint.circle_filled(drop.center(), small / 2. - if answer.hovered() { 0. } else { 1.5 }, ink(colour));
            paint.circle_stroke(drop.center(), small / 2. - 0.5, Stroke::new(if answer.hovered() { 2. } else { 1. }, if answer.hovered() { TEXT } else { thin(SOFT, 0.35) }));
            if answer.clicked() {
                is = parts(colour);
                self.told = 0.;
            }
        }
        y += 2. * (small + 4.) + 8.;
        if is != was {
            (self.mixed, self.waits) = (Some(is), true);
        }
        // Told now and then while it is mixed, and once more when that is over.
        let still = !ui.input(|input| input.pointer.any_down());
        if self.waits && (still || now - self.told > MIXES) {
            (self.told, self.waits) = (now, false);
            if let Some(mixed) = self.mixed {
                out.push(Wants::Tells(json!({"do": "dye", "at": self.colour, "colour": whole(mixed)})));
            }
        }
        if still && !self.waits && self.mixed.is_some_and(|mixed| look.palette[self.colour] == whole(mixed)) {
            self.mixed = None;
        }

        // Which of the colours the piece has that is open on the left.
        let (_, name, at, _) = SECTIONS[self.section];
        // Skin and hair of DCUO's own heroes don't take the clothes' colours, though the game says so.
        let own: Option<&[usize]> = match at {
            SKIN if look.made_by_dcuo() => Some(&[0, 3, 2]),
            HAIR if look.made_by_dcuo() => Some(&[1]),
            _ => None,
        };
        if let Some(three) = own.or(look.uses.get(at as usize).map(|three| &three[..])).filter(|_| at > 0 && room.bottom() - y > 118.) {
            shout(&paint, pos2(room.left() + 2., y + 10.), Align2::LEFT_CENTER, &format!("THE {} USES", if at == SKIN || at == 3 { name } else { "PIECE" }.to_uppercase()), 21., TEXT, thin(light, 0.5), 1.5);
            y += 26.;
            let wide = (room.width() - 12.) / 3.;
            for (part, uses) in three.iter().enumerate() {
                let chip = Rect::from_min_size(pos2(room.left() + part as f32 * (wide + 6.), y), vec2(wide - 5., 30.));
                let answer = ui.interact(chip, ui.scope_id().with(("part", part)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                let is = look.palette.get(*uses).copied().unwrap_or_default();
                slab(&paint, chip, 6., ink(is), mix(ink(is), Color32::BLACK, 0.18));
                slab_line(&paint, chip, 6., Stroke::new(if answer.hovered() { 2. } else { 1. }, if answer.hovered() { TEXT } else { thin(SOFT, 0.4) }));
                paint.text(chip.center_bottom() + vec2(0., 8.), Align2::CENTER_CENTER, if own.is_some() { format!("{}: click", BODY[*uses]) } else { format!("part {}: click", part + 1) }, square(9.), MUTED);
                if answer.clicked() {
                    out.push(Wants::Tells(json!({"do": "dye", "place": at, "part": part, "at": (uses + 1) % look.palette.len()})));
                }
            }
        }
        let mixes = Rect::from_min_size(pos2(room.left(), room.bottom() - 34.), vec2(room.width(), 34.));
        if button(ui, mixes, SHUFFLE, "MIX MY COLORS", light, 0.6, false).clicked() {
            let colours = self.colours_that_go_together();
            self.mixed = None;
            out.extend(cloths.into_iter().zip(colours).map(|(at, colour)| Wants::Tells(json!({"do": "dye", "at": at, "colour": colour}))));
        }
    }

    fn finish(&mut self, ui: &mut Ui, room: Rect, knows: &Knows, light: Color32, now: f64, out: &mut Vec<Wants>) {
        let (_, name, _, part) = SECTIONS[self.section];
        let paint = ui.painter().clone();
        let is = knows.made_of.as_array().into_iter().flatten().find(|one| one[0] == part).and_then(|one| one[1].as_str());
        shout(&paint, pos2(room.left() + 2., room.top() + 10.), Align2::LEFT_CENTER, &format!("{} MADE OF", if part == "Everything" { "ALL CLOTHES" } else { name }.to_uppercase()), 21., TEXT, thin(light, 0.5), 1.5);
        paint.text(pos2(room.right(), room.top() + 10.), Align2::RIGHT_CENTER, is.unwrap_or("as it was made"), square(11.), light);
        let field = Rect::from_min_size(room.left_top() + vec2(0., 26.), vec2(room.width(), 30.));
        search(ui, field, &self.finds, "GOLD, ICE, CHROME...", self.name.is_none(), light, now);
        let Some(all) = knows.materials else {
            paint.text(room.center(), Align2::CENTER_CENTER, "Getting them...", square(13.), MUTED);
            return;
        };
        let words = self.finds.to_lowercase();
        let some: Vec<&(u64, String, String)> = all.iter().filter(|one| words.split_whitespace().all(|word| one.2.contains(word))).collect();
        let off = Rect::from_min_size(pos2(room.left(), room.bottom() - 34.), vec2(room.width(), 34.));
        let inside = Rect::from_min_max(pos2(room.left(), field.bottom() + 8.), pos2(room.right(), off.top() - 8.));
        ui.scope_builder(UiBuilder::new().max_rect(inside), |ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            ScrollArea::vertical().id_salt(("finish", self.finds.len())).auto_shrink(false).show_rows(ui, LINE, some.len(), |ui, rows| {
                for row in rows {
                    let (_, line) = ui.allocate_space(vec2(ui.available_width(), LINE));
                    let answer = ui.interact(line, ui.scope_id().with(("finish", row)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                    let lit = ui.ctx().animate_bool_with_time(answer.id, answer.hovered(), 0.1);
                    row_of(ui.painter(), line.shrink2(vec2(2., 2.)), &some[row].1, None, is == Some(some[row].1.as_str()), lit, light, now);
                    if answer.clicked() {
                        self.put_on = Some((some[row].1.clone(), now));
                        out.push(Wants::Tells(json!({"do": "material", "part": part, "number": some[row].0})));
                    }
                }
            });
        });
        if button(ui, off, icon::CROSS, "AS IT WAS MADE", RED, 0.2, false).clicked() {
            out.push(Wants::Tells(json!({"do": "material", "part": part})));
        }
    }

    fn keeps(&mut self, name: String, look: &Look) -> Wants {
        let name = name.trim().to_owned();
        let name = if name.is_empty() { (1..).map(|n| format!("Outfit {n}")).find(|name| !look.outfits.contains(name)).unwrap_or_default() } else { name };
        Wants::Tells(json!({"do": "outfit-save", "name": name}))
    }

    fn outfits(&mut self, ui: &mut Ui, room: Rect, look: &Look, light: Color32, now: f64, out: &mut Vec<Wants>) {
        let paint = ui.painter().clone();
        shout(&paint, pos2(room.left() + 2., room.top() + 10.), Align2::LEFT_CENTER, "MY OUTFITS", 21., TEXT, thin(light, 0.5), 1.5);
        paint.text(pos2(room.right(), room.top() + 10.), Align2::RIGHT_CENTER, format!("{} kept", look.outfits.len()), square(11.), light);
        let field = Rect::from_min_size(room.left_top() + vec2(0., 26.), vec2(room.width(), 34.));
        let mut kept = None;
        match &self.name {
            Some(name) => {
                let half = Rect::from_min_size(field.min, vec2(field.width() - 88., 34.));
                search(ui, half, name, "NAME IT", true, light, now);
                if button(ui, Rect::from_min_max(pos2(half.right() + 8., field.top()), field.max), icon::CHECK, "KEEP", light, 1., false).clicked() {
                    kept = Some(name.clone());
                }
            }
            None => {
                if button(ui, field, KEEPS, "KEEP WHAT I WEAR", light, 0.9, false).clicked() {
                    self.name = Some(String::new());
                }
            }
        }
        if let Some(name) = kept {
            self.name = None;
            out.push(self.keeps(name, look));
        }
        // The two looks one changes between with the phone.
        let bottom = room.bottom() - 58.;
        paint.text(pos2(room.left() + 2., bottom + 8.), Align2::LEFT_CENTER, "Keep it as one of the two looks of your phone:", square(10.), MUTED);
        let half = (room.width() - 8.) / 2.;
        for (n, (sign, name, look)) in [(icon::SHIELD, "HERO SUIT", "suit"), (icon::PERSON, "CIVILIAN", "civilian")].into_iter().enumerate() {
            if button(ui, Rect::from_min_size(pos2(room.left() + n as f32 * (half + 8.), bottom + 20.), vec2(half, 34.)), sign, name, light, 0.15, false).clicked() {
                self.put_on = Some((format!("Kept as {}", name.to_lowercase()), now));
                out.push(Wants::Tells(json!({"do": "look-save", "look": look})));
            }
        }
        let inside = Rect::from_min_max(pos2(room.left(), field.bottom() + 10.), pos2(room.right(), bottom - 6.));
        if look.outfits.is_empty() {
            paint.text(inside.center(), Align2::CENTER_CENTER, "Nothing kept yet.\nDress up, then keep it here.", square(12.5), MUTED);
        }
        if self.throws.as_ref().is_some_and(|throws| now - throws.1 > 3.) {
            self.throws = None;
        }
        ui.scope_builder(UiBuilder::new().max_rect(inside), |ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            ScrollArea::vertical().id_salt("outfits").auto_shrink(false).show_rows(ui, 42., look.outfits.len(), |ui, rows| {
                for row in rows {
                    let name = &look.outfits[row];
                    let (_, line) = ui.allocate_space(vec2(ui.available_width(), 42.));
                    let line = line.shrink2(vec2(2., 3.));
                    let bin = Rect::from_min_max(pos2(line.right() - 40., line.top()), line.max);
                    let body = Rect::from_min_max(line.min, pos2(bin.left() - 6., line.bottom()));
                    let answer = ui.interact(body, ui.scope_id().with(("outfit", name)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                    let lit = ui.ctx().animate_bool_with_time(answer.id, answer.hovered(), 0.1);
                    row_of(ui.painter(), body, name, None, false, lit, light, now);
                    let sure = self.throws.as_ref().is_some_and(|throws| throws.0 == *name);
                    // Twice, or it is not thrown away.
                    if button(ui, bin, if sure { icon::CHECK } else { TRASH }, "", RED, if sure { 1. } else { 0.15 }, sure).clicked() {
                        self.throws = if sure { None } else { Some((name.clone(), now)) };
                        if sure {
                            out.push(Wants::Tells(json!({"do": "outfit-drop", "name": name})));
                        }
                    }
                    if answer.clicked() {
                        self.put_on = Some((name.clone(), now));
                        out.push(Wants::Tells(json!({"do": "outfit", "name": name})));
                    }
                }
            });
        });
    }

    /// What is put on goes over the hero as a band of light, and its name comes up large.
    fn shines(&self, paint: &Painter, middle: Rect, light: Color32, now: f64) {
        let Some((name, when)) = &self.put_on else { return };
        let old = (now - when) as f32;
        if old > 1.9 {
            return;
        }
        let paint = &paint.with_clip_rect(middle);
        let run = old / 0.55;
        if run < 1. {
            let wide = 190.;
            let y = middle.bottom() - 40. - smooth(run) * (middle.height() - 60.);
            let bright = thin(light, 0.55 * (1. - run * run)).additive();
            let clear = Color32::TRANSPARENT;
            for (far, side) in [(70., 1.), (12., -1.)] {
                let (l, r) = (middle.center().x - wide, middle.center().x + wide);
                shape(paint, &[pos2(l, y), pos2(middle.center().x, y), pos2(middle.center().x, y + far * side), pos2(l, y + far * side)], &[clear, bright, clear, clear]);
                shape(paint, &[pos2(middle.center().x, y), pos2(r, y), pos2(r, y + far * side), pos2(middle.center().x, y + far * side)], &[bright, clear, clear, clear]);
            }
            for n in 0..14u32 {
                // Sparks that stay behind where it went.
                let (a, b) = (((n * 73 + 11) % 97) as f32 / 97., ((n * 41 + 29) % 89) as f32 / 89.);
                let at = pos2(middle.center().x + (a - 0.5) * wide * 1.5, y + 20. + b * 90. * run);
                let size = 1.5 + 3.5 * b * (1. - run);
                paint.add(Shape::convex_polygon(vec![at - vec2(0., size * 1.7), at + vec2(size * 0.6, 0.), at + vec2(0., size * 1.7), at - vec2(size * 0.6, 0.)], thin(Color32::WHITE, 0.8 * (1. - run)).additive(), Stroke::NONE));
            }
        }
        let shows = smooth(old / 0.16) * (1. - smooth((old - 1.4) / 0.5));
        let grown = 1. + 0.5 * (1. - smooth(old / 0.2));
        let mut size = 46. * grown;
        let wide = paint.layout_no_wrap(name.to_uppercase(), tall(46.), TEXT).size().x;
        size *= ((middle.width() - 60.) / wide).min(1.);
        let at = pos2(middle.center().x, middle.bottom() - 74.);
        let back = Rect::from_center_size(at, vec2((wide.min(middle.width() - 60.) + 70.) * smooth(old / 0.22), 46.));
        slab(paint, back, 14., Color32::TRANSPARENT, thin(Color32::from_rgb(6, 9, 18), 0.75 * shows));
        shout(paint, at + vec2(0., 2.), Align2::CENTER_CENTER, &name.to_uppercase(), size, thin(TEXT, shows), thin(mix(light, Color32::BLACK, 0.3), shows), 3.);
    }
}

/// A field one types in. What is asked for stands in it as long as it is empty.
fn search(ui: &Ui, place: Rect, text: &str, asks: &str, on: bool, light: Color32, now: f64) {
    let paint = ui.painter();
    slab(paint, place, 7., Color32::from_rgba_unmultiplied(3, 6, 14, 235), Color32::from_rgba_unmultiplied(8, 13, 26, 235));
    slab_line(paint, place, 7., Stroke::new(1.2, thin(light, if on { 0.9 } else { 0.35 })));
    paint.text(pos2(place.left() + 20., place.center().y), Align2::CENTER_CENTER, LOOKS_FOR, icons(15.), light);
    let at = pos2(place.left() + 34., place.center().y + 1.);
    let words = if text.is_empty() { paint.text(at + vec2(4., 0.), Align2::LEFT_CENTER, asks, square(11.), thin(MUTED, 0.8)); at.x } else { paint.text(at, Align2::LEFT_CENTER, text.to_uppercase(), tall(20.), TEXT).right() };
    if on && now.fract() < 0.55 {
        paint.rect_filled(Rect::from_center_size(pos2(words + 2., at.y - 1.), vec2(2., 17.)), 0., light);
    }
}

/// One line of a list: dark, lit when the pointer is on it, and in the hero's colour when it is worn.
#[allow(clippy::too_many_arguments)]
fn row_of(paint: &Painter, line: Rect, name: &str, pieces: Option<usize>, worn: bool, lit: f32, light: Color32, now: f64) {
    let dark = Color32::from_rgba_unmultiplied(20, 28, 48, 190);
    let place = Rect::from_min_max(pos2(line.left() + 6. * lit, line.top()), pos2(line.right() - 8., line.bottom()));
    let (from, to) = if worn { (light, mix(light, Color32::from_rgb(10, 14, 26), 0.55)) } else { (mix(dark, light, 0.40 * lit), mix(Color32::from_rgba_unmultiplied(12, 17, 32, 120), light, 0.12 * lit)) };
    slab(paint, place, 6., from, to);
    if worn || lit > 0.05 {
        slab_line(paint, place, 6., Stroke::new(1.2, thin(light, if worn { 1. } else { lit * 0.9 })));
    }
    if worn {
        // A light that runs along what is worn.
        let run = ((now * 0.45).fract() as f32 * 1.6 - 0.3) * place.width();
        let gleam = Rect::from_min_max(pos2(place.left() + run, place.top()), pos2(place.left() + run + 34., place.bottom()));
        slab(&paint.with_clip_rect(place.shrink(1.).intersect(paint.clip_rect())), gleam, 10., Color32::TRANSPARENT, Color32::from_white_alpha(70).additive());
    }
    let ink = if worn { Color32::from_rgb(8, 10, 18) } else { mix(SOFT, TEXT, lit) };
    let mut left = place.left() + 16.;
    if worn {
        paint.text(pos2(left + 7., place.center().y), Align2::CENTER_CENTER, icon::CHECK, icons(16.), ink);
        left += 20.;
    }
    // What glows says so with a sign of its own instead of a word.
    let (short, bling) = name.strip_suffix(" Bling").map_or((name, false), |short| (short, true));
    let mut right = place.right() - 10.;
    if let Some(pieces) = pieces {
        right = paint.text(pos2(right, place.center().y + 1.), Align2::RIGHT_CENTER, format!("{pieces} pcs"), square(9.5), if worn { SOFT } else { MUTED }).left() - 8.;
    }
    if bling {
        right = paint.text(pos2(right, place.center().y), Align2::RIGHT_CENTER, icon::SPARKLE, icons(14.), AMBER).left() - 6.;
    }
    let clip = Rect::from_min_max(place.min, pos2(right, place.max.y));
    paint.with_clip_rect(clip.intersect(paint.clip_rect())).text(pos2(left, place.center().y + 1.), Align2::LEFT_CENTER, short.to_uppercase(), tall(19.), ink);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_come_back_as_they_were() {
        for colour in INKS.into_iter().chain([[1, 2, 3], [200, 200, 200], [90, 10, 250]]) {
            let back = whole(parts(colour));
            assert!((0..3).all(|n| colour[n].abs_diff(back[n]) <= 1), "{colour:?} {back:?}");
        }
    }

    #[test]
    fn it_reads_what_the_server_says() {
        let closet = Closet::read(&json!({"pieces": [[7, 14, "Tank Top"], [8, 14, "Absolute Batman Bling"], [9, 5, "Hood"]], "suits": [["Night", [8, 9]]], "weapons": [[77, "Long Bow"]], "weapon": 3})).unwrap();
        assert_eq!((closet.many(14), closet.many(0), closet.many(13), closet.name(13, 0)), (2, 1, 1, "Long Bow"));
        let look = Look::read(&json!({"open": true, "wears": {"14": [8, "Absolute Batman Bling"], "5": [9, null]}, "palette": [[1, 2, 3], [200, 10, 10]], "uses": [[0, 1, 1], [0, 0, 0]], "weapon": 77, "outfits": ["A"]}));
        assert!(look.open && look.has(&closet, 0, 0) && look.has(&closet, 14, 1) && !look.has(&closet, 14, 0) && look.has(&closet, 13, 0));
        assert_eq!((look.palette[1], look.uses[0], look.outfits.len()), ([200, 10, 10], [0, 1, 1], 1));
        let mut wardrobe = Wardrobe { search: "bat bling".into(), section: SECTIONS.iter().position(|one| one.2 == 14).unwrap(), ..Default::default() };
        wardrobe.finds(&closet);
        assert_eq!(wardrobe.list, [1]);
        assert_eq!(wardrobe.wears(&closet, 1, 0.), Wants::Tells(json!({"do": "wear", "styles": [8]})));
    }

    #[test]
    fn a_colour_is_called_by_what_it_changes() {
        let wears = |places: &[usize]| places.iter().map(|place| (place.to_string(), json!([1, if *place == 9 { "None" } else { "Something" }]))).collect::<serde_json::Map<String, Value>>();
        // From DCUO's creator: hair and skin name the clothes' colours too, and have their own.
        let mut uses = vec![[4, 5, 6]; 20];
        (uses[14], uses[15], uses[12]) = ([5, 5, 6], [5, 5, 5], [5, 5, 6]);
        uses[9] = [7, 7, 7];
        let look = Look::read(&json!({"wears": wears(&[3, 8, 9, 10, 12, 14, 15, 19]), "palette": vec![[1, 2, 3]; 8], "uses": uses}));
        assert_eq!([0, 1, 4, 5, 6, 7].map(|at| look.changes(at).0), ["SKIN", "HAIR", "SHOULDERS +1", "SUIT 1", "SUIT 2", "NOT USED"]);
        assert_eq!(look.changes(5).1, "Shoulders, Chest, Hands, Legs, Feet");
        assert_eq!(Wardrobe::cloths(&look), [4, 5, 6]);
        // One of ours: cloth, light, dark, skin, hair.
        let mut uses = vec![[0, 1, 2]; 20];
        (uses[3], uses[19], uses[5]) = ([4; 3], [3; 3], [0, 0, 0]);
        let look = Look::read(&json!({"wears": wears(&[3, 5, 14, 19]), "palette": vec![[1, 2, 3]; 5], "uses": uses}));
        assert_eq!([0, 1, 2, 3, 4].map(|at| look.changes(at).0), ["HEAD +1", "CHEST", "CHEST", "SKIN", "HAIR"]);
        assert_eq!(Wardrobe::cloths(&look), [0, 1, 2]);
    }
}
