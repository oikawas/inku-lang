# DDL 処理パイプライン

通常サーバー／Web、Android、Apple（macOS / iPadOS / iOS）は、同じ共有 Rust オーサリング状態機械、型付きコンパイラ、lowerer、レンダラー、プロバイダーへの要求本文と答えの読み（`provider_wire`）を使用する。旧 Python / Kotlin の型を埋める・中間フィルタ・補完・coerce（旧 Stage 1・Stage 1.5・Stage 2・coerce）は 2026-09-14 の切替で新作経路から外れ、ランタイム切替や Python フォールバックは無い。

## 段階と所有者

描画の入口は 4 系統ある。記述からの描画には既定の **「言葉で描く」（`read_and_draw`）** と構造化生成の **「型で描く」（`stages`）** があり、さらに **「画像から書く」（`image`）** と **Direct DDL** が同じ共有状態機械と決定的コンパイル・演奏層へ合流する（詳細は [SPEC.ja.md](../../SPEC.ja.md) §12.6–§12.7）。

| 段階 | 入力 → 出力 | 契約 | 所有モジュール |
|---|---|---|---|
| ホスト入力 | 記述、画像、direct DDL → 型付きコマンド | 記述は行頭の連番と角括弧の札を切ってコアへ渡し、作品には原文を保持する（札の中身は「言葉で描く」の読みへ渡す）。Direct DDL は自然文へ戻さない | サーバー / Android / Apple パイプラインホスト |
| オーサリング状態機械 | スナップショット + コマンド／effect 結果 → 次スナップショット + イベント + 最大 1 effect | 決定的。プロバイダー転送・見比べ画描画・原子保存を型付き effect として外出しし、再試行・フォールバック・authority 遷移はコアが決める | `core/crates/inku-pipeline` |
| 自動作品名 effect（任意） | 記述 → 短い作品名 | `auto_title=true` の記述起点で実行（`inku.work-title-prompt.v1`）。失敗しても `fallback` として描画を止めない | `inku-pipeline/src/work_title.rs` |
| 色カタログ選択 effect（任意） | 記述または画像 + カタログ候補 → カタログ ID | 記述の `catalog_mode=auto` は **2 段階**（`catalog_reading`：記述から光・色を引用付きで読みアンカー検証 → 匿名 9 色から選択。読みが空で `catalog_seed` ありならシード選択）。画像は 1 段階。失敗・予算切れは `default` へ落とす | `inku-pipeline/src/catalog_reading.rs`; `inku-pipeline/src/machine/image.rs` |
| 言葉で描く（`read_and_draw`・Web/アプリ既定） | 記述 → 読み（任意）→ 構図と法則（選択時）→ DDL 直接執筆 → 見比べ（任意）→ 配色（構図あり時） | 語り手の視点・核の像をアンカー検証付きで読み（`read_description`）、7 型 / 19 法則を決め（`compose_description`）、数値付き DDL を執筆して法則測定・カード C1–C6 展開・1 回聞き直しを行い、ホスト描画（`draw_image_review`）と見比べて修正（`review_description_ddl`）後、配色（`choose_colors`）で仕上げる | `inku-pipeline/src/machine/description.rs`; `description_{ddl,composition,laws,colors}.rs` |
| 型で描く：写生 + 下絵（`stages`） | 記述 → 写生文（任意）→ 下絵 JSON → 可視正規化 DDL | 写生は `generate_sketch`（任意・失敗は記述のみで続行）。下絵（`inku.work-plan.v2` / 能力表 `v3`）は閉じた enum だけで返し、コアが要求言語の DDL へ決定的に印字する。完全採用できない候補は予算内で再正規化し、予算切れで描画可能な残部があればそのまま CAS 提案する | `inku-pipeline/src/machine.rs`; `prompts.rs`; `inku-ddl/src/work_plan.rs` |
| 型で描く：構図の読み・法則・配色 | 下絵 DDL + 記述 → 数値範囲・法則・配色を印字した DDL | 構図の読み（`read_composition` v4）→ 法則の段（`choose_laws` v2、19 法則・`laws_layers`/`laws_basis` 記録）→ 配色の段（`choose_colors` v2、18 色法則）。Server・Apple・Android クラウドモデルの既定（Android 端末内ローカルモデルのみ構図なし） | `inku-pipeline/src/{composition_reading,composition,laws,laws_record,colors,appearance}.rs` |
| 画像から書く（`image`・全アプリ対応） | 画像参照 + DDL 手引き → Vision DDL → 見比べ修正 DDL | 写生・下絵・構図・法則・配色は通らない。画像色カタログ選択（任意）→ `write_image_ddl`（所見で 1 回聞き直し）→ `draw_image_review` → `review_image_ddl`。画像はコアに入らない | `inku-pipeline/src/{image_ddl,machine/image}.rs` |
| CAS 保存 | DDL 候補 + リビジョン → 保存済み可視 DDL | 一致する原子保存の応答後だけ原文と authority を進め、保存バイト列を再 parse する。新規 DDL は 1 文目に画面比を宣言（DDL 26+）、構図と法則ありの確定は物ごとの題行も印字する（DDL 27+） | authority ストア / パイプラインホスト |
| 型付きコンパイラ | 可視 DDL + 定義ロック → 検証済み意味 + 診断 | 原文・来歴・プラグイン定義（`inku.macro-definition.v2` / 同梱 `Nature.leaves` `2.1.0`）をロック検証し、歳時記 v4（16 分類＋11 関係）で有界展開する。ロックは 4 状態（`canonical_ready` / `incomplete_known_hole` / `blocked_conflict` / `blocked_diagnostic`） | `core/crates/inku-ddl` |
| 補完（既知の穴） | known hole → パッチ候補 → 作者承認 | 穴が無ければ補完 LLM を呼ばない。穴がある場合はスパンとダイジェストに閉じた候補を提案し、承認パッチも CAS 保存後に再 parse する（残部採用と画像起点は自動補完しない） | 共有状態機械 + ホストプロバイダー／ストア |
| 中間フィルタ・Plan・資源選択・materialize | 検証済み意味 + `composition_seed` → compact Score（0.10〜0.24） | LLM を使わず実効意味の同一性を固定し、個体化前に資源上限の純粋な事前検査を行って最小互換 Score 版（10 プリミティブ、13 色カタログ解決）へ下ろす | `core/crates/inku-ddl`; `core/crates/inku-score` |
| Render Engine 104 | Score + ポリシー + `render_seed` + ホスト条件 → SVG + メタデータ | 4 種の SVG プロファイル（`display` / `editable` / `compat` / `live`）と `canvas_fit` に対応。クリップ不能単位は元ソース全体を省略して再演奏する。同じ Score・シード・条件は同じ演奏を再現する | `core/crates/inku-render` |
| 履歴・系譜・サイドカー | DDL / Score / SVG / authority コンテキスト → DB 行・ノード・エッジ | リビジョン時点の原文・設定・シード・カタログ・予算・定義ロック・4 診断・補完控え・法則記録・画像来歴を保持し、親子を類似性から推測しない | サーバー SQLite (v10) / Android Room (v18) / Apple GRDB (v13) |

