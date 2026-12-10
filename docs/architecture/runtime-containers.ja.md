# 実行単位（Runtime containers）

「container」は C4 の実行単位の意味と Docker Compose の意味を分けて扱う。開発時の実行単位は Web プロセスと FastAPI プロセスであり、DB・出力・バックアップ・ログはバックエンドが所有する。配布時 Compose は同じ 2 サービスを別イメージにし、API の永続領域だけをボリュームへ置く。端末完結クライアント（Android / Apple）はサーバープロセスを持たず、単一アプリプロセス（macOS の拡大窓のみ別プロセス `inku-display-gpu`）から共有 Rust コアと端末 SQLite へ接続する。

## 論理実行単位

```mermaid
flowchart LR
    subgraph EDGE["入口プロセス"]
        BROWSER["ブラウザ"]
        WEB_PROC["SvelteKit プロセス\n(開発: Vite / 配布: adapter-node)"]
    end

    subgraph API_PROC["FastAPI プロセス (inku-server)"]
        ROUTER["HTTP ルーター層\n(12 用途別 + /api/pipeline)"]
        MIGRATION["起動時マイグレーション\n(レジストリ v10 検証 / 単一書込)"]
        PIPE_POOL["PipelineService プール\n(既定 4 スレッド / 保持 8 / 32 段)"]
        IMAGE_STORE["画像一時預かり\n(メモリ・32 MiB / 待機 15 分)"]
        NATIVE["inku-render-python wheel\ninku-app-logic / pipeline / ddl / score / render / resvg"]
        BG["非同期バックグラウンド\n成果物保存キュー / lifespan バックアップ"]
    end

    subgraph CHILD["子プロセス"]
        THUMB_POOL["サムネイルプロセスプール\n(SVG → PNG ラスタ化)"]
    end

    subgraph STORAGE["サーバー永続領域"]
        DB[("正本 SQLite")]
        THUMBS[("thumbs.db\n(派生キャッシュ)")]
        OUTPUTS[("作品ファイル\n(任意派生)")]
        BACKUPS[("SQLite レプリカ")]
        LOGS[("ローテーションログ + stdout")]
        CHATGPT_VOL[("ChatGPT 認証ストア\n(任意・0700/0600)")]
    end

    subgraph EXTERNAL["外部・ローカル LLM"]
        PROVIDERS["クラウド API / ChatGPT プラン\nローカル LLM (Ollama / MLX)"]
    end

    BROWSER -->|"HTTP"| WEB_PROC
    WEB_PROC -->|"/api プロキシ"| ROUTER

    ROUTER -->|"受付開始前に 1 回"| MIGRATION
    ROUTER -->|"開始 / コマンド"| PIPE_POOL
    ROUTER -->|"画像受取"| IMAGE_STORE
    ROUTER -->|"再演・差し替え・はめ込み"| NATIVE
    ROUTER -->|"トランザクション"| DB

    MIGRATION -->|"単一書込"| DB
    MIGRATION -.->|"旧版昇格時のみ"| BACKUPS

    PIPE_POOL -->|"参照解決"| IMAGE_STORE
    PIPE_POOL -->|"step(snapshot, input)"| NATIVE
    PIPE_POOL -->|"effect 1 回 = 転送 1 回"| PROVIDERS
    PIPE_POOL -->|"CAS 保存・スナップショット・履歴"| DB
    PIPE_POOL -.->|"ベストエフォート"| BG
    PIPE_POOL -.->|"サムネイル生成"| THUMB_POOL

    THUMB_POOL -->|"PNG（書込みは親プロセス）"| THUMBS
    BG -->|"SVG/JSON/DDL/PNG"| OUTPUTS
    BG -->|"定時・手動レプリカ"| BACKUPS
    ROUTER -->|"出力"| LOGS
    ROUTER -.->|"自己ホスト有効時"| CHATGPT_VOL
```

通常の描画要求（`/api/paint`、`/api/paint/stream`、`/api/interpret`、`/api/compose`、`/api/pipeline/*`）は `PipelineService` のスレッドプールで実行される。1 つの実行（execution）への呼出しは直列化され、ワーカーはコアが返した effect を `max_effect_steps`（既定 32）まで順に実行する。実行スナップショットは effect ごとに DB へ compare-and-set で保存されるため、ワーカー交代後も保存済みスナップショットから再開できる。保持する実行数が `max_retained_runs`（既定 8）に達し、すべてが実行中なら新しい開始は 429 になる。互換 HTTP ルートは実行が落ち着くまで短い間隔で保存済み状態を読み直してから応答する。

旧 Score の再演（`/api/render-score`、`/api/render-svg` で 0.10 未満の Score）は、パイプラインプールを通らず、リクエストのスレッドから描画枠の下でネイティブ wheel を 1 回呼ぶ。compact Score（0.10〜0.24）の再演は同じリクエストのスレッドから共有コアの `render_saved` を呼ぶ。保存作品のてざわり・支持体・配色の差し替えとはめ込み（`/api/render-tool-variant` 等、`/api/render-canvas-fit`）も、リクエストのスレッドから共有コアの同じ規則を呼ぶ。

