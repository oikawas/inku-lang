# 運用とセキュリティ

## 認証・認可

- ローカル認証が有効な場合、ログインはクライアント識別子とユーザー名をキーにしたスライディングウィンドウのレート制限を通る。
- パスワードはソルト付き PBKDF2-SHA256。存在しないユーザーにもダミーハッシュを計算し、単純なタイミング差を減らす。
- セッショントークンは DB へハッシュ保存され、クライアントは Bearer または `HttpOnly` Cookie で提示する。Cookie は `SameSite=Lax`、secure 属性は環境設定。
- 権限グループは `admins`、`leaders`、`users` の 3 つで、1 ユーザーが複数に属せる。`_current_user`、`_user_manager`、`_admin_user` でルートを保護し、ガードは所属を 1 本の述語へ尋ねる。`role` 列は所属から導出した写しとして残るが、どの判定も読まない。管理者でないリーダーは自分のユーザーグループの利用者だけを見て管理する。作れるのは `users` だけの利用者で、`group_id` は null も含めて自分のグループ以外へ動かせない（403）。最後の管理者を外す変更は 409 で断る。
- 160 ルートのうちガードなしは理由付き allowlist 5 パス（`/health`、`/api/info`、`/api/auth/login`、`/api/notices`、`/api/notices/{notice_id}`）だけで、稼働ルートをテストが列挙する。共有パイプラインの `/api/pipeline/*` は各ルートで `_current_user` を要求し、認証済みの利用者を execution・variation・history の所有者として全操作へ渡す。他人の execution や history link は所有者の不一致で見えない。
- ChatGPT でサインインの接続 API は、既存のセッションガードに明示的な有効化・モード・起動・所有者検証を重ねる。HTTP には本人の非秘密状態だけを返し、自己ホスト認証は Mac のローカルループバックと暗号化した 1 件の登録情報の受け渡しを使う。ホスト専用鍵・単一リフレッシュ所有者・プロファイル／世代固定と通信キャンセルを [接続仕様](../guide/chatgpt-plan.ja.md) に記す。
- クライアントはスナップショット、authority sidecar、effect 結果、資源ポリシー、`render` コマンドを送れない。資源上限はインストールのマニフェストと管理者設定から解決し、作品の保存済み予算は上げられない。保存済み Score も自分の予算を自己申告できず、サーバーが所有する history link を持つ作品だけが保存ポリシーで再演される。
- 画像の入力は `/api/pipeline/images` が受け（32 MiB まで、超えれば 413 `image_too_large`）、画素はそのワーカーのメモリにだけ置く。開始を待つ画像は 15 分で期限が切れ、期限後の開始は `image_missing` で止まる。永続境界と履歴行へ渡るのは参照（形式・画素数・SHA-256・バイト数）と来歴だけで、画像のバイト列は DB にも作品ファイルにも保存しない。画像を送る effect のプロバイダー観測は要求本文の SHA-256 とバイト数だけを残し、プロバイダーの拒否本文も読まない（画像を写し返しうるため）。
- `INKU_DEVELOPER_MODE` が有効なときだけ、要求は `developer_disable_llm_retries`（全 LLM 段を 1 回に限定）、`developer_capture_provider_io`（プロバイダー送受信の原文を記録）、`developer_colors_stage`（既定の配色の段を、保存した設定に段の無い実行にも持たせる）を指定できる。記録は送信前に作れた場合だけ送信し、URL・ヘッダー・資格情報・接続設定・例外文を持たず、同じ所有者だけが `/api/pipeline/executions/{id}/provider-observations` で読む。開発者モード外の指定は拒否する。
- リクエストボディ上限、プロセス全体のリクエスト同時実行数、描画同時実行数を別々に持つ。

```mermaid
flowchart LR
    CLIENT["クライアント"]
    LIMIT["ボディ / リクエスト上限"]
    SESSION["セッション依存"]
    PERM["権限グループ guard"]
    ROUTE["保護エンドポイント"]
    DB[("セッション・ユーザー DB")]

    CLIENT --> LIMIT
    LIMIT --> SESSION
    SESSION -->|"トークン照合"| DB
    DB --> SESSION
    SESSION --> PERM
    PERM --> ROUTE
```

## ワーカー、キュー、保存優先順位

