# システムコンテキスト

Web と CLI はサーバーの HTTP API を利用する。Android と Apple（macOS / iPad / iPhone）はサーバーを経由せず、端末内のホストから同じ共有 Rust コアを呼び（Android は Kotlin から JNI、Apple は Swift から UniFFI）、自身の DB（Room、GRDB）へ保存する。記述および画像から可視 DDL、Score、SVG までの意味の判断と、保存作品の推敲の規則は、サーバーでも Android でも Apple でも共有 Rust コアが所有する。Python・Kotlin・Swift ホストが担うのはプロバイダー通信、原子的な保存、UI、ホスト固有の設定解決である。サーバー DB がサーバー作品の正本であり、作品ファイル領域は任意の派生保存である。

```mermaid
flowchart LR
    SYS_USER["利用者"]
    SYS_WEB["Web / SvelteKit\nルートシェル + 機能所有者"]
    SYS_CLI["inku-cli"]
    SYS_ANDROID["Android ホスト\nKotlin UI + Room"]
    SYS_MACOS["Apple ホスト（macOS / iPad / iPhone）\nSwiftUI + GRDB"]
    SYS_API["inku サーバー / FastAPI\nパイプラインホスト"]
    SYS_CORE["共有 Rust コア\nパイプライン + 型付きコンパイラ + Render Engine 104"]
    SYS_RASTER["inku-svg-raster / inku-display\nSVG → ピクセル表示（resvg・Skia）"]
    SYS_LLM["外部・ローカル LLM プロバイダー"]
    SYS_DB[("サーバー DB / 正本")]
    SYS_FILES[("作品ファイル / 任意の派生")]
    ANDROID_DB[("端末 Room DB / Android 正本")]
    MACOS_DB[("端末 GRDB / Apple 正本")]

    SYS_USER -->|"画面操作・記述・画像・DDL・補完案の承認"| SYS_WEB
    SYS_USER -->|"コマンド・記述・画像"| SYS_CLI
    SYS_USER -->|"端末操作・記述・画像・DDL"| SYS_ANDROID
    SYS_USER -->|"端末操作・記述・画像・DDL"| SYS_MACOS
    SYS_WEB -->|"同一オリジン HTTP API"| SYS_API
    SYS_CLI -->|"公開 HTTP API"| SYS_API
    SYS_API -->|"スナップショット + 入力エンベロープ\n(native wheel)"| SYS_CORE
    SYS_ANDROID -->|"スナップショット + 入力エンベロープ\n(JNI)"| SYS_CORE
    SYS_MACOS -->|"スナップショット + 入力エンベロープ\n(UniFFI)"| SYS_CORE
    SYS_ANDROID -->|"保存済み／現行 SVG"| SYS_RASTER
    SYS_MACOS -->|"保存済み／現行 SVG"| SYS_RASTER
    SYS_API -->|"コアが要求した effect を1回ずつ"| SYS_LLM
    SYS_ANDROID -->|"コアが要求した effect を1回ずつ"| SYS_LLM
    SYS_MACOS -->|"コアが要求した effect を1回ずつ"| SYS_LLM
    SYS_API -->|"履歴・authority・実行スナップショット・設定・セッション"| SYS_DB
    SYS_API -->|"SVG/JSON/DDL/PNG 出力"| SYS_FILES
    SYS_ANDROID -->|"履歴・authority・実行スナップショット・系譜"| ANDROID_DB
    SYS_MACOS -->|"履歴・authority・実行スナップショット・系譜"| MACOS_DB
```

共有 Rust コアは7つのホスト非依存 crate（`inku-score`、`inku-ddl`、`inku-pipeline`、`inku-render`、`inku-svg-raster`、`inku-display`、`inku-app-logic`）と4つのバインディング／ホスト用 crate（`inku-pipeline-uniffi`、`inku-render-python`、`inku-render-android`、`inku-display-gpu`）から成る。オーサリング状態機械（`inku-pipeline`）はスナップショットと入力を受け、次のスナップショット、進行イベント、最大1個の effect を返す。ホストはその effect（LLM 呼出し、可視 DDL の CAS 保存、画像実行の見比べの画）を1回だけ実行し、同一性を保った結果を返す。

プロバイダーへの要求本文と答えの読みもコアが持ち（`provider_wire`）、ホストは鍵と HTTP だけを持つ。再試行、フォールバック、authority 遷移、コンパイルの契機はコアが決める。型付きコンパイラ（`inku-ddl`）が可視 DDL を Score へ一度だけ下ろし、Render Engine（`inku-render`）が SVG を演奏する。Android と Apple の画面表示は Skia（`inku-display`。macOS の拡大の窓は別プロセスの `inku-display-gpu`）、サムネイルと PNG はラスタ化 crate（resvg）を通り、ピクセルは派生表示として UI へ渡る。

Web 内部では `+page.svelte` がルートライフサイクル、画面構成、所有者配線を担い、Session・Work・Batch・Demo・Refinement・Settings・履歴／系譜・ビューポートをルート単位の所有者へ分離する。共有パイプラインの実行（DDL 編集、補完案の承認、記述からのフォーク）は `features/pipeline/` のコントローラーが保存済み状態を読んで表示し、作者の操作だけをサーバーへ渡す。詳細な正本所有者図は `client-boundaries.ja.md`、サーバー内部と Rust crate 図は `server-components.ja.md` が持つ。

## 外部境界と信頼境界

