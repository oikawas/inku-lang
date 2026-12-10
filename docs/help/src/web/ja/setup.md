## ダウンロードとセットアップ（Docker Desktop）

Docker Desktop の上で、inku をソースから組んで動かす。シングルユーザーモードで動くので、ログインの画面もパスワードも無い。この PC の持ち主ひとりが使う形である。

### 1. Docker Desktop を入れる

1. [Docker Desktop](https://www.docker.com/products/docker-desktop/) を入れて、起動しておく。
2. Windows では、Docker Desktop の設定の Resources → WSL integration で、使う Linux を有効にする。以下のコマンドは、すべて WSL 2 の端末で打つ。Git も WSL 2 の中に入れる。

> **注意**
> inku のコンテナは、メモリを 4 GB まで使う。Docker Desktop に割り当てたメモリがこれより少ないときは、Docker Desktop の設定の Resources で増やす。

### 2. inku を取る

ターミナル（Windows では WSL 2 の端末）で、次を打つ。

```sh
git clone https://github.com/oikawas/inku-lang.git
cd inku-lang
```

以下のコマンドは、この `inku-lang` の フォルダ で打つ。

### 3. ChatGPT で描くときは .env を作る

ChatGPT のプランで描くときだけ、起動の前に設定のファイル `.env` を作る。API キーで描くときは要らない。

```sh
cat > .env <<'EOF'
INKU_CHATGPT_PLAN_ENABLED=1
INKU_CHATGPT_SELF_HOSTED=1
EOF
```

### 4. 起動する

```sh
docker compose up -d --build
```

初めての起動は、inku の描画の核を組むので時間がかかる。

### 5. ブラウザで開く

ブラウザで [http://localhost:5173](http://localhost:5173) を開く。ログインの画面は出ず、そのまま制作の画面になる。

{{capture:home}}

### 止める・新しい版にする

```sh
docker compose stop                      # 止める
docker compose start                     # また動かす
git pull && docker compose up -d --build # 新しい版にする
```

作品と ChatGPT の接続は、Docker のボリューム `inku-data` に残る。止めても、コンテナを作り直しても消えない。

> **注意**
> `docker compose down -v` はボリュームごと消すので、作品も ChatGPT の接続も失う。

詳しい手順は [Docker Desktop で始める](https://github.com/oikawas/inku-lang/blob/main/docs/guide/docker-desktop.ja.md) にある。
