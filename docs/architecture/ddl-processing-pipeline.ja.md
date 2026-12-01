# DDL 処理パイプライン

通常サーバー／Web、Android、Apple（macOS / iPad / iPhone）は、同じ共有 Rust オーサリング状態機械、型付きコンパイラ、lowerer、レンダラー、プロバイダーへの要求本文と答えの読み（`provider_wire`）を使用する。旧 Python / Kotlin の型を埋める・中間フィルタ・補完・coerce（旧 Stage 1・Stage 1.5・Stage 2・coerce）は 2026-09-14 の切替で新作経路から外れ、ランタイム切替や Python フォールバックは無い。

## 段階と所有者

記述からの描画には「言葉で描く」と「型で描く」の2経路がある。「言葉で描く」は、写生（任意）→ 構図と法則（選択時）→ 書く（指示書を書く）→ 見比べ（任意）→ 配色（構図と法則の選択時）→ コンパイル → 描画の順に進む（詳細は [SPEC.ja.md](../../SPEC.ja.md) §12.6.7）。以下の表では両経路と画像起点・direct DDL の各段階を示す。

| 段階 | 入力 → 出力 | 契約 | 所有モジュール |
|---|---|---|---|
| ホスト入力 | 記述、画像、direct DDL → 型付きコマンド | 記述起点と画像起点は LLM 段を要求する。記述は行頭の連番と角括弧のコメントを切ってからコアへ渡し、作品には書いたままを残す（サーバー）。Direct DDL は自然文へ戻さない | サーバー / Android / Apple パイプラインホスト |
| オーサリング状態機械 | スナップショット + コマンド／effect 結果 → 次スナップショット + イベント + 最大1 effect | 決定的。プロバイダー転送と保存は型付き effect として外出しし、再試行・フォールバック・authority 遷移はコアが決める | `core/crates/inku-pipeline` |
| 色カタログ選択 effect（任意） | 記述 + カタログ候補 → カタログ ID | `catalog_mode=auto` の記述起点だけ。失敗・予算切れは `default` へ落とし `auto_fallback_default` を記録して続行する | `inku-pipeline` プロンプト／アクション; ホストプロバイダーアダプター |
| 写生 effect（任意） | 記述 → 場所と光の補足文 | 作者が「あり」を選んだときだけ。記述を書き換えず、失敗しても `fallback` として記述だけで続行する | `inku-pipeline` プロンプト／アクション; ホストプロバイダーアダプター |
| 言葉で描く（書く・見比べ・構図・法則・配色） | 記述（+ 写生文）→ 構図と法則（選択時）→ 可視 DDL → 見比べで直した DDL → 配色 | モデルが指示書（可視 DDL）を直接書く経路。構図と法則を選ぶと先に構図と法則を決め、書いた指示書を描画して見比べ（任意）、配色で仕上げる | `inku-pipeline/src/machine/written.rs`; `description_{ddl,composition,laws,colors}.rs`; ホストプロバイダーアダプター |
| 型を埋める effect（旧 Stage 1） | 記述（+ 写生文）→ 下絵 JSON → 可視正規化 DDL 候補 | LLM は DDL 文字列を書かず、閉じた型の下絵だけを返す。コアが範囲外の値を項目単位で落とし、要求言語の DDL へ決定的に印字する。Score を書かず、Macro 本文や隠れた意味を受け取らない | `inku-pipeline/src/prompts.rs`; `inku-ddl/src/work_plan.rs`; ホストプロバイダーアダプター |
| 型を埋める再正規化・残部採用 | コンパイラが完全採用しない候補 → 置換 DDL 要求、または描画可能な残部 | 同じ型を埋める予算の中で、原文・未採用 DDL・理由とスパンを添えた新しいアクションとして再要求する。予算が尽きたら、sealed execution projection が描画可能な残部を持つ場合だけ候補全文をそのまま保存へ提案する | `inku-pipeline/src/machine.rs` (`correct_stage1`, `residual_execution_preflight`) |
| 構図の読み effect（型で描く） | 落ち着いた下絵 + 記述 → 層の置き場所 → 数の範囲で印字した DDL | 記述が置き場所を言わない層の置き場所を記述から読み（`read_composition`、プロンプト `inku.composition-reading-prompt.v4`）、紙が見せられる値だけを残す。端末内の Vision モデルでは読まずに既定の置き場所にする。型を埋めるのモデルを使い、予算は無ければ色カタログ選択のもの | `inku-pipeline/src/{composition_reading,composition}.rs` |
| 法則の段 effect（型で描く） | 構図を入れた文書 + 楽譜の層の要約 → 選んだ法則 → 変えた層だけを数の形で印字し直した DDL | 絵画・意匠・音楽の法則から読み手が選び（`choose_laws`、プロンプト `inku.laws-prompt.v2`）、コアが答えを確かめ、拒んだ理由を添えて予算内で聞き直す。当てられなければ構図のまま確定する。作品に法則の記録（`laws_layers`・`laws_basis`）を残す | `inku-pipeline/src/{laws,laws_record}.rs`; `inku-ddl/src/work_plan.rs` |
| 配色の段 effect（サーバーの既定） | 法則の段の後の文書 + 描いた見え方の見積もり → 選んだ配色 → 色を書き換えた DDL | 色の法則から読み手が選び（`choose_colors`、プロンプト `inku.colors-prompt.v2`）、地から見えない色や法則の成り立たない色は選び直させる。記述が言った色と地は替えない。当てられなければ法則の段の後の文書のまま確定する | `inku-pipeline/src/{colors,appearance}.rs` |
| 画像から書く作品 effect（全アプリ対応） | 画像の参照 + DDL の手引き → Vision のモデルが書いた DDL → 見比べて直した DDL | 写生・下絵・構図・法則・配色は通らない。画像から色カタログを選び（任意）、DDL を書かせ（`write_image_ddl`）、コンパイラの所見で一度だけ聞き直す。ホストが描いた画（`draw_image_review`）と元の画像を見比べて一度直させる（`review_image_ddl`）。画像はコアに入らない | `inku-pipeline/src/{image_ddl,machine/image}.rs`; ホストプロバイダーアダプター |
| CAS 保存 | DDL 候補 + リビジョン → 保存済み可視 DDL | 一致する原子保存の応答後だけ原文と authority を進め、保存されたバイト列を再 parse する。新しい DDL（記述からの確定、残部の確定、親の無い新しい direct DDL）は1文目に紙の比を、画像からの確定は画像の比を宣言する（DDL 26 以降、現行 DDL 31）。構図と法則ありの確定は、物ごとの題の行も印字する（DDL 27 以降）。保存作品の編集・描き直しでは足さない | authority ストア / パイプラインホスト |
| 型付きコンパイラ | 可視 DDL + 定義ロック → 検証済み意味 + 診断 | 原文、来歴、Macro 定義をロック検証し、有界展開する。曖昧さを先頭・最近・末尾で推測しない。ロックは `canonical_ready` / `incomplete_known_hole` / `blocked_conflict` / `blocked_diagnostic` のいずれか。形の無い文は、抱える穴が無ければ範囲つきの止める診断で名指して省く（DDL engine 71 以降、現行 DDL engine 79） | `core/crates/inku-ddl` |
| 補完（旧 Stage 2） | known hole → パッチ候補 → 作者承認 | known hole だけをスパンとダイジェストに閉じて自動要求する。穴が無ければ補完 LLM を呼ばない。承認パッチも CAS 保存後に再 parse する。辞退・失敗は保存済み DDL を保って作者の編集を待つ | 共有状態機械 + ホストプロバイダー／ストア |
| 中間フィルタ（旧 Stage 1.5） | 検証済み意味 + 構図シード → 実効意味 | LLM を使わずに入力を検証し、実効意味の同一性を固定する（focus の読み替えは 2026-09-27、明示変奏は 2026-10-04 に外した）。原文の意味や明示属性を上書きしない | `core/crates/inku-ddl` |
| Plan・資源選択・materialize | 検証済み実効意味 → 記号 Plan → compact Score レシピ | 一度だけ下ろし、個体化前に hard policy と operational budget で需要を検査する。表現に必要な最小 Score 版を選ぶ。compact 基準は 0.10 で、使う表現に応じて 0.11〜0.24 へ上がる（鏡写し 0.15、太い側 0.16、塗り以外の濃さ 0.17、数の範囲の塗り 0.18、写しの区画 0.19、継ぎ目 0.20、自由線 0.21、刷毛目 0.22、オブジェクトテンプレート 0.23、歳時記 v3 のてざわり 0.24） | `core/crates/inku-ddl`; `core/crates/inku-score` |
| Render Engine | Score + 保存ポリシー + シード + 解決済みホストオプション → SVG + メタデータ | コンパイルに使ったオプションと一致するときだけ演奏する。レシピからサンプリングし、クリップ不能な単位は元ソース全体を省略して再演奏する。宣言と違う比の紙では、ホストの `canvas_fit` で比を保って紙の中央の枠に描く（Render Engine 104）。同じ Score、シード、条件は同じ演奏を再現する | `core/crates/inku-render` |
| 履歴・系譜 | DDL / Score / SVG / authority コンテキスト → DB 行・ノード・エッジ + 履歴リンク | 履歴は当該リビジョンの原文、設定、シード、カタログ、予算、定義ロック、4種の診断、補完の控え、法則の記録を保持し、親子を類似性から推測しない。画像から書いた作品は来歴とコアの記録を持つ | サーバー DB / Android Room / Apple GRDB |

