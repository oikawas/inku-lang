"""Build APNG and GIF files from saved inku performances."""

from __future__ import annotations

import json
import math
import re
from io import BytesIO
from typing import Literal

from inku_analysis.rasterizer import svg_to_png
from PIL import Image

from .card_export import FONT_FAMILY, FONT_PATH

AnimationFormat = Literal["apng", "gif"]
AnimationPattern = Literal["cut", "crossfade", "fade_white", "slide"]
LayerReplay = Literal["restart", "reverse", "once"]

RESOLUTION_HEIGHTS = {"1k": 1080, "4k": 2160, "8k": 4320}
TRANSITION_STEPS = {"1k": 6, "4k": 4, "8k": 2}
# Every frame is held until the file is written. Production's works measured
# 11 to 16 bytes for each encoded pixel, so the old 600 million came to 7-10 GB
# against compose's 4 GB; 150 million peaks at about 2.4 GB (11-28 review D7,
# author ruling). macOS keeps its own 600 million (ExportService.swift).
MAX_ENCODED_PIXELS = 150_000_000
_TOO_MANY_LAYER_FRAMES = "this resolution and replay setting produce too many frames"
_TOO_MANY_SEQUENCE_FRAMES = "this resolution and transition pattern produce too many frames"
# The frames a shared GIF palette is read from, and the size each is reduced to.
_PALETTE_SAMPLES = 8
_PALETTE_SAMPLE_PIXELS = 1_000_000
# The palette's three parts, of 255 colors in all: the most used colors as they
# are (none within _PALETTE_FLAT_SPACING levels of another), then a median cut for the
# shades that cover much of the picture, then MAXCOVERAGE for the rare hues.
_PALETTE_FLAT_COLORS = 24
_PALETTE_FLAT_SPACING = 1
_PALETTE_MEDIAN_COLORS = 32
# How far Pillow's lookup may take a flat color before the color taking it is dropped.
_PALETTE_FLAT_TOLERANCE = 2

# The root start tag of a saved SVG, read without an XML parser (see
# _sequence_least_width). Only the forms below are read; anything else -- a
# DOCTYPE or comment before the root, a prefixed or namespace-less root, an
# entity or character reference, a duplicate attribute, a unit other than px --
# leaves the width unknown.
_ROOT_HEAD_CHARS = 4096
_XML_SPACE = r"[ \t\r\n]"
_ROOT_OPEN = re.compile(rf"(?:<\?xml{_XML_SPACE}[^<>]*\?>)?{_XML_SPACE}*<svg(?={_XML_SPACE}|/|>)")
_ROOT_ATTRIBUTE = re.compile(
    rf"{_XML_SPACE}+([A-Za-z_][-A-Za-z0-9_.:]*){_XML_SPACE}*={_XML_SPACE}*(?:\"([^\"<&]*)\"|'([^'<&]*)')"
)
_ROOT_CLOSE = re.compile(rf"{_XML_SPACE}*/?>")
_SVG_NAMESPACE = "http://www.w3.org/2000/svg"
_NUMBER = r"(?:[0-9]+(?:\.[0-9]+)?|\.[0-9]+)"
_ROOT_LENGTH = re.compile(rf"({_NUMBER})(?:px)?")
_SEPARATOR = rf"(?:{_XML_SPACE}*,{_XML_SPACE}*|{_XML_SPACE}+)"
_ROOT_VIEW_BOX = re.compile(
    rf"{_XML_SPACE}*-?{_NUMBER}{_SEPARATOR}-?{_NUMBER}{_SEPARATOR}({_NUMBER}){_SEPARATOR}({_NUMBER}){_XML_SPACE}*"
)
# Whole numbers up to 2**24 are exact in f32, the type usvg sizes a picture in.
_F32_EXACT = 1 << 24


def _fit_frame(svg: str, width: int, height: int) -> Image.Image:
    rendered = Image.open(BytesIO(svg_to_png(svg, height=height))).convert("RGBA")
    if rendered.width > width or rendered.height > height:
        rendered.thumbnail((width, height), Image.Resampling.LANCZOS)
    frame = Image.new("RGBA", (width, height), "white")
    x = (width - rendered.width) // 2
    y = (height - rendered.height) // 2
    frame.alpha_composite(rendered, (x, y))
    rendered.close()
    return frame


