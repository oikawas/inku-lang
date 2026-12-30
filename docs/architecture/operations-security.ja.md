# 運用とセキュリティ

## 認証・認可

- ローカル認証が有効な場合、ログインはクライアント識別子とユーザー名をキーにしたスライディングウィンドウのレート制限を通る。
- パスワードはソルト付き PBKDF2-SHA256。存在しないユーザーにもダミーハッシュを計算し、単純なタイミング差を減らす。
- セッショントークンは DB へハッシュ保存され、クライアントは Bearer または `HttpOnly` Cookie で提示する。Cookie は `SameSite=Lax`、secure 属性は環境設定。シングルユーザー構成（`INKU_SINGLE_USER`）ではログイン画面を省いて単一アカウントへ解決できる。
- 権限グループは `admins`、`leaders`、`users` の 3 つで、1 ユーザーが複数に属せる。`_current_user`、`_user_manager`、`_admin_user` でルートを保護し、ガードは所属を 1 本の述語へ尋ねる。`role` 列は所属から導出した写しとして残るが、どの判定も読まない。管理者でないリーダーは自分のユーザーグループの利用者だけを見て管理する。作れるのは `users` だけの利用者で、`group_id` は null も含めて自分のグループ以外へ動かせない（403）。最後の管理者を外す変更は 409 で断る。
- 全ルート（定義上 161、自動ベースライン 160）のうちガードなしは理由付き allowlist 5 パス（`/health`、`/api/info`、`/api/auth/login`、`/api/notices`、`/api/notices/{notice_id}`）だけで、稼働ルートをテストが列挙する。共有パイプラインの `/api/pipeline/*` は各ルートで `_current_user` を要求し、認証済みの利用者を execution・variation・history の所有者として全操作へ渡す。他人の execution や history link は所有者の不一致で見えない。
- ChatGPT でサインインの接続 API は、既存のセッションガードに明示的な有効化・モード・起動・所有者検証を重ねる。HTTP には本人の非秘密状態だけを返し、自己ホスト認証はローカルループバックと暗号化した 1 件の登録情報の受け渡しを使う。Docker Desktop では API コンテナの固定の戻りの番号を PC の `127.0.0.1` にだけ公開するため、届くのはその PC のブラウザだけで、コンテナが自分で戻りを受ける。ホスト専用鍵・単一リフレッシュ所有者・プロファイル／世代固定と通信キャンセルを [接続仕様](../guide/chatgpt-plan.ja.md) に記す。
- クライアントはスナップショット、authority sidecar、effect 結果、資源ポリシー、`render` コマンドを送れない。資源上限はインストールのマニフェストと管理者設定から解決し、作品の保存済み予算は上げられない。保存済み Score も自分の予算を自己申告できず、サーバーが所有する history link を持つ作品だけが保存ポリシーで再演される。
- 画像の入力は `/api/pipeline/images` が受け（32 MiB まで、超えれば 413 `image_too_large`）、画素はそのワーカーのメモリにだけ置く。開始を待つ画像は 15 分で期限が切れ、期限後の開始は `image_missing` で止まる。永続境界と履歴行へ渡るのは参照（形式・画素数・SHA-256・バイト数）と来歴だけで、画像のバイト列は DB にも作品ファイルにも保存しない。画像を送る effect のプロバイダー観測は要求本文の SHA-256 とバイト数だけを残し、プロバイダーの拒否本文も読まない（画像を写し返しうるため）。
- `INKU_DEVELOPER_MODE` が有効なときだけ、要求は `developer_disable_llm_retries`（全 LLM 段を 1 回に限定）、`developer_capture_provider_io`（プロバイダー送受信の原文を記録）、`developer_colors_stage`（既定の配色の段を、保存した設定に段の無い実行にも持たせる）を指定できる。記録は送信前に作れた場合だけ送信し、URL・ヘッダー・資格情報・接続設定・例外文を持たず、同じ所有者だけが `/api/pipeline/executions/{id}/provider-observations` で読む。開発者モード外の指定は拒否する。
- HTTP ミドルウェア層で、リクエスト同時実行数（`ConcurrencyLimitMiddleware`）、DB 書込みロック（`DbWriteLockMiddleware`）、クロスサイト書込み防御（`CrossSiteWriteGuardMiddleware`）、リクエストボディ上限（`RequestBodyLimitMiddleware`、既定 16 MiB・作品パック取込は 256 MiB + 64 KiB）、および描画同時実行数を独立して制御する。
- 端末完結ホスト（Android・Apple）にはサーバー認証層が無く、API キーや ChatGPT OAuth トークンは OS 保護領域（Apple Keychain / Android 暗号化領域）にのみ保存し、プロバイダー通信以外の外部送信を行わない。

