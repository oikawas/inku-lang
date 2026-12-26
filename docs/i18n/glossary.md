# inku 日英用語対応表（正本） / Japanese–English Glossary

**日本語が正本で、英語は日本語の直訳ではなく、美術・版画・音楽・生成芸術の英語圏で通用する術語に対応させる。**
違和感のない・慣用に沿った語を選び、同じ概念に二つの英語を当てない（一語一義）。
工房の語で書き、工学と宣伝の語（generate / prompt / create / image / AI-powered / magic）を避ける。

- **本表が inku の日英訳語対応の正本である**（2026-08-17 統合）。それまで対応表は
  `web/src/lib/i18n/GLOSSARY.md` §2–§3 と、2026-08-09（Android 言語パック）・2026-08-10
  （公開アーキテクチャ文書）の 2 枚の私家版ノートに分かれていた。三者の行はすべて本表へ移した。
- **文体規則・禁止語と制限語・機械検査（`web/scripts/i18n-lint.mjs`）との対**は、引き続き
  `web/src/lib/i18n/GLOSSARY.md` が正本である。訳語を引くのは本表、書き方の規則を引くのはあちら。
- **対象外**: 歳時記の語彙（正本は `core/crates/inku-ddl/assets/saijiki-v5.json`。`sumi` / `washi` は DDL の語彙値）、
  JSON Score の鍵・API フィールド名・DB 列名・`rh3` 等の識別子（表示層の語で動かさない）。
- **★印**は、裁定待ちだった対応を 2026-08-17 に上記方針の適用で確定させた行である。

列の読み方: 「用法」は品詞と使いどころ、「退けた訳・注」は使ってはいけない訳とその理由。
**「lint 固定」とある英語は `i18n-lint.mjs` が一字一句を強制する。**

---

## 1. 核 — 記述から刷りまで

