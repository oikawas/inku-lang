"""Android のボタン寸法、文字サイズ、4dp グリッド、用途別のトークンを検査する。"""

from __future__ import annotations

import pathlib
import re

import pytest

ROOT = pathlib.Path(__file__).resolve().parents[2]

# `android/` is permanently excluded from every pentala sync path (standing rule
# 2026-07-30), so on the deployed server the whole tree is absent. Key the skip to
# the DIRECTORY, not to the files below: wherever `android/` exists -- every
# checkout, every developer machine, CI -- these assertions still run, and a file
# that was moved or renamed is a failure rather than a silent skip.
ANDROID_TREE = ROOT / "android"
android_only = pytest.mark.skipif(
    not ANDROID_TREE.is_dir(),
    reason="android/ is never synced to the server; the port is checked where the tree exists",
)

KOTLIN_SOURCE_ROOT = ANDROID_TREE / "app/src/main/java"
INKU_APP = KOTLIN_SOURCE_ROOT / "app/inku/mobile/ui/InkuApp.kt"
DIMENS = KOTLIN_SOURCE_ROOT / "app/inku/mobile/ui/theme/Dimens.kt"
TYPE = KOTLIN_SOURCE_ROOT / "app/inku/mobile/ui/theme/Type.kt"


def _read(path: pathlib.Path) -> str:
    return path.read_text(encoding="utf-8")


def _function_body(text: str, signature: str) -> str:
    """指定した関数の本文を波括弧の対応で取り出す。"""
    start = text.index(signature)
    open_brace = text.index("{", start)
    depth = 0
    for index in range(open_brace, len(text)):
        char = text[index]
        if char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
            if depth == 0:
                return text[open_brace : index + 1]
    raise AssertionError(f"{signature} の波括弧が閉じていない")


# --- T-5..T-8: 寸法と字の体系 (段 B-2) ----------------------------------------

DP_DECLARATION = re.compile(r"val\s+(\w+)\s*:\s*Dp\s*=\s*(.+)")
DP_LITERAL_VALUE = re.compile(r"^(\d+(?:\.\d+)?)\.dp$")
SP_DECLARATION = re.compile(r"val\s+(\w+)\s*:\s*TextUnit\s*=\s*(\d+(?:\.\d+)?)\.sp")

# Allowed off the grid: line weights, which are lines, not distances. A 1dp
# border, and strokes in camera development
# draw, and instruction-range frames -- on the 4dp grid they would be two to
# four times as heavy.
OFF_GRID_EXEMPT = {
    "hairline",
    "cameraSavingOutlineWidth",
    "cameraSignalLine",
    "cameraPlotterStroke",
    "rangeFrameStroke",
    "selectedFrame",
    # Sizes matched to the Web, as the Kotlin ThemeTokensPreserveTheDrawingTest
    # exempts them: a settings heading's 22px icon.
    "inkuHeadingIcon",
}
GRID_STEP = 4.0


def _dp_declarations() -> dict[str, str]:
    return {
        match.group(1): match.group(2).strip()
        for match in DP_DECLARATION.finditer(_read(DIMENS))
    }


@android_only
def test_t5_buttons_come_in_three_heights() -> None:
    """`buttonHeightMedium` (54dp) と `controlSizeMedium` (34dp) が消えていること。

    **54dp と 56dp・32dp と 34dp は、区別する理由が説明できなかった。** 主 56 / 副 40 /
    補助 32 の 3 段だけを残す。
    """
    declarations = _dp_declarations()
    for gone in ("buttonHeightMedium", "controlSizeMedium"):
        assert gone not in declarations, (
            f"`{gone}` が Dimens に戻っている。高さは 主56 / 副40 / 補助32 の 3 段"
        )
    for kept in ("buttonHeightLarge", "buttonHeightSmall", "controlSizeSmall"):
        assert kept in declarations, f"`{kept}` が無い。3 段のうち 1 段が欠けている"


