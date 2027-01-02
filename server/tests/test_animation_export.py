from io import BytesIO
import math

from PIL import Image
import pytest

from inku_server import animation_export


LAYERED_SVG = """<svg xmlns="http://www.w3.org/2000/svg" width="80" height="64">
<defs>
<clipPath id="clip"><rect width="80" height="64"/></clipPath>
<filter id="ink"><feColorMatrix values="1 0 0 0 0 0 1 0 0 0 0 0 1 0 0 0 0 0 1 0"/></filter>
<mask id="mask"><rect width="80" height="64" fill="white"/></mask>
</defs>
<rect id="background" width="80" height="64" fill="white"/>
<g id="art" clip-path="url(#clip)" filter="url(#ink)" transform="translate(1 2)">
<g id="stroke-1"><rect width="20" height="60" fill="red"/></g>
<g id="stroke-2" mask="url(#mask)"><rect x="20" width="20" height="60" fill="green"/></g>
<g id="stroke-3"><rect x="40" width="20" height="60" fill="blue"/></g>
</g></svg>"""


def _png(color: str, width: int = 40, height: int = 24) -> bytes:
    output = BytesIO()
    Image.new("RGBA", (width, height), color).save(output, format="PNG")
    return output.getvalue()


@pytest.mark.parametrize("format", ["apng", "gif"])
def test_sequence_bytes_match_the_previous_copied_frame_encoding(monkeypatch, format):
    monkeypatch.setattr(animation_export, "svg_to_png", lambda svg, height: _png(svg, height=height))
    monkeypatch.setitem(animation_export.RESOLUTION_HEIGHTS, "1k", 24)
    first = animation_export._fit_frame("red", 40, 24)
    second = animation_export._fit_frame("blue", 40, 24)
    copies = [first.copy(), *animation_export._transition_frames(first, second, "crossfade", 6), second.copy()]
    try:
        expected = animation_export._encode_frames(copies, [1000, *([120] * 6), 1000], format)
        actual = animation_export.build_animation(["red", "blue"], output_format=format,
            pattern="crossfade", hold_seconds=1, resolution="1k")
        assert actual == expected
    finally:
        first.close()
        second.close()
        for frame in copies:
            frame.close()


def test_fade_white_passes_through_white_between_frames():
    current = Image.new("RGBA", (4, 2), "red")
    following = Image.new("RGBA", (4, 2), "blue")
    try:
        frames = animation_export._transition_frames(current, following, "fade_white", 3)
        assert [frame.convert("RGB").getpixel((2, 1)) for frame in frames] == [
            (255, 127, 127),
            (255, 255, 255),
            (127, 127, 255),
        ]
    finally:
        current.close()
        following.close()
        for frame in locals().get("frames", []):
            frame.close()


def test_slide_moves_both_frames_across_the_canvas():
    current = Image.new("RGBA", (4, 2), "red")
    following = Image.new("RGBA", (4, 2), "blue")
    try:
        frames = animation_export._transition_frames(current, following, "slide", 1)
        pixels = frames[0].convert("RGB")
        assert [pixels.getpixel((x, 1)) for x in range(4)] == [
            (255, 0, 0),
            (255, 0, 0),
            (0, 0, 255),
            (0, 0, 255),
        ]
    finally:
        current.close()
        following.close()
        for frame in locals().get("frames", []):
            frame.close()


def test_builds_looping_apng_in_input_order(monkeypatch):
    colors = iter(["red", "blue"])
    monkeypatch.setattr(animation_export, "svg_to_png", lambda _svg, height: _png(next(colors), height=height))
    monkeypatch.setitem(animation_export.RESOLUTION_HEIGHTS, "1k", 24)
    payload = animation_export.build_animation(
        ["first", "second"],
        output_format="apng",
        pattern="cut",
        hold_seconds=1.25,
        resolution="1k",
    )

    image = Image.open(BytesIO(payload))
    assert image.format == "PNG"
    assert image.n_frames == 2
    assert image.info["loop"] == 0
    assert image.info["duration"] == 1250.0
    image.seek(0)
    assert image.convert("RGB").getpixel((20, 12)) == (255, 0, 0)
    image.seek(1)
    assert image.convert("RGB").getpixel((20, 12)) == (0, 0, 255)


