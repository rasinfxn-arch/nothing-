//! What players put into the world, the houses and rooms one can go into, and the cars one can drive: a system of our own, next to DCUO's.
//! The server keeps where things are (`props.rs` there). Here is what each looks like (`KINDS`: made of boxes and round pieces, no files), how it is
//! drawn (`shown`, with `ps_built`), that heroes don't walk through it (`pushes`), how one puts it somewhere (`Edits`), and driving (`drives`).
use crate::inside::{self, read, PLACE, SPEED};
use crate::shade::Camera;
use crate::sprites::Corner;
use crate::{follow, things, walls};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

type Vector = [f32; 3];

/// Group, name, title, how it is made. A piece is `sort material color x y z a b c`: `b` a box with its sizes (x y are its middle, z its bottom),
/// `c` a round one (a: radius, b: height), `w` a roof (its ridge along x), `r` a ramp (up along x), `@` another kind turned by so many degrees.
/// The front is at +x. `*` is the thing's own color; `-` before the sort: one can walk through it. All in cm.
pub const KINDS: &[(&str, &str, &str, &str)] = &[
    ("Street", "crate", "Crate", "b 5 9a7443 0 0 0 100 100 100;-b 5 6d4f2b 0 0 0 104 12 104;-b 5 6d4f2b 0 0 0 12 104 104"),
    ("Street", "barrel", "Barrel", "c 0 * 0 0 0 32 95;-c 0 333333 0 0 28 34 4;-c 0 333333 0 0 62 34 4"),
    ("Street", "cone", "Traffic Cone", "-b 1 d8540f 0 0 0 44 44 4;-c 1 e8641a 0 0 4 15 24;-c 1 f2f2f2 0 0 28 11 14;-c 1 e8641a 0 0 42 7 22"),
    ("Street", "barrier", "Road Barrier", "b 1 b9b7b0 0 0 0 60 260 25;b 1 c9c7c0 0 0 25 28 260 65;-b 1 e8641a 0 0 62 31 262 14"),
    ("Street", "bench", "Bench", "b 5 8a5a30 0 0 42 50 190 7;b 5 8a5a30 -24 0 58 7 190 40;b 0 2b2d30 0 -75 0 48 8 42;b 0 2b2d30 0 75 0 48 8 42"),
    ("Street", "lamp", "Street Lamp", "c 0 23272b 0 0 0 16 30;c 0 2d3237 0 0 30 7 430;-b 0 2d3237 45 0 455 110 10 10;-b 10 fff0c8 85 0 447 44 22 8"),
    ("Street", "hydrant", "Fire Hydrant", "c 0 c02018 0 0 0 17 62;-c 0 d83020 0 0 62 13 12;-b 0 c02018 0 0 38 18 56 14"),
    ("Street", "trash", "Trash Can", "c 0 2f5140 0 0 0 30 85;-c 0 1d2f27 0 0 85 33 7"),
    ("Street", "dumpster", "Dumpster", "b 0 2d5f48 0 0 8 130 230 125;-b 0 1f2023 0 0 133 136 236 7"),
    ("Street", "fence", "Fence", "b 5 c9c4b6 0 0 20 6 400 10;b 5 c9c4b6 0 0 80 6 400 10;b 5 ddd8cb 0 -150 0 9 60 115;b 5 ddd8cb 0 -50 0 9 60 115;b 5 ddd8cb 0 50 0 9 60 115;b 5 ddd8cb 0 150 0 9 60 115"),
    ("Street", "mailbox", "Mailbox", "b 5 7a5632 0 0 0 10 10 100;b 0 * 0 0 100 50 24 26"),
    ("Street", "sign", "Sign", "c 0 8b9096 0 0 0 5 230;-b 0 * 7 0 190 4 90 90;-b 1 f4f4f4 10 0 226 2 66 16"),
    ("Street", "tree", "Tree", "c 5 4f3a26 0 0 0 17 240;-c 5 4f3a26 30 20 170 7 110;-c 12 2c4424 0 0 205 95 30;-c 12 314b27 10 -8 232 150 45;-c 12 36522b -6 6 274 172 55;-c 12 3b582e 6 0 326 160 50;-c 12 406032 -4 -6 373 128 45;-c 12 456636 0 4 415 86 38;-c 12 4a6c3a 0 0 450 42 26;-c 12 33502a 120 60 262 70 70;-c 12 38562c -115 -70 290 74 72;-c 12 3c5b30 -50 115 318 68 66;-c 12 35522a 60 -118 250 66 64"),
    ("Street", "billboard", "Billboard", "c 0 4b5056 0 -200 0 14 420;c 0 4b5056 0 200 0 14 420;b 0 30343a 0 0 380 22 660 320;-b 10 * 13 0 395 4 630 290"),
    ("Furniture", "table", "Table", "b 5 8a5d35 0 0 70 90 160 7;b 5 6e4827 -38 -70 0 8 8 70;b 5 6e4827 38 -70 0 8 8 70;b 5 6e4827 -38 70 0 8 8 70;b 5 6e4827 38 70 0 8 8 70"),
    ("Furniture", "chair", "Chair", "b 5 8a5d35 0 0 40 46 46 6;b 5 8a5d35 -21 0 46 5 46 50;-b 5 6e4827 -19 -19 0 5 5 40;-b 5 6e4827 19 -19 0 5 5 40;-b 5 6e4827 -19 19 0 5 5 40;-b 5 6e4827 19 19 0 5 5 40"),
    ("Furniture", "sofa", "Sofa", "b 12 * 0 0 8 90 220 36;b 12 * -36 0 44 20 220 44;b 12 * 0 -100 44 90 20 20;b 12 * 0 100 44 90 20 20"),
    ("Furniture", "bed", "Bed", "b 5 6e4827 0 0 0 215 165 28;b 12 f0eee6 0 0 28 205 155 22;-b 12 * 28 0 50 150 160 5;-b 12 ffffff -78 0 50 42 110 12;b 5 6e4827 -106 0 0 8 165 105"),
    ("Furniture", "desk", "Desk", "b 5 5b3a22 0 0 70 80 180 7;b 5 4a2f1b 0 -80 0 74 10 70;b 5 4a2f1b 0 80 0 74 10 70;-b 0 1a1c20 -10 0 77 14 30 6;-b 0 1a1c20 -12 0 92 5 70 42;-b 10 3a86c8 -15 0 95 2 64 36"),
    ("Furniture", "counter", "Counter", "b 5 * 0 0 0 60 260 95;b 6 e6e2da 0 0 95 70 268 6;-b 0 23262b 0 70 101 36 40 24"),
    ("Furniture", "shelf", "Shelf", "b 0 d6d8da 0 0 0 50 240 12;b 0 d6d8da -22 0 0 5 240 200;-b 11 ffffff 0 0 12 40 232 38;-b 0 d6d8da 0 0 62 48 240 4;-b 11 ffffff 0 0 66 40 232 36;-b 0 d6d8da 0 0 116 48 240 4;-b 11 ffffff 0 0 120 40 232 36;-b 0 d6d8da 0 0 170 48 240 4"),
    ("Furniture", "bookcase", "Bookcase", "b 5 4c3019 -20 0 0 6 200 230;b 5 4c3019 0 -98 0 40 6 230;b 5 4c3019 0 98 0 40 6 230;b 11 b08860 0 0 6 30 190 218"),
    ("Furniture", "fridge", "Fridge", "b 0 dfe3e6 0 0 0 75 80 190;-b 0 8b9096 40 28 70 4 4 90"),
    ("Furniture", "cooler", "Glass Fridge", "b 0 e8eaec -5 0 0 70 200 205;-b 11 ffffff 25 0 20 12 184 160;-b 9 bfe4ff 34 0 18 2 190 165"),
    ("Furniture", "tv", "Television", "b 5 2c2320 0 0 0 45 180 45;-b 0 101114 0 0 52 7 170 98;-b 10 4a90d8 4 0 56 2 160 90"),
    ("Furniture", "plant", "Plant", "c 1 9a5230 0 0 0 20 36;-c 12 2f5a2a 0 0 36 32 34;-c 12 3a6c34 0 0 70 22 36"),
    ("Furniture", "rug", "Rug", "-b 12 * 0 0 4 260 360 2;-b 12 e9dcc0 0 0 5 220 320 2"),
    ("Furniture", "stool", "Stool", "c 0 a8adb2 0 0 0 4 70;-c 0 a8adb2 0 0 0 18 3;-c 12 * 0 0 68 20 10"),
    ("Headquarters", "computer", "Giant Computer", "b 0 1b1f26 -40 0 0 50 620 320;-b 10 2f8fe0 -12 0 130 4 300 170;-b 10 1c5f9c -12 -228 140 4 130 70;-b 10 27b08a -12 -228 222 4 130 70;-b 10 1c5f9c -12 228 140 4 130 70;-b 10 c8742a -12 228 222 4 130 70;b 0 2a3038 30 0 0 70 420 88;-b 10 2a4f78 34 0 88 50 380 2"),
    ("Headquarters", "holo", "Hologram Table", "c 0 20252c 0 0 0 110 85;-c 10 2a9fe8 0 0 85 92 3;-b 10 58c8ff 0 0 120 60 60 40;-b 10 58c8ff 10 0 160 30 30 50"),
    ("Headquarters", "server", "Server Rack", "b 0 15181d 0 0 0 90 80 210;-b 10 20c070 46 0 30 2 60 4;-b 10 20c070 46 0 70 2 60 4;-b 10 2f8fe0 46 0 110 2 60 4;-b 10 e04030 46 0 150 2 60 4"),
    ("Headquarters", "trophy", "Trophy Case", "b 5 2b2018 0 0 0 90 90 70;-b 9 c8e8ff 0 0 70 84 84 120;-c 0 d8a828 0 0 70 14 12;-c 0 e8b838 0 0 82 22 40;b 0 2a2d32 0 0 190 90 90 8"),
    ("Headquarters", "podium", "Podium", "b 5 * 0 0 0 50 70 110;-b 5 3a2717 4 0 110 62 80 6"),
    ("Headquarters", "bag", "Punching Bag", "c 0 30343a -70 0 0 7 270;-b 0 30343a -35 0 262 80 8 8;-c 12 a82418 0 0 90 24 120;-c 0 30343a 0 0 210 3 54"),
    ("Headquarters", "rack", "Gear Rack", "b 0 22262c -12 0 0 10 260 220;-b 0 * 0 -80 60 14 50 110;-b 0 * 0 0 60 14 50 110;-b 0 * 0 80 60 14 50 110;-b 10 9fd8ff -4 0 205 8 250 6"),
    ("Headquarters", "jail", "Cell", "b 1 70747a -120 0 0 15 260 280;b 1 70747a 0 -130 0 250 12 280;b 1 70747a 0 130 0 250 12 280;-b 1 5b5f64 0 0 270 250 260 12;-b 10 48b0ff 118 0 0 2 248 270"),
    ("Headquarters", "medbed", "Medical Bed", "b 0 e4e8ea 0 0 0 200 80 60;-b 12 9fd0c8 0 0 60 196 76 10;-b 0 c8ccd0 -90 70 0 20 20 150;-b 10 28c060 -80 70 110 2 40 30"),
    ("Building Blocks", "wall", "Wall", "b 1 * 0 0 0 20 400 300"),
    ("Building Blocks", "wall-brick", "Brick Wall", "b 2 8c4a38 0 0 0 25 400 300"),
    ("Building Blocks", "wall-window", "Window Wall", "b 1 * 0 0 0 20 400 90;b 9 b8d8f0 0 0 90 8 400 150;b 1 * 0 0 240 20 400 60"),
    ("Building Blocks", "wall-door", "Wall with a Door", "b 1 * 0 -135 0 20 130 300;b 1 * 0 135 0 20 130 300;-b 1 * 0 0 235 20 140 65"),
    ("Building Blocks", "floor", "Floor", "-b 5 a87848 0 0 0 400 400 6"),
    ("Building Blocks", "floor-tile", "Tile Floor", "-b 6 d8dcde 0 0 0 400 400 6"),
    ("Building Blocks", "roof", "Roof", "-w 4 5a3a30 0 0 300 440 440 170"),
    ("Building Blocks", "pillar", "Pillar", "c 1 * 0 0 0 30 300;-b 1 * 0 0 0 76 76 14;-b 1 * 0 0 288 76 76 14"),
    ("Building Blocks", "ramp", "Ramp", "-r 1 * 0 0 0 400 300 150"),
    ("Building Blocks", "glass", "Glass Wall", "b 9 b8d8f0 0 0 0 8 400 300"),
    ("Party", "speaker", "Speaker", "b 0 15161a 0 0 0 70 80 190;-b 12 2a2c31 36 0 20 3 66 66;-b 12 2a2c31 36 0 100 3 66 66;-b 10 * 37 0 176 2 66 6"),
    ("Party", "dance", "Dance Floor", "-b 10 * -100 -100 2 196 196 5;-b 10 e040c0 100 -100 2 196 196 5;-b 10 30b0f0 -100 100 2 196 196 5;-b 10 f0c030 100 100 2 196 196 5"),
    ("Party", "stage", "Stage", "b 5 3b2a20 0 0 0 400 800 70;-b 10 * 202 0 50 3 790 10"),
    ("Party", "light", "Stage Light", "c 0 202328 0 0 0 5 300;-b 0 202328 0 0 295 10 160 8;-b 10 ff4040 8 -60 270 24 26 26;-b 10 40ff60 8 0 270 24 26 26;-b 10 4080ff 8 60 270 24 26 26"),
    ("Party", "neon", "Neon Sign", "b 0 15161a 0 0 120 8 260 90;-b 10 * 6 0 132 4 236 8;-b 10 * 6 0 190 4 236 8;-b 10 * 6 -114 140 4 8 52;-b 10 * 6 114 140 4 8 52;-b 10 ffffff 6 0 160 4 150 12"),
    ("Party", "jukebox", "Jukebox", "b 5 5a2a18 0 0 0 70 100 150;-b 10 * 36 0 70 2 84 64;-b 10 ffb040 36 -44 10 3 6 56;-b 10 ffb040 36 44 10 3 6 56"),
    ("Vehicles", "car-bat", "Batmobile", "b 0 0b0c0f 0 0 30 560 150 42;b 0 0d0e12 60 0 30 400 210 34;-b 0 08090b 235 0 34 150 190 22;-w 0 0b0c0f -20 0 72 270 130 46;-b 9 1a2a3a 42 0 74 100 104 26;-b 0 0b0c0f -205 -92 60 190 8 90;-b 0 0b0c0f -205 92 60 190 8 90;-b 0 08090b -262 -92 140 80 6 46;-b 0 08090b -262 92 140 80 6 46;-c 0 202226 -282 0 44 1 1;-b 10 ff7a20 -284 0 42 6 52 34;-b 10 bfe0ff 311 -66 42 3 40 6;-b 10 bfe0ff 311 66 42 3 40 6;-b 10 ff2010 -282 -66 52 3 34 6;-b 10 ff2010 -282 66 52 3 34 6;@wheel-big 185 -100 0 0;@wheel-big 185 100 0 0;@wheel-big -175 -100 0 0;@wheel-big -175 100 0 0"),
    ("Vehicles", "car-sport", "Sports Car", "b 0 * 0 0 26 450 180 40;-b 0 * 0 0 60 440 176 10;-w 9 1a2430 -25 0 70 210 150 50;-b 0 * -30 0 108 90 60 8;-b 0 15161a -205 0 88 30 170 5;-b 10 fff4d8 226 -66 48 3 34 9;-b 10 fff4d8 226 66 48 3 34 9;-b 10 ff2010 -226 -62 52 3 42 8;-b 10 ff2010 -226 62 52 3 42 8;@wheel 142 -84 0 0;@wheel 142 84 0 0;@wheel -142 -84 0 0;@wheel -142 84 0 0"),
    ("Vehicles", "car-police", "Police Car", "b 0 14161a 0 0 28 480 184 52;b 0 f0f2f4 -20 0 30 200 188 50;b 9 1a2430 -25 0 80 230 158 46;-b 0 f0f2f4 -25 0 126 190 150 6;-b 10 ff2018 -20 -38 132 24 60 12;-b 10 2050ff -20 38 132 24 60 12;-b 10 fff4d8 241 -68 54 3 34 14;-b 10 fff4d8 241 68 54 3 34 14;-b 10 ff2010 -241 -68 56 3 34 14;-b 10 ff2010 -241 68 56 3 34 14;@wheel 150 -84 0 0;@wheel 150 84 0 0;@wheel -150 -84 0 0;@wheel -150 84 0 0"),
    ("Vehicles", "car-van", "Van", "b 0 * -25 0 30 430 196 165;b 0 * 215 0 30 70 192 70;-b 9 1a2430 191 0 105 4 170 66;-b 9 1a2430 110 0 115 90 199 52;-b 10 fff4d8 251 -70 60 3 32 16;-b 10 fff4d8 251 70 60 3 32 16;-b 10 ff2010 -241 -80 70 3 20 30;-b 10 ff2010 -241 80 70 3 20 30;@wheel 160 -88 0 0;@wheel 160 88 0 0;@wheel -150 -88 0 0;@wheel -150 88 0 0"),
    ("Vehicles", "car-suv", "SUV", "b 0 15161a 0 0 30 480 200 70;-w 9 1a2430 -25 0 100 300 180 70"),
    ("Vehicles", "car-pickup", "Pickup Truck", "b 0 15161a 0 0 30 530 200 70;-w 9 1a2430 40 0 100 170 180 70"),
    ("Vehicles", "car-fire", "Fire Truck", "b 0 b01818 0 0 40 800 260 230"),
    ("Vehicles", "bike", "Motorcycle", "b 0 * 10 0 42 110 30 34;-b 12 15161a -35 0 74 70 30 10;-b 0 2a2d32 70 0 60 10 10 50;-b 0 2a2d32 62 0 106 8 76 6;-b 10 fff4d8 80 0 88 6 20 18;-b 10 ff2010 -72 0 76 3 20 8;@wheel 78 0 0 0;@wheel -72 0 0 0"),
    ("Houses", "house-a", "House", ""),
    ("Houses", "house-b", "Blue House", ""),
    ("Houses", "shop-grocery", "Grocery Store", ""),
    ("Houses", "shop-diner", "Diner", ""),
    ("Houses", "shop-garage", "Repair Shop", ""),
    ("Houses", "house-c", "Brick House", ""),
    ("Houses", "shop-clothes", "Clothes Store", ""),
    ("Houses", "shop-office", "Offices", ""),
    ("Houses", "shop-clinic", "Clinic", ""),
    ("Houses", "shop-base", "Headquarters", ""),
    ("Houses", "room-base", "Hideout", ""),
    // Not to pick.
    ("", "wheel", "", "-o 13 15161a 0 0 34 34 24 0"),
    ("", "wheel-big", "", "-o 13 101114 0 0 44 44 44 0"),
    ("", "door", "", "-b 0 2a2e34 -4 0 0 12 190 260;-b 9 9fd0f0 3 -42 8 3 80 225;-b 9 9fd0f0 3 42 8 3 80 225;-b 10 50c8ff 4 0 262 8 200 8"),
    ("", "marker", "", "-c 10 50e0ff 0 0 3 48 3;-c 10 50e0ff 0 0 190 10 12"),
    ("", "suburb", "", "-b 7 4a7a34 0 2200 1 7800 3000 7;-b 7 4a7a34 0 -2200 1 7800 3000 7;-b 1 a8a6a0 0 610 1 7800 220 12;-b 1 a8a6a0 0 -610 1 7800 220 12;-b 8 3c3e42 0 0 1 7800 1000 6;-b 1 e0c040 -3600 0 7 260 14 1;-b 1 e0c040 -3000 0 7 260 14 1;-b 1 e0c040 -2400 0 7 260 14 1;-b 1 e0c040 -1800 0 7 260 14 1;-b 1 e0c040 -1200 0 7 260 14 1;-b 1 e0c040 -600 0 7 260 14 1;-b 1 e0c040 0 0 7 260 14 1;-b 1 e0c040 600 0 7 260 14 1;-b 1 e0c040 1200 0 7 260 14 1;-b 1 e0c040 1800 0 7 260 14 1;-b 1 e0c040 2400 0 7 260 14 1;-b 1 e0c040 3000 0 7 260 14 1;-b 1 e0c040 3600 0 7 260 14 1;-b 1 b4b2ac -2600 -1190 1 260 960 9;-b 1 b4b2ac -400 -1240 1 260 1060 9;-b 1 b4b2ac 2000 -1190 1 260 960 9;-b 1 b4b2ac -2400 1130 1 260 840 9;-b 1 b4b2ac 0 1230 1 260 1040 9;-b 1 b4b2ac 2500 1130 1 260 840 9;@tree -3600 1050 10 0;@tree -1250 1050 10 0;@tree 1250 1050 10 0;@tree 3600 1050 10 0;@tree -3700 -1050 10 0;@tree -1500 -1050 10 0;@tree 750 -1050 10 0;@tree 3500 -1050 10 0;@lamp -2500 620 10 -90;@lamp 0 620 10 -90;@lamp 2500 620 10 -90;@lamp -2500 -620 10 90;@lamp 0 -620 10 90;@lamp 2500 -620 10 90;@mailbox -3100 -800 10 90;@mailbox -900 -800 10 90;@mailbox 1500 -800 10 90;@fence -1500 -1500 8 0;@fence -1500 -1900 8 0;@fence 850 -1500 8 0;@fence 850 -1900 8 0;@fence 850 -2300 8 0"),
    ("", "ring", "", "-c 10 ffd040 0 0 4 70 2"),
];

