# inku 英語 UI 用語規則（文体・禁止語・機械検査の正本）

**⚠ 訳語の対応表は 2026-08-17 に `docs/i18n/glossary.md` へ移した。**
それまで本書 §2–§3 と私家版ノート 2 枚に散らばっていた日英対応は、あちらの単一の表が正本である。
**概念の英語を引くのは `docs/i18n/glossary.md`、書き方の規則（文体・禁止語・制限語・検査）を引くのは本書。**

英語は日本語の直訳ではなく、美術・版画・音楽・genart の英語圏の術語に対応させる。
辞書を引かずに訳語を発明すると、一語二義（同じ英語が二つの概念を指す）と
混線（interpretation / reading / performance / variation）が起きる。

**⚠ 適用範囲は web の表示文字列に限らない。** 本書の規則と対応表は **inku の英語すべての正本**で、
`SPEC.md` / `README.md` / `PROJECT_CONTEXT.md` / `manual/en/` / `docs/` の英語も従う。
**本書が `web/` の下に残るのは、機械検査がここに住んでいるという理由による。**

この文書の規則は **`web/scripts/i18n-lint.mjs` が機械で検査する**。文面と検査は一対で、
片方を変えたら同じ commit でもう片方も変える。
**⚠ ただし機械が見るのは `web/src/lib/i18n/en.ts` と web のコンポーネントだけである。**
**web の外の英語のうち機械が見るのは `server/scripts/check_docs.py` の禁止語検査だけで、
制限語は誰も検査していない**（→ 台帳 [I-161]）。**書いた本人が引く。**

```sh
cd web
npm run lint:i18n          # 用語・禁止語・文体の検査
npm run lint:i18n -- --list # 許容例外として何を通したかも出す
npm run check              # 型と鍵の欠落（LangPack）
```

出典は Fable の翻訳辞書と、2026-07-25 の作者裁定。適用の記録と全 788 文字列の対応表も残している。

---

## 0. 三行で

1. **日本語が正本。** 英語だけを直す。日本語の文言・語順・句読点を「ついでに」直さない。
2. **一語一義。** 同じ概念に二つの英語を当てない（対応表は `docs/i18n/glossary.md`）。
3. **工房の語で書く。** generate / prompt / create / image / AI-powered / magic は使わない（§5）。

---

## 1. 英語表示は 5 系統ある

`en.ts` だけ直すと、コンポーネント側に旧語彙が残る。**新しい文字列を足すときも 5 系統のどれに置くかを決める**。

| # | 系統 | 場所 | 件数（2026-07-25） |
|---|---|---|---|
| 1 | i18n パック | `web/src/lib/i18n/en.ts`（型は `types.ts` の `LangPack`。`ja.ts` と鍵は完全一致） | 641 項目 |
| 2 | コンポーネント内の三項式 | `isJapanese ? '…' : '…'`（`CanvasPanel` / `LineagePanel` / `InputPanel` / `HistoryStrip` ほか） | 132 箇所 |
| 3 | `getLang()` 分岐 | `getLang() === 'ja' ? '…' : '…'`（`+page.svelte` ほか。改行を挟む形も 1 件ある） | 15 箇所 |
| 4 | 日英併記ラベル | コンポーネントのテキストノードにある `日本語 / English`。英語側だけを lint する | 17 箇所（2026-07-31） |
| 5 | 歳時記プレビュー | production source の `effectEn` / `exampleEn`。英語側だけを lint する | 102 項目（2026-08-23） |

**新規は原則 系統 1（`en.ts`）に置く。** 系統 2・3 は既存分だけ。系統 4 はモデル情報カードの
日英同時表示を保つ場合、系統 5 は歳時記プレビューの対訳を持つ場合に限る。鍵を足したら `ja.ts` にも同じ鍵を足す
（`npm run check` が鍵の欠落を error にする）。

---

## 2. コア用語辞書（層とパイプライン）

**→ `docs/i18n/glossary.md` へ移した（2026-08-17）。**
コア用語・道具の名（銀筆ほか）・系譜の派生種別・画面の語・文書と調査の語は、すべてあちらの表が持つ。
本書には表の写しを置かない（写しは腐る）。

---

## 3. 四つの推敲操作と古い変奏の強度（**固定値。lint が一致を強制する**）

