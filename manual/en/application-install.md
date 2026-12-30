# Application Installation

This guide describes a standard new installation or upgrade on Linux. It provides both the existing systemd development setup and a Compose setup using the production SvelteKit adapter. Put a TLS reverse proxy in front of any public internet deployment. The Web UI instructions in §§10 and 12 use v2.15.329 (Web Build 1405) as their baseline.

## 1. Components

| Component | Role | Default port |
|---|---|---|
| `inku-api` | FastAPI authentication, LLM pipeline, history and lineage DB, Renderer, and settings API | 8100 |
| `inku-server` | SvelteKit/Vite Web UI; proxies `/api` to the backend | 5173 |
| `inku-cli` | Optional client using the same HTTP API | - |

Main directories:

```text
inku-lang/
  server/   FastAPI backend
  web/      SvelteKit frontend
  cli/      HTTP API client
  shared/   analysis code shared by server and CLI
  manual/   user and operations manuals
```

## 2. Requirements

- Linux with systemd
- Python 3.12 or newer (both `server` and `cli` declare `requires-python = ">=3.12"`)
- uv
- Node.js and npm
- Git or a deployment mechanism such as rsync
- For source/systemd installations, an `inku-render-python` wheel built from the same checkout's core. The Linux build environment needs Rust (the pinned version in `core/rust-toolchain.toml`), a C linker, and maturin 1.13.3
- PNG output uses the shared `inku_render` core wheel; rebuild and install it when updating core.
- Optional: reverse proxy and a TLS certificate

```sh
python3 --version
uv --version
node --version
npm --version
```

## 3. Service User and Persistent Storage

```sh
sudo useradd --system --create-home --home-dir /var/lib/inku --shell /usr/sbin/nologin inku
sudo mkdir -p /opt/inku /var/lib/inku /var/lib/inku/outputs /var/log/inku /etc/inku
sudo chown -R inku:inku /opt/inku /var/lib/inku /var/log/inku
sudo chmod 0750 /opt/inku /var/lib/inku /var/log/inku
```

Do not recreate the account if an `inku` service user already exists.

## 4. Place the Code

Git example:

```sh
cd /opt/inku
sudo -u inku git clone <repository-url> inku-lang
cd /opt/inku/inku-lang
```

For rsync deployment, keep `/opt/inku/inku-lang/` as the final root and exclude `.venv`, `node_modules`, and build caches. Do not confuse the production file-transfer method with Git history management.

## 5. Prepare the Backend

Sync dependencies from the lockfile.

```sh
cd /opt/inku/inku-lang/server
sudo -u inku env UV_CACHE_DIR=/tmp/inku-uv-cache uv sync --locked
```

**Dependency sync alone does not install the required `inku_render` binding.** Build and install a native wheel from the same checkout for the server's OS, CPU, and Python. On a Linux build host with the required tools, use `core/` as the working directory so the pinned toolchain is selected.

```sh
cd /opt/inku/inku-lang/core
sudo -u inku env UV_CACHE_DIR=/tmp/inku-uv-cache uvx --from maturin==1.13.3 maturin build \
  --manifest-path crates/inku-render-python/Cargo.toml --release --locked \
  --interpreter ../server/.venv/bin/python --out ../native-wheels
cd /opt/inku/inku-lang/server
sudo -u inku uv pip install --python .venv/bin/python --no-deps --force-reinstall ../native-wheels/inku_render_python-*.whl
sudo -u inku .venv/bin/python -c 'import inku_render; from inku_server.pipeline_candidate import PipelineBinding; print(inku_render.render_engine_version()); PipelineBinding()'
```

Keep only the wheel for this target environment in `native-wheels`. If using a prebuilt wheel, check its source and target environment and still perform the install/import checks. Rebuild and reinstall when core changes. To preserve this wheel outside the lockfile, use `uv sync --locked --inexact` for later syncs and `uv run --no-sync` for startup and checks in the prepared environment. The Compose API image builds and installs the wheel from the same core in its Dockerfile, so this manual install is not needed there.

The current backend runs SQLite schema migrations and existing-data backfills during initialization. Always back up the DB before an upgrade.

## 6. Prepare the Frontend

```sh
cd /opt/inku/inku-lang/web
sudo -u inku npm ci
sudo -u inku npm run check
sudo -u inku npm run build
```

The reference systemd template starts the Vite development server. `npm run build` validates the production build; it is not the runtime command used by that template.

## 7. Configure Environment Variables

