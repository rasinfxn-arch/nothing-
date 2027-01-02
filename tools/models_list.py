"""Which models `tools/models.py` makes: who made them, under which license, and how they have to be turned. Lengths in cm."""

BY = "CC BY 4.0"


def without(*words):
    """Not what has one of these words in its name or in that of what it is made of."""
    return lambda called, made_of, at: not any(word in (called + " " + made_of).lower() for word in words)


def only(*names):
    """Only what is called that in the file."""
    return lambda called, made_of, at: any(name in called.split("/") for name in names)


def small(called, made_of, at):
    """Not the ground that was put under it."""
    return at[:, 0].max() - at[:, 0].min() < 30


def credit(source, title, by, uid, **how):
    return {"from": source, "title": title, "by": by, "license": BY, "url": "https://sketchfab.com/3d-models/" + uid, **how}


def car(source, title, uid, by="Daniel Zhabotinsky", **how):
    # (A car isn't in anybody's way with every screw: scene.rs makes one box of it.)
    return credit(source, title, by, uid, solid=False, picture=512, **how)


def hallway(wall, below):
    return credit("hallway", "Building Hallway", "jimbogies", "ac43a501050149f396729bdaa4a308fb", size=3.1, picture=1024, near=260.0, lights=("Light",), shut=(0.40, 0.36, 0.30), paint={"Stucco01": wall, "Foundation01": below})


def store(*names, **how):
    return credit("props", "Store Props", "SimplePolygon", "87a7f07bf1414543a073060388294f59", size=100, keep=only(*names), **how)


def street(*names, **how):
    return credit("streetassets", "Street Asset Pack", "vmatthew", "f3eb47d02e2e4ab290e66752fa354b48", size=45, picture=512, keep=only(*names), **how)


def forest(name, size, **how):
    # (Only its trunk is hard, and that is drawn on a card: scene.rs knows how wide.)
    return credit("trees", "Low Poly Forest Tree Pack", "99.Miles", "5ff5a51e74324845a4e4905f182dfb2b", size=size, keep=only(name), solid=False, **how)


def fence(name, **how):
    return credit("fences", "Privacy Fence Pack with Damaged Sections", "TampaJoey", "672f1db750594c7dba905805b203fc75", size=100, yaw=90, picture=512, keep=only(name), **how)


def ward():
    """A room for patients: six by four of the kit's squares, beds on both sides, and the door at +x."""
    one, kit = 0.33, []
    for i in range(6):
        for k in range(4):
            kit += [("Ground.001", (i + 0.5) * one, (k + 0.5) * one, 0), ("Ground.001", (i + 0.5) * one, (k + 0.5) * one, 0, 0.49)]
        kit += [("WindowWall.001" if i % 2 else "Wall.001", (i + 0.5) * one, 0, 90), ("WindowWall.001" if i % 2 else "Wall3.001", (i + 0.5) * one, 4 * one, -90)]
    for k in range(4):
        kit += [("Wall.001", 0, (k + 0.5) * one, 0), ("DoorWall.001" if k == 1 else "Wall3.001", 6 * one, (k + 0.5) * one, 180)]
    kit.append(("Door.001", 6 * one, 1.5 * one, 180))
    for i, x in enumerate((0.3, 0.96, 1.62)):
        for y, way in ((0.25, 90), (4 * one - 0.25, -90)):
            side = 1 if way > 0 else -1
            kit += [("Plane.002", x, y, way), ("Circle.002", x + 0.17, y - side * 0.17, way), ("Circle.003", x + 0.17, y - side * 0.17, way), ("Vert.001", x + 0.31, y, 90), ("LightCube.001", x, 0.02 if side > 0 else 4 * one - 0.02, way)]
            kit += [("Cube.003" if i % 2 else "Cube.013", x - 0.2, y - side * 0.16, way)] + ([("Cube.015", x - 0.2, y - side * 0.12, way)] if not i % 2 else [("Cube.007", x - 0.2, y - side * 0.16, way)])
    return kit + [("Cube.029", 0.1, 2 * one, 0), ("Cube.025", 1.9, 3 * one, 180), ("Circle.012", 0.28, 2 * one, 0)]