**四操作の語の対応表は `docs/i18n/glossary.md` §3 にある**（Change the + 名詞）。古い作品の強度 Subtle / Moderate / Sweeping は、生成情報にだけ残す固定ラベルである。
変奏の推敲操作は廃止した。古い系譜の辺と生成情報は「変奏（旧）」／`Variation (retired)` と表示し、強度は値を持つ古い作品にだけ表示する。作品の版を意味する画面の語は「作品」／`work` とする。
lint が一字一句を強制する事実と、次の 2 つの規則は本書が持つ。

「配置を変える」の中で選ぶ「原理に沿う」／`By principle`、
「偶然に委ねる」／`By chance` も作者が2026-10-05に確定した固定値として lint が強制する。
既定は「原理に沿う」。この配置の選びは推敲の要素を増やさない。2026-11-13 から、言葉で描いた作品で指示書に物のまとまりがあれば「配置を変える」は物の置き場の画面（「動かす物」「置き場」）を開き、この 2 つの選びは、まとまりの無い作品（型で描いた作品など）の選びとして残る。2026-10-14 の作者指定「配色を変える」は、同じ色カタログ内の割当を変える独立した作品編集メニューとして扱い、既存の4要素と自律推敲の選択は変えない。同じ日の「支持体を変える」も、使っていない支持体へ地だけを差し替える独立した作品編集メニューとして同じ扱いとする。「てざわりを変える」（Change the touches）も同じで、その中の「すべての文を同じ筆記具にする」／`Same tool for every sentence`（既定）と「文ごとに違う筆記具にする」／`A different tool for each sentence` は配置の選びと同じく推敲の要素を増やさない。

> **`Moderate` は古い作品の変奏の強度と、歳時記 v4 のさばき「程よい」に使う。** 速度の表示に使わない（コストは
> `Very fast (no LLM)` / `Medium (Stage 2 LLM and API)` / `Slow (LLM and API)`）。

tooltip の型: 一文目に「何が起きるか」、二文目に「何が保たれるか」。一〜二文で止める。
**ボタン幅が厳しくても名詞を省略しない**（折り返す）。

---

## 4. 文体規則

1. **Sentence case。** ラベル・ボタン・見出しはすべて先頭のみ大文字（"Change the placement"。"Change the Placement" としない）。
   固有名詞の例外は **Saijiki / inku / JSON Score / DDL** と製品名・技術トークン（API, DB, SVG, PNG, Stage 1 …）のみ。
   **`inku` は文頭でも小文字。**
2. **三点リーダは `…`（U+2026）一文字。** `...` を書かない。進行形 + `…` は進行中表示だけに使う。
3. **感嘆符を使わない。** 宣伝語（magic, amazing, AI-powered）も使わない。
4. **数値・単位・seed・hash・識別子は日英で同一。** 翻訳しない（`{render}` のような置換トークンも動かさない）。
5. **エラーは一行目を平叙文にする。** 技術情報は後段へ畳む。例: "The interpreter did not answer in time, so a stock set of instructions was performed."
6. **段階表示は工房の語で。** "Interpreting your words…" / "Writing the score…" / "Performing…"（"Generating…" と書かない）。
7. **語彙ダイアログ（App Info）は `docs/i18n/glossary.md` の対訳表と一致させる。**

---

## 5. 禁止語と、許容される例外

**「grep 残存ゼロ」を目標にしない。** 正当な用法まで消える。lint は**キー単位の許容例外**で判定する。

### 5-1. どこにも書いてはいけない語

`palette` / `artwork` / `fluctuation` / `jitter` / `AI-powered` / `magic` / `okugaki`(ローマ字) / `caption`（詞書は `headnote`） / `colour`（米国綴り `color`）

`colour` の例外は 1 つ。歳時記の説明「Paints the tool's colour under a texture …」は共通 core の資産が持つ文で、Web は写して見せるだけなので、lint はこの文だけを通す。

### 5-2. 決められた場所にだけ許される語（lint の `RESTRICTED`）

