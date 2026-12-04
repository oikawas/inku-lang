ALTER TABLE execution_snapshots ADD COLUMN checked_revision INTEGER;
UPDATE execution_snapshots SET checked_revision = revision
WHERE rowid NOT IN (SELECT rowid FROM execution_snapshots ORDER BY rowid DESC LIMIT 100);
CREATE INDEX index_execution_snapshots_unchecked ON execution_snapshots(id, revision) WHERE checked_revision IS NOT revision;
INSERT INTO schema_migrations(identifier) VALUES ('swift-v16-execution-checked-revision');
PRAGMA user_version = 16;