def clinic(*names, **how):
    return credit("hospitalset", "Hospital Room", "Ugur Yakisik", "39d5f1555a26402ab1a54ffbaa8afec1", size=480, picture=512, keep=only(*names), **how)


def city(name, size=100, **how):
    return credit("cityprops", "Street and City Props Dumpster Traffic Light", "Spookyghostboo", "27a6775c51e44bfda8e1ac8725eb3e9e", size=size, keep=only("metal street props low poly" + name), **how)


def living(*names, **how):
    return credit("living", "Vintage Living Room Furniture Pack", "Renend Studio", "1c30b758a8624600818547d4634b47ad", size=78, keep=only(*names), **how)


# What houses wear that came plain or blurred: shingles, boards and floors of the other houses here (size: how many cm one picture is wide).
SHINGLES, SLATES, BOARDS, FLOOR, PLASTER = ("porch", "Roof"), ("single", "roof"), ("single", "exterior"), ("porch", "Floor"), ("porch", "CEILING")


def roof(color, nz, z):
    return (nz > 0.2) & (color.max(1) < 0.25) & (z > 250)


def red(color, nz, z):
    # Bricks seen from afar are only a warm gray in that picture; what is lighter are its frames.
    return (color[:, 0] > 1.15 * color[:, 2]) & (color.max(1) < 0.62) & (color[:, 0] > 0.3) & (nz < 0.3)


def tan(color, nz, z):
    return (color.min(1) > 0.3) & (color.max(1) < 0.68) & (nz < 0.2) & (color[:, 0] > 1.1 * color[:, 2])


GOODS = ("Cylinder.072", "Cylinder.074", "Cylinder.075", "Cylinder.076", "Cylinder.073", "Cube.120")


def stocked(shelf, deep, wide, boards, sides, goods=GOODS, **how):
    """A shelf full of goods: on each board one sort beside the other."""
    kit = [(shelf, 0, 0, 0, 0)]
    for row, z in enumerate(boards):
        for side in sides:
            y, n = -wide / 2, row * 2 + (side > 0)
            while y < wide / 2 - 0.05:
                sort = goods[(n * 5 + row) % len(goods)]
                step = 0.58 if sort == "Cube.120" else 0.14
                for _ in range(1 if step > 0.5 else 4):
                    if y + step <= wide / 2 + 0.02:
                        kit.append((sort, side * deep, y + step / 2, 0 if side > 0 else 180, z))
                    y += step
                n += 1
    return credit("props", "Store Props", "SimplePolygon", "87a7f07bf1414543a073060388294f59", size=100, kit=kit, soft=GOODS, **how)