def test_4k_and_8k_presets_use_their_height_and_transition_steps(monkeypatch):
    assert animation_export.RESOLUTION_HEIGHTS["4k"] == 2160
    assert animation_export.RESOLUTION_HEIGHTS["8k"] == 4320
    requested_heights = []

    def fake_rasterize(svg, height):
        requested_heights.append(height)
        return _png("red" if svg == "first" else "blue", height=height)

    monkeypatch.setattr(animation_export, "svg_to_png", fake_rasterize)
    monkeypatch.setitem(animation_export.RESOLUTION_HEIGHTS, "4k", 40)
    monkeypatch.setitem(animation_export.RESOLUTION_HEIGHTS, "8k", 48)
    for resolution, expected_height, expected_steps in (("4k", 40, 4), ("8k", 48, 2)):
        payload = animation_export.build_animation(
            ["first", "second"],
            output_format="apng",
            pattern="crossfade",
            hold_seconds=1,
            resolution=resolution,
        )
        image = Image.open(BytesIO(payload))
        assert image.height == expected_height
        assert image.n_frames == 2 + expected_steps
    assert requested_heights == [40, 40, 48, 48]


def test_encoded_pixel_limit_accepts_boundary_and_rejects_one_pixel_over(monkeypatch):
    assert animation_export.MAX_ENCODED_PIXELS == 150_000_000
    monkeypatch.setattr(animation_export, "svg_to_png", lambda svg, height: _png("red" if svg == "first" else "blue", width=10, height=height))
    monkeypatch.setitem(animation_export.RESOLUTION_HEIGHTS, "1k", 10)
    monkeypatch.setitem(animation_export.TRANSITION_STEPS, "1k", 3)
    monkeypatch.setattr(animation_export, "MAX_ENCODED_PIXELS", 500)

    payload = animation_export.build_animation(
        ["first", "second"],
        output_format="gif",
        pattern="crossfade",
        hold_seconds=1,
        resolution="1k",
    )
    assert Image.open(BytesIO(payload)).n_frames == 5

    monkeypatch.setattr(animation_export, "MAX_ENCODED_PIXELS", 499)
    try:
        animation_export.build_animation(
            ["first", "second"],
            output_format="gif",
            pattern="crossfade",
            hold_seconds=1,
            resolution="1k",
        )
    except ValueError as error:
        assert str(error) == "this resolution and transition pattern produce too many frames"
    else:
        raise AssertionError("an animation above the encoded pixel limit should fail")


def test_builds_gif_with_transition_frames(monkeypatch):
    colors = iter(["red", "blue"])
    monkeypatch.setattr(animation_export, "svg_to_png", lambda _svg, height: _png(next(colors), height=height))
    monkeypatch.setitem(animation_export.RESOLUTION_HEIGHTS, "1k", 24)
    monkeypatch.setitem(animation_export.TRANSITION_STEPS, "1k", 3)
    payload = animation_export.build_animation(
        ["first", "second"],
        output_format="gif",
        pattern="crossfade",
        hold_seconds=0.5,
        resolution="1k",
    )

    image = Image.open(BytesIO(payload))
    assert image.format == "GIF"
    assert image.n_frames == 5
    assert image.info["loop"] == 0


def test_builds_animation_at_custom_height(monkeypatch):
    requested_heights = []

    def fake_rasterize(_svg, height):
        requested_heights.append(height)
        return _png("green", height=height)

    monkeypatch.setattr(animation_export, "svg_to_png", fake_rasterize)
    payload = animation_export.build_animation(
        ["first", "second"],
        output_format="apng",
        pattern="cut",
        hold_seconds=1,
        resolution="1k",
        height_px=150,
    )

    image = Image.open(BytesIO(payload))
    assert image.height == 150
    assert requested_heights == [150, 150]


