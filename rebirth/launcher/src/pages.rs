//! What the window shows.
use crate::settings::PROMPTS;
use crate::ui::{button, choice, entry, field, letters, light, lines, pane, poster, short, strong, text, write, Kind, AMBER, BLUE, DIM, GREEN, RED, SOFT, WHITE};
use crate::{Going, Launcher, Newest, Page, PAGES};
use eframe::egui::{pos2, vec2, Align2, Color32, Pos2, Rect, Stroke, StrokeKind, Ui};
use std::sync::atomic::Ordering::Relaxed;
use together::invite::Invite;

const EDGE: f32 = 22.0;
const SIDE: f32 = 236.0;

fn megabytes(size: u64) -> String {
    format!("{:.1} MB", size as f64 / 1e6)
}

fn at(left: f32, top: f32, wide: f32, high: f32) -> Rect {
    Rect::from_min_size(pos2(left, top), vec2(wide, high))
}

impl Launcher {
    pub fn draw(&mut self, ui: &mut Ui, all: Rect) {
        let side = Rect::from_min_max(all.min + vec2(EDGE, EDGE), pos2(all.left() + EDGE + SIDE, all.bottom() - EDGE));
        self.side(ui, side);
        let body = Rect::from_min_max(pos2(side.right() + EDGE, all.top() + EDGE), all.max - vec2(EDGE, EDGE));
        match self.page {
            Page::Play => self.play(ui, body),
            Page::Characters => self.characters(ui, body),
            Page::Settings => self.set_up(ui, body),
        }
    }

    fn side(&mut self, ui: &mut Ui, side: Rect) {
        pane(ui.painter(), side);
        let paint = ui.painter();
        let title = write(paint, side.min + vec2(22.0, 20.0), Align2::LEFT_TOP, "DCUO RP", poster(46.0), WHITE);
        paint.rect_filled(at(title.left(), title.bottom() + 5.0, 26.0, 4.0), 2, RED);
        paint.rect_filled(at(title.left() + 30.0, title.bottom() + 5.0, title.width() - 30.0, 4.0), 2, BLUE);
        let tag = at(title.left(), title.bottom() + 18.0, 66.0, 24.0);
        paint.rect_filled(tag, 6, AMBER);
        write(paint, tag.center(), Align2::CENTER_CENTER, "-Dev-", strong(14.0), Color32::from_rgb(30, 20, 4));
        write(paint, tag.right_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, "crew only", text(13.0), DIM);
        let mut top = tag.bottom() + 28.0;
        for (page, label) in PAGES {
            if entry(ui, at(side.left() + 12.0, top, side.width() - 24.0, 44.0), label, self.page == page) {
                self.show_page(ui.ctx(), page);
            }
            top += 50.0;
        }
        self.updates(ui, Rect::from_min_max(pos2(side.left() + 14.0, side.bottom() - 116.0), side.max - vec2(14.0, 14.0)));
    }

    /// The Update button is always there: it looks for a new build, gets it, and puts it in.
    fn updates(&mut self, ui: &mut Ui, place: Rect) {
        let id = self.build.as_ref().map_or("...", |build| &build.id[..8]);
        let (label, says, kind, on) = match &self.newest {
            Newest::Unknown => ("UPDATE".to_owned(), "Checks for a new build".to_owned(), Kind::Plain, true),
            Newest::Same => ("UPDATE".into(), "You have the newest build".into(), Kind::Plain, true),
            Newest::There { size, made } => ("UPDATE".into(), format!("New build, {}, {}", megabytes(*size), made.get(5..10).unwrap_or("")), Kind::New, true),
            Newest::Coming { got, size } if *size > 0 => (format!("{}%", (got.load(Relaxed) * 100 / size).min(100)), format!("Getting {}", megabytes(*size)), Kind::Plain, false),
            Newest::Coming { .. } => ("GETTING IT".into(), "One moment".into(), Kind::Plain, false),
            Newest::Ready => ("UPDATE".into(), "Ready to put in".into(), Kind::New, true),
            Newest::Opening(..) => ("RESTARTING".into(), "The new build opens".into(), Kind::Plain, false),
        };
        write(ui.painter(), place.left_top() + vec2(4.0, 0.0), Align2::LEFT_TOP, &format!("Build {id}"), letters(12.0), DIM);
        write(ui.painter(), place.left_top() + vec2(4.0, 19.0), Align2::LEFT_TOP, &says, text(12.5), if kind == Kind::New { AMBER } else { DIM });
        if button(ui, "update", Rect::from_min_max(pos2(place.left(), place.bottom() - 46.0), place.max), &label, kind, on) {
            self.update(ui.ctx());
        }
    }

