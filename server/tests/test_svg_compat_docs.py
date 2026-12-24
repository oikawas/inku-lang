from __future__ import annotations

from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]


def test_t327_user_facing_compat_copy_names_the_portable_subset_without_overclaiming():
    ja = (ROOT / "web/src/lib/i18n/ja.ts").read_text(encoding="utf-8")
    en = (ROOT / "web/src/lib/i18n/en.ts").read_text(encoding="utf-8")
    cli = (ROOT / "cli/src/inku_cli/cli.py").read_text(encoding="utf-8")
    cli_readme = (ROOT / "cli/README.md").read_text(encoding="utf-8")
    spec_ja = (ROOT / "SPEC.ja.md").read_text(encoding="utf-8")
    spec_en = (ROOT / "SPEC.md").read_text(encoding="utf-8")

    # The Web says it in plain words: no filters, flat shapes, and what is given up for that.
    assert "フィルターを使わない平らな図形だけにし、多くのソフトで開けるようにする。一部の表現は簡単になることがある。" in ja
    assert "as flat vector shapes without filters, so that most software can open it. Some effects may be simplified." in en
    assert "filter-free flat vector fallback" in cli
    assert "filter-free flat vector fallback" in " ".join(cli_readme.split())
    assert "定義済みportable subset" in spec_ja
    normalized_spec_en = " ".join(spec_en.split())
    assert "defined portable subset" in normalized_spec_en
    assert "filter-free flat vector fallback" in spec_ja
    assert "filter-free flat vector fallback" in normalized_spec_en
    for text in (ja, en, cli, cli_readme, spec_ja, spec_en):
        assert "all SVG editors" not in text
        assert "すべてのSVG editor" not in text
