CREATE TABLE imported_performance_contexts (
    work_id TEXT NOT NULL PRIMARY KEY REFERENCES history(id) ON DELETE CASCADE,
    context BLOB NOT NULL
);

INSERT INTO schema_migrations(identifier) VALUES ('swift-v12-imported-performance-contexts');
PRAGMA user_version = 12;
