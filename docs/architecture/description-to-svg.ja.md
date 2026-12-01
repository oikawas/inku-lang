# 記述から SVG まで — 判定の道筋

`ddl-processing-pipeline.ja.md` が層の並びを示すのに対し、本書は**判定**を追う — 入力された記述がどの条件でどう扱われ、どこで何が決まり、失敗がどう吸収され、何が記録されるかを、実装の関数単位で記す。一次根拠はサーバーでは `pipeline_compat.py`（`/api/paint`・`/api/paint/stream`・`/api/interpret`・`/api/compose` の互換投影）、`pipeline_api.py:PipelineService`、`pipeline_product.py:ProductPipelineEffects`、共有コアでは `core/crates/inku-pipeline/src/machine.rs` と `inku-ddl/src/compiler_execution.rs` である。Android と Apple（macOS / iPad / iPhone）も同じ共有コアを通るため、ホスト固有の部分を除いて同じ判定をたどる。スナップショットと版は `README.ja.md` と `evidence-inventory.ja.md` が持つ。

なお、記述からの描画には本書が主に追う「型で描く」のほかに「言葉で描く」経路（`machine/written.rs`、`description_{ddl,composition,laws,colors}.rs`、SPEC §12.6.7）がある。「言葉で描く」では写生（任意）の後に構図と法則（選択時）→ 書く → 見比べ（任意）→ 配色（構図と法則の選択時）を経て可視 DDL を CAS 保存し、以降の型付きコンパイル・中間フィルタ・Plan・資源選択・materialize・演奏は共通の道筋に合流する。

## 全体の流れ

```mermaid
flowchart TD
    REQ["POST /api/paint(/stream)"]
    BLANK{"空白だけ?"}
    E422["422"]
    LABEL{"札を切ると空?"}
    E400["400: label-only"]
    IDEM{"Idempotency-Key 一致の保存済み作品?"}
    REPLAY["保存済み作品をそのまま返す"]
    PREP["ホスト準備\nオプション検証・言語・Macro catalog・キャンバス・シード・色"]
    AUTO{"catalog_mode=auto?"}
    CAT["色カタログ選択 effect"]
    CATF["default へ落とす\nauto_fallback_default"]
    SK{"写生あり?"}
    SKE["写生 effect"]
    SKF["記述だけで続行\nsketch_state=fallback"]
    S1["型を埋める effect\n下絵 JSON"]
    PRINT["下絵の正規化と印字\n→ 可視 DDL 候補"]
    LOCK1{"候補が canonical_ready?"}
    CORR{"型を埋める予算が残る?"}
    RESID{"描画可能な残部?"}
    S1F["停止: stage1_failed"]
    READ_COMP["構図の読み effect\n失敗は既定の読み"]
    LAWS_ST["法則の段 effect\n当てられなければ構図のまま"]
    COLORS_ST["配色の段 effect（サーバーの既定）\n当てられなければ法則の段のまま"]
    CAS["可視 DDL と authority の CAS 保存\n1文目に画面比の宣言"]
    COMP["型付きコンパイル\n+ 中間フィルタ + Plan + 資源選択 + materialize"]
    HOLE{"known hole?"}
    SAFE["Score が成立すれば\n先に安全な演奏を保存"]
    HREQ["補完 effect"]
    APPR{"作者の承認?"}
    E409["互換ルートは 409\n作者操作は /api/pipeline へ"]
    SCORE{"Score あり?"}
    EDIT["needs_user_edit"]
    RENDER["render_delivery\nRender Engine 104"]
    SAVE{"save_history?"}
    ROW["履歴行 + 系譜\n+ 履歴リンクサイドカー"]
    QUEUE["作品ファイル・サムネイルキュー\n（ベストエフォート）"]
    RESP["PaintResponse / done イベント"]

    REQ --> BLANK
    BLANK -->|"はい"| E422
    BLANK -->|"いいえ"| IDEM
    IDEM -->|"はい"| REPLAY
    IDEM -->|"いいえ"| LABEL
    LABEL -->|"はい"| E400
    LABEL -->|"いいえ: 切った記述をコアへ、原文は作品へ"| PREP --> AUTO
    AUTO -->|"はい"| CAT
    CAT -->|"失敗・予算切れ"| CATF --> SK
    CAT -->|"選択"| SK
    AUTO -->|"いいえ"| SK
    SK -->|"on"| SKE
    SKE -->|"失敗・予算切れ"| SKF --> S1
    SKE -->|"補足あり / not_needed"| S1
    SK -->|"off / 作者の写生文"| S1
    S1 -->|"スキーマ違反・転送失敗は予算内で再試行"| PRINT --> LOCK1
    LOCK1 -->|"はい"| READ_COMP --> LAWS_ST --> COLORS_ST --> CAS
    LOCK1 -->|"いいえ"| CORR
    CORR -->|"はい: 理由とスパンを添えて再要求"| S1
    CORR -->|"いいえ"| RESID
    RESID -->|"あり"| CAS
    RESID -->|"なし"| S1F
    CAS --> COMP --> HOLE
    HOLE -->|"あり"| SAFE --> HREQ --> APPR
    APPR -->|"承認待ち"| E409
    HOLE -->|"なし"| SCORE
    SCORE -->|"なし"| EDIT
    SCORE -->|"あり"| RENDER --> SAVE
    SAVE -->|"はい"| ROW --> QUEUE --> RESP
    SAVE -->|"いいえ"| RESP
```

