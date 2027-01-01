use super::*;
use serde_json::json;

/// Behind the hero, who stands in the middle of the world and looks along x.
fn camera(away: f32, aside: f32, high: f32) -> Camera {
    let at = [-away, aside, high];
    let ahead = one([away + 420., -aside * 0.9, 130. - high]);
    let right = one(cross([0., 0., 1.], ahead));
    Camera { at, right, up: cross(ahead, right), ahead, lens: [1.206, 2.144], nearest: 10. }
}

const ALL: [(&str, &[f32], f32); 22] = [
    ("blade", &[0.16], 0.), ("blade 2", &[0.107], 0.), ("blade 3", &[0.413], 0.), ("twin", &[0.044, 0.259, 0.487], 0.), ("twin 2", &[0.3, 0.6, 0.9, 1.2], 0.), ("twin 3", &[0.796], 0.),
    ("blast", &[0.75], 0.), ("beam", &[0.667, 1.117, 1.567, 2.017], 2.0), ("shield", &[0.5], 8.), ("nova", &[1.6], 0.), ("heal", &[0.5], 6.),
    // Lanterns Light.
    ("fist", &[0.455], 0.), ("fist 2", &[0.58], 0.), ("fist 3", &[0.516], 0.), ("hammer", &[0.645], 0.), ("hammer 2", &[0.95], 0.), ("gatling", &[0.55, 0.8, 1.05, 1.3, 1.55, 1.8, 2.05], 1.75),
    ("chain", &[0.703], 0.), ("cage", &[0.6], 5.), ("oath", &[0.7], 8.), ("jets", &[1.0, 1.2, 1.4], 0.), ("train", &[0.95, 1.15, 1.35], 0.),
];
/// From there on they are a Lantern's.
const LANTERN: usize = 11;

fn begins(name: &str, aim: Option<Vector>) -> Said {
    let (_, lands, seconds) = ALL.iter().find(|one| one.0 == name).unwrap();
    heard(&json!(["begins", name, lands, aim, seconds])).unwrap()
}

/// From where one looks at it: at a blade from nearer, at what flies from the side.
fn looks(name: &str) -> Camera {
    match &name[..4] {
        "blad" | "twin" => camera(300., -190., 210.),
        "blas" | "beam" | "gatl" => camera(420., -330., 240.),
        "fist" | "hamm" | "chai" => camera(520., -300., 250.),
        "trai" | "jets" | "cage" => camera(820., -520., 380.),
        _ => camera(620., 90., 260.),
    }
}

/// Everything one sees while a move goes on, picture by picture.
fn plays(energy: &mut Energy, name: &str, aim: Option<Vector>, seconds: f32, picked: Option<Vector>, mut each: impl FnMut(&Energy, f32, Vec<Flat>)) {
    let camera = looks(name);
    let (_, lands, _) = ALL.iter().find(|one| one.0 == name).unwrap();
    let mut said = vec![begins(name, aim)];
    let (mut time, mut part) = (0., 0);
    while time < seconds {
        energy.step(1. / 60., Some([0.; 3]), &camera, std::mem::take(&mut said), None, 0., picked);
        time += 1. / 60.;
        each(energy, time, energy.list(&camera));
        while lands.get(part).is_some_and(|land| time >= *land) {
            said.push(heard(&json!(["lands", name, part, aim.into_iter().collect::<Vec<_>>()])).unwrap());
            part += 1;
        }
    }
}