LIST = {
    "house-brick": credit("brick", "House with interior", "vikista", "91fdc865f0c84c1ca1273be9a7e36c46", size=100, picture=1024, house=True, dress=[dict(on="VonokVrch", when=roof, of=SHINGLES, size=240, color=(84, 68, 60)), dict(on="VonokVrch", when=tan, of=BOARDS, size=230, color=(196, 184, 156)), dict(on="Vonok", when=red, of="bricks", size=200)]),
    "house-porch": credit("porch", "House with Interior... and Porch", "Lodgelus", "51aa0e8c9b224262af9df8942761e5c7", yaw=180, picture=1024, house=True),
    "house-single": credit("single", "Single Story House: Textured with Interior", "Lodgelus", "62c6fecff4ee4e24abb4080ff533e707", yaw=90, picture=1024, house=True, hole=[((-336, -135, 8), (-306, -50, 232)), ((203, -165, 8), (226, -75, 232)), ((-100, 78, 8), (-5, 102, 232))], dress=[dict(on="roof", of=SHINGLES, size=240, color=(86, 92, 102))]),
    "house-big": credit("suburban", "Low poly suburban house with interior", "Azazel750", "6c6f1bff32064cd2ae8f58f751b76e70", size=100, yaw=-90, picture=1024, house=True, keep=without("door_mat", "door2", "door_handle", "door handle", "door mat", "cube.003_material.029", "cube.007_material.029"), hole=[((575, 393, 20), (594, 546, 228))], dress=[
        dict(on="Cati", of=SHINGLES, size=240, color=(74, 88, 78)), dict(on="Out_Wall_Color", of=BOARDS, size=230), dict(on="Floor", of=FLOOR, size=300), dict(on="Indoor_Wall_Color", of=PLASTER, size=220, color=(206, 198, 184)),
        dict(on="Ceiling", of=PLASTER, size=220, color=(226, 224, 218))]),
    # (Its doors inside swing, `scene.rs DOORS`: one of them, with its handle.)
    "door-in": credit("suburban", "Low poly suburban house with interior", "Azazel750", "6c6f1bff32064cd2ae8f58f751b76e70", size=100, yaw=-90, picture=512, solid=False, open=0.1, keep=only("Door.004", "Cube.334")),
    "grapple": credit("grapple", "Grapple Gun", "Al Garcia", "aeac4217c98a4bb489688a65fe831d74", long=80, yaw=-90, picture=512, solid=False),
    "car-police": car("police", "Fairheaven LT '80 Cop Cruiser", "61766c1e6e1e4b2b803c174f33433a74", size=100),
    "car-pickup": car("pickup", "Conquer '89 pickup", "6c48c94be8974dc7a5932f697c0ba68f", size=100),
    "car-taxi": car("taxi", "Canyon '75 Taxi", "9e8f92a215784f3d8aaaaeab1bef54c4", size=100),
    "car-van": car("van", "Shvan '92", "09d718c9cf72401b8534d265a06a803f", size=100),
    "car-suv": car("urban", "Urban '10", "2866efdfa943484391ef8313768e074d", size=100),
    "car-sedan": car("sedan", "Fairheaven LT '80", "e2678da920cc4be68dbc193727919ffb", size=100),
    "car-sport": car("azura", "Generic Coupe Azura", "2e1a3699de7e4f688d328dc005ef1aac", "mk2design", size=127, yaw=-90, keep=without("shadow")),
    "car-fire": car("fire", "Fire Engine with Ladder Low Poly", "b72d3b0536da4a68ae306bb6e1bc7617", "AFCM", size=125, yaw=-90, keep=small),
    "bike": car("bike", "Motorcycle - Custom Bike JAWA", "13771fe558604aedae09b5157029e790", "kreems", size=106, yaw=180),
    "mart": credit("mart", "M3 Mart", "m3org", "833699c4a15b4d1ab3e3d79068972431", size=100, yaw=-90, picture=512, house=True, hole=[((712, -60, 62), (745, 94, 297))]),
    # Rooms to walk through. Those of jimbogies are in inches; all a little larger than life, for the camera behind the hero.
    "lobby": credit("lobby", "Building Lobby after hours", "jimbogies", "bc5234dd127641c5890375552d955881", picture=1024, size=3.1, near=260.0, shut=(0.015, 0.015, 0.02), lights=("Plexi_on",)),
    "stairs-hall": credit("scene", "Interior Building Scene", "jimbogies", "9c1dad0cc26a4d2fa16d59d067c8f871", picture=1024, size=3.1, near=260.0, shut=(0.42, 0.38, 0.32), lights=("Light",)),
    # (Its walls were purple.)
    "hallway": hallway((196, 190, 178), (112, 92, 74)),
    "hallway-white": hallway((206, 214, 212), (126, 164, 158)),
    "hallway-blue": hallway((176, 188, 204), (62, 78, 108)),
    "hallway-dark": hallway((92, 98, 108), (40, 44, 52)),
    "hospital": credit("hospital", "a hospital corridor in China", "mengtai", "e726e0ba580347dbab6a0dfdc8c7a1e4", picture=1024, size=100, near=260.0, shut=(0.6, 0.62, 0.6)),
    "police-room": credit("policeroom", "Police station interior", "Ford mondeo", "52be46c5ce264aa3af6aa6c3505c22b2", size=3.1, picture=512, back=("material", "Color_000"), lid=(0.72, 0.72, 0.70), near=260.0, shut=(0.45, 0.47, 0.5)),
    "office": credit("office", "Minimalistic Modern Office", "dylanheyes", "5540183da1c7452f810f8de33734879a", picture=1024, size=100, cut=((-8, -440, -300), (917, 440, 600)), near=260.0, shut=(0.015, 0.015, 0.02), baked=True, lights=("LightEmission", "Lights")),
    "flat": credit("flat", "Modern apartment interior", "Katydid", "400c9069181a4342a7142433dfa3466e", size=0.17, picture=512, back=("material_1",), near=260.0, shut=(0.015, 0.015, 0.02)),
    "garage": credit("garage", "Car Garage Diorama - Automotive Workshop", "HaadiyahUmar", "2e4442e10b194d549c0bf7b803ac3c59", picture=1024, size=560),
    "diner-set": credit("dinerset", "Retro Diner Table Set", "deleted_cube", "307918ddc85645da9805b105584ee77b", picture=512, size=100),
    "shirts": credit("shirts", "Shirt Stand", "Malook Shah", "b65057c1c306487e8e94e064eb54eab4", picture=512, size=70),
    "gallery": credit("gallery", "Gallery Museum Showroom Banquet Hall", "jimbogies", "7ab823cde7214b2b98f6672efc2ab34f", picture=1024, size=3.1, near=260.0, shut=(0.42, 0.38, 0.32)),
    "cafe": credit("cafe", "Luiz IEDA - Salao Cafe", "SrMonteiro", "f938dc27646f4cfea40fc6f3c31d5524", picture=1024, size=1.2, near=260.0, shut=(0.015, 0.015, 0.02), baked=True),
    "club": credit("club", "Night Dance Club Lowpoly", "00amza", "0f955306dd8545429a9d98d00992b35e", picture=1024, size=100, near=260.0, shut=(0.05, 0.05, 0.06), lights=("neon", "SpotLight")),
    "tunnel": credit("tunnel", "Future Tunnel", "local.yany", "52b90d0bea9042a186fe84a5141a5548", picture=1024, size=130, near=260.0, shut=(0.05, 0.05, 0.06), lights=("TunnelLed", "TubeLed")),
    # What stands around.
    "tree": forest("Background_Tree_Atlas.006", 35),
    "tree-wide": forest("Background_Tree_Atlas.004", 38),
    "tree-tall": forest("Background_Tree_Atlas.001", 36),
    "tree-small": forest("Background_Tree_Atlas.002", 34),
    "bush": forest("Background_Tree_Atlas.010", 55),
    "bush-low": forest("Background_Tree_Atlas.012", 50),
    "rock": forest("Rocks.005", 90),
    "lamp": credit("streetpack", "Forged Street Pack", "Yulya", "28a5072d83f84ef4917896fa9c5c1a4d", size=100, picture=512, cut=((100, -60, -10), (200, 60, 500))),
    "bench": credit("streetpack", "Forged Street Pack", "Yulya", "28a5072d83f84ef4917896fa9c5c1a4d", size=100, picture=512, yaw=-90, cut=((-60, -98, -10), (60, 175, 500))),
    "barrier": street("concrete_barrier", yaw=90), "barrier-red": street("red_barrier", yaw=90), "barrier-metal": street("metal_barrier1", yaw=90),
    "cone": street("Cone"), "barrel": street("Barrel"), "trash": street("Bin"), "hydrant": street("Hydrant"), "trashbag": street("trashbag"), "box-flat": street("Cardboard_Box"),
    "sign-stop": street("stop", yaw=-90), "sign-warning": street("warning", yaw=-90), "sign-yield": street("give_way", yaw=-90), "sign-park": street("no_waiting", yaw=-90),
    "fence": fence("Fence_17_DE"), "fence-broken": fence("Fence_17_Broken_Large"),
    "shelf-wall": store("Cube.051"), "shelf": store("Cube.056"), "shelf-end": store("Cube.054"), "cooler": store("Cube.058"), "fridge-open": store("Cube.052"), "rack": store("Cube.090"),
    "register": store("Cube.064"), "box": store("Cube.100"), "box-wide": store("Cube.120"), "box-open": store("Cube.121"),
    "bottle": store("Cylinder.072"), "water": store("Cylinder.074"), "milk": store("Cylinder.075"), "can": store("Cylinder.076"), "roll": store("Cylinder.073"),
    "bookcase": credit("books", "Wooden Bookcases with Books", "Matthew Collings", "d0618ac16b2a4a87b9b6c7d5e6765626", size=120, yaw=-90),
    "vault": credit("vault", "Bank vault - Armored Door", "tasha.kosaykina", "627c684249a848f99f84b6941caddc49", picture=512, size=100),
    "server": credit("servers", "Network Server Rack", "Khoa Nguyen", "3b15fb8779274844b54e63a40194d450", size=115),
    "computer": credit("screens", "Large Wall-Mounted Computer Console", "Inditrion Dradnon", "298b7d9b68064618a3819d1a8fae4baf", picture=512, size=18, yaw=90),
    "apartment": credit("appartement", "Appartement", "SrMonteiro", "6a7a5fe208344b2e8123a88923dbd5b3", picture=1024, size=145, near=260.0, shut=(0.015, 0.015, 0.02), baked=True),
    "duplex": credit("duplex", "Duplex", "SrMonteiro", "70ab4f4164b54afbad87f174f8b285c1", picture=1024, size=145, near=260.0, shut=(0.015, 0.015, 0.02), baked=True),
    "studio": credit("studio", "Studio apartment", "zamorev4d", "cae2d96ede1d4112b1fd391099a43f77", picture=1024, size=145, near=260.0, shut=(0.015, 0.015, 0.02), lights=("self_illum", "metall_light")),
    "ward": credit("hospitalset", "Hospital Room", "Ugur Yakisik", "39d5f1555a26402ab1a54ffbaa8afec1", size=560, picture=1024, kit=ward(), near=260.0, shut=(0.6, 0.62, 0.6), lights=("Light1", "Light2")),
    "medbed": clinic("Plane.002"), "iv": clinic("Circle.002", "Circle.003"), "machine": clinic("Cube.003", "Cube.007"), "cabinet": clinic("Cube.013", "Cube.014", "Cube.015"), "waiting": clinic("Cube.029"), "chair": clinic("Cube.031"), "table-small": clinic("Circle.012"),
    "desk": credit("desk", "Computer Desk", "CR!STALLL", "ff0674f66e11462e8b3417dee2b58ac9", size=90, picture=512, yaw=90),
    "dumpster": city(".006"), "trash-round": city(".007"), "trash-park": city(".001"), "hydrant-red": city(".002"), "hydrant-yellow": city(".003"), "sign-stop-post": city(".005"), "traffic-pole": city(".011"), "lamp-arc": city(".012"), "sign-street": city(".008"), "traffic-arm": city(""),
    "tv": living("SM_Tv_0", yaw=47), "dresser": living("SM_Sifonyer_1", yaw=-23), "tv-stand": living("SM_Tv_0", "SM_Tv_Unitesi_2", kit=[("SM_Tv_Unitesi_2", 0, 0, 47), ("SM_Tv_0", 0, 0, 47, 0.59)]), "floor-lamp": living("Cube.544_3"), "sofa": living("SM_Koltuk_1_4", yaw=-90), "armchair": living("SM_Koltuk_2_5", yaw=-33),
    "shelf-full": stocked("Cube.056", 0.36, 1.9, (0.225, 0.805, 1.385), (1, -1)), "cooler-full": stocked("Cube.058", 0.12, 1.24, (0.34, 0.71, 1.08, 1.45), (1,), GOODS[:4]),
}
