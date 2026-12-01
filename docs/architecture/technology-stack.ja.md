# 付録：技術スタック

この付録は、現行実装が直接使う言語、フレームワーク、主要コンポーネント、ビルド／テストツールを 1 か所で俯瞰する。実装ベースライン `1b6802193e7c7acdd10a67617dc03ac3bee62bd2`（`v2.15.452 / Build 1528`、Apple `1.1.6 / Build 22`、Android `2.1.4-android.106 / Build 148533`）に合わせた。推移的依存の完全な一覧ではない。版の正本は各マニフェストとロックファイルであり、本書の数字はアーキテクチャのスナップショットである。

## 実行コンポーネント

| コンポーネント | 主言語 | フレームワーク / ライブラリ | 責任 | 正本 |
|---|---|---|---|---|
| ブラウザ UI | TypeScript、Svelte、HTML/CSS | Svelte 5、SvelteKit 2、CodeMirror 6（DDL エディタ） | 記述、画像、作品、履歴、系譜、設定、共有パイプライン実行の画面 | `web/package.json`; `web/src/` |
| Web プロセス | JavaScript（ビルド出力） | SvelteKit adapter-node、Node.js 22 | 静的ファイル / UI 配信と同一オリジン `/api` プロキシ | `web/Dockerfile`; `web/src/hooks.server.ts` |
| サーバー API | Python 3.12 | FastAPI、Pydantic、Uvicorn | HTTP API、認証、共有パイプラインのホスト、運用状態 | `server/pyproject.toml`; `server/src/inku_server/api.py` |
| サーバー永続化 | Python、SQL | SQLAlchemy 2、SQLite | 正本スキーマ、ドメインストア、variation authority、版付きマイグレーション、バックアップ | `server/src/inku_server/persistence/`; `persistence/` |
| モデル接続 | Python / Kotlin / Swift | サーバーの `httpx`（共有パイプラインのプロバイダー effect、奥書は `vision_client.py`、デモの指示文、ChatGPT でサインインの認可と送信）、Android の `HttpURLConnection` と LiteRT-LM、Apple の URLSession。要求本文と答えの読みは共有コアの `provider_wire` が作る | 写生、色カタログ選択、型を埋める（下絵）、言葉で描く（`description_ddl` の書く・見比べ）、構図の読み、法則の段、配色の段、作品名（`work_title`）、補完（known-hole）、画像からの色カタログ選び・DDL の書き・見比べ、奥書、端末内推論 | `server/pyproject.toml`; `server/src/inku_server/pipeline_provider.py`; `server/src/inku_server/vision_client.py`; `core/crates/inku-pipeline/src/provider_wire.rs`; `android/app/build.gradle.kts`; `apple/Packages/InkuHost/Sources/InkuHost/ProviderTransport.swift` |
| 制作パイプラインコア | Rust 2024 | `serde` / `serde_json`、`sha2`、`roxmltree`、`unicode-normalization` | 制作ステートマシン、effect プロトコル、authority 遷移、指示文構築（構図・法則・配色・言葉で描く・作品名・画像の段を含む）、プロバイダーへの要求本文と答えの読み、作品の同一性、保存作品の推敲の規則、作品パック、コンパイル／描画境界 | `core/crates/inku-pipeline/` |
| DDL コンパイラコア | Rust 2024 | `serde` / `serde_json`、`sha2` | 型付きコンパイラ、Macro、中間フィルタ、Plan、資源選択、実体化、下絵、歳時記アセット | `core/crates/inku-ddl/` |
| Score コア | Rust 2024 | `serde` / `serde_json`、`sha2` | Score 型、正本ダイジェスト、互換リーダー、キャンバス登録簿、資源 authority | `core/crates/inku-score/` |
| 描画コア | Rust 2024 | `serde` / `serde_json`、`kurbo`、`svgtypes`、`libm`、`sha2` | ホスト非依存の計画、幾何、筆致、支持面、SVG | `core/crates/inku-render/` |
| 表示コア | Rust 2024 | Skia（`skia-safe`、SVG／WebP。feature `skia`）、`roxmltree` | 保存済み／現行 SVG を Web の Chrome と同じ見え方で画面に描く。照合表の外の作品は resvg | `core/crates/inku-display/` |
| GPU 表示プロセス | Rust 2024 | Skia Graphite／Metal（feature `graphite`） | macOS の拡大の窓を Apple silicon の別プロセスで描く | `core/crates/inku-display-gpu/` |
| バイトファサード | Rust | UniFFI、Sudachi（`sudachi.rs`） | 所有した JSON バイトバッファだけを受け渡すパイプライン入口。feature `display` で Skia 表示を含める。Android 以外の対象では記述の音数・音節を Sudachi の辞書で数える（Apple アプリが使う） | `core/crates/inku-pipeline-uniffi/` |
| Python バインディング | Rust / Python | PyO3、maturin | サーバーから描画コアと共有パイプラインへの粗い CPython wheel 境界 | `core/crates/inku-render-python/`; `server/Dockerfile` |
| Android バインディング | Rust / Kotlin | JNI、`resvg`、Skia（feature `display`） | Android から共有パイプライン、描画コア、SVG ラスタコア、Skia 表示を呼ぶ | `core/crates/inku-render-android/`; `core/crates/inku-svg-raster/` |
| Android アプリ | Kotlin、Gradle Kotlin DSL | Jetpack Compose、Room 2.8.4、KSP、AndroidX、標準カメラ連携 | 端末 UI、共有パイプラインのホスト、Room 履歴、プロバイダー／モデル管理、標準カメラによる撮影 | `android/app/build.gradle.kts`; `android/app/src/` |
| Apple アプリ（macOS / iPad / iPhone） | Swift 6、SQL | SwiftUI、Observation、UniFFI、GRDB 7.11.1、システム SQLite、URLSession、Keychain、CoreGraphics、WebKit（3D ビューア） | macOS（`InkuMac`）および iPad / iPhone（`InkuIOS`）のネイティブ UI、共有パイプラインホスト、GRDB 保存、プロバイダー通信、Skia の画面表示と macOS の拡大の窓、書き出し | `apple/Package.swift`; `apple/Packages/`; `apple/Sources/InkuMac/`; `apple/Sources/InkuIOS/` |
| CLI | Python 3.12 | 標準 HTTP クライアント、Pillow、`inku-analysis` | 公開 HTTP API 操作、バッチ、成果物保存、機能検査 | `cli/pyproject.toml`; `cli/src/inku_cli/` |
| 共有解析 | Python 3.12 | `inku_render` コア wheel、Pillow | 読み取り専用の構図ミラー、SVG ラスタ化・計測、サムネイル | `shared/pyproject.toml`; `shared/src/inku_analysis/` |
| 配布 | Dockerfile、YAML | Docker Compose、GHCR、GitHub Actions | API / Web イメージ、永続ボリューム、CI / リリース | `deploy/compose.yaml`; Dockerfiles; `.github/workflows/` |