def _transition_frames(
    current: Image.Image,
    following: Image.Image,
    pattern: AnimationPattern,
    steps: int,
) -> list[Image.Image]:
    if pattern == "cut":
        return []
    frames: list[Image.Image] = []
    white = Image.new("RGBA", current.size, "white") if pattern == "fade_white" else None
    try:
        for step in range(1, steps + 1):
            progress = step / (steps + 1)
            if pattern == "crossfade":
                frames.append(Image.blend(current, following, progress))
            elif white is not None:
                if progress < 0.5:
                    frames.append(Image.blend(current, white, progress * 2))
                else:
                    frames.append(Image.blend(white, following, (progress - 0.5) * 2))
            else:
                frame = Image.new("RGBA", current.size, "white")
                offset = round(current.width * progress)
                frame.alpha_composite(current, (-offset, 0))
                frame.alpha_composite(following, (current.width - offset, 0))
                frames.append(frame)
        return frames
    finally:
        if white is not None:
            white.close()


def _shared_palette(frames: list[Image.Image]) -> Image.Image:
    """One palette for every frame, read from a few frames spread over the animation.

    It leaves one of the 256 entries free for the writer's unchanged pixels.
    NEAREST keeps the sampled colors as they are. No one method is enough:
    MAXCOVERAGE alone moved a work's whites from 247 to 244, and a median cut
    alone loses a small red shape.
    """
    last = len(frames) - 1
    picked = sorted({round(i * last / (_PALETTE_SAMPLES - 1)) for i in range(_PALETTE_SAMPLES)})
    width, height = frames[0].size
    scale = min(1.0, math.sqrt(_PALETTE_SAMPLE_PIXELS / (width * height)))
    size = (max(1, round(width * scale)), max(1, round(height * scale)))
    sheet = Image.new("RGB", (size[0], size[1] * len(picked)))
    for row, index in enumerate(picked):
        with frames[index].convert("RGB") as opaque:
            sheet.paste(opaque.resize(size, Image.Resampling.NEAREST), (0, row * size[1]))
    try:
        flat: list[tuple[int, ...]] = []
        for _, color in sorted(sheet.getcolors(sheet.width * sheet.height), reverse=True):
            if all(_color_distance(color, kept) > _PALETTE_FLAT_SPACING for kept in flat):
                flat.append(color)
                if len(flat) == _PALETTE_FLAT_COLORS:
                    break
        shades = _quantized_colors(sheet, _PALETTE_MEDIAN_COLORS, Image.Quantize.MEDIANCUT)
        hues = _quantized_colors(sheet, 255 - len(flat) - len(shades), Image.Quantize.MAXCOVERAGE)
    finally:
        sheet.close()
    return _keeping_flat_colors(flat, shades + hues)


def _color_distance(first: tuple[int, ...], second: tuple[int, ...]) -> int:
    return max(abs(a - b) for a, b in zip(first, second))


def _quantized_colors(image: Image.Image, count: int, method: Image.Quantize) -> list[tuple[int, ...]]:
    with image.quantize(colors=count, method=method, dither=Image.Dither.NONE) as part:
        values = part.getpalette()[:3 * count]
    return [tuple(values[i:i + 3]) for i in range(0, len(values), 3)]


def _keeping_flat_colors(flat: list[tuple[int, ...]], others: list[tuple[int, ...]]) -> Image.Image:
    """The palette of both, without the others that take a flat color's pixels.

    Pillow looks a color up by the corner of its 4-level cell, so 255 white
    can go to a 251 beside it although white is in the palette.
    """
    row = Image.new("RGB", (len(flat), 1))
    row.putdata(flat)
    try:
        while True:
            colors = flat + others
            palette = Image.new("P", (1, 1))
            palette.putpalette([channel for color in colors for channel in color])
            with row.quantize(palette=palette, dither=Image.Dither.NONE) as looked_up:
                taking = {
                    taken for index, color in enumerate(flat)
                    if (taken := looked_up.getpixel((index, 0))) >= len(flat)
                    and _color_distance(color, colors[taken]) > _PALETTE_FLAT_TOLERANCE
                }
            if not taking:
                return palette
            # Each pass drops at least one color, so it ends.
            others = [color for index, color in enumerate(others, len(flat)) if index not in taking]
    finally:
        row.close()