```sh
sudo cp /opt/inku/inku-lang/manual/en/templates/inku-api.env.example /etc/inku/inku-api.env
sudo chown root:inku /etc/inku/inku-api.env
sudo chmod 0640 /etc/inku/inku-api.env
sudo editor /etc/inku/inku-api.env
```

Review at least:

```sh
INKU_SERVER_HOST=127.0.0.1
INKU_SERVER_PORT=8100
INKU_DB_URL=sqlite:////var/lib/inku/inku.db
INKU_SECRET_KEY_FILE=/var/lib/inku/secret.key
INKU_BOOTSTRAP_ADMIN_PASSWORD=change-this-password
```

Set at least one provider key or configure a provider from the admin UI after first sign-in.

```sh
OPENAI_API_KEY=
ANTHROPIC_API_KEY=
GEMINI_API_KEY=
NVIDIA_API_KEY=
```

`INKU_BOOTSTRAP_ADMIN_PASSWORD` must be at least eight characters. A bootstrap admin is created only when the DB has no users. Remove the password from the environment after initial creation or move it to a secret manager; a blank value counts as unset, so deleting the line and blanking it are equivalent.

**In single-user mode (`INKU_SINGLE_USER=1`, the default of the source-build `compose.yaml`; the released-image `deploy/compose.yaml` defaults to `0` and requires sign-in, but `.env` can set `1` while recovering local sign-in) this first setting is not needed.** The server creates one account and signs it in by itself.

**If you turn single-user mode off, this first setting cannot be skipped.** inku has no self-service registration, and only an authenticated member of the `admins` or `leaders` group can create accounts. A server started against an empty DB without a bootstrap admin offers no way to sign in. If it was missed, set the password and restart: the account is created then, and because creation is attempted only while the DB has no users, existing accounts are unaffected.

## 8. Verify with Manual Startup

Backend:

```sh
cd /opt/inku/inku-lang/server
sudo -u inku env UV_CACHE_DIR=/tmp/inku-uv-cache uv run --no-sync inku-server
```

From another terminal:

```sh
curl -sS -i --max-time 5 http://127.0.0.1:8100/health
```

Frontend:

```sh
cd /opt/inku/inku-lang/web
sudo -u inku npm run dev -- --host 0.0.0.0 --port 5173
```