判定単位の詳細は [SPEC.ja.md](../../SPEC.ja.md) §12.6–§12.8 が正本である。1 件ずつの判定の道筋は `description-to-svg.ja.md` が持つ。

## 通常オーサリング

```mermaid
flowchart TD
    subgraph ENTRY["入口（全ホスト共通プロトコル）"]
        DESC["記述入力"]
        IMAGE_IN["画像入力\n(Web / CLI / Android / Apple)"]
        DIRECT["Direct DDL"]
    end

    subgraph DESC_PRE["記述の共通前段（任意・非停止）"]
        PRE_TITLE["自動作品名 (work_title)"]
        PRE_CAT["2 段階色カタログ選択\n(catalog_reading → 匿名 9 色選択)"]
    end

    subgraph ROUTE_WORDS["経路 A：言葉で描く (read_and_draw・Web/アプリ既定)"]
        RD_READ["読み / 写生 (任意・アンカー検証)"]
        RD_COMP["構図と法則 (選択時・7 型 / 19 法則)"]
        RD_WRITE["DDL 直接執筆 + 1 回聞き直し\n(法則測定・カード C1–C6 展開)"]
        RD_REV["見比べ画描画 + 見比べ修正 (任意)"]
        RD_COL["配色 (構図あり時)"]
    end

    subgraph ROUTE_PLAN["経路 B：型で描く (stages・API/CLI 既定 / 端末内ローカル)"]
        PL_SK["写生 (任意)"]
        PL_S1["下絵 JSON → DDL 印字\n(予算内再正規化 / 残部採用)"]
        PL_COMP["構図の読み → 法則の段 → 配色の段\n(Server / Apple / Android クラウド既定)"]
    end

    subgraph ROUTE_IMG["経路 C：画像から書く (image)"]
        IMG_CAT["画像色カタログ選択 (任意)"]
        IMG_WRITE["Vision DDL 執筆 + 1 回聞き直し"]
        IMG_REV["見比べ画描画 + 見比べ修正"]
    end

    subgraph SHARED_DET["共有決定的パイプライン（CAS 保存以降・全経路合流）"]
        DDL["保存済み可視 DDL\n(authority + リビジョン + 画面比宣言 / 題行)"]
        COMPILER["型付きコンパイラ (inku-ddl engine 79)\n4 状態ロック + 有界 Macro 展開"]
        HOLE{"known hole?"}
        COMPLETE["補完パッチ候補 → 作者承認"]
        EDIT["元 DDL を保持して作者編集待ち"]
        LOWER["中間フィルタ → Plan → 資源選択 → materialize\n(compact Score 0.10〜0.24)"]
        RENDER["Render Engine 104\n(display / editable / compat / live・canvas_fit)"]
        HISTORY[("履歴 / 系譜 / サイドカー")]
        FAIL["型付き停止（新作を保存しない）"]
    end

    DESC --> PRE_TITLE --> PRE_CAT
    PRE_CAT -->|"言葉で描く"| RD_READ --> RD_COMP --> RD_WRITE --> RD_REV --> RD_COL -->|"CAS 保存"| DDL
    PRE_CAT -->|"型で描く"| PL_SK --> PL_S1
    PL_S1 -->|"完全採用"| PL_COMP -->|"CAS 保存"| DDL
    PL_S1 -->|"残部採用"| DDL
    PL_S1 -->|"不能・予算切れ"| FAIL

    IMAGE_IN --> IMG_CAT --> IMG_WRITE --> IMG_REV -->|"CAS 保存"| DDL
    IMG_WRITE -->|"描画不能"| FAIL
    DIRECT -->|"CAS 保存"| DDL

    DDL --> COMPILER --> HOLE
    HOLE -->|"あり"| COMPLETE
    COMPLETE -->|"承認: CAS 再保存"| DDL
    COMPLETE -->|"辞退 / 失敗"| EDIT
    HOLE -->|"なし"| LOWER --> RENDER --> HISTORY
```

