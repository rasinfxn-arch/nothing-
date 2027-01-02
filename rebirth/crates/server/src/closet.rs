//! What the layer's own Wardrobe shows and does (`ingame/src/wardrobe.rs`). DCUO's Style screen stays as it is; this is the same
//! wardrobe with everything in it, sorted for people: whole suits first, names one can read, and colours, finishes and outfits
//! beside them. A hero wears what it picks at once, and everybody sees it.
use super::*;
use rusqlite::params;
use serde_json::{json, Value as Json};

/// A hero's own outfits: how it looked when it kept them.
const OUTFITS: (&str, &str) = ("closet", "(slot INTEGER NOT NULL, name TEXT NOT NULL, kept BLOB NOT NULL, weapon INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (slot, name))");
/// So many outfits a hero can keep.
const MOST: i64 = 40;
/// The places a whole suit covers, and how DCUO's files begin or end their names for a piece at each. The longer ones come first.
const COVERS: [(i32, &[&str]); 9] = [
    (5, &["HELMET", "HELM", "HLMT", "HLM", "HEAD", "HAT"]), (6, &["FACE", "MASK"]), (8, &["SHOULDERS", "SHOULDER", "SHLDS", "SHLD"]), (10, &["GLOVES", "GLOVE", "GLVS", "GLV", "HANDS", "HAND"]),
    (11, &["WAIST", "BELT", "BLT"]), (12, &["BOOTS", "BOOT", "FEET", "BTS"]), (14, &["SHIRT", "SHRT", "CHEST", "TORSO"]), (15, &["PANTS", "PANT", "PNT", "LEGS"]), (16, &["CAPE", "BACK", "BCK", "WINGS"]),
];
/// It is a suit with that many pieces.
const SUIT: usize = 4;
/// Nobody loses these to a suit that has none.
const STAYS: [i32; 2] = [14, 15];

/// Words the names are made of, and what short ones stand for.
static WORDS: LazyLock<HashMap<&str, Option<String>>> = LazyLock::new(|| {
    super::closet_words::WORDS.split_whitespace().map(|word| word.split_once('=').map_or((word, None), |(short, long)| (short, Some(long.replace('_', " "))))).collect()
});

/// The words in one that was written together, or None if too much of it is not known.
fn apart(word: &str) -> Option<Vec<&str>> {
    let small = word.is_ascii().then_some(word)?;
    // The best way to each place: what it costs, where its last word began, and whether that is one.
    let mut best: Vec<(u32, usize, bool)> = vec![(0, 0, true)];
    for end in 1..=small.len() {
        let before = best[end - 1];
        let mut now = (before.0 + if before.2 { 5 } else { 3 }, if before.2 { end - 1 } else { before.1 }, false);
        for from in end.saturating_sub(18)..end - end.min(1) {
            let cost = best[from].0 + if end - from == 2 { 3 } else { 1 };
            if cost < now.0 && WORDS.contains_key(&small[from..end]) {
                now = (cost, from, true);
            }
        }
        best.push(now);
    }
    let (mut parts, mut end) = (Vec::new(), small.len());
    while end > 0 {
        let (_, from, known) = best[end];
        // Two letters nobody knows in the middle of words were no two words. One at the end says which of several it is.
        if !known && end - from < 3 && small.len() > 3 && (end < small.len() || end - from > 1) {
            return None;
        }
        parts.push((&small[from..end], known));
        end = from;
    }
    // Beside something nobody knows a short word is chance: Neron is not "Ner on".
    let sure = parts.iter().all(|part| part.1 || part.0.len() < 2);
    if !sure && parts.iter().any(|part| part.1 && part.0.len() < 4) {
        return None;
    }
    let mut parts: Vec<&str> = parts.into_iter().map(|part| part.0).collect();
    parts.reverse();
    Some(parts)
}

