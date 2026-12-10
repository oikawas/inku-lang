# Docker Desktop で始める（ChatGPT でサインイン・シングルユーザー）

自分の Mac（または Windows）の Docker Desktop で inku のコンテナを動かし、本人の ChatGPT サブスクリプションの利用枠（[ChatGPT でサインイン](chatgpt-plan.ja.md)）で描くまでの手順です。シングルユーザーモードで動かすので、ログイン画面もパスワードもありません。この PC の持ち主ひとりが使う構成です。

ソースを取らずに公開イメージで動かすときは、次の「公開イメージで始める」を使う。手順 1 からは、ソースからビルドする道である。

コンテナはリポジトリ直下の `compose.yaml` で、手元のソースからビルドします。シングルユーザーモードはこの compose の既定です。ChatGPT の接続は Web の設定のボタンで済み、コンテナの中のサーバーが認証の戻りを受けます。GHCR のリリース版イメージと API キーで動かす場合は [`deploy/README.md`](../../deploy/README.md) を参照してください。そちらは通常のログイン方式です。なお、Mac で Web サーバーを立てずに単体で使いたい場合は、スタンドアロンの macOS アプリ（[`SETUP.ja.md`](../../SETUP.ja.md)）を利用できます。

## 公開イメージで始める

ソースを取らずに、GitHub のリリースの公開イメージ（`ghcr.io/oikawas/inku-api` と `ghcr.io/oikawas/inku-web`）を Docker Desktop で動かす道である。要るのは Docker Desktop だけで、Git もビルドも要らない（Windows では、以下を WSL 2 の端末で打つ）。シングルユーザーモードで動き、Web はこの PC の `127.0.0.1` にだけ開く。

```sh
mkdir inku && cd inku
curl -fLO https://raw.githubusercontent.com/oikawas/inku-lang/v<版>/deploy/docker-desktop/compose.yaml
echo "INKU_IMAGE_TAG=<版>" >> .env
docker compose up -d
```

