"""The sound of a fight with one of the bosses (crates/server/src/bosses.rs): a track of its own for each, out of DCUO's own music,
and what a city sounds like that falls to pieces.

    python tools/boss_sounds.py [CONTENT-FOLDER]      usually %APPDATA%/dcuo-rebirth/content; writes its folder SOUNDS

Everything comes out of the banks of the player's own DCUO (tools/banks.py) and stays on this computer: not shared. The crew's songs
(rebirth/songs.json) are put into the folder MY MUSIC beside the others by the launcher (rebirth/launcher/src/songs.rs). There a file
with the name of a boss (Bane.mp3) is played for that boss instead of anything else.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import banks  # noqa: E402

TRACKS = {
    "General Zod": "Fortress3_Fight_Loop.wav", "Bizarro": "Fortress1_Combat_Lp.wav", "Lex Luthor": "Nexus_Combat_1_Loop.wav", "Metallo": "ScienceSpire_combat1_CWM.wav", "Brainiac": "Brainiac_Combat_Mix_01.wav",
    "Doomsday": "Ep43Raid_PerpetuaCombat_72_Gm_", "Ursa": "Epic_Combat_Fortress_Loop.wav", "Non": "Fortress_Waves_Loop_CWM.wav", "Gorilla Grodd": "Grod_Lp.wav", "Jinx": "Abracadabra_combat_pri2.wav", "Gizmo": "Bottlewars_subboss_Mix1_LOOP.w",
    "Ultraman": "Epic Heroic Combat 2_Loop.wav", "Krona": "DLC9_Mogo_BossfightMusic_LP.wa", "Atrocitus": "DLC9_Ranx_BossfightMusic_Lp.wa", "Arkillo": "DLC9_YellowMist_Lp.wav", "The Top": "CentralCity_epic1.wav", "The Trickster": "Pied_Piper_Combat_Loop.wav",
    "Doctor Light": "Coast_City_combat2.wav", "Kalibak": "4w_Apoko_Combat_Lp.wav", "Mantis": "4w_NewGenesis_Combat_Lp.wav", "Mammoth": "QueenBeeFight_CWM.wav", "Reign": "Ep36_Barbatos_Combat_144-154_E", "Hades": "DLC13_Hades_Combat_Loop.wav",
    "The Joker": "JaredFinalFight_LOOP.wav", "Harley Quinn": "Dueling_loop.wav", "Bane": "Ep36_KaijuHawkman_Combat_120bp", "Two-Face": "BatFight_01_CWM_LOOP.wav", "The Riddler": "Bounty_Music_01_CWM_Loop.wav", "The Penguin": "Coast_City_combat1.wav",
    "Scarecrow": "Fear_Gas_LP.wav", "Clayface": "Mausoleum_Trigon_Final_Fight_L", "Ra's al Ghul": "Olympus_Combat_loop.wav", "Talia al Ghul": "DLC10_Themyscira_Combat_Loop.w", "Lady Shiva": "Themyscira_Combat_Loop.wav", "Deathstroke": "Ep45_Raid_TerroriumCombat_140_",
    "Owlman": "Ep44_Raid2_NeronCombat_140_Dm_", "Dark Robin": "Raven_Trigon_Music LOOP.wav", "Klarion": "Magic_Combat_01_Loop.wav", "Tala": "Tala_BossFight_Music_Loop_CWM.", "Monsieur Mallah": "Grod_Phase01_Lp.wav",
}
# What goes on under every fight, and what bursts in now and then.
CITY = {"siren": "Siren_Wail_lp.wav", "sirens": "SFX_SIREN_DISTANT_LP.WAV", "panic": "city_crowd_combat_panic_surr_1", "flee": "crowd_flee.wav", "scream": "crowd_scream.wav", "quake": "Ep54_Solo_EarthquakeBackground", "crumble": "EP46_HoM_Rock_Crumble_Lp_01.wa",
        "wind": "Ep46_Solo_DebrisWind_loop.wav", "klaxon": "OPENWORLD_KLAXON.wav", "blast": "explosion_car_debris.wav", "fall": "Ep50StingerCutscene_Earthquake", "shock": "earthquake.wav"}
RATES = {(3, 1): [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320], (3, 2): [0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384], (2, 1): [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160]}
HERTZ = {3: [44100, 48000, 32000], 2: [22050, 24000, 16000]}


def name_of(boss):
    """A boss's name as a file's."""
    return "".join(letter for letter in boss.upper() if letter.isalnum())


def frames(data):
    """MPEG sound without what FMOD fills up between its frames, and how many seconds it is."""
    out, at, seconds = [], 0, 0.0
    if data[:3] == b"ID3":
        # Words and pictures in front.
        at = 10 + (data[6] << 21 | data[7] << 14 | data[8] << 7 | data[9])
    while at + 4 <= len(data):
        if data[at] != 0xFF or data[at + 1] & 0xE0 != 0xE0:
            at += 1
            continue
        version, layer = data[at + 1] >> 3 & 3, data[at + 1] >> 1 & 3
        rate, hertz, pad = data[at + 2] >> 4, data[at + 2] >> 2 & 3, data[at + 2] >> 1 & 1
        if version not in HERTZ or layer not in (1, 2) or rate in (0, 15) or hertz == 3 or (version, layer) not in RATES:
            at += 1
            continue
        samples = 1152 if version == 3 or layer == 2 else 576
        size = samples // 8 * RATES[(version, layer)][rate] * 1000 // HERTZ[version][hertz] + pad
        out.append(data[at:at + size])
        seconds += samples / HERTZ[version][hertz]
        at += size
    return b"".join(out), seconds


def main():
    content = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.environ["APPDATA"], "dcuo-rebirth", "content")
    folder = os.path.join(content, "SOUNDS")
    os.makedirs(folder, exist_ok=True)
    wanted = {**{track: "BOSS_" + name_of(boss) for boss, track in TRACKS.items()}, **{sound: "CITY_" + name.upper() for name, sound in CITY.items()}}
    found, much = {}, 0
    for path in banks.banks():
        for name, seconds, mode, _, _, at, long in banks.sounds(path):
            if name in wanted and name not in found and mode & banks.MPEG:
                with open(path, "rb") as file:
                    file.seek(at)
                    data, really = frames(file.read(long))
                if abs(really - seconds) > 1.5:
                    raise ValueError("%s is %.1f s long, not %.1f" % (name, really, seconds))
                with open(os.path.join(folder, wanted[name] + ".MP3"), "wb") as file:
                    file.write(data)
                found[name] = seconds
                much += len(data)
    missing = sorted(set(wanted) - set(found))
    print("%d sounds, %d MB, in %s; not found: %s" % (len(found), much >> 20, folder, missing or "none"))


if __name__ == "__main__":
    main()