判定単位の詳細は [SPEC.ja.md](../../SPEC.ja.md) §12.6–§12.8 が正本である。1件ずつの判定の道筋は `description-to-svg.ja.md` が持つ。

## 通常オーサリング

```mermaid
flowchart TD
    DESC["記述"]
    DIRECT["Direct DDL"]
    IMAGE_IN["画像\n(Web・CLI・Android・Apple)"]
    HOST["サーバー / Android / Apple ホスト"]
    CORE["共有 Rust オーサリング状態機械"]
    CATALOG["色カタログ選択 effect\n(auto 時だけ)"]
    SKETCH["写生 effect\n(作者が選んだときだけ)"]
    MODE{"描き方?"}
    WRITTEN["言葉で描く\n構図と法則(任意) → 書く → 見比べ(任意) → 配色(任意)"]
    S1["型を埋める effect\n下絵 JSON → DDL 印字"]
    FIT{"コンパイラが完全採用?"}
    RETRY["再正規化\n(同じ型を埋める予算)"]
    RESIDUAL{"描画可能な残部?"}
    COMP["構図の読み effect\n置き場所を数の範囲で印字"]
    LAWS["法則の段 effect\n変えた層を数で印字"]
    COLORS["配色の段 effect\n(サーバーの既定)"]
    IMG_WRITE["画像から DDL を書く effect\n所見で聞き直し1回"]
    IMG_REVIEW["ホストが描いた画と見比べ\n直し1回"]
    DDL["保存済み可視 DDL\nauthority + リビジョン\n1文目に画面比の宣言"]
    COMPILER["型付きコンパイラ\nロック + 有界 Macro 展開"]
    HOLE{"known hole?"}
    PROPOSAL["補完パッチ候補"]
    APPROVAL{"作者が承認?"}
    S15["中間フィルタ"]
    LOWER["Plan → 資源選択 → materialize"]
    SCORE["最小互換 Score 版\ncompact 0.10〜0.24"]
    RENDER["資源認識 Render Engine 104\n宣言と違う比の紙ではめ込み"]
    SVG["SVG + 診断 + メタデータ"]
    HISTORY[("履歴 / 系譜 / 履歴リンク")]
    FAIL["停止（新しい作品を作らない）"]

    DESC --> HOST --> CORE
    CORE -->|"プロバイダー effect"| CATALOG --> SKETCH --> MODE
    MODE -->|"言葉で描く"| WRITTEN -->|"CAS 保存"| DDL
    MODE -->|"型で描く"| S1
    S1 --> FIT
    FIT -->|"いいえ・予算あり"| RETRY --> S1
    FIT -->|"いいえ・予算切れ"| RESIDUAL
    RESIDUAL -->|"なし"| FAIL
    RESIDUAL -->|"あり: 候補全文を CAS 保存"| DDL
    FIT -->|"はい"| COMP --> LAWS --> COLORS
    COLORS -->|"CAS 保存"| DDL
    IMAGE_IN --> HOST
    CORE -->|"画像起点のプロバイダー effect"| IMG_WRITE --> IMG_REVIEW
    IMG_WRITE -->|"何も描けない"| FAIL
    IMG_REVIEW -->|"CAS 保存"| DDL
    DIRECT --> HOST
    HOST -->|"direct DDL の CAS 保存"| DDL
    DDL --> COMPILER --> HOLE
    HOLE -->|"あり"| PROPOSAL --> APPROVAL
    APPROVAL -->|"はい: CAS 保存 + 再 parse"| DDL
    APPROVAL -->|"いいえ"| EDIT["元 DDL を保持して作者の編集を待つ"]
    HOLE -->|"なし"| S15 --> LOWER --> SCORE --> RENDER --> SVG --> HISTORY
```