def test_custom_height_reproduces_the_preset_transition_ladder(monkeypatch):
    # The web client now sends height_px for every choice, including 1k / 4k / 8k,
    # so a preset arrives at the server as a raw height. The derived ladder has to
    # put the same number of frames on the wire as the preset route did, otherwise
    # every existing export silently changes length.
    # Distinct colors: an APNG writer collapses identical consecutive frames, so
    # a single flat color would hide the frame count this test is about.
    monkeypatch.setattr(
        animation_export, "svg_to_png",
        lambda svg, height: _png("red" if svg == "first" else "blue", height=height),
    )
    for resolution, height in animation_export.RESOLUTION_HEIGHTS.items():
        preset = Image.open(BytesIO(animation_export.build_animation(
            ["first", "second"], output_format="apng", pattern="crossfade",
            hold_seconds=1, resolution=resolution,
        )))
        custom = Image.open(BytesIO(animation_export.build_animation(
            ["first", "second"], output_format="apng", pattern="crossfade",
            hold_seconds=1, resolution=resolution, height_px=height,
        )))
        expected = 2 + animation_export.TRANSITION_STEPS[resolution]
        assert preset.n_frames == expected
        assert custom.n_frames == expected


def test_derived_transition_ladder_steps_down_with_height(monkeypatch):
    # A height between the presets picks the step count of the nearest preset at or
    # above it. Flattening the ladder to one constant must fail here.
    monkeypatch.setattr(
        animation_export, "svg_to_png",
        lambda svg, height: _png("red" if svg == "first" else "blue", height=height),
    )
    for height, expected_steps in ((64, 6), (1080, 6), (1081, 4), (2160, 4), (2161, 2), (4320, 2)):
        payload = animation_export.build_animation(
            ["first", "second"], output_format="apng", pattern="crossfade",
            hold_seconds=1, resolution="1k", height_px=height,
        )
        assert Image.open(BytesIO(payload)).n_frames == 2 + expected_steps


def test_rejects_custom_height_outside_supported_range():
    try:
        animation_export.build_animation(
            ["first", "second"],
            output_format="apng",
            pattern="cut",
            hold_seconds=1,
            resolution="1k",
            height_px=63,
        )
    except ValueError as error:
        assert str(error) == "animation height must be between 64 and 12000 pixels"
    else:
        raise AssertionError("out-of-range animation height should fail")


def test_requires_two_works():
    try:
        animation_export.build_animation(
            ["only"],
            output_format="apng",
            pattern="cut",
            hold_seconds=1,
            resolution="1k",
        )
    except ValueError as error:
        assert str(error) == "at least two works are required"
    else:
        raise AssertionError("single-work export should fail")


def test_line_animation_starts_complete_and_then_builds_up(monkeypatch):
    import json
    import inku_render

    monkeypatch.setattr(inku_render, "pipeline_line_animation", lambda _payload: json.dumps({
        "frames": [{"svg": "red"}, {"svg": "green"}, {"svg": "blue"}],
        "matches_saved_svg": False, "outcome": "complete",
    }).encode())
    monkeypatch.setattr(animation_export, "svg_to_png", lambda svg, height, font_files: _png(svg, height=height))
    payload, matches, outcome = animation_export.build_layer_animation(
        {}, output_format="gif", hold_seconds=0.3, replay="once", resolution="1k", height_px=64,
    )
    image = Image.open(BytesIO(payload))
    pixels = []
    for index in range(image.n_frames):
        image.seek(index)
        pixels.append(image.convert("RGB").getpixel((1, 1)))
    assert pixels == [(0, 0, 255), (255, 0, 0), (0, 128, 0), (0, 0, 255)]
    assert matches is False
    assert outcome == "complete"


def test_line_animation_reverse_plays_back_from_completed_sequence(monkeypatch):
    import json
    import inku_render

    monkeypatch.setattr(inku_render, "pipeline_line_animation", lambda _payload: json.dumps({
        "frames": [{"svg": "red"}, {"svg": "green"}, {"svg": "blue"}],
        "matches_saved_svg": True, "outcome": "complete",
    }).encode())
    monkeypatch.setattr(animation_export, "svg_to_png", lambda svg, height, font_files: _png(svg, height=height))
    payload, matches, _ = animation_export.build_layer_animation(
        {}, output_format="apng", replay="reverse", resolution="1k", height_px=64,
    )
    image = Image.open(BytesIO(payload))
    pixels = []
    for index in range(image.n_frames):
        image.seek(index)
        pixels.append(image.convert("RGB").getpixel((1, 1)))
    assert pixels == [(0, 0, 255), (255, 0, 0), (0, 128, 0), (0, 0, 255), (0, 128, 0), (255, 0, 0)]
    assert image.info["loop"] == 0
    assert matches is True


