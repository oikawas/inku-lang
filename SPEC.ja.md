# inku — DDL (Drawing Description Language) — SPEC

**現行版の正本**: `web/APP_VERSION`（§2.1）

この文書は inku / DDL 仕様の日本語正本である。英語公開版は
[`SPEC.md`](SPEC.md) として、この文書の意図に基づき再構成・翻訳する。

**日本語版と英語版は節ごとに対応させる。**
仕様変更は本書を先に更新し、同じ内容を `SPEC.md` へ反映する。

## このドキュメントの位置づけ

**inku** は、DDL（Drawing Description Language）のリファレンス実装プロジェクトである。DDLは言語仕様、inkuはその実装全般の呼称である。

本書は**設計指針、言語設計、現行の主要契約**を記録する。通常の開発では短い入口である [`PROJECT_CONTEXT.ja.md`](PROJECT_CONTEXT.ja.md) を先に読み、必要な節だけ本書で確認する。時系列の実装・設計記録は [`CHANGELOG.ja.md`](CHANGELOG.ja.md) に分離されている。

### プロジェクト名「inku」について

- **ink** の日本語読み「インク」から
- 記述の物質そのものを名前とする——DDLが「記述は作品」というコンセプトであることと構造的に示している
- 墨（sumi）との連想：書道・墨絵の世界観、筆致に現れる「墨の濃淡」と呼応
- `-lang` サフィックスで言語プロジェクトとして位置づける（rust-lang, go-lang 等と並ぶ）

### エコシステム命名規約

派生プロジェクト・コンポーネントは `inku-` プレフィックスまたはプラットフォーム識別子で統一する：

- `inku-core` — Rust で実装された共有コア（`core/crates/` 配下のクレート群）。Server、Web 向けツール、Apple（macOS / iPadOS / iOS）、Android が Renderer・Typed Compiler・生成状態遷移を共有する
- `inku-saijiki` — 語彙辞書、最小限かつ必要十分を目指す
- `inku-plugin` — 描画拡張 plugin、語彙自体は拡張されない、一種のマクロセット
- `inku-server` — FastAPI ベースのサーバー実装（`server/`）
- `inku-web` — コンテナベースの Web UI 実装（`web/`）
- Apple クライアント（`apple/`、`app.inku.macos` / `app.inku.ios`） — SwiftUI による macOS / iPadOS / iOS 実装（サーバー不要、UniFFI で共有コアを使用）
- `inku-android` — Android 実装（`android/`）、シングルユーザー専用、カメラ機能が付属
- `inku-cli` — コマンドラインツール（`cli/`）

---

## 1. コアコンセプト

### 1.1 「視覚的な短歌を書く言語」

DDLは単にグラフィックを記述する言語ではなく、**視覚的な短歌を書く言語**として位置づける。

`inku` はその参照実装であり、通常の意味での描画プログラムではない。**書かれた短い記述こそが持続する作品であり、typed document が共有の意味を保ち、そこから得た Score を SVG として一度演奏する**。同じ Score は同じ演奏契約を各hostが共有し、揺らぎは記述や意味を変えず演奏時にだけ現れる。

三つの規制の柱：

| アイディアの基 | inku が参考にしたこと |
|---|---|
| **Sol LeWitt の指示書** | 記述そのものが作品であるという思想。記述とドローイングの役割分離|
| **盆栽** | 無制限の語彙/スペックは、描き手を制約する。限られた選択肢が、よりよい創造を生む |
| **短歌** | ターゲットにした文章、意味を多く含みかつ依拠する伝統があるもの |

### 1.2 設計の根本姿勢

- **主張しない、提示する** — 作者の感情や解釈を、直接的に作品に侵入させない（運び手であることは否定しない）
- **短い記述こそが本質** — 長い記述は主張に傾く。短さが本質の提示を可能にする
- **型が自我を削ぐ** — 定型・制約があるからこそ、本質が浮かび上がる

### 1.3 起源

- 2026年4月2日、東京都現代美術館「ソル・ルウィット オープン・ストラクチャー」展
- 作者が文章で体験してきた「精神のフォグが削ぎ落とされ、元からそこにあったものが見えてくる」体験を、絵画という別媒体で再現すること

---

## 2. 設計原則

1. **記述は人間が読める** — 自然言語と記述言語の中間に位置する
2. **揺らぎは仕様である** — LLMのアーキテクチャ的揺らぎをバグとして排除しない。揺らぎはミクロ（線の震え・滲み）とマクロ（構図・配置）の二つのスケールを持ち、どちらも演奏（Renderer）で実現される（Section 13.8 / 14.4）
3. **感情語彙を排除する** — 「美しく」ではなく、数値と物理素材の語彙で記述
4. **固定した大きさを持たない** — 大きさ、位置は基準辺に対する相対位置で示される。Pixelの絶対値は持たない。サイズはスケール可能で、壁にも画面にも適用可能。**縦横比も固定しない** — 画面の縦横比は作品世界を規定する制約である。DDL は、書いたときの比を「画面比W:H。」で宣言する（DDL 26、2026-10-23 作者。それまでの「比は DDL に書かない」決まりは廃止した）。宣言は、その比で組んだという記録であって、紙を縛らない。同じ DDL を別の比の紙にも描け、そのときは、はめ込むか、紙に合わせて描くかを選べる（§19）
5. **出力は静止画** — 動かさない。見る人が動く。**⚠ 「面がどう在るか」は静止画の状態であって時間の経過ではない**（2026-08-12 作者裁定）。塗り・質感を語彙に持つときは**状態の名詞**で持つ（動詞の「塗る」ではなく名詞の「塗り」）。**動詞で持つと本原則と §3.1 の「配置する動作を中心とする」の両方に衝突する** —— `描く` が v1.92 で剪定されたのと同じ理由による。**ただし、痕の作り方を言う語（歳時記の「さばき」）は、筆の運び（速さなど、描く過程の時間）を言ってよい**（2026-09-29 作者裁定）。運びは痕の状態として静止画に残り、出力は静止画のままである。おもての語は引き続き状態の名詞で持つ
6. **文章を正規化されたDDLへ変換し、Typed Compilerで検証する設計を採る** — 入力は自由にすることが可能だが、DDLには明確な形式とルールがある。完全な自由形式はユーザーを圧倒する。適度な構造が創造を助ける。通常Server／Webは共有Typed Compilerへ接続し、現在の生成経路は §12 に記す
7. **エンジンは後戻りしない** — 版木を彫り進めるように、描画エンジンは一方向にしか進まない。過去の版をシステムとして保持せず、選び直せるようにもしない。**残るのは刷り上がった作品（保存済み SVG）であって、彫る前の版木ではない**（§2.1）

### 2.1 演奏の版・同一性・保存

製図ペンを使う Score 0.27.0 を知らない旧いアプリは、その道具の命令を省略することがある。旧環境に渡すときは警告を確認する。

`/api/info` の `score_version` は、共有 core が読み書きできる最も新しい Score の版である。

**今の core より新しい版の Score は、断らず描いて警告する**（2026-12-19、作者「アプリのバージョンが古いと『描けない』というのは不親切」）。`score.version` が `MAJOR.MINOR.PATCH` の数で `score_version` より大きい Score（新しい版の inku が書いた物）と、`ScoreEdition` のどれにも当たらない版の文字列（`0.9.5`・`x`・空）の Score は、描画で断らず、描いたうえで `metadata.render_warnings` に警告を足す。`newer_score_version`（新しい版。アプリを更新すると正しく描ける）、`unsupported_score_version`（それ以外の知らない版）、`score_version_mismatch`（記された版より新しい欄を使う Score。版の無い保存 Score は 0.1.0 と読むので主にこれになる）の 3 種で、`name` に版の文字列（32 字まで）を持つ。`ignored_fields` は core が読み捨てた知らない欄の名（Score の欄、命令の欄は `instructions.<名>`。値が空・null の物と、host が Score の横に置く `render_seed`・`render_wild`・`wild` は数えない）、`reason` は `score_version_mismatch` では版の門の理由、`newer_score_version` では省いた命令の最初の読めなかった理由である。資源の方針を保存した Score で、版がどの edition にも当たらない物や、使う欄より古い版の物は、その方針のもとで、欄を受け入れる最も早い edition（0.10.0 以降）として演奏し、止めずに描く。警告は絵・`render_hash`・engine の版を変えない。`newer_score_version` と `unsupported_score_version` は host が絵の近くに閉じない 1 行の注記として出す（一覧は `fixtures/render-notice-kinds.json`。`score_version_mismatch` は診断の一覧だけに出す）。
- **新しい版は、その core が知る最新の版（`ScoreEdition::LATEST`）の決まりで描く**。知らない版の文字列で新しくない物は、どの版の欄も有効にしない（最古の側）。
- **保存した Score の描画（`render_saved*`）は、新しい版の Score が知らない値（新しい画材・形など）を含む時、その値を含む命令だけを描かず、残りを描く**。省いた命令は同じ場所に置いた印の命令に替わり（グループ・アンカー・関係が指す番号は変わらない）、描画から外す。`omitted_instructions` に省いた命令の番号、`reason` に理由が入る。今の版以下の Score（新しくない版）の知らない値と、命令の外にある知らない値は、従来どおり `invalid_saved_performance` で断る。
- **`render_saved_layers`（2026-12-24）は、保存した Score の絵を、名指した命令（`held`）の所で 3 枚の SVG に分ける。** `below` は背景・地と、`held` のうち最初に塗る物より先に塗る物、`held` は名指した物だけ、`above` はその後に塗る物・版の調子・`layer_20_presence` を描く。分ける順は塗る順（彫りは最後）で、背景があるのは `below` だけ。順に重ねると 1 枚の絵になる。描く物の無い 1 枚は `null`。入力は `{"render": <render_saved_svg_limited の入力>, "held": [命令の番号]}`、成功の応答は `inku.saved-layers.v1`、断りは `render_saved_svg_limited` と同じで、SVG の上限は 1 枚ごとに掛かる。
- 版の無い保存 Score は 0.1.0 と読む（`canvas: null`・`hair`・`thickness`・`contact`・`absorbency` を読む互換の書き換えも同じ読み手 `read_saved_score_value` が行う）。`read_saved_score_json`（onpu・実験が使う）は従来どおり、知らない版・新しい版・版の門に落ちる Score を断る。

決定的な層だけが版を持つ。指示書を書く送信と補完の送信（LLM の層）は同じ入力でも揺らぐため、版ではなく実際に送信した prompt の digest を来歴として記録する（§12.7.1の実行の記録。作品の`stage1_prompt_digest`・`stage1_prompt_base_digest`・`stage2_prompt_digest`は2026-09-14より前の作品だけが持つ読み取り専用の値で、新しい作品には書かない）。`render_engine_version` は同じ Score と seed の演奏結果が変わるとき、または演奏できる語彙が増えるときに上げる。語や道具の改名だけでは上げず、参照記録の更新もそれだけでは要求しない。`ddl_engine_version` は決定的変換の出力が変わるときに加え、`Instruction` のフィールド宣言順が変わるときにも上げる。宣言順を変えるときは移すfieldだけでなく席を譲るfieldも測る。`ddl_version` は文法または語彙が追加・変更・廃止されるとき、Score の `version` はschema構造が変わるときに上げる。`ddl_version` と `ddl_engine_version` は1から数える。`onpu_engine_version`（音譜を作り鳴らす音の engine の版。音譜の JSON の `engine_version`、`/api/info` の `onpu_engine_version`）は、描画・DDL の engine と同じく、同じ入力の音譜か音が変わるとき、または鳴らせる語彙が増えるときに上げる。音譜の開発中は 0 としていたが、music-core の全ての段が済んだため、2026-12-12 に 1 とした。その後はこの決まりで上げる。合成器と client は、自分の版と違う音譜を鳴らさない。`MODEL_CONFIG_VERSION` は計測値・推奨度・選択可否が変わるときに上げ、同じidの保存済みcatalogへ組み込みmetadataを反映する。`APP_VERSION` は `web/APP_VERSION` を唯一の正本とし、UI、`/api/info` の `version`、CLIが同じ値を読む。`server/pyproject.toml` の配布版はrelease tag時だけ更新する。`web/BUILD_NUMBER` はUI変更でも進む共有連番で、同一性には含めない。現在の値は実装と保存済み作品が正本である。新しい版の値、理由、結果は[変更履歴](CHANGELOG.ja.md)だけへ記録する。[描画エンジンの版史](docs/spec/render-engine-history.ja.md)は既存の版記録を保存するhistorical recordであり、新しい版の要約節も加える。

版と同一性 ID は別の名前空間である。作品エディション ID は `rh3` で、`score`、`render_seed`、`render_wild`、render engine の ID / 版、`render_color_catalog_id` から決まる。`render_build_number` と Score側の `vary_seed` は同一性に含めない。保存済み `rh2` はlegacyとして保持し、再計算も `rh3` との比較もしない。

保存済みの参照コーパスは、凍結した版の比較記録として保持する。凍結済み版の出力は更新せず、既存のcase IDも保持する。全体の移行実装が完了した明示的なcheckpointでは、一度だけ全件を更新し、前版との差をmanifestに記録する。途中のengine版上げ、DDL版上げ、または改名だけでは、参照コーパスの全件更新・現行版directoryの作成・generatorや手動比較の実行を義務にしない。変更のリスクに応じて局所的な確認を選ぶ。描画の保存記録はSVG、DDLの保存記録はDDLテキストまたはJSONの形式を維持する。

SVGの共有数値formatterに渡す有限数値は、共有 core が定める master grid に従い、小数点以下最大6桁へ丸め、末尾の0と不要な小数点を除く（§19）。固定幅6桁は保証しない。0に丸まる負の数は`-0`でなく`0`と書く。この書式をformatterを通らないSVG内のすべての数字へ一般化しない。過去engineを選択して再演奏する機構は持たず、再演奏は常に最新engineで行う。過去の版を再現する作品は保存済みSVGを返す。版史の経緯と測定値は同文書のhistorical recordとして保持する。

記録されたengine版は来歴であり、再描画の入力にはしない。現在の版と異なる場合はUIで知らせる。DDLの再解釈も常に最新の処理を使い、新しいエディションを作る。保存済みSVG・Score・seed・エディションIDはそのまま保持する。

Webの保存済みScoreとseedの比較は「再演」と表示し、画面いっぱいのダイアログで保存済みSVGと現行engineの描き直しを並べる。狭い画面では上下に並べる。「描き直しを子として保存」は「閉じる」の左側に置き、元作品のScore・色・seed・wild・紙・描画上限を引き継いだ現行engineの結果を、元作品の系譜の子（`replay`）として通常履歴へ保存する。比較と保存は共通のServer処理で、DBの保存済みScoreと条件を使う。browserによるJSON数値表記の変化を再演へ持ち込まない。`/api/render-score` の明示 `replay_saved_work=true` は `work_id` を必須とし、送信側のScoreや描画条件を使わず保存元を再演する。通常の描画要求は従来どおり明示条件を使う。世代の実行回数は増やさない。保存時は読取可能な元作品と親nodeを検証し、プレビューのrh3とSVG SHA256が一致しなければ保存せず409を返す。保存中の重複操作を防ぎ、同じ保存の再試行は同じidempotency keyを使う。管理済み作品は所有者自身の保存済みauthority・policyリンクを子へ引き継ぐ。他者所有の管理済み作品でそのリンクを引き継げない場合は、子を作る前に409を返す。元作品は変更しない。

Server は推敲可能な作品パックの取り込みで保存済み authority を記録し、取り込んだ作品の描き直しも子として保存できる。推敲の子は、保存ごとの入力と印（筆致制限、写生の入力文、成果物の保存、描画数を数えるかなど）を親から引き継がず、子の要求か API の既定で決める。

PNGは正本SVGを写す派生出力であり、縮小してもSVGの材質・地のfilterを黙って落としてはならない。`feTurbulence` / `feDisplacementMap` / `feGaussianBlur`を省略する`cairosvg`は使わず、必要なラスタライザが無い場合は劣化したPNGへのfallbackではなく停止する。ServerとCLIは`shared/src/inku_analysis/rasterizer.py`を通して共有coreのPython wheelの`inku_render.svg_to_png`（coreが同梱するresvg、Androidと同じ）を使い、`inku_render.raster_identity_json()`をPNGの描き手として記録する。Androidは §12.14 の共有native raster APIを使う。`svg_to_png`は、64 MiBを超えるSVGと、出力が600,000,000画素を超える寸法を、描く前に断る（2026-11-06。それまではそのまま描こうとし、巨大な寸法ではメモリを使い切りえた。上限はServerの書き出しの上限に合わせ、今受けている書き出しは断らない）。描き手に渡すフォントの表は、フォントのファイルのパス・大きさ・更新時刻が同じ間、process の中で使い回す（2026-11-06。それまでは1枚ごとにフォントを読み直した）。PNGのbytesは変わらない。

---

## 3. コアとエクステンションの分離

### 3.1 コアに入れるもの

語彙辞書は俳句の季語辞典にならって**歳時記**と呼ぶ。inku において歳時記は常時開いておくものではなく、必要なときに参照するものとする。

コア語彙は歳時記の 13 カテゴリと、あいだ（関係）で構成される。語の正は `core/crates/inku-ddl/assets/saijiki-v5.json`。Server と各 host の表示も揃える。機械生成 reference §1 が現行値を公開する。

| カテゴリ | 語彙（概観） |
|---|---|
| **かたち** | 円、楕円、三角、四角、線、弧、自由線、点、雲形、多角形、半円、三日月 |
| **てざわり** | 銀筆、鉛筆、ペン、チョーク、オイルパステル、ガッシュ、水彩、油彩、ペインティングナイフ、エッチング、デジタル、製図ペン |
| **つらなり** | 実線、破線、点線 |
| **おもて** | 空、塗り、刷き、刷毛目、粒、点描、平行線、交差線、メゾチント |
| **さばき** | 濃い、程よい、薄い、にじみ |
| **きめ** | 細かい、粗い、密な、疎な、下塗り |
| **ふとさ** | ごく細い、細い、太い、ごく太い |
| **じ** | 紙、和紙、薄墨地、木炭地、カンバス、画用紙、メゾチント |
| **いろ** | 白、黒、青、赤、緑、灰、黄、橙、紫 |
| **ゆらぎ** | 小さく、大きく、ゆるやかに、小刻みに、揺れる、波打つ |
| **うごき** | 置く、並べる、引く、散らす、埋める、敷き詰める |
| **じゅん** | 交互に、順に |
| **こうてい** | 削り跡、塗り残し、重ね描き |
| **あいだ** | 鏡写し |

歳時記 v5（83語、DDL 42、DDL engine 90、Render 121）では、位置を数値または引用付きの位置句で、寸法・個数・回転を数字で書く。線と列の向きは二点で示す。「どう置くか」に残る関係は鏡写しである。保存した楽譜では関係の音を保つ。新しく描く作品では、鏡写しと物の定義内の関係を除き、本文の関係に由来する音は鳴らない。

三日月の弧に限り、幅一つで寸法を指定できる（「幅0.36の三日月の弧」）。高さは幅を三日月の基準の縦横比で割って求める。

DDL engine 90 から、交互・順の文では、定義に結び付いた語も一つの形として数える。例えば「｛葦｝と赤い円」の赤は円の色で、交互に使う色の列にはならない。「円と｛葦｝の組」のように「と」の直後に語を書ける。並び全体の個数は情景の語の引数に渡さず、語に直接付けた数だけを渡す。

複数の形を組にしたり、交互に並べたり、順に繰り返したりするときは、文頭に書いた位置の句か、数値の範囲・一点・二点の一つが組全体に掛かる（一点と二点は DDL 42）。読み方は一つの形を並べる文と同じで、二点には端から端まで等間隔に並び、一点には「並べる」がその点を中心に横一列、「置く」が同じ所に重なる。二点は「並べる」文だけに使え、「置く」「散らす」「敷き詰める」文は理由を付けて描かない。寸法はそれぞれの形の前に書く。例えば、`「右端」（横0.9〜1、縦0〜1）に、直径0.02の黒い点と直径0.1の白い円を交互に10個並べる。`

ペン・実線・空・黒は legacy Score / coerce と比較するための historical baseline であり、typed meaningへ挿入する既定値ではない。Visible DDL に該当 field が無ければ typed meaning は `unspecified` のままで、parser / semantic association は補わない。Lock検証済みviewからactual Scoreへ解決する共通経路では、対応する単独図形・反復配置・組・Macro Emitに対し、touchをpen、continuityをsolid、閉じた形と点の面省略を塗り、線・通常弧・自由線の面省略を非塗りとして解決する。個数省略は置く・引くが1、単独の並べる・散らす・敷き詰めるが8で、組・充填は後述の専用規則へ従う。位置省略は置く・引くで中央領域を中心の周りへ2/3に縮めた範囲、分布配置で画面全体とし、明示した数値位置・名前付き領域・数値範囲・二点間の指定を優先する。色の省略は実際のwork paletteで解決したbackgroundとblack / whiteのOKLCH L差を比較し、大きい側（同差はblack）を選ぶ。背景を覆う地（木炭地・メゾチント）のときは、backgroundの代わりに、地がbackgroundの上に見せる色（地の本体をbackgroundに重ねた色）のOKLab Lと比べる（DDL engine 61）。明示値は項目ごとに優先し、この解決をsource meaningへ書き戻さない。旧Stop / OmitAndContinue入力は互換で受けるが、recoverableなfieldまたは実行単位の不成立は共通の局所回復としてtyped診断つきで省略し、残る描画を続ける。この規則は Renderer 内部の物理 fallbackや既存作品のread compatibilityを遡及変更しない。

じゅんは色・画材などの同一属性、図形、組の有限列を指定する。「赤と灰を交互にして、円を五つ並べる。」は赤・灰・赤・灰・赤、「赤い円・青い線・灰の弧の順に繰り返して、八つ並べる。」は円・線・弧・円・線・弧・円・線となる。交互には2項、順には空でない有限列を使い、同じ項の重複も記述順に保つ。順の色の列は、繰り返さずに並べた痕・敷き詰めた痕を一度だけ移すこともできる（「黄・橙・赤の順に段々に移して、」、DDL 23、§18）。並べる・散らす・敷き詰める・埋めるへ接続し、明示個数は列長にかかわらず配置単位の総数とする。順序語のない複数の指定から循環を推測しない。不成立な列は局所診断とし、独立した他の描画を続ける。

組は括弧内の命令でなく「赤い円と青い線の組」のような名詞句で表す。「赤い円と青い線の組を、灰の弧と交互に5つ並べる。」は、円と線の組、弧、組、弧、組という5単位で、実際の図形は円3個・線3本・弧2本となる。組の中の図形数を外側の個数へ掛けず、資源需要には内部の図形を含める。組・Macroのbodyと内部の指定を保持し、資源上限超過は外側の配置だけを個体生成前に省略して後続を続ける。「組」は文法であり、歳時記のカテゴリ・チップは増やさない。

日本語では「1つ〜9つ」、十個を表す「10／十／とお」、および「1個・2個・10個・11個」などを使える。「10つ・11つ」は個数表現として採用しない。名詞の前の修飾語は、個数句「N＋助数詞＋の」の前にも後ろにも置ける。「太い四本の赤い線」「赤い太い四本の線」「四本の太い赤い線」は同じ意味で、「細い三本の黒い線を引く」も「三本の細い黒い線を引く」と同じく線3本を引く（DDL 13）。英語もgroup ofで組を記述し、`Line up five, alternating a group of a red circle and a blue line with a gray arc.` は同じ5単位となる。

色と道具は、名詞の前の「の」の句のほかに、「で」の句でも書ける（DDL 30）。「で」の句は「で」の直前に続く色・道具の語とその間の「の」だけでできた句で（「チョークで」「赤で」「黒いペンで」「灰色のガッシュで」）、図形の句の前（「チョークで緑の線を100本引く。」）にも、「を」と動作の語の間（「緑の線を100本チョークで引く。」「円を赤で中心に置く。」）にも置ける。英語は`with`・`in`の句で、冠詞を置いてよく、続けて色・道具・色と道具（`red chalk`）を書く。図形の後ろ（`draw 100 green lines with chalk.`・`draw a line in red chalk.`・`place a circle in red at the center.`）にも、文の頭の「,」の前（`With chalk, draw a green line.`）にも置ける。`with`は道具を含むときだけ読み（`with red`は読まない）、`in`は色だけ・道具だけ・色と道具のどれでもよい。句は同じ節（改行で分けた行を含む）に図形がちょうど一つのときだけその図形に結び、名詞の前に書いた同じ文と同じScoreになる。図形の句にも同じ種類の値があれば、名詞の前に二度書いたときと同じ`conflicting_colors`・`conflicting_touches`になる。次は今までどおり結ばない：一つの節に図形が二つ以上、組、プラグインの呼び出し、埋める（「で」は模様の句の区切り）、背景の文（「背景を青で埋める。」・`fill the background with blue.`）、図形の無い文（「チョークで。」）、並べた色・道具（「赤と青で」・`in red, blue, green`）、関係節（「ペンで書いた四角」）、面・質感の「で」。推奨の書き方と、型を埋める工程・言葉で描く・補完の指示文は名詞の前の句のまま変えない。

色列は共有Scoreの既存 `Arrangement.color_cycle` を維持する。その他の列は完全なmember templateを既存の配置／fillへ保持し、Score 0.14の`cycle_members.occurrence_count`から順番に選ぶ。各配置の先頭から列を始め、旧作品の必要最小Score版、既存の資源上限、個数省略の規則を保つ。`繰り返して`も組の表記も通常文法であり、別の歳時記語は増やさない。

キャンバス形式は語彙でもpluginでもなく、shared core の `inku.canvas-format-registry.v1` が所有する resolved host option である。11形式は `square` / `golden` / `a4` / `b4` / `pillar` / `oban` / `wide` / `byobu` / `vertical` / `sd_monitor` / `hd_monitor` とし、形式の ID は visible DDL やmacro定義へ書かない。形式は描く紙であり、DDL が書くのは、その DDL を組んだ比の宣言「画面比W:H。」である（§19、DDL 26）。

歳時記 v5（DDL 42、DDL engine 90）の受理行列は `inku.work-plan-capabilities.v5` で、型で描くの詰まり方は `density` 欄に入る。Score は、命令が要る機能に応じた最も低い版を使う（三点以上の道は 0.26.0、`process` は 0.25.0、v3 の道具は 0.24.0。ほかの機能の版は §18 の各機能の「Score x.y.z」に従う）。どの機能も要らなければ、本番の資源つきの道では 0.10.0 になる（view から直に下ろす平らな道 `lower_verified_stage15_score`、試験だけが呼ぶ道は 0.9.0）。こうていは render engine 106 が描く（§13.5「相の筆」）。Macro の意味の参照の類の名は v3 の `ratio`・`variation`・`underlayer` を保ち、作者と読み手に見える類だけを移す。

こうてい（鍵 `kotei`、英語の名 `processes`、束 `with`。DDL 32・DDL engine 80）は、削り跡 / scraped・塗り残し / reserved・重ね描き / restated の 3 語を持つ。歳時記には出すが、読み手と下絵には渡さない（`prompt: false`・`display: true`）。3 語は楽譜の `process` 欄（`scraped`・`reserved`・`restated`。上の `Instruction.process` の項）に落ちる。受理の決まり：塗り残しは閉じた形・点・三日月の弧に付き、線・弧・自由線には付かない（診断 `unsupported_process`、語だけを外す）。3 語とも、物の型の箱とマクロには付かない（呼び出しの側の語は結びつかない語として外れる）。1 つの文に 2 語以上があれば、全てを `conflicting_surface_processes` で外す。塗り残しの文は、色・画材の語が無くても完結する。あれば楽譜に書いて残す。塗り残しが閉じた弧の対に当たるかは compile では見分けられない（描き手が実行時に作る）ので、描く段に委ね、描き手はその対を語の無い時と同じに描く（`process_dropped_on_arc_pair`）。

線・弧・自由線に書いた点描・平行線・交差線・メゾチントは、診断を出してその語を外す。Score に残さず、型で描くの受理行列からも外す。線・自由線の「塗り」、デジタルの線・輪郭のさばき・面の語・線の種類、点に書いた揺れの語も、診断を出してその語だけを外す。点は描く。弧と閉じた形に書いた破線・点線は全ての道具で `unsupported_continuity_without_line` を出してその語だけを外し、線・自由線は今のまま。

日本語の「点線・破線・実線」を描く物の名として書いた文は、その種類の線として読む（DDL 42）。その文に形の語（かたち）が無く、語の直後が「を・が・は・も・と」・数字・文の終わりのどれかの時だけで、「点線を引く。」は「点線の線を引く。」と同じ楽譜になる。色・太さ・道具・個数・位置もその線に掛かる。形の語のある文と、「点線で」「点線の上に」のような書き方の読みは変わらない。字句は「点線」の一語のままで、文を組む段で「線」を形として補う。

**コアの性質**：
- 物理素材の語彙のみ（感情語ゼロ）
- 「描く動作」ではなく「配置する動作」を中心とする（盆栽で枝を「置く」感覚）。ただし、痕の作り方を言う語（さばき）は筆の運びを言ってよい（§2の5、2026-09-29 作者裁定）。うごきの語は配置の動詞のままである
- Actionの語彙設計が特に重要：置く・並べる・埋める——これは提示の動詞
- **ゆらぎカテゴリは痕の不均一さを言う語彙**：「小さく揺れる」「ゆるやかに波打つ」「にじみ」は許容し、「美しく揺れる」「激しく揺れる」は排除する（詳細は Section 13）。小さく／大きくは揺れの振れ幅を、ゆるやかに／小刻みには波の間隔（波の数）を言う。英語の振れ幅は副詞だけで書き（`narrowly` / `broadly`）、大小の`large`とは別の語である（歳時記 v2、DDL 16）。振れ幅の語は、何が揺れるかを言う語（揺れる・波打つ）とともに書く。揺れの語を伴わない小さく・大きくは揺れを作らず、診断（`fluctuation_amplitude_without_quality`）を出してその語だけを外す（DDL engine 68。それまでは既定の不規則な揺れとして黙って読み、「細かく点描の円」の円が揺れた）。ゆるやかに・小刻みにの読みは変えない
- **あいだカテゴリは観察可能な関係のみ**：歳時記 v5 に残る関係は鏡写しで、外部から観察できる関係だけを置く（沿う・触れるなどの位置関係は、v5 では数の範囲と二点で書く）。「寄り添う」「呼応する」のような意図・擬人の語は排除（詳細は Section 14）。語彙（名詞）ではなく述語（統語）の追加であり、プラグイン原則1と矛盾しない
- **おもてカテゴリは面や痕の技法を言う状態の名詞**：動作の「塗る」ではなく「塗り」を使う。語は面の質（空・塗り・刷き・刷毛目・粒・点描・平行線・交差線・メゾチント）だけを言い、濃さはさばきが言う。紙目は支持体（じカテゴリ）が引き取る。`粒`と`刷き`は線・弧にも残し、痕の在り方として読む。粒は支持体の歯を上げ、刷きは紙の性質を変えず、幅3.0倍の帯を作る（太い・ごく太いの線・弧の帯は、既定の幅の3.0倍に、太さの語が丸筆に足す幅だけを足す。保存済みの薄墨も同じ。render engine 92）。刷きは自らの淡さを持たない（線の帯は道具の不透明度の0.8倍、閉じた面の掃きは0.5。作者が比較シートで選んだ、2026-09-29。閉じた面では、1つの向きの掃きの帯を溶け合った1枚の膜にし、その膜を0.5の1.2倍にする。render engine 90）。淡さはさばきの「薄い」が持つ。刷毛目（DDL 25、2026-10-22 作者決定）は閉じた形の面だけに付く質感で、刷きと同じ帯を一本ずつ0.5の半透明のまま重ね、重なった所が段々に濃くなる筋を見せる（render engine 89 までの閉じた面の刷きの描き方を、輪郭の内で描く。render engine 91）。刷きの膜と刷毛目の筋は、面の見え方で書き分ける。刷毛目を持つ作品だけがScore 0.22.0（`surface.texture="brushmarks"`）になる。線・弧・自由線に書いた刷毛目は、診断（`unsupported_surface_brushmarks`）を出してその語だけを外し、線はその語の無いときと同じに描く。点は、ほかの面の語と同じく刷毛目も受けない。保存済みScoreの`wash`（v1の薄墨）は、幅3.0倍・不透明度0.35倍の淡い帯のまま描く。移行で薄墨は薄い刷きになり、少し濃く描かれる（線0.44・面0.275に対し、薄墨は0.35・0.22）。点描・平行線・交差線・メゾチントを線・通常弧・自由線に書くと `unsupported_surface_without_face` を出し、その語だけを外す。直前の閉じた図形へ移す処理はない。閉じた図形に明示した刷き・刷毛目・粒・点描・平行線・交差線・メゾチントは、それ自体がその面の演奏であり、下に平塗りを重ねない（DDL engine 46）。平塗りは「塗り」を明示した場合と、面を省略した閉じた図形の既定だけに使う。ただし、きめの「下塗り」を添えた質感は、その下に画材の塗りを敷く（DDL 24）。現行のにじみはさばきの独立した語であり、おもての質には含めない。背景を埋める指示は面の指定ではなく、documentの`background`へ届く。

現行の `点描` はおもての `stipple`、`にじみ` はさばきの `bleeding` である。にじみは `ink_spread:"bleed"` として Wave / Perlin と独立に併用でき、単独では Perlin を加えず、強度語を増やさない通常の広がりを作る。v1 が入力として読んだ旧い語（点描の意味の`点`、`滲む` / `blurring`、`震える` / `trembling` / `trembles`、`中央` / `middle`）は、歳時記 v2 の移行で今の語へ書き換え、v2 は読まない（§3.3）。形の`点`は形の点だけを言う。保存済みScoreの`surface.texture="bleed"`と`variation.quality="pink"`は旧描画の意味を保持する。編集または再生成は新しいvariationへ進む。
- **さばきカテゴリは墨や絵具の置き方を言う語**（歳時記 v2、2026-09-29）：濃い・程よい・薄い・にじみの4語で、面の質とは別の次元として、濃淡は道具ごとに付けられるがデジタルの線・輪郭には付けない。道具ごとの相対指定であり、絶対の濃さではない。程よい（2026-09-30 作者裁定）は道具の本来の濃さで置く語で、さばきの語の無い痕と同じに描く（Score の `normal`）。下絵（型を埋める工程）は、さばきを層ごとに必ず選ぶ（応答の型の必須の欄、2026-09-30）。任意の欄のままでは読み手が層の半分ほどでさばきを書かず、記述が言った淡さが落ちたためである。筆の運び（速さなど）を言う語は、このカテゴリに加えてよい（§2の5）。
- **きめカテゴリ**：細かい・粗いは質感の単位の大きさ、密な・疎なは詰まり方、下塗りはその下に画材の塗りを敷く。3つの欄から各1語を選べる。同じ欄の2語は診断して外す。6つの閉じた形（半円・三日月を除く）の名前付き7質感に付け、ほかは `unsupported_surface_fineness`・`unsupported_surface_underlayer` で語だけを外す。Macro が出す痕には付けない。
- **じカテゴリは支持体の名前のみ**（2026-08-15 新設・render engine 34）：**紙・和紙・薄墨地・木炭地・カンバス・画用紙・メゾチント の 7 語**で、`canvas.ground.material` の値になる。**おもてが閉じた図形の内側を言うのに対し、じはキャンバスそのものを言う** —— 記述では地の名を一文として「和紙。」「薄墨地。」のように書く。見出しを付けた「地: ...」「面: ...」の書き方は受理しない（2026-09-24）。面の質は「刷きの円」のように図形の修飾語として書く。**地は3つの部分でできている（render engine 80）。** 画面全体を塗る矩形（背景の色。薄墨地・木炭地・メゾチントは、その上に墨・木炭・版の色を重ねる）、タイルにしない広い明暗（柔らかい形を画面に1回だけ描く）、`<pattern>` のタイルの細かい肌理である。肌理は、倍数が画面の中で重ならない大きさの複数のタイルに分け（点のタイルは向きも変える）、タイルの端をまたぐ痕は反対の端にも書くので、1枚のタイルの繰り返しが目立たない。痕の濃さは下地の明るさから決め、暗い下地では明るい痕に返る。木炭地は木炭で擦って調子をつけた暗い灰の地、薄墨地は薄い墨を刷いた淡い灰の地、メゾチントは版で背景を覆う黒い地で、同じ背景の上で紙・薄墨地・木炭地・メゾチントの明度が段になる。地の層には変換をかけず、画面を塗る矩形は画面をちょうど覆う。**`<filter>` を 1 つも使わないので、3 つの SVG profile が同じ地を出す。****費用の歯止めは要素数ではなく地の層のバイト数である**（24 KB）。
- **「ランダム」は記述者の入力としては禁止しない**。禁止されるのは Score / 正規化DDL の内部表現に無秩序を残すことであり、記述者が「ランダムに散らす」と書いた場合は指示書を書く送信が「画面全体に点々と」「ばらつく」「散らす」などの観察可能な配置へ解釈する。
- **コアの色語彙は9色**（白・黒・青・赤・緑・灰・黄・橙・紫）であり、記述者が書ける抽象色を表す。色カタログはこの9色の解決先を差し替える共有 core 所有の metadata（`core/crates/inku-pipeline/data/color-catalogs.json`）で、語彙の拡張ではない。**黄・橙・紫は v2.9.11 で加わった** — カタログの `palette` には黄が12色あるのに実描画は0.6%で、**出口となる語が存在しなかった**（公称13.6%との差はそこから生まれていた）。3語は他の抽象色と同格であり、`color_hint` は依然として抽象色に収まらないニュアンスの置き場である。 **v2.9.12（render engine 17）から、9色は作品ごとに1回だけカタログの `palette` から決定的に割り当てられる** — 材料は `(render_seed, catalog_id, 抽象色)` の3つだけで、有彩6語は OKLCh の色相帯（CIELAB は青と紫を分離できない）、無彩3役は `map` 値と同じhexを予約してから明度の近い順に取る。背景も同じ割当を通り、`color_hint` は帯を指す語彙表としてだけ働く（ASCII は単語境界で照合する）。 **v2.9.14（render engine 18）から、13のカタログ（`default` と名前付き12本）はそれぞれ9キーの `map` を持ち、その9キーはすべてそのカタログ自身の `palette` から選ばれる** — palette は無彩ちょうど3・有彩ちょうど7で6帯すべてを埋めるので、記述が求めた帯は最近傍の色ではなくその帯から答えられる。**1帯だけは意図して空にしてある** — `sea_stone` は紫帯の色を持たず、`blue` の `Deep Sea` とは別の暗青系 `Night Sea` を `purple` の代役に充てる。 **記述が色を言い切る時は、割り当てを seed に任せない（2026-12-26）** — 同じ帯に絵具が 2 つ以上ある色（13 カタログに 1 つずつ）について、共有 core（`description_paints.rs`）が記述の語を読み、カタログごとに手で決めた絵具を選ぶ。読む語は「真っ赤・真っ青・真っ黄・真緑・真っ紫」とその仮名の形、「朱」、英語の `pure red` などの `pure`＋色、`true`＋色（`true blue` は慣用句なので除く）、`fire-engine red`、`vermilion` だけで、ただの「赤」や `bright red` は今までどおり seed が選ぶ。打ち消し（「真っ赤ではない」、`not pure red`）と、色でない使い方（「真っ赤な嘘」「真っ青な顔」「朱鷺」「朱に交われば」、`true-blue`）は読まない。結果は `render_color_map` の `recolor:<ほかの絵具>` の項目に書く。色の表は作品に 1 つなので、「真っ赤」とただの「赤」が両方ある記述では、どちらの赤も決めた絵具になる。「真っ赤」と「朱」が両方ある時は「真っ赤」に従う（朱は赤の一つなので、赤で描いても外れないが、「真っ赤」を朱で描くと外れる）。`sea_stone` の `Night Sea` は紫の代役でもあるので動かさず、`Pale Sea` だけを替える。描画器、描画の版、Score は変わらない。作品の DDL を同じカタログのまま描く子（指示書の編集、配置を変える）は、親の表の `recolor:` の項目をそのまま引き継ぐので、記述の語で決まった絵具も、「配色を変える」で替えた色も残る。カタログを替えた時は引き継がず、新しいカタログの絵具を記述の語で選び直す。**v2.11.11 から、保存済み作品を描き直すときの色の正本は作品自身が持つ記録である** — 描画要求が作品を名指せば（`/api/render-svg` と `/api/render-score` の `work_id`、CLI の `--from-work`）、サーバーはその行の `render_color_map` で描き、カタログの今日の定義を読まない。**したがって改名されたカタログも退役したカタログも描ける**（id の解決を通らないので 422 にならない）。記録を持たない古い作品は現行の定義へ落ち、そこでも 422 を出さない。作品を名指さない要求は従来どおりで、**退役したカタログidは既定へ落ちず何も返さないので、そのidを指定した描画は既定カタログで描かれる**。

**v1.92 で作者裁定により `描く` と `髪` を語彙から削除した。** v2.7.9 で**銀筆**（0.5px、手が引ける最も揺れない線）/ silverpoint と入れ替え。Server の 0.10 未満の保存 Score は一度きりの移行で `hair` を `silverpoint` に整える。移行後に届く `hair` は core が断る。

**色カタログの命名と調整**: 既定の `default`（中立の基準）に加え、名前付き12カタログの id は素材・光・技法に基づく名称を使用する — `ink_season`・`fresco_study`・`open_air_light`・`ink_porcelain`・`cool_material`・`dye_earth`・`vivid_material`・`weathered_heritage`・`sea_stone`・`moss_bark`・`neon_plate`・`lantern_dew`（計13本）。カタログの `map` 値は 9 抽象色の意味を保たねばならず、より強い同一性の色は構造色を置き換えるのではなく `palette` に置く。Build 265 の見直しは `open_air_light`・`dye_earth`・`desert_mineral`（v2.9.14 で退役）を調整対象として残した — 暗い背景・高彩度のアクセント・紙や砂の色調が静かな記述を支配しうるため、記述ごとの例外へ分岐せず中核の明度と彩度で調整する。Build 266 でその 3 つの中核色を明るくした。カタログの `sub` は英語 UI の説明文、`sub_ja` が日本語 UI の説明文である。パレット色名は `name` を英語の正規ラベルとし `name_ja` を持ちうる。日本語 UI は `English（日本語）` の形で表示し、英語 UI は `name` だけを表示する。

直接の指示書から描いた作品を保存する時、`provider_usage` が空の object で、`earlier_sends` が `true` ではなく、かつ親がないか `parent_models_unrecorded` が `true` なら、共有 core は保存行の `stage1_model` と `stage2_model` を `null` にする。`provider_usage` が無い・`null` の場合は送信の有無を断定せず従来どおりにする。任意の `row_input` 欄 `earlier_sends` は保存前の別の実行までに送信があった時に、`parent_models_unrecorded` は親のモデルが両方とも記録なしの時（または保存前の親の実行にも送信と記録のある親がない時）に host が `true` を渡す。どちらも欄が無ければ `false` とみなす。判定は各行の保存時点で行うため、補完前の仮の作品はその時点で送信がなければ記録なしになり、補完後に別に保存する作品には使ったモデルを記録する。先に保存した行は書き換えない。同じ行を補完後に更新する場合は使ったモデルを入れる。取り消した送信は従来どおり数えない。core の判定を通らず LLM も呼ばない描き直しでは、親の二つのモデル記録をそのまま継ぎ、現在の選択で上書きしない。記録なしの親の推敲で LLM を呼ぶ時は、画面で選ばれているモデル（無ければ既定）を使って子に記録する。記述・画像からの作品と保存済み作品はこの規則で変えない。作品を開く時の既定の選択や、作品を描いた直後の選択は変えない。記録のない作品では「モデルを変える」の候補からモデルを除外しない。

**render JSON が記録する描画文脈**: 描画・構成・JSON タブ・保存済み作品 JSON は、実際に使われた `stage1_model` / `stage2_model` に加えて `render_platform`・`render_build_number`・`render_color_profile`・`render_engine_id`・`render_engine_version`・`ddl_version`・`ddl_engine_version`・`render_canvas_aspect`・`render_hash`・`render_hash_short`・`render_color_catalog_id`・`render_color_catalog_name`・`render_color_catalog_sub`・`render_color_map`・`instruction_lang_requested`・`instruction_lang_resolved`・`ui_lang`・`render_seed` を含む。resource-awareなScore 0.10演奏はさらに`resource_execution`へ、Scoreから再計算した需要、予算超過で省略した原子単位と原因、target省略に伴うrelation省略を記録する。hostが渡す色表の値が`#rrggbb`でなければ、描画coreはその値を描画に使わない。名前つきの色はその既定の色で、カタログの項目（`palette:<name>`）などは使わずに描画を続け、描画のmetadataの`render_warnings`に`{"kind": "invalid_color", "name": …}`を残す（値は残さない）。Score の版を描いて警告する3つの種類（`newer_score_version`・`unsupported_score_version`・`score_version_mismatch`。§2.1）も足す。相の筆（§13.5）は、関わる命令の`instruction_index`を持つ7つの種類を足す。`process_scrape_residue_small`・`process_reserve_unused`・`process_reserve_covers`・`process_dropped_on_arc_pair`・`process_reserve_too_complex`と、Compatだけの`process_scrape_kept`・`process_reserve_kept`（`reason`付き）である。Web・Android・macOS/iOSは種類ごとの文言で示す。hostはこれを作品とともに表示し、ログに記録する。Serverはどの描画でもログに記録し、パイプラインの作品では警告があるときだけ診断に残して作品と一緒に保存し、`/api/render-score`の応答にも載せる。Webは作品の診断の一覧に出す。保存したScoreの再演をcoreが断ったときは、Serverはcoreの固定の種類で422を返し（Webはページの言語で理由を書く）、coreの説明をログに記録する。`ddl_version` と `ddl_engine_version` は、その絵を決めた DDL 層の版である。描画応答は必ず両方を積み、保存済み作品では版を記録する前に保存した古い行にだけ欠ける。抽象色と `palette:<name>` は SVG 描画に使った `#RRGGBB` へ展開して記録する。カタログの `map` / `swatches` / `palette` の全体は render JSON へ複製しない — 再演奏と監査に要る具体の記録は `render_color_map` だからである。`score.canvas` は楽譜レベルのキャンバス指示のままで、`render_canvas_aspect` はこの描画作品が実際に使ったキャンバス比を記録する。v2.13.14 から両者は食い違いうる — Score を書いていた旧 Stage 2 は、どの紙のために組むのかを告げられ、そこで宣言した比は「構図が何のために組まれたか」の記録として残り、実際に演奏した紙は `render_canvas_aspect*` が持つ。それ以前に保存した作品は両方に要求比が入っている。描き直しは演奏した紙を作品の行から読むので、古い作品は以前とまったく同じに描き直る。新しいメタデータでは `render_canvas_aspect_id` が明示のキャンバス比識別子、`render_canvas_aspect_ratio` が実際に描画した幅／高さの比を数値で持つ。`render_canvas_aspect` は互換のために残り、古い記録は応答の中でそこから新しい id と比を導いて補える。`render_platform` は描いた端末（`server`・`android`・`apple-macos`・`apple-ios`。作品パックの header の `producer.host` と同じ綴り）、`render_build_number` はその端末のアプリの build 番号で、番号の体系は端末ごとに別なので必ず対で読む（2026-12-07）。Server が描いた応答と Server が保存した作品は `server` で、取り込んだ作品はパックの値のまま。どちらも描いた時の事実で、子は親の値を継がず、同一性（`rh3`）にも入らない。Web は JSON タブの包みの `score` の外に `render_platform` を出し、生成情報・系譜・コンタクトシートの build は端末の名と対で示す。登録簿 v13 より前に Server で保存した作品は、build があれば移行の時に 1 回だけ `server` を埋め、build の無い作品は空のまま。

`背景を<抽象色>で埋める。` は面の指定ではなく、typed documentが所有する`background`を指定する有限構文である。sourceで明示した背景はhost contextより優先してScoreへ届ける。背景を省略した場合と複数背景が衝突した場合はcontext backgroundを使い、後者だけをtyped diagnosticとして残す。背景markerを持つ句で色のheadまたは背景actionが成立しない場合は、そのsource spanと理由を局所diagnosticとして保持し、canonical identityの欠落だけへ置き換えない。語を別の色や背景構文へ補正せず、resource-aware実行はその句だけを省略して独立した描画を続けられる。`埋める`は面または領域を密に満たし、`散らす`は要素を不規則に散布し、`敷き詰める`は図形を規則的・反復的に配置する。これらの意味を互いに読み替えない。typed fill planは全画面、既存named area、またはinlineの単一閉primitiveをtargetとして、同じ領域内の密な不規則配置とclip recipe、targetのsource owner、geometry、count provenanceを保持する。省略countは`ceil(A / d²)`で決め、明示countは保つ。群の混在countは明示分を引いた残りareaを省略種の平均`d²`で割り、ほぼ均等に配って余りをsource順に置き、各省略種を最低1とする。all-explicitは密度計算をしない。Macroは一つのmotifとしてbody、内部count、内側Transformを保ったreference footprintを使い、outer count、seed、material、instruction angle、performed relation移動からは影響を受けない。無面積/open target、numeric motif area、overflowは局所diagnosticで他描画を続ける。resource-aware compilerはこれをScore 0.10のcompact `fill_groups`へ保存し、個体座標を焼き込まず、ownerとnamespace内ordinal、count origin、target geometry、境界、sampling recipeを再演奏する。個数と図形はexactに保ち、procedural filter/patternによる個数近似は採用しない。filterは画材のappearanceだけに使える。Display / Editableはappearanceを適用してから境界clipし、Compatはfilterも`clip-path`も使わずgroup全体をbounded geometryへclipする。clip不能なら元sourceまたはcoordinated group全体を省略し、countの一部だけを残さず、独立した後続描画を続ける。`引く`はlineとarcを共通のgeometry、count、place resolverへ一度だけ配送する。source positionが未指定ならNoneのまま保つ。共通resolverは、置く・引く（一か所）なら中の升目を2/3に縮めた`[7/18, 7/18, 11/18, 11/18]`から演奏時位置を選び、並べる・散らす・敷き詰めるなら画面全体を範囲にする（§18）。明示位置は優先し、明示`center`は中の升目を範囲にする。`inku.geometry-resolution-policy.v1`はfill planを含むpayloadを保持し、現行digestは`5eea7780c4358eeeece030ea713530551005290fb1614effdb741b0117cf308d`である。

位置省略の範囲は、単体・Macro・まとまりで共有する。置く・引くは中の升目を2/3に縮めた領域、並べる・散らす・敷き詰めるは画面全体を範囲にする。fillの対象領域省略も画面全体である。有効な地だけを指定した作品もScore／Planの描画内容であり、別の不成立な描画指示を省略した場合も、地と診断を保持する。背景色だけは省略後の描画内容ではない。省略によってinstructionも有効な地も残らない場合は停止し、背景を残す空Scoreを省略付き成功として保存・配送しない。

### 3.2 エクステンションとして分離するもの

- **Nature plugin**（例: 雨、葉、水、風）
- **bamboo拡張**などの具象語彙

**原則**: コアを汚さない。具象的・文化的な語彙はすべて拡張機能として追加可能な形で提供する。

### 3.3 語彙の原則

歳時記 v5 のまま、てざわりに製図ペン / technical pen を足す。英語の `technical-pen` も同じ語。製図ペンを使う楽譜は Score 0.27.0 とする。濃い・にじみ・刷き・刷毛目・粒・点描・メゾチント、および対応しないきめと工程は理由付きで省き、他の語と形は残す。

歳時記の語と構文の修飾語は、記述者、読み手（指示書を書く送信）、compiler、rendererが共有する語である。語を足す・移す・改めるときは次に従う（2026-09-29 作者裁定）。

Webの歳時記previewも現行カテゴリに合わせる。おもて9語は同じ輪郭に固有の面を描き、空だけは無痕とする。刷きは、帯が溶け合った一枚の膜を二度掃く図（render engine 90。膜の濃さは、面の不透明度の既定0.28に、さばきの倍率（程よいは1、濃いは1.35、薄いは0.55）、帯の0.5倍、膜の1.2倍を掛けた値で、程よいなら0.168。道具の不透明度は使わない）で、刷毛目は、帯を一本ずつ0.5倍で重ね、重なった所が濃い筋になる図（render engine 91）で説明する。さばきの濃淡3語は道具に対する濃さを日英で説明し、同じ鉛筆の点描を左右に置いて、左の程よいに対する濃い・程よい・薄いの違いを示す。粒の数と配置を変えて濃さと取り違えない。きめ4語と下塗りも、同じ点描を左右に置いて、左の既定に対する違いを示す（render engine 89の倍率）。細かいは点を半分の大きさで4倍の数、粗いは2倍の大きさで4分の1の数に置き（覆う広さは変えない）、密な・疎なは同じ大きさの点を4倍・4分の1の数で置く。下塗りは右に画材の色を塗り、その上の点を白へ45%寄せて、不透明度を2倍（0.75まで）にする。previewは語の説明図であり、保存Scoreの演奏を変更しない。

- **ありのままを描く**：可視DDLに書かれた語は、書かれたとおりに描く。compiler・lowerer・rendererは、組み合わせや前後の語を理由に、語を別の語や別の値へ読み替えない（例: 淡さを添えた面を、添えない面として描かない）。§8.4で、作者が書いた位置を焦点の候補へ読み替えるのをやめたのと同じ理由による。
- **偏りは語彙で直す**：読み手の選び方が特定の語や組み合わせへ偏り、表現の幅を狭めるときは、原因を歳時記の語・カテゴリ・説明と、その投影（下絵の語の一覧・受理行列・応答の型）に求めて直す。描く段の補正や、歳時記の外の隠れ辞書では直さない。**ただし歳時記を無個性な中立にはしない** —— 完全に中立な語彙は芸術的に無意味であり、限られた語の選び方そのものが作品世界の性格をつくる（§1.1）。
- **プラグインの名**：基本語と同じ字はプラグインの名に使えず、一つの目録の中では見える名を一つの語だけが持つ。
- **一語一意**：歳時記の一つの語（類と字の組）は一つの意味だけを持つ。同じ字を二つの類に置けるのは、どの類かが構文の置き場で決まり（地の一文「メゾチント。」と形の修飾「メゾチントの円」）、どちらも同じ技法を言う時だけで、作者が1語ずつ決める（歳時記 v4 以後のメゾチント）。前後の語で意味を読み分けない。
- **語はその性質のカテゴリに置き、名は意味を言う**：おもては面の技法を、ゆらぎは痕の揺れの形を言う。
- **構造で伝える**：語は持ち主（歳時記の共有assetと構文の修飾語の表）で変え、下絵の語の一覧・受理行列・応答の型へ投影して読み手に届ける。指示文の説明だけを変えて済ませない。
- **版を上げて移行する**：語の形・意味・カテゴリを変えるときは歳時記の版を上げる。現行は `inku.saijiki.v5`。保存済みの文書は旧い版の文法で読む。語ごとに新しい版の語へ一度だけ上書きで書き換える。新しい版に同じ意味の語が無い語は、作者が1語ずつ決めた近い語へ寄せ、寄せた位置を移行の結果に残す（例: 一点鎖線→破線、小さめ→小さな）。保存済みのScoreとSVGは書き換えないので、保存した絵は変わらない。この移行は新しいvariationを作らず、§12.8の再正規化とは別の操作である。保存済みのMacro定義も書き換え、作品のlockを新しい定義へ移す。

v3 の上弦・下弦は回転の数を添えた半円に書き換える。回転を書けない所は半円に寄せ、文書の `approximated_words` に位置を残す。Macro 定義も近い語に寄せた意味参照の JSON path を `approximated_refs` に返す。寄せた語や上弦・下弦の書き換えは意味の文書を変えるので、同じ作品のほかの無作為の選びも変わりうる。密な・疎なだけを書いた痕は、意味の digest を作るとき v3 と同じ fineness の欄に置き、v3 と同じ digest を保つ。大きさと詰まり方を両方書いた痕は別々の欄を使う。

歳時記 v2（2026-09-29）で、v1 の例外は改めた：英語の`large`の二義、おもての`濃い`・`薄い`（形容詞）と`薄墨`（素材の名）、ゆらぎの`ゆっくり`・`速く`（波の数）、下絵の応答の型の値`fine`・`large`・`solid`と欄の名`place`。今は例外を持たない。

歳時記 v3（2026-10-31 作者決定、DDL 29・DDL engine 75）は、てざわりの語を整理した。使われ方が少なく画の似た道具をまとめ（ロットリング→ペン、クレヨン→チョーク、細筆・太筆→ガッシュ、ビュラン・ドライポイント→エッチング）、絵画の道具から足りないもの（オイルパステル・水彩・ペインティングナイフ）を足して、12語を11語にした。ほかのカテゴリは v2 と同じである。保存済みの文書とMacro定義は、旧い語を新しい語へ一度だけ書き換える。太さの語は、元の幅に最も近い幅の段を新しい道具から選んで直す（例: ロットリング→細いペン、太筆→太いガッシュ、太い太筆→ごく太いガッシュ、ビュラン→太いエッチング。幅は §13.4）。太さを道具ごとに付けられない所（Macroの引数、道具の列など）は道具の語だけを替え、その位置を移行の結果に残す（文書は`unassociated_tools`、定義は`unadjusted_thinness`）。v1の文書は、v1の書き換えと道具の書き換えを同じ一回で受けてv3になる。保存済みScoreの旧い6つの値（`rotring`・`crayon`・`brush_thin`・`brush_thick`・`burin`・`drypoint`）は書き換えず、今までの描き方のまま再演する（§13.4・§13.5）。新しい5つの値（`gouache`・`watercolor`・`oil_pastel`・`painting_knife`・`etching`）を使う作品だけがScore 0.24.0になる。英語は`oil-pastel`・`painting-knife`・`watercolour`も同じ語として読む。これは綴りの違いであり、旧い語の別名ではない。

歳時記 v5（2026-12-15、DDL 40・DDL engine 86）は、位置・向き・比率・大きさを語から数へ移した。読まなくなったのは、かたむき（8語）・ばしょ（11語）・わりあい（4語）・おおきさ（5語）の4類と、あいだの10語（沿う・触れない・切る・間に・触れる・つながる・載る・中に・重なる・横切る）である。残るあいだの関係は鏡写しだけで、歳時記は13類81語と関係1語になった。保存済みの文書とMacro定義は、旧い語を新しい書き方へ一度だけ書き換える。書き換え先は次のとおり。
- 位置の語は引用つきの句へ：`中心に` は `「中心」（横1/3〜2/3、縦1/3〜2/3）に`、`右下に` は `「右下」（横0〜1、縦2/3〜1）に`。
- 大きさ・比率の語は数の寸法へ：`小さな円` は `直径0.12の円`、`大きな円` は `直径0.36の円`、`縦長の四角` は `幅0.12、高さ0.24の四角`、`全幅の線` は `長さ1の線`。
- 向きの語は数の角度か二点へ。
- 決められない物（`斜めの線`・`隅` など）は空の括弧へ：`「斜め」（）に`。描くときに置き手が置く（§12.17）。
- 鏡写し以外の関係の句（`前の円に沿う線` など）は書き換えず、読めない句のまま残る。

保存済みのScoreとSVGは書き換えないので、保存した絵は変わらない。Macro定義と作品のlockは新しい定義へ移る（上と同じ扱い）。新しく書くDDLに v4 までの語を書くと、その句は読めない句（`unresolved_clause`）として診断され、語は効かない。診断の詳細は manual の reference §4.2 に書いた。

---

## 4. プラグイン設計原則

本節のpluginは、`｛若葉｝`のように括弧で明示的に呼ぶ、data-onlyの**語彙マクロ**を意味する。旧表記 `Nature.若葉` は描画では読まず、移行の関数だけが読む。外部code hookではない。Canvasはshared coreのhost option、Render Engine Packは描画coreの差し替えであり、この意味のpluginではない。

### 4.1 なぜプラグインを最初から設計するか

DDLではプラグイン機構を**後付けではなく最初から設計する**方針を採る。理由：

**コアの純度を守るため**
Nature plugin（雨・葉・水・風）のような具象語彙をコアに入れないと既に決めている。この判断は、プラグイン機構が最初から存在することが前提になる。

**コアとの境界を明確にするため**
何がコアで、何が拡張か。この線引きが後回しになると、線引き自体が曖昧になる。

### 4.2 Emacs Lisp の教訓

プラグインの自由度は諸刃の剣である。

**Emacs のような自由な拡張性の代償**
- コアとパッケージの境界が曖昧
- パッケージ同士が衝突する
- コア自体が拡張に引きずられて肥大化する
- 学習曲線が個人ごとにバラバラで、共通基盤としての性質が弱い

### 4.3 プラグイン設計原則（5つの原則）

**原則1: プラグインは語彙のマクロに限定する**
新しいプリミティブを追加できない。新しい構文を追加できない。既存のコア語彙の組み合わせに名前を付けるだけ。

**原則2: プラグインはコアを変更できない**
「置く」の意味を書き換えるプラグインは作れない。コアの語彙は不変。

**原則3: プラグインは明示的に参照される**
`｛若葉｝` / `{young leaves}` のように名を波括弧で囲む。素の語彙空間を汚さず、使用を明示する。旧表記 `Nature.若葉` は描画では読まず、移行の関数だけが読む。

**原則4: プラグインは単独で完結する**
プラグインAがプラグインBに依存することを禁じる。依存関係の連鎖がないことで、導入・削除が独立できる。

**原則5: コアだけで書ける**
どんなプラグインも、コアmeaningだけで構成されたsemantic nodeへ展開できる。プラグインは省略記法であって、新機能ではない。

### 4.4 キャンバスと語彙マクロの所有境界

Canvasのcanonical ownerはshared coreの`inku.canvas-format-registry.v1`であり、語彙pluginやsystem pluginではない。Canvas selectionはresolved host optionとしてvisible DDL本文とMacroInvocation / MacroDefinitionの外に置く。同じDDLを異なるcanvasへ使え、選択が無いhost boundaryでは`square`をhost defaultにできるが、DDL compilerが`square`をsemantic factとして挿入する意味ではない。Hostが選択をScore / render context / historyへ運び、RendererがSVGの`width` / `height` / `viewBox`を解決する（§19）。Canvas selection は描く紙であり、DDL が宣言する比（`Score.canvas.declared_ratio`、DDL 26）とは別である。新しい DDL には、アプリが紙の比を最初の文として書き入れる（§19）。

現行runtimeの`plugin_storage["canvas-aspect"]`、`canvas_aspect` request alias、保存済み`Score.canvas` / `render_canvas_aspect*`、system / user plugin directory、plugin status / enable toggleはlegacy互換操作として残る。これらは読み取りと、enable状態の更新、定義を持たないlegacy plugin documentの削除を行える。plugin documentの作成・更新・本文読出しのAPIと設定画面のeditorは廃止した（2026-09-28、I-703）。設定画面は、同梱packageを切り替える文書を「描画に使う」、それ以外を「描画には使われない」と示し、語の一覧（名前・別名・表記・注釈・preview）を読むだけで出す。同梱packageを切り替える文書は削除できない（409）。しかしそのことはsemantic authorityでも、`MacroDefinition`形式の新規authoring / loading APIでもない。保存済み設定とcatalog発見に必要なstorage／API互換を保ち、これらを旧意味決定実装の実行経路にはしない。補完の送信が現行互換経路でcanvasを受け取る場合もhost-resolved composition contextであり、visible DDL metadataではない。DDL sourceの座標、語、canonical meaningを書き換えない。

### 4.5 MacroDefinitionによる展開モデル

記述から描く二つの道では、記述に括弧で書かれた語、見直すDDL中の語、記述中に名が現れる語の順に選び、既定8語まで提示する。名は日英の主の名と別名を照らす。要約は最初の一文を100字まで示し、定義本体は送らない。上限で落とした語と選択理由は実行の記録に残す。

情景の語の行には、定義の絵で使う色を示す。色を省いた絵には地色に応じて黒か白を使う。色を引数で受ける語や絵を持たない語には固定色を示さない。記述が行にない色や、ほかの物に触れる場所、ほかの物と比べた大きさを指定したときは形の語で描くよう頼む。記述に括弧で書かれた語は必ず使う。

書く回と見直しの回では、数を省いたときに最大で文10個分以上を使う情景の語に、`max_sentences` に数える文の数を示す。部品の中までたどり、繰り返しの回数の上限を使って絵の数を足す。数で変わる語には、数を省いたときの最大と、数を指定したときの1単位あたりの文の数と固定分を示す。単位あたりの数が一定でなければ指定時の最大を示す。

語彙pluginはコア語彙の組み合わせに名前を付けるdata-only macroである。Visible invocationは`｛若葉｝`のような括弧の名とし、旧`Namespace.Heading`は移行の関数だけが読む。definition version / canonical digest、document / compiler identity、source / generated provenanceはsidecar lockへ保存する。作者へDDL metadataとして書かせない。呼び出しの位置・寸法とその引数は §18.1 の測る数で読む。定義 JSON の十進リテラルと次元のない引数は従来のままとする。

全domainはversioned `inku.macro-definition.v1`または`inku.macro-definition.v2`を使う。Tree / human / water等のdomain固有grammar、plugin別parser、plugin codeは作らない。Compilerはvisible invocationをlock解決し、closed typed parameterをbindingした後、attested composition seedとcaller-owned finite boundsでLLMなしにsemantic nodeへlate expansionし、通常のtyped loweringへ合流させる。Rendererはpluginを理解せず、後続の通常Scoreだけを受け取る。Description pathでは選んだ語の名、短い説明と受ける語を渡し、MacroDefinition本文やexpanded DDLは渡さない。Direct DDLのunknown / ambiguous qualified termをhidden LLM fallbackで補わない。その文だけを省略して描き切り、理由を作者に示す（§4.12）。

同じ対象と明示指示へ一意に解決されたinlineとcontinuationは、文章の分割や照応の表面形から独立した同じcanonical meaningを持つ。したがって同じdrawing condition、policy / definition identity、attested seedなら、surface syntaxだけでmacro seed、effective meaningを変えない。unknown、ambiguity、conflictを等価と推測せず、関係・順序・数量・属性・action・parameter、または真正の複数macro invocationを消さない。この規則は一般の文順交換やgraph isomorphismを保証しない。

宣言済みparameterへbindingされたmeaningは展開結果から読む。呼出し外側に残った属性はparameter bindingを再実装せずsource-owned診断とし、OmitAndContinueで未結合appearance fieldだけを省略した場合もMacroDefinition内の既存配色・touch・continuity・surfaceを保持する。未使用parameterは従来どおり受け入れ、parameter default / optionalや呼出し全体の新しい変換意味を追加しない。ただし語の個数を受けるparameter（§4.6）だけは、個数を書かない呼出しで定義が決める。

この境界により、Rendererはcore meaningだけを知ればよく、pluginは新primitive・新syntax・core語義の変更を持ち込めない。Plugin間依存は許さず、導入と削除を独立させる。

### 4.6 Generic MacroDefinition v1

v2 は `id`、日英の `names`、`kind` を持つ。物の語は `aspect` と任意の `counter` を持てる。v1 の正準 bytes と digest は変わらない。未束縛の外側の位置・大きさ・傾きなどはその欄だけを `UnboundMacroCallerMeaning` として外し、情景の本体を残す。数値の範囲は外側の配置に使う（§4.14）。

Anchorだけを含むTransformは、解決済みのAnchor全体の外接矩形中心を使う。一点だけならその点自身が中心になる。描画図形を含む場合は従来の描画図形全体の外接矩形中心を使い、Anchorは同じ変換に従う。

現行consumerの`transform`は回転、`scale_x` / `scale_y`、`translate_x` / `translate_y`を受け入れる。有限値だけを受け、負のscaleは反転、0は退化を表す。子図形のgeometryだけを、回転前の子図形全体の正確な外接矩形中心でscaleし、同じ中心で回転し、最後に平行移動する。translateはnormalized canvas軸の差分である。形状と間隔は変わるがstroke幅とgrain pitchは保つ。内側から外側へgeneral affineを合成し、配置が演奏時に決まる場合はその配置を確定してからbboxを求める。`group`は範囲・参照・ownerを運ぶ透明な構造であり、それ自体の配置・描画命令にはならない。

transformはCount1のactual Scoreとcompactな反復recipeの両方へ配送する。Score 0.5.0の`transform_groups`は範囲、回転、scale、translate、数値固定memberの元instruction indexを保持する。旧Score 0.4.0の回転だけのgroup、保存済み0.1.0／0.2.0／0.3.0、versionなしartifactは従来互換を保つ。空のgroup listはwireへ出ず、`surface_intensity`はScore 0.3.0以後で有効である。共有lowererは表現に必要な最小Score版を選ぶ。明示path接続を持たないflat互換はScore 0.9、resource-awareなcompact recipeの基準はScore 0.10であり、追加fieldを持つ作品だけが対応する後続版になる。鏡写しrelationを持つ作品だけがScore 0.15を必要とする。Score 0.8.0のdirect `placement_groups`は連続したsource順member範囲を一度だけ配置する。Macroは一つの配置memberとしてbodyの位置・内部count・Transform・Anchorと所有範囲を保ち、外側Macro反復は別の`repetition_groups`に保存するため、内外のcountとordinal namespaceは衝突しない。group単位の反復actionは、以下の個数規則でcompact recipeへ配送する。内部配置省略はbbox中心を揃える`overlap`、明示した「並べて置く」は既存wire値の`horizontal_source_order`、明示した「重ねて置く」は`overlap`、`散らす`と`敷き詰める`は`scatter`と`tile`である。group bbox中心をperformance seedで解決する一つのnamed regionへ移し、各memberのowner、count、seedと形を保つ。line-upの省略countは各member 1である。scatter / tileは明示countを保ち、合計8までの残りを省略したmemberへ均等配分し、余りはsource順で先の省略memberへ割り当てる。省略memberは最低1個とし、明示数と最低数だけで8を超える場合も減らさない。全省略も同じ規則で、9種類なら各1個になる。全明示なら合計8へ補わない。line-up / placeは省略memberだけ1とする。外部Connected、Touching / Along / Cutting、NotTouching / Betweenは、変形後の形・向き・namedまたは数値の配置authorityを保ったgroup全体の平行移動で成立を試みる。NotTouchingは既存gap、Betweenは先行二要素のbbox中心を使う既存recipeを保つ。不成立ならerrorを記録してrelationだけを外し、groupは元の変形後配置で描く。数値固定member、旧Stop入力、owner・元index・seed・失われた参照の規則は保持する。`compile_ddl_to_score_with_resources`と`render_with_resources`が共有coreの新入口であり、通常Server／Web／Androidはこの共有core入口を使用する。保存済みScoreとhistoryの読取・再演には必要な形式互換を保持する。

Anchorは線の接続先に使う非描画の基準点であり、`place`または`position_x` / `position_y`の組で位置を明示する。Anchorの`place:center`は画面中央の一点（0.5, 0.5）で、描画する図形の`center`が使う中央の領域とは別である。その他のnamed位置は既存の位置領域を使う。正方形でない画面でも、Anchorの位置は数値位置と同じく短辺の単位で測り、named位置の点は描画する図形のnamed位置と同じ枠から選ぶ（render engine 87）。Score 0.6.0の`anchors`は描画instructionと別に保持し、`target_anchor_index`でConnectedの接続先になる。元の参照・owner・描画順・seedを保ち、包含Transformの移動・拡縮・回転へ一緒に従う。数値位置の固定と旧Stop入力の互換を維持するが、recoverableなrelation失敗はerrorを記録してrelationだけを外し、描画を止めない。位置のないAnchorを前後の図形や呼出し位置から補完しない。保存済みScore 0.1.0〜0.5.0とversionなしartifactは従来互換を保つ。

MacroのConnectedは、先行するLineを`from`に指定し、任意の数値式`target_path_position`を明示できる。値は有限な0〜1で、0は枝の始点、1は終点、途中は演奏時に生成した中心線のサンプル順序を均等に区切って補間する。接続先Lineは直前に限らず、同じMacro内の元参照を保持する。葉などの接続元は既存の位置authorityに従い、端点をその接点へ合わせる。揺らぎを含む同じ中心線を接続解決と最終描画で共有し、共通の外側変形では線と接続元を一緒に変形する。数値指定だけならScore 0.11.0、`target_endpoint`または`ink_spread`もあれば0.12.0、後述の`"interior"`があれば0.13.0を使う。いずれもなければ従来のflat 0.9／compact 0.10を保つ。0.11のflat形式は資源snapshotを必須にせず、compact形式は従来のcaller-owned資源契約を保つ。一般Along、位置を省略したConnectedの隣接規則、Touchingの閉形は変更しない。無効・省略済み参照は診断付きで関係だけを外し、他の描画を続ける。

歳時記 v4 までの通常DDLでは`[前の]線/弧の始点/終点につながる`で既存の先行参照の対象側端点を選んだ（v5 の通常DDLは読まない。保存したScoreの接続とMacro定義の中の関係として残る）。接続元は常にcanonicalな始点であり、Lineの`from`→`to`、Arcの`angle_start`→`angle_end`というidentityを保つ。対象端点を省略した既存の接続は先行図形の終点から現在図形の始点へつながる。`target_endpoint`と`target_path_position`は併用できず拒否する。`ink_spread`または`target_endpoint`を持つScoreは少なくとも0.12を使い、途中の指定があれば0.13となる。従来のfieldだけを持つScore 0.9／0.10／0.11の意味は保つ。

歳時記 v4 までの通常DDLの「前の線の途中につながる」「前の弧の途中につながる」は、先行Line／Arcの両端を除く一点に現在図形の始点をつなぐ（歳時記 v5 の通常DDLは読まない。保存したScoreと、Macro定義の中の関係としては残る）。「途中／partway」はばしょの語（歳時記 v4 まで）であり、中心の別名ではない。Scoreは`target_path_position:"interior"`を保持し、既存のinstanceと演奏seedから具体的な開区間位置を選ぶ。同じScoreと演奏seedなら同じ接点となり、揺らぎを含む実際の中心線と外側の回転・鏡映・移動を反映する。接線合わせや寸法補正はしない。Macroも`target_path_position:"interior"`で同じ意味へ接続する。この文字列を持つ作品だけScore 0.13とし、既存の数値式・数値ScoreはLine限定の0〜1と元の補間を保つ。endpointとの同時指定やanchorへの指定は無効な関係として扱う。

「前の形と鏡写し」は、二つの形の間の軸を挟んで、位置と向きを鏡像にする「あいだ」の語である。単独図形だけでなく、葉のようなMacroや組を全体で扱う。既存の配置で決まった二つの位置の中点を通る垂直二等分線を軸とし、先行形と後続の位置を保って、後続の省略した寸法・全体の向きを鏡像へ解決する。明示した図形・寸法・向き、色・画材・面の指定を上書きしない。対応する形が異なる、明示値が両立しない、位置が一致して軸が定まらない場合は、関係だけを診断付きで外し、他の描画を続ける。まとまりの内側配置・内側変形の後に鏡写しを解決し、共通の外側変形はその後に作用する。外側の非等方拡縮も保持するので、その後の最終像へ鏡映を掛け直さない。画材の揺らぎは各図形のseedで演奏する。新しい`mirror_relations`を持つ作品だけScore 0.15を使い、単独図形・単独Macro・配置内member・配置groupという既存のまとまりを参照する。

揺らぎparameterはasset category `variation`のまま、任意のclosed `dimension`（`amplitude` / `frequency` / `quality` / `spread`）で候補を制限できる。例は`{"type":"semantic_ref","category":"variation","dimension":"amplitude"}`である。SemanticRefの`dimension`はvariation以外では禁止し、省略／Noneは旧category-only matchingとcanonical bytes / digestを保つ。Someはdefinition digestに含む。Flat Emitは`fluctuation_amplitude` / `fluctuation_frequency` / `fluctuation_quality` / `ink_spread`を使い、値は各dimensionに属する既存`SemanticRef { category: variation, id }`である。Field名は語義identityを変更しない。Definition、component `use`、binding、実行境界で同じ現行7語の分類を検査する。

v1が保存済みMacroDefinitionのために受理した旧`variation:trembling`・`variation:blurring`・`place:middle`は、歳時記 v2 の移行でそれぞれ`swaying`・`ink_spread:bleeding`・`center`へ書き換え、v2は受理しない（2026-09-29 作者裁定）。blurringが描いたPinkの揺れはDDLから届かなくなり、保存済みScoreにだけ残る。本文変更は新しいdefinition version／digestで識別し、保存済みconfigを現在のcatalog定義へ差し替えない。ただし、歳時記の版の移行（§3.3）では、保存済みのMacro定義を新しい版の語へ書き換え、作品が持つlockを新しい定義へ移す（2026-09-29 作者裁定）。lockは、その定義が保存された時のdigest（定義の語を退いた歳時記で読んで求める）と一致する時だけ移す。同じ名前とversionで別のdigestの定義が渡されたら、それは別の定義なので、付け替えずに文書を断る（`lock_digest_mismatch`）。定義を保存せずlockだけを持つ古い作品のために、coreは以前のリリースが同梱した組み込みのNatureの定義の表（`core/crates/inku-app-logic/assets/nature-historical-definitions.json`、Serverの表と同じbytes）を持ち、渡された定義に合うものが無い時だけ、lockのdigestと一致する表の定義へ移す。名前とversionだけでは選ばない。表から移した定義は文書の答えの`recovered_definitions`に返り、作品に定義を保存するhostはそれを保存する（2026-11-01）。移行操作自体は定義の版を変えず、digestだけが変わる（現行同梱の`Nature.leaves`は、下述の個数引数追加により 2.1.0 であり、`AutumnLeaves` のみ 2.0.0 である）。

宣言parameterはすべて必須である。三parameterを宣言してcallerが一値だけならMissingCompatibleFact等のbinding errorとなる。一振幅parameterだけを宣言してEmitへ届けた場合は、§13.6の同じresolverが残る二slotを解決する。未宣言callerの推測overlay、generic variation一fieldからの三slot推測、parameter optional化は行わない。

例外は語の個数を受けるparameterだけである（2026-09-28 作者決定、I-702）。語に書いた個数（`｛若葉｝を10枚`、`Place 10 {young leaves}`）は、定義が受けると宣言しない限り、従来どおり語全体の外側の反復になる。定義は整数parameterに`{"type":"integer","receives":"count","minimum":1,"maximum":12,"omitted":[4,5,6]}`のように宣言して、それを中の個数として受ける。宣言できるのは定義の最上位のparameterに一つだけで、componentのparameterには置けない。`minimum`は1以上で`maximum`以下、`omitted`は空でなく重複しない範囲内の整数列である。`receives`の無い整数parameterはこれらのfieldを持たず、canonical bytesは従来の`{"type":"integer"}`のままである。個数を受けるのは呼出しに付いた単独の数だけで、辺数の修飾は受けない。受けた個数はそのparameterが所有し、外側の反復にはならない。個数を書かない呼出しでは、`omitted`の候補から、その呼出しのattested seedとparameter名で決定的に一つを選ぶ。範囲外の個数は`macro_binding_count_out_of_range`の診断付きでその呼出しだけを省き、ほかを描く。黙って範囲へ丸めない。この診断はLLMの補完の対象（穴）にしない。同梱`Nature.leaves` 2.1.0では、紅葉（`AutumnLeaves`）を除く六語がこの宣言を持つ（2026-10-01 作者決定）。若葉・落葉・枯葉は葉の枚数（1〜12・1〜16・1〜8枚、省略時4〜6・8〜12・2〜4枚）、青葉は枝の上の葉の枚数（1〜12枚、省略時6〜8枚）、下草・枯草は3〜5本の葉の株の数（1〜3株、省略時1〜2株、株ごとの本数はseedで決まる）を受ける。紅葉は一枚の葉の裂片を描く語なので受けず、書いた個数は紅葉の葉の数として外側の反復のままである。外側の反復の写しは同じ場所に重ねず、写しを一つの成員とする配置groupで一度だけ置く（2026-10-04 作者決定、I-708）。動作なし・置く・散らす・引くは`cells`（Score 0.19.0、recipeは`{"kind":"cells"}`）で、演奏した写しのうち最大の外接矩形に合わせて画面を区画に分ける（区画は画面の左上の角から敷く。正方形でない画面でも同じ。render engine 86）。各軸の区画の数は、写しが収まる数のうち1以上・写しの数以下である。写しごとに演奏seedで別の区画を選び、区画の中ではみ出さない範囲でseedでずらす。区画より写しが多いときだけ、同じ順で区画を使い直し、写しが重なる。写しの大きさは関係で動いた後の形で決まるので、組み立ての時には求めない。並べる・敷き詰めるはgroupの`horizontal_source_order`・`tile`で置く。位置・埋める・順序・関係を持つ呼出しと、鏡写しの対象になる呼出しは従来の反復のままである。任意の`counter`（`flat`・`long`・`general`）は数える物の種類で、日本語の印字の助数詞（枚・本・個）だけを決め、個数の意味は変えない。型を埋める工程の下絵は記述に書かれた個数をプラグインへ渡す（§12.6）。

`inku.macro-definition.v1`はclosed typed parameterと、definition-local `components`、共通operator `emit` / `use` / `group` / `anchor` / `relation` / bounded `repeat` / typed `transform` / deterministic bounded `vary`だけを持つ。任意code、I/O、無制限loop、recursion / component cycle、filesystem / network / clock / environment、外部macro依存、raw SVG / Score / renderer instructionの生成を許さない。Expansionはeffect-freeで、attested composition seedと明示boundsから決定的なsemantic nodeとsource / generated typed provenanceを返す。

有限列の巡回選択は `{"expr":"cycle","items":[{"expr":"integer","value":1},{"expr":"integer","value":2}],"index":{"expr":"local","name":"i"}}` と書く。非負の整数indexを列の長さで巡回し、同じ型のitemsから一つを選ぶ。空列・型の混在・整数でないindexは定義診断、実行時の負indexは評価診断となる。repeatの個数を減らさず、奇数個でも交互の色や順序付き位置を表せる。選択された値はexact decimalやsemantic IDの型・正規化を保ち、既存の評価予算内で解決する。新しい乱数・一般算術・外部処理は導入しない。

正確な十進数は `{"expr":"exact_decimal","value":"0.240"}` のように記す閉じた型で、通常DDLと同じExactDecimalを使う。定義の元表記を保持し、canonical identityでは `0.240` と `0.24` を同じ値に正規化する。既存 `number` / `Number(f64)` の意味・定義bytesは変えず、f64からexact値を復元しない。Literal、宣言parameter、local、component、有限choicesはexact型を保つ。一般算術やexact値のrange / transformへの暗黙変換は追加しない。

Parameterは `{"type":"exact_decimal","dimension":"radius"}` のように宣言する。Optional dimensionは `radius` / `diameter` / `length` / `side` / `width` / `height` / `chord` / `sagitta` / `position_x` / `position_y` に限る。Callerの明示dimensionと値を一意かつ完全に束縛し、parameter名から意味を推測しない。Dimension省略はdimensionを持たない単独数値にだけ一致する。 同じclauseに通常primitiveとexact parameterを持つMacroが混在する場合は、既存の数値owner未対応境界を維持し、曖昧な割当として診断する。別clauseには影響しない。幅と高さ、弦長と矢高、XとYの複合factは全成分が同一呼出しへ束縛された場合だけ移管し、元keywordとdecimalの出典を保持する。

Flat Emitの同名fieldへexact値を渡す。`width`+`height`、`chord`+`sagitta`、`position_x`+`position_y`は両方が必要で、欠落・型不一致は診断する。数値位置はnamed `place`と別authorityで、両者を黙って上書きしない。寸法・位置は通常DDLと同じresolverへ届き、サイズ重複は診断付きで小さい候補を採る。Definition literalのownerは生成元のEmitであり、架空の原文spanを作らない。Count1/placeのactual Scoreと反復planを扱い、反復個体の生成は後続materializationに残す。

Actual Scoreへ届く現行finite consumerは、完成`emit`を一命令ずつ通常DDLと同じsemantic inputへprojectする。配置や変換を持たない`group`の入れ子も元の順序で巡回し、生成元ownerとlexical scopeで解決済みの参照IDを保持する。Group自身が新しい配置・座標変換・描画命令を作ることはない。`shape`は`line` / `circle` / `ellipse` / `cloudform` / `square` / `triangle` / `polygon` / `arc` / `point`、`movement`は明示`place`、`place`は§18の明示`center` / `top` / `bottom` / 四辺 / `corner`を受け入れる。`color` / `touch` / `continuity` / `surface` / `angle`は同名categoryの既存IDを任意で持ち、省略時は通常lowererの同じdefaultを使う。Angleも同じresolverを使い、方向を持たないPointへの明示angleは拒否する。`thinness`は`fine` / `extra_fine` / `thick` / `extra_thick`、`relative_scale`は`slightly_small` / `small` / `very_small` / `normal` / `slightly_large` / `large` / `very_large` / `extra_large` / `huge`のclosed core値を受け入れる。大小は通常DDLのnormal geometryと既存係数を一度だけ使い、明示`normal`も省略と区別する。`count`は省略または`Integer(1)`だけが現行Scoreへ届き、`Number(1.0)`を同一視しない。別key alias、raw Score field、f64からのdecimal meaning復元は行わない。

Macro headはsource instruction slot、source invocation ordinal、locked definition、expanded invocationをexact joinする。Emitの`place:center`は通常DDLと同じ中央の領域へ解決する。複数の完成Emitはその場の順序で通常命令列へ置換され、`use` / bounded `repeat` / `vary`由来という理由では拒否しない。出力命令はdirect source slotまたはgenerated provenanceへ順序どおり対応する。同じMacroの元の生成順で隣接するbound Emit間の`connected` / `touching`を、通常DDLと同じchecked relation規則で共有performerへ届け、元参照順とowner、numeric-fixed／named-movableの位置authorityを保つ。TouchingはLine / Arcの両端一致と既存Arc再構成を使い、明示relative scale（normal含む）・寸法・弦方向を固定する。`not_touching`と`between`も同じMacroの隣接bound Emitから通常DDLと同じchecked performerへ届く。NotTouchingは既存Medium gapを、Betweenはcurrentの直前Emitとさらに一つ前のEmitのbbox中心を使う既存recipeを保つ。named／noncenter位置はmovable、数値位置はfixedであり、位置authorityを上書きしない。Betweenの`from`は直前Emit、その一つ前を第二参照として両方のownerを保持する。`along` / `cutting`は両者がLineの隣接bound Emitから同じchecked performerへ届き、named位置はmovable、数値位置はfixedとして§14.4の方向・寸法規則を使う。隣接性はunbound Emitも含む元順序で判定し、省略されたfromまたはBetweenの二参照をsurvivorへ付け替えない。旧Stop / OmitAndContinue入力にかかわらず、不完全Emit、unknown key、category / type不一致、未結合caller fact、展開後の未対応Transform軸 / 位置のない`anchor` / 未対応`relation`は、確立済みの最小field・Emit・subtree・invocationを診断付きで省略して残るScoreを続ける。Group内も含め無関係なsiblingをsource / generated provenance順に残す。参照消失は元の依存先を保って関係だけを省略し、独立して描画可能なEmitを残す。参照を残存Emitへ付け替えない。未対応structural subtreeから子Emitだけを抜き出さず、未対応subtreeを跨いで隣接関係を作らない。未使用parameterと未参照Emit binding IDだけを理由に拒否しない。

Macro本体へ結合されないcallerのactionは、呼出し全体を省略する理由にしない。外側のactionだけを`macro_caller_field { field: action }`として元owner・span・理由付きで省略し、定義内のEmit、変換、個数、順序、seedとprovenanceを保持する。外側の動作を内部へ配ったり、別の動作へ読み替えたりはしない。ただし語全体の反復（個数2以上）では、callerのactionを写しの配置groupの置き方として受け、省略しない（§4.6、I-708）。他の未結合caller指定を無条件に回復する規則ではなく、exact joinの整合性不良と描画可能な残部なしは引き続き停止する。

DirectとMacroの反復planはConnected、Touching、Along、Cuttingのchecked relation intentを、検証済みの元targetと位置authorityのままsymbolicに保持する。これは個体materializationを意味しない。

Macroは意味解決後のinvocation順に実行する。照応だけのmentionは二度実行せず、後続macroの意味上の番号をずらさない。source occurrence ordinalはownershipとprovenanceのために別に保存する。原文の文章とリズム、source span、continuation edge / target、全binding、source / generated provenanceは保存・検証する。これらを含むfull compiler-lock digestはsource integrityのattestationであり、同じ意味の別表現どうしで一致する必要はない。source記録の差を意味選択へ混ぜず、source改変は拒否する。

旧`.inku-plugin.md`、`fires_on`、localized expansion template、旧Stage 1.5 / Stage 2 expanderは、新規pluginのsemantic canonとして退役した。Compatibility importerはapplication全体をerrorにせず`legacy_plugin_format` warningとper-macro `Imported | Omitted` outcomeを返す。旧作品は保存Score / expanded artifactを優先して表示し、旧expanderを恒久fallbackにしない。Artifact不足の`Omitted`をsilent partial renderや別図形へ変えない。

Shared Rust compiler foundationはparse / validate / identity / lock / binding / deterministic expansionに加え、上記finite Emit（配置を持たないGroup内を含む）を通常lowerer経由でactual Scoreへ届ける。通常Server／Web／Android runtimeとbundled package catalogは接続済みである。Serverは、管理者がWebから追加する`inku.plugin-package.v2`（MacroDefinition v2の定義、日英のnote・例・絵をまとめたJSON。絵のPNGを同梱するzipでも渡せ、入っているものはzipで書き出せる）を、形・共有coreの定義検査・例文の描画の三つの検査に通ったときだけ導入し、新しい作品のcatalogへ同梱editionより先に入れる（`PLUGIN.ja.md` §5.1）。保存済みの作品は使った定義の写しで描き直す。Androidの利用者package loaderは未実装である。macOSの設定にはpackage loaderがあり、歳時記と新名へも追従済みである。`PLUGIN.ja.md`は本節に従う現行authoring guideであり、未実装loaderやdirectory追加手順をauthorityとしてはならない。

Visible sourceの細さと大小は、同じdimensionの`SemanticRef` categoryを明示宣言したparameterへ、一意で完全なassignmentだけをbindingする。大小は既存のhead前修飾でqualified Macro headも認識する。Core由来の値はSaijiki asset metadataを持たず、元span / clause / atom / parameter / definitionへ結び、通常entity修飾として二重消費しない。Literal、外側parameter、definition-local component parameterの値はいずれも同じEmit fieldと通常lowererへ合流する。Missing / ambiguous bindingは既存上流error policy、未宣言caller factは既存lowering policyに従う。Bound parameterだけを新しいcontinuation predicateへ昇格せず、未宣言属性の自動overlay / fan-outを行わない。Source / owner integrity不良は両modeを停止する。

### 4.7 Render Engine との分離

語彙プラグインはコア語彙のマクロであり、描画コアそのものを差し替える仕組みではない。
描画コアは、より重い責務を持つ **Render Engine** として別扱いにする。

Render Engine は、`JSON Score + render options + server-owned color metadata` を受け取り、
`SVG + render metadata` を返す境界である。現行serverの`renderer.py`はdefault engineへのSVG-only互換facadeであり、
薄いadapterが検証済みScoreと解決済みoptionを1個のrequestにしてnative `inku_render` bindingを呼ぶ。

決定的な描画coreはRust crate `core/crates/inku-render`である。Serverはnative wheel、AndroidはJNI、Appleクライアント（macOS / iPadOS / iOS）はUniFFIを通して同じcoreを使う。Swift実装は単一利用者standalone hostとしてprovider、SQLite、OSのUIを所有し、ServerのDDL意味・retry判断を複製しない。Swift固有の仕様・現在の実装範囲と更新ルールの正本は[`apple/SWIFT_SPEC.ja.md`](apple/SWIFT_SPEC.ja.md)、build手順は[`apple/README.ja.md`](apple/README.ja.md)とする。共有coreの意味は本書、Swiftの仕様・履歴はAndroid同様に日本語正本と対応英語版へ記録する。

履歴、JSONタブ、CLI、ベンチマークが読む正規メタデータ形式は安定させる。`render_hash` は作品エディションIDで、SVG本文・入力文・正規化DDL・LLM応答本文は hash の主材料に含めない。

**現行形式は `rh3:<sha256>`（v2.4.5）。** 同一性は保存済み JSON Score・`render_seed`・`render_wild`・render engine の ID と版・`render_color_catalog_id` から決まる。**`render_build_number` と Score を作る側の seed（`composition_seed`。v2.8.0 までは `vary_seed`）は含めない。** build 番号は `web/BUILD_NUMBER` の中身で UI の変更でも採番されるため、**描画が 1 バイトも変わらないのにエディションIDが変わる**（偽の差分になる）。build 番号は来歴メタデータとして保持し、同一性の定義からは外す。作る側の seed は「Score が違えば ID も違う」ので冗長である。**色の表（`render_color_map`）も含めない。** 「配色を変える」と、記述の語で選んだ絵具（§3.1）は表の `recolor:` の項目だけを変えるので、ほかが同じなら、違う色の絵が同じ ID になる。系譜の札は「同じ Score と seed」と書き、同じ絵とは書かない。

> **旧形式 `rh2` の材料の鍵名は `vary_seed` のまま凍結する**（v2.8.0）。**同一性 ID の材料は名前ではない** — 鍵の文字を変えると保存済み作品の `rh2` が全部作り直しになる。値は改名後の `composition_seed` から取る。

**`render_wild` は engine 12 で材料に加えた。形式名は `rh3` のまま据え置く。** 材料が変わった以上は別の hash 空間になるが、**`render_engine_version` が同じ payload の中に入っている**ため、旧材料で計算された値は必ず `"11"` 以下を、新材料の値は必ず `"12"` 以上を含む。新旧が同じ値を持つことはありえないので、`rh4` を立てる必要はない。**この論法が成り立つのは engine 版を同時に上げたからであり、材料の追加だけを単独で行ってはならない。**

**`rh2`（v1.60〜v2.4.4）は legacy として保持し、再計算しない。** 保存済みの `rh2:` 行はそのままで、破壊的 migration は行わない（既存履歴の 64 桁 hex hash を legacy として残したときと同じ扱い）。**`rh2` と `rh3` は別の hash 空間であり、突き合わせて同一性を判定してはならない。** 起動時の backfill は `render_hash` が空の行にだけ `rh3` を書く。`render_hash_short`（末尾 4 桁）は形式によらず同じ。
外部任意コードをロードする仕組みは現時点では実装しない。まず内部境界とメタデータ記録を作り、
2つ目以降の実エンジンが必要になった段階で、配布形式・安全性・依存関係を設計する。

### 4.8 廃止

### 4.9 Reference vocabulary names

`Nature.leaves`は、共有 core の `core/crates/inku-ddl/assets/nature-leaves-v2/package.json` と PNG を持つ `inku.plugin-package.v2` の同梱パッケージである。七つの情景の語の id は YoungLeaves、Undergrowth、SummerLeaves、AutumnLeaves、FallenLeaves、WitheredGrass、WitheredLeaves。日本語と英語の主の名・別名、note、定義、例、絵を同じ資産から host へ渡す。Server は同梱パッケージを切り替えられるが消せない。保存済みの作品はその lock にある定義で再演する。`Bamboo`、`Nature.雨`、`Nature.風`は将来または説明用の名であり、現在の定義ではない。

### 4.10 名前空間の規約

定義は名前空間と id を持ち、lock と保存に使う。DDL は名前空間を書かず、`｛若葉｝` のように見える名を括弧で囲む。名は NFKC・小文字・連続空白の正規化で照合し、異なる定義が同じ名を持つと曖昧として診断する。従来の `Nature.若葉` は描画では読まず、移行の関数だけが読む。

### 4.11 自由度の境界

現行canonは「プラグインは語彙のマクロに限定する」である。自由度を広げるには別の作者裁定、schema / version、互換性設計が必要で、MacroDefinition（v1 / v2）へ暗黙に追加しない。

#### 「触れる」の形式の会計（v1.90.0）

- **得るもの:** 二つの弧が両端で接する木の葉形（vesica）のような閉じた有機的輪郭を、座標を楽譜へ凍結せず、位置・傾きの演奏揺らぎを保ったまま書ける。素描で現れた「閉じるがスタンプになる／変わるが割れる」という二律背反を、一つの観察可能な関係語で解消する。
- **失うもの:** あいだへ初めて端点一致という正確な拘束を入れる。既存の距離範囲を演奏が解決する緩い関係だけで構成された族の均質性は失われる。この対価は、閉形を書けない表現上の欠落より小さいと判断する。

直前の通常 Arc との checked `Touching` が成功し、後続 Arc の明示 Solid の塗り意図が renderer 入力で `filled=true` かつ `surface=None`、または `surface.texture=solid` として存在し、両者の演奏時の fill scope と mode が同じときだけ、後続 Arc は二つの弧を一つの閉輪郭として使う。Macro の明示 Solid は共通 lowerer により前者へ正規化され、保存済みの直接 Score は後者を保てる。揺らぎ、各自の回転、包含 Transform、反復個体、成立した関係による配置をその輪郭へ反映し、後続 Arc の解決済みの色・素材で、変更しない二本の輪郭の下に内部を塗る。塗りは全ての道具で描き、さばきの濃淡は円などの閉じた形と同じに 1 回だけ掛ける（render engine 115。それまでは水彩・オイルパステル・ペインティングナイフ・エッチングで内部が塗られず、薄い・濃いが 2 回掛かっていた）。`wash` / `none`、三日月、unchecked・不成立・省略された `Touching`、任意の重なりはこの塗りを生まない。

将来この境界を変更するproposalが検証すべき問い：
- コアのプリミティブだけでどこまで意味のある表現ができるか
- プラグインを語彙マクロに限定しても、Nature や Bamboo のような具象世界を十分表現できるか
- 拡張のニーズが「マクロでは足りない」ことを示した場合、原則をどこまで緩めるか

**原則を緩める場合も、Emacs 化を避けるための明確な線引きを維持する**。自由度を増やすときは、その自由度が失わせるものを明示し、別のschema / versionと互換性境界を作者裁定してから判断する。

---

### 4.12 未登録のプラグインとDDLの書き出し

編集中のプラグインの範囲と状態は共有 core の `inku.plugin-calls.v1` が作品の目録と有効・無効の名から解き、Web はその答えで印と理由を出す。呼出しは描画や作品の保存を行わない。

括弧の名が複数の lock に当たると `plugin_name_ambiguous` とし、候補を示す。共有診断入口は `plugin_names` に見える名・qualified id・有効状態を受け取れる。

描いた環境でプラグイン名が解決できない文は、その文だけを省略して残りを描き切る。作品全体を止めず、原文のDDLからその文を消さず、LLMに別の語で書き直させない。共有Rust（pipeline binding `explain_plugin_diagnostics`）が、compilerの解決診断と、hostの有効・無効化中のプラグイン名、作品自身の定義から、文ごとに理由を一つ返す: `plugin_not_installed`（その名前が無い）、`plugin_disabled`（導入済みだが無効）、`plugin_name_mismatch`（登録名と一致しない。同じ見出しの別名前空間、大文字小文字の違い、または編集距離が2以内で、正規化した名に共通の文字が一つ以上ある登録名を候補として一つ示す）、`plugin_version_mismatch`（同じ名前で定義の中身が違う）、`plugin_count_out_of_range`（名前は解決したが、書いた個数が語の受ける範囲の外。§4.6）。Hostは作品の診断に保存し、同じ範囲の汎用診断の代わりに表示する。

保存済み作品は使った定義の実物を持つので、プラグインを外しても再演は変わらない。保存済み作品のDDLを使う派生（DDLの編集・道具や色カタログの変更・法則の描き直しなど）も、その定義で描く。記述からDDLを書き直す派生（記述を変えずにもう一度描く・記述の編集など）は、新しい作品と同じく、今有効なプラグインだけを書き手に示し、compilerへ渡す。無効にしたプラグインは、選んだ作品から描き直しても書かれない（2026-11-05 作者の報告による修正）。環境をまたいでDDLを持ち運ぶために、作品を`inku.ddl-export.v2`（可視DDL、言語、歳時記の版（`saijiki: inku.saijiki.v5`）、使った定義とnote、書き出し元）として書き出せる。歳時記欄の無いものはv2とみなし、v2・v3の書き出しは読み込み時にDDLと定義を現行のv4へ移す。移行できない場合と未知の版は読み込まない。定義はDDLの字から探さず、作品が実際に使ったlockから選ぶ。読み込んだ定義は新しい作品だけで使い、登録済みの同名定義より優先する。導入はしない。登録済みと中身が違う、または未登録のときは、どちらを使ったかをcatalog診断（`imported_plugin_differs_from_installed`／`imported_plugin_not_installed`）で知らせる。定義はdata-onlyで、読み込み時も共有Rustの検証境界を通る。

共有 `saved_work` JSON の `work_plugin_context` は作品の `work_kind`（`new`・`legacy`・`saved`・`execution`）と、保存作品の `context_bytes` または実行中の `snapshot_bytes` を JSON 文字列のまま受ける。`legacy_bytes` は旧履歴の JSON、`manifest` は新規構成の入力、`packages` は導入済み package の `id` と `words`（各 `definition`・`summary`）、`disabled_packages`・`imported`・`language` は現在の設定である。`draw_kind` が `description` の場合は保存した config を親とし現在の定義に替える。それ以外は保存の定義・lock・compiler を使う。答えは definitions・summaries・locks・compiler・enabled・disabled・plugin_names・diagnostics と `pictures_allowed`（名前ごとの digest 一致）を返す。enabled は現在有効な語と、作品の lock が指す保存定義の和。`Nature.leaves` は同梱、目録上限の既定は64。画像の取得先やファイル読み書きは host が持つ。組み立てた `manifest` が断られた時（`unknown_color_catalog`・`unknown_canvas_format` など）は、その断りの `code` と `reason` をそのまま返す。`saved` に保存作品の context を渡すと `definition_missing`、ほかの誤りは `invalid` で、`reason` は欄の名。

Server は保存 context と実行 snapshot を bytes のまま core に渡し、見本 URL は `pictures_allowed` の許す名前にだけ付ける。Web の DDL 取り込みはログイン中の `POST /api/ddl-export/import` にファイルの文字列を渡し、core の検証と移行の結果を使う。

同じ口の `ddl_export` は `ddl`・`language`・`definitions`・`summaries`・`locks`・`exported_from` から、lock の名前と版に合う定義を重複なく選んだ `file` を返す。`ddl_import` は `text` と任意の既定 `language` を受け、DDL・plugins・names・移行数を返す。形式外の text はそのまま扱う。定義の検証で一件でも落ちた場合は全体を断り、空の note は取り込み時には空のまま保つ。新しい作品の目録が要約を必要とする時はその語の限定名を補う。既存の `plugin_calls` の入出力は変えない。

`ddl_import` は旧 `inku.history_item` と旧二本文の `inku.ddl-export.v2` も読み、保存契約の固定 Unicode White_Space 集合で本文の有無を判定する。`ddl`（無ければ `normalized_ddl`）に本文があれば優先し、なければ本文のある `expanded_ddl` をそのまま選び、`ddl_source_origin: legacy_expanded` とする。両方に本文がなければ元の `ddl` の null・空文字・空白を保持し、既存の由来も保持する。選択は trim・改行変換・Unicode 正規化を行わない。`ddl_export` は null の DDL を保持し、由来が `legacy_expanded` の時だけ `ddl_source_origin` を書き、それ以外の値は拒否する。`work_plugin_context` は保存・実行中の config の `language`、旧履歴では履歴の解決済み言語または config の言語、新規作品では入力言語を返す。

取り込んだ語の `names` は DDL 本文の言語を自動判定し、判定できない場合はファイルの言語、さらに無ければ入力の既定言語を使う。歳時記の移行と言語の答えはファイルの言語を優先する。

### 4.13 正式名と別名

v2 定義は日本語・英語それぞれの主の名と別名を持つ。名は基本語と一致できず、定義内で正規化後に重複できない。v1 の定義は保存済み作品の lock にだけ残る。v1 の digest と保存済み作品の lock は変えない。複数 lock に当たる括弧の名は `plugin_name_ambiguous` とする。

### 4.14 情景の語と物の語

物の語の層は、構図・法則・配色では定義の縦横比に合う四角として扱う。形の名は保ち、形そのものを替える法則は当てない。色は定義が色の引数を持つ場合だけ替えられる。情景の語は引き続き差し込みの形である。

情景の語は定義の中身をそのまま描く。外に添えた未束縛の位置・大きさなどはその語だけを診断付きで外す。物の語は定義の縦横比を持つ見えない四角として通常の四角と同じ位置・数・動き・大きさ・傾き・関係を解き、その輪郭の代わりに中身を描く。普通の大きさと一辺の指定は長い辺を四角の一辺に合わせ、幅と高さを両方指定したときはその値を使う。中身の位置は箱の幅と高さに対する割合、寸法は短い辺に対する割合である。線の太さと質感の細かさは箱の大きさで変えない。見た目の語は定義の引数で受けるものだけを束縛し、受けない語だけを診断付きで外す。同じ呼出しの写しは一度の展開を共有し、配置と描く揺れの種は写しごとに決まる。Score 0.23.0 の `object_templates` は四角の指示 index、縦横比と一つの中身を保持し、render engine 94 がこれを演奏する。旧 Score は従来どおり描く。情景の語の数値の範囲は本体全体に一度だけ効く。1 個なら範囲を中心から各辺 2/3 に縮めた中に本体の中心を置く。範囲に合わせて縮尺を変えないので、紙ほどの情景を上三分の一に置くと上が紙からはみ出す。複数の写しは組として配置する。2個以上を並べるときは、形と同じく範囲の中心を通り、列の向きに画面を横切る弦を個数で等分し、各区間の中心に一つずつ置く。紙を埋めるときは塗る領域に使う。情景の範囲は法則の測りや物の置き場では扱わない。本体は外に置いた同じ命令と同じに描く（描画エンジン 111）。本体の自由線は本体の他の痕と外の痕を避け、画材の混色の相手には本体の命令の色も入り、閉じた弧の対のにじみは対の塗りにだけ一度掛かる。本体は `process`（`scraped`・`reserved`・`restated`）を持てず、持つ Score は受け入れで断る。

## 5. 三層パイプライン

```
記述（自然文）  →  正規化DDL  →  楽譜（JSON Score）  →  演奏（SVG）
人間が書く          指示書を書く    compileが書き下し、    Renderer が
                    工程が書く      lowerer が構造化する   描く
```

### 5.1 各層の役割

- **記述**: 人間の層。母語の自然文で書かれる。短歌的な短さを推奨。実行仕様の一段上に立つ詩歌的な層
- **正規化DDL**: 指示書を書く工程が記述から書き起こす実行仕様（DDL を直接書く入口もある）。有効な語彙pluginはこの時点で`｛若葉｝`のような括弧の名を含みうる。compileの中のplugin展開がそれをコアDDLへ決定的に書き下し、中間フィルタとlowererはその展開後DDLを読む
- **JSON Score**: 中間の楽譜。言語非依存・機械可読
- **SVG**: 演奏の結果。一回性。記述は残り、出力は都度生まれ都度消える

**旧Stage 2（Scoreを書いていたLLM。今のLLMはScoreを書かない、§12.7）の tool schema は、プロパティの並び順ごと LLM へ渡っていた。** そのため**任意フィールドの充填率は
宣言位置に単調に従属する** — `Instruction` の `thinness` だけを 5 点振って測ると、先頭で **0%**、
14 番目（render engine 16 の宣言位置）で **18%**、19 番目で **48%**、22 番目で **83%**、末尾で **89%** だった
（異なり入力 25 件・同じ Stage 1 出力・同じ Stage 2 プロンプト・`nvidia:google/gemma-4-31b-it`。
全 5 群がそろった 21 件で対応をとった集計）。**先頭が 0% なので「意味の近い語の隣にあるのが悪い」のではない。
後ろにあるほど埋まる。** ゆえに**フィールドの宣言順は読みやすさの都合ではなく仕様である**。
順序を変えたときに版を上げる規則は本書 §2.1 が持つ。

**`thinness` は v2.9.33 で `surface` の直前へ移し、末尾は `surface` へ返した。**

**末尾の席は 1 つしかない。** `thinness` を末尾へ置いた v2.9.5〜v2.9.32 の間、`surface` は席を失って
搬送が **92% → 42%** へ落ち、**Stage 2 の出力そのものが半分に縮んだ**（出力トークン中央 172 → 94.5・
命令 2.45 → 1.43 個/回・`surface.opacity` は誰も書かないので既定値 0.28 が本番値になっていた。
168 本の実測・2026-08-02）。**「後ろにあるほど埋まる」は、後ろを譲った側が落ちることでもある。**
`thinness` 自身の搬送は 89% → 67% へ下がるが、**Score 全体を縮めない位置がここである**。

**`weight` の隣へ戻してはならない** — 語としては太さの隣だが、**位置のほうが仕様である**（隣では 3%）。
**`Instruction` の末尾は `surface` のために空けておく。** 新しい任意フィールドを末尾へ足すと同じ退行が起きる。

### 5.2 LeWittとの違い

LeWittの指示書は、実行可能な具体的指示そのものだった。inku でそれに相当するのは
**正規化DDL** であり、LeWitt が指示書を書いた地点に指示書を書く工程が立つ。

inku が LeWitt に足したものは二つある。

1. **記述者と実行者の一体化**: LeWitt は記述者（LeWitt）と実行者（職人）が
   分離していた。DDL では一人の人間の中で起きる（自分 ↔ LLM）。
2. **一段上の入力層**: 作者が書くのは指示書（正規化DDL）ではなく、その一段上の
   詩歌的な記述である。指示書は指示書を書く工程が代わりに書き起こす——作者は詩を書き、
   機械が LeWitt 流の指示に清書する。

内側から出たものが外側から返ってくる——その往復の中に、霧が払われる瞬間がある。

### 5.3 用語と層の対応表

UI の語彙ダイアログ（App Info「用語と層」）と同一内容であり、本表を単一の正本とする。

| 語 (ja) | 語 (en) | 対応する層・行為 |
|---|---|---|
| 記述 | Description | 作者が書く詩歌的な入力。作品の最上層（inku 固有。LeWitt に対応物なし）|
| 解釈 | Interpret | 記述を指示書へ読み解く**行為**（指示書を書く工程が行う） |
| 指示書（正規化DDL）| Instructions (Normalized DDL) | 解釈が生む実行仕様。**LeWitt の指示書に相当** |
| 楽譜（JSON Score）| Score (JSON Score) | 指示書を構造化した中間表現。決定的に保存される |
| 演奏（SVG）| Performance (SVG) | 楽譜を描く一回性の結果（＝draftsman の実現）|
| 詞書 | Headnote | 記述を作品の傍らに掲げ直したもの（短歌の詞書）|
| 読み取り | Reading | 言葉の読み直しから候補を作り直す操作（別の解釈）。推敲の操作としては2026-10-14に削除した（§8.4）|

---

## 6. Base Language 問題

### 6.1 問題提起

日本語と英語（他の言語）でのDDLの扱いをどうするか。

### 6.2 方針（暫定）

**レイヤーごとに言語を分ける**：

| 層 | 言語 |
|---|---|
| DDLテキスト（人間が書く層） | 実装済みは日本語・英語。追加言語は Instruction Language Registry へのsupport実装後に受け付ける |
| JSON Score（機械が読む層） | 英語キーで統一 |
| LLM（変換層） | 登録済み言語の、指示書を書く送信と補完の送信の prompt を使う |

### 6.3 設計上の根拠

JSONは「楽譜」であって「演奏」ではない。楽譜が国際記譜法で書かれていても、演奏家は自分の文化的背景で演奏する。同様に、記述は母語で、スコアは共通語で書ける。

「記述は自分の言葉でなければならない」という原則を守るため、DDLテキスト層は母語を許容する必要がある。短歌を英語で書くこともできるが、多くの人にとって母語の方が霧が払われやすい。

### 6.4 責任範囲の明確化（OSSとしての方針）

**作者（Shinichiro Oikawa）が責任を持つ範囲:**
- 日本語版DDL（Base Language として参照実装）
- 英語版DDL

**コミュニティに委ねる範囲:**
- 他言語版（中国語、韓国語、フランス語、その他）の実装
- 各言語固有の語彙拡張

**固定仕様として扱う範囲:**
- JSON Score は英語キーで統一（言語非依存の中間層）
- プリミティブ名、フィールド名は英語

### 6.5 UI表示言語と指示文言語

Web UI の表示言語と、ユーザーが入力する指示文の言語は別のメタデータとして扱う。記述タブでは指示文言語を事前選択させず、入力内容から自動判定する。日本語 UI で英語の指示を書く、または英語 UI で日本語の指示を書くことを許容する。

- `ui_lang` は画面表示・操作文言の言語であり、描画解釈の言語ではない
- `instruction_lang` はAPI互換性・再現・開発者診断のため `auto` / `ja` / `en` を持つが、通常の記述UIは常に `auto` を送る
- `auto` の場合、サーバーは入力文字列から日本語 / 英語を軽量判定し、指示書を書く送信・中間フィルタ・補完に渡す言語を決める。文字・語彙から判定できない場合だけ `ui_lang` を既定値とする
- 解決結果は `instruction_lang_requested` / `instruction_lang_resolved` / `ui_lang` として `/api/paint`、`/api/compose`、履歴、JSONタブ、保存 artifact JSON に記録する
- Webは指示書の表示欄と指示書エディタの見出しを、そのDDLの言語で「指示書（日本語DDL）」「指示書（英語DDL）」とする（以前の「指示書（正規化DDL）」に代わる）。表示欄は作品の `instruction_lang_resolved`（無ければ本文をautoと同じ規則で判定）、エディタは書いている本文をautoと同じ規則で判定する。平仮名・片仮名・漢字が1字でもあれば日本語になることを説明に書く
- これらの言語メタデータは監査・再現補助用であり、既存履歴の `render_hash` 互換性を壊さないため、現行の `render_hash` canonical payload には含めない
- 将来の他言語対応は、コア API を増やすのではなく、Instruction Language Registry に言語サポートを追加する形で拡張する

Instruction Language Registry（`inku.instruction-language-registry.v1`、共有 core の `inku-ddl`）は、対応する言語コード（`ja`・`en`）、要求できるコード（`auto`・`ja`・`en`）、`auto` の判定規則を持つ。指示書を書く送信と補完の送信の prompt と歳時記の語は、解決された言語ごとに core が持つ。中間フィルタの expander / filter と Score coerce layer は退役したので、言語ごとの marker セットは持たない。

第三者がスペイン語などを追加する場合は、JSON Score schema や renderer を変更する前に、この registry に `es` などの言語コードを足し、その言語の prompt・歳時記の語・parser の語彙を core に足す。言語固有語彙を共通コアへ混入させない。言語メタデータは `render_hash` の canonical payload に含めず、既存履歴やベンチマークのハッシュ参照を安定させる。

### 6.6 二言語並行開発の意義

日英の二言語で並行開発することは、お互いの描画結果を参照し、設計の質を上げるプロセスとして機能する：

同じ概念を日英で書いたとき、どちらかで自然でない表現が出たら、それはコアの言葉選びが偏っているサインである。両方で自然に書けるものだけがコアに残る。

**判断基準の例:**
- 「置く」⇔「place」——両方自然、コアに入れる
- 「佇む」⇔「stand still, but with presence」——英語だと一語にならない、コアではなく日本語版拡張として扱う

一言語だけで開発すると、気づかないうちに言語固有のバイアスがコアに入り込む。二言語あることで、言語非依存のコアと言語固有の拡張が自然に区別される。

### 6.7 英語の指示文経路

本節は運用面の記録であり、**英語経路が実際に何をしているか、それをどう測ったか**を残す。

Build 403〜427 の旧構成で英語の指示文経路を構造的なルーティングの先へ広げた（歴史的経緯。§6.5 のとおり旧 Stage 1.5 の展開／フィルタと Score coerce 層はその後退役し、現在は共有 Rust コアとプロンプト層で言語差を扱う）。当時の日本語と英語は Stage 1 プロンプト・Stage 1.5 の展開／フィルタ挙動・Stage 2 プロンプト・coerce のマーカー集合について別の言語ファイルを持ち、JSON Score schema・renderer・色カタログは共有していた。**言語固有の挙動をプロンプトと語彙定義の境界に留める**設計原則は現在も引き継がれている。

英語経路は語ごとの翻訳を行うのではなく、**英語固有の言い回しを保つ**ように調整してある。`before`・`after`・`again and again`・`as if`・`at once` のような時間と関係の句、`diagonal`・`same beat`・`shifted` のような構図の手がかり、そして反射・霧・道・音・群れ・透明な出来事の語は、抽象的な視覚パラメータと焦点となる出来事の手がかりとして扱う。

Build 427 は、日英で対応する 30 組のプロンプトを同じ正方キャンバスと既定の色カタログで描き、ベンチマーク履歴を保存せずに確認した。熟練者の講評では英語経路は日本語に近い品質で、**英語は color resonance がやや高く、日本語は constraint adherence と visual event の存在感がやや強い**という差だった。英語に残るリスクは**整いすぎて出来事の瞬間が背景構造へ沈むこと**、日本語に残るリスクは**静かな詩的情景を、見える出来事を担えないほど小さな痕跡へ圧縮すること**である。今後の調整は、全体の密度を上げずに焦点となる出来事の大きさ・対比・周囲の反応を強める方向で行う。

---

## 7. UI設計方針

### 7.1 反復を前提とするUI

DDLは一回で完成させない。**記述→出力→推敲**の往復を設計の前提とする。

### 7.2 画面構成（概念）

「法則から外れた」は作者が操作した句だけに示す。「参照先が動いた」の札からは「置き直す」を選べる。結び直す操作は作品の推敲に残す（§7.8）。

制作画面の左欄は入力タブを固定し、その下の入力と条件を送り、描画操作を常に表示する。記述・画像では表示中作品の記録を別の送りで出し、バッチでは出さない。

現行の参照 UI は、記述入力と解釈結果、描画キャンバス、履歴帯、推敲を制作画面に置き、保存済み作品の一覧管理は別のライブラリ画面で行う。画面を行き来しても制作中の入力・推敲とライブラリの閲覧状態を保つ。指示書を書く工程の正規化 DDL は描画完了を待たずに表示でき、保存済み作品からは DDL・Score・生成情報・系譜を辿れる。推敲は元作品との差分を派生 metadata と表示で示すが、プログラミングの diff を制作面の中心には置かない。

ライブラリの検索窓の×ボタンは検索条件を空にして入力へfocusを戻す。履歴帯のモデル表示は小さな文字で、提供元・モデル名を識別できる最小限へ短縮する（例: `SIWC GPT6.1So`、`Cl So5.5`、`Ge 3.5FlL`）。会社名や区切り・容量説明を省き、版、種類、規模、量子化の違いを残す。数値同士の境目は区切り、未知の長い名前は末尾を切らず折り返す。完全な提供元名とモデル名はtooltipで読める。

**表示の量は書き手が決める（v2.9.8）。** 画面に出す道具の数は、初めて開いた人には多すぎ、作り込む人には足りない。そこで表示範囲を 3 つのモードとして持ち、ログインユーザーごとにサーバー DB へ保存する。**シンプル**は必須のものと履歴（レールのロゴ・ユーザーメニュー・設定入口・単発の記述入力・例文・新規作成・描画操作・キャンバス・履歴）。作品ツールを隠すときは、左欄の「構図と法則を変える」と「配置を変える」も隠すが、構図と法則の記録は残す。**履歴を必須に含めるのは、描いた作品を見て失うだけの画面にしないためであり、作品を一枚もの（共有カード）として持ち出す口が履歴側とキャンバス側の 2 つとも履歴群に属するためである**（v2.13.9）。

**キャンバスのツールバーはどのモードでも残る** —— シンプルでは共有カードだけが並ぶ、**フル**は従来どおり全部、**カスタム**は必須に 7 つの表示群（画像・バッチの入力タブ・描画設定・指示書ツール・詳細ステータス・作品ツール・履歴・補助操作）を個別に足す。

**初めて作られたアカウントはシンプルから始まる。** モードが変えるのは表示層だけで、機能経路・履歴・保存データは変わらない — 隠れている道具もモードを戻せばそのまま動く。習熟度の呼び名（初心者 / 熟練者）は用いない。

**表示できない入力方式や作品タブを選んだままモードを変えたときは、単発入力またはキャンバスへ戻す。** **モードはレールのアイコンからも切り替えられ、アイコンは濃い横棒の本数でいまのモードを言う（シンプル 1・カスタム 2・フル 3）。メニューの並びもその順である**（v2.13.18）——**3 つのモードで同じ絵を出すアイコンは、どれが選ばれているかを言えない。**

**設定ダイアログにも同じ考えの 2 モードを置く（v2.13.18）。** `標準`は日々使う設定だけを出し、`詳細`は`プラグイン`・`制限値`・`未読語台帳`・`その他（サーバー）`の 4 タブを加える。**タブの名前は 1 つのモジュールが持ち、タブバーと本文の番人が同じ表を読む** ——**バーが隠して番人が許すと本文へ届かない箱ができ、逆だと押しても何も起きないボタンが残る。**詳細表示の選択はブラウザに残り、サーバーの保存データは変わらない。`制作`カテゴリの`デモ`は標準表示の通常ユーザーにも見せ、デモを開いた設定タブはユーザーごとに保存する。

### 7.3 LLM Model Inspection

推敲のモデル比較では、利用可能な LLM を明示的に選び、同じ作品から生じる、指示書を書く送信と補完の差を見る。特定のモデル名を現行契約として固定せず、実使用モデルと出力差を記録する。

### 7.4 inst. box のデザイン

**基本方針: IntelliSenseの逆を行く**

IntelliSenseは「書く前に候補を出す」ことで間違いを減らすツール。DDLでは逆に、**書き手の迷いの中に創作の瞬間がある**と考える。「置く」と書こうとして一瞬手が止まるその静止の中に、「並べる、の方が近い」という気づきが生まれる。補完候補が次々出ると、思考が候補に引っ張られて内側を見る隙がなくなる。

**採用する設計**

1. **白紙の記述エリア**: 自分の言葉で書く記述欄には補完候補を自動表示しない。短歌の原稿用紙に近い純度
2. **歳時記（Saijiki）として語彙辞書を別配置**: 記述者が能動的に参照しに行く
3. **書いた後に解釈フィードバック**: 正規化 DDL と解釈差を描画後に確認する（詳細は7.6）
4. **記述者のための書き込みは、記述ではない**: **行頭の連番**（`1. ` `01. ` `０１．` `１　` `12）` `3:`）と
**角括弧で囲んだコメント**（`[疎  紀友則 / 古今和歌集（春下）]`。半角 `[]` と全角 `［］`）は、
**作品には原文のまま保存し、描画のどの層にも渡さない**（**写生を含む**）。
記述エリアとバッチの入力欄は、その範囲の**文字の背景を灰色**にして「これは描かれない」と示す。
**規則は 1 つ**で、サーバーは `description_labels.py`、サーバーを介さない Android は同じ規則の共有 core の写し（`inku-pipeline-uniffi` の `pipeline_description`、JNI）で切るので、web・CLI・Android のどの経路でも同じに効く。両者は `server/tests/data/description-label-cases.json` の同じ例で照合する。行は `\n` だけで区切る（`\r`・U+2028 などは行の区切りではない。Web・Swift・共有 core と同じ）。
数字が番号と見なされるのは**区切り記号か全角空白が続くときだけ**で、`2026年` や `3本の線` は記述として残る。
**閉じていない `[` も記述**である（行末まで飲み込ませない）

**却下した設計**

| 設計 | 却下理由 |
|---|---|
| IntelliSense風の自動補完 | 創作の静止時間を奪う。手続き的すぎる |
| 記述欄への常時表示の候補一覧 | 自分の言葉で書き始める前に、既存語彙から選ぶ順序を強制する |

**設計の根拠**

記述者が自分の言葉から書き始められるよう、記述欄へ候補を押し出さない。一方、指示書を直接作成・編集するときは、語彙を見渡して短い指示を組み立てられるよう、歳時記を初めから表示する。記述入力と指示書編集の目的を区別し、歳時記を参照するか、閉じて書くかは利用者が選ぶ。

### 7.5 歳時記（Saijiki）

DDLの語彙辞書は **Saijiki** と呼ぶ。英語版でもこの名称を維持する。

**名称選定の根拠**

- 俳句の国際化により英語圏でも既にある程度認知されている
- 日本発のコンセプトであることを明示できる
- 英語話者にとっては "Saijiki" というボタンを開く行為自体が、異文化の視点で語彙を見る体験になる

**カテゴリ構造**

歳時記は 13 カテゴリ（かたち・てざわり・つらなり・**おもて**・さばき・きめ・ふとさ・**じ**・いろ・ゆらぎ・うごき・じゅん・こうてい）と関係（あいだ。鏡写し）に、ロード済みプラグインの語を加えて表示する。語彙の現行値は §3.1 の表と reference §1 を正とし、web の歳時記表示も同じ saijiki テーブルから配信される（v1.92: `GET /api/saijiki` + バンドル内蔵スナップショットの同期ストア）。

カテゴリ名はひらがなを採用する。漢字は硬い。ひらがなは記述の敷居を下げる。英語版カテゴリ名は forms / touches / continuity / **surfaces** / handling / fineness / widths / **grounds** / colors / movements / motions / order / processes と relations とする。

**配置方針**

- 記述欄には語彙候補を自動表示しない
- 閲覧用の歳時記はキャンバス下部のボタンから能動的に開く
- 指示書エディタでは本文の下に歳時記を初めから表示し、必要に応じて閉じられる（§7.8）

歳時記ドロワーは語彙のプレビューを示し、指示書の箱が表示され、編集可能なときは選んだ語を箱へ挿入する。読み取り専用・バッチ・編集ダイアログ表示中はプレビューだけを示す。DDL編集ダイアログ内のインライン歳時記からも挿入でき、ロード済みプラグインの名前空間付き語も表示する。v1.98当時のドロワーは閲覧専用だった。開閉トグルはキャンバス下部ツールバーに置く。

### 7.6 解釈フィードバック（Interpretation Feedback）

現行のフィードバックは、書き手の原文に対する採点ではなく、変換結果の観察面である。保存・再描画に使う一つのDDL、プラグイン警告、制限値の注記、解釈差を表示する。指示書を書く工程の結果はストリームで先に届きうるが、早く表示されることは正しさの判定ではない。

語単位の確信度、墨色による色分け、インライン英 gloss は現行機能ではなく、現在契約に含めない。読めなかった語やフォールバックは、実際に保存・返却される警告と metadata で区別する。

書き手は「自分の書いた言葉」と「LLMの解釈」のズレを見ることができる。このズレ自体が、次の記述を書く材料になる。

- 「LLMが『静かに置く』と読んだなら、次は『置く』と書けばいい」
- 「いや、『佇ませる』の方が自分の意図に近い。LLMが読めなかったということは、まだ見えていない何かがある」

どちらの反応も創作的である。**ズレが思考を生む**。

### 7.7 差分の可視化（記述の推敲過程）

推敲における新旧の差分可視化の原則（§7.2 のとおり、プログラミングの diff を制作面の中心には置かない）：

- プログラミングのdiffではなく、**文章を削ぎ落とすプロセスの可視化**として設計する
- 変更・追加が視覚的にわかる
- 推敲の痕跡として残る

7.6の解釈フィードバックと組み合わせることで、記述者は「自分が書き換えた部分」と「LLMが読み取った度合い」の両方を一画面で確認できる。

### 7.8 参照 Web アプリケーション

「配置を変える」で描けない候補には理由を示し、同じ列の描けた候補を順に残す（§12.6.3）。

位置の句では括弧の数を畳み、言葉を点線で引く。指示書で点線の付いた範囲の名前や引用の句を押すと数が開き、同じ所をもう一度押すか句の外を押すと畳まれる。歳時記の色分けから core が返す言葉の範囲を除く。句の後の札は「言葉を直した」「言葉から離れた」「まだ置いていない」。置いた句と控えのない句には状態の札を付けない。自動で置く対象があるときだけ編集欄の下に件数と、描くとその句だけを置くことを示す。札は描画を止めない。

「置きを見せる」で点は十字、範囲は枠、二点は両端を示す線に、言葉の先頭20字を添える。絵と文のどちらに触れても両方を強調する。数字が変わったら控えを破線、今を実線で示し細線で結ぶ。印を掴むとパンを止め、core の `move` で数字を直す。控えとの差は残る。「結び直す」は `bind` で今の組を作者の記録にする。「置き直す」は選んだ句か全部を読み直す。控えのない句でも両操作を選べる。 絵の表示操作で印を切り替える。「言葉から離れた」の札から結び直し、「法則から外れた」の札から合わせ直しを選ぶ。札のない句と全句の操作は作品の推敲に置く。置き直しではモデル、進み具合、停止、失敗理由を示す。

道は頂点を結ぶ折れ線で示す。線か頂点を掴むと全頂点が同じだけ動く。ラベルを取っ手から離す。

物が一つで中心が決まる数値回転には、引用のない文にも回す取っ手を出す。core の `move` で度だけを変え、「言葉から離れた」は付けない。取っ手を引きずって回した時だけ、角度を最も近い整数の度に丸め、360度になれば0度と書く。手で打った角度の小数桁と保存済みの原文はそのまま保つ。描くときに置き手を呼ぶ場合は、描く前に「LLM を呼びます」と件数を示す。

「法則が合わせた」「参照先が動いた」は状態に重ねる。「参照先が動いた」の札の操作は「置き直す」一つで、自動では置き直さない。その句の「結び直す」は作品の推敲に置く。言葉で描いた作品で保存した構図と法則の答えから測り直せるとき、作者が数字を動かした、言葉を直した、または置き直した句のうち許す差を超えたものだけに「法則から外れた」を示す。生成直後は、自動で合わせるには遠すぎた句にも出さない。「法則に合わせ直す」は選択分か全部を送信なしで目標へ戻す。自動の合わせの距離制限を外し、言葉を保ち `by: law` とする。繰り返しても変わらない。答えが無いか読めなければこの札と操作を隠す。

キャンバス上部の系譜タブは「系譜 最大世代-今の世代」と表示する。独立した作品や未保存の作品は「系譜 1-1」、作品がない時と保存後の履歴を読み込む間は「系譜」と表示する。条件の帯は条件の項目から始まる。各項目のラベルは小さなアイコン（キャンバス・モデル・色カタログ・描き方・写生・構図・筆致制限・サイズ・作成）で示し、文字のラベルはホバーの文と読み上げの名前に残す（モデルは画像のタブでは「画像モデル」）。値は文字のままなので、オン・オフを色だけで示さない。値はそれだけで読める語にする（「写生なし」「構図あり」、筆致制限は「制限あり」「制限なし」、位置の書き方は「位置は言葉と数」「位置は数だけ」。2026-12-24）。英語の帯は、よくある値の作品で幅 1440 の 2 行に収まる短い語を使う。生成情報と系譜の詳細は項目名を添えるので、今までの「オン」「オフ」のままとする。Server の履歴一覧・作品の読み出し・系譜に含まれる履歴項目の `lineage_max_generation` は、主の親の辺でつながる系譜全体で、利用者が読める節の最大の `lineage_generation` を返す。根は1で、系譜がなければ null。系譜の表示件数には左右されない。

推敲の「構図と法則を変える」（2026-11-13 に「構図の形を変える」から改めた）は、「何を変えるか」を並んだボタン（画の型・主の法則）で選び、同じ読みを使う1案または4案を描く。画の型では7形から選ぶ。主の法則では、系統（比例・均衡・律動・階調・カード）ごとに図つきの札で18の法則（B21を除く）から選び、選んだ法則の1行の説明を示す。型は親の型のまま決め（親の構図の記録に型が無ければ決めない）、親の主の法則の札に「今」の印を付ける。どちらでも、一覧の下に「変わらないもの」と「決め直すもの」を示し、一覧だけが縦に送れて、その下と描くボタンはいつも見える。読みのない親は新たに読む。言葉で描く＋構図ありへ切り替え、選んだ候補の実行を子として保存する。記述固定の作品では選べない。対象のカードの下には、対象の構図の記録の画の型・主の法則の札と命題を「今」として示し、7形の選択肢には型の小さな図を付ける（2026-11-13）。生成情報の画の型・主の法則は、作者が名指した値（`requested_form`・`requested_main_law`）に「（作者が選んだ）」を添える。

「構図と法則を変える」の「何を変えるか」には、画の型・主の法則に並んで「命題」がある（step 4c、2026-11-14）。「自分で命題を書く」は、この記述の画を画面の上でどう組むかを作者が1文（前後の空白を除いて1〜400字）で書き、1案だけを描く。「AIに別の命題を出させる」は、先に`POST /api/composition/theses`で今の命題と違い互いにも違う命題を4つ取り、命題ごとに1案ずつ、計4案だけを描く（席の名札に命題の頭を出し、描いている間もどの席がどの命題かが読める。作者の今までの作品は使わない）。どちらも実行の選択肢`composition_thesis`・`composition_thesis_source`（`author`・`proposed`）と、AIの命題では`composition_thesis_prompt_digest`を送り、型と主の法則は命題に合わせて決め直す。「変わらないもの」は記述・読み・記述が名指す物（命題が物を外すことを言っても、記述が勝つ）、「決め直すもの」は画の型・法則・物の描き方・配色。系譜の辺は`thesis_from`・`thesis_to`を持つ時「構図と法則（命題: 〈もとの頭〉… → 〈新しい頭〉…）」と読む。生成情報の命題は、命題を決めた作品（記録の`requested_thesis`）で「（作者が書いた）」か「（AI が出した）」を添える（保存の metadata の`thesis_source`）。

推敲の窓のうち、いつもLLMを呼ぶ「記述を変える」「写生なし／ありで描き直す」「構図と法則を変える」は、窓に「モデル」の行（モデル名と「変更」）を置く（2026-11-15）。初期値は窓を開いた時の`次に描く条件`の描画モデル（描画ボタンが使うモデル）で、「変更」は`次に描く条件`と同じモデル選択（LLMのモデルだけ）を推敲の窓より前に開く。選んだモデルはその窓の描画の`stage1_model`・`stage2_model`と、命題の案の`model`にだけ使い、`次に描く条件`のモデルと利用者のモデルの設定は変えない。窓を開き直すと初期値に戻る。「構図と法則を変える」は前は親の作品のモデルで描いていた。「モデルを変える」は比べるモデルを選ぶ画面のままで、「配置を変える」はこの行を持たない。

記述を読み直す推敲（構図と法則を変える・モデルを変える）の候補のカードは、番号の横に候補の構図の記録の画の型・主の法則の札を、その下に命題（2 行まで）を示す。対象と違う札は強調の色で示し、title に対象の値を出す。構図なしに落ちた候補は「構図なし」の札とする。カードに載せた時の覆いは、指示書の前に命題の全文と理由を示す。ほかの推敲（色・配色・支持体・てざわり・配置）の候補は親の記録を引き継ぐので、札も命題も出さない。どの推敲でも、候補を押すと対象と候補が同じ大きさで左右に並び、それぞれの画の下に候補の名（色カタログ・モデル等）と、記述を読み直す推敲では札・命題・理由を示す。並べたまま「この候補を選ぶ」（選ぶと「選択中」、保存した候補は押せない「保存済み」）で選べ、前後のボタンと左右の矢印キーで隣の候補へ移る。端の候補では、その先のボタンを押せない（2026-12-24）。種は、案ごとに違うものだけを一覧のカードに出す。並べる状態は推敲の `previewId` だけで持ち、もう一度押すか「一覧へ戻る」で一覧に戻る。系譜のカードの読み上げと作品の詳細の「派生」は、`composition_form_change` の辺が `form_from`・`form_to` を記録していれば「構図と法則（画の型: 帯 → 格子）」のように両方の型の名を、`main_law_from`・`main_law_to` を記録していれば「構図と法則（主の法則: 黄金分割 → 漸進）」のように両方の法則の名を添える（種類の名は 2026-11-13 の step 2 で「構図の形」から改めた）。カードの上の札は種類の名のままとする（2026-11-13）。

情報ダイアログの「ライセンス」から「第三者ライセンスを表示」を開く。Swift版と同じく、左の分類された一覧で項目を選び、右で版・ライセンス・入手先と、選択・コピーできる通知全文を読む。Webに同梱されたMIT通知と、実行中のServerに同梱された配布通知・UniDicを含む辞書・フォントの通知を表示する。コンテナ専用のSQLite・CPython・Rust通知は、そのServerに実在する場合だけ表示する。一覧の片側が取得できなくても他方は読め、取得失敗と再試行を表示する。狭い画面では一覧を本文の上へ置く。通知の閲覧はログイン不要で、本文をHTMLとして実行しない。子ダイアログ内でTabを循環させ、Escapeまたは閉じる操作で情報ダイアログの入口へフォーカスを戻す。

本節は**参照インターフェースが実際に何を提供しているか**の記録である。概念ではなく運用の面を持つ。

Web実装では、`+page.svelte`をroute composition shellとし、route lifecycle、画面構成、history／lineageのcross-owner action、短い表示用projectionとowner配線を保持する。Session、単一作品、Batch、Demo、履歴／系譜、Canvas viewport、推敲、Settingsはrouteごとに1個のownerが可変stateと非同期identityを持つ。1回のPaint、履歴保存／再演、推敲候補の計画と適用は、解決済みinputと名前付きcapabilityだけを受けるstateless operationへ分ける。CanvasとSettingsのfocused viewは表示とlocal draftを所有するが、domain state、transport、request serialization、追加のawait境界を複製しない。作品を切り替えた後に古い非同期結果が戻っても、runまたはtarget identityが一致しない結果は現在画面へ適用しない。

短い英語のタブ・ボタン・ラベルは `docs/i18n/glossary.md` の対応表と `web/src/lib/i18n/GLOSSARY.md` の文体規則に従う（2026-08-17 に対応表を前者へ統合した）。後者の規則を `npm run lint:i18n`（v2.7.1）が強制する。狭い画面や文字の拡大時には Canvas のタブと作品条件を折り返し、項目名と値のまとまりを保つ。左パネルもビューポートに合わせて伸縮する。

Web アプリが現行の参照インターフェースである。v1.72 で推敲とモデル比較を一級の制作面にした。**1 回の推敲で選べる介入はちょうど 1 つ**であり、系譜の各辺は 1 つの原因に帰属できる。言葉によるタッチと読み取りの変更は2026-10-14に廃止した（§8.4）。

変奏（強度と変奏 seed で選ぶ推敲要素）は 2026-10-04 に廃止した（§12.13）。選んだ推敲要素はブラウザが記憶する。

読み取りの変更は、同じ記述から候補ごとにStage 1を呼ぶ旧操作だった。旧作品の `interpretation_seed` と `reinterpretation` の辺は記録として残す。配置の1案または4案は選択・保存の手順を共有する。

選んだ推敲候補の保存は、自動でスターを付けずに通常の履歴へ入れる。保存操作は未保存・保存中・保存済みを区別し、保存済みの候補は二度保存できない。候補生成中は他の生成・描画操作を止め、3 秒後に共有の停止操作を出す（要求の中断で裏打ちする）。進捗の文言は実際に行っている作業を名指しする。モデル比較の候補は画像のホバーで正規化 DDL を出す。

描画 seed は JavaScript 安全な乱整数で、初回生成から候補・履歴・再演まで持ち回る。変奏 seed は 2026-10-04 に廃止し、保存済みの値は読むだけにした（§12.13）。旧タッチ候補は言葉から64 bitのseedを決めたため、保存値には2^53を超えるものがある。JSONの `render_seed` と `composition_seed` は10進文字列で返し、要求は数値または10進文字列を受け付ける。

色カタログの推敲は DDL・Score・キャンバス・配置 seed・描画 seed を固定したまま親と異なるカタログを当て、対象作品の色カタログを除く全色カタログの候補をカタログ一覧の順に 1 案ずつ描く（案数の指定は使わず、LLM を呼ばない）。色以外のすべての推敲は、次回描画の操作ではなく**表示中の親作品の実効カタログとキャンバスを継承する**。色の辺は `catalog_change` を使い、前後のカタログ ID を記録する。

「配色を変える」（2026-10-14 作者）は同じ色カタログの中で色の割当を入れ替える独立した作品編集メニューであり、色カタログの変更とは分ける。作品タブの「推敲する」と系譜のメニューでは「色カタログを変える」の次に置く。開くと最大8案を描き、「次の8案」は未提示の次の候補がそろった時点で表示をまとめて切り替える。前の候補と選択は持ち越さず、表示は最大8案のままとする。描くのに失敗したり止めたりした組は、次に押した時に同じ組から描く。そろって表示した組だけを提示済みとする（2026-12-24）。元作品で使っているカタログ内の色への順序付き割当を重複なく列挙し、元と同じ割当を除く。提示の順は、割当の辞書順の番号を黄金比に近い刻み（全体の数と互いに素）で全体に散らし、作品の識別子から決めた出発点から並べる。辞書順のままでは、最初の案が最後の色だけをパレット順に回し、回り終えて一つ前の色を進めていた（2026-10-14 作者の指摘）。記録する候補番号はこの提示の順の番号で、それより前に保存した子の番号は辞書順の番号である。作品ごとに次の番号を保ち、組み合わせを使い切ったら残りだけを提示して止める。DDL・Score・キャンバス・配置 seed・描画 seed・描画上限は親作品のものを使い、筆致制限を外すは今回の選択を使う。LLMは呼ばない。選んだ候補だけを `color_arrangement_change` の子として保存し、記録には候補番号と色カタログ（`color_arrangement_index`・`catalog_id`）を、色の割当は子の配色の表に残す。保存時はServerが親から描き直して記録も作り直し、送られた記録は使わない（2026-10-17 作者）。候補と差し替えの規則は共有core（応答schema `inku.saved-variants.v1`）が持ち、Server・Android・Swiftは同じ規則を呼ぶ（2026-10-17）。保存時と再演時もその割当を読み、退役・改名されたカタログの作品でも自身の色の記録を使う。候補の保存・破棄と未保存のまま閉じない約束は、他の推敲ダイアログと同じとする。

「支持体を変える」（2026-10-14 作者）は、作品の支持体（じ）だけを、その作品が使っていない支持体に差し替える独立した作品編集メニューであり、「配色を変える」の次に置く。開くとすぐ、歳時記のじの順に、支持体を指定した作品では残る6案、指定のない作品（地が `plain`）では7案を描く。保存済みScoreの `canvas.ground.material` だけを差し替えて描く。指示書の地の文はScoreへ素材の名だけを届けるので、これは指示書の地を替えて描いた地と同じになる。配置・色・タッチ・キャンバス・seed・描画上限は親作品のまま保ち、筆致制限を外すは今回の選択を使う。LLMは呼ばない。指示書を組み直さないのは、種の角度が文書全体から引き直され、地の外も動くからである。選んだ候補だけを `ground_change` の子として保存し、新旧の素材を記録する。子の指示書は地の文を新しい支持体の一文に差し替え、地の文が無ければ先頭に足す。足す一文の言語は作品に保存した指示言語とし、それが無ければ指示言語の共通の判定で決める（2026-10-17 作者）。候補と差し替えの規則は共有core（応答schema `inku.saved-variants.v1`）が持ち、Server・Android・Swiftは同じ規則を呼ぶ（2026-10-17）。保存時はServerが親から描き直し、送られたScoreや指示書は使わない。候補の保存・破棄と未保存のまま閉じない約束は、他の推敲ダイアログと同じとする。

「てざわりを変える」（2026-10-14 作者）は、作品の文のてざわり（歳時記のてざわり：銀筆・鉛筆・ペン・チョーク・オイルパステル・ガッシュ・水彩・油彩・ペインティングナイフ・エッチング・デジタル・製図ペン）だけを別の筆記具に替える独立した作品編集メニューであり、「支持体を変える」の次に置く。ダイアログのラジオで「すべての文を同じ筆記具にする」（既定。案ごとに1つの筆記具を全文に当て、全文がすでにその筆記具である筆記具は出さない）か「文ごとに違う筆記具にする」（文ごとに今と違う筆記具を引く）を選ぶ。開いただけでは描かない。「4案を作る」を押すと選んだ方式で4案を描き、もう一度押すと並んでいる案を捨てて新しい4案に替える（2026-10-14 作者）。替えられる文は、図形を頭にし、筆記具を並びで決めていない文である（プラグイン語の文は替えない）。保存済みScoreの各命令の `weight` を、その命令の元の文（`owner.instruction_index`）に当てた筆記具に差し替えて描く。ある命令の筆記具を替えても他の命令の線は動かない。当てる筆記具は歳時記 v5 の12語から選ぶ。製図ペンに替えると Score は必要に応じて 0.27.0 に上がる。濃い・にじみなど製図ペンが外す語のある文は理由付きで対象外にする。保存済みScoreが旧い6つの値（§3.3）で描いた文は、その値を歳時記 v2 の名で今の筆記具として示し、旧い値を新しく当てることはない。新しい5つの値を当てると、それより前の版のScoreは0.24.0に上がる。0.20.0より前のScoreでは、線を閉じた形の輪郭の最も近い点へつなぐ今の決まりに替わる（2026-10-31）。配置・色・支持体・キャンバス・seed・描画上限は親作品のまま保ち、筆致制限を外すは今回の選択を使う。LLMは呼ばない。子の指示書は共有coreの `saved_variants`（`inku.saved-variants.v1`）の `tool_plan`・`tool_render` が、その中の `retouch`（応答schema `inku.touch-change.v1`）で書く。`retouch` のJSON入口（UniFFI・JNI・Pythonの `pipeline_retouch`）は呼ぶhostが無いので消した。文に書かれたてざわりの語は新しい語に置き換え、語の無い文（既定のペンで描かれる）には新しい語を図形の名の直前に書き足す（`チョークの円`、`chalk circles`）。coreは書き換えた指示書を読み直し、頼んだ文が頼んだ筆記具を読み、他の文が元のまま読めるときだけ答える。読めない案は出さない。どちらの方式でも、読み直せた案の順は保ち、足りない分は未試行の組み合わせから補う。「文ごとに違う筆記具にする」では最初の候補を含めて最大32案を検証する。4案そろう前に候補が尽きるか検証の上限に達したときは、それまでに確認できた案だけを示す。選んだ候補だけを `tool_change` の子として保存し、方式（`tool_mode`）、文ごとの筆記具（`tools`）と替わった文（`changes`）を記録する。候補と差し替えの規則は共有core（応答schema `inku.saved-variants.v1`）が持ち、Server・Android・Swiftは同じ規則を呼ぶ（2026-10-17）。保存時はServerが親から描き直し、送られたScoreや指示書は使わない。候補の保存・破棄と未保存のまま閉じない約束は、他の推敲ダイアログと同じとする。

携帯端末で使う共通 core の選択規則（共有例は `fixtures/phone-series-choices.json`）。

- `saved_variants.color_choice` は、親の Score・SVG・配色・カタログ・描画の種から、地と描いた色名を決める。端末は系列で使用済みのカタログを除き、一覧順のカタログに、親の子で使用済みの配色を除いた先頭 8 件までを頁順に続ける。親を含む系列の配色を `taken` に渡す。親の種で各配色を解決し、地と描いた色の平均に半分ずつ重みを置いた OKLab 距離で、既出・選択済みの最も近い案から最も遠い候補の ID を順に返す。描いた色がないときは地だけを比べる。同点は入力順。残り枠が未選択の種類数以下なら、その種類から選ぶ。
- `saved_variants.uniform_tool_choice` は種 0〜31 の順に全ての文を同じ筆記具にする案を調べる。端末が親の子から集めた使用済みの筆記具と重複を飛ばし、指定数（通常 3、最大 4）に達するか、案のない種で止まる。親は一度だけ読み、同じ筆記具の検証結果を再利用する。
- `saved_work.instruction_sections` は空でない節名を指示書順に一度ずつ、対応する言葉を記述順に UTF-16 の半開区間で返す。書記素数の多い言葉、番号の小さい節、指示書順を優先し、範囲は重ねない。末尾の ASCII 数字が 2 以上なら番号とするが、番号なしの節がなく、記述に番号ごと現れる場合はそのまま探す。大小文字と正準等価な表記を同一視し、ASCII 英数字の連続の途中では区切らない。

キャプションの表示可否はユーザーごとに永続する。前後の移動は、推敲ダイアログを開いたまま対象作品だけを変える。

調整候補は**生成元の作品が所有する一時状態**であり、履歴・系譜・移動から作品を明示的に選ぶか、新しい生成や DDL 描画を始めると消える。未保存の候補がある間は推敲ダイアログを閉じられず、保存または破棄を選ぶ。候補の描画中もダイアログを閉じず、外側または Esc で閉じようとすると、停止してから閉じるよう知らせる。描画中と未保存の候補がある間は × を出さず、タブを閉じる・再読み込みする時も確認する。対象が変わると、対象が所有するモデル比較結果・読み取り差分・再演エラー・中間系譜の通知・系譜取得状態も戻る。実行中のモデル比較は中断し、系譜要求は最新のものだけが表示を更新できる。

Web UI は直接的な操作ラベルを保ち、仕様の側は音楽のメタファーを保つ — 演奏は「タッチ」、構成は「配置」、解釈は「読み取り」として表示する。モデル比較は、作品編集メニューの `モデルを変える` から開く専用のビュー（ダイアログ）で、judge 値を表示しない。最大4つのモデルを明示的に選び、選んだ各モデルを全ての送信に使う。一部の送信のモデルを固定する比較は行わない。対象作品が使ったモデルは選べず、過去の作品で指示書のモデルと補完のモデルが異なる場合はどちらも選べない（モデル選択画面の浮動ツールチップは 2026-11-12 に全廃し、ボタン内の状態表示で示す。§8.4）。未選択の代替モデルを走らせることはない。対象を変えると古い比較結果を消し、実行中の比較を中断する。描いた結果は色カタログを変えると同じ候補として並び、`+` で選んだものだけを保存する。保存した候補は実際に使ったモデルを`stage1_model`・`stage2_model`の両方の鍵へ記録する。過去の作品のモデル記録は書き換えない。

作品タブのキャンバス右上に重ねた「推敲する」と系譜カードは、同じ作品編集メニューを提供する（「推敲する」は 2026-11-05 作者の指示でタブの行から移した）。軽い順に3つの群に分けた10項目とし、群ごとに小さな見出しと区切り線を置く — 「色と質感」（色カタログを変える、配色を変える、支持体を変える、てざわりを変える）、「形と指示書」（配置を変える、指示書エディタ）、「記述から描き直す」（記述を変える、構図と法則を変える、写生なし／ありで描き直す、モデルを変える）の順とする（2026-10-18 作者。それまでは群に分けず、配置を変えるを先頭にしていた。2026-11-13 に作者の判断で「取り合わせ」と、群「AIに任せる」の「AI自動推敲プロセス」を削除した。「削除した自律推敲の記録」を参照）。いつもLLMを呼ぶ項目（記述から描き直すの4項目）には小さな「LLM」の印を付ける。配置を変えると指示書エディタは、指示書に穴が残るときだけ補完でLLMを呼ぶので印を付けない。見出しは操作の対象でなく、矢印キーは項目だけを移る。メニューを開くだけでは描画・保存を行わない。「推敲する」は保存済みの表示中作品を対象とし、未保存プレビューでは保存を案内する。DDL直接生成作品では、記述を変える・構図と法則を変える・写生なし／ありで描き直す・モデルを変えるを出さない。「描画パラメータの編集」は、描いていたタッチと読み取りを2026-10-14に削除したので、項目ごと無くした。配置を変える、モデルを変えるは、対象作品の既存の推敲workspaceを開き、比較のロジックを複製しない。「配置を変える」は独立したダイアログで「原理に沿う／偶然に委ねる」を選び、1案または4案を明示的に描く。開くだけでは描かない。色カタログを変えるも独立したダイアログで、開くとすぐ、対象作品の色カタログを除く全色カタログで同じScoreを描いた候補をカタログ一覧の順に並べる（LLMを呼ばない）。モデルを変えるも同じ形のダイアログで、選んだモデルで描いた候補を並べ、描いている間は候補ごとの進み具合を示す。モデルを変えるの候補は、2026-11-13 から構図と法則を変えると同じ道で描く。対象の作品のパイプラインを fork し（`save_history: false`、`derivation_kind: model_comparison`）、対象の作品を描いた時の描き方（言葉で描くか型で描くか、写生、構図のあり・なし。入力の欄の今の値ではない）で描く。選んだ候補は `POST /api/pipeline/executions/{execution_id}/save` でその実行のまま子として保存するので、子に構図の記録が残る。保存の口は、実行の `derivation_kind` が要求と違えば 422 `invalid_candidate`、親が合わなければ 422 `candidate_parent_mismatch` で断り、metadata（`comparison_mode`・`compared_model`・`stage1_model`・`stage2_model`）は実行の設定から作る。記述が錠の親からの fork と保存は、構図の形と同じく 409 で断る。生成の数は、描いた候補ごとに数える（それまでは保存した候補だけを保存の時に数えていた）。これらのダイアログも、候補の保存と破棄、未保存の候補がある間は閉じない約束は、配置を変えると同じとする。記述と指示書の編集は対象作品から初期化したダイアログを開き、描画は `description_edit` または `ddl_edit` の子を保存する。保存せず閉じると入口の作品または系譜へ戻り、入力中の記述を置き換えない。子を保存した後は系譜で最新の子とその祖先を表示し、他の保存済みの枝も保持する。最新の子は品質順位を意味しない。推敲のビューはパネル配置を保ち、旧「手動推敲」モーダルにメニュー項目は無い。推敲マークは旗のアイコンと「推敲マーク」の名称で示し、編集操作（宝石のアイコン）と区別する。印の付いた作品の旗は中を塗り、無い作品は線だけにする。推敲マークで絞り込むボタンも同じ旗とする（2026-12-24）。保存値 `for_revision` の意味は変更しない。

主要な UI 領域:

- **App rail**: 開閉トグル・ユーザーメニュー・プロフィール・設定・言語とテーマの操作を持つ小さなナビゲーション。「使い方」（アイコン `rail-help`、ツールチップの切替と設定の間、どの UI モードでも出る）は利用者向けの使い方を表示言語のページ（`/help/ja/web.html` または `/help/en/web.html`、他の言語は英語）で新しいタブに開く。「inku-langについて」の窓にも同じリンクを置く。使い方の HTML は `docs/help/` の md の元から `docs/help/tools/build.mjs` が組み、Web の build と dev の前に `web/static/help/` へ書き、`/help/` で配る静的なページである（git に入れない）。同じ物を GitHub Pages（`https://oikawas.github.io/inku-lang/help/`）にも出す
- **入力パネル**: 記述・画像・バッチの各モード
- **DDL 表示／編集**: 描画の流れにはDDLを一つ表示し、語のハイライトと`DDL から描画`を備える。単一表示でDDLと系譜対象があり、生成・デモ・グリッド処理中でなければ箱を直接編集できる。本文のない作品では再描画を無効にする。箱と、行番号・インライン歳時記・短い構文ガイドを持つDDL編集ダイアログは共通の編集欄を使う
- **Canvas パネル**: SVG 表示・ズーム・パン・出力タブ・作品条件ヘッダ・下部の作品操作と書き出し。Webのズームイン／アウト（ボタン・ホイール・キーボード）は、表示エリアの中心にある作品の位置を基準とする。パンした後もその位置を保ち、全体表示の倍率を通過しても中央へ戻さない。明示的な全体表示は作品を中央へ戻す。
- **履歴ストリップ**: 最近の作品・ホバーのメタデータ・スター印・ページング。**サムネイルの下に添える情報は読み手が選ぶ** —— 世代・モデル・engine バージョン・ファイル容量から最大 3 つで、**0 個も選択可能**（何も選ばなければ絵だけが並ぶ）
- **ライブラリ**: 大きな履歴ビュー・ごみ箱・復元・完全削除・スターのフィルタ・**共有のみのフィルタ**・作品ごとの共有。共有ダイアログは二つの部分からなる。「グループ共有」は作品の共有先グループに閲覧だけを許し、編集権限は渡さない。「個別共有」は宛先（利用者／グループ）と権限（見られる／編集できる。編集できるは星・ごみ箱・削除も許す）を選び、いま誰に渡っているかを一覧して、それぞれ「外す」で外せる。**他人から共有された作品には印を出す** —— 人が選んで消す画面なので、印が無いと他人の作品が自分のものと同じ見た目で並ぶ。**宛先は自分と同じ組織グループの人を名前で選べ**、候補を取れない利用者は id を直接入力する（全員の名簿は開かない）
- **設定モーダル**: 表示・制作・接続と管理・拡張と詳細の4群、15ページ。見えるページは権限と標準／詳細の選択に従い、見えるページの無い群は見出しも出さない
- **確認の窓**（2026-12-24）: 見出し・文・ボタンを持つ共通の1つの窓で、ほかのどの窓よりも前に出る。ブラウザ標準の確認は、ページの再読み込みとタブを閉じる操作のほかでは使わない。開くと「キャンセル」にフォーカスが入り、閉じると元の所へ戻る。Escape と窓の外側を押すのは「キャンセル」と同じで、確認の窓だけを閉じ、後ろの設定・ライブラリ・エディタなどはそのまま残す。知らせるだけの窓は「OK」だけを持ち、キャンセルを置かない。消す操作の文は、元に戻せるかどうかと、一緒に消える物を言う。ごみ箱からの復元は確認しない。「記述を変える」などの窓から描く時に、その途中の確認を断ると、窓と入力した文は残る。残る方のボタンは、書きかけの確認では「書き続ける」とする
- **例文**（2026-12-26 作者）: 記述タブの見出しの右、「新規作成」の左隣の「例文」で、例文の一覧の窓を開く。日本語と英語をタブで切り替え、画面の言語のタブを先に置いて初めに開く。文を選ぶと「新規作成」と同じく新しい作品になり（親は無く、次に描く条件とモデルは「描画デフォルト」に戻る）、その文が記述の欄に入る。描き始めない。例文のままの記述は書きかけに数えない。書きかけの確認を断ると、窓も作品も文もそのまま残る。シンプルでも出す。例文は利用者ごとに Server が持ち、設定の「例文」（制作の群）で、日本語と英語のそれぞれを書き換え・追加・削除・並べ替えして「保存」で保存する。各言語 10 件まで、1 件 4,096 字までで、前後の空白を除き、空の欄は保存しない。全部を消した言語は空のままにする。「初期の例文に戻す」は言語ごとで、これも「保存」で効く。初めの例文は日本語 10 件・英語 10 件で、互いの訳ではない。変えていない言語は保存せず、配布物の例文に従う。保存で送るのは変えた言語だけで、別の窓で保存したもう一方の言語はそのまま残る。初めの例文・上限・正規化は共有 core（`settings_defaults` の `example_descriptions` と `normalize_example_descriptions`）が持ち、API は `GET`／`PUT /api/auth/me/example-descriptions` である（`PUT` で省いた言語は変えず、null は初めの例文に戻す）。自動で描き続ける「デモ」とは別の機能である
- **操作の失敗**（2026-12-24）: 指示書の補完候補への答え（採用する、保存済みを保つ）と、中断した処理の取り消しが失敗した時は、押したボタンのそばに理由を出し、もう一度押せるようにする。スター・推敲の印・グループ共有を保存できなかった時は、印を元に戻し、「作品を変更できませんでした」の窓で理由を出す。共有ダイアログの中では、その中に出す。ダーク／ライトモード・ツールチップ・保存先フォルダを保存できなかった時は、変える前の設定に戻し、「設定を保存できませんでした」の窓で理由を出す。詞書の表示・向き・位置と作品名の自動付けは、選んだまま残し、同じ窓で、読み込み直すと前の設定に戻ることを伝える。次に保存できるまで、同じ設定では 1 度だけ伝える。デモの設定（読み込めなかった時を含む）と、モデル比較で選んだモデルも同じ扱いとし、デモの周回が自分で行う保存と、一覧から消えたモデルの整理では伝えない。コピーのボタンは、コピーできなかった時に「コピーできませんでした」と出す
- **届かなかった停止とログアウト**（2026-12-24）: pipeline の描画（単発・画像・画像フォルダ・指示書・推敲の候補・置き直し）は Server が進めるので、停止が届かないと、残りの LLM の送信と描画が続きうる。停止の送信が、届かないか 5xx で終わった時は、「停止がサーバーに届きませんでした」の窓で、続いているかもしれないことを伝え、「もう一度停止する」で送り直す。届くまで繰り返せる。1 度の停止で止めた候補が複数でも、窓は 1 つとする。記述バッチは、停止の後のバッチの終わりの記録が届かなかった時に同じ窓を出し、送り直しでは、そのバッチの動いている行を `GET /api/pipeline/activity` から探して止める。Server が 4xx で答えた時と、ログインが切れた時は出さない。ログアウトの送信が届かなかった時は、画面を消してログイン画面を出し、このブラウザにログインが残っていることと「もう一度ログアウトする」を出す。401 は既に切れた印なので、届いたと見る。届くか、誰かがログインすれば消える
- **ブラウザに残す物と利用者**（2026-12-24）: 利用者の書いた文・フォルダとファイルの名前・保存先を含む物は、利用者の id ごとに分け、本人のログイン中だけ読み書きする。バッチの失敗の一覧、画像フォルダの履歴、保存先フォルダ、透かしの作者名、指示書の下書き、アニメーションの前回の設定がこれに当たる。見た目と書き出しの形式の好みは、ブラウザごとのままとする。分ける前の記録は誰にも見せない。失敗の一覧と保存先フォルダは消し、画像フォルダの履歴は、Server の一覧（`GET /api/pipeline/batches`）で本人のバッチと分かった物だけを本人へ移す。残りの履歴と作者名は、ほかに写しが無いので、見せないまま残す
- **書きかけの確認**（2026-12-24）: 人が書き換えて、まだ作品にも下書きにもしていない文が消える操作の前に、確認の窓で聞く。見るのは記述・指示書の箱・画像の来歴・バッチの記述と、選んでまだ描いていない画像・フォルダで、前後の空白だけの差、空にした欄、プログラムが入れた文、「バッチ記述履歴」にある文では聞かない。聞くのは、別の作品を開く操作（履歴ストリップ、キャンバスの前後・最新・最古、矢印キー、ページ送り、ライブラリ、系譜）、「新規作成」、「例文」から文を選ぶ、指示書エディタを閉じる、「記述を変える」の窓を閉じる時と、書きかけを置き換える描画を始める時（「指示書を新規作成」からの描画、「この記述から描き直す」、デモ、バッチの開始・再開・失敗分の描き直し、画像フォルダの描画）、「バッチ記述履歴」を選ぶ時である。画像を選び直す操作は、置き換えの指示なので聞かない。断れば、作品も選択も文もそのまま残る。捨てて移れば、続けて見て回る間は聞かない。1 つの操作で確認を 2 つ続けて出さない。「新規作成」でバッチの再開の確認が出る時はそれだけを聞き、画像の送信の知らせや、画面比のはめ込みの確認が出る時は、その文に消える書きかけを添える。指示書エディタでは「下書きを保存して閉じる」も選べ、保存済みの下書きと同じなら聞かない。人が始めたのでない表示の切り替わりでは聞かず、書きかけの欄を書き換えない（「記述を変える」などの窓から描いた子の表示、画像フォルダの結果の追従、描いている間に別の作品を開いた後の失敗、描いている間に書き足した記述）。表示中の作品をごみ箱へ移した時は隣の作品を出すが、書きかけがある時は出さず、文だけを欄に残す。その文はどの作品にも属さず、次に描くと親のない新しい作品になる。ログアウトの前にも聞く（設定の「例文」に未保存の変更がある時も）。ページの再読み込みとタブを閉じる操作では、ブラウザ標準の確認を出す。書きかけの欄があるか、開いている指示書エディタ・「記述を変える」の窓に書き換えがある時（これまでどおり、推敲に未保存の候補がある時も。設定の「例文」に未保存の変更がある時も）だけで、デモの間は出さず（「例文」の未保存の変更だけは、デモの間も出す）、ログイン画面では、次の項で残した書きかけがある時だけ出す。アプリが自分で行う再読み込み（バックアップからのリカバリの後）と、ChatGPT の接続で Mac の補助アプリを開く操作では出さない。リカバリは、始める前の確認の窓で、書きかけが残らないことを伝える
- **ログインの期限切れと書きかけ**（2026-12-24）: 自分のログアウトでなくログインが切れた時は、書きかけ（上の項で見る物、描き始めていた文、開いている指示書エディタの編集、開いている「記述を変える」の窓の文、設定の「例文」の未保存の変更）と、人が変えた次に描く条件（4 つの入力タブ）を、利用者と結び付けてページの中にだけ残す。ブラウザの保存領域と Server には書かない。画面からは、誰の物もすべて消してからログイン画面を出し、書きかけが残っていることだけを、中身と名前を出さずに伝える。同じ利用者がログインし直すと、最新の作品でなく書きかけの元の作品を開いて戻す。次に描く時の親、作品名の対象、指示書の比べる元も元のままで、「新しい起点にする」の後だったなら親を付けない。元の作品が開けない時は、文だけを戻し、親を付けない。「記述を変える」の窓は、筆致制限とモデルの選択と一緒に、開いたまま戻す。条件だけが変わっていた時も戻すが、書きかけとは呼ばず、ログイン画面の知らせも再読み込みの確認も出さない。座標の扱いは設定の値を使う。推敲の未保存の候補は戻さない。別の利用者がログインした時、自分でログアウトした時、書きかけが無い時は、残さず最新の作品を開く
- **左のレール**（2026-12-24 作者）: ボタンはロゴと言語も含めて一辺 30px の四角、中のアイコンは 20px（ロゴは 22px）とする。レールを伸ばすと四角が行の幅まで伸び、アイコンの位置は動かない。開いているメニューと設定は、主の色の枠と地で示す。絵の上に浮く道具は丸、アプリの操作は四角とする。
- **閉じる ×**（2026-12-24）: 窓と引き出しの × は、枠の無い一辺 30px にどこでも揃える。絵の上に浮く系譜の全体図と全画面表示の × は丸のままとする。
- **ツールチップ**（2026-12-24）: 画面の端やパネルの縁で切れず、開いている窓の前に出る。ポインターを置いた時と、キーボードでフォーカスを移した時に出る。ボタンを押す・スクロールする・ボタンが動くか消えると消える。押した結果で文が変わった時（「コピーしました」）は、その文で出し直す。入らない側には出さず、反対側へ回す。レールの「ツールチップを非表示」は、設定・ライブラリ・推敲・すべての窓の中でも効く。履歴ストリップのサムネイルに出る作品の説明は、ツールチップではないので残る
- **歳時記ドロワーの見本**（2026-12-24）: 見本の枠の高さは初めから決まっていて、どの語に触れても下の語の一覧は動かない。枠に入りきらない長い説明は枠の中で送る

ライブラリの行内の削除は、一覧表示と、系譜ごと・記述ごとのカードに置く。時系列のサムネイルのカードには置かず、作品を選んでまとめてごみ箱へ移す。ごみ箱へ移す操作はどこでもごみ箱のアイコン、戻せない完全削除は右下に × の付いたごみ箱のアイコンとし、2 つを取り違えないようにする（2026-12-24 作者）。サムネイルのカードには共有設定を出さない。共有設定は作品のプレビューと一覧表示から開ける。

表示中作品のモデル・色カタログ・キャンバスは上部の作品条件ヘッダに示す。スター・共有マークと書き出しなどの作品操作はキャンバス下部に置く。

下部の履歴ストリップの絞り込みボタンの右に検索窓を置く（2026-10-16 作者、2026-10-18 にキャンバス上部バーの「系譜」タブ右隣から移した）。UUIDは前方・後方・全文一致、作品名と記述は部分一致、描画ハッシュと記述ハッシュは前方・後方・全文一致で照合し、大文字小文字は区別しない。`%` と `_` は文字どおりに扱う。作品ID（UUID）の全文を入れた場合は、そのIDの作品だけを返す。ハッシュはversion接頭辞の有無を受け付ける。結果は同じ履歴ストリップへ表示し、ページ移動にも同じ検索を適用する。検索や印の絞り込みに一致する作品が無いときは、履歴ストリップを消さずに「候補無し」の空のサムネイル枠を1つ置く。結果を待つ間は同じ枠に「検索中…」を出し、サムネイルの列はそれまでの最も高い高さより低くしない（2026-10-18 作者、キャンバスの比率を動かさない）。検索入力や絞り込みだけでは表示中の作品を切り替えず、サムネイルを選ぶとその作品を開く。「表示中」の印とキャンバスの番号は、キャンバスに出ている作品が今の並びにある時だけ出す。描き始めても、次の画に替わるまでは画が残るので、その作品に付けておく。その間のスター・推敲の印・題・書き出しも、その作品のものとする。画が残ったまま描くのを止めれば、その作品を開いた状態に戻す。指示書の欄も作品に保存した指示書へ戻し、止めた描画が途中まで書いた指示書は残さない。指示書から描いて止めた時は、欄の指示書を作品への編集として残す。記述の欄に書いた文はどちらでも残す。描画が指示書を書けずに終わった時（記述を読めなかった時など）と、エラーで失敗した時も同じく戻し、終わった理由だけを次の描画か別の作品を開くまで残す。描画が書いた指示書があって画が出なかった時（承認待ち、直しの要る指示書など）は、答えるか直して描く材料なので、その指示書を欄に残す。画像からの描画、画像フォルダ、デモも、最初の画が来るまで元の画と作品を示し、1 枚も描けずに止まるか失敗すれば同じく戻す。1 枚でも描けた後は、その画を示し続ける。画像から書いた指示書が欄に残った時、それはキャンバスの作品の編集ではないので、次の描画に親を付けない。画像フォルダは、人が書き換えた指示書を欄に残す。デモが描けなかった理由は、制作画面のエラーにも出す。無い時と、「新規作成」の直後のようにキャンバスに作品が出ていない時や、まだ保存していない画の時は、どれにも印を付けず、番号の所は「– / 総数」とし、「新しい」「古い」「最新」のどれを押しても並びの先頭の作品を開く（2026-12-24）。×は検索をクリアして入力へフォーカスを戻す。濃く塗るのは効いている条件だけとし、条件か検索が効いている間は「条件を解除」を出す。「条件を解除」は、絞り込みと検索の語をまとめて外す（2026-12-24）。ボタンの場所はいつも取っておき、条件の有無で並びを動かさない。帯を仕舞っている間に条件が効いていれば、「絞り込み中」と「条件を解除」を出す。既存の印による絞り込みと読取権限は保持し、ライブラリの検索とは独立して扱う。

履歴リストの記述は画像の隣の広い列に置き、文字数では切り詰めない。初期表示は最大3行で、全文の開閉はクリック・キーボードで操作でき、作品の選択や描画を伴わない。サムネイル表示でも全文へ到達できる。モデル名を一つにまとめるのは、解釈・描画の両段に提供元を含む同一のモデルIDが記録されている場合だけとし、欠損は「未記録」として段階ごとに表示する。提供元と完全なモデル名は詳細に残す。元の記述や保存済み条件は表示整理で変更しない。

履歴管理は同じアプリ内の**ライブラリ**として開き、制作画面・入力・推敲の一時状態を作り直さない。ライブラリを閉じて作品や系譜を見てから戻っても、検索・絞り込み・表示形式・一括選択と閲覧用プレビューを保つ。キャンバスの作品・推敲で選択中の保存済み作品が現在の検索・絞り込みに一致するときは、その作品を先頭として、それ以前の作品のページを開く（2026-10-17 作者）。サムネイルは左上、リストは最上部に置き、キーボードフォーカスもその作品へ移す。系譜ごとでは所属系譜を先頭として、それ以前の系譜を表示し、対象作品まで展開してフォーカスする。対象外または選択作品が無いときは、前回のページと閲覧位置を保つ。未保存候補をこの移動のために保存しない。既にプレビューが開いていれば対象作品へ更新し、閉じていれば開かない。ごみ箱の表示との切り替えと、プレビュー中の作品をごみ箱へ移すか完全に削除した時は、プレビューを閉じる。検索・絞り込み・まとめ方の変更では閉じない（2026-12-24）。閲覧用プレビューは次に描く条件を変えない。画像のシングルクリックはプレビューを開き、ダブルクリックは時系列なら作品タブ、系譜ごとなら系譜タブへ移り、クリックした作品を表示・フォーカスする。プレビューの操作は「推敲する」「書き出す」を先頭に置き、「作品を開く」「系譜で開く」を続ける（2026-12-24）。表示形式（サムネイル／リスト）とまとめ方（時系列／系譜）は別の操作群とする。検索・絞り込み・ごみ箱への切替はページと一括選択を更新する。ページをまたぐ選択と選択解除は明示し、通常履歴とごみ箱の選択を混ぜない。操作の列は幅 1280 以上の標準の文字の大きさで 2 行に収める（2026-12-24）。1 行目はまとめ方・並べ方・表示形式とページ送り、2 行目は検索・絞り込みと選択の操作である。狭い時は語から順に隠してアイコンを残し、隠した語は読み上げの名とツールチップに残す。条件や選択の有無で列の高さと位置を変えない。「条件を解除」は履歴ストリップと同じ働きで、条件はライブラリだけのものである。条件に合う作品が無い時は、その旨と「条件を解除」を出す。

ライブラリのページ送りは左から「最新」「新しい」・ページ番号の欄と「/ 総数」・「古い」「最古」と並び、「新しい」は文字の前に左向きの矢印、「古い」は文字の後に右向きの矢印をアイコンで添える（矢印は文字ではない。Build 1594）。選択作品・所属系譜を先頭にした初期表示からも、「新しい」でそれより新しい側の作品・系譜を順に閲覧できる（2026-10-17 作者）。検索・絞り込み・一括選択・閲覧用プレビューを保ち、最新地点に着くと新しい側への移動を無効にする。ページ番号は最新から数えた通し番号で、番号の欄に数字を入れてEnterでそのページへ移れる（範囲外は最初か最後に丸め、Escで元に戻す。2026-10-18 作者）。選択作品から開いた位置もその手前のページ数を含めて表示し、「新しい」で1減り「古い」で1増える（2026-10-18 作者。最新に着いてページの区切りを揃え直すときだけ総数が1減ることがある）。プレビュー開閉や実測ページ件数の変更でも表示中の先頭作品を保つ。

Webのライブラリの時系列では、サムネイルとリストの作品を矢印キーで移り、閲覧用プレビューを表示し、ページの端では隣のページへ続ける。

Webのライブラリでは「すべて選択」の右隣に「すべて解除」を置き、他のページで選んだ作品も含めて選択を解除する。選択がないときは無効にする。

履歴ストリップの現在ページ番号も、ライブラリと同じ入力欄にする（2026-10-18 作者）。数字を入れてEnterまたは欄からフォーカスを外すと、そのページへ移る。範囲外は最初か最後へ丸め、数でない入力とEscは表示中の番号へ戻す。検索・印の絞り込みを保ち、既存のページ移動と同じく移動先の先頭作品を表示する。履歴の読込み中とデモ中は入力できない。

ライブラリ検索は作品ID・作品名・記述・DDL・描画ハッシュとその短い形・各段のモデル・色カタログ・画面比・メモを部分一致で照合する。Unicode の小文字化で大文字小文字を区別せず、`%` と `_` はその文字として探す。読取権限と絞り込み・ページ件数は保持する。履歴ストリップのUUID検索は、標準のハイフン位置を保った1〜36文字の前方・後方断片を受け付ける。生成情報ドロワーの「同一性」に作品ID（UUID）を表示する。保存済みの表示作品IDを使い、未保存プレビューには親のIDを表示せず「未保存」、空のcanvasには「-」と表示する。

生成情報ドロワーの詳細タブの先頭に「作品へのコメント」を表示する。保存済みの自分の作品では、ライブラリと同じ240文字までのコメントを追加・編集し、「保存」で反映する。空欄を保存するとコメントを消す。保存に失敗した場合は入力を残し、失敗を知らせる。ほかの人の共有作品は表示だけにし、未保存のプレビューには親作品のコメントを表示・保存しない。画像から書いた作品（§12.6.6）では、コメントの前に「画像 · 来歴」の節を置き、来歴の文を表示だけする。その作品は記述を持たないので、履歴帯・ライブラリ・閲覧用プレビューは記述の場所に来歴を示す（履歴帯のツールチップでは「来歴」と名付ける）。

ライブラリの「サムネイル」と「系譜ごと」を組み合わせると、現在の検索・絞り込み・可視範囲で一致作品が2件以上ある系譜を表示し、起点から世代順に横へ並べる。元の系譜が複数作品でも、一致が1件なら省く。ただしライブラリを開く際の選択作品が条件に一致するとき、その所属系譜は1作品でも表示する。リスト表示の系譜にはこの件数条件を適用しない。省いている事は、件数の横の注と吹き出しで言う。並ぶ系譜が無い時は「該当なし」と言わず、2 作品以上の系譜だけが並ぶ事と「時系列で見る」のボタンを出し、条件が効いていれば「条件を解除」も出す。「記述ごと」のサムネイルも同じにする（2026-12-24）。各系譜のサムネイルに必要な高さを保ち、系譜の一覧は縦に、長い系譜の列は横にスクロールする。制作に表示中の作品のサムネイルには、履歴ストリップと同じ「表示中」のバッジを付ける。時系列では画像の右下に、系譜ごとでは世代番号の代わりに右上に置く。リストには付けない（2026-10-18 作者、macOS のライブラリに揃えた）。

ライブラリの 3 つ目のまとめ方「記述ごと」（2026-11-13）は、同じ記述の作品を 1 組にし、組の中を構図の画の型ごとの列に並べる（列は名の表の順。表に無い型はその後に id の順）。列の中は古い順で、最後に「構図の記録なし」の列を置く。型は作品自身の記録、無ければ `composition_inherited`（§12.6.7）から取り、そうした子は祖先の列に「〈種類の名〉の子」の印つきで並ぶ。カードには主の法則の名を 1 行足す。組の鍵は共有 core の `description_group_key`（Python `pipeline_description_group_key`。Apple にはこの鍵でまとめる所が無く、UniFFI の export は無い）である。行ごとに角かっこの注（[] と ［］、中身ごと）と頭の番号（`#`・`＃` に続く数字、数字に `. ． 、 , ， ) ） : ：` が続く形、数字に半角・タブ・全角の空白が続く形。`3羽の鳥`・`2026年` のように数字のすぐ後に字が続く形は番号でない）を外し、空白と改行を全て外して NFC にし、`dg1:` とその文字列の SHA-256 の 16 進とする。`(AI)` は外さない。外した後に何も残らない記述は鍵を持たない。共有の資料 `server/tests/data/description-group-cases.json` が例を固定する。Server は `GET /api/history/description-groups`（引数は系譜ごとと同じ。`{groups: [{key, representative, item_count, starred_count, for_revision_count, latest_at}], total, offset, limit}`、組の中のいちばん新しい作品の新しい順）と `GET /api/history/description-groups/{key}/items`（作品の項目。見える作品が無い鍵は空の一覧）を返す。画像から描いた作品と、鍵のもとが空の作品は入らない。鍵は列に持たず、Server は `description_hash` から鍵への対応をプロセスの中に覚え、要求ごとに見える全ての行を 1 回読むので、作品の数に比例して読む。サムネイルでは 2 件以上描いた記述と選択作品の記述だけを出す。選ぶ・まとめて操作する・二度押しで系譜を開く動きは系譜ごとと同じ。記述ごとは鏡であり、生成には使わない。割合・順位・グラフは出さない。

ライブラリと履歴帯の絞り込みに「モデル」を置く（2026-12-08 作者）。スター・推敲・共有の後の選ぶ欄で、既定は「すべてのモデル」。作品の `stage1_model` か `stage2_model` の前後の空白を除いた値が選んだ値のどれかと完全に同じなら出す。「モデルの記録なし」は 2 つの欄がどちらも null か空白だけの作品を出す。候補は `GET /api/history/models`（`{models: [{model, count}], unrecorded_count}`）から取る。一覧と同じ可視の条件（`_readable_by`）でごみ箱を除いた作品の値ごとの件数で、1 作品が 2 つの値を持てば両方に 1 ずつ数え、スター・推敲・共有には左右されない。Web は同じ表示名（`modelDisplayName`）に解ける値を 1 つの候補にまとめ、元の値を全て送る。候補は件数の多い順、同数は表示名の順、「モデルの記録なし」は最後。一覧の全ての API（`/api/history`、系譜ごと・記述ごとのグループとその中身）と位置合わせ（`anchor_id`）は `model`（繰り返し）と `model_unrecorded` を受け、両方を送るとどちらかに当たる作品を出す。ほかの絞り込みとは併せて全てに当たる作品だけにする。保存しない。

絞り込みの状態（スター・推敲・共有・モデル）は、ライブラリと履歴帯が別々に持つ。履歴帯は表示中の作品の周りを、ライブラリは全体を見るので、違う絞り込みを持てる。これは 2026-08 からの作りで、2026-12-08 に作者が「別々のまま」を選んだ。Web は 4 つを問い合わせに載せる関数と、要求・キャッシュ・グループの問い合わせを見分ける鍵の関数を 1 つずつ持ち（`web/src/lib/features/library/history-filters.ts`）、一覧を問う 5 つの所（履歴帯の読み込み、ライブラリの読み込みと位置合わせ、系譜ごと・記述ごとのグループとその中身）はそれを使う。履歴帯が選んだ作品を表示するために絞り込みを外したときは、外した絞り込みの名（モデルも含む）を全て並べて知らせる。

系譜のサムネイルは最初に各系譜の 200 作品を表示し、「もっと見る」で 200 作品ずつ追加する。

系譜の閲覧状態は選択中作品とは別に、同じ起点の木について開いた枝、通常表示と全体図のスクロール位置、縦横方向、全体図の開閉と倍率を保つ。全体図で節点を選んでも全体図を閉じない。新しい起点または閲覧を許されない応答ではその状態を破棄し、古い画像や本文を代わりに表示しない。削除・非公開の節点は新しい系譜応答に従って除く。系譜ヘッダは表示操作、表示中作品、起点から表示中までの経路、チェックした作品、奥書や起点操作の群に分ける。「表示中の作品」とチェック集合は別の対象である。

Web UIは記録された派生関係を系譜として辿る。Scoreの類似度で順位付けする「近い作品」の表示と自動取得は廃止し、専用の `GET /api/history/{item_id}/neighbors` も提供しない。作品の切り替え・生成完了時に類似作品の検索や取得を追加しない。保存済み作品と系譜のデータは保持する。

保存済み作品の書き出しは対象を固定した共通メニューを通す。表示中作品または1件の選択はSVG、PNG、共有カード、DDL（プラグイン定義付き。作品のDDLと保存時のlockが選ぶ定義・noteを`inku.ddl-export.v2`のJSONで保存する）、行ごとのアニメーションを使う。この1作品のメニューの1階目は「PNG・SVG・共有カード・行ごとのアニメーション・そのほか」の5つで、PNG・SVG・そのほかは押すとその場で選択肢を開く（2026-12-24）。「そのほか」に指示書（DDL）・音譜・作品パックを置く。最後に書き出した形式をこのブラウザに覚え、先頭に「前回と同じ：…」を出す。覚えが無い時と、覚えたPNGの大きさの設定が無くなった時は出さない。複数のチェック作品は古い順の作品アニメーションと鑑賞用・AI用コンタクトシートを使う。系譜経路は起点から表示中までの順を使う。チェック集合と経路は混ぜない。メニューを開いた時点の対象を保持し、出力直前に各作品の可用性を確認する。削除済み、利用不可、または確認に失敗した作品は出力しない。

共通メニューは単一作品・選択作品・系譜経路を `.inkupack` の作品パックにも書き出す。ライブラリのチェック欄は選択順を番号で示し、解除すると番号を詰める。パックは保存日時を変更しない。Server は読めない作品やごみ箱を含む要求を全体で断る。作品・系譜・奥書と、閲覧権限・ごみ箱の判定は、DB の同じ時点で読むので、書き出しの最中に保存された変更はパックに入らない（2026-12-11）。

Web のライブラリの頭から作品パックを取り込める。描画中は取り込めない。ファイルを選ぶと取り込む数、既にあるため飛ばす数、推敲の記録の数と先頭の題を表示し、ごみ箱にあるため取り込めない作品があればその数を別の行に出し（ごみ箱から戻すよう促す）、確認後に利用者の作品として取り込む。既存の作品と節を飛ばし、保存日時とごみ箱の状態を保つ。ごみ箱の作品も飛ばす。完全に削除した作品は、残った系譜の節（tombstone）を同じ id で生きた節に書き戻して取り込み直し、系譜の辺は保存されたままで、削除で空になった辺の metadata をパックの値に戻す。その節に残っていた奥書は上書きし、同じ id の奥書が別の節にあれば取り込み全体を断る（2026-12-11）。パックに推敲の記録があれば、Server は推敲用の文脈を作り直す。診断や接続情報は作品パックに含めない。

入力側は「次に描く条件」、作品側は「表示中作品の条件」を示す。ライブラリの閲覧用プレビューを読むだけでは次の描画の条件を変えず、両側の値が異なることはエラーではない。設定は4群15ページに分ける（2026-12-24。「例文」は 2026-12-26 に足した）。「表示」は表示と操作・展示、「制作」は描画デフォルト・例文・デモ・書き出し、「接続と管理」はChatGPT・モデル設定・ユーザー管理・DB設定・その他（サーバー）・ログ保存・制限値、「拡張と詳細」はプラグイン・未読語台帳。権限による表示条件と保存形式は変えない。左の名とページの見出しは同じにし、ChatGPTの見出しだけは「ChatGPT でサインイン」とする。バッチの再試行は描画デフォルトの「記述のバッチ」、画像の来歴の設定は同じページの「画像」、クリップボードは書き出しの6つ目のタブに置く。覚えている前回のページが古い名なら、いま中身を持つページとタブを開く。選ぶ部品は選んだ時に保存し、文字を打つ欄とまとめて効かせる欄は「保存」で保存する。このブラウザにだけ残る項目には、そのそばに「このブラウザにのみ保存されます。」を添える。オン・オフはチェックボックス、2〜3択は選択肢のボタン、4つ以上は選択欄、数は−／＋の付いた欄を使う。ただし空欄が「無期限」「未設定」を表す数は−／＋にしない。本文・記述は14px、補助情報と小ボタンは12pxを基準とし、選択は枠だけでなくチェックや「表示中」で示す。小さな操作にはキーボードフォーカスを持たせ、今回の編集・書き出し・設定モーダルを閉じたときは入口へフォーカスを戻す。

「表示と操作」の文字サイズスライダーは、標準を100%として90・100・110・120・130%の5段階を提供する。変更は画面へ即時反映し、操作を確定するとアカウントに保存する。標準へ戻す操作を備え、保存失敗時は表示中の大きさを保って失敗と再試行を示す。未設定・不正な設定値は標準とし、別アカウントへ以前の設定や保存応答を引き継がない。上記のpx基準は100%時の値であり、UIの固定文字サイズは共通CSSのサイズ定義と倍率を使う。相対指定も同じ基準文字サイズに従う。左欄の幅も文字倍率に合わせ、狭い画面では画面幅の42%を上限とする。履歴帯の高さは文字サイズと表示項目の組ごとに保持する。作品のSVG・画像や書き出し寸法は変更しない。

左欄はタブの行を固定し、記述・画像の入力と条件、表示中作品の記録を上下の別々の領域として送る。バッチでは下の記録を出さない。上は内容に合わせて伸び、記録がある時は下に少なくとも 140px を残す。全タブで両者の間に描画・進行・停止を表示する。次の描画に親がある時は、描画操作の下に「表示中の作品の子として描きます。新しい作品にするときは『新規作成』。」と表示する。親は、バッチの追従や、紙に合わせて保存した子のように、人が開かずに出た作品でも、キャンバスに出ている作品とする。「新しい起点にする」の後の描画には親を付けない（2026-12-24）。記述の無い固定の作品では、この行の代わりに、記述が無いことと「新規作成」を案内する。

記述タブは入力、次に描く条件、描画操作の順に配置する。入力タブは`記述`・`画像`・`バッチ`である（2026-10-24 から。画像タブは§12.6.6で、同じ順に画像ファイルと来歴、次に描く条件、描画操作を置く。条件はVisionのモデル・色カタログ・キャンバスだけを示し、描き方・通す段・筆致制限を外すは出さない）。モデルと色カタログは項目名・変更操作・現在値を一つの行にまとめ、長い名称は省略記号で切り、全文を title に残す。次に描くモデルは全ての送信に共通の描画モデルを示す。その下に`描き方`（`言葉で描く`／`型で描く`）、`通す段`（`写生`と`構図・法則・配色`の札）、`流れ`を置き（§12.6.7）、筆致制限がオンの時だけ流れの右端に読むだけの印を置く。キャンバスは条件見出しの右に現在値と変更操作を示す。指示書の新規作成は下の指示書の見出しに、表示中作品の写生・構図・指示書は区切りと見出し「表示中作品の写生・構図・指示書」の下に置く（2026-11-13 に見出しを改め、構図を足した）。下側は 1 本のスクロールで送り、指示書の見出しと本文直下の操作は上下に残る。写生（読み）と指示書の間の節「構図と法則」は、表示中作品の構図の記録（§12.6.7）を読むだけの節である。畳んだままでも、命題（2 行まで）と、画の型・主の法則の名を小さな図つきで示す。開くと、画の型・主の法則・ほかの法則・配色の法則・理由の表と、物の一覧（番号・役・何か・法則が置いた所・引いた語。引いた語が記述に無い物には「読みから」の印）を示し、推敲の「構図と法則を変える」を開くボタンを置く（記述固定の作品では押せず、DDL直接生成作品では出さない）。記録が構図なしに落ちた作品は「構図なし」とその理由、記録の無い作品は「記録なし」と示す。開閉は利用者の設定`composition_open`（既定は閉じる）に保存する。保存した作品で節を開くと、物と指示書と画と詞書をつなぐ（2026-11-13）。物の行・画・指示書の行のどれかで一つの物を指すと、ほかの 3 つが同じ物を示す。画にはその物のまとまりの四角を実線の枠と札（番号と名）で示し、指示書にはそのまとまりの行の背景を付け、詞書にはその物の引いた語が詞書にあれば（空白は見ない）その字を明るくする。画の上で指した点を含む四角が複数あれば、いちばん小さい物を指す。物の行を押すと、指示書はそのまとまりの最初の行へ送られる。まとまりは `GET /api/history/{item_id}/composition-boxes` から読む（節を開いている時だけ、作品と指示書ごとに 1 度。作品を切り替えた後に届いた答えは当てない）。この口は共有 core の `chunk_moves` の action `boxes` で、作品の指示書を題の行（題の無い指示書は構図の記録の物の題）でまとまりに分け、まとまりごとに題・物の番号・元の指示書の行（0 始まり）・数の位置を読めた文の四角の和を返す。位置を読めない文だけのまとまり（プラグイン語だけなど）は四角を持たず、行と詞書だけをつなぐ。紙にはめ込んだ作品（`canvas_fit` の作品と、Score の `canvas.fit` の宣言比が紙と違う作品）は四角を返さない。設定が作れない作品は 422 `binding_unavailable`、見えない作品は 404 とする。自分の構図の記録を持たない作品には、Server が作品の項目に `composition_inherited`（`history_id`・`at`・`via`・`answer`・`requested_form`・`requested_main_law` だけ）を添える（2026-11-13）。系譜の辺を子から親へ、`description_locked` と同じ辿り方（読める辺だけ、巡回を止める）で、`replay`（空白を揃えた指示書が親と同じ時だけ）・`tool_change`・`ground_change`・`catalog_change`・`color_arrangement_change`・`canvas_fit`・`layout_change`・`chunk_move`・`touch_change` の辺だけを進み、構図の記録を持つ最初の祖先で止める。その記録に答えが無ければ添えない。`via` は辿った辺の種類（子から上へ）。一覧の問い合わせで読んだ祖先と保存の文脈を使い、項目ごとの問い合わせは足さない。Web は、引き継いだ記録を節と命題の行に「親の構図」の印で出し、節を開くと「この作品は『〈種類の名〉』の子です。下は、親の作品（日時）の構図と法則です。」を添える。物のつなぎ（`composition-boxes`）も、子の指示書と祖先の記録で測る。法則は名で示し、記号は生成情報の詳細にだけ名の後ろのかっこで残す。画の型・法則・配色の法則・役・物の種類・置き場の名は、共有coreの名の表（schema `inku.composition-names.v1`。共有の資料`server/tests/data/composition-names-v1.json`から、Webの生成物を作る）から引く。指示書の編集は本文の見出し横、指示書からの描画は本文直下に置く。既存の入力ロック、進捗・停止・エラー、判断が必要な通知、開閉状態の保存、指示書編集による子の保存は保持する。

指示書の新規作成と編集は共通のダイアログと編集欄を使う。短い指示を歳時記から組み立てる使い方を基本とし、上部に数行分の本文、その下に広い歳時記の一覧を置く。カテゴリ見出しと語彙を複数列で見渡せるよう並べ、作例・説明は一覧を押し動かさない別枠に表示する。狭幅でも歳時記を表示して開き、列数と作例枠の配置を調整する。語彙と簡易ガイドは開閉でき、語彙を閉じると本文の編集領域を広げられる。本文には折り返しに追従する行番号、構文の色分け、行数・文字数を示す。語彙は編集中の本文の言語に追従し、選択範囲またはカーソル位置に挿入する。ダイアログは描画モデルと「筆致制限を外す」を選ばせず、新規も編集も入力欄の今のタブの描画モデルで描く。筆致制限は新規ではタブの値、編集では作品の記録の値を使い、記録が無ければオフとする（2026-11-19 作者）。描画・キャンセル・進捗・停止・エラーは下部に置く。指示書ダイアログを閉じると入口へフォーカスを戻す。新規は空欄から独立作品を、編集は対象作品の指示書から子作品を描く。描画失敗・停止時は編集内容を保ち、描画中は本文・語彙挿入・条件変更・閉じる操作を無効にする。

設定モーダルは中央に配置し、タブごとの見出しと説明を本文のスクロール領域から分ける。狭い画面ではナビゲーションと入力欄を組み替え、幅が必要な表は表の領域だけを横スクロールする。モデル設定ではサービスを選んで一つずつ編集し、公開中のモデルを先に表示し、接続情報は開閉できる領域に置く。モデル一覧は名前・ID・公開状態を行ごとに示し、評価情報は明示的に開いて編集する。検索と公開状態の絞り込みは編集中の値を保持し、一括選択・解除はその時点で表示中のモデルだけに適用する。公開数と未保存表示、保存操作は一覧のスクロール外に置く。未保存の変更がある間は一覧の再取得を無効にし、保存失敗時は入力とダイアログを保つ。子ダイアログ内でTabを循環させ、Escapeではそのダイアログだけを閉じ、開いた操作へフォーカスを戻す。

制限値タブは「描画量」「数の表現」「安全上限」の3群を一覧し、項目名・説明と入力欄を行ごとに揃える。保存済み値・既定値・単位を入力の近くに置き、変更した行を示す。狭い画面では説明と入力を上下に並べる。本文だけをスクロールし、保存結果と操作欄は本文外に置いて項目を覆わない。編集と既定値の復元は保存前の変更として扱い、変更件数を確認してまとめて保存または取り消せる。保存後はサーバーの返却値を採用し、整合性のために調整された項目を知らせる。未保存時の再取得と保存中の編集を防ぎ、失敗時は入力を保つ。

「書き出し」ページは保存先・PNG・アニメーション・共有カード・電子透かし・クリップボードのタブに分ける。PNGテンプレートは行ごとに編集して明示的に保存し、名前の必須入力と高さ64〜12000pxの整数を検証する。追加・更新・削除の保存処理は同時に行わず、失敗時は編集を保つ。アカウントに保存するPNGテンプレートと、このブラウザに保存する書き出し既定値を区別し、フォルダ指定が利用できない環境ではブラウザ既定の保存先を使うことを示す。アニメーションは1作品のレイヤーと複数作品の切り替えを選んで設定し、フォーマットと解像度は共通の既定値を使う。

ユーザー管理タブは検索と権限・所属なしの絞り込みを持ち、長い名前・メール・所属を折り返して表示する。選択中の利用者だけを編集し、追加フォームは明示的に開く。未保存の編集時には一覧更新と選択し直しを防ぎ、保存失敗時は入力とエラーを保つ。権限と所属の説明を添え、グループ管理は開閉できる領域に置く。既存の認可規則は変えない。

履歴の表示では、モデル・カタログ・キャンバスの値は取れるかぎり履歴項目から取る。次に描く条件は現在の選択から取る。Canvas パネルのヘッダは、表示中作品の世代・モデル・色カタログ・キャンバス・SVG容量・作成日時を項目名と値のまとまりで簡潔に示す。作品タブでは、ヘッダの下に命題の1行を置く（2026-11-13）。札「命題」、表示中作品の命題（1行に収め、あふれは省略記号で切り、全文を title に残す）、右に画の型・主の法則の名を図つきで示す。読むだけで押す動きを持たず、狭い幅では右の名を隠す。構図の記録が命題を持たない作品では、行を出さない。命題の行の上には作品名の行を置く（2026-11-28 作者）。作品名は作品ごとに無くてもよく、前後の空白を除いて 1〜100 字の 1 行で、空は作品名なしとする（決まりは共有 core の `work_title`）。直せる作品（自分の作品）では、作品名を押すと（無ければ「作品名を付ける」を押すと）1 行の欄になり、Enter で保存、Esc で取り消し、空で保存すると消す（`PATCH /api/history/{item_id}/title`、違反は 422 `title_too_long`・`title_control_character`）。入力中の作品名は、編集を始めた作品のものである。描き終わりや別の作品を開いてキャンバスの作品が替わっても入力を残し、欄を「前の作品の作品名」とその作品の記述で示して、元の作品へ保存する。その間、今の作品の作品名は下の行で読むだけとする。書き換えていない欄は閉じる。ログアウト・再読み込み・タブを閉じる前の確認は、入力中の作品名も書きかけとして見る（2026-12-24）。直せない作品で作品名が無ければ行を出さない。作品名と命題の 2 行は、条件の帯（`right-tabs`）の右端、作成日時の右のボタン 1 つで一緒に開閉する（2026-12-08 作者）。ボタンは作品タブだけに出し、履歴帯の開閉ボタンと同じアイコン（開いている時は `history-collapse`、閉じている時は `history-expand`）と大きさ（28×24 px）で、aria-label と title は「作品名と命題を仕舞う」「作品名と命題を表示」（英語 `Collapse the title and thesis`・`Show the title and thesis`）とする。閉じるとキャンバスがその分広がる。狭い幅で条件が下の行へ落ちても、ボタンはタブの行の右端に残る。開閉はブラウザの localStorage の `inku-work-header-collapsed`（値 `collapsed`・`open`。ほかの値・読めない時は開く）に覚え、読み込み直しても別の作品を開いても保つ。履歴帯の開閉ボタンの開閉も同じく `inku-history-strip-collapsed` に覚える（前は部品の中だけで、読み込み直すと開いた）。ライブラリのカードと系譜のまとめの代表は、作品名があれば記述の頭の上に作品名を示す。推敲で作った子は、保存の時に親の作品名を写す（作者の選択）。作者の設定 `auto_title`（設定の「描画デフォルト」、既定は切。記述タブには出さない）が入の時、親の無い記述からの描画（記述タブの描画・バッチの行）だけ、共有 core の段 `generate_title`（頼む文 `inku.work-title-prompt.v1`、名札を除いた記述だけを読む）を色カタログを決めた後・写生や型を埋める／読みの前に 1 回送り、答えの作品名を保存する。描画モデルで送り、数える送信に段 `title` として入る。失敗・空・決まりに合わない答えは作品名なしで描画を続ける（描画を止めない）。作品名は画を変えないので描き方の記録（`draw_options`）には入らない。ライブラリと履歴ストリップの検索は、作品名の追加・変更・削除を次の検索から反映する。入力側の色カタログは現在値と変更操作を同じ行に置き、長い名前は省略記号で切り、全文を title に残す。

設定モーダルの「表示と操作」が**履歴ストリップに添える事実**の選択を持つ。世代・モデル・engine バージョン・ファイル容量の 4 つから**最大 3 つ**を選び、選んだ順ではなく**宣言順**で出す。**「何も選ばない」は既定への差し戻しではなく、保存される答えである** — したがって**未回答（列を持たない口座）と空の選択は別物として扱う**。4 つ目を選ぼうとすると、既存の選択を追い出さずに拒み、上限を画面で示す。**ファイル容量はサーバーが保存済みの作品について報告する量**であり、ブラウザが受け取った SVG を数えたものではない — 帯を埋める一覧は絵を運ばないので、受け取ったものを数えるとすべての作品が 0 と報告される。

Canvas パネルは鑑賞向けの操作も持つ。描画タブの全画面アイコンはプレゼンテーションモードを開き、現在の SVG を最大化して、履歴の移動・最新項目・スター切替・指示キャプション切替・閉じるの小さな操作バーを出す。Escape で閉じる。描画タブのキャプションアイコンは指示キャプションを切り替える。横書きのキャプションは、通常の Canvas ビューでは描画タブに対して左右 10% の余白を取り、そのタブの内側で切り取られる。プレゼンテーションモードではウィンドウに対して左右 10% の余白を取る。日本語を含む詞書には、両画面の操作バーに「横書き／縦書き」の選択を表示する。縦書きは上から下・右から左に読み、改行と強調表現を保持する。長い縦書きの詞書は枠内でスクロールできる。初期値は横書き・左で、日本語を含まない文章は選択値を保持したまま横書きで表示する。設定モーダルの「表示と操作」にある「詞書の表示位置」で左／右を選び、縦書きの配置と横書きの文字揃えに適用する。**キャプションが表示するのは利用者に向けた元の指示文であって、内部で補強された、指示書を書く送信のプロンプトではない** — 感情ヒントやシステムプロンプトの素材をプレゼンテーションのキャプションから締め出すためである。

履歴 DB は、Web UI・`inku-cli`・Android のヘッドレス CLI・その他の API クライアントが保存した描画の正本であり続ける。Web UI は、ログイン中の利用者が最新の非フィルタ履歴を見ているあいだ、最新の通常履歴ページを定期的に読み直す。ブラウザウィンドウが焦点を取り戻したときや、隠れていたタブが見えるようになったときにも読み直す。これにより CLI が保存した描画が手動の再読込なしに履歴ストリップへ現れ、現在選ばれている履歴項目はまだ在るかぎり保たれる。**スターのみの履歴・検索結果・古い履歴ページを見ているあいだ、また履歴要求が実行中のあいだは、UI が履歴を自動で置き換えることはない。**

PNG 書き出しの選択肢は、設定モーダルの「書き出し」ページでユーザーごとのテンプレートとして管理する。各テンプレートは名前・説明・y 軸の高さ（ピクセル）を持つ。既定のテンプレートは `PNG 1080px`・`PNG 2160px`・`PNG 4320px`（保存済みの旧既定 `1024px` / `2048px` は自動で置き換わり、利用者が手を入れたテンプレートは保たれる）。Android は高さを 2160px までとし、`PNG 4320px` を持たない（作者の決定、2026-10-06）。共通の「書き出す」メニュー内の PNG 選択肢はこれらのテンプレートから生成し、書き出しの幅は対象作品のキャンバス比から計算する。作品タブのキャンバスの`クリップボードにコピー`は、表示中の作品を画像としてコピーする。形式（`画像だけ`／`カード形式`。カード形式は共有カードの設定を使い、保存した作品だけコピーできる）と高さ（256〜4096px、既定1080px）は設定の`クリップボード`で選び、このブラウザ（`localStorage`）に保存する。安全な接続（https）でないページではブラウザがコピーを拒むことがあり、その旨を通知する。

共有カードは共通 core（`core/crates/inku-app-logic` の `saved_work` アクション `card_svg`）が幅 1080px・周囲余白 32px・地色 `#fcfbf8` の下に淡い情報帯（`#f4f0e8` と上罫線 `#e6e0d5`）を配して組版し、全プラットフォームで同梱 `NotoSerifJP-Variable.ttf` により同一の紙面を得る。記述（`headnote`、`19.5px w400`）と右下の印（`inku_card_seal`、公式 5×5 モザイクロゴ 15 マス＋`inku`）は既定オンとし、任意の題（`title`、`23px w600`）・日付（`date`）・モデル（`model`、`12.5px w400`）は既定オフで設定や引数（Server `POST /api/history/export-card` の `include_title`・`include_date`・`include_model`、Web 設定→書き出し→共有カード、CLI `export-card` の `--include-title`・`--include-date`・`--include-model`、Apple `ExportSettingsView`・`ExportView`、Android `composeShareCardSvg`）から切り替えられる。電子透かしの右下角の見える署名は共有カードでは省略し、`inku_card_seal` と重ねない。

書き出す作品（SVG・PNG・共有カード・クリップボードコピー・コンタクトシート）には、共通 core（`core/crates/inku-app-logic` の `saved_work` アクション `watermark_defaults`・`watermark_svg`・`watermark_png`・`watermark_png_chunks`・`watermark_read`）で電子透かしを付けられる。透かしは書き出し段の後処理としてのみ付与し、DB に保存する正本 SVG・`canonical_score_digest`・`render_hash` は 1 バイトも変えない。見えないメタデータは、SVG では `<metadata id="inku_watermark">`（既存の `inku_metadata` と共存）、PNG では `IHDR` 直後に非圧縮 UTF-8 の `iTXt` チャンク（鍵 `inku:watermark`）および `tEXt`（`Software=inku`）として埋め込む（読み取り時は圧縮 `iTXt` を拒否する）。JSON ペイロードは `v`（`1`）・`generator`（`"inku"`）・利用者選択の任意欄（`render_hash`・`work_id`・`created_at`・`export_kind`・XML 制御文字を除いた最大 120 文字の `author`）・`digest`（他欄の正規化 JSON の SHA-256 16 進値。整合性確認用であり暗号学的な真正性証明ではない）を持つ。既定では見えないメタデータ（`enabled: true`）と `render_hash`（`include_render_hash: true`）のみオンとし、インスタンスやホストを特定し得る項目（`include_work_id`・`include_created_at`・`include_export_kind`・`author`）および右下角の見える署名（`visible`、同梱 Noto Serif JP で描画し共有カードでは刻印との重複を避けて省略）はすべて既定オフとする。各 host は書き出し設定にこれらの切り替えを持つ（Web は設定→書き出し→電子透かし、Android は `ExportSettingsPanel`、Apple は `ExportSettingsView`）。Web では透かしオフ時は従来のブラウザ描画のみを使い、オン時も PNG・クリップボード画像書き出しはブラウザ描画の画素を変えず `POST /api/history/watermark-chunks` から得た core 生成チャンクを `IHDR` 直後に差し込む。Server は `POST /api/history/export-svg`・`POST /api/history/watermark-chunks`・`POST /api/history/watermark-read`（ローカルに native wheel を入れず Server 経由で書き出し済み SVG/PNG の透かしを検証するための経路）・`POST /api/history/export-card`（`watermark` 引数）を提供する（読み取り専用の透かし経路 `export-svg`・`watermark-chunks`・`watermark-read` は DB 書き込みロック除外対象であり、`GET /api/history/{item_id}/svg` の正本出力・`ETag`・gzip は変わらない）。CLI は `history png`・`export-card` に `--no-watermark`・`--watermark-visible`・`--watermark-author`・`--watermark-include-work-id`・`--watermark-include-created-at`・`--watermark-include-export-kind` を、検証用に `inku-cli watermark-inspect <path>` を持つ。

作品・ライブラリ・系譜の共通の「書き出す」メニューでは、対象が1作品なら「行ごとのアニメーション」、複数作品なら「作品をつなぐアニメーション」を選ぶ。1作品は現在のcompilerと描画エンジンを使い、完成画を先頭に表示してから地へ戻り、DDLの命令を一つずつ加える。DDLを左に並べるか絵だけにするか、間隔（0.1〜30秒、既定0.3秒）とリプレイを選べる。Serverは最後の絵と保存SVGの一致とcompileの結果を返し、Webは不一致や不完全なcompileを知らせる。

共有 core は、保存作品の DDL とその定義・lock、compile と描画の条件から、行ごとのアニメーション用 SVG を作る口を持つ。現在の compiler で全体を組んだ Score を現在の描画エンジンで解決し、地だけのコマ 0 に続いて instruction を一つずつ見せる。各コマに出所の行範囲を返し、同じ文から複数の instruction が生じる場合は最後のコマでその行を強調する。後続文が同じ命令に作用する出所も含める。最後の絵は同じ Score・条件の通常描画と一致し、保存 SVG とのバイト一致は別に返す。左に DDL、右にコマの高さ一杯の絵を置く合成か、絵だけを選べる。DDL は数と語を途中で切らず、固定の行送りで折り返す。欄に入りきらないときは現在の行の周りを表示し、コマ 0 は先頭から表示する。字体の family とファイルは host が渡し、SVG の rasterize にもそのファイルを使う。Python と UniFFI に同じ口を公開する。

口 `line_animation`（Python は `pipeline_line_animation`）は UTF-8 JSON bytes で `document`、`definitions`、`compiler`、描画 `options`、`clip`、`saved_svg`、`show_ddl`、`font_family`、`font_files` を受ける。前5項は既存の compile／render 境界と同じ型である。答えの `frames` は `instruction_count`、今回強調する1始まり・両端を含む `lines`、選択された `svg`（`show_ddl` が真なら DDL と絵を合成した SVG、偽なら絵だけ）を持つ。コマ 0 の `lines` は、どの instruction の出所でもない行である。`matches_saved_svg` は最後のコマの絵（DDL 欄を合成する前の SVG）と保存 SVG のバイト一致であり、合成した SVG との比較ではない。compile の `outcome` と診断・省略も返す。`font_files` は host が rasterize に渡せるよう返し、core は system font を選ばない。

省略可能な `frame_limit` に2以上の整数を渡すと、N命令の全N+1コマから最大その数を等間隔に選ぶ。番号は `k * N / (count - 1)` の整数除算（`count = min(N+1, frame_limit)`、コマが1つなら0）で、最初と最後を含む。各コマは全コマを求めた時の同じ番号と同じ内容である。省略時は全コマを返し、2未満は `invalid_animation_input` で断る。

省略可能な `max_frames` に1以上の整数を渡すと、返すコマの数（`frame_limit` を当てた後の数）がそれを越える時、コマを描く前に `too_many_frames`（`error` と `message` を持つ、ほかの断りと同じ形）で断る。省略時は今までどおり上限なしで全コマを描く。0・負の数・整数でない値・`null` は `invalid_animation_input` で断る。Server の1作品の書き出しは、書き出しの高さとキャンバスの比から、符号化する画素数の上限に入るコマの数を先に求めて渡す。core がこれで断った時は、全コマを描いた後の画素数の確かめと同じ 400 の応答（`this resolution and replay setting produce too many frames`）を返す。描いた後の確かめは残す。

`saved_score` に保存 Score の JSON を渡すと、保存したコンパイラ設定で求めた命令の出所を使い、保存 Score 自体を描く。コンパイル結果と保存 Score の正準ダイジェストおよび命令数を照合し、異なれば `saved_score_mismatch` を返す。描画の用紙形式と縦横比を確認し、保存された描画・クリップ条件とコンパイラの資源方針を適用する。この経路の成功応答には `source: "saved_score"` が入る。最後の絵が保存 SVG と違う場合も `matches_saved_svg: false` として返す。欄を省く場合は従来のコンパイル・描画経路と従来の応答を使う。

UniFFI の `prepare_raster_fonts(font_files)` は、指定された字体ファイルだけを読み込んだ字体の表（`RasterFonts`）を返し、読めないファイルは `font_file_unreadable` で断る。その `prepare_scene(svg)` が、この字体だけを使って SVG を画像化用に準備する。複数コマでは同じ `RasterFonts` を使い回して各 scene を準備する。字体を渡さない既定の `prepare_raster_scene` は字体を読み込まない。

2作品以上では、チェックした作品は古い順、系譜経路は起点から表示中までの順で切り替える。設定のエクスポートタブの値を初期値として、形式（APNG／GIF）、解像度と任意の高さ、1作品用のDDL表示・間隔・リプレイ、複数作品用の切り替えパターン・表示秒数を管理する。出力モーダルには対象数に対応する項目を表示する。サイズと保存先は両方式で共通で、対応ブラウザでは保存先パス指定ボタンからフォルダを選択できる。書き出し実行時の設定はこのブラウザに利用者ごとに保存して次回に使い、設定タブからも変更できる。モーダルで指定した保存先は今回だけに適用する。保存先の指定がない場合は既存の保存先設定に従い、フォルダ選択に非対応のブラウザではブラウザのダウンロード設定を使う。今回指定したフォルダへの保存失敗はモーダル内に表示し、別の保存先へ自動で切り替えない。

系譜では表示中作品・起点から表示中までの経路・チェックした作品に別々の「書き出す」を置く。メニューを開いた時点の対象を保持し、チェックした作品の書き出しに、チェックされていない祖先や表示中作品を自動で追加しない。

---

## 8. 選択のコストと創造のバランス

### 8.1 問題

「たいていの人にとって選択はコスト」だが、「創造は選択の連続」でもある。DDLはこのバランスをどう取るか。

### 8.2 方針

**軸1: 選択の粒度**
- ユーザーに委ねるのは**粗い選択（意図のレベル）**
- 細かい選択（パラメータ）はLLMと揺らぎに委ねる

**軸2: 選択のタイミング**
- 事前選択（記述を書く）を最小化
- 事後選択（複数の出力から選ぶ）を中心にする
- 比較対象がある選択はコストが低い

### 8.3 具体設計への含意

記述後に複数バリエーションを同時生成し、ユーザーが選ぶ or 記述を変える or 再生成する。「白紙から作る」ではなく「並んだものを見る」に選択コストを下げる。

### 8.4 事後選択の実体化 — 構図の再生成（v1.52）

再生成は構図の段で行う。既定の決定性を壊さず、明示操作でのみ変わる。演奏の段（別の演奏。推敲の「言葉でタッチを変える」と、AI自動推敲・CLIの`refine --kind touch`のタッチ）は、言葉が意味でなくseedにしか使われていなかったため、2026-10-14に作者の判断で削除した。performance seed（§13.8 / §14.4）は描いたときに決まり、推敲では変えない。それ以前に保存した`touch_change`の作品は、保存した`render_seed`で描き直す。

| 段 | 名称 | 変わるもの | コスト |
|---|---|---|---|
| 構図 | 別の構図 | 数で書いた範囲の選び直し（原理に沿う／偶然に委ねる、§12.6.3） | LLM 呼び出しなし（保存済み正規化 DDL の数の範囲を選び直して組み直す） |

別の構図は、数で書いた範囲を、作者が選ぶ「原理に沿う」か「偶然に委ねる」で選び直す（§12.6.3）。数の範囲が無い作品では同じ絵になる。歳時記 v4 までの作品が持った、かたむきの具体角度と`隅`の四候補は、v5 への移行で数へ書き換わるので、新しい作品では選び直す対象にならない。構図族、技法、色、タッチ、relation、要素数を発明・再選択してはならない。以前は`中心`を六つの焦点候補の一つへ読み替え、変奏がその焦点を動かしていたが、作者が書いた位置を別の意味に読み替えないため、2026-09-27に外した。動かす軸の無くなった変奏は、2026-10-04に廃止した（§12.13）。構図を決める機能は別に設計する。記述、正規化 DDL、明示属性は変えない。

この構図の再生成が §8.2 の「事後選択を中心にする」の実体である。分散の広い生成系では外れも増えるが、外れの処理は governor による事前の平均化ではなく、並んだものから選ぶという人間の行為に委ねる。選ぶことは記述を推敲することと並ぶ創作の一部である。品質の最終判定もこの事後選択に属し、judge metric は受け入れゲートではなく回帰検知の参考値として扱う。

**UIラベル方針**: SPEC と内部設計では、記述 → 楽譜 → 演奏という音楽メタファーを維持する。一方、主要な操作ボタンでは、初めて触るユーザーが押した結果を予測しやすいように、メタファー語を直感的な操作語へ置き換える。UI上では `演奏` を `タッチ`、`構図` を `配置`、`解釈` を `読み取り` として扱う。現在画像から候補を作って選ぶ操作は Canvas 側の `推敲` タブに集約する。

系譜の各辺を単一の介入として説明可能にするため、推敲は一度に1種類の要素だけを変える。変奏は2026-10-04に（§12.13）、タッチと読み取りは2026-10-14に作者の判断で廃止した（§8.4）。

読み取りを変える（同じ記述で Stage 1 を候補ごとに呼び直し、候補の違いはモデルの標本化から生まれた）は、2026-10-14 に作者の判断で削除した。それだけを描いていた作品編集メニューの「描画パラメータの編集」も削除した。`interpretation_seed` はその再解釈を識別する不透明な値で、Stage 1 の入力に入らず記録されるだけだったので、要求からも外した。それ以前の作品の `interpretation_seed` と `reinterpretation` の辺は記録として残す。

1案または4案は、選択した同一要素だけを変えた候補として生成し、候補は2列（1案のみ全幅1列）でダイアログ内に収めて表示し、選択したものだけを通常履歴へ保存し、保存だけではスターを付けない。保存操作は未保存・保存中・保存済みの3状態を区別し、保存済み候補は再保存できない。

配置変更で「1案を作る」「4案を作る」、てざわり変更で「4案を作る」を押すと、その時点でチェックされている未保存の候補を先に通常履歴へ保存する（2026-10-17 作者）。すべて保存できたら指定した件数の新しい案を作り、表示中の候補を置き換える。チェックしていない候補は保存しない。保存に失敗した場合は次の案を作らず、元の候補と未保存の選択を残す。先に保存できた候補は再保存しない。

候補生成中は他の生成・描画操作を禁止し、開始3秒後から共通デザインの停止ボタンでAPI要求を中断できる。進行表示は実際の生成対象を示す。モデルを変えるの候補は画像hoverで正規化DDLを表示する。

`render_seed` / `composition_seed` はJavaScript safe integer範囲の独立乱数とし、初回生成時から履歴・候補・再生へ引き継ぐ。2026-10-14 まであったタッチの候補は言葉から 64bit の render seed を作っていたので、保存済みの seed には 2^53 を超えるものがある。APIのJSONの応答は `render_seed` と `composition_seed` を10進の文字列で返し、2^53を超えるseedもJavaScriptの利用者へ正確に届ける。要求は数と10進の文字列のどちらも受ける。

色カタログ変更は親作品のDDL・Score・キャンバス・配置seed・render seedを固定し、現在とは異なるcatalog IDだけを適用する。候補は親以外の全カタログを一覧の順に1案ずつ描く。色以外の推敲は、次の描画設定ではなく親作品の実使用カタログとキャンバスを継承する。色変更は系譜の `catalog_change` として変更前後のcatalog IDを記録する。

詞書の表示状態、横書き／縦書き、左／右の選択はユーザー設定としてDBへ保存し、通常表示とプレゼンテーションモードで共有する。推敲ダイアログで前後の作品へ移動するときは開いているビューを維持し、対象作品だけを切り替える。

調整候補は生成元の作品に属する一時状態であり、履歴・系譜・前後移動から作品を明示選択した場合、または新規生成・DDL描画へ進んだ場合は破棄する。未保存の候補がある間は推敲ダイアログを閉じず、保存または破棄を選ばせる。対象作品の変更時は、調整候補に加えてモデル比較結果、読み取り差分、再現描画エラー、系譜の中間作品通知と取得状態も同じ対象依存状態として初期化する。進行中のモデル比較は中断し、系譜取得は最新要求だけを反映する。

モデル比較の配置・選択・保存は§7.8の規則に従う。選んだ各モデルを全ての送信に使い、一部の送信のモデルを固定する比較は行わない。

通常生成の全ての送信は一つの描画モデルを使い、画像入力を読む処理はVisionとして別のユーザーモデル設定を持つ。画像タブ（§12.6.6）はこのVisionの設定のモデルで描き、画像タブから開くモデル選択はVisionの一覧だけを示す。設定から開くモデル選択ダイアログは `LLM`・`Vision` の2タブとし、記述・バッチと画像の変更から開くと対象の一覧だけをタブなしで示す。公開中で提供終了でないモデルを両方の一覧に同じ順で出す。Webで画像を読むモデルの保存が無いか使えない時は、出荷時の既定、描画モデル、一覧の先頭の順に使えるものを選ぶ。ただし、画像または奥書に「ChatGPT でサインイン」のモデルを保存している場合は、接続が切れたり公開が外れたりしても、その選択を保ち、ほかのモデルに自動で切り替えない。`GET /api/models` は旧CLI向けのLLM `catalog` を維持しつつ、`llm_catalog`・`drawing_catalog`・`vision_catalog` に同じ一覧を返す。奥書は、通常のVision既定値から初期化される奥書専用モデル選択をユーザーごとに保存し、次に奥書を開いたとき復元する。明示モデル指定と過去の設定の扱いは§12.5に従う。

モデル情報の正本は `core/crates/inku-pipeline/data/model_catalog.json` の1つにまとめる（共通フォーマット `inku.model-catalog.v2`。2026-10-13 作者）。全提供元と ChatGPT でサインインのモデルの推奨度・平均秒数・概算コスト・日英コメントと札をここに持ち、Server が読んで API で配り、macOS と Android はビルドのときに同じファイルを同梱する。計測の反映は、このファイルを直して配備することで行う。ファイルが変わると、各環境が保存したモデルの同じ id へ正本の情報を丸ごと重ね直す（その環境での名前は残す）。組み込みでない、管理者が足した提供元も、正本がその id を載せていれば同じように重ね直す（Mac local LLM の `local-mlx`。2026-10-15 作者）。その提供元の名前・接続先とモデルの一覧は環境のもののまま。管理者がモデル設定で手直しした評価は、次に正本が変わるまで残る。一覧を取り直して初めて出てきたモデルは、正本にある情報を受け取る（取り直しで提供されているので提供終了の印は受け取らない）。

組み込み・退役した提供元の表、提供元とユーザーのモデル設定の既定値・正規化・更新、モデル参照の分解・修飾・引き当て、一覧の取り直しと検査は共有 core が決める。Server は環境変数・HTTP・DB・鍵の暗号化と復号を担当し、決定を API で返す。Web は一覧と参照を API から読み、取得中は一覧を出さず、失敗した時は再読込を示す。Apple クライアント（macOS / iOS）と Android も同じ共有 core の `model_catalog`（`send_target`・`model_choices` 等、§12.5）を使い、各ホストは鍵保管・HTTP・UI 表示順を受け持つ。

共通 core はこの JSON をビルド時に取り込み、札とモデル選択の判定を行い、Server が API で返す。カタログを変更した場合は、共有 core の native wheel を再ビルドして反映する。

モデルには札が付く。札の表（正本の `labels`）は日英の名前と、その札を持つモデルを公開できるかを並べる：計測済・未計測・提供終了（2026-12-05 作者。旧モデル・ノンサポート・計測で応答なし・有料プラン限定の札は外した）。提供終了だけが公開できない札で、折りたたみもこの札だけが作る（提供中と提供終了の 2 つにまとめ、提供終了は閉じておく）。ほかの札は一覧の行のバッジで、まとめには使わず、公開を妨げない。提供終了は正本に書かず、各環境が一覧の取り直しと `/api/show` で付ける。計測済と未計測は core が行から決める：計測の値（推奨度・速度・費用・コメントのどれか）を 1 つ以上持つ行が計測済、1 つも持たない行が未計測である。公開できるのは提供終了の札を持たないモデルである。バッジの見た目は 3 つで形が違う（2026-12-05 作者「計測済みと未計測が一見して分かるように」）：計測済はアクセント色の薄い地・同じ色の文字と細い実線の枠・頭に ✓ の付いたピル、未計測は地を塗らず、くすんだ色の点線の枠と文字・頭に ○ の付いたピル、提供終了は警告色の実線の枠のピルで、高さ・字の大きさ・角丸を揃え、色はライトとダークともテーマの色から作る。モデルを選ぶ窓・設定のモデル選択・管理者の公開モデル選択の行（Web）、Android、macOS・iPhone は同じ部品を使う。モデルを選ぶ窓の星の行は、速くて安い度にも描画力と同じ形で名前を付ける。ChatGPT でサインインのモデルのうち、OpenAI API と同じ id（gpt-6-luna・gpt-6.2-sol・gpt-6.2-astra・gpt-6.1-terra）は OpenAI API の測った値（秒・費用・速くて安い度・描画力・コメント）を写して持ち、コメントの頭に「OpenAI API で測った値。」と付ける。一覧の各モデルは決めた `labels` と `fold` を持ち、応答は札の表 `model_labels` を持つ（古い読み手のために真偽の欄 `eol`・`not_supported`・`legacy` も並べる）。同じ決め方を `core/crates/inku-pipeline/data/model-catalog-cases.json` に並べ、Web・macOS・Android も同じ表で確かめる。

各モデルは、共通の5段階推奨度（`recommendation_llm` が無い時だけ旧 `recommendation_level` を使う）、日英の評価コメント、実測値に基づく速度区分と速度ラベル、概算コスト（USD。`cost_usd_llm` は描画1回あたり）、実測の平均秒数（`speed_llm_seconds`）を持てる。概算コストと平均秒数は保存と一覧の取り直しで引き継ぎ、数でない値・負の値・0秒は捨てる。**概算コストの無いモデルは、どの端末でも「N/A」と出す。無償のプロバイダーと手元で動くプロバイダーのモデルは 0 と出す**（2026-12-08 作者「web等に費用の明示の無いモデルはN/A、無償が明示（NVIDIA）あるいはローカルは0を表示」）。どれが当たるかは provider の定義の `cost_free` で決める：`provider-definitions.json` の nvidia・ollama、正本の providers の `local-mlx`、Android の `local-litert-lm`。正本の行にも `cost_free: true` を書け、提供元の中の一部のモデルだけが無償の時に使う。今その印の行は Gemini API の Gemma の 8 行である（2026-12-10 作者。Gemini API の請求で Gemma への送りがクレジットを減らさず、価格の頁でも Gemma 4 に有料の枠が無いため）。Gemini API のほかの行には付けない。core は一覧を作る時（`provider_catalog`）、札を決めた後で、印のある provider・行のモデルの無い費用に 0 を入れ、行に `cost_free: true` を付ける。0 は計測の値でないので、計測済・未計測の札は変わらない。印の付いた行を保存すると 0 の費用は書き込まず（`normalize_models`）、未計測のまま残る。Gemini API の Gemma 以外の行や Ollama Cloud（gemma4 を含む）など、印の無い提供元・行の費用の無いモデルは欄が無いまま＝N/A である。正本 5.0.0 から用途の欄を廃止した。旧設定・取り込み・登録に残る `purposes`・`model_purposes` と Vision 専用の評価・費用・秒数は読み捨てる。公開の選択はそのまま保ち、設定と一覧には用途を返さない。`levels`・`tiers`・`sort_keys` の外側の鍵は `llm` だけで、描画と画像で共用する。無償の0は描画費用だけに付ける。「計測で応答が無かった用途」の考え（`unsupported_purposes`、管理者が選ぶ `allowed_unsupported_purposes`、赤枠と「推奨しません」の注記）は、全ての host から消した（2026-12-05 作者、catalog 4.2.0）。保存済みの行にこの 2 つの欄が残っていれば、読み込む時に捨てる。**推奨度は段でも分かれる** — 段ごとに測ったモデルは指示書を書く送信用（`recommendation_stage1`）と補完用（`recommendation_stage2`）の値を持ち、これは共通の値を置き換えるのではなく狭める。段の値を持たないモデルは両段とも共通の値を読むので、通しで測ったモデルの表示は変わらない。

管理者はモデル設定のモデル一覧で評価情報を開いて編集する。推奨度はモデルのボタンの★と同じ 3 段階で選び、★★★・★★☆・★☆☆ をそれぞれ 5・3・2 で保存する。概算コストと平均秒数も入力でき、速度区分の欄は置かない。ChatGPT でサインインのモデルも同じ編集欄で編集する（§12.5）。正本（カタログ 4.3.0）のモデルの詳細は、2026-12-02、12-05、12-30 に測った 13 本（OpenAI の 4 本、Anthropic の 5 本、Gemini の 4 本）にだけ持たせる（2026-12-05 作者「計測対象外のモデルは詳細をブランクにし、オススメ度も N/A」）。それ以外の行は id・名前だけで、未計測の札を持つ。公開モデル選択は、提供終了のモデルを一覧の下の折りたたみへ分け、初めは閉じておく。一覧の行には、そのモデルの札をすべて出す（公開を妨げる札は警告の色）。表示中のモデルの選択と解除は、一覧と開いている折りたたみのモデルにだけ作用する。**モデルを選ぶ画面には浮かぶ表示を出さない**（2026-11-12 作者「モデルの選択時に出るフロートは全て廃止」。それまでの評価のカード（用途の札・オススメ度・概算コスト・速度・評価コメント・状態）と、選択中のモデル名・管理者のモデル設定の用途ボタンとレート制限・サービス ID の説明のツールチップを外した）。利用者のモデル選択・モデル選択のダイアログ・推敲の「モデルを変える」・管理者のモデル設定のどれも、ボタンの中の名前・★・状態の札だけで示す。概算コスト・平均秒数・評価コメントは管理者のモデル設定の編集欄で見る。描画モデルは両段共通であり、全ピッカーへ段別2行表示を必須とせず、段別モデル指定も復活させない。

画面の表記は「速くて安い度」（英語は Fast & cheap）である（2026-12-05 作者。それまでは「オススメ度」）。測った 13 本は、描画 1 枚の平均秒数と 1 枚の費用の順位を足した和の小さい順に上位 4 本、中位 5 本、下位 4 本に分け、★★★・★★☆・★☆☆を level の 4・3・1 として `recommendation_llm` に保存する（Vision と段ごとの欄は空）。推奨度の★は 3 段階で、保存した 5 段階の値の 4〜5 を★★★、3 を★★☆、1〜2 を★☆☆と読む（2026-10-13 作者）。5 段階の値は計測の採点の尺度のまま保存し、並び順にも使う。速くて安い度とは別に、LLM の「描画力」（英語は Drawing quality）の★を、速くて安い度の隣に出す（2026-12-05 作者）。欄は `drawing_quality_llm`（level。★★★・★★☆・★☆☆ は 4・3・1）で、測った 13 本だけが持ち、計測の値に数える。12-30 に加えた Claude Sonnet 5.6 の描画力は作者の評価で★★☆とした。10 文の計測は 12-02 の調査と文も版も違うため、秒数と費用の比較は目安とする。従来の 12 本は、12 本 × 叙述・幾何学の 24 作品に作者が付けた「使える（○）」と、Fable 5.2 が順・逆の 2 回付けた○の平均を同じ重みで足し（1 モデル満点 4）、3 以上を★★★、2 以上を★★☆、それ未満を★☆☆とする。core が `selection.drawing`（level と tier）で返し、値が無いモデルは N/A と示す。並び順は速くて安い度のままで、描画力では変えない。管理者のモデル設定でも、速くて安い度と同じ 3 段階で編集できる。画像を読むモデルにも同じ速くて安い度を使い、描画力は表示しない。

管理者はモデル設定の各プロバイダで、RPM（毎分の要求数）・TPM（毎分の入力トークン数）・RPD（日次の要求数）を非負整数で保存できる。0はその上限を無効にする。各項目に説明のツールチップは付けない（2026-11-12 作者）。Geminiの初期値は記録済みの利用枠に合わせた30・16,000・14,400、他のプロバイダは0であり、契約上の現在値は管理者が設定する。

Serverの共有pipelineは、写生文・指示書を書く送信・辞書選択・hole補完・再試行を、同じプロバイダの全ユーザー・バッチで合算する。送信開始時に枠を予約し、RPM/TPMは直近62秒に上限の90%以内を採用する（正の小さい上限には最低1枠）。**1要求の入力がこのTPMの採用分を超える時は、断らずに単独で送る**（2026-12-26 作者、I-797）。TPMは送る速さを抑えるための値で、提供元の本当の上限とは限らないので、直近62秒に入力を数えた送信が無くなるまで待ってから送り、通るかは提供元の答えに任せる。待ちは来た順に通し、大きな要求は先に待つ全ての要求を、ほかの要求は先に待つ大きな要求だけを待つ。待つのをやめた要求は順番を返し、その後に来る要求を待たせない（既に待っている要求は、決めた時刻まで待つ）。大きな要求と重なった要求は1〜2分ほど待つ事があり、大きな要求が続けて重なると、その数だけ延びる。それでも429で断られたら`input_over_budget`とし、同じ要求を送り直さない。GeminiのTPM予約はsystem指示・本文・関数schemaを含む`countTokens`の結果へ10%の余裕を加え、その他は送信JSONのUTF-8 byte数に128を加えた安全側の見積もりを使う。成功時は実際の入力usageへ精算する。TPM有効時には入力数を確認できないGemini要求を生成へ送らず、応答usageや送信結果が不明なら、予約を残して62秒待つ。TPM無効時はusageの欠測だけで待たない。

上限、受け入れ、精算、待ちと日の区切りの計算は共有coreが持つ。Serverは時刻を渡し、compare-and-setで状態の変化を保存する。数の計算があふれた時は、壊れた計数状態として断る。

送信前の入力トークン数も共有coreで見積もる。本文のUTF-8バイト数を使い、TPMが有効なGeminiでは`countTokens`の答えを検査して10%の余裕を加える。

`countTokens`の答えがオブジェクトでない時は形の崩れた答えとし、オブジェクト内の数が非負整数でない時は上限の拒否とする。

使用量と予約・429の待機時刻はDBへ保存し、再起動後も引き継ぐ。並行した枠の取得はDBで直列化する。RPDは再試行と既知の429も数え、Geminiは太平洋時間、他はUTCの0時にリセットする。日次上限を超えると、生成HTTP要求を送らず流量制限として返す。429後は62秒以上と`Retry-After`・Geminiの`RetryInfo`の最大値を待つ。ただし待ちは86,400秒（24時間）を上限とする（2026-11-06。hostが秒を整数に直すときの溢れを防ぐため。それまでは`Retry-After: 1e300`のような値をそのまま待ちにした）。transportは追加の再試行を作らず、送信前の待機も有限な要求のdeadlineに含める。このServerのpipelineとテキスト送信（Visionやデモの指示書を含む）は同じプロバイダの枠を共有する。外部アプリや別DBのサーバーの使用量は含まない。

速度は計測時点の観測値を示す診断情報であり、恒久的な性能保証や生成品質の受け入れゲートにはしない。**接続先は速度を開発者モードでのみ示すよう指定できる（v2.9.5・v2.9.8）** — 実行環境が一台の観測に依存しており、リリースが約束できる値ではない接続先がそうである。この隠蔽は表示層だけで行い、保存内容と実行するモデルは変えない。

モデル選択パネルとモデル選択ダイアログでは、各モデルのボタンの右端にオススメ度を★★★・★★☆・★☆☆で表示する。Webの通常の描画モデルの選択では利用可能な段別評価（`recommendation_stage1`・`recommendation_stage2`）の低い方を使い、段別評価が無ければLLM評価を使う。デモや指示書エディタの汎用ピッカーは共通の評価を使う。評価がない場合は「N/A」と示す（2026-12-05 作者。それまでは「—」）。長いモデル名は星と重ならないよう折り返す（2026-10-14 作者）。

モデル一覧の表示順は、提供終了（EOL）を末尾、次にその段の推奨度降順、同点はラベル昇順とする（v1.98）。描画モデルの選択では二つの段別評価の低い方を用いる。提供終了モデルは選択不可の印を付けてカタログに残置し、削除しない（過去作品のモデル参照を保全する）。

**選択不可の理由は提供終了だけである（2026-12-05 作者。v2.9.8 から有料プラン限定も選べなかったが、バッジだけにして選べるようにし、同じ日に有料プラン限定の札そのものをやめた。測ったモデルはどれも有料で、札では区別できない。catalog は 4.1.0）。** 保存済みの `requires_subscription` は設定の正規化で捨てる。提供終了の印は一覧が反映するので、取り直しで外れる。**Ollama Cloudは一覧もモデルの情報もキー無しで誰にでも返すので、一覧の取得のたびに、提供中のモデルを1つずつ `/api/show` で確かめる（2026-09-28）。** 410 なら提供終了（本文の日付を`eol_date`に）、それ以外（混雑、時間切れ）は判定しない扱いで、前の印を残す。同時は2つまで。モデルは呼ばない（有料プラン限定の札の 1 トークンの生成はやめた。実際の呼び出しの 402・403 は札でなく普通の失敗である）。**提供終了のモデルは公開できない** —— 設定の保存はそのモデルを公開に入れず、管理画面はチェックを押せなくして理由を示す。サーバーは EOL モデルへのリクエストを拒否せず、プロバイダ由来の失敗を種別（モデル提供終了・認証・流量制限・その他）として分類し説明表示する。

通常生成だけでなく、画像入力を扱わないバッチは現在の描画モデルを表示し、Visionを含まないモデル選択ダイアログを開く。デモは指示文生成用LLMと描画モデルを別々に選択し、奥書はVision一覧を接続先別カードで選ぶ。これらのカードにも浮かぶ表示は出さない（2026-11-12 作者）。

系譜カードの右上の`⋯`ボタンは、§7.8の作品編集メニュー（見出し「作品編集」。群と項目の順は§7.8のとおり）を、そのカードの作品を対象に開く。系譜の上部の道具列の「推敲する」も、表示中の作品を対象に同じメニューを開く。ごみ箱への移動はこのメニューには無く、カードのチェックと「チェックした作品をごみ箱へ移動」で行う。記述編集とDDL編集は選択作品の内容を入れたモーダルダイアログで開き、描画結果をそれぞれ `description_edit` / `ddl_edit` の子作品として保存する。描画後は系譜表示へ戻り、最新の子作品をfocus nodeとして祖先とともに自動表示する。色・配置・モデルなどの比較系の操作は選択カードを対象作品として既存の推敲のビューをモーダルダイアログで開き、独立した比較実装を持たない。ダイアログのタイトルは各項目名（「配置を変える」「モデルを変える」など）である。ダイアログを閉じると元の系譜表示へ戻る。旧手動推敲モーダルへの入口は提供しない。

---

## 9. 「最初の一筆」の設計

### 9.1 要件

- インスピレーションを最初の一筆にできること
- その一筆が十分に満足の行くフィードバックを生むこと
- 偶然性が高すぎず、補完が行きすぎず、しかし単なるトレースでもないこと

### 9.2 出力のバランス

各Stageの補完、エラー訂正のバランスの重要性。

```
偶然性が高すぎる    →  自分の意図が見えない  →  やる気をなくす
補完しすぎる        →  自分が作った感がない  →  意義を見出せない
単なるトレース      →  DDLである必要がない   →  意義を見出せない
```

バランスが正しい位置にあるとき：**自分が書いた言葉が、予想より少しだけ賢く実現される**。その「少しだけ」が続きを書きたくさせる。

記述欄は短歌的な短さを支えるため、非強制の長さ目安だけを持つ。（boxに中を表示はするが強制ではない）日本語は音数で、詩型に近いときだけ名前を示す（例「音数 17/17（俳句/川柳）」）。詩型は俳句/川柳 5-7-5（17。音数では区別しない）・片歌 5-7-7（19）・都々逸 7-7-7-5（26）・短歌 5-7-5-7-7（31）・旋頭歌 5-7-7-5-7-7 と仏足石歌 5-7-5-7-7-7（38）・長歌（5-7 を3回以上重ねて7で結ぶ、12n+7）とする。改行・空白・読点で句に分かれていれば句の形で判定し、各句と合計がそれぞれ2音以内なら（字余り・字足らず）その詩型とする。句の形で決まらなければ合計が2音以内の詩型とし、38で句が無ければ旋頭歌と仏足石歌の両方を示す。どれにも近くなければ「音数 52」のように数だけを示す。音数は Server が `POST /api/description/mora` で数える（SudachiPy の読みから数え、拗音は前の字と合わせて1音、促音・撥音・長音は各1音）。辞書が読めない字は推定で数えて「約」を付け、Server の答えが無い間は文字数の合計で判定する。英語は行数で、形式に近いときだけ名前を示す（例「Lines 3/3 (haiku)」）。1行は形式としない。2行は Couplet、3行は音節が17以下なら Haiku でそれより多ければ Tercet、4行は Quatrain、5行は各行の音節が 2-4-6-8-2 からそれぞれ1以内なら Cinquain、14・19・39行はそれぞれ±1行以内で Sonnet・Villanelle・Sestina とする。音節は Server が `POST /api/description/syllables` で、同梱した CMU Pronouncing Dictionary（BSD 系ライセンス）の発音から数え、辞書に無い語は母音のまとまりから推定する。日本語と英語の判定は、設定の「その他（サーバー）」でそれぞれ切れる（既定は両方オン）。切った言語は数（文字数・行数）だけを示し、Server に数を尋ねない。入力は一切ブロックしない。記述欄と作品編集メニューの「記述を変える」は同じ表示を使う。長い記述を否定する文言や評価表示は出さず、数字のカウンタと淡い濃度変化だけで、型の存在を静かに示す。

### 9.3 最初の一行

「何を描くか」ではなく「何が心に留まっているのか」を書くもの。そこからLLMが、DDLを引き出す。

---

## 10. 品質・エラー対策

### 10.1 典型的なエラー

1. トークンが長すぎる（入力の問題）
2. 生成されたJSONにエラー（変換の問題）
3. 指示に相当する描画処理が生成できない（表現の問題）

すべて「記述とスキーマの距離」から来ている。記述がスキーマから遠いほど、LLMの解釈が必要になり、失敗確率が上がる。

### 10.2 制約のレイヤー

| レイヤー | 対策 |
|---|---|
| Layer 1: 入力制約 | 記述の語彙・文法・長さを制限 |
| Layer 2: 変換制約 | システムプロンプトでスキーマ厳守を指示、Few-shot examples |
| Layer 3: 出力制約 | Sanitizerで JSON エラーを自動修復 |

### 10.3 制約設計の本質

制約を厳しくすればエラーは減るが表現の自由度も下がる。制約を緩くすれば表現は豊かになるがエラーが増える。
DDLの制約設計は**「どこまでをシステムが保証し、どこからをLLMの揺らぎに委ねるか」の境界線を引くこと**である。

### 10.4 補修と無発明

coerce は記述と typed meaning に明示された内容を Score へ届けるための限定的な delivery / safety 境界である。新しいアクセント、近接反応、消失痕、視覚的事件、構図の支点、relation、色、形を発明しない。

無効値や解決不能な関係は、意味を推測して補わず、警告付きの drop、明示的な failure、または読み取り互換の経路として区別する。補修を品質の底上げや発火率の floor に使わず、同じ定型部品が現れる経路を作らない。

Lock検証済みの中間フィルタの結果からactual Scoreへ下ろす共有境界は、旧StopとOmitAndContinueの入力を受けるが、recoverableな意味エラーでは同じ局所回復を使う。元meaningを削らずexecution projectionだけを縮め、appearance field、source instruction、Macro Emit / subtree / invocation、Ground、coordinated group、relation instructionの実際の省略単位をsource / generated ownerとspan付き診断へ残す。recoverableなrelation失敗はerrorを記録してrelationだけを外し、描画可能なmemberとgroupを残す。全単位が省略された場合と、owner joinまたはhost contextの整合性が壊れた場合は停止する。どの入力もLLM、推測、clamp、index再圧縮によるrelation再解決を使わない。

---

## 11. テスト戦略

### 11.1 評価軸の分離

| 機械判定 | 人間（またはLLM）判定 |
|---|---|
| JSONがvalidか | 意図を反映しているか |
| 全primitiveが実装済みか | 芸術的に面白いか |
| トークン長が範囲内か | 揺らぎが適切か |
| レンダリングが完了するか | — |

CLI の judge metric（`visual_event`、`negative_space_pressure`、`motion_energy` など）は、急な品質崩壊や実装回帰を見つけるための診断値である。Build 448 で JP #23 のように低い `visual_event` と高い人間評価が乖離する例を確認したため、これらの指標を最終的な作品評価や受け入れゲートとして再調整しない。品質の最終判断は §8 の事後選択、すなわち人間が並んだ作品から選ぶ行為に属する。

### 11.2 評価の層

品質は複数の層で評価する。

- API・DB・schema・composer・interpreter・renderer・決定的フォールバック挙動のバックエンドテスト
- フロントエンドの Svelte check と本番ビルド
- CLI によるベンチマーク生成
- 保存されたベンチマーク要約とコンタクトシート
- 生成された SVG / PNG の目視確認
- 不正・曖昧・感情的・会話的・矛盾した指示によるストレステスト

### 11.3 ベンチマークが見るもの

- 指示書を書く送信が入力の文脈を丸ごと保つか
- 中間フィルタが明示意味を保ち、何も発明しないか
- 共有compiler／lowererが明示DDLを保持し、不成立だけを診断付きで局所省略するか
- 決定的フォールバックが講評に足る量の DDL 内容を保つか
- renderer が DDL の特徴を可視にするか
- 出力に十分な余白・揺らぎ・芸術的な焦点があるか

現行の render core 調整は、CLI ベンチマーク要約の作品ごとに明示の品質指標を記録する — `constraint_adherence`・`negative_space_pressure`・`motion_energy`・`color_resonance`・`visual_event`・`figurative_risk`。これらの judge metric は退行センサーであって、最終的な受け入れゲートでも人間の選択の代替でもない。Build 448 で機械採点と人間の講評の乖離（とくに JP #23）を確認したので、好みの作品を高く出すために指標を再調整してはならない。フォールバックの使用・サーバーのハードタイムアウト・モチーフのヒント・存在数・色の痕跡・構図マーカーは別に記録する。待ち行列や再試行の時間は診断専用で、主要な品質指標としては扱わない — 無料の推論エンドポイントは外部の待ち行列の挙動に支配されうるからである。

NVIDIA の無料 API を試すときの所要時間も同じく運用メタデータとして扱い、芸術的な品質の信号としては扱わない。待ち行列の遅延はサービスの混雑を示しうるが、成功した作品を美的・構造的な講評から除外する理由にはならない。

**現在の実装状況の棚卸しは 2026-07-28 に [実装状況](docs/spec/implementation-status.ja.md) へ移した**（2026-08-02 から日英の対で維持し、日本語が正本である）。

### 11.4 テスト計画の履歴

完了済みの PoC、初期自動テスト計画、モデル名、着手順は [CHANGELOG.ja.md](CHANGELOG.ja.md) と [公開履歴アーカイブ](docs/history/changelog-v0.1-v1.71.ja.md) に置く。現行の検査層と受け入れ境界は §11.1〜§11.3 を正とする。


---

## 12. 二段階変換アーキテクチャ

現行pipelineは共有authoring state machineが管理する。記述から指示書（可視DDL）を書く工程、可視DDLの保存とtyped compile、必要なknown-hole補完、決定的な中間フィルタ／lowerer、共有rendererから成る。新作では旧Stage 0.5を使わない。本章は各工程のauthorityと保存互換を記す。

描き方ごとに通る工程は次のとおりである。

| 描き方 | 通る工程（順） |
|---|---|
| 言葉で描く（既定） | ［写生（読み）。既定で通る］→［構図の読み・法則］→ 書く →［見比べ］→［配色］→ compile → 描画 |
| 型で描く | ［写生］→ 型を埋める → 構図の読み → 法則 → 配色 →（穴が残れば）補完 → compile → 描画 |
| 画像から描く | ［画像の色カタログ］→ 画像から書く → 画像との見比べ → compile → 描画 |

［］は札や設定で通るかが決まる工程。言葉で描くの見比べは、どの描画モデルでも試みる。画像から描くの見比べは、描いた画を host が描けない時は飛ばす。記述から色カタログを自動で選ぶ時は、どの描き方も最初に色カタログを通る。プラグインの書き下し、中間フィルタ（旧 Stage 1.5）、lowerer はモデルを使わず compile の中で行う。描き方を問わず、指示書を作るまでのモデルの送信を「指示書を書く」と総称する。

識別子との対応：API・DB・保存した作品の `stage1_model`・`stage2_model`・`stage1_*` などの欄、CLI の `--stage1-model` は名を変えない。`stage1_*` は補完以外の送信（写生・型を埋める・構図の読み・法則・配色・書く・見比べなど）の設定、`stage2_*` は補完の設定を言う。答えの上限や予算は、送信によって別の欄を持つ（書く・見比べの`image_*`など）。Webでは一つの描画モデルを全ての送信に使う。

### 12.1 可視DDLを境界とする二段階変換

記述から可視DDLを作る段階と、可視DDLを検証してScoreへ下ろす段階を分ける。二つのLLMに同じ描画意図を推測させる構成ではない。Direct DDLは最初の段階を通らない。

```
ユーザー記述
    ↓ 指示書を書く（型を埋める・書く・画像から書く）：可視DDLの生成
可視DDL（コア語彙とlockされたMacro呼出） ← 作者が直接記述・編集できる
    ↓ 共有compiler：known holeがあれば補完候補と作者承認・CAS保存
    ↓ 対象の句があれば置き手の数字を承認なしで検査・CAS保存
    ↓ 決定的な中間フィルタとlowerer
JSON Score
    ↓ 共有renderer
SVG
```

### 12.2 可視DDLとScore生成を分ける理由

置き手は可視DDLの対象の数字だけを返す。補完と異なり作者の承認を求めず、共有coreが検査して書き込む（§12.17）。

可視DDLを意味の境界にすることで、元の記述にある曖昧なニュアンスが、作者に見えない経路でScoreへ入り込むことを防ぐ。書き手はDDLを読み、意図を確認して編集できる。

LLMは記述からDDL候補を作るか、compilerが明示したholeへのpatch候補を返す。構文の検証、明示属性の保持、個数・資源の扱いとScore構造化は共有Rustが決定する。補完候補も可視DDLの承認・保存を経由し、Scoreを直接上書きしない。

### 12.3 DDLコンセプトとの整合性

二段階変換は、DDLの哲学と構造的に一致する。

SPEC Section 5 の三層パイプラインに二段階変換を組み込むと：

```
記述（母語・自由な言葉）
  ↓ 第一段階：指示書を書く
正規化DDL（コア語彙のみ）          ← ここが「霧が払われる瞬間」の実体
  ↓ 共有compiler／中間フィルタ／lowerer
楽譜（JSON Score）
  ↓
演奏（SVG）
```

「記述 → 正規化DDL」の段階こそが、記述者自身に自分の意図を可視化させる場面である。「佇ませる」のような曖昧な言葉が、「中心付近に、細い線で、わずかに揺らぎを与えて置く」のようなコア語彙に分解される。この分解が記述者にフィードバックされることで、自分が何を書いたかが初めて見える。

短歌で言えば、自分が書いた一首を他者が読み解いてくれる感覚に近い。読み解きと自分の意図のズレが、次の記述を生む。

### 12.4 正規化DDLの形式

位置の句（DDL 33、DDL engine 81）は一つの字句である。日本語では文頭・読点・「を」の後に置き、最後に「に」を書く。英語では独立した `at`・`in`・`on` に続ける。各言語の形だけを読む。

| 形 | 日本語 | 英語 |
| --- | --- | --- |
| 点 | `「月の下」（横0.5、縦0.7）に` | `at "below the moon" (horizontal 0.5, vertical 0.7)` |
| 範囲 | `「空」（横0〜1、縦0〜1/3）に` | `in "sky" (horizontal 0 to 1, vertical 0 to 1/3)` |
| 二点 | `「斜め」（横0、縦1から横1、縦0まで）に` | `on "diagonal" (from horizontal 0, vertical 1 to horizontal 1, vertical 0)` |
| 未配置 | `「岸」（）に` | `at "shore" ()` |

「」・`"…"`・`“…”` は最初の対応する閉じまで、改行なしの1〜200 Unicode スカラー値。中の句読点、前置詞、数字、括弧、語を解釈しない。名を引くには『』を使う。閉じと括弧の間は空白可。日本語の括弧と区切りは§18の範囲と同じ。英語の予約語は大小を問わない。

題だけの行を保護し、引用と括弧の組を引用なしの二点・範囲より先に探す。左の境界、上限内の閉じ、続く括弧、日本語での括弧の後の「に」のどれかが欠けたら、後の文を隠さないよう字を消費せず従来の読みへ戻る。空でない括弧の中が日本語で「横」、英語で `horizontal` か `from` で始まらないときも同じ。これらの頭で始まる数の形が崩れていれば§12.17の誤りとする。「から」か `from` があれば二点、それ以外で「〜」や `to` などの範囲記号があれば範囲、残りは点とする。言語の自動判定から題と句の引用を除き、明示の言語を優先する。文の分割と画面比の検出から題と句を除く。引用内は `unread_words` に入れない。

第一段階の出力である「正規化DDL」の形式は、以下の設計方針で決定する。

**方針: 自然文のリズムを保ちつつ、コア語彙に限定する**

```
正規化DDL（例、実コーパス形式）:

  「中心」（横1/3〜2/3、縦1/3〜2/3）に鉛筆の細い線をひとつ置く。線は小さく揺れる。
```

Typed DDL compilerでは、この例の第二文は第二のdrawable entityを作らない。`は` / `が`、または意味同等の英語determinerを伴うcanonical headが、一意な先行entityを再導入するとき、後続predicateを同じentity / instructionへ結ぶsource-preserving continuation edgeとなる。Target候補がない、複数ある、clause境界が不明瞭である、またはunknown / conflictを含む場合はtyped issueとしてfail closedし、first / nearest / lastで推測しない。

Continuationはreintroduced head、subject marker / determiner、predicateの正確なsource spanとclause provenanceを保存する一方、canonical semantic bytesにはlocalized surfaceを含めない。Headとmarkerはcontinuation syntax、predicateの明示modifier / actionはtargetのstructured fieldとしてそれぞれexactly once配送され、元のquantity、position、relation、Ground、MacroInvocationを作り直さない。既存relationの`previous_one` / `previous_two`は明示relation edgeのtargetであり、このmarked-subject continuation targetとは別である。これはJSON Scoreより前のvisible typed semantic graphである。後節にあるJSON Score例はこのgraphそのものではなく、Score / Rendererへのloweringとdefault裁定は共有lowererの責務であり、本規則はそれらを開始しない。

たとえば`赤い円を中心に置く。`と`円を中心に置く。円は赤い。`は、同じ対象と明示指示へ一意に解決されるなら同じsource-independent canonical meaningを持つ。前者のinlineと後者のcontinuationのsource span、rhythm、continuation edge / target、binding、provenanceはそれぞれ保存され、full compiler-lock attestationは一致しなくてよい。

英語の文法語は字句解析と後段の文法判定を通じてASCIIの大小文字を区別しない。例えば背景の`the / background / with`やfillの`with`は、大文字を含む表記でも小文字と同じ文法的意味を持つ。入力全体を小文字化せず、作者のsource bytes、spanとprovenanceを保持する。Macro名など別のidentityの照合規則は、この規則で変更しない。

既存の文法markerは共有Rustの同梱定数表で認識し、typed identityと入力ごとのsource spanを下流へ渡す。対象はJAの`を / に / で / の / は / が / へ / と / 背景 / 組 / して / 繰り返して / 段々に移して`と、ENの`with / in / at / on / to / of / a / an / the / and / background / group of / repeating / shifting through`である。同じ語の複数の文法的役割はcapabilityと既存の句構造で区別し、下流でsurfaceを再分類しない。意味語彙はSaijiki、句の結合とowner決定は既存compilerが所有する。配置の意味を選ぶ`重ねて / 並べて / overlapping / side by side`はこの表へ含めず、既存の配置構文として扱う。表の追加による新語・別名・描画意味の導入、外部辞書の読込み、保存形式へのregistry版追加は行わない。

型を埋める工程、camera projection、hole補完は既存の共有grammar helperを使い、その有限構文で必要なmarkerだけをidentityから参照する。表全体をpromptへ列挙せず、文法表の一元化を理由に推奨構文、Score、renderer、保存済み作品の意味を変えない。

単独図形のhead前修飾・数量・動作・配置方向を結ぶ既存の構文説明は、初回生成とcamera projectionにも共有する。補完専用の未指定属性追加禁止、確定binding、局所patchの返却条件は補完側に残し、初回の詩からの視覚解釈へ混ぜない。既存の組・順序配置、歳時記語彙、macro署名、応答schemaとcompilerの受理条件を保持する。

生成用の歳時記projectionは既存assetの語形だけを列挙し、表示・参照用の既定注記を語形へ連結しない。参照用の注記と既定値は保持する。初回生成とcameraは同じprojectionから描画headを示し、道具・連続性・面の属性との役割を分ける。地、背景、宣言されたparameterだけのmacro呼出しを図形命令と区別し、必要な対象や結合不能な明示指定を削って形式だけを成立させない。

単独図形の共有grammarは、修飾句が接続を持ちheadを含まないこと、数量句が数と助数詞の完結した単位であることを明示する。歳時記外の太さ・相対寸法・正形・辺数の語形は、認識処理が使う既存parser定義の読取りprojectionを共有し、prompt専用の別語彙表を作らない。形修飾は有限の正則性制約であり、自然物名から自由な形容語を作るslotではない。既存の境界・後続head条件と受理可能な組合せは変えない。

**題の行とまとまり（DDL 27・DDL engine 72、2026-10-27 作者）。** 括弧で囲んだ名だけの行は題の行である。日本語は`「灯台」`、英語は`"lighthouse"`（左右の引用符`“lighthouse”`も同じ）で、名はその題の括弧の字を含まない。題は、次の題の行までの文のまとまりに名を付ける。

- 空行は飾りで、意味を持たない。最初の題より前の文（画面比の宣言・地・背景など）は、どのまとまりにも入らない。
- 名の無い題（`「」`・`""`）は、まとまりを終える。物の後ろにどのまとまりにも入らない文を置くときに使う。
- 同じ名の題をもう一度書くと、同じまとまりの続きになる。描く順（後の文が上に重なる）を変えずに、離れた文を一つの物にできる。
- 題は後ろの文の名で、属性を持たない。見出し付きの「面: ...」「地: ...」（下の却下した選択肢）とは違う。文の中の「」（`「赤い円」を中心に置く。`など）は題ではない。
- 題は描かない。字句解析は題の行を同じバイト数の空白として読むので、題は命令を作らず、文の番号を取らず、診断を出さず、種の材料（`canonical_ast_bytes`）にも入らない。題を足したDDLの楽譜は、題の無い同じDDLの楽譜と同じである。
- 意味の文書（`SemanticDocumentAst.chunks`）は、まとまりごとに名と、その題の後に形のheadが立つ命令を持つ。種の材料には入れない。
- 言語の判定は、題の行を除いた本文で行う（題はどの字の名も引くため）。記述の判定も同じ規則を使う。
- 題を書くのは、構図と法則ありの読んで描くの確定（§12.6.7）と作者である。保存済みのDDLには足さない。
- 歳時記の移し替え（v1→v2）は v1 の文書だけに当たり、題を持つ文書には当たらない。次の移し替えを作るときは、題の行を飛ばす（名は記述の語で、描く語ではない）。

**却下した選択肢:**

| 形式 | 却下理由 |
|---|---|
| 完全自然文（「中心付近に、細い線を、わずかな揺らぎで置く」） | 第二段階で再度「解釈」の余地が残る |
| 構造化リスト（YAMLライク） | コードっぽく見える。記述の楽しさを削ぐ。似たようなグラフィック記述言語が存在する |
| 関数呼び出し風（`置く(対象=線, 位置=中心)`） | コードに近すぎる |
| 分離修飾行（「揺らぎ: 小」を独立行で書く初期案） | 実装では採用されなかった。運動語彙は「線は細かく揺れる。」のようにインラインの文として書く（fixture コーパスが正）。面・地も同じで、見出し付きの「面: ...」「地: ...」は採用しない（2026-09-24にSPECから外した）。地は「和紙。」のような一文、面は図形の修飾語として書く。題の行（DDL 27、上の「題の行とまとまり」）は後ろの文の名で属性を持たないので、この却下には当たらない |

**採用形式の特徴:**
- 自然文のリズム（短歌的な読み心地）
- 語彙はコアに限定（「置く」「細い」「鉛筆」など）
- 運動語彙はインラインの文。面の質は図形の修飾語、地は「和紙。」のような一文で書く
- 日本語版と英語版でフォーマットの構造を共通化
- **記述者の目に触れる前提で設計する**（解釈フィードバックUIで表示される）
- 指示書を書く送信が記述から素材を解釈した場合は、その選択をvisible normalized DDLへ明記する。入力が明示した素材は保持する
- 記述者がdirect DDLを書いた場合、または生成DDLを編集した場合は、てざわり等の省略を許容してtyped meaningを`unspecified`のまま保持する。Texture / context、primitive type、語順、現行Score defaultからhidden推測または挿入しない
- 図形の大きさは数の寸法（半径・直径・幅と高さ・一辺・長さ・弦長と矢高）で記し、明示した数と省略を区別する。複数の数値寸法は独立した寸法候補として保持し、複数候補はtyped診断を出して最小の代表寸法へ相似に回復する。歳時記 v4 までの大小の段階（特大・巨大を含む有限9class）と全幅／半幅は、新しいDDLでは読まず、移行が数の寸法へ書き換える（§3.3）。unknown degreeと曖昧なownerはtyped issueにする
- エッチングなどの道具はvisible DDLが明示した場合だけexplicitとなる。型を埋める工程のfew-shotの品質方針とdirect DDL compiler semanticsを混同しない
- 現行actual Score経路は、対応する単独図形のplace / draw、反復するline_up / scatter / tile / fill、組とMacro Emitへ、共有geometry resolverとresource-awareなcompact materializerを適用する。通常寸法・大小倍率・属性と位置の省略解決、および明示数値・名前付き領域・数値範囲・二点間の指定は§18–19の共通規則へ従い、count1または`place:center`だけに限定しない。旧Stop / OmitAndContinue入力にかかわらず、recoverableな対象外意味やpalette context不足は独立fieldまたはtyped実行単位だけを省略して残存Scoreと診断を返す。両modeとも元meaningを変更せず、この共有Rust経路を通常Server／Web／Androidが使用する

### 12.5 描画とVisionのモデル

公開はモデルごとに一つで、描画と画像の選択は別々に保存する。画像を添えた要求に提供元が 429 以外の 4xx を返した場合、見比べは再送せず、直す前の指示書で仕上げ、`stops` に理由を残す。Web は画像タブと画像フォルダで `provider_rejected` に画像を読めない可能性を添える。`chatgpt` または `detail` がある失敗は従来の案内を使う。奥書はこの断りを 502 と `detail.code: provider_rejected` で返し、別モデルを案内する。

Server のお手本の文と奥書の生成では、通常 provider の通信・HTTP・読めない応答の失敗を 502、時間切れを 504、利用上限または利用記録の失敗を 503、設定や入力の拒否を 422、予期しない Server 側の失敗を 500 とする。ChatGPT の拒否と接続の失敗は従来の 403・503 を使う。奥書の保存で起きた失敗は provider の失敗に含めない。

Server は送信ごとに現在の設定から `send_target` を求め、DB と環境変数の鍵の有無だけを渡す。モデル一覧の対象は `model_choices` に従う。候補の公開判定では管理者が通常 provider の非公開モデルを試せる例外を Server に残し、ChatGPT の本人・登録・公開状態は例外なく確認する。URL の共通検査に加えた Server 固有の scheme やネットワーク先の制限はない。

共有 core の `model_catalog` は既存の口に `send_target`・`model_choices`・`initial_model_selection`・`url_valid` を追加する。`send_target` と `model_choices` の `host` は `server`・`swift`・`android`、`stage` は `stage1`・`stage2`・`vision`。`operation` は `pipeline`（`effect` に core の provider effect tag）・`vision_advice`・`okugaki`・`demo`・`camera`・`camera_observation`・`model_inspection`（`inspection_kind` は `text`／`image`）。用途は core が操作と effect から決める。Android の `camera` は写真から描く道で、公開したモデルを選べる。`camera_observation` はそれとは別の写真の観察で、プランは使わない。プランはデモでは Server のみ、画像のモデル検査では Android のみ使用できる。Android は奥書を持たず、モデル比較の描画は pipeline として扱う。host は API key の有無だけを `keys` の provider ID ごとの真偽値として渡し、鍵そのものを渡さない。

`providers` は ID をキーとする object で、各行は任意の `id`（指定時はキーと同じ）・`label`・`kind`・`base_url`・`default_base_url`・`active`・`requires_api_key`・`rate_limits`・`models`・`enabled_models` を持つ。`models` は少なくとも `id` を持つ object の配列で、評価も持てる。`enabled_models` は model ID から真偽値への object。鍵要否が無い組み込みは定義の値、利用者追加は false とする。同時実行の上限は既存の `provider_concurrency` と同じ組み込み定義から取り、定義がなければ 0 とする。未導入や退役の prefix と sign-in の名も参照の分割では認識するが、bare 名の所有に sign-in を入れない。`user_settings` の段別 `*_provider`・`*_model` は曖昧または未指定の参照の落ち先。`sign_in` は本人の `connected`・`eligible`、固定した `owner`・`profile_id`・`generation`、現在の `active_owner`・`active_profile_id`・`active_generation`、本人の公開 `models`（各 `id`・`enabled`）を渡す。core は固定値と現在値の一致を確かめる。host は本人確認と保存を受け持つ。

`rate_limits` の欄は `rpm`・`tpm`・`rpd`。`sign_in.eligible` は host が接続のモード・scope・本人の利用資格を確かめた結果で、無い場合も利用不可とする。`model_choices` の `language` は省略時 `en`、または `ja`／`en` で、sign-in 群の表示名に使う。

通常 provider の `send_target` は `operation: model_inspection` のとき、モデルが公開されていなくても検査を拒まない。`offered` は公開の状態をそのまま返し、鍵・provider・接続設定の失敗は引き続き返す。`model_choices` の判断は変えない。

`send_target` と `model_choices` は、渡された provider の `models` を保存時と同じ規則で正規化して判断する。

`send_target` は provider・model・purpose・connection（id・kind・api_profile・base_url・requires_api_key・rate_limits・max_concurrency）・`offered`・`available`・`reason` を返し、実際に止めるかは host が決める。無効な URL の base_url は返さない。`model_choices` は provider ID をキーとする `groups` と sign-in 群の優先順 `sign_in_first` を返し、通常 provider 群の順番は決めない。`initial_model_selection` は Android の端末モデル、Swift・Server の配布物の既定を返し、従来の `user_defaults` は変えない。`url_valid` は userinfo・query・fragment だけを断る共通検査で、URL 構文と OS ごとの scheme・ネットワーク制限は host が検査する。

モデル一覧と送信の道を結ぶとき、共有coreはAnthropicのURLの末尾の`/v1`、Geminiの末尾の`/v1beta`または`/v1`を一つ外す。保存されたURLは変えない。

ChatGPT でサインインの公開、認可と登録の決まりは共有coreが持つ。HTTP、ブラウザとcallbackの入出力、署名の検証、認証情報の保存とlockはホストが担当する。

共有coreはcallbackの解析と一度限りの受け付け、同時認可の上限、用途と操作、公開設定の入力制約、登録削除の状態遷移も判定する。ServerのHTTP入力制約は引き続き422で拒否する。

Server/Webで接続・再認証に成功した後、Webはその登録のモデル一覧をキャッシュを使わず一度更新する。取得の失敗は手動更新と同じように示し、接続成功を取り消さない。設定を開くだけでは取得せず、以前の公開の選びは残る。

共有の決まりには、OAuth応答と署名鍵の選択、JWTの時刻と識別子、公開設定の対象登録、quotaの停止と再開、登録の競合と上限、表示欄、更新時の一覧破棄、サインアウト時の失効判断も含む。

ServerのChatGPT でサインインは、runの開始時に本人・固定した登録IDと世代・接続状態を検証し、有効期限内のモデル一覧キャッシュを通信ロックを待たずに読む。一覧の更新が必要なとき、登録ごとの通信ロックが使用中（ほかの所が一覧を更新している最中）で保存済みの一覧があれば、開始時はその一覧で判定する。ロックが空いていれば一覧を更新し、保存済みの一覧がなければロックを待つ（2026-11-21）。描画の送信は、必要なら通信ロックを取って一覧を更新し、モデルの提供を再確認する。送信そのものは通信ロックを持たず、登録ごとに同時に4本まで進め、超えた分は空くのを待つ（2026-12-26 作者。それまでは1本ずつ）。描画の各段・画像の読み取り・デモの指示書など、その登録を使う送信の全てが、この4本を分け合う。トークンの更新は、これまでどおり利用者ごとに1つずつ行う。利用枠の上限に当たると、新しい送信を止め、もう送った分は答えが届くまで待つ。その描画も次の送信で止まる。その時に進んでいたトークンの更新は、新しいトークンを保存してから止まる。開始時の一覧取得のロック待ちの時間切れ・通信障害・一時的な提供元の失敗はHTTP 503 `chatgpt_transport_unavailable`で返す。実際の未提供・非公開は403 `model_not_offered`とし、接続や利用枠の拒否はその理由を保つ（2026-10-20）。

Server の ChatGPT 描画では、送信の締め切りを、同時に送れる本数の中に入った時から数える。その締め切りには、必要なモデル一覧とトークンの更新、送信、応答の読み取りが入る。空くのを待つ間は実行の取り消しやセッションの検証失敗で中断できる。待ち時間は Server ログにミリ秒で記録し、core に返す試行の経過時間から除く。送信前に失敗し、観察の要求記録が作られていない場合も、元の失敗分類を保つ（2026-11-21）。

設定「ChatGPT でサインイン」は独立したタブで、表示・操作などの既存設定を同時表示しない。固定の戻りの番号を持たない自己ホストの「inku ChatGPTで接続」はブラウザ側Macの専用アプリを開く。起動リンクにはinku本人ID・選択登録ID・明示同意・固定のブラウザ指定（Chrome／Brave）・表示言語（日本語／英語）を載せる。Braveは公開の`navigator.brave.isBrave()`で識別し、認証も同じブラウザで開く。開けない場合に別のブラウザへ自動で切り替えない。接続先確認・完了／失敗の案内とcallback画面も表示言語に合わせる。Macで接続先を確認してから認証し、保護された経路で一登録を移送する。OAuth code/tokenをLAN HTTPへ載せない。

接続完了後は「モデル設定を開く」と案内し、設定「モデル」のChatGPT でサインインで、他providerと同じ「モデル選択」から一覧を取得・選択・保存する。取得中、件数、モデル名、空の一覧と通信・認可の失敗を表示する。取得しただけでは公開しない。公開したモデルは本人の描画・画像・奥書の候補に出る。絞り込みはすべて／公開中／非公開を使う。全ての送信に共通の描画モデルを明示選択する。公開設定はowner・登録ごとに暗号化保存し、登録の同一identityへの再認証・再importで保持する。普通の利用者にも本人のモデル設定だけを提供し、共有providerのAPIキー・接続・rate設定の管理者権限は維持する。共有registryとbare名所有へ混ぜない。一覧と保存はowner・選択登録・generationを照合し、画面を開くだけでは外部一覧取得しない。未公開・提供終了モデルの保存指定は利用不可として保持する。

ChatGPT でサインインのサービスの名前（日英の名札と略称「SIWC」）と群の並びは、共有coreの`core/crates/inku-pipeline/data/sign-in-services.json`が持ち、model_catalogのaction `sign_in_services`・`provider_groups`が返す。サインイン済みの利用者には、Webのモデル設定・モデル選択・モデルの選びの一覧でこの群を最初（Ollamaとほかの全ての群より前）に置き、ほかの群の順は変えない。`GET /api/models`も`drawing_catalog`と`vision_catalog`でこの群を最初に返し、群に`labels`（`ja`・`en`）と`abbreviation`（`"SIWC"`）を付け、Webは画面の言語の名札を出す。`POST /api/model-references`は任意の`language`（`"ja"`／`"en"`）を受け、coreの`resolve_display`がその言語の名札と`provider_abbreviation`を返す。履歴帯はこのモデルを`SIWC GPT6.1So`と略す（それまでは`Ch GPT6.1So`）。入力の欄で選んだモデルの横のリンクは「利用枠を管理」で、https://chatgpt.com/settings/usage を開く。未接続の失敗は「ChatGPT でサインインしてください。」と出す（2026-11-14 作者）。

設定「ChatGPT でサインイン」の見せ方（上の状態の行、上の操作と試みの最中の操作、未完了の登録、登録ごとの状態と操作、押せるか、接続済みの案内）と、公開するモデルの選びの決まり（各行の選択可否、全選択は選べる物だけ、変更の有無と一覧の取り直し、保存の本文、管理者が変えた共有の評価）は、共有coreの`sign_in_connection_view`と`sign_in_publication_draft`が答える（2026-11-14 作者「共通部分は可能な限りCORE側に」）。Webは`POST /api/me/chatgpt/view`に画面の持つ状態（接続の状態・試み・busy・直前の印・直前の解除か削除と失効を確かめたか）を、`POST /api/me/chatgpt/models/draft`に公開設定・下書き・一つの編集・管理者か・評価の下書きを渡し、Serverはserviceを足してcoreの答えをそのまま返す。どちらも何も読み書きしない。保存は答えの`save`を`PUT /api/me/chatgpt/models/settings`へ送る。答えが今の状態に追いつくまで、設定の操作は押せない。解除・削除は答えの`confirm`に従い、削除と同じ2段の確かめの後に実行する（2026-11-14 作者「確かめの窓を全てに実装」）。文言の表と確かめの形はホストに残す。

Androidは端末内の本人single-user hostとして、設定「ChatGPT でサインイン」から端末のChromeとloopback callbackで直接認証する。Macからの移送やServerの資格情報を使わず、本人のscopeと登録ごとの公開catalogを検証してResponsesへ接続する。tokenと公開設定はKeystoreで暗号化したbackup対象外のアプリ領域へ保存する。独立した設定、初回の利用枠の案内、本人のモデル公開、固定した登録ID/generation、切断時の停止を同じ意味で扱う。Androidの詳細は[ANDROID_SPEC.ja.md](android/ANDROID_SPEC.ja.md)に記す。

ChatGPT でサインインのモデルの評価は、ほかの提供元と同じ形で正本の `chatgpt` に持つ（2026-10-13 作者。それまでは登録内の`model_metadata`に本人ごとに暗号化保存していた）。モデルIDごとに、推奨度・札・概算コスト・平均秒数・速度ラベル・日英コメントを持ち、用途は持たない。管理者の手直しは`PUT /api/settings/models`の`providers.chatgpt.models`（古い`chatgpt_models`も受ける）で保存し、各要素はそのモデルの評価を丸ごと置き換え、ほかのモデルの評価は保つ。札は共有の評価から決める。どの提供中モデルを公開するかは本人の登録に残し、`PUT /api/me/chatgpt/models/settings`は`profile_id`・`generation`・`published_models`を使う。旧`model_purposes`や評価（`model_metadata`）を保存しようとした場合と、草案に旧`toggle_purpose`を送った場合は422で断る。更新前から開いているWeb画面は読み込み直す。登録に残る旧`model_metadata`は読まない。本人の一覧とモデル選択には共有の評価を重ね、ノンサポートのモデルは公開できない。公開モデル選択の評価の欄は管理者にだけ出す。他owner・別の選択登録・古いgenerationからの保存は拒否する。macOS と Android は同梱した正本から同じ評価を読む。

Responses/SSEは補助のassistant message・reasoningと、必要な一つの`inku` namespaceの`submit_pipeline_response`を区別する。描画には完了応答の関数引数だけを採用する。本文だけの応答、refusal、未知tool、複数関数・部分応答は拒否し、形式不一致では再接続を促さず診断を案内する。形式診断logはtype/name/namespaceだけで本文・引数を含めない。ストリームの途中の`error`イベントは、イベントの最上位の`code`・`param`で読む（2026-10-13）。HTTPのエラー本文と`response.failed`の読み方は変えない。要求本文、SSEの読み方、失敗の分類、本人のモデル一覧の読みは共有coreの`provider_wire`（`inku.provider-wire.v1`）が持つ（2026-10-17）。描画の要求本文の最後には、system promptと応答schemaのdigestを`prompt_cache_key`（`inku-`と16桁）として付け、同じsystem promptと応答schemaを持つ要求を同じキャッシュへ振り分けさせる（2026-10-25。法則の段・配色の段では、同じ言語の作品が同じ鍵を持つ）。書く回・見比べ（`write_description_ddl`・`review_description_ddl`・`write_image_ddl`・`review_image_ddl`）の鍵は、systemのうち、最初の`\n# response_schema\n`の次の行（2026-12-08は1行の応答schema、2026-12-09からは短い定数の1行）の終わりまでの前置きと応答schemaのdigestとし、同じ作品の書く回・見比べ・聞き直しが同じ鍵を持つ（2026-12-08、頼む文の最適化 BI。プラグインの語の無い最初の書く回の鍵は前と同じ）。system promptは最上位の`instructions`ではなく、`input`の先頭のrole `developer`のmessageに全文を置き、要求には`prompt_cache_key`と同じ値の`session-id`ヘッダを付ける（2026-12-10）。このヘッダが無いとプランはキャッシュから何も読まず、gpt-6.2以降は最上位の`instructions`を`input`の後ろに置いてキャッシュしない。Visionの要求も同じ形で送り、本文の最後に、system promptと（schemaの代わりの）`null`のdigestを`prompt_cache_key`として付け、同じ値を同じヘッダにする。他のヘッダはサービスの表のとおり。hostは流れ全体の上限を守りながら流れを最後まで受け、coreが1回で読む。途中の`error`イベントの後も流れが閉じるまで受け、答えと失敗の印は以前の逐次の読みと同じになる。失敗の印ごとのpipelineの失敗の種類と次の行動（`usage`・`retry`・`consent`・`settings`・`models`・`edit`・`reconnect`・`diagnose`）は、coreの1つの表（`chatgpt_failure`）が決め、Server・Android・Swiftが自分で出す印も同じ表を引く（2026-10-17）。表に無い印は診断を案内する。流れは、応答が名乗る`response.id`（空でない160バイト以下の文字列で、流れの中で同じ）、関数呼び出しの`id`（同じ制限）、同じ呼び出しの`call_id`の一致を確かめ、外れれば`chatgpt_response_invalid`とする。本人のモデル一覧は、公開できない行（オブジェクトでない、`slug`・`display_name`が空、UTF-8で`slug` 256・`display_name` 512バイトを超える）と同じ`slug`の2行目以降を落とし、一覧全体は捨てない。表と規則の行は共通の試験データ`server/tests/data/provider-wire-cases.json`にある。

完了イベントのoutputが空・NULL・省略の場合は、先行する`response.output_item.done`で確定した一つの関数を使う。deltaだけでは採用せず、`response.completed`の成功状態と引数の一致・サイズ上限を要求する。形式診断にはstream中と確定済みの関数件数も含める。新しい描画の開始時は前の失敗表示を外し、現在の選択モデルで実行する。共有pipelineの親作品とauthorityは保持する。

予約provider `chatgpt`（ChatGPT でサインイン）は本人OAuth・scope・本人catalogによる接続である。明示有効化、`developer_mode || single_user_mode || (INKU_CHATGPT_SELF_HOSTED=1 && verified_self_hosted_startup)`、検証済みlocal/self-hosted起動を要求し、管理者にも迂回を許さない。`chatgpt:<slug>`を共有APIキー接続やbare名の所有へ混ぜず、利用不可でも保存指定を保持する。両段共通の描画、写生文、カタログ選択、構図の読み、法則の段、配色の段、可視hole補完をResponses/SSEへ接続し、Rustのprompt/schema/retry・Score/SVGは変えない。構図の読みと法則の段と配色の段は観測を型を埋める工程から分けてそれぞれ`composition`・`laws`・`colors`に記録し、使えないときの既定fallbackは共有Rustへ委ねる。実行のowner/profile/generationを固定し、quota・cancel・sign-out・モード変更で追加通信と遅い結果を停止する。Server/WebのVision推敲・奥書も開始時のowner/profile/generationを固定し、Responsesへuserの`input_text`と画像data URLの`input_image`を送る。tools・temperature・出力token上限は送らず、完了した応答の`output_text`を連結して読む。送信前に本人の一覧と公開を検証し、違反は`chatgpt_model_not_offered`。奥書cacheは登録・世代を分離し、cache hitでも資格を確認する。デモ指示生成も本人の owner・登録・世代を固定して、公開モデルへ Responses/SSE で種の文を送る。モデル検査へは提供しない。[接続・移送・復旧](docs/guide/chatgpt-plan.ja.md)を参照。

通常ログインのリリース版コンテナは`INKU_CHATGPT_PLAN_ENABLED=1`と`INKU_CHATGPT_SELF_HOSTED=1`を明示すると、`inku-server`から自己ホストの検証入口へ進み、1 worker・reloadなしで起動する。developer modeやログイン省略を要求しない。直uvicorn起動は有効にならず、recipient/import CLIもAPI起動の証明にはしない。認証はUID 10001の`/data/chatgpt`（0700 directory・0600 file）に独立保存し、volume上のhost IDと専用鍵を再作成後も保つ。Macで新規認証して一登録だけを保護移送し、コンテナだけがrefreshを所有する。固定設定の`helper_target=container`だけを起動URIの`target=container`へ反映し、ソース版の既定はtargetを省略する。

コンテナで固定の番号を公開した時は、Server が自分でブラウザの戻りを受ける。`INKU_CHATGPT_CALLBACK_PORT`（1〜65535）がサインインの戻りの番号を、`INKU_CHATGPT_CALLBACK_BIND`（IP アドレス。既定は`127.0.0.1`で、番号があるときだけ読む）が待ち受けのアドレスを固定する。不正な値は変数の名を挙げて起動を止める。Docker Desktop の 2 つの compose（`deploy/docker-desktop/compose.yaml`とソースビルドの`compose.yaml`）は番号を`${INKU_CHATGPT_CALLBACK_PORT:-18455}`、bind を`0.0.0.0`にし、PC の`127.0.0.1`にだけ左右同じ番号で公開する。redirect URI は`http://127.0.0.1:<番号>/auth/callback`のままで、ブラウザの Host も core の求める形に一致する。番号がある自己ホストは`local_helper`を返さず、`POST /api/me/chatgpt/authorize`は自己ホストでない時と同じく試みを始め、`GET /api/me/chatgpt`は`self_hosted`を真のまま`local_helper: false`を返す。Web はヘルパーの案内を出さずに「ChatGPTにサインイン」を示し、認可 URL を開いて試みを読み続ける。番号を持つ待ち受けは同時に 1 件で、約 1 秒の再試行の後も埋まっていれば`chatgpt_attempt_busy`で断る。LAN のサーバー用の`deploy/compose.yaml`は番号を持たず、Mac ヘルパーの道のままである。戻りの画面の文言は Android・Apple と共有のため、別ホストの Mac 移送への言及が残る。

MLXの`mlx-vlm`サーバーはサービス種別`mlx`（管理画面の「MLX (mlx-vlm)」）で登録する。接続先・キー・モデル一覧はOpenAI互換APIとして扱い、描画の応答は共有コアが渡すJSON Schemaをそのまま`response_format`へ渡して制約する。関数ツールは送らず、`enable_thinking: false`を明示する。コアによる応答検証と再試行の権限は継続する。登録済みサービスは種別だけを変更でき、キー・URL・公開モデルを保持する。

MLXのGemma 4は、[モデルの推奨生成設定](https://ai.google.dev/gemma/docs/core/model_card_4)である`temperature: 1.0`、`top_p: 0.95`、`top_k: 64`を明示する。低いtemperatureで同じ層を繰り返し、JSONが出力上限で途中終了する現象への対処であり、prompt・応答Schema・出力上限はそのまま使う。

**提供元への要求の推論・温度・出力枠（2026-10-13 作者）。** 思考や推論のトークンは提供元の出力上限に数えられるため、Serverは提供元ごとに次の指定を送る。要求本文の組み立てと応答の読み方は、共有coreの`provider_wire`（`inku.provider-wire.v1`）が持つ（2026-10-17）。coreは本文を以前のServerとバイト単位で同じに書き、鍵を入れるheaderの名前を返す。Serverは鍵を足して送り、受けたstatusと本文をcoreへ返す。デモの指示文もSDKを使わず、同じ本文を送る。

- OpenAI API（`api.openai.com`）の描画は、Chat CompletionsでなくResponses API（`/v1/responses`）で送る。関数1つを`tool_choice: "required"`で求め、`store: false`・`max_output_tokens`・`reasoning.effort`を送り、応答は`function_call`の`arguments`を読む。ほかのOpenAI互換の提供元の描画と、関数を使わないVision・奥書・デモの指示文は、Chat Completionsのまま。
- OpenAIの推論の指定は描画・Vision・奥書・デモで共通にする。GPT-5系・GPT-6系・o系には温度を送らない。推論を切れるモデル（gpt-5.1以降、GPT-6 Sol・Luna）には`none`を送る。切れないモデル（GPT-6 Astra・GPT-6.1 Sol、gpt-5、o系）には`low`を送り、出力枠に25,000を足す。gpt-4.1などは変えない。
- NVIDIA NIM（接続の`id`が`nvidia`）のGemma 4には、描画・Vision・デモの指示文で`chat_template_kwargs: {"enable_thinking": false}`を送る。ほかのNIMのモデルには送らない。
- Ollama（ローカルとCloud）のgpt-ossには`reasoning_effort: "low"`を送り、出力枠に8,192を足す（描画は2,048→10,240）。ほかのモデルには`none`を送る。この指定は描画・Vision（推敲の助言・奥書）・デモの指示文で共通にする。
- Geminiの思考レベルは、`minimal`を受け付けると確かめたモデルとGemmaにだけ`minimal`を、ほかには`low`を送る。`gemini-2.5-flash-lite`・`gemini-2.5-flash-image`・`antigravity-`には送らない。思考レベルを送るモデルでは出力枠に8,192を足す（描画は2,048→10,240、Visionの助言は320→8,512）。描画・Vision・デモの指示文ともtemperatureは送らず、デモの指示文にGemmaの思考の部分を混ぜない。
- Claude 5系とMythos Previewには、出力枠に思考の分として8,192を足す（描画は2,048→10,240、助言は320→8,512）。思考は切らない。Claude 4.xは変えない。デモの指示文もtemperatureを送らず、同じ枠を足す。
- 出力の上限で切れた応答（OpenAIの`status: "incomplete"`、OpenAI互換の`finish_reason: "length"`、Geminiの`finishReason: "MAX_TOKENS"`、Claudeの`stop_reason: "max_tokens"`）は、描画では答えとして使わず「応答を読めない」として扱い（§12.8）、`provider_output_limit`の行に上限・出力トークン数・思考の有無・本文と関数呼び出しの有無を残す。Visionは応答を返し、同じ行を残す。

**提供元ごとの答えの受け方と形の縛り（2026-12-07 記録）。** 描画の答えは、共有coreの`provider_wire`が提供元ごとに次の形で求める。応答schemaはどれも同じ`ordered_schema`（各objectの項目の順を`propertyOrdering`で名指す形）から作り、Geminiだけは受ける形に直して送る。Anthropicで model が `claude-sonnet` で始まる時の色カタログの段（`select_description_catalog`）だけは、鍵`propertyOrdering`を入れ子まで除いて送る（strict の tool はこの鍵を 400 で断る。項目の順は`properties`の並びに既に写してある）。「呼ぶことを強いる」は、答えの関数を必ず呼ばせる指定のことだ。「形を縛る」は、答えの引数がschemaに合うことを提供元が保証することだ。

| 提供元 | 答えの受け方 | 呼ぶことを強いるか | 形を縛るか |
|---|---|---|---|
| ChatGPT（ChatGPTでサインイン） | Responses の namespace の中の関数1つ | 強いる（`tool_choice: "required"`） | 縛らない（`strict: false`） |
| OpenAI API（`api.openai.com`） | Responses の関数1つ | 強いる（`tool_choice: "required"`） | 縛らない（`strict: false`） |
| ほかのOpenAI互換（NVIDIA NIMなど） | Chat Completions の関数1つ | 強いる（関数を名指す`tool_choice`） | 縛らない |
| Ollama・MLX | Chat Completions の`response_format: json_schema` | 関数を使わない | 縛る（`strict: true`。Gemma 4 は mlx-vlm で関数を強いると思考の印を繰り返したため、2026-10-02） |
| Gemini | `functionDeclarations` の関数1つ | 強いる（`toolConfig.functionCallingConfig.mode: "ANY"`） | 縛る（制約つき生成。schemaは Gemini の受ける形に直す） |
| Anthropic | tool use の tool 1つ | 強いない（`tool_choice: {"type":"auto"}`。claude-opus-5-5 が強いた tool を断ったため、2026-09-28。答えが本文で来た時も読む） | 縛らない（`strict`を送らない）。ただし model が `claude-sonnet` で始まる時の色カタログの段（`select_description_catalog`：色の読みと選ぶ）だけは縛る（tool の`input_schema`の後に`strict: true`。2026-12-07 作者決定、I-730） |

答えはどの提供元でもcoreが応答schemaに照らし、外れれば`schema_violation`として再試行の予算の中で問い直す。Anthropicは、呼ぶことを強いず、形も色カタログの段の Sonnet にだけ縛る。Claude Sonnet 5.5 は、縛らない時、色の読みの入れ子の項目（明るさ・鮮やかさ・暖かさのobjectと色の配列）を文字列に崩して答え、色カタログの自動選択が既定に落ちていた（I-730。5173で9件中7件、手元の14回の送りで14回とも）。strictを付けると、Sonnet 5.5 の色の読み7作品と選ぶ1件の送りが全て形のとおりに通った（2026-12-07）。Opus 5.5・Haiku 5.5・Fable 5.2 は縛らなくても形が崩れなかったので、今のまま送る（作者決定）。ほかの段とほかの提供元の送りは変えない。AndroidとmacOS・iPhoneのアプリは、coreを作り直して出すまでこの送りにならない。

**作品のトークン数（2026-10-26 作者）。** Serverで描いた作品は、描いた送信の全部で使ったトークン数を持つ。Androidのアプリ（I-762）とmacOS・iPhoneのアプリ（I-761）で描いた作品も、2026-12-07から同じように持つ。読み方も、coreの`usage_add`で足すstageも、送信ごとの`thinking_sent`も同じだ。それより前にこれらのアプリで描いた作品は、stageごとの記録を持たない。Androidのアプリはその作品に「- / -」と出し、macOS・iPhoneのアプリは前の合計と空の記録のままにする。1回の送信の数は共通coreの`provider_wire`の`usage`が応答から読み、`input_tokens`・`output_tokens`・`cached_input_tokens`を返す（報告が無ければnull）。入力はキャッシュから読んだ分と書いた分を含め、出力は思考・推論を含める。

| 方言 | 入力 | 出力 | キャッシュの入力 |
|---|---|---|---|
| Claude | `input_tokens` + `cache_read_input_tokens` + `cache_creation_input_tokens` | `output_tokens` | `cache_read_input_tokens` |
| OpenAI Responses・ChatGPT でサインイン（流れの終わりの応答） | `input_tokens` | `output_tokens` | `input_tokens_details.cached_tokens` |
| OpenAI互換のChat Completions | `prompt_tokens` | `completion_tokens` | `prompt_tokens_details.cached_tokens` |
| Gemini | `promptTokenCount` | `candidatesTokenCount` + `thoughtsTokenCount` | `cachedContentTokenCount` |

- 数える送信: その作品を描いたrunの送信のすべて。再試行、出力の上限で切れた応答、形の崩れた応答も、数の報告があれば数える。Geminiの送信前の`countTokens`、奥書、Visionの助言、デモの指示文は数えない。
- 足し方: 時間と同じ記録の名（`provider_stage_record`：`stage1`・`sketch`・`catalog`・`title`・`composition`・`laws`・`colors`・`stage2`・`image`・`read_and_draw`）で、stageごとに送信の数・数の報告の無かった送信の数・入力・出力・キャッシュの入力を足す。
- 保存: 合計を作品の`tokens_in`・`tokens_out`に、stageごとの記録を作品の保存済みの文脈の`provider_usage`に置き、作品の読み出しと描画の応答に出す。描画の応答の`tokens_in_stage2`・`tokens_out_stage2`は`stage2`、`tokens_in_stage1`・`tokens_out_stage1`はそれ以外の全部。同じ`Idempotency-Key`で送り直した描画が返す保存済みの作品も、その`provider_usage`から同じ4欄を持ち、stageごとの記録の無い作品では4欄ともnullだ。送信の無かった作品は0、どの送信も数を報告しなかった値はnull、2026-10-26より前の作品はnull（記録なし）。2026-11-27から、stageごとに、答えが出力の上限で切れた送信の数`output_limit_cuts`と、その後にcoreが思考を浅くする印を付けた送信の数`reduced_sends`も数える。無いstageは鍵を持たない。生成情報は、切れたstageをtokensの詳細の選び方に関わらず「出力の上限」の行に出す。2026-12-10から、stageは`actions`も持つ。送ったaction（送信のtag。`read_and_draw`なら`compose_description`・`write_description_ddl`・`review_description_ddl`など）ごとの同じ数で、各actionは`sends`・`unreported_sends`・`input_tokens`・`output_tokens`・`cached_input_tokens`をstageと同じ規則で持ち（そのactionのどの送信も報告しなかった数はnull）、各数の和はstageの数と等しい。切れた送信・浅く送った送信・思考の記録はstageだけに置く。coreの`usage_add`が1回の送信をstageとactionへ同時に足す。それより前の作品は`actions`を持たない。合計と生成情報は`actions`を読まない。
- 送り直し（2026-12-10）: 描画の応答の`elapsed_stage1_ms`（第一段階。coreの和のとおり下描きと色の目録の選びを含む）と`elapsed_stage2_ms`（穴埋め）を、coreの行から写して作品の保存済みの文脈に`elapsed_stage`（`stage1_ms`・`stage2_ms`）として置き、作品の読み出しは`elapsed_stage1_ms`・`elapsed_stage2_ms`として返す。同じ`Idempotency-Key`で送り直した描画は、この2つの同じ値を返す。それを持たずに保存した作品（2026-12-10より前の作品、作品パックから取り込んだ作品、runなしで親から保存した子。子は親の`provider_usage`を継ぐが段の時間は継がない）では2つともnullで、`/api/paint`は欄を出さず、streamの`done`はnullを出す。Webは分からない時間を出さない。送り直しは描かず数えないので、`pipeline_execution_id`と`user_generation_count`は返さない。履歴から読んだ作品も、この2つと、描画の応答のtokenの4欄（`tokens_in_stage1`・`tokens_out_stage1`・`tokens_in_stage2`・`tokens_out_stage2`。送り直しと同じく`provider_usage`から読み、無ければ4欄ともnull）を持ち、Webの結果の記録は開いた作品の数を出し、前に描いた作品の数を残さない。
- 表示: Webの生成情報の「tokens in / out」は合計を出す。アカウントの設定`generation_info_token_detail`（設定の表示の「生成情報のトークン数」、既定は「合計だけ」）が「詳細」なら、送信のあったstageごとに入力・出力と送信の数の行も出す。macOS・iPadのアプリとAndroidのアプリも同じ行を出し、選び方はそれぞれ端末の中の設定にする（2026-12-07）。

**描画の全ての送信（指示書を書く送信と補完）は同じモデルを使う（作者の決定、2026-09-30）。** 要求の`stage1_model`、無ければ`stage2_model`、どちらも無ければアカウントの描画モデルを全ての送信に使う。アカウントの設定を正規化すると、`stage2_provider`と`stage2_model`を`stage1_*`の値へ揃える。Visionは描画とは別のモデル設定を持つ（§8.4、`/api/models`のLLM/Visionカタログ）。APIの`stage1_model` / `stage2_model`の鍵と過去の作品のモデル記録は保持し、新しい描画では両方の鍵に同じ実使用モデルを記録する。

**サーバーの資格情報で呼ぶモデルは、管理者が公開したものに限る（2026-09-26）。** `admins` 以外の利用者の生成、デモ指示、奥書、Vision 推敲の助言は、有効な provider が一覧に持ち、管理者が無効にしていないモデルだけを呼ぶ。それ以外を名指した要求は 403（生成は `model_not_offered`）で断る。提供終了の印が付いたモデルは公開に入れられない（2026-09-28）。Ollama Cloud は一覧と詳細を誰にでも返すため、一覧取得のたびに各モデルを 2 件ずつ順に `/api/show` で確認する：410 は提供終了（日付を `eol_date` とする）。その他の応答（混雑・時間切れ）では確定せず既存の印を保つ（有料プラン限定の札と 1 トークンの呼び出しは 2026-12-05 にやめた）。以前は無効化が一覧から隠すだけで、名指した要求はサーバーの鍵で provider へ届いた。developer mode は判定に使わない —— 表示だけを変える設定であり、組み込みの Stage 既定は developer mode でしか表示されない provider にある。`admins` は公開前に試すため、構成済みの任意のモデルを呼べる。

指示書を書く工程（型を埋める・書く・画像から書くと、その前後の構図の読み・法則・配色）は記述や画像から可視DDLを作り、補完はcompilerが報告したknown holeに対する可視patch候補だけを作る。どれも同じモデルを使うが、各送信の制限された入力・prompt・必要な結果は分けたままとする。Scoreの構造化は共有Rustの決定的なlowererが行い、LLMへ委ねない。

### 12.6 第一段階（指示書を書く）の設計

作品の走りが AI に提示したプラグインの語と選んだ理由、上限で落とした語をその走りの来歴に残し、生成情報に出す。送り直した段は最後の提示を残し、次の走りは親の提示を引き継がない。

型を埋める工程は自由記述を、書き手が観察・編集できる正規化 DDL へ有限に写す。原文の明示要素・数量・色・素材・関係を保ち、隠れた視覚要素や「美しい」解釈を追加しない。語彙、閉じた schema、制限値、出典をプロンプト lock として渡し、出力はその lock の内側だけを使う。これは I-640 で同期した有限 typed normalization 契約であり、特定のモデル名やモデル階級を正本にしない。

**下絵（型を埋める工程のprompt `inku.typed-stage1-work-plan-prompt.v3`。v3 は下絵が記述にある場所を言葉と数で示す形で、§12.6.2 の `place` の欄に書く。実装の識別子は`work_plan`、2026-09-25より前の文書では「作品計画」）**：初回生成のLLMは可視DDLの文字列を書かず、閉じた型の下絵JSONを返す。下絵は単独図形命令の層（層の数は決めず、1層の痕の数は1〜240。2026-10-21 の作者決定までは層は最大8、痕の数は60まで）と地・背景からなり、各値は歳時記asset、parserの有限修飾語形、揺らぎの分類、Scoreの濃淡値から投影したenumである。値はその語の英語をそのまま使い（空白とハイフンは`_`）、欄の名も意味を言う（`place`・`handling`・`motion_spacing`など。現行は歳時記 v5）。名前の付いた質感（刷き・刷毛目・粒・点描・平行線・交差線・メゾチント）の層は、任意の欄`fineness`（`fine_grained`・`coarse_grained`）、`density`（`packed`・`sparse`）、`underlayer`（`underpainted`）を持てる（DDL 24・歳時記 v4、§3.1）。受理行列では閉じた形の行だけがこれらの欄の値を受け、検証は名前の付いた質感の無い層から外す（`requires_texture`）。面の値`brushmarks`（刷毛目、DDL 25）も、受理行列では閉じた形の行だけが受ける。型を埋める工程のsystem promptの決まり4は、きめ・したじの語の意味と、刷きと刷毛目の違い（帯が溶け合った膜と、重なって濃くなる筋。刷毛目は閉じた形だけ）を日英で述べる。形ごとに使える値は、compilerへ一文ずつ問い合わせて生成した受理行列`inku.work-plan-capabilities.v5`が定め、共有Rustの検証が正本になる（providerのdecoding強制には依存しない）。歳時記 v4 では、縦長の形に角度「垂直」を入れない決まりがあった（I-710）。v5 の下絵は角度の欄を持たず（向きは数の`turn`と二点で書く、§12.6.2）、この決まりは無い。範囲外の値はfield単位で未指定、形の無い層はその層だけを除き、描画を止めない。正規化した下絵は要求言語の可視DDLへ決定的に印字され、その文字列だけが既存compilerへ渡る。受理行列と日英の性質試験により印字DDLは全層が診断なしでcompileされるので、初回生成の句が捨てられることはない。応答schemaはobject・array・string enum・有界integerだけを使い、既存の全provider輸送がそのまま運ぶ。保存済み実行の再生のため、`normalized_ddl`を持つ旧応答はそのまま読む。下絵は一時物で、正本は可視DDLとScoreである。作者の直接DDLと編集DDLは従来どおり全文法で解析し、下絵の型の部分集合に制限しない。提示した情景の語は下絵の `plugins`（括弧つきの主の名と、記述が数を書かなければ0とする数。最大4）に、物の語は層の `shape` に入る。情景の語は層の前に括弧つきの名で印字し、正の数があれば助数詞を添える。物の語は形の位置に印字する。提示が無ければ欄も決まりも足さない。コア語彙が主で、Macroは付加機能である。

下絵の痕が、画面がその下に見せる色に紛れるとき（背景が見える地では背景と同じ色だけで描く層、背景を覆う地（木炭地・メゾチント）では、地が背景の上に見せる色とのOKLabの色差が0.08未満の色だけで描く層）、型を埋める工程は候補を保持して読み手へ一度だけ返す（`background_feedback`）。返す要求の背景の選択肢からは、候補の痕の色を除く。覆う地のときは`background_feedback`に地（`ground`）を添え、地の選択肢からも背景を覆う地を除いて、地と背景を選び直してもらう。原記述が明示した痕の色は保つ（DDL engine 61。0.08は、カタログが別の色として並べる9色のうち最も近い2色の色差0.042〜0.121より少し小さい）。

日本語の下絵印字では、修飾語がすでに「な」「い」「の」で終わるときはそのまま図形へつなぎ、それ以外には「の」を付ける。「特大の」へさらに「の」を付けて「特大のの」にしない（I-709）。きめ・したじの語は質感の語の前に置き、その層では日本語はさばきの語を質感の後に置く（「赤のペンの下塗りの細かい点描の薄い円」）。形容詞が二つ続かず（「薄い細かい点描の」）、さばきが下塗りだけを言うと読まれないためである。英語はさばき・したじ・きめの順に質感の前に置く（`faint underpainted fine-grained stipple circle`）。

初回の解釈では、記述全体の役割、対比、反復、疎密、余白、質感を短い視覚的構成へまとめる。短さを、必要な複数の役割を中央の一要素へ縮めることや、各名詞を一図形へ対応させることと混同しない。明示数量を最優先し、数量が明示されていない反復は文脈から数量を選んで可視DDLへ記す。単語と数量帯の対応表、決め打ちの最低数、一律の増量は使わず、数や文の多さ自体を品質目標にしない。

下絵の指示は、層・形の大きさ・画材・色を数で絞らない（2026-10-21 作者決定）。層の数は画の考えと記述に合わせて決め、形の大きさと色は記述と考えに合わせて選び、画材は痕の質に合わせて層ごとに選ぶ。それまでの決まり（足すより引く・多くの作品は二〜三層で足りる、形は大きく・小さな痕を多数に散らすのは記述が群れ・粒・質感を言うときだけ、画材は一作品で一つ・替えても二つまで、色は地を含めて二〜三色、夜・夕暮れは暗い背景・昼は明るい背景、層は1〜8、構図の決まり8の空いた部分を作る文）は外した。作者は、CGの層は画材の層とは違い、層の数に制限を置くべきでないと判断した。

原文から解釈して選んだ配置・画材等は可視DDLに記し、明示指定を保持する。中央または端への一律配置、固定画材、紙地や背景の一律追加は行わない。明示された色は可視性を理由に変更せず、支持体や背景を必要な描画対象の代用にしない。対象語から図形・素材・構図を引く表や対象別の誘導例は持たない。この初回生成方針は日英で共有し、現行の有限語彙・構文・応答schema、camera projection、hole補完、compiler、保存済み作品の意味を変更しない。

初回promptは「明示指定の固定 → 未指定部分を全体から選択 → 受理済み構文へ記述 → 保持と所属の確認」の短い順序で案内する。全属性の補完を義務化せず、未対応の明示指定をLLMが黙って消す誘導にしない。「ランダム」も、固定配置への置換ではなく文脈に沿った観察可能な静止画の状態へ解釈する。例は直接指定された図形の向きと配列方向を区別する構文例とし、題材別の変換例や中心・色・支持体の既定を与えない。

歳時記の道具には、§13.5に基づく短い日英の物理的な痕跡説明を共有assetの`physical_description`として保持する。初回生成だけが、`prompt=true`の既存道具を歳時記順に説明付きで参照する。題材・感情に応じた選別や推奨、固定数量、数値default、新たな同義語は含めない。説明文はDDL語彙・parser alias・Score値ではなく、既存の語彙一覧から分離する。説明の変更もasset bytesの来歴digestへ反映するが、compilerの受理語・描画意味は変えない。

初回用の使い分け案内は、画材と太さ・連続性、個数と大きさ・配置、図形の向きとline-upの配列方向、面と地・背景を区別し、現行typed DDLの適用範囲を示す。語の存在を全headとの組合せ許可と扱わず、独立した対象として明示された点・線・痕を質感指定へ吸収しない。この案内と道具の説明はcameraやhole補完のsystem本文には加えない。

### 12.6.1 写生（場所と光の補足、draw-system03）

作者が選んだときだけ、下絵の前に**写生**を一度だけ置ける。写生は記述を書き換えず、記述が言外に含む**場所の広がり**と**季節・時刻の光**を、物の言葉で1〜3文に補う。型を埋める工程は記述と写生文の両方を受け取り、写生文からは場や奥の層・背景の色を加えるだけで、主題・動き・向き・個数・配置は記述に従う。写生文は記述の代わりに置かれず、記述は作品の出自として保存・表示に残る（§12.16）。

写生は描画ごとの選択である。要求（API・CLI）で省いたときは「なし」で、Webの入力タブは配布物の既定値（`release-defaults.json`）から始まる。出荷時は記述・バッチ（記述）で「あり」、画像・バッチ（画像）で「なし」で、利用者が`描画デフォルト`で変えられる。「あり」を選ぶと写生を通す。作品ごとの「写生なし／ありで描き直す」は、選んだ作品の子として系譜へ保存する（派生種別は`sketch_grain_change`、metadataは`from_sketch_state`・`to_sketch_mode`）。作者が直した写生文、または保存済みの写生文は、写生を呼ばずにそのまま使う。

記述に応じて写生の要否を自動で判断する「自動」は置かない。開発用70件の盲検では写生あり32・なし30とほぼ互角で、手掛かりの量など一般的な基準では写生が効く作品を選べず、未使用の110件（日英）で確かめた判定規則は写生あり43・なし50と画を良くしなかった（2026-09-25、作者判断）。

写生は**確認待ちで止まらない**。描画を始めてから画が出るまでに、作者の承認を挟まない。写生の要求が失敗しても、記述だけで下絵へ進み、描画は完走する（`fallback`）。補うものが無い応答は`not_needed`として記述だけで描く。写生文は描画後に表示・編集でき、編集すれば描き直す。

共有pipelineでは、写生は型を埋める工程の前の任意effect `generate_sketch`（結果`sketch_generated`、prompt `inku.sketch-supplement-prompt.v1`、応答は`sketch`文字列だけ）である。開始入力と記述からの再生成は`sketch`（`off`／`on`／`supplied`）を持てる。snapshotの`sketch`記録（`pending`／`supplemented`／`not_needed`／`fallback`／`supplied`）が写生の結果を示し、保存列`sketch_state`は`supplemented`（写生文あり、`sketch_grain`は空）・`not_needed`・`fallback`・`off`になる。再試行予算は`sketch_retry`（無ければ色カタログ選択の予算）。旧写生層（§12.15）の`fine`／`coarse`の区切りは保存互換の表示だけに残り、新しい写生では使わない。

### 12.6.2 構図（下絵の後の置き場所、draw-system05）

型で描くとき、下絵は記述にある場所を言葉と数で示す。構図は空いた場所を決め、継ぎ目を点や二点で書く。

型を埋める工程のfallback候補はその応答待ちにだけ属する。型を埋める工程が確定したときに候補の文書と下絵をともに外し、続く構図の読み取り待ちへ持ち越さない。

下絵は `place` を必要な層だけに付ける。この欄は `kind`、引用する `words`、数の文字列の配列 `numbers` を持つ。旧 `position`、`angle`、`line_up_direction` は新しい応答で使わない。位置は 0〜1 の半角の小数で頼み、既存の分数も読める。点は横・縦、範囲は左・右・上・下、線や列の二点は始点と終点の横・縦の順。どの隅かを指定しない「隅」は、下絵の依頼文で四隅の一つを選んで範囲の数を書くよう求める。解きは言葉から隅を推定しない。対応する線以外の形の向きは数値の `turn` 一つ。情景には付けない。回転は 0 度以上 360 度未満。線・自由線の向きは二点で示し、角度と重ねない。数だけが不明なら空配列とし、訂正枠が尽きても有効な言葉と他の層を保つ。 寸法は短辺単位の数値を持つ `size`、個数は従来どおり `count` とする。新規の応答で大きさや縦横比を語で指定しない。

- `read_composition`（`inku.composition-reading-prompt.v5`）には数を渡さず、固定層に印を付ける。役割、関係、張り、継ぎ目を読み、場所を重ねて聞かない。一文の命題も返す。v4 から、主を「目が最初に行くもの」とし、主を一つに限る指定と白を墨として数える指定を外した（2026-10-21 作者決定）。応答schemaは各objectの項目の順を`propertyOrdering`で名指し（継ぎ目は、ほかの値を書き終えてから書かせるため最後）、system promptには書き足さない（schemaは輸送の構造化出力だけで渡す）。coreのJSONは鍵の順を保たないので、ServerはGeminiの射影に加え、Gemini以外の送り手（OpenAIのResponsesとChat Completions、Ollama・mlxのresponse_format、Anthropic、ChatGPT でサインイン）でも、入れ子を含め`properties`をその順に書いて送る（2026-10-13）。ほかの鍵と`propertyOrdering`は残し、順を名指さないschemaは届いたとおりに送る（例外：Anthropicで model が `claude-sonnet` で始まる時の色カタログの段だけは、strict の tool が受けないので`propertyOrdering`を除く。2026-12-07 作者決定、I-730）。読みは型を埋める工程と同じmodel・上限で送る。再試行の予算は`composition_retry`（無ければ色カタログ選択の予算）。
- 検査では固定した箱を保つ。言葉だけの位置は解きに含め、空の角度は推測しない。言い換えと同値の数は選択に影響しない。読みを下絵と照らして表せない値を落とし、出来事 `composition_read` には所見の code だけを残す。継ぎ目の欄がないか配列でなければ継ぎ目なしとする。
- 継ぎ目は回答順に調べる。種類が五つのどれでもないか、異なる二層を指定していなければ `joint_layer`、引用が空か記述になければ `joint_unquoted` として落とす。付ける側が固定なら `joint_stated`、形の組が使えなければ `joint_not_writable` とする。つながる場合は線・弧・自由線・点だけを付けられ、相手に雲形を選べない。他の四種ではどちらにも自由線を使えない。相手の重複は `joint_partner_taken`、付ける側の重複は `joint_layer_taken`、輪を閉じるものは `joint_cycle` として落とす。
- 解き: 各層の範囲の組み合わせが3,000,000以下なら総当たりで探し、読みと作者の既定（動的な均衡、左右は同等）に照らした点で比べる。余白の既定は置かない（2026-10-21 作者決定。それまでは多めの余白を既定にした）。読みが記述から余白を読んだとき（強い・中くらい）は、その余白の項が効く。読みが主にした層は、いくつあっても全て主として解く（2026-10-21 作者決定。それまでは主が2つ以上返ると、最も目立つ1つを残してほかを従にした。所見`one_focal`）。最良の点の1.03倍＋0.02以内の答えから、作品の`composition_seed`（無ければ1）と、構図を入れる前の文書のdigestで一つを選ぶ。組み合わせが3,000,000を超える作品は、層ごとに置く（2026-10-21。それまでは構図を入れなかった）。場所が決まった層（記述が言う場所と、選び直しで動かさない層）、場、主、従と添え、散在の順（同じ役は重い順、次に番号の順）に並べ、先頭から組み合わせが200,000以下に収まる層までを総当たりで解き、残りの層を一つずつ、それまでに置いた層だけで採点して最良の範囲に置く。その後、全ての層を同じ順に見直し、ほかの層を固定して点が良くなる範囲があれば替え、替わらなくなるか8周で止める。答えの候補は、最後の置き方と、そこから1層だけ替えて点が最良の1.03倍＋0.02以内に入る置き方で、その後の選び方は総当たりと同じである。最良の置き方を探し切らないが、同じ下絵・読み・seedなら、どのhostでも同じ答えになる。組み合わせの数は64ビットの上限で止める。現在は下絵が選んだ隅の数を他の指定範囲と同じく保つ。読み v4 の応答待ちから再開するときに限り、次の二つの所見を使う。記述が名指す隅（右下の隅など）は、読みが場所の値`top_left_corner`・`top_right_corner`・`bottom_left_corner`・`bottom_right_corner`で返し、引いた言葉が記述にあって位置の言葉を含み、下絵の場所が無いか、「隅」か、その隅がある側の場所（左上の隅なら上・上端・左端）のときは、下絵の場所より優先してその隅の範囲に置く（下絵の語彙では、どの隅かを言えないため。所見`stated_corner_from_reading`、I-712）。下絵の場所がほかの場所（中心など）のときは、読み手が言葉を別の層に結ぶことがあるので、下絵の場所を残す（所見`stated_corner_conflict`）。どの版でも、記述が場所を言わない「埋める」の層は、役割と比率（横長・縦長・全幅）を問わず、画面全体だけを候補にする（2026-10-19 作者の判断）。「埋める」は範囲の縁で痕を切るので、選んだ範囲では形が断ち切られるためである。ただし、載る・横切るの継ぎ目に入る「埋める」の層は、付ける層も相手も、今までどおり範囲から選ぶ。相手の縁は、載る層が立ち、横切る層が越える線になり、画面の大きさの付ける層は紙に収まらないからである。中に・重なる・つながるの継ぎ目に入る「埋める」は画面全体にする。「埋め尽くす」とほかの動作の層は変えない。2個以上の痕を斜め・右上がり・右下がりに並べる層は、compileが範囲の中心を通る45度の線を画面で切った弦の上に並べる（配置方向の段落）ので、解きも範囲の四角でなく弦で測る（2026-10-19 作者の判断）。弦の外接の四角で置き場と広がり（重心・釣り合い・主の置き場・上下・集まり・大きさ）を測り、弦が角から角へ横切る画面の6分の1角の升の並び（横の列の帯と同じ太さ）で痕のある所（空いた升・描いた面積・左右の鏡・重なり、関係の重なる・近い・孤立・逸れると進む先の空き）を測る。画面は正方形として測る。向きを「斜め」とだけ言う層は、compileが印字した文書から向きを選ぶので、構図には向きが分からない。そこで2つの向きでそれぞれ採点し、各項・重心・空いた升はその平均、点は平均した項の和とする。ただし、そのような層が7つ以上ある作品は、向きの組の全て（層の数だけ2を掛けた数）でなく、全ての層が右下がりの組と、1つの層だけが右上がりの組（層の数だけ）の平均とする。あわせて、組み合わせの数と1組を採点する向きの組の数の積が24,000,000（3,000,000の8倍）を超える作品も、層ごとに置く（2026-11-28。上限を超える作品の答えが変わってよいことは作者が決めた。採点の回数が層の数で倍々に増えて、端末のメモリを使い切りうるため。2026-11-26 の保存した作品では、そのような層は多くて3つで、答えは変わらない）。中心が同じ範囲では斜めの列は同じ弦を通るので、候補は中心ごとに、升・横の帯・縦の帯・半分・3分の2・四半分・画面全体の順で最初の範囲だけを残す（場は13、主は13、ほかは21）。継ぎ目に入る斜めの列は、今までどおり範囲の箱で測り、候補も絞らない。
- 印字では自由層に範囲の名と数を添え、下絵の言葉があればそちらを使う。
- 載る・中に・重なる・横切る・つながるは演奏した形から位置を求め、点か二点で書いて再検査する。失敗時は元の配置を保つ。
- DDL engine 60（I-715 段 B2）で、読みが最初に示す動きを向きに変える扱いを導入した。現在は明示の二点を優先し、指定のない自由線の昇る・降る・流れる向きは、選んだ範囲の端を結ぶ二点で示す。旧来の向きの語と角度が異なる場合がある。
- 読みが使えないとき: 読みの要求が予算を使い切ったとき、読めない応答の再試行が尽きたとき、要求を組めないときは、既定の読み（関係なし、作者の既定、下絵の場所はすべて残す）で解く（出来事`composition_fallback`）。置ける範囲が無い、構図を入れた文書が組めないときは、構図を入れずに型を埋める工程が印字したままcommitする（出来事`composition_skipped`。2026-10-21までは組み合わせが上限を超えるとき（理由`combinations`）も）。残りを描く道（`stage1_residual_execution`）と、`normalized_ddl`を持つ保存済み応答の再生には構図を入れない。
- 設定: `PipelineConfig.composition`（`{read}`）。無ければ構図を行わない。`read: false`は読みを送らず、既定の読みで解く。Server と Apple クライアント（macOS / iOS）の既定 manifest は`{read: true}`で、保存した設定で描き直す作品はその設定のままである。Android の新規設定はクラウドモデルで`read: true`、端末のLiteRT Gemma 4 E2Bで`read: false`とする。
- Serverは読みの時間を型を埋める工程と分けて`metrics.composition`に数え（履歴の列は増やさず、合計にだけ入る）、読みの失敗の段を`composition`と記録する。読みのsystem promptと送ったメッセージは、プロンプトのタブに出す（2026-10-13 作者の指示。§12.7.1 のプロンプトタブの段落）。
- 構図は保存済みの作品を変えない。作品は構図を入れた可視DDLとScoreを保存し、構図の読みは保存しない。描き直しは保存したDDLを読み、「別の構図」は保存したDDLの数の範囲を選び直す（§12.6.3）。

### 12.6.3 別の構図（数の範囲の選び直し、draw-system05）

「配置を変える」は可視 DDL と置きの控えを照らし、構図が置いた層だけを動かす。情景の語は層に数えない。記述が指定した場所、法則が置いた層、手で直した場所、継ぎ目の両側は保つ。句のある作品で控えが足りない場合と、動かせる層がない場合だけ、理由を示して描画を止める。別の答えがない場合（`no_other_answer`）と結果の位置が同じ場合（`same_ranges`）は、指示書を保ち、配置の seed を変えて描き直す。旧形式（名のない数の範囲だけの作品を含む）でも、選び直せないときは同様に描き直す。

以下の範囲の選び直しは旧形式に適用する。

「別の構図」（推敲の「配置を変える」）は、保存した可視DDLのうち、数で書いた範囲を選び直す（2026-10-04 作者の判断）。「配置を変える」は、かたちの場所を明示して書き換える指示なので、ユーザーが書いた範囲か構図が書いた範囲かを問わず、数の範囲はすべて動かす（2026-10-05 作者の判断）。2026-10-19からは、記述が場所を言わない「埋める」の候補は画面全体だけなので（§12.6.2の解き）、数の範囲で書いた「埋める」は、どちらの選び方でも画面全体へ動く（載る・横切るの継ぎ目に入るものを除く）。作者は候補ごとに、次の2つから選ぶ。

- 原理に沿う: 指示書から分かることだけで解く。各文を、それを印字した下絵の層（形・比率・動作・数・場所・大きさ・色・おもて・並べる向き）として読み戻し、役割は既定の読みの決まりで層の描き方から推し、関係は付けず、張りは作者の既定とする。構図の読みは使わない。解きの近い答えから、今の範囲と違う答えを、候補の`composition_seed`と作品の識別子で選ぶ（§12.6.2の解きと同じ選び方）。近い答えに今と違う答えが無ければ、点の順で次の答えを使う。組み合わせが3,000,000を超える作品（§12.6.2の解きで層ごとに置く作品）では、次の答えを全ての組み合わせから探さず、今の置き方から1層だけ替えた置き方のうち点が最良のもの（点が同じなら範囲の鍵の順で先のもの）を使う（2026-11-06。それまでは全ての組み合わせを採点し、層の多い作品で終わらなかった）。
- 偶然に委ねる（オートマティスム）: 動かす文ごとに、層の種類が許す範囲から、seed・作品の識別子・文の順のhashで選ぶ。許す範囲は解きの候補と同じ制約（束は小さい範囲、横の列と全幅の線は横いっぱいの範囲、縦の列は縦いっぱいの範囲、「埋める」は画面全体（載る・横切るの継ぎ目に入るものを除く、§12.6.2の解き）、斜め・右上がり・右下がりの列は中心ごとに一つにした範囲（継ぎ目の相手を除く、§12.6.2の解き）、ほかは28種）で、原理の点は使わない。
- 継ぎ目の句（歳時記 v4 までの作品の保存したDDLに残る句の扱い。v5 の構図は継ぎ目を点や二点で書き、この句を書かない。I-711 段C の C6、2026-10-13 作者の判断）: 構図が書く形の継ぎ目の句（載る・中に・重なる・横切る・つながるの5つで、相手が前の形そのもの。端や道の指定が無く、前の文が下絵の層として読める文）で終わる文は、句を外した層として読み、その層を前の層に付ける（§12.6.2の継ぎ目）。付ける層の文は動かさず、範囲の字句と句もそのまま残す（範囲は広がりを決め、位置は継ぎ目が決める）。ほかの層は、構図と同じく付ける層を外して選び直す。原理に沿うでは、相手は付ける層の重さを足し、まとまりが紙に収まる範囲だけを候補にし（無ければ全部）、まとまりの箱で採点する。偶然に委ねるでは、相手はまとまりが紙に収まる範囲から選び（無ければ全部）、seed・作品の識別子・文の順のhashは継ぎ目が無いときと同じにする。構図が書かない継ぎ目（付ける層が記述の言う場所や隅にある、線・弧・自由線・点でない層や雲形へのつながる、自由線の載る・中に・重なる・横切る）は、§12.6.2の継ぎ目の検査で落ちるので、関係の句と同じく選び直さない。継ぎ目の句の無い指示書の答えは前と変わらない。
- 法則の層（2026-10-20 作者の判断）: 法則の段（§12.6.4）は、作品に法則の記録（schema `inku.laws-layers.v1`）を残す。記録は、置き場か並びを決める法則（B1〜B5・B7〜B10・B12・C1〜C6）が書いた層と、数の位置・数の端・数の角度で書いた層の文、主従B6があるときはその基準の層の文、天秤B7があるときはその相手の層の文を（2026-10-21から。それまではどちらも答えの主の層の文）、層ごとに印字した文のまま持つ。大きさ・筆致・色だけを変えた層は記録せず、範囲のまま動く。「配置を変える」は、記録の層のうち文が全て指示書にそのまま残る層を動かさない層として読み（数の部分を外して形・動作・大きさを読み、置き場は数の範囲、または数の点・端と痕の大きさから見積もる箱）、ほかの層を、動かさない層を重さと重なりの相手に入れて選び直す。動かさない層に継ぎ目で付く層も動かさない。動かさない層の文は字を変えない。作者が文を書き換えた層は記録に当たらなくなり、今までどおり読む。記録の無い作品（2026-10-20より前の作品）は今までどおり選び直さない（`unsupported_sentence`）。動かせる層が残らないときは`laws_placed`を返す。Serverは記録と法則の土台（§12.6.4。2026-10-20から）を作品のfork文脈に保存し、直接DDLのforkと「配置を変える」へ引き継ぐ。runを通さずに親から描く子（配色を変える・支持体を変える・てざわりを変える、とそれらの描き直し）は、親の記録と土台を系譜の辺に持ち、fork文脈を持つ作品の描き直しはfork文脈に持つ（2026-10-20。それまでは記録を持たず、子の「配置を変える」は`unsupported_sentence`になった）。「配置を変える」の子は画面が描いたまま保存し、親の記録と土台を系譜の辺に持つので、もう一度配置を変えられる（2026-10-20。それまでは記録を持たず、2回目は`unsupported_sentence`になった）。「色カタログを変える」の子も、親のScoreを別のカタログで描いて画面が描いたまま保存し、指示書は親と同じなので、親の記録と土台を系譜の辺に持つ（2026-10-21。それまでは記録を持たず、子の「配置を変える」と法則の手は`unsupported_sentence`になった）。てざわりが記録の文の道具の語を書き換えたときは、共有coreが記録の文も同じように書き換える。土台は書き換えず、親の確定のdigestのまま持つ。記録と土台はServerが書く。保存の要求が名指す記録と土台は読まない。
- 色の句と薄れ（DDL 23、2026-10-20 作者の判断）: 色だけの列（「AとBを交互にして、」「A・B・Cの順に繰り返して、」「A・B・Cの順に段々に移して、」）と薄れ（「左から右へ薄れさせて、」など、§18）は痕の色と濃さを決め、場所は決めない。その句のある文は句を外した層として読み、範囲の字句だけを選び直す。句は字のまま残す。配色の段が刷った作品も選び直せる。
- 動かさないもの: 記述が言った場所。言葉で書いた位置（位置の語）と、隅の範囲（数が隅と一致する範囲）である。構図が隅に置くのは記述が隅を言ったときだけで、記述が名指した隅と構図が選んだ隅は指示書だけでは見分けられないため、隅は動かさない。言葉と数が食い違う範囲（`右下（横0.9〜1、縦0.1〜0.2）`）も、数で判断する。
- 書き換え: 範囲の字句（日本語は範囲の言葉の頭から閉じ括弧まで、英語は前置詞の後から閉じ括弧まで）だけを、新しい範囲の名前と数で書き換える（`左上（横0〜1/3、縦0〜1/3）`、`the top left (horizontal 0 to 1/3, vertical 0 to 1/3)`）。言葉と数は一緒に書くので、書き換えた範囲は食い違わない。古い作品の印は字句に含まれ、動いた範囲では消え、動かない範囲では読まれない語として残る。ほかの字は変えない。書き換えた文書が診断なしで組めるときだけ使う。
- 選び直せないとき: 動かす数の範囲が無い（構図より前の作品、端末のモデルの作品、場所を言葉だけで書いた指示書）、下絵が書かない文がある（Macroの語に範囲、まとまり、継ぎ目の句でない関係の句、構図が書かない継ぎ目、形・組や画材などの列）、組めないときは、指示書を変えずに今までどおり組み直し、構図が動かないことを理由とともに示す。
- その後は今までどおり、選び直した（選び直せないときは保存した）DDLを、候補の`composition_seed`で組み直す。群の置き場所も選び直される。歳時記 v4 までの作品が持った、かたむきの具体角度と`隅`の語の四候補は、v5 への移行で数へ書き換わるので、新しい作品では選び直す対象にならない。
- 共有coreの関数は`recompose`（応答schema `inku.composition-recompose.v1`）。要求はpipelineの設定、原文、モード（`principled`・`chance`）、seed（10進の文字列）、作品の識別子である。作品の識別子は`sha256:`に原文（可視DDL）のUTF-8のSHA-256の16進を続けた文字列とし、seedは`composition_seed`、無ければ`render_seed`とする（ServerもAndroidも同じ）。答えは、選び直した原文と文ごとの動き（今の範囲と新しい範囲の書き方。今の範囲が28種のどれでもないときはその範囲の鍵を持たない）、または変えない理由（`nothing_to_move`・`laws_placed`・`not_canonical`・`unsupported_sentence`・`unplaced_sentence`・`no_other_answer`・`same_ranges`・`unsolved`・`not_canonical_after`）。要求は任意で作品の法則の記録（`laws_layers`）を持つ。`author_range`（印の無い数値の範囲）は2026-10-05から返さない（hostは互換のため文言を残してよい）。読めない要求は`invalid_request`を返す。LLMは呼ばない。
- 範囲の表: 共有coreの`composition_ranges`（schema `inku.composition-ranges.v1`、Pythonは`pipeline_composition_ranges`）は、28種と隅の4つの鍵・日英の名前・数（左・上・右・下の分数）・隅かどうかを返す。hostはこの表で、範囲が構図の書く形か（名前と数がそろっているか）を見分け、数に合う名前を引く。表を手で写さない。Serverの認証付き`GET /api/composition/ranges`が同じ表を返す。関数が無い旧wheelまたは読めない表では空表を返し、Webは数を畳まずに全文を表示する。
- 指示書の表示（Web・Android、2026-10-05 作者の判断）: 構図の書く形の範囲は、括弧の中の数を畳み、範囲の名前に点線の下線を付けて見せる。重ねるか押すと絵の上に範囲の枠を出し、押すと数が開いて打ち直せる。打ち直すと枠が追従し、数が表の範囲と一致すれば名前もその名前に書き換え、一致しなければユーザーの範囲として畳まずに数を見せる。一致しないとき、範囲の言葉が表の名前（隅を含む、その指示書の言語）か「指定の範囲」なら、言葉を「指定の範囲」（英語は`the chosen place`）に書き換える（2026-10-06 作者の判断。描画は数だけを読むので、表の名前を残すと描く場所と食い違って見える）。ユーザーが自分で書いた語（表の名前でない語）は保ち、読む表示で打つ途中に表の数を通って名前が変わっても、一致しなくなれば開いたときの語に戻す。成り立たない数の間は言葉を変えない。打ち直していない範囲の言葉は変えない。言葉と数が食い違う範囲とユーザーが書いた範囲は畳まない。絵の描き直しは「指示書から描画」で一度行う。保存するDDL、編集画面、コピーは数つきの原文のまま。古い作品の印は、表示では範囲の名前と一緒に畳む。Webの記述タブの指示書の箱は、2026-10-06から指示書エディタと同じ編集欄で畳みと打ち直しを行う（下の「指示書の箱」の項）。
- Webの指示書エディタ（旧「指示書を編集」、2026-10-05 作者の判断）: 編集欄をCodeMirror 6で作り直し、読む表示と同じ範囲の解析とcoreの表で、名前と数が一致する範囲の括弧と古い印を欄の中で畳む。名前を押すかカーソルが入るとふつうの文字として開き、数の打ち直しはダイアログ内の選択作品の小さな絵の枠へ追従する。成り立たない数は最後の有効な枠と書き方の案内を保持し、描画を止める。名前の追従（表に無い数では「指定の範囲」への書き換えを含む、§12.6.3の指示書の表示）は範囲から離れたときだけ行い、入力中・日本語変換中は字を変えたり畳み直したりしない。数が表に無い範囲は開いたまま。色付け・行番号・DDLの言語による歳時記の候補とMacro・語の挿入・未知Macroの案内・描画中の読み取り専用・外部valueの同期・スクロールを同じ編集欄で扱う。コピーと描画には数・印・改行を含む全文を渡し、移動や打ち直しだけで描き直さない。
- Webの指示書の箱（2026-10-06 作者の判断）: 「指示書を編集」のボタン、作品編集メニューの項目、ダイアログの題を「指示書エディタ」（英語 `Instruction editor`）に改める。記述タブの指示書の箱は、読む表示に代えて指示書エディタと同じ編集欄（CodeMirror 6、同じ拡張）を使い、本文の全体を編集できる。挙動はエディタに合わせ、範囲の畳みと開き、範囲から離れたときの名前の追従と「指定の範囲」、色付け、歳時記の候補とMacro、日本語変換、コピー、描画中の読み取り専用を同じにする。行番号はエディタだけに出す。箱で打った本文は、今の範囲の打ち直しと同じDDLの下書きに入り、「指示書から描画」で一度描き直す。打つだけでは描かない。範囲の枠は今どおり作品の絵の上に出す。表示中の作品を編集できないとき（今と同じ条件）は、同じ欄を読み取り専用で見せる。歳時記ドロワーで語を押すと、エディタの語彙と同じく、箱のカーソル位置に語を挿入し、見本も出す。箱にまだカーソルを置いていなければ末尾に挿入する。箱を編集できないときは、今どおり見本だけを出す。
- Webの「編集を破棄」（2026-10-06 作者の判断）: 記述タブの指示書の箱と指示書エディタに「編集を破棄」（英語 `Discard edits`）のボタンを置く。戻り先は対象の作品を描いたときの指示書（保存されたDDL）とする。箱では表示中の作品、エディタでは開いた対象の作品（記述タブから開いたときも、箱の下書きではなく表示中の作品）である。本文が戻り先と違うときだけ押せ、同じとき、読み取り専用のとき、描画中は押せない。「指示書を新規作成」には出さない。押すと画面内の確認ダイアログで「この作品を描いたときの指示書に戻します。編集した内容は失われます。」と示し、「破棄する」で戻し、「キャンセル」で何もしない。戻した本文は箱では今の下書きに入り、範囲の枠も戻った本文に従う。エディタではダイアログの本文だけを戻し、箱の下書きは変えない。戻すだけでは描かない。戻した後も、その編集欄で ⌘Z（Ctrl+Z）で戻す前の本文に取り消せる。
- Serverでは`/api/compose`の任意の`recompose_mode`で呼び、直接DDLの実行と同じprepared設定・contextを一度だけ作る。要求が保存済み作品の`work_id`（履歴ID）を持つときはその作品からforkする。共有pipelineで描いた作品はそのvariationを親とし、保存時のconfig・host options（`render_seed`・`composition_seed`・カタログ）・Macro catalog・資源上限を継ぐ。それより前の作品は履歴行を親とし、そのmetadataのseedと上限を継ぐ。要求が明示した値（新しい`composition_seed`など）はそれに優先する。`work_id`が無いとき（CLI、未保存の結果）は今日の設定で親の無い実行を始める。応答の`recomposition`はモード・動きまたは変えない理由を持つ。モード省略、関数の無い互換wheel、core error・不正な応答は原文の従来の組み直しへ進む。
- Webの「配置を変える」の下に「原理に沿う／偶然に委ねる」（英語`By principle` / `By chance`）を置き、既定は「原理に沿う」とする。候補は層番号を1から表示し、動きと変えない理由を示す。選んだ候補の`layout_change`辺に`composition_seed`と`recompose_mode`を残す。保存済みの作品の候補は`work_id`を送る。指示書があれば記述の無い作品も扱える。

- 物の置き場（2026-11-13、命題を取っ手にする step 3）: 表示中の作品の指示書に、どこかの置き場へ動かせるまとまりがあれば（`GET /api/history/{item_id}/composition-boxes` の各まとまりの `places` に `ok` か `clamped` がある）、「配置を変える」は「原理に沿う／偶然に委ねる」の代わりに物の置き場の画面を開く。物（番号・役・何か・今の置き場の名）を選び、9 つの置き場（黄金分割の 4 つの交点・三分割の 4 本の線・中心）の 1 つを押すと、その置き場で描いた 1 案が候補に足される（押すたびに増える。送信なし）。押せない置き場は、載せると理由を示し、今の置き場は印つきで押せない。共有 core の `chunk_moves` の action `place` は、まとまりの文の数だけを同じ動きで書き換え、大きさは変えない（画面より大きいまとまりは縮めずに `too_large` で断る。AI 自動推敲の手番の `place` は縮めていた）。画面からはみ出さないように置き場の手前で止めた時は `clamped`。断る理由は `no_chunk`・`scene_word`・`no_numeric_place`・`too_large`・`leaves_canvas`・`unchanged`、Server は紙にはめ込んだ作品を `fitted` で断る。動かした文を描き手が描かない時（親に同じ文の所見が無い時）は `undrawable` で断る（`place` の答えの時だけ照らし、`boxes` の置き場ごとの可否では照らさない。測りで、画面の端で止めた弧が警告なしに描かれなかった）。`POST /api/history/{item_id}/chunk-place`（`chunk`・`at`）は題つきの子の指示書と動き（`title`・`thing`・`at`・`at_from`（もとの中心が 0.02 以内にある置き場の名か null）・`from`・`to`・`clamped`）を返し、描画も保存もしない。Web はその指示書を作品の `direct_ddl` の fork（親の種・色カタログ・紙、`count_generation: false`）で描き、選んだ候補を `POST /api/pipeline/executions/{execution_id}/save`（`derivation_kind: layout_change`、metadata `place: {title, thing, at_from, at}`）で保存する。この子は指示書から描いたので記述固定になる。親が記述固定でも保存できる。一度の推敲で動かす物は 1 つ。系譜の詳細は「〈物〉: 〈もとの置き場〉 → 〈置き場〉」。左の欄の節「構図と法則」にも「配置を変える」のボタンを置く。画面の「変わらないもの」は「ほかの物の画（1 字も変わりません）・この物の形と大きさ」、自由線を描く作品（`composition-boxes` の `free_lines`、core が文の形 `free_line` で見分ける）では「ほかの物の画（自由線は引き直されることがあります）・…」とする（測りで、物を動かした子 60 のうち 59 はほかの物の画が親と同じで、1 つは変えていない自由線が引き直された。作者の選択、2026-11-13）。

### 12.6.4 法則の段（構図の後の法則、段B）

法則で置き直すときは構図が付けた名だけを外し、下絵の言葉を残す。継ぎ目の相手が動けば、追加の送信をせず付け直す。

物の語は四角と同じく置き場・大きさ・数・並べ方・傾きを変えられるが、語の形は替えられない。色の引数が無い物の語の色は固定する。情景の語には法則を当てない。

法則の段を行う実行では、構図（§12.6.2）が層を置いた後、commitの前に**法則の段**を一度だけ置く。読み手は、絵画・意匠・音楽の法則から作品に使う法則と、法則ごとの値を選ぶ。座標と大きさは返さない。coreは構図を入れた文書の楽譜の写しに法則を当て、法則が変えた層だけを数の形（§18）で書き直す。ほかの層は、構図が印字したbytesのまま残す。法則は数で書き、構図の後に置き、全ての法則がそろうまで切っておく（2026-10-19 作者の判断）。法則は19（13の法則と6つのカード）。共有 `pipeline_manifest` により、構図あり（`composition_read: true`）の実行（Server・macOS・Android のクラウドモデル。Android 端末内ローカルモデルを除く）では既定でこの段を行う（19がそろった段B-5、2026-10-20）。

- 法則: 置き場の法則はB1 黄金分割（辺を0.382 : 0.618で分ける線と、その4つの交点）・B2 白銀分割（1 : √2、0.414と0.586）・B3 三分割（1/3と2/3）・B4 調和の比（2:3は0.4と0.6、3:4は0.429と0.571）・B5 骨組み（2本の対角線と、中心の縦と横の線）・B7 天秤の均衡・B8 対称の均衡、大きさの法則はB6 主従、並びの法則はB9 等間隔の反復・B10 漸進・B12 拍の群で、ほかにB15 空気遠近と、手を決めるB21 統一と変化がある。カードはC1 疎密・C2 文様・C3 ポリリズム・C4 動機と変奏・C5 序破急・C6 真行草で、層の置き場と並びを作り直す。一つの層が取るのは、置き場の法則と並びの法則のそれぞれ一つまでで、カードを当てた層には、ほかの置き場・並びの法則とほかのカードを重ねない。大きさを変える法則（B6・B10・B12・B15・C4）は掛け合わせる。主の法則は一つで、B21は主にしない。法則の数は決めない（2026-10-21 作者決定。それまでは主を含めて2〜3）。主の層は選ばない（2026-10-21 作者決定。それまでは答えが主の層を一つ選んだ）。B6は大きさの基準の層（`main`）を、B7は釣り合わせる相手の層（`against`）を値で選ぶ。
- 読み: 共有pipelineのeffect `choose_laws`（結果`laws_chosen`、prompt `inku.laws-prompt.v2`）。system promptは、決まりと、作品によらない全て（楽譜の層の表と色の表の見方、法則の一覧（法則ごとの法則・選ぶもの・値の例。2026-12-09 から典拠の行を送らない。値の例は、B1 と同じ targets の枠を取る法則（B2・B3・B5・B8・B9・B10・B12・B21）では外し、「層ごとに」選ぶ値を targets に層ごとの組で並べる事を 1 行で言う）、別の記述での答え全体の例、この答えの決まり（主の法則を一つと、それを支える法則。数は決めない））を持ち、1作品の痕と指示の上限（下の「当てられない答え」の上限。既定の設定では痕400・指示64）を数で告げる。messageは作品ごとのもの（記述、構図を入れた文書の楽譜の層の表（層の番号・形・道具・数・色・塗り・並べ方・痕の占める矩形・痕1つの幅と高さを1層1行で）、地の色、runの色の観測から求めた9つの色の明るさ・彩度・色相の表（観測が無いrunでは出さない）、この作品で法則ごとに当てられる層（当てる層の無い法則と、推敲で使わない法則はその旨）とC4の回数の範囲）だけを送る。v2（2026-10-25）で、作品によらない部分をmessageからsystemへ移し、層と色の表を1行1つのJSONから表に替えた（同じsystem promptと応答schemaを送り手のcacheが保てるように）。答えは主の法則・記述そのものが数を書いた層だけ（層の番号と、数を書いた記述の部分をそのまま短く引いた語の組。そのような層が無ければ空の配列）・法則ごとの値・主の法則を選んだ理由で、値は決まった選択肢だけを使う（座標や数は書かない）。差し込みの形（プラグイン）と、ほかの形の中に塗り込める形は、置き場・大きさ・並びの法則を取らない。B5は線の層か2個以上の層、B6は閉じた形か弧の層、B9・B10・B12は2個以上の層、C5は6個以上の層、C6は3個以上の列か格子で点でない層（点は揺らげない）だけが取る。C4の回数の選択肢は3から、9と動かせる層の数の大きいほうまで。送る応答schemaは作品によらず一つで、全ての法則を並べ、層は整数とし、各objectの項目の順を`propertyOrdering`で名指す（2026-10-25。それまでは作品ごとに絞って送った）。coreは答えを、作品ごとに絞ったschema（選択肢を作品の層の番号と、法則ごとに当てられる層に絞り、当てる層の無い法則を入れない）に照らす。手のほかに当てられる法則が無い作品では要求を組まない。共有coreの`provider_wire`は、型を埋める工程・構図の読みと同じ温度の扱いで送り（温度を送る提供元には0.3）、Anthropicへはsystem promptを送り手のcacheに保たせる印（`cache_control`、5分）を付ける（2026-10-25）。再試行の予算は`laws_retry`（無ければ色カタログ選択の予算）。
- 検査: 答えを応答schemaと法則の決まりに照らす。一覧に無い法則、当てる層の無い法則、空の`laws`、`laws`に無い主の法則、B21の主、同じ層を二度名指す法則、楽譜に無い層、一つの層への置き場の法則二つや並びの法則二つ、基準の層を従・添えに入れたB6と従も添えも無いB6、相手と同じ層を釣り合わせるB7、カードを当てた層へのほかの置き場・並びの法則やカード（`rebuild_shared`）、C6の層へのB21（`hand_on_c6`）、記述そのものが数を書いた層を数の変わる文様（C2）や声部（C3）にするもの（`counted_layer`）、C1で記述が数を書いた層の数を変えるものと今の数の6倍を超えるもの（`count_kept`・`count_six_times`）、記述が数を書いた層の語が記述に無いもの（前後の空白を除き空白の並びを1つにそろえ、前後の引用符を外しても記述に無い語。`counts_unquoted`）と同じ層を二度名指すもの（`counts_twice`）は拒む。語が空の項目は、記述が数を書いていない層として読む（拒まず、数を保つ層にも入れない）。数を保つ層は、その答えが語を添えて名指した層と、同じ実行で前に拒んだ答えが記述の語を引いて名指した層を合わせたもので、C1〜C4の数の決まりはどれもこれを読む。その層に当てられない法則は、応答schemaに照らす前に、外すか層を変える道を添えて拒む: 閉じた形か弧の動かせる層でない基準を選ぶB6（`subordination_main`）、基準の層のほかに従・添えにできる層（閉じた形か弧）が無いB6（`subordination_none`）、従・添えに基準の層のほかの閉じた形か弧の層でない層を名指すB6（`subordination_layers`。使える層を名指す）、記述が数を1か2と書いた層へのC4（回数は3以上なので。`repeats_cannot_keep`）。拒んだ答えは、その答えの字と拒んだ理由（codeと日英の文）を元の要求の後に添えて、同じ予算の中で新しいactionとして送り直す（添えるのは直前の答えと直前の理由。3回目の要求からは、それより前に拒んだ答えの理由も、同じ字は一つにし、直前の理由と同じものは除いて並べる。長すぎる答え（`too_long`）は字を添えない）。JSONとして読めない答えや形の合わない答え（整数が選択肢の範囲の外の`out_of_range`を含む）はschema違反、決まりに合わない答えは意味の違反として数える。
- 当て: 試作の計算を関数ごとにその順で写し、比例（B1〜B4）、骨組み、対称、天秤、大きさ（B6と天秤の大きさ）、反復、漸進、拍の群、間隔への合わせ、カード（C1〜C6の順）、空気遠近、手の順に当てる。位置は画面の割合で、痕の大きさと比べる長さは画面の短い辺の単位で測る（試作は正方形の画面だけで測った。正方形の画面では試作と同じ値になる）。
  - 置き場: 比例の法則（B1〜B4）の線に置く1本の線と2個以上の層は、その線に沿わせる。`span` は、紙の端から端まで届く1本の線には `edge`（0から1）、両端に0.118の余白を残す時は `full`、今の長さを使う時は `current`（余白の内側に収まる長さまで）を選ぶ。線でない物や複数の物への `edge` は `full` と同じに扱う。線に置く1個の閉じた形は、中心をその線の上へ移す。交点に置く層は、中心をそこへ寄せる。骨組みの線も端から0.118の余白を残す。対称は層の中心を軸に置き、2個の層を軸の両側（0.382と0.618）の対に開く。天秤は層を相手の層の反対側の、中心から相手の2.618倍の所に置く。相手が中心から0.05未満の所にあれば、天秤は当てられない。動かした中心は、画面の縁から0.06の内側に止める（格子は、範囲が画面に収まる所に止める）。
  - 大きさ: 主従は、従の痕を基準の層の痕の0.618、添えを0.382にする（基準は今の大きさ）。天秤は、釣り合わせる層と相手が閉じた形か弧なら、その層を、主従が大きさを決めた後の相手の0.382にする（主従が名指した層は主従の比、主従の基準の層は今の大きさのまま）。
  - 並び: 反復の列は、置き場の法則が置いた線（無ければ今の長い向き）に等しい間隔で並べる。格子は、今の広がりの各辺を長い辺（0.3より短ければ0.3）の0.382以上に広げて画面の縁0.06の内側に収めた範囲を、coreが敷き詰める列×行で埋める（印字する敷き詰めと同じ格子になる）。漸進は痕を一つずつに開き、大きさか間隔を、選んだ向きへ隣どうし同じ比で変える（端から端までの比は0.618か0.382。間隔の漸進は3個以上）。拍の群は痕を2〜4個ずつの群に開き、群の間を間隔の2倍にする（強拍なら、群の2つ目から後を0.618にする）。開いた列は、画面の縁0.06の内側の部分に縮める。
  - 間隔への合わせ: 並びの法則で並べた層は痕どうしを重ねず、痕の幅を間隔の0.8倍に収める。まず列・格子・開いた列を内側の枠（0.118〜0.882）へ伸ばし、足りなければ縮める。0.25倍より縮めないと収まらない層は、縮めずに元の大きさにする（密な層。2026-10-19 作者の判断）。置き場の法則で列にした層は元の重なりまで許し、縮めても0.25倍までとする。線は長さを変えない。
  - カード（段B-4b）: カードは層を作り直す。C1 疎密は1〜2層を、選んだ場所（黄金分割か三分割の交点か中心。2つ目の層は0.02ずらす）の、選んだ広さ（短い辺の比）の正方形に散らし、数を今の1〜6倍にする（記述が数を書いた層は今の数のまま。痕が上限を超える分は一つの比で減らす）。C2 文様は層を、上・中・下の帯（縦0〜0.382・0.309〜0.691・0.618〜1）か画面全体か、今の広がりを単位の1.5倍広げた範囲に、単位の格子で描き直す。青海波は3重の半円（区画の0.5・0.33・0.165の半径、塗らない）、七宝は円（塗らない）、市松は四角と鱗は三角（塗り、2色を交互に。列が偶数なら1行ずつの敷き詰めで書き、偶数番目の行は色の順を逆にする）、亀甲は六角形（塗らない）。列と行は試作と同じ数え方で決め、区画は画面の整数比の百万分の一の格子の上の正確な正方形にし（coreは印字した範囲を同じ列×行で敷き詰める）、範囲の真ん中に置く。青海波は半区画ずらした2つの格子を、行を半行下げて1行減らし範囲の内に収める。亀甲は1行ずつの敷き詰めで書き（列の痕には筆の群れの揺らぎが当たるが、敷き詰めには当たらない）、区画が範囲の内に収まる行数（試作の行数まで）を範囲の真ん中に置き、奇数の行は半区画ずらして1つ少なくする。痕が上限を超えるか、一つの格子が240（一つの指示の痕の上限）を超えるときは、単位を1.15倍ずつ広げる。市松と鱗は、作品に選ばれた絵の具で、どちらかの色が地から明るさ（CIELABのL*を100で割った値）で0.15以上、または色差（CIE76）で30以上離れていれば描く。どちらも満たさない色ばかりの盤は拒む（`invisible_color`）。1色で頼んだ市松と鱗は、2色目を地の色にする。青海波・七宝・亀甲は描く1色目と地の明るさの差が0.15未満なら拒む。C3 ポリリズムは2つの声部を、基×比の数で、軸（横・縦・斜め）の帯の両側0.05に等しい間隔で並べ（縮め方は下のC5と共通で、声部ごとに決める）、1つの層なら同じ物を2つの声部に分ける。それぞれの声部はその層の位置に描き、痕が上限を超えれば拒む。C4 動機と変奏は層を、回数だけ道筋（横の列・斜め・黄金の渦）に一つずつ置き、変奏（φ^0.5倍の拡大と縮小、30度の回転、180度の鏡映、ずらした重ね）を順に当てる（向きは前の痕に足していく）。隣どうしが元の並びより重なれば、まず道筋を伸ばし、足りない分を縮める（下限0.25）。回数は、記述が数を書いた層では今の数、ほかは今の数から、今の数と9の大きいほうまでで、外れれば拒む。C5 序破急は6個以上の層を序・破・急の三段に分ける（数は長さ×密度の比、急の密度は序の2〜4倍）。破は25度回すか、1.45倍にするか、色を替える。点と円で回転を選んだときは、破を1.45倍にする。列は元の両端の痕の中心を結ぶ線を保ち、各段の升の中心を、最初と最後の痕が両端に来るように写す。向きで序の端を決め、同じ位置なら書いた順を保つ。端の指定がない列は中心を通って指定の向きに紙を横切る。紙の外の端は縁までにする。散らしと格子は範囲を紙の内側に切ってから三つの帯に分ける。1個の段は升か帯の中心に置く。一点の束はその点を中心に、個数×1.6×痕の最長寸法（軸の長さの0.764倍まで）の列を紙に収まるよう移して作る。道に沿う列は断る。C3とC5は、列の向きに中心を横切る幅（破で回す前。円・楕円・点は楕円、弧は弦長と矢高、ほかは幅と高さの四角）を間隔で割る。元の比をO、置き直した比をW（C5は破の拡大も含め三段の最大）とし、Wがmax(1, O)を超えたらmax(0.8, O)÷W倍に縮める（下限0.25倍）。散らしと格子は元と帯の密度から比を求める。線と一点の束は縮めない。C6 真行草は3〜54個の列か格子を一つずつに開き、長い向きの三つの帯か並びの順で、真（揺らぎ無し）・行（小さくゆるやかに波打つ、8度）・草（小さく・中ほど・大きく揺れる、14・24・36度）に描き分ける（回す向きと量は順で決まる）。55個以上の層は拒む（`c6_unopenable`）。カードが置く痕は、画面の縁へ寄せない。
  - 空気遠近と手: 空気遠近は遠くの層を0.786倍にし、色を、runの色の観測の明るさで、地との差が0.2以上のうち最も差の小さい寒色か灰（青・緑・紫・灰）に替える（観測が無ければ色を変えない）。手は、`still`で揺らぎを無くし、`fine`で揺らぎの幅を小さく・間を遅くし、`keep`で変えない。
  - 当てられない答え: 色を変えた層が地と明るさで0.15未満しか違わないとき（市松・鱗は上の盤の条件で判定。`invisible_color`）、楽譜の指示か痕が上限を超えるとき（`too_many_instructions`・`too_many_marks`。上限はrunのhostの資源の方針と予算の小さいほうの命令の数（設定`max_instructions`）と痕の数（`max_expanded_primitives`）で、読んで描くの依頼の`limits`と同じ。既定の設定では指示64・痕400。2026-12-08までは定数の60・380。読んで描くの道でカードを当てるときも同じ）、層が法則を取れないとき（相手が中心にある天秤、群が二つできない拍の群、3個に満たない間隔の漸進、列の向きに沿わない漸進の向きなど）は、検査と同じく理由を添えて送り直す。当て方の所見（列を伸ばした、縮めた、密な層を元の大きさにした、格子の最後の行が欠けた、疎密の数を減らした、文様の単位を広げた、動機の道筋を伸ばしたなど）は出来事に残す。
- 印字: 法則が変えた層だけを、数の形で印字し直す。1か所に置いた形と束は数値の位置、2個以上の列と回っていない対は数値の端（対は2個の列）、1本の線と自由線は画面が見せる部分の両端の数値の端、格子は数値の範囲を敷き詰める文、散らしは数値の範囲で書く。B8で回っている対は、2つの文（それぞれ数値の位置と数値の角度。線は両端）にし、2つ目の向きを鏡に返す。大きさが変わった層は、形が読む数の寸法（半径・幅と高さ・一辺・弦長と矢高・長さ）を書き、大きさの語と比率の語を外す。数は小数点以下6桁まで。弧の矢高は、書いた弦長の半分を越えないように書く（半円の矢高を弦長と別々に丸めると半分を越えるときは、書いた弦長の半分を小数点以下6桁で切り捨てて書く）。英語の文が数値の位置・端・範囲の整数で終わるときは、その整数を小数点以下1桁で書く（`vertical 1.0.`。端末の古いcoreのため。DDL engine 71より前の数値の範囲の読みは、整数のすぐ後の点を小数点と読んでいた）。漸進と拍の群で開いた層は、痕1つにつき1文（1個を置く文）にする。カードが作り直した層は指示ごとに1文にし、数・形（C2の形。六角形は「六角形」の名詞）・数の寸法（大きさか形が変わったとき）・色（2色を交互にするときは「AとBを交互にして、」）・C2の面（塗らない文様は空、塗る文様は層の塗りの面か塗り。空か塗りにした面からは、きめ・したじの語を外し、質感の面を残すときは語も残す）・楽譜の揺らぎから書く手（小さく・大きく、ゆるやかに・小刻みに、揺れる・波打つ。中ほどは書かない）を書く。カードが痕の向きを変えた層は、両端で書く線のほかの全ての文で向きの語を外し、数値の角度（§18、0は書かない）を書く。弧に数値の角度を書くときは、弦長と矢高を書いて旧上弦・下弦の語を外す。手を変えた層は揺らぎの語を外すか小さく遅くし、色を変えた層は色の語を書き換える。対と開いた層、関係の外れた層には、継ぎ目の句を書かない。
- 確かめ: 印字した文書を、runのcommitと同じcompileで組む。数字の点も関係を解いた後の形も、はみ出した分は画面の外で切る。はみ出しだけでは聞き直さない。canonicalに読めない文書、楽譜にならない文書、診断と省きが構図の文書より増える文書は使わない。確かめを通った文書は、型を埋める工程の理由のままcommitする。
- 使えないとき: 要求を組めないとき（記述が無い、楽譜が一文に一つの層として読めない、手のほかに当てられる法則が無い）、予算を使い切ったとき、拒んだ答えの送り直しが尽きたとき、印字した文書が確かめを通らないときは、法則なしで構図の文書をcommitする（出来事`laws_fallback`。`failure`は`prompt`・`context`・`compile`か送りの失敗の種類で、送り直しが尽きたときは拒んだcodeを`detail`に持つ）。
- 設定: `PipelineConfig.laws`（`LawsConfig`。今は欄が無く`{}`）。無ければ法則の段を行わない。構図を入れた文書が組めた実行だけで動き、構図を行わない実行や、構図を入れずにcommitする実行（`composition_skipped`）では動かない。構図の読みを送らない実行（`read: false`）では、既定の読みで置いた層に法則を当てる。Serverの既定の設定は`laws: {}`と`laws_retry`（既定は1回300秒・合計540秒、§12.8）を持つ。Serverは法則の段を型を埋める工程のmodelと上限で送り、時間と観測を`laws`として記録する（`elapsed_total_ms`に入り、`elapsed_stage1_ms`には入らない）。
- 出来事`laws_chosen`は、選んだ法則（一覧の順）・主の法則・主の層（2026-10-21からは空の`null`。名前で読むhostのために欄を残す）・当ての所見（code・層・値）・読み手の理由（2026-10-20から）を持つ。
- 法則の段は保存済みの作品を変えない。作品は、法則が印字した可視DDLとScoreを保存し、法則が置いた層の記録（§12.6.3の法則の層）と、法則の土台（下）を残す。
- 法則の土台（`laws_basis`、schema `inku.laws-basis.v1`、2026-10-20）: 法則を当てて確定した実行は、snapshotに、法則を当てる前の構図の文書（`composed`）、その実行が確定した文書のdigest（`committed_digest`。可視DDLのsourceのUTF-8のsha256の16進で、配色の段があればその後の文書）、主の層（2026-10-21からの作品は空の`null`。それより前に保存した作品は答えの番号のまま読む）・主の法則・答えの法則ごとの値（`laws`）・理由（`reason`）を残す。法則の段が落ちた実行は残さない。hostは作品と一緒に法則の層の記録と並べて保存し、保存した作品から描く実行に渡す。指示書から描く実行（`direct_ddl`）は、受け取った土台をそのままsnapshotに返す。
- 保存済みの作品から法則の段をやり直す始め方`saved_laws`（推敲の向き`direction`を持つ。2026-10-20 作者の選択）は、AI自動推敲の法則の手のためにあった。2026-11-13 にAI自動推敲を削除したので、どのhostもこの始め方で実行を始めない。
- 「配置を変える」（§12.6.3）は、記録の層を動かさず、ほかの層を選び直す（2026-10-20 作者の判断。それまでは、数値の位置・数値の端・数値の角度で書いた文のある作品を選び直さなかった）。

### 12.6.5 配色の段（法則の後の配色）

物の語は定義に色の引数がある場合だけ塗り替えられる。見えない箱の仮の黒は層の描いた色として数えない。情景の語の色は替えない。

配色の段を行う実行では、法則の段（§12.6.4）の後、commitの前に**配色の段**を一度だけ置く。法則が戻ったときや、法則の段の無い実行でも行う。法則の段と同じく、構図を入れた文書が組めた実行だけで動く。読み手は、作品に使う配色の法則（数は決めない。2026-10-21 作者決定。それまでは主を含めて1〜2）と、法則ごとの値を選ぶ。明るさ・座標・大きさは返さない。coreは法則の段が残した文書の楽譜の写しに法則を当て、配色が変えた層だけを印字し直す。記述が地の色を言っていない作品では、答えが地も選べる（2026-10-21 作者決定。それまでは地を替えなかった）。配色の段は、共有 `pipeline_manifest` により構図あり（`composition_read: true`）の実行（Server・macOS・Android のクラウドモデル。Android 端末内ローカルモデルを除く）の既定である（2026-10-20 作者。それまではdeveloper modeの要求が求めたとき（`developer_colors_stage`、§12.7.1）だけ行った）。保存した作品から描く実行は、その作品が保存した設定のとおりに行うので、既定にする前に保存した作品の子は行わない。

- 法則（18）: 法則の段から移した色の法則のB11 交互・B13 一方向の階調・B14 中心からの階調・B16 色の推移・B17 主調・従調・アクセント・B18 量の対比・B19 明暗の対比・B20 寒暖の対比とカードのC7 襲の色目・C8 色の和音・C9 強い色の面積、新しく足したD1 色相の対比・D2 彩度の対比・D3 補色と同時対比・D4 濃淡の調和・D5 類似色の調和・D6 視覚の混色・D7 明暗の塊（ダウの濃淡）。主の法則は一つで、それを支える法則の数は決めない（2026-10-21 作者決定。それまでは一つまで）。一つの層に働く法則は、当てる層を値で選ぶ: C9・D1・D2・D5は`layer`、B19は`layers`（一つ以上）、B20は地が無彩の時の基準の`layer`（2026-10-21 作者決定。それまでは法則の段が決めた主の層に当てた）。
- 描いた見え方: coreは描き手で楽譜の編集用SVGを描き（runの画面と、hostが作品を描く描きの種で）、層ごとの痕の覆い・幅・不透明度を読んで、描いた時の層の見え方を見積もる。層の痕が画面に占める割合、描いた時の地との明るさの差と彩度、接する層である。9つの色それぞれで楽譜を描き直して、各層をその色で描いた時の見え方も知る。画素の画にはしない（作者の判断「見積もりで」）。質感のある面、水彩・ペインティングナイフ・エッチングの塗り（点を含む）は、面に散らした点で、切り抜きの内側にある要素を描く順に重ねる。グループの不透明度は中の要素を重ねてから一度だけ掛ける。粒とメゾチントでは、描き手が使うノイズの覆う割合・広がり・切り方から濃さを見積もる。地との色差（ΔE76）が12以上の所を絵具が載った所とし、その明るさの中央値に当たる色を層の色とする。塗りに残る絵具の量は粒のフィルターから見積もる。チョークでは混ぜの底上げ、同じ紙の目に重ねる二度の塗りと下の薄い膜を含める。鉛筆では薄い塗りも粒の分布から読み、粒を膨らませる処理の分は足さない。手描きの輪郭には塗りの粒を掛けず、輪郭の半分が塗りに重なり、半分が外に出るとみなす。輪郭が画素を覆う割合は塗りと同じとする。
- 読み: 共有pipelineのeffect `choose_colors`（結果`colors_chosen`、prompt `inku.colors-prompt.v3`）。作品の言語で送る。system promptは、決まりと、作品によらない全て（楽譜の層の表と色の表の見方、色相環の関係、18の法則、別の記述での答え全体の例、この答えの決まり（主の配色の法則を一つと、それを支える法則。数は決めない））を持つ。messageは作品ごとのもの（記述、記述の色、痕が画面に占める割合、層ごとの表（番号・形・道具・数・色・塗り・並べ方・痕の占める矩形・痕1つの大きさ・濃さ・面積・今の色で描いた時の差と彩度・描くと見えない色（下記の `unseen`）・記述の色か法則の段が決めた色かを1層1行で。2026-12-08から接する層の欄は無い。色を替えられない層（記述が色を言った層・情景の語・色の欄の無い物の語）は、見出しと欄の名の行を持つ別の表にし、番号・形・色・面積・差・彩度・理由（`stated`か`plugin`）だけを示す）、地、作品の色の表（名ごとに、色カタログの絵具の名・見え方・イッテンの12色相環の色相と位置（度）・明るさ・彩度・地との差・同じ絵具を描く名）、この作品で当てられる法則と選べる値（当てられない法則と、画ですでに成り立つ法則（主にできない）はその旨。B19・D2・B20は、どれかの層で成り立つかで見る。2026-10-21。それまでは主の層で見た）、地を選べるか、層の色を書ける層）だけを送る。v2（2026-10-25）で、作品によらない部分をmessageからsystemへ移し、層と色の表を1行1つのJSONから表に替えた（同じsystem promptと応答schemaを送り手のcacheが保てるように）。2026-10-21から主の層は送らない（それまでは法則の段が決めた主の層、法則が無ければ計画の最初の層を送った）。答えは主の法則・法則ごとの値・地（記述が地の色を言っていない作品だけ。2026-10-21から）・層の色（B17〜B20の時）・理由。選べる値は、法則ごとに当てられる層と、D1・D5は道具がどれかの層で実現できる色相とそれを置ける層、D7は実現できる段、D2は道具がD2だけで実現できる層ごとの鮮やかな色（記述が色を言った層は、その色だけ。2026-10-25から、ほかの層を無彩にすると見えない・遠近の順が崩れる・成り立たない組は示さない。試作の記録で、拒んだ配色の答えの半ばがそのようなD2だった）。色を名指す法則（C8、B20の強調の層、D4、C7、層の色）は、見える色が一つ以上ある層だけを示す。B20の強調には、名指せる色のうち描いて有彩に見える色が必要になる。B19は全ての層を地から見えるように保つので、どの色でも見えない層がある作品では当てられないと示し、そのほかの作品では地から0.35離せる層だけを示す。B11・B16・D6は、見える色が二つ以上ある層だけを示す。C9は、面積の届く層とその範囲、その層で地から見える強い色の組で示す。D3の組（強い色の層-隣の層）は、強い色の層ごとに隣の層をまとめて示し（2026-12-08。組の集まりは確かめと同じ）、答えには今までどおり1組で書かせる。層ごとに名指せる色と、どの色でも見えない層も添える（2026-10-25。ChatGPTの2モデルで32作品を送った測りで、見えないとして拒んだ色はすべて、層の表の見えない色にあった）。送る応答schemaは作品によらず一つで、全ての法則と地と層の色を並べ、層は整数とする（2026-10-25。それまでは作品ごとに選べる値へ絞って送った）。coreは答えを、作品ごとに選べる値へ絞ったschemaに照らす。置けない層に色相を置く答えは置ける層を添えて（`hue_layer`）、層の取れない鮮やかな色を選ぶ答えはその層の取れる色を添えて（`d2_layer`）拒む。共有coreの`provider_wire`は、型を埋める工程と同じ温度の扱いで送り（温度を送る提供元には0.3）、Anthropicへはsystem promptに`cache_control`（5分）を付ける（2026-10-25）。再試行の予算は`colors_retry`（無ければ色カタログ選択の予算）。
- 替えない色: 記述が色を言う層（一つの色の語が層の色を全て名指す層）、記述が言う地、差し込みの形は、塗り替えの選択肢に出さず、道具も替えない。色名は日本語61語を文中で、英語51語を大文字と小文字を区別せず単語単位で探す。例えば「山吹色」は黄・橙の層と地を守り、「山吹の花」は守らない。turquoise は青・緑、ivory は白・黄のどちらも守る。記述が言わない地は、答えが選べる（2026-10-21 作者決定。それまでは今のまま、作者の判断、V1）。地を替える答えは、新しい地で楽譜を描き直した見積もりで検査し、当て、確かめる。下記の「物の上」にある層を除き、替えない層（記述の色・差し込みの形）と、答えが色を名指さない文様（C2）の層が、今の地では見えて新しい地では見えなくなる答えは拒む（`ground_hides`）。記述が言った地を替える答えも拒む（`ground_stated`）。法則の段が色を決めた層（B15 空気遠近、C2 文様）は、その法則が保たれる色なら替えてよい（作者の判断、2026-10-20）。B15の遠い層は、配色がその層の色か、遠くない層のうち地との差がいちばん大きい層の差を替えたとき（地を替えたときは全ての遠い層）、地との描いた明るさの差が0.2以上で、その層より小さいままにする（2026-10-21から。それまでは主の層と比べた）。C2の文様の層は見えることを保つ。市松・鱗の盤は1行でも、片方の色と地の明るさの差が0.15以上か色差（CIE76）が30以上なら、見えるようにするための塗り替えをしない。偶数の列の盤のように、1行ずつの2つ以上の層でできた盤は、行の間で色の交互が続くので、行の色をどの答えも道具も替えない（要求の替えられない層の表に理由`board`で出す）。盤の行と地の差は2色のうち遠い方で見る。色差だけで見える行は、配色の検査では0.15を満たすものとし、B19の主な層の0.35には届かない。要求の表は実際の明るさの差を示す。塗り替えてよい層が無いときは、記述が地を言わなくても要求を送らない（2026-12-07 作者決定）。
- 物の上の色（2026-12-30）: 層の痕が載る升の半分以上に、先に描いた層の痕があれば「物の上」とする。接する層を調べる升を、隣へ広げる前に数える。全面の薄い下地も含め、下の色が地と区別できるかは問わない。答えが名指さなかった層が物の上にあれば、地との明るさの差が0.15未満でも、それだけでは塗り替えない。C9 の `others: keep` でも同じ層の色を残す。C8・B17・B19 のいずれかを使う答えと、B15 の遠い層にはこの二つの例外を適用しない。D1・D2・D5・D7 は物の上の色も替えうる。C9 の `others: neutral` で無彩にすると見えなくなる層が、物の上にあるか、どの色でも見えない場合は、元の色を残す。
- 配色の頼み v3（2026-12-31）では、地から見えない色も、物の上で下の層から見分けられれば使える。升ごとに直前の層を取り、最多の層を下の層とする。同数なら後に描いた方を取る。下の色は描いた色で、インクが残らなければ地の色、読めない時と色を替えられない層の二色目は絵具の色とする。上の層を地から最も遠い絵具で描いた時に地との色差が残る割合（0〜1）を、上の絵具と下の色の差に掛ける。明るさの差が0.15以上か色差（CIE76）が30以上なら見分けられる。下が二色なら両方に対して確かめる。B15・C2 が色を決めた層、物の語に載る層、B19 を使う答えは地とだけ比べる。
- 表の `unseen` は地からも下の層の今の色からも見えない色。物の上で下の層と比べる層は今の色も名指せる。ただし、どの色でも見えない層には色を名指さず、今の色を残す。地から見えないが名指せる色には下の層の番号を添え、B19 では使わない。v1・v2 の頼みも再開できる。
- 検査と当て: 答えを応答schemaと法則の決まりに照らし、試作の順で当てる。薄れ（B13・B14）、色の元（層の色かC8）、B11・B16・C9・C7・B18・D2・D3・D4・D6、D1・D5・D7、見えるか、上限の順。明るさの法則（B19: 値の層が地から0.35以上、ほかの層が0.15以上。D7の三つの段）は上記の盤の例外を除き描いた明るさで、有彩か（C* 15以上）は描いた彩度で確かめる。名指した色は地との明るさの差が0.15以上なら通す。届かなければ表と同じ決まりで、答えを当てた後の下の色と比べる。今の色を残せるかは一色ずつ判定する。D4・C9 で描き直した層は色と強さを測り直し、今の色でも検査する。細い線の彩度の消え方は色相の関係に入る。薄れ（B13・B14）は痕が3つ以上の層だけに当てる（応答schemaの選択肢もその層だけ）。C9の候補と検査には、印字して描く面の見え方を使う。塗りのない層は質感を外して平塗りにし、下塗りのある層は質感を残す。表の `unseen` は今の面で決めるため、C9の候補と異なることがある。候補は今の地に対して強い3色で調べ、地を替える答えは新しい地で検査する。塗りを読み取れないときは絵具と地の明るさの差を使う。C9は、今の面積（B18と同じ見積もり）が範囲の下限（画面の15%か30%）に届く層だけに当て、道具は層の大きさも位置も変えない（2026-12-26。それまでは届かない層を大きくした）。層ごとに届く範囲だけを選べ（範囲の上を超える層も選べる。届かない範囲を選ぶ答えは`c9_area`で拒む）、届く層が無い作品では当てられないと示す。D2は、全ての法則を当てた後に、値の層の描いた彩度が、ほかの全ての層（替えない層も含む）の2倍以上かを確かめる。B18は、今の層の面積（痕の幅×高さ×数に形の係数を掛けた見積もり）に合うように色を選ぶ法則で、道具は大きさを変えない（2026-12-26。それまでは光の値の逆比へ層の大きさを変えた）。色の付いた閉じた形か弧の層が2つ以上あり、光の値がいちばん高い色の層の面積の平均が、いちばん低い色の層の平均以下かを確かめ、超えれば拒む（どちらの層の色も答えが替えられない時は拒まない）。画を何も変えない答えは拒む（地を替える答えは画を変える。主がB18で今の色が面積に合う答えは、そのまま通す）。法則が色を道具に任せる所（D1・D5・D7、D2の無彩、見えない層）では、調和（描いた色で見積もる）の高い組を、さらに替える層の多い組を選ぶ（2026-10-21から。それまでは主の層の色を替える組を先に立てた）。選択肢を作る試し（D1・D5・D7の値）は、決まりを満たす組が一つ見つかれば止める。組が20,000を超えるときは層ごとに選ぶ。楽譜の指示か痕が法則の段と同じ上限（runのhostの設定。既定で指示64・痕400）を超えるときは拒み、C7の重ねも同じ痕の上限で決める。拒んだ答えは、直前の理由だけを元の要求の後に添えて（法則の段と違い、答えの字は添えない）、同じ予算の中で新しいactionとして送り直す。JSONとして読めない答えや形の合わない答えはschema違反、決まりに合わない答えは意味の違反として数える。
  - 襲の色目（C7）は、散らす層とつなぎのある層を除き、ずれ「小」で全ての図形の下の色がそれぞれ半分未満しか見えない層から選ぶ。紙の端で向きが変わる場合も実際のずれを画面の短辺の単位に直す。面は傾きを含めて重なりを求め、多角形と雲形は同じ寸法の楕円とみなす。線・自由線・弧は横と縦のずれの大きい方を描く太さ（刷きの帯を含む）で割る。「中」で半分以上見える層には、聞き直さず「小」を使う。中の色は裏の色の半分だけずらす。
- 印字: 配色が変えた層を、色の語、色の巡り（「AとBを交互にして、」と3色以上の順）、痕を一度通る推移、薄れ（§18）、濃さの語、数の寸法で印字し直す。C9が塗りにした層は、面を塗りと書き、きめ・したじの語を外す（下塗りの層はもとから塗りを持つので、面も語も残す。DDL 24）。C7の下の色は、層の前に、数値の位置の写しとして印字する（先に描くので下になる）。写しは、物の位置から右下へずらす。範囲・線・列と、数で書いた点のどれも同じである。いちばん大きいずらし幅で紙の外に出る向きは、内側へずらす。法則の段が書いた数は残す。地を替えた答えは、背景の文を新しい地で印字する（背景の文の無い計画には足す）。印字した文書は、runと同じcompileで組む。選んだ色と地に組めない文書や、診断と省きが法則の段の残した文書より増える文書は使わない。法則の層の記録（§12.6.3）は、配色が印字し直した文を指す。
- 使えないとき: 要求を組めないとき（記述が無い、楽譜が一文に一つの層として読めない、主にできる法則が無い）、予算を使い切ったとき、拒んだ答えの送り直しが尽きたとき、印字した文書が確かめを通らないときは、法則の段が残した文書をそのままcommitする（出来事`colors_fallback`。`failure`は`nothing_to_choose`・`prompt`・`context`・`compile`か送りの失敗の種類で、送り直しが尽きたときは拒んだcodeを`detail`に持つ）。`nothing_to_choose`は主にできる法則が無いとき（記述が全ての層の色を言うなど。2026-12-07から。それまでは`prompt`）。`prompt`はそのほかで要求を組めないときで、組めなかった種類を出来事の`cause`に持つ（頼む文の失敗のvariantの名`empty_field`・`limit_exceeded`・`serialization`など、記述が無いときは`no_description`、楽譜を層として読めないときは`context`。2026-12-07から）。2026-12-30から、`compile`の`detail`は、文書を組み立てられないか楽譜が無いときは`not_compiled`、色・薄れ・地が違うときは`colors_differ`、診断と省略の合計が増えたときは`more_shortfalls`。記録の理由には`detail`を優先し、古い記録の`compile`もそのまま読む。
- 設定: `PipelineConfig.colors`（`ColorsConfig`。無くてよい欄`render_seed`は、hostが作品を描く描きの種。見積もりが散らした痕を画と同じ所に置くため）。無ければ配色の段を行わない。解いたパレットは、無くてよい欄`paints`（観測の順の9つの絵具の、色カタログの名）を持てる。読むのは配色の段だけ。Serverは既定の設定に`colors`を持ち、runの描きの種と作品の言語の絵具の名を足す。developer modeでは、要求の`developer_colors_stage`が、設定に`colors`の無い実行（既定にする前に保存した作品の子など）にも同じく`colors`を足す。Serverは配色の段を型を埋める工程のmodelと上限で送り、時間と観測を`colors`として記録する（`elapsed_total_ms`に入り、`elapsed_stage1_ms`には入らない）。
- 出来事`colors_chosen`は、選んだ法則（一覧の順）・主の法則・主の層（2026-10-21からは空の`null`）・選んだ地（2026-10-21から。地を替えなければ`null`）・当ての所見（code・層・色）を持つ。

### 12.6.6 画像から書く作品（画像タブ、2026-10-24）

画像とカメラのVision経路は色カタログ・書く・見比べのまま位置を数字で書き、句を書かない。Androidの端末内モデルによる補助経路は記述を経て型で描く決まりに従う。

実行は、記述の代わりに画像から始められる（`AuthoringInput::Image`。2026-10-24 作者の依頼「画像ファイルから、直接DDLを生成する機能」、記述タブの右隣の画像タブ）。Visionのモデルが画像を見て、compilerが読む文法で可視DDLを直接書く。写生・作品計画・構図・法則・配色の段は通らず、記述も無い。hostの設定が`image`（`ImageConfig`。欄`review`）を持つときだけ行える。書く回と見比べの回の予算は`image_retry`（無ければ型を埋める工程の予算`stage1_retry`）、画像からのカタログ選びはカタログの予算を使う。

- 画像はcoreに入らない: hostが画像を縮め（coreの決まり`inku.image-input-policy.v1`: 長辺1568画素まで、JPEGの質90、4 MiBまで、JPEGかPNG）、その参照（形式・送る画素数・SHA-256・バイト数）と元の画素数を渡す（`ImageInput`）。依頼は送る画像を順に`images`で名指す。画像の無い依頼はこの欄を書かず、bytesとdigestは変わらない。promptのdigestは画像の参照を含む。
- providerへの送り: `pipeline_request`と`chatgpt_request`は、promptの画像と同じ数の`data:` URLを`images`で受け取り、形式・バイト数・SHA-256のどれかがpromptの参照と違えば断る（`images do not match the prompt`）。画像は各方言のVisionの部品で置く。Anthropicは本文の前の`image`ブロック、OpenAI ResponsesとChatGPT でサインインは本文の後の`input_image`、OpenAI互換のchatは`image_url`、Geminiは`inlineData`（countTokensの数えにも入る）。
- 紙: DDLの1文目は画像の比を宣言する（DDL 26）。元の画素数を約分した比で、どちらかの項が10,000を超えるときは送る画素数の比にする。モデルが書いた宣言は除いて書き直す。実行はDDLを紙にはめ込む（`canvas_fit: contain`。画像から選んだカタログの後にも付け直す）。「画像の縦横比を使う」hostは、比の一番近い登録の紙をcoreから受け取る（`inku.image-canvas.v1`: 比の対数の差が一番小さい紙。同点は登録の順）。
- 流れ: (1) `auto_catalog`のとき、`select_image_catalog`（結果`image_catalog_selected`、prompt `inku.image-catalog-selection-prompt.v1`）が、候補ごとの9色の実際の色を見てカタログを選ぶ。使えなければ既定のカタログにする（`catalog_fallback`。保存文脈の `catalog_mode` は `auto_fallback_default` になり、帯は「(自動に失敗し、既定)」、生成情報は「inku Default — 画像からの自動選択に失敗し、既定にした」を出す）。(2) `write_image_ddl`（結果`image_ddl_written`、prompt `inku.image-ddl-prompt.v1`）に、画像・DDLの手引き・紙の短辺の単位・作品の上限・カタログの色を渡す。答えは`{"ddl": …}`。coreは実行と同じcompileで組み、書いたとおりに描かれない行（読めない語句、紙からはみ出す形、上限を超える文など）を名指す。あれば予算の中で一度だけ、退けたDDLと行ごとの理由と手がかり（`compiler_feedback`）を添えて聞き直す（`provider_attempt`の`asked_again`）。画像タブの項は行・理由・手がかりの3つで、読めなかった語は添えない（記述から書く道は添える。§12.6.7）。その答えは聞き直さない。形の無い文は、compileそのものが名指して省く（DDL engine 71、§12.7）。それでも1文だけで作品全体を止める文（compilerが名指せない不完全さ）は、1行ずつのcompileで名指し、聞き直しでも直らなければその文を除く（記録の`dropped`）。(3) `review`のとき、hostが書いたDDLを描く（effect `draw_image_review`。文書・紙・画の大きさ（長辺1024画素）を持つ。SVGはcoreの`image_review_svg`にhostが作品を描く描きのオプションを渡して得て、PNGにする）。結果は`image_review_drawn`（PNGの参照）か、描けなかったときの`image_review_undrawn`（書いたDDLをそのままcommitする）。(4) `review_image_ddl`（結果`image_ddl_reviewed`、prompt `inku.image-ddl-review-prompt.v1`）が、画像と描いた画とDDLを見せる。答えは書く回と同じく組み、一度だけ聞き直す。見比べの答えがどれも描けないときや予算を使い切ったときは、見比べる前のDDLを使う（`image_review_fallback`）。
- 聞き直しの選択（画像・記述共通）: 書く回と見比べの回の中でそれぞれ比べる。最初の答えが描け、次の答えが描けないときは、行を除く前に最初の答えを採る（`stops` の `undrawable`）。両方描けるときは、最初の問題が少なく、かつ図形の指示数が次の半分以上なら最初を採る（`more_problems`）。同数なら次を採る。問題は描けない文と構図の測りの外れの合計。
  - 書く回と見比べの回で、聞き直した答えも含め、AI の答えから読み手が製図ペンに使えないと診断した「濃い」・`dense` だけを外して読み直す。道具か濃さを順に替える文はそのまま残し、色や形だけを順に替える文は直す。人が書いた文には従来どおり警告を出す。
  - この理由を除いた問題の種類が同じで数が増えず、描けたものが描けなくならないときに直した文を採る。ほかの問題で聞き直すときも直した文を渡す。プラグインの語は文が変わると姿が選び直されることがあるため、この判定では図形数を比べない。構図があるときは元の行と直した行に同じ物の番号を記録する。
- 道具の語（2026-11-04、I-728）: 書く回と見比べる回の頼む文には、型で描くと同じ歳時記のてざわりの物の説明（`tool_marks`）を入れ、決まり 11 で、かたちの語を使う文ごとにてざわりの語を一つ書くよう頼む（ペンで描く文にも「ペン」と書く）。
- 語の説明ときめ（2026-11-18 作者選択）: 書く回と見比べる回に共通の頼む文の尾へ、歳時記の面・さばき・きめ・ゆらぎの説明を `# saijiki_word_meanings` として加える。画面の図を指す一文は外す。書く回の決まり 11 は、閉じた形の質感にきめの大きさ・詰まり方・下塗りを組み合わせられることを、細かい密な点描・粗い疎な刷毛目の例とともに示す。刷き・刷毛目では帯の幅と間隔が変わることも書く。同じ部類で複数の語が一字同じに持つ文は、その語を並べたくくり行に 1 度だけ書く（まとめた行の方が長い時は各語の行に残す。資産は変えない。2026-12-09 BIII ②-1）。
- 確定: 残ったDDLをDDLの編集としてcommitする（reason `image_ddl`）。変奏は最初のcommitからDDLが正本で、描き直す記述は無い。読めなかった行は、確定の後に補完しない（画像を見ない補完は推測になる。作者は指示書のエディタから補完できる）。読める答えが一つも無い実行は失敗する（`image_ddl_failed`）。聞き直して止める文を除いても何も描けないDDLの実行は、空の作品を保存しないように止まる（`image_ddl_undrawable`）。
- 記録: snapshotの`image_ddl`（画像の参照と元の画素数、宣言した比、近い紙、答えごとの段・promptのIDとdigest・聞き直しの答えか・直す行と描いた命令の数、見比べる前のDDL、描いた画の参照、除いた行、答えを使わず先へ進んだ要求`stops`）を、hostが作品と一緒に保存する。画像もSVGも持たない。
- Server・Web: 記述の右隣の画像タブに、来歴、画像ファイル、サムネイル、Visionのモデル、色カタログ、キャンバス、描画するボタン、既存と同じ指示書エディタを置く。描き方・通す段・筆致制限を外すは出さない（筆致制限を外すはoff）。JPEG・PNG・GIF・TIFFをPillowで読み、GIFは先頭のframe、EXIFの向きを適用してRGBへ変換する。受取上限は32 MiB、縮小後はcoreの`sent`の寸法とJPEGの質を使い、coreのバイト上限を超えると拒否する。TIFFを含むサムネイルもServerが返す。2026-11-04以降、画像の指示書の言語は要求の`ja`・`en`を優先し、`auto`または省略ならUI言語、UI言語が未対応なら日本語とする。来歴は言語判定に使わない。それ以前の画像作品は日本語である。Webはキャンバスの既定を「画像の縦横比を使う」にする。画像から書いた作品を開くと、入力タブを画像タブにして来歴と指示書を示す（画像は持たないので、新しく描くには選び直す）。待つあいだは段ごとに「画像から色カタログを選んでいます…」「画像から指示書を書いています…」「指示書を直しています…」（聞き直しの答え）「画像と描いた画を見比べています…」と示し、`image_missing`・`image_invalid`・`image_too_large`・`image_model_not_vision`・`image_ddl_failed`・`image_ddl_undrawable`の理由を日英の文で示す。画像を選ぶと、来歴の欄にファイル名とExifの撮影の情報（撮影日時・カメラ・レンズ・F値・シャッター速度・ISO・焦点距離）を入れる。ExifはブラウザでJPEGのAPP1・PNGの`eXIf`・TIFFから読み、GPSの欄は読まないので位置は来歴に入らない。作者が書いた来歴は残し、自動で入れた来歴は次の画像で入れ替える。ブラウザだけの設定タブ`画像`で、ファイル名とExifをそれぞれ入れるかを選ぶ（どちらも既定でオン。localStorageに保ち、アカウントの開くタブには書き戻さない）。
- 描画後の画像タブは、作品の`image_ddl.before_review`があるときだけ「見比べる前の指示書」を折りたたんで示す。「この指示書で子を描く」はその本文を既存のDDL編集の経路へ渡し、現在の作品を親にした子を作る。「新しい起点にする」の後は親を付けず、ボタンも「この指示書で新しい作品を描く」とする（2026-12-24）。同じ本文でもDDL編集として扱い、元作品は変更しない。現在のDDLが編集中なら既存の上書き確認を使い、確認中に作品や草稿が変われば実行しない。見比べ前の記録の無い作品には欄を出さない。
- 画像フォルダのバッチ（Web、2026-10-25 作者の依頼）: バッチタブの切り替えで`記述`（従来のまま）と`画像`を選ぶ。`画像`ではブラウザのダイアログでフォルダを選び（`<input webkitdirectory>`。ブラウザはパスの文字列からフォルダを読めず、`showDirectoryPicker`は非 HTTPS 環境で使えないため）、JPEG・PNG・GIF・TIFFを、`.`で始まる名前を除き、フォルダ内のパスの自然順で1枚ずつ描く。各画像は画像タブと同じ経路（`POST /api/pipeline/images`、`kind=image`、Visionのモデル・色カタログ・キャンバス・`instruction_lang: auto`とUI言語、画像タブがその画像に書く来歴）で描いて保存する。1枚の失敗は記録して次へ進み、接続の切断と502〜504は中断にする。進み具合は画像ごとにフォルダ内のパス・大きさ・更新時刻を鍵として、フォルダ名ごとにブラウザのlocalStorageへ、利用者ごとに直近10個まで保ち、同じフォルダを選び直すと未完了（失敗を含む）から`続きから描く`を出す。`最初から描く`はそのフォルダの進み具合を捨てる。Serverは変えない。
- 画像のアップロードの警告（2026-10-25 作者の依頼）: 画像タブの`描画する`とバッチタブの画像の側の開始の前に、ログインのあと最初の1回だけ、作者の文の警告（画像データがAIにアップロードされ、扱いは指定したモデルとそのプロバイダの規約に準じる。センシティブなデータをアップロードしない）を確認ダイアログで出す。`了解して描画する`で描き、このブラウザにアカウントごとの印を残す。印はログイン（`completeAuthentication('login')`）で消す。`キャンセル`では描かない。切り替えは管理者の`その他（サーバー）`（`PUT /api/settings/image-upload-notice`、app settingsの`image_upload_notice_settings`、既定オン）で全員に効き、各ページは`/api/client-config`の`image_upload_notice`で読む。読めないときは出す側に倒す。
- 受取APIは認証済み`POST /api/pipeline/images`（binary body）で、所有者別の一時`image_id`とサムネイル・寸法・近い紙を返す。`POST /api/pipeline/variations`の`kind: image`、`image_id`、`text`（来歴）、`canvas_format_id: image`（または登録の紙）から実行する。待機画像は15分で破棄し、開始に成功するとIDを消費する。同じ画像で描き直すとき、Webはブラウザのメモリに持つファイルを送り直す（ページを読み込み直すと持たないので、選び直しを求める）。実行終了で画像と比較PNGを解放し、workerの交代で画像が無い実行は`image_missing`を付けて停止する。
- 保存と送り: 来歴は`image_provenance`、coreの記録は`image_ddl`として保存し、`input`・`source_text`・描画する記述は空にする。DDL編集と見た目の子は来歴を引き継ぐ。画像の実行開始も記述と同じ公開の検査を通す。非公開なら一般利用者には403 `model_not_offered` を返し、画像を読むモデルが決まらない時だけ `image_model_not_vision` を返す。管理者は公開前の通常のモデルを試せる。画像の3段は時間・送信記録を`image`へ分ける。書く回と見比べる回の出力枠は既定16384 token（`INKU_IMAGE_DDL_MAX_TOKENS`またはhost manifestの`provider.image_max_tokens`で変更）。記述を読む回・構図と法則の回・記述からDDLを書く回・見直す回の4段も同じ16384 token枠（計6段共通）を使う。各effectの枠の種類と既定の値は共通coreが決め（`provider_wire`の`answer_budget`）、全てのホストが読む。出力の上限で切れた答え（2026-11-27）：hostはcoreの読み（`provider_failed`の`read`、失敗は`malformed_payload`）をそのまま返す。coreは失敗を`output_limit_reached`と名付け、その段の予算の残りの送り（コンパイラの問題点を添えた問い直しも含む）に、payloadの外の印`thinking: "reduced"`を付ける。actionの識別は変わらない。hostは印を`pipeline_request`へ渡し、coreはClaude 5のモデル（Mythos Previewを除く）の本文にだけ`output_config.effort: "low"`を足す。上限切れの後の段の最後の時間切れも`output_limit_reached`を持ち、途中の時間切れは持たない。画像要求と応答の開発記録は本文を保存せずSHA-256とバイト数だけを持つ。

Gemini の `compose_description` に送る関数 schema は大きい制約だけを除く。`maxItems` が 8 を超える配列は `minItems`・`maxItems` を、`maximum - minimum` が 8 を超える数は `minimum`・`maximum` を除き、小さい制約と片方だけの制約は残す。core は受け取った答えを元の schema と構図の規則で検査し、件数・範囲を守る。他の provider と Gemini の他の段の送信は変えない。host は HTTP 失敗の `provider_failed` に、省略可能な `http_status` と、鍵などを除いた `http_message` を付けられる。fallback の実行記録の `facts` は指定された状態と先頭1,000文字までの文を保持し、欄が無ければ従来どおりにする。
- バージョン: protocol（1.0.0）、binding、core APIのバージョンは変えない。ServerのPythonの出口に`pipeline_image_input_policy`・`pipeline_image_canvas`・`pipeline_image_review_svg`を足す（UniFFI・JNIの呼び出しは変えない）。

### 12.6.7 読んで描く作品（記述を読み、DDLを直接書く、2026-10-25）

交点や線端、間隔、色分けに意味がある数式のグラフや幾何の図では製図ペンを勧める。記述で明示された画材や描き方を優先し、式が題材や比喩なら絵に合う道具を選ぶ。画像から描く場合は、画像がその図であるときに同じように選ぶ。

「言葉で描く」の新規実行は構図の有無を問わず `description_ddl.placement` に `words`（言葉と数）または `numbers`（数だけ）を記録する。「位置の書き方」は設定の「描画デフォルト」だけで、記述と記述のバッチに別々に選ぶ。既存利用者を含めて未設定なら `words`。入力欄から描く子も現在のタブの値を使う。バッチは開始時の値を固定する。作品情報と系譜の条件は `draw_options.placement` が記録されたときだけ示し、移し替えた句や数から推測しない。API・CLI は利用者の設定を読まず、省略時は `words`。CLI は `--placement words` と `--placement numbers` を受ける。読み、任意の構図と法則、書く、任意の見比べ・配色の送信数は同じである。型で描く送信も増やさない。`words` では書く回が位置について言葉と半角の数字を一緒に書き、見比べが画を見て言葉と数字の両方を直せる。全文 `ddl`、文列 `sentences`、修正 `edits` に同じ決まりを当てる。別に置き手を呼ばず、一致の判定や言葉の書き直しも送信しない。

構図と法則の一回の答えは命題・型・物と役・法則の記号と定めた選択値・引用に限り、座標や寸法を含めない。core は句の言葉を法則や位置に読み替えず、閉じた選択値と数字から測り、全ての文を測れない物は全体の合わせから外す。保証・実測・推定・測定不能を区別し、範囲だけから等間隔を推定して誤差ゼロにしない。句と、分数か全角の数を持つ文では、法則は動かした成分だけを直す。ほかの文では従来どおり位置の数を全て印字し直す。カードと配色の再印字で句を失わず、配色では句全体のバイトを保つ。

読めない句は通常の組み立て失敗として扱い、空の括弧も同じ予算で聞き直す。問題行の除外と前の描ける候補への復帰を経て描ける文が無ければ止まる。空のまま残った句は既定で描く。見比べが失敗すれば書く回と採った合わせを残す。移動・分割・削除の対応を追い、最後に数字を変えた者を記録する。合わせた時点で `by: law` とし、見比べに渡した文から数字を変えたときだけ `review` に替える。その後の合わせは再び `law` となる。

Server の `composition_form` と `composition_main_law`（主の法則。B21 を除く 18 の法則の記号、2026-11-13）は言葉で描く＋構図ありでのみ指定でき、親から自動では継がない。core の入力の欄 `composition` には `form`・`main_law` として渡す。主の法則を決めた構図の回は、本文に `composition_main_law` を足し、答えのスキーマの `main_law` をその 1 値にし、決まり 3（主の法則）と決まり 9（理由に書くこと）を差し替える。決めない時の頼む文は変わらない。答えが名指した法則でなければ 1 回だけ聞き直し、だめなら構図なしで描く。記録は `requested_main_law`。主の法則の候補は `composition_form_change` として保存し、派生の記録は `{"main_law_from", "main_law_to", "form"}`（型だけの候補は今までどおり `{"form_from", "form_to"}`）。`composition_thesis`（構図の命題。前後の空白を落として 1〜400 字、2026-11-14）も同じ条件で指定でき、親から継がず、型・主の法則と一緒には受けない（一度の推敲で変えるのは 1 つ）。core の `composition` には `thesis` として渡す。命題を決めた構図の回は、本文に `composition_thesis` を足し、決まり 1（命題）と決まり 9（理由に書くこと）を差し替える。スキーマは変えず、答えの `thesis` が決めた文と違えば聞き直さずに決めた文へ置き換え、構図の係の文を記録の `answered_thesis` に残す。記録は `requested_thesis`。書く回（と、それを含む見比べ）の system の「構図と法則」の節の後ろに「composition の thesis は作者が決めた文である。thesis が物を描かないことを言っていても、things の物は全て描く。」を足す。命題を決めない実行の頼む文は変わらない。`composition_thesis_source` は `author`（作者が書いた）か `proposed`（AI が出した）で、`proposed` の時は `composition_thesis_prompt_digest`（命題の案を出した頼む文の digest）が要る。命題の候補は `composition_form_change` として保存し、派生の記録は `{"thesis_from", "thesis_to", "thesis_source"}`（`proposed` の時は `thesis_prompt_digest` も）。`POST /api/composition/theses`（作品 id とモデル）は、共通 core（`composition_theses_json`、prompt ID `inku.description-theses-prompt.v1`）が記述・読み・今の命題から作る頼む文を、その作品の接続でそのモデルに送信し、互いに違い、今の命題とも違う 4 つの命題と、頼む文の digest を返す。core が断った答えは理由を添えて 1 回だけ聞き直す。何も描かず、保存しない。記述固定の作品は 409。選択した未保存の描画済み実行は所有者が保存でき、構図と読みの記録を保持する。同じ実行の再保存は同じ作品を返し、生成数を二重に数えない。

構図と法則の決まりの置き場（2026-11-15）：物の枠の記録の選びと紙にはめ込んだ作品の `fitted`、親の構図の辿り方（辿る辺の種類の一覧と、置き場を動かした子の置き場）、記述ごとの束ね（画像の作品を除く・組の並び・`anchor_id`・`min_items`）、物の置き場と構図の候補を保存する時の派生の記録とその断り、命題の案の 1 回だけの聞き直しと頼む文の digest は、共有 core が持つ。入口は `chunk_moves` の action `work_boxes`、`composition_rules`（action `walk`・`metadata`、schema `inku.composition-rules.v1`）、`description_groups`（action `group`、schema `inku.description-groups.v1`）、`composition_theses` の action `retry`・`digest`、名の表の `composition_names` で、UniFFI と Python（`pipeline_` を付けた名）から呼べる。保管の読み・見える作品の選び・頁送り・送信は host に残る。共有の資料 `server/tests/data/composition-rules-server-cases.json` は、Server の今の答えと core の答えが同じことを例で固定する。

`chunk_moves` の action `grab_map`（2026-12-24、schema は `inku.chunk-moves.v1` のまま）は、絵の点 `point` にある物と、それを掴んだ時に動く物を答える。物は節、節の無い作品では文 1 つで、描かずに求めた痕の形で当てる（塗り・質感で埋めた形は中でも、空の形は線で当たる）：指が直に触れた、紙の半分以下の物のうち小さい方、無ければ `reach`（短辺に対する割合）以内でいちばん近い物、無ければ直に触れた大きい物。痕が読めない時は文の四角で当てる。`alone` は掴んだ物、`together` は一緒に動く物を足したもの（四角の 0.6 以上が掴んだ四角の中にある、紙の 0.25 以下の文で、掴んだ四角より小さい物。中心が近ければ 1.3 倍まで。紙の半分を超える物には何も付かない）で、行（題の行と空行を数えない、0 始まり）・保存 Score の命令の番号・四角・軸ごとの動ける量を持つ。鏡の関係・関係・まとまりで結ばれた文は離さない。掴めない物は `reason`（`background`・`scene_word`・`too_large`・`no_numeric_place`・`not_drawn`）を持ち、はめ込みの作品は `fitted` で断る。

action `shift` は、`lines` の文を `to`（`{"dx","dy"}`、または `place` の位置の名 `at` へ `about` の行の四角の中心を合わせる）だけ動かし、書き換えた指示書 `ddl`、子の保存 Score `score`、動いた節と量 `move`、紙の端で止めたかどうか `clamped` を答える。子の Score は compile し直さず、親の保存 Score の、掴んだ命令の位置の欄（`from`・`to`・`center`・`position`・`at.region`・`arrangement` の中心、錨の点と領域、折れ線の点）に量を足して作る。掴んだ命令だけの `placement_groups`・`fill_groups`・`anchors` の位置も動かす。掴んでいない命令は親と同じ。自由線は周りの物を避けて曲がるので、Score が同じでも、物が動くと絵の曲がり方は変わる事がある。数の位置の無い文は、それを持つ文と結ばれている時だけ一緒に動く。断りは `no_numeric_place`・`unknown_place`・`unchanged`・`undrawable`・`fitted`。受け継いだ構図の範囲は、間の版で手で動かした物（`moves`）については使わない。

手で動かした子の辺は `layout_change` で、metadata は `{"moves": [{"titles", "things", "dx", "dy"}]}` である（iPhone と Android の作品の画面、2026-12-24）。`shift` の答えの `move` を動かした順に並べ、保存までの全部の動きを 1 つの子にまとめる。`titles`・`things` は文が全部動いた節の題と物の番号で、節の無い作品では空になる。`dx`・`dy` は紙の幅・高さに対する割合で、`place` は書かない。この子は `ddl_authoritative` の記述固定になり、構図の記録を持たない。画像から描いた作品の子は、画像の作品のままにする。

サーバーの口は `POST /api/history/{item_id}/grab` と `POST /api/history/{item_id}/grab/save`（2026-12-25）。サーバーは下書きを持たない。呼び手が動かした物の一覧 `moves`（1 つは `lines` と `dx`・`dy`、`/grab` では最後の 1 つだけ `at`・`about` でもよい。32 個まで）を毎回送り、サーバーは保存した作品から順にやり直す。Score や SVG は受け取らない。`/grab` は、正した `moves`、`units`、`point` の下の `picked` と、`draw` で頼んだ絵（`"whole"` で 1 枚の `svg`、`{"layers":[命令の番号]}` で `layers` の `below`・`held`・`above`）を返し、何も保存しない。`/grab/save` は `Idempotency-Key` が要り、`/grab` の 1 枚と同じ絵を描いて、行・系譜・権限・保存条件を 1 つの取引で書く。子は指示書で固定され、親の構図の記録を受け継がない（写真の作品と、既に固定の作品は、権限の由来を親のままにする）。保存条件の無い親（色や支持体を替えた子など）の子は、行と、`moves` と親の法則の記録を持つ辺だけになる。LLM は使わず、生成の数にも数えない。動かせるのは自分の作品だけで、管理者でも人の作品は 404 になる。断りは 422 `grab_refused` で、`reason` に core の理由か、`trashed`・`no_ddl`・`no_seed`・`old_score`（0.10 より前の Score）・`invalid_request`・`invalid_layers`・`linked_history_context_unavailable`・`unknown_color_catalog`・`saved_trashed`（同じ `Idempotency-Key` で残した作品がごみ箱にある）など、`move` に何番目の動きかを書く。`/grab/save` の間に親が完全に削除されたら 404 になり、何も書かない。サーバーの側の故障で描けない時は 500 で、作品の断りにしない。

手で動かした作品の見え方（Web、2026-12-25）。系譜の詳細と生成情報の「派生」は、辺の `moves` のうち `dx`・`dy` を持つ物から「配置（椿を右へ）」のように物の名と向きを添える。同じ物の動きは足し合わせ、0 に戻った物は省く。2 つ以上は「椿 ほか 2 つ」、名の無い物は向きだけとする。題が同じでも、物の番号が違えば別の物と数える。長い題は 16 字で切り、全体は title で示す。向きは紙に対する割合の大きい方で、小さい方がその半分以上なら「右上へ」のように両方を言う。記述固定の理由は、確かに言える時だけ言う。画像から描いた作品と、記述の無い（指示書から描いた）作品は、作品の記録からそう示す。ほかは系譜を子から親へ辿り（記述を読み直す種類の辺で止める）、`moves` を持つ辺に会えば「絵の中の物を動かした作品」、`ddl_edit` の辺に会うか、固定でない親を持つ固定の作品に着けば「指示書を編集した作品」、両方なら両方を言う。どちらとも言い切れない時（親の無い作品、読めない作品や系譜の窓の外が上にある時など）は、両方に合う文にする。「構図と法則」の物の一覧は、構図の記録を持つ祖先までの辺の `things` にある物を、法則が置いた所でなく「手で動かした」と示す（後から「配置を変える」で移した物は、その置き場を示す）。作品を完全に削除しても、残る作品の自分の辺の `moves` は残り、その作品では同じに出る。削除された作品自身の辺は種類だけが残るので、その下の色などの子では、`ddl_edit` の辺に会った時だけ「指示書を編集した作品」と言い、ほかは両方に合う文にする。

作品の定義と lock を使って物の語の数の位置・範囲・大きさを四角と同じく測る。数の位置が無い情景の語は測りの対象外とする。

構図・書く回・見直しの回に §4.5 の語を提示し、見直しでは現在のDDLの語も選ぶ。読みの頼みには追加しない。文の数を示す語があるときだけ、書く回と見直しの回にその数え方を添える。

記述の実行は、今の流れ（型を埋める工程から配色まで）の代わりに「読んで描く」で描ける（`AuthoringInput::Description`と`generate_from_description`の欄`route: read_and_draw`。既定は`stages`で、今の流れのbytesは変わらない。試作evocation-20261025のB2を製品にした）。読み手が記述を、言葉の少なさの向こうに浮かび上がるものまで、語り手（記述を見て語る者）の目から読む。描き手がその目に映る景を、compilerが読む文法で可視DDLとして直接書き、描いた画を見て一度直す。作品計画・構図・法則・配色のstageは通らない（構図と法則を使う実行は、hostが選ぶとき、確定の前に配色の回を通る。下の「構図と法則の後の配色」の項）。hostの設定が`description_ddl`（`DescriptionDdlConfig`。欄`review`。描くモデルが画像を読むときにhostがtrueにする。欄`colors`は下の項）を持つときだけ行える（無ければ`invalid_policy`）。読みの予算は写生の予算（無ければカタログの予算）、書く回と見比べの回は`image_retry`（無ければ型を埋める工程の予算`stage1_retry`）を使う。

- 写生の欄で読みを選ぶ: `sketch: on`は読みを頼み、`off`は読まずに記述だけから書く（書く回の文は、読みに触れる決まりを記述から読む形に替えたものになる）。`supplied`の文は作者の読みで、読みは頼まない。行の頭（「読み:」「視点:」「核の像:」「- 」、英語の"Reading:"・"Viewpoint:"・"Core images:"）で読み戻し、読み戻せない行は読みの文に加える。作者の言葉なので、次の錨は当てない。
- 出典の札: hostは記述から外した出典の札の中身（角括弧を除いた文字列。`description_label_spans`の`comment`の範囲）を`source_labels`で渡す。読みの本文だけが`source_label`（複数は改行で継ぐ）として読み、書く回と見比べには渡さない。今の流れでは使わない。
- 流れ: (1) `auto_catalog`のとき、stages と同じ `select_description_catalog` で、まず記述だけから光と色を引用つきで読み、引用を記述に照らして軸を消すか色を落とす。次にカタログの名と説明を伏せ、解決済みの9色と無意味な ID を混ぜて見せ、同じ工程名の2回目の要求で選ぶ。読みが空で `catalog_seed` があれば2回目を送らず種で選び、種がなければ2回目を送る。各回は独立した retry 予算を持ち、どちらかが尽きると既定カタログへ倒す（保存文脈の `config.compiler.host.catalog_mode` が `auto_fallback_default` になり、帯は「(自動に失敗し、既定)」、生成情報は「inku Default — 記述からの自動選択に失敗し、既定にした」と出る。上の描き方の記録の節）。snapshot は残った読み、落とした数、表示文、選び方と候補順・選ばれた位置を記録する。Server は実行の render seed を catalog seed として渡し、読みの記録を作品に保存して API で返す。Web は作品情報に選び方・読み・落とした数を示す。(2) 読み`read_description`（結果`description_read`、prompt `inku.description-reading-prompt.v1`。JSON Schemaの文はsystemに足さず、構造化出力で渡す）。答えは`viewpoint`（`speaker`・`speaker_quote`・`eye`・`addressee_quote`・`speaker_seen_quote`）・`core`・`items`（`kind`はscene・context・association・correlative・absence・texture、`quote`・`image`）・`reading`。coreは錨を確かめる。項目の`quote`と視点の3つの引用を、記述と札の中に、NFKC・空白と「/」を除く・前後の引用符を除く・小文字にそろえて一続きで探す。無い項目は落とし（記録の`dropped_items`）、無い引用は空にする（`dropped_quotes`）。核の像は3つ、項目は8つまで。核の像が一つも無い答えは`schema_violation`として予算の中で頼み直し、予算を使い切ると読みなしで書く（`description_reading_fallback`）。(3) 書く`write_description_ddl`（結果`description_ddl_written`、prompt `inku.description-ddl-prompt.v1`）に、記述・読み・紙の短辺の単位・作品の上限・カタログの9色の実際の色を渡す。答えは`{"ddl": …, "figures": [{"who", "what"}]}`（描いた人の姿。`who`はspeaker・speaker_part・addressee・third）。DDLの1文目に紙の比を宣言する（モデルの宣言は書き直す。紙へのはめ込みは足さない）。確かめ・一度の聞き直し・止める文の救い出しは§12.6.6と同じで、聞き直しの手がかりには個数の書き方（「1.0個」でなく「1個」）を足す。作品の聞き直し（構図つきも）は、理由が`unresolved_clause`・`upstream_unknown`の項に、その行でcompilerが読めなかった語（`unread`。穴の補完と同じ走査で拾い、同じ語は1回、文の順）を添え、systemの聞き直しの節でその欄を説明する（頼む文の最適化 S2。jaの作品は2026-12-08から、enの作品も2026-12-10から）。行・理由・手がかりと、記録の答えごとの直す行の数は変わらない。jaの構図なしの作品の書く回（`write_description_ddl`）の聞き直しは、答えを直す行だけにする（2026-12-08、行の残し方）。`compiler_feedback`は、退けたDDLを文字列`rejected_ddl`でなく、全ての行を番号つきで並べた`rejected_lines`（`[{"line_no", "text"}]`。番号はその行の前の改行の数で、紙の比の宣言の行（0）と空行も入る。textを番号の順に改行で結ぶと退けたDDLと一字同じ。同じDDLを2度送らないため）で持ち、`problems`の各項はその行の番号`line_no`（compileの位置が指した行。同じ字面の行が複数あっても問題のある行だけ。作品全体の項には無い）を持ち、`line_no`を持つ項は行の文字列`line`を持たない（行の文は`rejected_lines`の同じ番号のtext。作品全体の項は空の`line`のまま）。名指した行（`line_no`を持つ項の行）を空の行に替えたDDLを、退けたDDLと同じ条件（作品の定義・色カタログ・資源の上限・言語）でもう1回だけcompileし、名指していない行に出た問題を、名指した項の後に同じ形（`line_no`・`kind`・手がかり、読めなかった語があれば`unread`）の項として足す（2026-12-10、I-775。頭の無い文の問題はほかに問題が無い時だけ名指されたので、名指した行の陰の悪い行が名指されず、直されずに残っていた。DDL engine 89 からは最初のcompileが頭の無い文も名指すので、同じ行を二度は足さない）。行を空にするのは、ほかの行の番号を変えないため。作品全体の項と、名指した行だけに出た問題は足さない。足した項で`compiler_feedback`が上限を超える時は足さない。作品の記録の答えごとの`problems`の数と`retry_scheduled`の`problems`は、最初のcompileの問題の数のまま。答えは`{"edits": [{"line_no", "text"}], "delete": [番号], "add": [行], "figures": …}`で、coreが退けたDDLに当て（editsは差し替え、deleteは消す、addは末尾に足す）、全文として確かめる。名指さない行はそのまま残る。systemは、要求に付いていた答えのschemaの節を、この答えのschemaの節に一字一致で替え（2026-12-09からは節がschemaを持たないので、2つの節は同じ字で、替えてもsystemは変わらない）、聞き直しの節で、上の答えの決まりに代えて直す行だけを返すこと、`line_no`を持つ問題の行は必ず直すか消し、元と同じtextで返さず、直さない行を並べないこと、直すのに他の行も要る時（resource_limitなど）だけ他の行を名指すこと、痕・文の数が上限を超えた問題がある時は繰り返しの行や似た行をdeleteで消してaddでまとめた行に畳み、行の数を減らすことを言う。その節が見つからない時は全文の形で聞き直す（2026-12-09の前に作られて保存された途中の実行は、古い形の節を持つので、配備の後に1度だけ全文の形で聞き直す）。全文の形の答えも読む。番号の無い行・宣言の行・空行・同じ番号を2回・空のtext・何も名指さない答え・両方の形を持つ答えは断り、予算の中で同じ要求を送り直す。見比べ（`review_description_ddl`）の聞き直し・構図つきの作品・enの作品・最初の送信は全文の形のまま（本物のgemmaの見比べが、直す行だけの形で問題の行を元のまま返したため）。prompt idは変えない。共有coreの`provider_wire`は、書く回・見比べ（画像の書く回・見比べも）のsystemを、最初の`\n# response_schema\n`の次の行の終わりで切り、Anthropicへは前置きを`cache_control`（5分）の印を付けた1つ目のtext blockに、残り（見比べの節・聞き直しの節・プラグインの語の決まり）があれば印の無い2つ目のblockにして送る（2026-12-08、頼む文の最適化 BI。2つのblockをつなぐと元のsystemと一字同じ。それより前は印を付けず1本の文字列で送った）。見比べと聞き直しは、同じ作品の前の送信が書いた前置きを読む。`# response_schema`の無いsystemは前のとおり1本で送る。書く回・見比べ（`inku.description-ddl-prompt.v1`・`inku.description-ddl-review-prompt.v1`・`inku.image-ddl-prompt.v1`・`inku.image-ddl-review-prompt.v1`）のsystemの末尾の答えのschemaの節は、応答schemaのJSONを持たない（2026-12-09、頼む文の最適化 BIII）。節は、答えはこの要求に付けた答えのschemaに従うJSONオブジェクトを一つだけ返し、型を守り、コードブロックや説明文を付けないという文、見出し`# response_schema`、schemaの本文は答えの定義として別に渡すという定数の1行である。応答schemaは、どの送り先でもsystemの外（toolの引数・`response_format`・Geminiの`parametersJsonSchema`）で前と一字同じに送る。それより前は、見出しの次の行が応答schemaのJSON（1行）だった。前置きの切れ目は同じ所にあり、jaの構図なしの聞き直しのsystemは、書く回のsystemを先頭に丸ごと含む（toolのschemaが違うのでキャッシュは共有しない）。スケッチ・型つきStage 1・画像のカタログ選びの節は、schemaのJSONを持つまま。prompt idは変えない。(4) `review`のとき、§12.6.6と同じ`draw_image_review`・`image_review_drawn`・`image_review_undrawn`・`image_review_svg`で描いた画を作る。(5) 見比べ`review_description_ddl`（結果`description_ddl_reviewed`、prompt `inku.description-ddl-review-prompt.v1`）が、描いた画1枚とDDLを見せ、核の像が語り手の目に映る景として浮かぶか、語り手の姿が画に出ていないかを見て直させる。
- 頼む文: 試作B2の文（読み、書く回の頭と答えの節、見比べ、聞き直し）に、2026-10-25のstep 0bの数の決まり（位置・範囲・二点・寸法・回転は小数、個数は整数）を当てたもの。読みなしの書く回・見比べ・聞き直しは、読みに触れる文を記述から読む形に替えた文。書く回の後半（数の文の例・DDLの手引き）は§12.6.6と共有する。この後半の単独の形の文法は、2026-12-09（BIII ②-1）から書く回用に短く言い直した文で、穴の補完は前の文を読み続ける。3つのstageは型を埋める工程と同じ温度で送る（試作が`generate_normalized_ddl`の名で送ったため。構図・法則・配色と同じ扱い）。
- 位置の書き方と頼む文（2026-12-19）: 位置の書き方が言葉と数（`placement: words`）の実行の、書く回・見比べ・聞き直しの頼む文は、書く回の決まり 13（位置）と決まり 17（回転）を、数だけの決まりの代わりに言葉と数の決まりに入れ替えて送る。前は、数だけの決まりのあとに「こちらを優先」の節を足し、同じ頼む文に位置の決まりが二つあった。入れ替えた決まりは、位置を言葉と半角小数で一緒に書くこと、言葉は改行なしの1〜200字で空の括弧を返さないこと、カードの物にも言葉と数を書くこと、単独の列にだけ3〜16点の道を使えること、傾きは記述から読み丸い点は回さず線・自由線は始点と終点を書くこと、直す行も同じ決まりに従い変えない句を保つことを言う。数だけの実行（`numbers`、省いた API）の頼む文は変わらず、その digest も変わらない。構図の頼み・読み・配色など、位置の書き方を持たない頼む文は変わらない。文は core の `description_ddl.rs` の名前つきの節にあり、machine は文を持たない。
- 頼む文の版（2026-12-19 作者の裁定）: 頼む文の `prompt_id` は、答えの形（schema）が変わる時、または旧い版の答えの読み方が変わる時だけ上げる。文だけの変更では上げず、送った頼む文の `prompt_digest` で区別する（host の記録は digest を持つ。§2.1）。位置の書き方で文が二通りになる書く回・見比べの頼む文は、どちらも `inku.description-ddl-prompt.v1`・`inku.description-ddl-review-prompt.v1` のままで、digest が違う。旧い版の答えを受ける道（補完の `PREVIOUS_HOLE_COMPLETION_PROMPT_IDS`、型を埋める工程の `TYPED_STAGE1_WITHOUT_PLACE_REPAIR_PROMPT_IDS`、構図の読みの `COMPOSITION_READING_WITH_STATED_PLACES_PROMPT_IDS`、法則・配色の `PREVIOUS_*_PROMPT_IDS`）は、実行の途中の snapshot が旧い版の答えを待つ時のためだけに残す。
- 裏の意図（2026-11-02、試しの E′ を製品にした）: 読みの託す物は、記述の気持ちや関係と言葉の裏の意図（対比・掛詞・時の重なり・不在など）を運ぶ目に見える物とその状態。余白は書かれていない物や否定・不在で呼ばれる物で、その物が残した跡か面影（淡く透ける輪郭）として書く。どちらも空きや何も無い場所で書かず、視点も気持ちを空きで示さない。構図は読みがあるとき、核の像と読みの文（note）が言う裏の意図が浮かぶように組み（決まり7）、託す物・余白の項目が書く物を物の一覧に入れる（決まり11）。描き手は読みあり・なしとも、気持ちを何も描かない面や紙の地のままの広がりで示さず（決まり3）、裏の意図を託す物の選び方・取り合わせ・重ね（片方を淡く透かす）・色と明暗で画に入れる（決まり6）。余白の項目（読みなしは書かれていない物と不在の物）は、空けたままにも面で埋めもせず、跡か面影として描く。物の無い場所は、記述と読み（読みなしは記述）の時・光・場所に合う背景の色で描き、四角で覆わない（決まり9）。prompt ID は変えない。
- 道具の語（2026-11-04、I-728）: 書く回と見比べの回の頼む文には、型で描くと同じ歳時記のてざわりの物の説明（`tool_marks`）を入れ、決まり 22 で、かたちの語を使う文ごとにてざわりの語を一つ書くよう頼む（ペンで描く文にも「ペン」と書く）。
- 語の説明ときめ（2026-11-18 作者選択）: 書く回と見比べの回に共通の頼む文の尾へ、歳時記の面・さばき・きめ・ゆらぎの説明を `# saijiki_word_meanings` として加える。画面の図を指す一文は外す。書く回の決まり 22 は、閉じた形の質感にきめの大きさ・詰まり方・下塗りを組み合わせられることを、細かい密な点描・粗い疎な刷毛目の例とともに示す。刷き・刷毛目では帯の幅と間隔が変わることも書く。読みの有無で同じ決まりを使う。同じ部類で複数の語が一字同じに持つ文は、その語を並べたくくり行に 1 度だけ書く（まとめた行の方が長い時は各語の行に残す。資産は変えない。2026-12-09 BIII ②-1）。
- 確定: 残ったDDLをreason `description_ddl`でcommitする。権限は型を埋める工程の結果と同じく記述のまま（`propose_stage1_result_commit`）で、同じ作品を記述や直した読みから描き直せる。DDLを直すと、今の作品と同じく記述が錠になる。読めなかった行は確定の後に補完しない（§12.6.6と同じ）。読める答えが一つも無い実行は失敗し（`description_ddl_failed`）、何も描けないDDLの実行は止まる（`description_ddl_undrawable`）。事象は`description_reading_ready`・`description_ddl_fallback`・`description_review_fallback`・`description_review_skipped`。
- 記録: snapshotの`description_ddl`（札を除いた記述、札、`reading_state`（`off`・`pending`・`read`・`supplied`・`fallback`）、読み（`core`・`items`・`note`・`viewpoint`）、作者に見せて直せる読みの文`reading_text`、錨で落としたもの、答えごとの記録（§12.6.6と同じ形に`figures`）、見比べる前のDDL、描いた画の参照、除いた行、`stops`）を、hostが作品と一緒に保存する。画像もSVGも持たない。`stops`（2026-12-26、I-797）は、書く・見比べの要求のうち答えを使わず、手元のDDLで先へ進んだ物を、段・聞き直しか・訳（提供元の失敗の名、聞き直しで問題が増えた`more_problems`、答えが何も描かない`undrawable`、頼めなかった`undrawn`・`prompt`）で持つ。作品パックには入れない（この欄を知らない古いアプリが、推敲の文脈を丸ごと読めなくなるため）。設定で見比べを切った時は見比べの記録を入れない。Webの作品情報は、見比べが抜けた訳をここから出す。同じ実行で描き直すと、前の実行の記録は消える。
- バージョン: protocol（1.0.0）、binding、core APIのバージョンは変えない。ServerのPythonの出口は足さない（UniFFI・JNIの呼び出しは変えない）。Android・macOSも選択・表示・保存に対応する（下の「構図と法則」の項）。
- Server（2026-10-26）: run の選択肢`route`（`stages`・`read_and_draw`。`POST /api/pipeline/variations`・記述のfork・`/api/paint`・`inku-cli --route`）。省くと親の作品の`host_options`の描き方を引き継ぐ（新しい作品は`stages`）ので、親から描く子は親の描き方で描く。`read_and_draw`の記述の実行に`description_ddl: {"review": true}`を足し、`authoring`と`generate_from_description`に`route`と`source_labels`を渡す。3つの送信は答えの上限を画像タブと同じ16384 token（2026-11-27 に 8192 から拡大、§12.6.6）にし、記録の段は`read_and_draw`（型を埋める工程・画像タブと混ぜない）。`review_description_ddl`だけが描いた画を添え、Visionの用途で送り、観測は本文のdigestだけを持つ。頼む文のタブの段は`reading`（送った本文も持つ）・`description_ddl`・`description_review`。記録`description_ddl`はvariationのview（欄`route`と一緒に）と保存した作品（作品の保存済みの文脈に）に出す。読みが`read`か`supplied`の作品は`reading_text`を写生の文（`sketch_state: supplemented`）として保存する。Webでは読み取り専用で表示する。
- Web（2026-10-26。表示は2026-10-27に改めた）: 記述タブとバッチの`次に描く条件`に、`描き方`（`read_and_draw`は`言葉で描く`、`stages`は`型で描く`。2026-10-26の`今の流れ`・`読んで描く`から作者が改めた。Webの既定は2026-10-27から`言葉で描く`で、左に置き、写生を通した状態で始まる。Server・CLIの要求の既定は`stages`で、作品の記録が無い場合のWebはタブの既定を使う）、`通す段`（`写生`と`構図・法則・配色`の札。名前はどちらの描き方でも同じ。配色は構図と法則と一緒に通り、配色だけを外す切り替えは無い。`型で描く`では3つとも必ず通るので、鍵の印で点いたままにする）、`流れ`（今の選び方で通る段を通る順に1行で出す）を置く。現在の選択は保存せず、作品を開くとその作品の描き方に合わせる。タブごとの既定は利用者設定に保存する。`言葉で描く`を選ぶと写生を点ける（`型で描く`の写生の既定は通さない）。読みは記述の欄の`写生（読み）`に出る。進みは「記述を読んでいます」→「指示書を書いています」（聞き直しは「指示書を直しています」）→「描いた画を見て直しています」→「作品を保存しています」。生成情報に描き方・読み・落とした項目・回の記録・見比べる前のDDLを出し、頼む文のタブに3つの段を出す。
- 構図と法則（2026-10-26。試作read-draw-laws-20261026を製品にした。Server・Webは下の「構図と法則のServer・Web」の項。Androidは2026-10-27から、描く条件の`言葉で描く`と`構図・法則・配色`のスイッチで選べる。macOS でも選べる）: 読んで描くの実行は、入力の欄`composition`（`{"mode": "on"}`。既定の`off`は書かず、今の読んで描くとbytesが同じ）で、描く前に構図と法則を決める。`route: stages`での`on`は`invalid_policy`。読み（あり・なし・作者の読み）の後に、構図と法則の回`compose_description`（結果`description_composed`、prompt `inku.description-composition-prompt.v1`。JSON Schemaの文はsystemに足さない。法則の段の予算（`laws_retry`、無ければカタログの予算）を使う。型を埋める工程と同じ温度で送信し、Anthropicにはキャッシュの印を付ける）が、構図の命題・画の型（7つ。画面は短い名の一角・全面・帯・分ける線・格子・群れと逸れ・不等辺の三角で示し、2026-11-13 に呼び名を短い方へ揃えた。長い言い方は型の説明の1行に残る）・物（番号・何か・役・種類・記述か読みから引いた語）・主の法則・法則の値（物を番号で名指す）・理由を返す。構図の理論は構図の読み（§12.6.2）と、法則19の名・系譜・例は法則の段（§12.6.4）と共有し（典拠は 2026-12-09 から送らない）、法則と選ぶものの文は物の言葉で書く。物の数に上限は置かない（DDLの文の上限の64まで）。coreは答えを確かめる（型、物の番号、引いた語が記述か読みにあること、主の法則がlawsにあること、一つの物に置き場と並びの法則が一つずつまで、カードの物にほかの置き場・並びの法則やカードを重ねないこと、C4の回数が9までであること、B6・B7の決まり）。C4（動機と変奏）は、書いた1文の形を9回まで繰り返すカードなので、記述が10以上の数を書いた物には選ばないよう頼み、その物の回数だけを減らした答えも断る。拒めば理由を添えて一度聞き直し、使えなければ構図と法則なしで書く（`description_composition_fallback`）。使うときの事象は`description_composition_ready`。C4の置き場と大きさは道具が決める。一つの形で描ける物だけを選び、入れ子、個別に位置や大きさを指定された物、ほかの物の角・辺・中に合わせる物は避ける。作者がC4を主に指定し、適する物がなければ、10以上の数を指定した物を除いて最も近い物を選ぶよう頼む。
- 構図と法則で書く: 書く回と見比べは同じprompt IDのまま、決まり25〜29（構図と法則で組む、文ごとに物の番号を付ける、目標の数を守る、カードの物は1文で書く、物の細部を描き落とさない）と、本文の`composition`・`laws_text`・`targets`（coreが法則から計算した数の言葉）を足し、答えを`{"sentences": [{"thing", "text"}], "figures"}`にする。C5は位置を仮にせず、列の両端か散らす範囲を1文に書く。coreは文をつないでDDLにする。書いた後に、物ごとにその文の数が占める四角で法則を測る（位置は短辺の0.02、大きさの比は5%までを合うとする）。少しずれた物は、数だけをparserが読んだ原文の位置で書き換えて合わせる（動きは0.15、大きさは1.5倍まで。法則の線と同じ向きの線を重ねた束は、束の中心を線に置く）。B1〜B4で両端とも画面の外へ続く線の物には `span: edge` を選ぶ。一本の直線は向きを保って法則の線の上に0から1まで置く。直線だけを重ねたりつないだりした物は、物全体の両端を紙の端に合わせ、線に沿う座標を全て同じ割合で伸ばし、直角の向きにはまとめて中心を合わせる。弧やほかの形、列の文を含む物は、長さを変えずに中心だけを合わせる。いずれも線と直角の移動が短辺の0.15を超えるか、伸ばす倍率が1.5を超えると遠いと判定する。列など線以外の物への `edge` は `full` として扱う。B5で線の物を対角線に置く時だけ、両端とも画面の外へ続く線は隅から隅まで引くよう、目標の文に両隅の座標を添える。B5の測りは中心のまま。二つの部品でなる物がB8の軸について対称に立つか（軸からの隔たりの差も、軸に沿ったずれも0.04未満）、両方とも軸の上（0.02以内）なら、合うとして動かさない（2026-12-26）。一つの法則の物を全部合わせた後に、文の四角どうしの触れ合いを見る（2026-12-26）。触れていた文（間が0.01以内）が0.015より離れるか、離れていたか触れていただけの文が0.01より深く重なる物は、元の置き方に戻し、`held`と記録する。一緒に動いて触れ合いが保たれた物は、どちらも合わせたままにする。四角が画面の1/4以上の文は、B8が動かす一つの物の中を除いて数えない。`held`は合わせの記録（`fit`）にだけ出る。この値を知らない古いアプリは記録を断るので、作品のパックには`off`と書き、`detail`に`held`を残す。指示書エディタの「法則に合わせ直す」も同じ決まりで動く。大きくずれた物、どの文も描かない物、1文でないカードの物は、描けない行と一緒に一度聞き直す（`composition_feedback`）。合わせたDDLは、直す行が増えないときだけ使う。カード（C1〜C6）は、描き手の1文を数の欄を除いて下絵の層として読み、法則の段の作り（疎密の散らし、文様の格子と市松・鱗の奇数の列、ポリリズム、動機と変奏、序破急、真行草）で作って数の形で印字し、元の文と置き換える。作れないときは書いたまま残し、理由を記録する。見比べにはカードの物を描き手の文で見せ、見比べの後にもう一度測り・合わせ・カードを作る。ただし、作れなかったカード（`unchanged`を除く）は全対象の番号を`unarranged`に示し、`targets`を保ったまま並び全体を描き手に任せる。再度作らず、元の理由を残す。作れたC4は、作者が主の法則に指定した場合も、並びが記述の数・置き場・高さ・大きさに反するときは同じ番号で並び全体を2文以上に書き直し、反しないときは1文のまま直すよう伝える。実際に2文以上になれば再度作らず、`rewritten_in_review`を記録する。見比べの頼み直しが提供元の失敗で終わり、描ける初回の答えを使うときも、法則の測定・合わせとカードの組み立てを行う。初回の答えで描けなければ、書く段で組み立てた絵と記録をそのまま使う。
- 題の印字（DDL 27、2026-10-27）: 確定するとき、coreは物ごとに題の行（§12.4）を印字する。名は物の記述の語（`quote`。無ければ`what`）で、括弧の字（「」と`"`）を除く。同じ名が二つあれば、二つ目から名の後に数を付ける（「月」「月2」）。物が変わる所に空行と題の行を入れ、どの物にも入らない文が物の後に来る所には空行と名の無い題を入れる。題を入れると本文の上限を超えるときは、題を入れずに確定する。書く・見比べ・測り・配色は題の無い本文のまま進むので、頼む文は変わらない。
- 構図と法則の記録: `description_ddl.composition`に、`state`（`pending`・`used`・`fallback`）とfallbackの理由、答え、目標の言葉、構図と法則の回の答えごとの記録、書く回と見比べの後の測り（`written`・`fit`・`fit_kept`・`after`。状態は`ok`・`off`・`far`・`fitted`・`clamped`・`off_canvas`・`held`・`unmeasurable`・`not_measured`）、カード（法則・物・元の文・作ったか・理由）、答えの文と物の番号、見比べに見せた文、確定したDDLの文ごとの物の番号（比の文の後の文ごと。題の行と空行は数えない）を持つ。
- 構図と法則の後の配色（2026-10-26。試作read-draw-laws-20261026の配色の形Bを製品にした。Server・Webは下の「構図と法則のServer・Web」の項）: hostが`description_ddl`の欄`colors`（既定のfalseは書かず、bytesは今と同じ）をtrueにし、runの設定が配色（`colors`。見え方の見積もりの描きの種）を持つとき、構図と法則を使った実行は、確定の前（見比べの後。見比べの無い実行は書いた後）に配色の回`choose_colors`を通る。頼む文（`inku.colors-prompt.v3`）・答えの型・確かめ・予算・頼み直し・事象（`colors_chosen`・`colors_fallback`）は§12.6.5と同じ。DDLの各命令を一つの層と読み、数を除いて計画の層にし（位置・二点・範囲・回転・寸法・巡り・薄れを外す）、文ごとの数の書き方（点・範囲・二点・寸法・回転・薄れ）を足して印字の写しを作る。楽譜はrunのcompileのまま。runのcompileが省いた文（下流で省かれた文など）は層にせず、一字も変えずに残す（2026-10-26、Build 1344の実の作品で、省かれた文があると配色の文脈が作れずに使えなかったので直した）。層は描かれた命令を順に0から数え、配色の見積もりと確かめはそう数え直した楽譜の写しで行う（作品はrunのcompileのまま描く）。文脈が作れないときの理由は`context`、主にできる法則が無いとき（記述が全ての層の色を言うなど）は`nothing_to_choose`（2026-12-07から。それまでは`prompt`）、ほかで頼む文が作れないときは`prompt`。`prompt`の出来事は、作れなかった種類を`cause`に持つ（頼む文の失敗のvariantの名、層の物の表を足せないときは`layer_things`。2026-12-07から）。保存する理由は`prompt`のまま。頼む文の本文の後に、物ごとに番号と名とそれを描く層の番号を1行で並べた表（2026-12-08から。それまでは層ごとに1行で物の番号と名を示した。「## 層の物（読んで描くの構図と法則）」、英語は「## The things of the layers (read and draw's composition and laws)」）を足す（頼み直しの返事はその後に続く）。当ては文ごとに行う。組・交互・順に繰り返す文など一行に複数の層があるときは、変わる形の色の語だけを直す。色の語が無ければ形の名の前に足す。読み直して形の数、各形の色、色以外の意味がすべて予定どおりのときだけ採用し、濃さなど色以外の変更も必要なら元の行を残す。D4（濃さ）は複数の層がある行を候補から外し、残る候補が二層未満なら選べない。別々の文を関係で結んだだけなら外さない。一行一層で色だけが変わる文は、色の語をparserが読んだ原文の位置で書き換える（日本語の形容詞「〜い」は「名詞＋の」、英語は頭の大文字を保ち、組でも単独でも直前の a・an を色に合わせる。書き換えた文がその色と読めないときは印字し直す）。ほかの変わった文（巡り・推移・薄れ・襲・大きさ）は数の書き方つきで印字し直す（襲の下の色の文が前）。地は背景の文を印字し直し、背景の文が無ければ比の文の次に足す。変えない文は一字も変えない。当てたDDLが選んだ地と層ごとの色と薄れにcompileされ、直す行が増えないときだけ確定し、そうでなければ配色の前のDDLを確定する。層を変える答えを一つも書き戻せず、地も変わらなければ、配色前の指示書で確定し、`state: fallback`・`fallback: not_written` と記録する。変更不要の答え、地だけの変更、一部の行だけ書けた場合は、検査に通れば `used` とする。記録は`description_ddl.composition.colors`（`state`（`used`・`fallback`）、fallbackの理由、主の法則、法則、地、変えた行（`line`・`how`（`color_word`・`printed`・`ground`・`ground_added`）・`before`・`after`））。書き換えた文の物の番号は元の文のものを引き継ぐ。2026-12-30から、組と繰り返しの部品も描かれた文の番号に揃える。情景の語はその文が描く全図形の色を集め、物の語は雛形の色を比べる。物の語を塗り替えるときは、文の引数または定義から読んだ元の主色だけを替える。地を替えたときだけ、背景の文だけを替えた文書も組み立て、配色が触れない層をその楽譜と比べる。配色が薄れを指定しないときは元の薄れを保ち、襲の下敷きにも上と同じ薄れを書く。
- 構図と法則のServer・Web（2026-10-26）: runの選択肢`composition`（`off`・`on`。`POST /api/pipeline/variations`・記述のfork・`/api/paint`・`inku-cli --composition`）。描き方が`read_and_draw`で`on`のときだけ、hostは`authoring`と`generate_from_description`に`composition: {"mode": "on"}`を足す。`off`と今の流れでは欄を書かない。省くと親の作品の`host_options`を引き継ぐので、親から描く子は親の切り替えで描く。`compose_description`は描画モデル（`stage1_model`）で画像なしで送り、答えの上限は書く回と同じ16384 token（2026-11-27 に 8192 から拡大）、記録の段は`read_and_draw`。頼む文のタブは`description_composition`で、送った入力も残す。記録`description_ddl.composition`は作品の保存の文脈にそのまま入る。Webは記述タブとバッチの`次に描く条件`で、`言葉で描く`のとき`通す段`に`構図・法則・配色`の切り替えを出す（出荷時既定は `on`、`release-defaults.json`。`型で描く`では常時オン）。タブごとの既定を利用者設定に保存し、作品を開くとその作品の要求の記録に合わせる。バッチの続きの条件にも入る。進みは読みの後に「構図と法則を決めています…」（聞き直しは「構図と法則を決め直しています…」）。生成の情報の「構図と法則」の節は、状態、命題、画の型、主の法則と法則、最後の測りの状態の数、理由、物、法則が決めた目標の言葉、合わなかった組、カード、文ごとの物（折りたたみ）を示す。Serverは読んで描くの設定`description_ddl`に`colors: true`を常に書くので、構図と法則を使った実行は確定の前に配色を選ぶ（作者の選んだ「ありの中で常に行う」。切り替えは無い。構図なし・今の流れ・画像・DDLは変わらない）。親から描く子も同じ設定で描く。`choose_colors`は今の流れの配色と同じく描画モデル（`stage1_model`）で送り、記録の段と頼む文のタブは今の流れと同じ`colors`。進みは「配色の選択中…」。生成の情報の「構図と法則」の節の「配色」は、状態（使えなかった理由を含む）、主の法則と法則（今の配色と同じ記号）、地、変えた文の数と書き方、変えた文の前後（折りたたみ）を示す。

### 12.7 第二段階（補完）と決定的な構造化

補完案の句は言葉も数字も承認を通す。引用内を `numeric_range_outside_words` で検査しない。補完の穴があれば補完、承認、CAS保存の後に対象を取り直し、置き手、描画の順とする。却下か案なしなら編集に戻り置き手を呼ばない。置き手の数字には承認を挟まない。

補完のLLMは、保存済み可視DDLにcompilerが明示したknown holeがある場合だけ、範囲を限定したpatch候補を返す。要求は共通pipelineが自動で作り、採用には作者承認と可視DDLのCAS保存を必要とする。LLMはScoreを出力しない。Lock検証済みtyped meaningからScoreへの構造化は共有lowererが一度だけ行い、色、素材、数量、運動、配置path、回転、canvas、明示relationを保つ。

回復可能な不成立は、旧Stop／OmitAndContinue入力にかかわらず、最小のfieldまたは実行単位を診断付きで省略して独立した描画を続ける。届かない意味を別のScore fieldへ補正せず、元ownerと順序を保つ。描画単位の全省略やintegrity失敗は停止し、完全成功、省略付き成功、停止を区別する。形の無い文（形の語のheadが無い文。面・道具・揺らぎの語を形のように書いた文や、動作・位置・向きが結ぶ形の無い文）は、その文の中にそれを抱える穴・衝突・止める診断が無いとき、この実行単位になる。ほかの文の問題は関わらない（DDL engine 89。それまでは、作品のどこかに一つでも問題があると名指さなかった）。compilerはその文を範囲つきの止める診断（`missing_entity_head`・`missing_action_entity`・`missing_position_entity`・`missing_layout_direction_entity`）で一文に一度名指し（形の語が無い事を、結ぶ形の無い動作・位置・向きより先に言う）、その文を省いて残りを描く（DDL engine 71）。それまでは、穴・衝突・ほかの止める診断が無いと、文書全体が範囲の無い`missing_canonical_semantic_identity`で止まっていた。この止まりは、compilerが名指せない不完全さにだけ残る。

歳時記 v4 までの作品で作者が明示したかたむき（v5 では数値の角度に書き換わる）は、元meaningとtag付き`composition_seed`、logical occurrence、angle identityに束縛した共通resolverで、direct instructionとflat Macro Emitから一度だけ`Score.rotation`へ届く。共有lowererはrender seed、source spellingをこの選択へ混ぜない。

### 12.7.1 共有authoring state machine

言葉付きの範囲は引用の有無にかかわらず§12.17の置き手が扱う。`words_changed` と `placement_unplaced` は補完の穴にしない。

共有Rustは、authoringをversion付きsnapshotへの決定的なcommandとして扱う。通常Server／WebとAndroid経路はこのsnapshotとhostへ接続する。Coreは次のsnapshot、進行event、最大1個の`EffectAction`を返し、hostはLLM呼出またはvisible normalized DDLの保存だけを実行して、action identityをechoするtyped `EffectResult`を返す。Provider transportは一つのactionにつき一回だけ呼び、再試行の要否と次actionはcoreが決める。古いsequence、異なるdigest、遅れて届いたresultを状態へ適用せず、hostの成功をcoreが先取りして主張しない。

`INKU_DEVELOPER_MODE`時だけ、authoring requestはstrict booleanの`developer_disable_llm_retries`・`developer_capture_provider_io`・`developer_colors_stage`を独立に指定できる。1つ目はcatalog、型を埋める工程、hole completionのcore policyを各`max_attempts: 1`へ限定し、transport retryだけでなくcompiler rejection feedbackの再要求も止める。2つ目はproviderへ送る前にowner/execution/action単位のprivate durable recordを作成できた場合だけ送信し、実送信JSON body、provider ID/model/action tag、HTTP status、受信raw body、timeout、usage、elapsedとoutcomeを記録する。responseが途中で切れた又はsize上限で切り詰められた時はpartial/incompleteを明示する。record作成失敗なら送信せず、送信後の記録失敗もcompleteとは表示しない。rawは通常history、public view、logへ入れず、developer modeの同じownerだけが`/api/pipeline/executions/{execution_id}/provider-observations`で読む。URL、header、credential、connection config、exception textはrecordしない。3つ目は、設定に配色の段（§12.6.5）の無い実行にも、作品の描きの種と絵具の名とともにその段を持たせる（配色の段は既定なので、保存した設定に段の無い作品の子に使う）。developer mode外の有効化要求は拒否し、通常requestのretry、prompt、描画意味は変えない。

ChatGPT の失敗時は本文記録の設定にかかわらず、送信ごとに core の診断コード、安全な形式の provider 報告コード、HTTP status、param、request ID、読み取れた SSE 通知数、最後の通知種別を記録する。予期しない tool の診断には安全な tool 形状も含む。対応する作品状態と `provider-observations` で診断を確認できる。本文の閲覧には本文記録の設定が必要である。失敗分類と次の処理は既存の規則に従う。

Serverは、写生、型を埋める工程（作品計画）、構図の読み、法則の段、配色の段、hole completion（補完）、読んで描くの4段（`reading`・`description_composition`・`description_ddl`・`description_review`）、作品名生成（`title`）、色カタログ読み取り（`catalog_reading`）、色カタログ選択（`catalog`）、および画像から書く3段（`image_catalog`・`image_ddl`・`image_review`）の計16段について、providerへ送ったsystem promptをdeveloper modeに関係なく実行のcontextへ残す。各段の最後の送信（再試行ではcompilerの指摘を含む最後の送信）だけを、prompt ID・digest・言語・試行番号とともに保つ。写生・構図の読み・法則の段・配色の段（2026-10-13 作者の指示。法則の段と配色の段は2026-10-20から）、記述からの色カタログ読み取り・選択（`catalog_reading`・`catalog`）・作品名生成（`title`）、読んで描くの読みと構図（`reading`・`description_composition`）、および画像から書く3段（2026-10-26から、§12.6.6。画像は残さず文だけを残す）は、送ったメッセージも保つ。所有者だけが`/api/pipeline/variations/{variation_id}/system-prompts`で読み、Webの生成情報のプロンプトタブは表示中の作品について、`catalog_reading`・`catalog`・`title`・`image_catalog`・`image_ddl`・`image_review`・`sketch`・`reading`・`description_composition`・`description_ddl`・`description_review`・`stage1`・`composition`・`laws`・`colors`・`stage2` の順にこれを表示する。色カタログの選択は記述から色カタログを選んだ作品に、画像の3つは画像から書いた作品に出すので、それより前のそうした作品では記録が無いと示す。応答の`stages`はその実行が記録した段の一覧で、一覧にある段でmodelを呼ばなかったものはnull、一覧に無い段（2026-10-13より前の実行の写生と構図の読み、2026-10-20より前の実行の法則の段と配色の段）は記録の前として示す。この記録より前の実行は`recorded: false`として返す。現在のpromptから組み立て直したものを送った記録として示さない。記録は描画の意味、retry、promptを変えない。

実行中のviewは、modelの呼出し（写生、色カタログ選択、型を埋める工程、構図の読み、法則の段、配色の段、hole補完）を待つ間、`provider_attempt`を持つ。効果の種類（`action`）、1始まりの試行番号（`attempt`）、その段の再試行の方針の上限（`max_attempts`）、その試行の待ちと制限時間（`delay_ms`・`timeout_ms`、10進の文字列）は、共有coreが保存済みsnapshotから返す。hostは段と方針の対応を写さない。coreは時計を持たないので、Serverが自分で試行を始めたときだけ、始めた時刻に待ちと制限時間を足した締切`deadline_at`（epoch ms）を加える。再起動の前に始まった試行には付けない。`timeout_ms`はhostがその試行に置く締切である。hostが届けた答えは、hostの測った時間が`timeout_ms`を少し超えていても、実行の総予算の中なら読む（2026-11-07、I-733。それまでは、その答えを捨てて送り直していた）。Webの実行中の表示は、1回目を「応答待ち（1/4回目）」、2回目以降を「再試行中（2/4回目）」と示し、timeoutした1回目を遅い応答と見分けられるようにする。構図の読みの試行（`action`が`read_composition`）の間は、段の名を「構図の読み中…」とする（2026-10-13。読みは型を埋める工程の後、指示書のcommitの前に走り、層の合図を持たないので、前の段の名のまま待っていた）。法則の段の試行（`action`が`choose_laws`。構図の後、commitの前）の間は「法則の選択中…」、配色の段の試行（`action`が`choose_colors`。法則の段の後）の間は「配色の選択中…」とする（2026-10-20）。ほかの試行では段の名を変えない。

保存済みsnapshotの読み取り`run_progress`（Pythonでは`pipeline_run_progress`）は、実行中のproviderまたはhost effectを`current`、終わった段を順序付きの`finished`として返す。各段はaction・outcome（`ready`／`fallback`／`retried`）と構造化されたfactsを持ち、文やtoken数は含まない。実行が終わるか作者の操作を待つとき`current`はnull。読めないsnapshotは`invalid_snapshot`。完了記録を持たない古いsnapshotからは、記録されていない過去の段を推測しない。最後の描画は同期的な`Render`入力であり、保存された待機effectはない。各stepの出力（`step_result`のpayload）も、そのstepが封じたsnapshotの`run_progress`と`provider_attempt`を同名の欄として持つ（2026-11-07、I-732）。hostは出力を受けた後にsnapshotを読み戻して別の呼び出しを重ねない。単独の`run_progress`・`pipeline_run_progress`と`provider_attempt`・`pipeline_provider_attempt`は、保存済みsnapshotを読むために残り、値は同じである。

各 step の `step_result` の payload は、既存の `result`・`run_progress`・`provider_attempt` のほかに `view`・`next`・`render_invalidated` を持つ。`view` は段、稼働・取り消し・記録・再開の状態、停止理由と原因、承認案、通らなかった穴と写生の結果を返す。`next` は送信・中断送信の取り消し・commit・画像レビューの描画・演奏・作者待ち・終了・停止を区別し、必要な画像の SHA-256 と commit の内容を示す。`render_invalidated` は前の演奏をこの step が無効にするかを示し、失敗した作品でも無効にする。穴の原文は全文を返し、Server は保存の時だけ自分の上限を適用する。画像からの DDL 書き込みが `image_ddl_failed` または `image_ddl_undrawable` の時の `message_key` は `imageDdlFailed`、`show_provider_cause` は false である。provider の失敗事実は保持できるが、その専用文には付けない。

`view.sketch.state` は写生の実行前・送信中には `pending` を返す。`supplemented`・`not_needed`・`fallback`・`off` は確定した結果であり、未決定の写生を `fallback` として示さない。`text` は写生の文が確定したときだけ入る。

共有 `saved_work` JSON の新しい action `step_svg_limited_v2` は `snapshot`（開始時は null、以後は snapshot の object または JSON 文字列）、`input`（通常の要求封筒の object または JSON 文字列）、`max_svg_bytes`（1〜33,554,432 の整数）を受け、`{outcome, envelope, svg}` を返す。`envelope` は通常の step 出力で、`svg` は成功時の SVG 文字列または null である。新入口の payload は `svg_refusal` も持ち、拒否でなければ null。最終 SVG の UTF-8 長が指定上限を越える時は `{reason: "svg_output_too_large", limit_bytes: 指定上限, measured: "final"}`、renderer の中間出力予算が尽きた時は同じ理由・指定上限と `measured: "intermediate"` を返す。拒否時は元 snapshot をそのまま返し、event・SVG は返さず、`view`・`next` は拒否を反映する。他の失敗は従来どおり error 封筒である。保存作品の再描画・画像レビューなど、上限を受ける他の描画口も core が最終 SVG の UTF-8 長を検査する。上限ちょうどは通し、最終長または中間出力予算の超過では SVG を返さず、`error: "svg_output_too_large"`、指定した `limit_bytes`、`measured: "final"` または `"intermediate"` と `message` を返す。上限を受けない描画口は変えない。復元時の `pipeline_view` は旧理由 `svg_too_large` も読む。

`saved_work` の `build` は、任意の `row_input` があれば `row_facts` に履歴に写す事実を返す。`row_input` は `host_options`・`performance_options`・`render_metadata` と、記述、入力の種類、段の時間と provider 使用量、plugin の有効・無効と名前、画像の来歴、親と種の事実を受ける。省略時は `row_facts: null`。結果には DDL、写生、言語とモデル、色・画面・種・資源制限、段の時間と使用量、診断、作品の plugin、variation と revision、render hash と description hash、系譜の種類を含む。行全体の壁時計時間と `ddl_source_origin` は含めない。作品の plugin 名は元の字形で診断へ渡す。画像の input と source_text は空である。

`read` が受け取る保存診断の `plugin_diagnostics` は配列か、schema が `inku.plugin-diagnostics.v1` の `plugins` 配列を持つ object とし、答えの `diagnostics` は配列に揃える。文脈の bytes は書き換えない。host 内の診断は host が `diagnostics` に渡す。

`saved_work` の `read` は任意の `derivation_kind` と親の `history` を受け、`inherit` に保存記録、config、render と親の選択・種・言語・色・作品名を返す。画像の DDL と来歴は記述を読み直す子には継がず、他の子には継ぐ。作品名は子の作者が新たに付けた名を優先する。種類を省いた時は `inherit: null`。`edit_decision` は実行中の作品に対し、親の config 全体と core の runtime options を比べ、本文を直したか全 options が同じなら同じ variation に commit し、それ以外は fork を返す。保存作品からの編集には使わない。

保存済み snapshot は既存の `saved_work` JSON の `pipeline_view` action で読み直す。入力の `snapshot` は snapshot の JSON object または JSON の文字列、`host_facts` は下表の object である。欄の省略・null は不明であり、host が保存していないことを知っている場合の false とは区別する。`svg_refusal` と `provider_failure` は、不在が確定なら false、存在するなら object、不明なら省略または null とする。拒否 object は限度など host が持つ情報を保つ。失敗 object は `stage`・`failure` と任意の `attempt`・`detail` などを持ち、停止した段と一致する時だけ通常の原因表示に使う。

| `host_facts` の欄と型 | host での読み替え |
|---|---|
| `send_mark`: boolean | 送信開始済みの印。Swift の `pendingProviderAction` の有無。Android・Server は移行後の保存印。印ありなら取り消しを求める |
| `svg_refusal`: false または object | Swift の `svgFailure` と上限、Android の `svg_output_failure` と上限、Server の `svg_refusal`。旧 `svg_too_large` は `svg_output_too_large` の理由として読む |
| `has_rendered`: boolean | 現在の snapshot の有効な画が手元にあるか。Swift の `rendered`、Android の `rendered_json`、Server の保存した rendered |
| `image_sha256_present`: 文字列配列 | 必要な画像のうち host が持つ SHA-256。配列なしは不明、空配列は画像なし。無い画像の取り消しは host が行う |
| `saved_revision`: boolean | 現在の execution・revision の作品が保存済みか |
| `provider_failure`: false または object | Swift の当該実行の失敗イベントと観測、Android・Server の `provider_failure`。不在が確定なら false |

step は host facts を入力に取らない。host の事実が不明な時、`view.needs` または `next.needs` は必要な欄の名を列挙する。次の動作の決定に必要な事実が不明なら、`next.kind` は `host_facts_required` とする。別の事実が不明でも次の動作を決められる時は、その動作を返し不明な欄を `needs` に残す。特に送信印が不明なら送信してよいと答えない。復元・再表示と穴の補完前の安全な演奏の判断では host が `pipeline_view` に事実を渡す。同じ snapshot と同じ事実では両方の確定済みの欄は一致する。

Server は provider へ送る前に、その execution の保存 context に送信印を原子的に書く。応答を適用する step と同時に印を消し、途中で Server が止まれば開き直しても送らず Web に取り消しを求める。印のない旧 execution は印なしとして読む。Server の実行 API は core の `view` と `next` も返し、Web は中断・承認・次の描画と通らなかった穴の表示に使う。穴の原文は全文を表示し、context に保存する控えだけ 8,192 文字に制限する。

Androidはinku serverを介さず、Kotlin hostからproviderと共有Rust JNIへ接続する。通常の記述、直接DDL、batch／demo、推敲とカメラの送出は同じ共有pipelineを使用する。カメラ画像の前処理と端末内local LLMはhostに残し、得られた記述を正規入口へ渡す（記述生成モデルにDDLを書かせる「DDL直接」モードは2026-09-25に廃止した）。カメラの非画像provenanceは補完承認や再開をまたいで保持する。写生は作者が選んだときだけ共有pipelineの`generate_sketch`で呼び、旧写生文を元記述の代わりに挿入しない。可視patchは通常描画画面に現在のDDLと変更案を示して承認を受ける。Apple クライアント（macOS および iOS / iPadOS の `InkuIOS`、`apple/`）も UniFFI を介して同じ共有コアに接続する（[`apple/SWIFT_SPEC.ja.md`](apple/SWIFT_SPEC.ja.md)）。

AndroidのRoomはv10からv11への移行で既存作品を保持したまま、origin／authority／sourceの原子保存、action ACK、opaque execution、履歴revisionの不変contextを追加した（以降の移行と現行のv18は§22を参照）。同じexecutionの保存再開は同じ演奏の履歴を重複作成しない。保存済みScoreの再演奏も元の短いDDLと当該revisionのauthorityを保持し、独立して保存した資源予算で検証する。新作用紙のIDと整数比は共有Rustの11形式を正本とする。Android専用だった`pixel9_landscape_safe`は端末の表示余白へ移し、旧作品の9:5比率と保存画像は保持する。旧端末設定からの新作用紙選択は既定の`square`とし、9:5を16:9へ別名化しない。

Variationの作成元は`stage1_generated`または`user_authored_ddl`として不変に保存し、authoring authorityは`description_authoritative`、`ddl_authoritative`、`legacy_unknown`のいずれかを単調に進める。記述から生成したvariationで、ユーザーがexact source bytesの変わるDDLを初めて確定するとDDL authorityへlockされる。同一bytesの確定はlockせず、確定後に以前のbytesへ戻しても記述authorityへ戻らない。Direct DDLは最初からDDL authorityである。すべての変更はdecimal-string revisionのcompare-and-set proposalであり、hostの一致するatomic save acknowledgmentを受け取るまでactive authorityとsourceを変えない。既存historyは`legacy_unknown`の由来を本文から推測せず、表示と保存済みSVGによる再演を維持する。旧DDLの変更は`user_authored_ddl`／`ddl_authoritative`、旧記述からの再生成は`stage1_generated`／`description_authoritative`の新variationへforkし、元historyと新旧関係を保存して元行を変更しない。共有pipelineで保存した過去の演奏を選んだ場合も、そのhistoryのsource、revision、seed、catalog、資源上限、definition lockを正とし、同じvariationの最新状態へ置き換えない。新しい演奏はraw compact Scoreとauthority revisionをhistory linkで結び、その時点のconfigとhost contextをfork用sidecarとして保存する。Sidecarのrevision／source digestがhistory linkと一致しなければforkを停止し、最新snapshotから推測しない。Core snapshot configは一つのvariation内で不変に保ち、既存variationから記述を生成し直す通常UI操作は、現在選択中のoptionsを渡した新variation／new editionとして保存する。

系譜からの編集はhistory rowのownerを判別して対応するlinked forkを選び、旧forkを更新も置換もせず保持する。記述からのfork（`/variations/{id}/fork-description`）の元が最初の保存の前に止めたvariationなら、それを親にせず、その親（それも保存前なら、さらにその親）を親にし、親が無ければ親の無い新しいvariationとして始める（2026-10-13）。止めたvariationは保存したauthorityを持たないので、親にするとforkの最初の保存が断られ、Stage 1の送りを使った後に描画が止まっていた。Activeな`/executions/{id}/author-ddl`はsource、revision、optionsを受ける。同じ設定でsourceが変わる場合はrecord metadataを保存し、既存のCAS、origin、DDL authority lockを保つ。canvas／wildなど設定が変わる場合は、元のsource・config・authorityを変えず親関係を持つDDL authorityのdirect-DDL variationを新設する。sourceが不変でrecord metadataだけが変わる場合も既存resultを捨てずnew editionとして保存する。history sidecar v2はcoreの4診断、renderer診断、`resource_execution`を当該revision／sourceに不変保存し、通常の履歴表示へ戻す。v1には診断記録がない。sidecarが壊れていてもその作品だけにwarningを示し、保存DDL、Score、SVGの表示を続け、latestの推測や再compileをしない。

DDL authorityのvariationの作品、`ddl_edit`で保存した作品、絵の中の物を手で動かした作品（辺に`moves`を持つ`layout_change`。保存条件の無い作品でも固定になり、親を完全に削除しても`moves`は残す）、画像から書いた作品（`image_ddl`を持つ作品。記述が無く、DDLが作品を決める。§12.6.6）、およびそれらから記述を読み直さない派生（タッチ、配置、色、再描画、はめ込み、廃止した変奏など）で作った作品を「記述固定」とし、history itemと系譜nodeの`description_locked`で示す。作品を完全に削除しても、残る作品の固定は変わらない。削除で判定が変わる作品のうち、削除した作品に最も近い物の辺の metadata に、固定だったかどうかの印 `description_locked` を残し、辺の親が削除済みの間だけ読む（2026-12-25、Server・Android・Apple）。Apple で保存条件が無く判定できない作品（画面では固定として扱う）は、Server の答えを基準にする。残る作品へ来る辺には、ほかに、その作品を作った `moves` と、その作品の法則の記録（`laws_layers`・`laws_basis`）だけを残す（Server・Android・Apple）。Server と Android では、削除した作品の variation は、ほかの作品も実行も使わず、保存の後に書き進めてもいなければ、描いた時の実行の記録ごと消す。そこから作った variation が残る間は行だけを残し、記述と指示書の文は空にする（2026-12-25 作者）。Android は、前に削除して残っていた分も起動時の片付けで同じにする。Apple は variation の行を持たず、作品の文は作品と一緒に消え、実行の記録が持つ文は、その実行が保存した最後の作品と一緒に消える。Android と Apple では、1 つの実行が保存した作品を別々に消しても、順によらず同じである。Apple では、絵を保存した後に補完が失敗した、見送られた、または承認を待つ実行も消す。保存の後に取り消した実行（途中で止めた、アプリが落ちて次の起動で取り消した、送信の前の検査で断った）は、記述と指示書の文が、その実行が保存した作品のどれかと同じなら消す。保存の後に記述か指示書を書き進めた実行と、まだ保存していない絵を持つ実行は残す。Apple も、前に削除して残っていた分を、起動時に同じ判定で片付ける。残した実行でも、消した作品の保存の記録からは文を消す。記述を読み直す派生（`reinterpretation`、`description_edit`、`composition_form_change`、`sketch_grain_change`、`model_comparison`、`language_comparison`、`canvas_aspect_change`）で作った作品は固定しない。`replay`は派生の種別でなくDDLで判定する。親とDDLが違う`replay`は記述を読み直した描き直し（記述タブで記述を変えずに描いた作品は`replay`として保存されてきた）として固定せず、親とDDLが同じ`replay`はDDLを編集せずに描き直したものとして、自分のvariationがDDL authorityでも親が固定のときだけ固定する。記述固定の作品を親とする記述からの描き直しは、`/api/paint`・`/api/paint/stream`、記述を読み直す派生の`POST /api/history`、記述を書き換えた、または構図の形を変更するpipelineのforkのいずれも409 `description_locked`で断る。記述をそのまま使う新しいvariationへのforkだけを記述へ戻る道として残す。Webは記述タブを固定の表示にして描画を明示のforkに置き換え、記述を読み直す操作を理由付きで押せなくする。削除したAI自律推敲の法則の手（`laws_change`）とまとまりの手（`chunk_move`）の子は、保存したDDLから描いた子なので、今も固定である（「削除した自律推敲の記録」を参照）。

型を埋める工程のtyped requestは、Saijikiから導出した有限語彙、解決済みcatalog/canvas identityと、§4.5で選んだ語の短い説明を持ち、応答schemaは§12.6の下絵だけを許し、LLMが可視DDLの文字列を直接書くことはない。保存済みvisible DDLのparseが補完可能なknown holeを検出したら、共通pipelineが補完要求を自動で作る。別のユーザー補完操作は要求せず、holeがなければ補完のLLMを呼ばない。ただし§12.8の型を埋める工程の候補の残部採用では追加LLM要求を始めず、保存ACK後に決定的な残部配送へ進む。有限文法外の語を含むclauseでも、compilerがexactな描画head、ground、またはbackground anchorとclause境界を確定できる場合は、そのclauseだけをknown holeにできる。Exactな境界を持たないUnknown、conflict、integrityエラーは補完対象にしない。後続の継続clauseがpatch可能な上流holeだけを原因として未確定なら、その継続診断はpatch後の再compileまで保留し、後続clause自体を書換え対象へ広げない。

Hole補完の要求には、対象の原文、確定済みtyped fact、有限Saijiki語彙と受理構文を渡す。未認識語句も原文へ残し、compilerが依存を確定した参照先等は必要な範囲だけ読取り専用の文脈として渡せる。読む範囲と編集可能範囲を分け、description、無関係なclause、Score、renderer指示、思考過程は渡さない。複数の色や道具だけから交互配置・順序・数量分配を発明せず、表現できない意味を最も近い別の意味へ変更しない。

この補完は語順、用語の出現位置や組合せ、自然な言い換えの揺らぎを既存文法へ正規化するためのものであり、表層の語や位置を逐語的に固定しない。位置を言う穴は、作者の言葉を一字も変えずに「」で囲んで残し、その直後の括弧に点・範囲・二点を数で書く（補完の指示文 v7。DDL 33。例「川辺」（横0〜1、縦2/3〜1）に。2026-10-06 作者の判断、A1）。数は画面に対する割合で、各軸の3等分を目安にし、言葉から数への対応表は持たない。範囲は横と縦の両方を書かせ（片方だけでは読めない）、狭めない軸は0〜1とさせる。線や列の向きは二点、それ以外の回転は度、寸法は数で書かせ、関係の言葉も位置の言葉に含める（鏡写しだけは関係として書ける）。要求の各穴には、compilerが読めなかった語（`unread`）を添える。引用の中の言葉は読まれないので、`unread`でも直させず、そこに残して数を足させる。位置語の範囲の表は指示文に示さず、引用の中の言葉と括弧の数の範囲は照らさない（歳時記 v4 までは、範囲を持つ位置語と数の範囲を照らし、外れた案を`numeric_range_outside_words`で断った。v5 に位置語は無く、この検査は無い）。元の節に既にある範囲（同じ言葉と数）を消す・動かす案は従来どおり断る。照合は補完の案だけに行い、作者や構図が書いた範囲とcompilerの読みは変えない。前の形の周り・周囲・等間隔など前の形との並び方は書けないものとして`unresolved/unsupported`を返させる。検査が案を一つでも断ったときは、穴ごとの前回の結果（通った案・断った案と理由のcode・書けない理由と、断った案をその穴に入れて組み直したときに読めなかった語`unread`）を`completion_feedback`として添え、同じ穴の全部をもう一度だけ頼む。前回通った案は、2回目の答えにかかわらずそのまま使う。問い直しは同じ段の試行の予算（試行数と時間）を使い、予算が無ければ1回目の結果のままとする。2回目の結果が最終で、書けないとだけ答えたときは問い直さない。保存済みのv3〜v6の要求の応答はv7と同じに読む。

補完の理由の表示（Web・Android、2026-10-06 作者の判断、A1）: 補完が止まったとき（`hole_completion_failed`・`hole_completion_context_limit`）と、承認の画面で一部の穴が補えなかったとき、穴ごとに、その穴の原文（検査の結果の`source`、作者の指示書の字句でモデルの文ではない）と、補えなかった理由を平易な文で示す。理由の文は次のとおり（日本語／英語）。`established_fact_changed`「元の文で読めた語（位置・個数・色・形・動作など）が案で消えた」／"The proposal lost a word read in the original sentence (a place, count, colour, shape, action, …)."、`owner_association_changed`「語と形の結びつきが案で変わった」／"The proposal changed which shape a word belongs to."、`target_unresolved`「案にも読めない語が残り、描ける文にならなかった」／"The proposal still had words that could not be read, so it could not be drawn."、`new_diagnostic`「案に新しい読めない語句が入った」／"The proposal added a phrase that could not be read."、`numeric_range_outside_words`「数の範囲が、括弧の前の位置の語の範囲から外れた」／"The numeric range fell outside the place word before the parenthesis."、`range_words_not_kept`「言葉を直した範囲の、括弧の前の言葉か範囲の形が案で変わった」／"The proposal changed the edited words before the parenthesis, or the form of the range."（この2つは今の core は出さない。歳時記 v4 までの記録の表示用に残す）、`dependency_rejected`・`dependency_unresolved`「一緒に直す別の文が補えなかった」／"Another sentence that has to be fixed with it could not be completed."、`outside_explicit_changed`「案が穴の外の書いた内容を変えた」／"The proposal changed what is written outside the gap."、`schema_violation`「モデルの答えが読めなかった」／"The model's answer could not be read."、書けないという答えの`unsupported`「今の文法では書けないと答えた」／"The model answered that the current grammar cannot write it."、`ambiguous`「意味を一つに決められないと答えた」／"The model answered that the meaning cannot be decided."、`context_limit`「文脈が長すぎて補えなかった」／"The context was too long to complete."。ほかのcodeは「検査で断られた（code）」／"Refused by the check (code)."とcodeを添える。通った穴は理由を出さない。問い直しの試行（`provider_attempt`の`asked_again`）では、実行中の表示を通信の再試行と分け、「断られた案を理由を添えて問い直し中（2/4回目）」／"Asking again with the reasons the proposal was refused (2/4)"とする。Serverは検査の結果の`source`を作者の字句として応答へ渡し、画面はモデルの文を出さない（断った案は実行の記録にデータとしてだけ残る。下の候補の検査を参照）。既存機能で描画できない箇所は未対応診断を表示・記録し、残りを可能な限り描画する。補完のために新文法、Score型、描画機能を追加する契約ではない。

案にそのまま残らない語（Web・macOS・Android、2026-11-04 作者の選択「承認の所で知らせる」、I-695）: 共有coreは補完の承認待ちの段（`awaiting_patch_approval`）と出来事`visible_patch_proposed`に、欄`unread_words_not_kept`（`[{"hole_id", "words"}]`）を添える。編集ごとに、元のcompileでその編集の範囲にあった読めなかった語（`unread_words`）のうち、案の置き換えの文に同じ字で現れない語を原文の順に入れる。拾う語の無い編集は入れず、全体が空なら欄を出さない。正しい言い換え（「ちっちゃい」→「小さい」）も拾われる。各アプリは採用の所（元のDDLと案の並びの下、採用・却下のボタンの上）に、見出し「案にそのまま残らない語」（英語 "Words not kept as written"）と説明の文、語を「、」（英語は", "）でつないで示す。採用・却下と承認の照合は変えず、この欄で案を拒まない。

言葉付き範囲の控え。旧 `completion_ranges` も§12.17の照合に使う。数字を保って言葉だけを直すと、描画モデルに `place_words` を一度頼む。範囲の数字だけを書き直し、承認は求めない。通常の穴もある場合は、まずその穴だけを補完し、承認後に置き手へ送る。数字を直した範囲と控えのない範囲は書かれた数字で描く。補完の頼む文は v7 とし、v6 の答えも読める。`range_words_not_kept` は過去の記録の表示に限る。

描画headまたはrelationを含む補完要求には、既存の修飾語・数量・動作・位置の結合構文を短く示し、語の種類と確定したownerの役割を区別する。未結合語彙の役割は原文の文脈から判断し、確定bindingの不在だけを明示意味の削除や推測の根拠にしない。位置指定のないscatterの分布領域は既定でcanvas寸法となり、そのextentだけを重複して述べる表現は受理構文へまとめられるが、明示された領域や位置を既定と同一視しない。固定参照句は既存Saijiki assetから要求言語で投影する。未知の参照表現にはrelation factがまだない場合もあるため、そのfactの認識だけを案内の前提にしない。新しいalias、文法、応答fieldは追加せず、確定fact・owner・数量・診断の検証を維持する。

動作ownerが曖昧な未解釈句で、属性・数量・動作等を一切持たない暫定primitive headは、必ずしも新たな描画対象ではない。group・sequence・continuation・fill targetや既存参照を持たない範囲では、候補の型付きPreviousOne参照が編集範囲外の同じprimitiveを持つ先行対象へ解決された場合に限り、その語彙を参照先として保全できる。参照一件を複数headの保全へ重複使用せず、確定owner・数量・範囲外の意味と診断・承認/CASは従来どおり検証する。既存の有効なangleとlayout_directionを交換する許可ではない。

描画head・数量・関係・修飾語のownerを持たない独立の地／背景句は、他の未解決描画句と分けて候補を検証できる。同じ種類の支持句は一単位に保ち、候補にも同じsupport ownerだけを要求して描画対象の新設を拒否する。参照先のsource順ordinalを変えず、確定factと範囲外診断の保全、採用候補全体の再compileを維持する。未知の描画句同士をこの例外で分割しない。

単独primitiveのhead・actionが同一clause内で確定し、countが明示結合済み、または認識済み数値・未解決診断を持たず未指定のままで、group・sequence・continuation・fill targetを持たない単純な参照namespaceでは、その句の言い換えも個別に検証できる。候補を再compileし、全instructionのsource順head identity・count（未指定状態も含む）・actionが不変で、修正対象が外向きの参照依存を持たないことを追加確認する。未結合の数値や質的数量の診断を数量省略とみなさず、既定countを推測して補完しない。後続の未解決参照だけを理由に先行ownerの修復を拒否しない。依存構造が不明な単位はまとめたままにし、確定fact／owner／範囲外診断の既存検証と採用候補全体の再compileを省略しない。

新しい応答は、要求内で有効な短い対象IDごとに修正候補または未解決理由を一件返す。共有RustはIDの完全一致・重複・欠落を検査し、保存済み要求とcompiler lockから実hole ID、許可span、range digest、base source digestを復元する。許可spanは文末の区切り（`。` `.` `！` `!` `？` `?`）の前で終わるので、原文でspanの直後が区切りのとき、候補の末尾の区切りは共有Rustが落としてから当てる（2026-10-13。候補も文を閉じると「…散らす。。」のように区切りが重なっていた）。落とすと空白だけになる候補は、そのまま検証する。Providerにhashやbyte位置を再生成させず、Python／Kotlin hostに意味の補修を置かない。非同期応答のaction identity、revision、compiler lockとCASの検証は維持する。

Providerのpatchは候補にすぎない。共有compilerは再compile時に確定済みfactと、そのfactが結び付いていた対象を保つかを検査し、対象の解決を確認する。原文に含まれる未認識表現の同義性すべてを機械的に証明するものではなく、解釈結果は可視DDLとして作者へ提示する。独立性を証明できた単位だけを部分採用の候補にでき、同じ総数・group・参照関係等に依存する単位や独立性不明の単位を推測で分割しない。採用候補の組合せも全体を再compileして範囲外の意味と診断を照合する。作者の明示承認時にbaseへ再検証し、sourceと次authorityを1個のCAS save actionとしてhostへ渡す。一致するsave acknowledgmentの後だけ保存されたvisible bytesを再parseし、残ったholeの自動再送は行わない。未解決・不採用の対象と、安全な理由コードと、モデルの案の本文を保持する（2026-12-07 の作者の決定。以前は安全なコードだけを持ち、断った案が悪かったのか、書けない穴だったのかを後から切り分けられなかった）。検査の穴ごとの結果（`hole_completion_check.results[i]` と event `hole_completion_checked`）は、検査した案を`replacement`に持ち、問い直しの2回目では、1回目に断った案と理由を`earlier_replacement`・`earlier_reason`に持つ。案の無い穴はどちらも持たない。案はデータとして持ち、送り直さない。viewの`hole_completion_issues`は不採用・未解決の穴の項にそれを載せる。Serverの`hole_completion_check`は本文を8192字までで切り、`earlier_reason`は安全なコードだけを残し、ほかの欄は捨て、案をログには書かない。作品の持ち主が実行の記録のAPI（`GET /api/pipeline/variations/{id}`）で読む。画面には出さない。送り受けの本文全体は、今までどおり開発者モードの観測の記録だけに置く。現在の安全なScore／SVGを失わず、部分採用を全hole解決と扱わない。

Transcript replayはcommandと最終effect resultの入力envelopeだけから同じsnapshotと出力を再構成し、出力専用の進行eventやhost effectを再入力しない。二つのowned byte bufferからなる入口は、空または直前snapshotのUTF-8 JSON bytesとinput envelope bytesを受け、outputまたはstable errorのJSON bytesを返す。共有bindingはこの`Vec<u8>, Vec<u8> -> Vec<u8>`、binding／protocol版、およびcanvas・palette・Macro catalog・型を埋める工程の語彙projection・保存Score再演の共有入口を公開する。Python／JNI adapterに意味分岐を複製しない。Panicはplatform例外文ではなくstableな`internal_invariant` error envelopeへ閉じる。envelopeを返さないほかの入口も、core内部のpanicでhostのprocessを止めない（2026-11-06）。Python wheelの全ての関数はpanicを`RuntimeError`として投げ、JNIはJavaの例外が既に投げられている間は重ねて投げない。UniFFIの文字列を返す`description_hash`・`description_without_labels`・`description_label_spans`・`ddl_title_lines`・`without_ddl_title_lines`・`description_source_labels`はpanicを`CoreCallFailure.internalInvariant`として投げ（Swiftではthrows）、答えが無いことのある5つの関数（`render_hash`・`canonical_json`など）はpanicを答えの無いこと（nil）として返す。通常の答えは変わらない。共有coreがprovider応答やhost入力のJSONを読むとき、配列とobjectの入れ子が128段を超える文書は読めない文書として断る（2026-11-06。それまでは深い入れ子でprocessがstack overflowで落ちた）。保存Score再演の入口は、描画を断るとき`{"error": code, "message": reason}`を返す。codeは`invalid_saved_performance`（読めない、または認可できない入力）、`resource_authority`、`performance_stopped`、`invalid_score`、`mark_too_large`、`output_too_large`、`non_finite_value`のいずれかで、panicは`internal_invariant`になる。messageはcoreの理由をログのために渡すもので、protocolではない。

通常Webと`/api/interpret`、`/api/compose`、`/api/paint`、`/api/paint/stream`は同じ共有pipeline serviceを使い、11形式のcanvasは共有registryを正本とする。Androidの通常UIは`InkuRepository`、`AndroidWorkPipeline`、JNIを通って同じ共有Rustへ到達する。カメラの写真は記述を経て通常の指示書を書く工程へ渡る。履歴に送信promptを保存していない場合は、旧promptを再構成して送信履歴と扱わない。

通常履歴を選んだ後の記述生成・DDL描画は、同じhistoryの判別が完了してから対応するforkへ進む。判別中・失敗・選択の失効を新規作品と扱わず、元記述・保存時設定・親関係の継承を保つ。待機中に取り消した操作や別の作品へ切り替える前の操作を、後から開始しない。

### 12.8 エラー回復戦略

Server の pipeline では、写生・構図・法則・色と型を埋める工程の retry 予算は既定で1回300秒・合計540秒とし、`INKU_LLM_STAGE1_ATTEMPT_TIMEOUT_SECONDS` と `INKU_LLM_STAGE1_TOTAL_TIMEOUT_SECONDS` で変えられる。カタログと穴埋めの予算はそれぞれ既定で1回・合計とも120秒で、`INKU_LLM_REQUEST_TIMEOUT_SECONDS` を使う。プロバイダーの送信待ち時間も工程の期限に含まれる。デモの指示と Vision の送信は、待機と応答の受信を含む全体に同じ期限を適用し、応答本文は 32 MB を上限とする。

各 LLM 段のretry判断は、callerが明示した`max_attempts`と`total_timeout_ms`の範囲内だけで行う。Transport failureと空・短すぎる・schema不適合の応答は、その有限budget内で次のattemptを消費できるが、provider rejectionとgeneric semantic failureは終端である。提供元の出力上限で切れた描画の応答は、形が揃って見えても答えとして使わず、応答を読めない失敗として扱う（§12.5）。Budgetを使い切った後は別モデルへ切り替えず、決定的フォールバックで有限に完了するか、明示的に失敗する。フォールバックは DDL の明示要素を配達するための互換経路であって、新しい内容を補う経路ではない。

共有compilerがcore生成の型を埋める工程の候補を可視commit前に完全採用できない場合、coreは型を埋める工程の予算（`stage1_retry`）の`max_attempts`と`total_timeout_ms`の残りを再正規化に使える。同じ型を埋める送信とresponse schemaへ、元の記述、未採用DDL、compilerのreason、source span、spanがある場合は対応する原文断片からなる有限projectionを渡し、完全な置換DDLを要求する。このfeedbackはpayloadを変えるため、再正規化は新しいrequest digestを持つnew logical actionである。Transport retryと再正規化actionは同じ有限の型を埋める工程の予算を消費する。再正規化中の候補はdurable execution replay用のrequest contextへ保持し、通常の完全採用候補または下記の条件付き残部採用だけをvisible DDL commitへ進める。

再正規化の予算を使い切った候補でも、既存compilerのsealed execution projectionとlowering・資源検査により描画可能な残部が成立する場合は、候補DDL全文を変更せず、通常のauthority revision／source digestのCAS保存へ提案できる。この残部採用は完全な意味受理ではなく、元lockを`CanonicalReady`へ変えない。元canonical semantic identityがなければNoneのまま、残部のexecution identity、元owner・span・省略理由を別々に保持する。未知spanを省略して同じ句の確定headが残る場合もあり、文単位の切取りや未知意味の同義性証明とは扱わない。

保存前の判定は可否確認に限り、hostの一致する保存ACK後の全文から再compileしたScoreだけを配送する。残部採用からknown-hole補完の追加LLM要求は作らず、`complete_with_omissions`と元の診断を通常の配送・保存へ保持する。整合性不良、描画対象なし、全省略、ACK後の不成立は停止し、背景だけの空作品を成功にしない。有効な地を描画内容とする既存規則は保つ。原文・候補全文の書換え、未指定意味の追加、guard解除、型を埋める工程の候補の無条件の通過は行わない。

この再正規化は、未commitのcore生成の型を埋める工程の候補に対するcompiler rejectionだけに適用する。Direct DDLまたは既に受理された作者DDLを書き換えず、sourceの意味がpre-expansionでcanonicalになった後のMacro expansion予算・整合性failureも対象にしない。Providerが報告するgeneric semantic failureとhole patchのsemantic validationも終端のままで、hostは意味を補修せず、独自にretryしない。Compilerを緩和せず、個数を減らさず、Scoreを補修せず、後段LLMに非表示の意味を変更させず、型を埋める工程からDDLを返す。

再送信（compilerの指摘を添えた再正規化、背景の指摘、hole補完のfeedback、地の色の再送信）の頼む文は、最初の送信と同じ欄の順で送り、足した欄は後ろに置く。記述は先頭のままである。色カタログを選ぶ送信も記述を先頭に送る（2026-11-07、I-733。それまではJSONの値を通して名前の順に並び替わり、記述が後ろに回っていた）。

応答と保存履歴は Stage ごとのフォールバック理由、使用モデル、provider failure の分類を保持し、UI は発生した層を示す。試行を使い切って型を埋める工程やhole補完が止まったとき、Webはその段の理由に、同じ段の最後のモデル呼出しの失敗（時間切れ、接続できない、応答が使えない等）と、2回以上なら試行回数を添える。`interpret_fallback` / `compose_fallback` は理由、`"none"`、欄導入前の未記録を区別する。印のある親から推敲するときは実行前に一度確認し、既存作品へ遡及して値を書かない。

Shared compiler consumerでは、StopとOmitAndContinueはLLM fallbackではなく同じverified inputへ適用する決定的な実行方針である。Continueはappearance fieldを既存defaultへ戻せる場合にfield単位で省略し、Macroの未結合caller actionと命令の未対応layout directionも本体を保持してfield単位で省略する。それ以外の成立しないinstruction / Emit / call / structural subtree、Ground、group、relationはそれぞれのtyped単位で省略する。整合性不良は両modeで停止し、全省略を空の新作成功として扱わない。

### 12.9 実装史の所在

逆順実装、初期 prompt、完了済み Phase の記録は [CHANGELOG.ja.md](CHANGELOG.ja.md) と [公開履歴アーカイブ](docs/history/changelog-v0.1-v1.71.ja.md) に置く。本節は新しい実装順序を開始しない。

### 12.10 レイテンシ対策

`POST /api/paint/stream` は `sketch`（写生層が動いた場合）、`stage1`、`score`、`done` の順に有限な進行を知らせる。modelの呼出しの試行が始まるたびと、最後の試行が終わったときには`attempt`も送る。その`provider_attempt`は`action`・`attempt`・`max_attempts`を持ち、終わりはnullとする。描画の順番や枠を待つ時間を含め、進行に変化がない間も、10秒ごとに経過時間だけの`wait`を送る。前段の中継が無通信の本文を打ち切らないように、また読み手が去ったことを知るためである。読み手が去ったとき、処理中の実行は取り消す。流れを使わない`/api/paint`・`/api/interpret`・`/api/compose`も、待つ間に1秒ごとに読み手が残っているかを確かめ、去っていれば処理中の実行を取り消す（応答は499）。どちらも、描画だけを待っていた場合は描かずに待ちをやめ、後で続けられるよう実行を残す。Webの中継は、ブラウザの接続が閉じたらAPIへの要求を中断する。答えを待つ時間に、中継は上限を付けない（2026-12-26。それまではNodeの`fetch`の既定で、答えの始まりを300秒待つとHTTP 500になり、描き終わるまで答えない`/api/paint`が切れた）。`stage1` は正規化 DDL と診断 metadata を先に表示でき、`done` は通常応答を返す。保存済み作品の「別の構図」と「DDL から描画」は保存済み DDL から再開し、指示書を書く送信を呼び直さない。指示書を書く送信の独立したキャッシュや将来の並列化を現行契約には含めない。

`progress` は内容が変わるたびに、core の `run_progress`（現在の作業と完了した段）、再試行を含む action ごとの入出力数と未報告送信数の `stage_tokens`、全送信の token 合計と数を返さなかった送信数の `total`、ChatGPT でサインインの受信中だけの `received_bytes` を送る。pipeline view も同じ値を使う。Web は完了した段を順に並べ、現在の段に続いて最下段に合計を出す。最後の描画の前にも local の作業として知らせる。最後の保存について別の出来事は送らない。これは描画中の表示であり、作品に保存する使用量の列は変えない。

pipeline の JSON view は同じ内容を `progress` に含める。Web が最後の `perform` の応答を待つ間は、描画中の local 作業を表示する。

`GET /api/pipeline/activity` は、その Server process が実行・待機している自分の pipeline 描画と、登録されたバッチの予定数・完了数・状態を返す。`perform` は順番や枠を待つ間は `waiting`、描画中は `rendering` として実行ごとに1行出る。どちらも `action` は `render`。`all_users=true` は管理者だけが使え、全利用者の項目と process の描画枠の使用数を返す。バッチは開始時に実行権を受け、処理中は15秒ごとに生存を通知し、完了・明示停止・中断を通知する。90秒間通知がない場合は期限切れとして扱い、同じ batch の描画が残っていれば状態は不確定とする。期限切れはクライアントの停止の証明ではない。再開時は新しい実行権を発行し、古い実行権による描画開始を断る。観測は応答した単一 process 内の描画に限り、未登録の旧クライアントのバッチや他 process の動作は分からない。

ログアウトは、そのログイン（1 つのセッション）から始めて動いている処理を、`tag=cancel` の指示と同じ取り消しで止める（2026-12-25）。対象は `/api/pipeline` の処理（単発・画像・画像フォルダとバッチの動いている行・指示書・推敲の候補・置き直し）と、`/api/paint`・`/api/paint/stream`・`/api/interpret`・`/api/compose`・`/api/composition/theses` である。出ている送信を打ち切り、次の工程と再試行を始めず、作品を保存しない。ログアウトの前に受けた要求が、その後で描画や次の工程を始めようとした時も止める。既に最後の描画に入っていた物は、描き終えて作品を丸ごと保存する。作者の操作を待っている実行は、何も動いていないので取り消さない。ログアウトの応答は、止まり終わるのを待たない。同じ利用者の別のログイン（別のブラウザ・端末・CLI）の処理は続く。ただし ChatGPT でサインインの送信を使う処理は、どのログインの物でも止まる。セッションの期限切れでは止めない。どのログインの処理かは、その Server process の中だけで覚え、DB とログに書かない。Server の再起動の後に読み直されて再開した処理は、最初に読んだログインの物とする。単独利用モードで Bearer の無い要求は、全ての窓が同じ利用者として扱われ、終わるセッションが無いので、ログアウトで止めない。ここでも ChatGPT でサインインの送信を使う処理は止まる。

最後まで走っても未保存の行が残ったバッチは `finished_with_failures` とし、開き直したときは中断からの再開ではなく、描けなかった行の描き直しを案内する。`interrupted` と `lease_expired` は中断からの再開として扱う。失敗報告が同じ run の再試行を案内している間は重ねて案内しない。

応答は、AI自律推敲の実行（`autonomous_runs`・`executions[].autonomous_run_id`）を持たない（2026-11-13 に機能ごと削除した）。

記述バッチの再開候補は、登録された元の計画・条件と同じ batch ID の保存作品を照合し、保存済みの行を再送しない。描画が続いているか不確定な間は再開を提示しない。画像フォルダは同じフォルダの選び直しを必要とし、ブラウザの localStorage に記録した送信時のファイル順と保存済み作品を照合してから続ける。localStorage を失うとその照合はできない。旧クライアントの未登録バッチには従来の履歴からの推測を用いる。

`GET /api/history` に `batch_run_id` を指定すると、そのバッチに属する呼び手自身の作品だけを返す。指定しない場合の閲覧範囲は変わらない。

ライブラリは記述の言語を「すべて・日本語・英語」で絞れる。`GET /api/history` と系譜・記述のグループおよびその中身は `instruction_lang=ja|en` を受け、作品の `instruction_lang_resolved` に一致するものを他の絞り込みと併せて返す。省略時は絞らず、他の値は 422。アンカー位置にも同じ条件を適用する。古い NULL 値は移行時に一度だけ埋め、明示の ja/en はそのまま、それ以外は `source_text` を共有 core の言語解決規則で判定する。既存値や時刻は変えない。

描画・履歴の再描画とユーザー管理では、入力の誤りや重複は従来の 4xx で返す。予期しない内部の失敗は 500（またはモデル呼び出しなどの 502）を返し、例外の型・内容・traceback は応答に含めず、ログで確かめる。これは`INKU_ENV`の値に関わらない。

### 12.11 中間フィルタ（旧Stage 1.5）

中間フィルタは LLM を使わない決定的な typed transformation である。入力は lock 検証済みの `CanonicalReady` typed meaning とし、自由 prose は受け取らない。出力は共有lowererが読むeffective DDL / typed meaningである。2026-09-27に`place:center`の焦点への読み替えと変奏の軸を外し、2026-10-04に明示変奏を廃止した。中間フィルタは入力の検証とeffective meaningの同一性だけを担う。

- 原文、正規化 DDL、元の typed meaning、effective meaning、source / generated provenance を別々に保ち、元の意味や明示属性を上書きしない
- 新しい sentence、entity、relation、technique、color、touch、primitive、content を発明しない
- placeと明示属性をそのまま通す。`place:center`を焦点へ読み替えず、共有lowererが§18の中央の領域へ解決する
- verified viewをactual Scoreへ下ろすときは、direct `Instruction { instruction_index }`は元のtyped instructionと同じindexのinstructionだけを所有する。direct coordinated groupはその規則を変えず、別の`placement_groups`範囲としてmemberを配送する。`GroupPredicate` / `MacroEmit`を同じindexのownerとしない
- effective meaningの同一性はlockで検証されたpre-expansion meaning digest、expanded meaning digest、attested optional `composition_seed`に束縛する。seedの不在と`Some(0)`の存在は別であり、full compiler-lock digestはsource integrityのattestationであって同一性の材料ではない
- 明示placeは共有lowererが§18の領域へ解決する。隅の四候補選択も構図側の責務で、元meaningとattested optional seedおよび元logical occurrenceを使う。
- 明示angleは元のtyped meaningのまま通す。具体角度は共有lowererが同じverified pre / expanded meaning、tag付きoptional `composition_seed`、directの元logical ordinal、またはMacroのsemantic ordinal / expansion path / generated ordinalから選ぶ
- 中間フィルタの入力を切り離す前に、実際のvisible DDLのUTF-8 bytes、semantic source occurrenceに残る言語証跡、未使用分を含む全macro sidecarの三項、実行macroのresolved / binding / semantic head identityをcompiler lockと照合する。SourceOccurrenceがない入力へ新しい言語条件を課さず、未使用sidecarにresolutionや実行を要求しない。Sourceとprovenanceは入場時のintegrity証拠であり、meaningの材料ではない
- 明示変奏は2026-10-04に廃止した。保存済みの設定や古いhostが送る`stage15_variation`（nullでも、強度とseedの組でも）は読んで捨て、新しく書かない
- output の canonical bytes、schema identity、digest、provenance は同じ意味を再現し、別 schema の bytes を同じ identity と偽らない

sealed Rust の中間フィルタ v5 のtyped foundationとR1 / R2 / D1、direct instructionのnormal / explicit geometry、finite flat Macro Emit、および両者へ共通の局所回復error policyはactual Scoreまで実装され、通常Server／Web／Androidの共有pipelineから使用される。共有pipelineの入口は資源つきの`compile_ddl_to_score_with_resources`で、資源の上限を渡さない平らな道の`compile_ddl_to_score` facadeは消した（2026-12-19。試験も前者で compile する）。どちらも元の`NormalizedDdlDocument`を一度だけcompileし、そのsource / state / lock / issuesを保持する。旧StopとContinueの入力は、同じcompilationのtyped owner / dependencyに従うsealed projectionを使う。回復可能な上流hole / conflictは確立済みの局所単位を省略して独立命令を届け、描画単位の全省略はstoppedとする。Canonical pre-meaningでは成功済みmacro outputを元binding / source ordinal / semantic ordinal / seed / provenanceのexact subsetとして再利用し、再seed・再展開しない。NonCanonical pre-expansion projectionでは省略単位を先に確定した後、一度だけseedを導出して展開し、local failure後のretry drawを行わない。Global budgetおよびsource / lock / owner / definition / provenance整合性不良は両modeを止める。中間フィルタのpublic APIは`CanonicalReady`専用のままで、任意のmutable compilationを回復しない。D1のmeaning / seed、source ordinal欠番、generated provenanceは保ち、寸法規則の追加はgeometry policy digestへ記録し、Score 0.2.0で新しい月形を表す。通常APIは旧URLを保ちながらこの共有経路へ接続し、保存済みcompact Scoreの再演もLinuxで確認済みである。

このshared compiler subsetは、directとflat Macro Emitのangleをcircle / ellipse / cloudform / square / triangle / polygonのactual `Score.rotation`まで共有lowererで配達する。Squareもdirectとflat Macro Emitで同じangle resolverを通り、回転後の見切れを許す。

同じshared compiler subsetは有限な四段階のthinness（`extra_fine` / `fine` / `thick` / `extra_thick`、§13.4）をdirectとflat Macro Emitからactual
`Instruction.thinness`へ届け、明示宣言した細さ・大小parameterも§4.6の経路へbindingする。


歳時記 v4 までの全幅・半幅は、キャンバスの横幅の100%・50%を回転前の寸法へ適用した（保存互換の説明。歳時記 v5 の通常DDLは読まず、`長さ1`・`長さ0.5`のように数で書く）。線は長さ、開弧は弦の長さ、閉じた図形は基準輪郭の横幅、雲形は宣言幅を使い、元の形と縦横比を保つ。回転後の横占有幅や筆致の外縁から再計測せず、端への接触や位置移動を追加しない。通常DDLと宣言済みflat Macro Emitの`proportion_width_extent`は共通の寸法解決を通る。

半円は上へ膨らむ半円の開弧、三日月は歳時記の細い月形の閉じた塗り面であり、一本の開弧に置き換えない（歳時記 v4 ではどちらも「かたち」に属する。v3 以前の「上弦」（右膨らみ）・「下弦」（左膨らみ）は v4 で退役し、保存互換・移行で回転付き半円として扱う）。Score 0.2.0の`primitive: arc`、`arc_form: crescent`と`center`・`size`が三日月の輪郭を表す。月形の基準は歳時記の三本の三次Bezier曲線で、寸法は曲線の実際の境界に基づく。省略された`arc_form`は従来の開弧の意味とcanonical bytesを保ち、保存済みScore 0.1.0を読み続ける。三日月の位置・回転・境界は共通rendererへ渡す。端点を要求するconnected/touchingへ閉じた三日月を渡すと不適合を診断する。

歳時記 v3 以前で「わりあい」に置かれていた弧形語の修飾形については、共有 grammar projection が対応する弧 head の直前へ名詞修飾として結ぶ互換経路を保持している（歳時記 v4 の「わりあい」は縦長・横長・全幅・半幅の 4 語で、v5 では歳時記から外れた。半円・三日月は「かたち」に属する）。

大きさの指定が重なるときは、原文の全候補を保持し、各候補を独立に物理寸法へ解決して小さい幅を採用する。明示寸法が形を指定する場合はその縦横比を一度だけ拡縮し、相対サイズを二重に掛けない。同じ大きさの重複もエラーとして示す。`ConflictingSizeSpecifications`は候補寸法と採用寸法を持ち、処置`Recovered`はStop/Continueの両方でその図形を描くことを表す。この例外は重複サイズだけであり、形の不整合、未対応属性、source/lockの整合性不良を回復可能にしない。これは共通compilerからScoreと診断までの接続であり、通常Server／Web／Androidがこの経路を使用し、Python／Kotlinはhost bindingとして別の意味分岐を持たない。

### 12.12 添景と互換記録

現行生成に添景レベルはない。共有compilerとlowererは記述にない要素を足さず、明示内容を配達する限定回復だけを行う。明示angleの数値解決も新しい添景や視覚要素を足す処理ではなく、元のtyped identityを既存`rotation`へ配達する処理である。過去作品の `history.tenkei` と API の `tenkei` は読み取り互換のため残るが、新しい作品の生成契約には作用しない。導入・廃止の経緯と件数は [CHANGELOG.ja.md](CHANGELOG.ja.md) と [公開履歴アーカイブ](docs/history/changelog-v1.72-v2.4.ja.md) に置く。

### 12.13 構図の同一性と変奏の廃止

構図の同一性はattested optional `composition_seed`とlockで検証されたpre-expansion meaning・expanded meaningが担う。full compiler-lock digestはsource integrityを検証するattestationであり、同じmeaningの別表現へ同一lockを要求しない。「別の構図」は保存済み正規化 DDL を再利用し、明示angleがあれば同じidentity材料から具体角度を、明示cornerがあれば専用domainで隅を選び直す。現行入力に `vary_seed` はない。

明示変奏（強度 小・中・大と `variation_seed` の組）と、推敲の要素としての変奏は、2026-10-04 に廃止した（作者の判断）。2026-09-27 に焦点を外してから動かす軸が無く、語が推敲と紛らわしかったためである。保存済みの作品の記録（系譜の辺 `variation`、履歴の変奏 seed・強度・焦点）は書き換えず、読むためだけに残す。系譜の辺の札は「変奏（旧）」とし、古い作品の生成情報にだけ変奏 seed と強度を示す。新しい作品には書かない。core は、保存済みの設定や古い host が送る `stage15_variation` を読んで捨て、新しく書かない。作品の版を指す pipeline の variation（`variation_id` など）と、Score の `variation`（揺らぎ）は、この語とは別である。

Score と描画同一性の現行 domain は `rh3` である。`rh2` は保存済み作品を読むための legacy domain であり、新規生成の current identity として書かない。七軸から一軸へ畳んだ履歴は [CHANGELOG.ja.md](CHANGELOG.ja.md) に置く。

### 12.14 Renderer が持つもの

本節は運用面の記録である。**揺らぎが演奏される層としての renderer という概念は §13.8 が持つ**。ここに書くのは、その層の実装が実際に何を抱えているかである。

renderer は JSON Score を SVG へ変換する。視覚的な実体化を持つ。

- 座標の正規化
- 素材ごとの線と輪郭の扱い
- 運動と揺れの実体化
- primitive の展開
- SVG フィルターとテクスチャ効果
- キャンバス比の扱い

現行の標準実装は共有Rust rendererであり、platform-independentなRust crate `core/crates/inku-render`が演奏の正本である。Scoreの構造と意味は共有Rustを正本とし、Pythonは保存形式の読取互換、host側canvas/profileの解決、fresh seedの発行、engine registryを所有する。薄い`render_engines/default/adapter.py`は、検証済みScoreと解決済みoptionを1個の正規JSON requestへまとめ、独立した`inku-render-python` CPython wheelを1回だけ呼び、SVGとmetadataを一緒に受け取る。AndroidはKotlin hostで共有coreのScore、canvas、色map、profile、seedを解決し、薄い`inku-render-android` JNIを同じ粗いrequestで呼ぶ（JNIの`render`は上限つきの`renderWithSvgLimit`だけが残り、上限の無い`render`は消した。Python wheelの`render_with_resources`と`pipeline_render_saved`も消した）。`renderer.py`はSVGだけを必要とする既存Server callerの互換facadeであり、第二の描画実装ではない。

過去作品の再演の互換例外は、描画不能を防ぐための必要最小限とする（2026-10-06 作者判断）。旧Serverの見た目へ一致させるために、hostがScoreの`at.region`を0〜1へクランプしたり、境界の順序を並べ替えたりする処理は撤廃する。版の無い旧形式を含むScore 0.10未満も、保存された範囲値をそのまま共有Rendererへ渡す。0.10未満の保存 Score は一度だけ整え、元を空いている score_pre_coerce に残す。保存 SVG は書き換えず、旧Serverから再演したSVGとのバイト一致や見た目の完全一致を保証しない。通常DDLの数値範囲の検査と共有Renderer自身の演奏時の座標解決は維持する。

Rust core内では、host-neutralなrequest/output型と粗い`render`境界から、決定的seed、performance planning、arrangement／placement／relation、純粋な幾何、mark／stroke／surface／support、ground／presence layer／palette、SVG documentへ一方向に依存する。host SDKやPython runtimeへ依存せず、engine identityとrenderer-owned referenceもcoreが持つ。Engine 40のPython実装やruntime fallbackは持たず、過去のEngine 40 corpusは履歴根拠としてのみ保持する。この境界はServerの出力意味論を固定したままAndroidと将来のclientへ同じcoreを渡すportability boundaryである。Android bindingはEngine 42で統合済みであり、Android固有のKotlin rendererへfallbackしない。

SVGからpixelへのpresentationはRender Engineと別の`core/crates/inku-svg-raster` APIが所有する。Androidの履歴thumbnail、PNG export、LLMへ渡す画像は、保存済みまたは生成直後のcanonical SVGをresource非依存のpremultiplied RGBA8へ変換する。Androidの制作・全画面・指示書エディタと推敲／比較の候補画像は、表示専用の`core/crates/inku-display`（Skia）で表示し、共通分類の対応外の作品だけ`inku-svg-raster`へ戻す（2026-10-06）。このraster APIの変更は、それ自体ではRender Engineの版を変えず、保存SVGや`rh3`の意味も変えない。macOSの作品域（拡大表示を含む）は、表示専用の`core/crates/inku-display`（Skia）でpixel化する。表示の直前にメモリ上でだけ互換変換を掛ける。マスクの範囲は、掛ける物が小さければ、この変換で物の周りまで縮める（2026-12-25。描く時間だけのための変換で、物の範囲を読めないマスクは書かれたまま使う）。同じ塗り・同じ質感のフィルタが続く線は1つの組にしてフィルタを1回だけ掛け、物より大きい範囲を計算するフィルタは、届く範囲の切り抜きで包む（同日の作者決定。線が重なる縁のぼかしだけが、1本ずつ掛けた時と厳密には同じでない）。照合表の外の作品やSkiaで描けない作品は、別の描き手で描かずに表示を止め、原因を記録する（2026-10-06の作者裁定）。Apple Siliconでは、拡大した窓だけをSkiaのGraphite（GPU）が別のプロセス（`core/crates/inku-display-gpu`）で描き、そのプロセスが落ちても窓を描かずに止めて原因を記録する（2026-10-11の作者決定）。この表示部品も、Render Engineの版、保存SVG、`rh3`の意味を変えない。coreが同梱するresvg（`core/vendor/resvg`、Android・macOSのraster と、§2.1のServer・CLIのPNG）は、`feDisplacementMap`の`scale`を1回だけ掛け、ずらしの地図を透明度で割った値で読む上流の直し（#1157）を当てている（2026-10-31の作者決定）。それまでのresvgは`scale`を2回掛け、PNGのずらしが画面（Chrome・Skia）の`scale`倍になっていた。maskの中の組の層は、filterが関わる時を除き、maskを写す範囲に切って作る（`0.50.0+inku.2`から）。切り抜き（clip-path）を持つ組の中で、ぼかしだけを掛ける組の層は、切り抜きの範囲にぼかしの届く分を足した所に切る（`0.50.0+inku.3`）。前者は薄いガッシュ・筆の塗り、後者はデジタル（`computer`）の塗りが多い作品のPNGを速くするためである。`0.50.0+inku.4`からは、`feTurbulence`の雑音を画面と同じ場所・同じ種で読み、PNGの粒が画面の粒と同じになる。`0.50.0+inku.5`からは、回した組と斜めに歪めた組のfilterも画面と同じ升目で描き、その中の粒も同じになる。`0.50.0+inku.7`からは、入れ子の層では層の左上を基準に描画範囲の上限を移し、模様のタイルではタイルの大きさから上限を決める。いずれもSVGとRender Engineの版は変わらない。描き手が`feTurbulence`に書く種は2^24未満とする（render engine 116）。ブラウザ・Skia・resvgは種を`f32`で読むので、それより大きい種は近い値どうしが同じになり、2^31を超えると全て同じになる。SVGを読む設定（既定の字体はLiberation Serifの16、dpiは0、言語とスタイルシートは空）は`inku_svg_raster::svg_options`が一つ持ち、Server・CLIのPNGとアプリのrasterが同じ物を使う（2026-11-07、作者の選択）。SVGが指定しない文字の見え方だけに効き、ServerのPNGは変わらない。

renderer は制御された揺らぎを生んでよいが、**JSON Score の意図は保たねばならない**。各描画は `render_seed` を持ちうる。同じ seed を与えれば再演は再現し、正本の Score は動かない。演奏の 2 つのスケールと render engine の版史は §13.8 と §13.11 にある。

**旧作品の`Score.presence`は保存形式として維持する。** 旧Stage 2／coerceが人・顔・動物・群れから変換したpresenceの種別・強度・重心・対称性・視線の圧・群れの挙動・輪郭密度を再演できる。新作では記述からpresenceを暗黙に追加しない。renderer は presence を、かすかな弧・縁へ寄った焦点・非対称な間隔・輪郭密度の圧として実体化する。棒人間・頭と胴の対・翼や尾の印・同一の楕円の輪といった**固定のシルエットは避ける**。

primitive 語彙は多角形の語のために `polygon` を持つ。五角形や六角形の primitive を個別に足すことはしない — 多角形の意図は `polygon` と `sides=5-8` で表す。運動のエネルギーは、単に個数や密度を増やすのではなく、軌跡・回転・斜めの配置・波の経路・非対称で扱う。

Score の coerce 層は、明示内容のScore schemaへの配送と安全だけを担う。invalid relationの警告付きdropなど有限の処理はしてよいが、visual event、composition anchor、density floor、accent shapeを足してはならない。Rendererの揺らぎは`render_seed`に束縛され、canonical Scoreを変えない。

SVG の書き出しは 4 つのプロファイルを持つ。

- `display`: 既定のサーバー描画 SVG。Web 表示・履歴・PNG 生成・作品の再構築に使う
- `editable`: JSON Score とサーバー所有の色カタログメタデータから要求に応じて生成する。SVG-native editor での編集に向け、安定した ASCII の ID とレイヤー相当のグループを持つ。デジタル以外の solid fill は実体の base fill と standard SVG filter のむらを保つ
- `compat`: 同じく要求に応じて生成し、定義済みportable subsetに制限する。filter と clip-path を使わない filter-free flat vector fallback で、広い互換性のため一部表現を単純化することがある。デジタルは方眼の升の下地・5色の点描・白い走査線を保ち、Oilはclipした幅拡張を使わず既存のfilter-freeなpaint passで形とintensityを保つ。Display / Editableとのpixel一致は約束しない。塗る範囲（fill scope）の内の痕は、clip-pathの代わりに形を範囲で切って収める。切りは水平の台形に分ける算法で、範囲ごとに予算（仕事1,000万・出力の頂点20万ほか）を持つ。台形が予算を使い切った範囲は、範囲が凸の多角形なら、予算を初めに戻し、痕の各輪郭を範囲の辺で順に切って輪郭のまま書く道（Sutherland-Hodgman）でやり直す（render engine 108、I-765）。凸の範囲で切った輪郭は範囲の内の巻き数を変えないので、塗りの規則（nonzero・evenodd）はそのまま書く。新しい道は四則演算だけを使い、仕事と出力の頂点の予算を持つ。台形で収まる範囲の出力は変わらない。凸でない範囲と、新しい道でも収まらない範囲は、今までどおりその範囲の命令を省いて`fill_clip_limit_exceeded`を残す。切った断片の塗りが`linearGradient`・`radialGradient`を指す時は、objectBoundingBoxの単位を、断片でなく元の形の外接矩形でuserSpaceOnUseへ直した写しを書く（`href`の継ぎを解き、径と焦点の`cx`・`cy`・`r`・`fx`・`fy`・`fr`、`gradientTransform`、`spreadMethod`を写す。render engine 107までは`radialGradient`を写せず、その範囲を`fill_clip_unsupported`で省いていた）。
- `live`: 同じく要求に応じて生成する。`editable` と同じ ID とグループの構造に、`display` と同じ質感の filter とタッチを持つ。作品を時間の中で演奏する host（命令ごとに描き進める、群として動かすなど）が、命令のグループ（`instruction_NNN_*`）を 1 つずつ描いて文書の順に重ねられるよう、タッチは content のグループではなく各命令のグループ（display でタッチが掛かる版面のトーンにも）に付け、その領域はキャンバス全体と各辺 2% を user space の絶対値で持つ。display のタッチも同じ領域を持つ（render engine 71から。それまでは content の外接範囲と各辺 2% で、細い線だけの作品などで変位した画素を切っていた）ので、display との画素の差は、タッチを命令のグループごとに掛けることによる小さなものだけである。描画の API（`svg_profile="live"`、`/api/history/{id}/svg?profile=live`）、CLI、Web と Android の書き出しメニューで取得する。

DB が保存するのは `history.svg` の `display` SVG だけである。編集可能・互換・live の SVG は、DB の追加ペイロードとして保存するのではなく**ダウンロード時に生成し直す**。

### 12.15 旧写生層の保存互換（Stage 0.5、v2.9.38）

以下は旧作品を読むための歴史的説明である。新作の通常pipelineは写生文への書き換えを行わず、保存済みの写生情報だけを保持する。

記述と Stage 1 のあいだに置く**任意の層**である。短歌のように密度の高い記述は、Stage 1 が
一度に噛み砕けない。そこで記述を**物の言葉へ写した自然文（写生文）**に変えてから後段へ渡す。

写生文は**記述の代わりに 3 つの消費者へ届く** — Stage 1・プラグイン展開（発動の判断）・Stage 1.5。
**Stage 2 と coerce へは届かない**（v2.9.41）。**この 2 つが読むのは DDL だけ**である —
設計図が出来たあとの層に散文を見せると、散文に遡れる追加と DDL への配達が区別できなくなる。
**プラグインの種（何枚・何本を決める材料）は記述**であって写生文ではない。同じ記述なら、
写生文が変わっても解決される数は変わらない。
**記述そのものは保存と表示に残る。** 作品は作者が書いたものであって、層が書いたものではない。

この段落はcutover前のlegacy runtimeとその歴史的な説明である。新typed pipelineのmacro意味規範とseed sourceは§4.5と§12.11に従い、原文や写生文をtyped macro seed sourceへ戻さない。

**背景の番人を 1 つ撤去した**（v2.9.41）。「利用者が機械生成のプランを記述欄に貼った」ことを
見抜く判定は、判じていたのが**文字列の出自**だったので、記述が coerce へ届かなくなると
判ずる素性が残らない。残すと本番の DDL の普通の形に誤爆する — **本番の濃色 604 件で
54 件が白へ落ち、撤去後は 1 件**である。

**区切りの大きさ（`sketch_grain`）は 2 値**で、`fine`（細かく区切る・既定）と
`coarse`（大きく区切る）を描画のたびに選ぶ。総量ではなく刻み方だけが違う。
区切りを変えて描き直すと、系譜に `sketch_grain_change` の辺が付く（同じ区切りなら再演である）。

**層が落ちたときは記述がそのまま Stage 1 へ流れ、描画は完走する。** 失敗した回を写生文として
記録しない。保存済みの作品は、保存された写生文から描き直す（層を呼び直さない）。

**層が何をしたかは作品に記録される**（`sketch_state`、v2.9.43）。写生文が無いことは
**4 つの別々の出来事**を意味しうるので、状態を分けて書き留める — `fine` / `coarse`（走って
その区切りで写生文を作った）・**`fallback`（走ったが落ちた）**・`off`（使えたが呼び手が
通さないことを選んだ）・`not_applicable`（この経路は層を呼ばない）。
**`NULL` はこの記録より前に描かれた作品だけを指し、「切」の同義ではない。**
既定値を持たず、遡及して埋めることもしない — 埋めれば、層が在る前に描かれたという
唯一の事実が失われる。**状態を名指す関数は 1 つで、保存する経路も応答もそこを通る。**

この層は感情語を出してはならない（設計原則 3・7、§13.3）。写生文が名指すのは物と、その配置と、
その状態である。**したがって正規化 DDL に意味語が現れないことは、搬送の失敗ではなく設計である** —
「夜」は「背景を黒で埋める」として運ばれる。搬送を語の一致で測る検査は、この翻訳を喪失と読む。

### 12.16 記述は作品の出自である（v2.9.44）

記述は記録ではない。**プラグインが発火するか・Stage 1.5 が何を文脈に読むか・プラグインの種・
指示文の言語の 4 つを動かす。** したがって**その DDL を生んでいない文字列を記述の席へ座らせない** —
作者が打った本文が記述であり、記述を後から貼り替える経路を入口は持たない。
既存作品の記述を上書きして描き直す操作（推敲）は別の操作であって、出自の差し替えではない。

ここで述べるprose-driven plugin発動、記述seed、Stage 1.5 contextはcutover前legacy runtimeの説明に限る。新typed pipelineの意味とseedの規範は§4.5と§12.11であり、この説明は原文や写生文をtyped macro seed sourceへ復活させない。

**削ると何も残らない記述は受け付けない。** 行頭の連番と角括弧のコメントは記述者のもので
描画のものではない（v2.9.40）が、**切った結果が空になる記述**は、後段に空文字から主題を
作らせる。描く 3 経路（`/api/interpret`・`/api/paint`・`/api/paint/stream`）はこれを 400 で断り、
**空白だけの記述は 422 で断る**。**判定は 2 条件である** — 生の記述が空であることは別の検証が
既に断っており、切った結果だけを見ると**札を 1 つも持たない文に「札だけです」と答えてしまう**。

**指示書を描く経路（`/api/compose`）はこの番人を持たない。** DDL で書き起こした作品には
記述が無く、記述の無い指示書を描くことがその経路の目的だからである。**記述の鍵は空文字ではなく
欠落として扱う。**

**入口の門番は、描画が読む文字列を読む。** 記述欄の長さ目安は入力をブロックしないが（§7.1）、
**送信は切った後の文字列で判ずる** — 端から端まで札だけの記述は送れない。これは第二の規則ではなく、
描画が使う規則を扉へ移したものである。

---

共通Rustの`plan_verified_stage15[_with_policy]`は、verifiedの中間フィルタの結果と既存のhost canvas / palette contextから、通常instructionと宣言済みflat Macro Emitに同じobject-size / placement resolverを使う。省略をsourceへ書き戻さず、`line-up` / `scatter` / `tile`の数量省略は解決結果だけで8、`place`は従来の1とする。明示正整数1..u32::MAXを保ち、zero・範囲外・不明・競合・定性的数量や必須Macro引数の欠落を8へ変えない。

Object sizeの基準はcanvas短辺で、count・cell・密度に依存しない。実planはline / circle / ellipse / square / triangle / polygon / arc / cloudform / point / free_lineの10shapeへ届く。Normalは幅または直径6/25、free_lineの長さ11/20、ellipse / cloudformの高さは幅の3/5、arcの矢高3/50、pointの直径3/250。既存の全大小倍率とshape固有anchorを保ち、thinnessを外形sizeにしない。例えばlarge circleの直径9/25は4個でも8個でも同じで、重なりを許す。Numeric geometryは元のexact decimal / Rational、basis、dimension、provenanceを保持する。

形状制約はprimitive identityと別のoptional meaningである。正三角形はtriangle、正方形 / 正四角形はsquare、五〜八角形はpolygonを保ち、core-head continuationにも制約と元出典を運ぶ。制約不在の旧canonical / source bytesへnull fieldを加えない。通常三角は上頂点・下底の二等辺でnormal幅=高さ=6/25。正三角は一辺sから高さs√3/2を求め、planにはexact sideと固定規則を保持し、irrationalな高さを有限decimalへ偽装しない。通常四角は既定1:1、WidthHeightを明示すれば既存square wireの独立幅高さへ届く。正方形は等辺を要求する。多角形は正多角形で省略5辺、明示5〜8辺、Radius / Diameterは外接円の寸法である。辺数は図形個数と区別する。

歳時記 v4 までの縦長 / 縦に長い / 細長いはtall、横長 / 横に長いはwide（保存互換の説明。v5 の通常DDLは読まない）としてtriangle / square / ellipse / cloudformの共有consumerへ届く。数値寸法省略時は長辺6/25×size係数、短辺はその半分。明示WidthHeightは保持して縦横の大小関係を照合し、不一致、regularとの併記、範囲外の辺数は元instruction / Emitの説明付き停止・省略となる。日英の有限構文で「横に長い四角形」「一辺0.24の正三角形」「六角形」、`wide rectangle` / `equilateral triangle`等を扱う。三角・四角のsemantic anchorは物理bbox中心で、Scoreではtop-left＋sizeへ変換する。Polygonはcenter / radius / sidesへ写し、回転後の見切れを許す。Namedは既存regionとclipping方針を保つ。通常DDLと宣言済みflat Emitは同じresolverを使い、place / count1はactual Score、反復は個体を作らないReady planへ届く。

名前の位置（歳時記 v4 までの語。v5 では引用つきの位置の句と数値の範囲が同じ範囲として扱われる。位置の省略を含む）の散らすは、範囲の各軸の物理長さをdomainとし、群の重心を範囲の中心へ置く（§18）。2個以上の並べるは、範囲の中心を通り列の向きに画面を横切る弦を通る（§18）。横と縦の列はcanvasの各軸の物理長さをdomainとし、列の重心を弦の中点へ置く。斜めの列のdomainは、canvasの各軸の物理長さに、弦の長さの短辺に対する割合を掛けたものとする。数値位置の非Gridのdomainはcanvasの各軸の物理長さで、群の重心を数値のanchorへ置く。数値の端の列は、群の重心を二つの点の真ん中へ置き、区画または一歩を二点の間の物理長さを（個数−1）で割ったものにする（§18）。方向省略のline-upは、名前の範囲が画面の割合で縦に長ければ縦一列、それ以外は横一列で、幅Wをn分したcellの中央、同じ縦中央に置く式を保持する。TileはW>=Hならcolumns=min(n,max(1,ceil(sqrt(n*W/H))))、rows=ceil(n/columns)、H>Wなら同じ式を長辺のrowsへ適用しcolumns=ceil(n/rows)とする。行優先でn個だけを満たし、rows / columns / cell寸法 / filled countを解決する。Numeric anchorへはfilled prefixのexact重心を平行移動し、named Gridは元region内に置いて重心補正しない。Scatterは矩形のX/Y一様samplingと群の重心をanchorへ移すrecipeだけを持ち、既存performance seedと元owner / instance ordinalを後続materializationへ要求する。Composition seedの代用、乱数実行、fit縮小、個数変更、反発や最小間隔の追加は行わない。例えば1200×800 / 800×1200のnormal circle直径は共に192、4個のline-up間隔は300 / 200、8個のtileは4列2行 / 2列4行である。

配置方向はoptionalなinstruction / Emitの`layout_direction`が所有し、entityの`angle`と独立する。「中心に、横線を縦に三本並べる。」「中心に、斜めの線を横に三本並べる。」と英語のaction-prefix / shape adjective / direction adverbを同じtyped入口で扱う（これらは歳時記 v4 までの書き方で、v5 の通常DDLは並べる向きの語を読まない。列の向きは二点で書く）。日本語の「に」のphrase証拠、英語の既存angle rowのadverb形で役割を分ける。Compiler専用parser aliasはprompt・display・legacy markerを変えない。Single-head continuationの方向も元entityへmergeし、競合は停止する。Field不在のcanonical / provenance bytesは保ち、存在時だけ意味と完全な出典を含める。

Line-upだけが方向を配置へ届ける。省略は、名前の範囲が画面の割合で縦に長いとき縦一列、それ以外は従来の横一列で、明示horizontalは同じ式でも元の明示identityを保持する。t=(i+1/2)/n-1/2としてanchorからのoffsetはhorizontal=(tW,0)、vertical=(0,tH)、rising=(ts,-ts)、falling=(ts,ts)で、sは斜めの弦が画面を横切る横の長さ（画面の中心を通る弦ではmin(W,H)）である。Y下向きの物理座標で斜めは45度とし、長方形の対角線へ引き伸ばさない。Bare diagonalはattestされたoptional composition seed（NoneとSome(0)を区別）、元pre / expanded meaning、元logical occurrenceを専用layout-direction roleでframeして二軸から選ぶ。Shape angleの選択scheme・size・countは変えず、variation / render seedやsource spellingを方向選択へ使わない。Pointにも方向は届くがPoint自身のangleは拒否する。Place / Scatter / Tileやrotated等の未対応layout directionは、そのfieldだけを元owner・span・理由付きで省略し、方向を外して成立するinstruction / Emitの本体・明示個数・動作・位置を保持する。方向をentity angleへ転用しない。group / relationの未対応構造や他の不成立理由は既存単位で省略し、全省略は両mode停止する。既存Score入口も未対応fieldを黙って捨てて完全成功とは扱わない。

Planは一instruction / 一Emitにつき一件で、exact count、解決済み寸法・外観・angle・位置・layout式とsource / generated originを持つ。count比例の配列・個体geometry・Score命令複製は作らない。旧Stop / Continue入力にかかわらず、recoverableなblockingは既存のtyped owner / span / 理由 / 実処置を保つ最小fieldまたは実行単位の省略として扱い、残るplanを返す。全省略をReadyにせず、未対応field・relation・coordinationを黙って捨てない。resource-aware materializerはこのPlanをScore 0.10を基準とする再演可能なrecipeへ写し、必要な追加fieldに応じて最小の後続Score版を選ぶ。個体配列を作る前にhard policyとcallerが明示許可したoperational budgetの双方で需要を検査する。現行出荷値はprimitive mark合計400、展開後Score templateごとのprimitive mark 240、resolved count 2000、drawable template 64に加え、`logical_objects` 4096、`template_nodes` 128、`anchor_instances` 4096、`transform_instances` 4096、`placement_instances` 64、`fill_instances` 64である。既存4上限の管理者設定と作品に保存された旧予算は維持する。単独primitiveの明示countが予算を超える場合は、元Planとsourceの要求値を変えず、source順の先頭から安全に実行できる最大数をScoreへ届け、要求数・実行数・超過理由をresource診断として表示・保存・ログへ渡す。安全に一つも実行できない場合と、部分実行が構造を壊すcoordinated placement／Macro等だけは既定のtyped単位を省略し、独立した後続を続ける。保存Scoreはauthorityのsnapshotを持つが需要の自己申告は持たず、再演時にrecipeから再計算する。既存Score wire / lowering outcome / compiler executionの成功意味とScore 0.9のdefault / legacy互換は変わらない。同じ`inku.geometry-resolution-policy.v1`がこの解決をattestする。通常Server／Web／Androidと保存compact Scoreの再演は、この共有materializerと局所回復の契約を使う。

描画エンジン 97 は、正方形でない画面と物の箱の変換の範囲を短辺単位で判定し、物の中で外れた図形の診断を物の命令に付ける。物は `object_templates` に一つと数え、中身は `template_nodes` と `primitive_marks` などで数える。保存作品の再描画では、以前落ちた変換や物が現れることがある。

描画エンジン 98 は、古い Score の色の言い添えから色を拾う際、既知の機械の注文型に丸ごと一致する節を除き、残る言い添えと命令の色を使う。保存済み SVG は変わらず、描き直しでは機械の注に由来する誤った色が直ることがある。

描画エンジン 99 は、開いた弧の大きさの確かめ（痕一つが画面の短辺の 8 倍を超えると描画を断る）を、弧の円全体でなく、線が掃く範囲（両端と、その間に入る四分の点）で測る。浅い弧（弦長に比べて矢高がとても小さく、円の半径が大きい弧）を含む作品が描けるようになる。今描ける作品の SVG は変わらない。

描画エンジン 100 は、油彩の塗りの毛と混色の筋の、幅の向きの揺れを、幅を伸ばす前に小さくする。保存済み SVG は変わらず、描き直すと油彩の塗りの筋の揺れが穏やかになる。

### 12.17 句と置きの控え

型で描く下絵は `by: placer` と `stage: work_plan`、構図は `by: composition`、法則は `by: law` を記録する。継ぎ目の相手は `refs`、構図の名は `words_by: core` で識別する。

**向き。** 向きは時計回りの度で書く（例は `回転30度の`）。線・自由線の向きは二点で示す。旧 `「右へ傾けて」（回転30度）の` と英語の `with orientation` は読み取り専用とする。空の括弧は向きを省く。置き手や控えの対象にしない。

**意味。** §12.4の点・範囲・二点は§18の数値の位置・範囲・端と同じ受理、衝突、意味を持つ。点の形は画面で切り、単体の範囲では中心の周りに2/3に縮めた領域から演奏が選ぶ。二点は順序を保つ。言葉は引用符を除いた `annotation` にだけ残る。同じ数字なら言葉の有無を問わず `canonical_ast_bytes`、意味のdigest、同じ条件のScoreのバイトは同じ。従来読めた引用付き範囲は引用符の分だけ出典の範囲が変わる。古いcompiler lockは当時の出典と照らし、新しい組み立てと混ぜない。読点や「を」で途切れていた引用は新たに意味を持ちうる。点の控えと手動の移動は 1/3 も受け、照合では 2/6 と同じ値とする。未配置の情景に置き手が範囲を選べるのは、試しに組んで範囲が使われたときだけである。

括弧の中の誤りは点 `invalid_numeric_position`、範囲 `invalid_numeric_range`、二点と道 `invalid_numeric_segment` で、全て blocking とする。点の誤りを従来の軸不足 `incomplete_numeric_position` と区別する。空の括弧は位置の省略と同じで、core が回復可能な `placement_unplaced` を出す。置く・引くは中央の領域、並べる・散らす・敷き詰めるは画面全体を使う。compiler の穴には入れない。各端末の範囲の読み取りは点・二点・空の句を範囲の誤りとして描画を止めない。引用のある句は、数を打ち直しても範囲の名の書き換え（§12.6.3）を適用せず、引用内の言葉を一字も変えない。「配置を変える」（§12.6.3）でも記述が指定した場所と同じく固定し、範囲の字句を書き換えない。

**保存。** core が作る `inku.placement-record.v1` は `schema` と `placements` の列を持つ。compilerは読まず、lock・組み立ての状態・Scoreに影響しない。host は直接DDLの `authoring.placement_record` から渡し、snapshot の `placement_record` を作品の保存文脈と作品パックで往復させる。列は増やさない。編集と置き直しの子は親の構図と法則の答えも写す。

- `kind` は `point`、`range`、`segment`、`path`（頂点順に横・縦を繰り返す）。`words` は囲みの内側か従来の範囲の前の言葉。`numbers` は印字を読み直した既約分数の文字列で、横・縦、横始・横終・縦始・縦終、または始点横・縦と終点横・縦の順。`sentence` は引用の始めから閉じ括弧までを U+FFFC 一字に替えた原文。未配置と数だけの位置には記録を作らない。
- `by` は `placer`（任意の `stage` は `write`・`review`・`place`・`work_plan`）、`completion`、`author`、`composition`、`law`。`reader` は `by` が `placer` か `completion` の記録だけが持ち、読んだ提供者とモデルの名を書く。任意の `words_by` はcoreの名に限り `core`、ほかは省く。任意の `refs` は置き手が頼った図形の文と当時の数字を持つ。行番号は保存しない。
- `placement_record` を `completion_ranges` より優先する。`inku.completion-ranges.v1` は `range`、`completion`、モデルなしで読み、言葉全体を囲む一組だけを外す。新しい控えは `placement_record` にだけ書く。旧欄だけを通った他の句は記録を失うが数字は残る。未知の最上位欄と未知の種類・書き手・`stage` の記録は持ち回る。読めない控えは無しとして扱い、過去の作品に推測で補わない。旧入口 `completion_range_states`（core の入口・Server の `POST /api/pipeline/completion-range-states`・JNI と UniFFI の export）は、呼ぶ host が無いので消した（記録の状態は `placement_record` から読む）。保存済みのScore・SVG・凍結した参照資料は作り直さない。旧端末は新しい句を読めないことがあるため、Webで選択を開く前にAppleとAndroidで読めるようにする。

**照合。** `placement_states`（`inku.placement-states.v1`）は設定、原文、控え、任意の構図と法則の答えから、文が組めなくても字句を拾い、句・言葉・数字の範囲（UTF-8バイトとUTF-16）、種類、今と控えの値、文番号、絵の上の形、状態と印を返す。空は `unplaced`。残りは次の順で一対一に結ぶ。各段で原文順、競合は同じ文を優先して控え順。種類の違いも数字の変更とする。

1. 言葉と数字が同じなら `placed`。
2. 同じ文で数字が同じなら `words_changed`、違えば `numbers_changed`。
3. 数字だけ同じなら `words_changed`。
4. 言葉だけ同じなら `numbers_changed`。

結んだ文を更新し、余った既知の記録は落とす。対応なしは `unrecorded`。数字の変更と記録なしは現状の数字で描く。`placed` で法則の記録なら `law_fitted`、参照先の数字が変われば `reference_moved` を重ねる。`placement_rewrite`（`inku.placement-rewrite.v1`）は句番号を受け、`move` は引用付きの句では数字だけを直し不正なら `invalid_request`、`bind` は今の組を `by: author` として `placed` に戻す。host は保存・送信・表示・操作を担い、字句と照合と座標計算を複製しない。 `move` は画面上の移動前後の点と紙の寸法も受け、core が移動量を計算する。数値回転の取っ手を動かしたときは、core が物の中心の周りの角度を度で求め、`move` の答えの `overlay` に回転後の印を返す。`placement_states` は現在と控えの印を紙の各軸に対する割合で返す。`refit` は句番号（省略時は全て）を受け、原文と控えを返す。行の増減後は、保存した文と物の対応を句の外の文から一意に復元でき、位置だけで安定して合わせられるときに限り札と操作を出す。 控えのない句を動かしたときは、元の値を編集時だけの `drag_origin` とし、確定時に捨てる。明示的に結び直すまで作者の記録にはしない。`pending` は設定を使って置ける形があると確かめた対象の数。未保存の控えは Web が保持し、要求ごとに渡す。

`ranges` は範囲の編集用で、`placements` とは別に本文の `body_span`、有効性 `valid`、枠 `overlay`、表の名と数の一致 `matches_name` を返す。打ちかけで句番号がない場合は `index` が null。引用なしの名付き範囲の `fold_from` は一致時だけ値を持つ。`move` は数の変更とともに表の名に追随する。表外なら表の名は「指定の範囲」に、作者の語は元の語に戻す。直接入力では開いたときの全文 `opened_source` と入力後の `source` を渡し、`numbers` と `drag` を省ける。`pending` は実行と同じく、移行の印 `migration_placement` で使用済みの空の句を出現回数分除く。引用なしで言葉がある範囲も同じ条件で数える。名の区間 `name_span` は古い構図の印と英語の冠詞を除く。畳む時は `marker_span` の印も隠す。開いた時と異なり、表の名でも「指定の範囲」でもない語は作者の編集として保つ。それ以外は数を元に戻すと元の語に戻る。未記録の句で数を打ち直したときの `drag_origin` は開いた時の語と数から作る。`drag_origin` に結んだ句は、数が異なれば `numbers_changed`、同じなら語を直しても `unrecorded` で、自動送信の件数には含めない。範囲の数の入力とドラッグには `opened_source` を渡す。名だけの編集では `move` を呼ばない。

法則の記録は記号 `law` と物の番号 `thing` を持つ。線のずれは両端の移動距離を短辺の単位で測った大きい方とする。位置を言葉で書いた層にも法則のカードを当てる。複数の文に分かれたときは、各文に元の言葉と新しい数字を入れて「法則が合わせた」を付ける。言葉を直した文だけを置き直す。配色は句をそのまま戻せない変更を採らない。派生の `copies_composition_record` は親の構図と法則の答えを写し、記述の再読を始めない。写しは保存用で、履歴では子自身の構図にも継承元にも数えない。指示書の編集と置き直しで表示の継承は止まる。置き手の文番号は題の行、画面比の宣言、空行を除き 1 から数える。参照の文が見つからない場合も `reference_moved` を付け、数字だけで結び直さない。新しい補完の `reader` は補完に使ったモデルとし、以前の書き手の欄を引き継がない。

**置き手。** 指示書の確定を返す host は、置き手に対応するときだけ `visible_normalized_ddl_committed` に `supports_place_words: true` を添える。Server は Web の操作も含めて宣言する。省略または false なら置き手の送信を求めず、未配置の句は既定の位置（`placement_unplaced`）、言葉を直した句は今の数字で描く。自動送信と移し替え後の一回を消費しない。宣言は作品に保存しない。`inku.placement-prompt.v1` は構造化出力を使い、描画モデルと書く回の温度で送る。予算は `placement_retry`、無ければ `stage1_retry`。段は `placement`。effect `place_words` の結果は `words_placed`、出来事は `words_placed`・`placement_fallback`・`placement_skipped`。直接DDLで自動送信するのは置ける形のある `words_changed` と `unplaced` だけ。明示の置き直しは状態を問わない。対象なしなら送らない。`place_words` は紙の比、全文（対象の括弧を番号で伏せる）、原文順の対象とcoreの `allowed_placement_kinds`、確定した他の文の形 `placed` を一度に渡す。対象由来の形、記述、読み、構図と法則、Score、画を渡さない。単体は箱・中心・角度と円の半径、線・弧・自由線は端、群と単体の範囲は箱だけ。数のない文は除く。`box`・`center`・`ends` は画面の各軸に対する割合、`radius` は短辺に対する割合、`angle` は時計回りの度とし、頼む文に単位を書く。

道は名前を付けずに座標だけでも書ける。二点と道は、範囲と同じく引用符のない名前の後に座標を括弧で囲んでもよい。単独で 2 個以上並べる対象がある要求だけ、置き手の頼む文と答えの型に `path` を足す。ほかの命令への指定は `unsupported_numeric_segment`。線・弧・自由線の途中の点 `via` は演奏条件がそろい、対象に依らないときだけ各軸の割合で渡す。書く回と見比べの `words` で 17 点以上なら、予算内で一度問い直し、なお超えたら言葉と行を残して括弧の中だけを空にする。置き手では `too_many_points`、隣接同一点は `same_point` で断る。

答え `placements` の `id` を過不足なく照合し、許す `kind`、`numbers` の個数・値・順・非退化を丸めの前後で検査する。位置を言わない場合だけ `unplaceable: no_place` を許す。`refs` は題を除いた1始まりの文番号で、別の確定文か先に置いた対象を指す。紙や地など位置を持たない文への参照は、答えを断らずに外し、控えにも残さない。形を測って渡せない文（語の呼び出しなど）は、控えが追える位置の句か数があれば参照を残し、無ければ外す。自分自身の文、まだ位置を受け取っていない句のある文、存在しない文への参照は`reference_not_placed`で断る。依存を結び、仮採用ごとに再度組み、対象の新しい阻害診断と全体の資源超過などを断る。取り消した答えに依るものも除き、通った答えを保ち、断った分だけ理由 `placement_feedback` 付きで予算内に一度だけ問い直す。断る理由は`too_many_points`・`kind_not_allowed`・`out_of_canvas`・`empty_range`・`same_point`・`reference_not_placed`・`new_diagnostic`・`schema_violation`とする。

直接描画で送信失敗・不採用なら `placement_fallback` を残し、元の数字か空のまま描く。Server はこの出来事ごとに、実行の id、断った対象の番号と理由の符丁、対象の数だけをログ `placement_refused` に1行残し、文や答えは書かない。状態を保ち次回また試す。明示の置き直しで送信失敗か全滅なら理由を返し子を作らない。採用時は対象番号と前後のモデルを伴う子 `placement_change` を作る。置き手・合わせ・手動移動は対象の括弧内の変わる成分だけを書き、言葉・外側・動かない成分をバイト単位で保つ。元の版が一致したときだけCAS保存し、成功通知後に控えを更新する。

## 13. 揺らぎの設計

### 13.1 揺らぎとランダム性の区別

揺らぎ（sway）は単なるランダム性ではない。

- **ランダム性**: 無秩序。何が起きるか予測できない
- **揺らぎ**: 秩序の中の微細な変動。核となる意図は保たれたまま、表面が動く

盆栽の枝の曲がりは揺らぎ。完全にランダムに生えた木ではなく、職人が基本形を決めて、そこから自然が細部を動かしている。短歌の朗詠も揺らぎ。五七五七七という型は変わらないが、声の抑揚・間・呼吸で毎回違う。

DDLの揺らぎは、この意味での揺らぎである。

### 13.2 揺らぎが担う三つの役割

**役割1: 作家の介入を最小化する**
数値・運動語彙だけの揺らぎは、感情や意図を持たない。「偶然」が作家の代わりに最終決定をする。LeWittが指示書を書いた後、職人の手に委ねたのと同じ構造。

**役割2: 出力の一回性を保証する**
同じ記述から毎回違うものが生まれる。記述は残り、出力は消える。この構造が「演奏」というメタファーを実体化する。

**役割3: 見る人の空間を作る**
完全に機械的な出力は、完成している。揺らぎがあると、見る人がその揺らぎを「意味あるもの」として読む余地が生まれる。ロスコの色面が完全なフラットではなく微妙な動きを持っているのと同じ。

### 13.3 感情語彙と運動語彙の区別

揺らぎに関する記述では、**感情語彙と運動語彙を厳密に区別する**。

**運動語彙（許容する）:**
```
小さく揺れる、ゆるやかに波打つ、小刻みに揺れる、にじみ
```
これらは物理的な運動の描写。外部から観察可能な振る舞い。作品そのものではなく、作品の振る舞いの記述。

**感情語彙（排除する）:**
```
美しく揺れる、繊細に揺れる、優雅に揺れる、大胆に揺れる、激しく揺れる
```
これらは書き手の主観的評価。作品への介入。DDLの「感情語彙を排除する」原則に反する。

**境界（LLMの解釈に委ねる）:**
```
わずかに、少し（程度表現だが感情に寄る）
```

短歌でも、「美しい花」は主観だが、「風に揺れる花」は観察。DDL もこの区別を有限な型を埋める工程の typed normalization 境界で扱い、特定モデルの能力を契約にはしない。

### 13.4 揺らぎの三層構造

揺らぎは三つの層から生まれる。優先順位は **プラグイン > 運動語彙 > 素材固有**。

```
[素材固有の揺らぎ]（常にあり・記述者は意識しない）
  pencil, brush, chalk などが持つ自然な揺らぎ

  ↓ 記述者が指定すると上書きされる

[運動語彙による揺らぎ指定]（記述者が書ける）
  小さく揺れる、ゆるやかに波打つ、小刻みに揺れる、にじみ
  
  ↓ プラグインが明示されるとさらに上書きされる

[Nature plugin による現象起因の揺らぎ]（明示的に呼び出す）
  Nature.風、Nature.うねり
```

この三層は、盆栽の発想と一致する：
- **素材**（樹種）には自然な性質がある
- **職人の手**が入る（運動語彙）
- **環境要因**（風、季節）が重なる（プラグイン）

**太さは揺らぎではなく寸法である**（engine 16、v2.9.3）。素材固有の揺らぎを `weight` が内包するのと
同じ層に太さは属さない。道具は太さを既定として持つが、太さそのものは記述者が独立に書ける寸法であり、
**三層（素材固有・運動語彙・Nature プラグイン）の対象外**である。細い側と太い側に二段ずつの段階があり、
`Instruction.thinness`（`fine` / `extra_fine` / `thick` / `extra_thick`）がこれを運ぶ。
**三層に例外を作るのではなく、太さを三層の外に置く**という整理である。

細い側は道具の既定の線幅に倍率（`fine`=0.6、`extra_fine`=0.35、下限0.5）を掛ける。太い側は倍率ではなく道具ごとの線幅の表で決まる。どこまで太くできるかは道具の性質だからである。値は短い辺の1000分の1で、短い辺をA3の紙（1単位は約0.3 mm）とみると細い道具の既定は実物に合う。`extra_thick`はその物差しで道具が出せる最も太い痕、`thick`は既定と`extra_thick`の相乗平均である。

| 道具 | 既定 | `thick` | `extra_thick` |
|---|---|---|---|
| 銀筆 | 0.5 | 0.9 | 1.5 |
| 鉛筆 | 1.5 | 3.5 | 8 |
| ペン・デジタル・製図ペン | 2 | 3.5 | 6 |
| チョーク | 3 | 9 | 25 |
| オイルパステル | 7 | 14 | 30 |
| ガッシュ | 3 | 8 | 22 |
| 水彩 | 5 | 15 | 45 |
| 油彩・ペインティングナイフ | 12 | 27 | 60 |
| エッチング | 2.6 | 3.9 | 6 |
| ロットリング（保存済みScoreだけ） | 1 | 2.6 | 6.7 |
| クレヨン（保存済みScoreだけ） | 4 | 9 | 20 |
| 細筆（保存済みScoreだけ） | 3 | 6.7 | 15 |
| 太筆（保存済みScoreだけ） | 8 | 20 | 50 |
| ビュラン（保存済みScoreだけ） | 3.2 | 4.7 | 7 |
| ドライポイント（保存済みScoreだけ） | 2.6 | 3.9 | 6 |

太い側を持つScoreは版0.16.0である。ガッシュは細筆の描き方で、太い側だけを太筆の既定（8）と、その先（22）へ広げた。エッチングの幅はドライポイントと同じである（歳時記 v3、render engine 95）。

Visible DDLの有限表記は、Fineが日本語`細い` / 英語`thin`、ExtraFineが日本語`ごく細い` /
英語`very thin`、Thickが日本語`太い` / 英語`thick`、ExtraThickが日本語`ごく太い` / 英語`very thick`である。Shared compilerはこの四段階をsource表記から独立した
typed identityとして保持し、対応範囲のdirect instructionとflat Macro Emitから共通lowererを通して
既存`Instruction.thinness`へ届ける。未指定は`None`のままで、自由なdegree同義語を補わない。

歳時記 v4 では太さを「ふとさ」の4語として語彙表と歳時記の表示へ出す（2026-11-17 作者裁定。2026-07-29 の裁定を改めた）。

#### 暴れる（engine 12、到達範囲は engine 14）

作品を開くとき、筆致制限は作品の記録から入れず、タブの既定を使う（既定に値がなければオフ）。作品に記録された値は作品の情報（条件の帯）にだけ示す。

Web は「筆致制限を外す」のタブごとの既定値をユーザーの描画設定に持ち、値が無ければオフとする。入力欄の選択を変えても既定値は変わらない。推敲・系譜・指示書の編集は作品の記録の値を使い、記録が無ければオフとする。指示書の編集と「配置を変える」は切り替えを出さない（2026-11-19 作者）。画像から新しく描く場合はオフ。Serverの新しい実行・配色・支持体・てざわり・置き直しの派生では、`wild`の省略またはnullはOFF、明示trueはONとする。既存作品をそのまま再演・はめ込みする経路は、記録された `render_wild` で描く。

**三層とは別に、演奏そのものの上限を外すスイッチを一つ置く。** UI では「筆致制限を外す」（点けると外れる。2026-10-27に作者が「暴れる」から改めた。Webの次に描く条件では`オプション`の行に置く。Android・macOSも同じ名前）。本書では以下も「暴れる」と書く。

- **作品全体に一つ**。ストロークごとでも道具ごとでもない。
  **engine 12 では線プリミティブにしか届いていなかった**（円・楕円・三角・四角・多角形・弧・塗り・ハッチは
  ON でも出力がバイト一致した）。**engine 14 で輪郭・弧・塗り・ハッチへ届かせ、位置づけと実装を一致させた**
- **外すのは振幅の上限と自己交差の禁止だけ**。端点の固定と決定性は ON でも保つ。
  同じ Score・同じ seed・同じ状態なら、何度描いても同じ SVG が出る
- **記録して再現する**。`render_seed` の隣に `render_wild` として保存し、
  エディション ID（`rh3`）の材料に含める。**同じ Score を暴れさせた版と暴れさせない版は別の作品である**
- **道具の癖に掛かる倍率であって、癖を作るものではない**。揺れ項が 0 の道具（保存済みScoreの`rotring`）は
  暴れさせても動かない。**機械には暴れる余地がない**

**これは楽譜の層とは違う。** 楽譜は compiler と中間フィルタが決定的に決め、
暴れるは楽譜を変えずに演奏の幅を変える Renderer 層のノブである（層の責任は本書 §12、版の扱いは §2.1 に記す）。

### 13.5 weight による揺らぎの質

製図ペンは手の筆致や紙による変位を受けず、解決した色を混ぜない。平行線と交差線は一定幅と間隔で描き、交差角は75度。薄い塗りは不透明度0.30で紙を残す。明示された揺れる・波打つは端を保って描ける。塗り範囲のない画面表示の混在作品では、製図ペンを挟む従来の痕の連続部分ごとに共通の変位を掛ける（render engine 112）。

揺らぎには「量」だけでなく「質」がある。DDLでは、weight（素材）が揺らぎの質を暗黙に決める：

| weight | 揺らぎの質 | 特性 |
|---|---|---|
| silverpoint | almost_none | ほぼ揺らぎなし（正確）。手の道具でもっとも細く（0.5px）、もっとも揺れない線。※v1.92 に `hair` の名で語彙から削剪したが、v2.7.9 で銀筆と改名して語彙へ戻した。Server の保存済み旧 Score の `hair` は一度きりの移行で `silverpoint` に置換する |
| pencil | perlin_fine | パーリン寄り（手の連続性）、薄い副線、微細な粒 |
| pen | perlin_minimal | わずかなパーリン。基準となる標準線 |
| technical_pen | なし | 指定の位置・色・幅を保つ一定幅の線。端は突き端、破線の切れ目を保つ。塗りは選んだ色の均一な面 |
| chalk | perlin_plus_noise | パーリン + 粉っぽいかすれ、blur |
| oil_pastel | （画材の描き方） | 蝋と油の不透明な厚い擦り。縁と芯の2層、短い運びの塗り（下の「歳時記 v3 の画材」） |
| gouache | perlin_strong | 細筆（brush_thin）の描き方。太い側だけが広い（§13.4） |
| watercolor | （画材の描き方） | 半透明の重なり、縁の溜まり、顆粒と滲み返し（下の「歳時記 v3 の画材」） |
| oil_paint | viscous_ridges | 油彩。絵具の残る太い筆跡、選択色の色味を保つまばらな明暗の筋、塗り面に重なる筆跡で厚塗りを表す。運びの12%に別の色の筋（render engine 95） |
| painting_knife | （画材の描き方） | 一引きを一つの印にする盛りと伸ばし、稜と縁、かすれ（下の「歳時記 v3 の画材」） |
| etching | （画材の描き方） | 一定の太さの腐食の線、丸端、線の重ねの陰（下の「歳時記 v3 の画材」） |
| computer | periodic_quantized | 揺れを持つが**誤差なく反復する**。整数周期の正弦と格子への丸め。材質は標本化の残り（[版史](docs/spec/render-engine-history.ja.md) の「engine 13」）で、線・弧・輪郭は本体を描かず、その四角だけで描く（render engine 84。下の段落） |
| rotring（保存済みScoreだけ） | almost_none | 均一幅、角端、硬い製図線 |
| crayon（保存済みScoreだけ） | rubbed_noise | 擦れ、短い破線、粒状の欠け |
| brush_thin（保存済みScoreだけ） | perlin_strong | 細い筆跡、副線、濃淡 |
| brush_thick（保存済みScoreだけ） | pressure_blur | 太い筆圧、擦れ副線、軽い blur |
| burin（保存済みScoreだけ） | almost_none | 硬く確実な彫線。丸端、texture filter なし |
| drypoint（保存済みScoreだけ） | burr_noise | まくれ（バー）による滲み・かすれ。専用の burr 処理 |

歳時記 v3（§3.3）で退いた6つの値は、保存済みScoreの再演のためだけに残り、描き方は変えていない。DDLからは届かない。

数値特性（stroke 幅・不透明度・dasharray・filter 有無）の正は reference §6 とする。

手描きの道具の点線・破線・一点鎖線は、同じ種で演奏した実線の筆跡を、長さの方向に切って描く（render engine 114）。線の位置・揺れ・幅・乱数の引き方は実線と同じで、帯・副線・絵具の筋・縁の溜まり・粒は、切れ目の中に残らない。細い幾何の線は添えない。閉じた形の輪郭と弧も同じに切り、塗りと面は切らない。長さは、その筆跡の幅 w（短辺 1000 に対する値）から決める：点は max(4+0.7w, w)、点の空きは max(12+0.5w, 1.4w)、破線は max(26+w, 3.5w)、破線の空きは max(16+0.6w, 1.6w)、一点鎖線は破線・点の空き・点・点の空きの繰り返し。開いた線は描いた部分で始まり描いた部分で終わるように、閉じた線は繰り返しが整数になるように、全体を伸縮する。長さが足りず 0.4 倍より縮む線は切らずに描く。mask や clip を足さず形そのものを切るので、どの SVG の形・画面・3D でも切れ目の位置は同じになる。製図ペンと rotring は今までの線種の切り方を保ち、点はもともと点なので切らない。

デジタルの線・弧・自由線・閉じた形の輪郭・点は、線の本体を描かず、キャンバスに一枚の方眼（短辺×0.018。1000px で一辺18px）の四角だけで描く（render engine 84。engine 13〜40 の材質「標本化の残り」を戻し、本体を外した）。描く線の点ごとに、その点を方眼へ丸めた先のマスへ、線の色の四角を置く。描く線の点は、揺らぎもつながりも無い線と輪郭では線の点、揺らぎ・つながりのある線では、中心線を長さに沿って線の点と同じ数（両端を含む）に取り直した点である。四角の濃さは丸めで動いた量に比例し（半マス動くと上限の0.45）、下限は0.15。両端と角のように丸めで動かない点は、その点と丸めた先のマスの離れから同じ式で決める。続く2枚の四角の間が一マス以上空く所は、両者を結ぶ直線の上のマスを両隣の平均の濃さで埋め、閉じた形は最後と最初の間も埋める。四角は線の不透明度を受けないので、デジタルの線・弧・輪郭には濃淡（`faint`・`dense`）と並びの薄れが届かない。線の太さは振れの大きさに効くだけで、四角の大きさは変えない。点線・破線・一点鎖線の細い線はそのまま描く。デジタルの塗りも同じ方眼の升を使う（render engine 96）。値は reference の `weight_properties.computer_cells`。

#### 道具別の塗りと濃淡

閉じた塗りは、選んだ道具の質感を持つ。Score 0.3.0以後の`surface_intensity`は`normal`（省略時）／`dense`／`faint`で、通常の値はwire出力へ追加しない。濃淡は平らな塗り以外の痕（線・弧・質感の面）にも届き、道具の不透明度を`faint`は0.55倍、`dense`は1.35倍（不透明まで）にする。平らな塗り以外の痕に濃淡を持つScoreは0.17.0である（render engine 72）。デジタルの線・弧・輪郭は、道具の不透明度を受けない方眼の四角だけで描くので、濃淡は届かない（render engine 84）。保存済みScore 0.1.0／0.2.0／0.3.0は元の版を保持して読み書きする。通常DDLとMacroは同じ濃淡を共通lowererから渡し、反復planも個体生成前のappearanceへ保持する。濃淡だけを変えて、選択色のidentity、図形や筆跡を決めるseedを変えない。

| 道具 | 塗りの表現 |
|---|---|
| 銀筆・鉛筆 | 銀筆は細かく静かな銀の痕。鉛筆は芯を寝かせた幅広い擦り跡で、濃いほど余白を減らす。薄いは重なりの黒みを抑える |
| ペン・ロットリング | ペンはわずかなインクのむら、ロットリング（保存済みScoreだけ）は均一で硬い製図インク |
| チョーク・クレヨン | チョークは紙の目に乗る粉で、下に粉の薄い膜があり、地は直接抜けない（render engine 85。下の段落）。クレヨン（保存済みScoreだけ）は蝋の擦れを持ち、チョークより面を覆う |
| ガッシュ・太筆・細筆 | 少し曲がった筆の帯の筋。帯の向きは塗りごとに水平±60°でseedから決まる。帯の外側も通常0.92の濃さで塗り、地の透けは最大8%。濃いは0.96、薄いは全体を0.55倍にする（render engine 68）。その上に、同じ色を暗くした帯を、帯から35°回して重ねる（render engine 88。下の段落）。ガッシュは細筆の型紙を使う。太筆・細筆は保存済みScoreだけ |
| エッチング・ビュラン・ドライポイント | エッチングは面ごとに向きと間隔を変えた細かい平行線で、線の太さを片側へ変え、濃い面の太い側だけに交差線を引く（下の「歳時記 v3 の画材」）。ビュランはシャープで制御された彫線。ドライポイントは柔らかく毛羽立つ黒い線。彫線の並びは規則性を崩す。ビュラン・ドライポイントは保存済みScoreだけ |
| 水彩・オイルパステル・ペインティングナイフ | 水彩は淡い塗りに顆粒と滲み返し、縁の内側の色の溜まり。オイルパステルは短く少し曲がった運びを、向きのゆっくり変わる流れに沿って重ねる。ペインティングナイフは少し曲がった平らな面を大きい面から重ねる（下の「歳時記 v3 の画材」） |
| 油彩 | 幅広い筆跡と、選択色の色味を保つまばらな明暗の筋。濃いは筋を増やして強め、座標を軽量化し、薄いは筆跡の絵具を透かす。閉じた形と点の薄い塗りは、面全体の不透明度を0.55倍にして紙を透かし、縁の濃さは変えない（render engine 115） |
| デジタル | 輪郭と同じ方眼の升に5色の点描と白い走査線・淡い光を重ねる。上は水色・下は桃色へ色相を回す。濃いは明度を下げ、薄いは明度を上げる |

チョークの塗り（閉じた形と点）は、粉が紙の目の凸に引っかかって残り、凹には入らないことで描く（render engine 85）。紙の目は細かく等方の場で、作品の描画の種だけから決まるので、作品のどのチョークの塗りも同じ紙の目を読む。紙の目の重みは0.6に支持体の粗さ（`tooth`。紙1.0、画用紙1.4、キャンバス2.4など）を掛ける。手は縦横2回のこすりで塗り、押す強さが帯の筋になる（重み0.2）。こすりごとの粉の乗りは、紙の目と筋を重みで混ぜた値の直線（傾き9、切片は通常−4.05・濃い−3.6・薄い−4.6）で決まり、粉は2回分積もる（1−(1−a₀)(1−a₁)）。積もった粉の下に粉の薄い膜（通常0.35・濃い0.45・薄い0.20）を敷くので、地は直接抜けない。紙の目と筋は透明度だけの画にしてから混ぜる（SVGのarithmeticは透明度を掛けた後の色で計算するため）。チョークの線・輪郭は変えない。値はreferenceの`weight_properties.chalk_fill`。

薄い塗りの閉じた形（円・楕円・四角・三角・多角形・雲形・三日月）は、さばきの濃淡を面だけに掛ける（render engine 83）。面は道具の濃さの包み（ロットリングは不透明度、ペン・鉛筆・銀筆・クレヨン・チョークは粒のfilter、ガッシュ・細筆・太筆・ビュラン・ドライポイントはmask、Compatは不透明度）に入れ、縁はその包みの外、面の後ろに描く。縁の形は変えず、濃さは同じ道具の薄い空の形の縁と同じ（道具の線の不透明度×0.55）とする。ロットリングと製図ペンの薄い面は不透明度0.30とする（それまでは0.55）。面が澄んで透け、その上に縁が立つので、おもての塗りとさばきの薄いの組み合わせで、ガラスのような透明・半透明を描ける。縁を包みの中に置くと、縁も面と一緒に粒やmaskを受けて淡くなり、面より濃い縁が出なかった。点・油彩・デジタルと、程よい・濃い塗りは、縁を包みの中に置いたままとする。

太筆・細筆の帯は道具ごとに一枚の継ぎ目のない型紙（細筆320・太筆512、短辺1000当たり。ガッシュは細筆の型紙）を作品に一度だけ定義し、各塗りはその型紙を自分の中心の周りに回転・ずらして参照する。塗りの数が増えても、1つ当たりのSVGは小さなpatternとmaskの2組（明るい帯と暗い帯）だけ増える。筆跡の向きはnoiseではなく帯の図形で作る。この形に決めた時（render engine 68）のresvg 0.48はgroupの回転をfeTurbulenceへ反映しなかった。0.50.0からは反映する。粒子や線は小さな共有pattern／mask／filterで表し、油彩はfilterを使わずpathで表す。油彩の塗り幅と間隔は基準の3倍とし、閉じた形の油彩の塗り1つは最大24本の筆跡、作品内の油彩の塗り全体で120本（1つ当たり最低3本）を分け合う。大きな油彩の塗りが多い作品では筆跡を太くしてSVGの大きさを抑える（render engine 67）。明暗の筋の色は選択色をOKLCHで動かして作り、黒へ寄せたり白を混ぜたりしない。暗い筋は明るさ−0.045・鮮やかさ×1.06・寒色（色相250°）へ最大4°、明るい筋は＋0.030・×0.94・暖色（75°）へ最大4°とし、濃いと線・弧は−0.070・×1.08・5°／＋0.045・×0.92・5°とする。sRGBに収まらない色は色相と明るさを保って鮮やかさだけを下げ、鮮やかさ0.025未満の選択色には淡い寒暖の色味（鮮やかさ0.008）を与える。筆跡ごとの色むらも同じ空間で、明るさ±0.008・鮮やかさ±4%・色相±1.5°とする。筋は筆跡ごとに通常2〜4本・濃い3〜5本で、位置・幅（筆跡の幅の0.012〜0.03、線と弧は0.024〜0.05）・始まりと長さを種で決め、筆跡の途中から始まり両端で細って消える。暗い筋と明るい筋を対にしないが、濃いでは筆跡ごとに最大1組、左上の光に向いた側へ明るい筋を添える。筆跡がその中央値の35%より細い所では筋を細らせる。輪郭の筋は2本まで（濃いの対の1本を除く）とする（render engine 75）。油彩の塗りの筆跡には、手の線の出来事（1つの標本だけで起こる引っかかり・かすれ・直し）を起こさない。塗りは筆跡を並べて面にし、筆跡を横へ3倍に広げるので、1点の出来事が筆跡を X の形にくびらせ、筋を Z の字に折っていた。油彩の線と輪郭は、手の癖として出来事を保つ（render engine 78）。油彩の塗りの筆跡の揺れ（横の揺れと幅の揺れを作る雑音）は、筆跡の長さではなく筆の大きさを物差しにして引く。雑音は筆跡の幅の8倍の長さに当て、それより短い筆跡はその一部だけを使い、長い筆跡は今までどおり自分の長さに当てる。筆跡の長さを物差しにすると、短い筆跡では波が数個の標本に詰まって標本ごとに横へ跳び、塗りを横へ3倍に広げた後に筋がギザギザに折れていた（render engine 79）。濃いの座標簡略化は短辺1000当たり許容差0.25（拡幅前）、薄いの各筆跡opacityは0.54とする。下地と輪郭を拡幅しない。Compatはfilterを持たない近似表現であり、Displayと同一画像とはしない。

描き手の手は、一つの形を一様な面と一本の帯で描かない（render engine 88。作者が試作のシートで選んだ4つ）。
- **筆の塗りの濃淡**：ガッシュ・太筆・細筆の塗り（Compat以外）は、下限0.92の今の塗りの上に、同じ色を暗くした帯を重ねる。帯は同じ型紙を、明るい帯から35°回し、別の種でずらしたもので、下限を持たず不透明度0.6で置く。暗くする割合は色の相対輝度Yで決め、0.45以下で0.72倍、0.95以上で0.94倍、その間は直線とするので、白の面は白のまま帯の濃淡を持つ。重なった塗りが一つの平らな塊に溶けず、形ごとに筆の向きで分かれて見える。
- **質感の下の薄い塗り**：質感の語（刷き・刷毛目・粒・点描・平行線・交差線・メゾチントなど）を持ち、塗りの無い閉じた形は、同じ色の薄い塗り（通常0.12・濃い0.18・薄い0.072）を質感の痕の下に敷く。

**粒・点描・アクアチント（render engine 104）**：粒は向きのある筆致を紙の歯で途切れさせる雑音の面で、SVG の feTurbulence を覆う割合の分位で切り、道具の線の不透明度の 0.6 を使う。Editable・Compat は filter を使わず平らな調子とする。アクアチントの字で描く面はメゾチントの深い調子に紙がのぞく細かい明るい点を置き、左上へ磨き出した明るみを持つ。点描は 30 cm の紙で直径 0.8 mm の同じ大きさの丸い点（細かいは 0.5 倍、粗いは 2 倍）を揺らした格子から間引く。覆う割合は左上の平均の 0.35 倍から右下の 1.65 倍へ傾き、平均は 0.22 × 詰まり方の倍率の平方根。Display・Editable は画面の原点から一辺 6 cm × きめの倍率のタイルを敷き、同じ色・きめ・詰まり方の面で共有する。点の順位で分けた 8 層で調子を 8 段にする。直接の点がタイルの 4 分の 1 より少ない面と Compat は直接の点で描き、1 面 24,000 点を超えると覆う割合を保って点を大きくする。雑音の周期は、描き手が画面の単位で計算するため 0.33 mm を下限とする。以下の engine 89・90 の説明は当時の記録で、この 3 面には本項が優先する。
- **線の乱れは長さに比例**：手の線の出来事（引っかかり・薄れ・直し）と紙の応答（にじみの膨らみ・歯のかすれ）は、線1本あたりではなく、標本40個（短辺の約0.8の長さ）あたりの割合で起こる。数の上限は標本の数の1/12（少なくとも2）と1/8（少なくとも3）で、長い線ほど多く、短い線では少ない。標本の上限は257（それまでは129）。描画117から、線と輪郭の薄れは、薄れる直前の標本の幅を紙の短辺が1000になるように換算して決める。幅4以下は元の幅の4%を残し、4から16まで残す割合を滑らかに増やし、16以上は細らせない。塗りと面の筆跡は従来どおり4%を残す。
- **細筆とペンの縁**：細筆とペンも縁を荒らすtexture filterを持つ（変位は細筆0.6・ペン0.35、`baseFrequency`は0.45・0.8）。ガッシュは細筆のfilterを使う。どの道具がfilterを持つかはreference §6の`texture_filter`が正とする。

**質感の置き方（render engine 89、DDL 24）**：名前の付いた質感（刷き・刷毛目・粒・点描・平行線・交差線・アクアチント）は、Scoreの`surface.density`と`surface.scale`を、既定（どちらも0.35）からの差Δとして読む。密度は痕の数を、0.85で4倍、0.05で4分の1にする（その間は指数で、既定より上は4^(Δ/0.5)、下は4^(Δ/0.30)）。大きさは痕一つを、0.90で2倍、0.05で2分の1にし（2^(Δ/0.55)、2^(Δ/0.30)）、数をその2乗で割るので、覆う広さは変わらない。刷きと刷毛目は、密度が帯の幅を変えずに帯の間隔を詰め（6pxより詰めない）、大きさが帯の幅と間隔を広げる。平行線・交差線は、大きさが線を太くして間隔を広げ、密度が間隔を詰める（線の幅の2.2倍より詰めない）。塗りを持つ質感（`filled`、したじの下塗り）は、薄い塗りの代わりに道具の塗りを敷き、その上の質感の痕を、塗りの色の相対輝度が0.45未満なら白へ45%寄せ、それ以上なら0.62倍に暗くして、不透明度を2倍（0.75まで）にする。痕の種は、密度・大きさを既定に、塗りを無しにそろえた命令から取るので、きめ・したじの語を足しても痕の配置や帯の向きは回らない。保存済みScoreにしかない薄墨・にじみ・紙目は、欄を今までどおりに読み、種も変えない。欄が既定の質感は render engine 88 と同じに描く。古いScore（DDL engine 45以前と、記録の無い作品）のうち、名前の付いた質感を塗りと一緒に持つ面は下塗りとして、既定でない密度・大きさで持つ面は新しい倍率で、描き直したときに描かれる。保存したSVGは変えない。

**粒と刷きの面（render engine 90）**：粒は、面と同じ大きさの1枚のtileに、固定tileの時と同じ面積あたりの数の粒を一様にばらばらに置き、輪郭の内か、輪郭まで粒の届く距離の内のものだけを残す（粒の大きさ0.55〜1.65倍・濃さ0.45〜1倍の幅は今までどおり）。それまでの一辺0.08単位のtileは同じ粒の並びを繰り返し、粒が格子に並んで見えた（作者の指摘、2026-10-22）。閉じた面の刷きは、1つの向きの掃きの帯を不透明のまま1つの群に描き（帯の体の後に筋）、透明度（面の不透明度×0.5×1.2）と、道具の変位に短辺1000当たり太筆3・細筆1.5（ガッシュも）・ほかの道具2のぼかしを加えたfilterを、その群に一度だけ掛ける。同じ向きの帯は重なっても濃くならず、向きを変えた2回目の掃きとの重なりだけが濃くなる。帯の群は、道具のfilterで荒らした面の輪郭のmaskで切り、輪郭の外へ出さない（Compatはmaskを付けない）。それまでは帯ごとの透明度が重なった所だけ段々に濃くなり、その境が昆布の縞に見え、帯の端と角とfilterの変位が輪郭の外へ出ていた（作者の指摘、2026-10-22）。1.2は、作者のBuild 1309のバッチで面の内の平均の濃さが変わらない値として較正した。保存済みScoreの薄墨（`wash`）・紙目、点描・平行線・交差線・アクアチントは変えない。にじみの語は今までどおり、輪郭と面を包んで外へにじませる。保存したSVGは変えない。

**刷毛目の面（render engine 91、DDL 25）**：刷毛目は、刷きと同じ帯（形・間隔・幅・向き・少し角度を変えた二度の掃き。ガッシュ・水彩・太筆・細筆は平筆）を、帯ごとに透明度（面の不透明度×さばき×下塗り×0.5）を持たせて重ね、重なった所を段々に濃くする。render engine 89 までの閉じた面の刷きの描き方である。帯の群は刷きと同じ輪郭のmaskで切り（Compatはmaskを付けない）、刷きの膜のぼかしは掛けない。面の種は質感を刷きに置いた鍵から作るので、同じ文の刷きを刷毛目に替えても帯の向き・置き場・幅は変わらず、重なり方だけが変わる（2026-10-22 作者決定）。SVGでは、面の群`surface_<命令>_<痕>_brushmarks`の中の`surface-brushmarks-inside-v1`の群に、帯（`surface-stroke-v1 surface-brushmarks`）を描く。刷毛目を持つ作品だけがScore 0.22.0になり、ほかの作品のScoreと絵は変わらない。

**太い帯（render engine 92）**：作者が挙げた4作品（2026-10-23）で、太い・ごく太いの刷きの線と弧は、荒い太線が縞のような筆跡で描かれ、作品全体のスケール感を損なっていた。帯の幅（ごく太いで短辺の15〜18%）と、帯の幅に比例する揺れと筋が、太い帯を細い筆跡の拡大にしていた。そこで次の5つを変えた（試作のシートで、作者が部分ごとに選んだ）。(1) 太い・ごく太いの線・弧の帯は、既定の幅の3倍に、太さの語が丸筆に足す幅だけを足す（太筆 60→36・150→66、細筆 20.1→12.7・45→21、油彩 81→51・180→84。保存済みの薄墨も同じ）。抜きの長さもこの帯の幅で決まる。閉じた形の面の刷き・刷毛目の帯は3倍のまま。(2) 刷き・薄墨の線と弧の中心線の横の揺れと、引っかかり・直しの横のずれは、帯の幅でなく丸筆の幅（太さの語の幅）に比例させる。揺らぎ（波など）を持つ線は、中心線を揺らぎの形から作るので変わらない。(3) その運筆のノイズ（揺れと筆圧の幅）は、1周期に4点以上ある段だけで作る（1本の筆跡に2^k周期の段kは、点の数÷2^kが4以上のときだけ足す。段1は常に足す）。点の間隔より細かい段が点ごとの折れ（ジグザグ）になり、帯の毛の筋がそれを平行になぞって縞に見えていた。(4) 毛の筋を、帯の幅に比例する本数の細い筋にする（平筆は下の「毛の筋」。油彩の線・弧は、幅15ごとに1本と自分の本数の多いほうで、筋の太さは2.5まで。どちらも短辺1000当たり）。(5) 道具の質感のfilter・刷きの膜のfilter・乾いた塗りのburrを、ほかのfilterと同じくsRGBで計算する（`color-interpolation-filters="sRGB"`）。既定のlinearRGBの8 bitでは黒に近い色が数段にしかならず、resvg（Serverのサムネイルと書き出しの画）のぼかしで、黒い帯の中の明るい筋から灰色の帯が広がっていた。保存したSVGは変えない。

Typed DDLのさばきは、対応する図形の塗り・質感・線・弧へ、道具ごとのnormal／dense／faintとして届く。Pointの明示surfaceや開いた痕の刷毛目など、面の未対応組合せはさばきと独立に診断する。開いた痕で受理して保持する質感と、そのRendererの描画効果は§3.1の境界を保つ。通常Server／Web／Androidの共有typed経路がこの意味を使用する。

#### 筆の刷き（平筆）

ガッシュ・水彩・太筆・細筆の刷き（`sweep`）は平筆の筆跡で描く（render engine 77。抜きと毛の筋は render engine 82。ガッシュ・水彩は render engine 95）。ガッシュは以下の細筆の値を使う（筆の大きさは細筆と同じ9）。水彩の筆の大きさは帯の幅15で、毛の筋の本数は太筆の決め方（平方根の1.3倍）を使う。対象は刷きの線と弧、閉じた形の刷きの掃きと刷毛目の帯（render engine 91）で、塗り・保存済みScoreの`wash`（薄墨）・ほかの道具の刷き・輪郭は丸筆のままとする。平筆が変えるのは筆跡の形と筆跡の中の筋だけで、中心線は丸筆と同じ運筆の点を通る（刷きの線と弧の運筆は、上の「太い帯」の帯の手。render engine 92）。

- **幅**：ほぼ一定とし、入りも抜きも尖らせない。筆圧で±10%動き、紙の応答（にじみの膨らみと歯のくぼみ）は丸筆の4分の1だけ受ける。丸筆と同じだけ受けると、にじみの所で幅が1.42〜1.7倍に膨らむ。筆では、紙の歯で筆跡が切れることはない。
- **筆の向き**：曲がった線と弧では進む向きに直角に保ち、曲がっても幅を保つ（作者の選択）。まっすぐな線と閉じた形の掃きでは、線全体の向きに直角とする。
- **入り**：全幅の直線の縁から始まる（四角い入り）。
- **抜き**：終わりがかすれて、筆跡が細る。かすれの長さは筆の大きさ（その筆で刷きの線を引いたときの帯の幅。短辺1000当たり細筆9・太筆24で、細さの語で変わる。太い・ごく太いの線・弧は、上の「太い帯」の帯の幅。render engine 92）の1〜2倍を種で決め、線・弧・閉じた形の掃きで同じにする。線や掃きの長さには依らない（かすれは筆の大きさで決まる、という作者の指摘による）。かすれの間で、筆跡の幅を全幅から55〜65%（筆跡ごとに種で決める）へ、中心線の両側から等しくまっすぐ細らせ、終点の縁は四角いままとする。毛の束には割らない（束に割れる抜きは房飾りやフォークの先のように見え、筆以外の画材に見える、という作者の指摘による）。かすれの長さの2倍より短い線と掃きは、墨が切れる前に筆が離れるとみて、細らずに四角く終わる。
- **毛の筋**：筆跡の幅（短辺1000当たり）の平方根を細筆0.9倍・太筆1.3倍して四捨五入し3〜8に収めた数より、2本少ない本数（2〜5本）を、進む向きに平行に入れる。6割は入りから始まる濃い筋（墨の多い入り）、残りは筆跡の5〜25%から始まる淡い筋で、どちらも細り始める所の手前で終わる。色は選択色をOKLCHで明るさだけ−0.0175／＋0.015動かし、色相と鮮やかさを保つ（sRGBに収まらない分は鮮やかさだけを下げる）。幅は筆跡の0.025／0.02（短辺1000当たり0.5以上）で、端はbuttとする。明るさの差は render engine 77 の4分の1で、筋が全長に通る縞として目立たないよう、作者が段を並べたシートから選んだ。細る縁と筋の座標は0.01 pxに丸める。線・弧の帯で、筆跡の幅（短辺1000当たり）を4で割って四捨五入した数（60まで）がこの本数より多いときは、その数の細い筋に替える（render engine 92）。細い筋は筆跡の幅の4〜96%に均等に置いて一本ずつ種でずらし、幅は濃い筋0.5〜1.0・淡い筋0.4〜0.8（短辺1000当たり）、明るさの差は上の段の0.6〜1.4倍を一本ずつ（平均は同じ）とする。濃い筋は入りから0〜8%、淡い筋は5〜30%で始まり、終わりは上と同じ決め方とする。一本ずつ横に±0.6（短辺1000当たり）、1本の筆跡に1〜2周期の緩い揺れを持たせ、隣の筋と正確な平行にしない。細い筋は一本ずつのpath（class `flat-brush-streak-fine-v1`）とする。閉じた形の面の帯は2〜5本のままとする。
- **透明度**：筆跡と筋は不透明に描き、道具の透明度は、道具のtexture filterを持つ要素（線と弧の筆跡のg、閉じた形の掃きのg）にまとめて掛ける。透明度を持つgをfilterのgの中に入れ子にすると、拡大して切り出した画で筆跡の一部が欠けた。

#### 歳時記 v3 の画材（render engine 95）

歳時記 v3（§3.3）の道具は次のように描く。描き方と量は、作者が試作のシートで判定し選んだもの（2026-10-31）である。

- **ガッシュ**：細筆の描き方の全ての道（手の揺れ、紙への乗り、質感のfilter、塗り、平筆の刷き、自由線の組み方）を通り、太い・ごく太いの幅だけが違う（§13.4）。
- **エッチング**：線・輪郭・平らな塗りを自分の描き方で描き、質感の面（平行線など）と版の地はドライポイントの道を通る。線は、一定の太さの中心の線に、丸い端と腐食の縁の細かい揺らぎ、ときどき線のわきの小さな点を持ち、線ごとに腐食の深さ（太さ0.72〜1.34倍、濃さ0.82〜1倍）を変える。塗りは細かい平行線で、面ごとに向き（0〜180°）と間隔（0.9〜1.15倍）を変え、線の太さを面の中で片側へ0.45倍から1.45倍に変える（濃い色は光と反対の側、明るさ0.6を超える淡い色は光の側を太くする）。さばきと色の効果を掛けた後の不透明度が0.7以上なら、交差線を太い側にだけ引く。
- **水彩**：痕の群を半透明（不透明度0.65）で重ね、重なった所が濃くなり、下の色が透ける。塗りは淡く、顆粒と白っぽい滲み返しを持ち、縁の内側に色が溜まる。刷きは平筆の帯で描く（上の「筆の刷き」）。試作は乗算（`mix-blend-mode:multiply`）で重ねたが、画面表示のSkiaが乗算を描かないので使わない（2026-10-31 作者）。色の違う水彩が重なると、減法混色でなく上の色に寄る。塗りの縁はノイズの地図でずらして荒らし、地図は値の真ん中に合わせるので、塗り全体は指定した形の位置に載る（render engine 115。それまでは形が大きいほど右下へ偏っていた）。描画121から、輪郭の外接箱の短辺を s 画素とし、100画素（高さ1000画素の紙の1割）まではずらす量を従来の (0.03 × s)²、それより上は 9 × (s ÷ 100) とする。100画素で値がつながり、大きな面では短辺に比例する。縦長の紙でも境は100画素である。
- **オイルパステル**：線は、縁（紙の歯で34%が抜ける）と芯（抜けは5%、幅は62%）の2層と、中ほどの薄い艶で描く。塗りは、短く少し曲がった運びを、形の中でゆっくり向きの変わる流れに沿って不規則に重ねる（運びごとの明るさの差は±5%）。
- **ペインティングナイフ**：一引きを一つの印にする。線では、一引きを幅の約14倍（0.8〜1.2倍のばらつき）にして線に沿って曲げ、45°より曲がる所で分ける。置いた所に絵具を盛り（光の側に短い盛り上がりの筋、反対側に影の筋）、そこから終わりへ薄く伸ばす（不透明度は線で0.9、塗りで0.8まで下がる）。一引きの40%は終わりがかすれて細い筋に割れ、残りは持ち上げた縁と短い尾で終わる。塗りは、長さが幅の2.4〜3.6倍の少し曲がった面を、大きい面から重ねる。光は左上の一つで、エッチングの陰と同じ向きである。
- **さばき（render engine 102）**：程よい・省略は従来の塗りのまま。水彩の塗りは薄い・程よい・濃いの順に面と縁の不透明度を0.55・1・1.55倍し、濃いほど縁の溜まりと重なりを強める。オイルパステルは線と塗りで紙目の抜けを薄いほど増やし、濃い線と塗りに擦り重ねの跡を加える。塗りの下塗りの抜けは0.36・0.18・0.04、運びの抜けは0.30・0.14・0.03、運びの幅は0.75・1・1.3倍で、濃い時は各運びに幅0.65倍の重ねを置く。ナイフは薄い線と塗りをかすれさせ、濃い線と塗りに盛りの筋と影を加える。塗りの抜けは0.43・0.28・0.10、不透明度は0.68・1・1である。濃い塗りのパステルの重ねとナイフの筋は同じ顔料の色相・彩度を保ち、暗い側の明るさを元の20%または0.10の小さい方まで下げ、ナイフの明るい稜は0.06まで上げる。色域と8ビットの丸めで条件を満たせない分は明るさの変化を縮め、黒や白を混ぜない。エッチングの塗りは不透明度を0.55・1・1.3倍（上限1）し、その結果が0.7未満なら平行線の間を広げ、0.7以上なら太い側に交差線を加える。濃い時はさらに線間を0.7倍にする。Compatは水彩・オイルパステル・ペインティングナイフ・エッチングの塗りを平らな面で描き、薄い・濃いを面の不透明度に掛ける（render engine 115）。ペンの濃い線には端と曲がりのインクの溜まり、油彩の濃い線には明暗の筋を加え、線の外形の幅は変えない。
- **色の混ぜ**：その作品のScoreの別の色（解決した色）を、道具の痕の一部に入れる。ペインティングナイフは一引きの30%が別の色へ55〜90%寄り、水彩は30%（縁の溜まりの一部が別の色へ寄り、面の中に別の色の淡い斑）、油彩は運び（線の一本・塗りの運び）の12%に、別の色へ35〜55%寄った細い筋を入れる。オイルパステルは混ぜない。どの痕に入れるかは種で決まり、DDLに語は要らない。保存済みScoreの油彩も、再演すると混ぜが入る（保存したSVGは変わらない）。
- **filterの範囲**：水彩の滲み・エッチングの腐食・オイルパステルの縁の荒れは、痕ごとのfilterで作る。filterの範囲は、痕の座標の四角に、filterが広げる分（線の太さの半分、ぼかしの4σ、ずらしの動く量）を足した広さである。user spaceの%で書くと範囲が画面の大きさになり、痕一つごとに画面全体のノイズを計算して、作品のPNGを作る時間が同じ作品の今の道具の、エッチングで最大48倍、オイルパステルで最大17倍になった（試作）。ずらし（`feDisplacementMap`）は`scale`を仕様どおり1回だけ掛ける量で書き、地図は不透明にする。coreが同梱するresvgもそのとおりに描く（§12.14）。
- **画面表示とCompat**：4つの画材は画面表示（Skia）の照合表の内に収まる（`linearGradient`の`gradientUnits`と`path`の`stroke-linejoin`を照合表に足した）。filterも`clip-path`も使わないCompatでは、4つの画材は普通の線と面で描き、`texture_degraded`に記録する。

**揺らぎのノイズ種別:**
- **ホワイトノイズ**: 各点独立・相関なし・ギザギザ
- **パーリンノイズ**: 連続的・隣接点が似る・滑らかな波
- **1/f揺らぎ（ピンクノイズ）**: 自然界に多い・人間が「自然」と感じる

手描きの線は手の慣性から連続性を持つため、パーリンノイズ寄りが自然。

#### 相の筆（render engine 106）

楽譜の `process`（こうてい、§3.1。Score 0.25.0）は痕の描き方だけを変え、置き場と大きさは変えない。`process` を持たない楽譜は render engine 105 とバイトまで同じに描く。

- **削り跡（`scraped`）**：痕を描いてから、ナイフが帯ごとに絵具を取る。帯は痕ごとに一つの角度で走り、幅は `unit × (0.022 + 0.03h)` で、箱の短辺の 1/3 を超えない。帯の間には細い畝が残り、一つの刷きは遅れて始まり、手前で止まることがある。線・自由線の箱は両端から作る（自由線は長さの 0.35 だけ広げる）。Display・Editable・Live は命令の組に alpha mask を掛ける。紙と四方に同じ幅を足した広さを白にし、縁の揺れる帯を抜き、帯の中に途切れた名残の線を置く。痕の外には何も足さない。絵具と名残が箱の 5% を下回る時も痕は描き、`process_scrape_residue_small` を警告する。
- **塗り残し（`reserved`）**：その命令は痕も組も出さない（Live の組の id はそこを飛ばす）。見せる塗り残しの形を、重ならない欠片の和に溶かし、紙と合わせた evenodd の alpha mask 一つ（`process-reserve`）にする。mask は、和と交わる箱（0.03 画面単位広げて見る。物の型・弧の対の塗りのように箱を持たない組は交わるとみなす）を持つ組の属性 `mask` に付ける。組の深さは変わらず、交わらない組は塗り残しの無い作品と同じに書く。命令の組を持たない Display は、塗り残しのある作品だけ、交わる痕を一つの `<g mask>` に包む。地の層には掛けない。行ごとのアニメーションのコマは、そのコマまでに見せた命令の塗り残しだけを持つ。作品全体の走査（色の混ぜ・油彩の塗りの回数・版画の地の調子・肌理の filter）は塗り残しを飛ばす。警告：塗り残しと交わる組が無い時 `process_reserve_unused`、ほかの描いた痕の箱の半分を超えて覆う時 `process_reserve_covers`（覆われた命令の番号）、重なる塗り残しの塊が辺の対 3000 万を超えて溶かせない時 `process_reserve_too_complex`（その塗り残しは描かない）。
- **重ね描き（`restated`）**：不透明度 0.42 の演奏を 3 回重ねる。後の演奏は、痕の短辺の 20% だけ交互の側へずらす。0.006 画面単位を下限とし、痕の短辺の 25% を超えない（render engine 107。106 は短辺の 3% と 0.0045 画面単位の大きい方だった）。形（雲形の輪郭・自由線の道筋・障害物）はどの演奏も同じで、手・肌理・id（`-t1`・`-t2`）だけが変わる。資源の見積もりと痕の数の上限は 3 倍に数える。
- **閉じた弧の対**：どちらかの弧が `process` を持つ時、対の塗りと二つの弧を語の無い時と同じに描き、`process_dropped_on_arc_pair` を警告する。
- **Compat** は mask を書かない。塗り残しは、塗る範囲の切りの判定を裏返して、交わる痕の絵具を切り、塗り残しの外だけを残す。削り跡は同じ帯の列のうち箱と交わる帯で切り、痕の長辺（紙の短辺を 1000 単位として 64 未満・256 未満・それ以上）で 6・12・24 本に束ねる。帯の縁は真っすぐで、名残の線は描かない。命令ごとに、削り跡の予算と、その命令を切る塗り残しの予算を別に一つずつ持ち、写しと演奏で分け合う（仕事 1,000 万・SVG の増分 512 KiB）。痕は 3 段を通る。(1) 見積もり E(E−1)/2 + E×H（E は痕の辺、H は帯の欠片）とバイトが収まれば、描いた形のまま切る。(2) 収まらなければ、物の輪郭（線は中心線を太さで膨らませた輪郭）を物の色で塗った一つの path に替えて切る（肌理・滲みは無い）。(3) それも収まらなければ切らずに描き、命令ごとに 1 件、`process_scrape_kept` か `process_reserve_kept` を `reason`（`work`・`vertices`・`nodes`・`bytes`・`unsupported`）付きで警告する。塗り残しが組を省くことは無い。重ね描きは Compat でも 3 回の演奏で描く。
- **3D の形**（任意の実験）：削り跡は削らずに描き、塗り残しは形を作らず、重ね描きは一つの立体にする。`process` を持つ命令ごとに、表示上の近似 `process_approximated:<命令の番号>` を 1 件足す。閉じた弧の対の弧は 2D と同じく語を外す。

Compat の `texture_degraded` は、見せる命令に削り跡がある時（帯は粗く、名残の線が無い）と、痕を素の輪郭から切った時（段 2）にも真になる。


### 13.6 運動語彙のカテゴリ

Saijiki（歳時記）に「ゆらぎ（movements）」カテゴリを追加する。

**日本語版「ゆらぎ」:**

| 次元 | 語彙 |
|---|---|
| 振幅 | 小さく、大きく |
| 周波数 | 小刻みに、ゆるやかに |
| 質 | 揺れる、波打つ |
| 広がり（歳時記上は「さばき」） | にじみ |

`にじみ`は歳時記 v4 では「さばき（handling）」に置かれ、内部・Macro の `variation` カテゴリで `spread` 次元（`ink_spread:"bleed"`）として独立に届ける。DisplayとEditableでは輪郭と面の痕を合わせてから適用する。filterの範囲は、紙の四方に12単位を足した広さを、痕の描かれる箱（線の太さ・子のfilterの範囲・user spaceのclip-pathを含む）に滲みの届く距離（1000単位の画面で9単位と少しの余り）を足した広さで切ったもの（render engine 105）で、箱が求められない痕は紙の広さのままにする。雑音は `stitchTiles` を使わず、基準の周波数を、104 の stitch が等倍で出していた値（104 の範囲の幅で、軸ごとに周期の整数倍へ寄せた値）の数で書く。等倍では 104 の画と同じで、描く大きさに依らない。Compatでは痕を残してにじみを省き、`texture_degraded`に記録する。Wave / Perlinや点描surfaceと併用できるが、単独でPerlinを補わず、強度語を増やさない通常の広がりに留める。v1の`滲む` / `blurring`は、歳時記 v2 の移行でこの語へ書き換え、v2は読まない。

**英語版「movements」:**

| Dimension | Vocabulary |
|---|---|
| amplitude | narrowly, broadly |
| frequency | tightly, loosely |
| quality | swaying, undulating |
| spread (under `handling` in Saijiki) | bleeding |

配置のばらつきは ゆらぎ ではなく、うごき（散らす）と arrangement（layout / path / jitter）が担う。

Shared compilerでは、通常DDLと宣言済みflat Macroが一つのresolverを通る。`narrowly` / `broadly`はFine / Broad、`loosely` / `tightly`はSlow / High、`swaying`はPerlin、`undulating`はWaveへ写す。`bleeding`は独立した`ink_spread:"bleed"`へ届く。v1の語（`fine`・`large`・`slowly`・`quickly`・`trembling`・`blurring`）は、歳時記 v2 の移行で書き換え、v2は読まない。振幅／周波数／質の三slotが全て無ければ`Instruction.variation=None`、一つ以上あれば不足するslotだけをMedium / Medium / Perlinで補う。ただし、質の無い振幅は補いに使わずに外し、lowererが診断`fluctuation_amplitude_without_quality`を出す（方針の`amplitude_without_quality: omitted`、DDL engine 68）。明示値が優先し、三次元は独立である。`swaying`からFineやHighを推測せず、にじみ単独でvariationを追加しない。Sourceやtyped meaningへdefaultを注入せず、既存geometry-resolution-policyのauthor-resolved omissionがこの共通定義をattestする。

### 13.7 Nature plugin による現象の揺らぎ

`Nature.leaves`は、若葉、下草、青葉、紅葉、落葉、枯草、枯葉の七つの同梱MacroDefinition v2（`inku.plugin-package.v2`）をshared catalogから通常のlock / expansion境界へ接続する。definition は閉じたtyped parameter、bounded repeat、typed transform、deterministic bounded varyからcore meaningをemitし、raw Score field、renderer命令、noise algorithmを直接書かない。Server・Apple クライアント・Android は同じcatalogを表示と解決に使う。

この接続は外部コードのruntime loaderや、`Nature`名前空間全体の公式registryを意味しない。プラグインのdata-only packageは§4のとおり登録できる。`Nature.雨`と`Nature.風`は概念例であり、同梱catalogのentryではない。v1.70 のhard-coded Nature展開はlegacy compatibilityであり、新規semantic canonや恒久fallbackではない。保存済みScore / expanded artifactを優先し、欠落を別図形へ黙って変えない。

### 13.8 Renderer での揺らぎ生成

揺らぎの乱数生成は **Renderer 層**で行う。JSON Score では行わない。

**設計の根拠:**

| 層 | 役割 | 決定性 |
|---|---|---|
| DDLテキスト | 記述（母語） | 決定的 |
| 正規化DDL | 解釈（コア語彙） | 決定的 |
| JSON Score | 楽譜（構造化指示） | 決定的 |
| **Renderer** | **演奏（揺らぎを実現）** | **非決定的** |
| SVG | 出力（一回性） | 都度生成 |

JSON Score は「楽譜」であり、演奏そのものは含まない。楽譜には揺らぎの「指示」（amplitude, frequency, quality）は含まれるが、具体的な乱数値は含まれない。これにより：

- 同じ JSON Score から Replay すると、毎回違う SVG が生まれる（既存のAndroidアプリの機能）
- JSON Score がアーカイブとして意味を持つ
- 揺らぎのシード値を変えれば同じ楽譜から複数の演奏が生まれる

**演奏の自由度は二スケールある（v1.51）:**

| スケール | 実体 | 記述箇所 |
|---|---|---|
| ミクロ | 線の震え、滲み、粒、擦れ | §13.9 variation |
| マクロ | 関係・領域として記された配置の演奏時解決 | §14.4 逐次解決 |

楽譜は「前の線に触れない、狭い間隔で」と関係を記し、演奏がその都度の位置を決める。これにより「同じ楽譜から毎回違う演奏」が、数px級の震えではなく構図レベルで成立する。従来の実装はミクロのみを実現しており、マクロの揺らぎがどの層にも割り当てられていなかった。これが出力の均質化（Build 436 で観測）の一次原因である。

**敷き詰め演奏の三層（v1.75）:** 書き手が「敷き詰める」と明示した `layout="grid"` は、(1) performance seed 由来の決定的 hash によるセル内位置の微小ずれ、(2) 各要素で位相が異なる既存 `variation`、(3) pencil / brush / chalk 等の既存 weight 素材固有の揺らぎ、の三層で演奏する。同一 Score + 同一 render seed は bit 同一であり、seed が変わると秩序を保ったまま手の差が変わる。grid は全面反復そのものが書き手の意図なので、scatter 用の偏り・fade・cluster・preserve-space・数量代表化を適用しない。

**支持体の抵抗（v2.9.16 / render engine 19）:** 揺らぎは道具の側だけにあるのではない。**絵画で地が持つ役割は、描く手に抵抗することである** — 吸い込む地では線が滲み、弾く地では掠れる。engine 18 まで地と描画は独立に合成されるだけで出会っておらず、`canvas.ground` は保存作品の 1.7%・凍結 SVG の 0% にしか無いので、地の側に条件を置いても届かない。engine 19 は**すべての作品に既定の支持体を置く**。**紙は 1 種の定数で、吸う（`absorb`）/ 弾く（`tooth`）のどちらを受けるかは道具の側の性質**である（brush は吸われて膨らみ、crayon / pencil / chalk は弾かれる。`rotring` と `computer` は機械なので紙に触れない。歳時記 v3 の道具では、ガッシュは筆と同じく吸われ、水彩はいちばん強く吸われ、オイルパステルとエッチングは弾かれ、ペインティングナイフの絵具は紙にほとんど触れない。render engine 95）。**弾かれた側では墨を置かない** — 幅を細めても最も細い道具ではアンチエイリアスに沈むので、掠れは「線が細くなる」ことではなく「白が残る」こととして作る。**切れ目は同じ `path` の subpath になるので、要素は 1 つも増えない**（§13.4 の三層は素材・運動語彙・現象の三つだが、支持体はそのどれでもなく、**演奏の最後に道具が出会う相手**として掛かる）。


### 13.9 JSON Score の variation スキーマ

JSON Score の `variation` フィールドは、次元ごとに分離した構造を持つ。

```json
{
  "variation": {
    "amplitude": "fine",
    "frequency": "high",
    "quality": "perlin",
    "dimensions": ["position_y"]
  }
}
```

| フィールド | 値 | 説明 |
|---|---|---|
| `amplitude` | `fine` / `medium` / `broad` | 振幅（運動語彙由来） |
| `frequency` | `slow` / `medium` / `high` | 周波数（運動語彙由来） |
| `quality` | `none` / `white` / `perlin` / `pink` / `wave` | 明示運動語彙から解決するノイズ種別。素材固有の演奏は独立 |
| `dimensions` | `[position_x, position_y, angle, length, rotation, radius]` | どの次元を揺らすか。`thickness` は v2.7.2 で退役した（宣言だけで Renderer が読まなかった） |

**記述者はこの構造を直接書かない**。運動語彙・weight・プラグインの組み合わせから、第二段階の構造化層が生成する。

現行実装では、道筋の揺らぎを Renderer で polyline 化して表現する。痕の太さに対する振れは `fine=0.35` / `medium=0.6` / `broad=2.0` 倍とし、次の長さに対する振れの下限とする（render engine 28 以来の値）。

道筋を振る揺らぎ（`wave`・`perlin`・`white`）は直線・弧・閉じた形・自由線に、`比 × 長さ ÷ 6 × (6 ÷ 周期の数)^0.5` を使う（render engine 103、2026-11-16 作者）。比は小さく0.032・中0.054・大きく0.135、周期はゆるやかに2・中6・小刻みに14。中に対しゆるやかは約1.7倍、小刻みは約0.65倍で、2026-10-16 の k=1 を改めた。痕の太さの振れとの大きい方を取り、`perlin` は波打つにそろえるため 1.7 倍してから長さの0.40を上限とする。雲形・三日月・点は従来のまま。直線は道筋に手の横揺れと身振りを足し、切れ目と手の出来事の見込みの数はゆらぎの有無で同じとする。接続先の中心線も描画と同じ手の揺れ（wild を含む）を持つ。製図ペンとロットリングの線（後者は保存済み Score のみ）は手の筆致を持たず、揺らぎがあれば同じ道筋を `<polyline>` で、無ければ `<line>` で描く。

描画119から、閉じた形の輪郭では、向かい合う縁が別々に揺れる幅を短辺の0.4倍までにする。上限を超えると、長辺と同じ長さの直線の揺れ幅に（1 − 上限 ÷ 元の幅）を掛け、形全体を短辺方向にしならせる。長辺に沿って同じ位置の両縁を同じだけ動かし、両端で0にする。質感の塗りと切り抜きも同じ種でしならせてから、回転や変形を施す。長辺方向だけの揺れ、雲形と三日月には適用しない。小さな丸い形も道具が太いと上限に当たる。三角の先や四角の隅では縁が交わることがある。製図ペンの楕円は塗りだけがしなる。削り跡、塗り残し、自由線が避ける範囲はしなりを含めない。

開いた線と弧は、始点と終点を Score の位置に保ったまま、揺らぎを両端へ向けて0まで収める（render engine 76）。収める長さは線の0.16（手の筆致が端で細る範囲）と波の半周期の短い方で、そのあいだを cos の形で上げる。内側の揺らぎは変えない。種で決まる波の位相（v2.0.5）と perlin の値は端でほとんど0にならないので、端だけを固定すると最初と最後の一区間が横へ跳び、筆の細い端では鬚のような細い直線になっていた。多角形の辺は、角で次の辺へ続く筆致の途中なので、角まで揺らぎを保つ。

`quality` の使い分けは以下を基本とする。

- `perlin`: 「揺れる」「小さく揺れる」などの微細で不規則な線の揺らぎ
- `wave`: 「ゆるやかに揺れる」「波打つ」などの低周期で読み取りやすいうねり
- `pink`: 境界のぼかし。歳時記 v2 のDDLの語からは届かず、保存済みScoreに残る
- `white`: 粗いノイズ的なばらつき

Shared compilerの明示揺らぎは常に`dimensions=["position_x","position_y"]`を使う。Lineは既存の直交方向、Arcとcircle / ellipse / square / cloudform / triangle / polygonは既存の内外方向のconsumerで演奏する。短線threshold、noise、seed、geometry、位置、angle、thinness、material、関係端点の契約を変更しない。Pointと未対応shapeへの明示variationは拒否する。

スキーマレベルでは variation は保持するが、DDLテキスト層のインターフェースからは見えない。プラグインや素材を実装する人だけがこの次元を扱う。

### 13.10 JSON Score の arrangement path

`arrangement` は本数・個数だけでなく、連なり方と軌跡を保持する。

```json
{
  "arrangement": {
    "count": 21,
    "layout": "scatter",
    "path": "wave",
    "margin": 0.12
  }
}
```

| フィールド | 値 | 説明 |
|---|---|---|
| `layout` | `horizontal` / `vertical` / `radial` / `scatter` / `grid` | 基本配置。`grid` は明示された敷き詰め |
| `path` | `none` / `diagonal` / `wave` / `top_to_bottom` / `left_to_right` / `right_half` | 配置軌跡 |
| `rows` / `cols` | 1〜64 または省略 | grid の行列数。両方明示時は `rows×cols` を優先 |
| `jitter` | 0.0〜1.0（既定0.12） | grid セル内の決定的な位置ずれ |

対応関係:

- 「波打つ軌跡に沿って」→ `layout="scatter"`, `path="wave"`
- 「斜めの帯」→ `path="diagonal"`
- 「上から下へ散らす」→ `layout="vertical"`, `path="top_to_bottom"`
- 「左から右へ」「横に」→ `layout="horizontal"`, `path="left_to_right"`
- 「右半分」→ `path="right_half"`
- 「放射状」「同心円状」→ `layout="radial"`
- 「敷き詰める」「格子状に敷く」→ `layout="grid"`（この明示語がある場合だけ。count の上限は layout に関わらず一律 2000）

#### 群れがどこへ置かれるか（render engine 20）

**layout が決めるのは散らばりの形であって、群れの置き場所ではない。**
展開された群れは**その instruction が述べた座標（アンカー）へ重心を合わせて**置かれ、
枠 **[0.02, 0.98]** からはみ出す分は**軸ごと・方向ごとに、はみ出したぶんだけ**縮めて収める
（相似形で群れ全体を縮めたり、枠へ丸めて印を積み上げたりはしない）。
`radial` の `center` は回転中心であり、**省略時はアンカーの周りを回る**（キャンバス中央ではない）。
**例外は `at.region` を持つ `grid` 1 つ** — 格子は述べられた領域を敷き詰めるので、
群れをアンカーへ寄せずにその領域に留まる。
engine 19 まではどの layout も置き場所を seed から決めており、
**展開後の印の 77.8% が宣言座標を参照していなかった**。

#### typed配置の中での演奏（render engine 67）

Score 0.10の`arrangement.resolved`（recipe・anchor・domain）は群れの置き場所と広がりを決める。rendererはその内側で、同じ`arrangement`の`density`・`cluster_count`・`rhythm_spacing`・`jitter`・`fade`を演奏する。散らすは`cluster_count`（省略時は密度に応じた数）の群れへ密度に応じて寄り、折れ線以外の並べるは`rhythm_spacing`の間で並び、折れ線を除く各recipeは`jitter`だけ位置がずれ、`fade`は群の中で濃さを減衰させる。置く・引くで一か所に複数を置いた`place` recipeは、同じ点へ重ねず、その場所の周りの有界な束として置く。複製した個体には、道具が持つ既存の個体差（大きさ・回転の手の揺れ）を付ける。敷き詰めの格子はこれらで崩さない。

横・縦・斜めの一列では、個体差を物の単位で付ける（render engine 113・118・119・120）。逆向きの列や薄れのために反対から数えた列にも同じ決まりを使う。

- **長辺が短辺の 4 倍以上の形（四角・三角・楕円など、幅と高さを持つ形）は、大きさも傾きも揺らさない。** 鍵盤・横木・柱は、長さが揃い、まっすぐ立つ。散らす・折れ線の並び・束の細長い形は、これまでどおり揺れる。
- **同じ展開の中で、並びの向きに同じ場所を占める 2 つ以上の並びは、場所ごとに部品の組を決める。** 紙の短辺を単位として、中心と外接箱を列の向きに投影する。中心どうしの差が、広い方の投影幅の 1/4 以下なら同じ場所である。個数の少ない並びは、多い並びの場所の一部に当たればよい。まず、一方が他方の中心を囲む部品（余裕 0.01）と重ねの色目をまとめる。次の二つの手順で組を決め、組ごとに全体を囲む箱の中心を基点として、同じ倍率・同じ傾きで揺らす。傾くかどうかは一番大きい部品で決まる。幅と高さで決める細長い形か、手の揺れを持たない道具が 1 つでもあれば、その組の全部を揺らさない。
  - 同じ種類で幅と高さの差がそれぞれ大きい方の 1 割以内の形を、隣から隣へたどる。線や弧は色と位置以外が同じものに限る。似た形の積み重ねは位置順に調べ、複数の候補があれば最大面積の形で分け、残りの部品は最も近い段に付ける。中心が互いに全て囲まれる場合、一つの別の部品が全ての中心を囲む場合、各中心がそれぞれ別のより長い部品に囲まれる場合は分けない。重ねの色目は 0.0165 以内のずれをたどって一つと数える。
  - 個数の等しい列で種類の違う部品が列と直角の方向に接するか重なり（隙間は 0.002 まで）、列に沿って広い方の幅の半分以上重なればまとめる。直線・自由線・弧・点と鏡写しの写し側は対象外。つながる組の中で各組の最大面積の部品の種類が重複すれば、どの組もつながない。境の許容差は 1e-9。
- **平たい弧の列は揃える。** 書いた角度の差の絶対値が180度以下で、弦長が矢高の5倍以上（開きが約87.21度以下、境の許容差は1e-9度）の弧は、並び全体が平たい弧のときに大きさも傾きも揺らさない。弦長0.24・矢高0.06の既定の弧は揺れる。丸い胴に重ねた口だけが平たい弧なら胴と一緒に揺れる。三日月は幅と高さで判定する。直線の長さ、深い弧、散らす・折れ線・束の弧は従来どおり揺れる。
- **枠いっぱいの四角の列は組ごと揃える。** 同じ展開で先に描いた単独の四角（塗り・輪郭のどちらでもよい）と、横か縦の一列に並ぶ2個以上の四角に回転がないとき（0度を含む）、揺らす前の列全体が枠に収まり、幅・高さがともに枠の半分以上なら、重ねた部品も含めて大きさと傾きを保つ。はみ出しは枠の短辺の2%まで許す。
- **色だけが違う同じ形がぴたりと重なる並び（虹の帯）は、別々に揺らす。** 列に沿った順に対を作るので、逆順に重ねても揺れで下の色が見える。色だけが違う同じ形を画面の 1.65% 以内だけずらして下に敷いた並び（重ねの色目）は、形の幅によらず表と一体で揺らす。間隔の 1/4 以上ずれた並びは、交互の並びとして別々に揺らす。

一体の揺れで中心が動いた個体は、鏡写しが読む基準点も同じだけ動く。3D の形の書き出しも、描かない形の書き出しも、同じ演奏の位置を読む。

すべて`render_seed`と元ownerに束縛し、Score fieldだけを読む。語・題材・原文による分岐は持たない。`density: none`・`jitter: 0`・`rhythm_spacing: none`・`fade: none`はrecipeの中心点を変えない。compilerは演奏語彙が無ければこれらを明示の既定値で書くので、保存済みScoreの意味は変わらず、再演の見え方だけが本版の演奏に従う。

#### 生成SVGの安全上限

Serverの「設定 → 制限値 → SVG出力」で、生成する1作品のSVG上限を1〜32 MiBの整数で設定する。既定・推奨は12 MiB。1 MiBは1,048,576 bytes、既定値は12,582,912 bytes、最大値は33,554,432 bytesである。設定は管理者が保存し、未設定の環境は12 MiBを使う。範囲外の整数は1または32へ補正され、既定値への復元は12へ戻る。小数・非数値・真偽値の更新は受け付けない。

描画capacityを取得してSVG生成を始める直前に現在値を一度読み、同じ描画ではその値を使う。共有 pipeline は `step_svg_limited_v2` の拒否を HTTP 422 の `{reason: "svg_output_too_large", limit_bytes, measured}` として保存・返却する。最終 SVG が上限と同じなら許可し、上限を越える時、または中間描画予算を越える時に拒否する。それ以外の Server 描画経路は従来の `generated_svg_too_large` と `limit_mib`・`limit_bytes` を使う。paint streamは既存のerror eventで同じstatusとdetailを返す。超過結果を成功本文・done・transcript・実行状態のSVG・履歴へ渡さず、その描画試行のartifact・thumbnail・生成数の副作用を止める。拒否の安全なdetailだけを残し、以前の合法な描画を今回の成功として返さない。以前の合法な履歴・中間描画は保持する。

墨の数の上限と独立したServerの出力安全設定であり、作品の`render_limits`・Score・resource policy・render identityには含めない。requestや保存作品の値で現在のSVG上限を上げられない。通常描画、バッチ、legacy/compact Scoreの再描画、editable/compat/liveの新規描画に同じ規則を適用する。保存済みdisplay SVGとidempotencyによる保存済み取得には遡及適用せず、既存のbyteをそのまま返す。許可されたSVG・metadata・seed・hashは変えない。切り詰め・圧縮・分割・自動再試行・墨数の自動削減は行わない。

Server専用native入口は取得済み上限を生成途中の出力allowanceへ渡し、SVG本体をJSON通信枠から分離する。入力・snapshot・SVG以外の通信予算と、mark/extent/resource/clipの独立した保護は維持する。新しい入口がないnative wheelへは黙ってfallbackせず、503の`svg_limit_binding_unavailable`で停止する。生成後のbyte検査はrenderer内ですでに消費したCPU・一時メモリを防ぐものではない。

Android／Swiftにも「設定 → 制限値」のSVG生成上限があり、各アプリのローカル設定を実際の描画時に読む。既定・推奨12 MiB、範囲1〜32 MiBとUTF-8 byte検査はServerと共通で、Server設定を端末へ自動同期しない。上限を超えた新しいSVGを作品として保存せず、失敗状態を保持して以前の成功を今回の成功として表示しない。SVGはnative APIでJSONとは別に受け取り、JSONのescapeによる通信枠の先行拒否を避ける。

保存済み作品の表示・書き出しには生成設定を遡及適用しない。共有native raster/display、GPU transportとSwift export parserの絶対上限は64 MiBである。これは最大32 MiBの生成本体に最大32 MiBの説明・書き出しwrapper用余裕を足したconsumer用の枠で、生成上限とは別である。派生SVGが64 MiBを超えた場合は拒否し、pixel数・寸法・geometry等の独立した保護も維持する。

#### 明示された個数の扱い（v2.7.6）

Canonical meaningでは、記述に明示された個数をlosslessなsymbolic intentとして保持する。資源上限の純粋な事前検査（pure ceiling preflight）を、展開、配列確保、またはその他のO(count) materializationより前に適用する。`u32::MAX`等の巨大な要求値もclampや代表数へsilent rewriteしない。単独primitiveは予算内のsource順prefixだけをmaterializeして残りを診断し、構造上部分実行できない単位の拒否時だけallocation / materializationを0にする。

以下は既存Score / coerce経路のcompatibility behaviorを記録したもので、上のsymbolic intentを再定義しない。旧runtime互換経路の挙動を新規semantic canonと取り違えない。

| 要求 | 扱い |
|---|---|
| **240 未満** | **literal。要求値をそのまま `arrangement.count` に使う** |
| **240 以上** | 代表化。`count` を 80〜120 とし、`density` / `cluster_count` / `fade` / `preserve_space` で群の見え方を保つ |

閾値の既定 240 は `max_expanded_per_instruction` の既定に合わせてある。閾値だけを 300 へ上げると 241〜299 が「literal と規定されているのに coerce が 240 で切る」構造的に守れない帯になるので、**正規化が両者の整合を強制する**（v2.10.0）。**記述が述べた数は、その構成の閾値まではそのまま描かれる** — 既定では「二百三十三本」は 233 本描かれる。**閾値は制限値の設定であり、値を動かせば「そのまま描かれる」帯も動く。どの値で描いたかは作品に記録される**（`history.render_limits`）ので、設定が版と同じ資格で再現性を担う。**描き直しは作品に記録された値で走り、記録の無い作品でだけ今日の設定へ落ちる。どちらで描いたかは応答が名乗る**（v2.13.30）。注文書は 1 枚のあいだ上限を下げられるが上げられない —— 要素ごとに現行の設定で抑えられる。

**述べ方が「だけ／のみ」でなくても、個数は述べたとおりに描かれる（v2.11.20・ddl-engine 11／v2.12.1・ddl-engine 12 で帯を広げた）。**
それ以前は「三つ**だけ**」の形だけが数を守り、「円を三つ並べる」のように普通に述べた数は下流の推測に上書きされていた。
**効かせる先は、その節に対応する群がちょうど 1 つに決まるときに限る** ——
節から作った（図形・色・太さ）の三つ組を持つ群が 1 つならその群、三つ組が当たらないときは同じ図形の群が 1 つならその群、
**候補が複数か 0 なら何もしない。曖昧なまま押し付けると、別の節が述べた数を壊すからである。**
**効く帯は literal の閾値そのものから来る**（既定では 239 まで。閾値は `max_expanded_per_instruction` に
合わせて正規化されるので、設定を動かせば帯も動く）。**同じ境目に 2 つ目の名前を与えない** ——
別の定数として書くと、片方だけが動いたときに誰も気づかないからである。
**閾値以上は代表化の領分で、この枝は 1 件も触らない。**
**強制した数が命令ごとの上限か作品全体の上限を越えるときは、切り詰めずに強制しない** ——
この枝は予算より後に走るので越えた分を誰も削らず、切り詰めれば**述べた数でも代表数でもない中途半端な数**が絵に出る。
**届かないなら手を出さないほうが、記述に対して正直である。**

**どの読み手も同じ数え方をする（v2.13.10・ddl-engine 14）。** 個数を読む口は複数あるが、読み方は 1 つである。

- **記述の言語が判定を決める。** 数字の近くに CJK があると個数を落とす除外は、**本文が日本語のときだけ**効く。
  英語の本文に書かれた `12` は、隣にプラグイン語の漢字があっても 12 である（それ以前は落ちていた）。
  **言語は coerce の呼び手 5 つすべてが渡す。**
- **参照の句が個数を述べていないときだけ、その文まで広げて読む。** 句が述べていれば文は上書きしない。
- **参照の句の中の助数詞なしの算用数字は個数である**（`緑のNature.下草を50散らす。` は 50）。
  **句の外の裸の数字も、同じ文の中なら読む** —— ただし下の除外は広げた先でも効く。
- **軸を名指す語のそばの数は読まない**（方向・向き・種類・層・行・列・度・回・倍・割と、英語の相当語）。
  `四つの方向` の 4 も `30度` の 30 も個数ではない。**索引の数も読まない**（`member 2` の 2 は「どれか」であって「いくつか」ではない）。
- **小数と分数は個数ではない**（`0.11 の半径` の 0.11）。

**この規則は Android の移植にも同じ形で入っている** —— 手書きの漢数字表は消え、期待値は server の実測から生成する。

**静けさ・膜・記憶系の文脈で密度を抑える処理は、明示された個数の群には適用しない。** 静けさは場面の読みであり、書かれた数は読みではない。個数が指定されていない群に対してのみ働く。大きさを整える処理（象徴形・単独形・意図しない塗り）は、いくつを触るものではないので従来どおり働く。

**複数群の literal 合計が 400（`max_expanded_primitives` の既定）を超える場合は、要求値の大きい群から順に代表化へ倒し、合計が 400 以下になった時点で止める。小さい群を先に削らない。** 数えられる数と数えられない数は別物であり、比例縮小は数えられる側を先に壊す。全群を代表化しても超える場合だけ、大きい群が一つの上限を分け合う。

**総量と命令数には、layout に答えない天井が coerce の最後に置かれている。** 上の代表化は密度の読みであり、`grid` を意図的に免除する（穴の空いた格子は格子ではない）。**その免除は「間引き」には正しく「天井」には誤りなので、天井は grid を含めて数える** — 描かれる印の数は `count` ではなく `rows × cols` で数え、超過分は比を保ったまま小さい格子へ落とす。命令の本数にも上限（既定 64）がある。**本番の最大は 27 なので、実在の作品はどれも触られない。**天井が縛るのは、検証だけを通り抜けた要求である。**この天井は決定的な層に在り、プロンプトの「1〜5 命令」というお願いに依存しない。**

`path` が `none` の場合は従来どおり `layout` だけで配置する。`path` が指定された場合、Renderer は決定的な hash と連番を使い、同じ JSON Score から同じ軌跡配置を再現する。

### 13.11 記述例と展開

記述例：

```
細かく揺れるペンシルの破線が3本、画面を横切る
```

**第一段階（指示書を書く）の出力（正規化DDL、実コーパス形式）:**

```
鉛筆の破線の横線を縦に三本並べる。線は小さく揺れる。
```

**同じ描画意図を表す旧形式Scoreの抜粋。新作では共有lowererが反復recipeへ下ろす。**

```json
{
  "instructions": [
    {
      "primitive": "line",
      "style": "dashed",
      "from": [0.0, 0.33],
      "to": [1.0, 0.33],
      "weight": "pencil",
      "variation": {
        "amplitude": "fine",
        "frequency": "medium",
        "quality": "perlin",
        "dimensions": ["position_x", "position_y"]
      }
    }
  ]
}
```

**Renderer:**

JSON Scoreを受け取り、`variation`情報から実際の揺らぎ関数（Perlin、Fine振幅、Medium周波数、既存の線に直交する演奏）を選んでSVGを生成する。同じScoreと同じrender seedは、どのhostでも同じ演奏になる。render engine 101（2026-11-07、I-733）から、coreは正弦・余弦・正接・逆正弦・逆正接・斜辺・累乗・立方根・指数・対数・双曲線正接を、hostのCライブラリ（macOSとLinuxで答えの末尾のビットが違った）でなく純Rustのlibm（`inku_score::math`）で計算する。Compatの切り抜きが使うvendorのkurboとsvgtypesも同じである。surfaceの種を作るバイトは、Instructionの全ての欄を名指す専用の型で固め、欄が足されても模様が黙って変わらないようにした（2026-11-07、I-733。バイトは変わらず、描画エンジンの版も変えない）。複数本の命令も、現行shared compilerのresource-awareなcompact recipeを通って反復materializationへ届く（§12.11）。

v1.99 で揺らぎの演奏対象を線に加えて弧・閉図形（円・楕円・三角・四角・多角形）へ拡張した。発火条件は quality ∈ {perlin, wave, white} かつ dimensions が position_x / position_y / radius のいずれかを含む場合（line と対称、radius は図形の自然軸）。閉図形は継ぎ目が連続する周期ノイズで輪郭を演奏し、多角形系は辺ごとに演奏して角を固定、弧は両端点を完全固定して touching の接点契約を維持する。pink（滲み）と quality=none の経路は不変。この変更で同一 Score + 同一 seed の演奏結果が変わるため、render engine version を 5 へ更新した（過去作品の再演奏は見た目が変わりうるが、保存済み SVG は不変）。

v2.0.5 で wave 品質の揺らぎに演奏 seed 由来の位相を導入した（従来は位相固定の正弦波で、seed を変えても波形が同一だった）。位相は seed から決定的に導出し、整数周波数による閉輪郭の自動閉合・弧の端点固定・多角形の角固定は維持される。あわせて材質輪郭（pencil / crayon / chalk 等の輪郭とspeck）も演奏 seed に追随させた。演奏 seed 未指定時は従来とバイト一致。同一 Score + 同一 seed の演奏結果が変わるため render engine version を 6 へ更新した。

v2.1.0 でレンダリングの px 絶対値を比例系へ全面改修した。揺らぎ振幅語彙（fine / medium / broad）の意味を 1000px キャンバス基準の絶対 px（7 / 12 / 30px）から**図形の代表寸法に対する比率**（0.025 / 0.08 / 0.18）へ変更した。代表寸法は circle / polygon / arc = 半径、ellipse = 半径の相乗平均、square / triangle / cloudform = 短辺の 1/2、line = 線長。小さな図形は細かく、大きな図形は大きく揺れる。滲み（pink）の stdDeviation も同様に比率化（0.009 / 0.03 / 0.07）。輪郭の分割数とストロークの標本数は固定値（80 / 49）から長さ比例（クランプ付き）へ変更した。材質層（線幅・dasharray・質感 filter・材質輪郭・speck）と display filter は `canvas.unit` 相対化し、`unit=1000` では従来と一致する（speck 個数の周長比例化と stroke 標本数の長さ比例化を除く）。あわせて作者キャリブレーションにより材質輪郭と speck の強度を下限方式で引き上げた（強度段 s1: 輪郭 offset / opacity と speck opacity / 個数に下限を設定、質感 filter は据え置き）。材質輪郭には `class="material-outline"` を付与し、主線と機械的に区別できるようにした。同一 Score + 同一 seed の演奏結果が変わるため render engine version を 7 へ更新した。

v2.2.0 で閉図形（circle / ellipse / square / triangle / polygon）の輪郭を手描きストローク（筆致エンジン）で描くようにした。`stroke_engine` に任意中心線へのストローク合成 `synthesize_along` を追加し（道具文法は line 用と同一、追従目標だけを差し替え。意図の歩幅をフィードフォワードし、ばねには残差だけを担わせる積分器で曲率による半径方向の歪みを排除）、輪郭は外周・内周 2 サブパスの塗り帯（`class="contour-stroke-v1"`、fill-rule evenodd）として描く。角は理想位置に固定して筆の継ぎ目とし、角のない閉輪郭は継ぎ目を線形ランプで閉合させる。対象 weight は rotring を除く手描き系全種（rotring は幾何輪郭のまま）。帯の中心線は揺らぎを演奏した後の輪郭で、材質輪郭・speck は帯と併存する。破線・点線は線種そのものが記述なので、細めた幾何輪郭を残した（engine 114 で、筆跡そのものを切る形に変えた）。本体要素は幾何のまま維持され（実線では `stroke="none"` で塗りのみ）、bbox・touching 契約は不変。line と弧の出力は v2.1 とバイト一致（弧のストローク化は touching 検査の弧抽出器の再設計を伴うため次契約へ）。同一 Score + 同一 seed の演奏結果が変わるため render engine version を 8 へ更新した。

v2.3.0 で閉図形の塗りを領域 fill から**素材の筆致で内側を埋めるストローク塗り**へ変更し、`filled` の意味論を復権した（`True` = 素材の筆致で内部を埋める / `False` = 輪郭のみ。従来は閉図形が `filled` に関わらず常に塗りつぶされる死にフィールドだった）。

塗りは走査線と閉輪郭の交点を対で取り、内部区間 1 つ = 1 筆として `synthesize_along` に通す（clipPath 不要。凹形 cloudform も交点対のまま扱え、端点は交点から線幅の半分だけ内側へ寄るので縁が輪郭に揃う）。群は `class="fill-stroke-v1"`。走査角は演奏 seed 由来（0〜180° 一様）で図形ごとに変わり、間隔は `max(線幅 × 1.5, canvas.unit × 0.012)` に ±12% のジッタ。完全被覆は狙わず紙目（隙間）を残す。

rotring は領域 fill を維持し（`True` = ベタ塗り / `False` = 輪郭のみ）、走査線 3 本未満の微小図形は領域 fill に縮退する。`surface` 指定時は素材塗りを出さない（塗り = 素材の既定の埋め方、`surface` = 明示的な版表現）。

**（render engine 90 当時の記録。現行の render engine 105 では §13.5 のとおり `feTurbulence` 方式へ差し替え済みで、SVG profile は `live` を含む 4 つである）** `surface.texture="grain"` は当時、道具文法で作った粒を面の外接矩形（粒の届く距離だけ広げた）と同じ大きさの1枚の `<pattern>` tile に置き、閉輪郭そのものを carrier path として `fill` から参照していた（それまでは一辺0.08単位の固定tileを繰り返し、その周期が格子に見えた）。tileは繰り返さない。粒の論理数は、density と、固定tileの時と同じ面積あたりの数（一辺0.08単位に既定で3）と、面の大きさで決まる。粒の形は面ごとに12個をdefsに作り、`<use>` で回して置く。`filter`・`clipPath` は加えなかったため、当時の3つのSVG profile は同じ grain 構造を出した。

**⚠ v2.13.20（ddl engine 18）で 1 つ例外ができた** —— `surface.texture="solid"` は「素材の既定の埋め方」そのものを言う値なので、**版表現の層ではなく塗りの層へ行く**。おもての質 9 語がすべて `surface.texture` の値になり、塗りだけが `filled` へ行く非対称が消えた（`filled` は残り、coerce の枝が `solid` と `filled=true` を両方向に導出する）。あわせて surface の hatch / crosshatch を幾何直線から筆致の帯（`class="surface-stroke-v1"`）へ差し替え（中心線・角度・間隔・本数は不変、rotring は幾何直線のまま）、演奏されない variation を seed key から除外して不活性な variation の有無で演奏バイトが変わらないようにした（primitive 別の不活性判定。cloudform は輪郭生成器が quality / amplitude / frequency を常に消費するため不活性なのは dimensions のみ）。同一 Score + 同一 seed の演奏結果が変わるため render engine version を 9 へ更新した。

**⚠ v2.13.24（render engine 35）で hatch / crosshatch の行は輪郭で切られるようになった** —— 塗りと同じ交点の機構を通すので、行は図形の中だけに残り、凹形では区間ごとに 1 本ずつ描いて空洞をまたがず、輪郭と交わらない行は 1 本も描かない。`clipPath` は使わないので `compat` でも同じ形に収まる。**切る前の層は動かない** —— 角度・間隔・`spacing_gradient`・1 行ごとの揺らぎはそのままで、間隔クラスの値も前の版と同じである（減るのは輪郭の外に出ていた行の本数だけ）。

v2.3.1 で弧（arc）も手描きストロークの帯（`class="arc-stroke-v1"`）で演奏するようにし、v2.2.0 で残されていた最後の対象外を解消した。対象 weight は rotring を除く手描き系全種（rotring と非手描き weight は幾何の弧のまま）。帯の中心線は揺らぎを演奏した後の弧で、両端は意図値に固定される。**幾何の弧は不可視の意図要素（`stroke="none"`）として残し**、touching（接点契約）の検査は描画 SVG からこの意図弧を読み戻して座標で担保する（弧抽出器は無改変。帯は `M..L..Z` の塗りポリゴンで弧コマンドを持たないため二重計上されない）。**接点端も taper のまま**とする（ストローク合成の envelope は両端でゼロへ収束する。接点契約は意図弧が座標で担保するため、帯は自由端と同じく端で柔らかく消えてよい。葉の先端・付け根は柔らかく消える見た目になる）。破線・点線は意図弧そのものを細い破線 / 点線で可視化した（engine 114 で、筆跡そのものを切る形に変えた。線種は記述なので読めるまま残す。line・閉図形と対称）。drypoint は演奏後の中心線に沿って burr を出し、材質輪郭・speck は帯と併存する。同一 Score + 同一 seed の演奏結果が変わるため render engine version を 10 へ更新した。

---

## 14. 関係（あいだ）の設計

歳時記 v5（2026-12-15）で、あいだの語として DDL に書けるのは鏡写しの1語だけになった。ほかの10語（沿う・触れない・切る・間に・触れる・つながる・載る・中に・重なる・横切る）は、(a) 保存した Score の関係と演奏の仕様、(b) 構図と法則が数（点・二点）で書く継ぎ目（§12.6.2・§12.6.3）として残る。新しい DDL には書けない（§3.3）。この章の語の形（日本語・英語の句）は歳時記 v4 までの形で、Score の関係の意味と演奏を説明する。

### 14.1 なぜ関係か

短歌の表現力は語彙の豊富さではなく、語と語の関係の装置——縁語、掛詞、切れ、句跨り——から生まれる。三十一音という型の中で無限が成立するのは、要素間の関係が意味を運ぶからである。

LeWitt の Wall Drawing も同様である。語彙は線と少数の色という inku より貧しい集合だが、指示文の大半は関係の記述で占められている（触れない線、円の内側、左辺の中点から右上隅へ向けて、など）。鑑賞者が読み取るのも個々の線ではなく、線と線の間に生じる密度の勾配・緊張・間である。

現行の JSON Score は、順序付き instruction に明示的な逐次 relation を持つ。relation は記述者の DDL または明示 macro emit に由来し、独立した部品を中間フィルタの固定技法レシピで結び直すものではない。

関係の語彙は、コアに名詞を足すのではなく述語（統語）を足す拡張である。「型が自我を削ぐ」原則とはむしろ相性が良い——関係の文法は書き手に構成の判断を強いる型であって、自由の放縦ではない。プラグイン原則1（語彙のマクロに限定）、Go 的抑制のいずれとも矛盾しない。

### 14.2 観察可能な関係語彙（Score の関係の表現）

§13.3 の感情語彙/運動語彙の区別を、関係に延長する。物理的・外部観察可能な関係のみをコアに許す。

**Score の関係は次の11種に限る（DDL に書けるのは鏡写しだけ）:**

| 関係（日） | 関係（英） | 意味 | Scoreの表現 |
|---|---|---|---|
| 沿う | along | 直前要素の軌跡・方向に沿って配置する | `along` |
| 触れない | not touching | 直前要素に接近するが接触しない | `not_touching` |
| 切る | cutting | 直前要素を横切り、視覚的な断絶を作る（短歌の「切れ」に相当） | `cutting` |
| 間に | between | 直前の2要素の間の領域に置く | `between` |
| 触れる | touching | 直前要素に接触する。両端点を一致させて閉形を構成する | `touching` |
| つながる | connected | current始端を、明示時は先行Line / Arcの始点・終点・途中へ、未指定時は直前要素の終端（閉じた形なら輪郭の最も近い点）へ合わせる | `connected` |
| 載る | resting on | 直前要素の上の縁に、当該要素の下端を接して載せる | `resting_on` |
| 中に | inside | 直前の閉じた要素の内側に置く | `inside` |
| 重なる | overlaps | 直前要素に一部を重ねて置く | `overlapping` |
| 横切る | crossing | 直前要素を、片方の縁から反対の縁まで越えて置く | `crossing` |
| 鏡写し | mirrored | 二つの形・まとまりの間の軸を挟んで位置と向きを鏡像にする | `mirror_relations` |

**排除する語**: 寄り添う、応える、対話する、呼応する——意図・擬人の語であり、外部から観察できない。

歳時記 v4 までの DDL では、`relation` は正規化DDL中に明示的な previous-object 句がある場合に限った。`connected` は既存の `前の形につながる` に加え、`[前の]線/弧の始点/終点につながる` を受ける。後者は対象側端点だけを選び、currentはcanonical始点のままである。通常DDLの無回転の線・通常弧では左が始点、右が終点であり、回転・鏡映後も同じ端を指す。途中を指定した接続はLine / Arcの両端以外へつなぎ、具体位置を演奏で決める。端点も途中も指定しない接続はprior終端からcurrent始端へつながる。自然文由来の「周囲」「同じ拍子」「先行/遅れ」「近く/遠く」は relation ではなく、position / path / rotation / spacingで表す。

歳時記 v4 までは、載る・中に・重なる・横切るは、`前の形に載る` / `resting on the previous shape`、`前の形の中に` / `inside the previous shape`、`前の形に重なる` / `overlapping the previous shape`、`前の形を横切る` / `crossing the previous shape` の固定句だけで関係になる（DDL 18、Score 0.20.0）。英語の短い形は `resting on` / `inside` / `overlaps` / `crossing` である。重なるの短い形を `overlaps` とするのは、`overlapping` が組の並べ方の語（重ねて）だからである。横切るは視覚の断絶を作る「切る」とは別の語である。記述49作品のうち22作品が物どうしの継ぎ目を言い、強い読み手が継ぎ目を参照どおりに読めることを測ってから足した。

**第二段候補（実測後に判断）**: 離す、同じ向きに、逆向きに、〜より細く、貫く、渡る、囲む、吊る。現行語で表現の不足が実測で示されてから追加する。片端接続の`つながる (connected)`は独立した表現価値と有限なLine / Arc / Point endpoint familyを確定してから導入した。

### 14.3 JSON Score スキーマ

instruction に任意フィールド `relation` を追加する。

```json
{
  "primitive": "arc",
  "weight": "gouache",
  "relation": {
    "type": "not_touching",
    "gap": "narrow"
  }
}
```

| フィールド | 値 | 説明 |
|---|---|---|
| `type` | `along` / `not_touching` / `cutting` / `between` / `touching` / `connected` / `resting_on` / `inside` / `overlapping` / `crossing` | 関係の種類。後の4つと、閉じた形を相手にする`connected`はScore 0.20.0 |
| `gap` | `narrow` / `medium` / `wide` | 距離の目安。具体値は演奏が解決する |
| `target_instruction_index` | 0以上のScore index | checked `connected` / `touching` / `along` / `cutting`が参照する正確な先行Score instruction。旧relationでは省略 |
| `target_path_position` | 有限な0〜1 / `"interior"` | 数値はScore 0.11のLine中心線位置。文字列はScore 0.13でLine / Arcの両端以外を演奏時に選ぶ。サンプル順の補間を使い、明示した先行targetを保持する |
| `target_endpoint` | `start` / `end` | Score 0.12の明示Connected対象端点。先行Line / Arcだけを対象にし、`target_path_position`とは併用しない |
| `position_authority` | `named_movable` / `numeric_fixed` | checked currentの位置authority |
| `touching_constraints` | `dimensions_fixed` / `direction_fixed`のboolean組 | typed `touching`の明示寸法・向きの固定条件。省略normalとは区別し、旧Scoreでは省略 |

**参照先は常に「直前の instruction」とする（暗黙 prev 参照）。** `between` のみ直前の2要素を参照する。id による任意参照は導入しない。理由:

- 幻覚参照・循環参照・前方参照が構造的に発生しない
- relationの参照先は共有coreが決定的に解決し、補完のモデルへ参照解決を委ねない
- LeWitt の職人の手順（先に描いた線を見て、次の線を置く）と一致する

id 参照が必要になった場合も、その必要が実測で示されてから第二段として検討する。

### 14.4 逐次解決と演奏（マクロ揺らぎ）

関係の解決は Renderer が演奏時に行う。Renderer は制約ソルバを持たない。instruction を順に処理し、直前要素の**確定した**位置・輪郭を参照して次を配置する（逐次解決）。

- `not_touching, gap=narrow` → 直前要素の輪郭から一定レンジ内の距離・方位を、演奏ごとの乱数で決める
- `along` → 直前要素の軌跡に沿う帯領域内で、位置・位相を演奏ごとに決める
- `cutting` → 直前要素と交差する角度・交点を、レンジ内で演奏ごとに決める
- `between` → 直前2要素の間の領域内で決める
- `touching` → line / arc / 自由線だけに適用し、直前の line / arc / 自由線の演奏実現後の両端点へ当該要素の両端点を一致させる（自由線は両端を受け、道筋はその間に決まる）
- `connected` → Line / Arc / Point / 自由線に適用する。自由線は既定の終点と端点の指定で相手にもなるが、途中（`target_path_position`）の相手にはならない（§14.10.4）。`target_endpoint`があればcurrentのcanonical始端（Pointはcenter）を指定したprior Line / Arc端点へ、なければpriorのcanonical終端（Pointはcenter）へ平行移動する。priorが閉じた四角・円・楕円・三角・多角形なら、揺らぎの前の輪郭（rotationと変形の後）の上で、currentの始端に最も近い点へ平行移動する（Score 0.20.0。雲形と三日月は相手にしない）。prior、寸法、曲率、rotationは変えない
- `resting_on` / `inside` / `overlapping` / `crossing` → どの図形にも適用し、currentと直前要素の演奏後の外接矩形から、currentを平行移動だけで合わせる。直前要素は動かさず、currentの形・寸法・向きは変えない。残る自由は演奏seedで選ぶ。直前要素が塗り（`fill_groups`の構成員）なら、塗りの区画（target）で切り抜いた見える部分を直前要素の外接矩形とし、`inside`の内側の矩形も区画と重ねた部分にする（区画と重ならなければ切り抜く前のまま）。載せる横の位置・横切る位置・中に入れる位置は、直前要素（中にでは内側の矩形）の紙の上の部分にcurrentが収まるならその部分から選び、収まらなければ直前要素全体から選ぶ。選んだ載る・横切るの位置でcurrent（群れなら全体）が紙からはみ出すときは、関係が成り立つ範囲の中で紙に収まる最も近い位置へ動かし、収まる位置が無ければ範囲の中で紙に最も近い位置にする。重なるは、seedの向きでcurrentが紙からはみ出すときだけ、ほかの向きを順に試し、currentが紙に収まる最初の向き、無ければ中心が紙の上に来る最初の向きにする（作者の判断 2026-10-12・2026-10-13）。`resting_on`はcurrentの下端を直前要素の上端に合わせ、横の中心をcurrentが直前要素の横幅に収まる範囲から選ぶ（currentが広ければ中心）。`inside`は直前の閉じた要素の内側の矩形（四角は外接矩形、ほかの閉じた形は中心を同じにして1/√2に縮めた矩形）に収まる位置を選び、開いた形・点・入りきらないcurrentでは成り立たない。`overlapping`はcurrentの外接矩形の面積のうち直前要素と重なる割合を1/3〜2/3から選び（判定は1/4〜3/4）、seedの向きへずらす。`crossing`は直前要素の細い向き（横長なら縦、縦長なら横）でcurrentを直前要素の両側へはみ出させ、もう一方の向きの中心を直前要素の範囲から選ぶ。直前要素の縦横が同じなら、currentの長い向きで越える。currentがその向きで直前要素より短ければ成り立たない（作者の判断 2026-10-12）。成り立たないときは`missing_joint_reference` / `joint_reference_omitted` / `unsupported_joint_geometry` / `numeric_joint_position_conflict`を記録して関係だけを外す。個数が2以上の群れ（同じ直前要素を指す連続した個）は、`resting_on` / `overlapping` / `crossing`では群れ全体の外接矩形から一つの平行移動を求めて全体を動かし（並びや散らばりは保つ）、`inside`では個ごとに直前要素の内側へ動かす（作者の判断 2026-10-12）。群れの相手が群れなら、相手の全体の外接矩形を使う。組の外部関係では組の全体を一つの平行移動で合わせる。Macroのemitはこの4語をまだ運ばない

現行のtyped Along / Cutting描画はCount1のactual Scoreを対象とする。Macroの反復CompositionPlanは共通のrelation intentを保持するが、反復個体の演奏は後続materializationで扱う。Typed Alongではcurrentと直前要素がともに線で、currentの方向が未指定なら、その方向を直前の線と平行に揃える。明示された方向・寸法・数値位置は保持する。Typed Cuttingも、共通resolverが決めた通常寸法または明示寸法を保持し、専用のランダム長に置き換えない。明示方向は交差角の演奏より優先する。通常DDLとMacroは同じ意味を使う。旧metadata-free Scoreの関係処理は保存形式の互換用に保持する。

`touching` で当該要素が弧なら、直前要素の確定端点を P1, P2、弦長を `c=|P2-P1|`、当該弧の演奏後の符号付き矢高を `b` とし、`r=c²/(8|b|)+|b|/2` で劣弧を再構成する。中心は弦の中点から膨らみと反対側へ `r-|b|` だけ置き、掃引角は必ず180°未満とする。直前要素が弧なら膨らみ側はその反対側を既定とする。劣弧の符号・掃引規約はRendererのSVG弧描画と一つの実装を共有する。variationと筆致は端点を固定し、中間区間だけへ作用する。閉形、端点のない直前要素、退化した弦・矢高ではrelationをdropし、座標推定による修復やgovernorは行わない。

端点・接線・矢高の検証は、祖先groupのrotation等を含むすべての描画変換を合成したキャンバス座標系で行う。

関係は相対指定であるため、参照先の位置が動けば連なる要素すべてが動く。これにより「関係（=楽譜に記された秩序）は保たれたまま、構図が毎回変わる」というマクロの揺らぎが成立する。§13.1 の定義——秩序の中の変動——が、線の震えから構図スケールへ、原理を変えずに拡張される。

region（`at`）と relation を両方持つ instruction（プラグイン member 由来の双弧など）は、region 配置を先に適用した後で relation を解決する（v1.94）。touching では直前要素の演奏後端点が位置を確定するため、region は連鎖の起点・情報として扱われる。

typed compilerは、通常direct隣接instructionの正確な日英full literalと、同じflat Macro expansion内の隣接bound Emit間に明示されたrelationから、`connected`を同じScore consumerへ運ぶ。元Score index、dependency slot、owner、seedを保つ。named位置はmovable、numeric位置はfixedであり、named region解決後に接続に必要な平行移動だけを適用して再clampしない。numericは既存physical geometry精度で必要deltaがzeroなら成功し、非zeroなら明示conflictにする。

recoverable なrelation失敗は、旧Stop入力を含むどのmodeでもSVG全体を止めない。失敗したrelationだけをerrorとして記録して外し、current instructionまたはMacro Emit、その所属group、後続dependencyは元の変形後配置と元Score index / owner / seedのまま描く。参照先をnearest survivorへ付け替えず、複数の移動要求が競合するときは一つを恣意的に優先せず元配置を保ち、その配置で成立しないrelationだけを外す。全描画単位の省略、source / lock / owner / exact Score joinのintegrity失敗、または描画対象が残らない場合は両mode停止する。旧5 relationのwarning / wire挙動は維持する。通常pipelineはこのshared/native経路を使う。

validator / coerce で判明するinvalid relationは従来どおりwarningを記録してdropし、relationを発明しない。checked performerでのみ判明するrecoverableな不成立はerrorを記録し、そのrelationだけをdropする。instruction、所属group、後続dependencyは元の変形後配置で描画を続ける。grid layoutがrelationを消費する場合などwarning-classの失敗はstructured warningを記録する。一方、prior boundsの不足やcanonical-silentな退化幾何のfallbackは警告なしでrelationをdropする。

Engine 45のtyped `touching`も通常directと同flat Macroの隣接bound Emitから同じchecked performerへ届く。日英の四full literalは、有限宣言に書かれたLine / Arc対象を元のPreviousOneと照合し、型が違えばcanonical成功へ進まない。Macroは実際のtyped Emitを確認し、literalのnoun条件を作らない。Line / Arcだけが成功対象で、先行を変えずに両端を一致させ、Arcは上記と同じ劣弧再構成を使う。明示numeric geometryまたはrelative scale（normalのfactor 1も含む）は寸法を固定し、明示angleはcanonical両端順による弦方向を固定する。省略normalはTouchingに合わせて変わりうる。Numeric位置はanchor固定で見切れを許し、named位置はmovable/clippingのままとする。不一致はtyped conflictとなる。

typed Touchingにも上のrelation recoveryと元dependency / owner / drawing ordinal規則を適用する。不成立ならTouchingだけをerrorとして外し、current、同じgroup、後続dependencyを元の変形後配置で描く。新metadataのない旧Touchingには上記legacyの再構成・warning・dropを保ち、Connectedも変えない。

### 14.5 relation の owner

relation は記述者が指示書を書く送信または direct typed DDL で明示した場合、または明示 macro definition が emit した場合だけ Score に入る。中間フィルタは relation を追加・変更せず、coerce は invalid relation を警告付きで drop できるだけである。

### 14.6 制約と禁止事項

1. relation は 1 instruction につき最大 1 つとする
2. 解決不能な relation を座標推定や governor で修復しない
3. 中間フィルタと coerce は relation を発明しない
4. 使用率、type 分布、drop 率は監査の鏡であり、発火率の floor や生成制御へ接続しない

### 14.7 歳時記への表示

歳時記の「あいだ」カテゴリは、関係の語彙が単なる幾何指定ではなく、余白と緊張を書くための語であることを示す。表示例: 「鏡写し」。歳時記 v4 までは「沿う」「触れない」「切る」「間に」「触れる」「つながる」「載る」「中に」「重なる」「横切る」も表示した。

---

### 14.9 雲形の設計（v1.89.1）

#### 14.9.1 なぜ雲形か

> 窓の外の雲は、二度と同じ形をしていない。それでも人は飽きずに見る。作品を、窓の外を見るように見てもらうこと——雲形はそのための形である。

円や四角は定義から来る。雲形には定義がない。ならば輪郭は誰が決めるのか——**演奏が決める**。楽譜には過程のパラメータ(揺らぎの性質・大きさ・素材)だけが記され、Renderer が performance seed から輪郭を生成する。同じ楽譜から、毎回違う雲が生まれる。

「記述は永続し、演奏は一回性」は、これまで配置と筆致に働いてきた。雲形はこの原理を形そのものに及ぼす。円は揺らいでも円だが、雲形は揺らぎの実現値がそのまま同一性である。

雲形は雲の模写ではない。名は雲形定規に倣う——不規則曲線の**族**を指す造形語であり、気象の雲ではない。大和絵の霞、料紙の州浜、墨流し——日本の造形は、不定形を恣意ではなく「不規則さの文法を持つ型」として様式化してきた。雲形はその系譜に立つ。LeWitt の "lines not straight, not touching" が否定形と過程で線を定義したように、雲形は過程で面を定義する。

#### 14.9.2 生成過程(輪郭は演奏が決める)

輪郭は二段の決定的合成で生成する。すべて performance seed 従属であり、同一 seed は同一輪郭を再現する。

1. **基底閉曲線**: 半径関数 r(θ) に周回連続な多オクターブ 1/f 信号を乗せた閉曲線。低周波成分が少数の大きなローブ(「大きく波打つ」)、高周波成分が細かな凹凸(「小さく揺れる」)を作る。ゆらぎ語彙がオクターブ配分に写像される
2. **法線変位**: 基底曲線の弧長に沿った第二の周期信号で法線方向に変位させ、入り江・くびれ(州浜的な凹部)を作る。変位振幅は局所半径・曲率に対して幾何学的に制限し、自己交差を構造的に防ぐ(これは governor ではなく、既存「安全な描画」と同種の幾何保証である)

輪郭のエッジ品質は筆致エンジン(道具文法)が担う——鉛筆の雲形とロットリングの雲形は別物である。内部は surface(wash / stipple / hatch 等)が満たす。`mode: carve` と組み合わせれば、黒地から不定形の光を彫り出せる。出力はベジェ当てはめを経て点数予算に従う。

#### 14.9.3 既存語彙との合成(修飾語を新設しない)

雲形が受け取る修飾はすべて既存語彙で表す:

- **ゆらぎ** → 輪郭のオクターブ配分(小さく / 大きく / 波打つ / 揺れる。にじみはさばき経由で `ink_spread`)
- **比率・大きさ** → 縦横比（幅と高さの数で書く。例：幅0.6、高さ0.15の雲形——霞の帯はこれで書ける。歳時記 v4 までは縦長・横長・全幅の語で書いた）
- **てざわり** → 輪郭の筆致(道具文法)
- **surface / いろ** → 内部の質感と色
- **あいだ** → 関係(雲形は「前の形」として参照可能。逐次解決は確定輪郭の bbox / 輪郭線に対して働く)
- **ばしょ / うごき** → 配置(散らされた複数の雲形は、それぞれ別の輪郭を持つ)

#### 14.9.4 選択規則(逃げ場にしない)

雲形は「分からないときの近似」ではない。制約による凝縮を守るため:

1. 型を埋める工程が雲形を選べるのは、(a) 記述に「雲形」/ "cloudform" が明示されている場合、または (b) 指示対象そのものが無定形である場合(雲、煙、霞、染み、島影、水たまり 等)に限る
2. 未知・不明瞭な対象は従来どおり既存図形で近似する。雲形を fallback にしない
3. 中間フィルタ・coerce は雲形を注入・追加できない(§10.4 の適用)
4. 雲形の使用率・文脈はモチーフ台帳(洗練の会計)で鏡として監視する。governor・floor は設けない

#### 14.9.5 決定性と識別

輪郭生成は performance seed からの決定的導出であり、新しい乱数源・新しい hash 入力を追加しない。現行 `rh3` の算出 domain は不変で、保存済み `rh2` は legacy として再計算しない。楽譜(JSON Score)は雲形の過程パラメータのみを保持し、輪郭座標を保存しない——輪郭は演奏の実現値である。


#### 14.9.6 形式の会計

- **得るもの**: 定義によらない形。揺らぎが装飾ではなく形の本体そのものである最初のかたち。見る人の投影を誘う輪郭(設計原則5「動くのは見る人」が最も強く働く)
- **失うもの**: 「かたち=定義可能な図形」という語彙の均質性。解釈に迷った際の逃げ場になる危険(→ §14.9.4 で封じる)

雲形を含む現行描画の identity domain は `rh3` である。保存済み `rh2` は読み取り互換の legacy domain として再計算しない。

### 14.10 自由線の設計（DDL 19、Score 0.21.0）

#### 14.10.1 なぜ自由線か

> 線は動く点の跡である。一つの力に押された点は直線を描き、二つの力が同時に働けば曲線、交互に働けば折れ線になる。（カンディンスキー『点と線から面へ』の要約）

線は始点から終点へ真っすぐ引く。自由線は、同じ始点と終点の間の道筋を演奏が決める線である。道筋は偶然の歩みではなく、少数の読める部分で組む——一つの力の直線、同時の二つの力の円弧と自由な曲がり、交互の二つの力の角。自由でありながら、見る人が力の働き方を読める線にする（作者の指示、I-715）。

#### 14.10.2 生成の過程（道筋は演奏が決める）

楽譜は線と同じく始点・終点・回転・置き場所を持ち、道筋の座標を持たない。描画は痕を描くときに、その痕の種から一度だけ道筋を決める。

1. **部分**: 3〜7 の部分（直、円弧、曲率が一様に変わる自由な曲がり）を、滑らかに、または角でつなぐ。一つの部分が長さの主になり、ほかは長短を交互にする
2. **組み方は道具が決める**: 先の細い、点で引く道具（銀筆・鉛筆・ペン・エッチング・デジタル・製図ペン。保存済みScoreのロットリング・ビュラン・ドライポイントも）は直と円弧だけ、穂や面で引く道具（チョーク・オイルパステル・ガッシュ・水彩・油彩・ペインティングナイフ。保存済みScoreのクレヨン・細筆・太筆も）は自由な曲がりも使う
3. **条件**: 弦は道筋の長さの 1/4 以上、道筋は横へ弦の 0.6 倍まで、前後へ弦の −0.25〜1.25 倍まで、曲がりの正味は 450° まで、和は 900° まで。自分との交差は許す。満たすまで 64 回作り直し、だめなら決まった形にする
4. **曲がりの左右**: 硬貨の組とほかの 31 の組から、紙の端と、描く順で先に描いた形（線と自由線でない痕の外接矩形）から最も離れる組を選ぶ。線どうしは避けない
5. 道筋は、回転と組の変形を掛けた後の端点の間に置き、そのまま描く

#### 14.10.3 既存語彙との合成（修飾語を新設しない）

- **大きさ** → 弦の長さ。既定は短辺の 11/20（線は 6/25）。数の長さ（`長さN`）で書く。歳時記 v4 までの大きさの語は線と同じ倍率、全幅・半幅は弦の長さだった
- **置き場所・向き（二点）・引く・散らす・並べる** → 線と同じ。一つの命令で何本も引くと、痕ごとに独立した道筋になる
- **てざわり** → 組み方と筆致。手の道具は端を細らせた開いた筆致（角に印を付ける）、水彩・オイルパステル・ペインティングナイフ・エッチングはその道筋に自分の線を描き（§13.5）、製図ペンと保存済みScoreのロットリングは道筋の折れ線。刷き・粒・油彩・つらなりも線と同じ道を通る
- **ゆらぎ** → 道筋のまわりの振れ。両端で 0 へ収め、端は動かない
- **暴れる** → 線と同じく、筆致の合成が振れを大きくする
- **あいだ** → 端点でつながる関係だけ（§14.10.4）

#### 14.10.4 関係（端点でつながるものだけ）

自由線は、後（current）でも前（相手）でも、つながる（既定の終点、端点の指定、閉じた形の輪郭）と触れるを受ける。沿う・触れない・切る・間に・載る・中に・重なる・横切る・鏡写しと、自由線の途中へのつながるは、関係だけを外して理由を残し、自由線は描く（作者の選択、2026-10-15）。道筋は先に描いた形で決まるので、外接矩形を使う関係を受けると、関係の解決と道筋の決め方が互いに依存するためである。演奏の段の外接矩形（まとまり、並べる区画、紙に収まる検査）は、線と同じく始点と終点で測る。歳時記 v4 までの DDL の句は、自由線を前にするときは `前の形につながる`（終点へ）だけだった（v5 の DDL には書けない）。

#### 14.10.5 選択規則（逃げ場にしない）

雲形（§14.9.4）と同じく、型を埋める工程が自由線を選べるのは、記述が自由線を明示したとき、または記述が描くものとして、決まった形を持たない線そのもの（通った跡、たどった道筋、手の運びの跡など）を言うときに限る。動くものや動き・伝播、音や響き、気持ち、群れや質感、抽象の印は自由線にしない。形の決まった線（渦・波線・弧）と、まっすぐな線・曲がった線は線と弧で書く。自由線を何本も重ねたり散らしたりして面や質感にせず、迷ったときの近似にもしない。この規則は下絵の指示文（日英）の13項にある（DDL engine 60、I-715 段B2。段B2b で、動き・響き・群れ・質感へ広がった読みを受けて絞った）。歳時記は自由線を一覧と型を埋める工程に出す（`prompt` / `display` は true。並びは弧の後）。

構図は、自由線の層に向きが無ければ、読みがその層をどう動かすか（昇る・降る・流れる）から、選んだ範囲の端を結ぶ二点の数で向きを書く（§12.6.2 の自由線の向き）。自由線は決まった形を持たないので、動きは向きで言う。長さは既定の長い線のまま変えない。

#### 14.10.6 決定性と識別

道筋は痕の種（`free-line-v1`: 演奏 seed、命令、痕の番号）からの決定的な導出であり、新しい乱数源を足さない。同じ楽譜・同じ seed・同じ暴れるなら同じ SVG になる。`rh3` の算出 domain は変えない。楽譜は道筋の座標を保存しない。自由線を持つ作品だけ Score 0.21.0 で、ほかの作品の Score と絵は変わらない。

## 15. 開発方針

### 15.1 開発軸

**メイン軸**: Web UI（ブラウザ）+ Python FastAPI + LLM プロバイダ（描画モデル・Vision モデル選択制、§12.5）
- 理由: 開発速度、デモのしやすさ、将来性
- 開発は Mac 上で行い、負荷の掛かる試験は Linux のテスト専用コンテナで回す（§22）

**補完軸（Apple クライアント）**: ネイティブ SwiftUI アプリ（macOS / iPadOS / iOS、`apple/`、正本は `apple/SWIFT_SPEC.ja.md`）
- サーバー不要のスタンドアロン実装で、UniFFI を介して共有 Rust コアを呼び、macOS 向け署名・公証済み `.dmg` で配布する（版は `apple/VERSION` が独立に持つ）

**補完軸（Android クライアント）**: ネイティブ Android アプリ（Pixel 9 で検証）+ LiteRT-LM（Gemma 4 E2B）
- server を正本とする後追い移植で、共有 Rust コアを JNI で呼ぶ（現況は `android/ANDROID_SPEC.ja.md`）
- 「ローカルLLMでも動く」差別化ポイントとして保持
- Androidアプリの版は `android/VERSION` が独立に持つ

### 15.2 完了済み Phase の所在

PoC と初期機能の完了記録は [CHANGELOG.ja.md](CHANGELOG.ja.md) と [公開履歴アーカイブ](docs/history/changelog-v0.1-v1.71.ja.md) に置く。

### 15.3 現行開発の境界

現在の実装状況は [実装状況](docs/spec/implementation-status.ja.md) に記す。描画 engine の新しい変更は [CHANGELOG.ja.md](CHANGELOG.ja.md)、既存の版記録は次の版史に置く。本節は新しい実装 Phase を定義しない。

**engine の版ごとの記録は 2026-07-28 に [render engine の版史](docs/spec/render-engine-history.ja.md) へ移した。**
版史は過去の記録として保持する。現行の版・同一性・参照コーパス・保存とPNGの規則は本書 §2.1、新しい変更履歴は [CHANGELOG.ja.md](CHANGELOG.ja.md) を参照する。

## 16. ライセンス

**MIT License** （Copyright 2026 Shinichiro Oikawa）

- 「誰でも使える」コンセプトと一致する
- プロジェクトの広がりを優先する
- 将来的にデュアルライセンスへの移行は可能

---

## 17. 残件と検討事項

公開仕様は残件一覧や運用手順を持たない。実装済み範囲は [実装状況](docs/spec/implementation-status.ja.md)、設計・実装の経緯は [CHANGELOG.ja.md](CHANGELOG.ja.md)、既存の描画層の版記録は [版史](docs/spec/render-engine-history.ja.md) に保持する。


---

## 18. JSON Score

`weight: "technical_pen"` は Score 0.27.0 を要する。古い版の楽譜にこの値を入れることはできない。

道の句は単独の並べる（2 個以上）に使う。例は「池のまわり」（横0.3、縦0.3から横0.7、縦0.3から横0.7、縦0.7から横0.3、縦0.7から横0.3、縦0.3まで）に、白い点を8つ並べる。英語は from P to P to P と to を繰り返す。名前を付ける場合は on の後に名前を書き、座標を括弧で囲む。測る数で各軸 0〜1、3〜16 点。隣接する同一点は断る。二点は従来の端の列と同じ版とバイトになる。

Score 0.26.0 の arrangement.resolved.recipe の polyline は絶対位置の配列 points を持ち、一命令を保つ。手で書くときも `jitter: 0` を明記する。揺れ、間隔、軌跡、群の錨を伴う折れ線は受け付けない。短辺単位の総長 L を資源制限後の個数 n で等分する。開いた道は両端を含め iL/(n−1)、始点と終点が同じ輪は始点から iL/n（i は 0 から n−1）。1 個なら L/2。重心を移さない。色の巡り・推移と薄れを保ち、方向の薄れは両端の指定軸の差が 0 なら fade_direction_off_axis とする。輪でも外への薄れは使える。

旧向きの句は数値の角度と同じ Score になる。丸い点には使えない。線と自由線は二点で向きを示し、向きの句は使えない。丸い点・線・自由線の向きの句は `invalid_numeric_angle` で止める。従来の数値の角度の適用範囲は変わらない。

明示揺らぎは§13.6の三次元resolverから既存`Instruction.variation`へ届く。Scoreのdeserialize default（Medium / Medium / None）は従来どおりであり、sourceの一slot以上から解決するdefaultと区別する。作者は内部Variation JSONを自然DDLへ直接書かない。

明示named位置は、通常DDLと宣言済みflat Macroの共通geometry consumerで、次の表の範囲から`at.region`へ解決する。範囲はcanvas各軸0..1で、各軸を3等分した帯（0〜1/3、1/3〜2/3、2/3〜1）を基にする（端と隅は狭い独自の範囲）。

- 置く・引く（一か所）: 範囲を中心のまわりに2/3へ縮めた領域を`at.region`とし、その中で演奏時に基準点を選ぶ。図形全体を収める範囲ではない。
- 散らす・敷き詰める: 図形を範囲の中に置く。散らすは範囲の中心を基準点に、範囲の大きさをdomainにする。敷き詰めるは範囲を`at.region`とし、その中に格子を置く。正方形でない画面でも、格子は範囲の左上の角から範囲いっぱいに置く（render engine 86）。
- 並べる: 2個以上の列は、範囲の中心を通り列の向きに画面を横切る弦の上に、弦を個数で等しく分けた区画の中心へ並ぶ（DDL engine 63）。位置の言葉は列がどこを通るかを決める。横と縦の列は、範囲の中心を通って画面の端から端までを通り、列の向きでは画面の中心に来る。斜めの列は画面の短い辺より短いことがあり、一歩は弦を個数で割った長さになる。向きを書かないときは、範囲の長い辺の向き（範囲の横幅と縦幅を画面に対する割合で比べ、縦のほうが長ければ縦一列、そうでなければ横一列）。両端を数値の端で書いた列は、最初と最後の痕が二つの点に来る（下の数値の端、DDL engine 65）。
- 1つだけの並べる・散らすは置くと同じ。
- 位置の省略: 置く・引くは`center`と同じ。並べる・散らす・敷き詰めるは画面全体を範囲にする。

| place identity | 領域 [x0,y0,x1,y1] |
|---|---|
| top | [0,0,1,1/3] |
| bottom | [0,2/3,1,1] |
| left_edge | [0,0,1/10,1] |
| right_edge | [9/10,0,1,1] |
| top_edge | [0,0,1,1/10] |
| bottom_edge | [0,9/10,1,1] |
| center | [1/3,1/3,2/3,2/3]（中の升目） |
| corner | 左上[0,0,1/5,1/5]、右上[4/5,0,1,1/5]、左下[0,4/5,1/5,1]、右下[4/5,4/5,1,1]の一つ |

`center`（中心）は中の升目で、置くときの基準点は`[7/18,7/18,11/18,11/18]`から選ぶ。位置を省いて置いた図形と同じである。Anchorの`center`だけは一点(0.5, 0.5)である。四辺は狭い帯であり固定点ではない。英語では端をハイフンでも空白でも書ける（`left-edge`と`left edge`、右・上・下も同じ。DDL 17）。補完が範囲の括弧の前に残す言葉も、どちらの書き方でもその端の範囲と照合する（§12.7.1）。
隅はScoreへ下ろすlowererが`inku.score-place-selection.v1`専用domainで決定的に選ぶ（モデルは使わない）。Verified original pre / expanded meaning
digest、NoneとSome(0)を区別するtag付きcomposition seed、directの元logical ordinalまたはMacroのsemantic
ordinal / expansion path / generated ordinalをframeし、SHA-256先頭byteのmodulo 4を左上・右上・左下・右下へ写す。
四択なので異なる構図seedでも同じ隅になり得る。選んだ隅をsource / canonical meaning / provenanceへ書き戻さず、
隅内のanchorは既存Rendererのrender seedが選ぶ。
Tableはpolicyの有理数定義から最後にだけScore f64へ変換する。Policy IDは同じでも内容digestは変わり、
semantic schemaの新versionを意味しない。未指定位置は補わず、named/numeric conflictを保つ。

数値の範囲（DDL Spec 15、DDL engine 52）: 位置を、画面に対する割合の範囲で書ける。

- 書き方: 作者の言葉の直後に括弧で範囲を置く（`右下（横0.67〜1、縦0.67〜1）に`、`at the bottom right (horizontal 0.67 to 1, vertical 0.67 to 1)`）か、範囲だけを書く（`画面の横0.2〜0.5、縦0〜0.3の範囲に`、`in the range horizontal 0.2 to 0.5, vertical 0 to 0.3`）。括弧の前の言葉は元の言葉として残すが、compilerは読まない（語彙を増やさない）。言葉は、日本語では節の頭・読点・「を」の後から括弧まで、英語では前置詞`at`・`in`・`on`の後から括弧まで。日本語の範囲の後には「に」が続く。
- 言語モード: 日本語の形は日本語の指示書だけで、英語の形は英語の指示書だけで読む。日本語は、括弧に全角丸括弧「（）」と半角丸括弧「()」、範囲の記号に全角波ダッシュ「〜」・全角チルダ「～」・半角チルダ「~」・半角ハイフン「-」・全角ハイフン「－」（ハイフンは2026-10-05の作者の判断。境界は負にならないので、数と数の間のハイフンはつなぎとしか読めない）、軸の区切りに「、」「，」「,」を受け、数に全角の数字・ピリオド・スラッシュも受ける。英語は、半角丸括弧、範囲は`to`・半角ハイフン`-`・en dash`–`（ハイフンとen dashは2026-10-05の作者の判断）、軸の区切りは`,`、数は半角だけで、「~」は範囲にならない。
- 数: §18.1に従う。各境界は0〜1で、始まりは終わりより小さい（幅0は断る）。外れた範囲は`invalid_numeric_range`（blocking）。英語では、整数のすぐ後の点は文の終わりで、点の後に数字が続くときだけ小数点と読む（`… vertical 0.66 to 1.` の境界は1。DDL engine 71。それより前は、こう終わる範囲と二点が読めず、既定の位置に落ちていた）。
- 意味: 4つの境界を正確な有理数で持ち、名前の位置と同じ決まり（上の箇条）で描く。同じ数の名前の位置と数値の範囲は、同じ計画になる。元の言葉は出どころにだけ残り、意味とそのdigestには入らないので、言葉を直しても描き方は変わらない。控えと照らして言葉だけが変わった場合、描く前に置き手が数を書き直す（§12.17）。
- 衝突と未対応: 同じ図形に、名前の位置・数値の位置・数値の範囲のうち二つ以上があれば衝突とする。外形の縦横比（`aspect`）を持つ物の語（§4.14）の呼び出しは、四角と同じく数値の範囲を位置として使う。情景の語の呼び出しに書いた数値の範囲は、本体全体の外側の配置に一度だけ使う（§4.14）。まとまりの成員に書いた数値の範囲は、Scoreへ届ける形がまだ無いので、未対応として診断する。
- Scoreでは、範囲から求めた数が、`at.region`、`arrangement.resolved`の`anchor`（`named`の領域）と`domain`に入る。
- 埋める（DDL engine 56、2026-10-02）: 埋める範囲を数値の範囲で書く（`右（横2/3〜1、縦0〜1）に、黄色い四角を埋める。`）と、同じ数の名前の位置と同じく、その範囲そのものを埋める。色などの列で埋める文も同じ。Scoreは、埋める範囲の長方形`bounds`にその数を入れ、範囲の出どころ（`fill_groups[].target.owner`）を`numeric_range`（書いた場所`source`を持つ）として記録する。この出どころを持つScoreは版0.18.0である。描画は範囲の数だけを読むので、同じ数の名前の位置と同じ画になる。埋める対象の図形に書いた数値の範囲は、名前の位置と同じく、その図形を置く範囲になる（Scoreの形は変わらない）。
- 構図の印（2026-10-03、2026-10-05に廃止）: Build 1155〜1163の構図（§12.6.2）は、範囲の前に印「［構図］」（英語は`[composition]`）を置いた。印は括弧の前の言葉と同じく読まれない語で、意味とdigestに入らない（`［構図］右下（横2/3〜1、縦2/3〜1）に`は`右下（横2/3〜1、縦2/3〜1）に`と同じ計画になる）。DDLの自然言語らしさを下げるため、2026-10-05の作者の判断で書かなくなった。保存済みの作品の印はそのまま読む。

数値の端（DDL Spec 21、DDL engine 65、2026-10-19 作者の判断「端を数で書く形を足す」）: 列と線の両端を、画面に対する割合の二つの点で書ける。

- 書き方: 日本語は「（画面の）横A、縦Bから横C、縦Dまで」（`画面の横0.118、縦0.5から横0.882、縦0.5まで、半径0.03の青の細いペンの空の円を5個並べる。`）、英語は`from horizontal A, vertical B to horizontal C, vertical D`（`line up 5 blue thin pen empty circles radius 0.03 from horizontal 0.118, vertical 0.5 to horizontal 0.882, vertical 0.5.`）。数値の範囲と同じく一つの字句として、語より先に読む。「画面の」は書かなくてよい。日本語の横と縦の区切り・全角の字・空白は数値の範囲と同じで、英語は語の大文字小文字を問わず、横と縦の間の読点を省ける（数値の位置と同じ）。数は§18.1の範囲と同じ。
- 検査: 二つの点は画面の上にあり（各値0〜1）、同じ点ではない。外れたら`invalid_numeric_segment`（blocking）。
- 意味: 二つの点を正確な有理数で持つ（意味の`numeric_segment`は`{"basis":"canvas_axes","from":[横,縦],"to":[横,縦]}`。数値の端の無い文の意味・出典のbytesとdigestは変わらない）。同じ図形に、名前の位置・数値の位置・数値の範囲・数値の端のうち二つ以上があれば衝突とする。
- 並べる（2個以上）: 最初の痕を一つ目の点に、最後の痕を二つ目の点に置き、間を等しく分ける。錨は二つの点の真ん中の一点（`named`の領域`[x,y,x,y]`）で、見切れを許す。二つの点の縦が同じで一つ目が左なら横の列（区画は二点の横の差を短い辺の単位にして（個数−1）で割った長さ、domainは［区画×個数、画面の高さ］）、横が同じで一つ目が上なら縦の列（domainは［画面の幅、区画×個数］）、ほか（右から左・下から上を含む）は一つ目の点から二つ目の点へ進む斜めの列（一歩は二点の差を短い辺の単位にして（個数−1）で割ったもの、domainは画面）。資源の上限で個数を減らしたときも、減らした個数で区画・一歩を作り直して両端を保ち、1個になったら真ん中に置く。
- 線・自由線（引く・置く、1本）: `from`を一つ目の点、`to`を二つ目の点にし、回転は書かない。
- 未対応と衝突: 閉じた形・点・弧を1個置く、1個の並べる、散らす・敷き詰める・埋める、線を2本以上置く、まとまりの成員、埋める対象の図形は`unsupported_numeric_segment`。二つの点が向きと長さを決めるので、1本の線の長さ（数の寸法）と数値の角度は`numeric_segment_conflict`（歳時記 v4 までは、大きさの語・幅の語（全幅・半幅）・かたむきの語と、並べる向きの語も同じだった。v5 ではこれらの語を読まないので、読めない句として診断される）。Macroの呼び出しに書いたら`unbound_macro_caller_meaning`。
- 作品計画（下絵）は数値の端のある文を読まない。数値の位置と同じく、「配置を変える」（§12.6.3）はその作品を選び直さない（法則の記録の層を除く）。Scoreの形は変わらない。

数値の角度（DDL Spec 22、DDL engine 66、2026-10-20、段B-4a）: 痕を回す角度を度の数で書ける。

- 書き方: 日本語は「回転A度」（`画面の横0.5、縦0.5の位置に、一辺0.1の回転30度の赤い四角を1個置く。`）、英語は`rotated A degrees`（`degree`も読む。`place one red square side length 0.1 rotated 30 degrees at horizontal 0.5, vertical 0.5.`）。数値の範囲・数値の端と同じく一つの字句として、語より先に読む（整数を個数として読まない）。日本語は句の頭か「の」「、」などの後に書き、「の」で形に付く。英語は数の寸法と同じく名詞の後に書き、語の大文字小文字を問わない。数のない「回転」「rotated」は、今までどおり種で選ぶ角度の語。
- 値: §18.1の測る数を使う。0以上360未満で、外れたら`invalid_numeric_angle`（blocking）。
- 意味: 楽譜の`rotation`をA度にする（楽譜と同じく時計回り、yは下向き）。一つの文の痕の全て（1個・列・敷き詰め・散らし）に効く。旧歳時記の上弦・下弦の弧（保存互換）は、かたむきの語と同じく、その上に90度・270度を足す。意味の`numeric_angle`は`{"degrees":正確な有理数,"sense":"clockwise"}`で、数値の角度の無い文の意味・出典のbytesとdigestは変わらない。鏡写しの文に書いた数値の角度は、かたむきの語と同じに扱う。
- 未対応と衝突: 点は角度を持たない（`unsupported_angle_for_primitive`）。数値の角度を二つ書くと`conflicting_angles`（歳時記 v4 までは、かたむきの語と一緒に書いたときも）。二つの点で書く1本の線・自由線は二つの点が向きを決めるので`numeric_segment_conflict`。Macroの呼び出しに書いたら`unbound_macro_caller_meaning`。
- 下絵は `turn` で数値の角度を書く（§12.6.2）。数値の位置と同じく、「配置を変える」（§12.6.3）は、法則の記録の層を除き、数値の角度を選び直さない。Scoreの形は変わらない。

薄れと色の推移（DDL Spec 23、DDL engine 67、2026-10-20 作者の判断「語を足して全て入れる」「文法の形にする」「順に段々に移して」）: 配色の段の色の法則（B13・B14の薄れ、B16の色の推移）が刷る形として、列と散らしの痕の薄れと、色の列を一度だけ移す形を書ける。どちらも文法で、歳時記の語は増やさない。

- 薄れの書き方: 日本語は「左から右へ薄れさせて、」「右から左へ薄れさせて、」「上から下へ薄れさせて、」「下から上へ薄れさせて、」「中心から外へ薄れさせて、」（`画面の横0.1〜0.9、縦0.45〜0.55の範囲に、左から右へ薄れさせて、赤い小さな円を5個並べる。`）、英語は文の終わりに`fading from left to right`（`right to left`・`top to bottom`・`bottom to top`も）と`fading outward from the center`（`line up 5 small red circles in the range horizontal 0.1 to 0.9, vertical 0.45 to 0.55, fading from left to right.`）。数値の範囲などと同じく一つの字句として語より先に読み、句の中の場所の語（上・下・中心）を一語として読まない。日本語は句の頭か「、」「の」などの後に書き、英語は語の大文字小文字を問わない。色の列と並べて書ける。一つの文に一つで、二つ書くと`conflicting_fades`。
- 薄れの意味: 楽譜の`Arrangement.fade`にする。向きの四つは2個以上の列（範囲の列・数値の端の列・斜めの列）の`directional`で、名指した端の痕が最も濃く（線の不透明度の上限0.70、塗りはその0.625倍）、反対の端へ0.26まで薄れる。列の痕は、横の列は左から、縦の列は上から、数値の端の列は一つ目の点から数える。名指した端が数え始めでないときは、同じ痕を反対の端から数える列（横の列は一歩(−区画, 0)、縦の列は(0, −区画)の斜めの列、斜めの列は一歩の符号を返す）にして、痕の位置は変えない。「中心から外へ」は2個以上の列と散らしの`outward`で、中心（並べ方の中心、無ければ置き場の中心、無ければ痕の重心）に近い痕ほど濃い（0.62から0.18、塗りは0.55倍）。色のヒントの霞などの語は薄れより先に効く。意味の`fade`は`{"direction":向き}`で、薄れの無い文の意味・出典のbytesとdigestは変わらない。
- 薄れの未対応: 列の軸に無い向き（縦の列の左右、横の列の上下）は`fade_direction_off_axis`。敷き詰めた格子・1個・1か所の束・埋める・向きの四つを書いた散らしは`unsupported_fade`。Macroの呼び出しに書いたら`unbound_macro_caller_meaning`。どれも文を省き、黙って捨てない。
- 色の推移: 「A・B・Cの順に段々に移して、」（英語は`shifting through A, B, and C in order`）は、「順に繰り返して」と同じ色の列を、繰り返さずに痕の端から端へ一度だけ移す。痕kの色は列のfloor(k×色の数÷痕の数)番目で、楽譜の`color_cycle`は痕の数と同じ長さになる（`黄・橙・赤の順に段々に移して、小さな円を9個並べる。`は黄・黄・黄・橙・橙・橙・赤・赤・赤）。並べると敷き詰めるだけに使え、散らす・埋めるは`unsupported_color_shift`、痕が色より少ないと`color_shift_longer_than_count`。形・組・画材などの列は段々に移さない（`shift_needs_colors`）。意味の色の列の`kind`は`shift`で、繰り返す列は今までどおり`cycle`。
- 薄れと色: 薄れのために反対の端から数える列は、色の列（交互・順・段々）を痕の数の長さに広げてから逆にし、色は列のもとの数え方の痕に当たる（`赤と灰を交互にして、右から左へ薄れさせて、`の色は左から赤・灰・赤・灰）。
- 3色以上の巡り: 「A・B・Cの順に繰り返して、」（`repeating A, B, and C in order`）は前から3色以上を巡らせる。作品計画の数の刷りは2色の交互だけを刷っていたので、DDL 23から3色以上の巡り（「順に繰り返して」）、推移、薄れも刷る（配色の段が使う）。法則の段の刷りは今のまま2色だけ。
- 作品計画（下絵）の語には入らない。「配置を変える」（§12.6.3）は、色だけの列と薄れのある文の句を字のまま残して範囲だけを選び直す。Scoreの形と描画エンジンは変わらない。
Noncenterとrelationの未対応境界は広げず、relationを黙って落とさない。このdeliveryは通常の共有runtime / UI / 保存経路から使用される。

JSON Score は共有lowererが検証済みmeaningから作る機械可読の楽譜である。**最終的な作品ではない** — renderer が演奏する構造である。

楽譜の主要な概念:

- `canvas`: 選ばれたキャンバス比の識別子（`square`・`golden` など）
- `instructions`: 順序を持つ描画命令
- primitive のフィールド: canonical exact 10であるline・circle・ellipse・triangle・square・polygon・arc・point・cloudform・free_lineと関連する処理データ。PointはCircleとは別のidentityを持つ丸いfilled markである。free_line（自由線、Score 0.21.0）は線の幾何を持ち、道筋は演奏が決める（§14.10）。`rectangle`はprimitiveではなく、別の作者裁定とschema / versionなしに追加しない
- `weight`: 素材／道具の質
- `process`: 痕のつくり方の見え方（相の筆）。`scraped`（削り跡：描いてから刃で削る）・`reserved`（塗り残し：描かず、ほかの痕をその形の内に置かない）・`restated`（重ね描き：薄く3度、少しずつずらして描く）。Score 0.25.0を要する。欄が無い楽譜は今までの版とJSONのままである（無い時は書かない）。`Instruction` の最後の欄である。render engine 106 が描く（§13.5「相の筆」）。
- `variation`: 目に見える揺れ・にじみ・震え・運動の挙動
- `arrangement`: 個数・分布・経路・グループ化・密度・減衰・色循環
- `rotation`: 形レベルまたはグループレベルの向き
- `color_hint`: カタログ色を解決するときの任意のヒントと、renderer が絵の性格として読む記述マーカー
- `note`: 任意の、機械が書く処理注記。**描画には決して届かない** — 演奏 seed の許可リストの外に在り、Scoreを書いていた旧Stage 2 には決して出力しないよう指示していた（今のLLMはScoreを書かない）。coerce と API は診断をここへ記録する。診断が色の記述と取り違えられないようにするためである。**これは処理が走った順の履歴であり、最終的な Score や絵の現状を要約する欄ではない。** 後続処理が先行診断の結果を覆した場合も両方残りうるため、`note` の一節だけを現在の色・形・配置の証拠にしてはならない。**宣言順は 2 番目に置いてある** — 任意フィールドの充填率は宣言順の末尾へ向かって上がるからである
- `at.region`: 任意の正規化された配置領域 `[x0,y0,x1,y1]`。renderer の seed が解決する
- `relation`: 直前の命令に対する任意の観察可能な関係 — §14.2 の 11 語（`along`・`not_touching`・`cutting`・`between`・`touching`・`connected`・`resting_on`・`inside`・`overlapping`・`crossing`、および `mirror_relations` で運ぶ `mirrored`）。触れる関係は両端点を固定し、つながる関係は始点を前の終点へ移す

**記述が明示した個数は、その後のいかなる読み取りより優先する。** Canonical meaningは値をlosslessなsymbolic intentとして保持する。資源上限の純粋な事前検査（pure ceiling preflight）は、展開、配列確保、またはその他のO(count) materializationより前に走る。`u32::MAX`等もclampや代表数へsilent rewriteせず、単独primitiveは予算内のsource順prefixを描画して要求数と実行数を診断する。現行runtimeに残る閾値と代表化はcompatibility behaviorであり、canonical countを別の値へ変えるsemantic authorityではない。

**大きさには三つのauthorityがある。** `unspecified`、`explicit qualitative`、`explicit numeric geometry`を混同しない。現行の単独図形・反復配置で、個数と独立にcircle / square / ellipse / cloudform / triangle / polygonについて、normalのdiameter / side / widthをcanvas短辺の`6/25`（0.24）、ellipse / cloudformのheightをwidthの`3/5`とする。Lineのnormal lengthとArcのnormal chordも`6/25`、free_lineのnormal lengthは`11/20`（0.55）で、Arcのsagittaはchordの`1/4`、Pointのnormal diameterは`3/250`（0.012）である。歳時記 v4 までのおおきさ5語、ごく小さな・小さな・普通の大きさ・大きな・ごく大きなは、それぞれ倍率 `3/8`・`1/2`・`1`・`3/2`・`7/4` を使った（v5 の通常DDLは読まず、保存した作品の移行がこの倍率で数の寸法へ書き換える）。内部の `CoreModifierValue` の9値と幾何方針は保存済み Macro 定義などとの互換のため `3/4`・`5/4`・`2`・`8/3` も保持するが、これらは歳時記の語ではない。通常geometryへexact rationalとして一度だけ掛ける。Lineはlength、Arcはchordとsagittaを相似に、Pointはdiameterを拡縮する。既存`small`はstandard-smallであり、`普通の大きさ`というexplicit normalはunspecifiedへ畳まない。Explicit numeric geometryへqualitative sizeの倍率を掛けない。数値寸法・qualitative size・全幅／半幅を複数指定した場合は、それぞれを独立候補として保持し、`ConflictingSizeSpecifications`に候補と有効値を記録して代表寸法の最小値へ相似に回復する。元の指定と明示した縦横比を保ち、旧Stop / OmitAndContinueの両入力に同じ回復を適用する。自由なdegree同義語やhidden LLMで補わない。

Explicit numeric geometryはdimension、basis、canonical base-10 coefficient / scale（有限小数にならない点・寸法は既約分数）、source spelling provenanceを保持する。Scoreの`f64`へ変換するのは一つのdeterministic lowering boundaryだけで、silent clamp / rescaleをしない。過去のcircle `0.038` / ellipse `0.06×0.032`という固定寸法 calibration は現役candidateではなく、context前のcandidateはsymbolic size intentを保持する。値と経緯は CHANGELOG に置く。

寸法の数の読み方と単位は§18.1に従う。Sizeとpositionを解決するcanonical policyの単一ownerは`inku-ddl`で、そのidentity / digestは`inku.geometry-resolution-policy.v1`である。Compiler lockはこのidentity / digestを参照・attestし、`ddl_engine_version`はactivation metadataに限定する。`size_rule_version`や二重ownerを作らない。

同じpolicyは明示angleも所有する。`horizontal=0`、`vertical=90`、`diagonal`は`45 / 135 / 225 / 315`、`rising` / `falling`はそれぞれ整数度`[-37,-23]` / `[23,37]`、`left_rising` / `left_falling`は`[203,217]` / `[143,157]`、`rotated`は各45度境界から5度を超えて離れた整数度を有限一様に選ぶ。SHA-256のangle専用domainへ、lock検証済みoriginal pre / expanded meaning digest、tag付きoptional `composition_seed`、logical occurrence、angle identityをframeして選ぶ。同じmeaningのinline / continuationは同じ選択になり、真の別occurrenceは別keyを持つ。render seed、raw source bytes、full-lock digestは材料にしない。

CircleとPointの回転extentは同じ半径、ellipseは理想楕円、cloudformとsquareは宣言width / heightの矩形envelope、Line・free_line・Arcは最終的な有限端点・弧を使う（free_lineは道筋でなく始点と終点）。数値配置では短辺単位の宣言寸法を物理空間で回してcanvas各軸へ戻し、画面で切る。Line / Arc / Squareのangleはdirectとflat Macro Emitの両方で同じresolverを通って`Score.rotation`へ届く。丸いPointの明示angleはunsupportedであり、別の回転形へ読み替えない。

6つの閉じた形（circle・ellipse・square・triangle・polygon・cloudform）のNamed Score instructionは`center` / `position`を持たず、解決済みの`radius` / `size`と`at.region`を持つ。Line / Arc / Pointは有限な基準geometryとsemantic anchorに加えて`at.region`を持ち、Rendererがそのanchorをregionへ移す。数値positionだけはanchorのunit intervalを検査する。Named経路はregionをshape-safe範囲と交差させず、寸法の縮小、fit目的の再配置・再抽選、空intersection停止を行わない。

作者A裁定では見切れを許す。Rendererが行うregion extentの短辺換算、performance seedによるanchor選択、基準点のunit-interval clamp（squareのtop-leftを含む）はそのままである。したがって座標補正が一切ない、またはshape全体が常に紙内に収まるという保証ではない。Engine 42では、point座標はcanvas各軸の正規化座標、size / radius / gapはcanvas短辺単位という既存wireを保ったまま、square / triangleのsemantic center、移動、回転pivot、performed bounds、relation、composite offset、arrangement fitを一つの物理短辺座標族で計算して各軸へ戻す。Engine 43ではLineの端点中点、Arcの弦中点、Pointの中心をsemantic anchorとする。Typed Arcは既存optional `position`へ弦中点を運び、field不在の旧Score Arcは円中心anchor・回転を保つ。Canvasを渡さない公開helperは従来の正規化座標互換を保つ。

現行共通経路では、置く・引くの省略countを1、単独の並べる・散らす・敷き詰めるを8へ解決し、組と埋めるは専用の省略個数規則を使う。明示countはsymbolic intentとして保持し、resource policyを確認して反復をmaterializeする。zeroは診断し、qualitative countを勝手な整数へ変換しない。Touch省略はpen、continuity省略はsolid、closed surface省略は塗りで、明示emptyは塗らず明示solidは同じ既存fill経路へ届く。色省略には、Rendererの既存`work_color_assignment` / `resolve_color`と同じ実background / black / whiteのRGB・OKLCH L観測を明示contextとして要求する。`inku-ddl`の単一policyがbackgroundとの差の大きいblack / whiteを選び、同差はblackとする。背景を覆う地（木炭地・メゾチント）では、backgroundの代わりに地が見せる色（地の本体をbackgroundに重ねた色。本体の色と濃さは描画と共有する`inku-score`の表）と比べる（DDL engine 61）。明示色はpalette contextを要求せず、その色を保つ。各instructionの明示値は独立に優先する。旧Stop入力は互換で受けるが、recoverableなrelation意味エラーを全停止には使わない。両入力ともunsupportedなcolor / touch / continuity / surface quality / intensityを独立fieldとして省略し、実際に使ったcontrast color / pen / solid / fill、または保持した明示qualityを診断する。それ以外はsource instruction、Macro Emit / structural subtree / invocation、Ground、coordinated groupの最小成立単位で省略する。relationは不成立ならerrorとしてrelationだけを外し、図形とgroupを元の変形後配置で残す。Relationのprevious-one / twoは元source indexの意味を保持し、省略後の圧縮indexへ付け替えない。Lowering resultは使ったcanvas / background / resolved palette contextとgeometry policy digest、mode、outcome、gap、owner / span / dispositionを保持するが、元のsemantic document / canonical meaning / provenanceへdefaultやfocusを挿入しない。

静けさ・膜・記憶の場面のために繰り返しを間引く**静けさの密度 governor は、個数が明示されたグループには効かない** — 静けさは場面の読み取りであり、明示された数は読み取りではないからである。文字どおりのグループが合わせて `max_expanded_primitives`（既定 400）を超えるときは、最大のものから順に代表表現へ移し、次のものが譲る前に予算を測り直す。**読み手が数えられたはずの小さなグループは文字どおりのまま残る。**

Line / Arcはnormal appearanceで非fill、PointはCircleとは別identityの丸いfillになる。Pointの明示surface / variationは未裁定のためtyped unsupportedである。

場面の色調の規則は、いまのところ抽象色だけから選ぶ。

- 春・花・芽・暖かい光 → 赤／緑／白へ寄る
- 水・夜・月・雨・霧・冷たい空気 → 青／白／灰へ寄る
- 森・葉・草・苔・香り → 緑／白／灰へ寄る

9 つの抽象色（§3.1）では表せないニュアンスは、カタログに基づく描画のために `color_hint` へ残す。

**関係は逐次である。** `along`・`not_touching`・`cutting`・`touching`・`connected` は直前の 1 命令を指し、`between` は直前の 2 命令を指す。**任意の id も前方参照も、関係のための補修 governor も無い。** 妥当でない関係は検証または coerce が警告を記録して落とし、命令は関係なしで通常どおり描画される。回復可能な接続の失敗も関係だけを外し、現在の命令・組・後続を保持する。**coerce 層は妥当でない関係を取り除いてよいが、新しい関係を足してはならない。** JSON Score の `relation` は正規化 DDL の明示的な「前の対象」の句のために予約されている — `前の線に沿って` / `along the previous line`、`前の形に触れない` / `not touching the previous shape`、`前の線を切る` / `cutting the previous line`、`前の二つの間に` / `between the previous two`、明示の接触句 `前の線に触れる` / `touching the previous line` と `前の弧に両端で触れる` / `touching the previous arc at both ends`、そして `前の形につながる` / `connected to the previous shape`。**触れる・つながる関係が自発的に足されることはない。** 自然言語の近さ・律動・前後・近い・遠いは、関係ではなく位置・経路・回転・間隔で表す。

領域（`at`）と関係の両方を持つ命令（プラグインの member による双弧など）は、まず領域で置かれ、次に関係で解決される（v1.94）。触れる関係では**直前の命令の端点が最終位置を決める**ので、領域は連鎖の起点の情報として働く。演奏時に初めて解決不能と分かった関係は落とす。grid layoutがrelationを消費する場合などwarning-classの失敗はstructured warningを記録するが、prior boundsの不足やcanonical-silentな退化幾何のfallbackは警告なしでrelationを落とす。

通常DDLの`touching`では、現在はline・通常arc・free_line、直前は完全句が名指すlineまたは通常arcである。直前のfree_lineを名指すtouching句はない。renderer は直前の命令の**演奏された端点**を取り、現在の端点をそこへ固定する。弦長 `c`・符号つきの演奏された矢高 `b` の弧については `r=c²/(8|b|)+|b|/2` で劣弧を再構成する。中心は膨らみの反対側に在り、直前が弧であれば新しい弧は既定で反対側へ膨らむ。劣弧の巻き方向は SVG の弧描画と同じ共有の約束に従う。揺らぎと筆致の演奏は両端点を固定したまま内部にだけ働く。閉じた形と端点を持たない対象は、警告を記録して**落とすだけ**で拒否する。演奏された幾何が退化した場合も描画時に関係を落とす — **座標の補修も governor も導入しない。**

端点・接線・矢高の検証は、祖先グループの回転を含むすべての描画変換を合成したあとの**キャンバス座標で**行う。

`touching` 関係は、かつての緩い距離制約の一様な族を、**1 つの厳密な端点制約と引き換えにした**。その代わり、演奏された座標を Score へ凍結させることなく、二弧の葉のような閉じた有機的輪郭を書けるようになった（その後、§14.2 のとおり `connected`・`resting_on`・`inside`・`overlapping`・`crossing`・`mirrored` を加えて現行 11 語となった）。保留中の `continuing` 候補は現行版の外に在る。

システムは **DB の履歴レコードを正本として扱う。** SVG・JSON ファイル・PNG ファイルその他の作品は派生出力である。

### 18.1 数の書き方

回転の度も測る数で、時計回りに 0 以上 360 未満。`回転45/2度` と `回転22.5度` は同じ意味になる。英語は半角で符号を付けず `rotated 1 degree`、`rotated 45/2 degrees` と書く。範囲外は `invalid_numeric_angle` で止める。

位置の句、範囲、二点、角度、法則の測りと物の置き場は同じ読み手を使う。符号なしの整数、整数部のある小数（小数点以下1〜6桁）、分数（分子0〜1,000,000、分母1〜1,000,000）を受ける。半角の数字・点・スラッシュを使い、日本語では全角も受ける。個数は従来の整数のみ。引用なしの位置・寸法とこれを受ける Macro の引数も同じ数を読む。符号付きの数（負のゼロを含む）と小数部7桁以上は、位置では `invalid_numeric_position`、寸法では `invalid_exact_decimal` の blocking 診断とする。画面比の全角の数字とコロンは日本語だけで使える。寸法は短辺に対する正の割合、座標は各軸の0〜1、回転は時計回りで0度以上360度未満。量ごとの検査は字句と分ける。

正確な有理数で比べ、Scoreへ下ろすときだけ浮動小数にする。範囲・端・角度は分子と分母、有限小数の点と寸法は従来の係数と桁を保つ。`1/2` と `０．５` は同じで、`1/128` も丸めず `0.0078125` として持つ。有限小数にならない点と寸法は既約分数を保つ。

新しい句の数字を作るときは二進の値に最も近い小数第6位までの値へ丸め、等距離なら末位を偶数にする。半角で小数末尾の0と余る点を除き、整数は `1`、負のゼロは `0` とする（`0.0000005` の二進近似は `0` になる）。三等分の境は `1/3` を保ち、近い点 `0.333333` から境を推測しない。英語の整数直後の点は次が数字のときだけ小数点。旧core用の `1.0.` は§12.6.4の文末の整数に限る。上の印字は句の括弧内に使う。言葉で描くときに `placement` を省いた場合（既定の `numbers`）、core が句の外で書き直す数は従来どおり整数を `1.0` の形で印字する。従来の送信バイト、意味、Scoreは引用の読みの変更、分数の角度、分数・全角の測定、線と部分的に読める物の測定の変更が及ぶ場合を除き保つ。

---

## 19. キャンバスモデル

### 任意の3D表示実験

Web の「作品」では「聴く」が使える保存作品に「展示」の文字ボタンを置く。押すと 2D から直接展示に入り、「終了」で元の 2D 画面に戻る。設定の「展示」と、展示の中の「鑑賞の設定」で「冒頭に題名と記述を出す」を切り替える。既定はオンで、従来のブラウザ設定を引き継ぐ。「展示」を押すと導入の設定にかかわらず演奏と立体の準備を同時に始める。導入は演奏に重ねる題名と記述の表示だけを切り替える。同じ作品を再生中ならその位置から合流し、一時停止中ならその位置から再開する。展示と動画では記述の先頭に付いた番号（例：`#12`）を省き、題名、文中の番号、保存した記述は変えない。

立体化には通常の 3D 表示と共通の形状を用いる。塗った円は球、三角は三角錐、四角は角柱、線は管となる。塗らない円と楕円だけは展示で形を替え、描いた輪郭どおりの輪か、輪郭に経線と緯線を足したワイヤーの球にする。不透明度 0.8 以上の塗らない円が 1〜30 個ある作品では全てをワイヤーに、ほかの作品では全てを輪にする。管の太さは描いた線の幅に合わせる。切り抜かれた円は元の形のまま残す。塗らない円とほぼ同じ位置と大きさで重なる塗った円（直径が短辺の 0.1 倍を超える物）は、その中で一番大きい物の直径が短辺の 0.6 倍以上の作品では、球にせず表示しない。月や日のような小さな円だけの作品では残す。同じ描画命令の図形がほかに残らない時は、重なる塗らない円がその声部の発音と光を受け持つ。作曲は、形を替える前の図形を使う。フィルターを通した描画片の色を立体上の位置から連続的に参照し、透明な縁には元の顔料色を補う。展示中の背景色は図形ごとの色と透明度から、数の多い色を見分けやすい候補を選ぶ。原画の背景は変えない。描画片の細かさは紙の中の広さで決め、紙の外へ大きくはみ出す図形があっても粗くしない。葦のような物の語は、大きさに依らず、中身の絵を描いたままの板で見せる。「立体」では板が常に見る人の方を向き、「絵の空間」ではほかの板と同じに立つ。景色の一部にはせず、「おまかせ」の見分けにも数えない。「絵から作曲」は今までどおり、物を置いた箱と、その箱をよけた線の位置を使うため、曲は変わらない。

「立体」では、大きな塗らない円とその中の図形を一体にして、円の中心の周りに回す。波と散らしの動きになる作品は除く。輪かワイヤーになった円（楕円を除く）のうち最大のものを殻の候補とする。直径が紙の短辺の 0.4〜1.1 倍、横と縦の比が 0.9〜1.1 で、同心の輪を除いて中に 8 個以上の図形があり、殻と中の図形が全体の 8 割以上なら一体にする。中の図形は中心が殻の半径の 1.05 倍以内にあり、長い辺が半径の 2.2 倍以下のもの。殻の外の図形の置き方と「おまかせ」の選び方は変えない。

殻と中の図形は紙の上の間隔を保つ。線は長さを保って奥行きへ傾ける。線が 6 本以上で 8 割以上が中心から短辺の 0.03 倍以内を通るときは黄金比で前後 80 度までに散らし、ほかは向きに応じて前後 27 度までとする。線以外で中心から短辺の 0.02 倍未満にあるものは深さを 0 とする。長い辺の半分が殻の半径の 8% 以下の小さな図形で、線分までの距離が短辺の 0.006 倍未満のものは、最も近い線と一緒に傾ける。延長上は除き、同じ距離なら先に描いた線を選ぶ。残りは、輪では同じ平面に置き、ワイヤーでは小さな図形を球面に、半径の 60% までのものを殻に収まる一番深い所に置く。この二つを描いた順に前半は奥、後半は手前に振り分ける。それより大きなものは深さを 0 とする。小さな塗った図形だけ遠近による大小の差を強める。不透明度が 0.85 を超える立体を先に描き、透ける図形を奥から重ねる。

図形ごとの画は今の描画エンジンで描くため、古い版で保存した作品では、保存した原画と色や濃さが違う事がある。展示は、画を描いた順に紙へ重ねた物と原画を、長い辺を約 64 に分けた升ごとの平均の色で比べ、色差（CIE76）の平均が 2 を超える作品だけ、図形の画を原画に近づける。版画の全体に掛かる版の色は展示に出さないので、比べる前に原画から除く。近づける時は、図形ごとに、ほかの図形が上にも近くにも無い所の平均で原画と比べ、足りない濃さと色のずれを、隠れた所と紙の外の続きも含めて画の全体に同じだけ当てる。差が数段階（255 のうち 12）以下の図形は変えない。見えている所が 15% 以下の図形には、同じ命令の図形で分かったずれを当て、それも無ければ変えない。細い線は、わずかな位置の違いと区別できないので変えない。濃さは下げず、立体の不透明度も同じ割合で上げる。見せ方の「おまかせ」は近づける前の画で決め、形、作曲、保存した作品は変えない。近づけられない時は元の画のまま見せる。

展示の「見せ方」は「おまかせ」（既定）、「立体」、「絵の空間」から選ぶ。「立体」は全ての図形を上の形で見せる。「絵の空間」は、描かれた場所と、その中の物を分ける。紙の半分以上を覆う図形、紙の左右や上下の端から端まで届く面と横筋、並べて敷き詰めた図形などを場所とし、紙の地と合わせて奥の 1 枚の画にする。紙の左右の外は、場所ごとに 3 通りに分ける。帯などは縁で折り返して続け、縁で切れていた丘や雲や木は紙に隠れていた続きを見せ、縁に届かない物は出さない。山のような大きな塊は厚みを抑えた立体に、塗らない円や面と、淡い塗りの図形は 2D の画のままの札にする。月や日のような丸や、はっきり塗った小さな物は立体のまま残す。近い物はまとまりとして一緒に揺れ、描いた順に奥から手前へ並ぶ。

「おまかせ」は、場所か、大きな塊か、正面から見た広さが 0.2 以上の淡い塗りの面がある作品で、立体にすると絵が崩れる時に「絵の空間」を、ほかの作品では「立体」を選ぶ。崩れるとは、次のどれかがある事をいう。広さは紙を 1、長さは紙の幅を 1 とする。

- 正面から見た広さが 0.2 以上、厚みが 0.1 以上の立体になる図形。
- 正面から見た広さが 0.2 以上の、塗った四角。
- 塗らない図形のうち、画の広さが 0.1 以上で、正面から見た立体の広さがその 1/4 に満たない物。
- 不透明度が 0.2 以上、正面から見た広さが 0.02 以上で、その中の画の濃さの平均が不透明度の半分に満たない図形。
- 並べて敷き詰めた図形。

展示では、てざわりに応じて銀、黒鉛、漆、石膏、蝋、陶器、色ガラス、厚い顔料、鉱石、銅版、発光樹脂の11種の質感を描く。表面の粒や線の向き、光沢と余韻が、作品の指定や譜面上の音高、強さ、音価に応じて変わる。水彩のうち面積と不透明度から選んだ一つは、端末が対応する場合に奥の像を屈折させる。楽句によっては声部の間を光が渡り、長い音に合わせて一時的に結晶が浮かぶ。構図に合わせて周遊の高さを調整する。動画にも同じ演出を使う。

展示では、発音の順に最大4つの形が弧を描いて光を渡す。別の形同士が同時に応じることもある。光が届いた後、呼び手にも相手の色が残り、届いた図形を中心に、等間隔の細い同心の輪が3本、同じ速さで約1秒かけて広がり、薄れて消える。輪の太さと明るさは円周のどこでも同じにし、水面でだけ縦に縮めた楕円にする。暗い地では明るく、明るい地では濃く描く。「絵の空間」の画の上と、届いた図形の表面にも同じ輪を描く。単色では地を変えない。連続した線は筆先で、輪とワイヤーは輪郭の相手に近い所で応じる。譜面の音程に合わせて近づいたり離れたりし、似た音型で再会すると二粒が行き交う。長い曲では一度だけ三者以上が緩やかな弧を作ることがある。曲頭8秒を空け、交流の余韻の後はテンポに応じて1〜2秒以上の間を取る。声の少ない場面では長音から先ほどの相手へ光を返すことがある。

演奏中は音の強さと長さに合わせ、筆順のある線の先端が引いて伸び、塗りの色が抜けて戻る。円と楕円は中心から、角のある形は下から色が満ちる。静かな伴奏の変化は小さく、色の抜けた部分にも薄く形を残す。切り抜きなどで筆順の情報がない線は長さを保つ。

展示の「背景」は既定の「おまかせ」のほか、「揺らぐ水面」「霧の渡る空」「星の瞬く夜」「緋色の絹」「木漏れ日」「単色」を選べる。「おまかせ」は図形を見分けやすい背景色の明るさから、明るければ霧、中間なら水面、暗ければ夜空を選ぶ。展示の「鑑賞の設定」と設定の「展示」で選び、選択はブラウザに記憶する。背景は演奏位置に合わせて動き、一時停止で止まる。鑑賞スタイルを替えても、背景は同じ位置から動き続ける。右上の原画は保存した背景を保つ。「絵の空間」の「おまかせ」では絵の地と場所がそのまま背景になる。背景を選んだ時だけ、奥の画の代わりに、その景色の前へ空や海や地面などの場所だけを立て、紙の全面を覆う地は出さない。

Web 展示と展示動画では、手前と奥の光景が視点に応じて異なる速さで動く。水面には光の網、霧には重なる山並み、夜空には星雲と光芒、絹には金糸、木漏れ日には手前を漂う葉が現れる。図形の反応に合わせて背景の光も強弱を変える。単色には加えない。太鼓の胴鳴りを引き出し、木の打音を低く太くする。金属打楽器の拍には短い太鼓の響きを重ねる。

展示は操作欄を除く表示領域全体を使う。図形の縦横比を保ち、原画の枠を越えて配置できる。視点は距離を保って一方向に周遊し、上方から見下ろして背面へ回り込む。短い曲では急旋回を避ける。導入がオンなら演奏開始後も題名と記述を重ね、約6.5秒後から1秒かけて消す。一時停止中は表示時間も止める。共有コアが演奏位置から視点、注目する描画命令、同時に鳴る各声部の強弱を求める。各図形は対応する発音に合わせて位置、傾き、大きさと光を変える。反復した図形は同じ発音を共有し、動く方向を変える。曲の速さは保つ。端末の動きの軽減設定にかかわらず立体で再生する。「原画」で立体表示を続けながら右上に原画を重ねる。「題名と記述」で題名と記述を絵に重ね、冒頭に出ている間に押すと消す。準備中と、原画だけで聴く時も使え、題名も記述も無い作品ではボタンを出さない。どちらも表示中はボタンの文字を保って色を変え、もう一度押すと閉じ、互いに閉じず、演奏の再生・一時停止を変えない。右上の原画は動画には含めない。保存時の描画版が古くても、同じ保存楽譜から作った音譜と立体の描画版が一致すれば展示できる。音譜と立体の版が異なる場合や立体化できない場合は原画で聴ける。作品と音譜は変更しない。

展示の操作欄は画面の下の 1 段とする。左に「一時停止」（「再開」）と知らせ、右に「原画」「題名と記述」と、「鑑賞の設定」「動画として保存」「終了」を置く。今は使えないボタンは消さず、押せない形で残す。知らせは 1 つだけ出し、演奏の停止、準備中と切り替え中、切り替えの失敗、原画で演奏中、通常版で演奏中の順に優先する。幅が 744px 以下（標準の文字の大きさの時）ではボタンをアイコンだけにし、名前は吹き出しと読み上げに残す。900px 以下では知らせを操作欄の上に重ねる。操作欄と窓は、選んだテーマによらず暗い配色にする。

「鑑賞の設定」の窓で、見せ方、背景、鑑賞スタイルをその場で替える。演奏と「冒頭に題名と記述を出す」は、次に展示を開いた時から効く。設定の「展示」も、見せ方のほかは同じ項目を持ち、同じ値を保存する。見せ方は作品ごとの選びなので、この窓だけに置く。ブラウザに作品ごとに記憶し、「おまかせ」は記憶せず、200 件を超えたら古い選びから捨てる。見せ方を替える間は、演奏と元の景色を続けたまま次の景色を用意し、同じ演奏位置で入れ替える。鑑賞スタイルとは同時に切り替えず、順に行う。30 秒で用意できない時と失敗した時は、元の見せ方のまま知らせる。原画だけになっている時も、見せ方を替えると用意し直す。「おまかせ」で「絵の空間」を用意できない時は「立体」にする。切り替え中は「動画として保存」を押せない。窓は、窓の外を押すか Esc で閉じ、その時は展示を終えない。窓が閉じている時の Esc と、絵の二度押しで展示を終える。

#### 旧3Dビューア（Web の作品画面からの利用は一時休止）

正面の大きさは、ホストから渡された表示の箱の幅と高さの両方に紙を収めて決める。組み込みビューアでは、ガラス・立体のどちらも 3D 画面を二度押すと 2D に戻る。操作欄では、指がボタンの上から始まって 8 px より動いたときや欄が動いたとき、その押下を実行しない。

3D の「見せ方」はガラスと立体から選び、既定は立体とする。Web は最後に使った見せ方をブラウザに保存し、別の作品やページを開き直したときにも使う。以下の球・管・個体ごとの奥行きなどは立体の見せ方に適用する。

立体の GLB は画と色だけを持つ素の材質で書き出し、ビューアの光や陰影は含めない。

立体は正面で面に畳み、2D の順に重なるよう厚みを元の 0.2% 以下かつ層の最小間隔の 1/4 以下に抑える（極小の下限あり）。正面から 2〜12 度で厚みを戻し、「回すと層が開く」が入っていれば 3〜30 度で層間を最大 1.6 倍に広げ、線の接続点も一緒に動く。塗りの四角が画面の 20〜50% を覆うにつれ、厚みを短辺の 2% の板へ連続に移す。裏からはこの板を描かない。

継ぎ目を抑えるため、側面は前面の縁から内側へ画を折り返し、透明部分へ色を広げる。球は一つの材質で、回すほど後ろにぼかした色を見せる。塗りの線の管は筆跡の被覆の中心と幅に沿わせる。面の明暗は紙の法線に対して決め、暗い面は紙の色みに寄せる。塗りの被覆を高さに見立てた絵肌が光に応じて明暗を変え、光はポインタを追う。背景が塗色・白・黒なら最奥に紙の板を置き、回転に応じて周りと固定方向の光の影を濃くし、正面の影は 0 とする。画素は各面の面積で配る。

ガラスと立体は同じ慣性を使い、背面をまたいで離しても逆回転しない。視点ボタン・正面に揃える操作・リセットは慣性を止め、画面を押しても慣性を止められる。重いコマで下げた解像度は軽いコマで戻る。立体の欄は「摩擦なしで回り続ける」「回すと層が開く」「光の向き」で、2D 往復時には `solids` の `frictionless`・`open`・`light` を覚える。

ガラスは描画順にまとまりの名が変わるところで層を作り、1 層だけになるとき、題がないとき、または指示書と Score が対応しないときは命令ごとの層にする。隣の層をまとめて最大 8 枚とし、気配は最奥の別の面とする。各層は作品に応じて、縦・横・2 本の対角線に沿う軸とその両側の 8 方向、位置 5 本、角度 3 段階の 120 候補と平らの計 121 候補から選ぶ。端末に依らない長辺 48 マスの格子で絵具の覆いと名目の形の覆いを求め、後の層の絵具の覆いでは前のすべての層の面より 0.002 以上手前に置く。奥行きの順・起き上がり・地の静けさ・面の傾き・光の拍子・厚みを点にし、幅 48 のビーム探索で開く時に一度選ぶ。面の角度は 0〜2（既定 1、基準 24 度）、レイヤー奥行きは 0〜3（既定 1）で調整する。層をガラスの塊に収め、屈折・反射・吸収と光の道を計算し、場所と大きさのある照明で色のある痕はその色の箔、無彩色の痕は銀の艶を示す。右下の照明 D はマウスと「光の向き」で主照明と一緒に動く。正面の重みが 0 のときは描いた順、それ以外は光の道の距離の順で重ねる。ガラスの色は無色・作品の背景の色・層の色から選ぶ。正面の正投影では 2D と同じ位置・重なり・色となる。

「ゆらす」は正面から各層の光る向きへ行って戻る花びらの道を描いた順に辿る（1 層 6 秒）。ガラス GLB の `layerMapping` は `glass-axes-v1` とし、各層の `hinge` を記録する。

ドラッグの後は慣性で回り、既定の「摩擦なしで回り続ける」を外すと減速する。ゆらす、光の向き、箔の光りを調整でき、マウスでも光を動かす。正面近くで止めると正面へ収まり、キーの [ と ] は面の角度を変える。PNG は画面を保存し、ガラスの GLB は画を貼った層の板と見える支持面を保存する。ガラスの塊は GLB に含めない。2D との行き来では見せ方と面の角度・箔の光り・光の向き・ガラスの色・摩擦なしを含む見え方の状態を覚え、ゆらすは覚えない。

3D 入力は保存 Score と描画条件に加え、任意の指示書 `ddl` と `instruction_lang_resolved` を受ける。adapter は資源上限付き compile で命令とまとまりを対応させ、指示書がない場合は `no_ddl`、保存した時の版が外した文を今の DDL が読む場合は、増えた命令を飛ばし、保存した命令を順に照らして対応させる（文の番号だけは違ってよい）。compile 不成立、命令が足りない、順に合わない場合は `ddl_mismatch` として命令ごとに分ける。

円・楕円の球面分割数は、描画範囲と個数に合わせて調整する。図形を間引かず、三角形数・メモリの上限を維持する。保存Scoreの気配（presence）レイヤーは共有2D painterで透明SVGにし、立体の後ろ・支持面の前に置いた面で保持する。この面はPNG／GLBにも含め、表示上の近似を詳細に明示する。

楽譜の相の筆は平らな紙でだけ描く。削り跡は削らずに描き、塗り残しは立体を作らず、重ね描きは一つの立体にする。`process` を持つ命令ごとに、表示上の近似 `process_approximated:<命令の番号>` を足す（§13.5「相の筆」）。

保存Scoreの回復可能な診断がある場合も、2Dと同じ共有coreの解決結果に残る図形を3D表示する。成立しない関係だけを外した場合は形を保持し、描画単位が省略された場合は独立した残りの形を表示する。診断と元指示番号を画面に明示し、GLBにも記録する。診断の存在だけを作品全体の表示拒否へ変換しない。保存Scoreは変更せず、入力不正・整合性エラー・3D自身の上限超過等の停止は維持する。

有限な同一点からなる長さ0の直線は、管の長さや点状の立体を補わず、非立体として分けてほかの図形を表示する。個数と元instruction／performed／instance IDを保持し、3D操作の通知に個数・元指示番号を出し、GLBにも記録する。これらの線は奥行きの層へ数えない。不正な座標や輪郭の拒否は維持し、保存Scoreと通常2D描画は変更しない。

Web は展示の形状生成に使う 3D ビューア配布物を引き続き同梱する。旧 3D / 2D 切替は一時休止し、キャンバス右下の `#` ボタンの左に「展示」を置く。旧ビューアの専用操作は表示しない。

3Dを選択した時だけビューアを読み込む。現在作品のScoreと保存時の比率・色・seedを読み、円を球、四角を立方体／直方体、線を管などに置き換える。最初は正面・正投影とし、2Dキャンバスの表示寸法・移動量・ズームから画面上の倍率を合わせる。Zの異なる手前の形も2Dと同じ大きさで始まり、以後の回転・透視投影・移動・ズームは独立して操作できる。円・楕円は共有2D描画の孤立した痕から輪郭・色・筆致・透明度を球面へ写し、地や他の図形を混入させない。背景は「なし」（透過）・「支持面」・「青空」・「星空」・「背景の塗色」・「白背景」・「黒背景」を選べる。初回と背景未指定の表示状態では「背景の塗色」を既定とする。「背景の塗色」は保存作品のScoreと色から解決した背景色、「白背景」「黒背景」はそれぞれ固定の白・黒で表示領域全体を埋める。選択は同じ作品の2D往復で保持し、作品自体の背景指定は変更しない。PNG/GLB保存、表示補助、選択を提供し、近似・未知版・未対応・上限超過を明示する。2Dのviewportと3Dカメラは別に保持する。

各図形の面には、共有2D描画のSVGフィルターを含む孤立した痕をテクスチャとして渡す。痕は、塗りの筆筋、作品のほかの色と混ざるにじみ、先に描いた形をよける自由な線の道も2Dと揃える。製図ペンの痕に手の揺れを付けない事と、閉じた弧の対のにじみを内側だけに付ける事も同じである。物の語（`object_templates`）は、2Dと同じ中身の絵を描く。置いた時の箱でなく、その絵の大きさの平らな板とし、両面から見える。中身が箱の外へ出る所も切らない。GLBでは両面の平面になる。絵が大きすぎる時は、その物の絵だけを省いて知らせ、ほかは表示する。正背面は元の色と透明度を使い、側面には前面の縁を内側へ折り返した画を使う。円・楕円の輪郭は引き続き元の筆致へ合わせる。

JSONから解決した描画順と元instruction IDを奥行きの層として使い、後の層ほど正面視点の手前へ置く。同じ指示の複製も個体ごとに奥行きを変え、層内では後の個体ほど奥へ置く。閉じた弧の組とその塗りは一体として動く。全個体へキャンバス短辺の0.8倍の幅を配分し、一つの個体だけなら中心をZ=0とする。直線の端点が別の直線の端点または中心線上に一致する接続点では、関わる個体の奥行きの平均を共有し、接続点の間を補間する。途中の接続点には頂点を入れる。他図形の輪郭に接する端点は、その図形の奥行きに合わせる。両方の線の途中が横切るだけの交差は結ばない。「レイヤー奥行き」0〜3（既定1）で層間・層内・接続点の奥行きが一緒に変わり、0で同じ面へ戻る。「立体の厚み」は管の厚みだけを変え、接続点の奥行きは動かさない。専用Z座標や物理距離の推定ではなく、立体同士が交差する場合がある。設定は同じ作品の2D往復中だけメモリに保持し、保存Scoreを書き換えない。

実験は独立package・iframe・Worker・Rust WASMに分離し、既存coreは既定OFFの形状読取featureだけを提供する。DB・保存・生成API・バックアップへの変更はない。同梱配布物は接続部の `installation.json` で登録し、`VITE_DDL_3D_VIEWER_URL` で同一originの `/experimental/ddl-3d/<build>/index.html` に上書きできる。同設定を `off` にしてWebを再起動／再ビルドすると2Dのみになり、登録・配布物・実験ディレクトリ・接続部を撤去できる。詳細な変換・上限・組込み・撤去は [DDL 3D experiment](experiments/ddl-3d/README.md) を参照。通常の2D描画仕様は以下を維持する。

Canvas selectionはvisible DDLやmacroの意味ではなく、shared coreの`inku.canvas-format-registry.v1`から解決するhost option（描く紙）である。同じDDLを異なるcanvasへ使え、DDL sourceの座標・語・canonical meaningは変わらない。DDL は紙と別に、組んだ比を宣言する（下の「画面比の宣言とはめ込み」）。Registryの形式と正の整数比は次の11組を正とする。

| ID | 比（width / height） |
| --- | ---: |
| `square` | `1 / 1` |
| `golden` | `809 / 500` |
| `a4` | `500 / 707` |
| `b4` | `500 / 707` |
| `pillar` | `1 / 5` |
| `oban` | `2 / 3` |
| `wide` | `47 / 20` |
| `byobu` | `11 / 5` |
| `vertical` | `9 / 16` |
| `sd_monitor` | `4 / 3` |
| `hd_monitor` | `16 / 9` |

選択が無いhost boundaryでは`square`をhost defaultにできるが、DDL compilerが`square`をsemantic factとして挿入する意味ではない。Hostがresolved selectionをScore / render context / historyへ運び、RendererがSVGの`width` / `height` / `viewBox`を決める。補完の送信が現行互換経路でcanvasを受け取る場合も、これはhost-resolved composition contextであってvisible DDL metadataではない。

**画面比の宣言とはめ込み（DDL 26・描画エンジン 93、2026-10-23 作者）。** DDL は、組んだときの比を「画面比W:H。」（英語は `Aspect ratio W:H.`）で宣言する。W・H は 1〜10000 の整数で、横:縦の順。日本語だけは全角の数字と `：` も受ける。最大公約数で割って `Score.canvas.declared_ratio` に入り、`canvas.aspect` は描いた紙のままである。宣言の文は命令を作らず、文の番号を取らず、種の材料（`canonical_ast_bytes`）にも入らない。そのため、宣言を足した DDL の楽譜は、宣言の無い同じ DDL の楽譜と `declared_ratio` のほかは同じである。宣言は最初のものだけを読み、後ろの宣言は読めない文と同じに診断付きで除く。

- **書き手**: 新しい DDL が生まれる時に、アプリが紙の比を最初の文として書き入れる。指示書を書く工程が確定した DDL（その工程が書いた宣言はアプリの宣言に置き換える）と、親の無い新しい direct DDL（作者が書いた宣言は残す）である。利用者の編集と、保存済みの DDL の描き直しでは文をそのまま残す。宣言を足すと字数の上限を超える DDL には足さない。宣言はモデルへの依頼文に出さない（穴埋めと作品の計画の依頼文は今と同じ）。歳時記の画面には、地と同じくキャンバスそのものについての文として、類「じ」の末尾に表示だけの「画面比」を出す（歳時記の語ではなく、parser の候補にならない）。
- **宣言の無い DDL**: 今のまま紙に合わせて描く。保存済みの作品の前提の比は、作品の `render_canvas_aspect*` から補う。それも無い作品には、はめ込みを出さない。
- **はめ込み**: 宣言の比（または補った比）と紙の比が違うとき、描く前に利用者に問う。「はめ込んで描く」は、紙の中に宣言の比で入る最大の枠を中央に置き、構図をその枠の中で組んで描く。背景と地は紙全体を覆い、痕は枠で切らず紙の端まで描く。「この紙に合わせて描く」は今までどおりである。保存作品をそのまま描き直すときは、保存した楽譜を、version を変えずに枠に描く（新しい派生「はめ込み」`canvas_fit`、記述を読み直さないので記述固定を受け継ぐ）。編集した DDL や新しい DDL は、宣言の比で compile して枠に描く（`canvas_fit: "contain"` を host option で渡す）。はめ込みは `Score.canvas.fit = "contain"` として楽譜に残り、描き直しは同じ画になる。宣言の比が紙の比と同じなら、はめ込みは起きない。

現行runtimeの`plugin_storage["canvas-aspect"]`、`canvas_aspect` request alias、保存済み`Score.canvas` / `render_canvas_aspect*`、system / user plugin directory、plugin status / enable toggleはread compatibilityとして残る。これらは新規plugin authoring modelではない。保存済み設定とcatalog発見に必要なstorage／API互換を保ち、これらを旧意味決定実装の実行経路にはしない。現行UIで比を変えたときは描画表示を消してplaceholderへ切り替えるが、表示中作品はlineage contextとして保持し、次の保存作品は`canvas_aspect_change`の子として記録できる。

Position座標は`0.0`から`1.0`の正規化のままで、Xはcanvas幅、Yはcanvas高さの割合である。左上は`(0.0,0.0)`、右下は`(1.0,1.0)`、exact centerは`(0.5,0.5)`とする。Named center、qualitative region、exact numeric coordinateは別authorityで、exact coordinateをsilent move / clamp / snapしない。Boundary anchorの妥当性と、shape extentがcanvasからclipする診断は別に扱う。

Direct typed DDLは、JAの`半径N` / `直径N` / `幅N、高さN` / `一辺N`と`画面の横X、縦Yの位置`、数値の範囲・数値の端・数値の角度と薄れ（§18）、および対応するENの有限構造を受け入れる（歳時記 v4 までのおおきさの有限5段階は受け入れない）。小数は元のspellingとsource spanをprovenanceに残し、意味では符号付きbase-10係数とscaleへ正規化する。Lock検証済みの中間フィルタ v5 viewとhostが明示したcanvas / backgroundを入口とし、color省略時だけ対応するresolved palette contextも要求する。対応する単独図形・反復配置・組・Macro Emitは、§18の共通geometry・省略解決・resource-awareなcompact materializationを経てactual `Score`へ届き、数値位置または`place:center`のcount1だけには限定しない。面省略・`none` / `solid`の意味を保ち、現行の`sweep` / `brushmarks` / `grain` / `stipple` / `hatch` / `crosshatch` / `aquatint`を既存Rendererの`SurfaceSpec`へ配送する。`wash` / `bleed`は保存済みScoreの旧質感であり、現行DDLのにじみは独立した`ink_spread`へ届く。検証済みの`paper` / `washi` / `ink_wash` / `charcoal_ground` / `canvas` / `drawing_paper` / `mezzotint`はhost解決済みaspectを持つ`Canvas::Spec`の既存`CanvasGroundSpec`へ届く。Surface intensityは線・弧・面の道具別normal／dense／faintへ届く。Pointの明示surface、開いた痕の刷毛目などrecoverableな未対応組合せは、旧Stop / OmitAndContinue入力にかかわらず最小fieldまたは実行単位を診断付きで省略し、残るScoreを返す。開いた痕に許される質感の描画効果は§3.1の境界に従う。Groundだけも描画内容であり、Groundを残す場合も元の省略診断を保つ。整合性不良または全省略はstoppedである。この共有Rust経路を通常Server／Web／Androidが使用する。有限小数にならない測定値の 1/3 は意味と展開値に numerator と denominator の文字列を持ち、展開値の kind は exact_fraction、引数キーは exact_fraction:1:3 とする。

痕のisotropic size、円・弧の半径、`radial`の環、`at.region`の広がり、clusterの帯、pathの交差軸のずれは、そのallocationまたはcanvas短辺を基準に画素へ直す。Circleをaspect-correctに保ち、ellipseは記述したaspectを保つ。置き場所・region中心・cluster中心は幅と高さに比例し、pathの進行量（`margin` / `span`）と`arrangement.margin`は各軸の割合を保つ。この決定は§18の単一`inku.geometry-resolution-policy.v1` ownerに従う。

Direct typed DDLのfinite geometryには、JAの`長さN` / `弦長N、矢高N`と対応するEN `length N` / `chord N, sagitta N`も含む。Line / Arc / Pointは6つの閉じた形と同じactual Score lowererへ入り、Pointは既存`半径N` / `直径N`を使う。JA `点`は独立noun headならPointであり、別の明確な形状headを修飾する同一phraseでは既存stipple surfaceのままである。名詞の前の修飾語は、寸法（寸法の語と数）の前にも後ろにも置ける。`赤い太いガッシュの長さ0.6の線`は`長さ0.6の赤い太いガッシュの線`と同じ意味で、`赤い半径0.1の円`・`赤い幅0.3、高さ0.2の四角`は`半径0.1の赤い円`・`幅0.3、高さ0.2の赤い四角`と同じScoreになる（DDL 20）。

### 数値の解像度（マスターグリッド）

Renderer の共有`format_number`境界は数値を小数第6位で丸め、`-0.0`を`0`に正規化し、末尾の0と不要な小数点を取り除く。したがって書式は固定小数ではなく、出力値は最大6桁の小数部を持ち、整数としても書かれうる。現行仕様は数値の丸めを定めるが、固定幅の文字列表現や`-?\d+\.\d{6}`の一致を保証しない。

**小数第6位で丸める精度は維持し、書き出す量を減らすために下げない。** 座標や質感フィルタの数値精度を下げることは、末尾の0を除いて同じ値を短く表記することとは異なり、描画結果を変えうる。過去の精度比較の測定値は [CHANGELOG.ja.md](CHANGELOG.ja.md) に記録する。

---

## 20. モード

Shared typed compilerで揺らぎが不成立なら、旧Stop / Continue入力にかかわらず元instruction／malformed Emit／未宣言caller invocationを既存単位で診断付きに省略し、残るScoreを返す。元owner、理由、実処置を保ち、揺らぎを新しいfield-level回復単位へ広げない。Integrity不良または描画対象ゼロは停止である。通常Server／Webはこのcompilerと保存経路を使用する。

### 単一描画

記述者は指示を 1 つ書き、パイプライン全体を走らせる。得られたDDLは箱で確認し、編集可能な条件では箱またはDDL編集ダイアログで直接編集できる。DDLからの再演は記述生成を飛ばし、可視DDLの編集内容を共有compiler／lowererへ戻してrendererを呼ぶ。

正規化DDLは単一描画の入力の下に常時表示の箱として現れる。単一表示でDDLと系譜対象があり、生成・デモ・グリッド処理中でなければ直接編集できる。それ以外は読み取り専用とする。箱とダイアログは色付け・候補・数値範囲の畳み・コピーなどを共通の編集欄で扱い、行番号はダイアログだけに出す。

- `歳時記`トグルはサイドドロワーを開く。箱が表示され、編集可能なら、語のチップはカーソル位置（未指定なら末尾）へ挿入してプレビューを出す。読み取り専用・バッチ・編集ダイアログ表示中はプレビューだけを出す。v1.98当時の閲覧専用という案内は現行の挿入範囲ではない
- `DDL 編集`ボタンは、行番号・歳時記語彙パネル・短いDDL構文ガイドを持つ大きなダイアログを開く。インライン歳時記からも語を挿入でき、読み込まれたプラグインの語彙も並べる
- 旧`自動補修`設定は廃止する。意味の検証と回復は共有compilerが担い、上限超過の配置や成立しない関係は、それぞれ既定の単位で診断とともに扱う。旧APIの`auto_repair` fieldは受け取るが動作を切り替えない。

同じ `DDL から描画` の操作は解釈ボックスの下にもあり、ダイアログを開かずに素早く再演できる。候補の metadata は、当てはまるところで render、composition、variation、interpretation の seed を示す。DDL編集ダイアログの`描画`は、編集したDDLをauthoring authorityとして保存し、共有compiler／lowererとrendererを走らせ、自然言語の記述を解釈し直さない。

描画タブは明示の再生成操作として**別の構図**を出す（**別の演奏**は2026-10-14に削除した、§8.4）。**別の構図**は保存済み正規化 DDL を保って `composition_seed` を進め、明示angleがあれば共有lowererで具体角度を、明示cornerがあれば隅を選び直す。構図族、技法、色、タッチ、relation、要素数は変えない。同じlock検証済みmeaningとattested `composition_seed`なら同じeffective meaningと角度・隅を再現する。保存済みScore / expanded artifactを優先し、原文を保存し、silent backfillを行わず、恒久的なold/new runtime switchを作らない。semantic schema / identityは変更bytesを旧identityと偽らない。通常Server／Web／Androidは§12.11のtyped v5からresource-awareなcompact Score演奏coreまで同じ共有経路を使用する。保存済みScoreとhistoryの読取・再演には必要な形式互換を保持する。

通常UIは共有pipelineの実行状態から可視DDL、補完候補、保存済み結果を表示する。互換用の`POST /api/paint/stream`は、同じ共有pipelineの進捗と最終結果をNDJSONで返す（§12.10）。補完patchの承認待ちはstream開始前にHTTP 409で返す。`POST /api/paint`も同じ共有経路の互換入口として維持する。

DDL の再演は所要時間・トークン情報・停止ボタン・進捗マスコットを見せる。再演の停止は実行中の要求を中断する。単一描画と DDL 再演のあいだ、単一タブは実行中の効果を出し、バッチ／デモの開始操作は抑止される。

単一描画・DDL 再演・バッチ・デモの進捗表示には、**設定で選んだマスコットが 1 体**出る。選べるのは `Incu` と `Yuragi` の 2 体で、既定は `Incu`。名前は固有名詞なので翻訳しない。`Incu` は 5×5 の画素で組んだ立方体で、15 秒に 1 回ゆっくり回る。`Yuragi` は蟹で、左の鋏を 11 秒ごと、右の鋏を 8 秒ごとに持ち上げて挨拶する。切り替えは設定ダイアログで行う。**画面ごとに違うマスコットが出ることはない。**

### バッチ描画

Web の「バッチ」→「記述」で、直接書くと作品数と文字数が表示される。上限は改行や空白を含めて 20,000 文字。長い記述は「テキストファイルを読み込む」で `.txt` を 1 つ選ぶ。UTF-8（BOM あり・なし）と Shift_JIS に対応し、空行と番号やコメントだけの行を飛ばして 1 行を 1 作品として描く。ファイルの上限は 10,000 作品、全体 2,000,000 文字、1 行 20,000 文字。100 作品を超える時はモデル名と作品数を確認する。停止したファイルのバッチは、元のファイルを選び直さず再開できる。「ファイルを外す」と手入力の下書きへ戻る。

Web の記述バッチと画像フォルダのバッチは、描画中の作品の状態の上に、進行数、バッチ開始からの経過時間、完了した作品の平均時間を札で示す。平均は最初の作品が成功するまで出さず、失敗・中断した作品は含めない。時間は `分:秒` または `時:分:秒` で、再開時は新たに数え始める。各作品の状態に出す経過時間はその作品の開始から数え、接続切れによる送り直しでは始点を変えない。

バッチを開始・再開すると、前の単一描画の実行状態を画面から解除する。各行の失敗はバッチの行番号・本文・理由を持つ失敗レポートに表示し、単一描画の判断待ち通知へ流用しない。成功したバッチの描画中に、前の作品の失敗理由や試行回数を表示し続けない。

バッチパネルは入力、次に描く条件、進捗、再開をまとめて複数行の指示を扱う。実行中は現在の行をハイライトし、現在の DDL 解釈を読み取り専用で表示する。バッチ実行は次のバッチ実行まで失敗レポートを保ち、バッチ指示の履歴をユーザーごとに保存する。**履歴は 50 件まで保つ（v2.13.21・それ以前は 20 件）。上限を持つのはサーバーであり、読み出しと書き込みの両方で切る。**一覧はウインドウの高さの半分を天井とし、入りきらないときはスクロールする。

Webではバッチが停止中で前回の描画エラーが残っているとき、失敗レポートに「エラー作品を再描画」を表示する。対象は描画エラーの行だけであり、保存済みの成功行、停止で中断した行、未実行の行は含めない。元の全文・行番号・run ID・開始時の描画条件を保持して再試行し、成功した行はエラー一覧から除く。再び失敗した行と、再試行を停止して未解決のままのエラーは残り、再度試せる。新しい失敗レポートに残すのは run ID、行番号、短い抜粋、描画条件で、全文は再描画時にサーバーのバッチ詳細から読む。旧レポートの省略された表示本文だけを使って描き直さず、元の全文を確認できない場合は理由を表示する。

**途中で終わったバッチは、止まったところから続けられる。** 同一セッションでは、開始時の元の記述、安定したrun ID、描画モデル・色カタログ・写生・筆致制限を外す・キャンバスの条件、未完の行を保持する。停止が最初の成功前でも、再開後に再び停止しても、再開は**まだ保存されていない行だけ**を**元の行番号のまま**その開始時の条件で描く。設定を途中で編集しても、影響するのは次に新しく始めるバッチだけである。サーバーへの作品保存が成功した行は、直後の履歴更新が失敗しても完了として扱い、描き直さない。

ページ再読み込み後は、登録済みバッチについてサーバーに保持した元の行・描画条件・実行状態と、run ID・行番号で照合した保存済み作品から未完の行を復元する。中断または生存期限切れの実行は、保存成功がまだ0件でも再開候補になり、最後まで走って失敗行が残った実行は失敗行の描き直しとして案内する。実行中のバッチは再開候補にしない。登録のない古い実行は保存済み履歴から候補を探し、行番号と記述を照合する。古い記録に無い条件は作らない —— 欠落は「off」ではなく「記録より古い」を意味する。再開では、記録の無い筆致制限（暴れる）・構図は、今のバッチの選択のまま残す（既定へも off へも戻さない）。

**サーバーの再起動で途切れた行は、失敗にしない**（2026-10-21）。行の送りがつながらないとき、前段の中継がサーバーの代わりに502・503・504を返したとき（本文にサーバーの`detail`が無い）、描画の流れが`done`の前に終わったときは、つながりが途切れたものとして扱う。バッチは`/api/info`が答えるまで待ち（最初の30秒は2秒ごと、その後は5秒ごと、5分まで）、その間は、サーバーに再びつながるのを待っていると示す。サーバーが戻ったら、その行の作品がもう保存されていないかを履歴の新しい方から見て（run IDと行番号）、保存されていれば成功として数え、無ければその行を送り直す。この送り直しは再試行の巡に数えない。サーバーが答えているのに同じ行の途切れが3回続いたら、その行は失敗にする。5分待っても戻らなければバッチを中断にし、再開でその行から描けるようにする（失敗にはしない）。サーバーが`detail`付きで返す失敗（混み合いの503など）と、流れの`error`は、今までどおり失敗として数える。

各行を読ませてサーバーに色カタログを選ばせる選択は、**バッチ専用ではなく色カタログの選択そのもの**である（下記）。**v2.9.39 までバッチはこれを自前のチェックボックスで持ち、v2.9.22 まではブラウザ側でカタログを乱択していた。**

色カタログのダイアログは、選んである物をもう一度押すか「決定」で決まり、×・外側・Escape は取り消しで、開く前の選択へ戻す。モデル選択のダイアログも、選んであるモデルをもう一度押すと決まる（2026-12-24）。色カタログのダイアログは、13 のカタログの**上に「記述から自動選択」を 1 つ置く**。これは色を持たない選択で、選ぶと描画のたびに共有 core が記述の光と色を読み、名を伏せた候補の実際の色からカタログを選ぶ（読みが空で種があれば種で選ぶ）（`catalog_mode` を `auto` にし、`catalog_id` には **モデルに届かないときや存在しないカタログを名指ししたときにサーバーが保つフォールバック**として既定カタログを運ぶ）。履歴レコードは実際に使われたカタログを保存するので、**推敲と描き直しは自動選択を引き継がず、その作品のカタログで描く**。**履歴レコードは、解決後のカタログに加えて「どう指定したか」（`catalog_mode`）も保存する（v2.13.21）** —— 解決後の id だけでは、そのときに自動選択を頼んだのかカタログを名指ししたのかが読めないためである。**これを読むのはバッチの再開だけで、自動選択を頼んだ実行は自動選択のまま続く。**推敲と描き直しの振る舞いは変えない。**この記録より古い作品は値を持たず、値が無いことは「自動選択ではなかった」ではなく「記録されていない」を意味する。**

**カタログの選択はユーザーごとにサーバーへ保存する**（`model_settings.color_catalog_id`）。描画にはセッションが要るので、ブラウザ単位の値は「別のユーザーの選択」にしかならない。保存できるのは現存するカタログか `auto` だけで、引退した id は既定へ落ちる。

Server は記述から描いた作品の描き方・写生・構図の要求を履歴に保存し、作品の API に core の `draw_options` を付ける。筆致・色・キャンバス・モデルも保存時の記録から読み、記録のない項目は推測せず null にする。画像からの作品は描き方・写生・構図を null とし、モデルは Vision として返す。色カタログ（`catalog`）は `id` と要求の `mode` を持つ。要求が `auto` で、保存文脈の `config.compiler.host.catalog_mode` が `auto_fallback_default`（自動選択に失敗し既定にした）の作品だけ、`catalog` に `"fallback": true` を足す（I-730、2026-12-07）。core の `options_of_work` が省略できる入力 `resolved_catalog_mode` で受け、Server は一覧の共有の結果をそのまま使い、該当の行だけ呼び直す。解決した mode そのものは応答に出さない。描き直し・作品を開いた時の入力タブは `id` と `mode` だけを写すので、印は引き継がない（replay の子は親の保存文脈を受け継ぐので印も出る）。型で描いた作品は構図・法則・配色を必ず通るので、構図を on と記録する。工程の語（`kotei`、P9、2026-12-06。設定 > 描き方の既定 > 工程の語、既定はオフ）は、言葉で描くの書き手に工程の 3 語（削り跡・塗り残し・重ね描き）を使わせる。記述から描いた作品は全て、効いた値を `kotei_requested` に記録する。描き方が言葉で描くで切り替えがオンの時だけ `1`、ほかは `0`（型で描いた作品は常に `0`）。画像と DDL の直書きは記録せず、この欄より前の作品は null のまま（Server の登録 v12 は null 可の列を足すだけで、行を書き換えず後から埋めもしない）。親の無い新しい作品はタブの既定を送り、親のある要求は省き、Server が親の記録を引き継ぐ（記録の無い親ならオフ）。作品を開いても次の作品の工程の語は変わらない。core は筆致制限と同じく、タブの既定から取る。入力欄には出さず、記述の作品の記録に出す。`model_settings.draw_defaults` は4つの入力タブごとの既定で、通常利用者も更新できる。保存は利用者がこの欄を送ったときだけで、ほかの設定の保存では書かない。一部のタブ・項目だけを送ると、残りは今の値を保つ。保存していない利用者の既定は、配布物の既定値 `core/crates/inku-pipeline/data/release-defaults.json`（リリースのたびに作者が確かめる。`scripts/release-defaults.py`）に、利用者が自分で保存した旧い描画モデル・Vision モデル・色カタログを重ねたものである。タブの既定のモデルは、組み込みの接続先に加えて Server の接続先の設定にある接続先（管理者が足したものを含む）のモデルも保つ。core の正規化（`normalize_user`・`update_user`・`normalize_draw_defaults`・`default_draw_defaults`）は任意の欄 `providers`（`{id: {"models": [{"id"}]}}`）で host の接続先を受け取り、Server は接続先の id とモデルの id だけを渡す（2026-11-05。それまでは組み込みに無い接続先のモデルが旧い設定のモデルに置き換わった）。旧 `canvas-aspect`（利用者ごとのキャンバス）と、ブラウザの旧い筆致制限の既定 `inku-wild-default` は引き継がず、前者は次に設定を保存したとき、後者はページを開いたときに消す。作品を開いたときに入力タブへ写す値は、`POST /api/auth/me/draw-options/for-tab` が core の決まりで返す。

Web の「描画デフォルト」は変更のたびに自動で保存し、保存結果やモデルの確認に失敗した旨を、操作した入力タブの欄のすぐ下に表示する。保存していない項目の既定は、描画の設定（描画・Vision のモデル、色カタログ、描画デフォルト）を保存したことがあるかで決まる。保存したことのない利用者には配布物の既定値（`release-defaults.json`）を使い、文字の大きさや詞書など、ほかの設定を保存しても変わらない。保存したことのある利用者には、前の既定（`legacy-draw-defaults.json`）を使う（2026-12-29）。

Web は記述・画像・記述バッチ・画像フォルダそれぞれに現在の選択を持ち、作品の帯には保存された条件だけを表示する。未記録は N/A とする。作品を開くと、写生・構図は記録値を使い、未記録ならオフ、それ以外の項目は未記録ならそのタブの既定に補う。筆致制限は記録から入れず、常にタブの既定を使い、既定に値がなければオフとする。記録された筆致制限は作品の情報（条件の帯）にだけ示す。新規作成はそのタブの既定に戻し、入力と出力を消す。記述のバッチは新規作成で再開の表示も消し、再開の表示があるときは先に確かめる。画像フォルダは新規作成でも描いた記録を残し、同じフォルダを選び直すと続きから描く。画像のタブと画像フォルダは写生を通さず、筆致制限を外さない。帯は表示中の作品（保存前は表示中の結果）の条件を出し、画像の作品には描き方・写生・構図の行を出さない。色カタログの自動選択に失敗し既定にした作品（`catalog.fallback`）は、帯の色カタログを記述・画像とも「inku Default (自動に失敗し、既定)」（英語 `(auto failed, default)`）とし、生成情報の色カタログの行は作者が選んだ見本の形で「inku Default — 記述からの自動選択に失敗し、既定にした」（画像の作品は「inku Default — 画像からの自動選択に失敗し、既定にした」。英語 `inku Default — automatic selection from the description failed, so the default was used`・`… from the image …`）とする（2026-12-07 作者決定、I-730）。「(自動に失敗し、既定)」は帯にだけ出し、生成情報の行には入れない。名の後の id の括弧なども付けない。今ある「選び方：選びに失敗し既定のカタログ」の行はそのまま残し、色カタログの行の後に並べる。Android・macOS・iPad の帯と生成情報も同じ文言を出す。描いている間は、キャンバスに残る前の作品（同じ結果が表示されている間）の条件・作成・系譜を出し続け、新しい結果が出ると一度に替える。保存した結果の作品をまだ履歴から読めていない間、タブは「系譜」と表示する。推敲・系譜・指示書の編集は、作品の記録の筆致制限で描く（記録が無ければオフ）。写生の結果は読み取り専用である。

ダイアログの外を押すと保存／確定の操作とまったく同じく現在の選択が確定する。取り消しボタンは従来どおり、開いた時点の選択のスナップショットへ戻す。

### デモ描画

Web のデモの記述生成モデルには、ChatGPT でサインインして本人が公開した `llm` 用のモデルを選べる。

デモモードは種となる語句から指示を繰り返し生成し、描画する。間隔は指示生成の開始から次の開始までとし、生成・描画・保存の経過時間を設定間隔から引いた残りだけ待つ。経過時間が間隔以上なら待たず、停止期限に達したら次を始めない。デモの設定はユーザーごとに保存する。**デモの結果は既定では保存しない** — 記述者は現在の描画を明示的に履歴へ保存できる。デモは入力タブではなく設定モーダルの`制作`に置く。実行中の状態と停止は設定の外にも残り、そこから設定を開き直せる。開始しても記述とバッチの入力本文を置き換えない。

デモも同じ選択で描く。作品条件ヘッダは、現在のカタログ選択だけでなく**描画結果が報告したカタログ**を反映する。**v2.9.39 までデモはユーザーごとのデモ設定に自前の `catalog_mode` を持ち、v2.9.22 までは乱択だった。**

`/api/paint` は `catalog_mode` を `fixed`・`auto`・`random` のいずれかで受け取る。`fixed` は `catalog_id` をそのまま使い、`auto` は記述を読み、`random` は `catalog_id` 以外のカタログを引く。**`random` は推敲に属する** — その「別のカタログ」は 1 つの記述を違う色で見るために在り、記述を読ませれば毎回同じカタログに落ち着いてしまう。`catalog_mode` を省いた要求は `fixed` として振る舞う。このフィールドは v2.9.22 で真偽値の `random_color_catalog` を置き換えた。

デモの実行中は、文脈を混乱させうるところで履歴の操作を制限する。

---

## 21. 履歴とデータの完全性

履歴はサーバーの DB に保存する。**DB のレコードが正本である**もの:

- 元の入力
- 保存・表示・編集・再描画に使う一つのDDL（`ddl`）と、必要な場合だけ記録する旧本文の由来（`ddl_source_origin`）
- JSON Score
- サーバーが描画した SVG
- モデルのメタデータ
- 色カタログ
- 時間とトークンのメタデータ
- スター状態
- ごみ箱状態

旧二本文形式は手動移行と旧JSON入力の境界で統合する。空白以外の本文がある`ddl`を優先し、本文がない場合だけ旧`expanded_ddl`の全文をそのまま移す。どちらにも本文がなければ元の`ddl`のNULL・空文字・空白を保持する。本文なしの判定は[共通保存契約](persistence/README.ja.md)の固定Unicode空白集合で行い、採用した文字列のtrim・改行変換・Unicode正規化はしない。旧expanded本文を移した行だけ`ddl_source_origin=legacy_expanded`を記録し、NULLから生成工程や作者を推測しない。

`expanded_ddl`は旧エンジンの補完出力であり、現行エンジンとの100%互換を保証しない。移行はcompile・補完・再描画をせず、保存済みScore・SVG・版識別・権限・系譜・pipeline linkを保持する。通常の再描画は統合した`ddl`を共有pipelineへ渡し、現在の文書とauthorityを持つ新しい作品を保存する。旧作品の本文・保存描画をその操作で上書きしない。本文がない作品も保存Score/SVGで表示・再演できる。

Serverの新規DBはschema registry v14 `history_model_indexes`で作る（v7 `draw_options_history` に続き、v8 `work_title_history` で作品名列、v9 `history_search_text` で検索用正規化列を追加し、v10 で旧 FTS テーブルを削除し、v11 `saved_context_bodies` で保存文脈の本体の表、v12 `kotei_history` で工程の語の列、v13 `render_platform_history` で描いた端末の列を足し、v14 でライブラリのモデルの絞り込みが読む 2 つの索引 `ix_history_stage1_model_value`・`ix_history_stage2_model_value` を足した。索引は欄そのものでなく「前後の空白を除いた値、無ければ空文字」の式 `coalesce(trim(<欄>, ' \t\r\n'), '')` と `trashed` に張り、絞り込みと集計は同じ式で問う。SQLite は同じ式の時だけ式の索引を使う。v14 は行も列も変えない）。既存の v4〜v13 DB は通常起動で確認済み snapshot（`migration-backups/<stem>-pre-v<n>-<ns>.db`）を作り、単一 transaction で現行 v14 まで順に移行する（v5 以前からは `lineage_only` の作品・節を `normal`・`active` へ変換し、既存行の新規列は NULL または仕様どおりの初期値を保つ）。起動は v14 の DB にこの 2 つの索引があることを確かめ、無ければ起動しない（ほかの一覧用の索引は起動で作りも確かめもしない）。旧二本文DBの通常起動は引き続き手動移行必須として拒否し、移行後は旧列の不存在と由来列・画像記録列・検索列・registry の整合を確認する。旧版への切り戻しには移行前DBと旧コードを組で復元する。旧backupの復元も原本を保持した明示的なコピーで行う。[移行入口と保護条件](persistence/README.ja.md#serverの手動移行)を参照。

Serverの作品には通常履歴と系譜だけの区別を設けない。既存の`lineage_only`作品と節は、起動時に検証済みスナップショットを取ってからそれぞれ`normal`と`active`へ変え、作品と辺を保持する。削除済みの`tombstone`は残す。旧APIの履歴表示指定はモデルごとの余分な欄の扱いに従う。

**Web UI はクライアントが生成した SVG を、信頼できる履歴の中身としては送り返さない。** `/api/paint` がサーバー側で履歴を生成して直接保存する。互換のための履歴エンドポイントは、クライアントが送った SVG を信じるのではなく **JSON Score から描画し直す**。

SVG のダウンロードでは、Web UI は Display・Editable・Compat・Live の 4 つを出す。Display は保存済みの SVG を落とす。Editable・Compat・Live はサーバーの描画エンドポイントを呼ぶので、**DB に SVG の塊を重複させることなく**、過去の履歴も現在の書き出し構造の恩恵を受けられる。

CLI の `paint` と `batch` も、保存する SVG ファイルのために `--svg-profile display|editable|compat|live` を受け取る。

**サーバー側の作品ファイル保存は、管理者が管理するサーバー全体の設定である。** 設定ダイアログは管理者だけに見える「その他（サーバー）」タブを持ち、次を扱う。

- 描画ファイルの自動保存の有効化・無効化
- 出力フォルダをサーバーの絶対パスとして設定
- 自動 PNG のサイズを 1080px か 2160px から選択

サーバーはこれらを `app_settings.output_save_settings` に `enabled`・`output_dir`・`png_size` として保存する。`INKU_OUTPUT_DIR` と `INKU_OUTPUT_PNG_SIZE` が初期値を与え、未設定なら既定は `~/.local/share/inku/outputs` と 2160px。API の `PUT /api/settings/output-save` は管理者専用で、絶対パスだけを受け取り、PNG サイズを 1080 か 2160 に制限する。作品ファイルを DB から作り直す `POST /api/history/rebuild-output-files` は、自動保存が無効なら 409 で断り、1 回に 50 件までを受ける。ファイルの書き込みと PNG 化は保存の executor に積み、要求には受付だけを返す。`count` は受け付けた作品の数であり、完了した数ではない。キューが満杯なら `Retry-After` ヘッダー付きの 503 を返す。

**自動保存を切っても DB の履歴保存は切れない。** 履歴 DB は正本のままで、SVG・JSON・入力テキスト・正規化 DDL・PNG といった派生ファイルだけが飛ばされる。有効なとき、作品ファイルはユーザーと日付でまとめて `<output_dir>/<user_id>/YYYY-MM-DD/YYYYMMDD_HHMMSS_<history-id>...` の下に置かれる。

「その他（サーバー）」タブは保存ワーカーとキューの設定・保存の統計・PNG のサイズを示す。保存ワーカーは並行するファイル保存ジョブ、キューは保留中の保存ジョブの上限である。**キューが満杯なら、サーバーは DB の履歴を守り、作品ファイルの保存だけを飛ばす。**

取り合わせの候補の上限（`app_settings.juxtaposition_settings`、2026-10-19 作者）は、2026-11-13 に取り合わせと一緒に削除した。DB に残った行は読まない。

**サーバーログの保持も管理者が管理するサーバー全体の設定である。** 設定ダイアログは管理者専用の「ログ保持」タブを持ち、アプリケーションログの保持の有効化・無効化、保持日数、日次／週次／月次のローテーション間隔、ローテーション済みログの圧縮を扱う。既定の方針は有効・日次ローテーション・90 日保持・圧縮あり。

サーバーはこの方針を `app_settings.log_retention_settings` に `enabled`・`retention_days`・`rotate`・`compress` として保存する。`INKU_LOG_RETENTION_DAYS` と `INKU_LOG_ROTATE` が初期値を与える。`PUT /api/settings/log-retention` は管理者専用で、保存された方針を更新する。

**この方針を実行するのはアプリケーション自身である。** サーバーはログファイルを `INKU_LOG_DIR`（既定は `~/.local/share/inku/logs`、コンテナ配布版のイメージは `/data/logs`）へ書き、保存日数ぶんの世代を保ち、圧縮が有効なら回転済みを gzip にし、古い世代を自分で削除する。`GET /api/settings/status` は現在の方針を、**書き出し先といまあるファイルの一覧**とともに返す。**ホスト OS へ当てる生成ファイルは無い。** これは DB バックアップの方針と同じ形であり、**プラットフォームが実行する方針は systemd も logrotate も持たないコンテナ配布版で同じにならない**ため、こちらへ揃えた。

**同じ行は標準出力にも出続ける**ので、運用者は `journalctl -fu <service>` とコンテナの `docker logs` をこれまでどおり使える。コンテナ配布版では、daemon が標準出力から集めるぶんの上限を `compose.yaml` の `logging` が持つ。`inku-api` と `inku-server` は 60 文字の `=` で囲んだ起動バナーも出す。バナーはサービスの役割・アプリケーション版数・Build 番号・ビルド日・モード・待ち受けのホストとポート・実行環境／プラットフォーム・ログの出力先を含む。API のバナーは有効な render engine の ID と版数を含む。API と Web UI は役割に合った異なる絵文字の組を使う。

---

## 22. セキュリティと運用

Web アプリは認証・権限グループ・作品の可視範囲と共有・セッション・ユーザーごとの設定・プロフィール編集・ユーザー管理を含む。**パスワードは salt 付き PBKDF2-SHA256 のハッシュで保存する。**

WebとAPIでのパスワード変更は対象アカウントの現在のパスワードを要求する。管理者が他の利用者を再設定するときだけ不要とする。サーバーの `inku-admin reset-password` はログインできない場合の復旧手段として残す。

**権限グループ（v2.12.0）。** 何ができるかは、利用者が属する権限グループが決める。グループは **`admins`・`leaders`・`users` の 3 つに固定**し、利用者が増やせるようにはしない —— 増やしたくなる需要は作品単位の共有であり、それは可視範囲の側が担う。**1 人は複数の権限グループに属せる**（多対多）。**判定の入口は述語 1 本に集める** —— 分岐を散らすと、可視範囲を書くときに漏れが出る。**利用者行の `role` 列は残すが、どの判定も読まない。**残す理由はバックアップからの復元で、列を落とすと本版より後に取った DB が本版より前の版で開かなくなる。**列は所属から機械が導出した写しとして書き続け、人は書かない**（手で写した値を検査で凍らせると、正本が動いた翌日から緑のままずれを守る）。**起動時の移行は 1 対 1 かつ冪等**とし、旧 `admin` を `admins`、`group_lead` を `leaders`、`user` を `users` へ写す。**「管理者は同時にリーダーでもある」と読み替えない** —— 読み替えると、移行が広げた所属と人が意図して広げた所属を、あとから区別できなくなる。**組織グループは別の実体で、1 人 1 つのまま**、権限グループとは独立に判定する。

**可視範囲と作品ごとの共有（v2.12.2）。** 何ができるか（権限グループ）と何が見えるかは別の軸である。**既定の見える範囲は所属が決める** —— `admins` は全部、`leaders` は自分の組織、`users` は自分の作品。そこへ**作品ごとの ACL が足す**。ACL の 1 行は**（作品・宛先の種類・宛先）の 3 つ組**で、権限は `read` と `write` の 2 つ。3 つ組にするのは、**同じ相手に対して作品ごとに違う権限を与えられるようにするため**である。**ACL は id だけを保存し、名前を 1 つも持たない** —— 利用者名も組織名も、変えれば共有はそのまま追従する。**判定はすべて可視述語 1 本を通す。生の SQL で書かれた経路も同じ述語を通す** —— 全文検索の経路が漏れると、**現れ方は「見えすぎる」ではなく「検索したときだけ見えない」**になるので、見えるようになる向きの検査では捕まらない。**書き込みの拒否は 403 ではなく 404 と「0 件」で表明する** —— 403 は「その作品は在る」と教えてしまう。**設定に ACL は無い**（個人設定は本人のみ、グローバル設定は `admins` のみ）。

**作品が自分で言うグループ宛の共有（v2.13.36）。** 可視範囲の 3 つ目の入口である。**束で示したい相手が居るとき、ACL は 1 行ずつ書くしかない** —— v2.13.36 時点の実運用でも個別 ACL よりグループ単位の共有需要が主だった。**形は Linux のファイルシステムに寄せる** —— 所有者は `user_id`、グループは `share_group_id`、読み取りビットは `for_share`。**world に当たるものは作らない**（作者裁定・2026-08-17。「誰でも読める」は組織の外へ出す判断なので、旗のついでに入れてよいものではない）。**見えるのはビットが立ち、かつグループが一致するときだけ**である —— ビットだけは宛先の無い許可、グループだけは誰も開いていない宛先で、**どちらも単独では権限を意味しない。****宛先を省いて立てると所有者の組織グループが入る**（新しいファイルが作った人のグループを取るのと同じ）。**他組織を名指せるのは `admins` だけ**で、非 admin には 403 を返す。**ただしその 403 は名指したときにだけ掛かる** —— `chmod g+r` はグループの変更権を要求しないので、一度開いた作品を開き直すのに管理者権限を要求すると、**宛先を選んだ本人がそれを繰り返せなくなる**。**ビットを下ろしても宛先は残す** —— `chmod g-r` はグループを忘れない。消すと、次にビットが上がったときに黙って別の相手へ向き直る。**旗が広げるのは読み取りだけで、`_writable_by` は動かさない。****系譜の節点と辺は付いてくるが、奥書は付いてこない** —— 旗の節を ACL と同じ枝（作品 id を渡す呼び出し）へ置いたためで、`list_okugaki` は作品 id を渡していない唯一の呼び出しである。**判定は ACL と同じく可視述語 1 本を通し、生の SQL の経路も同じ節を持つ。**

**系譜は持ち主をまたぐ（v2.12.2）。** 読める他人の作品を親にでき、根の id を継ぐので、**1 つの群が 2 人にまたがり、見える節点の数は見る人によって違う**。**読めない節点は本文を伏せて出し**、`deleted`（削除済み）と `not_permitted`（非公開）を**別の語で区別する** —— どちらも空の点線カードとして描かれるので、**札が無いと「もう無い」と「持ち主に頼めばよい」を見分けられない**。**辺の可視は子に従う。その帰結として、親の所有者も派生を見られない** —— 例外を作れば、親に従わせる案が退けられた理由がそのまま親の側で復活する。**共有された作品の奥書は、他人が書いたものも読める** —— 奥書を「作品への注釈」と読むためである。

**単独利用モード（v2.11.19）。** 個人が自分の機械で使うとき、共有サーバーのための入口の手続きは過剰である。`INKU_SINGLE_USER` を立てたサーバーは、利用者を 1 人に定めて自動的にログイン済みとして扱う。**マルチユーザーの機構は取り除かない。既定の所在を分けるだけである** —— コードの既定は off とし、すでに動いている配備が版を上げただけで無防備にならないようにする。ソースから build する root の`compose.yaml`の既定は on とし（リリースのイメージの`deploy/compose.yaml`の既定は off で、ログインを使う。ローカルログインの回復時だけ`.env`で`INKU_SINGLE_USER=1`にできる）、起動してブラウザを開けばそのまま書ける状態にする。単独の利用者は初回に最も古い管理者として解決し、その結果を利用者の id で書き留める。**名前ではなく id で指すのは、改名しても指す先が変わらないためであり、利用者行ではなく設定へ書き留めるのは、単独の利用者が構造的に 1 人しか居ないようにするためである。**書き留めた値は DB の中にあるので、バックアップとともに退避され、ともに戻る。管理者が 1 人も居ない DB では単独利用モードは働かず、要求は拒まれたままとする。**単独利用モードでも、パスワードの変更とユーザー管理は隠さない** —— その既定では利用者のパスワードが誰も知らない値になるため、そこが単独の運用から通常の運用へ戻る唯一の道である。サーバーは単独利用モードであるかどうかを、版とビルド番号を返すのと同じ公開の応答で伝える。

単独利用モードでは、Webのグループ共有ボタン、共有ダイアログ、共有に関する絞り込みと状態の印を表示しない。履歴ストリップとライブラリの`共有`の絞り込みも表示しない。グループ・権限の管理は引き続き利用できる。

単独利用モードのブラウザ要求は、session Cookieの有無や有効性にかかわらず、記録された固定の利用者へ届く。同じhostの別portから来たCookieで入口を塞いだり、Cookieが指す別の利用者へ切り替えたりしない。明示したBearerはこのモードより先にsessionを照合し、無効なら401を返す。固定の利用者を解決できない要求も401とする。通常の複数利用者モードはCookie／Bearerのsession認証を保つ。Cookieの削除や他portのログアウトは行わず、cross-site変更要求の拒否も維持する。

App rail のユーザーメニューは、ログイン中の利用者のプロフィールダイアログを開く。ダイアログは `PATCH /api/auth/me/profile` を通じてメールアドレスとパスワードを更新できる。**パスワードの変更は現在のパスワードを要求し**、このエンドポイントはユーザー管理 API とは別である。**パスワードを設定し直すと、そのアカウントのほかの session は終わる（2026-09-26）。** ユーザー管理 API と `inku-admin reset-password` はすべての session を、プロフィールからの変更は変更に使った session を残してほかを終わらせる —— 再設定は古いパスワードを知った誰かを締め出すための操作であり、その誰かが古いパスワードで作った session が残れば締め出せない。

設定の可視性は権限グループに応じる。**DB 設定は `admins` グループに属する利用者にだけ見える。ユーザー管理は `admins` と `leaders` に見え、`leaders` には自分の組織グループの通常ユーザーだけが現れる**（作者裁定・2026-09-26。API と CLI は以前から `leaders` にこの範囲を許していた）。`leaders` の画面には権限グループと組織グループの選択、組織グループの管理を出さない —— サーバーはどれも `admins` にしか許さない。プラグインタブはログイン中の全利用者に見えるが、**プラグイン設定の変更とプラグインストレージの更新 API は `admins` に制限する。**

**サーバーから管理者と入口を失わせない（2026-09-26）。** 最後の `admins` を外す変更と、その利用者の削除は 409 で断る —— 起きてしまうと、`admins` を与える設定そのものが `admins` 専用で、`inku-admin` はパスワードの再設定しかできず、単独利用モードも管理者の居ない DB では働かないため、製品の中に戻る道が無い。同じ理由で、ローカルログインを止める要求（`PUT /api/auth/config` の `local_enabled: false`）も 409 で断る。Google ログインの実装は無く（保存するだけだった切り替えは 2026-11-28 に外した）、ローカルログインが唯一の入口である。

**ブラウザが他サイト発と示した変更要求は断る（2026-09-26）。** `POST`・`PUT`・`PATCH`・`DELETE` のうち `Sec-Fetch-Site: cross-site` を持ち、`Origin` が CORS の許可（`INKU_CORS_ORIGINS` と localhost）に無いものを 403 にする。単独利用モードは資格情報の無い要求を持ち主（管理者）として答えるので、他サイトのページが持ち主のブラウザに本文の無い `POST`（バックアップ、サムネイル再構築、プラグイン再読込）を送らせれば、CORS の事前確認なしに管理者として実行された。CLI と Android はこの header を送らず、Web の中継は `same-origin` を渡すので影響を受けない。

**起動時にサーバーへつながらないときは、サインインを求めない（2026-09-26）。** Webは起動時の`/api/auth/me`が401か403のときだけサインイン画面を出す。通信の失敗や5xx（APIの再起動中、中継の502）では「サーバーに接続できません」と出し、3秒ごとに問い合わせ直して、つながったらページを開き直す。以前はこれもサインイン画面になり、単独利用モードでは誰も知らないパスワードを求めていた。

Serverの正本永続化はSQLAlchemy上のSQLiteだけを使う。`INKU_DB_URL`と派生thumbnail DB設定はSQLite URLだけを受け付け、両方を検証してからどちらのengineも作る。非SQLite URLを拒否したあと空の既定DBへ黙って切り替えることはしない。Server SQLAlchemy/SQLite、Android Room/SQLite、Swift GRDB/SQLiteはそれぞれ自身の物理schemaを持ち、同じ論理契約v2へmappingする。同じDB file、table名、column配置を共有するという意味ではない。Swiftの物理schemaの版は[`persistence/contract.json`](persistence/contract.json)の`hosts.swift.schema_version`を正とし、ServerやRoomのschema版を流用しない。論理契約とhost mappingの正本は[`persistence/README.ja.md`](persistence/README.ja.md)と[`persistence/contract.json`](persistence/contract.json)である。Server専用の認証・管理tableと端末専用のprovider・model・cache tableはhost extensionであってparity gapではない。このmappingは保存済みSVG、Score、hash、NULLの意味を変えない。

リリースAPIイメージのSQLiteはengine 3.37.2・Ubuntu修正版`3.37.2-2ubuntu0.13`に固定する。正本は[`server/runtime/sqlite.json`](server/runtime/sqlite.json)。Debian系のPython土台は維持し、Ubuntuのライブラリを`/opt/inku-sqlite`に独立配置する。同じCPython 3.12.15の検証済みsourceから未変更の`_sqlite3`だけをそのheaderで組み直し、新しいSQLiteのsymbolを使うstock moduleの下で古いlibraryへ単に差し替えない。amd64・arm64の両ビルドで、実際のPythonが読み込むlibraryとmoduleの版・checksum・配布noticeを検証し、APIのvenvでも再検証する。指定packageを取得できない場合や版・artifactの不一致はbuildを止め、別revisionやDebian版へfallbackしない。Ubuntuが古い修正版をaptから外すと同じ理由でbuildが止まるため、リリースの前に[`server/scripts/check_sqlite_package_candidate.py`](server/scripts/check_sqlite_package_candidate.py)がamd64・arm64の基のimageで固定の版がまだ入れられるかを照らし、無ければ今のcandidateを示して止まる（固定の版を自動で替えない）。compilerは配布しない。この固定はDB schema・既存作品・hostやAndroidのSQLiteを変更しない。

Serverのschema lifecycleはversion付きmigration registryが所有する。fresh DBはschemaとregistryを同じ単一writer transactionで作る。registryを持つDBは版とchecksumを検証して通常起動し、旧schema用の全件repair scanを毎回は行わない。registry導入前のDBは、明示的に登録されたschema fingerprintと完全なFTS状態だけを受け入れる。未知のfingerprint、部分的なFTS、未来のregistry版、checksum不一致は、schemaやrowを変更する前にfail closedする。

受け入れた旧DBを変更する前には、SQLite Backup APIでWALを含む読取可能なsnapshotを作る。その後に`BEGIN IMMEDIATE`相当の単一writer境界を取り、migration前後で各tableのprimary-key identityと、履歴の`id`・`input`・`score`・`svg`のcanonical byteをstreaming digestで照合する。`PRAGMA quick_check`とforeign-key検査も必須で、どれかが失敗すればtransactionをrollbackし、検証済みsnapshotを回復判断のため保持する。手動・定時backupも同じSQLite-native snapshot ownerを使い、WALを無視するmain fileだけのcopyへfallbackしない。

`server/src/inku_server/db.py`は既存importとcall shapeを保つ互換・composition façadeである。物理schema、設定、engine、migration、invariant、backup、および認証・設定・履歴・検索・系譜などのdomain persistence ownerは`server/src/inku_server/persistence/`に分かれる。façadeの残存行数だけを理由に再分割せず、新しい永続化処理は対応するownerへ置く。

Androidはこの論理契約を共有するがServer DBを開かない。Room v1–9からv10への移行では、通常のRoom singletonを開く前にv1–9だけを明示的に削除し、DB本体・journal・派生thumbnailを捨ててfresh v10を作る。SQLite外のdownload済みmodel fileは残す。既存v10〜v18は保持し（v10〜v17は明示的なRoom migrationで現行のv18へ上げる）、v18より新しいバージョン、non-empty v0、読めないDBはbyteを変更せずfail closedする。v10以後にgeneric destructive fallbackは設けず、明示的なRoom migrationまたは新しい作者裁定を要する。

DB 設定タブは現在のSQLite DBファイルサイズも示す。管理者はDBのレプリカバックアップを、日数の間隔・時刻・自動世代の最大数で設定できる。既定は7日・03:00・4世代。手動バックアップは即座に作れ、自動世代の上限とは別に保存される。backupとrestoreはSQLite file boundaryを使う。

管理者は DB の整理を明示的に実行でき、整理中の書き込みは停止し、前後の容量を表示する。実行記録の保存期間は既定で無期限である。日数を保存した時にその場で、その後は日数が保存されている間、バックアップの見張りが日に 1 回、古い完了済みの実行・provider 観測を削除する（`INKU_DB_BACKUP_SCHEDULER=0` では保存の時の削除だけになる）。作品に結び付いた文書は残す。結び付かない文書は、要求の終わり、破棄の口、検証済みバックアップの後の片付けで削除する。子や実行中の持ち手がある文書は残し、バックアップ後の片付けには既定 7 日の猶予を設ける。

`POST /api/pipeline/executions/{execution_id}/discard` は持ち主の不要な実行を破棄する。任意の `revision` が現在の版と違う場合は保持する。答えは `discarded`、`absent`、または理由付きの `kept` である。保存待ち・子・実行中などの持ち手があれば保持する。

**間隔がどの日かを決め、時刻がその日のいつかを決める。** 次の期限は**最後に取ったバックアップから**導き、スケジューラがたまたま目を覚ました瞬間からは導かない。夜遅くに取ったバックアップが後続を引きずらないためである。

定時バックアップは、アプリケーションの lifespan が所有する常駐スケジューラが取る。1 分に 1 回、期限かどうかを尋ねる。`INKU_DB_BACKUP_SCHEDULER=0` で外せる。**1 分の刻みは意図して粗い** — 期限がループ自身の周期ではなく最後のバックアップから来るので、目覚めが遅れてもコピーは 1 つ遅れるだけで飛ばされない。最初の確かめは Server の起動から 3 分待つ。コピーに失敗すると、試すたびに DB 全体を写すので、5 分後から待ちを倍にして最長 1 時間おきに試し直す。時刻を記録できなかったコピーは消す。同じ刻みで、実行記録の保存期間を日に 1 回効かせる。**設定状態のエンドポイントを読んでもバックアップは作られない。** v2.9.7 まではそのエンドポイントが唯一の引き金で、間隔 N 日は実際には「N 日が過ぎたあと管理者が次にパネルを開いたとき」を意味し、しかもパネルを更新しただけでレプリカが書かれることも意味していた。**どちらの性質も無くなった。**

設定状態の応答は、バックアップがいま何を占めているかも報告する — 保持されている各ファイルの世代・種別・時刻・サイズである。**世代 1 が最新の自動バックアップ**で、番号が最も大きいものが次に間引かれる。**手動バックアップは決して間引かれないので世代番号を持たない。** 一覧は 50 行で止まるが、**報告される総数と総サイズはすべてのファイルを覆う**ので、打ち切りが使用量を過小に見せることはない。

並行する描画要求はアプリケーション層で上限を持つ。共有pipelineのmodel effect（色カタログ選択、写生、指示書を書く送信、hole補完）は共有pipeline serviceのworker pool（既定4 thread）で実行し、pool は既定で8件までのexecutionを保持する。保持したexecutionが全て実行中なら、新しい開始を429で断る。各effectはproviderへ一度だけ送り、再試行の要否と待ち時間はcoreが§12.8の有限予算の中で決める。1回の実行で進めるeffect数にも上限（既定32）を置き、無限の滞留を作らない。これらの上限はinstallationのpipeline manifestが持つ。

**描画は 1 アカウントにつき同時に 1 件。** 同じアカウントでは先着順とする。AI の段が済んだ描画は順番とサーバー全体の描画枠（既定 2）を合わせて最大 180 秒待つ。一括以外の `perform` が待ち切れなければ、503（`render_capacity_full`）の `detail` に `pipeline_variation_id` と `pipeline_execution_id` を付ける。ストリームの `error` 行も同じで、同じ実行に `perform` を送れば AI を呼び直さずに描ける。一括の行とバックグラウンド処理の失敗にはこの案内を付けない。書き出しや保存 Score の再演は順番を最大 30 秒待ち、全体の枠は待たず、取れなければ 503 を返す。極端な図形を持つ 1 件の描画は GB 単位のメモリを使うので、1 人が枠を占めると他の利用者の描画も止まる。拒まずに待たせるのは、Web が候補 4 件の描画を同時に求めるためである。

ユーザーごとの描画カウンタは**データベース側の単一のアトミック加算**で更新するので、同じ利用者の `/api/paint` が同時に来ても生成回数を落とさない。履歴の一覧・取得・スター・ごみ箱・復元・削除はいずれも可視述語で範囲を切る。**v2.12.2 まで範囲は `user_id` の一致だけだった**が、いまは所属由来の既定スコープと作品ごとの ACL がそこへ足す。**それでも通り道は 1 本のままで、範囲を持たない経路は無い。**管理者向けの状態応答は `stage_execution` として Stage のワーカー数・キュー上限・submitted / completed / failed / timed_out / rejected のカウンタを含む。

**作者のローカルサーバー固有の運用詳細は、意図してこの公開仕様に含めない。** それらは製品 repository 外の private internal documentation に集約する。

アプリケーションは macOS で開発する。**負荷が継続する試験——試験一式の全走、摂動の全走、参照コーパスの焼き直し、ラスタ化、ベンチのラン、移植の JVM 試験——は Linux のテスト専用コンテナで回す**（試験の器は用途ごとに分かれる）。本番の Docker Compose イメージは、通常のソース変更ごとに作り直すのではなく、リリース候補などの節目で確認する。**テスト専用コンテナとリリースのイメージは別物である** —— リリースのイメージは試験の依存を持たないので（`uv sync --frozen --no-dev`）、試験の器は同じ土台に dev 依存を足した別のイメージになる。**測定について言えるのは「リリースと同じ土台の上で測っている」までで、「リリースと同一の環境で測っている」ではない。****凍結物（参照コーパス・移植の参照 fixture）は、リリースが走るのと同じ Linux で焼く** —— render engine 101 より前は、macOS の libm と glibc が sin/cos/hypot で 1 ULP 食い違い、量子化の網の外に在る値はそこで割れた。engine 101 からは core の超越関数が純 Rust の libm（`libm` 0.2.16、`inku_score::math` 経由）で決まるので、core の出力はホストの C ライブラリに左右されない（Python など core の外の計算は別）。それでも焼く場所の規則は続ける。

**engine の版ごとの記録は 2026-07-28 に [render engine の版史](docs/spec/render-engine-history.ja.md) へ移した。**
リリース版史は過去の記録として保持する。現行の版・同一性・参照コーパス・保存とPNGの規則は本書 §2.1、新しい変更履歴は [CHANGELOG.ja.md](CHANGELOG.ja.md) を参照する。

---

## 23. CLI

`inku-cli` は API を通じて inku サーバーを操作するコマンドラインクライアントである。当初の目的は、指示書を書く送信・中間フィルタ・補完・renderer の挙動を調整するための、自動の記述／画像生成・品質講評・フィードバックループを支えることにある。

CLI の設定はローカルで編集可能である。ベース URL・プロバイダとモデルの選択・タイムアウト値を**サーバー DB の外に**保持する。

`paint`／`batch`のDDL入力でも`--limits`を要求へ渡し、APIのDDL入力も同じ制約を受ける。新規要求は現行設定と指定値の要素ごとの小さい値を採り、通常pipelineが対応する四つの値をcompilerのresource policyと描画予算へ適用する。保存済み管理作品からの派生は、保存元の固定済み設定が優先される。

`inku-cli render-local` は、Serverを通さず指定したproduct checkoutのcoreでScoreを描くテスト用の入口である。`--core-root` の既定はCLIの属するcheckoutで、Gitのないarchive写しも指定できる。固定Rust toolchainと依存を事前に用意し、実行ごとにoffline差分ビルドしてソースの変更を反映する。`--from-work-file` はhistory-exportの作品JSONからScore・色表・種・wild・実際の紙の比と大きさ・profile・描画上限を引き継ぎ、保存SVGとバイト比較する。`--file` はScore JSONを読み、色表・種・紙の比・profile・wildを明示できる。色表を省けばcoreの既定を使う。保存Scoreのresource policyを保持し、`--limits` はその上限内の再演予算を指定する。`--output` にSVG、任意の `--png` に同じcoreのraster経路でPNGを書き、stdout JSONにパス・SVG bytesとSHA256・組立と描画それぞれの時間・checkoutとGit HEAD／未commit変更の有無・比較結果を出す。作品を保存・変更せず、render engineの版も変えない。

描画モデルは `--stage1-model`（`provider:model` 形式）で指定し、全ての送信に同じ値を送る（provider の旗は無い。要約の provider は `provider:model` から切り出す。古い設定ファイルに残る `stage1_provider`・`vision_provider` は使わず、書かない）。`--stage2-provider` / `--stage2-model`は廃止し、設定ファイルの補完のモデルの鍵（`stage2_*`）は読まない・書かない。

`paint --composition-form`・`--main-law`・`--thesis` は Web と同じに構図を指定する。`/api/paint` には鍵が無いので、書いた run は pipeline の実行（`POST /api/pipeline/variations`、`kind=description`）として送って演奏し、`/api/paint` と同じ形で答える。`--route read_and_draw` と `--composition on` が要り、thesis は単独で、`--parent`（pipeline の口には親の記述を DDL が握る作品を断る `description_locked` の門が無い）・`--input-mode ddl`・`--image` とは併用を断る。`models --list [--purpose]` は `GET /api/models` の同じ公開モデルを描画と画像の両方に出す。`--stage1-model`・`--vision-model` で保存するモデルは先に `POST /api/model-references` で読み、読めない参照と、Serverが知らないproviderの参照（coreが `provider:model` を分けず、参照全体も一覧のモデル名でない時。開発者専用のproviderは知っている側で、`llama3.2:3b` のように `:` を含む一覧のモデル名は断らない）だけを断り、一覧に無い・今は使えないモデルは警告して保存する（一覧は開発者モードなどで絞られ、描く時の門は絞らないため）。`render-score --wild` は書いた時だけ `wild: true` を送る。`history` は `--batch-run-id`・`--trashed`・`--model`（`GET /api/history` の `batch_run_id`・`trashed`・反復する `model`）を持つ。

`paint`・`batch` は、描くときの選択の旗を書かなければ何も送らず、Server は自分の既定で描く（Web の既定とは別）。`--defaults web` は、その実行の入力タブ（`paint` は `describe`、`batch` は `batch_text`、`--image` は `image`）について、署名中の利用者の「描画デフォルト」（`GET /api/auth/me` の `model_settings.draw_defaults`）を読み、作者が書かなかった旗だけを埋める（書いた旗が勝つ。`--route stages` には `--placement` を埋めない。子には `--kotei` を埋めない）。既定を返さない Server は断る。`--like WORK_ID` は、保存作品に記録された選択を `POST /api/auth/me/draw-options/for-tab` 経由で同じ埋め方で使う。どちらも書かない要求は 1 バイトも変わらない。

`inku-cli paint` と `inku-cli batch` は `--input-mode paint|ddl` に対応する。既定の `paint` モードは自然言語の入力を `/api/paint` へ送り、指示書を書く →（穴が残れば）補完 → compile（中間フィルタを含む）→ 描画のパイプライン全体を走らせる。`--input-mode ddl` は入力テキストを**既に正規化された DDL** として扱い、指示書を書く工程を飛ばして `/api/compose` へ送る。`--input-mode ddl --save-history` を使うと、CLI は compose の結果を `POST /api/history` で保存するので、出力は通常のサーバー履歴に現れる。`/api/compose` は compile（プラグインの書き下しと中間フィルタ）の後の**実効 DDL** を返し、CLI の出力と履歴はその実効 DDL を使う — DDL から描画までのベンチマークの対応を保つためである。この保存の形は意図したもので、CLI の DDL 入力と `refine` の子は variation に結び付かない形で保存する（Web の「DDLから描画」は `POST /api/pipeline/variations`〔`kind=direct_ddl`〕で描き、作品が variation に結び付く）。

`inku-cli paint --image PATH` は Web の画像タブと同じ API を同じ順で呼ぶ。画像のバイト列を `POST /api/pipeline/images` へ送り、`POST /api/pipeline/variations` を `kind=image`・来歴（`--provenance` / `--provenance-file`、既定は空）を `text` として始め、run が終わるまで待ち、Score が届いたら `perform` を頼む。options も画像タブと同じで、Vision モデル（`--vision-model`、既定は CLI の Vision 設定。どちらも無ければモデルを送らず、Server が利用者自身の Vision モデルを使い、それも無いときだけ `image_model_not_vision` で断る）を両段に、写生なし・wild なし・`--instruction-lang` の値（既定`auto`）・`canvas_fit=contain` を送る。紙は `--canvas-aspect` が無ければ `canvas_format_id=image`（画像の比に近い紙）。pipeline は既定で保存するので、CLI は `save_history` を必ず送り、`--save-history` が無ければ `false` にする。保存した作品は来歴と `image_ddl` を記述とは別の欄に持つ。記述・`--input-mode`・写生・`--wild`・描画モデルは併用を断る。CLI が中断されたときは run に `cancel` を送る。

CLI は指示文の言語を `--instruction-lang auto|ja|en` で送る。既定の `auto` は、画像以外では入力テキストから日本語か英語かを解決する。画像は来歴を読まず `--ui-lang` を使い、未指定・未対応なら日本語にする。

`inku-cli batch` はベンチマーク要約の JSON ファイルを書ける。出力ディレクトリを使うとき、既定の要約のパスはそのディレクトリの `analysis-summary.json` である。要約は成功したすべての標本と、フォールバック・遅い・通常の標本の講評用のまとまりを含む。**遅い標本は診断専用である** — 無料の推論エンドポイントが待ち行列に入っていたとしても、成功した描画は品質講評の一部であり続ける。

ベンチマーク要約は、調整に使う診断のトレースも含む。

- `color_trace` — 要求された色・Score に在る色・欠けている要求色・警告・否定された色マーカー
- `negated_color_markers` — 「not green」や `緑には寄せず` のような句が、緑の欠落として誤って数えられないようにする
- `score_motif_hint_counts` と `score_motif_hint_lines` — `leaf_cluster`・`paper_shard`・`ripple_knot`・`mountain_sign` のような複合モチーフの補修のため
- `math_balance_markers` と `math_balance_marker_lines` — 放射状のフィボナッチ数・黄金比に近い中心・三分割に近い中心・釣り合いを取る対向配置といった、検出された構図マーカーのため

`inku-cli contact-sheet` は PNG 出力のディレクトリから PNG のコンタクトシートを作り、ベンチマークの講評が手作業の画像組みに頼らずに済むようにする。

---

## 24. 正本の所在

**`SPEC.ja.md` が正本である。** `SPEC.md` は維持される英語公開版である。

仕様を更新するとき:

1. `SPEC.ja.md` を先に更新する。
2. 英語の `SPEC.md` を、**同じ内容を節ごとに**運ぶよう改める。**どちらの言語も、他方に無い節を持ってはならない**（2026-08-02 作者裁定）。
3. **省略しない。** かつての作法は英語の文言を簡潔に保つよう求めていたが、その指示は撤回した — 正本より黙って少なく語るファイルを生んだからである。
4. 日本語の元に無い、英語だけの挙動を持ち込まない。
5. 現行契約は仕様へ、時系列の実装の詳細は変更履歴へ置く。
6. `server/scripts/check_docs.py` が両ファイルの見出し形状の一致を見る。**これがこの規則の唯一のゲートであり**、ドキュメントの変更をマージする前に必ず走らせる。
7. 同じゲートが、**英語側の禁止語**（`web/src/lib/i18n/GLOSSARY.md` §5-1 の `artwork` / `palette` / `AI-powered` / `magic`）も見る。**バックティックで囲まれた span は識別子とみなして検査しない** — コードの enum 名やフィールド名は、英語の散文の中でも実物の綴りのまま残すのが正しい。凍った記録である `CHANGELOG.md` と `docs/history/changelog-*.md` は、宣言された除外である。

## 25. 音譜

Web の「設定」→「展示」→「演奏」で「通常」（初期値）、「室内楽」、「絵から作曲」を選べる。設定はブラウザに保存し、以前の室内楽版の選択を引き継ぐ。「室内楽」は四拍子の60小節。「絵から作曲」で元の音譜が西洋以外の音階を使う場合は、その音階・旋律・構成を持つ元の演奏を使う。西洋の音階の場合は絵の位置、広がり、色、形、支持体から旋律、和声、楽器、主題の戻る時刻を決める。三拍子、四拍子、八分の六拍子のいずれかで原速は約3分。画面の大きさや展示の背景を変えても曲は変わらない。冒頭の二小節では、主題の一部を絵に応じた声、弦、鍵盤、打音などで先に聴かせる。導入の最後に伸ばす声や弦の余韻を主題の頭に少し重ね、主題の最初の一小節で徐々に強さを戻す。題字の間も発音した形が反応し、二者の光の交流は最初の8秒を過ぎてから始まる。

「室内楽」と「絵から作曲」は次の展示開始時に先頭から再生し、展示動画にも同じ譜を使う。対象の形や発音が得られないときは通常版を使う。通常の「聴く」、保存作品からのWAV書き出しと既存の音譜は変わらない。

Web の「設定」→「展示」→「鑑賞スタイル」は「演奏」と別に選び、ブラウザに保存する。「静かに」は既定で原速、「ビート」は約18%、「祝祭」は約9%速く演奏する。「ビート」は太鼓や木の打音の残響を抑え、撥弦・鍵盤・反復する弦の音を前に出し、図形の反応を短く際立たせる。「祝祭」は太鼓と低弦を中央に寄せ、弦と合唱を左右に広げて響かせ、図形の動きを大きくする。どちらも独唱があるときはその声を中央に寄せ、歌っている間に鳴り始める弦・合唱・撥弦・鍵盤の伴奏を控えめにする。音高を保って一巡の長さと映像の進み方を合わせる。展示と動画で太鼓と木の打音に単発音の響きを加える。音源を読み込めない場合は合成音だけで続ける。どちらも次の展示を曲頭から始め、動画にも反映する。

旋律を 1 本書く作り方（下の「曲の作り方」）の曲では、鑑賞スタイルは音色や音符を替えない。「静かに」は曲をそのまま鳴らす。「ビート」は残響を減らし、伴奏を下げて旋律と打を前に出し、間の弱い打を強める。「祝祭」は残響を増やし、伴奏を左右に広げ、旋律を少し上げる。次の段落の音色の割り振りと、上の楽器ごとの配分は、「室内楽」「絵から作曲」と、形ごとに声部を重ねる演奏に使う。

Web の展示と展示動画では、他の楽音があるとき、長く鳴り続ける基底音のパートを休ませる。低弦が長く続く伴奏は弱めて音の間を空ける。撥弦の旋律や反復は、短いものは控えめにし、長いものは柔らかい鍵盤や弦の音色で演奏する。弦は音の間に余白がある場合に限る。図形は発音に応じて跳ね返り、横揺れ、上昇、奥行きのある旋回を使い分ける。図形ごとに発音に合わせて、収縮（最小で元の寸法の22%）と透明化（最小で元の不透明度の8%）も織り交ぜ、音の反応が収まると元の大きさと不透明度に戻る。4打に1打は、中心の周りをちょうど一周する回転を始められる。回転は、音の強さや途中の音に依らず同じ向きに回りきり、途中から戻らない。一周は拍の整数倍で、「静かに」は4拍以上かつ3秒以上、ほかは3拍以上かつ2秒以上とし、始まりから一周の3倍の時間は次の回転を始めない。幅か高さが紙の0.4倍を超える図形と、「絵の空間」で組になった小さくない図形は回さない。始めと終わりの、原画が重なって見える間にも回転を掛けない。音が重なると動きも重なり、光は動いた先を結ぶ。通常の「聴く」と保存された音譜は変わらない。

「立体」では、この発音ごとの動きに、作品の作りに応じた全体の動きを一つ重ねる。「絵の空間」では重ねない。線が 8 割以上の作品では、描いた順に波が走り、4 小節の間に速くなって、次の楽節の頭で全ての線が弾む。波は視点も左右に最大約 15 度揺らし、反復する楽句のために視点が止まっている間は揺らさない。それ以外で小さな図形（画の枠が原画の 4% 未満）が 20 個以上ある作品は、二つ以上の図形を出す描画命令の並べ方で分ける。散らした図形が並べた図形以上なら、2 小節で前後の並びが崩れ、次の 2 小節で元に揃う。並べた図形の方が多ければ、一つの命令から出た図形が塊のまま、2 小節ごとに前後を入れ替わる。大きな図形は加わらない。ほかの作品と、並べ方の記録が無い古い作品は発音ごとの動きだけにする。輪とワイヤーは線に数えない。楽節は拍子によらず小節の頭で始まり、一周の小節数を割り切る長さを選ぶ。波は 4・3・5・2 小節、前後の動きは 2・4・3・5 小節の順に試し、どれでも割り切れなければ一周を一つの楽節とする。動きは演奏位置だけから求め、鑑賞スタイルを替えると新しいテンポに合わせて音と同時に切り替わる。展示動画も同じ動きになる。

大きな円と一体にした図形では、塊の前後の入れ替えに代えて、鳴った音で玉が移って止まる。線か線上の珠が鳴ると、その線の珠が順を保ったまま、進む側から少しずつずれて新しい並びへ移る。向きが近い線へ両側 6 本まで、半拍ずつ遅れて伝わる。球面の玉が鳴ると、ほかの玉と重なりにくい道を選んで球面を移り、近い玉 16 個までに 2 個ずつ半拍遅れで伝わる。動いている玉と 4 拍以内に自分の音が鳴る玉はこの誘いを受けない。球面の玉に音がない作品では、線の音から半拍遅れて止まっている玉が一つ動く。視点が止まっても動きは続く。初めの原画が見える間は動かず、終わりの 6 小節で音か拍に合わせて別々に元へ戻る。玉の道筋は「静かに」の譜から一度だけ決める。展示でも動画でも、どの鑑賞スタイルでも一周の同じ割合で同じ位置を通る。発音と光の応答では一体の図形を個別に引き離したり、その場で回したりしない。大きさと不透明度の変化を殻と線では 1 割、ほかでは半分に抑え、線の筆先は長さの約 9% まで引く。周の継ぎ目では線と珠の傾き、ほかの図形の深さ、動きと遠近の強さを徐々に戻して原画に合わせる。

Web の展示と展示動画は、打音を合わせた後の音に同じステレオ残響をかける。原音の高域と強い立ち上がりを丸め、低音は残響に少しだけ送り、反響を重ねるたびに高域を減衰させる。「静かに」は静かな教会のように長く柔らかい余韻と淡い反響、「ビート」は小さなライブホールのように短い余韻と歯切れのよい反響、「祝祭」は大聖堂のように広がる余韻と左右に渡る反響を使う。ディレイは各スタイルの演奏テンポに合わせる。周回では余韻をつなぎ、再生位置を飛ばしたときは以前の音を持ち越さない。通常の「聴く」、保存譜とその WAV 書き出しは変えない。

展示画面では「鑑賞の設定」の「鑑賞スタイル」で、曲の途中でも切り替えられる。準備中に選び直すと、最後に選んだスタイルだけに切り替える。切り替え先の準備中は元の演奏を続け、同じ演奏位置で約0.18秒かけて音を切り替える。一時停止中は停止したまま選べる。選択は設定画面と共有し、動画には選択中のスタイルを先頭から使う。

Web では、保存作品の書き出しメニューから音譜の一回りを 48 kHz・24 bit・ステレオ PCM の WAV として保存できる。WAV は先頭から最終フレームまでの前向きループを `smpl` に記録する。音は Worker 内の共有 core が作る。`inku-cli onpu --work <id> --out onpu.json` は Server が返す音譜 JSON をそのまま保存する。429 は `Retry-After` を示して終了する。

**絵は静止画のまま。音譜は絵とは別の、音の演奏である**（2026-12-11 作者裁定）。設計原則 5「出力は静止画」は変えない。音譜は作品の絵を動かさず、絵に何も足さない。

通常の「聴く」では画は静止したまま。Web の 3D「展示」では音譜に合わせて立体が動く。立体の再生中または一時停止中に「動画として保存」を開くと鑑賞を一時停止する。「書き出す」を押したときだけ、ブラウザ内で演奏の先頭から MP4 を作る。保存作品には手を加えず、操作欄は映さない。展示で選んだ背景と、その時の見せ方を反映する。

横長・縦長・正方形を選べる。標準は横長 1920 × 1080、30 fps、H.264 目標 12 Mbps。高画質は 3840 × 2160、60 fps、目標 60 Mbps。縦長は縦横を入れ替え、正方形は短辺を一辺とする。音楽は AAC-LC、48 kHz ステレオ、標準 256 kbps、高画質 320 kbps を目標とする。音楽を外しても絵は演奏に合わせて動く。端末の符号化対応により選べる設定が異なる。保存先を直接選べないブラウザは見積もり 400 MB 以下でダウンロードに切り替える。

既定は一巡、音楽と題名・記述あり、ロゴなし。冒頭30秒、60秒も選べる（一巡が上限）。通常は暗転から始まり、題名と記述は6.5秒後から1秒かけて消え、終わりに映像と音がフェードする。ループ用は一巡、暗転なし、文字は初期状態でオフ。前の一巡の残響を引き継ぐ。文字と独立して共有カードの inku ロゴをモノクロまたはカラーで四隅の一つに置ける。

- 音譜（Onpu）は、保存した作品の Score・描いた形・DDL から共有の core が作る音の譜（JSON `inku.onpu.v1`）である。同じ作品は、同じ版の core なら、いつ・どの端末でも同じ音譜になる。描画エンジンか音譜の版が上がると、同じ作品の音も変わりうる。
- 音譜は作品に保存しない（DB・作品パックは変わらない）。聴くたびに保存物から作る。
- 音譜の種（`onpu_seed_v2`）は形の種類・色・道具・数・命令の番号と順、地、対称、画面比、描画と構図の種などから作り、痕の位置と大きさを含めない。画面比は両項が 9 以下の比に近似する。この比が変わると音階や主音も替わりうる。縦位置は音域、横位置は左右定位、線の傾きはシェパード音や段階的な転調の有無、痕の大きさは和声と旋法のどちらに寄るかに今も影響する。
- どの作品も同じ大きさ（一回りの RMS が約 −28 dBFS）で鳴る。大きさは音譜から見積もり、声ごとに合成器で測った大きさで補う。曲の打楽器と自然音は見積もりに入れず、曲全体を約 1.1 dB 下げて、その分に充てる。

### 曲の作り方

音譜エンジン 14 からの作り方である。旋律を 1 本先に書き、和音・低音・伴奏・打楽器・自然音をそれに合わせて置く。LLM も録音した旋律も使わない。計算は音譜の種から引いた値と整数だけで行うので、同じ作品は同じ版でいつも同じ曲になる。展示の「通常」、「聴く」、WAV、端末のアプリは同じ曲を使う。

- **絵から読む物**：保存した Score から作る、描く前の形だけを読む。画面の大きさ、展示の背景、描いた後の絵具の広がりは使わない。紙の外の形と、見えない形は数えない。道筋では、同じ命令が描いた形を一まとまりとして扱う。一番大きい形の所から始め、まだ見ていない一番近いまとまりへ順にたどった道筋を、旋律の材料にする。まとまりが 2 つ以下の絵では、その輪郭の上下も道筋に加える。
- **絵が決める事**：

| 絵の性質 | 曲で決まる事 |
|---|---|
| 道筋の上下 | 旋律の上がり下がり |
| 形の数、間隔の揃い方、塗りと曲線の割合 | リズムの性格。「伸ばす」「歩く」「食い込む」「はねる」（3 つ割り）の 4 つから 1 つを選び、曲の顔として通す |
| 最初の形の幅と、次の形までの距離 | その性格の中のリズムの型 |
| 左右に離れた対、同じ命令の繰り返し、形の少なさ | 句の育て方。「問いと答え」「積み上げ」「歌の形」の 3 つから選ぶ |
| 明るさ、色の暖かさ、形の数、線か塗りか、曲線の割合、紙を覆う割合 | 編成 |
| 一番大きい形 | 前奏の始め方と、重い一打で動く図形 |

- 絵だけで決まらない選択と、点の近い候補の間の選択は、音譜の種で決める。
- **音階・主音・拍子・テンポ**は、形ごとに声部を重ねる作り方（次の節）と同じ決まりで選ぶ。音階は世界の 67 個で、西洋の音階に置き換えない。
- **形式**：前奏（2〜4 小節、10 秒以内）、主題（8 か 16 小節）、主題の繰り返し（8 小節。三拍子は 16 小節）、中間部（8 か 16 小節）、主題の戻りと頂点（8 か 16 小節）、結び（4 小節）。一回りが 150〜200 秒に収まる組み合わせを選ぶ。前奏は、旋律の頭の呼びかけ、伴奏の音型、重い一打のどれかで始まる。結びは落ち着き切らない和音で終わり、最後の 1 拍で低音が前奏の最初の低音へ歩いて、次の回りへ入る。
- **動機**：2 小節の短い節である。種と道筋から多数の候補を作り、音域に収まり、頂点へ上がる余地のある物だけを残す。動きが滑らかで、覚える目印になる跳躍を 1 つだけ持ち、主音と 5 度以外の長い音を持ち、和音に乗る物を良い候補とする。その中で、形の縦の並びに近い物から種で 1 つを選ぶ。
- **旋律**：動機を、そのまま戻す、高さを変える、上下を返す、長さを倍にする、一部を重ねる、答えを付ける、の組み合わせで育てる。同じ歩き方が続かないよう、長い音で止まる・隣の音で駆け上がる・頭の拍を空ける、のどれかを間に入れる。主題が戻る時は、1 音を早める、遅らせる、隣の音からもたれさせる、で歌い直す。隣の音への動きを主にし、大きく跳んだ後は反対向きに戻す。句の終わりには息継ぎを置く。一番高い所は「主題の戻りと頂点」に置く。
- **中間部**では主役の楽器が替わり、長い音を中心に歌う。西洋の 7 音の音階では近い調か、同じ音階の別の落ち着く音へ移る。ほかの音階では、主音を動かさず、第 2 の安定音を中心にする。
- **和音**：音階の中の音だけで作る。半音・長 7 度・短 9 度・三全音に近い音の組を含まず、5 度か 4 度を含む 3〜4 音とする。そういう 3 音の組が 3 つ以下の音階では、5 度と 4 度、足りなければ 3 度と 6 度の 2 音も和音として使う。曲全体の並びを一度に探し、旋律を支える音に合い、低音がなめらかに動き、同じ音が 3 つ続けて残らず、同じ 4 つの低音を繰り返さない並びを選ぶ。問いの句は落ち着かない和音で開き、主題と「主題の戻りと頂点」の終わりは落ち着く和音で閉じる。
- **編成**：次の 9 つから、絵に合う 3 つに絞り、種で 1 つを選ぶ。主役の楽器を画材からは決めない。撥弦は使わない。

| 編成 | 主題の主役 | 中間部の主役 | 和音 | 低音 | 第 2 の旋律 | 飾り | 重い打 |
|---|---|---|---|---|---|---|---|
| 夜の鍵盤 | エレピ | 合唱（う） | パッド、エレピ | 丸いシンセベース | 合唱（う） | ガラスの鐘 | 大太鼓 |
| 低い歌 | 丸いシンセベース | エレピ | エレピ、パッド | 弦の低音 | 合唱（う） | 笙 | 大太鼓 |
| 聖堂 | 合唱（あ） | エレピ | 弦 | 弦の低音 | エレピ | 鐘 | 大太鼓と銅鑼 |
| 電子の川 | 明るいシンセベース | 合唱（う） | パッド | 丸いシンセベース | 合唱（う） | 矩形波の刻み | こもったキック |
| 街の灯 | エレピ | 明るいシンセベース | 合唱（う）、エレピ | 丸いシンセベース | 弦 | 金属の音盤 | 大太鼓 |
| 潮 | 合唱（う） | エレピ | パッド | 丸いシンセベース | 男声の合唱 | 弦の分散 | 大太鼓（部の頭と、頂点のある部だけ） |
| 室内 | 弦 | 合唱（あ） | FM ピアノ | 弦の低音 | 合唱（あ） | ガラスの鐘 | 大太鼓 |
| 影 | 男声の合唱 | 明るいシンセベース | 弦 | 弦の低音 | 弦 | 柔らかい鍵盤の分散 | 大太鼓と銅鑼 |
| アナログ | シンセブラス | 合唱（あ） | パッド、弦 | 丸いシンセベース | エレピ | 矩形波の刻み | 大太鼓 |

- 弦の一番低い音が低音には高い作品では、低音を丸いシンセベースに替える。5 度が純正から外れてうなる音階では、伸ばす和音を、消えていく鍵盤に替える。その音階と、音階の置き場が旋律より高くなる作品では、FM ピアノもエレピに替える。シンセベースが旋律を受け持つ部では、低音は小節の頭に短く置くか、旋律の休みを埋めるだけにする。弦の低音には、1 オクターブ下の丸いシンセベースを弱く重ねる（「低い歌」を除く）。形の少ない絵では、第 2 の旋律と間の弱い打を入れず、重い一打を部の頭と頂点だけにする。
- **伴奏**：和音は旋律とぶつからない高さと並びに置き、部ごとに弾き方（伸ばす・分散・刻み・裏拍）を替える。低音は主題の繰り返しと戻りで歩く。第 2 の旋律は、主題の繰り返しの後半と「主題の戻りと頂点」だけに入り、旋律が伸びる所で動き、動く所で伸びる。飾りは旋律が休むか長く伸びる所だけで答える。
- **同じ音を鳴らし続けない**：一回りを通して鳴る地の音を置かない。同じ高さを伸ばすのは 6 秒まで、1 つの声部が同じ高さを続けて打つのは 3 回までとする。
- **濁りの整理**：最後に全部の音を見直し、伴奏が旋律の長い音や拍の頭の音とぶつかる間は、その伴奏の音を抜くか短くする。前の和音の余韻が次の和音とぶつかる時は、早めに離す。旋律の音は変えない。
- **打楽器**：重い一打を、部の頭、4 小節の句の頭、頂点に置く。直前に和音と低音を切り、少し遅れて弱く戻して、重さを出す。間の弱い打ちは、主題の繰り返しから入る。鑑賞スタイルの「ビート」と「祝祭」は、曲を速め、旋律・打・伴奏の大きさと残響を変える。旋律・和音・形式・打の型は変えない。
- **自然音**：波と風になる作品では、波頭と突風の山を、旋律が休み、和音と低音を切った所に置く。その間は、不揃いな間隔の小さな波と風で埋める。大きい波は主にその山に置く。明るい音の少ない曲では波を小さくして間を広げ、曲が静かな所の波も小さくする。下げるのは合わせて 6 dB までで、曲が空けていない所の小さな波は抜く事がある。水の流れと大河は、一回りを通して小さく流れる。
- **図形の反応**：旋律を受け持つ図形は、動機の単位で替わる。歌う声と弦では、息継ぎの所でだけ替える。旋律に使わない図形は、和音・分散・飾り・第 2 の旋律・打に配る。重い一打は一番大きい形を動かす。
- 読める形が 1 つも無い作品と、和音を作れない音階では、次の節の作り方で演奏する。

### 形ごとに声部を重ねる作り方

音譜エンジン 13 までの作り方である。エンジン 14 からは、上の作り方で曲を作れない作品だけに使う。

- 音譜エンジン 11 は、形の位置・大きさ・線の向きから絵をたどる順を決める。どの形が目を引くかを判断するときは、背景との明るさと彩度の差も考慮する。距離に応じて声部の入りを 2〜6 小節ずらし、同時に鳴る旋律が集中するときは 2 小節ずつ空きを探す。明示された形同士の関係を優先する。
- 先の声部の冒頭 3 音の上がり下がりを次の声部が受け取り、音域に収め、和音や旋法の安定音に寄せて答える。左右対称の形では右の声部が左に反行する。主旋律はカノンの受け手にも反行の対象にもせず、音と定位を保つ。左右の振り分けは、作品に両側対称・放射対称の指定（`presence.symmetry`）があればそれを優先し、それ以外の対称の対を左右 ±650（千分率）に置く。
- 主旋律以外の撥弦の円とその 1 オクターブ違いの写しは、鳴る区間の頭から 1 周期おきに一息入れる。明るい撥弦の音色（`pluck.bright`）は柔らかい音色（`pluck.soft`）に替え、対象の声部の音量を 2 dB 下げる。音の長さの上限は次の発音までの間隔の 92% とし、最短音長を下回る場合は最短音長を上限とする。休みを入れた層とカノンで答える層は、一回り全体を 1 周期（`cycles_per_loop=1`）と記録する。位相ループで区間の頭の音を補ったときは、直前 12,000 サンプル未満の区間外の発音を除く。もともと鳴らない音である。
- 作品全体の音量を見積もるとき、点の群で同じ高さの音が重なる時間、区間の頭のフェード、持続音や重なる音の強い残響送りを考慮する。重なりの多い一部の作品では 1〜2 dB 静かになる。保存作品にも次に聴くときから適用し、作品の書き換えやデータベースの移行は要らない。
- 音譜は約 3 分で一回りし、継ぎ目なく次の回りへ入る。止めるまで回り続ける。継ぎ目の前後で地の音だけが鳴るのは一回りの両端 3% ずつ（多くの作品で 11〜17 秒）。
- 命令ごとに、その形が音型を決める（円は 5 種から選ぶ反復音型、楕円は周期の違う 2 つの音型、三角・四角・多角形は辺の数のリズム、線は持続音か滑る音、弧は山なりの旋律、自由な線は一歩ずつ動く旋律、点は位置の音、雲形は粒の雲）。おもては面の声部になり、並べ方・つらなり・ゆらぎ・重ね描き・塗り残しはその音型の音符を変える。
- 作品全体の素材から 3 つの技法（位相ループ・積み上げ・旋法のシーケンス）の重みを決め、重い技法ほど多くの規則（長さの違うループの重なり、刻みの積み上げ、音階を刻む音型、一度の転調など）を足す。転調は一回りの中で元の主音へ戻る。
- 音階とリズム表の伝統が一致する作品では、打楽器と時計が表の発音位置で刻む。弦の反復は音の位置と長さを保ち、発音時刻に当たる拍の重みで強弱を付ける。ティーンタールのカーリーは弱く鳴らす。表にない伝統では従来の刻みを使う。
- 生き物を表す作品には、継ぎ目の外で 4〜8 小節おきに 2〜3 音の短い鳴き声が入る。鳴き声は他の声部が確定した後で空いている側に置き、同時発音の上限に達する窓には加えない。色の並びを持つ円と自由な線では、有彩色を順に音型の中心の音高に使う。面の粒の長さは面の尺度に応じて標準の 0.7〜1.5 倍になる。
- 両側対称では主旋律以外の位置を持つ声部を左右に対応させ、放射対称では左右に均等に置く。「二つの形の間」の音型は、その二つの音の間を上って下る。
- 和声：作品ごとに、絵の明るさ（地の色と素材、痕の明るさ）・彩度・痕の数・線の鋭さ（道具と形）から、和声に寄せる強さ（0〜1）を決める。0.5 以上の作品は和声の側に入り、和音を持つ旋法（長調・短調・ミクソリディアなど）を選び、主音を最も近い 12 平均律の音に寄せ、冒頭の和音の進みの上に声部を乗せ（強拍と長い音を和音の音に寄せる。0.7 未満の作品は弱拍の短い音を旋法の音のまま残す）、転調を滑らせずに切り替える。ループの約 38% から 72% までは小節の境で別の和音の進みに移り、その後は冒頭の進みに戻る。0.5 未満の作品は旋法と、その不協和の側に残る。旋法は世界の 67 個で、元の 18 個と、音程が一番近い元の旋法の変種から成る。
- 自由な線の旋律は問いと答えの 2 つの句から成る。問いは旋法の性格音を通り、安定した段で終わってひと息置く。答えは問いの頭を繰り返し、旋法の終止のための音から主音へ進む。途中で跳躍した後は反対向きに一歩戻る。
- 弦が持続和音を重ねる旋法では、上の声を低い弦より高く保ち、和音が替わるたびに前の和音からの音程の動きが最も小さい転回とオクターブを選ぶ。和声で同じ声部・同じ時刻に同じ度数が重なった時は、重なった音を最も近い空きの和音の音に移す。
- 合唱や独唱の下の男声は、周期の 8% と 1 拍のうち短い時間だけ遅れて入る。動きが指定されていない声は、一回りで 2 回、明るさがゆっくり変わる。
- 旋法の側では、第 2 の安定音を持つ旋法の線の持続音が中盤（約 38〜72%）にその音へ移る。音高の揺れを持つ旋法では、指定の度数を上り下りする旋律と歌声の音高が、その度数の範囲内で変わる。滑る線の音型は元の滑りを使う。
- 命令どうしの関係（重なる・接する・沿うなど 10 種）と鏡の対は、一方の声部の音型を相手の声部に合わせて変える。DDL の題名行の塊があれば、同じ塊の声部は同じ区画で出入りする。塊は、作品を描いた時と同じ palette・canvas・Macro で DDL を compile し直して読み、保存した Score の命令と一対一に合う時だけ使う。
- 作品ごとに、規則で主の旋律を 1 つ決め（自由な線・弧・線の旋律を先に、次に持続の音型・音階の刻み・独唱、次に刻みや滑りの音型）、他の声部より 5 dB 前に、中央に、残響を少なく置く。主の旋律が周りの声部より弱い時は、周りに合わせて強める（2 倍まで）。同時に鳴る旋律の声部は 6 つ、持続の声部（パッド・弦・合唱・ドローンなど）は 4 つまでで、越える所では順位の低い声部が窓を早く閉じるか、作品から外れる（ループの頭を開く声部と、塊・命令の最後の声部は後に回す）。旋律 4 つ・持続 3 つの上限なら外れる声部は、7 dB 後ろに置く。
- 主の旋律は、声部の窓の中で一度強まり、また弱まる。ループの最後の 12% では、短い弱拍の音をときどき省く。縦の並びは音を省かない。弦と母音の声は句の中ほどへ強まり、打つ声部は拍ごとに強弱をつける。動きの指定がないパッドは明るさ、粒の層は左右をゆっくり動かす。
- 声部は、読んだ印の横の位置から左右に振り分ける（作品の中の位置の広がりを ±0.85 まで広げ、近い声部は離す）。弦・合唱・パッド・地のドローン・自然音は、成分を左右の 2 組に分けて広がりを持つ（自然音は左右で別の雑音）。
- 地のドローンと Shepard の滑りは、作品ごとに声・高さ・揺れ・帯域を素材から決める。ドローンは倍音の大きさがゆっくり揺れる。Shepard の滑りはリードか中空の音で、一回りで 1 オクターブだけ下り、400〜566 Hz を中心に、その命令の声部と同じ区画でごく小さく鳴る（一人では鳴らない）。成分ごとに高さと大きさが揺れる。同じ命令に雅楽の笙をモデルにした声（母音 i の明るい音）を重ねる。音階の音で作る合竹の塊（約 330〜1000 Hz）が 2 小節ほどごとに 1 段ずつ下り、音を 1 つずつずらして入れ替え、息で膨らむ。窓の下から抜けた音は上に現れる。

### 音と再生

- 音色は録音の音源を持たず、10 の方式（加算・減算・FM・撥弦・さわり・共鳴体・フォルマント・雑音・膜・Shepard）の手続きの合成で作る。白い雑音は使わない。転調の間は、鳴っている持続音も新しい主音へ滑る（和声の側の作品では一緒に切り替わる）。
- 曲の声：旋律を受け持つ合唱（あ・う・男声）は、句の頭に息を先に置き、音ごとに母音が変わり、ビブラートが遅れて入る。歌い手ごとに、音の高さ、ビブラート、強さ、次の音へ移る速さが偶然に揺れ、声の周期も 1 つずつ少し違う。弱い音は暗く、消える時は高い響きから先に閉じる。息は声の周期に合わせて強弱が付き、口の形もゆっくり動く。周りに、少しずつ揺れる遅れた写しで人数を足し、合唱だけの残響（約 4.4 秒）を持つ。この残響は歌っている間は引き、句が終わると広がる。大太鼓・こもったキック・銅鑼、エレピ、シンセベース、シンセブラスも曲のための声である。シンセブラスは、少しずつずらした 5 本の鋸歯と 1 オクターブ下の音を重ねたアナログシンセの金管である。フィルターは音の頭より少し遅れて開き、少し閉じて伸びる。強い音ほど大きく開く。ビブラートは遅れて入り、句の終わりは音高がわずかに落ちる。続く音の間では吹き直しを弱める。（エンジン 14 では、この場所をシンセベースが受け持った。）前からある声のうち曲で使う物は、曲に合わせた大きさと残響と音の値で鳴らす。その値は、ほかの作り方の演奏には使わない。
- 曲の波は、寄せる水、波頭の崩れ、大きい波の低い一打、岸に沿って走る砕け、しぶき、泡、引き波を別々の音にして重ねる。曲の風は途切れず、強まるほど唸りの音が高くなる。
- 形ごとに声部を重ねる演奏の地には、作品ごとに素材（地の色・地の素材・おもて・痕の色）から選ぶ自然音の層（風・水の流れ・大河・波）を敷き、他の声部が鳴る間は少し沈める。曲の自然音の種類も同じ決まりで選ぶ。波は 10〜20 秒ごとに不揃いに寄せ、寄せる音は高まるにつれて帯が開いて明るくなり、引くにつれて暗くなる。大きさは不揃いに揺れ、100 Hz 未満のうねりは左右で別の雑音である。波は多数の小さな水の粒の当たりとして砕ける。砕けた瞬間には毎秒数千の当たりが重なって崩れる音になり、1 秒ほどでまばらな泡のはじける音へ移る。その後に、帯が下がりながら洗うように消える引き波が続く。その下では海全体が途切れずに鳴る。左右それぞれで沖の多数の波が別々の間合いでうねり、海の音が左右に動き、低い潮のうねりが 1 周に 2〜4 回満ち引きする。波の作品では紙の地の雑音を鳴らさない。水の流れは、常に流れる低い音と、生まれてから消えるまでに高さが上がる泡の共鳴でできる。水の流れになる作品のうち、地の色が黒・青・紫の作品と、画面の幅が高さの 1.5 倍以上の作品では、大河になる。大河は、低く広く途切れない流れで、深いうねりが左右で別に鳴り、ゆっくり不揃いに揺れ、深い泡の音が時々混じり、遠くで長く響く。
- 母音で歌う声は母音をゆっくり移し、息を混ぜ、不規則なビブラートを持ち、声ごとに高さ・入り・大きさがずれ、歌い出しで息が強まる。弦は発振器ごとに高さが漂い、遅れてビブラートが掛かり、弓の雑音を持つ。唸りは発振器が漂い、雑音と 1 オクターブ下の音を持ち、低い所から本来の高さへ上がって入る。独唱は 0.3 秒以内に続く音へ前の音の高さから滑って入り、声だけの響きを多く持つ。合唱は和音に根音の 1 オクターブ下を足した 4 声で歌う。合唱の下には男声の合唱、独唱の下には男声が、低いフォルマントと胸の響きで根と 5 度を歌う。歌う声の音の終わりは、声が息に替わりながら 2〜3 秒で消える。鍵盤はクラシックのピアノではなく FM 音源のピアノである。音の高さの 1 対の演算子は、強く弾くほど変調が深く、数百ミリ秒で澄んだ余韻に落ち着く。倍音から外れた比のもう 1 つの変調は打った瞬間に鐘のように鳴ってすぐ消え、強く弾くほど明るく大きい。音はひとりでに消え、低い音ほど長く、高い音ほど短い。粒の雲は柔らかい鍵盤の音で、和音の音（和声の側）か主音と安定した段（旋法の側）を 16 分の格子で鳴らす。
- 撥弦は弾く時の雑音と、高さが動く間の擦れの音を持つ。撥弦・鍵盤などの旋律は、句の頭を強め、句の中ほどへ強めて弱め、小節の頭を強め、拍の上に無い音を 10 ms までの範囲で遅らせる。この遅れは音型の周期ごとに同じ。さわりは、さわりの伝統（日本・ヒンドゥスターニー）の作品で主の旋律が撥弦の時だけ、その撥弦の音そのものに掛かる（声部を分けない）。強く弾いた音ほど弦が障壁に当たって唸り、余韻で振れが小さくなると唸りが消える。主音と音階の 5 度に合わせた 2 本の共鳴の弦が、倍音の合う音で鳴る。弦の和音は次の和音まで保たれ（同じ高さの音は弾き直さない）、低い弦（6 本の弓と 1 オクターブ下の音、ゆっくり膨らむ立ち上がり）が根を弾く。弦の積み上げの音型は 4 小節で根を動かす。
- 残響は紙の地で約 2.0 秒で、声ごとに送る量が違う（母音の声・撥弦・鍵盤・弦は多く、地と唸りは少ない）。主の旋律は 0.6 倍、ほかの声部は通常 0.9 倍を送る。7 dB 後ろに置く声部は声の送りをそのまま使う。
- 出口は耳に鋭く聞こえやすい 3.8 kHz を約 6.9 dB 抑え、高域を低域通過フィルター（設定周波数 13 kHz、Q 0.5、48 kHz で約 9.7 kHz が −3 dB）で整える。
- Server は `GET /api/history/{item_id}/onpu` で音譜を返す。見える範囲は作品の SVG と同じである。Server は音譜を作るだけで、音は作らない。音は client が共有の core の合成器（Web は wasm32）で鳴らす。合成器は 48 kHz で音を作り、出口の周波数が違う端末では client が出口の周波数へ変える。
- Server は音譜を作る時、作品の DDL・Score と描き直しに要る値（seed・色・紙・上限）の欄だけを読み、SVG は読まない。DDL が 100,000 字を超える作品と、Score が 16 MiB を超える作品は、読む前に断る（422 `onpu_unavailable`、理由 `input_budget_exceeded`）。入れ子と字句の多さは core が断る。音譜を同時に作るのは 1 人 1 つ、Server 全体で 4 つまでで、越えた要求は待たせずに 429 `onpu_busy`（`Retry-After: 1`）で断る。作り始めた音譜は、client が切れても core が終えるまで枠を持つ。応答は全て `Cache-Control: no-store` である。
- Web では作品の右下の「聴く」で鳴らし、同じボタンで一時停止と再開ができる。再開は一時停止した位置から続く。保存した作品だけを聴ける。別の作品を開く、未保存の候補を表示する、作品のタブを離れる、サインアウトする、OS が音を中断すると止まる。
- Web の「聴く」と WAV の書き出しは公開リリースでも使える。開発者モードでは、継ぎ目の 10 秒前へ移る操作、今の位置から 10 秒進む操作、ループ内の位置と全体の秒数を出す。秒数は一時停止中も表示する。
- macOS・iOS では、開発者モードでなくても「聴く」を使える。iPhone では作品の「展示」で原画と共に流す。iPhone・iPad はマナーモードでも鳴らし、鳴らす間は他のアプリの音を止める。Mac のメニューの「聴く／止める」には近道の鍵を付けない（2026-12-12 作者裁定）。
- Android では公開リリースでも制作画面と全画面の保存作品に「聴く／止める」を出す。未保存、描画中、ごみ箱では使えない理由を示す。音譜は端末の共有 core で作り鳴らし、情報の画面にその音の engine の版を出す。

---

## 付録: リポジトリ構成（概観）

```
inku-lang/                 # github.com/oikawas/inku-lang
├── SPEC.ja.md / SPEC.md               # 仕様（日本語正本 / 英語公開版）
├── PROJECT_CONTEXT.ja.md / .md        # 開発者・AI 向けの短い入口
├── CHANGELOG.ja.md / .md              # 時系列の実装・設計記録
├── README.ja.md / README.md           # プロジェクト紹介
├── server/                            # FastAPI バックエンド (inku_server, uv 管理)
├── web/                               # SvelteKit 2 + Svelte 5 フロントエンド
├── cli/                               # inku-cli (HTTP API クライアント、uv 管理)
├── shared/                            # server と CLI が共有する解析パッケージ (inku_analysis)
├── core/                              # 共有 Rust core（DDL compiler / render engine / score / SVG raster / 音譜）
├── persistence/                       # Server・Android・Swiftの論理 SQLite 永続化契約
├── apple/                             # macOS / iPadOS / iOS 向け SwiftUI・共有 Rust・GRDB クライアント
├── docs/                              # 公開文書（architecture / spec / guide / history / i18n）
├── manual/ja|en/                      # 利用者マニュアル（日英各 9 Markdown ファイル＋テンプレート）
└── android/                           # ネイティブ Android 実装（正本: android/ANDROID_SPEC.ja.md）
```

モジュール構成・API 経路・CLI サブコマンド・語彙定数の**現行値は本書に列挙しない**。次を正とする:

- 語彙・定型句・マーカー・領域・weight 特性・検証閾値: **reference dump**（`GET /api/reference` / `inku-cli reference --md`。実装テーブルの機械生成鏡）
- API 経路: `server/src/inku_server/api_core/routers/`（FastAPI ルート定義 12 本）と
  `server/src/inku_server/api.py`（`app` の組み立て・ミドルウェア・`include_router`）
- CLI サブコマンド: `inku-cli --help` および `manual/ja/cli-reference-for-ai.md`
- 各パッケージの内部構成: `PROJECT_CONTEXT.ja.md` の「現在の製品状態」（**パッケージ README への委譲は 2026-08-02 にやめた**。`server/README.md` は空・`web/README.md` は SvelteKit の雛形・`cli/README.md` は使い方と `--help` の写しで、3 つとも内部構成を書いていなかった）

初期 Python PoC の `ddl/` ディレクトリ（Android 補完軸のベース）は役目を終えて木から消えた。実装は `server/` が引き継いでいる。

---

## 洗練の契約

洗練は分岐・語・部品・規則を無自覚に増やさず、削減または維持の理由を CHANGELOG に残す。類似特徴、モチーフ頻度、Vision 所見、coerce 発火率は観察の鏡であり、既定生成、抑制、受け入れ、品質関数へ自動接続しない。系譜は明示された派生 edge だけを根拠とし、類似性から推測しない。

通常生成の指示言語は入力から自動判定する。保存済みの Stage 別言語と `language_variation` metadata は読み取り・再現互換のため残るが、言語比較 UI は現行機能ではない。版・Build ごとの導入、削減、UI 変更、会計記録は [CHANGELOG.ja.md](CHANGELOG.ja.md) と [公開履歴アーカイブ](docs/history/changelog-v1.72-v2.4.ja.md) に置く。

## 削除した自律推敲の記録

AIに推敲させる機能（作品編集メニューの「AI自動推敲プロセス」。Serverが実行として回し、法則の手・取り合わせの手・まとまりの手を打った）と、作品編集メニューの「取り合わせ」（モデルが作者のほかの作品から一文を4つ選び、選んだ一文を記述の後ろに足して描く）は、2026-11-13 に作者の判断で Server・Web と macOS・iPad・Android から削除した。

削除の前に描いた作品と系譜は、そのまま読める。

- 系譜の辺の`ai_move`（`inku.ai-move.v1`）は、AIの手で描いた子の記録である。実行・手番・手・モデル・結果・見える差の割合・方向性と、手ごとの中身（法則の手は法則と理由、取り合わせの手は一文と順位、まとまりの手は手と相手のまとまりの題）を持つ。系譜のカードの詳細は、この記録を「AIの手」として示す。
- 派生の種類`laws_change`（法則の手の子）と`chunk_move`（まとまりの手の子）は、保存したDDLから描いた子なので、今も記述固定である（§12.7.1）。
- 取り合わせの子は派生の種類`description_edit`の子で、`derivation_metadata.juxtaposition`（足した一文・その一文を持つ作品・順位・理由・並びの位置・候補の数・モデル）を持つ。記述を読み直して描いた子なので、固定しない。
- 2026-10-20までの、ブラウザが回したVision方式の記録（`autonomous_refine_mode`・`vision_model`・`vision_observation`・`vision_next_direction`）と、ランダムで作った世代の記録（`autonomous_refine_mode: random`）も読めるまま残す。
- 実行の様子を置いていた別のSQLite（`<正本の名>-autonomous-runs.db`）は、Serverが開かなくなった。ファイルは残し、消すのは作者の指示がある時の別の作業とする。

## 奥書（系譜の朗読）の設計

奥書は、系譜の一本の枝（rootから表示作品）に添える、AIの一人称による読みである。判定、要約、推薦ではなく、作品と作品のあいだに何が見えるようになったかを観察語彙で記し、推敲という時間を鑑賞可能にする。事実の層はlineage node/edgeが担い、奥書は「私にはこう見える」「私はこう読んだ」という限定された解釈だけを加える。

- 世代ごとの記述は必ずrootから逐次生成し、世代iの入力には世代0〜iだけを含める。後の世代を先の世代の意味や成功として語る目的論を、注意書きだけでなく入力構造で遮断する。選ばれなかった枝も回り道や失敗として扱わない。
- 入力はderivation kindとmetadata、各作品の詞書、前後作品をサーバーでPNG化したサムネイル対、既存の特徴鏡が読む構図族・primitive・色・密度・角度・配置pathの差分である。新しい品質尺度は作らない。画像は観察に必要な範囲へ縮小し、単体512px、比較対768×384pxを上限とする。
- 同一モデル・言語・prefix・画像hashで成功した世代所見は短時間だけサーバー内にキャッシュできる。途中タイムアウト後の同一再実行では完了済み所見を再利用するが、異なるモデル、作品、prefixへ流用しない。全世代を一要求へまとめて後世代を先の所見へ露出させる最適化は禁止する。
- 結びの不変量はLLMに発見させず、全世代の特徴鏡と保持Score要素の共通集合から決定的に計算する。LLMはその機械抽出結果だけを一人称で言語化し、因果や作者の意図を加えない。
- 「良い」「美しい」「成功」「洗練」等の日英評価語と数値評価はwarning-onlyの語彙検査対象とする。検出しても自動修正、再生成、保存拒否は行わない。
- 署名は本文生成とは別にサーバーが読み手モデルと日付から機械付与する。言語はUIまたはCLIの明示設定に従う。
- 奥書は対象lineage node、読んだ時点のnode ID列、モデル、日時、言語、本文、warning、事実シートを本人スコープの不変レコードとして追記する。更新APIと編集UIは持たず、削除だけを許す。同じ枝を別モデルや別日に読めば古い順に連なる。Idempotency-Keyは同じ読みの二重保存を防ぐ。
- 奥書は dh1、現行 rh3、legacy rh2、生成、推敲候補、受け入れ、品質関数、枝推薦へ接続しない。系譜タブの「奥書を読む」または`inku-cli colophon`からだけ明示実行し、`--dry-run`は保存せず標準出力する。

---

## 変更履歴

時系列の実装・設計記録は [CHANGELOG.ja.md](CHANGELOG.ja.md) へ分離した。現在の入口は [PROJECT_CONTEXT.ja.md](PROJECT_CONTEXT.ja.md) を参照する。