プロバイダーのパッチは候補にすぎず、ホストが直接採用しない。ホストは1つの effect につきプロバイダーを一度だけ呼び、失敗結果をコアへ返す。要求本文と答えの読みは共有コアの `provider_wire`（`inku.provider-wire.v1`）が作り、ホストは鍵・HTTP・流量・観測だけを持つ。次の effect または有限な終了はコアが決める。

構図の読み・法則の段・配色の段は、使えない答えや予算切れでも描画を止めない。構図の読みは既定の読みで置いて続け（`composition_fallback`）、法則の段と配色の段は前の段の文書のまま進む。残部採用で保存したリビジョンからは補完を始めず、`complete_with_omissions` と元の診断を保存まで運ぶ。穴があって Score も成立する場合、ホストは補完の要求より先に安全な演奏を保存する（サーバー・Android・Apple で同じ）。画像起点の実行は、読めない行を確定の後に補完しない（画像を見ない補完は推測になる）。

## API とプラットフォーム境界

```mermaid
sequenceDiagram
    participant C as Web / CLI / Android / Apple UI
    participant H as ホストアダプター
    participant A as 共有オーサリングコア
    participant L as LLM プロバイダー
    participant P as 永続化
    participant R as 共有レンダラー

    C->>H: オーサリングコマンド
    H->>A: スナップショットバイト + 入力エンベロープ
    loop コアが effect を返す間
        alt プロバイダー effect
            A-->>H: 型付き effect アクション
            H->>L: 転送1回
            L-->>H: 応答または失敗
            H->>A: 同一性保持の effect 結果
        else 保存 effect
            A-->>H: 可視 DDL の CAS 保存
            H->>P: 原子保存（文書 + authority）
            P-->>H: 一致する保存応答
            H->>A: 保存結果
        end
        H->>P: 実行スナップショット（CAS）
    end
    A-->>H: コンパイル済み delivery（Score + 診断）または型付き停止
    H->>A: 描画入力（信頼済みオプション + クリップポリシー）
    A->>R: render_delivery
    R-->>A: SVG + メタデータ
    A-->>H: ステップ結果 + 描画済み SVG
    H->>P: 履歴行 + authority リンク + サイドカー
    H-->>C: 応答 / ビュー
```

