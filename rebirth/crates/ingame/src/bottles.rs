//! Brainiac's bottles are gone from Metropolis and Gotham: the buildings in them stand free, such as the Daily Planet. DCUO builds every
//! bottle out of pieces with names of their own, near ones and plain ones for far away, and streams them in with the block they are in. So
//! all of the game's objects are looked through again and again, a few thousand in a step, and such a piece is hidden and lets everybody
//! through. Every player's game does that by itself.
use crate::inside::read;
use crate::things;
use std::collections::HashMap;
use std::sync::Mutex;

/// What a piece of the city looks like (its mesh).
const MESH: usize = 0x250;
/// Of anything that is seen: it is hidden, or not.
const HIDE: usize = 0x33_15d0;
/// "Yes" as DCUO's scripts write it.
const YES: u8 = 0x27;
/// So many objects are looked at in one step.
const LOOKS_AT: usize = 9000;

#[derive(Default)]
struct All {
    looking: usize,
    /// The classes of objects that are pieces of the city, and those that are not.
    pieces: Vec<usize>,
    others: Vec<usize>,
    /// Whether that mesh is one of a bottle. Kept for one round: another one can be in its place later.
    meshes: HashMap<usize, bool>,
    /// The pieces that are gone: (its number, where it is, its mesh).
    gone: HashMap<usize, (usize, usize)>,
    rounds: u32,
}

static ALL: Mutex<Option<All>> = Mutex::new(None);

/// Whether a mesh is part of a bottle, by its name: "EBLDBRA0119_BOTTLEMODULE_CORNER_TOP", and the crumbs around it. What DCUO calls
/// bottled itself is the building, and the small tiles are the street it stands on: without them one falls through.
fn is_bottle(mesh: &str) -> bool {
    let mesh = mesh.to_uppercase();
    mesh.starts_with("EBLDBRA") && mesh.contains("_BOTTLE") && (!mesh.contains("MINITILE") || mesh.contains("DEBRIS"))
}

/// Havok keeps a body of every piece, and heroes bump into that one whatever the piece itself says: the game takes it out with the piece.
unsafe fn takes_body(object: usize) {
    static OUT: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    static DOWN: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    if crate::weather::map().contains("GOTHAM") {
        if let Some(out) = OUT.get_or_init(|| things::native("intUActorComponentexecDetachFromAny")) {
            things::call(*out, object, &[]);
        }
    } else if let Some(down) = DOWN.get_or_init(|| things::native("intUPrimitiveComponentexecSetRBPosition")) {
        let mut told = vec![0x23];
        [0f32, 0., -400_000.].iter().for_each(|part| told.extend(part.to_le_bytes()));
        told.push(0x0b);
        things::call(*down, object, &told);
    }
}

/// On the game's own time.
pub unsafe fn tick(seconds: f32) {
    let Ok(mut all) = ALL.lock() else { return };
    let all = all.get_or_insert_with(All::default);
    if seconds <= 0. {
        return;
    }
    let (objects, many) = things::objects();
    if objects == 0 {
        return;
    }
    let end = (all.looking + LOOKS_AT).min(many);
    for number in all.looking..end {
        let object = read::<usize>(objects, 8 * number);
        let class = if object == 0 { 0 } else { things::class(object) };
        if class == 0 || all.others.contains(&class) {
            continue;
        }
        if !all.pieces.contains(&class) {
            if things::text(class) == "StaticMeshComponent" { &mut all.pieces } else { &mut all.others }.push(class);
            if !all.pieces.contains(&class) {
                continue;
            }
        }
        let mesh = read::<usize>(object, MESH);
        if mesh == 0 || !*all.meshes.entry(mesh).or_insert_with(|| is_bottle(&things::text(mesh))) || all.gone.get(&number) == Some(&(object, mesh)) {
            continue;
        }
        things::call(HIDE, object, &[YES]);
        things::lets_through(object);
        takes_body(object);
        all.gone.insert(number, (object, mesh));
    }
    all.looking = end;
    if end >= many {
        all.looking = 0;
        all.rounds += 1;
        all.meshes.clear();
        // What was thrown away with its block comes anew with it.
        all.gone.retain(|number, one| *number < many && read::<usize>(objects, 8 * *number) == one.0);
    }
}

/// For checks.
pub fn said() -> String {
    ALL.lock().ok().and_then(|all| all.as_ref().map(|all| format!("; bottles: {} pieces gone, {} rounds, {} classes of pieces", all.gone.len(), all.rounds, all.pieces.len()))).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bottle_goes_and_the_building_in_it_stays() {
        for mesh in ["EBLDBRA0101_BOTTLEMODULE_CORNER_TOP", "EBLDBRA0119_BOTTLEMODULE_STRAIGHT_MID_P", "eBldBra0105_BottleMiniTile_Debris01", "EBLDBRA0101_BOTTLESTRUCTURE_CORNER_BOTTOM"] {
            assert!(is_bottle(mesh), "{mesh}");
        }
        for mesh in ["EBLDMET0232_MAIN_BOTTLED", "EBLDMET0114", "EBLDBRA0105_BOTTLEMINITILE_CORNER", "EBLDBRA0116_CABLE_STRAIGHT", "EPRPBRA0135_DOOR", ""] {
            assert!(!is_bottle(mesh), "{mesh}");
        }
    }
}
