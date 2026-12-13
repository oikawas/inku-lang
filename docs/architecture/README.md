# inku Architecture

This document set records the DDL design layers, the current implementation, and the boundaries across Web, Server, CLI, Android, Apple (macOS / iPadOS / iOS), external and local LLM providers, and persistence so every claim can be traced back to source. The baseline is public base commit `c2a788590ca7b1356c48240e47d76181ad2f136a` (2026-12-02), app `v2.15.453 / Build 1529`, Render Engine 104, DDL 31 / DDL engine 79, and Score `0.10.0`–`0.24.0`.

These documents describe the architecture after the 2026-09-14 switch to the shared Rust pipeline, aligned with the current core and all hosts. The central structure comprises an **11-crate shared Rust core** (7 host-independent crates plus 4 binding/host crates centered on the `inku-app-logic` facade for Python, JNI, and UniFFI), **three authoring entry paths** (the default "In words" route, structured "With a plan", and "From an image", alongside Direct DDL), two-step anchored color-catalog selection (`catalog_reading`) and automatic work titles (`work_title`), composition/laws/colors stages, Saijiki v4 (16 categories plus 11 relations), 10 primitives, 13 color catalogs, data-only plugins in `inku.plugin-package.v2` (including bundled `Nature.leaves` `2.1.0`), four SVG profiles (`display` / `editable` / `compat` / `live`) with canvas-ratio declarations and fitting, Skia screen display (including the separate macOS zoom process `inku-display-gpu`) and the optional 3D viewer, work packs (`.inkupack`), Sign in with ChatGPT and local LLMs (Ollama, MLX, and on-device Android LiteRT-LM), and the 2026-11-13 removal of AI autonomous refinement and juxtaposition across all apps.

## Core Architecture Overviews

- [Render core overview (HTML)](draw-core-overview.html)
- [Onpu core overview (HTML)](onpu-core-overview.html)

## Recommended Reading Order

1. `evidence-inventory.md` — IDs and primary evidence
2. `system-context.md` — System context and trust boundaries
3. `runtime-containers.md` — Runtime units and containers
4. `ddl-processing-pipeline.md` — DDL processing and the shared authoring state machine
5. `description-to-svg.md` — Decision paths from description to SVG (shared pipeline deep dive)
6. `server-components.md` — Server internals and the 11-crate shared Rust core
7. `client-boundaries.md` — Web ownership map and Web / CLI / Android / Apple boundaries
8. `data-history-lineage.md` — Databases, identity, and lineage
9. `operations-security.md` — Operations and security boundaries
10. `change-impact-map.md` — Change impact and verification gates
11. `known-differences.md` — Known differences and unverified items
12. `future-plan.md` — Ruled generation-architecture plan (completion and retirement record)
13. `technology-stack.md` — Appendix: languages, frameworks, runtime components, and build/test tools

## How to Read the Diagrams

- Solid arrows represent call paths, data flow, or generation verified in code.
- Dashed arrows represent specification relations, optional features, build-only artifacts, or explicit exclusions, labeled on the edge.
- Mermaid node IDs use stable ASCII identifiers, mapped to Evidence IDs in `evidence-inventory.md` in the table immediately following each diagram.
- The database is the canonical source of truth; exported work files and thumbnail caches are derived outputs.
- "Same Score" does not include the seed. The reproducibility contract is **the same Score with the same render seed**.

## Notation

In prose, `[verified]` means backed by source code, `[spec]` means specification only, `[inferred]` means reasoned static inference, and `[unverified]` means not directly checked in this pass. Where specification and implementation diverge, record both in `known-differences.md` rather than silently smoothing one over.

## Update Procedure

1. Check the public branch, commit, and worktree state.
2. Read `PROJECT_CONTEXT.md` and check the relevant root docs (`SPEC.md`, `README.md`, `SETUP.md`, `PLUGIN.md`).
3. Verify current values from entry points, routers, schemas, manifests (`Cargo.toml` / `pyproject.toml` / `package.json`), and tests.
4. Update the snapshot and Evidence IDs in `evidence-inventory.md` first.
5. Update each diagram, its evidence table, and both language versions together; move open discrepancies to `known-differences.md`.
6. Run `server/scripts/check_docs.py` and verify Mermaid syntax, relative paths, terminology, and absence of secrets or private identifiers.

Japanese `.ja.md` files are canonical and English `.md` counterparts share the same names, structure, facts, and Evidence IDs. English prose follows `docs/i18n/glossary.md` and `web/src/lib/i18n/GLOSSARY.md`.
