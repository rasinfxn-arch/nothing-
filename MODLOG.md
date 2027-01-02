# DCUO Rebirth rebuild: journal

Offline, single-player rebuild of the DCUO Rebirth private server, for private use on this PC.
Nothing here goes into Zenith City.

## Versions
- Rebirth source: github.com/BeLikeBrett/dcuo-rebirth-private-server, commit
  `4062e2b655ad2b36638e2cdde0b8fb9a3a11ebaa` (v0.2.3, MIT), in `rebirth/`
- DCUO: Steam app 24200, build 14539993, `DCGAME.EXE` 78.0.36398.623723,
  SHA-256 `5138121473841E2EDD43E68E71030E9E04044E814499A0C374B7A7480810642D`.
  Rebirth reads it as the December patch, which it supports.
- Anti-cheat: none found (file names, drivers, and text inside `DCGAME.EXE`)
- Rust 1.100.1, host `x86_64-pc-windows-gnullvm`, with the LLVM-MinGW already on this PC.
  Not on PATH: it is in `%USERPROFILE%\.cargo\bin`.

## Route
Change the open-source server and its lists. DCUO's own files are never changed.
Enemies are moved by one loop, `crates/server/src/world_push.rs`. The game server and the area server
only meet in the player file (SQLite), so a cast leaves a row there and the loop reads it.

## Rules for this project
- Don't use Record: it captures traffic from the official game.
- Don't touch the official servers, and don't get around any anti-cheat or login.
- Don't share game files.

## Build and test
Set `CARGO_TARGET_DIR` to a short path first: `%USERPROFILE%\rebirth-build`. This folder's path is long, and
Windows stops at 260 characters. Don't build in the Windows temp folder: files vanished there in the middle of a build.
1. `cargo run --release -p world -- bake server/world`
2. `cargo test --release -p server -p world -p dcuo-net -p recorder`
3. `cargo build --release -p dcuo-rebirth -p server -p world -p ingame`

