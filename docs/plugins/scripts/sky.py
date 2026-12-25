"""Sky.Clouds (雲) 2.0.0, Sky.Haze (霞) 1.0.0, Sky.Heavens (大空) 2.0.0, Sky.Rain (雨) 3.0.0 and Sky.Snow (雪) 2.0.0."""
from helpers import *

WHITE, GRAY = {"color": "white"}, {"color": "gray"}


# ---------------------------------------------------------------- Sky.Clouds
def clouds():
    """Clouds in shell white. Many pale cloudforms are gathered so that their edges are lost in the overlaps: a crown on one side and
    a tail drawn out to the other. The side of the crown changes from cloud to cloud."""
    i = "cloud_index"
    X = [0.36, 0.72, 0.50, 0.12, 0.90, 0.30, 0.66, 0.06]
    Y = [0.23, 0.38, 0.09, 0.45, 0.16, 0.55, 0.52, 0.09]
    W = [0.58, 0.46, 0.32, 0.36, 0.34, 0.28, 0.26, 0.28]           # width of a cloud; the other sizes are ratios of it
    PEAK = [-1, 1, -1, 1, -1, 1, -1, 1]                            # the side of the crown
    def size(field, v): return table(i, field, [q * v for q in W])
    def puff(movement, **f): return emit("cloudform", movement, position_x=0.5, position_y=0.5, angle="horizontal", **GRAIN, **f)
    def at(e, lean, dy, **t):
        """Set e off the center of the cloud by lean toward the crown and dy downward."""
        return moved(e, tx=numbers(i, [x + s * lean * q - 0.5 for x, q, s in zip(X, W, PEAK)]), ty=numbers(i, [y + dy * q - 0.5 for y, q in zip(Y, W)]), **t)
    def heap(k, spread, lean, dy, w, h, **f):
        """k cloudforms side by side, gathered into spread times the width of the cloud."""
        e = puff("line_up", count=k, layout_direction="horizontal", width=w / spread, height=size("height", h), **f)
        return at(e, lean, dy, sx=numbers(i, [q * spread for q in W]))
    # On white paper the gray tail and crown are the cloud. The gray crown is one sheet, so on blue or black it stays behind the white one.
    body = [heap(5, 0.60, -0.12, 0.035, 0.40, 0.14, **GRAY), at(puff("place", width=size("width", 0.46), height=size("height", 0.19), **GRAY, **WANDER), 0.17, -0.025),
            heap(6, 0.62, -0.12, 0.02, 0.42, 0.13, **WHITE), heap(5, 0.30, 0.15, -0.04, 0.38, 0.19, **WHITE)]
    return scene("Sky", "Clouds", ["雲"], ["clouds", "cloud"], "2.0.0", [repeat("cloud_count", 8, i, body)], {"cloud_count": count(1, 8, [2], "general")})


# ---------------------------------------------------------------- Sky.Haze
def haze():
    """Trailing haze. Long pale faces overlap inside a band and thin out above and below; their round ends show here and there. A little
    gray at the foot is for white paper."""
    i = "band_index"
    X = [-0.12, 0.14, 0.20, -0.18, 0.04]
    Y = [0.44, 0.63, 0.29, 0.77, 0.16]
    def veil(k, h, dy, **f):
        e = emit("cloudform", "scatter", count=k, place="top_edge", width=1.8, height=h, angle="horizontal", **GRAIN, **WANDER, **f)
        return moved(e, tx=numbers(i, X), ty=numbers(i, [y + dy - REGION_Y["top_edge"] for y in Y]))
    body = [veil(2, 0.04, 0.02, **GRAY), veil(2, 0.07, 0.0, **WHITE)]
    return scene("Sky", "Haze", ["霞", "霧", "靄"], ["mist", "fog"], "1.0.0", [repeat("band_count", 5, i, body)], {"band_count": count(1, 5, [2], "long")})


# ---------------------------------------------------------------- Sky.Heavens (ichimonji bokashi)
def heavens():
    """The graded band of a woodblock sky: one pale gradation, deep above and light below, printed over itself as many times as the count."""
    # Turned left_rising (203 to 217 degrees), the light part of this face comes to the bottom of the circle. The diameter keeps the
    # rim of the circle off the canvas in every aspect ratio but the 1:5 pillar.
    tone = emit("circle", position_x=0.45, position_y=0.25, diameter=3.0, angle="left_rising", color="blue", **TONE, **FAINT)
    return scene("Sky", "Heavens", ["大空", "青空", "夜空"], ["sky", "skies", "heavens"], "2.0.0", [repeat("veil_count", 12, "veil_index", [tone])],
                 {"veil_count": count(1, 12, [2], "long")})


# ---------------------------------------------------------------- Sky.Rain
def rain():
    """Straight thin lines in three groups, short, middle and long, falling the same way. The composition seed picks the slant."""
    WIND = [13, -13, 9, -9]
    def fall(k, length, thinness, lean=0, **f):
        """One group of a length. lean is how many degrees further than WIND it slants."""
        e = emit("line", "scatter", count=k, length=length, angle="vertical", touch="technical_pen", thinness=thinness, **f)
        return moved(e, deg=numbers("rain_wind", [w + (lean if w > 0 else -lean) for w in WIND]))
    body = [fall(34, 0.09, "extra_fine", -1, **FAINT), fall(param("rain_count"), 0.20, "extra_fine"), fall(10, 0.40, "fine", 1, **FAINT)]
    return scene("Sky", "Rain", ["雨"], ["rain"], "3.0.0", [choose("rain_wind", len(WIND), body)], {"rain_count": count(1, 80, [18, 22, 26], "long")})


# ---------------------------------------------------------------- Sky.Snow
def snow():
    """White snow in a sky of thin ink: a very pale gray covers the canvas in every aspect ratio, so the flakes are white on white paper too."""
    air = emit("square", position_x=0.5, position_y=0.5, width=2.5, height=5.2, angle="horizontal", **GRAIN, **GRAY)
    f = {"touch": "gouache", **WHITE}
    body = [air, emit("point", "scatter", count=param("flake_count"), radius=0.0036, **f), emit("point", "scatter", count=22, radius=0.0062, **f),
            emit("cloudform", "scatter", count=9, width=0.024, height=0.021, surface="solid", **f)]
    return scene("Sky", "Snow", ["雪"], ["snow"], "2.0.0", body, {"flake_count": count(1, 80, [36, 42, 48], "general")})


WORDS = [clouds, haze, heavens, rain, snow]
