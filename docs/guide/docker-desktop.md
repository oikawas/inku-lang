# Getting started with Docker Desktop (Sign in with ChatGPT, single user)

This guide runs inku in containers on Docker Desktop on your own Mac (or Windows) and paints with your ChatGPT subscription's allowance ([Sign in with ChatGPT](chatgpt-plan.md)). It runs in single-user mode, so there is no login screen and no password: the setup belongs to the one person who owns the PC.

To run the published images without the source, use "Start with the published images" below. Step 1 onward builds from source.

The containers are built from your local source with the repository's top-level `compose.yaml`, where single-user mode is the default. The same source is also used on the PC side for the ChatGPT sign-in. To run the GHCR release images with an API key instead, see [`deploy/README.md`](../../deploy/README.md); that setup uses ordinary account sign-in. If you are on a Mac and want a standalone app without running Docker or a web server, see the macOS app section in [`SETUP.md`](../../SETUP.md).

## Start with the published images

This route runs the release images published on GitHub (`ghcr.io/oikawas/inku-api` and `ghcr.io/oikawas/inku-web`) on Docker Desktop without the source. It needs Docker Desktop only, with no Git and no build (on Windows, type the following in a WSL 2 terminal). It runs in single-user mode, and the Web opens only on this PC's `127.0.0.1`.

```sh
mkdir inku && cd inku
curl -fLO https://raw.githubusercontent.com/oikawas/inku-lang/v<version>/deploy/docker-desktop/compose.yaml
echo "INKU_IMAGE_TAG=<version>" >> .env
docker compose up -d
```