| 語 | 許される意味 | 許容キー（これ以外は error） |
|---|---|---|
| `generat*` | **世代**の意味、または PNG/SVG のファイル生成という技術文脈 | `settingsDbBackupMaxGenerations` / `okugakiDescription` / `okugakiBranchConfirm` / `okugakiProgress` / `svgExportDisplayUse` / `svgExportEditableFeature` / `svgExportCompatFeature` / `provenanceLabelGeneration` / `provenanceHintGeneration`（生成情報ドロワーの**世代**の行） / `historyGenerationTitle`（履歴管理の作品パネルの**世代番号**） / `settingsDbBackupListGeneration` / `settingsDbBackupEstimatedDiskHint`（DB バックアップの**保存世代**） / `historyStripFieldGeneration`（履歴帯に添える**世代**の札） |
| `prompt` | **LLM プロンプトそのもの**の表示 | `tabPrompts` / `promptStage1System` / `promptStage2System` / `promptSketchSystem` / `promptCompositionSystem` / `promptLawsSystem` / `promptColorsSystem` / `promptReadingSystem` / `promptDescriptionCompositionSystem` / `promptDescriptionDdlSystem` / `promptDescriptionReviewSystem` / `promptCatalogReadingSystem` / `promptCatalogSystem` / `promptImageCatalogSystem` / `promptImageDdlSystem` / `promptImageReviewSystem`（作品が実際に送ったシステムプロンプト） / `CanvasPanel` の provenance 説明文 / `promptDigestLabel`・`promptDigestHint`（プロンプト digest の行。digest はプロンプトそのものの指紋なので description では言い換えられない） |
| `creat*` | **完了・日時・肩書き** | `appInfoCreatorTitle` / `settingsDbBackupRunDone` / `bootstrapAdminNote` / `historyCreatedAtHeader` / `Created`（列見出し） |
| `image` | **Vision が実際に画像を見る**文脈、またはInfoの作者指定文で心にある像を指す用法 | `appInfoConceptBody` / `modelSelectionVisionHint` / 画像タブの `imageTab`・`imageTabHint`・`imageUploading`・`imageThumbnailAlt`・`imageVisionRequired`・`imageCanvasAspect`・`imageCatalogAuto`・`imageCatalogAutoHint`・`colorCatalogAutoFailedImage`（画像からの自動選択が既定に落ちた作品の生成情報、I-730）・`imageWritingDdl`・`imageReviewingDdl`・`imageSelectingCatalog`・`imageMissing`・`imageInvalid`・`imageTooLarge`・`imageDdlFailed`、画像を読む機能の案内 `chatgptModelSettingsGuide`・`imageProviderRejected`・`okugakiProviderRejected` と `reviewStateNote` の提供元の断り、「画像」タブの名として使う `drawDefaultsImage`・`drawDefaultsHintImage`・`uiModeInputModes` |
| `render*` | **サーバー側の技術設定・DB フィールド名・置換トークン** | `settingsRenderConcurrency*`(5 件) / `replayComparisonTitle`(Renderer) / `provenanceLabelRenderEngine`（描画エンジンの版） / `Render seed`（生成情報の行） |
| `kotobagaki` | **例外なし**（v2.9.15 で語彙ダイアログの詞書の行が消え、英語表示に残る用例は 0 件） | — |
| `Moderate` | **古い作品の変奏の強度・中、歳時記 v4 の程よい** | `retiredVariationMedium`、歳時記のさばきの見本と該当する診断文 |

**数の後の名詞は `en.ts` の `noun(数, 単数, 複数)` で分ける**（中は `Intl.PluralRules`）。"1 items" や "item(s)" と書かない。

**新しく例外を足すときは、`i18n-lint.mjs` の該当リストとこの表を同じ commit で更新する。**
例外に足す前に、まず訳語を変えられないかを考えること。

---

## 6. 触ってはいけない経路

| パス | 理由 |
|---|---|
| `server/src/inku_server/saijiki.py` の `surface_en` / `name_en` | **英語版 DDL の語彙仕様**。`prompt_block("en")` から Stage 1 プロンプトへ流入し、golden fixture `server/tests/fixtures/prompts/stage1_prefix_en.golden.txt` が固定している。UI 表示の都合で変えない |
| `web/src/lib/saijiki.ts` / `saijiki.generated.ts` | 歳時記語とカテゴリ名の**表示経路**。中身は `/api/saijiki` からハイドレートされる server 由来の語 |
| `web/src/lib/i18n/ja.ts` | 日本語正本 |
| 三項式・`getLang()` 分岐の**日本語側リテラル** | 同上 |
| JSON Score の鍵 / API フィールド名 / SVG の class 名 / DB カラム名 / `rh3` 等の識別子 | 表示層の改修で識別子を動かさない |

**例外が 2 つある（どちらも同じ理由・同じ方針）。**

**例外その一 — 奥書（2026-07-27 作者裁定、v2.8.0 で実施）。**
**打鍵する名前は英語の術語で付ける**という先例（`paint` / `refine` / `lineage` が
辞書語と一致している。対応表は Paint の行で「API `/api/paint` と一致」と明記する）に対し、
**`okugaki` だけがローマ字で残っていた**ため、**CLI サブコマンド名と API パスを
`colophon` へ移した**。エイリアスは残していない（互換が切れるので minor 採番）。