サーバーの Python アダプター、Android の Kotlin/JNI アダプター、Apple（macOS / iPad / iPhone）の Swift/UniFFI アダプターはホスト処理を行う薄い境界で、意味を別実装しない。Android の通常 UI は `InkuRepository` → `AndroidWorkPipeline` → `SharedPipelineHost` → JNI で、Apple は `PipelineHost.swift` → UniFFI で共有コアへ到達する。画像起点の実行では、各ホストが見比べの画を描く effect（`draw_image_review`）も1回だけ行う。

Web と CLI は既存 HTTP API を通してサーバーの同じパイプラインサービスを使う。`/api/interpret` は保存済み DDL まで、`/api/compose` は direct DDL から演奏まで、`/api/paint` は記述から演奏（`save_history` 指定時は履歴保存）までを1回の応答へ投影する。補完案の承認が要る場合、これらの互換ルートは 409 と現在のビューを返し、作者の操作は `/api/pipeline/executions/{id}/commands` へ移る。

## 再入点

| 操作 | 保つもの | 再開点 |
|---|---|---|
| DDL 編集 | オーサリング起点、CAS、元履歴 | 同じ設定なら作者 DDL の CAS 保存後にコンパイラへ再入。設定が変わるなら親付きの direct-DDL variation |
| 補完案の承認・辞退 | 基準リビジョンと提案ダイジェスト | 承認は基準を再検証して CAS 保存。辞退は保存済み DDL のまま |
| 配置を変える（別の構図） | 保存済み可視 DDL、元の意味、描画属性 | 新しい `composition_seed` で中間フィルタ／lowerer。数の範囲の選び直しは可視 DDL だけから読む（`pipeline_recompose`） |
| カタログ／キャンバス変更 | 元 variation を変更しない | 現在オプションを持つ親付き新 variation |
| てざわり・支持体・配色の差し替え | 保存 Score、DDL、種、記述の扱い | 共有コアの `saved_variants` が保存 Score の一部だけを替えて描き直し、子として保存する（実行を作らない） |
| はめ込み | 保存 Score、版、指示書、種 | 宣言と違う比の紙へ、保存 Score を版を変えずに枠へ描き直す（`fit_render`）。系譜は `はめ込み` の子 |
| 法則の手（AI 自動推敲、保存作品から。2026-11-13 に全アプリから廃止） | 親の指示書と記述、設定・種・色・比・限り、補完の控え、法則の記録 | 廃止前は入力 `SavedLaws` で法則の段をやり直していた。前の子の派生 `laws_change` と記録は読取り互換として残る |
| 取り合わせ（推敲、AI 自動推敲の手。2026-11-13 に全アプリから廃止） | 元作品 | 廃止前は共有コアの `juxtaposition` が選ばせた一文を記述の後ろに足して `description_edit` の子を描いていた |
| まとまりの手（AI 自動推敲、保存作品から。2026-11-13 に全アプリから廃止） | 親の題つきの指示書（題が無ければ構図の記録から印字）、色カタログ・描きの種・画面比・`render_wild` | 廃止前は共有コアの `chunk_moves` が手を当てた指示書を親付きの direct DDL として描いていた。前の子の派生は `chunk_move` のまま残る |
| 見比べる前の指示書から描く（画像起点の作品） | 元作品と記録の `image_ddl.before_review` | その本文を作品の親付き DDL 編集（`ddl_edit`）として描く |
| 旧作品からの派生 | 元履歴行を変更しない | `legacy/{history_id}/fork` で `legacy_description_fork` / `legacy_ddl_fork` の新 variation |

