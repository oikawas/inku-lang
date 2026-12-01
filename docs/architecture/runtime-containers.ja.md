# 実行単位（Runtime containers）

「container」は C4 の実行単位の意味と Docker Compose の意味を分けて扱う。開発時の実行単位は Web プロセスと FastAPI プロセスであり、DB・出力・バックアップ・ログはバックエンドが所有する。配布時 Compose は同じ2サービスを別イメージにし、API の永続領域だけをボリュームへ置く。

## 論理実行単位

```mermaid
flowchart TB
    BROWSER["ブラウザ"]
    WEB_PROC["SvelteKit プロセス"]
    API_PROC["FastAPI プロセス"]
    PIPE_POOL["パイプラインワーカープール\ninku-pipeline スレッド（既定4）"]
    IMAGE_STORE["画像の一時預かり\nプロセスのメモリ（待機15分）"]
    NATIVE["inku-render-python wheel\n共有 Rust パイプライン + 型付きコンパイラ + Render Engine 104"]
    SAVE_POOL["成果物保存 Executor / 有界キュー"]
    THUMB_POOL["サムネイルプロセスプール\n起動した子プロセスでラスタ化"]
    BACKUP_TASK["lifespan バックアップスケジューラ"]
    MIGRATION["版管理付き起動処理\nレジストリ / スナップショット / 不変条件"]
    PROVIDERS["LLM プロバイダー"]
    DB[("正本 SQLite")]
    THUMBS[("thumbs.db / 派生")]
    OUTPUTS[("作品ファイル")]
    BACKUPS[("DB レプリカ")]
    LOGS[("アプリログファイル + 標準出力")]

    BROWSER -->|"HTTP"| WEB_PROC
    WEB_PROC -->|"/api プロキシ"| API_PROC
    API_PROC -->|"開始 / コマンド"| PIPE_POOL
    API_PROC -->|"画像の受取"| IMAGE_STORE
    PIPE_POOL -->|"画像の参照を解決"| IMAGE_STORE
    PIPE_POOL -->|"step(snapshot, input)"| NATIVE
    PIPE_POOL -->|"effect 1回 = 転送1回"| PROVIDERS
    PIPE_POOL -->|"CAS 保存・実行スナップショット・履歴"| DB
    API_PROC -->|"旧 Score の再演1回"| NATIVE
    API_PROC -->|"トランザクション"| DB
    API_PROC -->|"受付開始前に1回"| MIGRATION
    MIGRATION -->|"単一書込み"| DB
    MIGRATION -->|"旧版だけスナップショット"| BACKUPS
    PIPE_POOL -->|"ベストエフォートのジョブ"| SAVE_POOL
    SAVE_POOL -->|"SVG/JSON/DDL/PNG"| OUTPUTS
    PIPE_POOL -->|"保存後の生成ジョブ"| THUMB_POOL
    THUMB_POOL -->|"PNG（書込みは親プロセス）"| THUMBS
    API_PROC -->|"所有"| BACKUP_TASK
    BACKUP_TASK -->|"SQLite レプリカ"| BACKUPS
    API_PROC -->|"ローテーションファイル + ストリーム"| LOGS
```

通常の描画要求（`/api/paint`、`/api/paint/stream`、`/api/interpret`、`/api/compose`、`/api/pipeline/*`）は `PipelineService` のスレッドプールで実行される。1つの実行（execution）への呼出しは直列化され、ワーカーはコアが返した effect を `max_effect_steps`（既定32）まで順に実行する。実行スナップショットは effect ごとに DB へ compare-and-set で保存されるため、ワーカー交代後も保存済みスナップショットから再開できる。保持する実行数が `max_retained_runs`（既定8）に達し、すべてが実行中なら新しい開始は 429 になる。互換 HTTP ルートは実行が落ち着くまで短い間隔で保存済み状態を読み直してから応答する。

旧 Score の再演（`/api/render-score`、`/api/render-svg` で 0.10 未満の Score）は、パイプラインプールを通らず、リクエストのスレッドから描画枠の下でネイティブ wheel を1回呼ぶ。compact Score（0.10〜0.24）の再演は同じリクエストのスレッドから共有コアの `render_saved` を呼ぶ。保存作品のてざわり・支持体・配色の差し替えとはめ込み（`/api/render-tool-variant` 等、`/api/render-canvas-fit`）も、リクエストのスレッドから共有コアの同じ規則を呼ぶ。

画像から書く作品では、`POST /api/pipeline/images` が受け取った画像（32 MiB まで）を縮めて、所有者別の一時 ID でプロセスのメモリに預ける。描き始めないまま15分たつと捨て、開始に成功すると ID を消費し、実行が終われば画像と見比べの PNG を解放する。DB にもスナップショットにも画像は入らないので、ワーカーが替わって画像が無い実行は `image_missing` で止まる。

AI 自動推敲のランナーと、その実行の位置を置いた別の SQLite（`<name>-autonomous-runs.db`）は、2026-11-13 に外した。サーバーはそのファイルを開かず、`INKU_AUTONOMOUS_RUNS_DB_URL` も読まない。前の子の手の記録は、各子の系譜の辺に残る。

## 配布時 Compose