#[test]
fn every_move_shows_something_and_ends() {
    for (name, lands, _) in ALL {
        for aim in [None, Some([9., 0.5, 0.]), Some([0.2, 0., 0.])] {
            for picked in [None, Some([1., 0., 0.]), Some([0.04, 0.04, 0.05])] {
                let mut energy = Energy::new();
                let (mut most, mut at_its_blow, mut bits, mut solid) = (0, 0, 0, 0);
                plays(&mut energy, name, aim, 13., picked, |energy, time, flats| {
                    most = most.max(flats.len());
                    bits = bits.max(energy.bits.len());
                    if (time - lands[0]).abs() < 0.05 {
                        // A thing of light counts for more than one picture.
                        at_its_blow = at_its_blow.max(flats.len() + energy.solids(&looks(name)).len() / 300);
                    }
                    assert!(flats.iter().flat_map(|flat| &flat.corners).flat_map(|corner| corner.0).all(f32::is_finite), "{name}: no number at {time}");
                    assert!(flats.iter().all(|flat| flat.sheet == SHEET));
                    let solids = energy.solids(&looks(name));
                    solid = solid.max(solids.len() / 3);
                    assert!(solids.iter().flat_map(|corner| corner.0).all(f32::is_finite), "{name}: no number at {time}");
                });
                println!("{name:8} aim {} picked {}: {most} pictures at most, {at_its_blow} when it lands, {bits} bits, {solid} triangles", aim.is_some(), picked.is_some());
                // Somebody who stands inside the hero leaves no room for a chain.
                let room = aim.is_none_or(|aim| aim[0] > 1.);
                assert!(at_its_blow > if room { 6 } else { 0 } && most < 1500 && bits <= MOST, "{name}");
                assert!(if lantern::named(name).is_some() { (100..40_000).contains(&solid) } else { solid == 0 }, "{name}: {solid}");
                assert!(energy.is_empty(), "{name} never ends");
            }
        }
    }
}

#[test]
fn all_of_it_has_the_colour_that_was_picked() {
    for (name, ..) in ALL {
        plays(&mut Energy::new(), name, Some([9., 0., 0.]), 3., Some([1., 0., 0.]), |_, _, flats| {
            for flat in &flats {
                let [r, g, b] = [8, 9, 10].map(|n| flat.corners[0].0[n]);
                assert!(r > 0.3 && g == 0. && b == 0., "{name}: {r} {g} {b}");
            }
        });
        let lanterns = lantern::named(name).is_some();
        plays(&mut Energy::new(), name, None, 2., None, |energy, _, flats| {
            assert!(flats.iter().all(|flat| if lanterns { flat.corners[0].0[9] > flat.corners[0].0[10] } else { flat.corners[0].0[10] > 0.9 }), "{name}: not its own colour");
            assert!(energy.solids(&looks(name)).iter().all(|corner| corner.0[9] > corner.0[10] && corner.0[9] > corner.0[8]), "{name}: not green");
        });
    }
}

#[test]
fn a_blade_follows_the_arm_and_a_blast_gets_there_when_it_lands() {
    let camera = camera(480., 60., 230.);
    let mut energy = Energy::new();
    let mut said = vec![begins("blade", None)];
    for n in 0..60 {
        let turn = n as f32 * 0.05;
        let arm = |side: f32| [[0., side, 120.], [30. * turn.cos(), side + 30. * turn.sin(), 120.]];
        energy.step(1. / 60., Some([500., 0., 0.]), &camera, std::mem::take(&mut said), Some([arm(20.), arm(-20.)]), 0., None);
        let (root, tip, _) = *energy.blades[0].path.back().unwrap();
        let way = one(less(tip, root));
        assert!((way[0] - turn.cos()).abs() < 0.01 && (way[1] - turn.sin()).abs() < 0.01, "{way:?} {turn}");
        assert!(energy.blades[1].path.is_empty());
    }
    assert!((long(less(energy.blades[0].path.back().unwrap().1, energy.arms[0][1])) - LONG).abs() < 0.1);
    let mut energy = Energy::new();
    let mut off = None;
    let mut before = 0;
    plays(&mut energy, "blast", Some([14., 0., 0.]), 2., None, |energy, time, _| {
        if before > 0 && energy.shots.is_empty() {
            off.get_or_insert(time);
        }
        before = energy.shots.len();
    });
    assert!((off.unwrap() - 0.75).abs() < 0.05, "{off:?}");
}

#[test]
fn what_the_server_says_is_read_and_nonsense_is_not() {
    assert!(told(&json!({"energy": ["begins", "blade", [0.16], null, 0.]})) && !told(&json!({"pace": [1]})));
    for wrong in [json!([]), json!(["begins", "tea", [0.1], null, 0.]), json!(["begins", "blade", [], null, 0.]), json!(["begins", "blade", [null], null, 0.]), json!(["ends", "blade"]), json!("blade")] {
        assert!(heard(&wrong).is_none(), "{wrong}");
    }
    assert!(matches!(heard(&json!(["lands", "beam", 2, [[1., 2., 3.]]])), Some(Said::Lands { kind: Kind::Beam, part: 2, hits }) if hits == [[100., 200., 300.]]));
}