```mermaid
flowchart LR
    CLIENT["クライアント\n（Web / CLI）"]

    subgraph MW["HTTP ミドルウェア層（api.py）"]
        CONC["ConcurrencyLimit\n同時処理上限 → 503"]
        WLOCK["DbWriteLock\nSQLite 書込み調停"]
        CSW["CrossSiteWriteGuard\nOrigin / CORS 検証"]
        BODY["RequestBodyLimit\n既定 16 MiB / 作品パック 256 MiB+"]
    end

    subgraph AUTHZ["認証・認可層（api_core/deps.py）"]
        ALLOW{"公開 allowlist\n5パス?"}
        SESS["セッション解決\nBearer / Cookie / INKU_SINGLE_USER"]
        DB[("セッション・ユーザー DB")]
        PERM["権限グループ + 所有者ガード\n_current_user / _user_manager / _admin_user"]
    end

    subgraph DEST["到達先"]
        PUB_EP["公開 5 パス\n/health・/api/info・/api/auth/login・/api/notices*"]
        PROT_EP["保護エンドポイント\n（/api/pipeline/*・履歴・管理 等）"]
    end

    CLIENT --> CONC --> WLOCK --> CSW --> BODY --> ALLOW
    ALLOW -->|"はい"| PUB_EP
    ALLOW -->|"いいえ"| SESS
    SESS <-->|"トークンハッシュ照合"| DB
    SESS --> PERM --> PROT_EP
```

## ワーカー、キュー、保存優先順位

| 所有者 | 容量 | 満杯・タイムアウト時 |
|---|---|---|
| HTTP ミドルウェア | 同時処理リクエスト上限、ボディ上限（既定 16 MiB / 作品パック 256 MiB + 64 KiB） | 503（`Retry-After`）または 413 |
| 描画キャパシティ | 同時描画上限、DB 設定で実行時変更。保存 Score の再演も同じ上限を通る | AI処理後は順番と枠を合わせて最大180秒。再演は順番を最大30秒、枠は待たない。取得できなければ503 |
| パイプラインワーカープール | `max_workers`（既定 4）のスレッド、保持実行 `max_retained_runs`（既定 8）、1 回の実行で進める effect `max_effect_steps`（既定 32） | 保持実行が全て実行中なら 429 `pipeline_capacity_reached`。effect 段数の上限は `pipeline_effect_limit` で止める（再試行の代わりではない） |
| パイプラインエンベロープ | 入力 16 MiB、スナップショット 32 MiB、出力 64 MiB、プロバイダー応答 1 MiB | 上限超過はコアが状態変更前に拒否 |
| 画像の受取 | 1 枚 32 MiB、開始待ち 15 分、画素は実行が終わるまでワーカーのメモリ | 超過は 413 `image_too_large`、期限後の開始は `image_missing` |
| サムネイルプール | spawn した子プロセスのプール（`INKU_THUMBNAIL_WORKERS`）と有界キュー | 受け付けられない・失敗した作品は焼かず、一覧は保存 SVG で描く。書込みは親プロセス |
| 作品ファイル実行器 | ファイル保存ワーカーと有界スロット | DB を守り、ファイル保存ジョブだけスキップ |

## DB バックアップ・ログ・出力

```mermaid
flowchart LR
    API["FastAPI プロセス\n（lifespan / ルーター）"]

    subgraph DURABLE["永続化・バックアップ・プラグイン"]
        DB[("正本 SQLite\n（1ファイル）")]
        SCHED["lifespan スケジューラ\nensure_scheduled_db_backup"]
        BACKUP[("SQLite レプリカ世代\n（ファイル DB のみ）")]
        PLUGINS[("プラグインパッケージ\nINKU_PLUGIN_PACKAGE_DIR")]
    end

    subgraph QUEUES["非同期派生キュー（ベストエフォート）"]
        SAVEQ["作品ファイルキュー"]
        OUTPUT[("作品ファイル\n記述/DDL/Score/SVG/PNG")]
        THUMBQ["サムネイル子プロセスプール"]
        THUMBS[("サムネイルキャッシュ")]
    end

    subgraph LOGS["ログと本人連携"]
        LOGPOL["DB 保存のログ保持ポリシー"]
        LOGFILE[("ローテーションアプリログ")]
        STDOUT["stdout / コンテナログ"]
        CHATGPT["本人用 ChatGPT OAuth\n暗号化移送・専用鍵"]
    end

    API --> DB
    API --> SCHED
    SCHED -->|"期限確認"| DB
    SCHED -->|"SQLite レプリカ"| BACKUP
    API --> PLUGINS

    API --> SAVEQ -.-> OUTPUT
    API --> THUMBQ -.-> THUMBS

    DB --> LOGPOL --> LOGFILE
    API --> STDOUT
    API --> CHATGPT
```