def _gif_frames(frames: list[Image.Image], palette: Image.Image | None) -> list[Image.Image]:
    if palette is None:
        return [frame.convert("P", palette=Image.Palette.ADAPTIVE, colors=256) for frame in frames]
    converted = []
    for frame in frames:
        with frame.convert("RGB") as opaque:
            # No dithering: its noise would move between frames and be written again.
            converted.append(opaque.quantize(palette=palette, dither=Image.Dither.NONE))
    return converted


def _encode_frames(
    frames: list[Image.Image],
    durations: list[int],
    output_format: AnimationFormat,
    *,
    play_once: bool = False,
    apng_disposal: Literal[0, 2] = 2,
    gif_changes_only: bool = False,
) -> bytes:
    """Encode the frames.

    With ``gif_changes_only`` a GIF keeps each frame on screen and writes only
    what the next one changes, in one shared palette; for frames that build on
    each other. Otherwise every GIF frame is whole and has its own palette.
    """
    output = BytesIO()
    if output_format == "apng":
        frames[0].save(
            output,
            format="PNG",
            save_all=True,
            append_images=frames[1:],
            duration=durations,
            loop=1 if play_once else 0,
            disposal=apng_disposal,
            blend=0,
            compress_level=6,
        )
    else:
        palette = _shared_palette(frames) if gif_changes_only else None
        gif_frames = _gif_frames(frames, palette)
        try:
            options = {
                "format": "GIF",
                "save_all": True,
                "append_images": gif_frames[1:],
                "duration": durations,
                "disposal": 1 if gif_changes_only else 2,
                # With disposal 1 Pillow writes unchanged pixels as transparent.
                "optimize": gif_changes_only,
            }
            if not play_once:
                options["loop"] = 0
            gif_frames[0].save(output, **options)
        finally:
            for frame in gif_frames:
                frame.close()
            if palette is not None:
                palette.close()
    return output.getvalue()


def _svg_root_size(svg: str) -> tuple[float, float] | None:
    """The root's width and height in px, or None when they are not plain.

    usvg (``resolve_svg_size``) takes the size from the root's ``width`` and
    ``height`` when both are lengths, and from the ``viewBox`` when neither is
    given; CSS cannot set them (it sets only presentation attributes). Saved
    SVGs always write both as numbers, as ``<svg xmlns=... width="1618"
    height="1000" viewBox="0 0 1618 1000">`` (the renderer's ``Document::new``;
    all 7,448 works of the 11-26 production copy). Only those two forms are
    read here, with numbers in plain or px, and only from the root start tag at
    the head of the text. A regular expression rather than ``xml.etree`` so that
    nothing before the root -- a DOCTYPE, its entities -- is ever processed,
    and only the tag is read, not the whole drawing; whatever it does not
    recognise is None, and the export goes on as before.
    """
    head = svg[:_ROOT_HEAD_CHARS]
    opened = _ROOT_OPEN.match(head)
    if opened is None:
        return None
    attributes: dict[str, str] = {}
    position = opened.end()
    while _ROOT_CLOSE.match(head, position) is None:
        attribute = _ROOT_ATTRIBUTE.match(head, position)
        if attribute is None or attribute.group(1) in attributes:
            return None
        value = attribute.group(2) if attribute.group(2) is not None else attribute.group(3)
        attributes[attribute.group(1)] = value
        position = attribute.end()
    if attributes.get("xmlns") != _SVG_NAMESPACE:
        return None
    width, height = attributes.get("width"), attributes.get("height")
    if width is not None and height is not None:
        width_match = _ROOT_LENGTH.fullmatch(width)
        height_match = _ROOT_LENGTH.fullmatch(height)
        if width_match is None or height_match is None:
            return None
        return float(width_match.group(1)), float(height_match.group(1))
    if width is None and height is None and "viewBox" in attributes:
        view_box = _ROOT_VIEW_BOX.fullmatch(attributes["viewBox"])
        if view_box is None:
            return None
        return float(view_box.group(1)), float(view_box.group(2))
    return None