| 日本語（正本） | 英語 | 用法 | 退けた訳・注 |
|---|---|---|---|
| 記述 | **description** | 名詞。動詞は write | ~~prompt~~（思想に反する） |
| 例文（記述の見本。選ぶと新しい作品の記述に入る） | **Examples**（1 つは an example） | 記述タブのボタンと設定のページ（2026-12-26 作者）。自動で描き続ける「デモ」**Demo** とは別の機能 | ~~Snippet~~、~~Sample~~ |
| 構図と法則を変える | **Change the composition and laws** | 推敲の操作（2026-11-13 に「構図の形を変える」から改めた） | 画の型（7形）か主の法則（18）を選ぶ。Web・macOS ともに鍵 `workActionComposition` を読む（旧鍵 `workActionCompositionForm` は参照互換のみ） |
| 何を変えるか／変わらないもの／決め直すもの | **What to change / Stays / Decided again** | 「構図と法則を変える」の中の語 | — |
| 一角／全面／帯 | **One corner / All over / Bands** | 画の型 | — |
| 分ける線／格子 | **Dividing line / Grid** | 画の型 | — |
| 群れと逸れ／不等辺の三角 | **Flock and stray / Unequal triangle** | 画の型 | — |
| 画の型 | **Form** | 構図の記録の、画面全体の型（2026-11-13 に呼び名を揃えた） | 旧名「構図の形」は旧互換表記にのみ残る |
| 命題 | **Thesis** | 構図の記録の、画が言うことの一文 | — |
| 主の法則 | **Main law** | 構図の記録の、主に据えた法則 | — |
| 法則 | **Laws** | 構図の記録の、物の置き方・並べ方を決める決まり。名で示し、記号（B1 など）は生成情報の詳細にだけ残す | — |
| 物 | **Things** | 構図の記録の、番号の付いた描く物 | — |
| 理由 | **Reason** | 構図の記録の、型と法則を選んだ理由 | — |
| 解釈（記述を指示書へ読み解くこと） | **interpretation** / **interpret** | 名詞／動詞。工程の名ではない（型で描くは型を埋める、言葉で描くは書く・見比べが行う） | ~~reading~~（読み取りと混線する） |
| 型を埋める（型で描くの工程。旧 Stage 1） | **Fill the plan** | 工程の名（2026-11-04 作者の決定） | ~~Interpretation~~（工程の名として）、~~Stage 1~~ |
| 書く（言葉で描くの工程） | **Writing** | 工程の名（2026-11-04 作者の決定） | ~~Write in words~~（描き方の名 In words と紛れる） |
| 見比べ（描いた画と指示書を比べて直す工程） | **Review** | 工程の名（2026-11-04 作者の決定）。画像は「画像との見比べ」**Picture review** | ~~Look and correct~~、「見直し」「見て直す」 |
| 補完（指示書に残った穴を補う工程。旧 Stage 2） | **completion** | 工程の名 | ~~Stage 2~~、~~hole filling~~ |
| 中間フィルタ（旧 Stage 1.5） | **intermediate filter** | モデルを使わない compile の中の確かめと変換（SPEC §12.11） | ~~Stage 1.5~~、~~expansion~~ 単独 |
| 下絵（型を埋める工程の出力） | **underdrawing** | 名詞。LLM が返す閉じた型の設計で、指示書はここから決定的に印字される。浮世絵の絵師の下絵（彫師が版木を彫る元）に倣った名。2026-09-25 に「作品計画」から改名。実装の識別子 `work_plan` と schema ID は変えない | ~~work plan~~（旧称）、~~sketch~~（写生と紛れる）、~~plan~~ 単独（lowerer の symbolic Plan と紛れる） |
| 指示書（正規化DDL） | **instructions** | **常に複数形**。初出は "Instructions (normalized DDL)" | ~~instruction~~（単数）、~~spec~~ |
| 楽譜 | **score**（固有表記は **JSON Score**） | 名詞 | — |
| 演奏 | **performance** / **perform** | 名詞／動詞 | ~~rendering~~（技術文脈のみ） |
| 作品 | **work**（複数 works） | 名詞 | ~~artwork~~（**禁止**）、~~image~~ |
| 作品名（作品の名。無くてもよい） | **title** | 名詞（2026-11-28 作者）。画面の名は「作品名」。DDL の「題の行」（まとまりの名）と紛れるので、「題」単独では書かない | ~~name~~（作品の名として）、「題」単独 |
| 作品パック | **Work pack** | 保存作品と系譜などを運ぶ `.inkupack` | — |
| エディション／刷り | **edition** / **impression** | 名詞。`rh3` は edition ID、個々の SVG は an impression | — |
| 版木・版 | **block** / **state** | 版画の文脈のみ。engine の版数は **engine version** | — |
| 起点（新規作成） | **origin**（動作は **New**） | 名詞。系譜の根の札も origin | ~~Root~~（graph の語。web の旧表示は 2026-08-17 実測で解消済み） |
| 読み取り（言葉の読み直し） | **reading** | 名詞 | ~~interpretation~~ |
| 写生（旧 Stage 0.5） | **Sketch from life** | 名詞句。**短縮形 `Sketch` を単独で使わない**（2026-08-03 作者裁定 D-1）。英語版の型を埋める頼む文（当時の Stage 1 プロンプト）が `sketch` を weight の語（淡い鉛筆の筆致）に使っており、単独だと一語二義になる | ~~Sketch~~（単独）、~~sketching~~、~~drawing from life~~ |
| 区切りの大きさ | **grain** | 名詞。写生の操作子の見出し語 | ~~granularity~~（工学的）、~~segmentation~~ |
| 細かく区切る／大きく区切る | **Fine** / **Coarse** | 形容詞。**grain の値としてのみ**。揺らぎの振幅の `fine` / `broad` とは別の軸 | ~~Small / Large~~（量に読める） |

## 2. パイプラインの層と判定

