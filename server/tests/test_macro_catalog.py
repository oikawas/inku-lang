"""Server package discovery is supplied to the shared catalog decision."""
from inku_server import macro_catalog


def test_bundled_words_follow_enabled_setting(monkeypatch):
    manager = macro_catalog.PLUGIN_PACKAGE_MANAGER
    monkeypatch.setattr(manager, "packages", lambda: ())
    config = {"language": "en", "definitions": [], "macro_summaries": [],
              "prompt_limits": {"max_catalog_entries": 64}}
    monkeypatch.setattr(manager, "is_enabled", lambda _id: True)
    enabled = macro_catalog.resolve_new_work_macro_catalog(None, config)
    assert any(lock["qualified_name"] == "Nature.YoungLeaves" for lock in enabled["definition_locks"])
    monkeypatch.setattr(manager, "is_enabled", lambda _id: False)
    disabled = macro_catalog.resolve_new_work_macro_catalog(None, config)
    assert disabled["definitions"] == []
    assert disabled["definition_locks"] == []


def test_catalog_limit_is_applied_by_core(monkeypatch):
    manager = macro_catalog.PLUGIN_PACKAGE_MANAGER
    monkeypatch.setattr(manager, "packages", lambda: ())
    monkeypatch.setattr(manager, "is_enabled", lambda _id: True)
    config = {"language": "en", "definitions": [], "macro_summaries": [],
              "prompt_limits": {"max_catalog_entries": 1}}
    result = macro_catalog.resolve_new_work_macro_catalog(None, config)
    assert len(result["definitions"]) == 1
    assert len(result["definition_locks"]) == 1
