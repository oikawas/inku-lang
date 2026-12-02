# 制作アーキテクチャの改修計画（2026-08-17 裁定の完了・退役記録）

2026-08-16 に `ddl-processing-pipeline.ja.md` のレビューから制作アーキテクチャの改善提案が起草され、2026-08-17 に別のセッションが提案の前提を実装と突き合わせ、作者が採否を裁定した。本書はその**2026-08-17 裁定の改修計画の完了・退役記録**を図示する — 提案のうち、測ってみたら既に実装済みだったもの、実測が前提を裏返したもの、形を変えて採られたもの、保留されたものを区別して記す。

2026-09-13〜14 に、サーバー／Web と Android は共有 Rust の制作パイプライン（型付きコンパイラ、中間フィルタ、lowerer、Render Engine）へ切り替わり、旧 Python／Kotlin の Stage 1・Stage 1.5・Stage 2・coerce は新作経路から外れた（`ddl-processing-pipeline.ja.md`）。本書の「これから」の多くは coerce と旧 Stage 2 を対象にしていたため、この cutover をもって 2026-08-17 裁定の改修計画は完了・退役した。以下では各項目の最終状態だけを記し、新しい計画は加えない。cutover 後の新しい改修計画は裁定されていない。

## 全項目に共通の原則

1. **描画を 1 バイトも変えない。** 計画の大半は観測・表示・文書である。移植性の前準備は Renderer 内部の所有境界だけを変え、Score・シード・SVG を変えない。唯一の挙動変更候補（要求配達の移設）は独立の裁定を経る。
2. **rh3 の材料に触れない。** エディション同一性の材料（`ddl-processing-pipeline.ja.md` の注入点の表）を動かす項目は計画に無い。
3. **鏡はゲートにしない。** 新設する記録は観測専用で、パイプラインの分岐・回数・Score・履歴の正本を変えない。
4. **バックフィルで新しい値を書かない。** 記録なきものは「記録なし」と表示する。「記録なし」と「該当しない」を混同しない。
5. **鏡を足すときは、記録・読み手・点呼を同じ版で足す。** 「記録したが誰も見ない鏡」を作らない。

## 現在地

```mermaid
flowchart LR
    subgraph OBS_DOCS["cutover 前の観測・文書整備（済）"]
        STREAM["stream の実況\nsketch / score event（Build 926）"]
        MARK["fallback の印と推敲時確認\ncompose_fallback 列"]
        RITUAL["30題の儀式 → 既存ベンチへ統合\n層帰属タグを追加"]
        DOCS["推敲の再入点図・注入点の表\npipeline 文書へ反映"]
    end

    subgraph PORT["描画移植性の段階的移行（済）"]
        PORT_BOUNDARY["境界 1\nPython pure geometry 分離"]
        RUST_CORE["境界 2\nServer を共有 Rust Engine 41 へ"]
        ANDROID_RUST["境界 3\nAndroid が共有 Rust render / raster 採用"]
    end

    CUTOVER["2026-09-14\n共有 Rust 制作パイプライン cutover\n（Server / Web / Android、後に Apple も合流）"]

    subgraph SETTLED["cutover で形が定まった（済）"]
        GOV["Score schema 版の統治\n最小版の選択規則（0.10〜0.24）"]
        PIPELINE_PORT["Android・Apple の決定的パイプライン共有化\n+ inku-app-logic / provider_wire / Skia 表示"]
    end

    subgraph SUPERSEDED["cutover で対象が退役"]
        MIRROR["coerce の鏡\n（型付き 4 診断へ置換）"]
        P41["要求配達 repair の調査\n（共有 lowerer へ置換）"]
        HELD["保留: 要求配達の上流移設\n（移設先の層ごと置換）"]
    end

    PORT_BOUNDARY --> RUST_CORE --> ANDROID_RUST --> CUTOVER
    OBS_DOCS -.->|"観測・文書の土台"| CUTOVER
    CUTOVER --> GOV
    CUTOVER --> PIPELINE_PORT
    CUTOVER -.->|"新作は coerce を通らない"| MIRROR
    CUTOVER -.->|"新作は coerce を通らない"| P41
    CUTOVER -.->|"対象層が退役"| HELD
```