| 日本語（正本） | 英語 | 用法 | 退けた訳・注 |
|---|---|---|---|
| 描画する（主動作ボタン） | **Paint** | 動詞・**lint 固定**。API `/api/paint` と一致 | ~~Generate~~、~~Create~~、~~Draw~~（ボタン語として） |
| 組（図形のまとまり） | **group** / **a group of …** | 複数図形を一つの配置単位として表す名詞句。歳時記チップは追加しない | ~~command block~~（描画命令の入れ子を表す語ではない） |
| 純粋呼出し（プラグイン語だけの入力） | **pure invocation** | 名詞句。指示書を書く工程を飛ばして転写する判定の名 | — |
| 転写・書き下し（プラグイン展開） | **writing-down** / **transcription** | 名詞。宣言的プラグイン文書の決定的展開。転写された instruction は transcribed instruction | ~~expansion~~ 単独（旧 Stage 1.5 の展開層・中間フィルタと紛れる文脈では避ける） |
| 解釈フォールバック（指示書を書く工程が落ちた。古い作品の記録） | **Interpretation fallback** | 名詞句。**層を名指す**ため作曲側と対で使う | ~~Stage 1 fallback~~（UI で段番号を主語にしない） |
| 作曲フォールバック（旧 Stage 2 の作曲が落ちた。古い作品の記録） | **Score fallback** | 名詞句。印の文言と生成情報の見出し | ~~Composition fallback~~（`composition` は配置・構図の語で `composition_seed` と紛れる）、~~Stage 2 fallback~~ |
| ★ 要求配達（coerce の配達契約） | **request delivery** / **deliver requests** | 固有の保守用語。記述で明示された色・形・個数・主題を Score へ届ける coerce の責務 | ~~preserving explicit requests~~（形が揃わない）。毎回の言い換えはしない |
| 天井（強制上限） | **ceiling**（強調は **hard ceiling**） | 名詞。coerce の最後に 1 回だけ当たる上限 | ~~cap~~・~~quota~~ |
| drop-only 優先 | **drop-only preference** | 名詞句。不正値を補正せず落とす設計傾向 | — |
| 演奏可能な Score | **performable Score** | 名詞句。coerce 後に Render Engine へ渡せる状態 | ~~renderable~~（技術文脈では可） |
| ★ 作品として引き直す | **new performance** | 名詞句。保存 Score からの別演奏（"Stored SVG and a new performance"） | 芸術文脈は performance、技術文脈だけ render、と分ける従来規則の適用 |
| ★ 同条件で再実行 | **replay** | 名詞／動詞。履歴の再演描画 | — |
| ★ 描画（技術操作） | **render** | 動詞・名詞。API・関数・engine の技術文脈のみ（`render-score`・Render Engine・`renderer.py`） | UI の芸術文脈では使わない |
| ★ ラスタ化（SVG→PNG） | **rasterize** | 動詞。PNG は SVG の派生物 | ~~convert~~ |
| 描画エンジン | **Render engine** | 名詞句。版数は **engine version** | ~~Drawing engine~~ |
| 〜の版（生成情報とバージョン情報の行） | **〜 version** | DDL仕様の版 = DDL version、DDLエンジンの版 = DDL engine version、Scoreの版 = Score version、描画エンジンの版 = Render engine version、音譜エンジンの版 = Onpu engine version、描画coreとの取り決めの版 = Binding protocol version | ~~ver.~~（行の名として） |
| 鏡（検査のみの記録） | **mirror** | 名詞。生成を分岐させない観測（`carriage_warnings` など） | ~~gate~~（門は合否を持つ別概念） |
| 点呼（送り手の検査） | **roll call** | 名詞。全 sender が値を送っていることの検査 | — |
| 実況（stream の途中経過） | **commentary** | 名詞。`sketch` / `stage1` / `score` event の総称 | ~~progress~~ 単独 |

## 3. 推敲・系譜

