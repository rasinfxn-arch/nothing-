//! The menu's connection to the server on this computer: one JSON object per line, both ways.
use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Default)]
pub struct Shared {
    /// The last answer: where the player is, which switches are on, what can be done here.
    pub state: Option<Value>,
    /// Everybody one can play as. Asked for once.
    pub cast: Option<Arc<Vec<Group>>>,
    /// Ways to stand and walk, and every animation. Asked for once.
    pub moves: Option<Arc<Moves>>,
    /// Every material: its number, its name, and the name in small letters. Asked for once.
    pub materials: Option<Arc<Vec<(u64, String, String)>>>,
    /// Everything the hero can wear, asked for when its Wardrobe opens, and how it looks.
    pub closet: Option<Arc<crate::wardrobe::Closet>>,
    pub look: Option<crate::wardrobe::Look>,
    /// Maps nobody recorded, by group: (title, [(map, name)]). Asked for once.
    pub maps: Option<Arc<Vec<(String, Vec<(String, String)>)>>>,
    /// The city from above, as it was asked for last.
    pub city: Option<Arc<crate::crew::City>>,
    pub connected: bool,
    /// The last question about the hero's speed was answered.
    pub paced: bool,
}

pub struct Moves {
    /// (name, has a way to stand, has one to walk or run)
    pub stances: Vec<(String, bool, bool)>,
    pub groups: Vec<(String, Vec<Animation>)>,
    /// The moves for playing a role, by group: (name, whether it goes on until the hero does something else).
    pub roles: Vec<(String, Vec<(String, bool)>)>,
    /// Ways to hang in the air, to come down from flying, and to walk for a role.
    pub hovers: Vec<String>,
    pub landings: Vec<String>,
    pub gaits: Vec<String>,
}

pub struct Animation {
    /// Its place in the whole list, which is how the server knows it.
    pub place: u64,
    pub name: String,
    pub plain: String,
}

fn moves(said: &Value) -> Moves {
    let mut place = 0;
    let mut animation = |name: &Value| {
        let name = name.as_str().unwrap_or("").to_owned();
        place += 1;
        Animation { place: place - 1, plain: name.to_lowercase(), name }
    };
    let named = |list: &str| said[list].as_array().into_iter().flatten().filter_map(|one| one.as_str().map(str::to_owned)).collect();
    Moves {
        roles: serde_json::from_value(said["roles"].clone()).unwrap_or_default(),
        hovers: named("hovers"),
        landings: named("landings"),
        gaits: named("gaits"),
        stances: said["stances"].as_array().into_iter().flatten().filter_map(|one| Some((one[0].as_str()?.to_owned(), one[1].as_bool()?, one[2].as_bool()?))).collect(),
        groups: said["groups"].as_array().into_iter().flatten().map(|group| (group[0].as_str().unwrap_or("").to_owned(), group[1].as_array().into_iter().flatten().map(&mut animation).collect())).collect(),
    }
}

/// Characters that belong together: the group's name and who is in it.
pub struct Group(pub String, pub Vec<Somebody>);

pub struct Somebody {
    pub model: u64,
    pub name: String,
    /// The name in small letters, for looking it up.
    pub plain: String,
    pub looks: u64,
    pub person: bool,
    /// Whether there is a body of it without a suit.
    pub bare: bool,
}

fn groups(cast: &Value) -> Vec<Group> {
    let somebody = |one: &Value| {
        let name = one[1].as_str()?.to_owned();
        Some(Somebody { model: one[0].as_u64()?, plain: name.to_lowercase(), name, looks: one[2].as_u64()?, person: one[3].as_u64() != Some(0), bare: one[4].as_bool().unwrap_or(false) })
    };
    cast.as_array().into_iter().flatten().filter_map(|group| Some(Group(group[0].as_str()?.to_owned(), group[1].as_array()?.iter().filter_map(somebody).collect()))).collect()
}

pub struct Link {
    send: Sender<String>,
    pub shared: Arc<Mutex<Shared>>,
}

impl Link {
    pub fn new(address: String) -> Self {
        let (send, waiting) = channel::<String>();
        let shared = Arc::new(Mutex::new(Shared::default()));
        let to = shared.clone();
        std::thread::spawn(move || {
            let mut stream: Option<TcpStream> = None;
            while let Ok(line) = waiting.recv() {
                for _ in 0..2 {
                    if stream.is_none() {
                        stream = connect(&address, &to);
                    }
                    let Some(s) = &mut stream else { break };
                    if s.write_all(line.as_bytes()).is_ok() {
                        break;
                    }
                    stream = None;          // the server was restarted: try once more on a new connection
                }
                if let Ok(mut shared) = to.lock() {
                    shared.connected = stream.is_some();
                }
            }
        });
        Self { send, shared }
    }

    pub fn send(&self, command: Value) {
        let _ = self.send.send(format!("{command}\n"));
    }
}

