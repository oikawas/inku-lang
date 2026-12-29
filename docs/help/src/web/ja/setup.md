## ダウンロードとセットアップ（Docker Desktop）

GitHub で公開している inku のイメージを、Docker Desktop で動かす。ソースを取ったり組んだりはしない。シングルユーザーモードで動くので、ログインの画面もパスワードも無い。この PC の持ち主ひとりが使う形で、Web はこの PC の中にだけ開く。

### 1. Docker Desktop を入れる

1. [Docker Desktop](https://www.docker.com/products/docker-desktop/) を入れて、起動しておく。
2. Windows では、Docker Desktop の設定の Resources → WSL integration で、使う Linux を有効にする。以下のコマンドは、すべて WSL 2 の端末で打つ。

> **注意**
> inku のコンテナは、メモリを 4 GB まで使う。Docker Desktop に割り当てたメモリがこれより少ないときは、Docker Desktop の設定の Resources で増やす。

### 2. 設定のファイルを取る

ターミナル（Windows では WSL 2 の端末）で次を打つ。inku のフォルダを作り、v{{version}} の設定のファイル `compose.yaml` を取る。3 行目は、動かすイメージを同じ版に固める。

```sh
mkdir inku && cd inku
curl -fLO https://raw.githubusercontent.com/oikawas/inku-lang/v{{version}}/deploy/docker-desktop/compose.yaml
echo "INKU_IMAGE_TAG={{version}}" >> .env
```

以下のコマンドは、この `inku` のフォルダで打つ。

### 3. ChatGPT で描くときは .env に足す

ChatGPT のプランで描くときだけ、起動の前に設定のファイル `.env` へ 2 行を足す。API キーで描くときは要らない。

```sh
cat >> .env <<'EOF'
INKU_CHATGPT_PLAN_ENABLED=1
INKU_CHATGPT_SELF_HOSTED=1
EOF
```

### 4. 起動する

```sh
docker compose up -d
```

初めての起動は、イメージを取るので時間がかかる。

> **注意**
> 起動が番号 18455 の衝突（`port is already allocated` など）で止まったら、ほかのプログラムがその番号を使っている。`.env` に `INKU_CHATGPT_CALLBACK_PORT=18456` のように空いている番号を足して、もう一度起動する。

### 5. ブラウザで開く

ブラウザで [http://localhost:5173](http://localhost:5173) を開く。ログインの画面は出ず、そのまま制作の画面になる。

画面は、初めは日本語で開く。英語にするときは、次のようにする。

1. 左のレールで、{{ui:web:uiModeLabel}}のボタン（横棒のアイコン）を押す。
2. {{ui:web:uiModeFull}}を選ぶ。レールに{{ui:"JA"}}と{{ui:"EN"}}のボタンが出る。
3. {{ui:"EN"}}を押す。

{{capture:home}}

### 止める・新しい版にする

```sh
docker compose stop    # 止める
docker compose start   # また動かす
```

新しい版にするときは、[Releases](https://github.com/oikawas/inku-lang/releases) で新しい版の番号を見る。2 の `compose.yaml` をその番号の URL で取り直し、`.env` の `INKU_IMAGE_TAG` をその番号に書き換えてから、次を打つ。

```sh
docker compose pull
docker compose up -d
```

作品と ChatGPT の接続は、Docker のボリュームに残る。止めても、コンテナを作り直しても、新しい版にしても消えない。

> **注意**
> `docker compose down -v` はボリュームごと消すので、作品も ChatGPT の接続も失う。

詳しい手順は [Docker Desktop で始める](https://github.com/oikawas/inku-lang/blob/main/docs/guide/docker-desktop.ja.md#公開イメージで始める) にある。