/// A name with its numbers where they belong: "Artemisv 2" is "Artemis V2", and "6 Thdimension" the "6th dimension".
fn numbered(name: &str) -> String {
    let letters: Vec<char> = name.chars().collect();
    let is = |at: usize, what: fn(&char) -> bool| letters.get(at).is_some_and(what);
    let mut out = String::with_capacity(name.len() + 4);
    let mut at = 0;
    while at < letters.len() {
        // Between them may be a space.
        let gap = usize::from(is(at + 1, |one| *one == ' '));
        if (letters[at] == 'v' && at > 1 && is(at - 1, char::is_ascii_lowercase) || letters[at] == 'V' && at > 1 && gap == 1 && is(at - 1, |one| *one == ' ' || one.is_ascii_digit())) && is(at + 1 + gap, char::is_ascii_digit) {
            out.push_str(" V");
            at += 1 + gap;
            while is(at, char::is_ascii_digit) {
                out.push(letters[at]);
                at += 1;
            }
            out.push(' ');
        } else if letters[at].is_ascii_digit() && is(at + 1 + gap, |one| "TtSsNnRr".contains(*one)) && ["th", "st", "nd", "rd"].contains(&letters[at + 1 + gap..].iter().take(2).collect::<String>().to_lowercase().as_str()) && !is(at + 3 + gap, |one| "aeiouryl".contains(*one)) {
            out.push(letters[at]);
            out.extend(letters[at + 1 + gap..at + 3 + gap].iter().map(char::to_ascii_lowercase));
            out.push(' ');
            at += 3 + gap;
        } else {
            out.push(letters[at]);
            at += 1;
        }
    }
    out
}

/// A name as people write it: "Absolutebatman Bling" is "Absolute Batman Bling".
pub fn nice(name: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    let name = &numbered(name);
    for word in name.split(|letter: char| letter.is_whitespace() || letter == '_').filter(|word| !word.is_empty()) {
        let small = word.to_lowercase();
        // Numbers are words of their own, but for "V2" and "6th".
        if word.starts_with('V') && word.len() > 1 && word[1..].bytes().all(|one| one.is_ascii_digit()) || word.len() == 3 && word.as_bytes()[0].is_ascii_digit() && ["th", "st", "nd", "rd"].contains(&&word[word.len().min(1)..]) {
            words.push(word.to_owned());
            continue;
        }
        // Whoever wrote it with care is not corrected.
        if word.chars().skip(1).any(char::is_uppercase) || !word.bytes().all(|letter| letter.is_ascii_alphanumeric()) {
            words.push(word.to_owned());
            continue;
        }
        let mut from = 0;
        let bytes = small.as_bytes();
        for at in 1..=small.len() {
            if at < small.len() && (!small.is_char_boundary(at) || bytes[at].is_ascii_digit() == bytes[at - 1].is_ascii_digit()) {
                continue;
            }
            let part = &small[from..at];
            let own = word.get(from..at).unwrap_or(part).to_owned();
            from = at;
            match apart(part).filter(|_| !part.as_bytes()[0].is_ascii_digit()) {
                Some(parts) => words.extend(parts.into_iter().map(|part| WORDS.get(part).and_then(Clone::clone).unwrap_or_else(|| part.to_owned())).filter(|part| !part.is_empty())),
                None => words.push(own),
            }
        }
    }
    let mut out = String::with_capacity(name.len() + 8);
    for word in words.iter().flat_map(|word| word.split(' ')) {
        if !out.is_empty() {
            out.push(' ');
        }
        let small = !out.is_empty() && matches!(word, "of" | "the" | "and" | "in" | "on" | "to" | "with" | "from");
        let mut letters = word.chars();
        match letters.next() {
            Some(first) if !small => out.extend(first.to_uppercase().chain(letters)),
            Some(first) => out.extend(std::iter::once(first).chain(letters)),
            None => {}
        }
    }
    if out.is_empty() { name.to_owned() } else { out }
}

/// What a piece is called without the part of the body it is for: the same for all pieces of a suit.
fn family(line: &Line) -> Option<String> {
    let names = COVERS.iter().find(|one| one.0 == line.1)?.1;
    let mut name = line.2.rsplit('.').next()?.to_ascii_uppercase();
    for end in ["STKMAL", "STKFEM", "STK", "STRIKER", "STR"] {
        if let Some(short) = name.strip_suffix(end) {
            name = short.to_owned();
            break;
        }
    }
    let name = name.trim_end_matches('_').to_owned();
    let begins = |name: &str| names.iter().find_map(|part| name.strip_prefix(part).map(str::to_owned));
    let own = begins(&name).or_else(|| name.strip_prefix('D').and_then(begins)).or_else(|| names.iter().find_map(|part| name.strip_suffix(part).map(str::to_owned)))
        .or_else(|| names.iter().find(|part| part.len() > 3 && name.contains(*part)).map(|part| name.replacen(part, "", 1))).unwrap_or(name);
    let own = own.replace('_', "");
    let own = own.strip_suffix("MAL").filter(|short| short.len() > 3).unwrap_or(&own).to_owned();
    (own.len() > 2 && !own.bytes().all(|letter| letter.is_ascii_digit())).then_some(own)
}

