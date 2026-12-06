ALTER TABLE history ADD COLUMN kotei_requested TEXT;
INSERT INTO schema_migrations (identifier) VALUES ('swift-v18-kotei-requested');
PRAGMA user_version = 18;