/// The colors of whatever has its own.
pub const INKS: [(&str, u32); 10] = [("Red", 0xb01818), ("Blue", 0x1c4fa8), ("Black", 0x16181c), ("White", 0xe8e8e4), ("Green", 0x1f7a3c), ("Yellow", 0xe0a818), ("Purple", 0x6a2aa0), ("Orange", 0xd0600f), ("Gray", 0x7a7f86), ("Pink", 0xe060a0)];

/// Kind, wall inside, outside (material and color), floor, size (front to back, side to side, high), what stands in it: `kind x y degrees`.
const ROOMS: &[(&str, u32, (f32, u32), (f32, u32), Vector, &str)] = &[
    ("house-a", 0xe6dcc6, (3., 0xd8cfae), (5., 0xa87848), [1000., 1300., 300.], "sofa -300 -250 0;tv 60 -250 180;rug -120 -250 0;bed -360 480 0;shelf 440 480 180;table -60 180 0;chair -160 180 0;chair 40 180 180;fridge -440 60 0;plant 420 -560 0;bookcase -460 -560 0"),
    ("house-b", 0xd4dfe6, (3., 0x6d8fa8), (5., 0x8a5d35), [1100., 1200., 300.], "sofa -400 -300 0;tv -60 -300 180;rug -220 -300 0;bed -400 420 0;desk 440 420 180;chair 340 420 0;table 0 120 0;chair -100 120 0;chair 100 120 180;fridge -490 80 0;plant -490 -540 0"),
    ("shop-grocery", 0xe8ece6, (2., 0x8c4a38), (6., 0xd8dcde), [1300., 1700., 340.], "counter 330 -560 0;shelf -300 -400 0;shelf -300 -120 0;shelf -300 160 0;shelf 20 -120 180;shelf 20 160 180;cooler -590 -500 0;cooler -590 -280 0;cooler -590 -60 0;cooler -590 160 0;cooler -590 380 0;crate 200 600 20;crate 90 640 0;shelf -300 560 0"),
    ("shop-diner", 0xf0e2cc, (2., 0xb8b0a4), (6., 0xc8b8a8), [1200., 1600., 340.], "counter -330 -260 0;counter -330 0 0;counter -330 260 0;stool -250 -300 0;stool -250 -180 0;stool -250 -60 0;stool -250 60 0;stool -250 180 0;stool -250 300 0;table 260 -560 0;sofa 130 -560 0;table 260 560 0;sofa 130 560 0;table -100 -640 90;jukebox -540 650 0;fridge -550 -300 0;cooler -540 300 0;neon -586 0 0"),
    ("shop-garage", 0xc4c8cc, (1., 0x8b9096), (8., 0x55585c), [1300., 1700., 380.], "car-sport -120 -480 0;car-van -120 480 0;barrel -560 -760 0;barrel -560 -680 0;rack -630 0 0;counter 380 -560 0;crate 420 700 0;crate -560 720 0;cone 300 200 0;shelf -610 350 0"),
    ("shop-clothes", 0xf0e8e4, (2., 0xc89a94), (5., 0xb89878), [1300., 1300., 340.], "counter -380 -350 0;rack -610 150 0;rack -610 450 0;rack 0 -620 90;rack 300 -620 90;rack 0 620 -90;rack 300 620 -90;sofa 0 0 0;rug 60 0 0;plant 580 -580 0"),
    ("shop-office", 0xd8d4cc, (1., 0xb4bcc4), (12., 0x3a4a68), [1400., 1400., 360.], "desk -420 0 0;chair -510 0 0;chair -300 -50 180;chair -300 50 180;sofa 0 -600 90;sofa 0 600 -90;table 0 -480 90;bookcase -670 -350 0;bookcase -670 350 0;plant -640 620 0;plant -640 -620 0;tv 560 460 180;trophy 560 -560 180;rug -300 0 0"),
    ("shop-clinic", 0xe4ecec, (1., 0xe4e8ea), (6., 0xd8e4e4), [1400., 1400., 340.], "medbed -450 -500 0;medbed -450 -250 0;medbed -450 250 0;medbed -450 500 0;counter 250 0 0;desk 0 -560 90;bench 560 -450 180;bench 560 450 180;cooler -640 0 0;plant 640 640 0"),
    ("shop-base", 0x30363e, (1., 0x3a4450), (8., 0x2a2d32), [1400., 1400., 420.], "computer -620 0 0;holo 0 0 0;car-bat 120 470 0;bag 100 -480 0;rack -300 -680 90;trophy -450 -560 0;trophy -450 560 0;server 560 -600 180;server 560 -500 180;medbed 300 -560 90"),
    ("house-c", 0xe6dcc6, (2., 0xa4604c), (5., 0xa87848), [1000., 1300., 300.], "sofa -300 -250 0;tv 60 -250 180;rug -120 -250 0;bed -360 480 0;shelf 440 480 180;table -60 180 0;chair -160 180 0;chair 40 180 180;fridge -440 60 0;plant 420 -560 0;bookcase -460 -560 0"),
    ("room-office", 0xd8d4cc, (9., 0x9fc0d8), (12., 0x3a4a68), [1400., 1400., 360.], "desk -420 0 0;chair -510 0 0;chair -300 -50 180;chair -300 50 180;sofa 0 -600 90;sofa 0 600 -90;table 0 -480 90;bookcase -670 -350 0;bookcase -670 350 0;plant -640 620 0;plant -640 -620 0;tv 560 460 180;trophy 560 -560 180;rug -300 0 0"),
    ("room-police", 0xc8d0d8, (1., 0x9aa4b0), (6., 0xa8b0b8), [1400., 1400., 340.], "counter 200 0 0;desk -200 -260 0;desk -200 200 0;chair -290 -260 0;chair -290 200 0;jail -530 -480 0;jail -530 480 0;bench 560 -450 180;rack -680 0 0;server -640 190 0;plant 640 620 0"),
    ("room-library", 0xe0d0b4, (2., 0xa08868), (5., 0x6e4827), [1400., 1400., 380.], "bookcase -300 -560 0;bookcase -300 -340 0;bookcase -300 340 0;bookcase -300 560 0;bookcase 0 -560 0;bookcase 0 -340 0;bookcase 0 340 0;bookcase 0 560 0;table 300 -450 0;chair 210 -450 0;chair 390 -450 180;table 300 450 0;chair 210 450 0;chair 390 450 180;desk -520 0 0;chair -610 0 0;rug 0 0 0"),
    ("room-club", 0x2a1838, (1., 0x201428), (12., 0x181420), [1400., 1400., 380.], "dance 0 0 0;stage -480 0 0;speaker -560 -520 0;speaker -560 520 0;light -360 -460 0;light -360 460 0;counter 200 -560 90;stool 200 -470 0;stool 80 -470 0;stool 320 -470 0;sofa 200 620 -90;table 200 500 90;neon -680 0 0;jukebox 560 600 180"),
    ("room-bank", 0xe4dcc8, (1., 0xc8bea4), (6., 0xd8cfb8), [1400., 1400., 380.], "counter -200 -420 0;counter -200 -150 0;counter -200 150 0;counter -200 420 0;pillar 200 -420 0;pillar 200 420 0;jail -560 0 0;desk -500 -520 0;sofa 400 620 -90;plant 640 -620 0;plant 640 620 0;rug 200 0 0"),
    ("room-lab", 0xdce4e8, (1., 0xb8c4cc), (6., 0xc8d4d8), [1400., 1400., 360.], "computer -620 0 0;holo 0 0 0;server -400 -620 90;server -280 -620 90;server -400 620 -90;server -280 620 -90;medbed 350 -520 90;medbed 350 520 90;desk 100 -560 90;trophy 560 -380 180"),
    ("room-hospital", 0xe4ecec, (1., 0xc8d4d4), (6., 0xd8e4e4), [1400., 1400., 340.], "medbed -450 -500 0;medbed -450 -250 0;medbed -450 250 0;medbed -450 500 0;counter 250 0 0;desk 0 -560 90;bench 560 -450 180;bench 560 450 180;cooler -640 0 0;plant 640 640 0"),
    ("room-clothes", 0xf0e8e4, (1., 0xd8c8c0), (5., 0xb89878), [1300., 1300., 340.], "counter -380 -350 0;rack -610 150 0;rack -610 450 0;rack 0 -620 90;rack 300 -620 90;rack 0 620 -90;rack 300 620 -90;sofa 0 0 0;rug 60 0 0;plant 580 -580 0"),
    ("room-grocery", 0xe8ece6, (1., 0x9aa890), (6., 0xd8dcde), [1300., 1400., 340.], "counter 330 -450 0;shelf -300 -400 0;shelf -300 -120 0;shelf -300 160 0;shelf 20 -120 180;shelf 20 160 180;cooler -590 -500 0;cooler -590 -280 0;cooler -590 -60 0;cooler -590 160 0;cooler -590 380 0;crate 300 560 20"),
    ("room-diner", 0xf0e2cc, (1., 0xb8a898), (6., 0xc8b8a8), [1300., 1400., 340.], "counter -350 -260 0;counter -350 0 0;counter -350 260 0;stool -270 -240 0;stool -270 -80 0;stool -270 80 0;stool -270 240 0;table 260 -500 0;sofa 130 -500 0;table 260 500 0;sofa 130 500 0;jukebox -590 560 0;fridge -590 -250 0;neon -634 0 0"),
    ("room-garage", 0xc4c8cc, (1., 0x8b9096), (8., 0x55585c), [1400., 1400., 380.], "car-sport -120 -420 0;bike -120 250 0;barrel -560 -620 0;barrel -560 -540 0;rack -680 0 0;counter 380 480 0;crate -560 600 0;cone 200 200 0;shelf -660 350 0"),
    ("room-base", 0x30363e, (1., 0x3a4048), (8., 0x2a2d32), [1400., 1400., 420.], "computer -620 0 0;holo 0 0 0;car-bat 120 470 0;bag 100 -480 0;rack -300 -680 90;trophy -450 -560 0;trophy -450 560 0;server 560 -600 180;server 560 -500 180;medbed 300 -560 90"),
];

