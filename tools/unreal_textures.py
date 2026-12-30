"""Runs inside the Unreal editor (no window): writes every texture of the scratch project under /Game/VFX as a PNG.

    UnrealEditor-Cmd.exe PROJECT.uproject -run=pythonscript -script=THIS -unattended -nullrhi      TEX_OUT says where to

The project is a scratch one with copies of the packs; nobody's own project is opened.
"""
import json
import os

import unreal

OUT = os.environ["TEX_OUT"]
os.makedirs(OUT, exist_ok=True)
registry = unreal.AssetRegistryHelpers.get_asset_registry()
registry.search_all_assets(True)
said = []
for one in registry.get_assets_by_class(unreal.TopLevelAssetPath("/Script/Engine", "Texture2D"), True):
    path = str(one.package_name)
    if not path.startswith("/Game/VFX/"):
        continue
    name, row = str(one.asset_name), {"path": path}
    try:
        texture = one.get_asset()
        row["size"] = [texture.blueprint_get_size_x(), texture.blueprint_get_size_y()]
        row["compression"], row["srgb"] = str(texture.get_editor_property("compression_settings")), texture.get_editor_property("srgb")
        for kind, exporter in (("png", "TextureExporterPNG"), ("tga", "TextureExporterTGA"), ("exr", "TextureExporterEXR")):
            if not hasattr(unreal, exporter):
                continue
            task = unreal.AssetExportTask()
            task.object, task.exporter, task.filename = texture, getattr(unreal, exporter)(), os.path.join(OUT, "%s.%s" % (name, kind))
            task.automated, task.prompt, task.replace_identical = True, False, True
            if unreal.Exporter.run_asset_export_task(task) and os.path.exists(task.filename):
                row["file"] = os.path.basename(task.filename)
                break
    except Exception as why:
        row["error"] = repr(why)[:200]
    said.append({"name": name, **row})
with open(os.path.join(OUT, "textures.json"), "w") as file:
    json.dump(said, file, indent=1)
unreal.log("TEXTURES %d" % len(said))
