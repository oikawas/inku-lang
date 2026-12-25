"""Water.River (川) 2.0.0, Water.Sea (海) 2.0.0, Water.WaterSurface (水面) 1.0.0, Water.Stream (水流) 2.0.0 and Water.Ripples (波紋) 4.0.0."""
import math

from helpers import *


# ---------------------------------------------------------------- Water.River
def river():
    """A river seen across a plain. Sandy banks reach in from both edges; the paper left between them is the water, which enters
    at the far right, turns at the left and widens toward the near right (or the mirror image). The strands grow longer and darker."""
    def bank(x, y, reach, h, edge=RAGGED):                        # centered on the edge of the canvas, its uneven tip in the water
        return emit("cloudform", position_x=x, position_y=y, width=2 * reach, height=h, angle="horizontal", **GRAIN, **edge)
    thin = {"touch": "pencil", "thinness": "fine", **SWAY}
    body = [bank(0, 0.425, 0.72, 0.036), bank(1, 0.580, 0.72, 0.17), bank(0, 1.0, 0.66, 0.42, WANDER),
            band("line", 5, 0.465, x=0.22, sx=0.40, length=0.12, **thin), band("line", 6, 0.625, x=-0.24, sx=0.50, length=0.26, **thin),
            band("arc", param("flow_count"), 0.80, x=0.16, sx=0.64, deg=10, chord=0.42, sagitta=0.012, **FINE)]
    return scene("Water", "River", ["川", "大河"], ["river"], "2.0.0", [choose("river_lie", 2, moved(body, sx=numbers("river_lie", [1, -1])))],
                 {"flow_count": count(1, 9, [4, 5], "long")})


# ---------------------------------------------------------------- Water.Sea
def sea():
    """The top edge of the face is the horizon. The face is deep offshore, light in the middle and deep again near the viewer;
    the waves are short and close far away, long and sparse in front.
    The face is wide enough for a 2.35:1 canvas."""
    face = emit("square", position_x=1.0, position_y=0.8, width=4.8, height=0.78, angle="horizontal", color="blue", **TONE, **FAINT)
    horizon = band("line", 14, 0.462, length=0.30, touch="silverpoint")
    far = band("line", 22, 0.497, length=0.09, touch="pencil", thinness="fine", **SWAY)
    mid = band("arc", 10, 0.61, chord=0.18, sagitta=0.005, **FINE, **FAINT)
    near = band("arc", param("wave_count"), 0.835, place="bottom", chord=0.34, sagitta=0.009, **FINE)
    return scene("Water", "Sea", ["海", "わたの原"], ["sea"], "2.0.0", [face, horizon, far, mid, near], {"wave_count": count(1, 12, [6, 7], "long")})


# ---------------------------------------------------------------- Water.WaterSurface
def surface():
    """Still water with no horizon, bank or wave: level strokes only, short, thin and close far away, long, broad and sparse in front,
    all of them pale."""
    body = [band("line", 20, 0.58, length=0.13, touch="silverpoint"),
            band("line", 11, 0.67, length=0.22, touch="pencil", thinness="fine", **SWAY),
            band("arc", 6, 0.78, chord=0.34, sagitta=0.006, **FINE, **FAINT),
            band("arc", param("gleam_count"), 0.90, place="bottom_edge", chord=0.46, sagitta=0.008, **BRUSH, **FAINT)]
    return scene("Water", "WaterSurface", ["水面"], ["water surface"], "1.0.0", body, {"gleam_count": count(1, 12, [4, 5, 6], "long")})


# ---------------------------------------------------------------- Water.Stream
def stream():
    """An S-shaped current that gathers and opens. Pale bundles of arcs are joined crest, trough, crest; darker strands follow the
    trough and the right crest and carry the eye over the joints."""
    n = param("line_count")
    def reach(x, y, chord, s, spread, k=n, deg=0, **f):
        """One stretch of k arcs, one below another. spread is the opening of the bundle (the sagitta s shrinks with it); deg 180 is a trough."""
        e = emit("arc", "line_up", count=k, chord=chord, sagitta=s, angle="horizontal", layout_direction="vertical", position_x=0.5, position_y=0.5, **SWAY, **f)
        return moved(e, deg=deg or None, tx=x - 0.5, ty=y - 0.5, sy=spread)
    pale = {"touch": "watercolor", **FAINT}
    line = {"touch": "gouache", "thinness": "fine"}
    # The wave is 0.055 of the canvas high and the bundles meet at 0.592. Each dark strand traces a part of that wave.
    body = [reach(0.09, 0.5645, 0.70, 0.167, 0.33, **pale), reach(0.53, 0.6195, 0.84, 0.275, 0.20, deg=180, **pale), reach(0.98, 0.5645, 0.70, 0.157, 0.35, **pale),
            reach(0.42, 0.631, 0.56, 0.144, 0.17, k=3, deg=184, **line), reach(0.86, 0.561, 0.56, 0.126, 0.28, k=3, deg=-6, **line)]
    return scene("Water", "Stream", ["水流"], ["stream"], "2.0.0", [moved(body, deg=-4)], {"line_count": count(1, 12, [5, 6], "long")})


# ---------------------------------------------------------------- Water.Ripples
def ripples():
    """Rings seen at a low angle. A ring is a strong arc in front and a pale one behind, left open at both sides; the length and the
    lean of the arcs change from ring to ring."""
    i, flat = "ring_index", 0.28                                   # how far a ring is flattened
    W = [0.15, 0.32, 0.52, 0.74, 0.23, 0.42, 0.63, 0.90]
    X = [0.47, 0.468, 0.463, 0.47, 0.468, 0.465, 0.47, 0.465]
    Y = [0.60, 0.603, 0.607, 0.612, 0.60, 0.605, 0.61, 0.616]
    def side(sign, half, lean, **f):
        """One side of a ring. half is half the angle the arc spans, lean how far its middle is turned (degrees)."""
        R = [w / 2 for w in W]
        sag = [r * (1 - math.cos(math.radians(h))) for r, h in zip(R, half)]
        a = emit("arc", position_x=0.5, position_y=table(i, "position_y", [0.5 + s / 2 for s in sag]), angle="horizontal",
                 chord=table(i, "chord", [2 * r * math.sin(math.radians(h)) for r, h in zip(R, half)]), sagitta=table(i, "sagitta", sag), **f)
        mid = [90 * sign + d for d in lean]                        # direction of the middle of the arc (0 is right, 90 down)
        def center(axis, r, h, m):                                 # center of the turned arc's extent
            p = [r * axis(math.radians(m + d)) for d in range(-h, h + 1)]
            return (min(p) + max(p)) / 2
        return moved(moved(a, deg=numbers(i, [m + 90 for m in mid])), sy=flat,
                     tx=numbers(i, [x + center(math.cos, r, h, m) - 0.5 for x, r, h, m in zip(X, R, half, mid)]),
                     ty=numbers(i, [y + flat * center(math.sin, r, h, m) - 0.5 for y, r, h, m in zip(Y, R, half, mid)]))
    body = [side(1, [70, 58, 64, 52, 56, 62, 50, 56], [10, -14, 8, -18, 14, -10, 12, -8], **BRUSH),
            side(-1, [60, 48, 54, 42, 48, 52, 44, 48], [-10, 14, -16, 10, -12, 14, -10, 12], **FINE, **FAINT)]
    return scene("Water", "Ripples", ["波紋"], ["ripples"], "4.0.0", [repeat("ring_count", 8, i, body)], {"ring_count": count(1, 8, [3, 4], "general")})


WORDS = [river, sea, stream, ripples, surface]
