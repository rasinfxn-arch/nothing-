//! Who can be picked on the phone: the forty bosses, and the heroes and villains of `server/src/legends.rs`, each with a sign and a colour of
//! its own. The signs are Phosphor's (MIT). Tests compare the names with the server's.

/// Its name, its sign and its colour.
type Pick = (&'static str, &'static str, [u8; 3]);

/// The bosses, the mightiest of each city first.
pub const BOSSES: [Pick; 40] = [
    ("Brainiac", "\u{e74e}", [120, 60, 200]), ("Doomsday", "\u{e916}", [206, 40, 44]), ("Krona", "\u{e652}", [40, 96, 214]),
    ("Hades", "\u{e624}", [24, 156, 150]), ("General Zod", "\u{ee5c}", [206, 40, 44]), ("Ultraman", "\u{e40e}", [206, 40, 44]),
    ("Atrocitus", "\u{e210}", [206, 40, 44]), ("Kalibak", "\u{e9fc}", [228, 110, 30]), ("Bizarro", "\u{e40e}", [120, 60, 200]),
    ("Lex Luthor", "\u{e762}", [28, 150, 74]), ("Metallo", "\u{e9dc}", [28, 150, 74]), ("Non", "\u{e57a}", [96, 106, 126]),
    ("Gorilla Grodd", "\u{e74e}", [40, 96, 214]), ("Arkillo", "\u{e636}", [214, 160, 30]), ("Reign", "\u{e9ba}", [206, 40, 44]),
    ("Ursa", "\u{ee5c}", [120, 60, 200]), ("Doctor Light", "\u{e472}", [214, 160, 30]), ("Mantis", "\u{e5f4}", [28, 150, 74]),
    ("Mammoth", "\u{ea36}", [140, 92, 52]), ("Jinx", "\u{e6b6}", [222, 70, 160]), ("Gizmo", "\u{e610}", [24, 156, 150]),
    ("The Top", "\u{e9fa}", [214, 160, 30]), ("The Trickster", "\u{ee0a}", [228, 110, 30]), ("Clayface", "\u{e210}", [140, 92, 52]),
    ("Bane", "\u{e968}", [28, 150, 74]), ("Deathstroke", "\u{e5ba}", [228, 110, 30]), ("Ra's al Ghul", "\u{e88e}", [28, 150, 74]),
    ("Lady Shiva", "\u{e92a}", [206, 40, 44]), ("Owlman", "\u{e72c}", [44, 50, 66]), ("Klarion", "\u{e748}", [120, 60, 200]),
    ("Monsieur Mallah", "\u{e1d6}", [140, 92, 52]), ("The Joker", "\u{e9f4}", [120, 60, 200]),
    ("Two-Face", "\u{eb48}", [96, 106, 126]), ("Scarecrow", "\u{e9e0}", [228, 110, 30]),
    ("Talia al Ghul", "\u{e636}", [28, 150, 74]), ("Tala", "\u{e6a4}", [120, 60, 200]), ("Harley Quinn", "\u{e80e}", [206, 40, 44]),
    ("The Riddler", "\u{e3e8}", [28, 150, 74]), ("The Penguin", "\u{e684}", [44, 50, 66]),
    ("Dark Robin", "\u{e72c}", [206, 40, 44]),
];

/// The heroes, the Justice League first.
pub const HEROES: [Pick; 42] = [
    ("Superman", "\u{e40e}", [40, 96, 214]), ("Batman", "\u{e330}", [44, 50, 66]), ("Wonder Woman", "\u{e46a}", [206, 40, 44]),
    ("The Flash", "\u{e2de}", [206, 40, 44]), ("Hal Jordan", "\u{e5e4}", [28, 150, 74]), ("Aquaman", "\u{e728}", [228, 110, 30]),
    ("Cyborg", "\u{e610}", [96, 106, 126]), ("Martian Manhunter", "\u{e8a6}", [28, 150, 74]),
    ("Green Arrow", "\u{e47c}", [28, 150, 74]), ("Black Canary", "\u{e72c}", [214, 160, 30]),
    ("Hawkman", "\u{e9c0}", [140, 92, 52]), ("Hawkgirl", "\u{e9c0}", [24, 156, 150]), ("Zatanna", "\u{e6b6}", [120, 60, 200]),
    ("Shazam", "\u{ea84}", [206, 40, 44]), ("Supergirl", "\u{e40e}", [206, 40, 44]), ("Doctor Fate", "\u{ee5e}", [214, 160, 30]),
    ("Steel", "\u{e80e}", [96, 106, 126]), ("John Stewart", "\u{e1d6}", [28, 150, 74]), ("Guy Gardner", "\u{ea36}", [28, 150, 74]),
    ("Kyle Rayner", "\u{e6a4}", [28, 150, 74]), ("Kilowog", "\u{e57a}", [28, 150, 74]), ("Saint Walker", "\u{e472}", [40, 96, 214]),
    ("Star Sapphire", "\u{e2a8}", [222, 70, 160]), ("Nightwing", "\u{e72c}", [40, 96, 214]), ("Robin", "\u{e72c}", [206, 40, 44]),
    ("Batgirl", "\u{e330}", [120, 60, 200]), ("Batwoman", "\u{e330}", [206, 40, 44]), ("Huntress", "\u{e1d6}", [120, 60, 200]),
    ("Future Batman", "\u{ec34}", [44, 50, 66]), ("Donna Troy", "\u{e58e}", [44, 50, 66]),
    ("Wonder Girl", "\u{e46a}", [214, 160, 30]), ("Raven", "\u{e9c0}", [120, 60, 200]), ("Starfire", "\u{ecfa}", [228, 110, 30]),
    ("Superboy", "\u{e816}", [206, 40, 44]), ("Kid Flash", "\u{e730}", [214, 160, 30]), ("Static", "\u{e1b2}", [120, 60, 200]),
    ("Red Tornado", "\u{e88c}", [206, 40, 44]), ("John Constantine", "\u{e9d8}", [140, 92, 52]),
    ("Fire", "\u{e624}", [28, 150, 74]), ("Mera", "\u{e6de}", [24, 156, 150]), ("The Spectre", "\u{e62a}", [28, 150, 74]),
    ("Blue Beetle", "\u{e5f6}", [40, 96, 214]),
];