**それでも動かさないもの**: DB のテーブル名・列名（`okugaki` テーブル）、
`model_settings` の `okugaki_model`（**保存済みユーザー設定**）、
モジュール名 `okugaki.py`、i18n の鍵 `okugaki*`。
**鍵名のローマ字は本来なら通例であり、禁じているのは表示に出る語である。**
ただし変奏については**辞書を完全に通すという作者裁定（2026-07-27）**により、
**鍵まで `hensou*` → `variation*` へ揃えた**（v2.8.0）。

**変奏では衝突が逆向きだった** — 辞書は `variation` を変奏だけに予約している
（候補は `option`）のに、実装では**本物の変奏がローマ字 `hensou`** で、
**変奏でない 4 種が `*_variation`** を名乗っていた。`touch_variation` → `touch_change`、
`model_variation` → `model_comparison`、`layout_variation` → `layout_change`、
`language_variation` → `language_comparison` とし、`hensou` → `variation` を戻した。
**`vary_seed` は変奏ですらなく Stage 1.5 の構図 seed** なので `composition_seed` にした。

> **hash と同一性 ID の材料は名前ではない。凍結する。**
> rh2 payload の鍵 `vary_seed` と `ddl_expander` の salt `#hensou` / `#vary` は動かしていない。

**例外その二 — 添景（2026-07-27 作者裁定「奥書と同じ方針で」、v2.8.0 で実施）。**
辞書は 添景 = **staffage** と定めており、**web は既にその語で表示していた**。
ローマ字が残っていたのは**打鍵する側 1 箇所だけ** — CLI の旗 `--tenkei` である。
**`--staffage` へ移し、エイリアスは残していない**（奥書と同じ）。
help の文言も第三の語 `scenery` から `staffage` へ揃えた。

**それでも動かさないもの**: API の要求・応答フィールド `tenkei`（server 27 箇所）、
DB 列 `history.tenkei`、`tenkei_for_node()` 等の内部識別子、web の `tenkei.ts` と i18n 鍵。
**鍵名のローマ字は通例**という上の規則がそのまま効く。
番人は CLI 側に 2 つ置いた（`--tenkei` が `SystemExit` になること／
**旗の一覧そのものに `tenkei` を含むものが無いこと**。名指しの一覧は穴を残すため）。

> **歳時記のローマ字は別扱いである。** `/api/saijiki` と歳時記のカテゴリ鍵 10 個
> （`katachi` / `katamuki` / `tezawari` / `tsuranari` / `omote` / `iro` / `yuragi` / `basho` / `ugoki` / `wariai`）は
> **辞書が 歳時記 = `Saijiki`（固有名詞・大文字）と定めているとおりで、ローマ字が正しい英語表記**である。
> `renga` / `hacho` も同じ扱い。**`sumi` / `washi` は識別子ではなく DDL の語彙値**
> （`sumi` は `black` の同義語として `ink` / `obsidian` / `黒` と並ぶ、記述者が書く語）。

**判断規則**: 変えようとしている文字列が Stage 1/2 プロンプト・Score・テスト fixture に届いているなら、
**直さずに作者へ報告する**（歳時記カテゴリ名が先例）。

---

## 7. 新しい UI 文字列を足すときの手順

1. **日本語を先に書く**（`ja.ts` に鍵を足す）。日本語が正本。
2. **`docs/i18n/glossary.md` の表で概念を引く。** 表にある概念なら、英語はそこにある語を使う。
3. **表に無い概念なら、原典 §1 の五原則で決める**（メタファーを貫く／直訳より役割／ローマ字を増やさない／静かな文体／一語一義）。
   **決めた語と退けた候補を `docs/i18n/glossary.md` の表に追記する**（辞書に無い語を黙って使わない）。
4. **§4 の文体規則を当てる**（Sentence case、`…`、感嘆符なし）。
5. `npm run lint:i18n` と `npm run check` を通す。
6. 語そのものの新設・変更（四操作の名前、古い作品の強度の名前、コア用語の差し替え）は**作者裁定が要る**。
   実装セッションの判断で決めない。

---

## 8. 検査が何を見ているか

`web/scripts/i18n-lint.mjs`（error は 1 件でも exit 1）:

1. `en.ts` と `ja.ts` の**鍵集合が完全一致**すること
   表示文言の検査では、入れ子の対応表にあるAPIフィールド名も鍵として除外します。