    fn play(&mut self, ui: &mut Ui, body: Rect) {
        let hosts = self.settings.hosts;
        let free = self.going == Going::Nowhere && self.game.is_none() && self.local.is_none() && self.session.is_none();
        if let Some(picked) = choice(ui, "mode", at(body.left(), body.top(), 330.0, 46.0), &["HOST ON THIS PC", "JOIN A FRIEND"], usize::from(!hosts), free && self.can_host()) {
            self.settings.hosts = picked == 0;
            self.message = None;
            self.save();
        }
        let name = at(body.right() - 250.0, body.top(), 250.0, 46.0);
        if field(ui, "name", name, &mut self.settings.name, "Your name", strong(15.0), free) {
            self.settings.name.truncate(self.settings.name.char_indices().nth(24).map_or(self.settings.name.len(), |cut| cut.0));
        }
        let card = Rect::from_min_max(pos2(body.left(), body.top() + 62.0), body.max);
        pane(ui.painter(), card);
        let inside = card.shrink(26.0);
        self.big(ui, inside);
        let below = Rect::from_min_max(pos2(inside.left(), inside.top() + 172.0), inside.max);
        let line = ui.painter();
        line.hline(below.x_range(), below.top() - 16.0, Stroke::new(1.0, Color32::from_white_alpha(18)));
        if self.settings.hosts { self.crew(ui, below) } else { self.guest(ui, below) }
    }