#[derive(Clone, Copy)]
struct Face {
    at: [Vector; 4],
    uv: [[f32; 2]; 4],
    looks: Vector,
    /// How each corner looks, of what is round.
    bends: Option<[Vector; 4]>,
    what: f32,
    ink: Vector,
    /// Lit by the lamps of a room; and seen only from outside of it.
    indoors: bool,
    shell: bool,
}

#[derive(Default)]
struct Model {
    faces: Vec<Face>,
    /// What one can't walk through: middle and half its size on the ground, how it is turned, from where up to where.
    solid: Vec<([f32; 2], [f32; 2], f32, [f32; 2])>,
    reach: f32,
    /// Half the room in it, and how high that is.
    room: Option<Vector>,
}

fn ink_of(hex: u32) -> Vector {
    // The picture is as the eye sees it: only a little deeper, for the light comes on top.
    [16, 8, 0].map(|by| ((hex >> by & 255) as f32 / 255.).powf(1.15))
}

fn turned(v: Vector, (s, c): (f32, f32)) -> Vector {
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c, v[2]]
}

impl Model {
    fn quad(&mut self, at: [Vector; 4], looks: Vector, what: f32, ink: Vector) {
        let far = |a: Vector, b: Vector| (0..3).map(|n| (a[n] - b[n]).powi(2)).sum::<f32>().sqrt();
        let (wide, high) = (far(at[0], at[1]), far(at[1], at[2]));
        self.faces.push(Face { at, uv: [[0., 0.], [wide, 0.], [wide, high], [0., high]], looks, what, ink, bends: None, indoors: false, shell: false });
    }