When serving through an HTTPS reverse proxy on the same host, use `--host 127.0.0.1`. See [Server Configuration §11](server-configuration.md#11-reverse-proxy-and-cookies).

```sh
curl -sS -I --max-time 5 http://127.0.0.1:5173/
```

Stop both manual processes after verification.

## 9. Register systemd Services

```sh
sudo cp /opt/inku/inku-lang/manual/en/templates/systemd/inku-api.service /etc/systemd/system/inku-api.service
sudo cp /opt/inku/inku-lang/manual/en/templates/systemd/inku-server.service /etc/systemd/system/inku-server.service
sudo systemctl daemon-reload
sudo systemctl enable --now inku-api.service
sudo systemctl enable --now inku-server.service
```

Adapt `User`, `Group`, `WorkingDirectory`, `ExecStart`, and `EnvironmentFile`. The API template uses `uv run --no-sync` to start the environment prepared in §5. Confirm absolute paths for `uv` and `npm`.

```sh
command -v uv
command -v npm
systemctl status inku-api.service --no-pager
systemctl status inku-server.service --no-pager
```

## 10. First Sign-In

1. Open `http://<server>:5173/`.
2. Sign in as the bootstrap admin.
3. Open `Models` under `Connections and administration` in Settings and check provider connections, API keys, and models visible to members.
4. Create users and groups in `Users`.
5. Choose the drawing model for both stages in `LLM` on the separate `Model selection` screen.
6. Paint short Japanese and English descriptions and verify automatic language detection, history saving, and SVG/PNG export.

Normal generation has no manual instruction-language selector. It detects the input language and falls back to the UI language only when the text has no language signal.

## 11. Prepare the CLI

```sh
cd /opt/inku/inku-lang/cli
sudo -u inku env UV_CACHE_DIR=/tmp/inku-uv-cache uv sync --locked
sudo -u inku env UV_CACHE_DIR=/tmp/inku-uv-cache uv run inku-cli login --base-url http://127.0.0.1:8100 -u admin
sudo -u inku env UV_CACHE_DIR=/tmp/inku-uv-cache uv run inku-cli me --base-url http://127.0.0.1:8100
```

## 12. Acceptance Checks

```sh
curl -sS -i --max-time 5 http://127.0.0.1:8100/health
curl -sS -I --max-time 5 http://127.0.0.1:5173/
```

Check in the Web UI:

- Sign-in and sign-out
- Painting from Japanese and English descriptions
- Painting `With a plan` with Sketch from life lit, and a sketch adding place and light alongside the description
- Color catalog, model, canvas, and Lift the stroke limit selection
- Refinement and model comparison
- Provenance Details, Prompts, and JSON
- Timeline and By lineage history modes; search by part of a work title, by a whole render hash, its prefix or last four characters, and by a whole work UUID, its prefix or its suffix
- Choose a save location in `Export`, then export SVG, PNG, contact sheets, and animation. The location remains only in the browser that chose it; without one, exports use the browser default download location.
- As an administrator, switch Settings between `Standard` and `Detailed`, then open and save `Limits` and `Other (server)` in Detailed mode
- Review backup status in `DB settings` and retention settings in `Log retention`
- Change text size in `Display` and confirm that it takes effect immediately

## 13. Upgrade Procedure

1. Schedule a maintenance window and back up the DB and encryption key.
2. Deploy the new code.
3. Verify backend and frontend.

```sh
cd /opt/inku/inku-lang/server
sudo -u inku env UV_CACHE_DIR=/tmp/inku-uv-cache uv sync --locked --inexact
```

Rebuild and reinstall the native wheel from the updated source as in §5, then check its import and pipeline entry point. Run only checks relevant to the changed behavior, using `uv run --no-sync pytest <selected-nodeid>` and `uv run --no-sync ruff check <changed-Python-path>`. A running process alone does not prove that the wheel matches the source.

```sh
cd /opt/inku/inku-lang/web
sudo -u inku npm ci
sudo -u inku npm run check
sudo -u inku npm run build
```

4. Restart every changed service.

```sh
sudo systemctl restart inku-api.service
sudo systemctl restart inku-server.service
```

5. Check health, logs, and the real UI. Do not leave old and new backend versions running together after a migration failure.

## 14. Rollback

Before rollback, confirm whether the upgraded DB remains compatible with the old code. Never point old code at a migrated DB without review.

1. Stop services.
2. Restore the previous code and pre-upgrade DB backup.
3. Restore the same `INKU_SECRET_KEY_FILE`.
4. Sync dependencies with `uv sync --locked --inexact`, reinstall and check the native wheel matching the restored source as in §5, then start the services.
5. Check health and history replay.

## 15. Uninstall

```sh
sudo systemctl disable --now inku-server.service
sudo systemctl disable --now inku-api.service
```

Typical removal targets:

```text
/etc/systemd/system/inku-api.service
/etc/systemd/system/inku-server.service
/etc/inku/inku-api.env
/opt/inku/inku-lang
/var/lib/inku
/var/log/inku
```

Deleting the DB, encryption key, or artifacts can make recovery impossible. Confirm retention and backups before removal.

## 16. Container Deployment

The existing uv, npm, and systemd development and operating procedures remain supported. Container deployment is an additional path driven by the root compose.yaml.

The released-image `deploy/compose.yaml` publishes the API on `127.0.0.1:8100` by default; setting `INKU_API_PORT` (as `[IP:]port`) changes that address. Other devices can use the Web service's `/api/`. To serve HTTPS, layer `deploy/compose.https.yaml` on `deploy/compose.yaml`; the bundled Caddy proxy then provides HTTPS. See the [deployment guide](../../deploy/README.md#serving-over-https--https-で公開する) for the steps.

    export INKU_ORIGIN=http://localhost:5173
    export INKU_BOOTSTRAP_ADMIN_PASSWORD='replace-with-a-long-secret'
    docker compose build
    docker compose up -d
    docker compose ps

`INKU_BOOTSTRAP_ADMIN_PASSWORD` is needed only when single-user mode is off. **Compose does not check this value** — it is unnecessary while single-user mode is on, and Compose interpolation cannot express that condition. So if you set `INKU_SINGLE_USER=0`, set this value yourself: on a server booted from an empty data volume that administrator is the only way in.

The Web service publishes port 5173. Its Node server proxies same-origin /api requests to the internal FastAPI container. SQLite, backups, and artifacts persist in the inku-data volume. The API container runs as a non-root user.

Do not leave bootstrap credentials or provider keys in shell history. In production, supply them through Compose secrets or a permission-restricted environment file. At a TLS endpoint, set `INKU_ORIGIN` to the public HTTPS URL and `INKU_SESSION_COOKIE_SECURE` to `1`. See [Server Configuration §11](server-configuration.md#11-reverse-proxy-and-cookies).

Use docker compose down to stop services and docker compose up -d --build to rebuild while retaining data. Never run docker compose down -v without a verified backup because it destroys the data volume.