```mermaid
flowchart LR
    CLIENT["クライアント"]
    WEB_IMG["web サービス / Node イメージ"]
    API_IMG["api サービス / Python イメージ\nCPython ネイティブ wheel（パイプライン + レンダラー）"]
    WHEEL_BUILDER["一時的な版固定 Rust / maturin ビルダー"]
    DATA_VOL[("永続データボリューム")]
    PROVIDER["LLM プロバイダー"]

    CLIENT -->|"HTTP"| WEB_IMG
    WEB_IMG -->|"内部 API URL"| API_IMG
    WHEEL_BUILDER -.->|"監査済み wheel 成果物"| API_IMG
    API_IMG -->|"DB・出力・バックアップ・ログ"| DATA_VOL
    API_IMG -->|"モデル要求"| PROVIDER
```

## 開発時と配布時

ChatGPT でサインインを `INKU_CHATGPT_PLAN_ENABLED=1` と `INKU_CHATGPT_SELF_HOSTED=1` で明示有効化すると、API イメージの `inku-server` は `inku-chatgpt serve --self-hosted` と共通の検証入口を使い、1ワーカー・リロードなしで起動する。公開イメージの Compose は通常ログイン・非 developer のまま使用できる。OAuth コールバックは Mac のループバックで受け、認証情報1件だけを安全に受け渡す。コンテナが更新（refresh）を単独所有し、認証は UID 10001 が所有するボリューム上の `/data/chatgpt`（0700 ディレクトリ・0600 ファイル）に保存する。ホスト ID と専用鍵はコンテナ再作成後も保持する。[接続手順](../guide/chatgpt-plan.ja.md)を参照。

| 観点 | 開発時 | Compose 配布時 | 根拠 |
|---|---|---|---|
| Web | Vite/SvelteKit プロセス、`/api` をバックエンドへプロキシ | adapter-node ビルドを Node で実行 | `vite.config.ts`; `web/Dockerfile` |
| API | `inku-server` / uvicorn とローカルビルドしたネイティブ wheel | ビルド済み CPython ネイティブ wheel を持つ Python イメージの `inku-server` | `server/pyproject.toml`; `server/Dockerfile`; `core/crates/inku-render-python` |
| ネイティブ成果物 | 版固定 Rust と maturin がサーバーパッケージのビルド基盤外で wheel をビルドする。wheel は `inku-pipeline-uniffi` 経由で共有パイプラインとレンダラーの両方を含む | 一時ビルダーが wheel をビルド・監査し、ランタイムイメージには受入済み wheel だけを入れてツールチェーンを残さない | `rust-toolchain.toml`; `core/crates/inku-render-python/Cargo.toml`; `server/Dockerfile` |
| パイプライン設定 | 既定マニフェストは `pipeline_defaults.py` が組み立てる。`INKU_PIPELINE_CONFIG` で明示の JSON マニフェストへ置き換えられる | 同じ | `pipeline_runtime.py`; `pipeline_defaults.py` |
| DB | `INKU_DB_URL` は SQLite URL だけを受理。非 SQLite はエンジン作成前に拒否 | ボリューム上の SQLite を明示 | `persistence/config.py`; `server/Dockerfile` |
| 永続化 | 環境ごとの DB・出力先 | 1 永続ボリューム配下 | Dockerfile と `compose.yaml` |
| 配備 | 環境固有のため本書の対象外 | リリースタグごとに保守者がイメージをビルド・公開する。release ワークフローは公開しない手動のビルド確認 | `.github/workflows/release.yml` |

サーバーの物理所有者は SQLAlchemy/SQLite、Android の物理所有者は Room/SQLite、Apple（macOS / iPad / iPhone）の物理所有者は共有の GRDB/SQLite である。共通なのはファイル名やテーブル名ではなく、[`persistence/README.md`](../../persistence/README.md) と [`persistence/contract.json`](../../persistence/contract.json) が定める言語非依存の論理契約である。サーバー専用の認証・管理テーブルと端末専用のプロバイダー・モデル・キャッシュテーブルはホスト拡張であり、機能の欠落ではない。

FastAPI は版管理付き起動処理が完了するまで通常リクエストを受け付けない。現行レジストリは版とチェックサムだけを検証し、旧版の全件走査を通常起動へ戻さない。受け入れたレジストリ導入前の DB と前版レジストリの DB だけが WAL 安全なスナップショットと単一書込みマイグレーションを通り、失敗時は受付開始せずスナップショットを残す。パイプラインサービスとそのマニフェストは最初のパイプライン要求まで組み立てない。ネイティブ wheel 自体はサーバーの必須ランタイムで、無ければ起動できない。

## 根拠対応

| 図要素 | Evidence ID | 実装 |
|---|---|---|
| Web/API プロセス | `SYS-WEB`, `SYS-API` | `hooks.server.ts`, `api.py` |
| パイプラインワーカープール | `PIPE-HOST`, `API-LIMIT` | `pipeline_api.py:PipelineService`, `pipeline_runtime.py`, `pipeline_defaults.py` |
| 画像の一時預かり | `PIPE-IMAGE`, `API-LIMIT`, `DATA-IMAGE` | `pipeline_images.py` |
| ネイティブ境界 | `PIPE-MACHINE`, `PIPE-RENDER` | `pipeline_candidate.py:PipelineBinding`, `inku-render-python`, `inku-pipeline-uniffi` |
| 保存・サムネイルプール | `API-LIMIT`, `SYS-FILES` | `api_core/state.py`, `rendering.py`, `api_core/thumbnails.py` |
| マイグレーション・バックアップ・ログ | `DATA-MIGRATION`, `SYS-BACKUP`, `SYS-LOG` | `persistence/{migrations,backup,invariants}.py`、`api.py:_db.init_db`（マイグレーション）、`api.py:_lifespan`（バックアップスケジューラ）、`logging_setup.py` |
| Compose | `OPS-COMPOSE` | `compose.yaml`, Dockerfiles |
