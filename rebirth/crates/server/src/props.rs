//! What players put into the world: props, whole houses, and cars they left somewhere (`scene` and `built` in the layer say what each looks
//! like; here it is a name and a place). Each keeps what it put there in its own player file, and the others' servers hear of it (`peers`).
//! And where one can go in: the houses and rooms of `venues.json` (`tools/venues.py`), which are always there.
use crate::peers;
use crate::store::Store;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value as Json};
use std::collections::HashMap;

/// One thing that stands somewhere.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Thing {
    pub id: u32,
    pub map: String,
    pub kind: String,
    pub at: [f64; 3],
    /// Which way it looks, in radians, how large it is, and which of its colours it has.
    pub yaw: f64,
    pub size: f64,
    pub ink: u8,
}

/// So many of one player at most, on all maps together.
pub const MOST: usize = 600;
const TABLE: (&str, &str) = ("scene", "(id INTEGER PRIMARY KEY AUTOINCREMENT, slot INTEGER NOT NULL, map TEXT NOT NULL, kind TEXT NOT NULL, x REAL, y REAL, z REAL, yaw REAL, size REAL, ink INTEGER)");

world! {
    /// By map: the buildings one can go into, as the layer takes them.
    static VENUES: HashMap<String, Json> = "venues.json";
}

pub fn all(store: &Store) -> Vec<Thing> {
    store.tables(&[TABLE]);
    store.rows::<(u32, String, String, f64, f64, f64, f64, f64, u8)>("SELECT id,map,kind,x,y,z,yaw,size,ink FROM scene WHERE slot=? ORDER BY id", [store.slot()]).into_iter().map(|row| Thing { id: row.0, map: row.1, kind: row.2, at: [row.3, row.4, row.5], yaw: row.6, size: row.7, ink: row.8 }).collect()
}

/// A hundredth of a meter is enough, and short to say.
fn short(value: f64) -> f64 {
    (value * 1000.).round() / 1000.
}

/// What the command says is put there.
fn read(command: &Map<String, Json>, map: &str) -> Option<Thing> {
    let number = |name: &str, usual: f64| command.get(name).and_then(Json::as_f64).filter(|value| value.is_finite()).unwrap_or(usual);
    let at: [f64; 3] = serde_json::from_value(command.get("at")?.clone()).ok()?;
    let kind = command.get("kind")?.as_str()?;
    (at.iter().all(|part| part.abs() < 50_000.) && !kind.is_empty() && kind.len() < 40).then(|| Thing { id: 0, map: map.to_owned(), kind: kind.to_owned(), at: at.map(short), yaw: short(number("yaw", 0.)), size: short(number("size", 1.).clamp(0.2, 8.)), ink: number("ink", 0.).clamp(0., 255.) as u8 })
}

fn puts(store: &Store, thing: &Thing) -> bool {
    store.tables(&[TABLE]);
    if store.one::<(i64,)>("SELECT COUNT(*) FROM scene WHERE slot=?", [store.slot()]).map_or(0, |row| row.0) >= MOST as i64 {
        return false;
    }
    store.run("INSERT INTO scene(slot,map,kind,x,y,z,yaw,size,ink) VALUES (?,?,?,?,?,?,?,?,?)", params![store.slot(), thing.map, thing.kind, thing.at[0], thing.at[1], thing.at[2], thing.yaw, thing.size, thing.ink]) > 0
}

fn goes(store: &Store, ids: &[u32]) {
    store.tables(&[TABLE]);
    for id in ids {
        store.run("DELETE FROM scene WHERE id=? AND slot=?", params![id, store.slot()]);
    }
}

