# システムコンテキスト

Web と CLI はサーバーの HTTP API を利用する。Android と Apple（macOS / iPadOS / iOS）はサーバーを経由せず、端末内のホストから同じ共有 Rust コアを呼び（Android は Kotlin から JNI、Apple は Swift から UniFFI）、自身のローカル SQLite DB（Room、GRDB）へ保存する。記述および画像から可視 DDL、Score、SVG までの意味の判断、プロバイダー要求本文の生成と応答読取り、作品の同一性、保存作品の推敲規則は、すべてのホストで共有 Rust コアが所有する。Python・Kotlin・Swift ホストが担うのはプロバイダー通信、資格情報保管、原子的な保存、UI、ホスト固有の設定解決である。

```mermaid
flowchart LR
    SYS_USER["作者・利用者"]

    subgraph SERVER_ZONE["サーバー境界（Web / CLI / FastAPI）"]
        SYS_WEB["Web UI (SvelteKit)\nルートシェル + 機能所有者 + 3D 表示"]
        SYS_CLI["inku-cli\n公開 HTTP API (+ 開発用 render-local)"]
        SYS_API["inku サーバー (FastAPI)\n12 用途別 + /api/pipeline ルーター"]
        SYS_DB[("サーバー正本 SQLite\n(履歴 / authority / 系譜 / 設定)")]
        SYS_FILES[("作品ファイル / サムネイル\n(任意の派生保存)")]
    end

    subgraph DEVICE_ZONE["端末完結ホスト（サーバー非経由）"]
        SYS_ANDROID["Android ホスト (Kotlin / Compose)\nJNI + 端末内 LiteRT-LM + 3D 表示"]
        ANDROID_DB[("Android Room DB\n(正本・v18)")]
        SYS_MACOS["Apple ホスト (macOS / iPadOS / iOS)\nSwiftUI (InkuUI) + InkuHost / InkuExport\nUniFFI + 3D 表示"]
        MACOS_DB[("Apple GRDB SQLite\n(正本・v13)")]
    end

    subgraph CORE_ZONE["共有 Rust コア（11 crate）"]
        APP_LOGIC["inku-app-logic\n共通アプリ規則・マニフェスト・作品パック・プラグイン検査"]
        SYS_CORE["inku-pipeline / inku-ddl / inku-score / inku-render\n状態機械・型付きコンパイラ・Render Engine 104"]
        SYS_RASTER["inku-display (Skia) / inku-svg-raster (resvg)\n+ macOS 拡大用 inku-display-gpu (Graphite)"]
    end

    subgraph LLM_ZONE["LLM プロバイダー"]
        SYS_LLM["クラウド API (OpenAI / Anthropic / Gemini)\nChatGPT でサインイン\nローカル LLM (Ollama / MLX)"]
    end

    SYS_USER -->|"画面操作・記述・画像・DDL"| SYS_WEB
    SYS_USER -->|"コマンド・記述・画像"| SYS_CLI
    SYS_USER -->|"端末操作・記述・画像・DDL"| SYS_ANDROID
    SYS_USER -->|"端末操作・記述・画像・DDL"| SYS_MACOS

    SYS_WEB -->|"同一オリジン HTTP API"| SYS_API
    SYS_CLI -->|"公開 HTTP API"| SYS_API

    SYS_API -->|"native wheel (PyO3)"| APP_LOGIC
    SYS_ANDROID -->|"JNI"| APP_LOGIC
    SYS_MACOS -->|"UniFFI (XCFramework)"| APP_LOGIC

    APP_LOGIC --> SYS_CORE
    SYS_API -->|"PNG・サムネイル・見比べ画 (resvg)"| SYS_RASTER
    SYS_ANDROID -->|"画面表示 (Skia) / PNG (resvg)"| SYS_RASTER
    SYS_MACOS -->|"画面表示 (Skia / Graphite) / PNG (resvg)"| SYS_RASTER

    SYS_API -->|"effect 1 回 = 転送 1 回"| SYS_LLM
    SYS_ANDROID -->|"effect 1 回 = 転送 1 回"| SYS_LLM
    SYS_MACOS -->|"effect 1 回 = 転送 1 回"| SYS_LLM

    SYS_API --> SYS_DB
    SYS_API -.->|"ベストエフォート"| SYS_FILES
    SYS_ANDROID --> ANDROID_DB
    SYS_MACOS --> MACOS_DB
```