def test_saved_lock_digest_is_sent_in_document_format(monkeypatch):
    import json
    from types import SimpleNamespace
    from inku_server import pipeline_api, pipeline_runtime
    from inku_server.api_core.routers.history import _line_animation_request

    compiler = {"host": {}, "composition_seed": None, "error_policy": "omit_and_continue"}
    config = {"compiler": compiler, "definitions": [{"id": "saved"}], "language": "ja"}
    lock = {"qualified_name": "Test.word", "version": "1", "digest": "a" * 64}
    work = {"saved_config": config, "macro_catalog": {"definition_locks": [lock]}}

    class Settings:
        manifest = {"render": {"options": {"canvas": {"height": 1000}}, "clip": {}}}

        def config_for(self, _owner, source):
            return source["saved_config"]

    binding = SimpleNamespace(canvas_registry={"registry": {"formats": [{"id": "square", "width_units": 1, "height_units": 1}]}},
                              resolve_palette=lambda _request: json.dumps({"background": "white"}).encode())
    monkeypatch.setattr(pipeline_runtime, "get_service", lambda: SimpleNamespace(
        store=None, binding=binding, config_for=Settings().config_for, manifest=Settings.manifest))
    monkeypatch.setattr(pipeline_api, "saved_work_parent", lambda *_args: (None, work))
    request = _line_animation_request("owner", {"id": "id", "ddl": "円", "svg": "svg", "score": {},
                                                       "render_seed": 1, "render_color_map": {"white": "#fff"}}, True)
    assert request["document"]["macro_locks"][0]["digest"] == "sha256:" + "a" * 64
    assert lock["digest"] == "a" * 64
    assert request["definitions"] == [{"id": "saved"}]


def test_line_animation_passes_the_frames_the_pixel_limit_allows(monkeypatch):
    import json
    import inku_render

    sent = []

    def refuse(payload):
        request = json.loads(payload)
        sent.append(request)
        if "max_frames" not in request:
            return json.dumps({"frames": [{"svg": "red"}], "matches_saved_svg": True, "outcome": "complete"}).encode()
        return json.dumps({"error": "too_many_frames", "message": "the animation has 65 frames, more than max_frames 31"}).encode()

    def no_raster(*_args, **_kwargs):
        raise AssertionError("a refused animation is not rasterized")

    monkeypatch.setattr(inku_render, "pipeline_line_animation", refuse)
    monkeypatch.setattr(animation_export, "svg_to_png", no_raster)
    request = {"options": {"canvas": {"width": 1000, "height": 1000}}}
    for replay, expected in (("restart", 31), ("once", 31), ("reverse", 16)):
        with pytest.raises(ValueError) as error:
            animation_export.build_layer_animation(request, output_format="apng", replay=replay, resolution="4k")
        # The answer the pixel check after drawing gives.
        assert str(error.value) == "this resolution and replay setting produce too many frames"
        assert sent.pop()["max_frames"] == expected
    # Without a canvas the request goes as before, without the field, and is drawn.
    with pytest.raises(AssertionError, match="not rasterized"):
        animation_export.build_layer_animation({}, output_format="apng", resolution="4k")
    assert "max_frames" not in sent.pop()