| 日本語（正本） | 英語 | 用法 | 退けた訳・注 |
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
| 推敲 | **refinement** / **refine** | 名詞／動詞 | ~~revision~~（事務的）、~~iteration~~（工学的） |
| 推敲（作品の印と、その絞り込み） | **To refine** | 印と絞り込みの札。付ける操作は **Mark to refine**、外す操作は **Remove the To refine mark**（2026-12-24 作者裁定）。「推敲する」は **Refine** のまま。識別子 `for_revision` は変えない | ~~Revision~~（2026-12-24 まで） |
| 配置を変える | **Change the placement** | **lint 固定**。推敲のメニューの項目は **Change the + 名詞** で統一（2026-12-24 作者裁定）。例外は、メニューの中の道具の名（Instruction editor）と、有無を選ぶ Redraw with or without sketch from life、手で動かす Move a thing。言葉でタッチを変える〈Another performance〉と読み取りを変える〈Another reading〉は 2026-10-14 に削除した | ~~Another composition~~（2026-12-24 まで。「構図と法則を変える」Change the composition and laws と区別が付かない） |
| 物を動かす | **Move a thing** | 絵の中の物を掴んで引く操作（推敲のメニューとキャンバスのボタン）。Web・iPhone・Android で同じ語。帯の語は 重なる物も **With overlaps** ／ これだけ **Only this** ／ この形を残す **Keep this** ／ やめる **Cancel** | 配置を変える（Change the placement）は決め方を選んで描き直す操作で、別の物 |
| 固定（物を動かした作品） | **Held (things moved)** | 物を動かした作品と、その色などの子で、記述を変えられないことを示す印 | 指示書を編集した作品は 固定（指示書を編集済み）**Held (instructions edited)**。両方のときと、どちらか分からないときは 固定 **Held**（「記述」の語と並ばない所では 記述固定）。画像から描いた作品は 固定（画像から描いた作品）**Held (painted from a picture)**、指示書から描いた作品は 固定（指示書から描いた作品）**Held (painted from instructions)** |
| 手で動かした | **Moved by hand** | 「構図と法則」の物の一覧で、法則が置いた所の代わりに出す語 | — |
| 原理に沿う | **By principle** | 配置を変えるときの選び。作者裁定（2026-10-05）、**lint 固定** | 指示書から分かることだけで解き直す |
| 偶然に委ねる | **By chance** | 配置を変えるときの選び。作者裁定（2026-10-05）、**lint 固定** | 層の種類が許す範囲からseedで選ぶ |
| 色カタログを変える | **Change the color catalog** | **lint 固定**（2026-12-24 作者裁定） | ~~Another catalog~~（2026-12-24 まで） |
| 配色を変える | **Change the color arrangement** | 同じ色カタログの中で色の割当を変える独立した作品編集メニュー（2026-10-14 作者）。系譜の短札は **Color arrangement** | — |
| 支持体を変える | **Change the ground** | 作品の支持体（歳時記のじ、英語のカテゴリ名 grounds）だけを、使っていない支持体に差し替える独立した作品編集メニュー（2026-10-14 作者）。系譜の短札は **Ground** | ~~support~~（じの英語は ground に揃える） |
| てざわりを変える | **Change the touches** | 作品の文のてざわり（歳時記のてざわり、英語のカテゴリ名 touches）だけを別の筆記具に替える独立した作品編集メニュー（2026-10-14 作者）。選び方は「すべての文を同じ筆記具にする」**Same tool for every sentence**（既定）と「文ごとに違う筆記具にする」**A different tool for each sentence**（2026-10-14 作者の指摘で「全文を揃える」「文ごとに引く」から言い換えた）。系譜の短札は **Touches**。2026-10-14 に削除した「タッチ」（Touch、`touch_change`）とは別の操作 | ~~tool~~（内部名 `tool_change` は Score の `weight` に合わせた名で、画面には出さない） |
| 変奏（旧） | **Variation (retired)** | 2026-10-04 に廃止した（作者裁定）。古い系譜の辺の札と、古い作品の生成情報の行にだけ使う。強度の Subtle／Moderate／Sweeping も廃止した | — |
| 作品（新しい作品として保存） | **work** | 名詞。pipeline の variation（記述や設定を変えて保存する新しい単位）を画面で言う語（2026-10-04 作者裁定）。変奏とは言わない | ~~variation~~ |
| 候補・案 | **option** / **candidate** | 名詞 | ~~variation~~（pipeline の variation と紛れる） |
| AI 自律推敲（旧） | **autonomous refinement** | 名詞句。**AI を頭に付けない**。2026-11-13 に作品編集メニューの「AI自動推敲プロセス」と一緒に Web から外し、その後の更新で全アプリから外した。古い系譜の辺と、系譜のカードの詳細の「AIの手」の行にだけ使う | ~~AI refinement~~、~~AI-powered~~ |
| 配置・構図 | **composition** | 名詞。四操作でも provenance でも同語 | ~~layout~~（UI 文中） |
| 系譜 | **lineage** | 名詞 | — |
| 系譜全体図 | **lineage map**（ボタンは **Map**） | 名詞句 | ~~Overview~~ |
| 記述ごと（ライブラリのまとめ方） | **By description** | ボタンの句。同じ記述（番号と出典の違いは見ない）の作品を画の型の列に並べる（2026-11-13） | ~~By prompt~~、~~By text~~ |
| 〈種類〉の子 | **〈kind〉 child** | 名詞句。記述ごとのカードで、親の構図を出す子の印（例 Touches child） | — |
| 世代 | **generation**（略 **Gen.**） | 名詞。**世代の意味のときだけ generation を使ってよい** | — |
| 派生種別 | **derivation kind** | 名詞。DB/API 識別子 `derivation_kind` と一致 | — |
| 経年（派生種別） | **Age** | 名詞。系譜の辺の札 | ~~Aging~~（進行形は工程に読める）、~~Patina~~（比喩を増やす） |
| 外部の種（派生種別） | **External seed** | 名詞句。`seed` は Score の語として既出 | ~~Foreign seed~~ |
| 破調（派生種別） | **Hacho** | ローマ字が正しい英語表記（`renga` と同じ扱い） | ~~Broken meter~~、~~Irregularity~~ |
| 連歌の付句（派生種別） | **Renga reply** | 付句は返した句なので reply | ~~Renga tsukeku~~（ローマ字 2 語）、~~Linked verse~~ |
| 奥書 | **colophon** | 名詞。**CLI サブコマンドと API パスも `colophon`**（v2.8.0） | ~~Okugaki~~（ローマ字残しは不採用。DB テーブル名・保存済み設定の鍵は凍結で残る） |
| 詞書 | **headnote** | 名詞 | ~~caption~~、~~Kotobagaki~~（ラベルとして） |