共有 Rust コアは 7 つのホスト非依存 crate（`inku-score`、`inku-ddl`、`inku-pipeline`、`inku-render`、`inku-svg-raster`、`inku-display`、`inku-app-logic`）と 4 つのバインディング／ホスト用 crate（`inku-render-python`、`inku-render-android`、`inku-pipeline-uniffi`、`inku-display-gpu`）から成る。オーサリング状態機械（`inku-pipeline`）はスナップショットと入力を受け、次のスナップショット、進行イベント、最大 1 個の effect を返す。ホストはその effect（LLM 呼出し、可視 DDL の CAS 保存、見比べの画の生成）を 1 回だけ実行し、同一性を保った結果を返す。

プロバイダーへの要求本文と応答の読み取りも共有コアが持ち（`provider_wire`）、ホストは鍵保管と HTTP 転送だけを持つ。再試行、フォールバック、authority 遷移、コンパイルの契機はコアが決める。型付きコンパイラ（`inku-ddl`）が可視 DDL を Score へ一度だけ下ろし、Render Engine（`inku-render`）が SVG を演奏する。Server（および CLI の `inku_analysis`）は `inku-svg-raster`（vendored `resvg`）でサムネイル・PNG・見比べ画を生成し、Android と Apple は通常画面表示に Skia（`inku-display`、macOS の拡大窓は Apple silicon で別プロセスの `inku-display-gpu`）、サムネイルと PNG に `resvg` を使う。

Web 内部では `+page.svelte` がルートライフサイクル、画面構成、所有者配線を担い、Session・Work・Batch・Demo・Refinement・Settings・履歴／系譜・ビューポートをルート単位の所有者へ分離する。共有パイプラインの実行（DDL 編集、補完案の承認、記述からのフォーク）は `features/pipeline/` のコントローラーが保存済み状態を読んで表示し、作者の操作だけをサーバーへ渡す。詳細な正本所有者図は `client-boundaries.ja.md`、サーバー内部と Rust 11 crate の依存図は `server-components.ja.md` が持つ。

## 外部境界と信頼境界

