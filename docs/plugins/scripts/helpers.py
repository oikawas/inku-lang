"""Small builders for inku.macro-definition.v2, shared by the word scripts.

The first functions make expressions. The middle part holds the materials the words share and the
builders of one instruction, of a scattered band and of a scene. Box places tilted arcs inside an object.
"""
import math


def ref(category, word_id):
    return {"expr": "semantic_ref", "category": category, "id": word_id}


def dec(value):
    return {"expr": "exact_decimal", "value": value}


def num(value):
    return {"expr": "number", "value": value}


def loc(name):
    return {"expr": "local", "name": name}


def cyc(index, items):
    return {"expr": "cycle", "index": index if isinstance(index, dict) else loc(index), "items": items}


CATEGORY = {"color": "color", "touch": "touch", "surface": "surface", "surface_intensity": "handling", "thinness": "thinness",
            "fluctuation_amplitude": "variation", "fluctuation_frequency": "variation", "fluctuation_quality": "variation",
            "ink_spread": "variation", "angle": "angle", "layout_direction": "angle", "place": "place"}

# The one hand of the twelve words: pale faces in silverpoint, which leaves no outline, and tapering brush lines in gouache.
GRAIN = {"touch": "silverpoint", "surface": "grain", "surface_intensity": "faint"}       # an even pale face
TONE = {"touch": "silverpoint", "surface": "aquatint"}                                   # a face graded from light to dark
SWAY = {"fluctuation_quality": "swaying", "fluctuation_amplitude": "narrowly", "fluctuation_frequency": "loosely"}
WANDER = {**SWAY, "fluctuation_amplitude": "broadly"}                                    # an edge with a slow bay or two
RAGGED = {**WANDER, "fluctuation_frequency": "tightly"}                                  # an edge with small notches
BRUSH = {"touch": "gouache", **SWAY}
FINE = {**BRUSH, "thinness": "fine"}
FAINT = {"surface_intensity": "faint"}

# Center height of the named regions that a scatter fills.
REGION_Y = {"top_edge": 0.05, "center": 0.5, "bottom": 5 / 6, "bottom_edge": 0.95}


def d3(x):
    return dec(f"{x:.3f}")


def value(field, v):
    if isinstance(v, dict):
        return v
    if field in CATEGORY:
        return ref(CATEGORY[field], v)
    return {"expr": "integer", "value": v} if field == "count" else d3(v)


def emit(shape, movement="place", **fields):
    """One instruction. Words become semantic_ref, lengths exact_decimal; fields left as None are not written."""
    f = {"shape": ref("shape", shape), "movement": ref("movement", movement)}
    f.update({k: value(k, v) for k, v in fields.items() if v is not None})
    return {"op": "emit", "fields": f}


def moved(body, deg=None, tx=None, ty=None, sx=None, sy=None):
    """Scale, then turn (clockwise) about the center of the drawn extent, then shift (in fractions of the canvas)."""
    names = (("rotate_degrees", deg), ("translate_x", tx), ("translate_y", ty), ("scale_x", sx), ("scale_y", sy))
    t = {k: v if isinstance(v, dict) else num(round(v, 4)) for k, v in names if v is not None}
    return {"op": "transform", "transform": t, "body": body if isinstance(body, list) else [body]}


def band(shape, k, y, place="top_edge", x=0.0, sx=None, deg=None, **fields):
    """k marks scattered level in a band whose center is at height y.

    The band is as tall as its region (0.1 for an edge, a third for the others). It is never squeezed vertically: the
    pivot is the center of the drawn marks, so squeezing would shift the band up or down with each seed.
    """
    e = emit(shape, "scatter", count=k, place=place, **{"angle": "horizontal", **fields})
    return moved(e, deg=deg, tx=x or None, ty=y - REGION_Y[place], sx=sx)


def table(index, field, values):
    """A field that takes its value from the repeat index (or a vary binding)."""
    return cyc(index, [value(field, v) for v in values])


def numbers(index, values):
    return cyc(index, [num(round(v, 4)) for v in values])


def repeat(count_param, maximum, index, body):
    return {"op": "repeat", "count": param(count_param), "maximum": maximum, "index": index, "body": body}


def param(name):
    return {"expr": "parameter", "name": name}


def count(lo, hi, omitted, counter):
    return {"type": "integer", "receives": "count", "minimum": lo, "maximum": hi, "omitted": omitted, "counter": counter}


def choose(binding, n, body):
    """Pick one of n lies from the composition seed; the body reads it with table(binding, ...)."""
    return {"op": "vary", "binding": binding, "domain": binding,
            "choices": [{"expr": "integer", "value": i} for i in range(n)], "body": body if isinstance(body, list) else [body]}


def scene(namespace, word_id, ja, en, version, body, parameters):
    return {"schema": "inku.macro-definition.v2", "namespace": namespace, "id": word_id, "names": {"ja": ja, "en": en},
            "kind": "scene", "version": version, "parameters": parameters, "components": {}, "body": body}


def thing(namespace, word_id, ja, en, version, aspect, counter, body):
    """An object word: drawn inside a box of the given aspect, which the calling sentence places, sizes and counts."""
    return {"schema": "inku.macro-definition.v2", "namespace": namespace, "id": word_id, "names": {"ja": ja, "en": en},
            "kind": "object", "aspect": aspect, "counter": counter, "version": version, "parameters": {}, "components": {}, "body": body}


class Box:
    """Physical space of an object's box: x in [0, W], y in [0, H], with the short side 1.

    Inside an object, positions are fractions of the box's width and height, while sizes and
    transform translations follow the box (PLUGIN §3.5). A tilted arc is made flat at the box
    center, shrunk if it would not fit before turning, then scaled back, turned and moved: an
    arc placed as it is would leave the box before turning and be dropped.
    """

    def __init__(self, w, h):
        s = min(w, h)
        self.W, self.H = w / s, h / s

    def bx(self, x):
        return x / self.W

    def by(self, y):
        return y / self.H

    def arc(self, p1, p2, s, bulge_left, fields, d3, num):
        """The statements of an arc from p1 to p2 (physical) with sagitta s, bulging left of travel (y down)."""
        (x1, y1), (x2, y2) = p1, p2
        c = math.hypot(x2 - x1, y2 - y1)
        th = math.degrees(math.atan2(y2 - y1, x2 - x1)) + (0 if bulge_left else 180)
        t = math.radians(th)
        mx, my = (x1 + x2) / 2, (y1 + y2) / 2
        cx, cy = mx + math.sin(t) * s / 2, my - math.cos(t) * s / 2       # box center of the turned arc
        k = math.ceil(max(1.0, c / (0.8 * self.W)) * 4) / 4                # shrink so the flat arc fits
        node = {"op": "emit", "fields": {"shape": ref("shape", "arc"), "movement": ref("movement", "place"),
                "position_x": d3(0.5), "position_y": d3(self.by(self.H / 2 + s / k / 2)),
                "chord": d3(c / k), "sagitta": d3(s / k), **fields}}
        transform = {"rotate_degrees": num(round(th, 2)),
                     "translate_x": num(round(self.bx(cx - self.W / 2), 4)),
                     "translate_y": num(round(self.by(cy - self.H / 2), 4))}
        if k != 1.0:
            transform.update(scale_x=num(k), scale_y=num(k))
        return {"op": "transform", "transform": transform, "body": [node]}
