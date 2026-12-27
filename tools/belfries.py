"""Bake the three interchangeable belfry roofs. Run in Blender's background mode."""
import json
import math
from pathlib import Path

import bmesh
from mathutils import Vector


def roof(profile, ribs, lantern):
    """Build an octagonal cap in Blender Z-up, with a shared eave and finial."""
    bm = bmesh.new()

    def band(lower, upper, finish, sides=ribs):
        loops = []
        for radius, z in [lower, upper]:
            angles = (math.tau * (i + 0.5) / sides for i in range(sides))
            loops.append([bm.verts.new((radius * math.cos(a), radius * math.sin(a), z))
                          for a in angles])
        a, b = loops
        for i in range(sides):
            bm.faces.new([a[i-1], a[i], b[i], b[i-1]]).material_index = finish
        bm.faces.new(b).material_index = finish
        bm.faces.new(a[::-1]).material_index = finish

    def post(a, b, radius, material):
        axis = b - a
        transform = axis.to_track_quat('Z', 'Y').to_matrix().to_4x4()
        transform.translation = (a + b) * 0.5
        piece = bmesh.ops.create_cone(bm, cap_ends=True, segments=4, radius1=radius,
                                      radius2=radius, depth=axis.length, matrix=transform)
        for v in piece['verts']:
            for f in v.link_faces:
                f.material_index = material

    # Bronze eave, ribbed lead roof and a glazed lantern above the drum.
    band((0.92, -0.012), (1, 0.036), 1)
    for a, b in zip(profile, profile[1:]):
        band(a, b, 0)
        for i in range(ribs):
            angle = math.tau * (i + 0.5) / ribs
            def radial(p):
                return Vector((p[0] * math.cos(angle), p[0] * math.sin(angle), p[1]))
            post(radial(a), radial(b), 0.014, 1)
    r, h = profile[-1]
    if lantern:
        band((r * 1.09, h), (r * 1.09, h + 0.04), 1)
        band((r * 0.89, h + 0.04), (r * 0.89, h + 0.19), 3, 8)
        # Recessed, individual panes keep each lamp at architectural scale.
        for i in range(8):
            angle = math.tau * i / 8
            a = Vector((math.cos(angle), math.sin(angle), 0))
            b = Vector((-a.y, a.x, 0))
            for side in [-1, 1]:
                centre = a * r * 0.832 + b * side * r * 0.151
                for level in [h + 0.08, h + 0.15]:
                    corners = [centre + b * (u * 0.045) + Vector((0, 0, level + v * 0.029))
                               for u, v in [(-1,-1), (1,-1), (1,1), (-1,1)]]
                    bm.faces.new([bm.verts.new(v) for v in corners]).material_index = 2
        for i in range(8):
            angle = math.tau * (i + 0.5) / 8
            p = Vector((r * 0.92 * math.cos(angle), r * 0.92 * math.sin(angle), h + 0.04))
            post(p, p + Vector((0, 0, 0.15)), 0.034, 3)
        h += 0.19
        band((r * 1.19, h), (0.075, 0.88), 0)
    band((0.11, 0.875), (0.085, 0.92), 1)
    band((0.059, 0.92), (0.009, 1), 1, 6)
    bmesh.ops.triangulate(bm, faces=list(bm.faces))
    bm.verts.index_update()
    points = [[round(t, 5) for t in (v.co.x, v.co.z, -v.co.y)] for v in bm.verts]
    tris = [[f.material_index] + [v.index for v in f.verts] for f in bm.faces]
    bm.free()
    return points, tris


out = Path(__file__).resolve().parents[1] / 'client/src/terrain/belfries.json'
models = [
    roof([(1, 0.036), (0.79, 0.12), (0.23, 0.53), (0.09, 0.88)], 8, False),
    roof([(1, 0.036), (0.9, 0.21), (0.66, 0.38), (0.34, 0.44)], 12, True),
    roof([(1, 0.036), (0.71, 0.11), (0.55, 0.49)], 4, True),
]
out.write_text(json.dumps(models, separators=(',', ':')) + '\n')
