//! Our own hero select, over DCUO's: everybody who was ever made stands there together, waist up against black, and whoever is looked at steps forward.
//! They are the heroes themselves (`stage`): the server lists one at a time, the game shows it, and everything it draws of it is kept.
use crate::link::Link;
use egui::{pos2, vec2, Align2, Color32, FontId, Key, Pos2, Rect, Stroke, Ui};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Instant;

/// How long the game takes to dress a hero, and how many pictures of its pose are kept.
const DRESSES: f32 = 2.3;
const PICTURES: usize = 26;
/// How everybody stands: an animation of the game, and from which moment of it on.
const POSES: [(&str, f32); 8] = [("EMOTEHEROICPOSE01", 1.1), ("EMOTECHESTPUFF01", 0.9), ("EMOTEFLEX01", 1.0), ("EMOTETAUNT01", 0.9), ("EMOTEPOINT01", 0.8), ("EMOTELAUGHEVIL01", 1.0), ("EMOTESPITE01", 0.9), ("EMOTEWARY01", 0.9)];

static SHOWS: AtomicBool = AtomicBool::new(false);
static CLICK: AtomicU32 = AtomicU32::new(0);
static SAID: Mutex<Vec<Hero>> = Mutex::new(Vec::new());

#[derive(Clone, Default, PartialEq)]
struct Hero {
    slot: i64,
    name: String,
    about: String,
    look: String,
}

pub fn shows() -> bool {
    SHOWS.load(Relaxed)
}

/// What the server said about everybody.
pub fn told(said: &Value) {
    let Some(all) = said.as_array() else { return };
    let text = |one: &Value, what: &str| one[what].as_str().unwrap_or("").to_owned();
    if let Ok(mut heroes) = SAID.lock() {
        *heroes = all.iter().map(|one| Hero { slot: one["slot"].as_i64().unwrap_or(0), name: text(one, "name"), about: text(one, "about"), look: text(one, "look") }).collect();
    }
}

/// Where a click of ours is, in the game's window.
pub fn clicks() -> Option<[i32; 2]> {
    let at = CLICK.load(Relaxed);
    (at != 0).then_some([(at & 0xffff) as i32, (at >> 16) as i32])
}

/// Presses the game's own Play, which is under ours.
unsafe fn press(size: (u32, u32), passed: f32, done: &mut usize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE};
    const STEPS: [(f32, u32, usize); 4] = [(0.15, WM_MOUSEMOVE, 0), (0.3, WM_MOUSEMOVE, 0), (0.45, WM_LBUTTONDOWN, 1), (0.6, WM_LBUTTONUP, 0)];
    let part = size.1 as f32 / 1080.;
    let at = (size.0 as f32 / 2. - 105. * part) as u32 | ((size.1 as f32 / 2. + 239. * part) as u32) << 16;
    CLICK.store(at, Relaxed);
    while let Some((when, message, how)) = STEPS.get(*done).filter(|step| passed >= step.0) {
        let _ = when;
        PostMessageW(crate::hooks::WINDOW.load(Relaxed) as _, *message, *how, at as isize);
        *done += 1;
    }
}

enum Does {
    Waits,
    /// Whom the game shows for its picture, since when, and whether that was asked for.
    Looks(usize, Instant, bool),
    Plays(usize, Instant, usize, u32),
}

pub struct Roster {
    heroes: Vec<Hero>,
    /// Nobody could be kept of these.
    none: Vec<String>,
    turns: Vec<f32>,
    ready: bool,
    asked: Option<Instant>,
    opened: Option<Instant>,
    looks: f32,
    does: Does,
    /// The game's own screen is wanted: to make somebody, or to delete one.
    away: bool,
    picked: usize,
    /// How far each one has stepped forward.
    out: Vec<f32>,
    held: u16,
    began: Option<Instant>,
    then: Option<Instant>,
}

impl Default for Roster {
    fn default() -> Self {
        Self { heroes: vec![], none: vec![], turns: vec![], ready: false, asked: None, opened: None, looks: 0., does: Does::Waits, away: false, picked: 0, out: vec![], held: u16::MAX, began: None, then: None }
    }
}

/// Where somebody stands on the stage, in centimetres: beside the middle, higher up, and towards the player. The first ones are in front.
fn place(at: usize, many: usize) -> [f32; 3] {
    const FRONT: [[f32; 3]; 7] = [[-36., 0., 34.], [44., 0., 20.], [4., 3., -48.], [-92., 0., -22.], [100., 0., -30.], [-142., 2., -72.], [152., 2., -80.]];
    if let Some(front) = FRONT.get(at) {
        return if many == 1 { [0., 0., 30.] } else { *front };
    }
    // Everybody else is a crowd behind them.
    let (row, n) = ((at - 7) / 8, (at - 7) % 8);
    let side = if n % 2 == 0 { -1. } else { 1. };
    [side * (n as f32 / 2. + 0.3) * 62. + row as f32 * 16., 26. + 24. * row as f32, -170. - 90. * row as f32]
}