- スケジューラは lifespan が所有し、粗い周期で `ensure_scheduled_db_backup` を呼ぶ。手動バックアップと自動世代は別扱い。
- ファイル DB 以外ではレプリカバックアップを非対応として扱う。
- AI 自動推敲の実行状態を置いた別の SQLite（`<name>-autonomous-runs.db`）は、2026-11-13 からサーバーが開かない。過去の AI 自動推敲による操作記録（`ai_move`）は各子の系譜辺に残り、DB バックアップが写すのは正本 DB の 1 ファイルだけである。
- ログ保持はアプリ自身が実行し、stdout も残す。Compose のデーモンログ上限は別層。
- 共有パイプラインのコンパイラ結果はログへ `pipeline_compiler_outcome` として、診断の件数と、ASCII の短い識別子に限った安全な投影だけを出す。ソース本文、プロバイダー応答、指示文は書かない。
- 出力保存は入力、DDL、Score + メタデータ、SVG、PNG を作る。絶対パスや実運用値は本書へ載せない。

## 公開リポジトリから確認できる配布境界

ローカル開発環境への配備方法は環境固有であり、本書の対象外とする。公開ソースから確認できる責任は次のとおり。

1. 公開ソースは Git が正本である。
2. ルートの `compose.yaml`（ローカルビルド）と `deploy/compose.yaml`（配布イメージ利用）が、`api` / `web` の 2 サービスと `api` 側の永続ボリュームを定義する。
3. Compose のヘルスチェックは `api` サービスに定義され、`web` は `api` の健全状態（`condition: service_healthy`）を待って起動する。
4. `.github/workflows/release.yml` は手動起動（`workflow_dispatch`）のマルチアーキテクチャビルド検証（`push: false`、`outputs: type=cacheonly`）であり、自動公開やタグプッシュ公開は行わない。

## 環境変数名の分類

値は調査していない。構造上確認した名前だけを分類する。

| 分類 | 名前の例 |
|---|---|
| DB・バックアップ | `INKU_DB_URL`, `INKU_DB_BACKUP_DIR`, `INKU_DB_BACKUP_SCHEDULER` |
| 出力・ログ | `INKU_OUTPUT_DIR`, `INKU_OUTPUT_SAVE_WORKERS`, `INKU_LOG_DIR` |
| プラグイン | `INKU_PLUGIN_PACKAGE_DIR` |
| 容量・HTTP | `INKU_MAX_CONCURRENT_REQUESTS`, `INKU_MAX_REQUEST_BODY_BYTES`, `INKU_RENDER_CONCURRENCY`, `INKU_THUMBNAIL_WORKERS`, `INKU_THUMBNAIL_QUEUE_LIMIT`, `INKU_CORS_ORIGINS` |
| パイプライン | `INKU_PIPELINE_CONFIG`, `INKU_DEVELOPER_MODE`, `INKU_LLM_REQUEST_TIMEOUT_SECONDS`, `INKU_LLM_RETRY_ATTEMPTS`, `INKU_LLM_RETRY_BASE_DELAY`, `INKU_LLM_STAGE1_ATTEMPT_TIMEOUT_SECONDS`, `INKU_LLM_STAGE1_TOTAL_TIMEOUT_SECONDS`, `INKU_IMAGE_DDL_MAX_TOKENS` |
| 認証・初期化 | `INKU_SINGLE_USER`, `INKU_BOOTSTRAP_ADMIN_USERNAME`, `INKU_BOOTSTRAP_ADMIN_PASSWORD`, `INKU_SESSION_COOKIE_SECURE`, `INKU_LOGIN_RATE_ATTEMPTS`, `INKU_REDIS_URL` |
| ChatGPT 連携・プロバイダー | `INKU_CHATGPT_*` およびプロバイダーごとの API キー / ベース URL 名（値は対象外） |

## 根拠対応

`API-AUTH`, `API-LIMIT`, `PIPE-HOST`, `PIPE-LIMITS`, `PIPE-IMAGE`, `PIPE-REFINE`, `DATA-IMAGE`, `SYS-BACKUP`, `SYS-LOG`, `SYS-FILES`, `OPS-COMPOSE`。主な実装は `api.py`, `api_core/deps.py`, `api_core/routers/auth.py`, `api_core/routers/users.py`, `security.py`, `state.py`, `pipeline_api.py`, `pipeline_defaults.py`, `pipeline_product.py`, `pipeline_images.py`, `provider_observation.py`, `db.py`, `logging_setup.py`, `compose.yaml`, `deploy/compose.yaml`, `.github/workflows/release.yml`。