## 入口で決まること

描画の入口は4つある。`/api/paint`（1応答）、`/api/paint/stream`（同じ生成を、層が落ち着くたびの NDJSON イベントつきで返す）、`/api/interpret`（保存済み DDL まで）、`/api/compose`（受け取った DDL から始め、作品数を数えない）。4つとも `pipeline_compat.py` が要求を共有パイプラインのオプションへ写し、`PipelineService.start` を呼び、実行が落ち着くまで保存済み状態を読み直してから `view["result"]` を投影する。応答にはパイプラインの variation ID、実行 ID、リビジョンが加わる。

`/api/compose` の任意の `recompose_mode`（`principled`・`chance`）は、保存 DDL の数で書いた範囲を組み直しの前に選び直す。書いた人に関係なく数の範囲を動かし、隅と位置の語を保つ。`prepare_for` が一度作った設定とコンテキストを、純粋な `pipeline_recompose` と次の direct DDL 実行で共有する。応答の `recomposition` にモード・動きまたは変えない理由を載せ、DDL は実際に描いた全文を返す。関数の無い互換 wheel、コアのエラー・不正な応答では原文で従来どおり描く。モード省略は旧呼出しを保つ。選択した Web 候補の `layout_change` 辺には `composition_seed` と `recompose_mode` を保存する。元作品の DB と構図の読みの保存は変更しない。

認証付き `GET /api/composition/ranges` は、コアの `pipeline_composition_ranges()` の表（スキーマ `inku.composition-ranges.v1`）を、日英の名前・有理数の境界・隅の印を保って返す。実行と描画は作らない。関数の無い互換 wheel または読めない表では空表を返す。Web は名前と数が同じ表の範囲に一致するときだけ表示を畳み、絵の表示矩形に枠を重ねる。数の編集は既存の DDL 編集状態へ接続し、無効な数では枠を保ち、表に一致する数には名前を追従させる。保存・コピー・テキスト編集には全文を使い、明示した再描画まで生成しない。

最初の LLM 呼出しの前に、リクエストとホストから次が確定する。