系譜の辺の札（web `derivation.ts` の写し。**正本は実装**）:
タッチ = Touch ／ 配置 = Placement ／ 色 = Color catalog ／ 配色 = Color arrangement ／ 支持体 = Ground ／ てざわり = Touches ／
解釈 = Reading ／ モデル = Model ／ 言語 = Language ／ DDL編集 = DDL edit ／ 記述編集 = Description edit ／ 再描画 = Replay ／
キャンバス変更 = Canvas change ／ 構図と法則 = Composition and laws ／ はめ込み = Fit ／ 変奏（旧） = Variation (retired) ／
写生の有無 = Sketch from life ／ 法則 = Laws ／ まとまりの手 = Chunk move。
**注**: 配置と色の札は、推敲の操作の名（Change the placement / Change the color catalog）に揃えた（2026-12-25 作者裁定）。

## 4. 画面の語

| 日本語（正本） | 英語 | 用法 | 退けた訳・注 |
|---|---|---|---|
| 履歴 | **history** | 名詞 | — |
| スター（作品の印） | **Starred** | スター付き作品の絞り込みの札 | — |
| ごみ箱 | **trash** | 名詞 | — |
| 宛先（個別共有の相手） | **Recipient** | 名詞。利用者は **User**、グループは **Group** | ~~Guest~~、~~Member~~ |
| 電子透かし | **Digital watermark** | 書き出した作品に付ける情報（目に見える署名も足せる） | ~~Electronic watermark~~（直訳） |
| 生成情報 | **provenance** | 名詞。モデル・seed・版数のドロワー | ~~Generation Info~~ |
| 画像（Vision入力タブ） | **Image** | Visionが実際に読む画像ファイル。画像からDDLを書く入力タブ。設定がこのタブを指すときも同じ語 | ~~Picture~~（描いた作品と混同する） |
| 来歴（画像入力のコメント） | **Source note** | 出典や覚え書き。描画には使わない | ~~Provenance~~（生成情報のドロワーに予約） |
| 画像から自動選択 | **Choose from image automatically** | 画像を見るVisionが色カタログを選ぶ | ~~Choose from description~~（記述は渡さない） |
| 画像の縦横比を使う | **Use image aspect ratio** | 画像の比に最も近い登録の紙を選ぶ | ~~Exact image size~~（画素数のコピーではない） |
| 見比べる前の指示書 | **Instructions before review** | 画像と見比べる回へ渡す前の本文。子作品を描くための記録 | ~~Original instructions~~（現在の作品の確定本文と紛れる） |
| 作品ID（UUID） | **work ID (UUID)** | 保存済み作品を特定するID。生成情報に表示し、ライブラリで検索する | hash（絵の同一性とは別の保存ID） |
| 記録なし | **not recorded** | 状態表示。値を推測しない契約の表示 | ~~unknown~~（調査の「未確認」は別概念 → §5） |
| UIモード | **UI mode**（**Simple UI / Full UI / Custom UI**） | 表示構成のプリセットと個人設定 | ~~Beginner / Expert~~（習熟度の評価にしない） |
| 権限グループ | **Permission groups** | 名詞・**常に複数形**。1 人が複数を持てる（v2.12.0） | ~~Role~~（判定から消えた語）、~~Access level~~ |
| 管理者（グループ名） | **Administrators** | 権限グループ `admins` の表示形・複数形 | ~~Admin~~（旧 role の表示語）、~~Administrator~~（単数） |
| リーダー（グループ名） | **Leaders** | 権限グループ `leaders` の表示形 | ~~Group lead~~、~~Manager~~ |
| ユーザー（グループ名） | **Users** | 権限グループ `users` の表示形 | ~~User~~（単数）、~~Member~~ |
| ユーザーグループ | **user group** | 組織のまとまり・1 人 1 つ。**権限とは独立** | ~~permission group~~（別の実体） |
| 筆致制限を外す | **Lift the stroke limit** | トグルラベル・**lint 固定**。点けると外れる。Webの既定値はOFFで、設定で変更できる。入力欄の札と派生の選択は既定値を書き換えない。2026-10-27 に作者が「暴れる」／`Wild` から改めた（実装名 `WILD_GAIN`・記録 `render_wild` はそのまま。Android・macOS も同じ名前） | ~~Wild~~（Web）・~~Unleashed~~ |
| 筆致制限 | **Stroke limit** | 筆致制限を外すトグルが外すもの。見出し語としては使わない（後ろの条件まで指すように読めるため。次に描く条件の行のラベルは「オプション」／`Options`） | ~~Brush limit~~ |
| 制限値 | **Limits** | 設定タブ名。一枚が持てる墨の数を決める数の組 | ~~Caps~~・~~Quotas~~・~~Thresholds~~ |
| 思考レベル | **Thinking level** | 名詞。生成情報の工程ごとの行に出す、各送りに付けた思考の深さの設定（`provider_usage[stage].thinking_sent`）。AI プロバイダの公式の語を採った：ChatGPT の日本語のヘルプの『思考レベル』、Google の Gemini API の thinking level（2026-12-02 作者裁定） | ~~思考設定~~・~~Thinking settings sent~~ |
| 描画表現（設定カード） | **Stroke** | 見出し語。筆致制限を外すトグルと同じ軸 | — |
| 脱・規則化（カード副題） | **Letting the stroke off its rules** | 句 | ~~Derandomization~~（逆の意味）、~~Unruled~~ |
| 素材（歳時記語を開く操作子） | **Materials** | 名詞 | — |
| プロンプト最適化 | **Instruction optimization** | 名詞句。`prompt` が禁止なので指示書側の語で言い直す | ~~Prompt optimization~~ |
| 調整（比較 3 面の 1 つ） | **Adjust** | 見出し語。他は Model / Language | — |
| （旧）Stage 1/2 共通（比較モード。今の Web の画面には無い） | **Stage 1/2 shared** | 名詞句。他は `Stage 1 fixed + Stage 2 compared` / `Stage 1 compared + Stage 2 fixed` | — |
| 説明（テンプレートの注記） | **Details** | 名詞。**`Description` は記述に予約** | ~~Description~~ |
| 履歴の値／現在値を維持 | **The history's value** / **Keep the current value** | 履歴選択の 2 択 | — |
| （推奨しない） | **(not recommended)** | 括弧付きの付記。**メニューの選択肢の隣にだけ** | ~~deprecated~~（廃止に読める）、~~legacy~~ |
| 速くて安い度（モデル評価） | **Fast & cheap** | 描画 1 枚の秒数と費用の順位で付ける 3 段階（★★★・★★☆・★☆☆）。評価が無いモデルは N/A（2026-12-05 作者。旧称「オススメ度」・recommendation。保存の欄名 `recommendation_*` は変えない） | ~~recommendation~~（旧称）、~~rating~~（別の尺度に読める） |
| 描画力（モデル評価） | **Drawing quality** | 速くて安い度とは別の 3 段階の★（作者と Fable 5.2 の「使える」の印を足したもの）。評価が無いモデルは N/A。並び順には使わない（2026-12-05 作者）。保存の欄名は `drawing_quality_llm` | ~~quality~~（画の良し悪し全般に読める）、~~drawing power~~ |
| 計測済／未計測（モデルの札） | **Measured** / **Unmeasured** | 計測の値を 1 つ以上持つ行が計測済、1 つも持たない行が未計測。バッジで、まとめには使わない（2026-12-05 作者） | ~~Benchmarked~~、~~Unknown~~ |
| SVG オブジェクト数／SVG 点数 | **SVG objects** / **SVG points** | 生成情報の重さの行。数え方の正本は `$lib/svgWeight` | ~~elements~~・~~nodes~~（DOM の量に読める）、~~vertices~~ |
| 揺らぎ | **sway** | 名詞 | ~~fluctuation~~（計測器）、~~jitter~~（信号） |
| 添景 | **staffage** | 名詞。v2.11.0 で軸ごと畳んだ（記録の表示にのみ残る） | ~~decoration~~、~~props~~ |
| 銀筆 | **silverpoint** | 名詞。Score の `weight` 値と同綴り・小文字 | ~~hair~~（画材として存在しない語だった）、~~metalpoint~~ |
| ペインティングナイフ | **painting knife** | 名詞。歳時記のてざわり。Score の値は `painting_knife`。DDL は `painting-knife` も読む | ~~`palette knife`~~ |
| 製図ペン | **technical pen** | 名詞。歳時記のてざわり。Score の値は `technical_pen`。DDL は `technical-pen` も読む | ~~rotring~~（旧い別の道具の商標名） |
| オイルパステル | **oil pastel** | 名詞。歳時記のてざわり。Score の値は `oil_pastel`。DDL は `oil-pastel` も読む | ~~crayon~~、商標の名 |
| 水彩 | **watercolor** | 名詞。歳時記のてざわり。米国綴りを正にし、DDL は英国綴り `watercolour` も同じ語として読む | ~~aquarelle~~ |
| 歳時記 | **Saijiki** | 固有名詞・大文字。カテゴリ鍵のローマ字（`katachi` ほか）は正しい英語表記 | ~~almanac~~ 単独 |
| 鏡写し | **mirrored** | 歳時記のあいだ。二つの形・まとまりの間の軸に対する位置と向きの鏡像 | 色・画材の複製とはしない |
| 載る | **resting on** | 歳時記のあいだ。直前の形の上の縁に下端を接して載せる | 短い形は resting on |
| 中に | **inside** | 歳時記のあいだ。直前の閉じた形の内側に置く | 位置の語の「中心」とは別 |
| 重なる | **overlaps** | 歳時記のあいだ。直前の形に一部を重ねる。句は overlapping the previous shape | 組の並べ方の overlapping（重ねて）とは別の語 |
| 横切る | **crossing** | 歳時記のあいだ。直前の形を片方の縁から反対の縁まで越える | 「切る」（cutting、視覚の断絶）とは別 |
| 自由線 | **free line** | 歳時記のかたち。始点と終点の間の道筋を演奏が決める線。Score の値は `free_line` | ~~free-form line~~、~~random line~~（偶然の歩みに読める） |
| ChatGPT でサインイン | **Sign in with ChatGPT** | 固有名詞（作者の正式名、2026-11-14）。利用者が自分の ChatGPT の口座でサインインし、そのサブスクの利用枠でモデルを使う接続の名。名札は共通 core の `sign-in-services.json` が持つ。識別子 `chatgpt` は替えない | ~~ChatGPTプラン~~・~~ChatGPT plan~~（接続の名としては廃止）。利用者のプランそのもの（「ChatGPTプランの利用枠」など）は今のまま |
| Sign in with ChatGPT | **Sign in with ChatGPT** | 上の項の英語の正式名。文の中でも冠詞を付けず固有名詞として置く（"Sign in with ChatGPT is disabled."） | ~~ChatGPT sign-in~~ |
| SIWC | **SIWC** | 「ChatGPT でサインイン」の略称。履歴の帯のモデルの略称の頭（「SIWC GPT6.1So」）。共通 core の `provider_abbreviation` | ~~Ch~~（名札の頭の 2 字。2026-11-14 まで） |
| 音譜（おんぷ） | **Onpu** | 固有名詞・大文字（2026-12-11 作者の裁定）。作品から作る音の譜（`inku.onpu.v1` の JSON）と、それを鳴らした音。絵とは別の、音の演奏 | ~~score~~（JSON Score と紛れる）、~~music~~ 単独、~~soundtrack~~ |
| 聴く | **Listen** | 作品の右下の丸いボタン。押すと音譜を鳴らし、同じボタンが「止める」に替わる | ~~Play~~（再生の操作の列を思わせる） |
| 止める | **Stop** | 鳴っている音譜を止めるボタン（「聴く」が替わった形） | ~~Pause~~（続きから鳴らす操作は無い） |