## 言語と記述形式

| 言語／形式 | 主な使用場所 | 境界上の役割 |
|---|---|---|
| Python | `server/`, `cli/`, `shared/` | API、パイプラインホスト、プロバイダー通信、永続化、CLI、解析 |
| TypeScript / JavaScript | `web/` | Svelte コンポーネント、ブラウザ状態、Node 実行系、単体テスト |
| Kotlin / Kotlin DSL | `android/` | Android 本番コード、Compose UI、パイプラインホスト、Gradle ビルド |
| Swift | `apple/` | Apple ネイティブ UI（macOS / iPad / iPhone）、パイプラインホスト、プロバイダー通信、GRDB 保存、OS ライフサイクル |
| Rust | `core/` | 共有制作パイプライン、型付きコンパイラ、Score 型、描画エンジン、SVG ラスタ、Skia の画面表示、CPython / JNI / UniFFI バインディング |
| SQL / SQLite DDL | `persistence/`, サーバーマイグレーション、Room エクスポート | 移植可能な論理制約、物理スキーマ、マイグレーション検証 |
| HTML / CSS / Svelte マークアップ | `web/src/` | ブラウザ表示 |
| Markdown / Mermaid | `SPEC*`, `docs/`, マニュアル、プラグイン文書 | 製品契約、アーキテクチャ、図、プラグイン文書 |
| JSON | Score、API、パイプラインエンベロープとスナップショット、歳時記・下絵アセット、移植可能な契約、作品パック（JSONL）、フィクスチャ | ホスト間の構造化データ境界 |
| TOML / YAML / KTS | Python / Rust / Android / CI マニフェスト | 依存関係、ビルド、ワークフロー設定 |
| Shell | `scripts/` | 製品のビルドと検査の入口。非公開運用入口は内部リポジトリにある。 |

