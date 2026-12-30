# アプリケーションインストール

この文書はLinuxサーバーへ新規導入または更新するための標準手順です。従来のsystemd開発構成と、production SvelteKit adapterを使うCompose構成を提供します。公衆インターネットへ公開する場合はTLS reverse proxyを前段へ配置してください。§10と§12のWeb UI操作はv2.15.329（Web Build 1405）を基準にしています。

## 1. 構成

| コンポーネント | 役割 | 既定ポート |
|---|---|---|
| `inku-api` | FastAPI。認証、LLM pipeline、履歴・系譜DB、Renderer、設定API | 8100 |
| `inku-server` | SvelteKit／Vite Web UI。`/api`をbackendへproxy | 5173 |
| `inku-cli` | 同じHTTP APIを使う任意のCLI client | - |

主要ディレクトリ:

```text
inku-lang/
  server/   FastAPI backend
  web/      SvelteKit frontend
  cli/      HTTP API client
  shared/   server/CLI共通解析コード
  manual/   利用・運用マニュアル
```

## 2. 前提条件

- Linuxとsystemd
- Python 3.12以上（`server` と `cli` の `requires-python` が `>=3.12`）
- uv
- Node.jsとnpm
- Gitまたはrsyncなどの配置手段
- source／systemd構成では、同じcheckoutのcoreから作った`inku-render-python` wheel。ビルドするLinux環境にはRust（`core/rust-toolchain.toml`の固定版）、Cリンカー、maturin 1.13.3が必要
- PNG出力には共有 `inku_render` core wheel が必要である。core 更新時も作り直して導入する。
- 任意: reverse proxy、TLS証明書

```sh
python3 --version
uv --version
node --version
npm --version
```

## 3. 専用ユーザーと永続領域

```sh
sudo useradd --system --create-home --home-dir /var/lib/inku --shell /usr/sbin/nologin inku
sudo mkdir -p /opt/inku /var/lib/inku /var/lib/inku/outputs /var/log/inku /etc/inku
sudo chown -R inku:inku /opt/inku /var/lib/inku /var/log/inku
sudo chmod 0750 /opt/inku /var/lib/inku /var/log/inku
```

環境に既存の`inku`ユーザーがいる場合は再作成しません。

## 4. コードを配置する

Gitを使う例:

```sh
cd /opt/inku
sudo -u inku git clone <repository-url> inku-lang
cd /opt/inku/inku-lang
```

rsyncを使う場合も、最終配置先を`/opt/inku/inku-lang/`とし、`.venv`、`node_modules`、build cacheを転送しません。本番サーバーのファイル交換方式とGit履歴管理を混同しないでください。

## 5. backendを準備する

lockfileに従って依存関係を同期します。

```sh
cd /opt/inku/inku-lang/server
sudo -u inku env UV_CACHE_DIR=/tmp/inku-uv-cache uv sync --locked
```

**依存同期だけでは描画用の`inku_render`は入りません。** 同じcheckoutから、そのサーバーのOS・CPU・Pythonに合うnative wheelを別途ビルドして導入します。ビルド環境を用意したLinuxで、リポジトリの`core/`を作業ディレクトリにして固定toolchainを使います。

```sh
cd /opt/inku/inku-lang/core
sudo -u inku env UV_CACHE_DIR=/tmp/inku-uv-cache uvx --from maturin==1.13.3 maturin build \
  --manifest-path crates/inku-render-python/Cargo.toml --release --locked \
  --interpreter ../server/.venv/bin/python --out ../native-wheels
cd /opt/inku/inku-lang/server
sudo -u inku uv pip install --python .venv/bin/python --no-deps --force-reinstall ../native-wheels/inku_render_python-*.whl
sudo -u inku .venv/bin/python -c 'import inku_render; from inku_server.pipeline_candidate import PipelineBinding; print(inku_render.render_engine_version()); PipelineBinding()'
```

`native-wheels`には今回の対象環境用wheelだけを置きます。既製wheelを使う場合も、そのsourceと対象環境を照合し、導入・import確認は省略しません。coreを更新したときは再ビルド・再導入が必要です。以後、lock外のwheelを残して依存を同期するときは`uv sync --locked --inexact`、起動・検証では準備済み環境をそのまま使う`uv run --no-sync`を使います。ComposeのAPI imageはDockerfileが同じcoreからwheelを作って導入するため、この手動導入は不要です。

SQLite DBのschema migrationと既存データbackfillは、backend初期化時に現行コードが実行します。更新前には必ずDBをバックアップしてください。

## 6. frontendを準備する

```sh
cd /opt/inku/inku-lang/web
sudo -u inku npm ci
sudo -u inku npm run check
sudo -u inku npm run build
```

参照systemd templateはVite開発サーバーを起動します。`npm run build`は配布物の型・production build検証であり、このtemplateの起動コマンドそのものではありません。

## 7. 環境変数を設定する

```sh
sudo cp /opt/inku/inku-lang/manual/ja/templates/inku-api.env.example /etc/inku/inku-api.env
sudo chown root:inku /etc/inku/inku-api.env
sudo chmod 0640 /etc/inku/inku-api.env
sudo editor /etc/inku/inku-api.env
```