def test_line_animation_frame_limit_never_refuses_what_the_check_after_drawing_accepts():
    """The core refuses only what the pixel check after drawing refuses."""
    import json
    import inku_render

    from inku_analysis.rasterizer import svg_to_png

    formats = json.loads(inku_render.pipeline_canvas_registry())["registry"]["formats"]
    assert formats
    for entry in formats:
        canvas_height = 1000
        canvas_width = round(canvas_height * entry["width_units"] / entry["height_units"])
        svg = f'<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}"/>'
        request = {"options": {"canvas": {"width": canvas_width, "height": canvas_height}}}
        for height in (64, 333, 1080, 2160):
            width = Image.open(BytesIO(svg_to_png(svg, height=height))).width
            for replay in ("restart", "reverse"):
                max_frames = animation_export._layer_max_frames(request, height, replay)

                def encoded(frames: int) -> int:
                    return 2 * frames if replay == "reverse" else frames + 1

                assert width * height * encoded(max_frames + 1) > animation_export.MAX_ENCODED_PIXELS, (entry["id"], height, replay)
                if width == height * canvas_width // canvas_height:
                    assert width * height * encoded(max_frames) <= animation_export.MAX_ENCODED_PIXELS
    assert animation_export._layer_max_frames({"options": {"canvas": {"width": 12000, "height": 1000}}}, 12000, "restart") == 1


# The two root forms of the saved SVGs in the 11-26 production copy: the
# current renderer's (`Document::new`) and the older one's.
def _root(width: str, height: str, body: str = "") -> str:
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" version="1.1" width="{width}" height="{height}" '
        f'viewBox="0 0 {width} {height}"><rect width="{width}" height="{height}" fill="white"/>{body}</svg>'
    )


def _old_root(width: str, height: str) -> str:
    return (
        f'<svg baseProfile="full" height="{height}" version="1.1" viewBox="0 0 {width} {height}" width="{width}" '
        'xmlns="http://www.w3.org/2000/svg" xmlns:ev="http://www.w3.org/2001/xml-events" '
        'xmlns:xlink="http://www.w3.org/1999/xlink"><rect width="10" height="10"/></svg>'
    )


def _counting_rasterizer(monkeypatch, width: int) -> list[str]:
    calls: list[str] = []

    def rasterize(svg, height):
        calls.append(svg)
        return _png("red" if "first" in svg else "blue", width=width, height=height)

    monkeypatch.setattr(animation_export, "svg_to_png", rasterize)
    return calls


@pytest.mark.parametrize("format", ["apng", "gif"])
@pytest.mark.parametrize("pattern", ["cut", "crossfade"])
def test_sequence_over_the_limit_by_its_root_is_refused_before_rasterizing(monkeypatch, format, pattern):
    # 16:9 at height 12,000: one frame is 21,333 x 12,000, 256 million pixels,
    # more than the whole limit, and used to be rasterized before the refusal.
    calls = _counting_rasterizer(monkeypatch, width=1)
    svgs = [_root("1778", "1000", '<g id="first"/>'), _root("1778", "1000")]
    with pytest.raises(ValueError) as error:
        animation_export.build_animation(
            svgs, output_format=format, pattern=pattern, hold_seconds=1, resolution="1k", height_px=12000,
        )
    assert str(error.value) == "this resolution and transition pattern produce too many frames"
    assert calls == []


@pytest.mark.parametrize(
    ("width", "height"),
    [("1000", "1000"), ("1618", "1000"), ("562", "1000"), ("1617.5", "999.5"), ("2350", "1000")],
)
def test_root_estimate_accepts_its_boundary_and_refuses_one_pixel_over(monkeypatch, width, height):
    """Widths of other aspects, whole and fractional, rounded as the estimate says."""
    export_height = 333
    least_width = export_height * math.floor(float(width)) // math.ceil(float(height))
    assert least_width == animation_export._sequence_least_width(_root(width, height), export_height)
    # 2 works, 3 transition frames between them: 5 encoded frames.
    monkeypatch.setitem(animation_export.TRANSITION_STEPS, "1k", 3)
    monkeypatch.setitem(animation_export.RESOLUTION_HEIGHTS, "1k", export_height)
    boundary = least_width * export_height * 5
    calls = _counting_rasterizer(monkeypatch, width=least_width)
    svgs = [_root(width, height, '<g id="first"/>'), _root(width, height)]

    monkeypatch.setattr(animation_export, "MAX_ENCODED_PIXELS", boundary)
    payload = animation_export.build_animation(
        svgs, output_format="gif", pattern="crossfade", hold_seconds=1, resolution="1k",
    )
    assert Image.open(BytesIO(payload)).n_frames == 5
    assert len(calls) == 2

    calls.clear()
    monkeypatch.setattr(animation_export, "MAX_ENCODED_PIXELS", boundary - 1)
    with pytest.raises(ValueError) as error:
        animation_export.build_animation(
            svgs, output_format="gif", pattern="crossfade", hold_seconds=1, resolution="1k",
        )
    assert str(error.value) == "this resolution and transition pattern produce too many frames"
    assert calls == []