    /// The big button, and what is going on.
    fn big(&mut self, ui: &mut Ui, place: Rect) {
        let hosts = self.settings.hosts;
        let (title, says, color) = if self.game.is_some() {
            ("YOU'RE IN", if hosts { "Hosting while you play.".to_owned() } else { format!("Playing on {}'s PC.", self.session.as_ref().map_or("the host", |session| &session.host)) }, GREEN)
        } else if let Some((got, size)) = &self.packing {
            let much = |bytes: u64| bytes as f64 / 1e6;
            ("GETTING THE ANIMATIONS", format!("The crew's own, from the host: {:.0} of {:.0} MB. Then you join by yourself.", much(got.load(std::sync::atomic::Ordering::Relaxed)), much(*size)), AMBER)
        } else {
            match self.going {
                Going::Loading { .. } => ("LOADING THE CITY", "Your server is starting. This takes a few seconds.".into(), AMBER),
                Going::Knocking => ("KNOCKING", "Calling the host and getting your spot ready.".into(), AMBER),
                Going::Nowhere if self.hosts() => ("HOSTING", "Your server is up. Friends can join even while you're not playing.".into(), GREEN),
                Going::Nowhere if hosts => ("HOST AND PLAY", "Your PC runs the server. Your friends join with the invite code.".into(), DIM),
                Going::Nowhere => ("JOIN AND PLAY", "Paste the host's invite code below. Your characters live on their PC.".into(), DIM),
            }
        };
        let paint = ui.painter();
        write(paint, place.left_top() + vec2(0.0, -4.0), Align2::LEFT_TOP, title, poster(44.0), WHITE);
        light(paint, place.left_top() + vec2(8.0, 74.0), color);
        write(paint, place.left_top() + vec2(26.0, 74.0), Align2::LEFT_CENTER, &says, text(15.0), SOFT);
        if self.making {
            lines(paint, place.left_top() + vec2(0.0, 98.0), place.width() - 300.0, "Making the crew's animations, effects and characters from your DCUO. It takes about a minute, and only after an update.", strong(14.0), AMBER);
        } else if let Some((what, wrong)) = &self.message {
            let color = if *wrong { Color32::from_rgb(255, 142, 142) } else { GREEN };
            lines(paint, place.left_top() + vec2(0.0, 98.0), place.width() - 300.0, what, strong(14.0), color);
        } else if self.settings.game.is_none() {
            lines(paint, place.left_top() + vec2(0.0, 98.0), place.width() - 300.0, "DCUO wasn't found on this PC. It's free on Steam. If you have it, pick its folder in Settings.", strong(14.0), AMBER);
        } else if matches!(&self.mark, Some(Ok((_, false)))) {
            lines(paint, place.left_top() + vec2(0.0, 98.0), place.width() - 300.0, "This DCUO is a version the server hasn't been tested with.", strong(14.0), AMBER);
        }
        let (label, kind) = if self.game.is_some() { ("CLOSE DCUO", Kind::Stop) } else if self.going != Going::Nowhere { ("CANCEL", Kind::Stop) } else { ("PLAY", Kind::Main) };
        let ready = self.settings.game.is_some() && !matches!(self.mark, None | Some(Err(_))) && !self.is_swapping() && !self.making && self.packing.is_none();
        if button(ui, "go", at(place.right() - 262.0, place.top(), 262.0, 78.0), label, kind, ready || kind == Kind::Stop) {
            self.go(ui.ctx());
        }
        if hosts && self.game.is_none() && self.going == Going::Nowhere {
            let small = at(place.right() - 262.0, place.top() + 92.0, 262.0, 36.0);
            if self.hosts() {
                if button(ui, "stop", small, "Stop hosting", Kind::Plain, true) {
                    self.stop_hosting();
                }
            } else if button(ui, "only", small, "Host without playing", Kind::Plain, ready) {
                self.start_hosting(ui.ctx(), false);
            }
        }
    }

