//! What is behind everything: a city at night, drawn here out of nothing but boxes and light, and now and then a hero who
//! shoots across it.
use crate::ui::{mix, BLUE, RED, VOID};
use eframe::egui::{epaint::Vertex, pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke};

/// Always the same dice, so the city stands still.
struct Dice(u32);

impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }
}

struct House {
    /// Shares of the picture's width and height.
    left: f32,
    wide: f32,
    high: f32,
    mast: bool,
    /// (across, up, how bright, how it flickers), in shares of the house.
    windows: Vec<(f32, f32, f32, f32)>,
}

pub struct Sky {
    rows: Vec<Vec<House>>,
    stars: Vec<(f32, f32, f32)>,
}

const AWAY: [Color32; 3] = [Color32::from_rgb(20, 30, 62), Color32::from_rgb(13, 20, 43), Color32::from_rgb(6, 9, 20)];
/// Seconds from one hero to the next, and how long one takes to cross.
const EVERY: f32 = 11.;
const TAKES: f32 = 1.5;

/// A box whose colour changes from its top to its bottom.
fn shade(paint: &Painter, at: Rect, top: Color32, bottom: Color32) {
    let mut mesh = Mesh::default();
    for (pos, color) in [(at.left_top(), top), (at.right_top(), top), (at.right_bottom(), bottom), (at.left_bottom(), bottom)] {
        mesh.vertices.push(Vertex { pos, uv: eframe::egui::epaint::WHITE_UV, color });
    }
    mesh.indices = vec![0, 1, 2, 0, 2, 3];
    paint.add(Shape::mesh(mesh));
}

/// Light around a place, brightest in the middle.
fn glow(paint: &Painter, at: Pos2, size: f32, color: Color32) {
    let mut mesh = Mesh::default();
    mesh.vertices.push(Vertex { pos: at, uv: eframe::egui::epaint::WHITE_UV, color });
    for n in 0..=36u32 {
        let turn = n as f32 / 36. * std::f32::consts::TAU;
        mesh.vertices.push(Vertex { pos: at + vec2(turn.cos(), turn.sin()) * size, uv: eframe::egui::epaint::WHITE_UV, color: Color32::TRANSPARENT });
        if n > 0 {
            mesh.indices.extend([0, n, n + 1]);
        }
    }
    paint.add(Shape::mesh(mesh));
}

impl Sky {
    pub fn new() -> Self {
        let mut dice = Dice(0x51ED_270B);
        let rows = (0..3).map(|row| {
            let (mut left, mut houses) = (-0.02, Vec::new());
            while left < 1.02 {
                let wide = 0.028 + 0.03 * dice.roll() + 0.012 * row as f32;
                let high = [0.46, 0.33, 0.19][row] * (0.55 + 0.75 * dice.roll().powi(2) + 0.2 * dice.roll());
                let many = if row == 2 { 5 } else { 11 };
                let windows = (0..many).map(|_| (0.12 + 0.72 * (dice.roll() * 5.).floor() / 5., (dice.roll() * 16.).floor() / 16. * 0.9 + 0.05, 0.25 + 0.75 * dice.roll(), dice.roll())).collect();
                houses.push(House { left, wide, high, mast: dice.roll() > 0.72, windows });
                left += wide + 0.004 * dice.roll();
            }
            houses
        }).collect();
        Self { rows, stars: (0..90).map(|_| (dice.roll(), dice.roll() * 0.6, dice.roll())).collect() }
    }

    /// `time` in seconds: it stands still when it does.
    pub fn show(&self, paint: &Painter, all: Rect, time: f32) {
        let (w, h) = (all.width(), all.height());
        shade(paint, all, Color32::from_rgb(9, 12, 30), Color32::from_rgb(38, 26, 62));
        glow(paint, all.lerp_inside(vec2(0.80, 0.30)), h * 0.62, Color32::from_rgba_premultiplied(26, 38, 82, 0));
        glow(paint, all.lerp_inside(vec2(0.30, 1.05)), h * 0.8, Color32::from_rgba_premultiplied(74, 20, 34, 0));
        for (x, y, light) in &self.stars {
            let blink = 0.6 + 0.4 * (time * (0.5 + light) + light * 40.).sin();
            paint.circle_filled(all.lerp_inside(vec2(*x, *y)), 0.5 + 0.8 * light, Color32::from_white_alpha((150. * light * blink) as u8));
        }
        let moon = all.lerp_inside(vec2(0.80, 0.25));
        paint.circle_filled(moon, h * 0.075, Color32::from_rgb(214, 222, 240));
        paint.circle_filled(moon + vec2(-h * 0.02, -h * 0.012), h * 0.014, Color32::from_rgb(190, 200, 224));
        paint.circle_filled(moon + vec2(h * 0.024, h * 0.022), h * 0.02, Color32::from_rgb(194, 204, 226));
        self.hero(paint, all, time);
        for (row, houses) in self.rows.iter().enumerate() {
            for house in houses {
                let at = Rect::from_min_max(pos2(all.left() + house.left * w, all.bottom() - house.high * h), pos2(all.left() + (house.left + house.wide) * w, all.bottom()));
                shade(paint, at, AWAY[row], mix(AWAY[row], VOID, 0.55));
                if house.mast {
                    let top = pos2(at.center().x, at.top() - 0.035 * h);
                    paint.line_segment([pos2(at.center().x, at.top()), top], Stroke::new(1.5, AWAY[row]));
                    if (time * 0.7 + house.left * 9.).fract() < 0.5 {
                        paint.circle_filled(top, 1.8, RED);
                    }
                }
                for (x, y, light, flickers) in &house.windows {
                    // One of them goes out for a while now and then.
                    if (time * 0.05 + flickers * 7.).fract() < 0.12 {
                        continue;
                    }
                    let size = vec2(2.4 + row as f32 * 0.7, 3.4 + row as f32);
                    let color = if *flickers > 0.8 { Color32::from_rgb(120, 180, 255) } else { Color32::from_rgb(255, 208, 120) };
                    paint.rect_filled(Rect::from_min_size(at.lerp_inside(vec2(*x, *y)), size), 0, color.gamma_multiply(light * [0.5, 0.65, 0.8][row]));
                }
            }
        }
    }

    fn hero(&self, paint: &Painter, all: Rect, time: f32) {
        let (round, passed) = ((time / EVERY).floor() as u32, time % EVERY);
        if passed > TAKES {
            return;
        }
        let mut dice = Dice(round.wrapping_mul(0x9E37_79B9) | 1);
        for _ in 0..4 {
            dice.roll();
        }
        let (low, high) = (0.42 + 0.2 * dice.roll(), 0.06 + 0.2 * dice.roll());
        let at = |share: f32| all.lerp_inside(vec2(-0.1 + 1.25 * share, low + (high - low) * share * share));
        let now = passed / TAKES;
        // The way it came fades behind it, red below and blue above, as two capes would.
        let steps = 26;
        for n in 0..steps {
            let (from, to) = (now - 0.30 * (n + 1) as f32 / steps as f32, now - 0.30 * n as f32 / steps as f32);
            let left = 1. - n as f32 / steps as f32;
            for (off, color) in [(1.6, RED), (-1.6, BLUE)] {
                paint.line_segment([at(from) + vec2(0., off), at(to) + vec2(0., off)], Stroke::new(3.2 * left, color.gamma_multiply(0.75 * left)));
            }
        }
        glow(paint, at(now), 30., Color32::from_rgba_premultiplied(120, 130, 150, 0));
        paint.circle_filled(at(now), 2.8, Color32::WHITE);
    }
}
