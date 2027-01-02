//! Characters of the game as clothes: Superman's chest, his boots, or all of him (menu F5, NPC Skins). `tools/skins.py` cuts them out of the
//! player's own DCUO and writes the list: who there is, what of them there is to wear, and in which colours.
//!
//! The first colours of a hero are those of its body and of DCUO's clothes. What a character needs stands behind them, so that nothing else changes.
use crate::character::Appearance;
use crate::wardrobe::Line;
use crate::wire::S;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::LazyLock;

/// Number, name, whether a woman, what there is of them (place, file and item, which three of the colours), the colours.
#[derive(Deserialize)]
pub struct Skin(u32, String, u8, Vec<(i32, String, Vec<usize>)>, Vec<[u8; 3]>);

world! {
    static ALL: Vec<Skin> = "skins.json";
}

const FIRST: u32 = 1_941_000_000;
/// So many colours a hero from DCUO's creator has.
const OWN: usize = 8;

fn style(skin: &Skin, place: i32) -> u32 {
    FIRST + skin.0 * 32 + place as u32
}

/// Every piece as the wardrobe lists its own.
pub static LINES: LazyLock<Vec<Line>> = LazyLock::new(|| ALL.iter().flat_map(|skin| skin.3.iter().map(|(place, item, _)| Line(style(skin, *place), *place, item.clone(), skin.1.clone(), String::new()))).collect());

static BY_STYLE: LazyLock<HashMap<u32, (&'static Skin, usize)>> = LazyLock::new(|| ALL.iter().flat_map(|skin| skin.3.iter().enumerate().map(move |(at, one)| (style(skin, one.0), (skin, at)))).collect());

pub fn is_one(style: u32) -> bool {
    BY_STYLE.contains_key(&style)
}

/// Whether these clothes are for such a body: a man's or a woman's.
pub fn is_for(style: u32, woman: bool) -> bool {
    BY_STYLE.get(&style).is_none_or(|one| (one.0.2 == 1) == woman)
}

/// The whole characters: name and styles.
pub fn whole(woman: bool) -> Vec<(&'static str, Vec<u32>)> {
    ALL.iter().filter(|skin| (skin.2 == 1) == woman).map(|skin| (skin.1.as_str(), skin.3.iter().map(|one| style(skin, one.0)).collect())).collect()
}

/// Gives what the hero newly wears of characters the characters' own colours.
pub fn colours(look: &mut Appearance, new: &[u32], kept: impl Fn([u8; 3]) -> [u32; 3]) {
    let many = look.pieces.len().min(look.colours.len());
    // Colours nobody wears any more go, so that the list does not grow with every character tried on.
    let used = (0..many).filter(|place| is_one(look.pieces[*place].style)).flat_map(|place| look.colours[place].iter().map(|one| one.0)).max().unwrap_or(0);
    look.palette.truncate(OWN.max(used as usize + 1));
    for place in 0..many {
        let Some((skin, at)) = BY_STYLE.get(&look.pieces[place].style).filter(|_| !look.pieces[place].mesh.is_empty()) else {
            // What was coloured like somebody who is gone.
            look.colours[place].iter_mut().filter(|one| one.0 >= OWN as i32).for_each(|one| *one = S(OWN as i32 - 1));
            continue;
        };
        if !new.contains(&look.pieces[place].style) {
            continue;
        }
        for (part, which) in skin.3[*at].2.iter().take(3).enumerate() {
            let Some(colour) = skin.4.get(*which).map(|colour| kept(*colour)) else { continue };
            let at = look.palette.iter().skip(OWN).position(|one| *one == colour).map_or(look.palette.len(), |at| at + OWN);
            if at == look.palette.len() {
                look.palette.push(colour);
            }
            look.colours[place][part] = S(at as i32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::Piece;

    #[test]
    fn characters_come_in_their_own_colours() {
        crate::data::set_folder(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world"));
        assert!(ALL.len() > 60 && BY_STYLE.len() == LINES.len());
        let (men, women) = (whole(false), whole(true));
        assert!(men.iter().any(|one| one.0 == "Superman" && one.1.len() > 4) && women.iter().any(|one| one.0 == "Supergirl"));
        assert!(ALL.iter().all(|skin| skin.3.iter().all(|one| one.2.iter().all(|at| *at < skin.4.len()) && one.1.contains('.'))));
        let chest = men.iter().find(|one| one.0 == "Superman").unwrap().1.iter().copied().find(|one| BY_STYLE[one].0.3[BY_STYLE[one].1].0 == 14).unwrap();
        let mut look = Appearance { pieces: vec![Piece::default(); 20], palette: vec![[9; 3]; 8], colours: vec![[S(1), S(2), S(3)]; 20], ..Appearance::default() };
        (look.pieces[14].style, look.pieces[14].mesh) = (chest, b"X.Y".to_vec());
        let whole = |colour: [u8; 3]| colour.map(u32::from);
        colours(&mut look, &[chest], whole);
        assert!(look.palette.len() > 9 && look.palette[..8] == [[9; 3]; 8] && look.colours[14][0].0 >= 8 && look.colours[15][0].0 == 1);
        // Twice is once, and what the player changed stays.
        let before = look.palette.len();
        look.colours[14][0] = S(2);
        colours(&mut look, &[], whole);
        assert!(look.palette.len() <= before && look.colours[14][0].0 == 2);
        // Without it its colours are gone.
        look.pieces[14] = Piece::default();
        colours(&mut look, &[], whole);
        assert!(look.palette.len() == 8 && look.colours[14].iter().all(|one| one.0 < 8));
    }
}