過去履歴を選んだときは、そのリビジョンに保存されたコンテキストを使う。同じ variation の最新スナップショットから推測せず、壊れたサイドカーも再コンパイルで補わない。

## 保存互換とプラットフォーム境界

- 保存済み SVG は当時の表示の正本であり、旧 Score と旧成果物は読取り互換を保つ。
- 新しい作品の意味は共有 Rust が決定する。旧作品は保存済み Score／SVG と保存時のコンテキストを優先し、旧 DDL を再解釈して置き換えない。
- 保存済み Score の再演は版で分かれる。compact Score（0.10〜0.24）は共有コアの `render_saved` へ、保存時の資源ポリシーと再計算した需要を渡す。0.10未満の旧 Score は `saved_score_compat.py` の構造互換（欠けた geometry の既定、塗り表記の橋渡し、解決不能 relation の除去、記録上限）を当ててから従来の checked performance で演奏する。どちらも記述や DDL を読まない。
- Android のカメラ DDL プロンプトも共有 Rust の型を埋める語彙投影を使う。履歴は保存された記述・DDL・モデル情報を表示し、記録されていない送信プロンプトを後から推測しない。
- サーバーは配布用の同じネイティブ wheel にオーサリングパイプラインとレンダラーを含める。Android は同じ共有コアへ JNI で、Apple（macOS / iPad / iPhone）は UniFFI（XCFramework）で接続する。
- 画像から書く作品（画像タブ）はサーバー・Web・CLI だけでなく Android と Apple（macOS / iPad / iPhone）のアプリにも実装済みである。

## 生成条件と同一性

`rh3` の直接材料は Score、render seed、筆致制限を外す（`wild`）、エンジン同一性、描画色カタログ ID である。その他の設定は、Score または直接材料を変える場合にエディション同一性へ効く。

