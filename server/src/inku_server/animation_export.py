"""Build APNG and GIF files from saved inku performances."""

from __future__ import annotations

import json
import math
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


def _encode_frames(
    frames: list[Image.Image],
    durations: list[int],
    output_format: AnimationFormat,
    *,
    play_once: bool = False,
    apng_disposal: Literal[0, 2] = 2,
) -> bytes:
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
        gif_frames = [
            frame.convert("P", palette=Image.Palette.ADAPTIVE, colors=256)
            for frame in frames
        ]
        try:
            options = {
                "format": "GIF",
                "save_all": True,
                "append_images": gif_frames[1:],
                "duration": durations,
                "disposal": 2,
                "optimize": False,
            }
            if not play_once:
                options["loop"] = 0
            gif_frames[0].save(output, **options)
        finally:
            for frame in gif_frames:
                frame.close()
    return output.getvalue()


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
    first_png = Image.open(BytesIO(svg_to_png(svgs[0], height=height))).convert("RGBA")
    width = first_png.width
    transition_count = 0 if pattern == "cut" else transition_steps
    encoded_frame_count = len(svgs) + (len(svgs) - 1) * transition_count
    if width * height * encoded_frame_count > MAX_ENCODED_PIXELS:
        first_png.close()
        raise ValueError("this resolution and transition pattern produce too many frames")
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
        )
        return payload, bool(result.get("matches_saved_svg")), str(result.get("outcome", "unknown"))
    finally:
        for frame in reverse_frames:
            frame.close()
        for frame in forward_frames:
            frame.close()