    fn block(&mut self, at: Vector, size: Vector, what: f32, ink: Vector) {
        let (a, b) = ([at[0] - size[0] / 2., at[1] - size[1] / 2., at[2]], [at[0] + size[0] / 2., at[1] + size[1] / 2., at[2] + size[2]]);
        self.quad([[b[0], a[1], a[2]], [b[0], b[1], a[2]], [b[0], b[1], b[2]], [b[0], a[1], b[2]]], [1., 0., 0.], what, ink);
        self.quad([[a[0], b[1], a[2]], [a[0], a[1], a[2]], [a[0], a[1], b[2]], [a[0], b[1], b[2]]], [-1., 0., 0.], what, ink);
        self.quad([[b[0], b[1], a[2]], [a[0], b[1], a[2]], [a[0], b[1], b[2]], [b[0], b[1], b[2]]], [0., 1., 0.], what, ink);
        self.quad([[a[0], a[1], a[2]], [b[0], a[1], a[2]], [b[0], a[1], b[2]], [a[0], a[1], b[2]]], [0., -1., 0.], what, ink);
        self.quad([[a[0], a[1], b[2]], [b[0], a[1], b[2]], [b[0], b[1], b[2]], [a[0], b[1], b[2]]], [0., 0., 1.], what, ink);
        self.quad([[a[0], b[1], a[2]], [b[0], b[1], a[2]], [b[0], a[1], a[2]], [a[0], a[1], a[2]]], [0., 0., -1.], what, ink);
    }

