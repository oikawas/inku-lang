CREATE TABLE execution_checks (
    execution_id TEXT PRIMARY KEY NOT NULL REFERENCES execution_snapshots(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL CHECK (revision >= 0)
);
INSERT INTO execution_checks (execution_id, revision)
SELECT id, revision FROM execution_snapshots
WHERE rowid NOT IN (SELECT rowid FROM execution_snapshots ORDER BY rowid DESC LIMIT 100);
INSERT INTO schema_migrations(identifier) VALUES ('swift-v16-execution-checked-revision');
PRAGMA user_version = 16;
