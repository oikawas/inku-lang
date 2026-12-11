# inku セットアップガイド

この文書は、`inku` を導入して最初の 1 枚を描ける状態にするまでのガイドです。macOS アプリの導入、プラットフォーム共通の API キー・モデル設定、Docker コンテナ運用、ソースからのサーバー・Web UI・CLI の起動手順をまとめています。

> 日本語版が正本です。英語版は [`SETUP.md`](SETUP.md) にあります。

## 1. 導入方法を選ぶ

利用環境に合わせて、次のいずれかの方法で始めます。

画面の手順を順に追う手引きは [使い方](https://oikawas.github.io/inku-lang/help/)（Web 版：Docker Desktop での導入から最初の作品・推敲・共有カードまで）にある。

| 方法 | 向いている用途 | 必要なもの | 詳細 |
|---|---|---|---|
| **macOS アプリ** | Mac で最も手軽に始める（サーバー不要） | macOS 15 以降 | [macOS 版の導入](#macos-版の導入) |
| **Docker（リリース版イメージ）** | Linux / Mac / Windows でマルチユーザー運用・常時稼働する | Docker Engine / Compose v2 | [コンテナで動かす（Docker）](#コンテナで動かすdocker) ／ [`deploy/README.md`](deploy/README.md) |
| **Docker Desktop（公開イメージ）** | 手元の PC で、ソースを取らずにシングルユーザー Web UI を使う | Docker Desktop | [公開イメージで始める](docs/guide/docker-desktop.ja.md#公開イメージで始める) ／ [使い方](https://oikawas.github.io/inku-lang/help/) |
| **Docker（ソースからビルド）** | 手元の PC でシングルユーザー Web UI や ChatGPT でサインインを試す | Docker Desktop / Git | [コンテナで動かす（Docker）](#コンテナで動かすdocker) ／ [Docker Desktop で始める](docs/guide/docker-desktop.ja.md) |
| **Android アプリ** | Android 端末単体で使う（カメラ入力あり） | Android 15 以降（arm64） | [APK のインストール](docs/guide/android-apk.ja.md) |
| **ソースから直接起動** | 開発・カスタマイズ・CLI の直接利用 | Python 3.12+ / `uv` / Rust / Node.js | [ソースから動かす](#ソースから動かす開発自前運用向け) |

どの方法で導入しても、文章や画像から絵を描くには LLM の接続設定（API キー、ChatGPT でサインイン、またはローカル LLM）が必要です。導入後は [API キーとモデルの設定](#api-キーとモデルの設定全プラットフォーム共通) に進んでください。

---

## macOS 版の導入

macOS アプリは Rust の共有コアを同梱したスタンドアロンアプリです。inku サーバーや Python ランタイムは不要で、作品と設定はすべて Mac 内に保存されます（カメラ機能はありません）。

- **対応 OS**: macOS 15 以降
- **対応アーキテクチャ**: Universal バイナリ（Apple Silicon `arm64` / Intel `x86_64`）
- **署名・公証**: Developer ID 署名（Hardened Runtime）・Apple 公証済み
- **注意**: Intel 実機および macOS 15 実機での動作は未確認です。

### インストールと初回起動

1. [GitHub Releases](https://github.com/oikawas/inku-lang/releases) で最新の macOS 版のリリース（タグが `macos-v` で始まるもの）を開き、`Inku-macOS-<版>.dmg` と `SHA256SUMS` を同じフォルダへダウンロードします。
2. そのフォルダでターミナルからハッシュを照合します。`SHA256SUMS` には第三者ライセンス通知のファイルも載っています。`--ignore-missing` はダウンロードしていないファイルを飛ばします。`Inku-macOS-<版>.dmg: OK` と出れば一致です。

```sh
shasum -a 256 --ignore-missing -c SHA256SUMS
```

3. `.dmg` を開き、`Inku.app` を「アプリケーション」フォルダへドラッグしてコピーします。
4. `Inku.app` を起動します。

初回起動時の記述欄にはサンプルの文章（`山の向こうに月が昇る`）が入っています。文章から描くには、生成ボタン上の案内の「接続設定を開く」（またはメニューから設定 →「モデル設定」）を開き、次章の手順で API キーや ChatGPT でサインイン、ローカル LLM を設定してください。なお、モデル未設定の状態でも DDL ファイルを開く（`⌘O`）または直接 DDL を入力すれば、決定的な描画（DDL → SVG）を試せます。

### データの保存先・更新・削除

- **作品・設定の保存先**: `~/Library/Application Support/app.inku.macos/`
  - `inku.sqlite`（作品・系譜・実行記録・送信予算）、`thumbs.sqlite`、`providers.json`（接続設定）、`interface.json`（表示・選択設定）、デモ設定、バッチ記録、ChatGPT でサインイン利用時の `personal-chatgpt/`、有効時の `drawing-logs/` が入ります。
- **認証情報の保存先**: API キーは macOS のログインキーチェーン（service `app.inku.provider-credentials`）に保存され、平文ファイルには書かれません。ChatGPT でサインインの認証ボールト鍵も別項目（service `app.inku.chatgpt-plan.vault-key`）に保存されます。
- **更新方法**: 自動更新はありません。アプリを終了し、新しい `.dmg` 内の `Inku.app` で「アプリケーション」のアプリを上書きしてください。作品データと設定は保持されます。
- **アンインストール**: `Inku.app`、上記の `~/Library/Application Support/app.inku.macos/` フォルダ、およびキーチェーンの該当項目を削除します。

### ソースからビルドする（開発者向け）

手元のソースから macOS / iPadOS / iOS アプリをビルドする手順（XcodeGen・Rust ターゲット・署名済み `.dmg` 作成・`--install` オプションなど）は [`apple/README.ja.md`](apple/README.ja.md) を参照してください。

---

## API キーとモデルの設定（全プラットフォーム共通）

inku にはクラウド LLM モデル自体は同梱されていません。利用するサービス（OpenAI、Anthropic / Claude、Google Gemini、ChatGPT でサインイン、ローカル LLM）のうち 1 つ以上を設定して使います。複数のサービスを同時に登録し、作品ごとにモデルを切り替えることもできます。

### 1. サービスごとの準備とキーの取得

| サービス | 認証方式 | 取得・準備手順の目安 | 特徴・注意点 |
|---|---|---|---|
| **OpenAI API** | API キー (`OPENAI_API_KEY`) | [OpenAI Platform](https://platform.openai.com/) にログインし、請求設定（クレジット購入・利用上限設定）を行ったうえで API Keys 画面からキーを発行します。 | 従量課金。ChatGPT の月額プランとは課金・利用枠が別です。 |
| **ChatGPT でサインイン** | 本人 OAuth（API キー不要） | 有効な ChatGPT サブスクリプションが必要です。**API キー設定欄に OAuth トークンを登録しないでください。** 必ず各アプリの専用「ChatGPT でサインイン」画面（または専用コマンド）から本人認可します。 | 自分の ChatGPT プランの利用枠で描画します。利用可否と使えるモデルは認可後のモデル一覧で確認します。詳細は [ChatGPT でサインイン](docs/guide/chatgpt-plan.ja.md) を参照してください。 |
| **Anthropic (Claude) API** | API キー (`ANTHROPIC_API_KEY`) | [Anthropic Console](https://console.anthropic.com/) でアカウント作成・請求設定を行い、API Keys 画面からキーを発行します。 | 従量課金。Claude.ai の月額プランとは別課金です。 |
| **Google Gemini API** | API キー (`GEMINI_API_KEY`) | [Google AI Studio](https://aistudio.google.com/) で API キーを発行します（利用枠や有料プランは Google Cloud の請求設定で管理します）。 | 無料枠があるモデルもありますが、無料枠はレート制限が厳しめです。標準の Gemini 接続には既定のレート制限（30 RPM / 16,000 TPM / 14,400 RPD）が用意されています。 |
| **ローカル LLM** | API キー不要（Ollama / MLX / LiteRT-LM） | 手元の PC に Ollama 等を導入してモデルを取得します（下の「ローカル LLM を使う」参照）。 | API 課金なしで実行できますが、機体のメモリ・処理時間とモデルの精度に依存します。 |

> **参考**: `Ollama Cloud`（`OLLAMA_CLOUD_API_KEY`）も標準接続として利用できます。`NVIDIA NIM`（`NVIDIA_API_KEY`）は開発者向け枠（`developer_only`）のため、通常運用では非表示で、`INKU_DEVELOPER_MODE=1` のときのみ表示されます。

### 2. アプリへの反映方法

キーや認証を登録したあと、**モデル一覧を取得して使うモデルを有効化（公開）し、制作画面で描画モデルとして選択する**のが全プラットフォーム共通の流れです。

#### macOS アプリ

1. **API キーの場合**:
   - メニューの「設定」（`⌘,`）→「モデル設定」を開き、使いたいサービス（OpenAI API Platform / Claude API / Gemini API / Ollama など）のカードを選びます。
   - 「接続設定」を開いて API キーを入力し、「保存」を押します（キーはログインキーチェーンに保存され、再表示されません。変更時は「削除…」のあとに再保存します）。
   - 「モデル選択」→「モデルリスト取得」で候補を取得し、使うモデルにチェックを付けて「保存」します。
2. **ChatGPT でサインインの場合**:
   - 設定の「ChatGPT でサインイン」で機能を有効化・同意し、既定ブラウザでサインインします（初期状態は無効です）。
   - 設定の「モデル設定」→「ChatGPT でサインイン」→「モデル選択」→「モデル一覧を更新」で使用するモデルを選んで保存します。
3. 制作画面の「次の生成条件」から使用するモデルを選びます。

#### Web UI / Server（Docker・ソース起動）

設定方法は **管理 UI からの登録（推奨）** と **環境変数（`.env` / `export`）** の 2 通りがあります。同じプロバイダーに両方設定されている場合、**管理 UI から DB に保存した値が環境変数より優先**されます。

1. **管理 UI から登録する（暗号化保存）**:
   - 管理者（またはシングルユーザーモードのユーザー）で Web UI にログインし、設定 →「モデル設定」を開きます。
   - 利用するプロバイダーを選んで API キーを入力・保存します（キーは DB 内に暗号化保存され、画面には再表示されません）。
   - 「モデル選択」→「モデルリスト取得」で使用するモデルを公開保存し、制作画面のモデル選択（`LLM` / `Vision`）で選びます。
2. **環境変数で渡す**:
   - ソース起動ならシェルで `export`、Docker なら `.env` に記述します。
   - **コンテナ利用時の注意**: 現在の `compose.yaml` と `deploy/compose.yaml` は `OPENAI_API_KEY`・`ANTHROPIC_API_KEY`（および開発者用 `NVIDIA_API_KEY`）をコンテナへ渡しますが、**`GEMINI_API_KEY` と `OLLAMA_CLOUD_API_KEY` は compose の環境変数定義に含まれていません**。コンテナで Gemini を使う場合は、管理 UI のモデル設定からキーを登録してください（または compose ファイルに環境変数を追記します）。
3. **ChatGPT でサインインを使う**:
   - 既定では無効です。`INKU_CHATGPT_PLAN_ENABLED=1`（コンテナ・自己ホスト時はさらに `INKU_CHATGPT_SELF_HOSTED=1`）を設定し、[ChatGPT でサインイン](docs/guide/chatgpt-plan.ja.md) または [Docker Desktop で始める](docs/guide/docker-desktop.ja.md) の手順で接続します。Docker Desktop のコンテナでは、Web の設定の「ChatGPTにサインイン」を押すだけで接続できます。接続後、設定の「モデル設定」→「ChatGPT でサインイン」で公開モデルを保存します。

#### Android アプリ

- 設定 →「モデル設定」で各サービスの API キーを入力・保存します（Android Keystore で暗号化保存されます）。
- ChatGPT でサインインは、設定 →「ChatGPT でサインイン」から Chrome で本人サインインを行い、設定「モデル設定」でモデルを取得・公開します。
- 端末内のローカルモデル（LiteRT-LM / Gemma 等）を使う場合は、ライセンス同意後に端末内へモデルをダウンロードします（端末内モデルは「型で描く」専用・構図なし）。詳細は [APK のインストール](docs/guide/android-apk.ja.md) を参照してください。

#### CLI（`inku-cli`）

- CLI 自身は API キーを持たず、接続先サーバーで設定・公開済みのモデルを使います。
- 既定モデルは `inku-cli models` で設定でき、1 回だけ別のモデルを使う場合は `--stage1-model openai:<model>` や `--stage1-model chatgpt:<slug>` のように `provider:model` 形式で指定します。

### 3. ローカル LLM（Ollama・MLX・LiteRT-LM）を使う

inku は OpenAI 互換のローカルエンドポイントとして [Ollama](https://ollama.com) に接続できます。さらに Web UI / Server と macOS アプリではカスタム接続として **MLX (`mlx-vlm`)**、Android アプリでは端末内蔵の **LiteRT-LM** を選択できます。

> **ローカル LLM の前提と計測状況**: ローカルモデルの導入・起動・モデル取得・接続先管理は利用者が別途行います。**リポジトリ内の Ollama 実測データ（10 モデル）は 2026-07-29（Build 764）の旧パイプライン（旧 Stage 1 / Stage 2）で計測したものです。** 現行の「言葉で描く」「型で描く」構成では再計測していません。また、Ollama の標準検証カタログに Vision モデルは含まれていません（同梱の `local-mlx` カタログには Vision 対応候補が収録されています）。

#### Ollama を使う基本手順（Server / Docker / macOS）

1. **コンテキスト長を広げる**: プロンプトがあふれると指示の大部分が黙って切り捨てられます。十分な長さを確保して Ollama を起動してください（旧 Stage 2 計測時でも 12,000〜14,600 トークンを消費していました）。

```sh
export OLLAMA_CONTEXT_LENGTH=16384
```

2. **モデルを取得する**: タグは量子化まで明示することを推奨します（素タグは上流で差し替わります）。以下は旧計測時の例であり、現行パイプラインでの推奨ではありません。

```sh
ollama pull qwen3.5:4b-q4_K_M
```

3. **接続先を指定する**:
   - 同一マシン上の Server / macOS アプリでは既定の `http://localhost:11434/v1` のまま接続できます（API キー不要）。
   - **Docker コンテナからホストの Ollama へ接続する場合**、コンテナ内の `localhost` はコンテナ自身を指すため届きません。`deploy/compose.yaml` では `host.docker.internal` が解決済みなので、`.env` に次を指定します（ルート `compose.yaml` で使う場合は compose 側に `OLLAMA_BASE_URL` と `extra_hosts` の追加が必要です）。

```sh
OLLAMA_BASE_URL=http://host.docker.internal:11434/v1
```

4. **モデルを有効化して選ぶ**:
   - Web の管理 UI または macOS アプリの「モデル設定」で Ollama のモデル一覧を取得し、使用するモデルを公開保存します。
   - 制作画面のモデル選択（`LLM`）でそのモデルを選びます（画像入力を使う場合は `Vision` を別途選びます）。
   - CPU だけでも動作しますが、GPU があった方が待ち時間は大幅に短くなります。

### 4. 1 枚描画あたりの API コスト目安と注意点

inku は 1 枚の絵を生成するあいだに、設定されたモードとオプションに応じて LLM を **複数回** 呼び出します。

#### 1 枚あたりの LLM 呼び出し回数（正常系・リトライなし）

| 操作・モード | 呼び出し回数 | 内訳 |
|---|---|---|
| **言葉で描く**（既定：写生あり・構図あり・Vision 対応モデル） | **5 回** | 読み（写生）→ 構図・法則 → DDL 執筆 → 描画結果を見て 1 回修正 → 配色（最小構成：写生オフ・構図オフ・非 Vision なら **1 回**） |
| **型で描く**（構造化生成） | **4〜5 回** | （写生オン時 +1）→ 型を埋める → 構図の読み → 法則 → 配色（未読句の補完承認時に +1） |
| **画像から描く**（Vision） | **1〜2 回** | 画像から DDL 執筆 → 見比べ修正 |
| オプション加算（色カタログ自動選択） | **+1〜2 回** | 文入力時は通常 +2 回（色の読み → カタログ選択。色手がかり無しのシード選択時は +1 回）、画像入力時は +1 回 |
| オプション加算（作品名の自動生成） | **+1 回** | 「作品名を自動で付ける」（既定オフ・文入力時） |
| **DDL 手動編集・色カタログ切替・配置引き直し・再描画** | **0 回（無料）** | DDL から先のコンパイル・描画はすべてローカルの Rust コアで決定的に処理されます |

#### 1 枚描画あたりの金額目安（参考値・2026-12-02 見積もり）

以下は、2026-12-02 に既定のフル構成（**言葉で描く・写生あり・構図あり・配色自動・リトライなし**）で 2 題（叙述・幾何学）を各 1 回ずつ描いた際の実測トークン数から、各社の公式通常単価（短い文脈）で見積もった **1 枚あたりの参考費用** です（公式単価からの見積もりであり、実際の請求額ではありません）。

| モデルのクラス | 代表モデル | 1 枚描画あたりの参考目安（USD） |
|---|---|---|
| **軽量・高速モデル** | `Luna 6`（$0.0102）、`Haiku 5.5`（$0.0153） | 約 **$0.01〜$0.02**（約 1.5〜3 円相当） |
| **標準・中堅モデル** | `Terra 6.1`（$0.0418）、`Hydrogen 4`（$0.0684〜$0.1004）、`Sol 6.2`（$0.1531）、`Carbon 4`（$0.1225〜$0.2215）、`Neon 4`（$0.2295〜$0.2858）、`Sonnet 5.5`（$0.2783） | 約 **$0.04〜$0.29**（約 6〜45 円相当） |
| **上位・最上位モデル** | `Opus 5.5`（$0.4750）、`Astra 6.2`（$0.5224）、`Fable 5.2`（$1.1205） | 約 **$0.48〜$1.12**（約 70〜170 円相当） |
| **無料枠モデル（Gemini API）** | `Gemma 4 31B` | **$0.0000**（無料枠の適用条件・制限あり） |
| **ChatGPT でサインイン** | プラン提供モデル | **API 従量課金なし**（ChatGPT プランの利用枠を消費） |
| **ローカル LLM** | Ollama / MLX / LiteRT-LM | **API 課金なし**（端末リソースと電気代のみ） |

<details>
<summary>モデル別の 1 枚あたり見積もり詳細（2026-12-02 調査・12 モデル）</summary>

| プロバイダー | モデル | 公式単価（入力 / 出力 / キャッシュ、USD / 1M tokens） | 1 枚あたり見積もり（USD） |
|---|---|---|---:|
| OpenAI API | `Luna 6` | 0.1 / 0.5 / 0.01 | $0.0102 |
| OpenAI API | `Terra 6.1` | 1 / 5 / 0.05 | $0.0418 |
| OpenAI API | `Sol 6.2` | 2 / 10 / 0.1 | $0.1531 |
| OpenAI API | `Astra 6.2` | 8 / 40 / 0.4 | $0.5224 |
| Anthropic | `Haiku 5.5` | 0.1 / 0.5 / 0.01 | $0.0153 |
| Anthropic | `Sonnet 5.5` | 2 / 10 / 0.1 | $0.2783 |
| Anthropic | `Opus 5.5` | 4 / 20 / 0.2 | $0.4750 |
| Anthropic | `Fable 5.2` | 8 / 40 / 0.2 | $1.1205 |
| Google Gemini | `Gemma 4 31B` | 0 / 0 / 0 | $0.0000 |
| Google Gemini | `Hydrogen 4` | 1.5 / 7.5 / 0.075 | $0.0684〜$0.1004 |
| Google Gemini | `Carbon 4` | 4 / 20 / 0.2 | $0.1225〜$0.2215 |
| Google Gemini | `Neon 4` | 3 / 15 / 0.15 | $0.2295〜$0.2858 |

単価出典：[OpenAI Pricing](https://developers.openai.com/api/docs/pricing?latest-pricing-expanded=true&site_locale=en) / [Anthropic Pricing](https://platform.claude.com/docs/en/about-claude/pricing) / [Google Gemini Pricing](https://aistudio.google.com/docs/pricing)（2026-12-02 時点の通常料金・短い文脈）。

</details>

> **コストに関する重要な注意点**
> - 上記は公式単価から算出した参考見積もりであり、**実際の請求額ではありません**。最新の正確な単価や為替レートは必ず各プロバイダーの公式料金表で確認してください。
> - Gemini 系の幅は、キャッシュ済み入力数が記録されない段について「全量キャッシュ」と「全量通常入力」の両端で見積もった値です。また、API からトークン数が返されなかった送信分の費用は見積もりに含まれていません。Claude のキャッシュ書き込み加算や Gemma の無料枠条件も含まれていません。
> - 失敗・出力切れ時の自動再試行（既定で各段最大 4 回）や、推論トークンを多く使うモデル、長文入力、自動タイトルの併用により、実際の消費額は上記より増えることがあります。
> - **バッチ生成・デモ実行の前に、まず 1 枚だけ描いて消費量と待ち時間を確かめる**ことを強く勧めます（例：上位・最上位モデルで 50 枚バッチを回すと **$25〜$55 程度** に達します）。
> - 意図しない高額課金を防ぐため、**各プロバイダーの管理コンソール側で月額利用上限（Spend Limit）を設定**し、あわせて inku のモデル設定で **レート制限（RPM / TPM / RPD）** を設定してください。
> - 初回生成のあとの微調整は、DDL の直接編集・色カタログ切替・配置引き直しを使えば **追加の API コストは一切かかりません**。

---

## コンテナで動かす（Docker）

Docker Engine と Docker Compose v2 が必要です。コンテナで動かす道は 2 つあります。本番配置・永続化・版固定・HTTPS・ログの正本は [`deploy/README.md`](deploy/README.md) を参照してください。

### リリース版イメージを取得する（ビルドしない・マルチユーザー）

リリース版は GHCR のコンテナイメージ（`ghcr.io/oikawas/inku-api` / `ghcr.io/oikawas/inku-web`、`amd64` / `arm64`）として配布しています。ソースのビルドは不要です。

```sh
mkdir inku && cd inku
curl -O https://raw.githubusercontent.com/oikawas/inku-lang/main/deploy/compose.yaml
curl -o .env https://raw.githubusercontent.com/oikawas/inku-lang/main/deploy/.env.example
$EDITOR .env   # INKU_BOOTSTRAP_ADMIN_PASSWORD（8文字以上）と LLM の API キーを記入
docker compose up -d
```

- **`deploy/compose.yaml` では `INKU_BOOTSTRAP_ADMIN_PASSWORD` が必須です。** 通常のマルチユーザー運用（`INKU_SINGLE_USER=0`）でありセルフサインアップが無いため、空のままでは起動を拒否します。
- 起動後、Web UI は `http://localhost:5173`、API は既定でホスト自身の `http://127.0.0.1:8100` に公開されます。`admin` と `.env` に書いたパスワードでログインしてください。
- HTTPS での公開手順は [配置ガイド](deploy/README.md#serving-over-https--https-で公開する) を参照してください。

### ソースからビルドして動かす（シングルユーザー既定）

リポジトリ直下の `compose.yaml` は、`server/Dockerfile` と `web/Dockerfile` を使って手元のソースからイメージを組みます。手元の PC で開発中の版や ChatGPT でサインインを試す場合に使います。

```sh
docker compose up -d --build
```

- **ルート `compose.yaml` の既定はシングルユーザーモード（`INKU_SINGLE_USER=1`）です。** 自動アカウントでログイン不要のまま使えるため、`INKU_BOOTSTRAP_ADMIN_PASSWORD` は空でも起動します。
- 通常のログイン方式（マルチユーザー）で動かしたい場合は、`.env` またはコマンドラインで `INKU_SINGLE_USER=0` と `INKU_BOOTSTRAP_ADMIN_PASSWORD`（8 文字以上）を指定します。

```sh
INKU_SINGLE_USER=0 INKU_BOOTSTRAP_ADMIN_PASSWORD='change-this-password' docker compose up -d --build
```

- Web UI は `http://localhost:5173`、API は既定で `http://localhost:8101` に公開されます（`INKU_WEB_PORT` / `INKU_API_PORT` で変更可能）。DB と ChatGPT 認証は `inku-data` ボリュームに永続します。
- ChatGPT でサインインをコンテナで使う詳細手順は [Docker Desktop で始める](docs/guide/docker-desktop.ja.md) を参照してください。

---

## ソースから動かす（開発・自前運用向け）

### 配布パッケージの内容と必要な環境

公開リポジトリおよび配布用ソースパッケージには、Git 管理対象の公開ソースだけが含まれます。

含まれる主なディレクトリ・ファイル：

- `core/`: Rust 共有コア（コンパイラ・Score・レンダラー・パイプライン状態遷移・Python/UniFFI バインディング）
- `server/`: FastAPI バックエンド（`inku-server` / `inku-admin` / `inku-chatgpt`）
- `web/`: SvelteKit フロントエンド
- `cli/`: コマンドラインツール（`inku-cli`）
- `shared/`: Server と CLI が共有する Python パッケージ
- `apple/`: macOS / iPadOS / iOS クライアント（SwiftUI）
- `android/`: Android クライアント（Kotlin）
- `persistence/`: 共有永続化契約・作品パック仕様
- `manual/`: 利用マニュアル
- `docs/`: ガイド・アーキテクチャ資料・プラグイン作例
- `scripts/`: Git 設定やビルド補助スクリプト
- `experiments/`: 実験的実装（3D ビューアなど）
- `compose.yaml`, `server/Dockerfile`, `web/Dockerfile`, `.dockerignore`, `deploy/`, `Makefile`
- `README*.md`, `SPEC*.md`, `SETUP*.md`, `PLUGIN*.md`, `CHANGELOG*.md`, `PROJECT_CONTEXT*.md`, `LICENSE`

含まれないもの：`server/reference/`（版ごとに凍結した開発用参照コーパス）、`.env` / `.env.local`、API キーや認証情報、SQLite DB・履歴・生成画像・`cli/out/`、`node_modules/`・`.venv/`・ビルドキャッシュ。

必要な環境（ソースから動かす場合）：

- Python 3.12 以上（`server` / `cli` とも `requires-python = ">=3.12"`）
- [`uv`](https://docs.astral.sh/uv/)
- Rust（`core/rust-toolchain.toml` が指定する版）。サーバーと CLI が読み込む共有コアの native wheel を作るのに使います
- Node.js 22 以上を推奨（macOS ビルドのリファレンス更新では 22.13 以上が必要）
- npm

### PNG 出力について

PNG 変換は共有コア同梱の **resvg だけで行います（フォールバックはありません）**。共有コアの native wheel が無い環境では、劣化した画像を黙って返すのではなく例外で停止します。使われているラスタライザとその版は、サーバー起動時のログに 1 度だけ出力されます。

（以前は CairoSVG をフォールバックにしていましたが、`feTurbulence` / `feDisplacementMap` / `feGaussianBlur` を実装せず失敗もせずに落とすため、地の粒や画材フィルタが消えた誤った PNG が返る問題があり廃止しました。）

### ソースの展開と Git の初期設定

ソース tarball を使う場合は展開します。

```sh
tar xzf inku-lang-source-<build>.tar.gz
cd inku-lang-source-<build>
```

`git clone` から作業する場合は、共有カウンタ `web/BUILD_NUMBER` の競合を自動解決する merge driver を登録するため、クローン直後に次を実行します。

```sh
scripts/git/setup.sh
```

worktree は `.git/config` を共有するため 1 回で全体に効きます。実行を忘れても、リポジトリ直下の `make test` / `make test-server` / `make test-cli` / `make test-web` がテスト開始前に同じ設定を冪等に適用します。

---

## サーバーのセットアップ

```sh
cd server
uv sync
```

サーバーは共有 Rust コアを native wheel（`inku-render-python`）として読み込みます。wheel はサーバーの依存に含まれず、無いと起動できないため、`uv sync` のあとにビルドして入れます。`core/` を更新したときも同じ手順で作り直してください（コンテナイメージはビルド時に組み込み済みです）。

```sh
uvx maturin==1.13.3 build --manifest-path ../core/crates/inku-render-python/Cargo.toml \
  --release --locked -i .venv/bin/python --out /tmp/inku-native
uv pip install --python .venv/bin/python --no-deps /tmp/inku-native/*.whl
```

通常のマルチユーザーモードで初めて起動するときは、初期管理者ユーザー（既定名 `admin`）を作成するため 8 文字以上のパスワードを環境変数で指定します（手元だけのシングルユーザーで試す場合は `export INKU_SINGLE_USER=1` でも起動できます）。

```sh
export INKU_BOOTSTRAP_ADMIN_PASSWORD='change-this-password'
```

inku にはセルフサインアップがなく、アカウントを作れるのは認証済みの管理者だけです。**通常モードで初期管理者なしに空の DB を起動するとログインする手段がありません。** 設定を忘れた場合はパスワードを設定して再起動すれば作成されます。既にユーザーがいる DB では何も起きず、既存のパスワードが上書きされることはありません（空文字は未指定と同じ扱いです）。

管理者のパスワードを失った場合、Web UI からは取り戻せず `.env` も再読込されません。サーバー自身の環境から `inku-admin reset-password` で再設定します（ソース起動では、別途インストールした native wheel が削除されないよう `uv run --no-sync` を使います）。

```sh
# ソース起動の場合（server/ で実行）
uv run --no-sync inku-admin reset-password --username admin

# Docker コンテナの場合
docker compose exec api inku-admin reset-password --username admin
```

新しいパスワードは 2 度尋ねられます（`--password-stdin` で標準入力の 1 行目から読むこともできます）。

必要に応じて SQLite DB の保存先を指定します。`INKU_DB_URL` が受け付けるのは SQLite URL だけで、非 SQLite URL はエンジン作成前に拒否されます。未指定時はユーザーのローカルデータディレクトリ配下に SQLite DB が作られます。

```sh
export INKU_DB_URL='sqlite:///./inku.db'
```

環境変数で API キーを渡す場合は、必要なサービスだけ設定します（起動後に Web UI のモデル設定から登録することもできます）。ChatGPT でサインインを使う場合は [ChatGPT でサインイン](docs/guide/chatgpt-plan.ja.md) の専用起動手順に従ってください。

```sh
export OPENAI_API_KEY='...'
export ANTHROPIC_API_KEY='...'
export GEMINI_API_KEY='...'
```

サーバーを起動します（別途インストールした native wheel を保持するため `--no-sync` を付けます）。

```sh
uv run --no-sync inku-server
```

既定では `http://127.0.0.1:8100` で待受けます。変更する場合は以下を使います。

```sh
export INKU_SERVER_HOST='0.0.0.0'
export INKU_SERVER_PORT='8100'
uv run --no-sync inku-server
```

ヘルスチェック：

```sh
curl http://127.0.0.1:8100/health
```

---

## Web UI のセットアップ

別のターミナルで実行します。

```sh
cd web
npm install
npm run dev
```

開発サーバーは `0.0.0.0:5173` で待受け、ブラウザからは `http://localhost:5173` で開けます。Vite 設定により、Web UI からの `/api` リクエストは `http://127.0.0.1:8100` の API サーバーへ転送されます。

HTTPS リバースプロキシ経由でビルド済み Web UI（`node build`）を公開する場合は、Node 側の環境変数 `ORIGIN` に公開の HTTPS URL を指定し（Docker Compose では `INKU_ORIGIN` が `ORIGIN` に渡されます）、API に `INKU_SESSION_COOKIE_SECURE=1` を設定します。公開ポートが Vite の待受ポートと異なる場合は、Vite の起動環境で `INKU_VITE_HMR_CLIENT_PORT` に公開ポートを設定してください。

本番相当の型チェックとビルド確認：

```sh
npm run check
npm run build
```

---

## CLI のセットアップ

別のターミナルで実行します。PNG 出力にはサーバーと同じく共有コアの native wheel が必要です（`core/` 更新時も作り直してください）。

```sh
cd cli
uv sync
uvx maturin==1.13.3 build --manifest-path ../core/crates/inku-render-python/Cargo.toml \
  --release --locked -i .venv/bin/python --out /tmp/inku-native
uv pip install --python .venv/bin/python --no-deps /tmp/inku-native/*.whl
```

CLI は既定で `http://127.0.0.1:8100` に接続します。別の API へ接続する場合は、**サブコマンドの後ろに** `--base-url` を付けるか、`INKU_BASE_URL` 環境変数を使います（`inku-cli plugin` 配下のサブコマンドでは `plugin` の直後に置きます）。独自 CA の HTTPS へ接続する場合は、CLI 設定の `ca_file` または `INKU_CA_FILE` で CA の PEM ファイルを指定します。

通常モード（マルチユーザー）のサーバーへ接続する場合は、最初にログインします（シングルユーザーモードでは不要です。native wheel を保持するため `--no-sync` を付けます）。

```sh
uv run --no-sync inku-cli login --username admin --base-url http://127.0.0.1:8100
uv run --no-sync inku-cli me --base-url http://127.0.0.1:8100
```

描画例：

```sh
uv run --no-sync inku-cli paint "白い余白に、黒い線を一本だけ置く。" --base-url http://127.0.0.1:8100
```

履歴に保存する場合：

```sh
uv run --no-sync inku-cli paint "青い円を右上に置く。" --save-history --base-url http://127.0.0.1:8100
```

---

## 代表的な環境変数

| 変数 | 用途 |
| --- | --- |
| `INKU_DB_URL` | SQLite DB 接続先。非 SQLite URL はエンジン作成前に拒否。未指定時はローカル SQLite |
| `INKU_SINGLE_USER` | シングルユーザーモード（`1` で有効）。コードおよび `deploy/compose.yaml` の既定は `0`、ルート `compose.yaml` の既定は `1` |
| `INKU_BOOTSTRAP_ADMIN_PASSWORD` | 新規 DB 作成時の初期管理者パスワード（8 文字以上）。通常モードでログイン手段を得るために必須。空文字は未指定と同じ |
| `INKU_BOOTSTRAP_ADMIN_USERNAME` | 初期管理者名。未指定時は `admin` |
| `INKU_SECRET_KEY` | API キー暗号化用秘密鍵 |
| `INKU_SECRET_KEY_FILE` | 秘密鍵ファイルの保存先 |
| `INKU_SERVER_HOST` | `inku-server` の待受ホスト（既定 `127.0.0.1`） |
| `INKU_SERVER_PORT` | `inku-server` の待受ポート（既定 `8100`） |
| `INKU_SESSION_COOKIE_SECURE` | `1` でセッション Cookie に `Secure` 属性を付与（HTTPS 公開時に設定） |
| `INKU_CORS_ORIGINS` | 許可する追加の CORS オリジン |
| `INKU_DEVELOPER_MODE` | `1` で開発者向け表示・機能（NVIDIA NIM プロバイダー等）を有効化。コードおよび `deploy/compose.yaml` の既定は `0`、ルート `compose.yaml` の既定は `1` |
| `INKU_CHATGPT_PLAN_ENABLED` | `1` で ChatGPT でサインイン機能を有効化（既定無効） |
| `INKU_CHATGPT_SELF_HOSTED` | `1` でコンテナ・別ホスト向けの自己ホスト ChatGPT 移送モードを有効化 |
| `INKU_CHATGPT_AUTH_DIR` | ChatGPT 認証の保護保存先（既定 `~/.config/ddl-server/chatgpt`、コンテナ `/data/chatgpt`） |
| `INKU_CHATGPT_CALLBACK_PORT` | サインインの戻りを受ける固定の番号（1〜65535）。あると自己ホストでも Server が自分で戻りを受け、Mac ヘルパーを使わない。Docker Desktop の compose は既定 `18455` で、PC の `127.0.0.1` にだけ同じ番号で公開する（ぶつかる時は `.env` で変える）。未設定なら番号は毎回 OS が選ぶ |
| `INKU_CHATGPT_CALLBACK_BIND` | 固定の番号の待ち受けアドレス（IP アドレス、既定 `127.0.0.1`）。番号があるときだけ読む。Docker Desktop の compose は `0.0.0.0` |
| `INKU_BASE_URL` | `inku-cli` の既定 API URL |
| `INKU_CA_FILE` | `inku-cli` の CA 証明書 PEM パス（CLI 設定の `ca_file` が優先） |
| `INKU_VITE_HMR_CLIENT_PORT` | 開発時の Vite HMR 公開ポート（1〜65535） |
| `INKU_PIPELINE_CONFIG` | 共有パイプライン manifest（JSON）の場所。未指定時は組込み既定を使用。ワーカー数・保持実行数・定義等もここで変更可 |
| `INKU_LLM_REQUEST_TIMEOUT_SECONDS` | カタログ選択・穴補完など通常 LLM 要求の上限秒（既定 `120`） |
| `INKU_LLM_RETRY_ATTEMPTS` | 1 つの LLM 段で許す最大試行数（既定 `4`）。総時間上限は越えない |
| `INKU_LLM_RETRY_BASE_DELAY` | 再試行までの待機秒（既定 `2`） |
| `INKU_LLM_STAGE1_ATTEMPT_TIMEOUT_SECONDS` | 写生・型を埋める・構図・法則・配色・書く・見比べなど主要生成段の 1 回あたり上限秒（既定 `300`） |
| `INKU_LLM_STAGE1_TOTAL_TIMEOUT_SECONDS` | 再試行待機を含む主要生成段全体の有限上限秒（既定 `540`）。試行上限より小さい値は試行上限まで引き上げ |
| `INKU_IMAGE_DDL_MAX_TOKENS` | DDL 執筆・見比べ等の出力トークン上限（既定 `16384`） |
| `INKU_OUTPUT_DIR` | 自動保存出力先 |
| `INKU_OUTPUT_PNG_SIZE` | 自動保存 PNG の Y 軸サイズ |
| `OPENAI_API_KEY` / `OPENAI_BASE_URL` | OpenAI API キーおよび接続先上書き |
| `ANTHROPIC_API_KEY` / `ANTHROPIC_BASE_URL` | Claude (Anthropic) API キーおよび接続先上書き |
| `GEMINI_API_KEY` / `GEMINI_BASE_URL` | Gemini API キーおよび接続先上書き（コンテナでは管理 UI 登録推奨） |
| `OLLAMA_BASE_URL` / `OLLAMA_API_KEY` | ローカル Ollama の接続先（未指定時は `http://localhost:11434/v1`）および任意の API キー |
| `OLLAMA_CONTEXT_LENGTH` | Ollama 側で設定するコンテキスト長（inku は読まない）。プロンプトが入る長さ（例：`16384`）を確保 |
| `OLLAMA_CLOUD_API_KEY` / `OLLAMA_CLOUD_BASE_URL` | Ollama Cloud の API キーおよび接続先（既定 `https://ollama.com/v1`） |
| `NVIDIA_API_KEY` / `NVIDIA_BASE_URL` | 開発者向け（`INKU_DEVELOPER_MODE=1` 時のみ表示）の NVIDIA NIM 接続用 |

コンテナで動かす場合のみ使う変数：

| 変数 | 用途 |
| --- | --- |
| `INKU_IMAGE_TAG` | `deploy/compose.yaml` が取得するイメージタグ。未指定時は `latest`。版を固定する場合に使用 |
| `INKU_WEB_PORT` | Web UI の公開先。`deploy/compose.yaml` では `[IP:]port`、既定は `5173`。HTTPS 上書き時は直接公開しない |
| `INKU_API_PORT` | API の公開先。`deploy/compose.yaml` では `[IP:]port`、既定は `127.0.0.1:8100`。ルート `compose.yaml` の既定は `8101` |
| `INKU_ORIGIN` | Web UI の origin。未指定時は `http://localhost:5173` |
| `INKU_API_MEM_LIMIT` | API コンテナのメモリ上限（既定 `4g`） |

---

## 運用上の注意

- 配布 tarball や Git リポジトリに API キー、認証情報、`.env` を含めないでください。
- `.env` は Docker Compose が自動で読むファイルです。必ずローカルで作成し、再配布やコミットをしないでください。
- DB、履歴、生成画像は実行環境ごとのデータであり、ソースパッケージには含まれません。
- Web UI を localhost の外へ公開する場合は、TLS（HTTPS）、`INKU_SESSION_COOKIE_SECURE=1`、リバースプロキシ、ファイアウォール、ユーザー管理を運用環境に合わせて設定してください。コンテナでの HTTPS 化は [`deploy/README.md`](deploy/README.md#serving-over-https--https-で公開する) に手順があります。