    /// The host's side: the code, and who is here.
    fn crew(&mut self, ui: &mut Ui, place: Rect) {
        let half = (place.width() - 30.0) / 2.0;
        let (left, right) = (at(place.left(), place.top(), half, place.height()), at(place.right() - half, place.top(), half, place.height()));
        write(ui.painter(), left.min, Align2::LEFT_TOP, "INVITE CODE", strong(13.0), DIM);
        let code = self.code();
        let shown = at(left.left(), left.top() + 24.0, half, 84.0);
        ui.painter().rect_filled(shown, 10, Color32::from_rgb(10, 14, 29));
        ui.painter().rect_stroke(shown, 10, Stroke::new(1.0, BLUE.gamma_multiply(0.5)), StrokeKind::Inside);
        // Whoever looks over the shoulder, or at a stream, shouldn't be able to read it.
        let hidden: String = code.chars().enumerate().map(|(n, letter)| if n < 11 || letter == '-' { letter } else { '\u{2022}' }).collect();
        lines(ui.painter(), shown.min + vec2(14.0, 14.0), half - 28.0, &hidden, letters(13.0), WHITE);
        let row = shown.bottom() + 10.0;
        if button(ui, "copy", at(left.left(), row, half * 0.56, 38.0), if self.just_copied() { "Copied!" } else { "Copy invite code" }, Kind::Main, true) {
            self.copy_code(ui.ctx());
        }
        let label = if self.sure { "Sure? Old one stops" } else { "New code" };
        if button(ui, "new", at(left.right() - half * 0.40, row, half * 0.40, 38.0), label, if self.sure { Kind::Stop } else { Kind::Plain }, true) {
            if self.sure { self.new_code(ui.ctx()) } else { self.sure = true }
        }
        let says = if self.settings.outside.trim().is_empty() {
            "Only give this to your crew: whoever has it can come in. It works for friends in your home network, or in a private network app you both use. For friends elsewhere, see Settings."
        } else {
            "Only give this to your crew: whoever has it can come in."
        };
        lines(ui.painter(), pos2(left.left(), row + 52.0), half, says, text(13.0), DIM);

        write(ui.painter(), right.min, Align2::LEFT_TOP, "WHO'S HERE", strong(13.0), DIM);
        let door = at(right.right() - 190.0, right.top() - 8.0, 190.0, 30.0);
        if let Some(picked) = choice(ui, "door", door, &["Friends", "Just me"], usize::from(!self.settings.open), true) {
            self.settings.open = picked == 0;
            self.save();
            self.open_door(ui.ctx());
        }
        let mut top = right.top() + 34.0;
        let paint = ui.painter();
        let mut one = |name: &str, what: &str, color: Color32| {
            let row = at(right.left(), top, right.width(), 46.0);
            if row.bottom() <= right.bottom() + 6.0 {
                paint.rect_filled(row, 9, Color32::from_white_alpha(8));
                light(paint, row.left_center() + vec2(20.0, 0.0), color);
                short(paint, row.left_center() + vec2(40.0, 0.0), name, strong(15.0), WHITE, right.width() - 190.0);
                write(paint, row.right_center() - vec2(14.0, 0.0), Align2::RIGHT_CENTER, what, text(13.0), SOFT);
            }
            top += 52.0;
        };
        one(self.settings.name(), if self.game.is_some() { "playing, host" } else if self.hosts() { "host" } else { "not hosting yet" }, if self.hosts() { GREEN } else { DIM });
        let guests = self.host.as_ref().map(|host| host.guests()).unwrap_or_default();
        for guest in &guests {
            let what = if guest.inside { guest.ping.map_or("in".into(), |ping| format!("in, {ping} ms")) } else { "joining...".into() };
            one(&guest.name, &what, if guest.inside { GREEN } else { AMBER });
        }
        let end = top;
        if guests.is_empty() {
            let says = if self.host.is_some() { "Nobody else yet. The door is open." } else if self.hosts() { "The door is shut: only you can play." } else { "Press PLAY and the door opens." };
            write(ui.painter(), pos2(right.left() + 4.0, end + 6.0), Align2::LEFT_TOP, says, text(13.5), DIM);
        }
        if let Some(news) = self.host.as_ref().and_then(|host| host.news().last().cloned()) {
            short(ui.painter(), pos2(right.left() + 4.0, right.bottom() - 8.0), &news, text(12.5), DIM, right.width());
        }
    }

    /// The friend's side: the code to paste, and how good the line is.
    fn guest(&mut self, ui: &mut Ui, place: Rect) {
        write(ui.painter(), place.min, Align2::LEFT_TOP, "THE HOST'S INVITE CODE", strong(13.0), DIM);
        let free = self.session.is_none() && self.going == Going::Nowhere;
        let line = at(place.left(), place.top() + 24.0, place.width() - 122.0, 46.0);
        if button(ui, "paste", at(line.right() + 12.0, line.top(), 110.0, 46.0), "Paste", Kind::Plain, free) {
            self.paste_code(ui.ctx());
        }
        if field(ui, "invite", line, &mut self.settings.invite, "DCRP-......", letters(13.5), free) {
            self.code_changed(ui.ctx());
        }
        let read = Invite::read(&self.settings.invite);
        let (color, says) = match (&self.session, &read) {
            (Some(session), _) => (GREEN, format!("You're on {}'s PC{}.", session.host, session.ping().map_or(String::new(), |ping| format!(", {ping} ms away")))),
            (None, Some(_)) => (BLUE, "The code is complete. Press PLAY.".into()),
            (None, None) if self.settings.invite.is_empty() => (DIM, "Ask the host for it: they press \"Copy invite code\" and send it to you.".into()),
            (None, None) => (RED, "That isn't a complete code. Copy all of it, from DCRP to the end.".into()),
        };
        let row = line.bottom() + 24.0;
        light(ui.painter(), pos2(place.left() + 8.0, row), color);
        write(ui.painter(), pos2(place.left() + 26.0, row), Align2::LEFT_CENTER, &says, text(14.0), SOFT);
        let mut top = row + 34.0;
        for (what, more) in [
            ("You need DC Universe Online.", "It's free on Steam. Start it once from there so it's set up. This launcher never changes its files."),
            ("The characters you play here are kept on the host's PC.", "They have everything unlocked from the start. When the host is away you can host yourself; the ones you make then are on your own PC."),
            ("Same build for everybody.", "If the host has a newer one, UPDATE on the left gets it from them."),
        ] {
            ui.painter().circle_filled(pos2(place.left() + 8.0, top + 9.0), 2.5, DIM);
            write(ui.painter(), pos2(place.left() + 26.0, top), Align2::LEFT_TOP, what, strong(14.0), SOFT);
            top = lines(ui.painter(), pos2(place.left() + 26.0, top + 19.0), place.width() - 40.0, more, text(13.0), DIM) + 12.0;
        }
    }