def test_root_sizes_read_and_left_unread():
    svg = "http://www.w3.org/2000/svg"
    assert animation_export._svg_root_size(_root("1618", "1000")) == (1618.0, 1000.0)
    assert animation_export._svg_root_size(_old_root("562", "1000")) == (562.0, 1000.0)
    assert animation_export._svg_root_size(f"<?xml version='1.0' encoding='UTF-8'?>\n<svg xmlns='{svg}' width='12.5px' height='4'/>") == (12.5, 4.0)
    # Without width and height, usvg takes the viewBox's.
    assert animation_export._svg_root_size(f'<svg xmlns="{svg}" viewBox="-5,0 , 300 200"></svg>') == (300.0, 200.0)
    for unread in (
        "red",
        "",
        f'<svg xmlns="{svg}"></svg>',
        f'<svg xmlns="{svg}" width="100%" height="100%" viewBox="0 0 10 10"/>',
        f'<svg xmlns="{svg}" width="10cm" height="10cm"/>',
        f'<svg xmlns="{svg}" width="1e3" height="1000"/>',
        f'<svg xmlns="{svg}" width="1000" viewBox="0 0 10 10"/>',
        f'<svg xmlns="{svg}" width="1000" height=" 1000"/>',
        f'<svg xmlns="{svg}" width="&#49;000" height="1000"/>',
        f'<svg xmlns="{svg}" width="1000" height="1000" width="2"/>',
        '<svg width="1000" height="1000"/>',
        f'<svg:svg xmlns:svg="{svg}" width="1000" height="1000"/>',
        f'<!DOCTYPE svg [<!ENTITY w "1000">]><svg xmlns="{svg}" width="1000" height="1000"/>',
        f'<!-- a note --><svg xmlns="{svg}" width="1000" height="1000"/>',
        f'﻿<svg xmlns="{svg}" width="1000" height="1000"/>',
        f'<svgx xmlns="{svg}" width="1000" height="1000"/>',
        f'<svg xmlns="{svg}" width="0.5" height="1000"/>',
        f'<svg xmlns="{svg}" width="1000" height="0"/>',
        f'<svg xmlns="{svg}" width="{"9" * 400}" height="1000"/>',
    ):
        assert animation_export._sequence_least_width(unread, 1080) is None, unread


@pytest.mark.parametrize(
    "first",
    [
        "first",
        '<svg xmlns="http://www.w3.org/2000/svg"><g id="first"/></svg>',
        '<svg xmlns="http://www.w3.org/2000/svg" width="100%" height="100%"><g id="first"/></svg>',
    ],
)
def test_unread_root_rasterizes_and_checks_as_before(monkeypatch, first):
    calls = _counting_rasterizer(monkeypatch, width=10)
    monkeypatch.setitem(animation_export.RESOLUTION_HEIGHTS, "1k", 10)
    monkeypatch.setattr(animation_export, "MAX_ENCODED_PIXELS", 199)
    with pytest.raises(ValueError) as error:
        animation_export.build_animation(
            [first, "second"], output_format="apng", pattern="cut", hold_seconds=1, resolution="1k",
        )
    assert str(error.value) == "this resolution and transition pattern produce too many frames"
    # Only the first frame, as before: its PNG's width is what the check reads.
    assert calls == [first]