- **空白だけの記述** — `PaintRequest` のバリデータが 422 で断る。
- **札の切除** — 行頭の連番と角括弧のコメントは作者の文書であって記述ではない。`PipelineService.start` が `description_labels.pipeline_description` で一度だけ切り、切った記述だけが写生・色カタログ選択・型を埋める（または言葉で描く）と指示文言語の判定へ届く。作品と表示には書いたままの記述が残る。記述が空でないのに切ると空になる入力は、どの層も走らせる前に 400 で断る。記述からの再生成（`generate_from_description`）も同じ規則を通る。
- **冪等な再送** — `Idempotency-Key` が同じ利用者の保存済み作品に一致すれば、新しい variation を作らずその作品を返す。記述が異なれば 409 で断る。
- **受理するオプション** — `RunOptions` が `extra="forbid"` で検証する。旧リクエストの `stage1_input`、`auto_repair`、`sketch_grain` はリクエストモデルに残るが、互換投影はパイプラインへ渡さない。
- **指示文言語** — 記述そのものから `_resolve_instruction_lang` が自動判定し、信号が無ければ UI 言語へ落とす。
- **モデル** — 型を埋める／書く（写生、色カタログ選択、構図の読み、法則の段、配色の段も同じモデル）と補完（旧 Stage 2）を `resolved_stage_model` がそれぞれ解決する。優先順はリクエスト指定 → 利用者の段設定 → マニフェストの既定。構図の読み・法則の段・配色の段は時間と送信の記録だけを型を埋める段と分ける。
- **段の構成** — サーバーの既定マニフェストは構図の読み（`composition.read`）、法則の段（`laws`）、配色の段（`colors`、2026-10-20 から）を持つ。保存作品からの推敲は保存した設定に従うので、配色の段を既定にする前の作品からは行わない。
- **Macro catalog** — 新しい作品だけ、有効なプラグイン文書から新作用の Macro 定義と翻訳済み要約を `resolve_new_work_macro_catalog` が解決する。保存済み設定からの派生はその定義をそのまま使う。
- **資源上限** — マニフェストの hard policy と operational budget（既存4上限 + 新6上限）に管理者の上限設定を重ね、保存済み作品からの派生はその作品の予算を保つ。
- **色カタログ** — `fixed` は明示 ID、`random` は現在以外から1つ、`auto` は色カタログ選択 effect へ委ねる。全カタログの色を render seed で解決済みの色へ展開しておき、選ばれたものだけを使う。
- **シード** — 明示の `render_seed`、無ければ 53 bit（JavaScript の安全な整数）の新しいシードを採り、必ず記録する。`composition_seed` は明示されたときだけ設定する。
- **変奏の廃止** — 新規要求は強度・シードを持たず、採番 API も無い。旧 focus・強度・シードは履歴読取りだけに残し、新規保存へ書かない。保存済みの設定は保持し、次の実行用コピーからだけ `stage15_variation` を外す。
- **再試行予算** — 色カタログ選択と補完は既定1回120秒・4回まで、型を埋める段は1回300秒・合計540秒・4回まで（`INKU_LLM_*` で上書き）。写生・構図の読み・法則の段・配色の段は専用予算が無ければ色カタログ選択の予算を使う。developer mode では `developer_disable_llm_retries` で全段を1回に限定できる。

## 色カタログの自動選択

`catalog_mode=auto` の記述起点だけ、型を埋める段の前に1回の effect が走る。LLM は候補の中からカタログ ID だけを返し、コアが候補にある ID かを検査する。スキーマ違反や転送失敗は予算内で再試行し、予算が尽きるか拒否されたら `default` を選び `auto_fallback_default` を記録して、描画を続ける。

## 写生

作者が「あり」を選んだときだけ、型を埋める段の前に `generate_sketch` effect が1回走る（プロンプト `inku.sketch-supplement-prompt.v1`）。結果は3通りに分かれ、どれも描画を止めない。

1. **補足あり** — `supplemented`。写生文は記述の横に置かれ、型を埋める段（および言葉で描く段）は両方を読む。記述は書き換えない。
2. **補うものが無い** — `not_needed`。記述だけで次の段へ進む。
3. **失敗・予算切れ** — `fallback`。記述だけで次の段へ進む。

作者が編集した写生文、または保存済みの写生文を渡すと（`supplied`）、LLM を呼ばずにそのまま使う。旧 Stage 0.5 の `fine` / `coarse` は保存済み作品の表示のためだけに残る（`sketch.py`）。

## 型を埋める（旧 Stage 1）— 下絵と印字

型を埋める段の LLM は可視 DDL の文字列を書かず、閉じた型の**下絵 JSON** を返す（プロンプト `inku.typed-stage1-work-plan-prompt.v1`）。プロンプトは歳時記から導出した有限語彙、解決済みキャンバス・カタログ同一性、検証済み Macro のシグネチャと翻訳済み要約だけを持ち、Macro 本文や展開後 DDL を渡さない。

- **正規化** — `normalize_work_plan` が各値を受理行列（`work-plan-capabilities-v3.json`、コンパイラへ一文ずつ問い合わせて生成したもの）と照合し、範囲外の値は項目単位で未指定に、形の無い層はその層だけを除く。層が1つも残らなければスキーマ違反として予算内で再試行する。
- **印字** — `print_work_plan` が要求言語の可視 DDL へ決定的に印字する。コンパイラへ渡るのはこの文字列だけで、下絵は一時物である。
- **保存済み実行の再生** — `normalized_ddl` を持つ旧応答はそのまま読む。

## 再正規化と残部採用

印字した DDL は保存前に一度コンパイルされ、ロックが `canonical_ready` でなければ次の順に判定する。

1. **再正規化** — 型を埋める段の予算（回数と合計時間）が残るなら、原文、未採用 DDL、コンパイラの理由とソーススパン、対応する原文断片を添えて完全な置換 DDL を要求する。ペイロードが変わるので新しいアクション ID になるが、予算は同じ型を埋める段のものを消費する。
2. **残部採用** — 予算が尽き、`residual_execution_preflight` で sealed execution projection が描画可能な残部を持つなら、候補全文を変えずに CAS 保存へ提案する（保存理由 `stage1_residual_execution`）。ロックは `canonical_ready` へ変わらず、このリビジョンから補完は始めない。
3. **停止** — どちらでもなければ `stage1_failed` で停止し、新しい作品を作らない。