## 済んだもの

- **ストリームの実況** — `/api/paint/stream` は `stage1` と `done` の 2 イベントしか持たなかった。Build 926 で `sketch`（写生の確定時）と `score`（Score 確定時）が加わった。cutover 後の互換ストリームは一時期 `done` 1 行だけになったが、2026-09-25 に共有パイプラインの実行を読み直して同じ順に知らせる形へ戻した。2026-09-26 には、モデル呼出しの試行を知らせる `attempt` が加わった。
- **フォールバックの印** — 旧 Stage 2 の決定的フォールバックは応答にしか出ず、保存すると消えていた。`compose_fallback` 列（落ちた理由 / `none` / 記録なしの 3 値）が加わり、言葉との対応が切れた作品は印を持ち、そこから推敲を続けるときは一度だけ確認を出す。過去の作品へはバックフィルしない。cutover 後の新作は旧 Stage 2 のフォールバックを持たず、この列を書かない。
- **儀式の二重帳簿の回避** — 「30 題を固定条件で描き、署名可否と層帰属を記入する」という提案は、**既存の 30 題ベンチマークと同じもの**だった。新設はせず、層帰属タグ（`sketch / interpret / expand / score / coerce / render`）を既存の評価手順へ追加した。
- **文書の補完** — 推敲の再入点の図と、パラメータの注入点×rh3 該否の表を `ddl-processing-pipeline.ja.md` へ、判定単位の全経路を `description-to-svg.ja.md` へ収めた（本書群・日英同時）。
- **描画移植性境界 1** — `renderer.py` を SVG 専用互換入口へ縮め、決定的な幾何計算を SVG 組立てから分離した。Engine 40 のバイト出力、Score、シード、API は変えていない。
- **描画移植性境界 2** — Engine 41 で計画、幾何、筆致、支持面、層、SVG 出力、決定的シード派生、演奏メタデータをプラットフォーム非依存な Rust クレート `inku-render` へ移した。サーバーは粗い 1 リクエストの `inku-render-python` 境界から呼び、実行時フォールバックを持たない。
- **描画移植性境界 3** — Android は `inku-render-android` の粗い JNI 境界から同じエンジンを呼び、保存済み／現行 SVG をホスト非依存な `inku-svg-raster` でピクセル化する。Kotlin Engine 35 と AndroidSVG は退役した。
- **共有 Rust 制作パイプライン** — 2026-09-13 にサーバー／Web と Android を共有 Rust の制作ステートマシン（`inku-pipeline`）、型付きコンパイラ・中間フィルタ（旧 Stage 1.5）・lowerer（`inku-ddl`）、Render Engine へ接続し、2026-09-14 に旧決定層を退役させた。旧 Python／Kotlin の Stage 1・Stage 1.5・Stage 2・coerce は新作経路から外れ、実行時セレクタや Python フォールバックは持たない。旧作品の表示と保存 Score／SVG の再演は維持する。

## cutover で対象が退役した項目

- **coerce の鏡** — 目的は、coerce の介入を旧 Stage 2 にも利用者にも見える 1 行にし、介入が減っているかを測れるようにすることだった。新作は coerce を通らない。代わりに共有コンパイラは、局所省略ごとにオーナー・範囲・理由・実処置を持つ型付き診断（上流・下流・資源省略・関係省略）とレンダラー診断を返し、サーバーはそれを応答・履歴 sidecar・Web の `PipelineStatus` へ届け、ログへは件数と安全な投影だけを出す。旧鏡のうち `coerce_branch_counts` と `carriage_warnings` は応答モデルのフィールドとしてだけ残る。
- **要求配達 repair の調査** — 目的は、「書かれたものを届ける」責務が境界層（coerce）に置かれ続けるべきかを実測で決めることだった。新作では、明示内容の配達は共有 lowerer が一度だけ行い、届かない意味を別のフィールドへ補正せず、成立しない最小単位を診断付きで省略する（`SPEC.ja.md` §12.7、§12.8）。
- **保留: 要求配達の上流移設** — 移設先として想定した層（決定的転写層・旧 Stage 2 プロンプト）ごと、cutover で共有コンパイラへ置き換わった。

