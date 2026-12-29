# サーバー設定方法

この文書は管理者向けの設定基準です。環境変数template、現行DB schema、Web管理UI、systemd参照templateを対象にします。v2.15.329（Web Build 1405）を基準にしています。

## 1. 設定の優先境界

設定は三つの境界に分かれます。

1. OS／service設定: `/etc/inku/inku-api.env`、systemd、reverse proxy、filesystem権限
2. 管理者設定: provider接続、公開モデル、制限値、DB backup、artifact、ログ方針、ユーザー管理
3. ユーザー設定: 指示書を書く工程と補完に共通の描画モデル、Visionモデル、UI言語、UIモード、テーマ、文字サイズ、キャンバス、色カタログ、写生、筆致制限を外す、保存先フォルダ、履歴選択動作

API keyの環境変数は初期値です。管理UIでDBへ保存したprovider keyがある場合は暗号化して利用します。ホスト固有情報と秘密をGit追跡文書へ書かないでください。

描画・履歴の再描画とユーザー管理では、入力の誤りや重複は 4xx、予期しない内部の失敗は 500（モデル呼び出しなどでは 502）を返します。例外の型・内容・traceback は応答に含めず、ログで確かめます。これは`INKU_ENV`の値に関わりません。

**環境変数が種を与えるだけの設定があります。**描画の並列度と制限値は、初回起動時に環境変数から初期値を取り、以後はDBの設定が正本になります。環境変数を変えても、既に保存された設定は変わりません。制限値は管理UIか `inku-cli config update`、並列度は管理UIか§2.3のAPIで変更してください。

## 2. backend環境変数

### 2.1 listen、DB、session

| 変数 | 目的 | 既定値 |
|---|---|---|
| `INKU_SERVER_HOST` | `inku-server` CLIのlisten host | `127.0.0.1` |
| `INKU_SERVER_PORT` | FastAPI port | `8100` |
| `INKU_SERVER_RELOAD` | uvicorn reload | `0` |
| `INKU_DB_URL` | SQLAlchemy DB URL | user data dir内SQLite |
| `INKU_SECRET_KEY` | provider key暗号化の直接鍵材料 | 未設定 |
| `INKU_SECRET_KEY_FILE` | 暗号化鍵ファイル | user data dir内`secret.key` |
| `INKU_SESSION_COOKIE_MAX_AGE` | session有効秒数 | 2592000 |
| `INKU_SESSION_COOKIE_SECURE` | Secure cookie | `0` |
| `INKU_MAX_REQUEST_BODY_BYTES` | request body上限 | 16777216 |
| `INKU_MAX_CONCURRENT_REQUESTS` | 同時HTTP request上限 | 64 |
| `INKU_LOGIN_RATE_ATTEMPTS` | login失敗許容回数／window | 10 |
| `INKU_LOGIN_RATE_WINDOW_SECONDS` | login rate window秒 | 60 |
| `INKU_CORS_ORIGINS` | 許可originのcomma区切り | localhostのみ |
| `INKU_LISTEN_HOST` | API の起動バナーに表示する待受アドレス | `0.0.0.0` |
| `INKU_LISTEN_PORT` | API の起動バナーに表示する待受ポート | `INKU_SERVER_PORT`、無ければ`8100` |
| `INKU_API_PORT` | 配布 Compose が API を公開する先（`[IP:]ポート`の形。ポートだけなら全てのインターフェースに公開） | `127.0.0.1:8100` |
| `INKU_VITE_HMR_CLIENT_PORT` | Vite のブラウザ側 HMR ポート。1〜65535 | 未設定 |
| `INKU_ENV` | 起動時に表示する動作モード | `ENVIRONMENT`の値、未設定なら`development` |
| `INKU_ANYIO_THREAD_TOKENS` | 同期処理に使うスレッド数の上限（**調整用**。重い描画の待ちで`/health`などが止まる時だけ上げる。1以上） | `100` |
| `INKU_TIMEZONE` | DB backupの時刻判定などに使うtimezone | `Asia/Tokyo` |
| `INKU_REDIS_URL` | 設定するとrate limitなどの共有状態をRedisへ置く | 未設定（プロセス内） |
| `INKU_THUMBS_DB_URL` | サムネイルを置く派生DBのURL | `INKU_DB_URL`の隣の`thumbs.db` |

`INKU_SECRET_KEY`と`INKU_SECRET_KEY_FILE`を同時に設定した場合は直接鍵を優先します。本番では永続的な鍵ファイルを推奨します。