    fn round(&mut self, at: Vector, round: f32, high: f32, what: f32, ink: Vector, lies: bool) {
        const SIDES: usize = 14;
        let rim = |n: usize, up: f32| { let (s, c) = (n as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos(); if lies { [at[0] + c * round, at[1] + up, at[2] + s * round] } else { [at[0] + c * round, at[1] + s * round, at[2] + up] } };
        let (low, top) = if lies { (-high / 2., high / 2.) } else { (0., high) };
        for n in 0..SIDES {
            let (s, c) = ((n as f32 + 0.5) / SIDES as f32 * std::f32::consts::TAU).sin_cos();
            self.quad([rim(n, low), rim(n + 1, low), rim(n + 1, top), rim(n, top)], if lies { [c, 0., s] } else { [c, s, 0.] }, if lies { 1. } else { what }, ink);
        }
        for (up, sign) in [(top, 1.), (low, -1.)] {
            for n in (0..SIDES).step_by(2) {
                let middle = if lies { [at[0], at[1] + up, at[2]] } else { [at[0], at[1], at[2] + up] };
                self.quad([middle, rim(n, up), rim(n + 1, up), rim(n + 2, up)], if lies { [0., sign, 0.] } else { [0., 0., sign] }, what, ink);
                if lies {
                    // How far from its middle: tire or rim.
                    self.faces.last_mut().unwrap().uv = [[0., 0.], [1., 0.], [1., 1.], [1., 0.]].map(|uv: [f32; 2]| [uv[0].max(uv[1]), 0.]);
                }
            }
        }
    }

    fn takes(&mut self, other: &Model, at: Vector, turn: f32, indoors: bool) {
        let way = turn.sin_cos();
        let to = |v: Vector| { let v = turned(v, way); [v[0] + at[0], v[1] + at[1], v[2] + at[2]] };
        self.faces.extend(other.faces.iter().map(|face| Face { at: face.at.map(to), looks: turned(face.looks, way), bends: face.bends.map(|bends| bends.map(|bend| turned(bend, way))), indoors: indoors || face.indoors, ..*face }));
        self.solid.extend(other.solid.iter().map(|(mid, half, yaw, up)| { let mid = to([mid[0], mid[1], 0.]); ([mid[0], mid[1]], *half, yaw + turn, [up[0] + at[2], up[1] + at[2]]) }));
    }

    fn reads(&mut self, text: &str, own: Vector) {
        for piece in text.split(';').filter(|piece| !piece.is_empty()) {
            let words: Vec<&str> = piece.split(' ').collect();
            let number = |n: usize| words.get(n).and_then(|word| word.parse::<f32>().ok()).unwrap_or(0.);
            if let Some(kind) = words[0].strip_prefix('@') {
                let other = made(kind, 0);
                self.takes(&other, [number(1), number(2), number(3)], number(4).to_radians(), false);
                continue;
            }
            let (sort, walks) = (words[0].trim_start_matches('-'), words[0].starts_with('-'));
            let ink = u32::from_str_radix(words[2], 16).map_or(own, ink_of);
            let (at, size, what) = ([number(3), number(4), number(5)], [number(6), number(7), number(8)], number(1));
            let (a, b, top) = ([at[0] - size[0] / 2., at[1] - size[1] / 2.], [at[0] + size[0] / 2., at[1] + size[1] / 2.], at[2] + size[2]);
            match sort {
                "b" => self.block(at, size, what, ink),
                "c" | "o" => self.round(at, size[0], size[1], what, ink, sort == "o"),
                "w" => {
                    let (long, steep) = (size[1].hypot(2. * size[2]), size[2] / (size[1] / 2.));
                    for side in [1f32, -1.] {
                        let edge = at[1] + side * size[1] / 2.;
                        self.quad([[a[0], edge, at[2]], [b[0], edge, at[2]], [b[0], at[1], top], [a[0], at[1], top]], [0., side * 2. * size[2] / long, size[1] / long], what, ink);
                        let x = if side > 0. { b[0] } else { a[0] };
                        self.quad([[x, a[1], at[2]], [x, b[1], at[2]], [x, at[1], top], [x, at[1], top]], [side, 0., 0.], if what == 4. { 3. } else { what }, ink);
                    }
                    let _ = steep;
                }
                _ => {
                    let long = size[0].hypot(size[2]);
                    self.quad([[a[0], a[1], at[2]], [b[0], a[1], top], [b[0], b[1], top], [a[0], b[1], at[2]]], [-size[2] / long, 0., size[0] / long], what, ink);
                    self.quad([[b[0], a[1], at[2]], [b[0], b[1], at[2]], [b[0], b[1], top], [b[0], a[1], top]], [1., 0., 0.], what, ink);
                    for side in [1f32, -1.] {
                        let y = at[1] + side * size[1] / 2.;
                        self.quad([[a[0], y, at[2]], [b[0], y, at[2]], [b[0], y, top], [b[0], y, top]], [0., side, 0.], what, ink);
                    }
                }
            }
            if !walks && matches!(sort, "b" | "c") {
                let (half, high) = if sort == "c" { ([size[0]; 2], size[1]) } else { ([size[0] / 2., size[1] / 2.], size[2]) };
                self.solid.push(([at[0], at[1]], half, 0., [at[2], at[2] + high]));
            }
        }
    }

    /// Walls one sees through from outside once the hero is in it, a door at the front, and everything in it.
    fn house(&mut self, (kind, inner, outer, floor, [deep, wide, high], holds): &(&str, u32, (f32, u32), (f32, u32), Vector, &str)) {
        let (x, y, h) = (deep / 2., wide / 2., *high);
        let roofed = !kind.starts_with("room-");
        const DOOR: f32 = 75.;
        const TOP: f32 = 245.;
        let first = self.faces.len();
        let (ink, up) = (ink_of(*inner), 4.);
        self.quad([[-x, -y, up], [x, -y, up], [x, y, up], [-x, y, up]], [0., 0., 1.], floor.0, ink_of(floor.1));
        self.quad([[-x, -y, h], [x, -y, h], [x, y, h], [-x, y, h]], [0., 0., -1.], 1., [0.72; 3]);
        self.quad([[-x, -y, up], [-x, y, up], [-x, y, h], [-x, -y, h]], [1., 0., 0.], 1., ink);
        for side in [1f32, -1.] {
            self.quad([[-x, side * y, up], [x, side * y, up], [x, side * y, h], [-x, side * y, h]], [0., -side, 0.], 1., ink);
            self.quad([[x, side * DOOR, up], [x, side * y, up], [x, side * y, h], [x, side * DOOR, h]], [-1., 0., 0.], 1., ink);
        }
        self.quad([[x, -DOOR, TOP], [x, DOOR, TOP], [x, DOOR, h], [x, -DOOR, h]], [-1., 0., 0.], 1., ink);
        // Windows at the front, from both sides, and lamps under the ceiling.
        let glass = ink_of(0xb8d8f0);
        for side in [1f32, -1.] {
            let (a, b) = (side * (DOOR + 80.), side * (y - 90.));
            self.quad([[x - 2., a, 95.], [x - 2., b, 95.], [x - 2., b, 225.], [x - 2., a, 225.]], [-1., 0., 0.], 9., glass);
            for along in [-0.5f32, 0.5] {
                self.block([along * x, side * y * 0.5, h - 9.], [150., 40., 7.], 10., ink_of(0xfff4e0));
            }
        }
        if !roofed {
            self.block([x - 3., 0., up], [6., 2. * DOOR, TOP], 0., ink_of(0x2a2e34));
            self.block([x - 8., 0., TOP + 6.], [4., 2. * DOOR, 10.], 10., ink_of(0x50c8ff));
        }
        for face in &mut self.faces[first..] {
            face.indoors = true;
        }
        for piece in holds.split(';') {
            let words: Vec<&str> = piece.split(' ').collect();
            let number = |n: usize| words[n].parse::<f32>().unwrap_or(0.);
            let other = made(words[0], (words[1].len() + 3 * words[2].len()) as u8 % 7);
            self.takes(&other, [number(1), number(2), up], number(3).to_radians(), true);
        }
        let first = self.faces.len();
        let (ink, thick) = (ink_of(outer.1), 16.);
        self.block([-x - thick / 2., 0., 0.], [thick, wide + 2. * thick, h + 20.], outer.0, ink);
        for side in [1f32, -1.] {
            self.block([0., side * (y + thick / 2.), 0.], [*deep, thick, h + 20.], outer.0, ink);
            self.block([x + thick / 2., side * (y + thick + DOOR) / 2., 0.], [thick, y + thick - DOOR, h + 20.], outer.0, ink);
            let (a, b) = (side * (DOOR + 80.), side * (y - 90.));
            self.quad([[x + thick + 2., a, 95.], [x + thick + 2., b, 95.], [x + thick + 2., b, 225.], [x + thick + 2., a, 225.]], [1., 0., 0.], 9., glass);
        }
        self.block([x + thick / 2., 0., TOP], [thick, 2. * DOOR, h + 20. - TOP], outer.0, ink);
        if kind.starts_with("house") {
            self.reads(&format!("-w 4 5a3a30 0 0 {} {} {} 260", h + 18., deep + 130., wide + 130.), [0.; 3]);
        } else {
            self.block([0., 0., h + 8.], [deep + 40., wide + 40., 14.], 1., ink_of(0x4a4d52));
        }
        if kind.starts_with("shop") {
            self.block([x + 30., 0., h - 40.], [20., wide * 0.6, 75.], 10., ink_of(match *kind { "shop-grocery" => 0x2fa850, "shop-diner" => 0xe03a50, _ => 0x2f78d8 }));
            self.block([x + 80., 0., 262.], [130., wide * 0.9, 8.], 12., ink_of(0xb02828));
        }
        for face in &mut self.faces[first..] {
            face.shell = true;
        }
        let wall = |at: [f32; 2], half: [f32; 2]| (at, half, 0., [0., h + 20.]);
        self.solid.extend([wall([-x - thick / 2., 0.], [thick / 2., y + thick]), wall([0., y + thick / 2.], [x, thick / 2.]), wall([0., -y - thick / 2.], [x, thick / 2.])]);
        self.solid.extend([1f32, -1.].map(|side| wall([x + thick / 2., side * (y + thick + DOOR) / 2.], [thick / 2., (y + thick - DOOR) / 2.])));
        if !roofed {
            self.solid.push(wall([x + thick / 2., 0.], [thick / 2., DOOR]));
        }
        self.room = Some([x, y, h]);
    }
}

/// DCUO's own car (`tools/vehicles.py` makes them out of the game on this PC), with the color of each triangle. None: there are none here.
fn real(kind: &str, ink: Option<Vector>) -> Option<Vec<Face>> {
    static CARS: [std::sync::OnceLock<Option<Vec<u8>>>; 2] = [std::sync::OnceLock::new(), std::sync::OnceLock::new()];
    // The crew's own Batmobile comes before the game's.
    let file = |n: usize| CARS[n].get_or_init(|| {
        let content = std::env::var_os("DCUO_CONTENT").map(std::path::PathBuf::from).or_else(|| Some(std::path::PathBuf::from(std::env::var_os("APPDATA")?).join("dcuo-rebirth").join("content")))?;
        std::fs::read(content.join("VFX").join(["BATCAR.BIN", "CARS.BIN"][n])).ok()
    });
    (0..2).find_map(|n| read_car(file(n).as_ref()?, kind, ink))
}

fn read_car(mut file: &[u8], kind: &str, ink: Option<Vector>) -> Option<Vec<Face>> {
    loop {
        let (name, many) = (file.get(..16)?, u32::from_le_bytes(file.get(16..20)?.try_into().ok()?) as usize);
        let body = file.get(20..20 + many.checked_mul(40)?)?;
        file = &file[20 + 40 * many..];
        if name.split(|byte| *byte == 0).next() != Some(kind.as_bytes()) {
            continue;
        }
        let mut faces: Vec<Face> = body.chunks_exact(40).map(|one| {
            let number = |n: usize| f32::from_le_bytes([one[4 * n], one[4 * n + 1], one[4 * n + 2], one[4 * n + 3]]);
            let [a, b, c]: [Vector; 3] = std::array::from_fn(|n| std::array::from_fn(|k| number(3 * n + k)));
            let (u, v): (Vector, Vector) = (std::array::from_fn(|n| b[n] - a[n]), std::array::from_fn(|n| c[n] - a[n]));
            let looks = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            let own: Vector = std::array::from_fn(|n| (f32::from(one[36 + n]) / 255.).powf(1.15) * 0.85);
            Face { at: [a, b, c, c], uv: [[0.; 2]; 4], looks, what: 0., ink: ink.map_or(own, |ink| std::array::from_fn(|n| ink[n] * own[n] * 2.2)), bends: None, indoors: false, shell: false }
        }).collect();
        // Which side of them is outside: that of most of them.
        let out: f32 = faces.iter().map(|face| dot(face.looks, [face.at[0][0], face.at[0][1], face.at[0][2] - 80.])).sum();
        for face in &mut faces {
            let long = dot(face.looks, face.looks).sqrt().max(1e-6) * out.signum();
            face.looks = face.looks.map(|part| part / long);
        }
        // Corners at the same place look the same way, where the edge isn't sharp.
        let place = |at: Vector| at.map(|part| (part * 4.).round() as i32);
        let mut around: HashMap<[i32; 3], Vec<Vector>> = HashMap::new();
        faces.iter().for_each(|face| face.at[..3].iter().for_each(|at| around.entry(place(*at)).or_default().push(face.looks)));
        for face in &mut faces {
            face.bends = Some(face.at.map(|at| {
                let sum = around[&place(at)].iter().filter(|other| dot(**other, face.looks) > 0.55).fold([0f32; 3], |sum, other| std::array::from_fn(|n| sum[n] + other[n]));
                let long = dot(sum, sum).sqrt();
                if long < 0.01 { face.looks } else { sum.map(|part| part / long) }
            }));
        }
        return Some(faces);
    }
}

fn make(kind: &str, ink: u8) -> Model {
    let mut model = Model::default();
    if let Some(room) = ROOMS.iter().find(|room| room.0 == kind) {
        model.house(room);
    } else if let Some(text) = kind.strip_prefix('=') {
        // The server's list says itself how it is made: streets, signs, walls.
        model.reads(text, [0.; 3]);
    } else if let Some(one) = KINDS.iter().find(|one| one.1 == kind) {
        model.reads(one.3, ink_of(INKS[ink as usize % INKS.len()].1));
    } else {
        // Somebody with a newer build has it.
        model.reads("b 5 9a7443 0 0 0 100 100 100", [0.; 3]);
    }
    if let Some(faces) = real(kind, (kind == "car-sport").then(|| ink_of(INKS[ink as usize % INKS.len()].1))) {
        model.faces = faces;
    }
    model.reach = model.faces.iter().flat_map(|face| face.at).map(|at| at.iter().map(|part| part * part).sum::<f32>().sqrt()).fold(1., f32::max);
    model
}

fn made(kind: &str, ink: u8) -> Arc<Model> {
    static MODELS: Mutex<Option<HashMap<(String, u8), Arc<Model>>>> = Mutex::new(None);
    let key = (kind.to_owned(), ink);
    if let Some(model) = MODELS.lock().ok().and_then(|models| models.as_ref()?.get(&key).cloned()) {
        return model;
    }
    let model = Arc::new(make(kind, ink));
    if let Ok(mut models) = MODELS.lock() {
        models.get_or_insert_default().insert(key, model.clone());
    }
    model
}

#[derive(Clone, Debug)]
struct Thing {
    who: u64,
    id: u64,
    kind: String,
    ink: u8,
    at: Vector,
    yaw: f32,
    size: f32,
}

/// Where one can go in: its name, and where its door and the place behind that are. None: one walks in.
#[derive(Clone, Debug)]
struct Venue {
    name: String,
    door: Option<(Vector, f32)>,
    at: Vector,
    yaw: f32,
    /// A sign that takes one somewhere: what it says, and where that is.
    goes: Option<(String, Vector, f32)>,
}

#[derive(Clone, Debug)]
struct Person {
    id: i64,
    at: Vector,
    stays: bool,
}

/// What is being put somewhere: a new thing, one that stood somewhere, or somebody.
#[derive(Clone, Debug)]
struct Carries {
    kind: String,
    ink: u8,
    yaw: f32,
    size: f32,
    from: Option<(u64, u64)>,
    person: Option<i64>,
}

#[derive(Clone, Debug)]
struct Ride {
    kind: String,
    ink: u8,
    at: Vector,
    yaw: f32,
    speed: f32,
    steer: f32,
    falls: f32,
    pitch: f32,
}

#[derive(Default)]
struct All {
    version: String,
    things: Vec<Thing>,
    venues: Vec<Venue>,
    people: Vec<Person>,
    rides: Vec<(u64, String, u8, [f32; 4])>,
    edits: bool,
    carries: Option<Carries>,
    /// Where the hero looks, and what is nearest to that: a thing, or somebody.
    spot: Option<Vector>,
    picked: Option<usize>,
    meets: Option<i64>,
    ride: Option<Ride>,
    /// With whom the hero rides along, and since when nothing was heard of that car.
    with: Option<(u64, Option<u64>)>,
    /// Whether the own body is hidden, and those of the others that are: who, its number and where it is.
    hidden: bool,
    /// Where the hero waits while the free camera goes around.
    holds: Option<Vector>,
    gone: Vec<(u64, (usize, usize))>,
    looked: u64,
    /// What the button does here, and what it was pressed for.
    offers: Option<(String, Does)>,
    wants: Option<Does>,
    /// The hero goes there at the next moment.
    goes: Option<(Vector, f32)>,
    out: Vec<Value>,
    told: u64,
}

#[derive(Clone, Debug)]
enum Does {
    Goes(Vector, f32),
    Rides(Thing),
    With(u64),
    /// A new one right before the hero.
    Brings(String, u8),
    GetsOut,
}

static ALL: Mutex<Option<All>> = Mutex::new(None);
static RIDES: AtomicBool = AtomicBool::new(false);
static EDITS: AtomicBool = AtomicBool::new(false);

fn with<T>(work: impl FnOnce(&mut All) -> T) -> Option<T> {
    ALL.lock().ok().map(|mut all| work(all.get_or_insert_default()))
}

fn cm(at: &Value) -> Option<Vector> {
    let at: Vec<f32> = at.as_array()?.iter().take(3).filter_map(Value::as_f64).map(|part| part as f32 * 100.).collect();
    at.try_into().ok()
}

fn meters(at: Vector) -> Vector {
    at.map(|part| part / 100.)
}

/// What the server says: all that stands here (only if that is new), who rides what, and who is here to be put somewhere.
pub fn told(state: &Value) {
    with(|all| {
        if let Some(scene) = state.get("scene") {
            all.version = scene["version"].as_str().unwrap_or_default().to_owned();
            all.things = scene["things"].as_array().into_iter().flatten().filter_map(|one| {
                let thing = &one[1];
                Some(Thing { who: one[0].as_u64()?, id: thing["id"].as_u64()?, kind: thing["kind"].as_str()?.to_owned(), ink: thing["ink"].as_u64().unwrap_or(0) as u8, at: cm(&thing["at"])?, yaw: thing["yaw"].as_f64()? as f32, size: thing["size"].as_f64()? as f32 })
            }).collect();
            all.venues.clear();
            crate::land::knows(scene["venues"].as_array().into_iter().flatten().flat_map(|venue| {
                let high = (venue["at"][2].as_f64().unwrap_or(0.) + venue["feet"].as_f64().unwrap_or(0.)) as f32 * 100.;
                venue["land"].as_array().into_iter().flatten().filter_map(move |piece| Some((serde_json::from_value::<[f32; 4]>(piece.clone()).ok()?.map(|part| part * 100.), high)))
            }).collect());
            for venue in scene["venues"].as_array().into_iter().flatten() {
                let turn = |at: &Value| at[3].as_f64().unwrap_or(0.).to_radians() as f32;
                let (Some(at), Some(name), Some(kind)) = (cm(&venue["at"]), venue["name"].as_str(), venue["kind"].as_str()) else { continue };
                let (door, yaw) = (cm(&venue["door"]).map(|door| (door, turn(&venue["door"]))), turn(&venue["at"]));
                // `id` 0: it belongs to nobody, and nobody can take it away.
                let mut puts = |kind: &str, at: Vector, yaw: f32| all.things.push(Thing { who: 0, id: 0, kind: kind.to_owned(), ink: 0, at, yaw, size: 1. });
                puts(kind, at, yaw);
                if let Some((door, yaw)) = door {
                    let (s, c) = yaw.sin_cos();
                    puts("door", [door[0] - 130. * c, door[1] - 130. * s, door[2]], yaw);
                }
                let goes = cm(&venue["goes"]).map(|to| (venue["says"].as_str().unwrap_or(name).to_owned(), to, turn(&venue["goes"])));
                all.venues.push(Venue { name: name.to_owned(), door, at, yaw, goes });
            }
        }
        all.rides = state["rides"].as_array().into_iter().flatten().filter_map(|one| Some((one[0].as_u64()?, one[1].as_str()?.to_owned(), one[2].as_u64()? as u8, serde_json::from_value(one[3].clone()).ok()?))).collect();
        if let Some(people) = state.get("people") {
            all.people = people.as_array().into_iter().flatten().filter_map(|one| Some(Person { id: one[0].as_i64()?, at: cm(&one[3])?, stays: one[4].as_bool()? })).collect();
        }
    });
}

/// For checks (`snap`): `["begins", "crate", 0]`, `["key", "E"]`, `["press"]`, `["ends"]`.
pub fn plays(what: &Value) {
    match what[0].as_str() {
        Some("begins") => begins(what[1].as_str().map(|kind| (kind, what[2].as_u64().unwrap_or(0) as u8))),
        Some("key") => { key(what[1].as_str().and_then(|key| key.bytes().next()).unwrap_or(0)); }
        Some("press") => { press(); }
        _ => ends(),
    }
}

/// What the server hears with the question how fast the hero is.
pub fn knows() -> (String, bool) {
    with(|all| (all.version.clone(), all.edits)).unwrap_or_default()
}

pub fn says() -> Vec<Value> {
    with(|all| std::mem::take(&mut all.out)).unwrap_or_default()
}

/// The places with a name, for the map.
pub fn venues() -> Vec<(String, Vector)> {
    with(|all| all.venues.iter().filter(|venue| !venue.name.is_empty()).map(|venue| (venue.name.clone(), venue.door.map_or(venue.at, |door| door.0))).collect()).unwrap_or_default()
}

pub fn rides() -> bool {
    RIDES.load(Relaxed)
}

pub fn edits() -> bool {
    EDITS.load(Relaxed)
}

pub fn carries() -> bool {
    with(|all| all.carries.is_some()).unwrap_or(false)
}

/// The player picked something in the menu to put somewhere. None: what is there already.
pub fn begins(what: Option<(&str, u8)>) {
    EDITS.store(true, Relaxed);
    with(|all| {
        all.edits = true;
        all.carries = what.map(|(kind, ink)| Carries { kind: kind.to_owned(), ink, yaw: 0., size: 1., from: None, person: None });
    });
}

pub fn ends() {
    EDITS.store(false, Relaxed);
    with(|all| (all.edits, all.carries, all.picked, all.meets) = (false, None, None, None));
}

/// A car comes to where the hero looks.
pub fn brings(kind: &str, ink: u8) {
    with(|all| all.wants = (all.ride.is_none() && all.with.is_none()).then(|| Does::Brings(kind.to_owned(), ink)));
}

/// The button for what is here, and what it does.
pub fn offers() -> Option<String> {
    with(|all| all.offers.as_ref().filter(|_| !all.edits).map(|one| one.0.clone())).flatten()
}

/// The player pressed it. True: the game must not hear of that.
pub fn press() -> bool {
    if edits() {
        return key(b'E');
    }
    with(|all| {
        all.wants = all.offers.as_ref().map(|one| one.1.clone());
        all.wants.is_some()
    }).unwrap_or(false)
}

/// How to put things somewhere, for the picture.
pub fn hint(pad: bool) -> Option<String> {
    with(|all| all.edits.then(|| match (&all.carries, all.picked.is_some() || all.meets.is_some(), pad) {
        (Some(_), _, false) => "E  Put It Here     R / T  Turn     + / -  Size     X  Stop".to_owned(),
        (Some(_), _, true) => "B / O  Put It Here     D-Pad  Turn and Size     Y / Triangle  Stop".to_owned(),
        (None, true, false) => format!("E  Pick Up     G  Remove     {}X  Done", if all.meets.is_some() { "R  Follow or Stay     " } else { "" }),
        (None, true, true) => format!("B / O  Pick Up     D-Pad Down  Remove     {}Y / Triangle  Done", if all.meets.is_some() { "D-Pad Right  Follow or Stay     " } else { "" }),
        (None, false, false) => "Look at something you placed     X  Done".to_owned(),
        (None, false, true) => "Look at something you placed     Y / Triangle  Done".to_owned(),
    })).flatten()
}

/// A key while things are put somewhere. True: it was for that.
pub fn key(key: u8) -> bool {
    if !edits() {
        return false;
    }
    let mut done = false;
    let used = with(|all| {
        let (spot, meets) = (all.spot, all.meets);
        if let Some(carries) = &mut all.carries {
            match key {
                b'R' => carries.yaw += 15f32.to_radians(),
                b'T' => carries.yaw -= 15f32.to_radians(),
                b'+' => carries.size = (carries.size * 1.1).min(8.),
                b'-' => carries.size = (carries.size / 1.1).max(0.2),
                b'X' => all.carries = None,
                b'E' => {
                    let Some(at) = spot else { return true };
                    let what = carries.clone();
                    all.out.push(match (what.person, what.from) {
                        (Some(who), _) => json!({"do": "spawn-edit", "who": who, "at": meters(at), "yaw": what.yaw, "follow": false}),
                        (_, from) => json!({"do": if from.is_some() { "scene-move" } else { "scene-put" }, "who": from.map_or(0, |from| from.0), "id": from.map_or(0, |from| from.1), "kind": what.kind, "ink": what.ink, "at": meters(at), "yaw": what.yaw, "size": what.size}),
                    });
                    // Of a new one there can be another right away.
                    if what.person.is_some() || what.from.is_some() {
                        all.carries = None;
                    }
                }
                _ => return false,
            }
            return true;
        }
        let thing = all.picked.and_then(|n| all.things.get(n)).cloned();
        match (key, thing, meets) {
            (b'X', ..) => done = true,
            (b'E', _, Some(who)) => all.carries = Some(Carries { kind: "marker".into(), ink: 0, yaw: 0., size: 1., from: None, person: Some(who) }),
            (b'E', Some(thing), _) => all.carries = Some(Carries { kind: thing.kind, ink: thing.ink, yaw: thing.yaw, size: thing.size, from: Some((thing.who, thing.id)), person: None }),
            (b'G', _, Some(who)) => all.out.push(json!({"do": "spawn-edit", "who": who, "gone": true})),
            (b'G', Some(thing), _) => all.out.push(json!({"do": "scene-gone", "who": thing.who, "id": thing.id})),
            (b'R', _, Some(who)) => {
                let stays = all.people.iter().find(|one| one.id == who).is_some_and(|one| one.stays);
                all.out.push(json!({"do": "spawn-edit", "who": who, "follow": stays}));
            }
            (b'E' | b'G' | b'R' | b'T', ..) => (),
            _ => return false,
        }
        true
    }).unwrap_or(false);
    if done {
        ends();
    }
    used
}

fn far(a: Vector, b: Vector) -> f32 {
    (0..3).map(|n| (a[n] - b[n]).powi(2)).sum::<f32>().sqrt()
}

/// Where somebody of that width is after what stands there pushed him out. `at`: the feet.
fn pushed(things: &[Thing], skip: Option<(u64, u64)>, mut at: Vector, wide: f32, high: f32) -> Vector {
    for thing in things.iter().filter(|thing| skip != Some((thing.who, thing.id)) || thing.id == 0) {
        if (thing.at[0] - at[0]).hypot(thing.at[1] - at[1]) > 2600. * thing.size.max(1.) {
            continue;
        }
        let model = made(&thing.kind, thing.ink);
        for (mid, half, yaw, up) in &model.solid {
            let (low, top) = (thing.at[2] + up[0] * thing.size, thing.at[2] + up[1] * thing.size);
            // What is as low as a step is none, and under some things one fits through.
            if top < at[2] + 45. || low > at[2] + high {
                continue;
            }
            let mid = turned([mid[0] * thing.size, mid[1] * thing.size, 0.], thing.yaw.sin_cos());
            let (s, c) = (thing.yaw + yaw).sin_cos();
            let from = [at[0] - thing.at[0] - mid[0], at[1] - thing.at[1] - mid[1]];
            let (x, y) = (from[0] * c + from[1] * s, from[1] * c - from[0] * s);
            let (over_x, over_y) = (half[0] * thing.size + wide - x.abs(), half[1] * thing.size + wide - y.abs());
            if over_x <= 0. || over_y <= 0. {
                continue;
            }
            let (x, y) = if over_x < over_y { (over_x.copysign(x), 0.) } else { (0., over_y.copysign(y)) };
            (at[0], at[1]) = (at[0] + x * c - y * s, at[1] + x * s + y * c);
        }
    }
    at
}

/// Whether something of ours that holds stands within reach of a place: the map of the city knows nothing of it (`unstick`).
pub fn holds(at: Vector) -> bool {
    with(|all| pushed(&all.things, None, at, 150., 190.) != at).unwrap_or(false)
}

/// Once for every time the game moves the hero, after everything else did.
pub unsafe fn tick(way: usize, body: usize, seconds: f32, stick: [f32; 2]) {
    // Our own land is there from the first step on.
    walls::known();
    if !rides() {
        crate::land::holds(body);
    }
    let at: Vector = read(body, PLACE);
    let controller = read::<usize>(way, inside::CONTROLLER);
    let camera = if controller == 0 { 0 } else { read::<usize>(controller, inside::CAMERA) };
    let looks: Vector = if camera == 0 { [1., 0., 0.] } else { read(camera, inside::FORWARD) };
    with(|all| {
        if let Some((to, yaw)) = all.goes.take() {
            things::place_at(body, to);
            put_still(body);
            things::faces(body, [yaw.cos(), yaw.sin()]);
            return;
        }
        match all.wants.take() {
            Some(Does::Goes(to, yaw)) => match &mut all.ride {
                Some(ride) => (ride.at, ride.yaw, ride.speed, ride.falls) = (to, yaw, 0., 0.),
                None => all.goes = Some((to, yaw)),
            },
            Some(Does::Rides(thing)) => {
                all.out.push(json!({"do": "scene-gone", "who": thing.who, "id": thing.id}));
                all.things.retain(|one| (one.who, one.id) != (thing.who, thing.id));
                all.ride = Some(Ride { kind: thing.kind, ink: thing.ink, at: thing.at, yaw: thing.yaw, speed: 0., steer: 0., falls: 0., pitch: 0. });
                RIDES.store(true, Relaxed);
            }
            Some(Does::Brings(kind, ink)) => {
                let flat = looks[0].hypot(looks[1]).max(0.05);
                let (ahead, aside) = ([looks[0] / flat, looks[1] / flat], 520.);
                let to = [at[0] + ahead[0] * aside, at[1] + ahead[1] * aside, at[2] + 120.];
                let ground = walls::under(to, 1500.).unwrap_or(at[2]);
                // Across the way, so one sees it from the side.
                all.out.push(json!({"do": "scene-put", "kind": kind, "ink": ink, "at": meters([to[0], to[1], ground]), "yaw": ahead[1].atan2(ahead[0]) + std::f32::consts::FRAC_PI_2, "size": 1.}));
            }
            Some(Does::With(who)) => {
                all.with = Some((who, None));
                RIDES.store(true, Relaxed);
            }
            Some(Does::GetsOut) if all.with.is_some() => all.leaves(body, at),
            Some(Does::GetsOut) => {
                if let Some(ride) = all.ride.take() {
                    all.out.push(json!({"do": "scene-put", "kind": ride.kind, "ink": ride.ink, "at": meters(ride.at), "yaw": ride.yaw, "size": 1.}));
                    all.out.push(json!({"do": "scene-ride"}));
                    let (s, c) = ride.yaw.sin_cos();
                    things::aloft(body, false);
                    crate::view::follows(None);
                    all.goes = Some(([ride.at[0] + 210. * s, ride.at[1] - 210. * c, ride.at[2] + 20.], ride.yaw));
                }
                RIDES.store(false, Relaxed);
            }
            None => (),
        }
        all.hides(body, at);
        if all.ride.is_some() || all.with.is_some() {
            crate::view::sits(all.rides.iter().filter_map(|ride| follow::place_of(ride.0)).map(|place| place.0).collect());
        }
        let free = crate::view::is_free();
        crate::view::moves(stick);
        if free && all.ride.is_none() && all.with.is_none() {
            // The hero stays as it is while the camera goes around.
            let to = *all.holds.get_or_insert(at);
            things::aloft(body, true);
            put_still(body);
            crate::land::stops(body, at);
            if far(at, to) > 0.5 && !things::shift(body, [to[0] - at[0], to[1] - at[1], to[2] - at[2]]) {
                things::place_at(body, to);
            }
            all.offers = None;
            return;
        }
        if all.holds.take().is_some() {
            things::aloft(body, false);
        }
        if let Some((who, silent)) = all.with {
            let now = inside::now();
            let car = all.rides.iter().any(|ride| ride.0 == who && is_ride(&ride.1)).then(|| follow::place_of(who)).flatten();
            let Some((to, yaw)) = car else {
                // Its driver got out, or left.
                let since = silent.unwrap_or(now);
                all.with = Some((who, Some(since)));
                if now > since + 1200 { all.leaves(body, at) }
                return;
            };
            all.with = Some((who, None));
            // Above the one who drives: two bodies at one place hold each other back.
            let to = [to[0], to[1], to[2] + 190.];
            crate::view::follows(Some(([to[0], to[1], to[2] - SEAT - 190.], yaw, far(at, to) / seconds.max(0.004))));
            sits(body, at, to, yaw);
            if now > all.told + 250 {
                all.told = now;
                all.out.push(json!({"do": "scene-ride", "kind": "with", "ink": 0, "how": [who as f32, 0., 0., 0.]}));
            }
            all.offers = Some(("Get Out".to_owned(), Does::GetsOut));
            return;
        }
        if let Some(mut ride) = all.ride.take() {
            drives(&mut ride, if free { [0.; 2] } else { stick }, seconds, &all.things);
            sits(body, at, [ride.at[0], ride.at[1], ride.at[2] + SEAT], ride.yaw);
            crate::view::follows(Some((ride.at, ride.yaw, ride.speed)));
            let now = inside::now();
            if now > all.told + 90 {
                all.told = now;
                all.out.push(json!({"do": "scene-ride", "kind": ride.kind, "ink": ride.ink, "how": [ride.steer, ride.speed, ride.pitch, 0.]}));
            }
            // A sign takes the car along; who stops before it can still get out.
            let sign = all.sign(ride.at).filter(|_| ride.speed.abs() > 150.);
            all.offers = sign.or_else(|| (ride.speed.abs() < 900.).then(|| ("Get Out".to_owned(), Does::GetsOut)));
            all.ride = Some(ride);
            return;
        }
        let to = pushed(&all.things, None, at, 32., 175.);
        if to != at && !things::shift(body, [to[0] - at[0], to[1] - at[1], 0.]) {
            things::place_at(body, to);
        }
        // What is here for the button.
        let car = all.things.iter().filter(|thing| thing.id != 0 && is_ride(&thing.kind) && far(thing.at, at) < 380.).min_by(|a, b| far(a.at, at).total_cmp(&far(b.at, at)));
        let inner = |venue: &Venue| { let (s, c) = venue.yaw.sin_cos(); [venue.at[0] + 560. * c, venue.at[1] + 560. * s, venue.at[2] + 8.] };
        let taken = all.rides.iter().filter(|ride| is_ride(&ride.1)).find(|ride| {
            let seats = if ride.1 == "bike" { 1 } else { 3 };
            follow::place_of(ride.0).is_some_and(|(there, _)| far(there, at) < 480.) && all.rides.iter().filter(|one| one.1 == "with" && one.3[0] as u64 == ride.0).count() < seats
        });
        all.offers = taken.map(|ride| (format!("Ride in {}", title(&ride.1)), Does::With(ride.0))).or_else(|| car.map(|car| (format!("Drive {}", title(&car.kind)), Does::Rides(car.clone())))).or_else(|| all.venues.iter().find_map(|venue| {
            let (door, yaw) = venue.door?;
            if far(door, at) < 260. {
                return Some((format!("Enter {}", venue.name), Does::Goes(inner(venue), venue.yaw + std::f32::consts::PI)));
            }
            (far(inner(venue), at) < 230.).then(|| (format!("Leave {}", venue.name), Does::Goes([door[0], door[1], door[2] + 10.], yaw)))
        })).or_else(|| all.sign(at));
        if all.edits {
            let eye = [at[0], at[1], at[2] + 110.];
            let flat = looks[0].hypot(looks[1]).max(0.05);
            // A place a few steps ahead: farther if the hero looks up, nearer if it looks down.
            let reach = (520. + 1500. * (looks[2] + 0.25)).clamp(200., 2200.);
            let to = [eye[0] + looks[0] / flat * reach, eye[1] + looks[1] / flat * reach, eye[2]];
            let to = walls::cast(eye, to, 0.).map_or(to, |hit| [hit.at[0] + hit.way[0] * 30., hit.at[1] + hit.way[1] * 30., eye[2]]);
            let spot = [to[0], to[1], walls::under(to, 1500.).unwrap_or(at[2])];
            all.spot = Some(spot);
            (all.picked, all.meets) = (None, None);
            if all.carries.is_none() {
                let near = |there: Vector| (there[0] - spot[0]).hypot(there[1] - spot[1]);
                let thing = (0..all.things.len()).filter(|n| all.things[*n].id != 0).min_by(|a, b| near(all.things[*a].at).total_cmp(&near(all.things[*b].at)));
                let person = all.people.iter().min_by(|a, b| near(a.at).total_cmp(&near(b.at)));
                let (thing, person) = (thing.filter(|n| near(all.things[*n].at) < 320.), person.filter(|one| near(one.at) < 320.));
                match (thing, person) {
                    (Some(n), Some(one)) if near(all.things[n].at) < near(one.at) => all.picked = Some(n),
                    (_, Some(one)) => all.meets = Some(one.id),
                    (thing, None) => all.picked = thing,
                }
            }
        }
    });
}

/// So high over the ground the hidden body of whoever rides is: nothing of the street is in its way there.
const SEAT: f32 = 60.;

/// Holds the body in the car, by the game's own move: the camera comes along only with that.
unsafe fn sits(body: usize, at: Vector, to: Vector, yaw: f32) {
    things::aloft(body, true);
    put_still(body);
    crate::land::stops(body, at);
    if far(at, to) > 2500. || !things::shift(body, [to[0] - at[0], to[1] - at[1], to[2] - at[2]]) || far(read(body, PLACE), to) > 60. || crate::land::strays(body, to) {
        things::place_at(body, to);
    }
    things::faces(body, [yaw.cos(), yaw.sin()]);
}

impl All {
    /// Where the sign next to there takes one. It counts on the bridge above it as well.
    fn sign(&self, at: Vector) -> Option<(String, Does)> {
        self.venues.iter().find_map(|venue| {
            let (says, to, yaw) = venue.goes.as_ref()?;
            ((venue.at[0] - at[0]).hypot(venue.at[1] - at[1]) < 1600. && (-400. ..4800.).contains(&(at[2] - venue.at[2]))).then(|| (says.clone(), Does::Goes(*to, *yaw)))
        })
    }