impl Roster {
    /// Once a picture. True: it has the whole of it.
    pub unsafe fn goes(&mut self, link: &Link, size: (u32, u32)) -> bool {
        // Checks press the game's own Play.
        let wanted = crate::doom::choosing() && (self.began.is_some() || crate::ways::body().is_none()) && (!crate::snap::wanted() || std::env::var_os("DCUO_ROSTER").is_some());
        if !wanted {
            if self.began.take().is_some() {
                self.hides();
                *self = Self::default();
                crate::stage::clears();
            }
            return false;
        }
        let heroes = SAID.lock().map(|said| said.clone()).unwrap_or_default();
        if heroes.is_empty() || self.away {
            if self.away && windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x77) < 0 && crate::hooks::is_looked_at() {
                self.away = false;
            }
            return false;
        }
        if heroes != self.heroes {
            self.out = vec![0.; heroes.len()];
            self.turns = vec![0.; heroes.len()];
            self.picked = self.picked.min(heroes.len() - 1);
            self.heroes = heroes;
            if matches!(self.does, Does::Looks(..)) {
                self.does = Does::Waits;
            }
        }
        self.began.get_or_insert_with(Instant::now);
        if !SHOWS.swap(true, Relaxed) {
            crate::hooks::OPEN.store(true, Relaxed);
        }
        match &mut self.does {
            Does::Waits => {
                if let Some(next) = self.heroes.iter().position(|hero| !self.none.contains(&hero.look) && !crate::stage::has(&hero.look)) {
                    link.send(json!({"do": "screen", "only": self.heroes[next].slot}));
                    self.does = Does::Looks(next, Instant::now(), false);
                }
            }
            Does::Looks(who, since, keeps) => {
                // The first one comes with the whole place around it, which takes its time.
                if !self.ready && self.asked.is_none_or(|asked| asked.elapsed().as_secs_f32() > 0.4) {
                    self.asked = Some(Instant::now());
                    self.ready = crate::stage::there() || self.began.is_some_and(|began| began.elapsed().as_secs() > 100);
                    *since = Instant::now();
                }
                if !self.ready {
                    return true;
                }
                let (hero, passed) = (&self.heroes[*who], since.elapsed().as_secs_f32());
                let takes = DRESSES;
                let (pose, from) = POSES[*who % POSES.len()];
                if passed > takes - 0.7 {
                    crate::stage::poses(pose, from + 0.6 * crate::stage::shown() as f32 / PICTURES as f32);
                }
                if !*keeps && passed > takes {
                    *keeps = crate::stage::begins();
                }
                if *keeps && crate::stage::shown() > PICTURES || passed > takes + 4. {
                    if !crate::stage::ends(&hero.look) {
                        self.none.push(hero.look.clone());
                    }
                    self.does = Does::Waits;
                }
            }
            Does::Plays(who, since, done, tries) => {
                let passed = since.elapsed().as_secs_f32();
                if *done == 0 && *tries == 0 && passed < 0.05 {
                    link.send(json!({"do": "screen", "only": self.heroes[*who].slot}));
                }
                press(size, passed - 1.3, done);
                if passed > 5. {
                    (*since, *done, *tries) = (Instant::now(), 0, *tries + 1);
                    if *tries > 3 {
                        // The game's own screen knows why it doesn't go on.
                        self.leaves(link);
                        return false;
                    }
                }
            }
        }
        true
    }

    fn hides(&mut self) {
        CLICK.store(0, Relaxed);
        if SHOWS.swap(false, Relaxed) {
            crate::menu::HOLD.store(true, Relaxed);
            crate::hooks::OPEN.store(false, Relaxed);
        }
    }

    fn leaves(&mut self, link: &Link) {
        link.send(json!({"do": "screen", "only": 0}));
        (self.away, self.does) = (true, Does::Waits);
        self.hides();
    }

    /// What is pressed on a controller (its buttons and the right stick), on the keyboard, and with the mouse, whose wheel goes from one to the next.
    pub fn steers(&mut self, link: &Link, pad: Option<(u16, f32)>, keys: &[Key], letters: &str, mouse: Pos2, (clicked, wheel): (bool, f32), screen: egui::Vec2) {
        let (buttons, right) = pad.unwrap_or((0, 0.));
        // Everybody looks where the mouse is, or where the right stick goes.
        let to = if pad.is_some() && right.abs() > 0.2 { right } else { mouse.x / screen.x.max(1.) * 2. - 1. };
        self.looks += (to.clamp(-1., 1.) - self.looks) * 0.12;
        let fresh = buttons & !std::mem::replace(&mut self.held, buttons);
        if matches!(self.does, Does::Plays(..)) || !self.is_full() {
            return;
        }
        let order = {
            let mut order: Vec<usize> = (0..self.heroes.len()).collect();
            order.sort_by(|a, b| place(*a, self.heroes.len())[0].total_cmp(&place(*b, self.heroes.len())[0]));
            order
        };
        let now = order.iter().position(|one| *one == self.picked).unwrap_or(0) as i32;
        let goes = i32::from(fresh & 8 != 0 || wheel < 0. || keys.contains(&Key::ArrowRight)) - i32::from(fresh & 4 != 0 || wheel > 0. || keys.contains(&Key::ArrowLeft));
        if goes != 0 {
            self.picked = order[(now + goes).rem_euclid(order.len() as i32) as usize];
        }
        // Nobody is taken by pointing at it. A click on whoever stands in front plays it.
        let on = clicked && {
            let (stands, shape) = (self.stands(self.picked), screen.x / screen.y.max(1.));
            let ([x, top, _], [side, ..]) = (crate::stage::seen([stands[0], stands[1] + 200., stands[2]], shape), crate::stage::seen([stands[0] + 42., stands[1] + 130., stands[2]], shape));
            (mouse.x / screen.x - x).abs() < side - x && mouse.y / screen.y > top
        };
        if fresh & 0x8000 != 0 || letters.contains(['c', 'C']) {
            return self.leaves(link);
        }
        if fresh & 0x1000 != 0 || keys.contains(&Key::Enter) || on {
            self.does = Does::Plays(self.picked, Instant::now(), 0, 0);
        }
    }

    /// Where somebody is now: who is looked at comes out of its place, the others go back a little.
    fn stands(&self, at: usize) -> [f32; 3] {
        let ([x, y, z], out) = (place(at, self.heroes.len()), self.out[at]);
        let mix = |a: f32, b: f32| a + (b - a) * out;
        let back = 26. * self.out[self.picked] * (1. - out);
        if at == self.picked {
            return [mix(x, 0.), mix(y, 0.), mix(z, 66.)];
        }
        // They make room for whoever comes forward: half of them on each side.
        let mut others: Vec<usize> = (0..self.heroes.len().min(7)).filter(|one| *one != self.picked).collect();
        others.sort_by(|a, b| place(*a, self.heroes.len())[0].total_cmp(&place(*b, self.heroes.len())[0]));
        let (room, half) = (self.out[self.picked], others.len().div_ceil(2));
        let Some(rank) = others.iter().position(|one| *one == at) else { return [x, y, z - back] };
        let (side, away) = if rank < half { (-1., half - 1 - rank) } else { (1., rank - half) };
        let to = [side * (118. + 62. * away as f32), 0., -14. - 84. * away as f32];
        [x + (to[0] - x) * room, y + (to[1] - y) * room, z + (to[2] - z) * room]
    }

    /// Everybody is there. Before that nobody is shown.
    fn is_full(&self) -> bool {
        self.heroes.iter().all(|hero| self.none.contains(&hero.look) || crate::stage::has(&hero.look))
    }

    /// Everybody, in the game's own picture.
    pub unsafe fn stage(&mut self, device: &windows::Win32::Graphics::Direct3D9::IDirect3DDevice9) {
        if !self.is_full() {
            return;
        }
        self.opened.get_or_insert_with(Instant::now);
        let seconds = self.then.replace(Instant::now()).map_or(0., |then| then.elapsed().as_secs_f32()).min(0.1);
        for (at, out) in self.out.iter_mut().enumerate() {
            let to = f32::from(at == self.picked);
            *out += (to - *out) * (1. - (-seconds * 7.).exp());
        }
        let began = self.began.map_or(0., |began| began.elapsed().as_secs_f32());
        let goes = match &self.does { Does::Plays(who, since, ..) => Some((*who, since.elapsed().as_secs_f32())), _ => None };
        let order: Vec<String> = crate::stage::MODELS.lock().map(|models| models.iter().map(|one| one.0.clone()).collect()).unwrap_or_default();
        let mut all = Vec::new();
        for at in 0..self.heroes.len() {
            let Some(who) = order.iter().position(|look| *look == self.heroes[at].look) else { continue };
            let mut stands = self.stands(at);
            if let Some((picked, passed)) = goes {
                // Whoever goes comes nearer, and the others are left behind.
                stands[2] += if picked == at { passed * 30. } else { -passed * passed * 260. };
            }
            // Inwards a little, as people stand for a picture, and towards the pointer.
            let to = -stands[0] * 0.0022 + 0.42 * (self.looks - stands[0] / 190.) * (0.6 + 0.4 * self.out[at]);
            self.turns[at] += (to - self.turns[at]) * (1. - (-seconds * 6.).exp());
            all.push(crate::stage::Stands { who, at: stands, turn: self.turns[at], moves: 0.5 - 0.5 * (began * 1.05 + at as f32 * 1.9).cos() });
        }
        if let Err(why) = crate::stage::draw(device, &all) {
            static SAID: AtomicBool = AtomicBool::new(false);
            if !SAID.swap(true, Relaxed) {
                crate::graphics::note(&format!("hero select: {why}"));
            }
        }
    }

    pub fn draw(&mut self, ui: &mut Ui, controller: bool) {
        let screen = ui.max_rect().size();
        let painter = ui.painter().clone();
        if !self.is_full() {
            let (there, many) = (self.heroes.iter().filter(|hero| crate::stage::has(&hero.look)).count(), self.heroes.len());
            painter.rect_filled(Rect::from_min_size(Pos2::ZERO, screen), 0., Color32::BLACK);
            painter.text(pos2(screen.x / 2., screen.y / 2. - 34.), Align2::CENTER_CENTER, "ASSEMBLING YOUR HEROES", look::tall(58.), Color32::from_rgb(240, 240, 244));
            let bar = Rect::from_center_size(pos2(screen.x / 2., screen.y / 2. + 22.), vec2(420., 6.));
            let part = match &self.does { Does::Looks(_, since, _) if self.ready => (since.elapsed().as_secs_f32() / 3.2).min(1.), _ => 0. };
            painter.rect_filled(bar, 3., Color32::from_rgb(44, 44, 50));
            painter.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * ((there as f32 + part) / many as f32).min(1.), 6.)), 3., Color32::from_rgb(214, 62, 48));
            return;
        }
        let plays = match &self.does { Does::Plays(_, since, _, tries) => Some(if *tries > 0 { 9. } else { since.elapsed().as_secs_f32() }), _ => None };
        let many = self.heroes.len();
        // It ends in the dark below.
        for step in 0..26 {
            let area = Rect::from_min_max(pos2(0., screen.y - 170. + step as f32 * 6.5), pos2(screen.x, screen.y));
            painter.rect_filled(area, 0., Color32::from_black_alpha(20));
        }
        if let Some(passed) = plays {
            painter.rect_filled(Rect::from_min_size(Pos2::ZERO, screen), 0., Color32::from_black_alpha(((passed - 0.9) * 255.).clamp(0., 255.) as u8));
        }
        if let Some(opened) = self.opened {
            painter.rect_filled(Rect::from_min_size(Pos2::ZERO, screen), 0., Color32::from_black_alpha((255. - opened.elapsed().as_secs_f32() * 320.).clamp(0., 255.) as u8));
        }
        let (white, soft) = (Color32::from_rgb(240, 240, 244), Color32::from_rgb(168, 172, 184));
        let tall = |size: f32| look::tall(size);
        let write = |at: Pos2, how: Align2, text: &str, font: FontId, colour: Color32| {
            painter.text(at + vec2(2., 3.), how, text, font.clone(), Color32::from_black_alpha(220));
            painter.text(at, how, text, font, colour)
        };
        painter.rect_filled(Rect::from_min_max(Pos2::ZERO, pos2(screen.x, 62.)), 0., Color32::from_rgb(74, 6, 10));
        painter.line_segment([pos2(0., 63.), pos2(screen.x, 63.)], Stroke::new(2., Color32::from_rgb(214, 62, 48)));
        write(pos2(44., 33.), Align2::LEFT_CENTER, "SELECT YOUR HERO", tall(40.), white);
        write(pos2(screen.x - 44., 33.), Align2::RIGHT_CENTER, &format!("{} / {}", self.picked + 1, many), tall(30.), soft);
        if let Some(hero) = self.heroes.get(self.picked).filter(|_| plays.is_none_or(|plays| plays < 1.6)) {
            write(pos2(screen.x / 2., screen.y - 92.), Align2::CENTER_CENTER, &hero.name.to_uppercase(), tall(82.), white);
            write(pos2(screen.x / 2., screen.y - 34.), Align2::CENTER_CENTER, &hero.about.to_uppercase(), tall(25.), soft);
        }
        let hint = if controller { "A  PLAY        Y  CREATE OR DELETE" } else { "ENTER  PLAY        C  CREATE OR DELETE" };
        write(pos2(screen.x - 44., screen.y - 34.), Align2::RIGHT_CENTER, hint, tall(23.), white);
    }

    /// Over the game's own screen: how to get back.
    pub fn is_away(&self) -> bool {
        self.away && crate::doom::choosing()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_stands_where_somebody_else_does() {
        let all: Vec<[f32; 3]> = (0..40).map(|at| place(at, 40)).collect();
        assert!(all.iter().enumerate().all(|(n, a)| all[n + 1..].iter().all(|b| (a[0] - b[0]).hypot(a[2] - b[2]) > 30.)));
    }
}