/// `{"do": "scene-put", "kind", "at", "yaw", "size", "ink"}`, `"scene-move"` with `"who"` and `"id"` too, `"scene-gone", "who", "id"`, `"scene-clear"`;
/// and `{"do": "scene-ride", "kind", "ink", "how": [steer, speed, pitch, roll]}`, without a kind once the hero gets out. False: it is for somebody else.
pub fn does(store: &Store, command: &Map<String, Json>, map: &str) -> bool {
    let Some(what) = command.get("do").and_then(Json::as_str).and_then(|what| what.strip_prefix("scene-")) else { return false };
    let number = |name: &str| command.get(name).and_then(Json::as_u64);
    // Somebody else's is taken over: its owner's server hears of it and lets it go.
    let lets_go = || match (number("who"), number("id")) {
        (Some(who), Some(id)) if who as u8 == peers::who() || who == 0 => goes(store, &[id as u32]),
        (Some(who), Some(id)) => peers::takes(who as u8, id as u32),
        _ => (),
    };
    match what {
        "put" | "move" => {
            if let Some(thing) = read(command, map) {
                if what == "move" {
                    lets_go();
                }
                puts(store, &thing);
            }
        }
        "gone" => lets_go(),
        "clear" => {
            store.tables(&[TABLE]);
            store.run("DELETE FROM scene WHERE slot=? AND map=?", params![store.slot(), map]);
        }
        "ride" => peers::rides(command.get("kind").and_then(Json::as_str).filter(|kind| kind.len() < 40).map(|kind| (kind.to_owned(), number("ink").unwrap_or(0) as u8, command.get("how").and_then(|how| serde_json::from_value(how.clone()).ok()).unwrap_or_default()))),
        _ => return false,
    }
    peers::scene(all(store));
    true
}

/// What the layer is told: who rides what, and all that stands on this map, if that isn't what it has already (`knows`: the number of what it was told last).
pub fn told(store: &Store, map: &str, knows: Option<&Json>, said: &mut Json) {
    if !peers::has_scene() {
        peers::scene(all(store));
    }
    said["rides"] = json!(peers::others().into_iter().filter(|other| other.map == map).filter_map(|other| other.rides.map(|ride| (other.who, ride.0, ride.1, ride.2))).collect::<Vec<_>>());
    let (version, scene) = peers::scenes(map);
    let version = format!("{map}:{version}");
    if knows.and_then(Json::as_str) != Some(&version) {
        said["scene"] = json!({"version": version, "me": peers::who(), "things": scene, "venues": VENUES.get(map)});
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_put_there_stays_until_it_is_taken_away() {
        let path = std::env::temp_dir().join(format!("scene-{}.sqlite3", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let store = Store::open(&path).unwrap();
        let command = |what: Json| what.as_object().unwrap().clone();
        assert!(!does(&store, &command(json!({"do": "spawn"})), "M"));
        for n in 0..3 {
            assert!(does(&store, &command(json!({"do": "scene-put", "kind": "crate", "at": [n, 2.00049, 3.], "yaw": 1.5, "size": 90., "ink": 2})), "M"));
        }
        assert!(does(&store, &command(json!({"do": "scene-put", "kind": "crate", "at": [1., 2.]})), "M"));
        let there = all(&store);
        assert!(there.len() == 3 && there[1] == Thing { id: there[1].id, map: "M".into(), kind: "crate".into(), at: [1., 2., 3.], yaw: 1.5, size: 8., ink: 2 }, "{there:?}");
        does(&store, &command(json!({"do": "scene-move", "who": 0, "id": there[0].id, "kind": "crate", "at": [7., 7., 7.]})), "M");
        does(&store, &command(json!({"do": "scene-gone", "who": 0, "id": there[1].id})), "M");
        assert!(all(&store).len() == 2 && all(&store)[1].at == [7.; 3]);
        does(&store, &command(json!({"do": "scene-clear"})), "M");
        assert!(all(&store).is_empty());
    }

    #[test]
    fn every_building_has_a_place() {
        assert!(VENUES.values().flat_map(|all| all.as_array().unwrap()).count() >= 20);
        for venue in VENUES.values().flat_map(|all| all.as_array().unwrap()) {
            assert!(venue["name"].is_string() && venue["kind"].is_string() && venue["at"].as_array().is_some_and(|at| at.len() == 4), "{venue}");
        }
    }
}