    /// Out of somebody else's car, beside it.
    unsafe fn leaves(&mut self, body: usize, at: Vector) {
        let yaw = self.with.take().and_then(|with| follow::place_of(with.0)).map_or(0., |place| place.1);
        let (s, c) = yaw.sin_cos();
        things::aloft(body, false);
        self.out.push(json!({"do": "scene-ride"}));
        crate::view::follows(None);
        self.goes = Some(([at[0] - 230. * s, at[1] + 230. * c, at[2] - SEAT - 190. + 30.], yaw));
        RIDES.store(false, Relaxed);
    }

    /// Whoever is in a car isn't seen, on every screen.
    unsafe fn hides(&mut self, body: usize, at: Vector) {
        let now = inside::now();
        let inside = self.ride.is_some() || self.with.is_some();
        if inside != self.hidden || now > self.looked + 400 {
            if inside || self.hidden {
                things::hides(body, inside);
            }
            self.hidden = inside;
        }
        if now <= self.looked + 400 {
            return;
        }
        self.looked = now;
        let here = things::numbered();
        let riding: Vec<u64> = self.rides.iter().map(|ride| ride.0).collect();
        self.gone.retain(|(who, one)| {
            let there = here.contains(one);
            if there && !riding.contains(who) {
                things::hides(one.1, false);
            }
            there && riding.contains(who)
        });
        for who in riding {
            let known = self.gone.iter().find(|one| one.0 == who).map(|one| one.1);
            let taken: Vec<usize> = self.gone.iter().map(|one| one.1.1).chain([body]).collect();
            let found = known.or_else(|| follow::place_of(who).filter(|place| far(place.0, at) < 20_000.).and_then(|place| follow::body_of(body, place.0, &taken)));
            if let Some(one) = found {
                things::hides(one.1, true);
                if known.is_none() {
                    self.gone.push((who, one));
                }
            }
        }
    }
}

unsafe fn put_still(body: usize) {
    inside::put(body, SPEED, [0f32; 3]);
}

pub fn is_ride(kind: &str) -> bool {
    kind.starts_with("car-") || kind == "bike"
}

fn title(kind: &str) -> &'static str {
    KINDS.iter().find(|one| one.1 == kind).map_or("", |one| one.2)
}