    fn characters(&mut self, ui: &mut Ui, body: Rect) {
        pane(ui.painter(), body);
        let inside = body.shrink(26.0);
        write(ui.painter(), inside.min - vec2(0.0, 4.0), Align2::LEFT_TOP, "CHARACTERS", poster(38.0), WHITE);
        let hosts = self.can_host();
        let says = if hosts { "The ones on this PC. You make new ones in the game, and each starts at the highest level with everything unlocked." } else { "Yours are kept on the host's PC. You make them in the game, and each starts at the highest level with everything unlocked." };
        lines(ui.painter(), inside.min + vec2(0.0, 58.0), inside.width(), says, text(14.0), SOFT);
        if !hosts {
            return;
        }
        let Some(all) = &self.characters else {
            write(ui.painter(), inside.min + vec2(0.0, 104.0), Align2::LEFT_TOP, "Reading them...", text(14.0), DIM);
            return;
        };
        let wide = (inside.width() - 18.0) / 2.0;
        for (n, one) in all.iter().enumerate() {
            let card = at(inside.left() + (n % 2) as f32 * (wide + 18.0), inside.top() + 104.0 + (n / 2) as f32 * 92.0, wide, 80.0);
            if card.bottom() > inside.bottom() {
                break;
            }
            let paint = ui.painter();
            paint.rect_filled(card, 10, Color32::from_white_alpha(9));
            if one.last {
                paint.rect_stroke(card, 10, Stroke::new(1.4, BLUE), StrokeKind::Inside);
            }
            paint.circle_filled(card.left_center() + vec2(38.0, 0.0), 24.0, if one.team == "Villain" { RED } else { BLUE }.gamma_multiply(0.35));
            write(paint, card.left_center() + vec2(38.0, 0.0), Align2::CENTER_CENTER, &one.level.to_string(), poster(22.0), WHITE);
            short(paint, card.left_top() + vec2(78.0, 24.0), &one.name, strong(17.0), WHITE, wide - 92.0);
            let what = [&one.power, &one.weapon, &one.movement].iter().filter(|what| !what.is_empty()).map(|what| what.as_str()).collect::<Vec<_>>().join(", ");
            short(paint, card.left_top() + vec2(78.0, 44.0), &what, text(13.0), SOFT, wide - 92.0);
            short(paint, card.left_top() + vec2(78.0, 62.0), &one.place, text(12.5), DIM, wide - 92.0);
        }
    }