Replace `<version>` with a version number from [Releases](https://github.com/oikawas/inku-lang/releases), without the leading `v`. The second and third lines pin the settings file and the images to the same version. `deploy/docker-desktop/compose.yaml` exists from the version that added this route. Once started, open <http://localhost:5173> in your browser. The screens are walked through in the [Help](https://oikawas.github.io/inku-lang/help/).

To paint with ChatGPT, add `INKU_CHATGPT_PLAN_ENABLED=1` and `INKU_CHATGPT_SELF_HOSTED=1` to `.env` before starting. The connection is step 4 below. Run the `docker compose exec` commands of 4-2 and 4-6 in this `inku` folder. This route does not publish the API on the PC, so look up your ID for 4-1 with `curl -s http://localhost:5173/api/auth/me`. Steps 4-3 to 4-5 still need the inku source, uv and Rust on the PC. Keep `recipient.json` and `sealed.json` in this `inku` folder and point their paths in those commands there.

To update, get `compose.yaml` again from the new version's address, change `INKU_IMAGE_TAG` in `.env`, and run `docker compose pull` and `docker compose up -d`. Your works and the ChatGPT connection stay in the volume; `docker compose down -v` removes the volume too.

## What you need

Mac:

- [Docker Desktop](https://www.docker.com/products/docker-desktop/), running
- Git
- [`uv`](https://docs.astral.sh/uv/) (`brew install uv` with Homebrew) and the Rust toolchain (`core/rust-toolchain.toml`), used in step 4-3 to build the local native wheel for the ChatGPT sign-in helper
- Google Chrome or Brave. The ChatGPT sign-in page opens in this browser
- A ChatGPT subscription. Whether your account can use the plan, and which models it offers, is confirmed by the model list after you authorize

Windows:

- Docker Desktop (WSL 2 backend) and a WSL 2 Linux distribution such as Ubuntu
- Enable that distribution under Docker Desktop's Resources → WSL integration
- Run every command below in a WSL 2 terminal, with Git and `uv` installed inside WSL 2

**The ChatGPT sign-in on Windows (step 4) has not been verified.** The sign-in tooling is written for macOS and Linux and does not run on Windows Python. The steps below run it inside WSL 2 and open the browser on the Windows side, but whether the Windows browser can reach the sign-in return address (`127.0.0.1` inside WSL 2) has not been checked. Steps 1–3 and 5 are the same as on a Mac.

The API container's memory limit defaults to 4 GB (`INKU_API_MEM_LIMIT`). If Docker Desktop has less memory than that, raise it under Docker Desktop's Resources settings.

## 1. Get the source

```sh
git clone https://github.com/oikawas/inku-lang.git
cd inku-lang
```

Run the following commands in this directory unless a step says otherwise.

## 2. Create `.env`

Sign in with ChatGPT is off by default. To use it in containers, write two settings to `.env`.

```sh
cat > .env <<'EOF'
INKU_CHATGPT_PLAN_ENABLED=1
INKU_CHATGPT_SELF_HOSTED=1
EOF
```

Single-user mode (`INKU_SINGLE_USER=1`) is the default in `compose.yaml`, so you do not need to set it. Single-user mode creates its own account, so `INKU_BOOTSTRAP_ADMIN_PASSWORD` is not needed either. `.env` is excluded from Git.

## 3. Build and start

```sh
docker compose up -d --build
```

The first build also compiles the shared Rust core, so it takes a while. Once it is up, check it:

```sh
docker compose ps
curl http://localhost:8101/health        # {"ok":true}
```

Open <http://localhost:5173> in a browser. There is no login screen. The API answers on <http://localhost:8101> (a different port from the release compose).

## 4. Connect ChatGPT

The ChatGPT sign-in happens on the PC, and its result is handed to the container in a sealed file, because the container cannot receive the return from the sign-in page. After the handover, the container alone holds the sign-in.

### 4-1. Look up your ID

```sh
curl -s http://localhost:8101/api/auth/me
```

Note the value of `"id"` in the JSON (shaped like `xxxxxxxx-xxxx-…`). In single-user mode this works without signing in.

### 4-2. Create the recipient file

Have the container create the public information it needs to receive the sealed file (the recipient). Replace `<your-id>` with the value from 4-1.

```sh
umask 077
docker compose exec -T --user 10001:10001 api \
  inku-chatgpt recipient --owner-id <your-id> > recipient.json
```

`recipient.json` expires after 30 minutes. Finish 4-3 to 4-6 within that time.

### 4-3. Prepare the PC side (first time only)

```sh
cd server
uv sync --frozen --inexact
```

Then build and install the shared core's native wheel as described in [Server Setup](../../SETUP.md#server-setup) (rebuild it whenever `core/` changes).

### 4-4. Sign in to ChatGPT and grant access

Run this from the `server` directory. The container's sign-in is kept in its own store (`~/.config/inku-chatgpt-container`) so that it does not mix with any other sign-in on the PC.

```sh
INKU_CHATGPT_PLAN_ENABLED=1 INKU_DEVELOPER_MODE=1 \
  INKU_CHATGPT_AUTH_DIR="$HOME/.config/inku-chatgpt-container" \
  uv run --frozen --no-sync inku-chatgpt authorize --recipient ../recipient.json \
  --browser chrome --language en --consent
```

Chrome opens the ChatGPT sign-in and consent page. Use `--browser brave` for Brave. After you consent, the command prints one line of JSON containing `"status"` and `"profile_id"`. Note the `profile_id` value.

On Windows (WSL 2), pass `--no-browser` instead of `--browser chrome` and open the printed URL in a Windows browser (not verified).

### 4-5. Seal the sign-in

```sh
INKU_CHATGPT_PLAN_ENABLED=1 INKU_DEVELOPER_MODE=1 \
  INKU_CHATGPT_AUTH_DIR="$HOME/.config/inku-chatgpt-container" \
  uv run --frozen --no-sync inku-chatgpt export --recipient ../recipient.json \
  --profile-id <profile_id> --output ../sealed.json
cd ..
```

Sealing removes the sign-in from the PC. From then on, only the container refreshes it.

### 4-6. Import it into the container

```sh
docker compose exec -T --user 10001:10001 api inku-chatgpt import < sealed.json
rm recipient.json sealed.json
```

The import is done when it prints `"status":"imported"`. The two files have served their purpose, so delete them.

## 5. Choose a model and paint

1. In the web settings, open the "Sign in with ChatGPT" tab and check that it says connected (it reads the connection each time it opens).
2. In the "Models" tab of the settings, choose "Sign in with ChatGPT". From "Select models", press "Fetch model list", tick the models to paint with, and save. They are visible only to you.
3. In "Model selection" on the painting screen, choose a Sign in with ChatGPT model as the drawing model.

Write a short description and paint. If you run out of allowance, check your ChatGPT usage from "Manage usage" in the "Sign in with ChatGPT" tab, and press "Check usage and retry" once it has recovered.

## Stop, update, remove

```sh
docker compose stop                      # stop
docker compose start                     # resume
git pull && docker compose up -d --build # update to a newer version
```

The works database and the ChatGPT sign-in (`/data/chatgpt`) both live in the `inku-data` volume. They survive stopping and recreating the containers. `docker compose down -v` deletes the volume, losing both your works and the ChatGPT connection; start again from step 4 if you do that.

How Sign in with ChatGPT works, how to disconnect it, and how to read its errors are in [Sign in with ChatGPT](chatgpt-plan.md).