`INKU_LISTEN_HOST`／`INKU_LISTEN_PORT` は API の起動バナーの表示用です。実際の待受先は [§11](#11-reverse-proxyとcookie) の起動方法ごとの設定で決まります。

`INKU_REDIS_URL`はredis-pyが入っている場合にだけ有効です。設定しなければ共有状態はプロセス内に置かれるので、backendを複数プロセスで動かす構成では設定してください。

配布のweb imageは`/api`をbackendへ中継する際の要求上限`BODY_SIZE_LIMIT`を`257M`にしています。256 MiB の作品パックと multipart の付加情報を通すためです。通常のAPI要求には引き続き`INKU_MAX_REQUEST_BODY_BYTES`が適用されます（既定16 MiB）。

### 2.2 bootstrap admin

| 変数 | 目的 |
|---|---|
| `INKU_BOOTSTRAP_ADMIN_USERNAME` | 初期管理者名 |
| `INKU_BOOTSTRAP_ADMIN_EMAIL` | 初期管理者email |
| `INKU_BOOTSTRAP_ADMIN_PASSWORD` | 初期管理者password |
| `INKU_ALLOW_INSECURE_BOOTSTRAP_ADMIN` | 8文字未満のpasswordを許す。**本番で設定しない** |
| `INKU_AUTH_LOCAL_ENABLED` | ユーザー名とpasswordによるログイン（既定 `true`） |
| `INKU_SINGLE_USER` | 単独利用モード。利用者を1人に定めて自動的にログイン済みにする（**コードの既定 `0`／ソースbuild用`compose.yaml`の既定 `1`／リリースイメージ用`deploy/compose.yaml`の既定 `0`（ログインが要る）**）。**管理者が1人も居ないDBでは働かない** |

passwordが設定され、DBにユーザーがいない場合だけ作成します。8文字未満は拒否されます。初回作成後は秘密を環境から除去します。

空文字は未設定と同じ扱いです。env fileの空欄も、composeの `${INKU_BOOTSTRAP_ADMIN_PASSWORD:-}` 補間が渡す空値も、起動を失敗させません。初回作成後に環境から除去する際は、行を削除しても空欄にしても同じ結果になります。

inkuにはセルフサインアップがありません。アカウントを作れるのは、`admins`または`leaders`グループに属する認証済み利用者による `POST /api/users` だけです。したがって**単独利用モードを off にしたうえで空のDBをbootstrap adminなしで起動すると、誰もログインできないサーバーになります**（単独利用モードが on なら、サーバーが利用者を1人作って自動的にログイン済みにします）。復旧はpasswordを設定して再起動するだけです。bootstrap adminはユーザーが0件のときだけ作成を試みるため、既存アカウントのpasswordが上書きされることはありません。
passwordを忘れた管理者が締め出されたままになることはありません。`inku-admin reset-password` が、サーバー自身の環境の中から1アカウントのpasswordを設定します（配布イメージでは `docker compose exec api inku-admin reset-password --username admin`、ソースからなら `uv run inku-admin reset-password`）。passwordは2度尋ねられ、コマンドラインには置きません。`--password-stdin` を付けると標準入力の1行目から読みます。同じ名前のアカウントが2つあるときは`--user-id ID`で指定します（`--username`とは同時に使えません）。アカウントを指定しない場合は`INKU_BOOTSTRAP_ADMIN_USERNAME`が作った管理者が対象で、無い名前を指定すると在るアカウントを印字します。**これは2つ目の入口ではありません** —— 実行にはコンテナかファイルが要り、どちらも既にDBを含んでいます。v2.13.41から使えます。

### 2.3 artifactと同時実行

| 変数 | 目的 | 既定値 |
|---|---|---|
| `INKU_OUTPUT_DIR` | SVG／JSON／PNG artifact保存先 | user data dir内`outputs` |
| `INKU_OUTPUT_PNG_SIZE` | 自動保存PNGの辺長 | `2160` |
| `INKU_OUTPUT_SAVE_WORKERS` | artifact保存worker数 | `2` |
| `INKU_OUTPUT_SAVE_QUEUE_LIMIT` | artifact保存queue上限 | `32` |
| `INKU_PIPELINE_CONFIG` | pipeline manifest JSONのpath（§2.4） | 未設定なら組込既定 |
| `INKU_RENDER_CONCURRENCY` | 同時Renderer実行上限の初期値 | 2 |
| `INKU_CLIENT_FANOUT_LIMIT` | ブラウザが同時に投げる描画要求の上限の初期値 | `4` |
| `INKU_DB_BACKUP_SCHEDULER` | `0` にすると定期backupのschedulerを起動しない | `1` |
| `INKU_THUMBNAIL_WORKERS` | 保存後の焼き付けを受け持つworker数（**再作成の並列度とは別**。再作成は管理設定の`workers`で決まる）。**v2.13.37から実際に効きます**——それまでは同じプロセスの中で焼いており、ラスタライザが1コアを握るので何本立てても1枚ずつしか進みませんでした | `2` |
| `INKU_THUMBNAIL_QUEUE_LIMIT` | サムネイル生成queue上限 | `64` |
| `INKU_IMAGE_DDL_MAX_TOKENS` | 画像からDDLを書く送信と、記述を読みDDLを書く送信の出力トークン上限 | `16384` |
| `INKU_DB_BACKUP_DIR` | DB backupの置き場 | `~/.local/share/inku/db-backups` |

queue上限時も履歴DB保存を優先し、artifact保存だけをskipします。providerの無料queueによる遅延と、server worker不足を区別してください。

`INKU_RENDER_CONCURRENCY`と`INKU_CLIENT_FANOUT_LIMIT`は**初期値だけを与えます**。以後の正本はDBの設定で、設定画面を`詳細`表示にして現れる`その他（サーバー）`から変更します。CLIの`config update`には並列度の旗がありません。管理者としてログインしたCLIからは次の公開APIを使います。

```sh
inku-cli api GET /api/settings/render-concurrency
inku-cli api PUT /api/settings/render-concurrency --data '{"server_limit":2,"client_limit":4}'
inku-cli api GET /api/settings/render-concurrency
```

サーバー同時描画数を超えた要求は待たずに503で拒否され、クライアントが短い間隔で再試行します。同じアカウントの描画は1件ずつ行い、2件目以降は前の描画が終わるまで最大30秒待ちます（過ぎたら同じ503）。

pipelineのeffect実行poolはこれとは別です。manifestの`host_limits`に`max_workers`（既定4）、`max_effect_steps`（1回のdrainで進めるeffect数、32）、`max_retained_runs`（保持する実行数、8）を指定します。旧`INKU_STAGE_WORKERS`／`INKU_STAGE_QUEUE_LIMIT`ではこのpoolを変更できません。

配布composeは`api` containerのメモリに上限を掛けます（`INKU_API_MEM_LIMIT`、既定`4g`）。極端な図形を持つ描画は1件でGB単位のメモリを使うため、同時描画数を上げるときはこの上限も上げてください。上限を超えると`api` containerだけが止まり、`restart: unless-stopped`で再起動します。

### 2.4 LLM retryとtimeout

| 変数 | 目的 | 実装既定値 |
|---|---|---|
| `INKU_LLM_REQUEST_TIMEOUT_SECONDS` | catalog選択・穴補完policyのattempt／total秒、およびデモ指示・Vision送信の全体の期限 | `120` |
| `INKU_LLM_STAGE1_ATTEMPT_TIMEOUT_SECONDS` | 写生・型を埋める・構図の読み・法則・配色・書く・見比べ・画像から書く・画像との見比べの1試行の上限秒（色カタログと補完には効かない。変数の名は以前の`Stage 1`の名のまま） | `300` |
| `INKU_LLM_STAGE1_TOTAL_TIMEOUT_SECONDS` | 同じ送信の総予算秒（attempt以上へ正規化） | `540` |
| `INKU_LLM_RETRY_ATTEMPTS` | policyの最大試行回数 | `4` |
| `INKU_LLM_RETRY_BASE_DELAY` | policyの試行間待機秒 | `2.0` |

デモ指示と Vision の応答本文は 32 MB が上限です。

配布templateは運用例としてretry値を明示しています。実装既定値とtemplate値を意識して変更してください。

通常pipelineのretryは有限のpolicyで管理します。旧`INKU_STAGE1_HARD_TIMEOUT_SECONDS`／`INKU_STAGE2_HARD_TIMEOUT_SECONDS`／`INKU_SKETCH_HARD_TIMEOUT_SECONDS`はこの制御に使いません。policyが継続を認めない指示書を書く工程（型を埋める・書く）の一般の失敗は`Failed`、補完の失敗は`NeedsUserEdit`として止まります。再試行できない失敗なら予算を使い切る前にも止まります。写生失敗時に補足なしで記述を使うことや、検証して保持できた候補だけを採用する限定fallbackを、一般失敗から定型作品を作る動作と混同しないでください。

#### pipeline manifestを変更する

未指定時は同じsourceの組込manifestを使います。変更する場合は、[導入手順§5](application-install.md#5-backendを準備する)のnative wheel導入を済ませたserver環境で既定をJSONへ出し、必要な値だけ編集してservice userが読める場所へ配置します。

```sh
cd /opt/inku/inku-lang/server
sudo -u inku .venv/bin/python -c 'import json; from inku_server.pipeline_candidate import PipelineBinding; from inku_server.pipeline_defaults import default_manifest; print(json.dumps(default_manifest(PipelineBinding()), ensure_ascii=False, indent=2))' > /tmp/inku-pipeline.json
sudo install -o root -g inku -m 0640 /tmp/inku-pipeline.json /etc/inku/pipeline.json
sudo editor /etc/inku/pipeline.json
```

環境ファイルに`INKU_PIPELINE_CONFIG=/etc/inku/pipeline.json`を設定し、API serviceを再起動すると読み込まれます。manifestは差分ではなく完全なJSONです。指定した場合、上の環境変数から既定値を再生成せず、ファイル内の`pipeline.stage1_retry`、`pipeline.catalog_retry`、`pipeline.hole_retry`（`attempt_timeout_ms`／`total_timeout_ms`／`retry_delay_ms`はミリ秒の10進文字列）と`host_limits`を使います。認証情報は書きません。

追加の構造上限は`pipeline.compiler.hard_resource_policy.budget.maximum`と`pipeline.compiler.operational_resource_budget.maximum`の両方へ明示します。既定は`logical_objects=4096`、`template_nodes=128`、`anchor_instances=4096`、`transform_instances=4096`、`placement_instances=64`、`fill_instances=64`です。§5.1の四つの既存上限はDB／要求からmapされるので、manifestだけでその値を変更しません。保存済みの実行・派生は保存したpolicyを保持します。source更新時は新sourceから既定を出し直して変更点を確認してください。

### 2.5 層とプラグイン

| 変数 | 目的 | 既定値 |
|---|---|---|
| `INKU_PLUGIN_PACKAGE_DIR` | 管理者がWebから追加したプラグイン（package）の置き場 | `~/.local/share/inku/plugin-packages`（Dockerは`/data/plugin-packages`） |
| `INKU_OKUGAKI_MODEL` | 奥書の読み手モデルの既定 | vision対応モデル |
| `INKU_OKUGAKI_CACHE_TTL_SECONDS` | 奥書cacheの保持秒数 | `1800` |
| `INKU_OKUGAKI_CACHE_MAX_ENTRIES` | 奥書cacheの最大件数 | `256` |
| `INKU_DEVELOPER_MODE` | 開発者向けの追加表示 | 未設定 |

設定の`プラグイン`は、語彙プラグインを追加・削除し、有効・無効と語の一覧（名前・別名・表記・注釈・例・見本の絵）を見る画面です。

- `プラグインを追加`で v2 のファイル（`inku.plugin-package.v2` JSON または PNG を含む zip。[作成ガイド](../../PLUGIN.ja.md#51-web-からプラグインのファイルを追加する)）を選ぶと、Server が形・定義・日英の例文を描く三つの検査をします。通ったファイルだけ追加できます。同じ id なら置き換えられます。
- 追加した語は新しい作品と歳時記に入り、note が型を埋める工程（下絵）の提示にも使われます。保存済みの作品は保存した定義で再演できます。
- 語ごとに`絵を差し替える`でPNGを上げると、歳時記の絵をその画像にできます。`元の絵に戻す`で、zipの絵か例文から描いた絵に戻ります。置き換えても、差し替えた絵は残ります。
- `書き出す`で、定義・note・例文と今の絵をまとめた v2 zip を保存できます。
- 追加したプラグインは無効にも、削除にもできます。
- 同梱の `Nature.leaves` は core が持つ v2 ファイルです。設定から無効にできますが、削除と絵の差し替えはできません。旧 v1 ファイルは拒否理由とともに一覧へ出ます。

同梱の葉は `INKU_PLUGIN_PACKAGE_DIR` に依存しません。管理者が追加したファイルだけをこの置き場から読みます。

### 2.6 provider

| Provider | API key | Base URL |
|---|---|---|
| OpenAI API Platform | `OPENAI_API_KEY` | `OPENAI_BASE_URL` |
| Anthropic | `ANTHROPIC_API_KEY` | `ANTHROPIC_BASE_URL` |
| Gemini | `GEMINI_API_KEY` | `GEMINI_BASE_URL` |
| NVIDIA NIM | `NVIDIA_API_KEY` | `NVIDIA_BASE_URL` |
| Ollama | `OLLAMA_API_KEY` | `OLLAMA_BASE_URL` |
| Ollama Cloud | `OLLAMA_CLOUD_API_KEY` | `OLLAMA_CLOUD_BASE_URL` |

providerのBase URL、key、公開モデルは管理UIからも設定できます。keyをDBへ保存する場合は`enc:v1:`形式で暗号化します。

ChatGPT でサインインを使う自己ホストの構成では、次の変数を使います（使い方は[ChatGPT でサインインのガイド](../../docs/guide/chatgpt-plan.ja.md)）。

| 変数 | 目的 | 既定値 |
|---|---|---|
| `INKU_CHATGPT_PLAN_ENABLED` | ChatGPT でサインインを有効にする（`1`・`true`・`yes`・`on`で有効） | 空（無効） |
| `INKU_CHATGPT_SELF_HOSTED` | 自己ホストのServerとして扱う（同じ値で有効） | 空（無効） |
| `INKU_CHATGPT_AUTH_DIR` | ChatGPTの認証情報の置き場 | `~/.config/ddl-server/chatgpt`（コンテナは`/data/chatgpt`） |
| `INKU_CHATGPT_HELPER_TARGET` | `container`にすると、接続開始の応答に`helper_target`（ヘルパーの接続先がコンテナ）を付ける | 未設定 |

## 3. DBとmigration

### 3.1 SQLite

DBの整理と実行記録の保存期間は[§3.4](#34-dbの整理と実行記録の保存期間)にあります。

```sh
INKU_DB_URL=sqlite:////var/lib/inku/inku.db
```

サムネイルの再作成が同時に焼く数は、管理設定の`workers`（1〜16、既定4）で入れます。**環境変数ではありません**——コア数は機械に訊かないので、入れる人が機械の実際の割り当てを知っている必要があります（コンテナでは母機のコア数が答えになりません）。

サムネイルは正本DBには入らず、隣の`thumbs.db`へ入ります。捨てても正本は壊れず、一覧は作品のSVGから描き直します。

**保存後の焼き付けは子プロセスで走ります**（v2.13.37）。**焼いているあいだもサーバーは他の要求に答えます**——それまでは同じプロセスの中で焼いており、ラスタライザがそのあいだ1コアを握り続けるので、重い作品を保存すると他の要求が数秒止まることがありました（実測: 1つの要求が4.65秒止まり、いまは最も遅い要求で255ミリ秒）。**焼き付けそのものは速くなっていません。**止まらなくなっただけです。

**⚠ サーバーを起動してから最初の1枚だけ、子プロセスの立ち上がりを待ちます**（実測0.32秒）。2枚目からは払いません。**軽い作品はごくわずかに遅くなります**（実測7.2→12.4ミリ秒）——SVGを子へ渡してPNGを受け取る往復のぶんです。**サムネイルは表示を速くするための控えなので、遅れても一覧は作品のSVGから描きます。**

**サムネイルの幅（256pxとhidpiの512px）で焼くときは、同じ道具で続けて引かれた痕の質感を塊ひとつへ畳んでから焼きます**（v2.13.33）。**保存されているSVGは1バイトも変わりません。**畳むのは焼くときだけです。掛かる回数は減りますが掛かる面積は増えるので、得になるのは幅が小さいあいだだけで、PNG書き出しの既定2160pxやブラウザの表示幅では畳みません。**⚠ 既に焼かれているサムネイルは焼き直されません** —— 陳腐化の判定は保存済みSVGのhashで行っており、そのSVGが動かないためです。速くなるのはこれから焼くぶんと、管理UIからの明示的な再作成だけです。

SQLiteはServerが対応する唯一の正本DBです。`INKU_DB_URL`はSQLite URLだけを受け付け、非SQLite URLはSQLAlchemy engine作成前に拒否します。履歴検索はFTS5を使用し、利用できない環境では`LIKE`へfallbackします。

起動時はversion付き`schema_migrations` registryを確認します。fresh DBではcurrent metadataと必須rowを作成し、registry済みDBではversion・name・checksumを検証するだけです。registry導入前のDBは、既知のschema fingerprintとFTS状態に一致する場合だけ、SQLite-native snapshotを作成してwriter lock内で一度だけmigrationします。未知のbaseline、checksum不一致、partial FTSは変更せずfail closedします。

### 3.2 Migrationとbackup境界

受入済みlegacy DBのmigration前snapshotと、管理設定から作るmanual／scheduled replicaはどちらもSQLite file boundaryを使います。registry済みDBに同じmigration／backfillを毎起動繰り返す仕組みではありません。DB URLを含む環境ファイルはrootとservice groupだけが読める権限にしてください。

### 3.3 履歴、系譜、同一性

DBは次を分離して保存します。

- description hash: 正規化した記述の同一性（`dh1:`）
- render hash: Renderer出力editionの同一性（`rh3:`。`rh2:`は旧版で、保存済み作品のために残っています）
- history ID: 通常履歴項目
- lineage node ID: 制作過程のnode

`rh3`のcanonical payloadは、Score、`render_seed`、`render_wild`、render engineのIDと版、色カタログIDです。`composition_seed`とBuild番号は含みません。**payloadの鍵名は同一性の材料なので、表示上の都合で改名しないでください。**改名すると保存済み作品のhashが全部作り直しになります。

系譜は明示的な制作操作だけで接続します。類似、同一記述、時刻からedgeを推測しません。通常履歴を完全削除しても、系譜の経路を保つためcontent-free tombstoneが残る場合があります。その作品から推敲した作品が残っていても、削除した作品の側の記述と指示書はDBから消します（同じ下書きから保存した別の作品がある場合と、保存の後に書き進めた下書きは残ります）。推敲した作品が自分の記述や指示書、記録として持つ分は残ります。

### 3.4 DBの整理と実行記録の保存期間

管理者の`DB設定`の`データベースの管理`では、`データベースを整理`（SQLiteのVACUUM）を明示的に実行できます。確認のあと、実行中は書き込みを停止し、終わると`整理前 …、整理後 …`の容量を表示します。`実行の記録の保存期間（日）`は1〜36500の整数で、空欄なら無期限（既定）です。`保存期間を保存`で日数を保存すると、確認のあと、その場で期間を過ぎた完了済みの実行・provider観測の記録だけを削除します。その後も日数が保存されている間は、定期backupのschedulerが日に1回、同じ記録を削除します（`INKU_DB_BACKUP_SCHEDULER=0`では保存した時の削除だけです）。作品・系譜・リンク・実行中の記録は残します。

APIは次のとおりです。

| API | 内容 |
|---|---|
| `POST /api/settings/database/vacuum` | 整理を実行し、`before_bytes`・`after_bytes`を返す。別の復元・整理が走っていると400 |
| `GET`／`PUT /api/settings/execution-retention` | 保存期間（`retention_days`は1〜36500、`null`で無期限）を読む・保存する。日数を保存した時にその場で削除し、その後は日に1回削除する |

## 4. 認証、権限グループ、scope

| 権限グループ | 権限 |
|---|---|
| `admins` | provider、server、DB、log、ユーザー／group管理 |
| `leaders` | 所属scope内のユーザー管理 |
| `users` | 生成と自分の履歴・設定管理 |

管理者は`設定`の`ユーザー管理`で利用者の作成、所属・権限グループと他の利用者のpasswordの変更を行えます。対象を選び、`ユーザー変更`の`新しいパスワード`へ入力して保存します（**他の利用者を再設定するときは、現在のpasswordは要りません**）。管理者が自分自身のアカウントのpasswordを変えるときは`現在のパスワード`が要ります。`ユーザー管理`は`admins`と`leaders`に表示されます。`leaders`には自分の組織グループの通常利用者だけが現れ、その作成・編集・削除を行えます。passwordの変更には、対象の利用者の現在のpasswordが要ります（欄名は`対象ユーザーの現在のパスワード`。現在のpasswordを要らないのは、`admins`が自分以外の利用者を再設定するときだけです。欄は新しいパスワードを入力したときに現れます）（権限グループと組織グループの選択、組織グループの管理は`admins`だけ）。利用者が自分で変えるときは`プロフィール`から現在と新しいpasswordの両方を入れます。**管理者が1人だけで、その人が忘れた場合はこの道が使えません** —— 戻り道は2.2の`inku-admin reset-password`です。

passwordを設定し直すと、そのアカウントのほかのsessionは終わります。管理者の再設定と`inku-admin reset-password`はすべてのsessionを、本人の変更は変更した画面のsessionを残してほかを終わらせます。

**最後の`admins`は、管理者から外すことも削除することもできません**（409）。先に別の利用者を`admins`にしてください。ローカルログインを止める設定（`inku-cli config update --local-auth false`）も409で断られます。ほかのログインの方法が無く、ローカルログインが唯一の入口だからです。

1人の利用者は複数の権限グループに属せます。両方を持つ場合は強い側が効きます（`admins`と`leaders`を持つ利用者は`admins`として通ります）。ユーザーgroup（組織のまとまり）は権限グループとは別で、1人1つのまま権限とは独立に動きます。

**何ができるか（上の表）と、何が見えるかは別の軸です。** 作品の既定の見える範囲は所属が決めます。

| 権限グループ | 既定で見える作品 |
|---|---|
| `admins` | すべて |
| `leaders` | 自分の組織グループのもの |
| `users` | 自分のもの |

そこへ**作品ごとの共有が足されます**。持ち主（と`admins`）は、作品を1件ずつ相手を選んで渡せます。権限は`read`（開ける）と`write`（星付け・ごみ箱・削除もできる）の2つです。**読めることは渡せることではありません** —— 共有された側がさらに他人へ渡すことはできません。

生成、履歴、系譜、設定APIは認証と可視範囲を確認します。**⚠ v2.12.2から、系譜は持ち主をまたぎます** —— 読める他人の作品を親にでき、群の根を継ぐので、**同じ群でも見える節点の数は見る人によって違います**。読めない節点は本文を伏せた札として返り、削除済み（`deleted`）と非公開（`not_permitted`）を別の語で区別します。受け入れ試験には、**共有していない作品が他人に返らないこと**と、**共有した作品が確かに相手に返ること**の両方を含めてください。**設定に共有はありません**（個人設定は本人のみ、グローバル設定は`admins`のみ）。

## 5. モデルと言語

### 5.0 Web UIの設定経路

アプリのレールにある`設定`を開くと、画面上部の`標準`／`詳細`切替と、左側の群ごとのページの並びが表示されます。この切替は設定画面だけの表示量を決めるブラウザごとの選択で、制作画面の`UIモード`とは別です。`標準`では日常の項目を表示し、`詳細`では`プラグイン`、`その他（サーバー）`、`制限値`、`未読語台帳`も表示します。権限のない管理項目は表示も操作もできません。

| 群 | 主な項目 | 保存範囲 |
|---|---|---|
| `表示` | `表示と操作`（文字サイズ、詞書の表示位置、UIモード、履歴帯に添える情報）、`展示` | 文字サイズとUIモード等は本人の設定。文字サイズは直ちに反映される。`展示`はこのブラウザだけの設定 |
| `制作` | `描画デフォルト`、`例文`、`デモ`、`書き出し` | 描画デフォルトと例文は本人の設定（アカウントに保存）。そのページの画像の来歴とバッチの再試行の回数は、このブラウザだけの設定。書き出しの保存先は選んだブラウザだけ。PNG保存テンプレートは本人のPNGメニューへ適用 |
| `接続と管理` | `ChatGPT`、`モデル設定`、`ユーザー管理`、`DB設定`、`ログ保存`、詳細時の`その他（サーバー）`と`制限値` | `ChatGPT`は本人のサインインが有効な構成だけ（本人用の`モデル設定`も開ける）。`ユーザー管理`は`admins`と`leaders`（自分の組織グループの通常利用者だけ）、ほかは`admins`のみ |
| `拡張と詳細` | 詳細時の`プラグイン`と`未読語台帳` | どの利用者も開ける |

`描画デフォルト`は、入力タブごとの始めの描画条件（描き方・位置の書き方・写生・構図・工程の語・筆致制限・色カタログ・キャンバス・モデル）です。`画像`と`画像フォルダ`にあるのは、色カタログ・キャンバス・画像を読むモデルだけです。利用者が保存するまでは、配布物の既定値（`core/crates/inku-pipeline/data/release-defaults.json`。公開のリリースのたびに確かめる）を使います。描画モデル・Visionモデル・色カタログのどれかを設定に保存したことのある利用者には、前の既定値（同じ場所の`legacy-draw-defaults.json`）に、本人の選んだ物を重ねた値を使います。どちらも、文字サイズなどほかの設定を保存しても変わりません。旧い利用者ごとのキャンバス（plugin storage の`canvas-aspect`）は引き継がず、次に設定を保存したときに消します。配布物の既定値では、まだ保存していない利用者の`記述`と`記述のバッチ`で構図・法則・配色が有効です。

Web では変更のたびに保存します。成功したときは何も出ません。失敗したときだけ、そのタブの欄の下に「デフォルトを保存できませんでした。」と出て、`もう一度保存`で保存し直せます。

`モデル選択`は描画モデルとVisionモデルを選ぶ画面で、開いた場所の用途のモデルだけを表示します。制作画面の入力タブから開いて選んだモデルは、その入力タブの今の選択で、設定には保存しません。`描画デフォルト`の`変更`から開いて選んだモデルは、そのタブの既定として保存します。描画には両段で同じモデルを使います。一方、管理者の`モデル設定`は接続サービス、Base URL、暗号化して保存するAPI key、利用者に見せるモデル、LLM／Visionの用途を管理します。接続を追加・変更しただけでは、モデルを利用者へ見せるための選択まで済んだことにはなりません。

キーが必要で未設定の接続先は「接続設定」が開いた状態で表示されます。開閉は変更できます。描画画面の案内から「接続設定を開く」を押すと、該当する接続先を開きます。

管理者が公開モデルを変更する手順は次のとおりです。

1. `モデル設定`で接続サービスを選び、`ユーザーに公開するモデル`の`モデル選択`を開きます。
2. 検索と絞り込みで対象を探し、公開するモデルにチェックを付けます。`表示中を全て選択`は、現在の絞り込み結果のうち、一覧と開いている折りたたみに見えているモデルだけに作用します。`提供終了`のモデルは選ばれません。
3. `保存`で反映します。保存せず閉じる場合は`キャンセル`を使います。未保存の変更がある間は`モデルリスト取得`を実行できないため、先に保存または取り消してください。

モデルは「提供中」と「提供終了」でまとまります。`提供終了`のモデルは一覧の下の折りたたみ（`提供終了（n）`のように件数を付け、初めは閉じています）に入り、選べません。提供中のモデルには、まとまりを作らず、札をバッジとして付けます。バッジは`計測済`と`未計測`の2つで、計測した値を1つでも持つモデルが`計測済`、1つも持たないモデルが`未計測`です。どちらのモデルもチェックを付けて公開できます。`提供終了`のモデルには、終了日があれば札に添えます。一覧の行にはモデルの札をすべて出します。検索と絞り込みは折りたたみの中も数えます。モデルの評価と札は共通 core に取り込んだモデル情報の正本（`model_catalog.json`）から来ます。正本が新しくなると、管理者が手直しした評価も正本の値に戻ります。Ollama Cloud（ollama.com）は一覧だけでは提供終了が分からないので、`モデルリスト取得`のたびに、一覧の各モデルについて`/api/show`を設定したAPIキーなしで1回ずつ呼んで確かめます。HTTP 410が返ったモデルには`提供終了`の札が付きます。それ以外の答え（混雑・時間切れなど）では何も変えず、前の札のままです。有料プランに限った札はありません。モデルの数だけ呼ぶので、取得に時間がかかることがあります。

公開しなかったモデルと、接続サービスの一覧に無いモデルは、`admins`以外の利用者がAPIやCLIで名指しても呼ばれず、403で断られます（生成では`model_not_offered`）。モデルはサーバーのAPIキーで呼ばれるため、公開の選択は利用者の費用の範囲でもあります。developer modeで隠れる接続サービスのモデル（組み込みのStage既定を含む）は、公開を外していなければ呼べます。`admins`は公開前に試せるよう、構成済みのどのモデルも呼べます。

管理者はモデル一覧でモデルの`モデル詳細`を開き、評価を編集できます。星は2種類あり、どちらも★★★・★★☆・★☆☆の3段階と`N/A`から選びます。`LLMの速くて安い度`・`Visionの速くて安い度`は速さと費用の釣り合いで、`描画力`は描いた画の出来です。3段階は内部で5・3・2として保存します。概算コスト（USD。LLMは描画1回、Visionは画像1枚あたり）と実測の平均秒数、速度ラベル（平均秒数の無いモデルのために残しています）、評価コメント（日本語・英語）も入力できます。`計測済`のモデルの値は、2026年12月2日と5日の調査（速さ・費用の計測と、作者と Fable による描画力の評価）から入っています。`未計測`のモデルは星が`N/A`で、平均秒数・コメントは空です。概算コストは、値の無いモデルでは欄に`N/A`と出ます。ただし無償のプロバイダー（NVIDIA NIM）と手元で動くプロバイダー（Ollama・Mac local LLM の MLX・Android の LiteRT-LM）のモデルと、Gemini API の Gemma のモデル（有料の枠が無く、無料の枠だけ）は、値が無ければ概算コストを0として持ち、欄に`無償`と出します。Gemini API のほかのモデルと Ollama Cloud のモデルは`N/A`のままです。この0は計測の値ではないので、`未計測`の札は変わらず、保存しても書き込まれません。

利用者の`モデル選択`の画面では、各モデルのボタンにモデル名と、`速くて安い度`の星・`描画力`の星（どちらも3段階。LLMの用途のとき。Visionの用途では`速くて安い度`だけ）が出ます。評価の無い`未計測`のモデルの星は`N/A`です。`提供終了`のモデルは選べません。マウスを重ねても評価のカードは出ません。概算コスト・平均秒数・評価コメントは、管理者の`モデル設定`の`モデル詳細`でだけ見られます。保存されている5段階の値は、4〜5を★★★、3を★★☆、1〜2を★☆☆と読みます。

**ChatGPT でサインイン。** 利用者本人がChatGPT でサインインできる構成では、利用者は`モデル設定`の`ChatGPT でサインイン`で本人のモデル一覧を取得し、公開するモデルと`LLM`／`Vision`の用途を選んで保存します。公開かつLLMのモデルは描画に、公開かつVisionのモデルは奥書に、「ChatGPT でサインイン」として候補へ出ます。モデルの評価（速くて安い度・描画力・札・概算コスト・平均秒数・速度ラベル・コメント）は、ほかの提供元と同じ形でモデル情報の正本に置きます。値はOpenAI APIの同じIDのモデルの値を写したもので、ChatGPT でサインイン独自の測りはありません。管理者の手直しは`PUT /api/settings/models`の`providers.chatgpt.models`で保存します（各要素はそのモデルの評価を丸ごと置き換えます）。評価の欄は管理者にだけ出ます。本人の公開と用途の保存（`PUT /api/me/chatgpt/models/settings`）は評価を受け取らず、`model_metadata`を送ると422で断ります。用途が残らないモデルと提供終了のモデルは公開できません。接続・移送・復旧は`docs/guide/chatgpt-plan.ja.md`を参照してください。

**ChatGPT でサインインの接続。** 接続は利用者ごとに1つです。認証情報の置き場（`INKU_CHATGPT_AUTH_DIR`）には利用者ごとに暗号化したファイルが1つあり、その利用者の登録は1つに整えられます。`設定`の`ChatGPT`は、接続の状態の名と、その状態の操作を1つだけ出します。新しい登録は、自己ホストでは`inku ChatGPTで接続`、同じPCでは`ChatGPTにサインイン`で接続します。状態ごとの操作は次のとおりです。

| 状態 | 出る操作 |
|---|---|
| 接続済み | 無し |
| プラン利用の許可が無い | `プラン利用を許可`（許可を求めてサインインし直す） |
| 利用枠の上限で止まった | `利用枠を確認して再試行` |
| 別のアカウントに替わった | `新しい登録でサインイン` |
| そのほか（未接続など） | `ChatGPTにサインイン`（自己ホストでは`inku ChatGPTで接続`） |

ChatGPT の設定で外された登録は、サインインし直すと「別のアカウントに替わった」として扱われて`新しい登録でサインイン`が出ますが、ページが接続済みと出ているあいだは外されたことに気づかないので、先に`サインアウト`してからサインインしてください。

`サインアウト`は、この操作とは別に、トークンを持っている時（接続済み・利用枠で止まった時）だけ離れた所に出ます。押すと`サインアウトする`の確かめが出て、確かめてから行います。`やめる`で取り消せます。トークンを持っている間や、アカウントが替わった後は、ChatGPT の設定で inku の接続を外せることも出ます。

自己ホストでは、`inku ChatGPTで接続`・`プラン利用を許可`・`新しい登録でサインイン`がこのMacの専用アプリ「inku ChatGPT」を開きます。押すとChromeやBraveがウィンドウの上に「inku ChatGPT を開きますか？」の確認を出すので、`inku ChatGPT を開く`を押してください（設定の画面が暗く覆われるので見落としやすい位置です）。開かない場合は、画面に出る`inku ChatGPTをもう一度開く`で開き直せます。専用アプリで接続を終えてWebのページへ戻ると、ページが接続状態を読み直します。ボタンを押しても専用アプリの確認画面が出ない場合は、アクティビティモニタで「inku ChatGPT」を終了してから（Dockには出ません）、もう一度押してください。

| 工程 | 役割 |
|---|---|
| 写生 | 任意。記述を残し、場所と光を自然文で補う（`言葉で描く`では記述の読み） |
| 指示書を書く工程 | `型で描く`は型を埋め、構図の読み・法則・配色を通る。`言葉で描く`は書いて見比べる（構図・法則・配色は札で）。`画像から描く`は画像から書いて見比べる |
| 補完 | 未読部分・穴を補い、可視DDLの変更が必要なら作者承認を待つ |
| compile | 確定したDDLと名前空間付き語の定義を決定的に解決し（中間フィルタを含む）、Scoreとresource検査へ進める。書かれていない関係は追加しない |
| Renderer | ScoreをSVGへ演奏 |

描き方ごとの工程の順は「画像の作成方法」の冒頭の表を参照してください。以前の文書や保存済み記録の`Stage 0.5`は写生、`Stage 1`は指示書を書く工程、`Stage 2`は補完、`Stage 1.5`は中間フィルタです。旧Stage 1.5／coerceの名称や値が保存済み記録に残ることと、現行生成で隠れた意味補修を行うことは別です。

写生の現行選択は`なし`／`あり`です。APIとCLIの要求の既定は`なし`で、Webの配布物の既定値では`記述`と`記述のバッチ`が`あり`です。`あり`でも元の記述を置き換えず、その横に場所と光を補います。写生が失敗した場合は補足なしで進み、`sketch_state`へ`fallback`を記録します。使わなかった作品は`off`、この列より前の作品は値を持ちません。**値がないことは`off`ではありません。**旧作品の`fine`／`coarse`と粒度の記録は互換用に保持し、現行写生には使いません。各段の詳しい意味はSPECを参照してください。

通常生成の`instruction_lang`はWeb UIから常に`auto`です。serverは入力から日本語／英語を判定し、判定材料がないときだけ`ui_lang`へfallbackします。APIは互換性と比較実行のため`auto`、`ja`、`en`を受け付けます。

解決結果は`instruction_lang_requested`、`instruction_lang_resolved`、`ui_lang`へ記録します。これらは現行render hash canonical payloadへ含めません。

### 5.1 制限値

管理UIの`詳細`→`制限値`または`inku-cli config update`で既存の九つの値を保存できます。通常pipelineでは次の四つだけをcompilerのhard resource policyとoperational budgetへmapします。両段のpromptへ九つ全部を注入する設定ではありません。

| 群 | 値 | 既定 | 現行resource dimension |
|---|---|---|---|
| 描画量 | `max_expanded_primitives` | 400 | `primitive_marks` |
| | `max_expanded_per_instruction` | 240 | `maximum_per_template_primitive_marks` |
| 安全上限 | `max_instructions` | 64 | `object_templates` |
| | `schema_count_max` | 2000 | `maximum_resolved_count` |

残る`literal_count_threshold`（240）、`represented_count_min`（80）、`represented_count_max`（120）、`ddl_count_max`（1000）、`ddl_count_max_grid`（2000）は旧Score・設定の互換用です。保存時の正規化は続きますが、通常pipelineの数の意味を変更する設定ではありません。canonical countを保持し、上限を事前検査します。旧作品・旧Score経路の記録と互換処理は保持します。

追加の六つのstructural resource上限は§2.4のmanifestで設定します。これらと四つのmapを合わせたpolicyは保存した実行・派生へ継承されます。

**`描画量`の墨の数の欄には、その本数がおよそ何メガバイトかを添えて表示します**（v2.13.32）。1本あたりのバイトはサーバーが測った値を送っており、細い筆致と太い筆致の幅で示します（既定の400本でおよそ0.1〜3.5 MB）。ほかの欄には出ません。それらは指示ごとの上限、可読性の閾値、打ち間違いの番人であって、ファイルの大きさを決めていないからです。

**作品を描き直すときは、その作品の行に記録された値が使われます**（v2.13.31）。設定を下げても、既に描かれた作品は描かれたときの数のまま出ます。記録を持たない古い作品でだけ今日の設定が使われ、**どちらで描いたかは応答が名乗ります**（`render_limits_source` ＝ `work` / `settings` / `work_unrecorded`）。**注文の側は 1 枚のあいだ値を下げられますが、上げられません** —— 要素ごとに現行の設定と小さいほうが採られます。

旧Scoreの描画など、上限により墨を落とす互換経路では`render_limit_notes`に上限名を記録します。通常pipelineのresource検査を、無条件に墨を減らして成功させる処理とは読まないでください。

**`SVG上限`（`max_generated_svg_mib`）は、新しく生成するSVGを保存するときの安全上限です**（2026-10-12）。既定・推奨は12 MiBで、1〜32 MiBで保存できます。通常描画・再描画・ストリームに共通で、描画を始めたときのサーバー設定を使います。超えたときは、その作品を保存も返却もせず、「SVGが設定上限（n MiB）を超えたため、この作品は保存されませんでした。」と表示します。プロンプトには入らず、作品ごとにも記録されず、保存済みの作品の表示には効きません。管理UIか `inku-cli config update --limit-max-generated-svg-mib N`（1〜32）で変えます。

**制限値は安定性、データ量、機種性能のための定数ガードです。**記述にないものを足すためにも、記述にあるものを引くためにも使いません。

## 6. Rendererと再現性

`render_seed`はタッチ、`composition_seed`は配置を決めます。読み取りの推敲の識別子だった`interpretation_seed`は、Stage 1に入らず記録されるだけだったので、2026-10-14に要求から外しました。前の作品の値は記録として表示します。render engine 23以降、配置は`composition_seed`が決め、省略したときだけ`render_seed`に従います。判定は`is not None`なので、`0`は「指定なし」ではなく0というseedです。言葉からseedを作る`seed_text`（言葉でタッチを変える）は2026-10-14に削除しました。要求に書いても読みません。前に保存した作品の`seed_text`は記録として表示するだけで、描き直しには保存した`render_seed`を使います。

変奏は廃止しました。旧seed・強度・focusのDB欄と保存済み値は保持しますが、新規作品へ書きません。新しい組み立ての設定は`stage15_variation`を送らず、保存済み設定も次の実行へ渡すコピーからだけその欄を外します。DBの移行は行いません。

APIのJSONの応答は、`render_seed`と`composition_seed`を10進の文字列（`"1553303611486672067"`）で返します。seedは64bitになることがあり（前に`seed_text`から作ったseedなど）、JavaScriptの数では正確に持てず、丸めたseedを送り返すと別の絵になるためです。seedは受け取ったまま送り返してください。要求は数と10進の文字列のどちらも受けます。

`render_wild`は作品全体に効き、`rh3`の材料に入ります。同じScore・同じseedでも、筆致制限を外したかどうかが違えば別のeditionです。

履歴再現では保存済みScore、色カタログ、キャンバス、seed、render engine versionを使用します。engine変更後のbit一致を保証するのではなく、version情報を監査可能にします。

## 7. artifact保存

履歴DBが正本です。artifactは再構築可能な副産物です。

この設定はサムネイルとは無関係です。artifact保存を止めていても一覧のサムネイルは焼かれます。

```text
<output_dir>/<user_id>/YYYY-MM-DD/YYYYMMDD_HHMMSS_<history_id>...
```

保存対象とqueue設定は、設定画面を`詳細`にした`その他（サーバー）`から変更できます。同じ画面の`記述の詩型・形式の判定`で、記述欄の下の日本語の詩型（音数）と英語の形式（行数・音節）の判定を、それぞれ切れます（既定は両方オン）。同じ画面の`画像のアップロードの警告`で、画像から描くとき（画像タブとバッチタブの画像の側）に、ログインのあと最初の1回だけ、画像データがAIにアップロードされ、指定したモデルとそのプロバイダの規約に従って扱われることを警告するかを選べます（既定はオン。すべての利用者に効きます）。同じ画面の`DB への書き込み`で`書き込みをロックする`をオンにすると、オンのあいだサーバーは描画の保存や設定の変更など、DB に書き込む操作をすべて断ります（閲覧はできます）。断られた操作には「管理者がサーバーへの書き込みをロックしています」と出ます。DB の写しを取ってから保守のためにサービスを止めるまで、保存済みの記録を動かさないためのものです。このスイッチとログイン・ログアウトは止まらないので、ロック中もここから外せます。出力先を変更した場合はservice userのwrite権限を確認します。これはサーバーが履歴の副産物を自動保存する先です。利用者がダウンロードするSVG／PNG等の保存先は、別の`エクスポート`分類の`保存先`で選び、選択したブラウザだけに保持されます。選ばない場合や書込みが許可されない場合はブラウザ既定のdownload先へ保存されます。

## 8. backupと復旧

最低限のbackup対象:

| 対象 | 理由 |
|---|---|
| DB | 履歴、系譜、ユーザー、設定の正本 |
| `INKU_SECRET_KEY_FILE` | provider key復号に必須 |
| `/etc/inku/inku-api.env` | runtime設定 |
| systemd／reverse proxy | service復旧 |
| artifact | 再生成可能だが運用上必要な場合 |

SQLite backup directoryは`INKU_DB_BACKUP_DIR`で変更できます。Web管理UIでは`DB設定`からDB状態を確認し、手動backup、定期backupの間隔・時刻・世代数を管理できます。外部backupも併用し、DBと暗号化鍵を同じ復旧点で保管します。

`保持しているデータ`の各行には`リカバリ`と`削除`があります。

- `削除`は確認のダイアログを1回出し、そのbackupのファイルを消します。消したbackupは戻せません。
- `リカバリ`は確認のダイアログを2回出してから、動いているDBの中身を丸ごとそのbackupに置き換えます。その後に保存した作品・設定・ログインは、backupの時点に戻ります。置き換える前に今のDBを手動backupとして保存し、それが書けなければリカバリしません。終わるとページを読み込み直すので、書きかけの文は残りません。間違えたときは、その手動backupからリカバリし直します。
- 置き換えている間、ほかの書き込みは503で断ります。backupに無いログインは切れます。終わるとページを読み込み直します。
- 今のServerとDBの構造（表と移行の記録）が違うbackup、検査（`quick_check`）に通らないbackupは、リカバリを断ります。古い構造のbackupを戻すには、Serverを止めてファイルを置き換え、起動時の移行を通します。

復旧試験では、ログイン、provider key復号、履歴表示、lineage edge、SVG再現を確認します。

誰も覚えていないpasswordは、backupからではなく`inku-admin reset-password`で再設定します（2.2）。

## 9. log

同梱systemd templateの標準出力・標準エラーはjournalへ出ます。frontend用のappend fileは設定していません。APIのfile loggingが有効な場合、既定ではservice userの`~/.local/share/inku/logs/inku-api.log`へ書きます。`/var/log/inku/`を使う場合は`INKU_LOG_DIR=/var/log/inku`を環境ファイルへ設定し、書込み権限を用意してください。

```sh
journalctl -u inku-api.service -n 100 --no-pager
journalctl -u inku-server.service -n 100 --no-pager
```

管理UIの`ログ保存`で指定するlog policy（有効／保存日数／周期／圧縮）は**アプリ自身が実行します**。書き出し先は`INKU_LOG_DIR`（既定は`~/.local/share/inku/logs`、コンテナ配布版は`/data/logs`）で、回転・圧縮・古い世代の削除もアプリが行います。logrotateの設定は不要です。**同じ行が標準出力にも出続けます**ので、`journalctl`とコンテナの`docker logs`はこれまでどおり使えます。コンテナ配布版では、daemonが標準出力から集めるぶんの上限を`compose.yaml`の`logging`が持ちます。

## 10. systemd

参照template:

- [inku-api.service](./templates/systemd/inku-api.service)
- [inku-server.service](./templates/systemd/inku-server.service)

```sh
sudo systemctl daemon-reload
sudo systemctl enable --now inku-api.service
sudo systemctl enable --now inku-server.service
sudo systemctl status inku-api.service --no-pager
sudo systemctl status inku-server.service --no-pager
```

参照frontend serviceは`NODE_ENV=development`でViteを起動します。公衆向けproduction構成ではそのまま使わず、production adapter、process起動方法、static asset、proxy timeoutを設計します。

## 11. reverse proxyとcookie

最小route:

- `/` -> `http://127.0.0.1:5173/`
- `/api/` -> `http://127.0.0.1:8100/api/`
- 必要なら`/health` -> `http://127.0.0.1:8100/health`

中継と開発サーバーを同じホストで動かす場合は、Vite（5173）と API（8100）を `127.0.0.1` で待たせ、中継を外部からの入口にします。Vite は `npm run dev -- --host 127.0.0.1 --port 5173` で起動します。API の待受設定は起動方法で変わります。

| API の起動方法 | 待受アドレスとポート |
|---|---|
| `inku-server`（同梱の API 用 systemd テンプレートを含む） | `INKU_SERVER_HOST=127.0.0.1` と `INKU_SERVER_PORT=8100` |
| `uvicorn inku_server.api:app` を直接起動 | `--host 127.0.0.1 --port 8100` |
| `python -m inku_server.chatgpt_cli serve` | `--host 127.0.0.1 --port 8100` |

中継で HTTPS を終端し、公開の HTTPS URL を `INKU_ORIGIN` に指定し、API に `INKU_SESSION_COOKIE_SECURE=1` を設定します。Compose は `INKU_ORIGIN` を SvelteKit の `ORIGIN` に渡します。Vite の開発構成で公開ポートが Vite の待受ポートと異なる場合は、Vite の起動環境で `INKU_VITE_HMR_CLIENT_PORT`（1〜65535）に公開ポートを指定します。描画に時間がかかる場合に備え、中継のタイムアウトは提供元のタイムアウトを下回らないようにします。

LAN のプライベート IP で開く場合は、[HTTPS の導入手順](../../deploy/README.md#serving-over-https--https-で公開する)に従い、独自の CA を使って各端末にルート証明書を信頼させます。OS の信頼ストアを参照しない Python 環境で `inku-cli` を使う場合は、CA の PEM ファイルを `ca_file` または `INKU_CA_FILE` で指定します。[inku-cli リファレンス](cli-reference.md)を参照してください。

## 12. health checkと監視

```sh
curl -sS -i --max-time 5 http://127.0.0.1:8100/health
curl -sS -I --max-time 5 http://127.0.0.1:5173/
```

Web proxy経由の認証経路:

```sh
curl -sS -i --max-time 5 \
  -X POST http://127.0.0.1:5173/api/auth/login \
  -H 'Content-Type: application/json' \
  --data '{"username":"admin","password":"wrong"}'
```

誤ったpasswordで401ならWebからAPIまで到達しています。監視ではHTTP statusに加え、service restart、worker queue、provider error、artifact queue skip、DB backup成功を観測します。provider待ち時間は品質指標に使いません。

## 13. 障害対応

| 症状 | 確認 |
|---|---|
| loginできない | bootstrap条件、user状態、cookie secure、DB接続 |
| 生成できない | provider key、Base URL、公開モデル、Stage logs |
| 日本語／英語を誤判定する | 入力に言語文字があるか、`ui_lang` fallback、生成情報の実使用言語 |
| 履歴が見えない | user scope、通常／trash、時系列／系譜filter |
| 系譜が切れる | 親候補保存失敗、lineage migration、tombstoneを確認 |
| 画像は出るがartifactがない | queue skip、出力先権限、worker数 |
| provider keyを復号できない | `INKU_SECRET_KEY_FILE`が同じ復旧点か |
| 起動後にDB error | migration log、DB backup、複数version同時起動を確認 |
| 描画が503で拒否される | サーバー同時描画数の設定。環境変数ではなくDBの設定が正本。同じアカウントの描画が30秒を超えて続いていないか |
| 管理者が誰もログインできない | passwordを忘れた → 2.2の`inku-admin reset-password`。ローカルログインが止まっている → 13.1 |
| 数の指定が上限に達する | resource診断、§5.1の四つの上限とmanifestのstructural budget。旧Scoreの場合だけ互換設定も確認 |
| 写生が効いていない | 作品の`sketch_state`。`fallback`なら写生のtimeoutとprovider |
| プラグイン語が展開されない | `plugin list` の拒否理由、`INKU_PLUGIN_PACKAGE_DIR`、有効・無効の状態 |

### 13.1 ローカルログインを戻す

現行版はローカルログインを止める要求を断りますが、それより前の版で止めた設定や、環境変数`INKU_AUTH_LOCAL_ENABLED=false`はログインを403にしたまま残ります。`inku-admin reset-password`では戻りません。次の手順で戻します。単独利用モードは最も古い管理者として動くので、管理者が1人は居る必要があります。

1. `INKU_AUTH_LOCAL_ENABLED=false`を設定していれば外します。
2. APIを`INKU_SINGLE_USER=1`で起動し直します（`.env`に`INKU_SINGLE_USER=1`を書いて`docker compose up -d`。ソースbuild用・リリースイメージ用のどちらのcomposeでも同じです）。
3. APIのportへ直接、ローカルログインを有効に戻す要求を送ります。

   ```sh
   inku-cli config --base-url http://127.0.0.1:8101 update --local-auth true
   # CLIが無ければ
   curl -X PUT http://127.0.0.1:8101/api/auth/config \
     -H 'Content-Type: application/json' \
     -d '{"local_enabled": true}'
   ```

4. `INKU_SINGLE_USER`を元に戻して再起動し、ログインできることを確かめます。リリースイメージ用では`0`に戻すか、`.env`からその行を消します。

## 14. セキュリティ基準

- provider key、DB password、bootstrap passwordをGitへcommitしない。
- 環境ファイルはrootとservice groupだけが読めるようにする。
- 暗号化鍵を永続化し、DBとは別媒体にもbackupする。
- 公開環境ではHTTPS、Secure cookie、reverse proxyのrequest size／timeout制限を設定する。
- service userへ不要なshell、sudo、他user dataのread権限を与えない。
- backupとlogに入力文やmetadataが含まれる前提でaccess controlを行う。
- user削除、履歴完全削除、鍵rotationは復旧手順を準備してから実施する。
- 単独利用モード（`INKU_SINGLE_USER=1`。ソースbuild用`compose.yaml`の既定）では、APIのportに届く要求はすべて管理者として扱われる。LANや外部へ公開しない（portを`127.0.0.1:8101:8100`のようにloopbackへ限る）か、複数人で使うなら単独利用モードを切ってログインを使う。他サイトのページがブラウザに送らせる変更要求は、ブラウザが付ける`Sec-Fetch-Site`で断る。