/// Every whole suit there is: its name, and the styles it is made of.
static SUITS: LazyLock<Vec<(String, Vec<u32>)>> = LazyLock::new(|| {
    let mut all: BTreeMap<String, BTreeMap<i32, u32>> = BTreeMap::new();
    for line in &FILE.styles {
        if let Some(family) = family(line) {
            all.entry(family).or_default().entry(line.1).or_insert(line.0);
        }
    }
    let mut suits: Vec<(String, Vec<u32>)> = all.into_iter().filter(|(_, pieces)| pieces.len() >= SUIT).map(|(family, pieces)| {
        // Some begin with the D of DCUO's files.
        let name = match family.strip_prefix('D').filter(|_| apart(&family.to_lowercase()).is_none_or(|parts| parts[0].len() == 1)) {
            Some(rest) if apart(&rest.to_lowercase()).is_some() => nice(&rest.to_lowercase()),
            _ => nice(&family.to_lowercase()),
        };
        (name, pieces.into_values().collect())
    }).collect();
    suits.sort_by_key(|suit| suit.0.to_lowercase());
    suits
});

/// Every style by its nice name, sorted by that: number, place, name.
static NAMED: LazyLock<Vec<(u32, i32, String)>> = LazyLock::new(|| {
    let mut all: Vec<(u32, i32, String)> = FILE.styles.iter().map(|line| (line.0, line.1, nice(&line.3))).chain(crate::skins::LINES.iter().map(|line| (line.0, line.1, line.3.clone()))).collect();
    all.sort_by_cached_key(|one| (one.1, one.2.to_lowercase(), one.0));
    all
});

fn tables(store: &Store) {
    store.tables(&[OUTFITS]);
}

/// Everything this hero can wear. Its layer asks for it once.
pub fn everything(store: &Store) -> Json {
    let build = build(store);
    let weapon = store.choices().map(|choices| choices.weapon);
    let woman = store.choices().is_some_and(|choices| creation::is_woman(choices.body));
    let lacks = |style: u32| build.is_some_and(|build| build.lacks.contains(&style)) || !crate::skins::is_for(style, woman);
    json!({
        "pieces": NAMED.iter().filter(|one| !lacks(one.0)).map(|(style, place, name)| json!([style, place, name])).collect::<Vec<_>>(),
        "suits": SUITS.iter().map(|(name, styles)| (name, styles.iter().filter(|style| !lacks(**style)).collect::<Vec<_>>())).filter(|suit| suit.1.len() >= SUIT).collect::<Vec<_>>(),
        "skins": crate::skins::whole(woman),
        "weapons": FILE.weapons.iter().filter(|look| Some(look.1) == weapon).map(|look| json!([look.0, nice(&look.4)])).collect::<Vec<_>>(),
        "weapon": weapon,
    })
}

/// How the game counts colours: 0 to 255, or 0 to 1, and that either as on a screen or by how much light it is. Each hero's own
/// say it: those come from DCUO's creator, where one picks among colours of a screen.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Counts {
    Bytes,
    Screen,
    Light,
}

fn counts(palette: &[[u32; 3]]) -> Counts {
    let all = || palette.iter().flatten().copied();
    if all().all(|one| one < 256) && all().any(|one| one > 0) {
        return Counts::Bytes;
    }
    let whole = |value: f32| (value * 255. - (value * 255.).round()).abs() < 0.02;
    if all().any(|one| f32::from_bits(one) > 0.) && all().all(|one| whole(f32::from_bits(one))) { Counts::Screen } else { Counts::Light }
}

fn shown(counts: Counts, colour: [u32; 3]) -> [u8; 3] {
    colour.map(|one| match counts {
        Counts::Bytes => one.min(255) as u8,
        Counts::Screen => (f32::from_bits(one).clamp(0., 1.) * 255.).round() as u8,
        Counts::Light => (f32::from_bits(one).clamp(0., 1.).powf(1. / 2.2) * 255.).round() as u8,
    })
}

fn kept_as(counts: Counts, colour: [u8; 3]) -> [u32; 3] {
    colour.map(|one| match counts {
        Counts::Bytes => u32::from(one),
        Counts::Screen => (f32::from(one) / 255.).to_bits(),
        Counts::Light => (f32::from(one) / 255.).powf(2.2).to_bits(),
    })
}