プロバイダー拒否（`provider_rejected`）と意味違反は再試行しない。転送不能・タイムアウト・流量制限・不正ペイロード・スキーマ違反だけが予算内で次の試行を使う。

## 構図の読み

下絵が落ち着くと、記述が置き場所を言わない層の置き場所を記述から読む effect が1回走る（`read_composition`、プロンプト `inku.composition-reading-prompt.v4`）。コアは答えを紙が見せられる値だけに絞り（`composition::check`）、層を数の範囲（範囲の名前と数）で印字する。端末内の Vision モデルの実行では読まずに既定の読みで置く（`composition_skipped`）。使えない答えや予算切れも、既定の読みで置いて続ける（`composition_fallback`）。残部採用で保存する候補は構図を通らない。

## 法則の段

構図の後に、絵画・意匠・音楽の法則（黄金分割、等間隔の反復、主従、文様、序破急など）から、読み手が作品に使う法則を選ぶ（`choose_laws`、プロンプト `inku.laws-prompt.v2`。数は決めない）。コアは答えを応答スキーマと法則の決まりに照らし、拒んだ答えはその字と理由を添えて同じ予算の中で聞き直す（3回目からは、それより前に拒んだ理由も並べる）。法則が変えた層だけを数の形（数値の位置・端・範囲・角度・寸法）で印字し直し、描けない文書は確定しない。当てられなければ構図のまま進む（`laws_fallback`）。作品は法則の記録（`laws_layers`・`laws_basis`）を履歴リンクサイドカーに持つ。なお、保存作品からの法則の手（入力 `SavedLaws`、AI 自動推敲）は 2026-11-13 に全アプリから廃止され、過去の子の記録だけが残る。

## 配色の段

法則の段の後に、色の法則（色相の対比、類似色の調和、明暗の塊など）から、読み手が作品の配色を選ぶ（`choose_colors`、プロンプト `inku.colors-prompt.v2`）。コアは楽譜の層ごとの見え方をレンダラーの編集用 SVG から見積もり（`appearance.rs`）、地から見えない色や法則の成り立たない色を選び直させる。記述が言った色の層と地の色は替えず、地を言っていない作品では地の色も選べる。当てられなければ法則の段の後の文書のまま進む（`colors_fallback`）。

## 可視 DDL の保存と authority

コアは可視 DDL と authority の次状態を1つの CAS 保存 effect としてホストへ渡す。ホストは期待リビジョンが一致する場合だけ文書と authority を1トランザクションで保存し、DDL ダイジェスト・新リビジョン・authority ダイジェストを返す。コアは一致を検査してから、保存されたバイト列だけを再 parse する。

- 記述起点の variation は `stage1_generated` / `description_authoritative` で始まる。作者がバイト列の変わる DDL を初めて確定すると DDL authority へロックされ、元へ戻しても記述 authority へ戻らない。
- direct DDL は最初から `user_authored_ddl` / `ddl_authoritative` である。
- 新しい DDL（記述からの確定、残部の確定、親の無い新しい direct DDL）は、1文目に紙の比を宣言する（`画面比W:H。`、DDL 26 以降）。宣言は命令・文番号・種の材料にならず、Score の `canvas.declared_ratio` に入る。保存作品の編集・描き直しでは足さない。
- ホストの保存失敗は `host_commit_failed` で停止し、直前に確認された文書と authority を保つ。
- 同じアクション ID の保存再送は2回目のリビジョン変更を起こさない（アクション ACK の冪等性）。

## 型付きコンパイル — ロックの4状態

`compile_committed` は保存済み文書を一度だけコンパイルし、ソースダイジェスト、意味ダイジェスト、コンパイラロック、Score、需要、4種の診断を delivery へ残す。コンパイラロックの状態は4つで、次の扱いになる。

| ロック状態 | 意味 | 次 |
|---|---|---|
| `canonical_ready` | 全体が正準な意味になった | 中間フィルタへ |
| `incomplete_known_hole` | コンパイラが正確な境界を確定できる未解決句がある | 補完。ただし独立した残りは sealed projection で描画できる |
| `blocked_conflict` | 意味の衝突がある | sealed projection で独立した残りだけを描画。補完対象にしない |
| `blocked_diagnostic` | 整合性等の診断で止まる | sealed projection で描画できなければ停止 |

