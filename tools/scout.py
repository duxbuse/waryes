"""Bake the scout's compound curves. Run from the workspace root with
blender -b --factory-startup -noaudio --python-exit-code 1 -P tools/scout.py

The small indexed hull travels inside the executable. The client supplies
the team paint, fans, lamps and hardware when it builds the shared mesh.
"""
import json
from pathlib import Path

import bmesh

surfaces = {}


def loft(finish, rings, bevel=0):
    """Skin successive section loops, preserving hard chine lines."""
    mesh = bmesh.new()
    last = None
    for ring in rings:
        row = [mesh.verts.new(p) for p in ring]
        if last is None:
            mesh.faces.new(row)
        else:
            for i in range(len(row)):
                mesh.faces.new((last[i-1], last[i], row[i], row[i-1]))
        last = row
    mesh.faces.new(last)
    bmesh.ops.recalc_face_normals(mesh, faces=list(mesh.faces))
    if bevel:
        corners = [edge for edge in mesh.edges if edge.calc_face_angle() > 0.55]
        bmesh.ops.bevel(mesh, geom=corners, offset=bevel, segments=1, clamp_overlap=True)
    bmesh.ops.triangulate(mesh, faces=list(mesh.faces))
    assert all(edge.is_manifold for edge in mesh.edges)
    assert mesh.calc_volume(signed=True) > 0
    mesh.verts.index_update()
    vertices, triangles = surfaces.setdefault(finish, ([], []))
    start = len(vertices)
    for v in mesh.verts:
        # Blender Z up, Bevy Y up. Forward stays +X.
        vertices.append([round(x, 5) for x in (v.co.x, v.co.z, -v.co.y)])
    # BMesh can emit equivalent faces in a different order between runs.
    faces = []
    for f in mesh.faces:
        assert f.calc_area() > 1e-8
        ids = [start + v.index for v in f.verts]
        first = ids.index(min(ids))
        faces.append(ids[first:] + ids[:first])
    triangles.extend(sorted(faces))
    mesh.free()


def body(finish, *frames):
    def section(x, bottom, top, width):
        h = top - bottom
        return [(x, y * width, bottom + t * h) for y, t in (
            (-.56, 1), (.56, 1), (1, .57), (.89, .26),
            (.54, 0), (-.54, 0), (-.89, .26), (-1, .57))]
    loft(finish, [section(*frame) for frame in frames])


# Dropped keel and a separate upper shell that flares over both fan roots.
body("dark", (-1.41, .49, .79, .39), (-.94, .32, .86, .61),
     (.24, .30, .85, .53), (1.36, .54, .81, .38), (1.688, .62, .75, .24))
body("paint", (-1.37, .68, .99, .43), (-.79, .52, 1.14, .68),
     (.16, .51, 1.045, .62), (1.22, .60, .93, .42), (1.72, .643, .82, .24))
body("rim", (-.86, .89, 1.14, .39), (-.39, .9, 1.29, .48),
     (.3, .86, 1.24, .43), (1.15, .83, .974, .28))
body("glass", (-.597, 1.05, 1.233, .36), (-.32, 1.08, 1.45, .405),
     (.121, 1.08, 1.427, .399), (.44, 1., 1.332, .38),
     (.63, 1., 1.24, .34), (1.12, .93, 1., .21))
body("steel", (-.22, 1.09, 1.458, .419), (-.16, 1.09, 1.455, .419))
body("paint", (.59, .981, 1.273, .36), (.64, .981, 1.253, .35))
for side in (-1, 1):
    # Swept lifting surfaces carry the annular nacelles on their outer edge.
    def wing(y, front, back, bottom, top):
        return [(x, y * side, z) for x, z in (
            (front, top-.067), (front-.1, top), (back+.12, top),
            (back, bottom+.07), (back+.05, bottom), (front-.08, bottom))]

    loft("paint", [wing(.28, 1.112, -1.16, .53, .926),
                   wing(.75, .582, -1.16, .49, .90),
                   wing(.815, .428, -1.227, .52, .86)], .022)
    loft("rim", [wing(.62, .961, .53, .555, .93),
                 wing(.91, .61, .02, .513, .901),
                 wing(1.21, .25, -.024, .534, .822)], .012)

    # The aft booms straddle the lift ducts. Use the same sections for the
    # stripe and the skin so the paint wraps neatly around the swept tips.
    loft("rim", [wing(.55, -.655, -1.355, .58, .952),
                 wing(.88, -.848, -1.485, .581, .891),
                 wing(1.05, -.914, -1.333, .662, .802)], .021)

    def fin(t):
        y = .836 + .412*t
        fore = -.817 - .444*t
        aft = -1.357 - .27*t
        width = .087 - .052*t
        return [(x, side * (y + w), .752 + .743*t) for x, w in (
            (fore, -.31*width), (fore-.085, -width), (aft+.061, -width),
            (aft, -.38*width), (aft, .38*width), (aft+.061, width),
            (fore-.085, width), (fore, .31*width))]

    for finish, start, end in (("paint", 0, .71), ("stripe", .71, .84),
                               ("paint", .84, .92), ("rim", .92, 1)):
        loft(finish, [fin(start), fin(end)])

    # Sponson access covers step down from the canopy sill to the duct.
    loft("rim", [wing(.438, .671, -.48, .812, 1.021),
                 wing(.638, .424, -.484, .837, .972)])
    loft("paint", [wing(.455, .639, -.442, .863, 1.037),
                   wing(.584, .47, -.441, .841, 1.004)])

out = Path(__file__).resolve().parents[1] / "client/src/field/models/scout.json"
with out.open("w") as file:
    json.dump(surfaces, file, separators=(",", ":"))
    file.write("\n")