/// What the hero wears now, its colours, and which outfits it has.
pub fn now(store: &Store) -> Json {
    tables(store);
    let look = store.character(2).appearance;
    let counts = counts(&look.palette);
    let name = |style: u32| NAMED.iter().find(|one| one.0 == style).map(|one| one.2.clone());
    let wears: serde_json::Map<String, Json> = look.pieces.iter().enumerate().filter(|(place, piece)| *place > 2 && !piece.mesh.is_empty()).map(|(place, piece)| (place.to_string(), json!([piece.style, name(piece.style)]))).collect();
    json!({
        "open": open(store), "wears": wears, "palette": look.palette.iter().map(|colour| shown(counts, *colour)).collect::<Vec<_>>(),
        "uses": look.colours.iter().map(|three| three.each_ref().map(|one| one.0)).collect::<Vec<_>>(),
        "weapon": store.choices().map(|choices| choices.weapon_style),
        "outfits": store.rows::<(String,)>("SELECT name FROM closet WHERE slot=? ORDER BY name", [store.slot()]).into_iter().map(|row| row.0).collect::<Vec<_>>(),
        // For the case that they look wrong in the game: how they are counted.
        "counts": format!("{counts:?}"),
    })
}

/// The three colours of what the hero wears on its chest, as on a screen.
pub fn colours(store: &Store) -> Option<[[u8; 3]; 3]> {
    let look = store.character(2).appearance;
    let counts = counts(&look.palette);
    let three = look.colours.get(14)?;
    let mut out = [[0; 3]; 3];
    for (n, one) in three.iter().enumerate() {
        out[n] = shown(counts, *look.palette.get(usize::try_from(one.0).ok()?)?);
    }
    Some(out)
}

/// Puts styles on, all at once, and takes off what is at the places in `bare`.
pub fn put_on(store: &Store, styles: &[u32], bare: &[usize]) -> Result<(), &'static str> {
    if !open(store) {
        return Err("this hero's wardrobe is not open");
    }
    let build = build(store);
    let mut look = store.character(2);
    let mut done = false;
    for place in bare.iter().filter(|place| **place > 2 && **place != SKIN as usize && ![WEAPON, OTHER_HAND].contains(*place)) {
        if let Some(at) = look.appearance.pieces.get_mut(*place) {
            (*at, done) = (Piece::default(), true);
        }
    }
    for line in styles.iter().filter_map(|style| BY_STYLE.get(style)) {
        let (Some(mesh), Some(at)) = (fitted(line, build), look.appearance.pieces.get_mut(line.1 as usize)) else { continue };
        (*at, done) = (piece(line.0, line.1, &mesh), true);
    }
    if done {
        let counts = counts(&look.appearance.palette);
        crate::skins::colours(&mut look.appearance, styles, |colour| kept_as(counts, colour));
        store.save_character(&look);
    }
    // The look of a weapon is kept by itself.
    let held = styles.iter().any(|style| look_of(*style).is_some() && hold(store, *style).is_some());
    if done || held { Ok(()) } else { Err("your build has nothing like that") }
}

/// A whole suit: what it does not have comes off, as long as nobody stands there without a shirt or trousers.
pub fn suit(store: &Store, styles: &[u32]) -> Result<(), &'static str> {
    let has = |place: i32| styles.iter().any(|style| BY_STYLE.get(style).is_some_and(|line| line.1 == place));
    let bare: Vec<usize> = COVERS.iter().map(|one| one.0).filter(|place| !has(*place) && !STAYS.contains(place)).map(|place| place as usize).collect();
    put_on(store, styles, &bare)
}

/// A whole character: nothing else stays on. No styles: what the hero wears of characters comes off.
pub fn skin(store: &Store, styles: &[u32]) -> Result<(), &'static str> {
    let wears = store.character(2).appearance;
    let bare: Vec<usize> = (3..wears.pieces.len()).filter(|place| if styles.is_empty() { crate::skins::is_one(wears.pieces[*place].style) } else { *place != 3 }).collect();
    put_on(store, styles, &bare)
}

/// One of the hero's colours is another one from now on.
pub fn colour(store: &Store, at: usize, colour: [u8; 3]) -> Result<(), &'static str> {
    let mut record = store.character(2);
    let counts = counts(&record.appearance.palette);
    *record.appearance.palette.get_mut(at).ok_or("there is no such colour")? = kept_as(counts, colour);
    store.save_character(&record);
    Ok(())
}