## 5. 文書・調査の語

| 日本語（正本） | 英語 | 用法 | 退けた訳・注 |
|---|---|---|---|
| ★ 利用者・作者 | **author** / **user** | **作品を作る主体・文書の人物ノードは author、認証・権限・DB の技術文脈は user**（`user_id`・user group 等の実装語と一致させる）。演奏 = performance / 技術 = render と同じ「芸術文脈と配管の語を分ける」規則の適用 | どちらか 1 語への統一は退けた（芸術の主体に user は冷たく、認証の主体に author は不正確） |
| 正本 | **canonical**（データは canonical data） | 形容詞。DB・Git・日本語仕様に共通 | ~~source of truth~~（説明文でのみ） |
| 派生物 | **derivative** | 名詞。作品ファイル・PNG・再生成物 | — |
| 根拠 | **evidence** | 名詞。Evidence ID・evidence inventory | — |
| 確認済み（信頼度） | **Confirmed** | 実装・test の直接根拠あり | — |
| 仕様のみ（信頼度） | **Specification** | 仕様にはあるが現行実装で未確認 | — |
| 推定（信頼度） | **Inferred** | 複数の静的根拠から推定 | — |
| 未確認（信頼度） | **Unknown** | 配備実測等を行っていない調査状態。**履歴表示の「記録なし = not recorded」とは別概念**で、この意味に限り許す | — |
| 既知の差異 | **known differences** | 名詞句。仕様差・実装差・未確認の記録 | — |