#[test]
fn a_second_blow_takes_the_place_of_the_first() {
    let camera = camera(480., 60., 230.);
    let mut energy = Energy::new();
    for name in ["blade", "blade 2", "twin", "blade"] {
        energy.step(1. / 60., Some([0.; 3]), &camera, vec![begins(name, None)], None, 0., None);
        assert_eq!(energy.moves.len(), 1);
        for _ in 0..24 {
            energy.step(1. / 60., Some([0.; 3]), &camera, Vec::new(), None, 0., None);
        }
        assert_eq!(energy.blades[1].out > 0., name == "twin", "{name}");
    }
}

/// What other players' servers say counts once, and what was before not at all; it is theirs, and goes with them.
#[test]
fn others_are_seen_once_and_where_they_are() {
    let word = |number: u64, who: u64, name: &str| json!([number, who, 1.571, ["begins", name, [0.5], null, 2.]]);
    others(&Value::Null);
    let mine = |who: u64| SAID.lock().unwrap().iter().filter(|one| one.0 == who).count();
    others(&json!([word(7, 71, "nova")]));
    assert_eq!(mine(71), 0, "that was before");
    others(&json!([word(7, 71, "nova"), word(15, 71, "beam"), word(16, 72, "shield"), word(17, 0, "shield")]));
    others(&json!([word(15, 71, "beam"), word(16, 72, "shield")]));
    assert_eq!((mine(71), mine(72)), (1, 1));
    // They are on the map, over there: everything of it is there and not here.
    peers::told(&json!([[71, "Friend", [50., 0., 0.], false, 1., null], [72, "Other", [0., 0., 0.], false, 1., "Gotham"]]));
    let camera = camera(480., 60., 230.);
    for _ in 0..40 {
        shown_tick(1. / 60., Some([0.; 3]), &camera);
    }
    let all = ENERGY.lock().unwrap();
    let friend = &all.iter().find(|one| one.0 == 71).unwrap().1;
    assert!(!friend.own && long(less(friend.hero, [5000., 0., 0.])) < 1. && friend.ahead[1] > 0.99 && !friend.moves.is_empty(), "{:?} {:?}", friend.hero, friend.ahead);
    assert!(friend.bits.iter().filter(|bit| !bit.with).all(|bit| bit.at[0] > 2500.));
    assert!(all.iter().all(|one| one.0 != 72), "nobody sees what happens on another map");
}

/// Pictures for `tools/energy_look.py`: DCUO_ENERGY_FRAMES is the folder for them.
#[test]
fn draws() {
    let Some(folder) = std::env::var_os("DCUO_ENERGY_FRAMES").map(std::path::PathBuf::from) else { return };
    let picked = std::env::var("DCUO_ENERGY_COLOUR").ok().map(|said| {
        let all: Vec<f32> = said.split(',').map(|part| part.parse::<f32>().unwrap()).collect();
        [all[0], all[1], all[2]]
    });
    let shots: [(&str, &[f32]); 22] = [
        ("blade", &[0.10, 0.17, 0.22, 0.30]), ("blade 2", &[0.12]), ("blade 3", &[0.45]), ("twin", &[0.27, 0.50, 0.56]), ("twin 2", &[0.62]), ("twin 3", &[0.85]),
        ("blast", &[0.42, 0.64, 0.78, 0.90, 1.1]), ("beam", &[0.5, 0.74, 1.4]), ("shield", &[0.56, 0.8, 3.0, 8.62]), ("nova", &[0.7, 1.45, 1.64, 1.72, 1.9, 2.3]), ("heal", &[0.4, 0.6, 0.9, 2.05, 4.5]),
        ("fist", &[0.25, 0.47]), ("fist 2", &[0.60]), ("fist 3", &[0.40, 0.56]), ("hammer", &[0.40, 0.70]), ("hammer 2", &[1.0]), ("gatling", &[0.45, 1.3]),
        ("chain", &[0.84, 1.3]), ("cage", &[0.7, 2.0]), ("oath", &[0.6, 1.0, 3.0]), ("jets", &[0.8, 1.15]), ("train", &[0.6, 0.95, 1.3]),
    ];
    for (name, times) in shots {
        let (seen, mut energy) = (looks(name), Energy::new());
        let mut left = times.to_vec();
        plays(&mut energy, name, Some([9., 0.4, 0.]), 9., picked, |energy, time, flats| {
            if left.first().is_some_and(|at| time >= *at) {
                let at = left.remove(0);
                let all: Vec<Value> = flats.iter().map(|flat| json!({"lies": flat.lies, "over": flat.over, "corners": flat.corners.iter().map(|corner| corner.0.to_vec()).collect::<Vec<_>>()})).collect();
                let said = json!({"camera": [seen.at, seen.right, seen.up, seen.ahead], "lens": seen.lens, "arms": energy.arms, "flats": all, "solids": energy.solids(&seen).iter().map(|corner| corner.0.to_vec()).collect::<Vec<_>>(), "time": energy.time, "adds": energy.adds});
                std::fs::write(folder.join(format!("{} {at:.2}.json", name)), said.to_string()).unwrap();
            }
        });
    }
}