Unmodified: 66 tests passed, 1 skipped (it needs the author's private recordings).

## Changes
1. **Fire: knockdowns and pulls** (the original has neither)
   - `crates/server/src/control.rs` (new), `control_check.rs` (new test), `fire.rs`, `hits.rs`, `world_push.rs`
   - `server/world/fire-numbers.json`: `knock` and `pull` are seconds.
     Flashpoint knocks for 1.5, Reignition for 3. Engulf pulls for 1.2, Backdraft for 0.6.
   - `control_immune_health` 1000: bosses are immune. In the three maps, regular enemies have at most 644
     health and bosses at least 1342.
   - A power that beats an enemy doesn't pull or knock it as well. At level 1 Flashpoint takes about 167 of a
     regular enemy's 183 health, so knockdowns show best on enemies with full health.
   - These numbers are our own, not DCUO's. No recording shows a knockdown, so an enemy slides back and
     stands there. No falling animation plays.
2. **Launcher: updates are always off when it opens** (`app/src/settings.rs`)
   - An update would put the original in place of this copy. With this off, the launcher doesn't ask GitHub for news either.
   - Turning them off by default was not enough: the ready-made Rebirth download shares `%APPDATA%\dcuo-rebirth`,
     and its saved settings have updates on.

3. **In-game layer: no crash with Steam's overlay** (`crates/ingame/src/hooks.rs`)
   - Was: 0xC0000005 at `gameoverlayrenderer64.dll+0x7C72F`, about 9 s after Play. The ready-made v0.2.3 download does it too.
   - Steam gives the game the real Direct3D object first and a wrapper later. The layer hooked both tables but kept one
     original for both, so the real object was handed to the wrapper's function. Now every table keeps its own original.
   - Turning the overlay off for DCUO in Steam did not help: it is loaded anyway when the game isn't started by Steam.
4. **Server: "Local Hero" has colours** (`crates/server/src/character.rs`)
   - Was: 0xC0000005 at `DCGAME.EXE+0x1126A94` or `+0x1126FA1`, as the character list loads (about 13 s).
   - An empty player file gets a made-up hero. It had no colour lists, and the game reads them without checking.
     Heroes saved without them are repaired as they are read. Heroes from the creator are left alone.
5. **Server: `DCUO_HOST`** (`crates/server/src/up.rs`), loopback addresses only: lets a test server run beside the launcher's.

`pack.ps1` builds `DCUO-Rebirth/` and checks that the server starts with the installed DCUO. It refuses while the launcher is open.

## The night of 2026-12-29
Everything below is in the installed `DCUO-Rebirth/`. "Seen" means the user saw it work in the real game; the rest has only
passed the project's own tests. Lists are made by the tools in `tools/`, read names and places only, and copy no game art.

1. **Clothes** (`tools/wardrobe.py`, `wardrobe.rs`): 7,820 styles, none costs Replay Badges. Seen.
   - The Style answer's second map is what the hero can wear; the third and fourth are pieces for sale. A style nobody
     describes makes the screen load for ever, so every number is described.
   - Other bodies (`tools/bodies.py`, `wardrobe-bodies.json`): files end in STK, THG, ACR, MON, SPR, MES. 7,127 to 7,582 styles each.
   - A hero is shown with its own body's skeleton (part 5 field 34). Before, every body but two got the medium Striker's.
2. **Weapons** (`arms.rs`, `weapon-moves.json`): each weapon has moves with numbers of its own, because the game keeps the first
   row it gets for a number until logout. Part 5 field 1 is the hand; part 15 field 27 is how long a drawn weapon stays (10 s). Shield seen,
   in the wrong hand then; the hand and the switching are fixed since.
3. **Play As** (`tools/cast.py`, `cast.rs`): 2,239 characters, 3,961 looks, 991 with attacks of their own. Seen, with a map reload; now at once.
4. **Hits land with the animation** (`tools/animations.py`, `Combat::late` and `swings`): the button pays and shows, the hit comes at the
   animation's own marker. Rage, Fire and Ice too (`hits::When`). The abilities of Rage have an animation each.
5. **Powers of this server's own** (`tools/powers.py` -> `own-powers.json` -> `baked/spells.json`; `spells.rs`): 254 abilities.
   - Atomic, Electricity, Light, Earth, Mental, Nature, Gadgets, Sorcery, Quantum, Celestial, Munitions, Water, and 12 more for Ice.
   - Ten that were not DCUO's are gone again at the user's wish (see "The morning of 2026-12-29"). `runs_as` still lets one be made.
   - Every number (damage, cost, time, level) is ours. The generator refuses an effect that is not in the game and an animation that is not in
     the sets every hero has (BA101, BA108, BA143): others would not play, or twist a body they were not made for.
6. **How a hero moves** (`tools/movement.py`, `tools/stances.py`; `avatar::Ways`): movement type, flying style, standing, walking and running.
   - Sets of animations go into part 5. The fields used here at first were wrong; the right order is below, under "How the game picks an animation".
   - A set is offered when it moves at least 90% of a hero's bones.
   - Any of 757 animations (863 before parts of one were joined) plays once: ability `1_965_000_000 + place in the list`, made from one pattern row.
7. **Maps** (`tools/maps.py` -> `maps.json`): 281 more, at their own PlayerStart. They open like the safehouse and share one area server with
   nobody in it (port 20904). Logging in on one leads to Metropolis. The recorded start in Grodd's Lab is 2 m from its PlayerStart.
8. **Dev menu** (F9): Go To, Hero, Play As, Moves, Mission. Nothing but going somewhere needs a map reload.

## The morning of 2026-12-29
After the user's second session. In the installed `DCUO-Rebirth/`, checked by 119 tests and test programs, **not seen in the real game**.

1. **How the game picks an animation** (DCGAME.EXE 0xF64D40, read with Ghidra). The later set wins: 26 base sets (`BASEENGINE.INI`,
   `[Engine.BaseAnimSets]`), the women's set if part 5 field 6 is 1, then fields 24, 25, 26, 28, 29, 32 (only with field 6), 27, 45, 33, 30, 31.
   - The set of a single animation was in 32, which is never read for men: that is why 302 of them did nothing. It is in 33 now.
   - Standing and walking share 31 and 45: the walk covers the stance unless it would hide its idle (`Ways::order`). 30 belongs to characters.
   - START, LOOP and END are one entry. A row that goes on needs `word_0c` = milliseconds and `word_7c` = 2, or it stops after the first pose.
     The same was missing in every beam and channel of our powers.
2. **Loadout**: `100e0015` = S(list; 5 is the bar), 18 places. Nobody answered it (`hero::save_bar`). Logging in no longer refills empty places.
3. **Skill trees** (`skills.rs`, `tools/skills.py` -> `skills.json`): part 28, field 2 [1] is what can be SPENT (ours had the spent ones there).
   Buying is `100e0161` = S(1), [(skill, points)]; the answer is `100e0162 01` and the changed rows. Always 999. 174 lines; stats count
   in fights, 27 iconic powers teach an ability.
4. **Acrobatics**: the game starts these by numbers in its code: glide 417322, flip 416892, and 1045330 to 1045332 with something in the
   hands. No recording describes them, so nothing happened. Made from 475856 (`world/src/own.rs`), known to every hero.
5. **Combos** (`tools/powers.py`, `spells.rs`): `map_164` {-1: [next]} on the move, `set_18c` [-1] on the one that follows; the button is
   `integer_74` (1 melee, 14 ranged) with `word_70` (819690 tap, 819688 hold). 75 moves. The server takes one only within 4 s of what leads to it.
   Powers without combos leave states (Burning, Crushed, ...) that make other abilities hit half as hard again.
6. **Anybody anywhere** (`arena.rs`): enemies, dummies and companions on any map, made from people of the city, looking like anybody of the
   cast. Commands `spawn` and `spawn-clear` of the dev menu's port; also `bar`, `skills`, `setup`. **No buttons: the user put new F9 pages on hold.**
7. **Requests nobody answers** are written to the player file's `trace` table ("nobody answers ..."), five of each kind: the way to find gaps.
8. **Graphics** (`crates/ingame`: `graphics.rs`, `shade.rs`, `engine.rs`, `shaders/`, compiled by `tools/shaders.py`)
   - Low, Medium, High, Epic and a switch for each part, on the F9 page Graphics. Kept in `%APPDATA%\dcuo-rebirth\graphics.json`.
   - The game's depth buffer is swapped for one that can be read (INTZ). UE3 depth: distance = 10 * 0.999 / (0.999 - d).
   - Effects are drawn before the first see-through thing on the back buffer after the scene, so under the HUD. When the depth is wiped in the
     middle of a picture, it is copied first.
   - 1920x1080 on a GTX 1660 Super in the test scene: Medium 0.5 ms, High 1.2 ms, Epic 2.6 ms.
   - The engine's settings object is at 0x1FEFA30, values from +8, 0x508 bytes; 0x37A720(object, values, 0) takes new ones over. Only done
     for the program built 0x6B0FA230, with sensible values in it, on the window's thread. ShadowDetail -1 in settings.xml is the menu's highest.
   - Files `trying-effects` and `trying-engine` are there while something is fresh; if the game closes then, the next start leaves it out.
   - `COALESCED_*.BIN` is encrypted: not opened. `DEFAULTENGINE.INI` has none of the levels of the menu.
   - Not done: upscaled textures (needs a program that has to be downloaded first).
9. **Heroes whose power is gone** get the one the game was told it was (`creation::mend_power`).
- Ghidra 12.2 with Java 25 is in `%USERPROFILE%\ghidra`: `at.ps1 -Out name -At address,address` writes `out\name.c`.

## The user's third round, 2026-12-29
Seen by the user: "things work well", the graphics "look great".
1. **Depth fix** (`graphics.rs`): in the real game the effects ran without depth (`graphics.log`: "depth false"), so no corner shading, bounce or far blur.
   DCUO has another, empty depth buffer in use when the texts begin. Now the one with most of the scene counts. `SCENE_SECOND_DEPTH=1` makes the test scene do the same.
2. **Animation data** (`tools/motion.py`): every row of more than one turn begins with 24 bytes of range; FIXED48 ignores it, INTERVALFIXED32 uses it.
   All bones but the first are stored as the opposite turn. `tools/preview.py` shows animations in Blender (`animation-preview/`, DCUO's art: never share).
3. **The user's picks.** They always play with the Bane stance (BO103), so Idle Fidget 1 is Bane's; its hips are for a taller body (times 0.74). The other nine are not in that set.
   Atomic Re Imagined: Gathering Blast ATTACKCOMBOPARTC01 (ICO110); Power Drain ATTACKSHORTHANDHELDSPECIAL01 (BO110); Power Absorption, shield, ATTACKTELL01 (ICO257);
   Atomic Devastation, ultimate, ATTACKXADUSPECIAL01 (ICO209), orange aura first, hit at the end; Atomic Eruption, ultimate shield, MEGABLASTATTACK01 (ICO277), blast and
   group shield when the arms are fully out; Uncased Power, shield, IDLEFIDGET01 (BO103). Super jump (hold jump 3 s, flight): ACROBATICBOOSTENTER01, 02,
   FLYSPINABILITY01 without its spin, FLYINGAOE01 (ICO113).
4. Real-ESRGAN v0.2.5.0 is in `%USERPROFILE%\rebirth-build\upscaler-download`, downloaded with the user's OK, not run yet.
5. **Buying skills** (`skills.rs`): the live game leaves out the set number (`100e0161 11 id points`); only the recorded form was read, so nothing could be
   bought. Both work now, and every hero gets all skills once at login (`give`, table `skill_given`). Supersonic (3929) and Speed Force (3928) were
   always known and described; they are noted in `trace` ("movement boost") when the game asks for them.
6. **Flight and super jump, shown in Blender only so far** (`tools/flight.py`, `flight_set.py`, `flight_film.py`, `superjump.py`, `jump_film.py`): 13 loops,
   from frozen DCUO poses and mesh2motion (CC0, the pack of Zenith City). Wish of the user: Air Brake is also the wind-up into Boost.
7. `checks/all_tests.ps1` does not build the programs: `cargo build --release` comes before `pack.ps1`.
8. **Super jump charge on screen** (`ingame/src/charge.rs`, `ps_charge`): dims all but the hero, light lines run in, burst after 3 s. Built and tested in the test scene
   (`DCUO_CHARGE=charge,flash,time`), not installed: `charge::allow` is never called yet, the jump itself has to do that.
9. **Travel speed** (`avatar::take_pace`, table `travel_pace`): part 2 field 6 is the speed of flying/skimming/super speed (DCUO's own 16.875 m/s), field 7 running (7.5).
   The official server sent both again when it slowed a hero (9.643 and 4.286). Twice as fast by default, 1 to 5 times in F9, Hero; acrobatics stays.
   **Speed effects** (`ingame/src/rush.rs`, `ps_rush`): the layer asks the server `{"do":"pace"}` ten times a second. Installed, not seen in DCUO yet.
10. Still to do: flight and super jump in the game, the Atomic power, rain/wind/wet/reflections, sharper textures.

### Later on 2026-12-29: into the real game
- **Animations of ours load in DCUO** (seen): `tools/anim_file.py` writes a package, `tools/rebirth_anims.py` the two sets into `%APPDATA%\dcuo-rebirth\content`,
  the launcher (`play.rs::overlay`) puts that beside the game's files in the play folder. Places in part 5: 24/25 sets of the power, 26 DCHRANIMREB02, 27 the way to fly.
  Friends' computers have no such files yet: the tools are Python, and what they make must not be shared.
- **Camera** (`graphics::numbers`): c0-c3 is the world to the picture, c5 minus where the camera is; nearest 53 units (not 10). Only a c5 right after a real c0 counts.
- Making a state block puts Direct3D's own functions back into its table: `hooks::again` after each picture. Before, sharper textures never worked.
- **Weather, reflections, glass** (`weather.rs`, `sound.rs`, `ps_weather`): seen in DCUO, 3.6 ms on Epic. Glass is a guess by colour.
- **Atomic Re Imagined** (1979000001, runs as Atomic): `at`, `burst`, `aura` in `tools/powers.py`. Bar, beam and effects seen; stone skin (ATM_SHIELD_RSK) not yet.
- **Super jump**: layer `charge.rs` -> `jump-charge/go/stop` -> `devmenu::jump` (speed 0.02, then 7.5, 5, 3 times). Flight and jump NOT seen in the game yet.
- `checks/in_dcuo.py`: opens DCUO with a copy of the heroes, a virtual controller and pictures. The user wants to do the testing in the game: don't open it unasked.
- To do: materials in the Style screen, upscaled textures.

### Next- One animation from Mixamo as a test: the format of `AnimSequence` can be read (`tools/package.py`), writing one is not tried.
- People for the empty maps. 22 maps have no PlayerStart. Pieces only the female builds have are not in the list yet.
- On hold until the user says so: new F9 pages (loadout, skills, fights), more options in the hero creator.
- `backups/DCUO-Rebirth-tested-by-you-0500` is the last version the user played.

## The user's play test, and the round after it, 2026-12-29 before noon
All of it was looked at in the real DCUO (`checks/in_dcuo.py`, own server, copied heroes, muted), and installed at 11:55.
Backup of the version before: `backups/before-omni-*`; the one before materials: `backups/before-materials-*`.

What was wrong, and what it is now:
- **Steam sat in front of our controller functions.** With a controller in Steam's hands `gameoverlayrenderer64` writes itself into
  the exported `XInputGetState` of our layer, and the game never got to us (0 calls). The import slots of the game now point at inner
  functions (`pad::ours`, `hooks::redirect`). The system's XInput is still asked, so Steam's settings for the controller count.
- **Materials** are "vinyls" in DCUO: 827 of them (`tools/materials.py`). In the game: drag one into a slot, click the slot so that it is
  lit, "Apply ... to All", Save. Or per piece: the small icon on the piece, the arrows. Stone skin = field 39 of part 5 (`avatar::cover`).
- **Traits**: `tools/skills.py` dropped whole answers with a second name in a line. 15 skills of Flight were missing.
- **Flying animations**: DCUO only plays side and back moves with a weapon drawn. Own tree (`tools/flight_tree.py`), and `inside.rs`.
- **Omni flight** (`inside.rs`), places for the game made 1796186672 only; on another version nothing is touched. Tables: flying 0x1da31d8.
  - 0x538 (sort of way) is asked all the time, also on foot: there the hero is looked at.
  - 0x4f0 works out where to fly and look. Its answers are where it FLIES. Where the body LOOKS is +0xb0 (ahead) and +0xbc (up) of the
    way to move: only those are changed. 0x4f8 makes the body's axes out of them.
  - 0x340 is how much the camera turns; with a controller it turns along when flying aside. It is told that nothing goes aside.
  - 0x3e0 and 0x4e8 look right in the program and are never called for the player. Counting beats reading: `DCUO_COUNT`.
- **Boost**: hold the left stick (a tap starts and ends flying). The game only sets bit 2 at +0x7c and tells the server nothing. The layer
  tells it ("boost"), the server makes the hero 1.9 times as fast (33 -> 63 m/s). The fast slot of the tree is the boost, and the hero
  only seems fast to it while it boosts. It goes on until the stick is pulled back.
- **Super jump**: held back on the ground, gathers there, no more in the air. The hero can't start to fly during a move, so the layer ends
  the move (`cancelAbility`: table of pawn+0x724, 0x248) and takes off 0.5 s before the burst, because DCUO's take-off takes that long.
  No move may be played at the burst: it would pin the hero again. 136 m up.
- **Storm**: two passes (`ps_weather_*`, `ps_storm`), seven layers of rain, wind, spray, bolts; in Metropolis every second spell of rain stays away.
- **Chance in shaders**: `frac(sin(n) * 43758)` differs in the last bit from pixel to pixel and tears streaks apart. Now whole numbers (`mixed`).
- **Speed**: the picture smears as the camera really moves; the hero stays sharp where it is on screen (c19); no white ring any more.

Learned about checking:
- Every listener of the dev menu hears every answer. A check has to take the newest one: reading the oldest looked like a frozen server.
- The real game can be played hands-free: `"by_hand"` in a plan, own pointer (file "mouse"), own controller (file "pad"), `checks/quiet.ps1`.
  Keys that are held (W, Space) don't move the hero that way, so climbing with Space is not confirmed.
- `DCUO_WATCH=e0` counts who writes to a place in the hero (a hardware watch on its own process).

Open: the Traits page of our own powers is called "undefined"; the round icon of a material stays grey; a brake pose before the boost
is fed to the animations for 0.2 s but was not seen clearly; Super Speed and Acrobatics have no Traits page, they were never recorded.

## The roleplay round, 2026-12-29 afternoon and evening

What the user wanted: "dcuo FiveM": roleplay, open-world bosses, and everything as epic as it gets.

- **Order of making the lists**: `seats.py` -> `heights.py` -> `arenas.py`; `roles.py` -> `powers.py`; then `dcuo-world bake`. Into the
  content folder (private, never passed on): `rebirth_anims.py`, `boss_sounds.py`, `boss_vfx.py`, `space.py`, each with that folder.
- **City meshes** (`heights.py`): `StaticMeshCollectionActor` holds components and one 4x4 matrix each. Meshes of the same name differ
  from file to file: a file's own comes first. What ends in `_P` is only a plain block. Triangles come behind the points.
- **Thrown across the city** (`heights.rs`, `toss.rs`): the server picks a free arc and a flat place to land, the layer carries the hero
  along it. Dead ends: DCUO ignores a speed that is written; on the ground a hero is put back every update; `FastTrace` and
  `SingleLineCheck` always say "free"; other flags for the latter crash the game.
- **Smash through a building** (`smash.rs`, "smash"/`life.pierce`): bCollideWorld (0x400 at +0x80) off, straight on, on again. Only at
  boost speed and only while the stick is pushed: letting go stops the hero as suddenly as a wall does.
- **Up into space** (`space.rs`, `ps_space`): over 640 m nothing holds the hero. DCUO's own world ends at about 5240 m, so 5000 is the end.
- **Effects that never ended** (`effects.py` -> `effects.json`): a DCFX without `Duration` whose particles loop goes on for ever.
  `EARTH_EPICENTER` was one. `entity_cast.rs` now stops such a one after 2.5 s when it was only meant to flash.
- **Own effects in the picture** (`sprites.rs`, `ps_sprite`, `ps_lies`): billboards and decals that the depth of the picture hides. The
  hero is left out by its place in the world. `DCUO_BROKE` shows them in `checks/scene_picture.py`, `DCUO_SOLID` keeps walls whole.
- **Texture caches** (`textures.py`): places in `TEXTUREFILECACHE` are written in the game's own way, so a piece is found by its length.
- **Falling**: the game takes the speed away one update before it says that the hero stands.
- **The test's flight**: a tap on the left stick ends flying, holding it boosts.
- Sources: the user's Fab packs (Vefects Free Fire/Zap/Wind, MixedVFX, FreeFlameFx), copied out of their Zenith project, which is only
  read. Cracks and rocks are drawn by `boss_vfx.py` itself. Nothing was downloaded.

## Online play and DCUO RP -Dev-, 2026-12-29 night

**How it is built**
- One `dcuo-server` per player, all on the host's PC (about 100 MB each). The owner's is player 1 at 127.0.0.1. A friend's listens at
  127.0.77.N (`DCUO_HOST`), tells the game 127.0.0.N (`DCUO_TOLD`) and has its own player file, `%APPDATA%\dcuo-rebirth\crew\ID.sqlite3`.
- `crates/server/src/peers.rs`: the servers tell each other ten times a second over 127.0.0.N:20791 (`DCUO_PEERS=N`) where their hero is,
  how it looks, what it does, whom it hit. Another player's hero is made from a city person (body type 2) with the hero's parts 2, 5, 8
  and 15: a second body of type 0, the player's own, ends the game (0xC0000005).
- `arena.rs` (`Folk`, `Abroad`): everybody's villains stand in everybody's tables. Numbers are 20,000 apart per player. Position and health
  come from the owner's server, hits go to it. Of all players on a map the first one leads the bosses; they go for the nearest hero.
- `crates/together`: one TCP port (20780). Invite code = 16 random bytes + addresses. X25519 + HMAC with the secret, then ChaCha20-Poly1305,
  counted. Only the game's own ports and the F9 menu can be reached. Friends get builds over the same connection, checked by SHA-256.
- `rebirth/launcher`: the new launcher. `pack_rp.ps1` packs it. An open launcher gets a new build from the folder `DCUO RP -Dev-.new` by
  its UPDATE button; a friend's gets it from the host.
- `extras.rs` with `tools/sounds_recipe.py`: boss music and city sounds are cut out of each player's own DCUO. The list only has positions.
- New characters start at level 30 with every style, skill and ability, in Metropolis (`characters::everything`).

**Found on the way**
- The flight ceiling at 592 m is DCUO's own flight code, not a wall (`space.rs` lifts past it).
- A game says nothing while its hero stands: after 0.45 s of silence it counts as standing, or others see it slide away.
- Serde can't read maps with number keys inside an untagged enum: such a message was thrown away whole. Lists of pairs instead.
- Full-screen DCUO only draws in front. Two games on one PC: only the front one gives pictures, both keep running.

**Checked in the game:** a friend's game through the protected connection; first login lands in the character creator; two games at once with the
user on the host's hero: same Jinx, one health bar (user 2,791, friend 2,141 of 4,932), beaten on both, reward for both; super jump seen by the
other server from 0 to 106 m; a friend without our private files.
**Not checked:** a second real PC, a connection over the internet or Radmin VPN, Windows' firewall question, more than two players, being
thrown by a boss another player leads, the Update button over a real network.

## Checks
- `checks/overlay_check.cpp`: wraps Direct3D the way Steam does. The old layer crashes in it, the new one passes.
  Build: `x86_64-w64-mingw32-clang++ -O1 -static checks\overlay_check.cpp -o overlay_check.exe -ld3d9`, then give it `ingame.dll`.
- `checks/real_game_check.ps1 -MyHeroes`: opens the real game for a while, with a server and player file of its own, and takes
  a picture. It sends no input. 2026-12-29: open for 60 s at Character Selection, overlay and layer both loaded.
- `checks/all_tests.ps1`: every test. `checks/bake_and_test.ps1`: the baker, the lists and the server's tests.
- `checks/scene_picture.cpp` and `.py`: a small city drawn in the order UE3 draws one, with a HUD, at each graphics level; also another window size.
- `checks/menu_picture.py`: draws the F9 menu without DCUO. `checks/heroes_check.py`: opens a copy of the real heroes with the installed server.
- `checks/weapon_watch.py`: reads (never writes) whether the running game shows a weapon.
- Not checked yet in the real game: what the list above does not call seen.
- Backups of the player file and settings are in `backups/`.

## UE5 port: sizes measured 2026-12-29
- Drive C: 477 GB SSD, the only drive, 35 GB free. RAM 16 GB, GTX 1660 Super.
- DCUO 54.5 GB: textures 15.5, maps 13.2, models and other packages 6.7, sound 11.1, video 6.5.
- UE 5.8 is 28.8 GB. Fortnite is 64.3 GB.
- The package headers are standard Unreal 3 (version 648, licensee 6405). Nothing has been extracted, so it isn't
  known whether the contents can be read. If they are encrypted, stop there.
- DCUO's own art is for private use on this PC at most. Never share it, and never put it in Zenith City.

## Materials, songs, and everything for a friend, 2026-12-30

- **Materials that never showed**: DCUO's Style screen only puts one on what was lit up while "Apply to All" was pressed; it said "none" (-1) for
  every place. The menu's page Material (`wardrobe::put_material`, `made_of_now`) writes the record itself: up to three materials in `strings_c0`,
  one number per place in `integers_a0`. One that was only picked goes on the clothes when the Style screen is saved. "Everything" leaves out
  trinkets and accessories: on an aura a material becomes a lump as large as the hero.
- **The arrow that slid on** (`hooks::mouse_data`): with the menu open the game was told that there is no mouse data, so it read one event a
  picture and the rest came out for seconds after the hand had stopped (334 pixels in 4.3 s in a recording). Now the queue is emptied at once.
  The arrow is where the system's pointer is, and only follows the raw movement when that has stood still for 0.3 s (`menu::Arrow`).
- **Songs** (`rebirth/songs.json`, `doom.rs`, `launcher/src/songs.rs`): for tier II and up the server picks one (`Bosses::next_song`) and says it
  with the "doom" line, so everybody hears the same. {"do": "screen"} says whether the game shows the list of heroes; that is answered without a
  hero in the world. The files are cut and cleaned by the launcher and lie in `content/SOUNDS/MY MUSIC`. They are in no build.
- **DCUO's own music is quiet meanwhile** (`quiet.rs`): the sound device is at 0x21655d0, its table at 0x1dc6768, and place 0x298 of that
  (0x1179700) fades a group by its name. What it is told is multiplied with the player's own setting, so 1 puts it back.
- **The crew's own files** (`tools/crew_extras.py`, `tools/make.py`, `launcher/src/extras.rs`): the animations, characters and the sky stand on
  DCUO's bones and pictures, so a build only has what they are made from, our tools and a small Python, and every launcher makes them out of the
  DCUO on its PC (about 40 s). `pack_rp.ps1` does that once itself and fails unless all 24 files are the same, byte by byte, as those in use here.
  `extras/LIST.json` says what has to come out; `content/.made` what this launcher made. Files somebody changed by hand are left alone.
  New characters: put the model into `my characters` under its name, then `tools/custom_hero.py`.
- Checked: a zip unpacked into an empty place had all 76 files after 42 s; in two real games materials on both screens, a song for Mammoth (II)
  and Doomsday (V), DCUO's own for Jinx (I), the song on the list of heroes, DCUO's music at 0 and back.

## Real bosses, people, the crew, doors and effects of our own, 2026-12-30 (morning)

- **Bosses** (`villains.rs`, `bosses.rs`): 40 of them with their own sets of animations and 5 to 9 great moves each out of DCUO, no weapon that isn't theirs, and
  only those float that do in the game. After a throw it is with that hero in 1 to 2 s; after two in a row it turns on another player.
- **Shots** (`server/src/shots.rs`, `ingame/src/shots.rs`, sheet `SHOTS.DDS` by `tools/boss_vfx.py` out of Free Stylized Laser Beam and MixedVFX): beam,
  bolt, nova, breath, orb, fall, wave, aura, shield, in any color. The server says (number, kind, from, to, color, seconds, size, stream, whose) with the pace and
  tells the other servers; every game draws the same. `Stands::Lies` only takes a turn below 50: more is a wall.
- **Effects that never ended**: DCUO starts the effect of an ability by itself, from its row, and one-shots (0x10030008) can't be stopped. So
  (1) rows with an effect of `effects.json` are baked without it (`world/src/endless.rs`), the server switches it on and off instead ("glow"), or our own shot
  takes its place (`shots::draws`); (2) particles that live longer than the move are put out by the layer (`embers.rs`): `DeactivateSystem` 0x440350 and
  `KillParticlesForced` 0x440390 on every ParticleSystemComponent whose template (+0x224) the server named (`effect-parts.json`, `tools/effect_parts.py`).
  Two packages (PLY_ICONIC_01, POWSOR_GENERIC_01) stand in no file: `tools/effects_elsewhere.json` was read out of the running game.
  TintColors (+0x354) has one color for each emitter of such a component: DCUO's own effects could be tinted with that. Not used.
- **Another power**: the first time in a session the game kept the bar it had, for some powers. It is told again after 0.8, 2 and 4 s.
- **Knocked Down never played**: BITESHAKELOOP01 is a name the game takes for something else. `roles.py` has a list of such names (`SILENT`).
- **People**: 17 ordinary bodies walk (`citizens.rs`). The 567 passers-by of the recording only stand, a dozen in a row at some corners: 252 are left, 14 m apart.
- **Crew** (`crew.rs`), **doors** (`things.rs`: all layers lose their collision and nothing in the doorway holds the hero), **speed after a fight** (`ways.rs`: DCUO's own
  "leave the fight", 0xa93de0), **reflections** (`calm`, `surroundings` in `effects.hlsl`).
- Checked in two real games side by side: shots, gloves, shield, aura and lightning on both screens; Reign against both; a door opened by one and walked through by both;
  "Go to Them"; people on the street. In one game: every ability of every power but Fire's from the seventh on, 27 iconic ones, all 44 roles.
- Not checked: Fire's abilities from the seventh on, combos one by one, more than two players, a second real PC with this build.

## GitHub, a display of our own, and everything for playing a role, 2026-12-30
- **Private project** `dcuo-rp`: this folder is its working copy (`.gitignore` names what may go up, everything else stays). `sync.ps1` gets and sends,
  `tools/share_check.py` refuses game files, songs and private things, `.github/workflows/final.yml` builds, tests and publishes the final build, `final.ps1`
  fetches it (the launcher runs it by itself where the project is around it: `update::bring_final`), `make_final.ps1` makes one on a PC.
  A brand-new GitHub account waits a long time for its first build machine: until then `make_final.ps1`.
- The final build has no `extras` (animations, effects, characters): see "Everybody gets the crew's own files" at the end.
- **Display** (`ingame/src/hud.rs`): DCUO writes its display over the finished scene. `graphics::draws` sees the first thing drawn through on the
  screen after the scene, and there the two upper corners are copied; at the end they are put back, so DCUO's own is gone. Whether it was there is
  read from eight dots of its frames, which are the same on every background (measured at 1908x1011, as shares of the height). Read back three
  pictures later: asking at once would stop the graphics card.
- The small map in the cities is made of `heights` (`City::around`, 3 m a point); elsewhere DCUO's own stays in our frame. North is x, east is y.
- **Bosses on other maps** (`server/src/lineups.rs`, `bosses::next_in_line`): nobody measured those maps, so they come down where the hero has walked.
  The layer says whether it is on its feet: `PHYSICS` of the body is 1. (`inside::hero` says it flies as long as flying is its way to move.)
- **Friends hold each other** (`server/src/social.rs`, `ingame/src/carried.rs`): the holder's server says whom and how; the held one's layer puts its body
  there, and every server shows it to its own game at the holder's place (`put_in_place`), so nobody sees it lag. What its game says of how it moves
  must be "stands": the game leans and turns whoever flies. A body's `PLACE` is at its feet. A throw is a boss's strike without damage.
- New moves (`tools/roles.py`, `LATER`): their carriers come after all others, so no older move changes its own. `REACTROOTSHAKE01` hangs limp;
  `LIFTSTAND01` at 0.4 s has both arms straight up.
- A pose without an end of its own goes on for up to nine seconds after it is over: `role_over` then plays "Stand Up" (`FOR["ends"]`).
- **Wheel, phone, jobs**: `ingame/src/wheel.rs`, `phone.rs`, `jobs.rs`, `server/src/jobs.rs`. Icons: Phosphor Icons (MIT), `look::icon`.
- Up and down on the controller's cross belong to the game when pressed for less than 320 ms: it gets them when they are let go.
- The layer tells the server's answers apart by their names (`link.rs`): what comes as `pace`, `screen` or `ground` is no state for the menu. A test keeps those names out of it.

## Day and night, a power bar and boss fights of our own, 2026-12-30
- **DCUO's display is as large as the window is wide**, whatever its height: all places in `hud.rs` and `bar.rs` are shares of the width now. (They were
  shares of the height, so in a 1920x1080 picture ours never came.) The dots that tell whether it is there hold from 800x600 to 1920x1080.
- With a smaller window DCUO goes on drawing on its large picture and shows its upper left part: `Present` says which (`graphics::picture`).
- **Power bar** (`ingame/src/bar.rs`, `server/src/bar.rs`): the pictures are cut out of DCUO's own bar in the finished picture, everything around them is
  ours. The server says seconds left and the share of a supercharge. The bar stays DCUO's where there is no health bar: abilities are put on it there.
- **Boss fights** (`ingame/src/fight.rs`): letters are Bebas Neue (Open Font License). DCUO's plate for who is aimed at lies in the same place and goes
  while a boss fights.
- **Time** (`server/src/daytime.rs`, `ingame/src/clock.rs`): the host's server has an hour for each city; the others hear it in its `State`. The layer
  shows what the server says in `time` ten times a second. Only player 1 may change it.
- **Light** (`ps_night`, `ps_day`, `ps_lit` in `effects.hlsl`): DCUO's light is painted onto the cities, so a thing's own colour is taken as how bright it is
  among what is around it (`ps_around`, `ps_wide`), and is lit anew. Lamps: `tools/lamps.py` finds them in the maps by the names of their meshes
  (`EPRPMET0113` is the street lamp); the 16 nearest shine. Skies: `tools/skies.py`, both from Poly Haven (CC0): "Rogland Clear Night" by Greg Zaal,
  "Kloofendal 48d Partly Cloudy (Pure Sky)" by Greg Zaal and Jarod Guest.
- **DCUO's own rain in Gotham** is an effect that hangs on the hero (`FXENVGEN111_FX_RAIN_PLAYER`). By day it is hidden with DCUO's own function for that
  (`embers.rs`, 0x3315d0). Ending it (0x440350) makes DCUO throw it away, and it doesn't come back at night.
- **The freeze**: `engine::tick` applied its settings with its lock held; applying them can change the window, and Windows then sends the game the same
  timer message again while it is at it. It only tries the lock now.
- **The roll**: DCUO moves a hero by the root bone of an animation. Ours had none, so it rolled on the spot: `roles.travels` gives it the way of DCUO's own.
- Checks: `DCUO_SNAP` has a keyboard (`hold` in `in_dcuo.py`) and an hour (file "hour") of its own. A window behind others takes no keys until it is told
  it is in front (WM_ACTIVATEAPP). DCUO remembers window size and full screen for all games on a PC: checks start with `-ResX= -ResY= -windowed`.

## A player as a boss, and styles to move, 2026-12-31
- **Forms** (`server/src/forms.rs`, `ingame/src/form.rs`): the hero gets the body, the sets and the tree (size) of the boss, eight of its moves and its
  health (`boss_form` keeps the hero's own and gives it back, also after a crash). `State.plays` tells the others; with it they make the body anew.
- **Who can be locked on to**: only somebody whose side (field 8 of part 5) everybody fights: `0x1b85`, which the city's enemies have. A villain's
  side `0x91b` is not enough: such a one has a yellow name and nobody can aim at it. `peers::person` gives a boss, and the friends in a boss's
  game, the fields `WHAT` of the one of the city they are made from.
- For each other they are people of the arena (`arena::played`, `arena::against`, `busy` = 3), with one number per player. Such a one is never "gone":
  another player gets up again, or comes back to the map.
- `store::regenerate_health` leaves a boss alone.
- DCUO's keys, read out of its `DCPlayerInput`: Tab and LB lock on, Q the next one, Shift and RB block and roll. In a running game
  `DCTargetingModeCharacters` + 112 is whom one aims at, `DCCameramanTargeted` + 1084 whom one is locked on to, a class's parent is at 0x5c.
- **Blocks and heat vision** (`tools/roles.py`, `BLOCKS` and `EYES`): sets with just that in them, in the places 31 and 33. Place 32 is only read for women.
- **Zoom** (`ingame/src/camera.rs`): `kMaxZoomFactor` of `DCPlayerCamera` (+2032) is 3 in DCUO.
- **Heroes and more villains** (`server/src/legends.rs`, `ingame/src/picks.rs`): 78 of them, each with a body of `cast`, sets, looks and 4 to 8 great moves
  like a boss's; `USUAL` fills up the bar. Most bodies have no name in DCUO's files: who is who was seen in the running game. `good` ones are nobody's
  enemy (`forms::villain` leaves them out), so another player fights them only as a villain.
- DCUO's effects for its iconic heroes are the packages `DCFXICOHRO_*`, for its villains `DCFXICOVIL_*`. Run `tools/effects.py` after naming a new one: it finds
  those that never end. A move shows them in the aura's place and takes them away again (`villains::lasts`, `Form::burns`).
- A move with its own hero as its target turns the body to the north of the map. Its target is whoever it is for, or nobody (`Form::faces`).
- Not usable: `ICO162` (Trigon) and `ICO206` (Cheetah) as sets of a body. Their idle hides it in the ground.
- Heat vision: DCUO's beam where it has one, else a flat sheet of heat (`Kind::Heat`), never both.

## The silver surfboard, 2026-12-31
- **Moves** (`tools/surf.py`, film: `tools/surf_film.py`): the eight animations of DCUO's tree for skimming (`DISCFLY...`), posed joint by joint in the set
  `DCHRANIMREB60`. Three poses are measured on models the crew picked: riding ahead, the boost and the dive. A joint goes no further than in nine of
  ten pictures of DCUO's own moves (`ROLLS`, `TURNS`, `BENDS`): without that, arms looked broken. Arms are told from the chest, hands from the forearm.
- **The board** (`ingame/src/board.rs`, `ps_board`): DCUO hangs a disc of light (`FXGEN105_FX_SKIMMING_DISC`) on each foot. Where both are is where the
  board goes; with the feet over 52 cm apart the discs are hidden. So every player's board is drawn from what their body does, and nothing about it is sent.
- Its shape is `VFX/BOARD.BIN` in the content folder (`tools/board.py` takes it out of a .blend): it is in `extras`, not on GitHub. Without it the
  layer makes a plain one.
- `{"do": "surf"}` hops on and off; the wheel has it.

## Energy, a power of our own, 2026-12-30
- **Nobody needs files for it any more** (2026-12-31): the layer draws its pictures (`ingame/src/energy_art.rs`, one sheet of 2048 dots) and makes its sounds
  (`ingame/src/energy_sounds.rs`, three of each) by itself, in the background, about a second after the game starts. `VFX/ENERGY.DDS` and `SOUNDS/ENERGY` in
  somebody's content folder are not used any more; `tools/energy_vfx.py`, `tools/energy_sounds.py` and the Kenney pictures they needed are gone.
- **How loud** is F9, "Energy sounds", apart from "Sound" (rain, wind, speed). `sound::plays` gives a number, `sound::ends` fades that one out: the beam's
  sound is longer than the beam.
- **Other players see and hear it**: `looks.rs` keeps every line for 1.2 s in what the server says of its hero (`peers::State.looks`), the others' servers give
  it to their layers with the pace answer (`looks`: number, player, angle, line), and `energy::others` counts each number once. It happens at that player's
  body: of all bodies of the hero's own class the one nearest to where the player is (`energy::theirs`); while there is none, at the place the server says.
  Their picked colour is `tint::colour_of`. An older build just doesn't show it.
- Whoever aims at nobody while looking up or down: only their own game knows that, the others see the blast or beam go straight ahead.
- To look at it without the game: the tests `draws` and `every_picture...` write what they make into the folder DCUO_ENERGY_FRAMES.

## Everybody's power in everybody's own colour, 2026-12-31
- The layer says the colour with every question for the pace (`dye`), the server puts it into `State` (`dye`, `power`, `idle`: seconds since the power was
  used), and hands everybody's to its own layer as `dyes`. A build without that shows the others' powers as DCUO made them.
- **Whose effect it is** (`whose.rs`): what hangs on a hero is that hero's. Another player's hero is a person of the city for the game; it is known by its
  number (`peers::number_of`), which the layer looks for in the first body that stands where that hero has to be (graphics.log: "a body has its number at").
  What flies loose or hangs on an enemy: whose power it is made for by its name (`POWERS`), who used one in the last 4 s, and who is nearer (`caster`).
  With nobody else on the map everything is as before.
- `tint::colour_of(player)` is for effects the layer draws itself.

## The ram works on giants and bosses too, 2026-12-31
- `near` in `server/src/ram.rs` says how many times as large as anybody somebody is (`Person::large`, from the name of its tree); the layer holds
  a giant at its middle, further off and further aside (`ram.rs`). A player who is a boss still only takes the blow.
- Whom a hero carries goes to the other servers (`State.rams`, `ram::others`): so everybody can carry the bosses another server leads.
- `bosses.rs`: the fight goes along with a boss that is carried (`Here::rammed`); thrown farther than `REACHES` it comes back by itself.

## Healing with Energy, 2026-12-31
- `Renewal` (1980001406, the seventh move of our own Energy): 30 % of the health at once, 4 % a second for six more, and `rescue` (25 %) on top for a hero with less
  than `NEARLY` (35 %) of its health (`spells.rs`). `Store::new_moves` teaches a hero at login what its own power got since it took it, and puts it on the bar
  where there is room.
- DCUO casts no power from places 7 and 8: they are for a trinket and a soda, and a power there is drawn crossed out. So the server says what lies there
  (`bar::casts`), the layer draws it with a sign of its own (`form::CASTS`) and asks for it on the key or button (`cast-place`), and the fight does it as if the
  game had asked (`game.rs`, `Activate::of`). The key still goes on to DCUO, for its chat. Seen in the game: pose, light, cooldown and the cost.

## Prompts one sees, 2026-12-31
- `ingame/src/shout.rs` draws the boost's, the launch's and the Speed Force's prompt (big key, lightning, a ring that fills). Doors and people keep the small one.

## The Wardrobe, 2026-12-31
- DCUO's Style screen stays; **F5** (again: closes it), the phone's Style, Wardrobe and F9, Hero open our own (`ingame/src/wardrobe.rs`, `server/src/closet.rs`). DCUO has no names for most pieces that
  one could read: they are made of the file names with `closet_words.rs`. Pieces whose names begin alike and that cover four places are a **suit**.
- What is picked is worn at once and told to everybody. `closed` puts the hero back as it was unless it was kept; outfits are in the table `closet`.
- `camera.rs` (`dressing`) brings the camera in front of the hero while it is open. The mouse turns the hero's camera, not the hero.

## Fights in the air, 2026-12-31
- With an enemy within 45 m whom one looks at, and flying, the hero is in a **duel** (`ingame/src/duel.rs`): it flies slower the nearer it is (`share`, never
  slower than 34 %), turns to the other, keeps up with who flees, and a blow for close by takes it to arm's length (`LUNGES`). Q, or looking away, ends it.
- The layer says who that is with the pace ("duel"), the server reaches 2.5 m farther for that one and hits it first (`server/src/duel.rs`).
- Without the screen: graphics.log, lines "duel: ...".

## Under water, 2026-12-31
- **What DCUO has**: each water is a `DCWaterBorderActor` with a flat mesh one walks on (`MMET101_WATERPLANE_001`, `MGOT101`). Nothing is below it: walls and
  rocks of the shore end 7 to 8 m down. Metropolis' sea is at -29.3 m, below the dam -340.2 m, the lake in the park -11.7 m; Gotham's sea -13.1 m, the park's
  stream -7.2 m. The sea's mesh goes on under the land, so where water really is comes from `heights.json.gz` (`server/src/sea.rs`: what is connected with the
  edge of the map; how far it is to land, a byte per 12 m). The ground of a beach is in none of that: there the sheet dips, which `tools/sea.py` reads from its mesh
  (`beaches.json.gz`). Up to 36 m in front of a beach nobody can dive (`shallow`), DCUO's own sand is under the water there.
- **Going in**: the sheet's collision is switched off (`things::loose`) while the hero dives, is under water or comes out (`ingame/src/water.rs`), only in that player's game.
- **Swimming** is flying for the game. `{"do": "swim"}` makes any hero a flyer with the set `DCHRANIMBA141` (Wonder Woman of Flashpoint: DCUO's own swimming
  moves, a direction each) at 62 % of the speed; what was picked in F9 is untouched and back above water.
- **The look** is `ps_water`: surface from below, light shafts, caustics, bubbles, a ground of sand that goes down from the land. The ground is only drawn; `water.rs`
  has the same formula (`below`) and keeps the hero above it. Change both together.
- A new shader needs its .cso beside effects.hlsl (`tools/shaders.py`) and its name in `shaders!` in `shade.rs`; one a card may refuse also in `EXTRA`.
- **DCUO's own way with it**, seen in the game: a slow hero floats chest deep in the sheet (`DCWaterBorderActor.bAllowSwimming`), and while it does the game puts it
  back up. And something else blocks 1.3 to 1.5 m below the surface, from both sides, that is no `DCWaterBorderActor`: `Move` stops there, `SetLocation` doesn't.
  So the hero is *placed* through (`things::place_at`): down with E or by steering down in flight, up when the player steers up (`steers`: jump, or ahead with the
  camera up). It stays 4 m down (`LEVEL`, `DOWN`), because the camera is stopped by the same thing.
  In a fight the game doesn't let a hero start to fly: then `drives` swims for it, slower, with the same keys. It keeps the speed it came with (`rush`). Switching on flight lifts the hero at first; for 1.3 s it isn't let up.
- Without the screen: graphics.log, lines "water: ...".

## Skies of DCUO's own, houses with lit windows, and blur, 2026-12-31
- **Skies** (`ingame/src/dome.rs`): DCUO's skies are pictures of 2048 x 2048 with the zenith in the middle and the horizon at 0.455 of the width. The layer reads
  two of them out of the player's own game while it runs (`DCGAME/COOKEDPC/TEXTUREFILECACHE/SKYBOX*.TFC`): the moonlit night for Metropolis, Dakota's for Gotham by
  day. They are found by how long they are packed (`PACKED`). None of it is in this project. Where a game has other files, the painted sky from before is there.
- **Gotham by day** (`ps_day`): sun, sky light and haze have the numbers of Dakota's map (`MADV143`). Blue light on warm stone makes grey, so in the shade the
  light is golden on the sun's side, blue on the other, and the houses' own colours are stronger. Green, purple and pink stains of DCUO's painted light are taken out.
- **Hours** (`ps_hour`, `clock.rs`): Metropolis by day was the same picture from morning to afternoon. Morning and noon have a light of their own now; the sun
  over Gotham is low in the morning and the evening.
- **Windows at night** (`ps_night`, `homes`): `assets/houses.bin` says which 6 m square belongs to which house, and how high its roof and its floor are
  (`tools/houses.py`, made from `heights.json.gz`). Windows are counted by house, floor and room, so they stay where they are. Roads, trees and bridges have none.
- **Motion blur** (F9, Graphics): at any speed on foot; in flight, super speed and skimming only what was there before.
- **The sky keeps up** (`shade.rs`, `Camera::read`): two kilometres from the middle of a city the game's numbers for the camera are some hundredths off, a little
  differently for every way one looks. The layer took those for no camera at all and painted sky, windows and blur with an older one in three pictures of four.
  The log counts it: "camera: N pictures, the game's turned in A, ours in B" (`keeps_up`).

## Lanterns Light, a second power of our own, 2027-01-01
- Made the way Energy is: numbers in `tools/powers.py` (1_979_000_003, abilities 1980001500 to 1507, eight moves), `look` tells the layer which one it is,
  `server/src/looks.rs` passes it to this player's layer and to the others', `energy.rs` plays it. The set names no effect of DCUO's. Body animations are DCUO's own.
- **What is drawn**: `ingame/src/constructs.rs` makes thirteen solid things (fist, hammer, gun, chain link, cage, battery, jet, engine, wagon ...) as triangles when the
  game starts; `lantern.rs` says where they are and when; `ps_light` in effects.hlsl lights them: bright edges by each face's own
  measure (`u, v` in units and how wide and high the face is), light running through, a white edge where a thing is just growing. `shade.rs` draws them after
  the boards and before the flat pictures. A card that refuses the shader shows the flat pictures only.
- **Places 7 and 8** of the bar are ones DCUO casts nothing from: the layer asks for them (`cast-place`).
- **How long** a cage stands is the move's `hold`; for the gun it is from its first to its last shot.
- Ten sounds more in `energy_sounds.rs` (12 to 21), made by the layer itself. F9, "Energy sounds", is their volume too.
- Colour: `tint::colour()` and `colour_of(who)`; green where nothing was picked.
- Pictures without the game: the test `draws` writes what would be drawn, solid things under "solids".
- **The ring** (2027-01-01): whoever has this power wears one on the middle finger of the right hand, all the time. `tint::lanterns` knows who that is from what the server says
  of everybody's power anyway (`dyes`), so the server needed nothing new and others see it. `energy::finger` works out where it sits from four bones of the hand, `constructs::band`
  is its shape, `lantern.rs` draws it and its glow (`solids`, `shines`). Same colour as the power. None as a boss or in a car. graphics.log says "fingers None" if the game
  doesn't have those bones.

## Streets, people and cars, 2027-01-01
- **Where one walks and drives** (`server/src/streets.rs`) is worked out from `heights.json.gz` when the first hero comes to a city (0.1 to 0.3 s): ground is
  what hangs together in steps up to 0.4 m and is large; a sidewalk is ground with a road 0.2 to 0.4 m lower within two squares; the walks by the water are
  those at -2.1 m; a road lies between two sidewalks, goes straight on over crossings, and is at least 90 m long. 400 km of lanes in Metropolis, 180 in
  Gotham. The test `people_have_sidewalks_and_cars_have_roads` draws a map of it into the folder `DCUO_STREETS`.
- **People** (`citizens.rs`): 36 around a hero, only on sidewalks and by the water. They follow the sidewalk round the corner. They used to take the highest thing of a
  square for the ground, so they climbed awnings and benches, and any wide flat roof passed for a street.
- **Cars** (`traffic.rs`): up to 44 around a hero, moved by the server ten times a second while the layer asks for the pace; crossings have a green
  time for each direction. `said["cars"]` are whole numbers, `State.cars` gives them to the other players, whose cars count as being in the way.
- **What they look like** (`ingame/src/cars.rs`, `ps_car`): made by the layer, like the surfboard drawn over the picture and hidden by its depth. Nothing of
  them is an object of the game: one walks through a car that stands. Without the game: the test `draws_a_picture` with `DCUO_CARS`.
- They go with the switch for people on the street.
- **Bumping into people** (`ram::bumps`, with the pace): from 13 m/s up to the speed of a ram, whoever is in the way of the hero is knocked aside and hurt a little, and so is
  whoever is in the way of a flying car (`Traffic::flies`). Each at most every 1.6 s; nobody who is another player.
- **Walls below the speed that goes through them** (`smash::HARD`, 16 m/s): the server still says whether there is one; `sprites::dents` leaves cracks as large as that was fast.
- **A car that is hit** (`strikes`, `fling`, `tumbles` in `traffic.rs`): a hero faster than 13 m/s, a great blow (`State.blows`) or another flying car sends it off; it falls, bounces
  off walls, rolls onto a side, lies there for 14 s and is gone. Its word then has 18 numbers instead of 10: speed, roll, spin, how often and how hard it was hit;
  the layer flies it on between two words and plays `sprites::crash` and the sound `CRASHES` at every new hit. Two cars that stay in each other at a crossing: the newer one goes.
- **Bodies fly** (`server/src/bodies.rs`, `Goes::sends`): whoever is bumped into, stands by a great impact, or is struck down goes through the air, bounces off houses, slides and
  gets up again (or stays down). `ram::carries` says where each is, so `world_push` and the bosses treat them as somebody carried. Who lies dead is kicked along. No giants, no players,
  and only where there is a map of heights.
- **Things on the sidewalks** (`THINGS`, `places`, `stands` in `traffic.rs`; kinds 5 to 9 in `cars.rs`): cans, cones, crates, newspaper boxes, cartons by the road. Each square of 8 m has
  its own, worked out from its numbers alone, so all players have the same and only what flies is told to the others. From 5 m/s on they are kicked away, and stand again after 75 s.
- **Nobody stays stuck** (`ingame/src/unstick.rs`, `City::past`, `City::up_again`): whoever wants to go on and doesn't (0.3 s in the air, 0.9 s on foot) has the server look at
  the map of heights. Nothing there, or only something low such as a planter: the hero is brought past it. A house or a tree there: it holds. Who has tried three directions for
  3.5 s in one spot goes back to where it last got on well; who falls for 2.5 s and is below all there is around is put on the nearest free ground. Not while anything else moves the
  hero, and the first and the last only where there is such a map (Metropolis and Gotham). `graphics.log`: lines "unstick:".
- **Wardrobe**: DCUO's creator gives a hero four colours for the body (skin, hair, eyes, and the pattern of special skins such as a leopard's) and three for the clothes, and every place names three of those of the
  clothes, hair and skin too, although they don't take them. So a colour is called after what is worn and has it (`Look::changes`).
- **Boss sky under water**: `doom::Shown::under` takes it away as the camera goes under.

## Everybody gets the crew's own files, 2027-01-01
- What was wrong: friends saw T-poses, no custom walk, no roll. GitHub's `final.zip` has no `extras` (it must not), and the launcher looked for
  them only in its own folder. So after the first UPDATE from GitHub nobody had them any more, and the host could not pass them on either.
- Now the pack lives beside the settings (`%APPDATA%\dcuo-rebirth\extras`), where no update touches it. Whoever joins says which one they have
  (`Me.pack`), the host answers with its own if that is newer (`Talk::Pack`, `Answer::Pack` in `crates/together`), the launcher fetches it, makes
  the files out of the friend's own DCUO ("GETTING THE ANIMATIONS...") and joins by itself. Measured here: 114.5 MB in 2.5 s, 42 files made in 65 s.
- `LIST.json` has `at`, when the pack was made: the newer one wins. `pack_rp.ps1` makes a new one when a tool or a list in it has changed, and only
  on a PC that has the folder `my characters`. So the PC with the crew's packs has to have run UPDATE once before it hosts.
- `final.ps1` finds the launcher under whatever name its folder has (`-Beside`).

## 2027-01-01: swinging, scenes, buildings, a suburb, cars (our own systems beside DCUO's)

- **Walls and ground**: DCUO keeps houses and streets in Havok; UE3's own `Move`, `FastTrace` and `SingleLineCheck` don't see them. RVA `0xcbbdc0`
  does a real cast: `fn(out at*, out normal*, to*, from*, u8 actors, extent*, info*, i32 flags)`; the extent's length is the ball's radius. It crashes
  while a map loads, so `walls.rs` looks first whether base+0x2162c30 -> +0x1e8 -> +0x88 is there. Use `walls::cast/under/slides`.
- **The game moves a hero several times a picture.** Whoever moves the body itself (swinging `swing.rs`, driving `scene.rs`, others `follow.rs`) puts it back to
  its own place every time. The own hero's last step has to be `things::shift`: `place_at` every picture leaves the camera behind. `shift` stops at the
  ground, so a seat must never be in it.
- **Body sizes** hang on `BoneScale` of the tree: SMALL 0.85, MEDIUM 0.95, REGULAR 1.0, STRIKER 1.075/1.13, ACROBAT 1.2/1.365.
- **Others while they swing, crawl or drive**: their own game says 20 times a second where they are (`web-at`), and `follow.rs` plays that 0.2 s later. Their body
  is another class than the own one, so it is looked for as `ram::find` does.
- **Scenes** (`server/props.rs`, `ingame/scene.rs`): props, houses and cars are text in `KINDS` (boxes, round pieces, roofs), rooms in `ROOMS`; no files.
  Each player's own are in the player file (`scene`), and the others' servers hear of them in pages once a second. Drawn with `ps_built` and a depth
  surface of our own; cars, boards and webs ask that one too. Heroes are pushed out of them (`pushed`), people of the server are not.
- **Buildings** (`tools/venues.py` -> `venues.json`): DCUO's houses are solid. The elevator goes to a room that we build on a real flat roof, so there is a
  real floor. The suburb is land of our own (next section).
- **Spawner**: `spawn`, `spawn-edit` (`who`, `follow`, `moves`, `at`, `yaw`, `gone`); who comes along flies, runs or leaps as in `arena::gets`.
- **Driving**: `scene::rolls` and `drives`, over the real ground. The car is a prop until somebody gets in.
- **Friends without our animations**: the host gave its pack only to who had an older one. Who builds here too had a newer one with other files in it, and got
  nothing. Now everybody has the host's pack. `has_file` of a server looks at the files of the PC it runs on, the host's.
  After new moves: `tools/rebirth_anims.py`, then `tools/crew_extras.py` (or `pack_rp.ps1`), or friends don't get them.
- Every list in `LISTS` is in order of the alphabet, and a new field of `peers::State` needs an example in its test.
- **Our own camera** (`ingame/view.rs`): the scripts ask `DCPlayerCamera.UpdateViewTarget` once a picture; the function's own pointer (`UFunction` +0x104) leads to
  ours now. The view target's place is not enough: the picture is made from `vEyePosition` (+0x63c), `rEyeRotation` and six directions behind it, and once more
  at +0x804. The game gets its own numbers back before it goes on, or it drifts. Driving and the free camera use it. Hidden bodies are walls for a cast: see `wall`.
- **Cars**: `tools/vehicles.py` makes them out of DCUO's `DVEHMEHnnnn` on each PC (`VFX/CARS.BIN`, never passed on). `VFX/BATCAR.BIN` is the crew's own and comes with
  the extras. Who rides is hidden with `AActor::SetHidden`; a passenger says `scene-ride` with the kind `with`.

## 2027-01-01: land of our own, the suburbs

- **Land** (`ingame/land.rs`): flat pieces out of `venues.json` (`land`), anywhere, also far out over the sea. Two things hold on it. `walls::CAST` has ours before it, so cars,
  webs and the camera know it. DCUO's walking doesn't ask that: Havok moves every hero with a body of its own (`hkpCharacterProxy`, body +0x4ec; its speed +0x60, its
  shape +0x80, that one's place +0x120, all in meters). After every step `holds` puts the hero back on top, says WALKS, and stops that body too. Without the last it goes
  on falling and takes the hero along half a second later. Walking, running and their animations are then DCUO's own.
- The server hears of Havok's body, not of ours: who sits in a car slowly sank for it. `strays` sees that, and `place_at` (not `shift`) takes that body along.
- **The suburbs** (`tools/venues.py`, `suburb`): streets, houses, shops, park and signs, 1605..2055 by -1835..-1385 in Metropolis, and a road to it from 1219, -1400. A kind
  that begins with `=` says itself how it is made, so a place can be changed without touching the program. It is written into `heights.json.gz` too: DCUO's minimap and the
  server know the houses from there. After `tools/heights.py`, run `tools/venues.py` again.
- **Signs** (`goes`, `says`) take one somewhere, also in a car, and also from the bridge above them.

## 2027-01-01: waypoints on the crew's map
- `waypoint.rs`: one waypoint at a time, of one map, only in this player's layer. `crew::page` picks it with a click (a place or its name, otherwise the spot itself),
  `crew::ways` with a button for every place, the nearest first (that is also the way with a pad). Villains and friends take it along when they move.
- It ends within 20 m over the ground and 45 m up or down. A spot without a name is as high as the highest thing there: `City::top` turns the picture's bytes back into
  meters, so it has to change together with the server's `heights::City::picture`.
- The light is the jobs' one (`jobs::light`) in another colour, up to 300 m high and wider from far away.

## 2027-01-01: the new look, rain, bottles, rooms, the hook

- **Look** (`shaders/effects.hlsl`): `ps_surface` (floors and walls of their own stuff, reflections), `ps_film` (film-like colors; lifts what is in the shade), `ps_model` (paint, glass and
  wet on our own models), lamps and headlights that light the street. A card takes 4096 steps in one effect; a longer one is refused and then there are none at all, and the game ends.
  `tools/shaders.py` counts them now and says so.
- **Rain**: `pond.rs` keeps a square of water around the hero that feet and wheels push (`ps_waves`). The host picks the weather for everybody (F9 Graphics, the phone): rain and storm also
  show for who has weather off. Dots on people are gone; wet is darker and smooth. A day lasts two hours.
- **Bottles** (`bottles.rs`): Brainiac's bottles are hidden and let everybody through, by the names of their meshes. The `MINITILE` ones are the street: they stay. DCUO tore some of the
  buildings out of the ground, so there was a crater below, open to under the map: `tools/craters.py` finds all 115 and
  `tools/venues.py` lays street of our own over them (`craters.json`). Hidden and `lets_through` is not enough: Havok
  keeps a body of every piece, and heroes bump into that (`takes_body`: DetachFromAny in Gotham, SetRBPosition far below in Metropolis; both work).
- **Fields of a hero's part 5 go in the order of their numbers** (`avatar.rs`). The cover (39) stood before 24..38.
- **Styles on anybody, Plain Body** (`bare.py`, `wardrobe.rs`): only those in `SAFE` have a plain body. NOT seen working yet. 22 famous capes are styles now (place 16).
- **Open:** spawning and sending away some fifteen people within half a minute closes both games (0x1401ca910), with an older layer as well, and in their own suits.
- **Fighting friends** (`spar.rs`): the server's half, off, without a button and not tried in the game.
- `firm.rs` keeps fast flyers out of the ground, `hook.rs` is the grappling hook, `view.rs` the camera, `together/fast.rs` a quicker lane for what friends see.
- `MODELS.BIN` is another kind now (MDL2): the layer and that file have to be from the same day.

## 2027-01-01: people on the sidewalks fly, prompts, colors of auras (not seen in the game yet)

- **People on the sidewalks** (`server/src/citizens.rs`, `hit`, `blown`): whoever is hit by a hero faster than 13 m/s or by a flying car flies off (`bodies.rs`, as enemies do), lies for 3 s, gets up and
  runs away for 7 s; those around run too. They keep their looks, because it is their own body that is moved. The passers-by of the recording (`city::standing`) fly as well.
- **Prompts** (`ingame/src/badges.rs`): every small prompt has its own color, sign and movement (`style`). The large ones (`shout.rs`) are as they were. Two at once are allowed.
- **Colors of auras** (F9 Effects, "Color of auras"; `tint.rs` `aura_page`): one color, all colors, or a mix. The layer's own aura takes it in `shots.rs` (`tint::aura_of`). Worn ones are effects of the
  game on a hero (`whose.rs`, `Whose::Aura`: AURA or TRINKET in the name, or there for 7 s while no power was used), or a mesh around the body (`Whose::Skin`, `skins`). Goes to the others in
  `State.aura`. graphics.log says "aura colors: ..." for every one it finds: look there first if one keeps its color.
- **Buildings that break** (`wrecks.rs` in the server and in the layer): the code is there, the buildings are not (`assets/buildings.bin` is empty), so nothing of it shows. They are made out of
  Quaternius' Downtown City MegaKit (CC0) and go to the blocks of Brainiac's bottles (`craters.json`). Missing: `tools/buildings.py`, which writes "BLD1" as `wrecks.rs` `read` and `made` want it.

## Moves from other games (January 2027)
- **`tools/borrowed.py`** puts clips of other rigs on DCUO's body. `borrowed_sets.py`: flying styles (Human Torch, Thor, Iron Man, Storm), Advanced Acrobatics, and
  what everybody does when hit or thrown. `borrowed_fights.py`: weapons made of such moves, each run as one of DCUO's own (`borrowed-weapons.json`, `arms.rs` in world and server).
  Order after a change: `borrowed_sets.py`, `borrowed_fights.py`, `movement.py`, `rebirth_anims.py`, `bake`.
- **Steps:** DCUO moves the hero by the bone ROOT of an attack: 1.45 m a swing, 8.4 m a lunge. A clip without that hits on the spot (`steps`).
- **What a hand holds** hangs on LEFTHOLD and RIGHTHOLD. DCUO's shield moves turn LEFTHOLD half around; left as it is the shield is inside out (`held`).
- **Clips that go round must not travel:** theirs climb or run on, the game moves the hero too, and it snaps back each round (`borrowed_clip`, "wall").
- **Second jump** is ability 416892 and comes to the server, so `game.rs` can play another flip each time (`turn`). It is locked for as long as its clip: keep those short.
- **Own characters:** their carrier's material was made for metal. `DULL` in `custom_hero.py` takes the shine off. `OWN_LENGTHS`: the mesh file has the bones' lengths, so a
  body with other proportions keeps its own.
- **Jump** goes to the game at once (`charge.rs`, `launch.rs`); whoever still holds it when back on the ground gathers.
- **What others see:** a server said what its hero did ten times a second and listened as often. Now that goes out at once (`peers::at_once`), and is looked for
  thirty times a second (`peers::quick`, `Rules::quick`).
- A landing from flying shows only from 40 miles an hour (`ways.rs`, `SHOWS`).

## Hero select of our own, body page, and what is not finished (2027-01-02)
- `ingame/src/roster.rs` (who is picked, the texts) and `ingame/src/stage.rs` (the heroes). The server lists one hero at a time (`login::only`), the game shows it on its own
  screen, which is covered by ours, and every draw of something with bones is kept: buffers, shaders, textures, numbers, 14 pictures of movement. All are then drawn again
  together with a matrix of ours for each. Nothing is written to disk. Kept things are let go in `graphics::lost` and when a hero enters the world.
- The game's hero stands at a fixed place before its camera (409 ahead, 113 right, 101 below): looking for its actor found nothing. Poses: `SetAnim` and `SetPosition` on
  the animation nodes whose body (0x54) is any `*Skel*Component`, looked up anew each time. Kept for half a second instead, the game closed once (0x3b3771).
- Glows around a hero (additive, no solid part of the same shape) are turned down there. Picking: wheel, arrows, D-pad only. By pointing, two heroes swapped places for ever.
- A material put on a hero is in its record and goes along with the list; not seen with our own eyes on that screen yet.
- The F5 menu's page Body (`shape.rs`): size, width, build. Dots on people at Max are gone.
- NPC skins (`tools/skins.py`, `server/src/skins.rs`) are made but not shown in the menu and not made by `make.py`: changing them fast closed both games (0x1ca910), and
  hands and hair look wrong. Finger bones are not the reason: they lie within 8 degrees of a hero's. Next guess: the hero's own hands are still there underneath.
- Checked with one player. Not checked: making and deleting a hero from our select, a controller there, two players at once since this change.