| 所有者 | 容量 | 満杯・タイムアウト時 |
|---|---|---|
| HTTP ミドルウェア | 同時処理リクエスト上限 | 503、`Retry-After` |
| 描画キャパシティ | 同時描画上限、DB 設定で実行時変更。保存 Score の再演も同じ上限を通る | 503、即時拒否 |
| パイプラインワーカープール | `max_workers`（既定 4）のスレッド、保持実行 `max_retained_runs`（既定 8）、1 回の実行で進める effect `max_effect_steps`（既定 32） | 保持実行が全て実行中なら 429 `pipeline_capacity_reached`。effect 段数の上限は `pipeline_effect_limit` で止める（再試行の代わりではない） |
| パイプラインエンベロープ | 入力 16 MiB、スナップショット 32 MiB、出力 64 MiB、プロバイダー応答 1 MiB | 上限超過はコアが状態変更前に拒否 |
| 画像の受取 | 1 枚 32 MiB、開始待ち 15 分、画素は実行が終わるまでワーカーのメモリ | 超過は 413 `image_too_large`、期限後の開始は `image_missing` |
| サムネイルプール | spawn した子プロセスのプール（`INKU_THUMBNAIL_WORKERS`）と有界キュー | 受け付けられない・失敗した作品は焼かず、一覧は保存 SVG で描く。書込みは親プロセス |
| 作品ファイル実行器 | ファイル保存ワーカーと有界スロット | DB を守り、ファイル保存ジョブだけスキップ |

## DB バックアップ・ログ・出力

```mermaid
flowchart TD
    API["FastAPIプロセス"]
    DB[("DB正本")]
    SCHED["lifespanスケジューラ"]
    BACKUP[("SQLiteレプリカ世代")]
    SAVEQ["作品ファイルキュー"]
    OUTPUT[("作品ファイル")]
    LOGPOL["DB保存のログ保持ポリシー"]
    LOGFILE[("ローテーションアプリログ")]
    STDOUT["stdout / プラットフォームログ"]

    API --> DB
    API --> SCHED
    SCHED -->|"期限確認"| DB
    SCHED -->|"SQLiteのみ"| BACKUP
    API --> SAVEQ
    SAVEQ -.->|"ベストエフォート"| OUTPUT
    DB --> LOGPOL
    LOGPOL --> LOGFILE
    API --> STDOUT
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
2. Compose は API / Web の 2 サービスと API 側の永続ボリュームを定義する。
3. Compose は Web と API のヘルスチェックを持つ。
4. タグ時のリリースワークフローが API / Web イメージをマルチアーキテクチャビルドし、タグプッシュ時だけレジストリへ公開する。

## 環境変数名の分類

値は調査していない。構造上確認した名前だけを分類する。

| 分類 | 名前の例 |
|---|---|
| DB・バックアップ | `INKU_DB_URL`, `INKU_DB_BACKUP_DIR`, `INKU_DB_BACKUP_SCHEDULER` |
| 出力・ログ | `INKU_OUTPUT_DIR`, `INKU_OUTPUT_SAVE_WORKERS`, `INKU_LOG_DIR` |
| プラグイン | `INKU_PLUGIN_PACKAGE_DIR` |
| 容量 | `INKU_MAX_CONCURRENT_REQUESTS`, `INKU_RENDER_CONCURRENCY`, `INKU_THUMBNAIL_WORKERS`, `INKU_THUMBNAIL_QUEUE_LIMIT` |
| パイプライン | `INKU_PIPELINE_CONFIG`, `INKU_DEVELOPER_MODE`, `INKU_LLM_REQUEST_TIMEOUT_SECONDS`, `INKU_LLM_RETRY_ATTEMPTS`, `INKU_LLM_RETRY_BASE_DELAY`, `INKU_LLM_STAGE1_ATTEMPT_TIMEOUT_SECONDS`, `INKU_LLM_STAGE1_TOTAL_TIMEOUT_SECONDS`, `INKU_IMAGE_DDL_MAX_TOKENS` |
| 認証 | `INKU_SESSION_COOKIE_SECURE`, `INKU_LOGIN_RATE_ATTEMPTS`, `INKU_REDIS_URL` |
| プロバイダー | プロバイダーごとの API キー / ベース URL 名（値は対象外） |

## 根拠対応

`API-AUTH`, `API-LIMIT`, `PIPE-HOST`, `PIPE-LIMITS`, `PIPE-IMAGE`, `PIPE-REFINE`, `DATA-IMAGE`, `SYS-BACKUP`, `SYS-LOG`, `SYS-FILES`, `OPS-COMPOSE`。主な実装は `deps.py`, `auth.py`, `security.py`, `state.py`, `routers/users.py`, `pipeline_api.py`, `pipeline_defaults.py`, `pipeline_product.py`, `pipeline_images.py`, `provider_observation.py`, `db.py`, `logging_setup.py`, `compose.yaml`。
