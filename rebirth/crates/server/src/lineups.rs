//! Boss fights on the maps beside the two open cities: all others of Gotham and Metropolis, and every adventure zone. Each has some of
//! the big villains (`bosses`), one after the other, the mightier ones later.
//!
//! Nobody measured these maps, so nobody knows where there is room on them. But wherever the hero has walked there is ground, and it is
//! free: so they come down on its own trail (`Trail`).

/// What sort of place it is, by its number among the adventure zones, and who comes there.
const ZONES: [(&[u32], [&str; 4]); 21] = [
    (&[109], ["Harley Quinn", "Two-Face", "Deathstroke", "Clayface"]),
    (&[142], ["Tala", "Klarion", "Ra's al Ghul", "Hades"]),
    (&[117, 120, 121], ["Metallo", "Bizarro", "Ultraman", "Brainiac"]),
    (&[132, 135], ["Jinx", "Mammoth", "Reign", "Doomsday"]),
    (&[114], ["Doctor Light", "Arkillo", "Atrocitus", "Krona"]),
    (&[143], ["The Top", "Mammoth", "Bane", "Kalibak"]),
    (&[149], ["Monsieur Mallah", "Gorilla Grodd", "Mantis", "Krona"]),
    (&[136], ["The Penguin", "Lex Luthor", "Deathstroke", "General Zod"]),
    (&[125], ["Gizmo", "The Riddler", "Metallo", "Brainiac"]),
    (&[113, 137], ["Talia al Ghul", "Lady Shiva", "Ra's al Ghul", "Hades"]),
    (&[150], ["Doctor Light", "Lex Luthor", "Deathstroke", "Doomsday"]),
    (&[111], ["Mantis", "Ra's al Ghul", "Kalibak", "Hades"]),
    (&[152, 154], ["Ursa", "Non", "General Zod", "Doomsday"]),
    (&[146], ["Dark Robin", "Tala", "Klarion", "Hades"]),
    (&[124], ["The Riddler", "Harley Quinn", "The Joker", "Clayface"]),
    (&[140, 141, 145], ["Owlman", "Lex Luthor", "Ultraman", "Brainiac"]),
    (&[151], ["Lady Shiva", "Monsieur Mallah", "Bane", "Kalibak"]),
    (&[110, 134], ["The Trickster", "Harley Quinn", "Scarecrow", "Bane"]),
    (&[116], ["The Penguin", "Scarecrow", "Two-Face", "Clayface"]),
    (&[131], ["Tala", "Klarion", "Kalibak", "Hades"]),
    (&[156], ["Mantis", "Arkillo", "Reign", "Krona"]),
];

/// Who comes to a map, in this order. `cities`: those of Metropolis and those of Gotham, with their tiers. None: nobody does.
pub fn of(map: &str, cities: [&[(&'static str, usize)]; 2]) -> Option<Vec<&'static str>> {
    let mut words = map.split('/');
    let (group, name) = (words.next()?, words.next()?);
    let number: u32 = name.chars().filter(char::is_ascii_digit).collect::<String>().parse().ok()?;
    let from: Vec<(&'static str, usize)> = match group {
        "METROPOLIS" => cities[0].to_vec(),
        "GOTHAM" => cities[1].to_vec(),
        "ADVENTUREZONES" => match ZONES.iter().find(|zone| zone.0.contains(&number)) {
            Some(zone) => return Some(zone.1.to_vec()),
            None => cities.concat(),
        },
        _ => return None,
    };
    // Always the same ones for a map, others for the next: one of each tier but one, so the last is a great one.
    let mut line = Vec::new();
    for tiers in [&[1usize][..], &[2], &[3], &[4, 5]] {
        let some: Vec<&'static str> = from.iter().filter(|boss| tiers.contains(&boss.1)).map(|boss| boss.0).collect();
        if !some.is_empty() {
            line.push(some[(number as usize * 7 + tiers[0] * 5) % some.len()]);
        }
    }
    Some(line)
}

/// Where the hero has walked, and how far since something was last about.
#[derive(Default)]
pub struct Trail {
    spots: Vec<[f64; 3]>,
    pub went: f64,
}

/// Meters between two spots; how many are kept; and how far from the hero, and how much higher or lower, somebody may come down.
const STEP: f64 = 2.;
const KEPT: usize = 60;
const COMES: std::ops::Range<f64> = 11.0..34.;
const LEVEL: f64 = 5.;

fn far(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Trail {
    /// The hero stands or walks there.
    pub fn walks(&mut self, at: [f64; 3]) {
        let went = self.spots.last().map_or(f64::MAX, |last| far(*last, at));
        if went < STEP {
            return;
        }
        // Farther than anybody walks in between: it flew, or came by another way.
        if went < 40. {
            self.went += went.min(12.);
        }
        self.spots.push(at);
        if self.spots.len() > KEPT {
            self.spots.remove(0);
        }
    }

    /// Where on it somebody could come down: not on anybody's head, but where it is seen.
    pub fn spot(&self, hero: [f64; 3], others: &[[f64; 3]]) -> Option<[f64; 3]> {
        self.spots.iter().rev().copied().find(|spot| COMES.contains(&far(*spot, hero)) && (spot[2] - hero[2]).abs() < LEVEL && others.iter().all(|other| far(*spot, *other) > 6.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_map_has_its_own() {
        let (one, two) = ([("Jinx", 1), ("Ursa", 2), ("Bizarro", 3), ("Metallo", 3), ("General Zod", 4), ("Doomsday", 5)], [("Harley Quinn", 1), ("The Joker", 2), ("Owlman", 3), ("Bane", 4)]);
        let of = |map: &str| super::of(map, [&one, &two]);
        assert_eq!(of("ADVENTUREZONES/MADV152/MADV152").unwrap(), ["Ursa", "Non", "General Zod", "Doomsday"]);
        assert_eq!(of("GOTHAM/MGOT105/MGOT105").unwrap(), ["Harley Quinn", "The Joker", "Owlman", "Bane"]);
        let there = of("METROPOLIS/MMET110/MMET110").unwrap();
        assert!(there.len() == 4 && there[0] == "Jinx" && ["General Zod", "Doomsday"].contains(&there[3]));
        assert_eq!(of("ADVENTUREZONES/MADV101/MADV101").unwrap().len(), 4);
        assert_eq!((of("HIDEOUTS/MHDT0110/MHDT0110"), of("")), (None, None), "nobody fights at home");
    }

    #[test]
    fn they_come_where_somebody_walked() {
        let mut trail = Trail::default();
        assert_eq!(trail.spot([0.; 3], &[]), None);
        (0..30).for_each(|n| trail.walks([n as f64, 0., 1.]));
        assert_eq!(trail.went, 28.);
        let spot = trail.spot([29., 0., 1.], &[]).unwrap();
        assert_eq!(spot, [18., 0., 1.]);
        assert_eq!(trail.spot([29., 0., 1.], &[[18., 0., 1.]]).unwrap(), [10., 0., 1.]);
        assert_eq!(trail.spot([29., 0., 30.], &[]), None, "not on another floor");
        // Somewhere else on the map: that was no walk.
        trail.walks([900., 0., 1.]);
        assert_eq!(trail.went, 28.);
    }
}