/// How fast it gets, in cm a second, and how fast it gets there.
fn strong(kind: &str) -> (f32, f32) {
    match kind { "car-bat" => (6200., 2600.), "car-sport" => (5400., 2100.), "bike" => (5000., 2300.), "car-van" => (3300., 1100.), _ => (4600., 1700.) }
}

/// One step of the way: how the stick is held, over the real ground and along real walls.
fn rolls(ride: &mut Ride, [aside, ahead]: [f32; 2], seconds: f32) {
    let (fast, pulls) = strong(&ride.kind);
    let pull = if ahead.abs() < 0.1 { -ride.speed * 0.55 } else if ahead * ride.speed < 0. { ahead * pulls * 2.6 } else if ahead > 0. { ahead * pulls * (1. - (ride.speed / fast).clamp(0., 1.).powi(2)) } else { ahead * pulls * (1. + ride.speed / (fast * 0.3)).max(0.) };
    ride.speed += pull * seconds;
    if ahead.abs() < 0.1 && ride.speed.abs() < 25. {
        ride.speed = 0.;
    }
    // The faster, the less it steers; and it only turns while it rolls.
    let wants = if aside.abs() < 0.1 { 0. } else { aside };
    ride.steer += (wants - ride.steer) * (seconds * 9.).min(1.);
    let turn = ride.steer * (ride.speed / 700.).clamp(-1., 1.) * 1.9 / (1. + ride.speed.abs() / 4200.);
    ride.yaw += turn * seconds;
}