曖昧な参照、候補の無い参照、複数候補は先頭・最近・末尾で推測せず、型付き問題として fail closed する。`canonical_ready` でない場合も、`execution_projection` が確立済みの局所単位を省略して独立した命令を届け、省略を上流診断に残す。描画単位の全省略と整合性不良は停止する。形の無い文（面・道具・揺らぎの語を形のように書いた文など）は、抱える穴が無ければ範囲つきの止める診断（`missing_entity_head` など）で名指して省く（DDL engine 71 以降。それまでは範囲の無い `missing_canonical_semantic_identity` で全体が止まった）。

## 補完（旧 Stage 2）

保存済み DDL のロックが known hole を持つとき、または作品の控えと比べて言葉だけを直した範囲があるとき（A3）、コアは別の作者操作を待たずに補完 effect を要求する（プロンプト `inku.visible-ddl-hole-completion-prompt.v5`）。ホストはこの要求の前に、Score が成立していれば安全な演奏を保存する（サーバー・Android・Apple で同じ）。

- 要求は対象の原文、確定済みの型付き事実、有限語彙と受理構文だけを持ち、記述、無関係な節、Score、レンダラー指示を持たない。
- 応答は短い対象 ID ごとの修正候補か未解決理由で、コアが ID の一致・重複・欠落を検査し、保存済み要求とロックから実 hole ID、許可スパン、ダイジェストを復元する。
- 候補は全体を再コンパイルして範囲外の意味と診断を照合する。独立性を証明できた単位だけを部分採用の候補にする。
- 有効な候補は `awaiting_patch_approval` で作者を待つ。承認は基準リビジョンと提案ダイジェストを再検証して CAS 保存し、辞退は保存済み DDL を変えない。どちらも同じリビジョンへの自動再要求はしない。
- 補完要求の失敗・予算切れは `needs_user_edit` になり、保存済み DDL を保つ。

互換ルート（`/api/paint` 等）は承認待ちに達すると 409 と現在のビューを返し、承認・辞退は `/api/pipeline/executions/{id}/commands` で行う。

## 中間フィルタ（旧 Stage 1.5）— 意味の確定

LLM を呼ばない。`canonical_ready` の意味だけを入力とし（それ以外は sealed projection を経る）、入力を検証して実効意味の同一性を固定する。2026-09-27 に `place:center` を焦点候補へ写すことを外し、2026-10-04 に明示変奏を廃止した。保存済みの設定や古いホストが送る `stage15_variation` は読んで捨てる。実効意味の同一性はロック検証済みの展開前後ダイジェストと明示の `composition_seed` に束縛し、render seed や原文の表記揺れを混ぜない。同じ入力と同じシードは同じ実効意味を生む。

## Plan・資源選択・materialize

- **Plan** — `plan_verified_stage15_with_policy` が命令と宣言済み Macro Emit ごとに1件の記号 Plan を作る。正確な個数、解決済み寸法・外観・角度・位置・配置式と起点を持ち、個体配列や Score 命令の複製は作らない。成立しない項目・関係・協調は最小単位で省略し、診断に残す。
- **資源選択** — `select_composition_plan_resources` が個体化の前に、hard policy と operational budget の両方で需要を検査する。単独プリミティブの明示個数が超える場合はソース順の先頭から安全に実行できる最大数を届け、要求数・実行数・理由を資源診断に残す。部分実行が構造を壊す協調配置や Macro は単位全体を省略し、独立した後続を続ける。
- **materialize** — `materialize_selected_composition` が Plan を再演可能な compact レシピへ写す。Score 0.10 を基準に、追加項目を持つ作品だけが後続版（接続位置の数値 0.11、端点指定や墨の広がり 0.12、途中への接続 0.13、member cycle 0.14、鏡写し 0.15、太い側 0.16、塗り以外の濃さ 0.17、数の範囲の塗りの出どころ 0.18、写しの区画 0.19、継ぎ目 0.20、自由線 0.21、刷毛目 0.22、オブジェクトテンプレート 0.23、歳時記 v3 のてざわり 0.24）を使う。Score は資源ポリシーのスナップショットを持つが、需要の自己申告は持たない。
- **結果** — 省略が無ければ `complete`、あれば `complete_with_omissions`。省略の結果、描く内容（命令または地）が残らなければ `stopped` とし、背景だけの空作品を成功にしない。

## 演奏 — Render Engine