/// Which of the hero's colours a piece has at one of its three parts.
pub fn uses(store: &Store, place: usize, part: usize, at: usize) -> Result<(), &'static str> {
    let mut record = store.character(2);
    let look = &mut record.appearance;
    let many = look.palette.len();
    *look.colours.get_mut(place).and_then(|three| three.get_mut(part)).filter(|_| at < many).ok_or("there is no such colour")? = S(at as i32);
    store.save_character(&record);
    Ok(())
}

/// How the hero looks, as one can keep it.
pub fn look(store: &Store) -> (Vec<u8>, u32) {
    let mut kept = Vec::new();
    store.character(2).appearance.put(&mut kept);
    (kept, store.choices().map_or(0, |choices| choices.weapon_style))
}

/// Makes the hero look like that again. What it holds comes back only if it still has that weapon.
pub fn look_again(store: &Store, (kept, weapon): &(Vec<u8>, u32)) -> Option<()> {
    let mut look = Appearance::take(&mut crate::codec::Read::new(kept))?;
    let mut record = store.character(2);
    for hand in [WEAPON, OTHER_HAND] {
        if let (Some(new), Some(old)) = (look.pieces.get_mut(hand), record.appearance.pieces.get(hand)) {
            *new = old.clone();
        }
    }
    // It may have been kept with another body.
    if let Some(choices) = store.choices().filter(|choices| creation::build(choices.body).is_some()) {
        refit(&mut look, choices.body);
    }
    record.appearance = look;
    store.save_character(&record);
    if *weapon != 0 {
        hold(store, *weapon);
    }
    Some(())
}

pub fn keep(store: &Store, name: &str) -> Result<(), &'static str> {
    tables(store);
    let name: String = name.trim().chars().take(24).collect();
    if name.is_empty() {
        return Err("an outfit needs a name");
    }
    let (many,) = store.one::<(i64,)>("SELECT COUNT(*) FROM closet WHERE slot=? AND name<>?", params![store.slot(), name]).unwrap_or((0,));
    if many >= MOST {
        return Err("your closet is full. Throw an outfit away first");
    }
    let (kept, weapon) = look(store);
    store.run("INSERT OR REPLACE INTO closet VALUES (?,?,?,?)", params![store.slot(), name, kept, weapon]);
    Ok(())
}

pub fn wear_kept(store: &Store, name: &str) -> Result<(), &'static str> {
    tables(store);
    let kept = store.one::<(Vec<u8>, u32)>("SELECT kept,weapon FROM closet WHERE slot=? AND name=?", params![store.slot(), name]).ok_or("there is no such outfit")?;
    look_again(store, &kept).ok_or("that outfit can't be read any more")
}

