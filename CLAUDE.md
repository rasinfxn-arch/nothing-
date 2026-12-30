# DCUO RP: how we work together

DC Universe Online on the open-source private server DCUO Rebirth (MIT, `rebirth/LICENSE`), made into a superhero roleplay game for a
small crew. Several people build it, each with their own Claude. This private project is where everybody's changes meet.
`MODLOG.md` says how everything works and what didn't: search it before you change something.

**The people here are players, not programmers.** Use plain language and do the technical part yourself.

## Every time
1. **Before you start:** `.\sync.ps1` gets the newest source. Do it again before you go on after a break.
2. **Make the change** and test it here (below).
3. **Send it:** `.\sync.ps1 "Short sentence for players: what is new"`. That sentence is what the crew reads about the new build.
4. GitHub puts everybody's changes together, builds and tests them, and makes the **final build** (10 to 15 minutes). See how it goes with
   `gh run watch`. If it fails nobody gets it: read `gh run view --log-failed`, repair it, send again.
   The project is new, and GitHub may let its builds wait for a day. If `gh run list` shows them "queued" for more than 20 minutes, make the
   final build here: `.\make_final.ps1`. It does the same from a clean copy of what everybody sent, and publishes it.
5. The final build is the only update for everybody. The launcher of whoever has this project finds it and lights up UPDATE. Friends
   without the project get it from the host's launcher. Never hand out a build made on one PC.

Send small changes often: then they rarely meet in the same lines. If `sync.ps1` says you both changed the same lines, keep **both**
changes working, and run it again. Never undo somebody else's work to get yours in, and never force a push.

## Rules
- **Multiplayer:** every change must also work with two players. Check it with two games at once, or say plainly that you couldn't.
- **DCUO's own files** (packages, models, textures, sounds, scripts, the program) never go in here and are never changed. The lists in
  `rebirth/server/world` have names and numbers only.
- **Songs** never go in here or through the launcher. Everybody adds their own copies in Settings.
- **The crew's own animations, effects and characters** are not on GitHub. They are in the folder `extras` of the launcher.
- Nothing private: no e-mail addresses, internet addresses, invite codes, heroes or folder names of a person.
- `tools/share_check.py` looks for all of this before every upload. If it says no, take the thing out. Don't change the check to get past it.
- Don't use Rebirth's Record, don't touch DCUO's official servers, don't get around any login, encryption or anti-cheat.
- This project stays private. Whoever is not in the crew gets neither the link nor a build.

## First time on a PC
Ask the person before downloading anything, and let them sign in themselves.
1. Git (gitforwindows.org) and GitHub's own tool (cli.github.com), installed, or unpacked to `%USERPROFILE%\github-tools\git` and
   `%USERPROFILE%\github-tools\gh`. Then `gh auth login --web --scopes workflow` and `gh auth setup-git`.
2. `gh repo clone rasinfxn-arch/dcuo-rp` into a short path, such as `C:\dcuo-rp`.
3. Put the launcher's folder `DCUO RP -Dev-` into the project's folder and start it from there. It isn't sent: only the source is.
   Now UPDATE brings the final builds by itself. By hand: `.\final.ps1`.
4. Only to build here: Rust 1.100.1 for `x86_64-pc-windows-gnullvm` (rustup.rs) and LLVM-MinGW `20260616` ucrt x86_64
   (github.com/mstorsjo/llvm-mingw), with its `bin` on PATH. No other version: others closed the game at its start.
   Python 3.10 with numpy and pillow for the tools. DCUO itself from Steam.

## Build and test here
In PowerShell. A short build folder is needed: Windows stops at 260 characters.

    $env:CARGO_TARGET_DIR = "$env:USERPROFILE\rebirth-build"
    cd rebirth
    cargo build --release --locked -p server -p world -p ingame -p dcuo-rp-dev
    & "$env:CARGO_TARGET_DIR\release\dcuo-world.exe" bake server\world
    cargo test --release --locked -p server -p world -p dcuo-net -p recorder -p together -p dcuo-rp-dev
    cargo test --release --locked -p ingame --lib

- `bake` once after the first download, and again whenever a list in `rebirth/server/world` changed. Its folder `baked` isn't sent.
- `rebirth/server/world/*.json` that a tool makes: change the tool in `tools/` and run it, not the list by hand.
- A new list that the server reads also goes into `server::data::LISTS`.
- Close DCUO before you test with your own build, and stop only programs you started.
- What comes out of the folder `extras` is made with `pack_rp.ps1` on the PC that has the crew's own packs, not by GitHub. If you change a
  tool that is in there (`extras/tools`), say so in your sentence.

## Where things are
| Folder | What |
|---|---|
| `rebirth/crates/server` | the server: heroes, powers, bosses, cast, multiplayer |
| `rebirth/crates/ingame` | the layer in the game: F9 menu, effects, flying, music, graphics |
| `rebirth/crates/world` | makes the world's files out of its lists |
| `rebirth/crates/together` | how friends join, and how builds get to them |
| `rebirth/launcher` | the launcher DCUO RP -Dev- |
| `rebirth/server/world` | the lists the server reads |
| `tools` | make those lists out of the DCUO on this PC |
| `checks` | tests with the real game |
| `.github/workflows/final.yml` | makes the final build |