unsafe fn drives(ride: &mut Ride, stick: [f32; 2], seconds: f32, things: &[Thing]) {
    rolls(ride, stick, seconds);
    let (s, c) = ride.yaw.sin_cos();
    let by = [c * ride.speed * seconds, s * ride.speed * seconds, 0.];
    let (half, nose) = (95., if ride.speed < 0. { -170. } else { 170. });
    let middle = [ride.at[0], ride.at[1], ride.at[2] + 95.];
    let front = [middle[0] + by[0] + c * nose, middle[1] + by[1] + s * nose, middle[2]];
    // A wall before it: it stops there, or goes along it with what is left.
    let mut to = [ride.at[0] + by[0], ride.at[1] + by[1], ride.at[2]];
    if by[0] != 0. || by[1] != 0. {
        if let Some(hit) = walls::cast(middle, front, half * 0.55).filter(|hit| hit.way[2] < 0.6) {
            let into = (by[0] * hit.way[0] + by[1] * hit.way[1]).min(0.);
            to = [ride.at[0] + by[0] - into * hit.way[0], ride.at[1] + by[1] - into * hit.way[1], ride.at[2]];
            let long = by[0].hypot(by[1]).max(0.01);
            ride.speed *= (1. - 1.6 * (into / long).abs()).clamp(-0.15, 1.);
            if walls::cast(middle, [to[0], to[1], middle[2]], half * 0.5).is_some_and(|hit| hit.way[2] < 0.6) {
                to = ride.at;
            }
        }
    }
    let out = pushed(things, None, to, half, 150.);
    if far(out, to) > 1. {
        ride.speed *= 0.4f32.powf(seconds * 8.);
        to = out;
    }
    // The ground under its front and its back.
    let under = |along: f32| walls::under([to[0] + c * along, to[1] + s * along, to[2] + 60.], 900.);
    let floor = match (under(140.), under(-140.)) {
        (Some(front), Some(back)) if (front - back).abs() < 220. => { ride.pitch += (((front - back) / 280.).atan() - ride.pitch) * (seconds * 10.).min(1.); Some((front + back) / 2.) }
        (Some(one), None) | (None, Some(one)) => Some(one),
        (Some(front), Some(back)) => Some(front.max(back)),
        _ => None,
    };
    match floor {
        Some(floor) if to[2] <= floor + 12. && ride.falls <= 0. => {
            // Up a kerb it goes softly.
            to[2] += (floor - to[2]) * (seconds * 16.).min(1.);
            ride.falls = 0.;
        }
        Some(floor) => {
            ride.falls -= 2400. * seconds;
            to[2] = (to[2] + ride.falls * seconds).max(floor);
            if to[2] <= floor {
                ride.falls = 0.;
            }
        }
        // Nothing is known of the ground: it stays as high as it is.
        None => (),
    }
    ride.at = to;
}

/// All of it as the camera sees it, as triangles for the graphics card. What hides what is for the card to find out.
pub fn shown(camera: &Camera, day: f32) -> Vec<Corner> {
    crate::snap::scene();
    let hero = crate::ways::place();
    let mut out = Vec::new();
    with(|all| {
        let mut some: Vec<(f32, &Thing, f32)> = all.things.iter().enumerate().filter(|(_, one)| all.carries.as_ref().and_then(|carries| carries.from) != Some((one.who, one.id)) || one.id == 0).map(|(n, one)| (far(one.at, camera.at), one, if all.picked == Some(n) { 1.7 } else { 1. })).collect();
        some.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, thing, bright) in some {
            draws(camera, hero, &made(&thing.kind, thing.ink), thing.at, [thing.yaw, 0.], thing.size, bright, &mut out);
            // So many triangles are enough for one picture: the nearest ones.
            if out.len() > 3 * 90_000 {
                break;
            }
        }
        for (who, kind, ink, how) in &all.rides {
            if let Some((at, yaw)) = follow::place_of(*who) {
                if is_ride(kind) {
                    draws(camera, None, &made(kind, *ink), [at[0], at[1], at[2] - SEAT], [yaw, how[2]], 1., 1., &mut out);
                }
            }
        }
        if let Some(ride) = &all.ride {
            draws(camera, None, &made(&ride.kind, ride.ink), ride.at, [ride.yaw, ride.pitch], 1., 1., &mut out);
        }
        if let (Some(carries), Some(spot)) = (&all.carries, all.spot) {
            draws(camera, None, &made(&carries.kind, carries.ink), spot, [carries.yaw, 0.], carries.size, 1.35, &mut out);
            draws(camera, None, &made("ring", 0), spot, [0., 0.], 1., 1., &mut out);
        }
        if let Some(person) = all.meets.and_then(|who| all.people.iter().find(|one| one.id == who)) {
            draws(camera, None, &made("marker", 0), person.at, [0., 0.], 1., 1., &mut out);
        }
    });
    let _ = day;
    out
}

fn dot(a: Vector, b: Vector) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[allow(clippy::too_many_arguments)]
fn draws(camera: &Camera, hero: Option<Vector>, model: &Model, at: Vector, [yaw, pitch]: [f32; 2], size: f32, bright: f32, out: &mut Vec<Corner>) {
    const NEAREST: f32 = 14.;
    let from = [at[0] - camera.at[0], at[1] - camera.at[1], at[2] - camera.at[2]];
    let (reach, away) = (model.reach * size, dot(from, from).sqrt());
    let deep = dot(from, camera.ahead);
    if away > 9000. + 30. * reach || deep < -reach || [(camera.right, camera.lens[0]), (camera.up, camera.lens[1])].iter().any(|(axis, lens)| dot(from, *axis).abs() * lens > deep.max(0.) + reach * (lens + 1.)) {
        return;
    }
    let (way, (ps, pc)) = (yaw.sin_cos(), pitch.sin_cos());
    let turn = |v: Vector| turned([v[0] * pc - v[2] * ps, v[1], v[0] * ps + v[2] * pc], way);
    // Is the hero in there? Then the walls are only seen from within.
    let within = model.room.is_some_and(|room| hero.is_some_and(|hero| {
        let (x, y) = (hero[0] - at[0], hero[1] - at[1]);
        ((x * way.1 + y * way.0) / size).abs() < room[0] + 10. && ((y * way.1 - x * way.0) / size).abs() < room[1] + 10. && (-60. ..room[2] * size).contains(&(hero[2] - at[2]))
    }));
    for face in &model.faces {
        if within && face.shell || !within && model.room.is_some() && face.indoors && away > 6000. {
            continue;
        }
        let looks = turn(face.looks);
        let places = face.at.map(|v| { let v = turn(v.map(|part| part * size)); [v[0] + from[0], v[1] + from[1], v[2] + from[2]] });
        if dot(looks, places[0]) >= 0. {
            continue;
        }
        let seen = places.map(|place| [dot(place, camera.right) * camera.lens[0], dot(place, camera.up) * camera.lens[1], dot(place, camera.ahead)]);
        if [0, 1].iter().any(|n| seen.iter().all(|seen| seen[*n] > seen[2]) || seen.iter().all(|seen| seen[*n] < -seen[2])) || seen.iter().all(|seen| seen[2] < NEAREST) {
            continue;
        }
        // What reaches behind the camera is cut off right before it.
        let mut all: [([f32; 3], [f32; 2]); 8] = [([0.; 3], [0.; 2]); 8];
        let mut many = 0;
        for n in 0..4 {
            let (a, b) = ((seen[n], face.uv[n]), (seen[(n + 1) % 4], face.uv[(n + 1) % 4]));
            if a.0[2] >= NEAREST {
                all[many] = a;
                many += 1;
            }
            if (a.0[2] >= NEAREST) != (b.0[2] >= NEAREST) {
                let much = (NEAREST - a.0[2]) / (b.0[2] - a.0[2]);
                all[many] = (std::array::from_fn(|k| a.0[k] + (b.0[k] - a.0[k]) * much), std::array::from_fn(|k| a.1[k] + (b.1[k] - a.1[k]) * much));
                many += 1;
            }
        }
        let bends = face.bends.filter(|_| many == 4 && seen.iter().all(|seen| seen[2] >= NEAREST)).map(|bends| bends.map(turn));
        for n in 2..if bends.is_some() { 3 } else { many } {
            for (v, uv, looks) in [0, n - 1, n].map(|n| (all[n].0, all[n].1, bends.map_or(looks, |bends| bends[n]))) {
                out.push(Corner([v[0], v[1], v[2], uv[0], uv[1], 0., face.what, if face.indoors { 1. } else { 0. }, face.ink[0] * bright, face.ink[1] * bright, face.ink[2] * bright, 0.98, looks[0], looks[1], looks[2], 0.]));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_car_of_the_game_is_read() {
        let mut file = b"car-bat\0\0\0\0\0\0\0\0\0".to_vec();
        file.extend(1u32.to_le_bytes());
        [0f32, 0., 90., 10., 0., 90., 0., 10., 90.].iter().for_each(|part| file.extend(part.to_le_bytes()));
        file.extend([255, 0, 0, 0]);
        let faces = read_car(&file, "car-bat", None).unwrap();
        assert!(faces.len() == 1 && faces[0].looks[2] > 0.99 && faces[0].ink[0] > 0.84);
        assert!(read_car(&file, "bike", None).is_none() && read_car(&file[..30], "car-bat", None).is_none());
    }

    #[test]
    fn everything_can_be_made() {
        for one in KINDS {
            let model = make(one.1, 0);
            assert!(!model.faces.is_empty() && model.faces.iter().flat_map(|face| face.at).flatten().all(f32::is_finite), "{}", one.1);
        }
        for room in ROOMS {
            let model = make(room.0, 0);
            assert!(model.room.is_some() && model.faces.len() < 30_000, "{} {}", room.0, model.faces.len());
            for piece in room.5.split(';') {
                let words: Vec<&str> = piece.split(' ').collect();
                assert!(words.len() == 4 && KINDS.iter().any(|one| one.1 == words[0]), "{}: {piece}", room.0);
                assert!(words[1].parse::<f32>().unwrap().abs() < room.4[0] / 2. && words[2].parse::<f32>().unwrap().abs() < room.4[1] / 2., "{}: {piece}", room.0);
            }
        }
    }

    #[test]
    fn nobody_walks_through_a_wall_but_through_the_door() {
        let house = Thing { who: 0, id: 0, kind: "house-a".into(), ink: 0, at: [0.; 3], yaw: std::f32::consts::FRAC_PI_2, size: 1. };
        let walks = |mut at: Vector, by: [f32; 2]| { for _ in 0..200 { at = pushed(std::slice::from_ref(&house), None, [at[0] + by[0], at[1] + by[1], 0.], 32., 175.); } at };
        // Its front looks along y.
        let (through, against) = (walks([0., 900., 0.], [0., -4.]), walks([300., 900., 0.], [0., -4.]));
        assert!(through[1] < 450., "{through:?}");
        assert!(against[1] > 520., "{against:?}");
    }

    #[test]
    fn a_car_gets_fast_stops_and_goes_back() {
        let mut ride = Ride { kind: "car-bat".into(), ink: 0, at: [0.; 3], yaw: 0., speed: 0., steer: 0., falls: 0., pitch: 0. };
        for _ in 0..300 { rolls(&mut ride, [0., 1.], 1. / 60.); }
        assert!(ride.speed > 4500. && ride.speed < 6300., "{}", ride.speed);
        for _ in 0..90 { rolls(&mut ride, [1., 0.], 1. / 60.); }
        assert!(ride.yaw > 0.5, "{}", ride.yaw);
        for _ in 0..300 { rolls(&mut ride, [0., -1.], 1. / 60.); }
        assert!(ride.speed < -500. && ride.speed > -2200., "{}", ride.speed);
    }
}