| 条件 | 解決する層 | 保存先 |
|---|---|---|
| 可視 DDL 原文 / authority / リビジョン | オーサリング状態機械 + CAS ストア | スナップショット / 履歴リンク |
| Macro 定義 / カタログ / キャンバス同一性 | コンパイラ入力としてロック検証、ホストオプションとして解決 | 定義ロック / 設定 / 履歴 |
| 色カタログ（自動選択を含む） | 色カタログ選択 effect とホストでの色解決 | `catalog_id` / `catalog_mode` / `render_color_map` |
| 写生文 | 写生 effect、または作者・保存済みの写生文 | スナップショットの `sketch` 記録 / `sketch_text` / `sketch_state` |
| 構図の読み・法則・配色 | 構図の読み・法則の段・配色の段（または言葉で描くの対応段）の effect が可視 DDL へ数と色で印字する（印字した後は DDL が正本） | 可視 DDL / 履歴リンクサイドカーの `laws_layers`・`laws_basis` / 送信プロンプトの記録 |
| 画面比の宣言 / はめ込み | DDL の1文目（DDL 26 以降）とホストの `canvas_fit` | Score の `canvas.declared_ratio`・`canvas.fit` |
| 画像入力 | 画像起点の effect とホストの受取（画像は実行中メモリだけ） | 履歴行の `image_provenance`・`image_ddl` |
| `composition_seed` | 中間フィルタ + lowerer | 設定 / 描画メタデータ |
| 資源ポリシー / operational budget | materializer + checked performance | Score ポリシー / 履歴 |
| `render_seed` / 筆致制限を外す（`wild`） / 解決済み色マップ | Render Engine | 描画メタデータ / 履歴 |
| モデル選択 | 各プロバイダー effect のホスト転送 | effect メタデータ / 履歴 |

## 実装位置

| 境界 | 主な実装 |
|---|---|
| 共有状態機械 / バイトプロトコル | `core/crates/inku-pipeline`（`machine.rs`、`machine/written.rs`、`machine/image.rs`、`protocol.rs`）, `core/crates/inku-pipeline-uniffi` |
| 言葉で描く | `inku-pipeline/src/machine/written.rs`, `inku-pipeline/src/{description_ddl,description_composition,description_laws,description_colors}.rs` |
| 構図の読み・法則・配色（型で描く） | `inku-pipeline/src/{composition_reading,composition,recompose,laws,laws_record,colors,appearance}.rs` |
| 画像から書く作品 | `inku-pipeline/src/{image_ddl,machine/image}.rs` |
| プロバイダーへの要求本文と答えの読み | `inku-pipeline/src/provider_wire.rs`, `provider_wire/chatgpt.rs` |
| 保存作品の推敲の規則 | `inku-pipeline/src/{saved_variants,retouch,chunk_moves}.rs` |
| 作品の同一性 | `inku-pipeline/src/identity.rs` |
| 型付きコンパイラ / 下絵 / 中間フィルタ / lowerer / 画面比の宣言 | `core/crates/inku-ddl`（`canvas_ratio.rs`、`completion_record.rs` を含む） |
| Score スキーマ / 互換性 / 資源ポリシー | `core/crates/inku-score` |
| SVG 演奏 | `core/crates/inku-render` |
| サーバーホスト | `server/src/inku_server/pipeline_runtime.py`, `pipeline_api.py`, `pipeline_candidate.py`, `pipeline_product.py`, `pipeline_provider.py`, `pipeline_compat.py`, `pipeline_images.py` |
| 旧 Score 互換 | `server/src/inku_server/saved_score_compat.py`, `render_engines/default/adapter.py` |
| Android ホスト | `android/.../pipeline/SharedAuthoringPipeline.kt`, `SharedPipelineHost.kt`, `AndroidWorkPipeline.kt`, `NativePipelineBridge.kt` |
| Apple ホスト | `apple/Packages/InkuHost/Sources/InkuHost/PipelineHost.swift`, `apple/Packages/InkuCore/` |
| 製品契約 | [SPEC.ja.md](../../SPEC.ja.md) §12.6–§12.8、§12.11、§18、§19 |
