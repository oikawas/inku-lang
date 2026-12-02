CREATE TABLE saved_context_bodies (
    sha256 TEXT NOT NULL PRIMARY KEY,
    text TEXT NOT NULL
);
CREATE TABLE saved_context_body_refs (
    id INTEGER PRIMARY KEY,
    execution_id TEXT,
    effect_id TEXT,
    work_id TEXT REFERENCES history(id) ON DELETE CASCADE,
    sha256 TEXT NOT NULL REFERENCES saved_context_bodies(sha256) ON DELETE RESTRICT,
    FOREIGN KEY (execution_id, effect_id) REFERENCES effect_acknowledgements(execution_id, effect_id) ON DELETE CASCADE,
    CHECK ((execution_id IS NOT NULL AND effect_id IS NOT NULL AND work_id IS NULL)
        OR (execution_id IS NULL AND effect_id IS NULL AND work_id IS NOT NULL))
);
CREATE UNIQUE INDEX saved_context_refs_ack ON saved_context_body_refs(execution_id, effect_id, sha256) WHERE execution_id IS NOT NULL;
CREATE UNIQUE INDEX saved_context_refs_work ON saved_context_body_refs(work_id, sha256) WHERE work_id IS NOT NULL;
INSERT INTO schema_migrations(identifier) VALUES ('swift-v14-saved-context-bodies');
PRAGMA user_version = 14;
