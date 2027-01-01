"""Makes server/world/own-powers.json: powers this server runs by rules of its own (crates/server/src/spells.rs).

    python tools/powers.py

Edit the tables below and run it, then bake again. What is the game's: the powers, most names of their abilities, the
iconic powers with their names and icons, the effects and the animations. What is ours: every number, the levels, and
which effect and animation goes with which ability. The official numbers are only on the official server, and nobody
recorded them.

A combo is a tree: each step has the weapon button that plays it, and the steps that can follow. The game shows and runs
them itself, as it does those of its weapons (`next` of an ability's row).

Every effect is looked up in the installed game and every animation in the sets all heroes have, so a name with a mistake
in it is told here and not in a fight. A move that can be followed needs an animation with a time for the next button.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
from package import COOKED, Package, base_sets, packages  # noqa: E402

WORLD = os.path.join(os.path.dirname(HERE), "rebirth", "server", "world")
ICONS = "DUIICONS171.UIICONS171#"
FIRST = 1_980_000_000
FOLLOWS, FIRST_ICONIC = FIRST + 500_000, FIRST + 900_000
# Those that only play the next part of a move.
PARTS = FIRST + 700_000
BUTTONS = {"tap melee": "Tap Melee", "hold melee": "Hold Melee", "tap ranged": "Tap Range", "hold ranged": "Hold Range"}
# Materials of the game that can cover a whole hero: rock, and glowing energy.
STONE, GLOW = "DVINYLSTATUEDARKSTONE.VINYLSTATUEDARKSTONE", "DVINYLPOWERATOMIC.VINYLPOWERATOMIC"
# What each kind of ability does unless its line says otherwise. Damage and healing are for level 5 and grow with the level.
# shape: one enemy, those around an enemy (blast), around the hero, in front of it (cone), or the hero itself.
KINDS = {
    "bolt": dict(shape="one", reach=25, damage=95, cost=100, cooldown=0.5, icon=31, animation="ATTACKOPENHANDPROJECTILE01", text="Hits one enemy from afar."),
    "strike": dict(shape="cone", radius=8, targets=3, damage=115, cost=100, cooldown=1.5, icon=50, animation="ATTACKOPENHANDHEAVY01", text="A heavy strike up close."),
    "beam": dict(shape="one", reach=25, damage=230, cost=200, cooldown=3, icon=3, channel=True, text="A beam that hits the same enemy again and again."),
    "burst": dict(shape="around", radius=8, damage=85, targets=8, cost=200, cooldown=6, icon=1, animation="ATTACKRINGAOE01", text="Hits everybody around you."),
    "blast": dict(shape="blast", reach=25, radius=6, damage=90, targets=6, cost=200, cooldown=6, icon=25, animation="ATTACKCASTSPELL01", text="Hits an enemy and everybody near it."),
    "cone": dict(shape="cone", radius=14, damage=170, targets=6, cost=200, cooldown=4, icon=164, channel=True, text="Hits everybody in front of you, again and again."),
    "dot": dict(shape="one", reach=25, damage=45, tick=26, seconds=8, cost=100, cooldown=2, icon=22, animation="ATTACKENERGYSUMMON", text="Hurts an enemy for some seconds."),
    "plague": dict(shape="blast", reach=25, radius=7, damage=40, tick=20, seconds=8, targets=6, cost=200, cooldown=8, icon=67, animation="ATTACKENERGYSUMMON", text="Hurts an enemy and everybody near it for some seconds."),
    "field": dict(shape="around", radius=9, damage=35, tick=24, seconds=10, targets=8, cost=300, cooldown=12, icon=10, animation="ATTACKRAINOFFIRE", text="Everybody around you is hurt for some seconds."),
    "pull": dict(shape="around", radius=18, damage=60, targets=8, cost=200, cooldown=8, icon=126, animation="ATTACKOPENHANDAOE01", control="pull", hold=1.6, text="Pulls everybody near to you."),
    "knock": dict(shape="around", radius=9, damage=80, targets=8, cost=200, cooldown=8, icon=0, animation="ATTACKRINGAOE01", control="knock", hold=3, text="Knocks everybody around you away."),
    "trap": dict(shape="blast", reach=25, radius=5, damage=55, targets=4, cost=200, cooldown=8, icon=138, animation="ATTACKENCASEMENT", control="hold", hold=5, text="Holds an enemy and those near it where they are."),
    "heal": dict(shape="self", heal=0.25, hot=0.04, seconds=6, cost=200, cooldown=8, icon=18, animation="ATTACKRINGABILITYSELF01", text="Heals you, and goes on for some seconds."),
    "shield": dict(shape="self", shield=0.4, seconds=10, cost=300, cooldown=14, icon=84, animation="ABILITYSELFWOLVIE01", text="Takes damage in your place for some seconds."),
    "buff": dict(shape="self", weapon=35, seconds=15, cost=200, cooldown=15, icon=17, animation="ATTACKHEADABILITYSELF01", text="You hit harder for some seconds."),
    "restore": dict(shape="self", restore=0.45, cost=0, cooldown=20, icon=14, animation="ATTACKOPENHANDABILITYSELF01", text="Gives you power back."),
    "drain": dict(shape="one", reach=20, damage=150, steal=0.6, cost=200, cooldown=5, icon=76, channel=True, text="Hurts an enemy and heals you with it."),
    "ultimate": dict(shape="around", radius=16, damage=460, targets=12, cost=5000, supercharge=True, cooldown=30, icon=33, animation="SUPERPOWERCONJUREBALL01", control="knock", hold=3, text="Everything around you is hit very hard."),
}
# A move that is held: how it starts, goes on and ends, and for how many milliseconds.
CHANNELS = {
    True: ("ATTACKOPENHANDCHANNELSTART02", "ATTACKOPENHANDCHANNELLOOP02", "ATTACKOPENHANDCHANNELEND02", 2000), "head": ("ATTACKHEADCHANNELSTART01", "ATTACKHEADCHANNELLOOP01", "ATTACKHEADCHANNELEND01", 2000),
    "cast": ("ATTACKOPENHANDCHANNELSTART01", "ATTACKOPENHANDCHANNELLOOP01", "ATTACKOPENHANDCHANNELEND01", 2000), "ring": ("ATTACKRINGCHANNELSTART01", "ATTACKRINGCHANNELLOOP01", "ATTACKRINGCHANNELEND01", 2000),
    "hands": ("ATTACKHANDBLASTCHANNELSTART01", "ATTACKHANDBLASTCHANNELLOOP01", "ATTACKHANDBLASTCHANNELEND01", 2000), "gun": ("ATTACKRIFLECHANNELSTART01", "ATTACKRIFLECHANNELLOOP01", "ATTACKRIFLECHANNELEND01", 2500),
    "air raid": ("ATTACKRINGABILITYSELFSTART01", "ATTACKRINGABILITYSELFLOOP01", "ATTACKRINGABILITYSELFEND01", 2600), "whip": ("ATTACKWHIPCHANNELSTART01", "ATTACKWHIPCHANNELLOOP01", "ATTACKWHIPCHANNELEND01", 1500),
}


def step(button, title, cast, hit, animation, damage, then=(), **more):
    """A move of a combo. `then`: the steps that can follow it."""
    if button.endswith("melee"):
        usual = dict(shape="cone", radius=7, targets=4)
    else:
        usual = dict(shape="one", reach=25)
    return {"button": button, "name": title, "cast": cast, "hit": hit, "animation": animation, "damage": damage, "cost": 50, "cooldown": 0, "text": "", "then": list(then), **usual, **more}


def chain(button, title, cast, hit, animations, damages, then=(), always=(), last=None):
    """The same button several times. `then`: what follows the last one, `always`: what can follow any, `last`: more about the last."""
    follow = list(then)
    for n in range(len(animations) - 1, -1, -1):
        one = dict(cast=cast[n % len(cast)] if isinstance(cast, list) else cast, hit=hit, animation=animations[n], damage=damages[n], then=follow + list(always))
        if last and n == len(animations) - 1:
            one.update(last)
        follow = [step(button, title, **one)]
    return follow


A, B = "DCFXPOWATM_GENERIC_02.", "DCFXPOWATM_GENERIC_01."
E, Z = "DCFXICOHRO_STATIC.", "DCFXICOHRO_SHAZAM_COMBAT01."
L, R, M, N, G = ("DCFXPOW%s_GENERIC_01." % p for p in ("LIT", "EAR", "MEN", "NAT", "GAD"))
S, Q, C, U, W = ("DCFXPOW%s_GENERIC_01." % p for p in ("SOR", "QTM", "CEL", "MUN", "WTR"))
I, F, V, J = "DCFXPOWICE_GENERIC_01.", "DCFXPOWFIR_GENERIC_01.", "DCFXICOHRO_RAVEN_COMBAT01.", "DCFXPOWRAG_GENERIC_01."
T, X, Y = "DCFXICOVIL_TRICK_COMBAT01.", "DCFXICOHRO_BATMAN_COMBAT01.", "DCFXPLY_ICONIC_01."

HEAD = ["ATTACKHEADCOMBO01", "ATTACKHEADCOMBO02", "ATTACKHEADCOMBO03", "ATTACKHEADCOMBO04"]
SHOTS = ["ATTACKHANDBLASTBASICALT01", "ATTACKHANDBLASTBASICALT02", "ATTACKHANDBLASTBASICALT03"]
SWINGS = ["ATTACKTWOHANDSPECIAL04", "ATTACKTWOHANDSPECIAL08", "ATTACKTWOHANDSPECIAL02", "ATTACKTWOHANDSPECIAL03"]

AQUATIC = chain("tap melee", "Aquatic Arsenal", [W + "WAT_LIQUID_SWORD", W + "WTR_WHIP_SLASH_01", W + "WATER_PS_SWORD"], W + "WAT_IMPACT_SMALL",
                ["ATTACKWATERRUSHBASIC02", "ATTACKWATERRUSHBASIC03", "ATTACKWATERRUSHBASIC02", "ATTACKWATERMACEHEAVY01"], [85, 95, 110, 210], last=dict(cast=W + "WAT_AQUA_ARSENAL_JUMP", hit=W + "WTR_SPLASH_AOE", radius=9, targets=6, against="Crushed"))
TSUNAMI = chain("tap ranged", "Tsunami Strikes", W + "WATER_PS_TSUNAMI_STRIKE", W + "WATER_PS_TSUNAMI_STRIKE_HIT", ["ATTACKWATERSCOURGE01", "ATTACKWATERSPOUT01"], [130, 190],
                last=dict(shape="blast", radius=6, targets=5, against="Crushed"))
ATOMIC = chain("tap melee", "Atomic Combo", [B + "ATM_BRAWL_COMBO1", B + "ATM_BRAWL_COMBO2", B + "ATM_BRAWL_COMBO3"], A + "ATM_GENERIC_IMPACT_LIGHT", HEAD[:3], [80, 90, 110],
               [step("hold melee", "Quark-Gluon Slam", A + "ATM_POW_NEUTRON_AOE", A + "ATM_HEAVY_IMPACT", "ATTACKHEADSTOMPANDPUNCH01", 230, shape="around", radius=9, targets=8, weapon=20, seconds=12)])
IRRADIATED = chain("tap ranged", "Atomic Combo", A + "ATM_PROJECTILE", A + "ATM_CHANNEL_IMPACT", SHOTS[:2], [90, 105],
                   [step("hold ranged", "Neutrino Blast", A + "ATM_HEAVY_PROJECTILE", A + "ATM_POW_NEUTRINO_BLAST", "ATTACKHANDBLASTFINISHER06", 235, shape="blast", radius=6, targets=6, weapon=20, seconds=12)])
SAW = chain("tap melee", "Chainsaw", L + "POWERSET_LIGHT_CHAINSAW_GREEN", L + "POWERSET_LIGHT_WEAPONS_IMPACT_GREEN",
            ["ATTACKTWOHANDMELEEBASIC03", "ATTACKTWOHANDMELEEBASIC04", "ATTACKTWOHANDMELEEBASIC02", "ATTACKTWOHANDMELEEBASIC04", "ATTACKTWOHANDSPECIAL05"], [70, 70, 75, 75, 160], last=dict(control="knock", hold=2))
SWING = chain("tap melee", "Swing", L + "POWERSET_LIGHT_BASEBALL_BAT_GREEN", L + "POWERSET_LIGHT_WEAPONS_IMPACT_GREEN", SWINGS, [75, 80, 85, 120],
              always=[step("hold melee", "Boxing", L + "POWERSET_LIGHT_BOXING_GLOVES_GREEN", L + "POWERSET_LIGHT_BOXING_GLOVES_GREEN_IMPACT", "ATTACKOPENHANDPUNCHFLURY01", 220, control="knock", hold=2)])
BLIGHT = chain("tap melee", "Admonish", C + "CEL_PUNCH_BOTH", C + "CEL_PUNCH_IMPACT", ["ATTACKOPENHANDCOMBO01", "ATTACKOPENHANDCOMBO02"], [80, 95],
               [step("hold melee", "Blight", C + "CELESTIAL_DEMONIC_ADMONISH", C + "CELESTIAL_DEMONIC_EXPLOSION", "ATTACKHEADCOMBOCHARGELAUNCH02", 170, shape="around", radius=8, targets=6, tick=24, seconds=6, control="knock", hold=2, leaves="Corrupted")])
JACKHAMMER = chain("tap melee", "Jackhammer", R + "EARTH_FIST", R + "EARTH_FIST_IMPACT", ["ATTACKGROUNDPOUNDLEFT01", "ATTACKGROUNDPOUNDRIGHT01", "ATTACKGROUNDPOUNDLEFT01", "ATTACKGROUNDPOUNDRIGHT01"], [65, 70, 75, 85],
                   [step("hold melee", "Aftershock", R + "EARTH_EPICENTER", R + "EARTH_SLAM_IMPACT", "ATTACKCHARGESLAM", 200, shape="around", radius=9, targets=8, control="knock", hold=3, against="Crushed")])
AFTERSHOCK = [step("tap melee", "Aftershock", R + "EARTH_SLAM_IMPACT", R + "EARTH_GENERIC_IMPACT", "ATTACKHEADSTOMP01", 120, shape="around", radius=8, targets=6, against="Crushed")]

CRITICAL = [step("tap melee", "Critical Mass", B + "ATM_BRAWL_COMBO3", A + "ATM_HEAVY_IMPACT", "ATTACKHEADCOMBO02", 105, then=[
    step("tap melee", "Critical Mass", A + "ATM_POW_NEUTRON_BOMB_CHARGEUP", A + "ATM_POW_NEUTRINO_BLAST", "ATTACKCOMBOPARTC01", 260, shape="blast", reach=14, radius=7, targets=8, control="knock", hold=3, at=[0.6])])]
SPLIT = chain("tap ranged", "Chain Reaction", A + "ATM_PROJECTILE", A + "ATM_CHANNEL_IMPACT", SHOTS[:2], [90, 110],
              [step("hold ranged", "Reactor Burst", B + "ATM_MUZZLE_BLAST_CHEST", A + "ATM_HEAVY_IMPACT", "ATTACKHANDBLASTFINISHER06", 230, shape="cone", radius=14, targets=6)])

# How a move goes on after its first animation: after so many seconds, that one. The game ends a channel of its own hero at once, so a beam
# is held like this, and a flurry gets its last cut.
ON = "ATTACKOPENHANDCHANNELLOOP01"
HELD = [(0.74, ON), (1.19, ON), (1.64, ON), (2.09, ON), (2.5, "ATTACKOPENHANDCHANNELEND01")]
CROSSED = [(0.64, "ATTACKDUALWIELDFLURRYFINISH04")]

# The energy power has no effects of DCUO's: `look` is what the layer in the game draws for a move (energy.rs), once this server says that it begins.
def energy(title, animation, damage, look, then=(), **more):
    return step("tap melee", title, "", "", animation, damage, then, look=look, **more)


BLADE = [energy("Energy Blade", "ATTACKONEHANDCOMBO02", 100, "blade 2", [
    energy("Energy Blade", "ATTACKONEHANDLUNGEHEAVY01", 210, "blade 3", radius=9, targets=6, control="knock", hold=2)])]
TWIN = [energy("Twin Energy Blades", "ATTACKDUALWIELDAOE01", 190, "twin 2", [
    energy("Twin Energy Blades", "ATTACKDUALWIELDLUNGEHEAVY01", 260, "twin 3", radius=10, targets=8, control="knock", hold=3)], shape="around", radius=8, targets=8)]

# Lanterns Light, the same way: what the layer draws for it is in lantern.rs there.
FISTS = [energy("Construct Fist", "ATTACKRINGPROJECTILE01", 130, "fist 2", [
    energy("Construct Fist", "ATTACKRINGAOE01", 240, "fist 3", shape="blast", reach=25, radius=7, targets=6, control="knock", hold=2)], shape="blast", reach=25, radius=4, targets=3)]
HAMMER = [energy("War Hammer", "ATTACKTWOHANDSPECIAL01", 290, "hammer 2", radius=11, targets=8, control="knock", hold=3)]
SPINS = [(0.46 * (n + 1), "ATTACKRINGCHANNELLOOP01") for n in range(4)] + [(2.3, "ATTACKRINGCHANNELEND01")]
SPINS = [(round(after, 2), name) for after, name in SPINS]

# Powers that DCUO doesn't have: which of its own the game is told they are.
RUNS_AS = {"Atomic Re Imagined": 6902, "Energy": 6902, "Lanterns Light": 6902}
# Powers with animations beside the ones every hero has: which sets the hero carries for them (avatar::Ways of the server).
MORE_SETS = {"Atomic Re Imagined": ["DCHRANIMBO110.CHRANIMBO110_ANIMSET", "DCHRANIMICO110.CHRANIMICO110_ANIMSET"]}
OWN = {"GLUTTONYGOOTHROW01", "ATTACKCOMBOPARTC01", "ATTACKTELL01", "ATTACKXADUSPECIAL01", "MEGABLASTATTACK01", "ATTACKSHORTHANDHELDSPECIAL01"}

# number in the hero creator, name, what its abilities leave on enemies, its abilities: level, name, kind, effect on the hero, effect where it lands, what is different
POWERS = [
    (6902, "Atomic", "Irradiated", [
        (1, "Atom Splitter", "strike", B + "ATOMIC_ATOMSMASHER", B + "ATOMIC_ATOMSMASHER_IMPACT", dict(animation="ATTACKHEADHAYMAKER01", combo=ATOMIC)),
        (1, "Nuclear Blast", "bolt", A + "ATM_POW_NUCLEARBLAST_PROJ", A + "ATM_HEAVY_IMPACT", dict(combo=IRRADIATED)),
        (3, "Neutron Bomb", "blast", A + "ATM_POW_NEUTRON_BOMB_CHARGEUP", A + "ATM_POW_NEUTRON_BOMB", dict(animation="ATTACKMULTICASTEND01", combo=IRRADIATED, cooldown=4)),
        (5, "Proton Remedy", "heal", A + "ATM_POW_PROTON_THERAPY", A + "ATM_POW_HEAL_IMPACT", {}),
        (7, "Geiger Beam", "beam", A + "ATM_POW_RADIATION_BEAM", A + "ATM_CHANNEL_IMPACT", dict(against=True)),
        (9, "Energy Conversion", "restore", A + "ATM_POW_BUFF_BOTH", "", {}),
        (11, "Thermochemical Explosion", "burst", A + "ATM_POW_IONIZING_ERUPTION", A + "ATM_GENERIC_IMPACT", dict(animation="ATTACKHEADCLAP01", combo=ATOMIC)),
        (13, "Density", "shield", A + "ATM_POW_BUFF_BOTH_02", "", dict(cover=STONE, cover_seconds=10, text="Turns you to stone, which takes damage in your place for some seconds.")),
        (15, "Irradiate", "dot", A + "ATM_POW_IRRADIATE_BEAM", A + "ATM_POW_IRRADIATE_DOT", dict(leaves=True)),
        (17, "Beta Surge", "bolt", A + "ATM_POW_LUNGE_MUZZLE", A + "ATM_GENERIC_IMPACT", dict(cost=200, cooldown=2.7, damage=120, animation="ATTACKHANDBLASTCHARGEEND01", combo=chain(
            "tap ranged", "Beta Surge", A + "ATM_POW_BETA_WAVE_01", A + "ATM_GENERIC_IMPACT", SHOTS, [100, 115, 170], last=dict(shape="cone", radius=14, targets=6)))),
        (18, "Beta Wave", "cone", A + "ATM_POW_BETA_WAVE", A + "ATM_GENERIC_IMPACT_LIGHT", {}),
        (19, "Particle Rift", "pull", A + "ATM_POW_AOE_PULL_IN", A + "ATM_POW_PARTICLE_RIFT", {}),
        (22, "Radiation Field", "field", A + "ATM_POW_RADIATION_FIELD", A + "ATM_DOT_RECEIVE", dict(leaves=True)),
        (25, "Molecular Charge", "buff", A + "ATM_CHARGEUP_BOTH", "", {}),
        (28, "Nuclear Burst", "knock", A + "ATM_POW_PHOTON_BURST", A + "ATM_GENERIC_IMPACT", dict(against=True, combo=ATOMIC)),
        (30, "Nuclear Pressure", "ultimate", A + "ATM_NUCLEAR_PRESSURE", A + "ATM_POW_NEUTRINO_BLAST", {}),
    ]),
    (2325, "Electricity", "Electrified", [
        (1, "Electrostatic Bomb", "bolt", E + "ELECTRICAL_LIGHT", E + "ELECTRICAL_LIGHT_IMPACT", dict(leaves=True)),
        (1, "Electrogenesis", "dot", E + "ELECTRICAL_HEAVY", E + "ELECTRICAL_HEAVY_IMPACT", dict(leaves=True)),
        (3, "Tesla Ball", "blast", E + "ELECTRIC_POWERSURGE_R", E + "ELECTRIC_EXPLOSION_LARGE01", dict(against=True)),
        (6, "Bio-Capacitor", "heal", Z + "SHAZAM_HEAL", "", {}),
        (9, "Voltaic Blast", "burst", E + "ELECTRIC_AOE", E + "ELE_GENERIC_IMPACT", dict(against=True)),
        (12, "Arc Lightning", "beam", E + "ELE_LIGHTNING_CHANNEL_01", E + "ELECTRICAL_LIGHT_IMPACT", dict(channel="hands")),
        (15, "Electroburst", "knock", E + "ELECTRICAL_EMP01", E + "ELECTRICAL_HEAVY_IMPACT", dict(against=True)),
        (18, "Attract", "pull", E + "ELECTRIC_LIGHTNINGSTREAM", E + "ELE_GENERIC_IMPACT", dict(leaves=True)),
        (21, "Overcharge", "buff", E + "ELECTRIC_POWERSURGE_R", "", dict(animation="ABILITYSELFSHAZAM01")),
        (24, "Shockwave", "trap", E + "ELECTRICAL_LIGHTNING_BOLT01", E + "ELE_GENERIC_DIZZY_01", {}),
        (27, "Galvanize", "cone", E + "ELECTRICAL_LIGHT", E + "ELECTRICAL_HEAVY_IMPACT", dict(channel="ring", against=True)),
        (30, "Megavolt", "ultimate", E + "ELECTRIC_AOE", E + "ELECTRIC_LIGHTSTORM_IMPACT", dict(animation="ABILITYSELFSHAZAM01")),
    ]),
    (2667, "Light", "Dazed", [
        (1, "Fan", "strike", L + "POWERSET_LIGHT_FAN_GREEN", L + "LIGHT_IMPACT_SMALL", dict(radius=12, targets=5, animation="ATTACKRINGHEAVY01", combo=[
            step("hold ranged", "Light Blast", L + "POWERSET_LIGHT_BEAM_GREEN", L + "POWERSET_LIGHT_BEAM_GREEN_IMPACT", "ATTACKRINGPROJECTILE01", 210)] + SAW)),
        (1, "Light Claws", "strike", L + "POWERSET_LIGHT_CLAWS_GREEN", L + "POWERSET_LIGHT_WEAPONS_IMPACT_GREEN", dict(animation="ATTACKOPENHANDCOMBO03", damage=100, combo=chain(
            "tap melee", "Light Claws", L + "GL_CLAW_HANDS_BOTH", L + "POWERSET_LIGHT_WEAPONS_IMPACT_GREEN", ["ATTACKDUALWIELDCONSTRUCTBASIC01", "ATTACKDUALWIELDCONSTRUCTBASIC02", "ATTACKDUALWIELDCONSTRUCTBASIC03"], [75, 85, 100],
            [step("hold melee", "Entrap", L + "POWERSET_LIGHT_SNAP_TRAP_GREEN", L + "LIGHT_CAGE_IMPACT", "ATTACKDUALWIELDCONSTRUCTLUNGE01", 170, control="hold", hold=4, leaves="Dazed")]))),
        (3, "Chompers", "strike", L + "POWERSET_LIGHT_CHOMPERS_GREEN", L + "LIGHT_HEAVY_IMPACT_02", dict(leaves=True, animation="ATTACKRINGCHANNEL01")),
        (5, "Whip Thrash", "burst", L + "POWERSET_LIGHT_WHIP_THRASH_GREEN", L + "LIGHT_IMPACT_SMALL", dict(animation="ATTACKWHIPCONSTRUCTHEAVY01", combo=chain(
            "tap melee", "Whip", L + "GL_WHIP_MULTIHIT01", L + "LIGHT_IMPACT_SMALL", ["ATTACKWHIPCONSTRUCTBASIC01", "ATTACKWHIPCONSTRUCTBASIC02", "ATTACKWHIPCONSTRUCTBASIC03"], [70, 80, 95],
            [step("hold melee", "Ram", L + "LIGHT_BATTERING_RAM", L + "LIGHT_BATTERING_RAM_IMPACT", "ATTACKHEADCOMBOCHARGELAUNCH01", 210, control="knock", hold=3, against="Dazed")]))),
        (7, "Boxing", "strike", L + "POWERSET_LIGHT_BOXING_GLOVES_GREEN", L + "POWERSET_LIGHT_BOXING_GLOVES_GREEN_IMPACT", dict(animation="ATTACKOPENHANDPUNCHFLURY01", damage=190, cost=200, cooldown=5)),
        (9, "Light Barrier", "shield", L + "LIGHT_SHIELDWALL", "", {}),
        (12, "Grasping Hand", "pull", L + "POWERSET_LIGHT_GRAB_AND_HOLD_GREEN", L + "LIGHT_IMPACT_SMALL", dict(animation="ATTACKRINGCHANNEL01")),
        (15, "Impact", "blast", L + "POWERSET_LIGHT_WEIGHT_DROP_GREEN", L + "LIGHT_COLOSSALSMASH", dict(animation="ATTACKRINGHEAVY01", against=True, combo=SAW + [
            step("hold melee", "Grasping Hand", L + "POWERSET_LIGHT_GRAB_AND_HOLD_GREEN", L + "LIGHT_IMPACT_SMALL", "ATTACKOPENHANDAOE01", 120, shape="around", radius=14, targets=8, control="pull", hold=1.6),
            step("hold ranged", "Light Blast", L + "POWERSET_LIGHT_BEAM_GREEN", L + "POWERSET_LIGHT_BEAM_GREEN_IMPACT", "ATTACKRINGPROJECTILE01", 210)])),
        (18, "Entrap", "trap", L + "LIGHT_CAGE_PROJECTILE", L + "LIGHT_CAGE", dict(animation="ATTACKRINGPROJECTILE01", leaves=True, combo=SWING)),
        (21, "Minigun", "beam", L + "POWERSET_LIGHT_MINIGUN_GREEN", L + "LIGHT_IMPACT_SMALL", dict(channel="gun", damage=260)),
        (22, "Air Raid", "blast", L + "POWERSET_LIGHT_HELICOPTER_GREEN", L + "LIGHT_EXPLOSION_01", dict(channel="air raid", damage=220, cooldown=8)),
        (24, "Recharge", "restore", L + "GL_LIGHT_RECHARGE", "", {}),
        (27, "Inspiration", "buff", L + "GL_LIGHT_INSPIRATION", "", {}),
        (30, "Light Weight Strike", "ultimate", L + "POWERSET_LIGHT_TRAIN_GREEN", L + "LIGHT_EXPLOSION_01", {}),
    ]),
    (2784, "Earth", "Crushed", [
        (1, "Debris", "bolt", R + "EARTH_LIGHT", R + "EARTH_LIGHT_IMPACT", dict(leaves=True)),
        (1, "Jackhammer", "strike", R + "EARTH_FIST", R + "EARTH_FIST_IMPACT", dict(animation="ATTACKGROUNDPOUNDSTART01", combo=JACKHAMMER)),
        (3, "Upheaval", "burst", R + "EARTH_ROCK_PILLARS_AOE", R + "EARTH_ROCK_PILLARS_AOE_IMPACT", dict(combo=AFTERSHOCK)),
        (5, "Fortify", "shield", R + "EARTH_STONE_SKIN", "", {}),
        (8, "Striking Stones", "blast", R + "EARTH_HAND_GRAB", R + "EARTH_HEAVY_IMPACT", dict(animation="ATTACKHEADCLAP01", against=True, cooldown=5)),
        (11, "Tectonic Break", "pull", R + "EARTH_HANDS_EMIT", R + "EARTH_SPIKES_IMPACT", dict(combo=AFTERSHOCK)),
        (14, "Meteor Shower", "blast", R + "EARTH_CHARGEUP", R + "EARTH_METEORSHOWER", {}),
        (17, "Entomb", "trap", R + "EARTH_ENTOMB_PROJECTILE", R + "EARTH_ENTOMB", {}),
        (19, "Sand Blaster", "cone", R + "EARTH_SANDBLASTER", R + "EARTH_GENERIC_IMPACT", dict(leaves=True)),
        (22, "Sandstorm", "field", R + "EARTH_SANDSTORM", R + "EARTH_DOT_RECEIVE", dict(leaves=True)),
        (25, "Reinforce", "heal", R + "EARTH_ENVELOP_HEAL_FX", "", {}),
        (28, "Epicenter", "knock", R + "EARTH_EPICENTER", R + "EARTH_SLAM_IMPACT", dict(animation="ATTACKHEADSTOMP01", combo=AFTERSHOCK)),
        (30, "Earthquake", "ultimate", R + "EARTH_EARTHQUAKE", R + "EARTH_EXPLOSION_SM", dict(animation="ATTACKCHARGESLAM")),
    ]),
    (7019, "Mental", "Terrified", [
        (1, "Telekinetic Bolt", "bolt", M + "MENTAL_TELEK_BOLT", M + "MENTAL_LIGHT_IMPACT", dict(against=True)),
        (1, "Psychic Shock", "dot", M + "MENTAL_PSYCHIC_SHOCK", M + "MENTAL_PSYCHIC_SHOCK_DOT", dict(leaves=True)),
        (3, "Telekinetic Push", "knock", M + "MENTAL_TKBLAST", M + "MEN_GENERIC_IMPACT", dict(against=True)),
        (6, "Telekinetic Shield", "shield", M + "MENTAL_SHIELD01", "", {}),
        (9, "Mass Hysteria", "field", M + "MENTAL_LUNACY_FIELD", M + "MENTAL_DEBUFF_HEAD01", dict(leaves=True)),
        (12, "Telekinetic Pull", "pull", M + "MENTAL_MASS_LEVITATION", M + "MENTAL_TKAURA_SHORT", dict(against=True)),
        (15, "Pyrokinesis", "blast", M + "MENTAL_CHARGEUP_HEAD", M + "MENTAL_ON_FIRE_START", dict(animation="ATTACKHEADPROJECTILE01")),
        (18, "Psychic Empowerment", "buff", M + "MENTAL_POWERBUFF_01", "", {}),
        (21, "Telekinetic Hold", "trap", M + "MENTAL_TK_OBJECT01", M + "MENTAL_TKBUBBLE", {}),
        (24, "Psi-Beam", "beam", M + "MENTAL_PSIBEAM_HEAD", M + "MENTAL_PSIBEAM_IMPACT", dict(channel="head", against=True)),
        (27, "Mind over Body", "heal", M + "MENTAL_MINDOVERBODY", "", {}),
        (30, "Mass Terror", "ultimate", M + "MENTAL_TERROR_FIELD", M + "MENTAL_EXPLOSION_01", dict(leaves=True)),
    ]),
    (74779, "Nature", "Poisoned", [
        (1, "Bug Bomb", "blast", N + "NATURE_LIGHT_PROJECTILE", N + "NATURE_EXPLOSION_01", dict(cost=100, cooldown=2, against=True)),
        (1, "Thorn Shot", "bolt", N + "NATURE_LIGHT", N + "NATURE_LIGHT_IMPACT", dict(leaves=True)),
        (3, "Harvest", "drain", N + "NATURE_HARVEST", N + "NATURE_GENERIC_IMPACT", dict(against=True)),
        (6, "Blossom", "heal", N + "NATURE_HEAL", "", {}),
        (9, "Vine Lash", "cone", N + "NATURE_VINE_CONE", N + "NATURE_GENERIC_IMPACT", {}),
        (12, "Hive Shield", "shield", N + "NATURE_SHIELD01", "", {}),
        (15, "Carnivorous Plants", "trap", N + "NATURE_CARNIV_SPROUTS01", N + "NATURE_PLANT_STUN", dict(against=True)),
        (18, "Poison", "plague", N + "INSECT_ACID_SPIT", N + "NAT_POISON_IMPACT", dict(leaves=True)),
        (21, "Roar", "knock", N + "NATURE_ROAR01", N + "NATURE_GENERIC_IMPACT", {}),
        (24, "Serpent Call", "buff", N + "NATURE_BUFF", "", {}),
        (27, "Healing Field", "heal", N + "NATURE_HEALING_FIELD", "", dict(heal=0.1, hot=0.08, seconds=10, cooldown=14)),
        (30, "Chaotic Growth", "ultimate", N + "NATURE_CHAOTIC_GROWTH_FIELD", N + "NATURE_CHAOTIC_GROWTH_SPIKES", dict(leaves=True)),
    ]),
    (175798, "Gadgets", "Dazed", [
        (1, "Gauss Grenade", "blast", G + "GADGET_GRENADE01", G + "GADGET_GRENADE_EXPLOSION01", dict(cost=100, cooldown=2, against=True, animation="ATTACKTHROWNPROJECTILE01")),
        (1, "Sleep Dart", "trap", G + "GADGET_SLEEP_DART01", G + "GADGET_SLEEP_DART01_STUCK", dict(shape="one", damage=30, cost=100, cooldown=6, animation="ATTACKTHROWNBASIC01", leaves=True)),
        (3, "Taser Pull", "pull", G + "GADGET_TASERLINE", G + "GADGET_TASERLINE_IMPACT", dict(leaves=True)),
        (6, "Defibrillator", "heal", G + "GADGET_DEFIBRILLATOR01", "", dict(animation="ATTACKDEVICEABILITYSELF01")),
        (9, "Cryo-Foam", "cone", G + "GADGET_CRYOFOAM_BOTH", G + "GADGET_CRYOFOAM_ROOT", {}),
        (12, "Fear Gas", "field", G + "GADGET_ASPHYXIATION_GAS_FIELD", G + "GADGET_NEURO_NEUTRALIZER", {}),
        (15, "Sticky Bomb", "blast", G + "GADGET_STICKY_BOMB01", G + "GADGET_STICKY_BOMB01_EXPLOSION", dict(animation="ATTACKTHROWNHEAVY01", against=True)),
        (18, "Stealth Shield", "shield", G + "GADGET_SHIELD01", "", dict(animation="ATTACKDEVICEABILITYSELF01")),
        (21, "Photon Blast", "beam", G + "GADGET_PHOTON_BEAM_RIGHT_HAND", G + "GADGET_PHOTON_BEAM_IMPACT", dict(channel="hands")),
        (24, "EMP Pulse", "knock", G + "GADGET_EMP", G + "GAD_GENERIC_IMPACT", dict(against=True, animation="ATTACKTHROWNAOE01")),
        (27, "Battle Drugs", "buff", G + "GADGET_POWERBUFF_01", "", dict(animation="ATTACKDEVICEABILITYSELF01")),
        (30, "Bunker Buster", "ultimate", G + "GADGET_BUNKER_BUSTER", G + "GADGET_HOMING_BOMB_EXPLOSION", {}),
    ]),
    (197247, "Sorcery", "in Bad Karma", [
        (1, "Soul Bolt", "bolt", V + "RAVEN_SOUL_ATTACK_PROJECTILE", S + "POWERSET_SOR_SOUL_BOLT_AOE_IMPACT_01", dict(against=True)),
        (1, "Karmic Backlash", "dot", V + "ICONIC_RAVEN_BEAM01", V + "RAVEN_LIGHT_IMPACT", dict(leaves=True)),
        (3, "Circle of Destruction", "field", S + "POWERSET_SOR_CIRCLE_OF_DESTRUCTION_01_12SEC", S + "POWERSET_SOR_CIRCLE_OF_DESTRUCTION_DEBUFF_01", dict(leaves=True)),
        (6, "Circle of Protection", "heal", S + "POWERSET_SOR_CIRCLE_OF_PROTECTION_01_12SEC", S + "POWERSET_SOR_CIRCLE_OF_PROTECTION_UNIT_HEAL_01", {}),
        (9, "Weapon of Destiny", "buff", S + "POWERSET_SOR_RITUALISTIC_WORD_POWER_BOOST_PET", "", {}),
        (12, "Soul Storm", "burst", V + "RAVEN_AOE_BLAST", V + "RAVEN_EXPLOSION_01_TINT_SMALL", dict(against=True)),
        (15, "Soul Siphon", "drain", V + "ICONIC_RAVEN_TORNADO_BEAM", V + "RAVEN_LIGHT_IMPACT", {}),
        (17, "Arcane Sweep", "pull", V + "RAVEN_PUSH", V + "RAVEN_LIGHT_IMPACT", dict(leaves=True, animation="ATTACKRINGABILITYSELF01")),
        (20, "Soul Barrage", "blast", S + "POWERSET_SOR_OFFERING_SUMMON_PET", V + "RAVEN_EXPLOSION_01_TINT", dict(against=True)),
        (25, "Final Ruin", "knock", V + "RAVEN_PUSH", V + "RAVEN_LIGHT_IMPACT", {}),
        (30, "Offering of Souls", "ultimate", S + "SORCERY_FIELD_12SEC_GREEN", V + "RAVEN_EXPLOSION_01_TINT", {}),
    ]),
    (1810455, "Quantum", "Graviton-Charged", [
        (1, "Time Bomb", "bolt", Q + "QTM_CHARGEUP", Q + "QTM_LIGHT_IMPACT01", dict(leaves=True)),
        (1, "Gravity Bomb", "blast", Q + "POWERSET_QTM_GRAVITY_BOMB_PROJECTILE_01", Q + "POWERSET_QTM_GRAVITY_BOMB_AOE_HEAVY_IMPACT_01", dict(cooldown=4, leaves=True)),
        (3, "Alcubierre Wave", "cone", Q + "POWERSET_QTM_ALCUBIERRE_WAVE", Q + "POWERSET_QTM_ALCUBIERRE_WAVE_UNIT_DAMAGE_ONLY_IMPACT", dict(against=True)),
        (6, "Gravity Well", "pull", Q + "POWERSET_QTM_GRAVITY_WELL_AOE", Q + "POWERSET_QTM_GRAVITY_WELL_UNIT_DEBUFF", dict(leaves=True)),
        (9, "Quantum Tunneling", "restore", Q + "QTM_POWER_RESTORE01", "", {}),
        (12, "Warp Barrage", "beam", Q + "QTM_BEAM01", Q + "QTM_BEAM_IMPACT", dict(against=True)),
        (15, "Distortion Wave", "knock", Q + "QTM_GRAVITY_WAVE", Q + "QTM_GENERIC_IMPACT", dict(against=True)),
        (18, "Time Shift", "trap", Q + "QTM_PROJECTILE_MUZZ", Q + "QTM_STASIS01", {}),
        (21, "Event Horizon", "shield", Q + "QTM_SHIELD01", "", {}),
        (24, "Tachyon Blast", "burst", Q + "QTM_AOE01", Q + "QTM_HEAVY_IMPACT01", dict(against=True)),
        (30, "Singularity", "ultimate", Q + "QTM_SINGULARITY", Q + "POWERSET_QTM_SINGULARITY_AOE_IMPACT", {}),
    ]),
    (1932154, "Celestial", "Corrupted", [
        (1, "Smite", "bolt", C + "CEL_LIGHT", C + "CELESTIAL_HOLINESS_SMITE", dict(combo=chain(
            "tap ranged", "Smite", C + "CEL_LIGHT_PROJECTILE", C + "CELESTIAL_HOLINESS_SMITE", SHOTS[:2], [90, 105],
            [step("hold ranged", "Wrath of the Presence", C + "CELESTIAL_HOLINESS_FROM_ON_HIGH", C + "CELESTIAL_HOLINESS_EXPLOSION", "ATTACKHANDBLASTFINISHER03", 230, shape="blast", radius=6, targets=6, against="Corrupted")]))),
        (1, "Admonish", "strike", C + "CELESTIAL_HOLINESS_ADMONISH", C + "CEL_PUNCH_IMPACT", dict(animation="ATTACKOPENHANDCOMBO03", damage=95, combo=BLIGHT)),
        (3, "Plague", "plague", C + "CELESTIAL_DEMONIC_CURSE", C + "CELESTIAL_DEMONIC_CONTAGION", dict(leaves=True, cooldown=4, animation="ATTACKENCASEMENT", combo=[
            step("hold ranged", "Malediction", C + "CELESTIAL_DEMONIC_DEATHMARK", C + "CELESTIAL_DEMONIC_EXPLOSION", "ATTACKHANDBLASTFINISHER06", 190, shape="blast", radius=7, targets=6, tick=26, seconds=6, against="Corrupted")])),
        (6, "Benediction", "heal", C + "CELESTIAL_HOLINESS_BENEDICTION", "", dict(combo=[
            step("tap ranged", "Renew", C + "CELESTIAL_HOLINESS_RENEW", "", "ATTACKRINGABILITYSELFEND01", 0, shape="self", heal=0.12, hot=0.03, seconds=6)])),
        (9, "Haunt", "plague", C + "CELESTIAL_DEMONIC_HAUNT", C + "CEL_GENERIC_IMPACT_DARK", dict(leaves=True)),
        (12, "Divine Light", "cone", C + "CELESTIAL_HOLINESS_DIVINELIGHT_DPS", C + "CEL_GENERIC_IMPACT", dict(against=True)),
        (15, "Blessing", "shield", C + "CELESTIAL_HOLINESS_SHIELD", "", {}),
        (18, "Virulent Touch", "drain", C + "CELESTIAL_DEMONIC_VAMPIRIC", C + "CEL_PUNCH_IMPACT_DARK", {}),
        (21, "Retribution", "burst", C + "CELESTIAL_HOLINESS_RETRIBUTION", C + "CEL_EXPLOSION_01", dict(against=True, combo=BLIGHT)),
        (24, "Defile", "field", C + "CELESTIAL_DEMONIC_DEFILE", C + "CELESTIAL_DEMONIC_DEATHMARK", dict(leaves=True)),
        (27, "Anoint", "buff", C + "CELESTIAL_HOLINESS_ANOINT_BOTH", "", {}),
        (30, "Heaven's Wrath", "ultimate", C + "CELESTIAL_HOLINESS_HEAVENSWRATH", C + "CELESTIAL_HOLINESS_EXPLOSION", {}),
    ]),
    (2636096, "Munitions", "Burning", [
        (1, "Chain Grenade", "blast", U + "MUN_POW_SHRAPGRENADE_MUZZ", U + "MUN_POW_CHAIN_GRENADE", dict(cost=100, cooldown=2, animation="ATTACKTHROWNPROJECTILE01", leaves=True)),
        (1, "Shotgun", "strike", U + "MUN_POW_SHOTGUN_MUZZLE", U + "MUN_LIGHT_IMPACT01", dict(animation="ATTACKRIFLEBASIC01", radius=11, targets=5, combo=chain(
            "tap ranged", "Railgun", U + "MUN_POW_RAILGUNS_MUZZLE", U + "MUN_POW_RAILGUNS_IMPACT", ["ATTACKRIFLEBASIC02", "ATTACKRIFLEBASIC01"], [90, 110],
            [step("hold ranged", "Rocket", U + "MUN_POW_ROCKET_MUZZLE_LONG", U + "MUN_POW_ROCKET_IMPACT", "ATTACKRIFLEHEAVY01", 230, shape="blast", radius=6, targets=6, against="Burning")]))),
        (3, "Particle Beam", "beam", U + "MUN_POW_PARTICLE_BEAM", U + "MUN_POW_PARTICLE_IMPACT", dict(channel="gun")),
        (5, "Rocket Launcher", "blast", U + "MUN_POW_ROCKET_PROJECTILE", U + "MUN_POW_ROCKET_IMPACT", dict(animation="ATTACKRIFLEHEAVY01", damage=110, leaves=True)),
        (7, "Survival Instinct", "heal", U + "MUN_POW_SURVIVAL", "", dict(animation="ATTACKRIFLEABILITYSELF01")),
        (10, "Net Launcher", "trap", U + "MUN_POW_NET_PROJECTILE", U + "MUN_POW_NET_HOLD01", dict(animation="ATTACKRIFLEPROJECTILE01")),
        (13, "Bullet Frenzy", "cone", U + "MUN_POW_MINIGUN_MUZZLE", U + "MUN_POW_CHAINGUN_IMPACT", dict(channel="gun", against=True)),
        (16, "Shrapnel Grenade", "burst", U + "MUN_POW_SHRAPGRENADE_AOE", U + "MUN_LIGHT_IMPACT01", dict(against=True)),
        (19, "Smoke Grenade", "shield", U + "MUN_POW_SMOKEGRENADE_AOE", "", {}),
        (22, "Flak Cannon", "knock", U + "MUN_POW_FLAK_MUZZLE", U + "MUN_POW_FLAK_EXPLOSION", dict(against=True, animation="ATTACKRIFLEAOE01")),
        (25, "Ammunition Belt", "buff", U + "MUN_POW_POWERBUFF", "", dict(animation="ATTACKRIFLEABILITYSELF01")),
        (30, "Mini-Nuke", "ultimate", U + "MUN_POW_SPLOSION_AOE", U + "MUN_POW_MINI_NUKE_EXPLOSION", dict(animation="ATTACKRIFLESPECIAL04")),
    ]),
    (3050978, "Water", "Crushed", [
        (1, "Dehydrate", "dot", W + "WAT_DEHYDRATE", W + "WAT_GENERIC_DOT", dict(animation="ATTACKWATERDEHYDRATE01", leaves=True)),
        (1, "Crashing Wave", "strike", W + "WAT_CRASHING_WAVE", W + "WAT_RUSHING_WATERS_HIT", dict(animation="ATTACKWATERRUSHBASIC01", radius=10, targets=5, leaves=True, combo=AQUATIC)),
        (3, "Aquatic Arsenal", "strike", W + "WAT_LIQUID_SWORD", W + "WAT_IMPACT_SMALL", dict(animation="ATTACKWATERRUSHBASIC01", damage=80, combo=AQUATIC + TSUNAMI)),
        (4, "Soothing Mist", "heal", W + "WAT_SOOTHE_01", W + "WAT_GENERIC_HEAL_IMPACT", dict(animation="DEFENSEWATERSOOTH01")),
        (6, "Ebb", "pull", W + "WAT_EBB_FLOW_PULL", W + "WAT_IMPACT_SMALL", dict(animation="ATTACKWATEREBB01", leaves=True, combo=[
            step("tap melee", "Flow", W + "WAT_EBB_FLOW_PUSH", W + "WAT_IMPACT_SMALL", "ATTACKWATERFLOW01", 150, shape="around", radius=9, targets=8, control="knock", hold=3)])),
        (8, "Riptide", "cone", W + "WAT_RIPTIDE", W + "WAT_RUSHING_WATERS_HIT", dict(animation="ATTACKWATERRIPTIDE01", channel=False, damage=120, combo=AQUATIC)),
        (10, "Aqualance", "bolt", W + "WATER_PS_AQUALANCE", W + "WAT_IMPACT_SMALL", dict(animation="ATTACKWATERAQUALANCE01", damage=190, cost=200, cooldown=6, against=True)),
        (12, "Bubble", "shield", W + "WAT_BUBBLE_SHIELD", "", dict(animation="DEFENSEWATERMEND01")),
        (14, "Waterspout", "blast", W + "WAT_SPOUT", W + "WAT_GEYSER_03", dict(animation="ATTACKWATERSPOUT01")),
        (16, "Tsunami Strikes", "bolt", W + "WATER_PS_TSUNAMI_STRIKE", W + "WATER_PS_TSUNAMI_STRIKE_HIT", dict(animation="ATTACKWATERSCOURGE01", cooldown=1.5, combo=TSUNAMI)),
        (17, "Drown", "trap", W + "WAT_WHIRLPOOL", W + "WAT_SUBMERGE_HIT", dict(animation="ATTACKWATERUNDERTOW01", leaves=True)),
        (19, "High Tide", "buff", W + "WAT_HIGH_TIDE_BUFF", "", dict(animation="DEFENSEWATERBLESSING01", weapon=45)),
        (21, "Cloudburst", "beam", W + "WAT_CLOUDBURST_BEAM", W + "WAT_CLOUDBURST_IMPACT", dict(against=True)),
        (23, "Tempest Guard", "shield", W + "WTR_TEMPEST_GUARD", "", dict(animation="DEFENSEWATERTEMPEST01", shield=0.3, hot=0.03)),
        (25, "Call of the Deep", "burst", W + "WAT_CALL_DEEP", W + "WTR_SPLASH_AOE", dict(animation="ATTACKWATERCALLDEEP01", against=True)),
        (27, "Shark Frenzy", "blast", W + "WAT_SHARK_STAMPEDE", W + "WAT_SHARK_STAMPEDE_SPLASHES", dict(damage=160, cost=300, cooldown=10, against=True)),
        (30, "Typhoon", "ultimate", W + "WAT_RUSHING_WATERS", W + "WTR_SPLASH_AOE", dict(animation="ATTACKWATERCALLDEEP01", damage=500)),
    ]),
    # The game's own Ice abilities that were recorded stay as they are (ice.json); these come on top.
    (2324, "Ice", "Frostbitten", [
        (6, "Ice Bolt", "bolt", I + "ICE_LIGHT", I + "ICE_LIGHT_IMPACT", dict(leaves=True)),
        (8, "Freeze Ray", "beam", I + "POWERSET_ICE_FREEZE_RAY_BEAM_WITH_HAND_CAST", I + "ICE_FREEZERAY_IMPACT", dict(leaves=True)),
        (10, "Arctic Gust", "cone", I + "ICE_ARCTICGUST_BOTH", I + "ICE_GENERIC_IMPACT", dict(leaves=True)),
        (12, "Winter Ward", "shield", I + "ICE_WINTERWARD_SHIELD", "", {}),
        (14, "Bitter Winds", "field", I + "ICE_CHILLING_AURA", I + "ICE_IMPACT_ICE", dict(leaves=True)),
        (16, "Inescapable Storm", "pull", I + "ICE_PULL_01", I + "ICE_PULL_IMPACT_01", {}),
        (18, "Deep Freeze", "trap", I + "ICE_DEEPFREEZE_BOTH", I + "ICE_DEEPFREEZE_BLOCK", {}),
        (20, "Hibernation", "heal", I + "ICE_HIBERNATION", "", {}),
        (22, "Ice Elemental", "buff", I + "ICE_DPS_ARMOR_01", "", {}),
        (24, "Avalanche", "blast", I + "ICE_AVALANCHE_BOTH", I + "ICE_AOE_HEAVY_IMPACT", dict(against=True)),
        (27, "Shatter Restraints", "knock", I + "ICE_SHATTER", I + "ICE_SHARDS_IMPACT", dict(against=True)),
        (30, "Wintry Tempest", "ultimate", I + "ICE_WINTRY_TEMPEST", I + "ICE_EXPLOSION_LARGE01", {}),
    ]),
    # The user's own power. The first six and their animations are theirs, the rest is made to go with them. `at`: when it
    # does something, `burst`: an effect on the hero in that moment; the animations are cut in tools/rebirth_anims.py.
    (1_979_000_001, "Atomic Re Imagined", "Irradiated", [
        (1, "Critical Mass", "strike", B + "ATM_BRAWL_COMBO1", A + "ATM_GENERIC_IMPACT", dict(animation="ATTACKHEADCOMBO01", damage=100, cooldown=0.8, combo=CRITICAL, text="Close up: tap melee twice more, and the third blow goes off.")),
        (1, "Gathering Blast", "blast", A + "ATM_POW_NEUTRON_BOMB_CHARGEUP", A + "ATM_POW_NEUTRINO_BLAST", dict(animation="ATTACKCOMBOPARTC01", at=[0.6], reach=16, radius=7, targets=8, damage=175, cost=150, cooldown=3, leaves=True, burst=B + "ATM_EXPLOSION_01", text="Gathers atomic energy in a leap and throws it at enemies at mid range.")),
        (2, "Power Drain", "drain", A + "ATM_POW_ATOMIC_BLAST", A + "ATM_CHANNEL_IMPACT", dict(channel=None, animation="ATTACKSHORTHANDHELDSPECIAL01", at=[0.52, 0.85, 1.18], reach=26, damage=210, steal=0.5, restore=0.28, cost=100, cooldown=5, against=True, text="Pulls the energy out of an enemy: it is hurt, you are healed and get power back.")),
        (4, "Power Absorption", "shield", A + "ATM_POW_AOE_PULL_IN", "", dict(animation="ATTACKTELL01", at=[0.6], shield=0.4, restore=0.25, cost=100, burst=B + "ATOMIC_AURA", burst_seconds=10, text="Draws in the energy around you and wears it as a shield.")),
        (6, "Chain Reaction", "bolt", A + "ATM_PROJECTILE", A + "ATM_HEAVY_IMPACT", dict(animation="ATTACKSHORTHANDHELDPROJECTILE01", damage=110, cooldown=1, leaves=True, combo=SPLIT, text="A bolt that starts a chain of shots.")),
        (8, "Uncased Power", "shield", A + "ATM_CHARGEUP_BOTH", "", dict(animation="GLUTTONYGOOTHROW01", at=[0.58], shield=0.5, weapon=15, seconds=12, cooldown=16, burst=B + "ATM_EXPLOSION_01", cover=STONE, cover_seconds=12, text="Lets go of all restraint: your body turns to stone, a strong shield, and you hit harder as long as it lasts.")),
        (10, "Chest Reactor", "cone", B + "ATM_MUZZLE_BLAST_CHEST", A + "ATM_GENERIC_IMPACT", dict(channel=None, animation="ATTACKCHESTBLAST01", damage=230, cooldown=5, against=True, text="Opens the reactor in your chest at everybody in front of you.")),
        (12, "Fallout", "field", A + "ATM_POW_RADIATION_FIELD", A + "ATM_DOT_RECEIVE", dict(leaves=True, text="Radiation stays around you and hurts whoever is near.")),
        (14, "Isotope Recovery", "heal", A + "ATM_POW_PROTON_THERAPY", A + "ATM_POW_HEAL_IMPACT", dict(text="Heals you, and goes on for some seconds.")),
        (16, "Event Core", "pull", A + "ATM_POW_AOE_PULL_IN_02", A + "ATM_POW_PARTICLE_RIFT", dict(leaves=True, text="Everybody near is pulled into your core.")),
        (18, "Half-Life", "dot", A + "ATM_POW_IRRADIATE_BEAM", A + "ATM_POW_IRRADIATE_DOT", dict(tick=34, leaves=True, text="An enemy falls apart, a little every second.")),
        (20, "Meltdown", "knock", A + "ATM_POW_NEUTRON_AOE", A + "ATM_HEAVY_IMPACT", dict(animation="ATTACKHEADSTOMPANDPUNCH01", damage=150, against=True, burst=A + "ATM_POW_PHOTON_BURST", text="Slams the ground and blows everybody away. Best on the irradiated.")),
        (23, "Overclock", "buff", A + "ATM_CHARGEUP", "", dict(weapon=45, seconds=15, text="Runs hot: you hit much harder for some seconds.")),
        (26, "Critical Shift", "restore", A + "ATM_POW_BUFF_BOTH", "", dict(text="Turns matter into power.")),
        (28, "Atomic Eruption", "ultimate", B + "ATOMIC_CHARGEUP_CHESTHP", A + "ATM_HEAVY_IMPACT", dict(animation="MEGABLASTATTACK01", at=[1.83], damage=360, radius=14, shield=0.6, seconds=14, leaves=True, burst=A + "ATM_NUCLEAR_PRESSURE", text="Gathers everything before your chest, then throws the arms open: pure orange energy hurts everybody near and shields you.")),
        (30, "Atomic Devastation", "ultimate", B + "ATOMIC_CHARGEUP", A + "ATM_POW_NEUTRINO_BLAST", dict(animation="ATTACKXADUSPECIAL01", at=[1.93], damage=620, radius=18, targets=14, leaves=True, aura=B + "ATOMIC_AURA_LARGE", aura_seconds=2.6, cover=GLOW, cover_seconds=2.8, cover_early=True, burst=A + "ATM_NUCLEAR_PRESSURE", text="You rise and glow with atomic energy, then bring all of it down at once.")),
    ]),
    # Seven moves, one for each key, and all of them there from the first level. A new one goes at the end: heroes know them by their numbers.
    (1_979_000_002, "Energy", "", [
        (1, "Energy Blade", "strike", "", "", dict(look="blade", animation="ATTACKONEHANDCOMBO01", damage=120, targets=4, cost=50, cooldown=0.6, combo=BLADE, text="A sword of pure energy grows out of your hand and cuts everybody in front of you.")),
        (1, "Twin Energy Blades", "strike", "", "", dict(look="twin", animation="ATTACKDUALWIELDFLURRY01", at=[0.044, 0.259, 0.487, 1.1], goes_on=CROSSED, damage=240, targets=6, cost=100, cooldown=2, combo=TWIN, text="A blade on each hand, and a flurry of cuts that ends crossed.")),
        (1, "Energy Blast", "blast", "", "", dict(look="blast", animation="ATTACKONEHANDCHANNEL01", at=[0.76], reach=30, radius=6, damage=190, cost=100, cooldown=2, control="knock", hold=2, text="You draw the arm back while energy gathers in your palm, and fire it. It explodes where it hits.")),
        (1, "Overload Beam", "beam", "", "", dict(look="beam", channel=None, animation="ATTACKOPENHANDCHANNELSTART01", at=[0.72, 1.17, 1.62, 2.07], goes_on=HELD, reach=30, damage=300, cost=150, cooldown=4, text="Both hands let go of everything at once: a beam that burns the same enemy again and again.")),
        (1, "Energy Barrier", "shield", "", "", dict(look="shield", animation="ATTACKRINGABILITYSELF01", at=[0.5], shield=0.5, heal=0.2, seconds=10, cost=150, cooldown=10, text="A dome of hard light closes around you. It takes damage in your place and heals you.")),
        (1, "Supernova", "burst", "", "", dict(look="nova", icon=33, animation="SUPERPOWERCONJUREBALL01", at=[1.2], radius=16, damage=430, targets=12, cost=300, cooldown=12, control="knock", hold=3, text="You gather a star over your head and let it go out, over everybody around you.")),
        (1, "Renewal", "heal", "", "", dict(look="heal", at=[0.5], heal=0.3, rescue=0.25, hot=0.04, seconds=6, cost=150, cooldown=10, text="You turn the energy inwards: it closes your wounds at once, and goes on for some seconds. When you are nearly down it heals almost twice as much.")),
    ]),
    # Eight moves. DCUO casts nothing from the last two places of its bar; the layer asks for those (`cast-place`).
    (1_979_000_003, "Lanterns Light", "", [
        (1, "Construct Fist", "blast", "", "", dict(look="fist", icon=63, animation="ATTACKRINGHEAVY01", reach=25, radius=4, targets=3, damage=130, cost=50, cooldown=0.6, combo=FISTS, text="A giant fist of solid light flies out of your ring. Go on and a second one follows, then one out of the sky.")),
        (1, "War Hammer", "strike", "", "", dict(look="hammer", icon=0, animation="ATTACKTWOHANDSPECIAL05", radius=9, targets=6, damage=230, cost=100, cooldown=2, combo=HAMMER, text="You forge a hammer bigger than you are and bring it down on everybody in front of you. Go on, and the second blow throws them.")),
        (1, "Light Gatling", "beam", "", "", dict(look="gatling", channel=None, animation="ATTACKRINGCHANNELSTART01", at=[0.55, 0.8, 1.05, 1.3, 1.55, 1.8, 2.05], goes_on=SPINS, reach=30, damage=320, cost=150, cooldown=4, text="A gatling gun of light spins up on your arm and empties itself into one enemy.")),
        (1, "Chains of Will", "pull", "", "", dict(look="chain", animation="ATTACKWHIPCONSTRUCTHEAVY02", radius=20, damage=90, targets=8, cost=150, cooldown=6, text="Chains shoot out of your ring, catch everybody around you and drag them to your feet.")),
        (1, "Lantern Cage", "trap", "", "", dict(look="cage", at=[0.6], reach=28, radius=6, damage=80, targets=5, cost=150, cooldown=8, text="Cages of light crash down on an enemy and those near it. Nobody in there goes anywhere for five seconds.")),
        (1, "In Brightest Day", "heal", "", "", dict(look="oath", icon=84, at=[0.7], heal=0.25, hot=0.03, shield=0.3, restore=0.2, seconds=8, cost=100, cooldown=12, text="You charge your ring at the battery. It heals you, gives you power back, and shields of light circle you for some seconds.")),
        (1, "Squadron", "blast", "", "", dict(look="jets", icon=79, animation="ATTACKRINGCHANNEL01", at=[1.0, 1.2, 1.4], reach=30, radius=8, targets=8, damage=390, cost=250, cooldown=10, control="knock", hold=2, text="Three fighter jets of light dive over your head and empty everything they have on your enemies.")),
        (1, "Light Express", "cone", "", "", dict(look="train", icon=33, channel=None, animation="SUPERPOWERCONJUREBALL01", at=[0.95, 1.15, 1.35], radius=26, targets=12, damage=480, cost=300, cooldown=14, control="knock", hold=3, text="A gate opens behind you, and a whole train of light runs over everybody in front of you.")),
    ]),
]
# Animations for the abilities of Rage, which had the same one for everything (rage.json has the rest about them), and their combos.
RAGE = {
    "Revenge": "ATTACKSHIELDLEAPINGSTAB01", "Violence": "ATTACKRINGAOE01", "Frenzy": "ATTACKOPENHANDPUNCHFLURY01", "Redirected Rage": "ABILITYSELFWOLVIE01", "Severe Punishment": "ABILITYSELFSHAZAM01",
    "Infuriate": "ATTACKRINGABILITYSELF01", "Without Mercy": "ATTACKOPENHANDAOE01", "Plasma Retch": "ATTACKHEADPROJECTILE01", "Rage Blast": "ATTACKRINGPROJECTILE01", "Berserk": "ABILITYSELFSHAZAM01",
    "Relentless Anger": "ATTACKTWOHANDLUNGEHEAVY01", "Remorseless Recovery": "ATTACKRINGABILITYSELF01", "Bloodlust": "ABILITYSELFWOLVIE01", "Frenetic Bombardment": "ATTACKHANDBLASTBASIC04", "Lacerate": "ATTACKOPENHANDCOMBO03",
    "Vindictive": "ABILITYSELFSHAZAM01", "Galling Eruption": "ATTACKRAINOFFIRE", "Eviscerating Chain": "ATTACKWHIPCONSTRUCTHEAVY01", "Ire": "ICEBREAKOUT01", "Dreadful Blast": "ATTACKOPENHANDPROJECTILE01",
    "Ragebringer": "ATTACKRINGCHANNEL01", "Channel Hate": "", "Outrage": "ATTACKOPENHANDHEAVY01", "Mangle": "ATTACKTWOHANDSPECIAL01",
}
RAGE_COMBOS = {
    "Revenge": [step("tap melee", "Revenge Finish", J + "RAG_REVENGE_FINISH", J + "RAG_HEAVY_IMPACT_02", "ATTACKSHIELDSPINNINGDOWNWARDCROSS01", 170, targets=5)],
    "Outrage": chain("tap melee", "Outrage", J + "RAG_BLADES_BOTH", J + "RAG_FRENZY_IMPACT", ["ATTACKDUALWIELDCONSTRUCTBASIC01", "ATTACKDUALWIELDCONSTRUCTBASIC02", "ATTACKDUALWIELDCONSTRUCTBASIC03"], [85, 95, 115],
                     [step("hold melee", "Mania", J + "RAG_MANIA_SPIN01", J + "RAG_HEAVY_IMPACT", "ATTACKWINDMILLCOMBO01", 240, shape="around", radius=8, targets=8)]),
    "Lacerate": chain("tap melee", "Lacerate", J + "RAG_BLADES_BOTH", J + "RAG_H_IMPACT", ["ATTACKDUALWIELDCONSTRUCTBASIC02", "ATTACKDUALWIELDCONSTRUCTBASIC05"], [95, 150], last=dict(tick=24, seconds=6)),
    "Mangle": [step("hold melee", "Overhead Mangle", J + "RAG_CONSTRUCT_HANDS_BOTH", J + "RAG_CRASH_END_HEAVY", "ATTACKTWOHANDSPECIAL05", 210, targets=5, control="knock", hold=3)],
    "Eviscerating Chain": [step("tap melee", "Eviscerate", J + "RAG_EVISCERATE_FINISH", J + "RAG_HEAVY_IMPACT", "ATTACKWHIPCONSTRUCTHEAVY02", 200, targets=5)],
    "Dreadful Blast": chain("hold ranged", "Dreadful Explosion", J + "RAG_BLAST", J + "RAG_EXPLOSION_01", ["ATTACKHANDBLASTFINISHER03", "ATTACKHANDBLASTFINISHER06"], [130, 220], last=dict(shape="blast", radius=6, targets=6)),
    "Rage Blast": chain("tap ranged", "Rage Blast", J + "RAG_LIGHT_PROJECTILE", J + "RAG_IMPACT_SMALL", SHOTS[:2], [90, 130]),
}
# The iconic powers of the skill tree: name, the number of its icon, kind, effects, what is different. Whoever buys one can use it with any power.
ICONIC = {
    "Heat Vision": (82, "beam", "DCFXICOHRO_SUPER_HEATV_LP.ICONIC_SUPERMAN_HEAT_VISION_LOOP", "DCFXICOHRO_SUPER_HEATV_IMP.ICONIC_SUPERMAN_HEAT_VISION_IMPACT", dict(channel="head", leaves="Burning", tick=20, seconds=5, text="Blasts your enemy with ocular heat beams.")),
    "Freezing Breath": (85, "cone", "DCFXICOHRO_SUPER_COLDB_LP.ICONIC_SUPERMAN_COLD_BREATH_LOOP", I + "ICE_GENERIC_IMPACT", dict(channel="head", control="hold", hold=3, leaves="Frostbitten", text="Blasts your enemies with freezing breath and freezes them where they are.")),
    "Sonic Cry": (86, "burst", "DCFXICOHRO_CANARY_SHOUT.CANARY_AOE", G + "GADGET_DIZZY01", dict(animation="ATTACKHEADAOE01", control="hold", hold=2, leaves="Dazed", text="Unleashes a sound blast against nearby enemies and stuns them.")),
    "Sonic Shout": (91, "cone", "DCFXICOHRO_CANARY_SHOUT.CANARY_SHOUT_LOOP", G + "GADGET_DIZZY01", dict(channel="head", against="Dazed", text="Channels a cone of sonic energy.")),
    "Word of Power": (89, "ultimate", Z + "SHAZAM_ZEUS_FURY", E + "ELECTRICAL_LIGHTNING_BOLT01", dict(animation="ABILITYSELFSHAZAM01", radius=12, heal=0.4, restore=0.3, leaves="Electrified", text="Calls forth lightning that hits everybody near, heals you and gives power back.")),
    "Batarang Multi-Shot": (81, "blast", X + "BAT_HEAVY_BATARANG_01", X + "BAT_HEAVY_BATARANG_IMPACT_01", dict(animation="ATTACKTHROWNBACKFLIP01", radius=8, leaves="Dazed", control="knock", hold=2, text="A volley of Batarangs that stun, go off and knock down.")),
    "Bat Swarm": (312, "field", X + "ICONIC_BATMAN_AOE_BATSWARM", X + "BATMAN_SAP_IMPACT", dict(cost=5000, supercharge=True, cooldown=30, damage=120, tick=60, leaves="Dazed", text="Calls down a swarm of bats around you.")),
    "Mesmerizing Lasso": (80, "pull", "DCFXICOHRO_WNDW_LASSO.ICONIC_WONDER_WOMAN_LASSO", "DCFXICOHRO_WNDW_C_LASSO_IMP.ICONIC_WONDER_WOMAN_CHANNEL_LASSO_IMPACT", dict(shape="one", reach=25, radius=0, targets=1, animation="ATTACKWHIPCONSTRUCTHEAVY01", tick=20, seconds=5, text="Lassos an enemy and pulls it to you.")),
    "Nemesis Lasso": (320, "beam", Y + "ICONIC_WONDER_WOMAN_RED_LASSO_HANDLE", "DCFXICOHRO_WNDW_C_LASSO_IMP.ICONIC_WONDER_WOMAN_CHANNEL_LASSO_IMPACT_6SEC", dict(channel="whip", control="hold", hold=4, damage=260, text="Binds the target and hurts it as long as you hold on.")),
    "Amazonium Deflection": (79, "shield", "DCFXENVUNI_EP38_ALERT.DEFLECTION_BRACERS_SHIELD", "", dict(shield=0.45, animation="DEFENSEBLOCKGENERIC01", text="Deflects incoming attacks.")),
    "Hard-Light Shield": (84, "shield", L + "GL_ICONIC_SHIELD01", "", dict(shield=0.5, text="Encases you in a shield of light.")),
    "Security Drone": (88, "buff", X + "BAT_DRONE_BUFF01", "", dict(weapon=25, seconds=30, cooldown=30, animation="ATTACKDEVICEABILITYSELF01", text="A security drone helps you hit harder.")),
    "Pheromone Bloom": (87, "ultimate", "DCFXICOVIL_PIVY_PHEROMONE.ICONIC_POISEN_IVY_PHEROMONE", N + "NATURE_GENERIC_DIZZY_01", dict(radius=10, hot=0.05, seconds=8, leaves="Poisoned", text="An explosion of pheromones that stuns enemies and heals you.")),
    "Neo-Venom Boost": (90, "buff", "DCFXICOVIL_BANE_VENOM.ICONIC_BANE_VENOM", "", dict(cost=5000, supercharge=True, cooldown=30, weapon=80, shield=0.3, seconds=20, animation="EMOTEFLEX01", text="Venom: for some seconds you're far stronger and tougher.")),
    "Super-Strength": (100, "buff", "DCFXICOVIL_BANE_COMBAT_02.BANE_ROAR_01", "", dict(weapon=30, seconds=60, cost=0, cooldown=5, animation="EMOTECHESTPUFF01", text="Immense strength: your weapon hits harder for a minute.")),
    "Gag Glove": (63, "bolt", T + "TRICKSTER_BOX_GLOVE", G + "GADGET_BASIC_IMPACT01", dict(animation="ATTACKOPENHANDSPINNINGPUNCH01", damage=130, cooldown=4, control="knock", hold=3, leaves="Dazed", text="A lead-filled boxing glove on a spring.")),
    "Clown Box": (66, "ultimate", G + "GADGET_CLOWN_BOX_CAGE01", "DCFXICOVIL_JOKER_GAS_IMP.ICONIC_JOKER_GAS_IMPACT", dict(shield=0.5, seconds=10, tick=45, animation="ATTACKENCASEMENT", leaves="Dazed", text="You hide in a giant box that gasses everybody near.")),
    "Spore Pod": (309, "plague", "DCFXNPCGENPIPK_SPOREPOD01.NATURE_SPOREPOD_01", N + "NAT_POISON_IMPACT", dict(animation="ATTACKTHROWNHEAVY01", tick=30, seconds=12, leaves="Poisoned", text="An exploding spore pod that infects everybody near.")),
    "Shadow Curse": (311, "beam", V + "ICONIC_RAVEN_BEAM01", V + "RAVEN_LIGHT_IMPACT", dict(channel="cast", damage=280, cooldown=6, text="Blasts your target with shadow energy.")),
    "Atlan Brine Hulk": (313, "ultimate", Y + "ICONIC_SUMMON_BRINEHULK_AOE", W + "WTR_SPLASH_AOE", dict(shape="blast", reach=25, radius=8, tick=50, seconds=12, leaves="Crushed", text="A violent explosion of water, and what comes out of it.")),
    "Starbolt": (314, "bolt", "DCFXICOHRO_STARFIRE_COMBAT01.STARFIRE_PROJECTILE_FAKE", N + "NATURE_LIGHT_IMPACT", dict(animation="STARBOLTRENDINTOLINTOIDLE01", damage=110, text="Tosses a starbolt at an enemy.", combo="starbolt")),
    "Scarecrow's Fear Bomb": (321, "plague", "DCFXICOVIL_SCRCRW_GRENADE.ICONIC_SCRCRW_GRENADE01", "DCFXICOVIL_SCRCRW_GAS_NPC01.SCARECROW_FEAR_GAS_NPC01", dict(animation="ATTACKTHROWNPROJECTILE01", radius=10, control="hold", hold=3, leaves="Terrified", text="A fear gas bomb.")),
    "Magma Vortex": (322, "pull", Y + "ICONIC_OUTSIDER_OPS_LAVA_HAND_POWER", Y + "ICONIC_OUTSIDER_OPS_LAVA_FLOOR_10M", dict(shape="blast", reach=25, radius=12, tick=22, seconds=6, leaves="Burning", text="Swirling magma that pulls enemies together and burns them.")),
    "Sunstone Dust Blast": (340, "ultimate", Y + "ICONIC_AB_SUPERMAN_SUNSTONE_AURA_STK", Y + "ICONIC_AB_SUPERMAN_SUNSTONE_DAMAGE_IMPACT", dict(radius=10, damage=520, tick=50, seconds=12, animation="ATTACKHEADAOE01", text="An explosion of sunstone dust.")),
    "Exobyte Steal": (341, "drain", "DCFXENVUNI_FORTRESS.EXOBYTE_BURST_BEAM", "DCFXENVUNI_FORTRESS.EXOBYTE_BURST_BEAM_IMPACT", dict(channel="hands", damage=220, weapon=20, seconds=12, text="A damaging beam that makes you stronger.")),
    "Whiplash Payload": (349, "strike", J + "RAG_CHAIN_BEAM_R", U + "MUN_POW_FLAIL_IMPACT", dict(animation="ATTACKWHIPCONSTRUCTBASIC01", radius=12, damage=90, text="Strikes with a whip and marks an enemy with an explosive.", combo="payload")),
    "Black Hand Corruption": (366, "ultimate", "DCFXICOHRO_GL_COMBAT01.BLACKLANTERN_GRENADE_AOE", Y + "ICONIC_ABSOLUTE_BLACK_HAND_IMPACT_SPIKES_AIR", dict(radius=10, damage=480, control="hold", hold=5, leaves="Crushed", text="Releases the corruption of the Black Hand.")),
}


def iconic_number(name):
    return FIRST_ICONIC + list(ICONIC).index(name)


ICONIC_COMBOS = {
    "starbolt": lambda: chain("tap ranged", "Starbolt", "DCFXICOHRO_STARFIRE_COMBAT01.STARFIRE_PROJECTILE_FAKE", N + "NATURE_LIGHT_IMPACT", ["STARBOLTRENDINTOLINTOIDLE01", "STARBOLTLENDINTORINTOIDLE01", "STARBOLTRENDINTOLINTOIDLE01"], [115, 125, 140],
                              always=[step("hold ranged", "Starblast", N + "NATURE_CHARGE_HAND01", N + "NATURE_EXPLOSION_01", "ATTACKHANDBLASTFINISHER06", 260, shape="blast", radius=10, targets=8, cost=200)]),
    "payload": lambda: chain("tap melee", "Whiplash Payload", J + "RAG_CHAIN_BEAM_R", U + "MUN_POW_FLAIL_IMPACT", ["ATTACKWHIPCONSTRUCTBASIC02", "ATTACKWHIPCONSTRUCTBASIC03", "ATTACKWHIPCONSTRUCTBASIC04"], [95, 105, 120],
                             always=[step("tap ranged", "Bullet Storm Detonation", U + "MUN_POW_CHAINGUN_MUZZLE", U + "MUN_POW_FLAIL_EXPLOSION", "ATTACKDUALPISTOLAOE02", 240, shape="around", radius=15, targets=8, cost=150)]),
}


# Pictures for the moves that are only for show: the first whose word is in the name; the fist of Super-Strength for the rest.
ROLE_ICONS = [(("Block", "Orbital"), 79), (("Shield",), 84), (("Meditation",), 89), (("Fire",), 82), (("Lock", "Mechanical"), 88), (("Bat ",), 81), (("Punch", "Shoulder"), 63), (("Ninja", "Bite"), 311)]


def combo_text(steps):
    """What the combos are, as the game writes it: button, how often, name."""
    lines = []

    def walk(one, before):
        times, last = 1, one
        while True:
            same = [next_ for next_ in last["then"] if next_["button"] == one["button"] and next_["name"] == one["name"]]
            if not same:
                break
            times, last = times + 1, same[0]
        line = before + BUTTONS[one["button"]] + (" (x%d)" % times if times > 1 else "") + ": " + one["name"]
        if line not in lines:
            lines.append(line)
        for next_ in last["then"]:
            walk(next_, "then ")
    for one in steps:
        walk(one, "")
    return '<br><br><font color="#99dfff">[Combos]</font><br>' + "<br>".join(lines) if lines else ""


def main():
    listed = json.load(open(os.path.join(WORLD, "animations.json"), encoding="utf-8"))
    numbered = {one["name"]: one for one in listed["animations"].values()}
    animations = {name for whole in base_sets() for name in listed["sets"].get(whole, [])}
    # For the one power whose hero carries more sets.
    animations |= OWN | {name for sets in MORE_SETS.values() for whole in sets for name in listed["sets"].get(whole, []) if name.startswith("ATTACK")}
    problems, effects = set(), {}
    materials = {row[1] for row in json.load(open(os.path.join(WORLD, "materials.json"), encoding="utf-8"))}
    files = {os.path.splitext(os.path.basename(path))[0].upper(): path for path in packages("DCFXGROUPS", "FX")}
    startup = Package(os.path.join(COOKED, "STARTUP", "STARTUPFX.UPK"))

    def there(effect):
        package, _, name = effect.partition(".")
        if package not in effects:
            found = set()
            if package in files:
                found |= {thing.name.upper() for thing in Package(files[package]).objects if thing.kind == "DCFXGroup"}
            for thing in startup.objects:
                if thing.kind == "DCFXGroup":
                    top = thing
                    while startup.refer(top.outer):
                        top = startup.refer(top.outer)
                    if top.name.upper() == package:
                        found.add(thing.name.upper())
            effects[package] = found
        return name.upper() in effects[package]

    def moved(name, followed=False):
        if name not in animations:
            problems.add("no animation every hero has: " + name)
        elif followed and not ("open" in numbered[name] and ("next" in numbered[name] or "close" in numbered[name])):
            problems.add("nothing can follow this animation: " + name)
        return name

    follow_ups, places, parts = [], {}, []

    def goes_on(animation, title, icon, follow):
        """The number of the ability that only plays this, as a part of another one."""
        known = next((one["id"] for one in parts if one["animation"] == animation and one.get("next", []) == follow), None)
        if known is None:
            known = PARTS + len(parts)
            parts.append({"id": known, "name": title, "icon": icon, "text": "How a move goes on.", "animation": animation, "cast": "", "shape": "self", "cost": 0, "cooldown": 0, **({"next": follow} if follow else {})})
        return known

    def follows(steps, at, icon):
        """The numbers of the steps, each made once however many combos it is in."""
        out = []
        for one in steps:
            known = json.dumps(one, sort_keys=True)
            if (at, known) not in places:
                number = FOLLOWS + at * 1000 + sum(1 for place in places if place[0] == at)
                places[(at, known)] = number
                row = made(number, one["name"], 0, icon, {key: value for key, value in one.items() if key not in ("then", "name")}, at, one["then"])
                follow_ups.append(row)
            out.append(places[(at, known)])
        return out

    def made(number, title, level, icon, one, at, combo, status=""):
        for effect in (one["cast"], one["hit"], one.get("burst", ""), one.get("aura", "")):
            if effect and not there(effect):
                problems.add("no effect " + effect)
        if one.get("cover") and one["cover"] not in materials:
            problems.add("no material " + one["cover"])
        leaves, against = (status if one.get(key) is True else one.get(key, "") for key in ("leaves", "against"))
        text = one["text"] or "%s of a combo." % BUTTONS[one["button"]]
        if one.get("supercharge"):
            text = '<font color="#f28518">[Supercharge]</font><br>' + text
        told = (["Your target ends up %s." % leaves] if leaves else []) + (["Whoever is %s takes 50%% more damage." % against] if against else [])
        if told:
            text += '<br><br><font color="#99dfff">[Power Interactions]</font><br>' + "<br>".join(told)
        row = {"id": number, "name": title, "level": level, "icon": ICONS + "%02d" % icon, "text": text + combo_text(combo), "cast": one["cast"], "hit": one["hit"]}
        if one.get("channel"):
            *parts, row["channel_ms"] = CHANNELS[one["channel"]]
            row["channel"] = [moved(part) for part in parts]
        else:
            row["animation"] = moved(one["animation"], bool(combo))
        if leaves:
            row["leaves"] = leaves
        if against:
            row["against"] = against
        if combo:
            row["next"] = follows(combo, at, icon)
        if one.get("goes_on"):
            # The last of them is what the combo can go on from.
            row["goes_on"] = [[after, goes_on(moved(name), title, row["icon"], row.get("next", []) if (after, name) == one["goes_on"][-1] else [])] for after, name in one["goes_on"]]
        row.update({key: value for key, value in one.items() if key not in ("icon", "text", "animation", "channel", "cast", "hit", "leaves", "against", "combo", "goes_on")})
        return row

    sets = []
    for at, (creator, name, status, abilities) in enumerate(POWERS):
        rows = [made(FIRST + at * 100 + n, title, level, other.get("icon", KINDS[kind]["icon"]), {**KINDS[kind], **other, "cast": cast, "hit": hit}, at, other.get("combo", ()), status) for n, (level, title, kind, cast, hit, other) in enumerate(abilities)]
        sets.append({"creator": creator, "name": name, "abilities": rows, **({"runs_as": RUNS_AS[name]} if name in RUNS_AS else {}), **({"sets": MORE_SETS[name]} if name in MORE_SETS else {})})
    rage_next = {name: follows(steps, 90, 2) for name, steps in RAGE_COMBOS.items()}
    for name, animation in RAGE.items():
        if animation:
            moved(animation, name in RAGE_COMBOS)
    iconic = []
    for name, (icon, kind, cast, hit, other) in ICONIC.items():
        combo = ICONIC_COMBOS[other["combo"]]() if "combo" in other else ()
        iconic.append(made(iconic_number(name), name, 10, icon, {**KINDS[kind], **other, "cast": cast, "hit": hit}, 95, combo))
    # The user's picks for playing a role (tools/roles.py): with any power, and only to be looked at.
    roles = json.load(open(os.path.join(WORLD, "roles.json"), encoding="utf-8"))["iconic"]
    for one in roles:
        icon = next((number for words, number in ROLE_ICONS if any(word in one["name"] for word in words)), 100)
        iconic.append({"id": one["id"], "name": one["name"], "level": 1, "icon": ICONS + "%02d" % icon, "text": "Only for show: your hero does the move, and nobody gets hurt.", "cast": "", "hit": "",
                       "animation": listed["animations"][str(one["animation"])]["name"], "at": [round(min(0.5, one["seconds"] / 2), 2)], "shape": "self", "damage": 0, "cost": 0, "cooldown": 0.5})
    if problems:
        sys.exit("not written:\n  " + "\n  ".join(sorted(problems)))
    whole = {"about": "Powers this server runs by its own rules (spells.rs). Made by tools/powers.py, where each line is explained. rage: animations for the abilities of rage.json, by name; rage_next: what can follow them.",
             "rage": RAGE, "rage_next": rage_next, "powers": sets, "iconic": iconic, "follow_ups": follow_ups, "parts": parts}
    with open(os.path.join(WORLD, "own-powers.json"), "w", encoding="utf-8", newline="\n") as file:
        json.dump(whole, file, indent=1, ensure_ascii=False)
        file.write("\n")
    print("%d powers, %d abilities, %d iconic powers, %d moves of combos; every effect and animation is in the game" % (len(sets), sum(len(one["abilities"]) for one in sets), len(iconic), len(follow_ups)))


if __name__ == "__main__":
    main()
