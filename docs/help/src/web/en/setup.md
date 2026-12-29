## Download and set up (Docker Desktop)

Docker Desktop runs the inku images published on GitHub. Nothing is downloaded as source or built. It runs in single-user mode, so there is no login screen and no password: it belongs to the one person who owns the PC, and the Web opens only on this PC.

### 1. Install Docker Desktop

1. Install [Docker Desktop](https://www.docker.com/products/docker-desktop/) and keep it running.
2. On Windows, enable your Linux distribution under Docker Desktop's settings, Resources → WSL integration. Run every command below in a WSL 2 terminal.

> **Caution**
> The inku container uses up to 4 GB of memory. If Docker Desktop has less than that, raise it under Docker Desktop's settings, Resources.

### 2. Get the settings file

In a terminal (a WSL 2 terminal on Windows), type the following. It makes an inku folder and gets the settings file `compose.yaml` of v{{version}}. The third line pins the images to the same version.

```sh
mkdir inku && cd inku
curl -fLO https://raw.githubusercontent.com/oikawas/inku-lang/v{{version}}/deploy/docker-desktop/compose.yaml
echo "INKU_IMAGE_TAG={{version}}" >> .env
```

Run the commands below in this `inku` folder.

### 3. To paint with ChatGPT, add to .env

Only if you paint with your ChatGPT plan, add two lines to the settings file `.env` before starting. With an API key you do not need them.

```sh
cat >> .env <<'EOF'
INKU_CHATGPT_PLAN_ENABLED=1
INKU_CHATGPT_SELF_HOSTED=1
EOF
```

### 4. Start

```sh
docker compose up -d
```

The first start takes a while, because it downloads the images.

> **Caution**
> If the start stops on a clash over port 18455 (such as `port is already allocated`), another program is using that port. Add a free port to `.env`, such as `INKU_CHATGPT_CALLBACK_PORT=18456`, and start again.

### 5. Open it in your browser

Open [http://localhost:5173](http://localhost:5173) in your browser. There is no login screen; the painting screen opens directly.

The screen opens in Japanese at first. To change it to English:

1. In the rail on the left, press the {{ui:"UIモード"}} (UI mode) button, the icon with bars.
2. Choose {{ui:"フルUI"}} (Full UI). The {{ui:"JA"}} and {{ui:"EN"}} buttons appear in the rail.
3. Press {{ui:"EN"}}.

{{capture:home}}

### Stop and update

```sh
docker compose stop    # stop
docker compose start   # start again
```

To update, find the new version number on [Releases](https://github.com/oikawas/inku-lang/releases). Get `compose.yaml` again as in step 2 with that number in the address, change `INKU_IMAGE_TAG` in `.env` to that number, then type:

```sh
docker compose pull
docker compose up -d
```

Your works and your ChatGPT connection stay in a Docker volume. Stopping, recreating the containers or updating does not remove them.

> **Caution**
> `docker compose down -v` removes the volume too, and with it your works and your ChatGPT connection.

The full steps are in [Getting started with Docker Desktop](https://github.com/oikawas/inku-lang/blob/main/docs/guide/docker-desktop.md#start-with-the-published-images).
