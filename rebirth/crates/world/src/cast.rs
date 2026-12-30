//! `cast.json.gz`: every body a character of the game can have. The official server sends the whole list when the game
//! logs in: which model a body is, its skin and colours, the size of its skeleton and the animations made for it. The
//! recordings also show how some of them were used, and what they were called.
use crate::bake::{Bake, FIRST, GAME};
use serde_json::{json, Map, Value};
use server::codec::Read;
use server::interest::Appear;
use server::part::Part;
use server::wire::{self, Wire, U};
use std::collections::BTreeMap;

/// The list of bodies.
const BODIES: u32 = 0x100e_0105;
/// The list of animations.
const ANIMATIONS: u32 = 0x100e_00ea;

server::wire! {
    /// `build` is a place in the list of builds, and so are the others in theirs.
    pub struct Body { id: u32, word: u32, model: u16, skin: u16, build: u8, first_set: u8, size: u8, set: u8, colours: [u32; 3] }
}

pub struct Cast {
    pub bodies: Vec<Body>,
    /// Builds, models, skins, more animations, sizes, animations.
    pub lists: [Vec<String>; 6],
}

pub fn read(message: &[u8]) -> Option<Cast> {
    let mut r = Read::new(message.strip_prefix(&BODIES.to_be_bytes())?);
    let bodies = Vec::<Body>::take(&mut r)?;
    let mut lists: [Vec<String>; 6] = Default::default();
    for list in &mut lists {
        let U(count) = U::take(&mut r)?;
        for _ in 0..count {
            list.push(r.text()?.iter().map(|byte| *byte as char).collect());
        }
    }
    let fits = |body: &Body| [(body.build as usize, 0), (body.model.into(), 1), (body.skin.into(), 2), (body.first_set.into(), 3), (body.size.into(), 4), (body.set.into(), 5)].iter().all(|(at, list)| *at < lists[*list].len());
    (r.rest.is_empty() && bodies.iter().all(fits)).then_some(Cast { bodies, lists })
}

fn text(value: &[u8]) -> String {
    Read::new(value).text().map(|text| text.iter().map(|byte| *byte as char).collect()).unwrap_or_default()
}

/// How the official server showed bodies in the recordings: number → names, animations and the like.
fn seen(bake: &Bake) -> Result<Map<String, Value>, String> {
    let mut out: BTreeMap<u32, (Value, Vec<String>)> = BTreeMap::new();
    let names: BTreeMap<String, String> = crate::lists::read(&bake.world, "entity-names.json")?;
    let named = |number: u32| -> Option<String> {
        let row = server::data::hex(names.get(&format!("{number:08x}"))?);
        let word: Vec<u8> = row.iter().copied().skip_while(|byte| !byte.is_ascii_alphabetic()).take_while(|byte| (32..127).contains(byte)).collect();
        String::from_utf8(word).ok().filter(|word| word.len() > 1)
    };
    let mut files: Vec<_> = std::fs::read_dir(&bake.world).map_err(|why| why.to_string())?.flatten().map(|file| file.path()).filter(|path| path.to_string_lossy().ends_with(".dcuorec.gz")).collect();
    files.sort();
    for path in files {
        for message in crate::rec::read(&path)?.messages.into_iter().filter(|message| !message.from_game) {
            for appear in appears(&message.data) {
                let part = |number: i32| appear.parts.iter().find(|part| part.0 == number).map(|part| part.1.as_slice());
                let Some(who) = part(5).and_then(|bytes| Part::read(5, bytes)) else { continue };
                let field = |number: u8| who.0.iter().find(|field| field.0 == number).map_or(&[][..], |field| field.1);
                let Ok(body) = <[u8; 4]>::try_from(field(12)).map(u32::from_be_bytes) else { continue };
                // The 21st field of part 58 is its name's number.
                let name = part(58).and_then(|bytes| bytes.windows(6).find(|six| six[0] == 0x14 && six[1] == 0 && six[5] == 0x15)).and_then(|six| named(u32::from_be_bytes([six[1], six[2], six[3], six[4]])));
                let entry = out.entry(body).or_insert_with(|| (json!({ "sets": (24..=33).map(|number| text(field(number))).collect::<Vec<_>>(), "size": text(field(34)), "moves": text(field(37)), "idle": text(field(38)), "way": text(field(49)), "wears": pieces(field(56)).unwrap_or_default() }), Vec::new()));
                if let Some(name) = name.filter(|name| !entry.1.contains(name)) {
                    entry.1.push(name);
                }
            }
        }
    }
    Ok(out.into_iter().map(|(body, (mut how, names))| {
        how["names"] = json!(names);
        (body.to_string(), how)
    }).collect())
}