プロバイダーのパッチは候補にすぎず、ホストが直接採用しない。ホストは 1 つの effect につきプロバイダーを一度だけ呼び、失敗結果をコアへ返す。要求本文と答えの読みは共有コアの `provider_wire`（`inku.provider-wire.v1`）が作り、ホストは鍵・HTTP・流量・観測だけを持つ。要求に付けるヘッダーもコアが名指し、ホストは鍵を足して残りをそのまま送る。2026-12-10 から、ChatGPT でサインインの要求（描画の段と Vision）は、system prompt を最上位の `instructions` でなく `input` の先頭の role `developer` の message に全文で置き、本文の `prompt_cache_key` と同じ値の `session-id` ヘッダーを付ける。同じ鍵の要求をプランがキャッシュから読むためである（SPEC §12.5）。次の effect または有限な終了はコアが決める。

構図の読み・法則の段・配色の段は、使えない答えや予算切れでも描画を止めない。構図の読みは既定の読みで置いて続け（`composition_fallback`）、法則の段と配色の段は前の段の文書のまま進む。残部採用で保存したリビジョンからは補完を始めず、`complete_with_omissions` と元の診断を保存まで運ぶ。穴があって Score も成立する場合、ホストは補完の要求より先に安全な演奏を保存する（サーバー・Android・Apple で同じ）。画像起点と「言葉で描く」の確定後にも、読めない行の自動補完は行わない。