ホストは信頼済みの render オプション（解決済み色マップ、render seed、筆致制限を外す（`wild`）、キャンバス、プロファイル、クリップポリシー）を渡し、コアの `render_delivery` がコンパイルに使ったコンパイラオプション、キャンバスレジストリ、カタログ、解決済みの色、Score ダイジェスト、資源 authority の一致を検査してから `render_with_resources` を呼ぶ。

- compact Score は `finalize_saved_score` で保存ポリシーに照らして需要を再計算し、typed performance がレシピからサンプリングして個体を作る。個体座標は Score に無い。
- 塗りの境界クリップが不能または上限超過になった単位は、元ソースまたは協調グループ全体を省略して演奏をやり直す。個数の一部だけを残さない。
- 宣言と違う比の紙では、ホストの `canvas_fit: contain` で、紙の中に宣言の比で入る最大の枠を中央に置き、構図をその枠の中で組んで描く。背景と地は紙全体を覆い、痕は枠で切らない（Render Engine 104）。
- Render Engine 104 はサーバー・Android・Apple（macOS / iPad / iPhone）で同じ。**同じ Score・シード・描画条件は同じ作品を再現する。** ランタイムフォールバックや過去エンジン切替は無く、履歴の表示 SVG は保存済みを返す。

## 同一性と保存

- `dh1` — 正規化した記述のハッシュ。
- `rh3` — エディションの同一性。材料は **Score・render seed・筆致制限を外す（`wild`）・エンジン ID/版・色カタログ ID** だけ（`db.py:render_hash_for_item`）。SVG 文字列・記述・DDL・生の LLM 応答は入らない。
- 保存は `save_result` が行う。`save_history` なら `db.add_item` で履歴行と系譜ノード（明示親と `derivation_kind` があるときだけエッジ）を書き、`VariationAuthorityStore.link_history` が variation・リビジョン・ソースダイジェストとフォーク用サイドカー（設定、ホストコンテキスト、4種の診断、レンダラー診断、`resource_execution`）を結ぶ。そのあと作品ファイルとサムネイルのジョブをベストエフォートのキューへ出す。
- 冪等キーはリクエストの `Idempotency-Key`、無ければ variation・リビジョン・`rh3` から導いた値である。一致する再送は新しい行を作らず、リンクが別の variation・リビジョンを指せば `idempotency_conflict` で断る。
- `save_history` でなければ履歴を書かず、`count_generation` が偽でない限り作品数だけを数える。

## 応答と診断

`PaintResponse`（ストリームでは `done` イベント）は、絵と一緒に判定の記録を返す — 使用モデル、シード群、色カタログと実際の色、キャンバス、制限値、DDL 版とエンジン版、`rh3`、写生の状態、そして `compiler_outcome` と `pipeline_diagnostics`（上流・下流・資源省略・関係省略・レンダラー診断・`resource_execution`）。

- 診断は履歴サイドカーにも保存され、履歴を開き直すと当該リビジョンの診断が戻る。サイドカーが壊れていても、その作品だけに警告を出し、保存 DDL・Score・SVG の表示を続ける。
- ログには `pipeline_compiler_outcome` として、診断の件数と安全な投影（原文を含まない）だけが出る。
- プロバイダーとの送受信の原文は、developer mode で `developer_capture_provider_io` を指定した実行だけ、所有者限定の記録として残り、`/api/pipeline/executions/{id}/provider-observations` で読める。通常の履歴・応答・ログには入らない。
- 写生・型を埋める（下絵）・構図の読み・法則の段・配色の段・補完（旧 Stage 2）がプロバイダーへ送ったシステムプロンプトは、実行ごとに各段の最後の送信だけを実行コンテキストに残す（再試行ではコンパイラの指摘を含む最後の送信）。写生・構図の読み・法則の段・配色の段は送ったメッセージも残す（2026-10-13 から。法則の段と配色の段は 2026-10-20 から）。所有者だけが `/api/pipeline/variations/{id}/system-prompts` で読み、Web の生成情報のプロンプトタブが表示する。モデルを呼ばなかった段は null、この記録より前の実行は `recorded: false` になる。
- ストリームは実行を読み直し、`sketch`（写生を通した場合）・`stage1`（保存した DDL）・`score`（命令数）・`done`（通常応答）の順に知らせる。最初のイベントより前の失敗は HTTP の状態そのもので届き、最初のイベントが出た後の失敗（補完案の承認待ちを含む）は本文の `error` イベントで届く。トークン数は共有パイプラインが数えないため null である。
- モデルの呼出しを待つ間、実行中のビューは `provider_attempt`（effect の種類、1始まりの試行番号、その段の再試行の上限、待ちと制限時間）を持つ。数え方と上限は共有コアが保存済みスナップショットから返し（`pipeline_provider_attempt`）、サーバーは自分で始めた試行にだけ締切 `deadline_at`（epoch ms）を足す。ストリームは試行が始まるたびと、最後の試行が終わったとき（null）に `attempt` を送る。
- 何も落ち着かない間も10秒ごとに `wait` を送り（無通信の本文を中継が打ち切らないように）、読み手が去った（停止、ページを閉じた）実行は取り消す。ストリームを使わない3つの入口も、待つ間に1秒ごとに読み手を確かめ、去った実行を取り消す。Web の中継は、ブラウザの接続が閉じたら API への要求を中断する（SvelteKit の要求の signal は本文を受け取っている間しか働かない）。Web の描画中の表示は、1回目を「応答待ち」、2回目以降を「再試行中」として回数を出す。

