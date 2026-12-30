"""Runs inside the Unreal editor (no window): writes every animation of the scratch project as {bone: turns and places} thirty
times a second, in the world of the animation. OUT is a folder; one file per animation."""
import json, os, struct, unreal
OUT = os.environ.get("ANIM_OUT", os.path.expanduser(r"~\rebirth-build\anim-out"))
os.makedirs(OUT, exist_ok=True)
lib = unreal.AnimPoseExtensions
options = unreal.AnimPoseEvaluationOptions()
registry = unreal.AssetRegistryHelpers.get_asset_registry()
registry.search_all_assets(True)
found = registry.get_assets_by_class(unreal.TopLevelAssetPath("/Script/Engine", "AnimSequence"), True)
done, bad = 0, []
for one in found:
    path = str(one.package_name)
    if not path.startswith("/Game/"):
        continue
    name = str(one.asset_name)
    target = os.path.join(OUT, name + ".anim")
    if os.path.exists(target):
        continue
    try:
        anim = one.get_asset()
        length = unreal.AnimationLibrary.get_sequence_length(anim)
        count = max(2, int(round(length * 30)) + 1)
        times = [min(length, n / 30.0) for n in range(count)]
        bones, rows, rest = None, [], None
        for t in times:
            pose = lib.get_anim_pose_at_time(anim, t, options)
            if bones is None:
                bones = [str(b) for b in lib.get_bone_names(pose)]
                rest = [lib.get_ref_bone_pose(pose, b, unreal.AnimPoseSpaces.WORLD) for b in bones]
            for b in bones:
                x = lib.get_bone_pose(pose, b, unreal.AnimPoseSpaces.WORLD)
                q, p = x.rotation, x.translation
                rows.append(struct.pack("<7f", q.x, q.y, q.z, q.w, p.x, p.y, p.z))
        head = json.dumps({"name": name, "path": path, "length": length, "frames": count, "bones": bones,
                           "rest": [[r.rotation.x, r.rotation.y, r.rotation.z, r.rotation.w, r.translation.x, r.translation.y, r.translation.z] for r in rest]}).encode()
        with open(target, "wb") as file:
            file.write(struct.pack("<I", len(head)) + head + b"".join(rows))
        done += 1
    except Exception as why:
        bad.append((name, repr(why)[:200]))
with open(os.path.join(OUT, "report.txt"), "w") as file:
    file.write("%d of %d\n%s\n" % (done, len(found), "\n".join(map(str, bad))))
unreal.log("ANIM EXPORT %d done, %d bad" % (done, len(bad)))