/// The pieces of a list of what somebody wears, each as its bytes without its place in the list.
fn pieces(value: &[u8]) -> Option<Vec<String>> {
    let mut r = Read::new(value);
    let (1, _, true) = (r.u16()?, r.u16()?, r.u32()? > 3) else { return Some(Vec::new()) };
    r.u8()?;
    (0..r.u16()?).map(|_| {
        r.raw(8)?;
        let start = r.rest;
        // How it is kept, its style, nine numbers for colours, its place on the body, its model, and what else there is.
        r.raw(2 + 4 + 36)?;
        r.signed()?;
        r.text()?;
        r.raw(8)?;
        r.signed()?;
        Some(crate::lists::hexed(&start[..start.len() - r.rest.len()]))
    }).collect()
}

/// Everybody who comes into sight in a message.
fn appears(message: &[u8]) -> Vec<Appear> {
    if wire::kind(message) == server::avatar::APPEARS {
        return Appear::read(&mut Read::new(&message[4..])).into_iter().collect();
    }
    crate::frames::commands(message).into_iter().filter_map(|command| if let crate::frames::Command::Appear(appear) = command { Some(appear) } else { None }).collect()
}

/// The list of animations: number → name. It is a table in the middle of others that nobody needs yet, so its rows are found
/// by their form: a number, and a name in capitals.
pub fn animations(message: &[u8]) -> BTreeMap<u32, String> {
    let mut out = BTreeMap::new();
    let mut at = 4;
    while at + 6 < message.len() {
        let mut r = Read::new(&message[at..]);
        let row = r.u32().zip(r.text()).filter(|(number, name)| (1..0x1000_0000).contains(number) && name.len() > 3 && name.iter().all(|letter| letter.is_ascii_uppercase() || letter.is_ascii_digit() || *letter == b'_'));
        match row {
            Some((number, name)) => {
                out.insert(number, name.iter().map(|letter| *letter as char).collect());
                at = message.len() - r.rest.len();
            }
            None => at += 1,
        }
    }
    out
}

pub fn bake(bake: &Bake) -> Result<(), String> {
    let messages = bake.connection(FIRST, GAME)?;
    let list = messages.iter().find(|(from_game, message)| !from_game && message.starts_with(&ANIMATIONS.to_be_bytes())).ok_or(format!("{FIRST} has no list of animations."))?;
    bake.write("animations.json", json!(animations(&list.1)).to_string().as_bytes())?;
    let cast = messages.iter().filter(|(from_game, _)| !from_game).find_map(|(_, message)| read(message)).ok_or(format!("{FIRST} has no list of bodies that can be read."))?;
    let bodies: Vec<Value> = cast.bodies.iter().map(|b| json!([b.id, b.model, b.skin, b.build, b.first_set, b.size, b.set, b.colours])).collect();
    let [builds, models, skins, first_sets, sizes, sets] = &cast.lists;
    let all = json!({ "builds": builds, "models": models, "skins": skins, "first_sets": first_sets, "sizes": sizes, "sets": sets, "bodies": bodies, "seen": seen(bake)? });
    bake.write("cast.json.gz", all.to_string().as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recorded_body_is_what_the_list_says_it_is() {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        let bake = Bake::new(&world, None);
        let Ok(messages) = bake.connection(FIRST, GAME) else { return };
        let cast = messages.iter().find_map(|(_, message)| read(message)).unwrap();
        let [.., sizes, sets] = &cast.lists;
        let seen = seen(&bake).unwrap();
        println!("cast: {} bodies, {} seen", cast.bodies.len(), seen.len());
        let (mut same, mut other) = (0, 0);
        for (body, how) in &seen {
            let Some(row) = cast.bodies.iter().find(|row| row.id.to_string() == *body) else { continue };
            // The size of its skeleton and the animations made for it, as somebody of this body really had them.
            let fits = how["size"] == sizes[usize::from(row.size)].as_str() && how["sets"][3] == sets[usize::from(row.set)].as_str();
            *(if fits { &mut same } else { &mut other }) += 1;
        }
        println!("cast: {same} as listed, {other} otherwise");
        assert!(same > 50 && other == 0);
        assert_eq!(seen["6661025"]["names"][0], "Superman");
    }

    #[test]
    fn whoever_the_hero_plays_as_has_moves_the_game_can_read() {
        use crate::rows::Ability;
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        server::data::set_folder(world);
        let mut fighters = 0;
        for model in 0..2300 {
            let Some(guise) = server::cast::guise(model, 0, Some(true)).filter(|guise| guise.fights()) else { continue };
            fighters += 1;
            let first = 1_970_000_000 + guise.model as u32 * 32;
            for number in first..first + 17 {
                let bytes = server::arms::row(number).unwrap();
                let row = Ability::read(&bytes).unwrap_or_else(|| panic!("the move {number} can't be read"));
                assert!(row.bytes() == bytes && row.identifier == number && row.animation != u32::MAX);
                assert!(row.map_164.0.iter().flat_map(|entry| &entry.1).all(|next| (first..first + 17).contains(next)), "{number} leads to somebody else's move");
            }
        }
        println!("cast: the moves of {fighters} characters can be read");
        assert!(fighters > 800);
    }
}
