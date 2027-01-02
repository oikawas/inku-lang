# inku-cli

inku の API サーバーを操作するコマンドラインクライアントです。各コマンドの使い方は [inku-cli リファレンス](../manual/ja/cli-reference.md) を参照してください。

## 接続設定

通常は `~/.config/inku-cli/config.json` を使います。接続先ごとに設定を分けるときは、`INKU_CLI_CONFIG` で別々のファイルを指定できます。

| 項目 | 環境変数 | 用途 |
|---|---|---|
| `base_url` | `INKU_BASE_URL` | サーバーの URL。HTTPS の場合も、末尾に `/api` を付けずに指定する |
| `ca_file` | `INKU_CA_FILE` | サーバーの証明書を検証する PEM 形式の CA ファイル。先頭の `~` を展開する |
| `timeout_seconds` | `INKU_CLI_TIMEOUT_SECONDS` | HTTP のタイムアウト秒。環境変数は設定ファイルが無いときだけ読む（既定 `600`） |
| `color_catalog` | `INKU_COLOR_CATALOG` | サーバーの色カタログの既定。環境変数は設定ファイルが無いときだけ読む |

設定ファイルの値を優先します。CA を指定していないときは、Python の既定の証明書検証を使います。その場合も `SSL_CERT_FILE` を使用できます。`inku-cli login` は、その時点で効いている接続先・タイムアウト・色カタログと、指定があれば CA ファイルも保存します。`inku-cli logout` は、保存した token と CLI の設定を、設定ファイルごと消します。

作品パックは `workpack export` で書き出し、`workpack plan` で内容を確認してから `workpack import` で取り込めます。詳しくはリファレンスの「作品の書き出し」を参照してください。