def _sequence_least_width(svg: str, height: int) -> int | None:
    """A width the first frame's PNG at ``height`` is never narrower than.

    The check after rasterizing takes the width of that PNG. The core's
    ``png_of`` rounds usvg's f32 size to whole pixels (``Size::to_int_size``:
    ``max(1, round(w))`` by ``max(1, round(h))``) and scales that to ``height``
    with ``IntSize::scale_to_height``, which rounds the width up:
    ``ceil(height * W / H)`` in f32. ``floor(w)`` is at most ``W`` and
    ``ceil(h)`` at least ``H`` (both are whole numbers exact in f32 below
    2**24), so ``height * floor(w) // ceil(h)`` is at most ``height * W / H``
    rounded down. The f32 product and quotient stay within a relative 2**-23
    of the exact ratio, which keeps the rounded-up result from falling below
    that whole number while the ratio is under 2**23 pixels. So the estimate is
    never wider than the PNG, and a sequence refused on it is one the check
    after rasterizing refuses too. (A frame of 2**23 pixels' width or more is
    refused either way: by that check, or by the rasterizer's own 600 million
    pixel limit, whose words this refusal now replaces.) None when the root's
    size is not read (``_svg_root_size``).
    """
    size = _svg_root_size(svg)
    if size is None:
        return None
    svg_width, svg_height = size
    if not (0 < svg_width <= _F32_EXACT and 0 < svg_height <= _F32_EXACT):
        return None
    least_width = math.floor(svg_width)
    if least_width < 1:
        return None
    return height * least_width // math.ceil(svg_height)


