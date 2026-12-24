# inku User and Operations Manual

This manual explains how to use and operate inku. It is intended for first-time creators and system administrators who deploy and maintain the application. Web UI instructions use v2.15.628 (Web Build 1720) as their baseline. A baseline is the version against which a page's operating instructions were last checked, and it can differ from page to page. The canonical product specification is `SPEC.ja.md` at the repository root.

## Audience

- Image creators: people who create SVG / PNG images from a few written words using the iPhone or Android app, Web UI, or CLI
- System administrators: people who install inku on a server and manage the API, Web UI, database, logs, backups, users, and AI provider connections

## Documents

For a step-by-step guide from installation to the first work, refining and the share card, see the [Help](https://oikawas.github.io/inku-lang/help/) (Web).

1. [Creating Images](./image-creation.md)
   * [DDL Syntax and Vocabulary Reference](./ddl-reference.md) — Grammar principles, introductory examples, grammar and Saijiki reference, and 50 complex examples
2. [Using the iPhone App](./iphone-app.md)
3. [Using the Android App](./android-app.md)
4. [inku-cli Reference](./cli-reference.md)
   * [AI Autonomous Operation & Testing Reference](./cli-reference-for-ai.md)
5. [Application Installation](./application-install.md)
6. [Server Configuration](./server-configuration.md)
7. [Revision History](./revision-history.md)

For everyday creative work, start with Creating Images. It covers drawing from descriptions and instructions, Lineage and the Library, resuming batches, layer animation, and text-size settings. For provider connections and user permissions, see Server Configuration.

## Database backups and cleanup

Administrators can choose whether verified manual and scheduled backups are followed by cleanup of documents not linked to a work. Cleanup is enabled by default, with a seven-day grace period after the last update; the period can be set from 1 to 365 days. Documents needed by works, children, or running executions remain. The safety backup taken before a restore does not run cleanup.

In the macOS, iPhone, and iPad apps, DB backup settings also offer cleanup of unsaved executions after a verified backup. It is enabled by default with a seven-day grace period, adjustable from 1 to 365 days. Saved works and active executions remain, and the safety backup before restore does not run cleanup.

When this option is enabled, result and drawing log files older than the same grace period are also deleted after backup. Log files are not included in the DB backup.

## App result logs

Enabling result logging saves files for committed works and drawing progress. Permanently deleting a work removes its result log and, if no other work from that execution remains, its drawing log. When cleanup after a DB backup is enabled, logs older than the grace period are also deleted.

## Templates

- [Environment variable template](./templates/inku-api.env.example)
- [FastAPI systemd service example](./templates/systemd/inku-api.service)
- [SvelteKit / Vite systemd service example](./templates/systemd/inku-server.service)

The templates are generic examples. Keep real hostnames, user names, paths, and secrets in server-side configuration files, not in Git-tracked documentation.

The Japanese and English manuals preserve the same feature boundaries and chapter structure. The Japanese manual is updated first, then the same intent is reflected here.
