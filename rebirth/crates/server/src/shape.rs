//! What the "Body" page of the layer's Wardrobe changes: whether the hero is a man or a woman, its build, its size, and how wide and how high it
//! is stretched. The first three are DCUO's own eighteen bodies, and the clothes are changed for those of the new one (`wardrobe::refit`). DCUO
//! can't stretch a hero, so the layer does that on everybody's screen (`ingame/src/shape.rs`); here it is kept, and told to the others (`peers`).
use crate::creation;
use crate::store::Store;
use crate::wardrobe;
use serde_json::{json, Value as Json};

/// The bodies, as DCUO numbers them: of men and of women, slim, athletic and bulky, and each small, medium and large.
const BODIES: [[[u32; 3]; 3]; 2] = [
    [[25010, 1_304_297, 1_304_303], [24063, 1_304_296, 1_304_293], [1_304_295, 1_304_294, 25006]],
    [[103_709, 1_304_304, 1_304_305], [29328, 1_304_306, 1_304_307], [1_304_316, 1_304_315, 103_710]],
];
/// How narrow and low, and how wide and high.
const LEAST: f64 = 0.5;
const MOST: f64 = 2.;

fn tables(store: &Store) {
    store.tables(&[("shape", "(slot INTEGER PRIMARY KEY, wide REAL NOT NULL, high REAL NOT NULL)")]);
}

/// How wide and how high the hero is stretched. 1: as it was made.
pub fn stretch(store: &Store) -> [f64; 2] {
    tables(store);
    store.one::<(f64, f64)>("SELECT wide,high FROM shape WHERE slot=?", [store.slot()]).map_or([1.; 2], |row| fits([row.0, row.1]))
}

/// What nobody may be wider or lower than, whoever says so.
pub fn fits(shape: [f64; 2]) -> [f64; 2] {
    shape.map(|one| if one.is_finite() { one.clamp(LEAST, MOST) } else { 1. })
}

pub fn stretches(store: &Store, shape: [f64; 2]) {
    tables(store);
    let [wide, high] = fits(shape);
    store.run("INSERT OR REPLACE INTO shape VALUES (?,?,?)", rusqlite::params![store.slot(), wide, high]);
}

/// Man or woman, build and size of a body.
fn which(body: u32) -> Option<[usize; 3]> {
    (0..18).map(|n| [n / 9, n / 3 % 3, n % 3]).find(|[woman, build, size]| BODIES[*woman][*build][*size] == body)
}

/// Gives the hero another body, with the clothes it wears made for that one.
pub fn becomes(store: &Store, woman: Option<usize>, build: Option<usize>, size: Option<usize>) -> Result<(), &'static str> {
    let before = store.choices().map_or(0, |choices| choices.body);
    let was = which(before).unwrap_or([0, 1, 1]);
    let [woman, build, size] = [woman.unwrap_or(was[0]), build.unwrap_or(was[1]), size.unwrap_or(was[2])];
    let body = *BODIES.get(woman).and_then(|builds| builds.get(build)).and_then(|sizes| sizes.get(size)).ok_or("there is no such body")?;
    let mut record = store.character(2);
    creation::gets_body(store, &mut record, body)?;
    wardrobe::refit(&mut record.appearance, body);
    store.save_character(&record);
    Ok(())
}

/// For the page.
pub fn said(store: &Store) -> Json {
    let [woman, build, size] = store.choices().and_then(|choices| which(choices.body)).unwrap_or([0, 1, 1]);
    let [wide, high] = stretch(store);
    json!({"woman": woman, "build": build, "size": size, "wide": wide, "high": high})
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn world() -> bool {
        let folder: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap().join("server").join("world");
        let built = folder.join("baked").exists();
        crate::data::set_folder(folder);
        built
    }

    #[test]
    fn every_body_is_there_once_and_is_what_it_is_called() {
        let built = world();
        let all: std::collections::HashSet<u32> = BODIES.iter().flatten().flatten().copied().collect();
        assert_eq!(all.len(), 18);
        for (woman, builds) in BODIES.iter().enumerate().filter(|_| built) {
            for sizes in builds {
                // A build's three sizes wear the same clothes.
                let build = creation::build(sizes[0]);
                assert!(build.is_some() && sizes.iter().all(|one| creation::build(*one) == build && creation::is_woman(*one) == (woman == 1)));
            }
        }
        assert_eq!(which(1_304_305), Some([1, 0, 2]));
        assert_eq!(fits([f64::NAN, 9.]), [1., MOST]);
    }

    #[test]
    fn a_hero_gets_another_body_and_keeps_its_clothes() {
        if !world() {
            return;
        }
        let path = std::env::temp_dir().join(format!("shape-{}.sqlite3", std::process::id()));
        let store = Store::open(&path).unwrap();
        store.character(2);
        store.run("INSERT OR REPLACE INTO choices(slot,weapon,body) VALUES (?,1479215,1304293)", [store.slot()]);
        wardrobe::unlock(&store, store.slot());
        becomes(&store, None, None, Some(1)).unwrap();
        let man = store.character(2);
        becomes(&store, Some(1), Some(0), None).unwrap();
        let woman = store.character(2);
        assert_eq!(store.choices().unwrap().body, 1_304_304);
        assert!(creation::is_woman(1_304_304) && man.tree != woman.tree);
        // The upper and the lower half of the body itself.
        for place in [1, 2] {
            assert!(!woman.appearance.pieces[place].mesh.is_empty(), "nobody stands there without half a body");
            assert_ne!(man.appearance.pieces[place].mesh, woman.appearance.pieces[place].mesh);
        }
        stretches(&store, [1.3, 5.]);
        assert_eq!(stretch(&store), [1.3, MOST]);
        drop(store);
        let _ = std::fs::remove_file(path);
    }
}
