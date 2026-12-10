## Download and set up (Docker Desktop)

On Docker Desktop, inku is built from its source and run. It runs in single-user mode, so there is no login screen and no password: it belongs to the one person who owns the PC.

### 1. Install Docker Desktop

1. Install [Docker Desktop](https://www.docker.com/products/docker-desktop/) and keep it running.
2. On Windows, enable your Linux distribution under Docker Desktop's settings, Resources → WSL integration. Run every command below in a WSL 2 terminal, and install Git inside WSL 2.

> **Caution**
> The inku container uses up to 4 GB of memory. If Docker Desktop has less than that, raise it under Docker Desktop's settings, Resources.

### 2. Get inku

In a terminal (a WSL 2 terminal on Windows), type:

```sh
git clone https://github.com/oikawas/inku-lang.git
cd inku-lang
```

Run the commands below in this `inku-lang` folder.

### 3. To paint with ChatGPT, create .env

Only if you paint with your ChatGPT plan, create the settings file `.env` before starting. With an API key you do not need it.

```sh
cat > .env <<'EOF'
INKU_CHATGPT_PLAN_ENABLED=1
INKU_CHATGPT_SELF_HOSTED=1
EOF
```

### 4. Start

```sh
docker compose up -d --build
```

The first start takes a while, because it builds inku's drawing core.

### 5. Open it in your browser

Open [http://localhost:5173](http://localhost:5173) in your browser. There is no login screen; the painting screen opens directly.

{{capture:home}}

### Stop and update

```sh
docker compose stop                      # stop
docker compose start                     # start again
git pull && docker compose up -d --build # update to a new version
```

Your works and your ChatGPT connection stay in the Docker volume `inku-data`. Stopping or recreating the containers does not remove them.

> **Caution**
> `docker compose down -v` removes the volume too, and with it your works and your ChatGPT connection.

The full steps are in [Getting started with Docker Desktop](https://github.com/oikawas/inku-lang/blob/main/docs/guide/docker-desktop.md).
