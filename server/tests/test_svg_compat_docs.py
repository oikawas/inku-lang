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

    ja_compat = next(line for line in ja.splitlines() if "svgExportCompatFeature:" in line)
    en_compat = next(line for line in en.splitlines() if "svgExportCompatFeature:" in line)
    assert "Scoreから再生成" in ja_compat
    assert "フィルターを使わない平らな図形" in ja_compat
    assert "多くのソフト" in ja_compat and "簡単になることがある" in ja_compat
    assert "Regenerated from Score" in en_compat
    assert "flat vector shapes without filters" in en_compat
    assert "most software" in en_compat and "may be simplified" in en_compat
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