## フレームワークと主要直接依存

### サーバー / CLI / 共有解析

- FastAPI `>=0.141.1`、Pydantic `>=2.13.4`、Uvicorn `>=0.52.1`。
- SQLAlchemy `>=2.0.51`。サーバーのバックエンドは SQLite だけで、PostgreSQL アダプターは現行サポート対象に含まれない。配布イメージの SQLite は Ubuntu 22.04 の `libsqlite3`（3.37.2）に固定し、CPython の `_sqlite3` だけをそのヘッダーで作り直す（`server/runtime/sqlite.json`）。
- `httpx` `>=0.28.1`（共有パイプラインのプロバイダー転送）、`cryptography` `>=50.0.0`、`PyJWT[crypto]` `>=2.10.1`（ChatGPT でサインインの認可）、`python-dotenv` `>=1.2.2`、`python-multipart` `>=0.0.22`（画像やファイルの multipart 受信）、Pillow `>=12.3.0`、`sudachipy` `>=0.6.10` と `sudachidict-small`（記述の音数・音節）。
- ネイティブ wheel（`inku-render-python`）はサーバーパッケージの依存グラフに入れず、イメージビルドと検査の時だけ注入する。
- `uv_build` で Python パッケージをビルドし、`uv` でロックと同期を行う。

### Web

- Svelte `^5.55.2`、SvelteKit `^2.57.0`、Vite `^8.0.7`、TypeScript `^6.0.2`。
- CodeMirror 6（`@codemirror/state`、`view`、`commands`、`autocomplete`）は DDL エディタと補完の範囲の表示を担う。
- `@sveltejs/adapter-node` で Node 用バンドルを作る。配布イメージの実行系は Node.js 22。
- ブラウザ側描画を境界とし、`+layout.ts` で `ssr = false` を設定する。

### Rust / ネイティブ

- Rust `1.99.1`、edition 2024。ワークスペースは 11 クレートで、`inku-score`、`inku-ddl`、`inku-pipeline`、`inku-app-logic`、`inku-render`、`inku-svg-raster`、`inku-display` のホスト非依存 7 クレートと、`inku-pipeline-uniffi`、`inku-render-python`、`inku-render-android`、`inku-display-gpu` のバインディング／ホスト用 4 クレートから成る。
- UniFFI `0.32.0` はパイプラインのバイトファサード、PyO3 `0.29.2` は CPython 3.12 abi3 wheel、`jni` `0.21.1` は Android 直接 JNI、`resvg` `0.48.1`（`core/vendor/resvg`）はホスト非依存のラスタ表示、`kurbo` `0.13.1` と `svgtypes` `0.16.1` は塗りの境界クリップとパス処理、`sha2` `0.11.0` はダイジェスト、`roxmltree` `0.21.1` は SVG の読み、`unicode-normalization` `0.1.25` は文字列の正規化を担う。
- 決定的描画のため、`core/Cargo.toml` は `[patch.crates-io]` で `kurbo` と `svgtypes` を `core/vendor/` パッチ版へ差し替え、すべてのビルドで `libm` を用いて計算することでホスト間の浮動小数点ビット差を防ぐ。
- Skia は `skia-safe` `=0.153.3` で、表示するホストだけが feature で入れる。Android と Apple の CPU 表示は公開の事前ビルド（Android のものは Ganesh・Vulkan を含むが、表示は CPU のラスタサーフェスで描き、GPU コンテキストを作らない）、macOS の Graphite／Metal は `scripts/skia-graphite-binaries.sh` で一度組んだ写しを使い、どちらも SHA-256 を照合する（`skia-binaries.sha256`）。サーバーのビルドと、CI の Rust ワークスペース検査（`cargo test --workspace`）は Skia を入れない。CI の Android ネイティブゲート（`checkRustNative`）は、照合した Android の事前ビルドで `display` 入りの JNI ライブラリを組む。
- ホスト非依存のクレートはホスト SDK、DB、ネットワーク、プロバイダークライアントを持たない。`provider_wire` は要求本文を作り答えを読むだけで、送信はホストが行う。

### Android