## 判定の一覧

| # | どこで | 条件 | 帰結 | 記録 |
|---|---|---|---|---|
| 1 | 入口 | 空白だけの記述 | 422、何も走らない | — |
| 1a | 入口 | 札を切ると空になる記述 | 400、何も走らない | — |
| 2 | 入口 | `Idempotency-Key` が保存済み作品に一致 | 保存済み作品を返す（記述が違えば 409） | — |
| 3 | 入口 | `seed_text` あり | 読まない（言葉でタッチを変えるは 2026-10-14 に削除） | — |
| 4 | プール | 保持実行が上限で全て実行中 | 429 `pipeline_capacity_reached` | — |
| 5 | 色カタログ | 選択失敗・予算切れ | `default` で続行 | `catalog_mode=auto_fallback_default` |
| 6 | 写生 | 要求の失敗・予算切れ | 記述だけで続行 | `sketch_state=fallback` |
| 7 | 写生 | 補うものが無い | 記述だけで続行 | `sketch_state=not_needed` |
| 8 | 型を埋める | 転送・スキーマ失敗 | 予算内で再試行 | `retry_scheduled` イベント |
| 9 | 型を埋める | プロバイダー拒否・予算切れ | 停止、作品を作らない | `stage1_failed`、プロバイダー失敗の分類 |
| 10 | 型を埋める | コンパイラが完全採用しない・予算あり | 理由とスパンを添えて再正規化 | `retry_scheduled`（`semantic_violation`） |
| 11 | 型を埋める | 同上・予算切れ・残部あり | 候補全文を保存、残部だけ描画 | `complete_with_omissions`、上流診断 |
| 11a | 構図の読み | 使えない答え・予算切れ、または端末内の Vision モデル | 既定の読みで置いて続ける | `composition_fallback`／`composition_skipped` |
| 11b | 法則の段 | 当てられない・予算切れ | 構図のまま進む | `laws_fallback` |
| 11c | 配色の段 | 当てられない・予算切れ | 法則の段の後の文書のまま進む | `colors_fallback` |
| 12 | 保存 | CAS 不一致・保存失敗 | 停止、直前の文書と authority を保つ | `host_commit_failed` |
| 13 | コンパイル | known hole あり | 安全な演奏を先に保存し、補完を要求 | `typed_ddl_parsed`、hole ID |
| 14 | 補完 | 候補が有効 | 作者の承認待ち（互換ルートは 409） | `awaiting_patch_approval` |
| 15 | 補完 | 失敗・辞退 | 保存済み DDL のまま作者の編集待ち | `needs_user_edit` |
| 16 | lower | 一部が成立しない | 最小単位を省略して続行 | 下流診断、`complete_with_omissions` |
| 16a | コンパイル | 形の無い文で、抱える穴が無い | その文だけを範囲つきで名指して省く | `missing_entity_head` など、`complete_with_omissions` |
| 17 | 資源 | 単独プリミティブの個数が上限超過 | 先頭から実行可能な最大数を届ける | 資源診断（要求数・実行数・理由） |
| 18 | 資源 | 協調単位が上限超過 | 単位全体を省略 | 資源省略 |
| 19 | lower | 描く内容が残らない | 停止 | `stopped`、`needs_user_edit` |
| 20 | 演奏 | 塗りのクリップ不能・上限超過 | 元ソース全体を省略して再演奏 | レンダラー診断 |
| 21 | 保存 | キュー満杯 | ファイルだけスキップ、DB は書く | — |
| 22 | 保存 | 冪等キーが一致 | 新しい行を作らない | `_idempotent_replay` |
| 23 | ストリーム | 最初のイベント後の失敗 | HTTP でなく `error` イベント | 状態・詳細 |

