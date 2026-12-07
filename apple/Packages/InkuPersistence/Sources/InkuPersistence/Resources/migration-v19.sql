ALTER TABLE history ADD COLUMN render_platform TEXT;
ALTER TABLE history ADD COLUMN render_build_number TEXT;
INSERT INTO schema_migrations (identifier) VALUES ('swift-v19-render-platform-build');
PRAGMA user_version = 19;