- Android Gradle Plugin 8.9.1、Kotlin 2.3.0、JVM toolchain 21、compile / target SDK 36、min SDK 35。
- Jetpack Compose（BOM 2026.04.01）、Material 3、Lifecycle / ViewModel、Room 2.8.4 と KSP を使う。アプリ内撮影用の CameraX は削除し、OS 標準カメラへ移行した。
- LiteRT-LM 0.17.1 は端末内モデル実行を担う。共有 Rust ライブラリ（描画・ラスタ・Skia 表示を含む JNI ライブラリ）は arm64-v8a 向けに NDK 29 でビルドする。

### Apple アプリ（macOS / iPad / iPhone）

- Swift tools 6.1、最低 OS は macOS 15／iOS 18。SwiftUI と Observation、GRDB 7.11.1 とシステム SQLite、URLSession と Keychain を使う。macOS アプリは `apple/Sources/InkuMac`、iPad / iPhone アプリは `apple/Sources/InkuIOS` に置く。
- 共通 Rust は UniFFI の XCFramework（feature `display` で Skia 表示を含む）として組み込み、`inku-display-gpu` は arm64 で組んで macOS アプリの `Contents/MacOS/` へ同梱する。
- 記述の音数は Sudachi small・読み設定・CMUdict をハッシュ検証して InkuHost のリソースへ写し、Web が登録した 3D ビューアはそのまま InkuUI のリソースへ写して WebKit で開く。

## ビルド・テスト・品質ゲート

Apple アプリは XcodeGen／Xcode で macOS（arm64／x86_64 Universal）と iPad / iPhone（`InkuIOS`）をビルドし、macOS 配布物は Developer ID 署名と公証を受けた dmg である（版は `apple/VERSION` と `apple/BUILD_NUMBER`）。Rust はプラットフォーム別 XCFramework へパッケージングする。Python・uv・Node.js は、サーバー正本からリソースを組み固定辞書を用意するビルド時だけ必要で、アプリに組み込まない。[ビルド手順と現在の範囲](../../apple/README.ja.md) を参照。

| 対象 | ビルド / パッケージ | 主な検査 |
|---|---|---|
| サーバー / CLI / 共有解析 | `uv`, `uv_build`, CPython wheel | pytest、Ruff、移植可能な永続化検証器 |
| Web | npm、Vite、adapter-node | Node テストランナー、`svelte-check`、i18n / モデル lint |
| Rust | 固定 rustup / Cargo、maturin、UniFFI | `cargo test`、fmt、clippy、wheel / import スモーク、バインディング・プロトコル版の一致。Skia を含む試験（`--features skia`、`graphite`）は macOS で走らせる |
| Android | Gradle、KSP、Room スキーマエクスポート、NDK | JVM 単体、Compose / Room 計測テスト、共有パイプラインの端末受入、ネイティブパリティ、Skia 表示の照合（計測テスト） |
| Swift | SwiftPM、XcodeGen、Xcode、UniFFI／XCFramework | 変更に必要なコア・ホスト・DB 境界確認、AppCheck（Skia 表示と拡大の窓を含む）、Universal リンク、macOS / iOS ネイティブ画面 |
| 文書 | Markdown、Mermaid、JSON | 日英チェッカー、リンク／パス検査、移植可能なマッピング検査 |
| 配布 | Docker Buildx、Compose、GitHub Actions | マルチアーキテクチャイメージビルド、ヘルスチェック、リリースゲート |

## 意図した非共有

- サーバー・Android・Apple（macOS / iPad / iPhone）が共有するのは Rust コア（制作パイプライン、型付きコンパイラ、Score 型、描画、ラスタ、プロバイダーへの要求本文と答えの読み。Android と Apple は Skia の画面表示も）と移植可能な永続化の論理意味であり、DB ファイル、ORM / DAO、UI フレームワーク、プロバイダー転送（送信）は共有しない。
- Web と CLI は公開 HTTP API だけを使い、サーバーの Python モジュールを実行時に import しない。
- Swift／SwiftUI／GRDB は macOS アプリ（`InkuMac`）および iPad / iPhone アプリ（`InkuIOS`）として現行スタックに含む。
- PostgreSQL 互換層、過去 Render Engine 実行系、旧 Python / Kotlin の型を埋める前身（旧 Stage 1）・中間フィルタ前身（旧 Stage 1.5）・旧 Stage 2・coerce は現行アーキテクチャに含まれない。