最低限確認する項目:

```sh
INKU_SERVER_HOST=127.0.0.1
INKU_SERVER_PORT=8100
INKU_DB_URL=sqlite:////var/lib/inku/inku.db
INKU_SECRET_KEY_FILE=/var/lib/inku/secret.key
INKU_BOOTSTRAP_ADMIN_PASSWORD=change-this-password
```

少なくとも一つのprovider keyを設定するか、初回ログイン後に管理UIから接続を登録します。

```sh
OPENAI_API_KEY=
ANTHROPIC_API_KEY=
GEMINI_API_KEY=
NVIDIA_API_KEY=
```

`INKU_BOOTSTRAP_ADMIN_PASSWORD`は8文字以上です。新規DBにユーザーがいない場合だけbootstrap adminを作成します。初回作成後は環境ファイルから削除するか、秘密管理システムへ移します。空文字は未設定と同じ扱いなので、行を削除しても空欄にしても構いません。

**単独利用モード（`INKU_SINGLE_USER=1`。ソースbuild用`compose.yaml`の既定。リリースイメージ用の`deploy/compose.yaml`の既定は`0`でログインが要り、ローカルログインの回復時だけ`.env`で`1`にできます）ではこの初回設定は要りません。** サーバーが利用者を1人作って自動的にログイン済みにします。

**単独利用モードを off にするなら、この初回設定は省略できません。** inkuにはセルフサインアップがなく、アカウントを作れるのは`admins`または`leaders`グループに属する認証済み利用者だけです。bootstrap adminなしで空のDBを起動したサーバーには、ログインする手段がありません。設定を忘れた場合は、passwordを設定して再起動すれば作成されます（ユーザーが0件のときだけ作成を試みるため、既存アカウントには影響しません）。

## 8. 手動起動で確認する

backend:

```sh
cd /opt/inku/inku-lang/server
sudo -u inku env UV_CACHE_DIR=/tmp/inku-uv-cache uv run --no-sync inku-server
```

別端末:

```sh
curl -sS -i --max-time 5 http://127.0.0.1:8100/health
```

frontend:

```sh
cd /opt/inku/inku-lang/web
sudo -u inku npm run dev -- --host 0.0.0.0 --port 5173
```

