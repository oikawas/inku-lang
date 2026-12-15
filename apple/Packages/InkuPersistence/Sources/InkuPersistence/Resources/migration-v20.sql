CREATE TABLE saijiki_migration (
    work_id TEXT PRIMARY KEY NOT NULL REFERENCES history(id) ON DELETE CASCADE,
    detail TEXT NOT NULL CHECK (json_valid(detail)),
    placement TEXT CHECK (placement IS NULL OR json_valid(placement))
);
INSERT INTO schema_migrations (identifier) VALUES ('swift-v20-saijiki-v5');
PRAGMA user_version = 20;
