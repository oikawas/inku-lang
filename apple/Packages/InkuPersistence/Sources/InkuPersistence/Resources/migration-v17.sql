ALTER TABLE history ADD COLUMN title TEXT;
INSERT INTO schema_migrations (identifier) VALUES ('swift-v17-work-title');
PRAGMA user_version = 17;