| 境界 | 契約 | 根拠 |
|---|---|---|
| ブラウザ → Web | UI 状態はルート単位の機能所有者。localStorage・IndexedDB・File System Access はブラウザ側 | `+page.svelte`; `features/session/state.svelte.ts`; `features/work/state.svelte.ts`; `features/canvas/refinement-coordinator.svelte.ts`; `features/export/save-target.ts` |
| Web → API | 開発時は Vite プロキシ、配布時は SvelteKit フックプロキシ。クライアントはスナップショット、authority サイドカー、effect 結果、資源ポリシーを送れない | `vite.config.ts`; `web/src/hooks.server.ts`; `pipeline_candidate.py` |
| CLI → API | 通常コマンドは `urllib` による公開 HTTP API のみ（サーバー内部を import しない）。開発検証用の `render-local` のみローカルの共有コアと `inku_analysis` を使う | `cli/src/inku_cli/cli.py`; `cli/src/inku_cli/local_render.py` |
| API → Rust コア | 信頼済み設定とスナップショットを所有バイトバッファで `inku-render-python` wheel へ渡し、次スナップショット・演奏結果・PNG（`resvg`）を受け取る。起動時にバインディング版とプロトコル版の一致を要求する | `pipeline_candidate.py:PipelineBinding`; `core/crates/inku-render-python`; `core/crates/inku-app-logic` |
| API / 端末ホスト → プロバイダー | モデル参照を解決後、コアが要求した effect を転送 1 回で実行し、ホスト側で再試行しない。クラウド API・ChatGPT でサインイン・ローカル LLM（Ollama / MLX）の要求本文と応答読取りは共有コアの `provider_wire` が担う | `pipeline_provider.py:SingleAttemptProvider`; `ProviderTransport.swift`; `provider_wire.rs`; `pipeline_images.py` |
| Android → Rust コア | 同じバイトプロトコルを JNI（`inku-render-android`）で渡す。新作演奏はコアの render 入力、保存済み Score 再演は復元した資源ポリシーの下で `renderSaved` を使う。端末内 LiteRT-LM（Gemma）はホストがテキスト記述・下絵処理と接続する | `SharedPipelineHost.kt`; `NativePipelineBridge.kt`; `AndroidWorkPipeline.kt`; `core/crates/inku-render-android` |
| Android 表示・ラスタ化 | 正本 SVG と対象寸法を渡し premultiplied RGBA8 を受け取る。通常画面は Skia（`inku-display`）、サムネイル・PNG・見比べ画は `resvg`（`inku-svg-raster`）。実験的 3D ビューアも同梱 | `RustArtworkRasterizer.kt`; `AndroidDisplayRenderer.kt`; `core/crates/inku-svg-raster`; `core/crates/inku-display` |
| Apple → Rust コア | 同じバイトプロトコルを UniFFI（`inku-pipeline-uniffi` XCFramework）で渡す。4 つの Swift パッケージ（`InkuCore`・`InkuHost`・`InkuPersistence`・`InkuExport`）と共通 `InkuUI`（`InkuMac` / `InkuIOS`）がサーバー非経由で動作する | `apple/Package.swift`; `PipelineHost.swift`; `apple/Packages/InkuCore/`; `core/crates/inku-pipeline-uniffi` |
| Apple 表示・ラスタ化 | 通常表示は Skia（`inku-display`）、PNG・サムネイルは `resvg`。macOS の拡大窓は Apple silicon で別プロセス `inku-display-gpu`（Skia Graphite）が描画し、障害時も本体を落とさない。実験的 3D ビューアも同梱 | `DisplayComposite.swift`; `Ddl3DWebHost.swift`; `core/crates/inku-display-gpu` |
| API → DB / ファイル | DB は可視 DDL と authority の CAS、アクション ACK、実行スナップショット、履歴・系譜・設定・認証の正本。作品ファイル出力は DB と独立したベストエフォートキュー | `persistence/variation_authority.py`; `db.py`; `pipeline_product.py:save_result`; `rendering.py` |
| Android 保存境界 | サーバーとは独立の単一利用者境界。意味判断・描画・`dh1`/`rh3` は共有 Rust、Room（v18）・プロバイダー設定・Android Keystore はホスト所有 | `InkuRepository.kt`; `InkuDatabase.kt`; `RoomSharedPipelineStore.kt` |
| Apple 保存境界 | サーバーとも Android とも独立の単一利用者境界。意味判断・描画・同一性は共有 Rust、GRDB SQLite（v13）・プロバイダー設定・macOS/iOS Keychain・ChatGPT 認証ボールトはホスト所有 | `apple/Packages/InkuPersistence/`; `ProviderSettings.swift`; `ChatGPTPlanStore.swift` |

## ノード／エッジ根拠

| 図要素 | Evidence ID | 主な根拠 |
|---|---|---|
| 利用者 / Web / CLI / Android / Apple | `SYS-USER`, `SYS-WEB`, `SYS-CLI`, `SYS-ANDROID`, `SYS-MACOS` | 各エントリポイント・UI・Swift パッケージ群 |
| FastAPI / プロバイダー | `SYS-API`, `PIPE-HOST`, `SYS-LLM` | `api.py`, `pipeline_runtime.py`, `pipeline_provider.py`, `ProviderTransport.swift` |
| 共有 Rust コア（`inku-app-logic` 含む） | `SYS-CORE`, `PIPE-MACHINE`, `PIPE-TYPED-DDL`, `PIPE-RENDER`, `PIPE-WIRE`, `PIPE-REFINE` | `core/Cargo.toml`, `inku-app-logic`, `inku-pipeline`, `inku-ddl`, `inku-score`, `inku-render` |
| ラスタ化／表示／3D | `PIPE-RASTER`, `PIPE-DISPLAY`, `PIPE-3D` | `inku-svg-raster`, `inku-display`, `inku-display-gpu`, `ddl3d.rs` |
| サーバー DB / ファイル | `SYS-DB`, `DATA-AUTHORITY`, `SYS-FILES` | `db.py`, `variation_authority.py`, `rendering.py` |
| Android Room / Apple GRDB | `SYS-ANDROID`, `SYS-MACOS`, `DATA-MIGRATION` | `InkuDatabase.kt`, `apple/Packages/InkuPersistence/`, `persistence/contract.json` |