/// The villains who are no bosses.
pub const VILLAINS: [Pick; 36] = [
    ("Black Adam", "\u{ea84}", [214, 160, 30]), ("Sinestro", "\u{e5e4}", [214, 160, 30]), ("Circe", "\u{e6b6}", [222, 70, 160]),
    ("Catwoman", "\u{e748}", [44, 50, 66]), ("Poison Ivy", "\u{e2da}", [28, 150, 74]), ("Mr. Freeze", "\u{e5aa}", [90, 180, 226]),
    ("Killer Croc", "\u{e636}", [28, 150, 74]), ("Captain Cold", "\u{e5aa}", [40, 96, 214]),
    ("Mirror Master", "\u{e6a4}", [228, 110, 30]), ("Weather Wizard", "\u{e1b2}", [24, 156, 150]),
    ("Reverse-Flash", "\u{e2de}", [214, 160, 30]), ("Cheetah", "\u{e648}", [228, 110, 30]), ("Cheshire", "\u{e9f4}", [28, 150, 74]),
    ("Mad Hatter", "\u{ed12}", [28, 150, 74]), ("Hugo Strange", "\u{e7ba}", [96, 106, 126]), ("Trigon", "\u{e624}", [206, 40, 44]),
    ("Ares", "\u{e5ba}", [206, 40, 44]), ("Superwoman", "\u{e614}", [44, 50, 66]), ("Johnny Quick", "\u{e730}", [206, 40, 44]),
    ("Abra Kadabra", "\u{e0f8}", [120, 60, 200]), ("Pied Piper", "\u{e340}", [28, 150, 74]),
    ("Evil Star", "\u{e46a}", [120, 60, 200]), ("Black Hand", "\u{ea4c}", [44, 50, 66]), ("Lyssa Drak", "\u{e0e6}", [214, 160, 30]),
    ("Parallax", "\u{e5f4}", [214, 160, 30]), ("Cyborg Superman", "\u{e762}", [206, 40, 44]),
    ("The Joker (Future)", "\u{eb9e}", [28, 150, 74]), ("Barbatos", "\u{e330}", [44, 50, 66]),
    ("The Merciless", "\u{e5ba}", [214, 160, 30]), ("The Drowned", "\u{e514}", [40, 96, 214]),
    ("Mordru", "\u{e916}", [120, 60, 200]), ("Neron", "\u{e242}", [28, 150, 74]), ("Emerald Empress", "\u{e220}", [28, 150, 74]),
    ("Granny Goodness", "\u{ea32}", [214, 160, 30]), ("Stompa", "\u{ecca}", [140, 92, 52]),
    ("Brimstone", "\u{e9d8}", [206, 40, 44]),
];

/// The three pages, by their number: what they are called, and who is on them.
pub const PAGES: [(&str, &[Pick]); 3] = [("Boss Select", &BOSSES), ("Hero Select", &HEROES), ("Villain Select", &VILLAINS)];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_the_server_knows_is_on_a_page() {
        let source = include_str!("../../server/src/legends.rs");
        for (good, here) in [("true", &HEROES[..]), ("false", &VILLAINS[..])] {
            let there: Vec<&str> = source.split(&format!("    one({good}, (")).skip(1).filter_map(|one| one.split('"').nth(1)).collect();
            assert_eq!(here.iter().map(|one| one.0).collect::<Vec<_>>(), there);
        }
        let mut bosses: Vec<&str> = crate::form::ALL.iter().flat_map(|city| city.iter()).map(|boss| boss.0).collect();
        let mut here: Vec<&str> = BOSSES.iter().map(|one| one.0).collect();
        bosses.sort();
        here.sort();
        assert_eq!(here, bosses);
    }
}