## 6. 禁止語と制限語

どこにも書いてはいけない語: `palette` / `artwork` / `fluctuation` / `jitter` / `AI-powered` / `magic` / `okugaki`（ローマ字） /
`caption`（詞書は headnote） / `colour`（米国綴り color を使う）。
決められた場所にだけ許される語（`generat*` / `prompt` / `creat*` / `image` / `render*` ほか）の許容キー一覧と
機械検査の中身は、`web/src/lib/i18n/GLOSSARY.md` §5・§8 が正本である。
バックティックで囲んだ識別子は禁止の対象外（識別子は識別子のまま残す。「grep 残存ゼロ」を目標にしない）。

## 7. 本表の運用

3D表示の背景選択（2026-10-17、作者指定）では、なし = None、支持面 = Support、青空 = Blue sky、星空 = Starry sky とする。青空を天候全般へ広げる Weather、星空を宇宙空間全般へ広げる Space は使わない。3D専用の開閉パネルは「3D操作」= 3D controls とする。

3D の見せ方は「ガラス」= Glass、「立体」= Solids。「ゆらす」= Sway、「光の向き」= Light direction、「箔の光り」= Leaf sheen、「面の角度」= Plane angle、「ガラスの色」= Glass color、その値は「無色」= Clear、「作品の背景の色」= Background color、「層の色」= Layer colors。「摩擦なしで回り続ける」= Keep turning without friction とする。