## API とプラットフォーム境界

```mermaid
sequenceDiagram
    participant C as Web / CLI / Android / Apple UI
    participant H as ホストアダプター (Python / Kotlin / Swift)
    participant A as 共有オーサリングコア (inku-app-logic / inku-pipeline)
    participant L as LLM プロバイダー
    participant P as 永続化 (SQLite / Room / GRDB)
    participant R as 共有レンダラー・ラスタ (inku-render / resvg)

    C->>H: オーサリングコマンド
    H->>A: スナップショットバイト + 入力エンベロープ
    loop コアが effect を返す間
        alt プロバイダー effect (provider_wire)
            A-->>H: 型付き effect アクション (送信本文つき)
            H->>L: 転送 1 回 (再試行なし)
            L-->>H: 応答または失敗
            H->>A: 同一性保持の effect 結果
        else 見比べ画 effect (draw_image_review)
            A-->>H: 仮 DDL と紙・寸法
            H->>R: image_review_svg → PNG 化
            R-->>H: PNG 参照
            H->>A: image_review_drawn / undrawn
        else 保存 effect (CAS)
            A-->>H: 可視 DDL + authority リビジョン
            H->>P: 原子保存 (文書 + authority)
            P-->>H: 一致する保存応答
            H->>A: 保存結果
        end
        H->>P: 実行スナップショット (CAS)
    end
    A-->>H: コンパイル済み delivery (Score + 診断) または型付き停止
    H->>A: 描画入力 (信頼済みオプション + クリップポリシー)
    A->>R: render_delivery (Render Engine 104)
    R-->>A: SVG + メタデータ
    A-->>H: ステップ結果 + 描画済み SVG
    H->>P: 履歴行 + authority リンク + サイドカー
    H-->>C: 応答 / ビュー
```

サーバーの Python アダプター、Android の Kotlin/JNI アダプター、Apple（macOS / iPadOS / iOS）の Swift/UniFFI アダプターはホスト処理を行う薄い境界で、意味を別実装しない。Android の通常 UI は `InkuRepository` → `AndroidWorkPipeline` → `SharedPipelineHost` → JNI で、Apple は `PipelineHost.swift` → UniFFI で共有コアへ到達する。見比べ画の生成（`draw_image_review`）は画像起点だけでなく「言葉で描く」の見比べ段でも同じ effect で実行される。

Web と CLI は既存 HTTP API を通してサーバーの同じパイプラインサービスを使う。`/api/interpret` は保存済み DDL まで、`/api/compose` は direct DDL から演奏まで、`/api/paint` は記述から演奏（`save_history` 指定時は履歴保存）までを 1 回の応答へ投影する。補完案の承認が要る場合、これらの互換ルートは 409 と現在のビューを返し、作者の操作は `/api/pipeline/executions/{id}/commands` へ移る。

## 再入点