これら 3 項目は、旧作品と旧 Score の互換経路（`saved_score_compat.py`）に対しては意味を持たない。互換経路は旧 coerce の配達・様式補修を行わず、構造的な既定と記録上限だけを当てる。

## cutover で形が定まった項目

- **Score スキーマ版の統治** — 旧計画の時点では `ScoreVersion` が `Literal["0.1.0"]` で、上げる手順を持つ者がいなかった。現在の `ScoreVersion` は 0.1.0 から 0.24.0 までを持ち、共有 lowerer が表現に必要な最小版を選ぶ規則を SPEC が持つ（compact 基準 0.10、追加フィールドに応じて 0.11〜0.24、flat 互換 0.9）。保存済みの旧版は `inku-score` の互換リーダーが読む。
- **Android・Apple の決定的パイプライン共有化** — Android も共有 Rust の制作パイプラインを使い、Kotlin の独自 Stage 1・1.5・2 と coerce は退役した。Android に残るのはホスト責任（UI、プロバイダーへの送信、Room、カメラ前処理）である。その後、`dh1`・`rh3` の計算、プロバイダーへの要求本文と答えの読み、保存作品の推敲の規則、共有アプリ規則と既定値（`inku-app-logic`）、作品パック、Skia の画面表示も共有コアへ移り、Apple クライアント（macOS / iPad / iPhone）も同じコアを使う。

## 実測が前提を変えた記録

提案から裁定までの間に、次の前提が実測で裏返った。以下は 2026-08-17 時点の記録であり、cutover 前の coerce・旧 Stage 2 を対象にしている。

| 提案の前提 | 実測（2026-08-17） |
|---|---|
| coerce の介入点は棚卸しが要る | 既に約 30 分岐・全数が計数済み。問題は粒度と読み手 |
| `carriage_warnings` と同じ系譜で表示すればよい | `carriage_warnings` は誰も読んでいない。先例は「見えない鏡」 |
| フォールバックの印は既存の記録から導出できる | 旧 Stage 2 のフォールバックは保存されていなかった（本番でも記録 0 件）。列の新設が先で、過去分には付かない |
| 写生文の再利用は新機能 | API が既に持っていた（`sketch_text` を渡せば 0.5 を呼ばない） |
| 30 題の儀式は新設する | 同じものが既存ベンチとして在り、失敗の型が 3 つ書き込まれていた |
| coerce は長期的に縮小する | 配達分岐は述べた個数の到達の約半分を担い、壊した実測例は無い。「何が残るか」を先に決める |

## 図の根拠

`PIPE-MACHINE`、`PIPE-LOWER`、`PIPE-COMPAT`、`PIPE-HOLE`、`DATA-FALLBACK`、`DATA-RH3`、`CI-GATES`。cutover の一次根拠は `2ad24df9`（サーバー／Web 接続）、`12390c01`（Android 接続）、`03bbd686`（旧決定層の退役）、`pipeline_runtime.py`、`pipeline_compat.py`、`core/crates/inku-pipeline`、`core/crates/inku-app-logic`、`core/crates/inku-ddl/src/compiler_execution.rs`、`server/src/inku_server/schema.py:ScoreVersion`。旧計画の一次根拠は `db.py:HistoryRow.compose_fallback`、`web/src/lib/composeFallback.ts` / `fallbackRefineGate.ts`。