    fn set_up(&mut self, ui: &mut Ui, body: Rect) {
        pane(ui.painter(), body);
        let inside = body.shrink(26.0);
        write(ui.painter(), inside.min - vec2(0.0, 4.0), Align2::LEFT_TOP, "SETTINGS", poster(38.0), WHITE);
        let label = |ui: &Ui, at: Pos2, what: &str| {
            write(ui.painter(), at, Align2::LEFT_TOP, what, strong(13.0), DIM);
        };
        let mut top = inside.top() + 62.0;
        label(ui, pos2(inside.left(), top), "DC UNIVERSE ONLINE");
        let game = self.settings.game.as_ref().map_or("Not found".to_owned(), |game| game.display().to_string());
        let good = matches!(&self.mark, Some(Ok((_, true))));
        light(ui.painter(), pos2(inside.left() + 8.0, top + 38.0), if good { GREEN } else { AMBER });
        short(ui.painter(), pos2(inside.left() + 26.0, top + 38.0), &game, text(14.0), SOFT, inside.width() - 190.0);
        if button(ui, "pick", at(inside.right() - 150.0, top + 20.0, 150.0, 36.0), "Pick its folder", Kind::Plain, self.game.is_none()) {
            self.pick_game(ui.ctx());
        }
        top += 78.0;
        label(ui, pos2(inside.left(), top), "CONTROLLER BUTTONS THE GAME SHOWS");
        let names: Vec<&str> = PROMPTS.iter().map(|one| one.2).collect();
        let now = PROMPTS.iter().position(|one| one.0 == self.settings.prompts).unwrap_or(0);
        if let Some(picked) = choice(ui, "prompts", at(inside.left(), top + 22.0, inside.width().min(560.0), 40.0), &names, now, true) {
            self.set_prompts(PROMPTS[picked].0);
        }
        // Beside the buttons, where there is room.
        let songs = pos2(inside.left() + 592.0, top);
        if songs.x + 190.0 < inside.right() {
            label(ui, songs, &format!("SONGS: {} OF {}", self.songs.0, self.songs.1));
            if button(ui, "songs", at(songs.x, top + 22.0, inside.right() - songs.x, 40.0), "Add your copies", Kind::Plain, self.game.is_none()) {
                self.pick_songs(ui.ctx());
            }
        }
        top += 84.0;
        if !self.can_host() {
            return;
        }
        label(ui, pos2(inside.left(), top), "HOW FRIENDS REACH THIS PC");
        let mut row = top + 26.0;
        for address in self.addresses.iter().take(5) {
            light(ui.painter(), pos2(inside.left() + 8.0, row + 8.0), GREEN);
            write(ui.painter(), pos2(inside.left() + 26.0, row + 8.0), Align2::LEFT_CENTER, &address.number, letters(13.0), WHITE);
            short(ui.painter(), pos2(inside.left() + 160.0, row + 8.0), &address.network, text(13.0), SOFT, 260.0);
            row += 24.0;
        }
        row = lines(ui.painter(), pos2(inside.left(), row + 8.0), inside.width(), "These are in your invite code already. A friend who isn't in your home network needs one of two things:", text(13.5), SOFT) + 8.0;
        for what in [
            "1.  A private network app that you both install and join, such as Tailscale, ZeroTier or Radmin VPN. Its address shows up above, and nothing on your router changes. This is the easy and safer way.",
            &format!("2.  Port {} (TCP) forwarded to this PC on your router. Then write your internet address here:", self.settings.port),
        ] {
            row = lines(ui.painter(), pos2(inside.left(), row), inside.width(), what, text(13.0), DIM) + 6.0;
        }
        let line = at(inside.left(), row + 4.0, 330.0, 40.0);
        if line.bottom() < inside.bottom() + 20.0 {
            let changed = field(ui, "outside", line, &mut self.settings.outside, "Internet address (optional)", letters(13.0), true);
            let outside = self.settings.outside.trim();
            if !outside.is_empty() && !together::invite::is_address(outside) {
                write(ui.painter(), line.right_center() + vec2(14.0, 0.0), Align2::LEFT_CENTER, "That's no address.", text(13.0), RED);
            } else if changed {
                self.save();
            }
        }
    }
}