pub fn drop_kept(store: &Store, name: &str) {
    tables(store);
    store.run("DELETE FROM closet WHERE slot=? AND name=?", params![store.slot(), name]);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() {
        crate::data::set_folder(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world"));
    }

    fn store(name: &str) -> (Store, std::path::PathBuf) {
        let path = std::env::temp_dir().join(format!("closet-{name}-{}.sqlite3", std::process::id()));
        (Store::open(&path).unwrap(), path)
    }

    fn gone(store: Store, path: std::path::PathBuf) {
        drop(store);
        ["", "-wal", "-shm"].iter().for_each(|end| drop(std::fs::remove_file(format!("{}{end}", path.display()))));
    }

    #[test]
    fn names_are_ones_to_read() {
        for (name, reads) in [
            ("Absolutebatman Bling", "Absolute Batman Bling"), ("Survivalmodetrigongoldgolden", "Survival Mode Trigon Gold Golden"), ("STEELsuit MK-1", "STEELsuit MK-1"), ("Spiked Mohawk + Sideburns", "Spiked Mohawk + Sideburns"),
            ("6 Thdimensionlois", "6th Dimension Lois"), ("Batgirl 52 V 2", "Batgirl 52 V2"), ("Artemisv 2 Bling", "Artemis V2 Bling"), ("Amazonianraidsuitc", "Amazonian Raid Suit C"), ("Mrmiracle", "Mr Miracle"), ("eyesofthedawn", "Eyes of the Dawn"), ("Afrogoatee 002", "Afro Goatee 002"), ("House of El 2019 ", "House of El 2019"), ("Kronav", "Kronav"),
        ] {
            assert_eq!(nice(name), reads, "{name}");
        }
    }

    #[test]
    fn there_are_hundreds_of_whole_suits() {
        world();
        let suits = &*SUITS;
        println!("closet: {} suits, for example {:?}", suits.len(), suits.iter().step_by(if std::env::var_os("ALL").is_some() { 1 } else { 23 }).map(|suit| (suit.0.as_str(), suit.1.len())).collect::<Vec<_>>());
        assert!(suits.len() > 300);
        let batman = suits.iter().find(|suit| suit.0 == "Absolute Batman").unwrap();
        assert_eq!(batman.1.iter().map(|style| BY_STYLE[style].1).collect::<Vec<_>>(), [5, 8, 10, 11, 12, 14, 15, 16]);
        for (_, styles) in suits {
            let places: HashSet<i32> = styles.iter().map(|style| BY_STYLE[style].1).collect();
            assert!(places.len() == styles.len() && styles.len() >= SUIT);
        }
    }

    #[test]
    fn a_hero_wears_a_suit_and_can_go_back() {
        world();
        let (store, path) = store("wears");
        store.character(2);
        let suit_ = &SUITS.iter().find(|suit| suit.0 == "Absolute Batman").unwrap().1;
        assert!(suit(&store, suit_).is_err(), "nobody opened the wardrobe");
        unlock(&store, store.slot());
        let before = look(&store);
        put_on(&store, &[FILE.styles.iter().find(|line| line.1 == 6).unwrap().0], &[]).unwrap();
        suit(&store, suit_).unwrap();
        let worn = |place: usize| store.character(2).appearance.pieces[place].style;
        assert!(suit_.contains(&worn(14)) && suit_.contains(&worn(16)) && store.character(2).appearance.pieces[6].mesh.is_empty(), "a face of before under the cowl");
        assert_eq!(now(&store)["wears"]["14"][0], json!(worn(14)));
        // Kept under a name, something else on, and back into it.
        keep(&store, "  Night ").unwrap();
        put_on(&store, &[], &[14, 19, 2]).unwrap();
        assert!(store.character(2).appearance.pieces[14].mesh.is_empty() && !store.character(2).appearance.pieces[19].mesh.is_empty() && !store.character(2).appearance.pieces[2].mesh.is_empty(), "the skin and the body stay");
        wear_kept(&store, "Night").unwrap();
        assert!(suit_.contains(&worn(14)));
        assert_eq!(now(&store)["outfits"], json!(["Night"]));
        drop_kept(&store, "Night");
        assert!(wear_kept(&store, "Night").is_err() && keep(&store, " ").is_err());
        look_again(&store, &before).unwrap();
        assert_eq!(look(&store).0, before.0);
        gone(store, path);
    }

    #[test]
    fn colours_stay_as_the_game_counts_them() {
        let light = [[0.0185f32.to_bits(), 0.5f32.to_bits(), 1f32.to_bits()]];
        assert_eq!(counts(&light), Counts::Light);
        assert_eq!(counts(&[[(51f32 / 255.).to_bits(), 0, 1f32.to_bits()]]), Counts::Screen);
        assert_eq!(counts(&[[12, 200, 255]]), Counts::Bytes);
        for way in [Counts::Light, Counts::Screen, Counts::Bytes] {
            assert_eq!(shown(way, kept_as(way, [12, 130, 255])), [12, 130, 255]);
        }
        world();
        let (store, path) = store("colours");
        store.character(2);
        colour(&store, 0, [200, 20, 30]).unwrap();
        uses(&store, 14, 1, 0).unwrap();
        let said = now(&store);
        assert_eq!((&said["palette"][0], &said["uses"][14][1]), (&json!([200, 20, 30]), &json!(0)));
        // For a look at the screen without the game: everything it is told.
        if let Some(to) = std::env::var_os("DCUO_CLOSET") {
            unlock(&store, store.slot());
            suit(&store, &SUITS.iter().find(|suit| suit.0 == "Absolute Batman").unwrap().1).unwrap();
            ["Night Watch", "Beach Day", "Black Tie"].iter().for_each(|name| keep(&store, name).unwrap());
            std::fs::write(to, json!({"closet": everything(&store), "look": now(&store), "materials": materials(), "made_of": made_of_now(&store)}).to_string()).unwrap();
        }
        assert!(colour(&store, 99, [0; 3]).is_err() && uses(&store, 14, 1, 99).is_err() && uses(&store, 14, 3, 0).is_err());
        gone(store, path);
    }
}