| 操作 | 保つもの | 再開点 |
|---|---|---|
| DDL 編集 | オーサリング起点、CAS、元履歴 | 同じ設定なら作者 DDL の CAS 保存後にコンパイラへ再入。設定が変わるなら親付きの direct-DDL variation |
| 補完案の承認・辞退 | 基準リビジョンと提案ダイジェスト | 承認は基準を再検証して CAS 保存。辞退は保存済み DDL のまま |
| 配置を変える（別の構図 / 物の置き場） | 保存済み可視 DDL、元の意味、描画属性 | まとまり有り作品は `chunk_moves`（`place`）で指定物の座標だけ移動し direct-DDL フォーク。まとまり無し作品は `pipeline_recompose`（原理に沿う／偶然に委ねる） |
| 構図と法則を変える（画の型・主の法則・命題） | 記述、読み、記述が名指す物 | `composition_form` / `composition_main_law` / `composition_thesis`（AI 命題案は `POST /api/composition/theses`）を渡して言葉で描くへ再入（`composition_form_change`） |
| モデル比較・写生有無変更・カタログ／キャンバス変更 | 元 variation を変更しない | 変更対象のみ差し替えた親付き新 variation |
| てざわり・支持体・配色の差し替え | 保存 Score、DDL、種、記述の扱い | 共有コアの `saved_variants` が保存 Score の一部だけを替えて描き直し、子として保存する（実行を作らない） |
| はめ込み | 保存 Score、版、指示書、種 | 宣言と違う比の紙へ、保存 Score を版を変えずに枠へ描き直す（`fit_render`）。系譜は `canvas_fit` の子 |
| 見比べる前の指示書から描く（画像起点） | 元作品と記録の `image_ddl.before_review` | その本文を作品の親付き DDL 編集（`ddl_edit`）として描く |
| 作品パック（`.inkupack`）取り込み・旧作品派生 | 原本の履歴・保存 authority | 作品パックは保存 authority 付きで取り込み推敲可能。旧作品は `legacy/{history_id}/fork` で新 variation |

※ 2026-11-13 に全アプリから廃止した AI 自動推敲（`laws_change`・`chunk_move`）と取り合わせ（`juxtaposition`）は新規実行の入口を持たず、廃止前に保存された子作品と系譜の辺のみ読取り互換として保持する。過去履歴を選んだときは、そのリビジョンに保存されたコンテキストを使い、同じ variation の最新スナップショットから推測しない。

## 保存互換とプラットフォーム境界

- 保存済み SVG は当時の表示の正本であり、旧 Score と旧成果物は読取り互換を保つ。
- 新しい作品の意味は共有 Rust が決定する。旧作品は保存済み Score／SVG と保存時のコンテキストを優先し、旧 DDL を再解釈して置き換えない。
- 保存済み Score の再演は版で分かれる。compact Score（0.10〜0.24）は共有コアの `render_saved` へ、保存時の資源ポリシーと再計算した需要を渡す。0.10 未満は一度きりの移行で整え、その後は core の checked performance へ直接渡す。どちらも記述や DDL を読まない。
- プラグイン語彙は `inku.plugin-package.v2` / `inku.macro-definition.v2`（同梱 `Nature.leaves` `2.1.0`）を共有コアの `inku-app-logic` が検証・供給し、保存作品には定義とロックの写しが残る。
- サーバーは配布用の同じネイティブ wheel（`inku-render-python`）に `inku-app-logic`・オーサリングパイプライン・レンダラー・`resvg` を含める。Android は同じ共有コアへ JNI で、Apple（macOS / iPadOS / iOS）は UniFFI（XCFramework）で接続する。
- 画像から書く作品（画像タブ）はサーバー・Web・CLI・Android・Apple の全クライアントで実装済みである。

## 生成条件と同一性

`rh3` の直接材料は Score、render seed、筆致制限を外す（`wild`）、エンジン同一性、描画色カタログ ID である。その他の設定は、Score または直接材料を変える場合にエディション同一性へ効く。