/// A hand that points ahead with its back up, as the game would have it: the wrist, and the bones of its fingers.
const HAND: (Vector, [Vector; 4]) = ([40., 20., 110.], [[49., 20., 110.], [53.5, 20., 110.], [49., 17.5, 110.], [48., 25., 110.]]);

#[test]
fn the_ring_sits_on_the_finger_with_its_seal_on_the_back_of_the_hand() {
    // The right hand has its first finger on the left, which is the lesser side of what the game counts to the right.
    let (size, [at, way, back]) = finger(HAND.0, HAND.1).unwrap();
    assert!((size - 1.).abs() < 0.01 && way[0] > 0.999 && back[2] > 0.99, "{way:?} {back:?}");
    assert!((9. ..13.).contains(&at[0]) && at[1].abs() < 0.1);
    // In a fist the fingers go down, and the seal looks ahead.
    let (_, [_, way, back]) = finger(HAND.0, [[49., 20., 110.], [49.5, 20., 105.5], [49., 17.5, 110.], [48., 25., 110.]]).unwrap();
    assert!(way[2] < -0.9 && back[0] > 0.9, "{way:?} {back:?}");
    // What is no hand has no ring.
    assert!(finger([0.; 3], [[0.; 3]; 4]).is_none() && finger([0.; 3], [[900., 0., 0.]; 4]).is_none());
}

#[test]
fn a_ring_is_there_without_any_move_and_has_the_picked_colour() {
    let camera = Camera { at: [-40., 90., 150.], ..looks("fist") };
    let mut energy = Energy { of: lantern::OWN, ..Energy::new() };
    assert!(energy.is_empty() && energy.solids(&camera).is_empty());
    energy.worn = true;
    let (size, [at, way, top]) = finger(HAND.0, HAND.1).unwrap();
    energy.ring = Some((size, [plus(HAND.0, at, 1.), way, top]));
    let camera = Camera { at: plus(energy.ring.unwrap().1[0], [-160., 0., 60.], 1.), right: [0., 1., 0.], up: [0.35, 0., 0.94], ahead: [0.936, 0., -0.35], ..camera };
    for (picked, most) in [(None, 1), (Some([1., 0.1, 0.]), 0)] {
        energy.step(0.02, None, &camera, Vec::new(), None, 0., picked);
        let solids = energy.solids(&camera);
        assert!(!energy.is_empty() && solids.len() > 300 && !energy.list(&camera).is_empty(), "{}", solids.len());
        assert!((0..3).filter(|n| *n != most).all(|n| solids[0].0[8 + n] < solids[0].0[8 + most]), "{:?}", &solids[0].0[8..12]);
        if let (Some(folder), None) = (std::env::var_os("DCUO_ENERGY_FRAMES").map(std::path::PathBuf::from), picked) {
            let all: Vec<Vec<f32>> = solids.iter().map(|corner| corner.0.to_vec()).collect();
            std::fs::write(folder.join("ring.json"), json!(all).to_string()).unwrap();
        }
    }
}