画像から書く作品では、`POST /api/pipeline/images` が受け取った画像（32 MiB まで）を縮めて、所有者別の一時 ID でプロセスのメモリに預ける。描き始めないまま 15 分たつと捨て、開始に成功すると ID を消費し、実行が終われば画像と見比べの PNG を解放する。DB にもスナップショットにも画像は入らないので、ワーカーが替わって画像が無い実行は `image_missing` で止まる。

AI 自動推敲のランナーと、その実行の位置を置いた別の SQLite（`<name>-autonomous-runs.db`）は、2026-11-13 に外した。サーバーはそのファイルを開かず、`INKU_AUTONOMOUS_RUNS_DB_URL` も読まない。前の子の手の記録は、各子の系譜の辺に残る。

## 配布時 Compose

```mermaid
flowchart LR
    CLIENT["ブラウザ / CLI"]

    subgraph COMPOSE["Docker Compose (compose.yaml / deploy/compose.yaml)"]
        WEB_IMG["web サービス (Node 22)\n公開ポート :5173"]
        API_IMG["api サービス (Python 3.12)\n内部 :8100 / mem_limit 4g / healthcheck\n監査済み inku-render-python wheel"]
        DATA_VOL[("inku-data ボリューム\nSQLite / thumbs / 出力 / backup / logs / chatgpt")]
    end

    WHEEL_BUILDER["マルチステージ Rust / maturin ビルダー\n(server/Dockerfile ビルド時のみ)"]
    CLOUD_LLM["クラウド LLM / ChatGPT プラン"]
    HOST_LLM["ホスト側ローカル LLM\n(Ollama 等・host.docker.internal)"]

    CLIENT -->|"HTTP"| WEB_IMG
    WEB_IMG -->|"内部 API URL"| API_IMG
    WHEEL_BUILDER -.->|"ビルド成果物のみ組込み"| API_IMG
    API_IMG --> DATA_VOL
    API_IMG --> CLOUD_LLM
    API_IMG -.->|"deploy/compose.yaml (extra_hosts)"| HOST_LLM
```

## 開発時と配布時

ChatGPT でサインインを `INKU_CHATGPT_PLAN_ENABLED=1` と `INKU_CHATGPT_SELF_HOSTED=1` で明示有効化すると、API イメージの `inku-server` は `inku-chatgpt serve --self-hosted` と共通の検証入口を使い、1 ワーカー・リロードなしで起動する。公開イメージの `deploy/compose.yaml` は通常ログイン・非 developer（`INKU_SINGLE_USER=0`, `INKU_DEVELOPER_MODE=0`）のまま使用できる。OAuth コールバックは操作者 PC 側のループバックで受け、認証情報 1 件だけを安全に受け渡す。コンテナが更新（refresh）を単独所有し、認証は UID 10001 が所有するボリューム上の `/data/chatgpt`（0700 ディレクトリ・0600 ファイル）に保存する。ホスト ID と専用鍵はコンテナ再作成後も保持する。Docker Desktop の 2 つの compose（`deploy/docker-desktop/compose.yaml` と直下の `compose.yaml`）は、代わりに `INKU_CHATGPT_CALLBACK_PORT`（既定 18455）と `INKU_CHATGPT_CALLBACK_BIND=0.0.0.0` を設定し、その番号を PC の `127.0.0.1` にだけ左右同じ番号で公開する。その PC のブラウザがコンテナへ戻り、API が自分でコールバックを受けるので、受け渡しは要らない。LAN 用の `deploy/compose.yaml` はこの番号を公開しない。[接続手順](../guide/chatgpt-plan.ja.md)を参照。

