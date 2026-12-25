"""Akikusa.Susuki (すすき) 2.0.0, a scene of a mass, and Akikusa.Reed (葦) 1.0.0, an object of one stem."""
from helpers import *

PLUME = {"touch": "watercolor", **FAINT, "fluctuation_quality": "undulating", "fluctuation_amplitude": "narrowly", "fluctuation_frequency": "tightly"}
SOFT = {"ink_spread": "bleeding"}
STEM = {"touch": "technical_pen", "thinness": "fine"}              # this touch keeps its length in a line-up, so an ear can be joined to the tip


def upright(k, chord, sagitta, angle, x, y, sy=None, **f):
    """k arcs at even intervals, mirrored so that their tips point right, downwind."""
    e = emit("arc", "line_up", count=k, chord=chord, sagitta=sagitta, angle=angle, position_x=0.5, position_y=0.5, layout_direction="horizontal", **f)
    return moved(e, sx=-1, sy=sy, tx=x, ty=y - 0.5)


def blades(k, length, bow, y=0.95, deg=None, to_right=True):
    """Thin leaves: upright arcs, scattered, with tips hanging to the right (to_right) or left. bow is the sagitta over the length,
    deg the slant of the group."""
    e = emit("arc", "scatter", count=k, chord=length, sagitta=bow * length, angle="vertical", place="bottom_edge", **FINE, **FAINT)
    return moved(e, sx=-1 if to_right else None, deg=deg, ty=y - REGION_Y["bottom_edge"])


# ---------------------------------------------------------------- Akikusa.Susuki
def susuki():
    """Silver grass bowing in the wind. Three rows that differ in interval, height and slope overlap, which makes the mass dense here and
    thin there. The count is the front row."""
    def row(k, top, x, slope, ears, foot=1.12):
        """A row of k stems with ears at their tips (height top). An ear is a (chord, bow, vertical stretch) that rises to the right and droops."""
        h = foot - top; s = 0.13 * h
        out = [upright(k, h, s, "vertical", x, (top + foot) / 2, **STEM, **FAINT)]
        out += [upright(k, c, c * bow, "falling", x + s + 0.43 * c, top - 0.25 * c * sy + 0.012, sy, **PLUME, **SOFT) for c, bow, sy in ears]
        return moved(out, deg=slope)
    body = [blades(16, 0.34, 0.24), row(3, 0.70, -0.10, 7, [(0.09, 0.20, 1.9)]), row(5, 0.63, 0.05, 4, [(0.10, 0.20, 1.9)]),
            row(param("ear_count"), 0.55, 0.0, -6, [(0.12, 0.20, 1.9), (0.14, 0.22, 1.2)])]
    return scene("Akikusa", "Susuki", ["すすき", "ススキ", "芒"], ["silver grass", "pampas grass", "susuki"], "2.0.0", body,
                 {"ear_count": count(1, 30, [4, 5, 6], "long")})


# ---------------------------------------------------------------- Akikusa.Reed
def reed():
    """One reed, thin and tall: a stem, four leaves and a loose ear. No color is written, so it takes black or white, whichever is
    farther from the ground. The calling sentence gives the place, the size and the number."""
    ratio = 5
    box = Box(1, ratio)
    H = box.H
    foot, tip = (0.46, H * 0.995), (0.52, H * 0.10)

    def arc(p1, p2, s, left, **f):
        return box.arc(p1, p2, s, left, {k: value(k, v) for k, v in f.items()}, d3, num)

    def on(t):
        """The point at t (0 foot, 1 tip) of the stem."""
        return (foot[0] + (tip[0] - foot[0]) * t - 0.10 * t * (1 - t), foot[1] + (tip[1] - foot[1]) * t)
    body = [arc(foot, tip, 0.025, True, **STEM)]
    # Leaves: height on the stem, reach to the side and up, bow, and the side of the bulge.
    for t, dx, dy, s, left in ((0.16, 0.42, -1.15, 0.06, True), (0.34, -0.40, -1.05, 0.06, False),
                               (0.52, 0.36, -0.90, 0.06, True), (0.68, -0.26, -0.70, 0.05, False)):
        p = on(t)
        body.append(arc(p, (p[0] + dx, p[1] + dy), s, left, **FINE))
    # The ear: four soft strands that leave the stem lower and lower and hang downwind.
    for back, dx, dy, s in ((-0.05, 0.10, -0.40, 0.02), (0.05, 0.17, -0.32, 0.03), (0.14, 0.20, -0.22, 0.04), (0.24, 0.19, -0.12, 0.04)):
        p = (tip[0] - back * 0.02, tip[1] + back)
        body.append(arc(p, (p[0] + dx, p[1] + dy), s, True, **PLUME))
    return thing("Akikusa", "Reed", ["葦", "芦", "蘆"], ["reeds", "reed"], "1.0.0", f"1:{ratio}", "long", body)


WORDS = [susuki, reed]