3D 立体の「回すと層が開く」は Open the layers as it turns とする。

展示の「見せ方」は Show as とし、「おまかせ」= Automatic、「立体」= Solids、「絵の空間」= Picture space とする。「鑑賞スタイル」= Viewing style とは別の語で、Style や Mode を当てない。
同日の追加指定は、背景の塗色 = Background fill color、白背景 = White background、黒背景 = Black background とする。背景の塗色は保存作品から解決した背景色を指し、任意色を選ぶ Color picker とは区別する。

1. **日本語を先に書く。** 概念を本表で引き、あれば必ずその英語を使う。
2. 表に無い概念は、方針（美術の慣用・一語一義・工房の語・ローマ字を増やさない・静かな文体）で決め、
   **決めた語と退けた候補を本表へ追記する**（辞書に無い語を黙って使わない）。
3. 文体（Sentence case・`…`・感嘆符なし）と禁止語・制限語は `web/src/lib/i18n/GLOSSARY.md` §4–§5 を当てる。
4. **語そのものの新設・変更（推敲の操作の名前・強度の名前・コア用語の差し替え）は作者裁定が要る。**
   ★印の行は 2026-08-17 の方針適用で確定させたもので、裁定はいつでも上書きできる。
5. 統合前の 2 枚の私家版ノート（2026-08-09 Android・2026-08-10 アーキテクチャ）は役目を終え、記録として残る。

## 8. 既知の食い違い

- **日本語 UI 側の揺れ** — 「キャンセル」と「取消」、「デモ」と「デモ表示」が併存し、英語はどちらも
  Cancel / Demo の 1 語に落ちている。日本語を揃えるかどうかは裁定事項（日本語を「ついでに」直さない規則のため据え置き）。
- **日本語 UI の旧語彙**（生成・画像）と `manual/en/` の制限語の残りは、
  `web/src/lib/i18n/GLOSSARY.md` §9 の記録のとおり（本表の対象は訳語の対応で、適用の進捗はあちらが持つ）。