fn connect(address: &str, to: &Arc<Mutex<Shared>>) -> Option<TcpStream> {
    let stream = TcpStream::connect_timeout(&address.parse().ok()?, Duration::from_secs(1)).ok()?;
    let (from, to) = (stream.try_clone().ok()?, to.clone());
    std::thread::spawn(move || {
        for line in BufReader::new(from).lines().map_while(Result::ok) {
            let Ok(mut state) = serde_json::from_str::<Value>(&line) else { continue };
            if let Some(chooses) = state.get("screen").and_then(Value::as_bool) {
                crate::doom::chooses(chooses);
                crate::roster::told(&state["roster"]);
                continue;
            }
            if crate::energy::told(&state) {
                continue;
            }
            if let Some(pace) = state.get("pace").and_then(Value::as_array) {
                crate::rush::told(pace.first().and_then(Value::as_f64).unwrap_or(0.) as f32, pace.get(1).and_then(Value::as_bool).unwrap_or(false));
                crate::charge::allow(pace.get(2).and_then(Value::as_bool).unwrap_or(false));
                crate::weather::over(pace.get(3).and_then(Value::as_str).unwrap_or(""));
                crate::things::on(pace.get(3).and_then(Value::as_str).unwrap_or(""));
                crate::water::on(pace.get(3).and_then(Value::as_str).unwrap_or(""));
                crate::water::swims(state["swims"].as_bool().unwrap_or(false));
                crate::space::on(pace.get(3).and_then(Value::as_str).unwrap_or(""));
                crate::life::told(&state["life"]);
                crate::peers::told(&state["others"]);
                crate::tint::dyes(&state["dyes"]);
                crate::wrecks::told(&state["wrecks"]);
                crate::hud::told(&state["me"]);
                crate::clock::told(&state["time"]);
                crate::form::told(&state["form"]);
                crate::social::told(&state["social"], &state["you"]);
                crate::jobs::told(&state["work"]);
                crate::things::others(&state["doors"]);
                crate::shots::told(&state);
                crate::energy::others(&state["looks"]);
                crate::cars::told(&state["cars"]);
                crate::embers::told(&state);
                crate::duel::told(&state["duel"]);
                crate::ram::told(&state["ram"], &state["held"], &state["lay"]);
                crate::swing::told(&state["web"], &state["lay"]);
                crate::webs::told(&state["webs"]);
                crate::follow::told(&state["tracks"]);
                crate::scene::told(&state);
                crate::follow::calm(&state["calm"]);
                crate::ways::strolling(pace.get(6).and_then(Value::as_f64).unwrap_or(0.27) as f32);
                crate::ways::poses(pace.get(5).and_then(Value::as_bool).unwrap_or(false));
                crate::ways::told(pace.get(4).and_then(Value::as_f64).unwrap_or(1.) as f32);
                if let Ok(mut shared) = to.lock() {
                    shared.paced = true;
                }
                continue;
            }
            if let Some(sea) = state.get("sea") {
                crate::water::told(sea);
                continue;
            }
            if let Some(ground) = state.get("ground") {
                crate::hud::ground(ground);
                continue;
            }
            // What the wheel or the phone wanted and could not have. The menu says that itself.
            if let Some(why) = state["error"].as_str().filter(|_| !crate::hooks::OPEN.load(std::sync::atomic::Ordering::Relaxed)) {
                let mut letters = why.chars();
                crate::hud::say(look::icon::CROSS, &letters.next().map_or(String::new(), |first| first.to_uppercase().chain(letters).chain(['.']).collect()));
            }
            if let Some(seats) = state.as_object_mut().and_then(|state| state.remove("seats")).and_then(|said| serde_json::from_value::<Vec<[f32; 6]>>(said).ok()) {
                crate::things::seats(&seats);
            }
            let cast = state.as_object_mut().and_then(|state| state.remove("cast")).map(|cast| Arc::new(groups(&cast)));
            let all = state.as_object_mut().and_then(|state| state.remove("moves")).map(|said| Arc::new(moves(&said)));
            let materials = state.as_object_mut().and_then(|state| state.remove("materials")).and_then(|said| serde_json::from_value::<Vec<(u64, String)>>(said).ok()).map(|all| Arc::new(all.into_iter().map(|(number, name)| (number, name.clone(), name.to_lowercase())).collect::<Vec<_>>()));
            let city = state.as_object_mut().and_then(|state| state.remove("city")).and_then(|said| crate::crew::city(&said)).map(Arc::new);
            let maps = state.as_object_mut().and_then(|state| state.remove("maps")).and_then(|said| serde_json::from_value(said).ok()).map(Arc::new);
            let closet = state.as_object_mut().and_then(|state| state.remove("closet")).and_then(|said| crate::wardrobe::Closet::read(&said)).map(Arc::new);
            let look = state.as_object_mut().and_then(|state| state.remove("look")).map(|said| crate::wardrobe::Look::read(&said));
            crate::tint::told(&state);
            if let Ok(mut shared) = to.lock() {
                shared.closet = closet.or(shared.closet.take());
                shared.look = look.or(shared.look.take());
                shared.maps = maps.or(shared.maps.take());
                shared.city = city.or(shared.city.take());
                shared.materials = materials.or(shared.materials.take());
                shared.moves = all.or(shared.moves.take());
                shared.state = Some(state);
                shared.cast = cast.or(shared.cast.take());
            }
        }
    });
    Some(stream)
}