2. §3 の固定ラベル（四操作・配置の選び `By principle` / `By chance`・古い作品の強度・`Paint`・`Lift the stroke limit`）が**一字一句その語**であること
3. §5-1 の禁止語が**どこにも無い**こと
4. §5-2 の制限語が**許容キー以外に無い**こと
5. `...`（三点）と感嘆符が無いこと
6. ラベル（文末記号を含まない短い文字列）の **Title Case 疑い**（warning）

`npm run check`（svelte-check）は `LangPack` の鍵欠落を error にする。**用語の質は見ない。**

日本語を動かしていないことは、必要なら指紋で確かめられる（`LC_ALL=C` を省かないこと）:

```sh
md5 -q web/src/lib/i18n/ja.ts
grep -rh -o "isJapanese ? '[^']*'" web/src | LC_ALL=C sort | md5
grep -rhE -o "getLang\(\) === 'ja' \? '[^']*'" web/src | LC_ALL=C sort | md5
```

---

## 9. まだ揃っていないもの（既知の食い違い）

- **英語の文書の禁止語は 2026-08-09 に 0 件にした**（枝 `1c0cf1cf` で 24 行を直し、
  以後は `server/scripts/check_docs.py` が機械で見る）。**「0 件である」ではなく「0 件にした」と書く** —
  **旧記載の「2026-07-31 実測: `artwork` は 3 文書とも 0 件」は誤りだった**。
  同じ日に `SPEC.md:2976` と `PROJECT_CONTEXT.md:54` に裸の `artwork` が在り、
  **9 日間このまま腐っていた**（台帳 [I-161]）。
  - **機械が見るのは `check_docs.py` の `PAIRS` 17 対の英語側**（**`CHANGELOG.md` と
    `docs/history/changelog-*.md` の 3 本は凍った記録なので宣言された除外**）で、
    **語は 4 つ**（`artwork` / `palette` / `AI-powered` / `magic`）。
    **バックティックで囲んだ span は検査しない** — 識別子は識別子のまま残すのが正しい
  - **`palette` は消していない。** カタログの**フィールド名を指す 9 行はバックティックで囲んだ**ので、
    grep すればいまも現れる。**「grep 残存ゼロ」は目標ではない**（§5-1 の但し書きと同じ）
- **制限語（`generate` / `create` / `image` ほか §5-2）は機械の対象外で、`manual/en/` は旧語彙のまま**
  （2026-07-31 実測: generate 13 / generation 25 / create 14 / image 9 に対し perform 7。
  **この数字は 2026-08-09 に測り直していない**）。ドキュメント側の追随は別作業。
- **本辞書は英語表示文字列の正本であって、日本語の正本ではない**（`lint:i18n` が見るのは `en.ts` だけ）。
  **日本語 UI は旧語彙のまま**である（2026-07-31 実測: `ja.ts` に 生成 29 / 画像 7。
  `manualRefineGenerateButton` は ja「生成する」/ en "Refine"〈この鍵は 2026-09-28 に使われていない手動推敲の画面ごと取り除いた〉、`historyImageHeader` は ja「画像」/ en "Work"）。
  **`README.ja.md` と `manual/ja/` が 生成・画像 を使うのは、その日本語画面を正しく書き写しているから**である
  （台帳 [I-004]・2026-07-31 作者裁定で据え置き）。**日本語側を先に動かすなら UI から**。
- **履歴ゼロの空状態文言**（原典 §5 の "Nothing here yet. …"）に対応する鍵が UI に無い。足すなら鍵ごと新設する。
- `stage1Label` / `stage2Label` はどのコンポーネントからも参照されていない（死に鍵）。

## 位置の句

操作は文頭を大文字にし、札は従来の words edited と同じ小文字で始める。

| 日本語 | English | 用法 | 注 |
|---|---|---|---|
| 置きを見せる | Show placements | 絵の表示 | — |
| 位置の句（すべて） | Placement phrases (all) | 推敲のメニューで、位置の句の全部を対象にする群の見出し | — |
| 結び直す | Bind again | 今の組を採用 | — |
| 置き直す／置き直し | Reposition | 推敲の操作と系譜の辺 | — |
| 法則に合わせ直す | Refit to the law | 送信なし | — |
| 法則から外れた | off the law | 札 | — |
| 言葉から離れた | moved from the words | 札 | — |
| まだ置いていない | not placed yet | 札 | — |
| 参照先が動いた | reference moved | 札 | — |
| 法則が合わせた | fitted by a law | 札 | — |
| LLM を呼びます | Uses an LLM | 描く前の知らせ | 件数は対象の句の数 |
