# inku Setup Guide

This guide walks you through installing `inku` and getting to your first drawing. It covers the macOS app, cross-platform API key and model setup, Docker deployments, and running the server, web UI, and CLI from source.

> The canonical source is [`SETUP.ja.md`](SETUP.ja.md) in Japanese.

## 1. Choose How to Run inku

Pick the route that fits your environment:

A step-by-step guide to the screens is in the [Help](https://oikawas.github.io/inku-lang/help/) (Web: from installing with Docker Desktop to the first work, refining and the share card).

| Route | Best for | Requirements | Where to go |
|---|---|---|---|
| **macOS app** | Fastest way to start on a Mac (no server) | macOS 15 or later | [Installing the macOS App](#installing-the-macos-app) |
| **Docker (released images)** | Multi-user or always-on server on Linux / Mac / Windows | Docker Engine / Compose v2 | [Running in Containers (Docker)](#running-in-containers-docker) / [`deploy/README.md`](deploy/README.md) |
| **Docker Desktop (published images)** | Single-user web UI on your own PC, without the source | Docker Desktop | [Start with the published images](docs/guide/docker-desktop.md#start-with-the-published-images) / [Help](https://oikawas.github.io/inku-lang/help/) |
| **Docker (build from source)** | Single-user web UI or Sign in with ChatGPT on your own PC | Docker Desktop / Git | [Running in Containers (Docker)](#running-in-containers-docker) / [Start with Docker Desktop](docs/guide/docker-desktop.md) |
| **Android app** | Standalone use on an Android device (with camera input) | Android 15 or later (arm64) | [Installing the APK](docs/guide/android-apk.md) |
| **From source** | Development, customization, and direct CLI use | Python 3.12+ / `uv` / Rust / Node.js | [Running from Source](#running-from-source-development-and-self-hosting) |

Whichever route you choose, drawing from prose or images requires an LLM connection (an API key, Sign in with ChatGPT, or a local LLM). After installing, continue to [API Keys and Model Setup](#api-keys-and-model-setup-all-platforms).

---

## Installing the macOS App

The macOS app bundles the shared Rust core as a standalone desktop application. No inku server or Python runtime is needed, and all works and settings stay on your Mac (there is no camera feature).

- **OS requirement**: macOS 15 or later
- **Architecture**: Universal binary (Apple Silicon `arm64` and Intel `x86_64`)
- **Signing and notarization**: Developer ID signed (Hardened Runtime) and Apple notarized
- **Note**: Real-hardware testing on Intel Macs and macOS 15 machines has not been completed.

### Install and First Launch

1. On [GitHub Releases](https://github.com/oikawas/inku-lang/releases), open the latest macOS release (its tag starts with `macos-v`) and download `Inku-macOS-<version>.dmg` and `SHA256SUMS` into the same folder.
2. Verify the checksum in Terminal, in that folder. `SHA256SUMS` also lists the third-party notices file; `--ignore-missing` skips the files you did not download. It prints `Inku-macOS-<version>.dmg: OK`.

```sh
shasum -a 256 --ignore-missing -c SHA256SUMS
```

3. Open the `.dmg` and drag `Inku.app` into your `Applications` folder.
4. Launch `Inku.app`.

On first launch, the description box contains a sample sentence (`山の向こうに月が昇る`). To draw from prose, click "Open connection settings" above the generate button (or open Settings → "Model settings") and configure an API key, Sign in with ChatGPT, or a local LLM as described in the next section. Even without any model configured, you can test deterministic drawing (DDL → SVG) by opening a DDL file (`⌘O`) or entering DDL directly.

### Data Storage, Updates, and Uninstall

- **Works and settings**: Stored under `~/Library/Application Support/app.inku.macos/` (`inku.sqlite` for works, lineage, execution records, and rate-limit budgets; `thumbs.sqlite`; `providers.json`; `interface.json`; demo settings; batch records; `personal-chatgpt/` when Sign in with ChatGPT is used; and `drawing-logs/` when enabled).
- **Credentials**: API keys are stored in the macOS login Keychain (service `app.inku.provider-credentials`) and never written to plain-text files. The encryption key for the Sign in with ChatGPT vault is kept in a separate Keychain item (service `app.inku.chatgpt-plan.vault-key`).
- **Updates**: There is no auto-updater. Quit Inku and replace `Inku.app` in `Applications` with the newer `.dmg` copy. Your works and settings are preserved.
- **Uninstall**: Remove `Inku.app`, the `~/Library/Application Support/app.inku.macos/` folder, and the Keychain entries above.

### Building from Source (Developers)

For building the macOS, iPadOS, and iOS apps from source (XcodeGen, Rust targets, signed `.dmg` packaging, and `--install`), see [`apple/README.md`](apple/README.md).

---

## API Keys and Model Setup (All Platforms)

No cloud LLM is bundled with inku. Configure at least one provider (OpenAI, Anthropic / Claude, Google Gemini, Sign in with ChatGPT, or a local LLM). You can register several providers and switch models per work.

### 1. Choosing a Service and Obtaining Credentials

| Service | Authentication | How to prepare | Notes |
|---|---|---|---|
| **OpenAI API** | API key (`OPENAI_API_KEY`) | Sign in to [OpenAI Platform](https://platform.openai.com/), set up billing and spend limits, and create a key under API Keys. | Pay-as-you-go billing. Separate from a ChatGPT subscription allowance. |
| **Sign in with ChatGPT** | Personal OAuth (no API key) | Requires an eligible ChatGPT subscription. **Never paste OAuth tokens into an API key field.** Always authorize through each app's dedicated "Sign in with ChatGPT" screen (or helper CLI). | Uses your own ChatGPT plan allowance. Available models and eligibility are confirmed in your account's model list after authorization. See [Sign in with ChatGPT](docs/guide/chatgpt-plan.md). |
| **Anthropic (Claude) API** | API key (`ANTHROPIC_API_KEY`) | Sign in to [Anthropic Console](https://console.anthropic.com/), set up billing, and create a key under API Keys. | Pay-as-you-go billing. Separate from a Claude.ai subscription. |
| **Google Gemini API** | API key (`GEMINI_API_KEY`) | Create an API key in [Google AI Studio](https://aistudio.google.com/) (manage quotas or paid billing in Google Cloud). | Some models offer a free tier with tighter rate limits. The built-in Gemini connection includes starter rate limits (30 RPM / 16,000 TPM / 14,400 RPD). |
| **Local LLM** | No API key (Ollama / MLX / LiteRT-LM) | Install Ollama or another local runtime on your machine and pull a model (see "Using Local LLMs" below). | No API charges; speed and quality depend on your hardware and model. |

> **Note**: `Ollama Cloud` (`OLLAMA_CLOUD_API_KEY`) is also included as a standard connection. `NVIDIA NIM` (`NVIDIA_API_KEY`) is marked `developer_only`, so it is hidden in normal use and appears only when `INKU_DEVELOPER_MODE=1`.

### 2. Applying Credentials in Each App

Across all platforms, the workflow is the same: **save credentials → fetch the model list and publish the models you want to use → select a model on the creation screen**.

#### macOS App

1. **For API keys**:
   - Open Settings (`⌘,`) → "Model settings" and choose a provider card (OpenAI API Platform, Claude API, Gemini API, Ollama, etc.).
   - Open "Connection settings", paste your API key, and click "Save" (stored in Keychain and never shown again; to replace it, click "Remove…" first and save a new key).
   - Open "Select models" → "Fetch model list", check the models you want to use, and click "Save".
2. **For Sign in with ChatGPT**:
   - Open Settings → "Sign in with ChatGPT", explicitly enable and consent, and complete OAuth in your default browser (disabled by default).
   - Open Settings → "Model settings" → "Sign in with ChatGPT" → "Select models" → "Refresh models" to select and save models.
3. Choose the drawing model under "Next generation settings" on the creation screen.

#### Web UI / Server (Docker or From Source)

You can configure keys either through the **admin UI (recommended)** or through **environment variables (`.env` / `export`)**. When both exist for the same provider, **the value saved in the DB via the UI takes precedence over the environment variable**.

1. **Register in the admin UI (encrypted in DB)**:
   - Sign in as an administrator (or open the UI directly in single-user mode) and go to Settings → "Models".
   - Select a provider, enter the API key, and save (stored encrypted in the DB and never displayed again).
   - Open "Select models" → "Fetch model list", publish the models you want, and select them under `LLM` / `Vision` on the creation screen.
2. **Supply via environment variables**:
   - Use `export` in your shell when running from source, or `.env` with Docker Compose.
   - **Container note**: Both `compose.yaml` and `deploy/compose.yaml` pass `OPENAI_API_KEY`, `ANTHROPIC_API_KEY` (and developer-only `NVIDIA_API_KEY`) into the API container, **but do not forward `GEMINI_API_KEY` or `OLLAMA_CLOUD_API_KEY` by default**. When using Gemini in Docker, register the key in the Web admin UI (or add the variable to your compose file).
3. **Use Sign in with ChatGPT**:
   - Disabled by default. Enable `INKU_CHATGPT_PLAN_ENABLED=1` (plus `INKU_CHATGPT_SELF_HOSTED=1` for containers or separate hosts) and follow [Sign in with ChatGPT](docs/guide/chatgpt-plan.md) or [Start with Docker Desktop](docs/guide/docker-desktop.md). On Docker Desktop, pressing "Sign in to ChatGPT" in the Web's settings is all it takes. After connecting, publish your models under Settings → "Models" → "Sign in with ChatGPT".

#### Android App

- Open Settings → "Model settings" to enter and save API keys (encrypted with Android Keystore).
- For Sign in with ChatGPT, open Settings → "Sign in with ChatGPT", complete OAuth in Chrome, then fetch and publish models in Settings → "Model settings".
- For on-device models (LiteRT-LM / Gemma), accept the model license and download the model onto the device (on-device models run in "With a plan" mode without composition). See [Installing the APK](docs/guide/android-apk.md).

#### CLI (`inku-cli`)

- The CLI does not hold its own API keys; it uses the models configured and published on the target server.
- Set default models with `inku-cli models`, or override for a single run with `--stage1-model openai:<model>` or `--stage1-model chatgpt:<slug>` (`provider:model` syntax).

### 3. Using Local LLMs (Ollama, MLX, LiteRT-LM)

inku connects to [Ollama](https://ollama.com) through its local OpenAI-compatible endpoint. In addition, both Web UI / Server and the macOS app support adding a custom **MLX (`mlx-vlm`)** connection, and the Android app includes on-device **LiteRT-LM**.

> **Local LLM scope and measurements**: Installing, running, pulling models, and configuring endpoints for local LLMs are managed separately by the user. **The ten Ollama model measurements in the repository were taken on 2026-07-29 (Build 764) on the former Stage 1 / Stage 2 pipeline.** They have not been re-measured on the current "In words" / "With a plan" pipeline. The verified Ollama catalog contains no Vision model (the bundled `local-mlx` catalog includes Vision-capable entries).

#### Basic Ollama Setup (Server / Docker / macOS)

1. **Widen the context length**: Overflowing prompts are silently truncated by Ollama, leaving most instructions unread (the older Stage 2 prompt already ran 12,000–14,600 tokens). Start Ollama with a large context window:

```sh
export OLLAMA_CONTEXT_LENGTH=16384
```

2. **Pull a model**: Specify the quantization in the tag so upstream updates do not silently swap weights. The example below is from the older measurement, not a recommendation for the current pipeline:

```sh
ollama pull qwen3.5:4b-q4_K_M
```

3. **Point inku at Ollama**:
   - On the same machine (source server or macOS app), the default `http://localhost:11434/v1` works with no API key.
   - **From inside a Docker container**, `localhost` points to the container itself. `deploy/compose.yaml` already resolves `host.docker.internal`, so add this line to `.env` (for the root `compose.yaml`, also add `OLLAMA_BASE_URL` and `extra_hosts` to the compose file):

```sh
OLLAMA_BASE_URL=http://host.docker.internal:11434/v1
```

4. **Publish and select the model**:
   - In the Web admin UI ("Models") or macOS "Model settings", fetch Ollama's model list and publish the model you pulled.
   - Select that model under `LLM` on the creation screen (choose `Vision` separately if using image input).
   - CPU-only execution works, though a GPU greatly reduces wait times.

### 4. Estimated API Cost per Drawing and Precautions

Generating one picture invokes the LLM **multiple times** depending on your mode and options.

#### LLM Calls per Drawing (Normal Run, Without Retries)

| Mode / Action | Calls | Breakdown |
|---|---|---|
| **In words** (default: sketch on, composition on, Vision-capable model) | **5 calls** | read (sketch) → composition & laws → write DDL → visual review & revise once → color choice (minimal config without sketch/composition/Vision: **1 call**) |
| **With a plan** (structured mode) | **4–5 calls** | (optional sketch +1) → fill plan → read composition → laws → color choice (+1 if approving a hole completion) |
| **From an image** (Vision) | **1–2 calls** | write DDL from image → visual review & revise |
| Optional extra (auto color catalog) | **+1–2 calls** | Usually +2 for prose (color reading → catalog choice; +1 if seed-selected with no color cues), +1 for images |
| Optional extra (auto work title) | **+1 call** | Automatic work title generation (off by default, prose only) |
| **Manual DDL edits, catalog switches, layout redraws, replays** | **0 calls (free)** | Compilation and rendering run deterministically in the local Rust core |

#### Approximate Cost per Drawing (Reference Estimates, 2026-12-02)

The figures below are **per-drawing cost estimates** calculated from measured token usage on 2026-12-02 across two descriptions (narrative and geometric, one run each) under the default full options (**In words, Sketch from life on, composition on, auto color catalog, no retries**) using each provider's published standard short-context rates (these are estimates from official pricing, not billed amounts).

| Model Tier | Representative Models | Reference Estimate per Drawing (USD) |
|---|---|---|
| **Lightweight / fast** | `Luna 6` ($0.0102), `Haiku 5.5` ($0.0153) | approx. **$0.01 – $0.02** |
| **Standard / mid-tier** | `Terra 6.1` ($0.0418), `Hydrogen 4` ($0.0684–$0.1004), `Sol 6.2` ($0.1531), `Carbon 4` ($0.1225–$0.2215), `Neon 4` ($0.2295–$0.2858), `Sonnet 5.5` ($0.2783) | approx. **$0.04 – $0.29** |
| **Flagship / top-tier** | `Opus 5.5` ($0.4750), `Astra 6.2` ($0.5224), `Fable 5.2` ($1.1205) | approx. **$0.48 – $1.12** |
| **Free-tier model (Gemini API)** | `Gemma 4 31B` | **$0.0000** (subject to free-tier terms and limits) |
| **Sign in with ChatGPT** | Plan-offered models | **No per-token API charge** (uses ChatGPT plan allowance) |
| **Local LLM** | Ollama / MLX / LiteRT-LM | **No API charge** (local hardware and power only) |

<details>
<summary>Per-model reference estimates per drawing (2026-12-02 survey, 12 models)</summary>

| Provider | Model | Official Rate (input / output / cached, USD / 1M tokens) | Estimate per Drawing (USD) |
|---|---|---|---:|
| OpenAI API | `Luna 6` | 0.1 / 0.5 / 0.01 | $0.0102 |
| OpenAI API | `Terra 6.1` | 1 / 5 / 0.05 | $0.0418 |
| OpenAI API | `Sol 6.2` | 2 / 10 / 0.1 | $0.1531 |
| OpenAI API | `Astra 6.2` | 8 / 40 / 0.4 | $0.5224 |
| Anthropic | `Haiku 5.5` | 0.1 / 0.5 / 0.01 | $0.0153 |
| Anthropic | `Sonnet 5.5` | 2 / 10 / 0.1 | $0.2783 |
| Anthropic | `Opus 5.5` | 4 / 20 / 0.2 | $0.4750 |
| Anthropic | `Fable 5.2` | 8 / 40 / 0.2 | $1.1205 |
| Google Gemini | `Gemma 4 31B` | 0 / 0 / 0 | $0.0000 |
| Google Gemini | `Hydrogen 4` | 1.5 / 7.5 / 0.075 | $0.0684–$0.1004 |
| Google Gemini | `Carbon 4` | 4 / 20 / 0.2 | $0.1225–$0.2215 |
| Google Gemini | `Neon 4` | 3 / 15 / 0.15 | $0.2295–$0.2858 |

Pricing sources: [OpenAI Pricing](https://developers.openai.com/api/docs/pricing?latest-pricing-expanded=true&site_locale=en) / [Anthropic Pricing](https://platform.claude.com/docs/en/about-claude/pricing) / [Google Gemini Pricing](https://aistudio.google.com/docs/pricing) (standard short-context rates as of 2026-12-02).

</details>

> **Important Cost Precautions**
> - Figures above are reference estimates from official pricing, **not billed amounts**. Always check each provider's current official pricing page for up-to-date rates.
> - Ranges for Gemini models represent bounds across stages where cached-input counts were not recorded (all-cached vs. all-regular input). Requests for which the API did not report token counts are excluded from these estimates. Claude cache-write charges and Gemma free-tier conditions are also excluded.
> - Actual costs can be higher when retries occur (up to 4 attempts per stage by default), when using high-reasoning models, or when enabling automatic titles or long descriptions.
> - **Before running a batch or demo loop, draw a single test work first** to check spend and latency (for example, 50 drawings on a flagship or top-tier model can reach **$25–$55**).
> - To prevent unexpected bills, **configure monthly spend limits in each provider's billing console** and set **rate limits (RPM / TPM / RPD)** inside inku's model settings.
> - Once you have a first draft, editing DDL by hand, switching color catalogs, or redrawing placement incurs **zero additional API cost**.

---

## Running in Containers (Docker)

Requires Docker Engine and Docker Compose v2. There are two container routes. **[`deploy/README.md`](deploy/README.md) is the authoritative guide** for production deployment, persistence, version pinning, HTTPS, and logs.

### Pull the Released Images (No Build, Multi-User)

Releases are published on GHCR (`ghcr.io/oikawas/inku-api` and `ghcr.io/oikawas/inku-web`, `amd64` and `arm64`). No build or source tarball is required.

```sh
mkdir inku && cd inku
curl -O https://raw.githubusercontent.com/oikawas/inku-lang/main/deploy/compose.yaml
curl -o .env https://raw.githubusercontent.com/oikawas/inku-lang/main/deploy/.env.example
$EDITOR .env   # Fill in INKU_BOOTSTRAP_ADMIN_PASSWORD (8+ chars) and your LLM API key
docker compose up -d
```

- **`INKU_BOOTSTRAP_ADMIN_PASSWORD` is required by `deploy/compose.yaml`.** Because it runs in multi-user mode (`INKU_SINGLE_USER=0`) with no self-service registration, it refuses to start when blank.
- The web UI answers on `http://localhost:5173`, and the API binds to `http://127.0.0.1:8100` by default. Sign in as `admin` with the password from `.env`.
- For HTTPS, see the [deployment guide](deploy/README.md#serving-over-https--https-で公開する).

### Build from Source (Single-User Default)

The `compose.yaml` at the repository root builds images locally from `server/Dockerfile` and `web/Dockerfile`. Use it to try a development version or Sign in with ChatGPT on your own machine.

```sh
docker compose up -d --build
```

- **The root `compose.yaml` defaults to single-user mode (`INKU_SINGLE_USER=1`).** It creates a local account automatically with no login screen, so `INKU_BOOTSTRAP_ADMIN_PASSWORD` may be left empty.
- To run the root compose file with normal multi-user login instead, set `INKU_SINGLE_USER=0` and an 8-character-or-longer `INKU_BOOTSTRAP_ADMIN_PASSWORD`:

```sh
INKU_SINGLE_USER=0 INKU_BOOTSTRAP_ADMIN_PASSWORD='change-this-password' docker compose up -d --build
```

- The web UI answers on `http://localhost:5173` and the API on `http://localhost:8101` by default (`INKU_WEB_PORT` and `INKU_API_PORT` override these). The database and ChatGPT credentials persist in the `inku-data` volume.
- For Sign in with ChatGPT inside Docker Desktop, see [Start with Docker Desktop](docs/guide/docker-desktop.md).

---

## Running from Source (Development and Self-Hosting)

### Package Contents and Requirements

The public repository and source distribution tarball contain only public files tracked by Git.

Main directories and files included:

- `core/`: shared Rust core (compiler, Score, renderer, pipeline state machine, Python/UniFFI bindings)
- `server/`: FastAPI backend (`inku-server`, `inku-admin`, `inku-chatgpt`)
- `web/`: SvelteKit frontend
- `cli/`: command-line tool (`inku-cli`)
- `shared/`: Python package shared by the server and CLI
- `apple/`: macOS / iPadOS / iOS client (SwiftUI)
- `android/`: Android client (Kotlin)
- `persistence/`: shared persistence contract and work-pack specification
- `manual/`: user manuals
- `docs/`: guides, architecture docs, and plugin examples
- `scripts/`: Git setup and build helper scripts
- `experiments/`: experimental components (such as the 3D viewer)
- `compose.yaml`, `server/Dockerfile`, `web/Dockerfile`, `.dockerignore`, `deploy/`, `Makefile`
- `README*.md`, `SPEC*.md`, `SETUP*.md`, `PLUGIN*.md`, `CHANGELOG*.md`, `PROJECT_CONTEXT*.md`, `LICENSE`

Excluded: `server/reference/` (the version-frozen development reference corpus), `.env` / `.env.local`, API keys and local credentials, SQLite databases, history, generated drawings, `cli/out/`, `node_modules/`, `.venv/`, and build caches.

Requirements to run from source:

- Python 3.12 or newer (both `server` and `cli` declare `requires-python = ">=3.12"`)
- [`uv`](https://docs.astral.sh/uv/)
- Rust (the version pinned in `core/rust-toolchain.toml`), used to build the shared core native wheel for the server and CLI
- Node.js 22 or newer recommended (22.13+ is required for macOS reference extraction)
- npm

### About PNG Output

PNG conversion runs exclusively through **resvg bundled in the shared core, with no fallback**. Without the native wheel, PNG export raises an exception instead of degrading silently. The active rasterizer backend and version are logged once at server startup.

(CairoSVG previously served as a fallback, but it does not implement `feTurbulence`, `feDisplacementMap`, or `feGaussianBlur` and drops them without error, silently returning PNGs missing ground grain and material filters.)

### Unpacking and Git Setup

If using a source tarball:

```sh
tar xzf inku-lang-source-<build>.tar.gz
cd inku-lang-source-<build>
```

When working from a `git clone`, run the setup script immediately to register the merge driver for the shared `web/BUILD_NUMBER` counter:

```sh
scripts/git/setup.sh
```

Worktrees share `.git/config`, so running it once covers all of them. If missed, `make test`, `make test-server`, `make test-cli`, and `make test-web` at the repository root apply the same setup idempotently before running tests.

---

## Server Setup

```sh
cd server
uv sync
```

The server loads the shared Rust core as a native wheel (`inku-render-python`). Because this wheel is not installed automatically by `uv sync` and the server cannot start without it, build and install it now—and rebuild it whenever `core/` changes (container images build it during image creation):

```sh
uvx maturin==1.13.3 build --manifest-path ../core/crates/inku-render-python/Cargo.toml \
  --release --locked -i .venv/bin/python --out /tmp/inku-native
uv pip install --python .venv/bin/python --no-deps /tmp/inku-native/*.whl
```

For first startup in normal multi-user mode, set an 8-character-or-longer password to bootstrap the initial admin account (default username `admin`). For local single-user trials, you may instead set `export INKU_SINGLE_USER=1`.

```sh
export INKU_BOOTSTRAP_ADMIN_PASSWORD='change-this-password'
```

inku has no self-service registration; only an authenticated admin can create accounts. **Starting an empty DB in normal mode without this variable leaves no way to sign in.** If missed, set the variable and restart. On a DB that already has users, nothing is overwritten (a blank value counts as unset).

If the admin password is lost, the web UI cannot recover it and `.env` is no longer read. Reset it from inside the server environment with `inku-admin reset-password` (when running from source, pass `uv run --no-sync` so `uv` does not uninstall the separately built native wheel):

```sh
# From source (inside server/)
uv run --no-sync inku-admin reset-password --username admin

# In Docker
docker compose exec api inku-admin reset-password --username admin
```

You will be prompted twice (or pass `--password-stdin` to read from the first line of standard input).

Optionally set the SQLite DB path. `INKU_DB_URL` accepts SQLite URLs only; non-SQLite URLs are rejected before engine creation. When unset, a SQLite DB is created under the user's local data directory.

```sh
export INKU_DB_URL='sqlite:///./inku.db'
```

Optionally export API keys for the providers you use (or register them later in the Web UI's model settings). For Sign in with ChatGPT, follow the dedicated startup instructions in [Sign in with ChatGPT](docs/guide/chatgpt-plan.md).

```sh
export OPENAI_API_KEY='...'
export ANTHROPIC_API_KEY='...'
export GEMINI_API_KEY='...'
```

Start the API server (pass `--no-sync` to keep the locally installed native wheel):

```sh
uv run --no-sync inku-server
```

It listens on `http://127.0.0.1:8100` by default. To override the bind address or port:

```sh
export INKU_SERVER_HOST='0.0.0.0'
export INKU_SERVER_PORT='8100'
uv run --no-sync inku-server
```

Health check:

```sh
curl http://127.0.0.1:8100/health
```

---

## Web UI Setup

Run this in another terminal:

```sh
cd web
npm install
npm run dev
```

The development server binds to `0.0.0.0:5173` and is reachable at `http://localhost:5173`. Vite proxies `/api` requests to the API server at `http://127.0.0.1:8100`.

When serving the built Web UI (`node build`) behind an HTTPS reverse proxy, set Node's `ORIGIN` environment variable to the public HTTPS URL (Docker Compose maps `INKU_ORIGIN` to `ORIGIN`) and set `INKU_SESSION_COOKIE_SECURE=1` on the API server. If the public port differs from Vite's listen port, set `INKU_VITE_HMR_CLIENT_PORT` in Vite's startup environment.

Production-like type checks and build:

```sh
npm run check
npm run build
```

---

## CLI Setup

Run this in another terminal. PNG export requires the shared core native wheel (rebuild it whenever `core/` changes):

```sh
cd cli
uv sync
uvx maturin==1.13.3 build --manifest-path ../core/crates/inku-render-python/Cargo.toml \
  --release --locked -i .venv/bin/python --out /tmp/inku-native
uv pip install --python .venv/bin/python --no-deps /tmp/inku-native/*.whl
```

The CLI connects to `http://127.0.0.1:8100` by default. To target another API URL, place `--base-url` **after the subcommand** or set `INKU_BASE_URL` (for subcommands under `inku-cli plugin`, place `--base-url` right after `plugin`). For HTTPS with a private CA, point `ca_file` in CLI settings or `INKU_CA_FILE` to the CA PEM file.

Against a normal multi-user server, log in first (not needed in single-user mode; pass `--no-sync` to keep the installed native wheel):

```sh
uv run --no-sync inku-cli login --username admin --base-url http://127.0.0.1:8100
uv run --no-sync inku-cli me --base-url http://127.0.0.1:8100
```

Drawing example:

```sh
uv run --no-sync inku-cli paint "A single black line in white space." --base-url http://127.0.0.1:8100
```

Save to server history:

```sh
uv run --no-sync inku-cli paint "A blue circle in the upper right." --save-history --base-url http://127.0.0.1:8100
```

---

## Common Environment Variables

| Variable | Purpose |
| --- | --- |
| `INKU_DB_URL` | SQLite DB URL. Non-SQLite URLs are rejected before engine creation; local SQLite is the default |
| `INKU_SINGLE_USER` | Single-user mode (`1` to enable). Defaults to `0` in code and `deploy/compose.yaml`, and `1` in root `compose.yaml` |
| `INKU_BOOTSTRAP_ADMIN_PASSWORD` | Initial admin password (8+ chars) for a new DB. Required in normal multi-user mode; blank counts as unset |
| `INKU_BOOTSTRAP_ADMIN_USERNAME` | Initial admin username. Defaults to `admin` |
| `INKU_SECRET_KEY` | Secret key used to encrypt saved API keys |
| `INKU_SECRET_KEY_FILE` | File path for the generated secret key |
| `INKU_SERVER_HOST` | `inku-server` listen host (defaults to `127.0.0.1`) |
| `INKU_SERVER_PORT` | `inku-server` listen port (defaults to `8100`) |
| `INKU_SESSION_COOKIE_SECURE` | Set to `1` to mark session cookies `Secure` (for HTTPS deployments) |
| `INKU_CORS_ORIGINS` | Additional allowed CORS origins |
| `INKU_DEVELOPER_MODE` | Set to `1` to enable developer-only views and providers (such as NVIDIA NIM). Defaults to `0` in code and `deploy/compose.yaml`, and `1` in root `compose.yaml` |
| `INKU_CHATGPT_PLAN_ENABLED` | Set to `1` to enable Sign in with ChatGPT (off by default) |
| `INKU_CHATGPT_SELF_HOSTED` | Set to `1` for self-hosted / container ChatGPT credential transfer mode |
| `INKU_CHATGPT_AUTH_DIR` | Protected storage directory for ChatGPT credentials (defaults to `~/.config/ddl-server/chatgpt`, or `/data/chatgpt` in containers) |
| `INKU_CHATGPT_CALLBACK_PORT` | Fixed port (1–65535) that receives the sign-in's return. With it, even a self-hosted Server receives the return itself, without the Mac helper. Docker Desktop's compose files default to `18455` and publish it on the PC's `127.0.0.1` only, with the same number (change it in `.env` on a clash). Unset, the OS picks a port for each sign-in |
| `INKU_CHATGPT_CALLBACK_BIND` | Listening address of the fixed port (an IP address, default `127.0.0.1`), read only with the port. Docker Desktop's compose files use `0.0.0.0` |
| `INKU_BASE_URL` | Default API URL for `inku-cli` |
| `INKU_CA_FILE` | CA certificate PEM path for `inku-cli` (`ca_file` setting takes precedence) |
| `INKU_VITE_HMR_CLIENT_PORT` | Public port for Vite HMR in development (1–65535) |
| `INKU_PIPELINE_CONFIG` | Path to the shared pipeline manifest JSON. Uses built-in defaults if unset; overrides worker count, retained executions, definitions, etc. |
| `INKU_LLM_REQUEST_TIMEOUT_SECONDS` | Per-request timeout in seconds for catalog selection, hole completion, and ordinary LLM calls (defaults to `120`) |
| `INKU_LLM_RETRY_ATTEMPTS` | Maximum attempts within one LLM stage (defaults to `4`); bounded by the total timeout |
| `INKU_LLM_RETRY_BASE_DELAY` | Base retry delay in seconds (defaults to `2`) |
| `INKU_LLM_STAGE1_ATTEMPT_TIMEOUT_SECONDS` | Per-attempt timeout in seconds for primary generation stages (sketch, fill plan, composition, laws, colors, write, review; defaults to `300`) |
| `INKU_LLM_STAGE1_TOTAL_TIMEOUT_SECONDS` | Total timeout budget including retry delays for primary generation stages (defaults to `540`; raised to the per-attempt timeout if lower) |
| `INKU_IMAGE_DDL_MAX_TOKENS` | Output token cap for DDL writing and review stages (defaults to `16384`) |
| `INKU_OUTPUT_DIR` | Automatic output-save directory |
| `INKU_OUTPUT_PNG_SIZE` | Automatic output-save PNG height |
| `OPENAI_API_KEY` / `OPENAI_BASE_URL` | OpenAI API key and optional base URL override |
| `ANTHROPIC_API_KEY` / `ANTHROPIC_BASE_URL` | Claude (Anthropic) API key and optional base URL override |
| `GEMINI_API_KEY` / `GEMINI_BASE_URL` | Gemini API key and optional base URL override (register via Web UI when using containers) |
| `OLLAMA_BASE_URL` / `OLLAMA_API_KEY` | Local Ollama endpoint (defaults to `http://localhost:11434/v1`) and optional API key |
| `OLLAMA_CONTEXT_LENGTH` | Context length configured on the Ollama side (not read by inku); set high enough for full prompts (e.g. `16384`) |
| `OLLAMA_CLOUD_API_KEY` / `OLLAMA_CLOUD_BASE_URL` | Ollama Cloud API key and base URL (defaults to `https://ollama.com/v1`) |
| `NVIDIA_API_KEY` / `NVIDIA_BASE_URL` | Developer-only (`INKU_DEVELOPER_MODE=1`) NVIDIA NIM credentials |

Container-only variables:

| Variable | Purpose |
| --- | --- |
| `INKU_IMAGE_TAG` | Image tag pulled by `deploy/compose.yaml` (defaults to `latest`; set to pin a version) |
| `INKU_WEB_PORT` | Web UI bind address and port (`[IP:]port` in `deploy/compose.yaml`, defaults to `5173`; removed by HTTPS override) |
| `INKU_API_PORT` | API bind address and port (`127.0.0.1:8100` in `deploy/compose.yaml`; `8101` in root `compose.yaml`) |
| `INKU_ORIGIN` | Web UI origin (defaults to `http://localhost:5173`) |
| `INKU_API_MEM_LIMIT` | Memory limit for the API container (defaults to `4g`) |

---

## Operational Notes

- Never place API keys, credentials, or `.env` files in distribution tarballs or Git commits.
- `.env` is read automatically by Docker Compose; create it locally and do not commit or redistribute it.
- Databases, history records, and generated drawings are runtime data and are not part of the source package.
- When exposing the Web UI beyond localhost, configure TLS (HTTPS), `INKU_SESSION_COOKIE_SECURE=1`, a reverse proxy, firewall rules, and user management. For container HTTPS setup, see [`deploy/README.md`](deploy/README.md#serving-over-https--https-で公開する).