## 画像から書く作品

記述の代わりに画像から始める入口である（サーバー・Web の画像タブ、CLI の `paint --image`、および Android・Apple アプリの画像入口。SPEC §12.6.6）。サーバーでは `POST /api/pipeline/images` が画像（JPEG・PNG・GIF・TIFF、32 MiB まで）を Pillow で読み（GIF は1枚目、EXIF の向きを当てる）、コアの決まり（`inku.image-input-policy.v1`：長辺1568画素、JPEG の質90、4 MiB まで）で縮めて、所有者別の一時 ID・サムネイル・寸法・近い紙を返す。`POST /api/pipeline/variations`（`kind: image`）が実行を始め（Android・Apple は端末内ホストから同じ入力で始める）、コアは次の順に判定する。

1. 色カタログが `画像から自動選択` なら、候補ごとの9色を画像と見比べてカタログを選ぶ（使えなければ既定のカタログ、`catalog_fallback`）。
2. Vision のモデルが DDL を書く（`write_image_ddl`）。コアは1文目に画像の比を宣言し、書いたとおりに描かれない行を行ごとの理由と手がかりとともに名指して、一度だけ聞き直す。形の無い文はコンパイルが省き、それでも1文で全体を止める文は1行ずつのコンパイルで名指して除く。
3. ホストが書いた DDL を描き（`draw_image_review`、長辺1024画素の PNG）、画像・描いた画・DDL を見せて一度直させる（`review_image_ddl`）。描けなければ書いた DDL のままにする。
4. 残った DDL を DDL の編集として確定する（理由 `image_ddl`）。読める答えが一つも無ければ `image_ddl_failed`、何も描けなければ `image_ddl_undrawable` で止まる。読めなかった行は確定の後に補完しない。

作品は来歴（`image_provenance`）とコアの記録（`image_ddl`。見比べる前の DDL を含む）を持ち、`input`・`source_text` は空で、画像は保存しない。紙は宣言と違う比でも問わずにはめ込む（`canvas_fit: contain`）。

## 旧 Score の再演

`/api/render-score` と `/api/render-svg` は、保存済みまたは外部の Score を演奏し直す入口であり、記述も DDL も読まない。

- **compact Score（0.10〜0.24）** — `ProductPipelineEffects.replay` が共有コアの `render_saved` を呼ぶ。資源ポリシーは、サーバーが所有する履歴リンクを持つ作品だけ保存済みのものを使い、それ以外は環境既定を使う。Score 自身は予算を自己申告できない。
- **0.10未満の旧 Score** — `saved_score_compat.py:coerce_saved_score` が構造互換（欠けた geometry の既定、塗りつぶしの2つの旧表記の橋渡し、解決不能関係の除去、記録された4上限）だけを当て、従来の checked performance で演奏する。旧 coerce の配達・様式補修は行わない。
- どちらも、作品を名指せば（`work_id`）その作品の色スナップショット（`render_color_map`）と上限を使い、カタログの今日の定義を読まない。

## 図の根拠

`PIPE-HOST`、`PIPE-MACHINE`、`PIPE-CATALOG`、`PIPE-SKETCH`、`PIPE-S1`、`PIPE-COMPOSITION`、`PIPE-LAWS`、`PIPE-COLORS`、`PIPE-CANVAS`、`PIPE-TYPED-DDL`、`PIPE-HOLE`、`PIPE-IMAGE`、`PIPE-WIRE`、`PIPE-S15`、`PIPE-LOWER`、`PIPE-LIMITS`、`PIPE-RENDER`、`PIPE-COMPAT`、`PIPE-HISTORY`、`DATA-AUTHORITY`、`DATA-IMAGE`、`API-LIMIT`、`DATA-DH1`、`DATA-RH3`、`DATA-FALLBACK`。一次根拠は `pipeline_compat.py:{paint,paint_events}`、`description_labels.py`、`pipeline_api.py:PipelineService`、`pipeline_product.py:{prepare,provider_for,render_options,save_result,replay}`、`pipeline_images.py`、`inku-pipeline/src/machine.rs:{description,stage1,llm_response,failure_with_detail,accept_result,composition_response,laws_response,colors_response}`、`machine/written.rs`、`machine/image.rs`、`protocol.rs:RetryPolicy`、`inku-ddl/src/compiler_execution.rs:execute_compilation_with_resources`、`inku-render/src/render.rs:render_with_resources`、`saved_score_compat.py`、`db.py:render_hash_for_item`。