| 観点 | 開発時（ソース起動） | ソースビルド Compose（`compose.yaml`） | 公開イメージ Compose（`deploy/compose.yaml`） | 根拠 |
|---|---|---|---|---|
| Web | Vite / SvelteKit プロセス（`0.0.0.0:5173`）、`/api` を API へプロキシ | `web/Dockerfile` をローカルビルドし Node 22 で実行（`ORIGIN` ← `INKU_ORIGIN`） | `ghcr.io/oikawas/inku-web` を Node 22 で実行 | `vite.config.ts`; `web/Dockerfile`; `compose.yaml`; `deploy/compose.yaml` |
| API | `uv run --no-sync inku-server`（既定 `127.0.0.1:8100`）＋ローカルビルド wheel | `server/Dockerfile` をローカルビルド、API 公開既定 `:8101` | `ghcr.io/oikawas/inku-api`、API 公開既定 `127.0.0.1:8100`、`mem_limit: 4g` | `server/pyproject.toml`; `server/Dockerfile`; `compose.yaml`; `deploy/compose.yaml` |
| 既定モード | `INKU_SINGLE_USER=0`、`INKU_DEVELOPER_MODE=0` | `INKU_SINGLE_USER:-1`、`INKU_DEVELOPER_MODE:-1` | `INKU_SINGLE_USER:-0`、`INKU_DEVELOPER_MODE:-0`（初回管理者パスワード必須） | `compose.yaml`; `deploy/compose.yaml` |
| ネイティブ成果物 | 版固定 Rust（`1.99.1`）と maturin がサーバーパッケージ外で wheel をビルド。wheel は `inku-app-logic`・`inku-score`・`inku-render`・`inku-svg-raster`（vendored `resvg`）を直接リンク | マルチステージビルダーが wheel をビルド・監査し、ランタイムイメージにはツールチェーンを残さない | 保守者がタグごとにビルド・公開したイメージに含まれる監査済み wheel | `core/rust-toolchain.toml`; `core/crates/inku-render-python/Cargo.toml`; `server/Dockerfile` |
| パイプライン設定 | 共有 Rust コア `inku-app-logic`（`shipping_defaults.rs` / `pipeline_manifest.rs`）が既定マニフェストを生成し、`pipeline_defaults.py` が橋渡しする。`INKU_PIPELINE_CONFIG` で上書き可 | 同じ | 同じ | `pipeline_runtime.py`; `pipeline_defaults.py`; `inku-app-logic` |
| ローカル LLM 接続 | 同一ホストの `localhost:11434/v1` 等へ直接接続 | 必要に応じ compose 側へ `OLLAMA_BASE_URL` と `extra_hosts` を追加 | `OLLAMA_BASE_URL` と `extra_hosts: host.docker.internal:host-gateway` を標準定義 | `deploy/compose.yaml`; `SETUP.ja.md` |
| DB・永続化 | `INKU_DB_URL` は SQLite URL のみ受理（非 SQLite はエンジン作成前に拒否） | 1 永続ボリューム配下（`/data`） | 1 永続ボリューム配下（`/data`、`json-file` ログ回転 `10m × 5`） | `persistence/config.py`; `compose.yaml`; `deploy/compose.yaml` |
| 配布検証 | 環境固有のため本書の対象外 | ローカル `docker compose up --build` | `.github/workflows/release.yml` は公開しない手動（`workflow_dispatch`）マルチアーキテクチャビルド検証専用 | `.github/workflows/release.yml` |

サーバーの物理所有者は SQLAlchemy/SQLite（v10）、Android の物理所有者は Room/SQLite（v18）、Apple（macOS / iPadOS / iOS）の物理所有者は共有の GRDB/SQLite（v13）である。共通なのはファイル名やテーブル名ではなく、[`persistence/README.ja.md`](../../persistence/README.ja.md) と [`persistence/contract.json`](../../persistence/contract.json) が定める言語非依存の論理契約である。サーバー専用の認証・管理テーブルと端末専用のプロバイダー・モデル・キャッシュテーブルはホスト拡張であり、機能の欠落ではない。

FastAPI は版管理付き起動処理（レジストリ v10 検証）が完了するまで通常リクエストを受け付けない。現行レジストリは版とチェックサム・旧 FTS 不存在を検証し、旧版の全件走査を通常起動へ戻さない。受け入れたレジストリ導入前の DB と前版レジストリの DB（v4〜v9）だけが WAL 安全なスナップショットと単一書込みマイグレーションを通り、失敗時は受付開始せずスナップショットを残す。パイプラインサービスとそのマニフェストは最初のパイプライン要求まで組み立てない。ネイティブ wheel 自体はサーバーの必須ランタイムで、無ければ起動できない。

## 根拠対応

| 図要素 | Evidence ID | 実装 |
|---|---|---|
| Web / API プロセス | `SYS-WEB`, `SYS-API` | `hooks.server.ts`, `api.py` |
| パイプラインワーカープール | `PIPE-HOST`, `API-LIMIT` | `pipeline_api.py:PipelineService`, `pipeline_runtime.py`, `pipeline_defaults.py`, `inku-app-logic` |
| 画像の一時預かり | `PIPE-IMAGE`, `API-LIMIT`, `DATA-IMAGE` | `pipeline_images.py` |
| ネイティブ境界 | `PIPE-MACHINE`, `PIPE-RENDER`, `PIPE-RASTER` | `pipeline_candidate.py:PipelineBinding`, `core/crates/inku-render-python`, `core/crates/inku-app-logic` |
| 保存・サムネイルプール | `API-LIMIT`, `SYS-FILES` | `api_core/state.py`, `rendering.py`, `api_core/thumbnails.py` |
| マイグレーション・バックアップ・ログ | `DATA-MIGRATION`, `SYS-BACKUP`, `SYS-LOG` | `persistence/{migrations,backup,invariants}.py`, `api.py:_db.init_db`, `api.py:_lifespan`, `logging_setup.py` |
| Compose | `OPS-COMPOSE` | `compose.yaml`, `deploy/compose.yaml`, `server/Dockerfile`, `web/Dockerfile` |
