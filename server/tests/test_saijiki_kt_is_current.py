"""The Android saijiki snapshot must not fall behind `saijiki.py`.

This is the gate the hand-copied list never had. On 2026-07-26 the Android
`saijikiGroups` was synced to the ten touch words of that day; on 2026-07-27 the
server returned the silverpoint to the vocabulary (a2d1d100) and nothing on the
client noticed, so the app displayed ten words against the server's eleven for
two weeks. Byte identity with a freshly rendered file is what closes that.

Note what this test does NOT establish: that the app reads the generated file.
A screen still wired to a hand-written list passes here. That property lives in
the Kotlin suite (SaijikiIsGeneratedTest), because it is a fact about the screen.
"""

from __future__ import annotations

import importlib.util
import pathlib
import re

import pytest

ROOT = pathlib.Path(__file__).resolve().parents[2]

# `android/` is permanently excluded from every pentala sync path (standing rule
# 2026-07-30), so on the deployed server the tree is absent. Key the skip to the
# DIRECTORY, so that a moved or renamed output is a failure rather than a skip.
ANDROID_TREE = ROOT / "android"
GENERATOR = ROOT / "server/scripts/gen_saijiki_kt.py"

android_only = pytest.mark.skipif(
    not ANDROID_TREE.is_dir(), reason="android/ is absent (pentala)"
)


def _load_generator():
    spec = importlib.util.spec_from_file_location("gen_saijiki_kt", GENERATOR)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


@android_only
def test_generated_kotlin_matches_the_table() -> None:
    module = _load_generator()
    checked_in = module._OUTPUT
    assert checked_in.is_file(), f"snapshot missing: {checked_in}"
    assert checked_in.read_text(encoding="utf-8") == module.render_kt(), (
        "android saijiki snapshot is stale"
        " -- rebake with: cd server && uv run python scripts/gen_saijiki_kt.py"
    )


@android_only
def test_bundle_names_and_order_match_core_asset() -> None:
    import json

    bundles = json.loads((ROOT / "core/crates/inku-ddl/assets/saijiki-v4.json").read_text())["bundles"]
    text = _load_generator()._OUTPUT.read_text(encoding="utf-8")
    declarations = [f'Bundle("{item["key"]}", "{item["name_ja"]}", "{item["name_en"]}")' for item in bundles]
    positions = [text.index(declaration) for declaration in declarations]
    assert positions == sorted(positions)


@android_only
def test_category_bundles_match_web_snapshot() -> None:
    kotlin = _load_generator()._OUTPUT.read_text(encoding="utf-8")
    web = (ROOT / "web/src/lib/saijiki.generated.ts").read_text(encoding="utf-8").split(
        "export const GENERATED_SAIJIKI_EN:", 1
    )[0]
    kt_pairs = re.findall(r'Category\(\s*key = "([^"]+)",\s*bundle = "([^"]+)",', kotlin)
    web_pairs = re.findall(r"\{\s*key: '([^']+)',\s*label: '[^']*',\s*en: '[^']*',\s*bundle: '([^']+)',", web)
    assert len(kt_pairs) == len(web_pairs) == 18
    assert kt_pairs == web_pairs
    from inku_server.saijiki_generated import RELATIONS_BUNDLE
    assert dict(kt_pairs)["aida"] == RELATIONS_BUNDLE


@android_only
def test_category_descriptions_match_web_in_both_languages() -> None:
    import json

    kotlin = _load_generator()._OUTPUT.read_text(encoding="utf-8")
    web = (ROOT / "web/src/lib/saijiki.generated.ts").read_text(encoding="utf-8")
    matches = re.findall(
        r'Category\(\s*key = "([^"]+)".*?descriptionsJa = listOf\((.*?)\),\s*descriptionsEn = listOf\((.*?)\),\s*\),',
        kotlin, re.S,
    )
    android = {key: (json.loads("[" + ja + "]"), json.loads("[" + en + "]")) for key, ja, en in matches}
    assert len(android) == 18
    for index, array in enumerate(("GENERATED_SAIJIKI", "GENERATED_SAIJIKI_EN")):
        section = web.split(f"export const {array}: SaijikiCategory[] = [", 1)[1].split("\n];", 1)[0]
        categories = re.findall(r"\{\s*key: '([^']+)',.*?\n\s*descriptions: (\[.*?\]),\s*\}", section, re.S)
        assert len(categories) == 18
        for key, descriptions in categories:
            assert android[key][index] == json.loads(descriptions), key


@android_only
def test_snapshot_carries_both_language_surfaces_for_every_category() -> None:
    """Calibration: a generator that emitted one language would still be current.

    The identity check above compares the file to the generator, so a generator
    that dropped English would agree with its own output. This reads the shipped
    file against the table instead.
    """
    import sys

    src = str(ROOT / "server" / "src")
    if src not in sys.path:
        sys.path.insert(0, src)
    from inku_server.saijiki import display_categories

    module = _load_generator()
    text = module._OUTPUT.read_text(encoding="utf-8")

    ja = display_categories("ja")
    en = display_categories("en")
    # Fifteen saijiki categories (じゅん joined them, then さばき with Saijiki
    # v2, then きめ and したじ with DDL 24) plus あいだ, which display_categories
    # appends (こうてい joined with DDL 32). 画面比 (DDL 26) is shown inside じ, not as a category of its own.
    assert len(ja) == 18, f"expected eighteen display categories, table has {len(ja)}"

    for cat_ja, cat_en in zip(ja, en):
        assert f'key = "{cat_ja["key"]}"' in text, f"category missing: {cat_ja['key']}"
        for word in cat_ja["words"]:
            assert f'"{word}"' in text, f"ja word missing: {word}"
        for word in cat_en["words"]:
            assert f'"{word}"' in text, f"en word missing: {word}"
