# ChatGPT でサインイン

本人が ChatGPT へサインインして許可した利用枠で描画します。OpenAI API Platform の API キー接続とは認証・利用枠が別です。個別アカウントの利用可否とモデルは、実際の認可と本人のモデル一覧で確認します。[公式案内](https://developers.openai.com/siwc/token-sharing-open-source)

## 利用条件

`INKU_CHATGPT_PLAN_ENABLED=1` を明示し、デベロッパーモード、シングルユーザーモード、または明示した `INKU_CHATGPT_SELF_HOSTED=1` と検証済み自己ホスト起動を使います。通常ログインのリリース版コンテナも最後の条件で利用でき、デベロッパーモードは不要です。管理者にも本人の接続と `chatgpt.tokens.use.direct` の許可が必要です。シングルユーザーモード中は固定アカウントだけが所有者です。画面表示は OAuth 完了を意味しません。

初版のローカル接続は Web・API・ブラウザが同じ PC で動くソース版を対象としました。サーバー・Web は通常の描画に加えて奥書やデモ指示生成にも ChatGPT でサインインを使えます。Docker Desktop のコンテナは、固定の戻りの番号を PC のループバックへ公開し、コンテナ内のサーバーが自分で戻りを受けます（下の「リリース版・ソースビルドのコンテナで接続する」）。モデル検査は対象外です。Android の現行の接続は [Android 仕様](../../android/ANDROID_SPEC.ja.md)、Apple（macOS / iPad / iPhone）の現行の接続は [Swift 仕様](../../apple/SWIFT_SPEC.ja.md) を参照してください。

## Vision のモデルを公開する

設定の「モデル設定」で「ChatGPT でサインイン」を選び、「モデル選択」を開いて LLM／Vision の用途と公開状態を保存します。用途の保存がないモデルは両用途となり、用途なしのモデルは公開できません。「Vision」で絞り込むと対象を確認できます。公開した Vision モデルは、奥書・画像から書く作品・見比べなどの Vision 選択肢に「ChatGPT でサインイン」として表示されます。モデルの詳細情報は取得元の参照表示です。

用途は登録内の `model_purposes` へ保存します。`GET/PUT /api/me/chatgpt/models/settings` の応答は各モデルの `purposes` と従来の `enabled`／`enabled_models` を返し、PUT は `profile_id`、`generation`、`published_models` と任意の `model_purposes` マップを受けます。マップを省くと既存用途を保持し、指定したモデルだけを更新します。

Vision の要求は開始時の本人・プロファイル ID・世代を固定して Responses へ画像とテキストを送ります。ツール・温度・出力トークン上限を送らず、完了した応答の `output_text` を連結して読みます。未公開・一覧外・Vision 用途なしなら要求を送らず `chatgpt_model_not_offered` で断ります。途中の切断・未完了・拒否は回答として使いません。奥書のキャッシュも登録ごとに分離し、公開を撤回したモデルには再利用しません。

## 同じ PC で接続する

サーバーのソースディレクトリで、先に `uv sync --frozen --inexact` でロック済み依存を同期します。共有コアのネイティブ wheel が必要です。[サーバーのセットアップ](../../SETUP.ja.md#サーバーのセットアップ) に従って作成・インストールし、`core/` を更新したら作り直します。以下の起動・認証ヘルパーでは `--no-sync` で既存の wheel を保持します。既存の DB・管理者設定とともに起動します。

```sh
INKU_CHATGPT_PLAN_ENABLED=1 INKU_DEVELOPER_MODE=1 \
  uv run --frozen --no-sync inku-chatgpt serve --host 127.0.0.1 --port 8100
```

設定の「ChatGPT でサインイン」の「ChatGPTにサインイン」から本人がサインイン・同意します。コールバックは同じ PC の `http://127.0.0.1:<port>/auth/callback` です。戻り画面は設定の表示言語に合わせ、認証の完了と失敗を区別します。拒否・中止・5 分の期限切れは失敗として表示します。ポップアップを遮断した場合は画面の「認証画面をもう一度開く」で開けます。1 ワーカー・リロードなしで、通常の直 uvicorn 起動やローカル LAN バインドでは有効にしません。認証後は下の「登録・モデル・利用枠」で公開モデルを設定し、描画モデルを選びます。[認証手順](https://developers.openai.com/siwc/token-sharing-open-source/sign-in)

## 別ホストの自己ホストで接続する

設定の独立した「ChatGPT でサインイン」タブで「inku ChatGPTで接続」を押すと、この Mac にセットアップした専用アプリ「inku ChatGPT」を開きます。Chrome または Brave はウィンドウの上にアプリを開くかの確認を出すので、「inku ChatGPT を開く」を押します。開かない場合は画面の「inku ChatGPTをもう一度開く」で再度開けます。アプリ未導入の場合は、運用者がこの Mac へセットアップしてから進めます。

Mac の確認画面には保護された接続で取得した inku 本人の名前・ID と移送先ホスト ID が表示されます。接続先を確認して「続ける」を押すと、設定を始めた Chrome または Brave で OpenAI 認証・利用同意へ進み、同じブラウザのコールバックへ戻ります。ブラウザを開けない場合に別のブラウザへ自動で切り替えません。

認証後の封印と移送は専用アプリが一回ずつ行います。完了して Web のページへ戻ると、ページが接続状態を読み直します。Mac の確認・完了・失敗の理由は設定の表示言語に合わせます。OpenAI 自身の認証画面の文言は OpenAI が提供します。失敗時は理由を表示して止まり、自動再試行しません。既に別の inku 本人へ固定した Mac ではその接続を拒否します。

起動リンクの `inku-chatgpt://connect` には本人 ID・同意指定・新しい登録の指定（`new_registration=1`、アカウントが替わった時だけ）に加え、固定のブラウザ指定（`chrome`／`brave`）と表示言語（`ja`／`en`）を載せます。任意のアプリやコマンドは指定できません。Brave は公開の `navigator.brave.isBrave()` で識別します（[Brave の公式案内](https://github.com/brave/brave-browser/wiki/Detecting-Brave-(for-Websites))）。OAuth の URL・コード・トークンや転送する登録の本文をリンクへ含めません。「表示・操作」「モデル設定」「その他（サーバー）」などの既存設定は元のページに残ります。以下は運用者向けの同じ接続手順です。

Mac で認証し、自己ホストだけが更新を所有します。Web 全体の HTTPS 化は前提条件にしません。コードとトークンは LAN HTTP へ送らず、OpenAI 通信は固定 HTTPS、コールバックは Mac の HTTP ループバック、選択登録の移送は運用者の保護された専用 SSH 経路です。[公式手順](https://developers.openai.com/siwc/token-sharing-open-source/self-hosted-vms)

自己ホストは明示有効化とモード条件を維持し、次の入口で起動します。

```sh
uv run --frozen --no-sync inku-chatgpt serve --self-hosted --host 0.0.0.0 --port 8100
```

運用者は DB で検証済みの本人所有者へ固定した `inku-chatgpt recipient --owner-id <verified-owner-id>` を実行し、公開受信者（recipient）JSON を Mac へ安全に渡します。Mac で 0600 ファイルとして保存し、このアプリ専用の認証を行います。

Mac のサーバーのソースディレクトリで `uv sync --frozen --inexact` を実行した後、[サーバーのセットアップ](../../SETUP.ja.md#サーバーのセットアップ) に従って共有コアのネイティブ wheel を作成・インストールします。`core/` を更新したら wheel を作り直してください。

```sh
INKU_CHATGPT_PLAN_ENABLED=1 INKU_DEVELOPER_MODE=1 \
  uv run --frozen --no-sync inku-chatgpt authorize --recipient recipient.json \
  --browser brave --language ja
```

CLI の `--browser` は `chrome`／`brave` だけ、`--language` は `ja`／`en` だけを受けます。省略した旧 CLI 操作は Chrome・英語を維持します。本人が指定ブラウザの ChatGPT アカウントと許可内容を確認します。成功結果の非秘密 `profile_id` で一登録だけを封印します。

```sh
INKU_CHATGPT_PLAN_ENABLED=1 INKU_DEVELOPER_MODE=1 \
  uv run --frozen --no-sync inku-chatgpt export --recipient recipient.json \
  --profile-id <profile-id> --output sealed.json
```

専用 SSH 経路は封印 JSON だけを自己ホストの `inku-chatgpt import` の標準入力へ渡します。一般ソース配備や LAN API アップロードには含めません。受信者情報は 30 分有効です。同じ封印の再送は同じ受領結果を返し、内容の違う再送は拒否します。

`export` は Mac のトークンを消し、更新所有権を手放してから完了します。`import` は受信ホストのインストール ID を保ち、そのホスト専用鍵で再暗号化します。Mac の鍵を共有せず、`export` 後の失敗を理由に旧リフレッシュトークンを復活させません。

登録はホストごとに 1 つです。`authorize` はその登録を、保存したクライアント ID と、残した ID トークンの `id_token_hint` でサインインし直します（OpenAI 側に新しい項目は増えません）。登録が無い時だけ新しく登録します。利用許可の追加は明示 `--consent`、別の ChatGPT アカウントへ替える時は `--new-registration`（前の登録を置き換えます）を使います。初回交換失敗でも発行済みクライアント ID を保存し、次の `authorize` がそのクライアント ID で再試行します。

## リリース版・ソースビルドのコンテナで接続する

Docker Desktop の `deploy/docker-desktop/compose.yaml` とソースビルドの `compose.yaml` は、ブラウザと同じ PC でコンテナを動かします。この 2 つは `.env` に `INKU_CHATGPT_PLAN_ENABLED=1` と `INKU_CHATGPT_SELF_HOSTED=1` を足して起動すれば、Web の設定の「ChatGPT でサインイン」で「ChatGPTにサインイン」を押すだけで接続できます。専用アプリ・コマンド・登録の移送は要りません。そのブラウザで OpenAI のサインインと利用同意を済ませると、コンテナ内のサーバーが戻りを受け、認可から保存まで自分で行います。画面は「接続済み」になり、続けて下の「登録・モデル・利用枠」でモデルを公開して選びます。

戻りの番号は `INKU_CHATGPT_CALLBACK_PORT`（既定 18455）です。Compose はこの番号を PC の `127.0.0.1` にだけ、コンテナ内と同じ番号で公開し、サーバーはコンテナ内で `INKU_CHATGPT_CALLBACK_BIND=0.0.0.0` に待ちます。コールバックは `http://127.0.0.1:18455/auth/callback` で、LAN の他の PC からは届きません。起動時にこの番号を他のプログラムが使っていると Docker がコンテナを起動しないため、`.env` で `INKU_CHATGPT_CALLBACK_PORT` を別の番号に変えます。待ち受けはこの番号で 1 件ずつで、前のサインインがこの番号を持つ間の次の開始は `chatgpt_attempt_busy` で断ります。番号を設定しない自己ホスト（LAN のサーバー用の `deploy/compose.yaml` など）は、下の別の道を使います。

使用する Compose の `.env` で `INKU_CHATGPT_PLAN_ENABLED=1` と `INKU_CHATGPT_SELF_HOSTED=1` を設定します。リリース版 `deploy/compose.yaml` は通常ログインと `INKU_DEVELOPER_MODE=0` を保持します。ソースビルドの `compose.yaml` も同じ ChatGPT 設定を受けます。API イメージの `inku-server` は両方が有効なとき、`inku-chatgpt serve --self-hosted` と同じ検証入口で 1 ワーカー・リロードなしの API を起動します。環境変数だけでは直 uvicorn 起動を有効にしません。

コンテナの保存先は API の永続ボリューム内の `/data/chatgpt` です。実行 UID 10001 が所有する 0700 ディレクトリ・0600 ファイルで、再作成後もホスト ID と専用暗号鍵を保持します。他のソース版の認証ディレクトリや鍵をコピーせず、コンテナ用に新規認証します。ボリュームを削除するとこの識別情報と認証も失います。既存ボリュームに同ディレクトリを手作業で用意した場合も所有者・権限を合わせます。

### 別の道：Mac ヘルパーと CLI で移送する

ブラウザがコンテナと別の PC にある LAN のサーバーでは、戻りをコンテナで受けられません。Mac で認証して登録を移送します。専用 Mac ヘルパーを使う場合、サーバーが固定の `helper_target=container` を返したときだけ起動リンクに `target=container` を付けます。運用者はヘルパーのコンテナ接続先を事前に固定します。リンクでホスト、パス、コマンドを選べません。ソース版の既定リンクは `target` を省略します。

汎用の運用手順では、コンテナホスト上の Compose ディレクトリで本人 ID を検証し、公開受信者情報を作ります。コンテナイメージにはネイティブ wheel が入っているため、コンテナホストから実行する `recipient`・`import` に wheel の準備は不要です。

```sh
umask 077
docker compose exec -T --user 10001:10001 api \
  inku-chatgpt recipient --owner-id <verified-owner-id> > recipient.json
```

受信者情報を保護された SSH 等で Mac へ渡し、0600 ファイルとして保存します。Mac ではコンテナ専用の認証保存先を使い、作者が Chrome で認証・同意します。コールバックは Mac の `127.0.0.1` であり、Docker 内では受けません。

Mac のサーバーのソースディレクトリで `uv sync --frozen --inexact` を実行した後、[サーバーのセットアップ](../../SETUP.ja.md#サーバーのセットアップ) に従って共有コアのネイティブ wheel を作成・インストールします。`core/` を更新したら wheel を作り直してください。

```sh
INKU_CHATGPT_PLAN_ENABLED=1 INKU_DEVELOPER_MODE=1 \
  INKU_CHATGPT_AUTH_DIR="$HOME/.config/inku-chatgpt-container" \
  uv run --frozen --no-sync inku-chatgpt authorize --recipient recipient.json \
  --browser chrome --language ja --consent
INKU_CHATGPT_PLAN_ENABLED=1 INKU_DEVELOPER_MODE=1 \
  INKU_CHATGPT_AUTH_DIR="$HOME/.config/inku-chatgpt-container" \
  uv run --frozen --no-sync inku-chatgpt export --recipient recipient.json \
  --profile-id <profile-id> --output sealed.json
```

封印 JSON だけを保護された経路でコンテナホストへ渡し、0600 ファイルから API の標準入力へ取り込みます。

```sh
docker compose exec -T --user 10001:10001 api inku-chatgpt import < sealed.json
```

`recipient` と `import` は DB の本人とモードを検証しますが、CLI 実行を API 起動済みとは扱いません。取り込み後の更新はコンテナだけが所有します。Web の「ChatGPT でサインイン」の画面を開き直して接続を読み直した後に、公開モデルを選択・保存し、描画モデルを明示選択します。

## 登録・モデル・利用枠

接続完了後の案内から「モデル設定を開く」を押します。設定の「モデル設定」で「ChatGPT でサインイン」を選び、「モデル選択」→「モデルリスト取得」の順に進みます。取得中の表示と件数・モデル名を確認し、描画に使うモデルへチェックを付けて「保存」します。他プロバイダーと同じ選択画面を使いますが、公開先は接続した本人だけです。API キーや接続先 URL の設定はありません。空の一覧やエラーは理由を表示します。既存の接続でも、この公開設定を一度保存します。

保存後に描画の「モデル選択」を開き、ChatGPT でサインインから描画モデルを選びます。一覧の取得だけではモデルを公開・自動選択しません。普通の利用者は本人の ChatGPT モデルだけ、管理者は既存の共有プロバイダーも管理できます。

記述タブでは、モデル名の右にある「利用枠を管理」リンクから ChatGPT の利用枠画面を別タブで開けます。選択モデルが利用不可の場合は警告を表示します。

描画が失敗した後も、モデルを選び直してそのまま描画できます。新しい描画の開始時に前の失敗表示を消すため、ページの再読込みは不要です。

画面は 1 つの接続の登録ラベルと状態を表示し、その状態の操作を 1 つだけ出します（サインイン、プラン利用の許可、利用枠の上限からの再開、アカウントが替わった時の新しい登録でのサインイン）。トークン、PKCE 検証子、ID トークン、認可 URL を画面・ログ・ブラウザストレージへ出しません。

登録はホストごとに 1 つで、起動の後に最初に読む時、ほかの登録と未完了の登録を片付けます。認可待ちの上限は所有者ごとに 1 件・全体 4 件です。保存先は既定 `~/.config/ddl-server/chatgpt`（`INKU_CHATGPT_AUTH_DIR` で変更）、0700 ディレクトリと 0600 ファイルです。専用 `credential.key` による `enc:v1:` 暗号化を使い、平文互換や復号失敗の黙認はありません。既存 API キーの鍵は変更しません。

本人の `models[].visibility=list` を OpenAI の順序と `display_name` で表示し、公開したモデルを `chatgpt:<slug>` として選びます。inku の公開設定は OpenAI の可視性とは別で、所有者・プロファイルごとに暗号化保存します。同一アカウントの再認証・受信ホストでの再取り込みは公開設定を保持します。共有 API キープロバイダーや修飾なしの名の所有者へ混ぜません。

外部カタログのキャッシュは所有者・プロファイル・世代ごとに 5 分で、設定・描画候補を開くだけでは外部取得せず、保存した一覧を読みます。サインアウト・再認証の世代の変化・モード変更で候補を破棄し、消えた指定や未公開の指定は利用不可として保持します。別プロバイダーへの変更は明示選択が必要です。

応答に補助的なメッセージが含まれていても、正しい完了関数呼出しの引数だけを採用します。メッセージ本文から JSON を推測しません。「描画用の関数呼出し形式と一致しませんでした」は応答形式の診断で、再認証の指示ではありません。

利用枠の上限に達したときは同じ登録の後続送信を止めます。もう送った分は、答えが届くまで待ちます。「利用枠を管理」から ChatGPT の利用枠画面へ進み、回復後に本人が「利用枠を確認して再試行」を選びます。401/403 だけでトークンを削除せず、認可・利用枠上限・未対応機能・一時通信失敗を区別します。[モデルと推論](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference)・[復旧](https://developers.openai.com/siwc/token-sharing-open-source/errors-and-recovery)

## 描画とサインアウト

写生文、色カタログ選択、言葉で描く（`read_and_draw` の書く・見比べ）、型を埋める、構図の読み、法則の段、配色の段、画像から書く作品（Vision 公開モデル使用時）、可視ホールの補完、作品名（`work_title`）へ同じ描画モデルを使います。構図の読みは `read_composition` を、法則の段は `choose_laws` を、配色の段は `choose_colors` を受け、観測の時間と利用量は主段から分けてそれぞれ `composition`・`laws`・`colors` へ記録します。読み・法則・配色が使えないときの既定フォールバックは共有 Rust が決めます。Rust のプロンプト・スキーマ・検証・再試行・Score/SVG は継承します。Responses は `store:false`・SSE で、温度や出力トークンの旧パラメータを流用せず、必要な JSON を一つの名前空間付き関数呼出しで受け取ります。正しい `response.completed` だけを採用し、途中切断、拒否、未知ツール、サイズ超過、後続の利用枠超過では部分 JSON があっても失敗です。

実行は開始時のプロファイル・世代へ固定し、再認証は次の実行に適用します。キャンセル、サインアウト、inku ログアウト、モード変更、サーバー終了は新規通信と遅い結果の採用を止めます。プロファイルごとに同時に 4 本まで送り、超えた分は空くのを待ちます。トークンの更新は所有者単位で 1 つずつです。サインアウトは、離れた所のボタンをその場で確かめてから行い、ローカルのトークンを直ちに消し、登録の識別情報・クライアント ID・ホスト ID・公開設定を残します。OpenAI には登録を消す API が無いため、inku に削除はありません。ChatGPT の設定で inku の接続を外せ、外した後のサインインは新しい登録になります。リモート失効の失敗は未確認と表示します。[セッション](https://developers.openai.com/siwc/token-sharing-open-source/profiles-and-sessions)

## 確認結果の読み方

実装、HTTP モック確認、配備、本人 OAuth／取り込み、実アカウント推論は別の結果です。画面表示やモック成功だけで、そのアカウントの利用可否と描画の成功は確定しません。本人 OAuth／取り込みの後、提供モデル一つで短い描画を確認します。[制約](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations)