| 条件 | 解決する層 | 保存先 |
|---|---|---|
| 可視 DDL 原文 / authority / リビジョン | オーサリング状態機械 + CAS ストア | スナップショット / 履歴リンク |
| Macro 定義 / カタログ / キャンバス同一性 | コンパイラ入力としてロック検証、ホストオプションとして解決 | 定義ロック / 設定 / 履歴 |
| 自動作品名 | `work_title` effect（任意） | 履歴行の `title`（サーバー DB v8+） |
| 色カタログ（自動選択を含む） | 2 段階 `catalog_reading` / 画像選択 effect とホストでの色解決（13 カタログ） | `catalog_id` / `catalog_mode` / `render_color_map` |
| 写生文 / 読み | `read_description`（言葉で描く）または `generate_sketch`（型で描く）、あるいは作者入力 | `sketch_text` / `sketch_state` / `description_ddl` |
| 構図・法則・配色 | 各段 effect が可視 DDL へ数と色で印字（印字後は DDL が正本） | 可視 DDL / サイドカーの `laws_layers`・`laws_basis` / プロンプト記録 |
| 画面比の宣言 / はめ込み | DDL の 1 文目（DDL 26+）とホストの `canvas_fit` | Score の `canvas.declared_ratio`・`canvas.fit` |
| 画像入力 | 画像起点 effect とホスト一時メモリ預かり | 履歴行の `image_provenance`・`image_ddl` |
| `composition_seed` | 中間フィルタ + lowerer | 設定 / 描画メタデータ |
| 資源ポリシー / operational budget | materializer + checked performance | Score ポリシー / 履歴 |
| `render_seed` / `wild` / 解決済み色マップ | Render Engine 104 | 描画メタデータ / 履歴 |
| モデル選択 | 各プロバイダー effect のホスト転送（単一描画モデル＋別枠 Vision） | effect メタデータ / 履歴 |

## 実装位置

| 境界 | 主な実装 |
|---|---|
| 共有アプリ規則・統合ファサード | `core/crates/inku-app-logic`（`shipping_defaults.rs`, `pipeline_manifest.rs`, `saved_work.rs`, `plugin_package.rs`, `plugin_work.rs`, `workpack.rs`） |
| 共有状態機械 / プロトコル / 前段 | `core/crates/inku-pipeline`（`machine.rs`, `machine/description.rs`, `machine/image.rs`, `protocol.rs`, `catalog_reading.rs`, `work_title.rs`） |
| 言葉で描く / 構図命題・規則 | `inku-pipeline/src/{description_ddl,description_composition,description_laws,description_colors,composition_theses,composition_rules}.rs` |
| 構図の読み・法則・配色（型で描く） | `inku-pipeline/src/{composition_reading,composition,recompose,laws,laws_record,colors,appearance}.rs` |
| 画像から書く作品 | `inku-pipeline/src/{image_ddl,machine/image}.rs` |
| プロバイダー要求本文と応答読取り | `inku-pipeline/src/provider_wire.rs`, `provider_wire/chatgpt.rs` |
| 保存作品の推敲・移動・同一性・3D | `inku-pipeline/src/{saved_variants,retouch,chunk_moves,identity,ddl3d}.rs` |
| 型付きコンパイラ / 下絵 / 中間フィルタ / lowerer | `core/crates/inku-ddl`（`work_plan.rs`, `canvas_ratio.rs`, `completion_record.rs`, `assets/saijiki-v4.json`, `assets/nature-leaves-v2/`） |
| Score スキーマ / 互換性 / 資源ポリシー | `core/crates/inku-score` |
| SVG 演奏 / ラスタ化 / 画面表示 | `core/crates/inku-render`, `inku-svg-raster`, `inku-display`, `inku-display-gpu` |
| サーバーホスト | `server/src/inku_server/pipeline_{runtime,api,candidate,defaults,product,provider,compat,images}.py`, `saved_work.py`, `persistence/legacy_score_backfill.py` |
| Android ホスト | `android/.../pipeline/{SharedAuthoringPipeline,SharedPipelineHost,AndroidWorkPipeline,NativePipelineBridge}.kt`, `core/crates/inku-render-android` |
| Apple ホスト | `apple/Packages/InkuHost/Sources/InkuHost/PipelineHost.swift`, `apple/Packages/InkuCore/`, `core/crates/inku-pipeline-uniffi` |
| 製品契約 | [SPEC.ja.md](../../SPEC.ja.md) §12.6–§12.8、§12.11、§18、§19 |