def build_animation(
    svgs: list[str],
    *,
    output_format: AnimationFormat,
    pattern: AnimationPattern,
    hold_seconds: float,
    resolution: Literal["1k", "4k", "8k"],
    height_px: int | None = None,
) -> bytes:
    """Rasterize saved SVGs and encode a looping APNG or GIF."""
    if len(svgs) < 2:
        raise ValueError("at least two works are required")
    height = height_px if height_px is not None else RESOLUTION_HEIGHTS[resolution]
    if height_px is not None and not 64 <= height <= 12000:
        raise ValueError("animation height must be between 64 and 12000 pixels")
    transition_steps = TRANSITION_STEPS[resolution] if height_px is None else (6 if height <= 1080 else 4 if height <= 2160 else 2)
    transition_count = 0 if pattern == "cut" else transition_steps
    encoded_frame_count = len(svgs) + (len(svgs) - 1) * transition_count
    # Refuse before rasterizing when the first SVG's root already shows the
    # frames will not fit: rasterizing takes 13 to 16 bytes a pixel, so one
    # frame of a refused export at height 12,000 could take gigabytes. The
    # estimate is never wider than the PNG, so this refuses only what the check
    # below refuses; the boundary is left to that check, which stays for the
    # roots this does not read (review 8, 12-11).
    least_width = _sequence_least_width(svgs[0], height)
    if least_width is not None and least_width * height * encoded_frame_count > MAX_ENCODED_PIXELS:
        raise ValueError(_TOO_MANY_SEQUENCE_FRAMES)
    first_png = Image.open(BytesIO(svg_to_png(svgs[0], height=height))).convert("RGBA")
    width = first_png.width
    if width * height * encoded_frame_count > MAX_ENCODED_PIXELS:
        first_png.close()
        raise ValueError(_TOO_MANY_SEQUENCE_FRAMES)
    first_frame = Image.new("RGBA", (width, height), "white")
    first_frame.alpha_composite(first_png, ((width - first_png.width) // 2, (height - first_png.height) // 2))
    frames = [first_frame, *[_fit_frame(svg, width, height) for svg in svgs[1:]]]
    first_png.close()

    hold_ms = max(100, round(hold_seconds * 1000))
    transition_ms = max(40, min(120, hold_ms // 4))
    encoded_frames: list[Image.Image] = []
    transition_frames: list[Image.Image] = []
    durations: list[int] = []
    try:
        for index, frame in enumerate(frames):
            encoded_frames.append(frame)
            durations.append(hold_ms)
            if index >= len(frames) - 1:
                continue
            transitions = _transition_frames(
                frame,
                frames[index + 1],
                pattern,
                transition_steps,
            )
            encoded_frames.extend(transitions)
            transition_frames.extend(transitions)
            durations.extend([transition_ms] * len(transitions))

        return _encode_frames(encoded_frames, durations, output_format)
    finally:
        for frame in transition_frames:
            frame.close()
        for frame in frames:
            frame.close()


def _layer_max_frames(request: dict, height: int, replay: LayerReplay) -> int | None:
    """The most core frames whose encoded pixels can stay within the limit.

    The check after drawing takes the width of the first frame's PNG at
    ``height``. That PNG is the core's last frame: the canvas (width by height
    in ``options.canvas``), widened by the DDL panel when it is shown. The
    rasterizer rounds the SVG's size to whole pixels and scales it to
    ``height``, rounding the width up, so ``height * floor(w) / ceil(h)``
    rounded down is never wider than that PNG. A narrower width allows at least
    as many frames, so the core refuses only an animation the check after
    drawing would refuse; the check stays for the rest (S2, 12-11).
    """
    canvas = (request.get("options") or {}).get("canvas") or {}
    try:
        canvas_width = math.floor(float(canvas["width"]))
        canvas_height = math.ceil(float(canvas["height"]))
    except (KeyError, TypeError, ValueError, OverflowError):
        return None
    if canvas_width < 1 or canvas_height < 1:
        return None
    width = max(1, height * canvas_width // canvas_height)
    encoded = MAX_ENCODED_PIXELS // (width * height)
    # The encoded frames are the core's frames and the completed picture shown
    # first (F + 1), and on reverse the way back without its two ends (2F).
    frames = encoded // 2 if replay == "reverse" else encoded - 1
    # The core takes a positive count. Every animation has at least one frame
    # and so at least two encoded ones; when even those do not fit, one frame
    # still lets the check after drawing give the same refusal as before.
    return max(1, frames)


def build_layer_animation(
    request: dict,
    *,
    output_format: AnimationFormat,
    hold_seconds: float = 0.3,
    replay: LayerReplay = "restart",
    resolution: Literal["1k", "4k", "8k"],
    height_px: int | None = None,
) -> tuple[bytes, bool, str]:
    """Compile once and animate the core's instruction frames."""
    import inku_render

    if replay not in {"restart", "reverse", "once"}:
        raise ValueError("unsupported layer animation replay setting")
    height = height_px if height_px is not None else RESOLUTION_HEIGHTS[resolution]
    if height_px is not None and not 64 <= height <= 12000:
        raise ValueError("animation height must be between 64 and 12000 pixels")

    request = {**request, "font_family": FONT_FAMILY, "font_files": [str(FONT_PATH)]}
    max_frames = _layer_max_frames(request, height, replay)
    if max_frames is not None:
        request["max_frames"] = max_frames
    result = json.loads(inku_render.pipeline_line_animation(json.dumps(request, ensure_ascii=False).encode()))
    if result.get("error") == "too_many_frames":
        # Refused before drawing, with the answer the check below would give.
        raise ValueError(_TOO_MANY_LAYER_FRAMES)
    if result.get("error"):
        raise ValueError(str(result["error"]))
    states = [frame["svg"] for frame in result.get("frames", [])]
    if not states:
        raise ValueError("no animation frames")
    states = [states[-1], *states]
    hold_ms = max(100, round(hold_seconds * 1000))
    first_png = Image.open(BytesIO(svg_to_png(states[0], height=height, font_files=[str(FONT_PATH)]))).convert("RGBA")
    width = first_png.width
    encoded_frame_count = len(states) + (len(states) - 2 if replay == "reverse" else 0)
    if width * height * encoded_frame_count > MAX_ENCODED_PIXELS:
        first_png.close()
        raise ValueError(_TOO_MANY_LAYER_FRAMES)

    first_frame = Image.new("RGBA", (width, height), "white")
    first_frame.alpha_composite(
        first_png,
        ((width - first_png.width) // 2, (height - first_png.height) // 2),
    )
    first_png.close()
    forward_frames = [first_frame]
    forward_durations = [hold_ms]
    reverse_frames: list[Image.Image] = []
    try:
        for state_svg in states[1:]:
            rendered = Image.open(BytesIO(svg_to_png(state_svg, height=height, font_files=[str(FONT_PATH)]))).convert("RGBA")
            forward_frames.append(rendered)
            forward_durations.append(hold_ms)

        encoded_frames = forward_frames
        durations = forward_durations
        if replay == "reverse":
            reverse_frames = [frame.copy() for frame in forward_frames[-2:0:-1]]
            encoded_frames = [*forward_frames, *reverse_frames]
            durations = [hold_ms] * len(encoded_frames)
        payload = _encode_frames(
            encoded_frames,
            durations,
            output_format,
            play_once=replay == "once",
            # Keep the canvas behind cropped APNG updates, including the final hold.
            apng_disposal=0,
            gif_changes_only=True,
        )
        return payload, bool(result.get("matches_saved_svg")), str(result.get("outcome", "unknown"))
    finally:
        for frame in reverse_frames:
            frame.close()
        for frame in forward_frames:
            frame.close()