| 境界 | 契約 | 根拠 |
|---|---|---|
| ブラウザ → Web | UI 状態はルート単位の機能所有者、localStorage・IndexedDB・File System Access はブラウザ側 | `+page.svelte`; `features/session/state.svelte.ts`; `features/work/state.svelte.ts`; `features/canvas/refinement-coordinator.svelte.ts`; `features/export/save-target.ts` |
| Web → API | 開発時は Vite プロキシ、配布時は SvelteKit フックプロキシ。クライアントはスナップショット、authority サイドカー、effect 結果、資源ポリシーを送れない | `vite.config.ts`; `web/src/hooks.server.ts`; `pipeline_candidate.py`（module docstring） |
| CLI → API | `urllib` による HTTP のみ。サーバー内部パッケージを import しない | `cli/src/inku_cli/cli.py` |
| API → Rust コア | 信頼済み設定とスナップショットを所有したバイトバッファで渡し、次スナップショットと演奏結果を受け取る。バインディング版とプロトコル版の一致を起動時に要求する | `pipeline_candidate.py:PipelineBinding`; `inku-render-python`; `inku-pipeline-uniffi` |
| API → プロバイダー | モデル参照を解決後、コアが要求した effect を転送1回で実行し、再試行しない。要求本文と答えの読みは共有コアの `provider_wire` が作る。画像の実行では実行中メモリにある画像を参照どおりに添える | `pipeline_provider.py:SingleAttemptProvider`; `model_settings.py`; `provider_wire.rs`; `pipeline_images.py` |
| Android → Rust コア | 同じバイトプロトコルを JNI で渡す。新しい演奏はコアの render 入力、保存済み Score の再演は復元した資源ポリシーの下で `renderSaved` を使う（端末専用の旧 9:5 形式だけ `AndroidRenderHost`） | `SharedPipelineHost.kt`; `NativePipelineBridge.kt`; `AndroidWorkPipeline.kt`; `inku-render-android` |
| Android SVG → ラスタ化／表示 | 正本 SVG と対象寸法を渡し、明示的な premultiplied RGBA8/stride を受け取る。通常表示は Skia（`inku-display`）、サムネイルと PNG は resvg | `RustArtworkRasterizer.kt`; `AndroidDisplayRenderer.kt`; `core/crates/inku-svg-raster`; `core/crates/inku-display` |
| Apple → Rust コア | 同じバイトプロトコルを UniFFI で渡す。作品の同一性、保存作品の推敲の規則、プロバイダーの要求本文も同じコアを呼ぶ。サーバー API は呼ばない | `PipelineHost.swift`; `apple/Packages/InkuCore/`; `inku-pipeline-uniffi` |
| Apple 表示 | 通常表示は Skia（`inku-display`）。macOS の拡大の窓は Apple silicon で `inku-display-gpu` の別プロセス（Skia Graphite）が描き、GPU ドライバがそのプロセスを終わらせてもアプリは落ちない | `DisplayComposite.swift`; `core/crates/inku-display-gpu` |
| API → DB | 可視 DDL と authority の CAS、アクション ACK、実行スナップショット、サーバー生成の履歴、系譜、設定、認証状態を保存 | `persistence/variation_authority.py`; `db.py`; `pipeline_product.py:save_result` |
| API → ファイル | DB 保存と独立したベストエフォートのキュー。満杯時はファイルだけスキップ | `api_core/state.py`; `rendering.py:_submit_history_artifact_save` |
| Android | サーバーとは別の信頼・保存境界。意味判断・描画・`dh1`／`rh3` の計算は共有 Rust、Room・プロバイダー設定はホスト所有 | `InkuRepository`; `InkuDatabase`; `RoomSharedPipelineStore`; `AndroidWorkPipeline` |
| Apple（macOS / iPad / iPhone） | サーバーとも Android とも別の信頼・保存境界。意味判断・描画・同一性は共有 Rust、GRDB・プロバイダー設定・Keychain はホスト所有 | `apple/Packages/InkuPersistence/`; `ProviderTransport.swift`; `PipelineHost.swift` |

## ノード／エッジ根拠

| 図要素 | Evidence ID | 主な根拠 |
|---|---|---|
| 利用者/Web/CLI/Android | `SYS-USER`, `SYS-WEB`, `SYS-CLI`, `SYS-ANDROID` | 各エントリポイントと UI/パーサー |
| FastAPI/プロバイダー | `SYS-API`, `PIPE-HOST`, `SYS-LLM` | `api.py`, `pipeline_runtime.py`, `pipeline_provider.py` |
| 共有 Rust コア | `SYS-CORE`, `PIPE-MACHINE`, `PIPE-TYPED-DDL`, `PIPE-RENDER`, `PIPE-WIRE`, `PIPE-REFINE` | `core/Cargo.toml`, `inku-pipeline`, `inku-ddl`, `inku-render`, `inku-app-logic` |
| ラスタ化／表示 | `PIPE-RASTER`, `PIPE-DISPLAY` | `inku-svg-raster`, `inku-display`, `inku-display-gpu`, `RustArtworkRasterizer.kt` |
| サーバー DB/ファイル | `SYS-DB`, `DATA-AUTHORITY`, `SYS-FILES` | `db.py`, `variation_authority.py`, `rendering.py` |
| Android Room | `SYS-ANDROID` | `data/db/InkuDatabase.kt`, `RoomSharedPipelineStore.kt` |
| Apple GRDB | `SYS-MACOS` | `apple/Packages/InkuPersistence/`, `PipelineHost.swift` |