`<版>` は [Releases](https://github.com/oikawas/inku-lang/releases) の版の番号に替える（先頭の `v` を除く）。2 行目と 3 行目で、設定のファイルとイメージを同じ版に固める。`deploy/docker-desktop/compose.yaml` を持つのは、この道を足した版からである。起動したら、ブラウザで <http://localhost:5173> を開く。画面の手順は [使い方](https://oikawas.github.io/inku-lang/help/) にある。

ChatGPT で描くときは、起動の前に `.env` へ `INKU_CHATGPT_PLAN_ENABLED=1` と `INKU_CHATGPT_SELF_HOSTED=1` を足す。接続は下の手順 4 の「押すだけで接続する」と同じで、ソースも uv・Rust も要らない。認証の戻りの番号 18455 は、この compose がこの PC の `127.0.0.1` にだけ開く。

新しい版にするときは、`compose.yaml` を新しい版の URL で取り直し、`.env` の `INKU_IMAGE_TAG` を書き換えて、`docker compose pull` と `docker compose up -d` を打つ。作品と ChatGPT の接続はボリュームに残る。`docker compose down -v` はボリュームごと消す。

## 必要なもの

Mac:

- [Docker Desktop](https://www.docker.com/products/docker-desktop/)（起動しておく）
- Git
- ブラウザ。認証のときに、Web を開いたこのブラウザで ChatGPT のサインイン画面が開く
- 別の道（手順 4 の終わり）で PC 側で認証するときだけ：[`uv`](https://docs.astral.sh/uv/)（Homebrew なら `brew install uv`）、Rust ツールチェーン（`core/rust-toolchain.toml` の版）、Google Chrome または Brave
- ChatGPT のサブスクリプション。アカウントごとの利用可否と使えるモデルは、実際に認可した後のモデル一覧で確かめる

Windows:

- Docker Desktop（WSL 2 バックエンド）と、WSL 2 の Linux（Ubuntu など）
- Docker Desktop の設定 Resources → WSL integration で、その Linux を有効にする
- 以下のコマンドはすべて WSL 2 の端末で実行する。Git と `uv` も WSL 2 の中に入れる

**Windows での ChatGPT の接続（手順 4）は未確認です。** 押すだけの道では、Docker Desktop が Windows の `127.0.0.1:18455` に開いた番号へ Windows のブラウザが戻る形ですが、確かめていません。別の道の PC 側の認証は Mac と Linux 向けで、Windows の Python では動きません。手順 1〜3 と 5 は Mac と同じです。

API コンテナのメモリ上限は既定で 4 GB です（`INKU_API_MEM_LIMIT`）。Docker Desktop に割り当てたメモリがこれより少ない場合は、Docker Desktop の設定 Resources で増やします。

## 1. ソースを取得する

```sh
git clone https://github.com/oikawas/inku-lang.git
cd inku-lang
```

以下のコマンドは、特に断らない限りこのディレクトリで実行します。

## 2. `.env` を作る

ChatGPT でサインインは既定で無効です。コンテナで使うために、2 つの設定を `.env` に書きます。

```sh
cat > .env <<'EOF'
INKU_CHATGPT_PLAN_ENABLED=1
INKU_CHATGPT_SELF_HOSTED=1
EOF
```

シングルユーザーモード（`INKU_SINGLE_USER=1`）は `compose.yaml` の既定なので、書かなくてかまいません。シングルユーザーモードでは利用者のアカウントが自動で作られるので、`INKU_BOOTSTRAP_ADMIN_PASSWORD` も要りません。`.env` は Git の管理から外してあります。

## 3. ビルドして起動する

```sh
docker compose up -d --build
```

初回は Rust の共有コアもビルドするので、時間がかかります。起動したら確かめます。

```sh
docker compose ps
curl http://localhost:8101/health        # {"ok":true}
```

ブラウザで <http://localhost:5173> を開きます。ログイン画面は出ず、そのまま使えます。API は <http://localhost:8101> で応答します（リリース版の compose とはポートが違います）。

## 4. ChatGPT と接続する

手順 2 の `.env` の 2 行で、コンテナの中のサーバーが ChatGPT の認証の戻りを自分で受けます。ブラウザは、Web を開いたこの PC のものを使います。

### 押すだけで接続する

1. Web の設定で「ChatGPT でサインイン」タブを開き、「ChatGPTにサインイン」を押す。
2. ブラウザの新しいタブに ChatGPT のサインインと利用の同意が開く。サインインして同意する。
3. 「ChatGPTの認証が完了しました」と出たら、そのタブを閉じて inku のタブへ戻る。「接続済み」と出れば完了で、手順 5 へ進む。

認証の戻りは `http://127.0.0.1:18455/auth/callback` で、compose がこの番号をこの PC の `127.0.0.1` にだけ開きます。18455 をほかのプログラムが使っていると `docker compose up` が番号の衝突で止まるので、`.env` に `INKU_CHATGPT_CALLBACK_PORT=<空いている番号>` を書いて起動し直します。2 回目からのサインイン（同じ ChatGPT アカウントでの再認証）も同じボタンで、登録は保ったままです。

### 別の道：PC 側で認証して取り込む

戻りの番号を開けないときは、PC 側で認証し、その結果を封印したファイルでコンテナへ渡せます。渡した後は、コンテナが認証を単独で持ちます。この道には PC 側に inku のソースと uv・Rust が要ります。公開イメージで始めたときは、4-2 と 4-6 の `docker compose exec` をその `inku` のフォルダで打ち、4-1 の自分の ID は `curl -s http://localhost:5173/api/auth/me` で調べます（API をこの PC に公開しないため）。

#### 4-1. 自分の ID を調べる

```sh
curl -s http://localhost:8101/api/auth/me
```

返ってきた JSON の `"id"` の値（`xxxxxxxx-xxxx-…` の形）を控えます。シングルユーザーモードなので、ログインせずに取得できます。

#### 4-2. 受け取りの準備ファイルを作る

コンテナに、封印を受け取るための公開情報（recipient）を作らせます。`<自分のID>` を 4-1 の値に置き換えます。

```sh
umask 077
docker compose exec -T --user 10001:10001 api \
  inku-chatgpt recipient --owner-id <自分のID> > recipient.json
```

`recipient.json` の有効期限は 30 分です。4-3〜4-6 はこの時間内に済ませます。

#### 4-3. PC 側の準備（初回だけ）

```sh
cd server
uv sync --frozen --inexact
```

続けて、[サーバーのセットアップ](../../SETUP.ja.md#サーバーのセットアップ) に従って共有コアのネイティブ wheel を作成・インストールします（`core/` を更新したら作り直します）。

#### 4-4. ChatGPT にサインインして許可する

`server` ディレクトリのまま実行します。コンテナ用の認証は、PC のほかの認証と混ざらないよう専用の保存先（`~/.config/inku-chatgpt-container`）に置きます。

```sh
INKU_CHATGPT_PLAN_ENABLED=1 INKU_DEVELOPER_MODE=1 \
  INKU_CHATGPT_AUTH_DIR="$HOME/.config/inku-chatgpt-container" \
  uv run --frozen --no-sync inku-chatgpt authorize --recipient ../recipient.json \
  --browser chrome --language ja --consent
```

Chrome で ChatGPT のサインインと利用の同意が開きます。Brave を使う場合は `--browser brave` にします。同意すると、最後に `"status"` と `"profile_id"` を含む 1 行の JSON が出ます。`profile_id` の値を控えます。

Windows（WSL 2）では `--browser chrome` の代わりに `--no-browser` を付けます。表示された URL を Windows のブラウザで開きます（未確認）。

#### 4-5. 認証を封印する

```sh
INKU_CHATGPT_PLAN_ENABLED=1 INKU_DEVELOPER_MODE=1 \
  INKU_CHATGPT_AUTH_DIR="$HOME/.config/inku-chatgpt-container" \
  uv run --frozen --no-sync inku-chatgpt export --recipient ../recipient.json \
  --profile-id <profile_id> --output ../sealed.json
cd ..
```

封印すると、PC 側の認証は消えます。以後の更新はコンテナだけが行います。

#### 4-6. コンテナへ取り込む

```sh
docker compose exec -T --user 10001:10001 api inku-chatgpt import < sealed.json
rm recipient.json sealed.json
```

`"status":"imported"` が出れば完了です。2 つのファイルは役目を終えたので消します。

## 5. モデルを選んで描く

1. Web の設定で「ChatGPT でサインイン」タブを開き、「接続済み」と出ることを確かめる（開くたびに接続を読み直します）。
2. 設定の「モデル設定」タブで「ChatGPT でサインイン」を選ぶ。「モデル選択」から「モデルリスト取得」を押し、描画に使うモデルにチェックを付けて保存する。公開先は自分だけです。
3. 制作画面の「モデル選択」で、ChatGPT でサインインのモデルを描画モデルとして選ぶ。

短い記述を書いて描きます。利用枠を使い切ったときは、「ChatGPT でサインイン」タブの「利用枠を管理」から ChatGPT の利用状況を確かめ、回復してから「利用枠を確認して再試行」を押します。

## 止める・更新する・消す

```sh
docker compose stop                      # 止める
docker compose start                     # 再開する
git pull && docker compose up -d --build # 新しい版に更新する
```

作品の DB と ChatGPT の認証（`/data/chatgpt`）は、どちらも `inku-data` ボリュームに残ります。止めても、コンテナを作り直しても消えません。`docker compose down -v` はボリュームごと消すので、作品も ChatGPT の接続も失います。その場合は手順 4 からやり直します。

ChatGPT でサインインの仕組み、サインアウト、エラーの読み方は [ChatGPT でサインイン](chatgpt-plan.ja.md) にあります。