@android_only
def test_t6_no_type_size_is_below_twelve_sp() -> None:
    """`Type.kt` の**字の大きさ**が全部 12sp 以上であること (段 B の前の最小は 11sp)。

    **⚠ 行送り (`lineHeight`) は対象外。** 17sp の行送りは 12sp の字と対で使うもので、
    ここに混ぜると「字が小さい」と「行が詰まっている」を 1 つの数字で見ることになる。
    12sp は Material 3 の下限で、11sp は規格外だった。
    """
    sizes = {
        name: float(value)
        for name, value in SP_DECLARATION.findall(_read(TYPE))
        if "LineHeight" not in name
    }
    assert sizes, "`Type.kt` から字の大きさが 1 つも読めない"
    too_small = {name: value for name, value in sizes.items() if value < 12.0}
    assert too_small == {}, (
        f"Material 3 の下限 12sp を割っている字がある: {too_small}"
    )


@android_only
def test_t7_every_dimension_sits_on_the_four_dp_grid() -> None:
    """`Dimens.kt` の距離を4dp格子へ揃え、名指した線幅だけを例外とする。

    段 A は 53 値のうち 22 値を格子の外に残した。**あれは意図して残した宿題で**、
    格子へ寄せると絵が動くから、画面を作り直す段まで待った。
    """
    off_grid = {}
    for name, expression in _dp_declarations().items():
        literal = DP_LITERAL_VALUE.match(expression)
        if literal is None:
            continue  # not a literal; T-8 is the one that reads those
        value = float(literal.group(1))
        if name not in OFF_GRID_EXEMPT and value % GRID_STEP != 0:
            off_grid[name] = value
    assert off_grid == {}, (
        f"4dp 格子から外れた寸法がある: {off_grid}。"
        f"例外は {sorted(OFF_GRID_EXEMPT)} だけ"
    )


# Which family a token belongs to, by what its name starts with. A token defined
# as another token must stay inside its own family: `radiusCard = spaceXxl` meant
# a corner silently followed a gap whenever the gap was retuned.
TOKEN_FAMILIES = (
    ("radius", ("radius",)),
    ("space", ("space", "hairline")),
)


def _family_of(name: str) -> str | None:
    for family, prefixes in TOKEN_FAMILIES:
        if any(name.startswith(prefix) for prefix in prefixes):
            return family
    return None


@android_only
def test_t8_no_token_borrows_from_another_family() -> None:
    """`radius*` が `space*` で定義されていないこと。

    **名前が別の用途を指すトークンを共有すると、片方を動かしたときにもう片方が黙って動く。**
    段 B の前は `radiusCard = spaceXxl` (14dp) と `radiusPill = space28` (28dp) で、
    余白を 4dp 格子へ寄せる作業が角丸を 2 つ道連れにするところだった。
    """
    borrowed = {}
    for name, expression in _dp_declarations().items():
        if DP_LITERAL_VALUE.match(expression):
            continue  # a literal borrows from nobody
        referenced = expression.strip()
        if not re.fullmatch(r"\w+", referenced):
            continue
        mine, theirs = _family_of(name), _family_of(referenced)
        if mine is not None and theirs is not None and mine != theirs:
            borrowed[name] = referenced
    assert borrowed == {}, (
        f"家族をまたいでトークンを借りている: {borrowed}。自分の値を持たせること"
    )

    # The same rule at the call site. `MiniPill` is the app's densest control and
    # took its width from a token named for the presentation caption's inset.
    # ⚠ 発行日 (`9a85d783`) には `heroCaptionMaxWidth` を使っており、段 B-1 が
    # その呼び出しごと消したので、ここは B-1 の完了時点で既に満たされていた。
    app = _read(INKU_APP)
    mini_pill = _function_body(app, "private fun MiniPill(")
    stolen = re.findall(r"Dimens\.((?:presentationCaption|hero)\w*)", mini_pill)
    assert stolen == [], (
        f"`MiniPill` が別用途のトークンを寸法に使っている: {sorted(set(stolen))}"
    )

    # **宣言だけを見ると素通りする。** トークンから `radiusXs` (3dp) を消しても、
    # 呼び出し側が `RoundedCornerShape(Dimens.spaceXs)` と書けば角丸は 4 種類に戻る。
    # 完了時の実測でこの形が 34 件残っていて、宣言側の T-8 は 1 件も見ていなかった。
    corners = re.findall(r"RoundedCornerShape\(\s*Dimens\.(space\w*)", app)
    assert corners == [], (
        f"角丸に余白のトークンを渡している: {sorted(set(corners))} ({len(corners)} 件)。"
        "角丸は radiusCard と pill の 2 種類"
    )