同じホストの HTTPS リバースプロキシ経由で公開する場合は、`--host 127.0.0.1` を指定します。[サーバー設定 §11](server-configuration.md#11-reverse-proxyとcookie)を参照してください。

```sh
curl -sS -I --max-time 5 http://127.0.0.1:5173/
```

確認後、手動プロセスを停止します。

## 9. systemdへ登録する

```sh
sudo cp /opt/inku/inku-lang/manual/ja/templates/systemd/inku-api.service /etc/systemd/system/inku-api.service
sudo cp /opt/inku/inku-lang/manual/ja/templates/systemd/inku-server.service /etc/systemd/system/inku-server.service
sudo systemctl daemon-reload
sudo systemctl enable --now inku-api.service
sudo systemctl enable --now inku-server.service
```

templateの`User`、`Group`、`WorkingDirectory`、`ExecStart`、`EnvironmentFile`は実環境に合わせます。API templateは`uv run --no-sync`で§5の準備済み環境を起動します。`uv`と`npm`は絶対パスを確認してください。

```sh
command -v uv
command -v npm
systemctl status inku-api.service --no-pager
systemctl status inku-server.service --no-pager
```

## 10. 初回ログイン

1. `http://<server>:5173/`を開きます。
2. bootstrap adminでログインします。
3. `設定`の`接続と管理`から`モデル設定`を開き、provider接続、API key、利用者に見せるモデルを確認します。
4. `ユーザー管理`でユーザーとグループを作成します。
5. 別画面の`モデル選択`の`LLM`で、両段に使う描画モデルを選びます。
6. 日本語と英語の短い記述をそれぞれ生成し、自動言語判定、履歴保存、SVG／PNG出力を確認します。

通常生成に指示文言語の手動選択はありません。入力から自動判定し、判定材料がない場合だけUI表示言語へfallbackします。

## 11. CLIを準備する

```sh
cd /opt/inku/inku-lang/cli
sudo -u inku env UV_CACHE_DIR=/tmp/inku-uv-cache uv sync --locked
sudo -u inku env UV_CACHE_DIR=/tmp/inku-uv-cache uv run inku-cli login --base-url http://127.0.0.1:8100 -u admin
sudo -u inku env UV_CACHE_DIR=/tmp/inku-uv-cache uv run inku-cli me --base-url http://127.0.0.1:8100
```

## 12. 受け入れ確認

```sh
curl -sS -i --max-time 5 http://127.0.0.1:8100/health
curl -sS -I --max-time 5 http://127.0.0.1:5173/
```

Web UIでは次を確認します。

- ログインとログアウト
- 日本語／英語記述の描画
- `型で描く`で写生を通して描き、記述の横に場所と光を補う写生文が出ること
- 色カタログ、モデル、キャンバス、筆致制限を外すの選択
- 推敲とモデル比較
- 生成情報の詳細／プロンプト／JSON
- 履歴の時系列／系譜ごと表示、作品名の部分一致、render hashの全長・前方一致・下4桁と作品UUIDの全長・前方一致・後方一致での検索
- `設定`の`書き出し`から保存先を選び、SVG／PNG、コンタクトシート、animationを書き出すこと。保存先は選んだブラウザだけに保持され、未選択時はブラウザ既定のdownload先になること
- 管理者は`標準`／`詳細`を切り替え、`詳細`で`制限値`と`その他（サーバー）`を開いて保存できること
- `DB設定`でbackup状態を、`ログ保存`で保持設定を確認できること
- `表示と操作`で文字サイズを変え、直ちに反映されること

## 13. 更新手順

1. maintenance windowを確保し、DBと暗号化鍵をバックアップします。
2. 新しいコードを配置します。
3. backendとfrontendを検証します。

```sh
cd /opt/inku/inku-lang/server
sudo -u inku env UV_CACHE_DIR=/tmp/inku-uv-cache uv sync --locked --inexact
```

同じ更新sourceのnative wheelを§5の手順で再ビルド・再導入し、importとpipeline入口を確認します。今回変更した機能に対応する検査だけを、`uv run --no-sync pytest <対象nodeid>`と`uv run --no-sync ruff check <変更したPython path>`で行います。起動済みという事実だけではwheelとsourceの一致を保証しません。

```sh
cd /opt/inku/inku-lang/web
sudo -u inku npm ci
sudo -u inku npm run check
sudo -u inku npm run build
```

4. 変更対象サービスを再起動します。frontendとbackendの両方を更新した場合は両方を再起動します。

```sh
sudo systemctl restart inku-api.service
sudo systemctl restart inku-server.service
```

5. health check、ログ、実画面を確認します。migration失敗時に新旧コードを混在させないでください。

## 14. rollback

rollback前に、更新後DBが旧コードと互換かを確認します。schemaが進んだDBを無条件に古いコードへ戻さないでください。

1. サービスを停止します。
2. 更新前コードとDB backupを復元します。
3. `INKU_SECRET_KEY_FILE`を同じものへ戻します。
4. `uv sync --locked --inexact`で依存関係を同期し、復元したsourceと一致するnative wheelを§5に従い再導入・確認して、サービスを起動します。
5. health checkと履歴再現を確認します。

## 15. アンインストール

```sh
sudo systemctl disable --now inku-server.service
sudo systemctl disable --now inku-api.service
```

削除候補:

```text
/etc/systemd/system/inku-api.service
/etc/systemd/system/inku-server.service
/etc/inku/inku-api.env
/opt/inku/inku-lang
/var/lib/inku
/var/log/inku
```

DB、暗号化鍵、出力artifactを削除すると復旧できません。保持期限とbackup確認後に削除してください。

## 16. コンテナ実行

従来のuv、npm、systemd開発・運用手順は維持されています。コンテナ実行はrootの compose.yaml を使う追加経路です。

リリースイメージ用の `deploy/compose.yaml` では、API の既定の公開先は `127.0.0.1:8100` です。`INKU_API_PORT` を設定すると、この公開先が変わります（値は `[IP:]ポート` の形です）。別の端末からは Web の `/api/` を使えます。HTTPS で公開するには、`deploy/compose.https.yaml` を `deploy/compose.yaml` に重ねます。同梱の Caddy が HTTPS を提供します。手順は [配置ガイド](../../deploy/README.md#serving-over-https--https-で公開する)を参照してください。

    export INKU_ORIGIN=http://localhost:5173
    export INKU_BOOTSTRAP_ADMIN_PASSWORD='replace-with-a-long-secret'
    docker compose build
    docker compose up -d
    docker compose ps

`INKU_BOOTSTRAP_ADMIN_PASSWORD` は、単独利用モードを off にするときだけ必要です。**composeはこの値を検査しません** —— 単独利用モードが on なら要らないためで、その条件をcomposeの補間では表せないからです。したがって `INKU_SINGLE_USER=0` にするなら、自分でこの値を設定してください。空のdata volumeから起動したサーバーでは、この管理者が唯一のログイン手段になります。

Webは5173番portで公開し、Node serverが同一originの /api requestを内部FastAPI containerへproxyします。SQLite、backup、artifactは inku-data volumeに永続化されます。API containerは非root userで動作します。

初回admin作成に必要な環境変数やprovider keyはshell historyへ残さず、productionではCompose secretsまたは権限制限したenv fileから渡してください。TLS 終端時は `INKU_ORIGIN` を公開 HTTPS URL に、`INKU_SESSION_COOKIE_SECURE` を `1` に設定します。[サーバー設定 §11](server-configuration.md#11-reverse-proxyとcookie)を参照してください。

停止は docker compose down、volumeを残した再作成は docker compose up -d --build です。docker compose down -v はDBを含むvolumeを破棄するため、backup確認なしに実行しないでください。