def test_sequence_root_estimate_is_never_wider_than_the_rasterized_frame():
    """The root estimate refuses only what the pixel check after rasterizing refuses."""
    import json
    import inku_render

    from inku_analysis.rasterizer import svg_to_png
    from inku_server.renderer import render
    from inku_server.schema import Score

    formats = json.loads(inku_render.pipeline_canvas_registry())["registry"]["formats"]
    assert formats
    svgs = []
    for entry in formats:
        score = Score.model_validate({
            "canvas": {"aspect": entry["id"]},
            "instructions": [{"weight": "pen", "primitive": "line", "from": [0.1, 0.5], "to": [0.9, 0.5]}],
        })
        svgs.append((entry["id"], render(score, render_seed=12345)))
    for width, height in (("1617.5", "999.5"), ("1000.4", "1000.6"), ("562.49", "1000.49"), ("7", "3")):
        svgs.append((f"{width}x{height}", _root(width, height)))
        svgs.append((f"old {width}x{height}", _old_root(width, height)))
    for name, svg in svgs:
        for height in (64, 333, 1001, 1080, 2160):
            least_width = animation_export._sequence_least_width(svg, height)
            # Saved SVGs are read: the estimate exists for every one of them.
            assert least_width is not None, name
            width = Image.open(BytesIO(svg_to_png(svg, height=height))).width
            assert least_width <= width, (name, height, least_width, width)


def test_line_animation_gif_keeps_every_frame_and_its_time(monkeypatch):
    """Only the changes are written, and each frame still reads as the picture it was made from."""
    import json
    import inku_render
    from PIL import ImageChops, ImageDraw

    names = [str(count) for count in range(1, 11)]
    monkeypatch.setattr(inku_render, "pipeline_line_animation", lambda _payload: json.dumps({
        "frames": [{"svg": name} for name in names], "matches_saved_svg": True, "outcome": "complete",
    }).encode())
    colors = ["red", "green", "blue", "black", (184, 137, 26), (66, 66, 69)]

    def picture(svg):
        image = Image.new("RGBA", (96, 64), (254, 254, 254, 255))
        for index in range(int(svg)):
            ImageDraw.Draw(image).rectangle((index * 9, 8, index * 9 + 6, 50), fill=colors[index % len(colors)])
        return image

    def raster(svg, height, font_files):
        output = BytesIO()
        picture(svg).save(output, format="PNG")
        return output.getvalue()

    monkeypatch.setattr(animation_export, "svg_to_png", raster)
    payload, _, _ = animation_export.build_layer_animation(
        {}, output_format="gif", hold_seconds=0.5, replay="reverse", resolution="1k", height_px=64,
    )
    forward = [names[-1], *names]
    expected = [*forward, *forward[-2:0:-1]]
    gif = Image.open(BytesIO(payload))
    assert (gif.n_frames, gif.size, gif.info["loop"]) == (len(expected), (96, 64), 0)
    for index, name in enumerate(expected):
        gif.seek(index)
        assert gif.info["duration"] == 500
        assert ImageChops.difference(gif.convert("RGB"), picture(name).convert("RGB")).getbbox() is None, index
    gif.seek(2)
    assert gif.disposal_method == 1
    assert gif.tile[0][1] != (0, 0, 96, 64)


def test_line_animation_gif_keeps_the_picture_whites_and_ground_among_many_colors():
    """A palette spread over every color must not round the large areas to a neighbor."""
    from PIL import ImageDraw

    flat = [(255, 255, 255), (247, 245, 242), (211, 56, 28), (64, 64, 68)]
    base = Image.new("RGB", (320, 200))
    # Thousands of colors, each on only a pixel or two.
    base.putdata([((x * 7 + y) % 256, (y * 5 + x // 3) % 256, (x + y * 3) % 256)
                  for y in range(200) for x in range(320)])
    draw = ImageDraw.Draw(base)
    for index, color in enumerate(flat):
        draw.rectangle((index * 80, 0, index * 80 + 79, 119), fill=color)
    frames = [base.convert("RGBA"), base.convert("RGBA")]
    ImageDraw.Draw(frames[1]).rectangle((0, 190, 40, 199), fill="black")
    payload = animation_export._encode_frames(frames, [500, 500], "gif", gif_changes_only=True)
    gif = Image.open(BytesIO(payload))
    for index in range(gif.n_frames):
        gif.seek(index)
        decoded = gif.convert("RGB")
        for position, color in enumerate(flat):
            got = decoded.getpixel((position * 80 + 40, 60))
            assert max(abs(a - b) for a, b in zip(got, color)) <= 3, (index, color, got)
