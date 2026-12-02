# 現在の実装状況

**参照実装が今日、実際に何を抱えているか。** 2026-07-28 に `SPEC.ja.md` §15 から切り出した — **何が作られているかの棚卸しは、言語が何であるかの仕様ではない**うえ、読み手と概念のあいだに立ちはだかる最大の 1 節だったからである。

**日英で対応する。** 2026-08-02 の作者裁定により、日本語版と英語版（[`implementation-status.md`](implementation-status.md)）は節ごとに対応させる。正本は日本語である。

参照実装が現在含むもの:

- FastAPI のバックエンド（SQLite マイグレーションレジストリ v10）
- SvelteKit のフロントエンド（全画面ライブラリ、CodeMirror 6 ベースの DDL エディタ、実験的 3D ビューア）
- ネイティブ Android アプリ（Kotlin + Jetpack Compose、Room スキーマ v18）
- ネイティブ Apple アプリ（macOS / iPadOS / iOS、SwiftUI、GRDB スキーマ v13）
- 認証済みユーザー、シングルユーザーモード、権限グループ（`admins`・`leaders`・`users`）、管理者・リーダーによるユーザー管理、本人プロフィール編集
- DB ファイルサイズの表示と SQLite の WAL 安全バックアップ設定
- DB に基づく履歴、スター・メモ・作品名（`title`）・ゴミ箱・共有 ACL・系譜（明示親のみ）・奥書・作品パック（`.inkupack`）
- 記述からの 2 つの描画経路（既定の「言葉で描く」と構造化の「型で描く」）、写生、2 段階の色カタログ自動選択、構図の読み・法則の段・配色の段、画像から書く作品（Vision 入力）、直接 DDL 編集と known-hole 補完（AI 自動推敲と取り合わせは 2026-11-13 に全アプリから廃止済み）
- バッチ描画とデモ描画
- モデル／プロバイダの選択（OpenAI API Platform・ChatGPT でサインイン・Claude API・Gemini API・NVIDIA NIM・Ollama・Ollama Cloud・LM Studio・MLX・端末内 LiteRT-LM）
- 色カタログの選択（全 13 カタログ）とダークモード
- 共有コア所有のキャンバス比レジストリ（`inku.canvas-format-registry.v1`、`canvas-aspect` プラグインから統合）と、v2 プラグインパッケージ（`inku.plugin-package.v2`、同梱 `Nature.leaves` 2.1.0、Web・macOS からの導入・管理）
- 4 プロファイル（`display`・`editable`・`compat`・`live`）の SVG 書き出し、テンプレートに基づく PNG 書き出し、カード・アニメーション・作品パック書き出し
- CLI クライアントの基盤、ベンチマーク要約・コンタクトシート生成、`--input-mode ddl`（`/api/compose`）、`paint --image`、`plugin list / validate / preview`、render hash による履歴書き出しと版数／Build 報告
- 設定で選ぶ 2 体（`Incu` / `Yuragi`）の進捗マスコット（単一描画・DDL 再演・バッチ・デモで共有）
- 共有 Rust コア（11 クレート、`inku-app-logic` / `inku-pipeline` / `inku-ddl` / `inku-score` / `inku-render` / `inku-svg-raster` / `inku-display` 等）による型付き DDL コンパイル（歳時記 v4）、汎用 Macro 展開、compact Score（0.10〜0.24）、Render Engine 104、Skia 画面表示（macOS Apple silicon 拡大窓の `inku-display-gpu` を含む）

Android アプリは Kotlin + Jetpack Compose のネイティブパッケージで、ローカルのデータ層に Room/SQLite（スキーマ v18）を使う。**多利用者のサーバークライアントではなく、単一利用者のアプリケーションパッケージである。** DDL の解釈・Score の解決・SVG の描画・render hash・既定値と保存作品規則は**共有 Rust core が正本**であり、サーバー・Web・Android・Apple は同じコアを呼ぶ。

Android のローカル LLM 対応は LiteRT-LM を使い、端末内のモデルを Gemma 4 E2B とする（Gemma 4 E4B は Pixel 9 でメモリが足りず 2026-09-26 に外した）。端末内の Gemma モデルは**「型で描く」専用**であり、構図の読みは省略する。モデルのライセンス同意・ダウンロード状態・再ダウンロード・チェックサム検証・モデルファイルのパスは Room に保存する。**LiteRT-LM の GPU バックエンドが必須で、CPU フォールバックは Android の挙動に含まれない。**

Android はモデル選択を共通の描画モデル 1 つへ単純化しつつ、設定・JSON・履歴レコードではサーバー互換の `stage1_model` / `stage2_model` フィールドを保つ。画面操作（ピンチズーム・パン・左右スワイプ・ダブルタップの鑑賞モード）、3 列サムネイルとリスト表示の履歴（ごみ箱・復元・完全削除・一括選択）、標準カメラからの画像タブ起動、実験的 3D ビューア、作品バックアップ、同梱 `Nature.leaves`（DDL ファイル読込時の一時プラグイン定義解決を含む）を備える。SVG 書き出しは 4 プロファイル（display・editable・compat・live）、PNG 書き出しは `1080px`・`2160px`（Android は高さ 2160px まで、`4320px` は持たない）で、プラットフォームの共有シートを開く。単一利用者の端末アプリであり、サーバーのユーザー管理・DB 管理・常駐プラグイン管理・サーバーログの操作は持たない。

**Android の版数は Web の Build 番号から独立している。** `android/VERSION` が `versionName`、`android/BUILD_NUMBER` が `versionCode` の正本である（歴史的起点となった v1.48 世代では `1.48.0-android.1` と `148001` から始まり、現行は `android/VERSION` に従う）。詳細は [ANDROID_SPEC](../../android/ANDROID_SPEC.ja.md) を参照。

Apple アプリ（macOS / iPadOS / iOS）は SwiftUI と 4 つの Swift パッケージ（`InkuCore`・`InkuHost`・`InkuPersistence`・`InkuExport`）によるネイティブアプリで、ローカルのデータ層に GRDB / SQLite（スキーマ v13）を使う。単一利用者の端末アプリとして共有 Rust コアを UniFFI（XCFramework）経由で呼び、サーバー API は呼ばない。macOS 配布物は Developer ID 署名・公証済みの Universal（arm64 / x86_64）`.dmg` である。API キーと ChatGPT OAuth トークンは Keychain に保存し、OpenAI・ChatGPT でサインイン・Claude・Gemini・Ollama・LM Studio・MLX に対応する。画面表示は共有 `inku-display`（Skia）を使い、macOS の Apple silicon では拡大窓のみ別プロセス `inku-display-gpu`（Skia Graphite / Metal）で描く。4 プロファイルの SVG 書き出し（`live` を含む）・PNG・カード・アニメーション・作品パック書き出し、SQLite Backup API バックアップ、実験的 3D ビューア、および macOS での v2 プラグインパッケージ管理を備える。版数はサーバー／Web とは別に `apple/VERSION`（`1.1.6`）・`apple/BUILD_NUMBER`（`22`）で採番する。詳細は [SWIFT_SPEC](../../apple/SWIFT_SPEC.ja.md) を参照。

履歴レコードはエディション ID として `render_hash`（`rh3:<sha256>` — 保存された Score・シード・`wild`・エンジン・色カタログのみから導出。SVG テキストは含まない）と 4 文字の大文字 `render_hash_short` を持つ。旧形式の `rh2:` と 64 文字ハッシュは表示互換のまま残る。Web のライブラリ（旧「履歴マネージャ」の 80% モーダルから全画面の**ライブラリ**へ移行）は、作品一覧・記述ごとのまとめ・絞り込み・検索・スター・ごみ箱・一括操作を提供する。作品の識別操作ボタン（`#`）は作品 ID（UUID）を複写し、`render_hash` は生成情報ドロワーおよび JSON タブで確認・複写できる。CLI はハッシュの後方一致を解決して履歴項目を書き出せる。

JSON タブ・paint／compose の応答・履歴レコード・保存済み作品の JSON は、使用した `stage1_model` / `stage2_model`、描画エンジンメタデータ（`render_engine_id`・`render_engine_version`）、キャンバス比、色カタログ、および `render_color_profile: { id: "srgb", name: "sRGB IEC61966-2.1", standard: "IEC 61966-2-1:1999" }`（色管理は意図して sRGB に限る）を含む。

サーバーの設定ダイアログのモデル設定タブ（管理者専用）では、接続サービスの追加・削除・モデル一覧取得・公開モデルの選択を管理する。接続種別は `openai_compatible`・`anthropic`・`gemini`・`mlx`（Apple 端末では MLX ローカル接続を含む）とサインイン接続の「ChatGPT でサインイン」（定義は共有コアの `sign-in-services.json`）に対応する。**生の API キーはサーバー側にだけ置き**、`enc:v1:` 形式で暗号化して DB に保存する（ブラウザへは設定済みか否かのみ返す）。モデル参照は ①明示プロバイダ接頭辞 → ②カタログで一意なプロバイダ → ③段の既定プロバイダ の 3 段で解決し、推測しない（2026-07-30 に撤退した Intel OVMS の過去作品名のみ読取互換）。画面上のモデル表示は `<プロバイダ> / <モデル>` で統一し、各利用者の描画モデルと Vision モデルの選択は `user_accounts.model_settings` に保存する。

Web のステータスバーの PNG 書き出しテンプレート既定は、y 軸の高さ `1080px`・`2160px`・`4320px` である（日本語 UI は `Y軸` / `Y軸の高さ`）。利用者が編集したテンプレートは保持される。

## 履歴スナップショット（v1.51〜v1.71、2026-07）

以下は v1.51〜v1.71（2026-07）時点の実装状況を残す歴史的スナップショットである。現行の仕様や以降の変遷は [SPEC.ja.md](../../SPEC.ja.md) および [CHANGELOG.ja.md](../../CHANGELOG.ja.md) を参照すること。

### v1.51（2026-07-02）

v1.51 は関係の仕組み（日本語では「あいだ」）を足し、揺らぎをミクロとマクロの両方のスケールへ割り当てる。JSON Score の命令は、renderer が解決する配置のための `at.region` と、直前の命令に対する観察可能な関係のための `relation`（`along`・`not_touching`・`cutting`・`between`）を持てるようになった。renderer の演奏は `render_seed` を記録するので、マクロな配置は演奏ごとに変わりつつ、seed を与えれば再現できる。

Stage 1.5 は固定の完成レシピから離れ、**構図族の選択と関係の付与**へ向け直した。妥当でない関係は補修せずに落とし、**coerce 層が関係を足すことは禁じる。**

詳細な実装の履歴は [CHANGELOG.ja.md](../../CHANGELOG.ja.md) および [docs/history/changelog-v0.1-v1.71.ja.md](../history/changelog-v0.1-v1.71.ja.md) を参照。

### v1.52（2026-07-04）

v1.52 は事後選択を、2 つの明示的な再生成の経路として実体化する。`render_seed` は LLM 呼び出し無しの「別の演奏」を支える。`composition_seed` は Stage 1.5 の選択 seed へ明示のカウンタを混ぜることで「別の構図」を支え、**同じ入力が同じ展開を生むという既定の規則は保つ。** vary の経路は構図族・焦点・技法の選択を変え、Stage 1 の解釈を意図的に変えることはしない。

v1.52 は**補修部品がシステムの指紋になることも禁じる。** CLI の多様性分析は、マーカーに基づく補修部品の件数と標本率を報告するようになった。coerce の補修部品は固定座標ではなく入力由来の配置と形の変化を使い、隣接する焦点の反応は孤立した視覚的な出来事のときにだけ発火する。

Build 442 の検証で `composition_seed` の経路が API・CLI・Web UI を通じて実装されていることを確認した。5 記述 × 5 vary の実行は 25/25 で成功しフォールバック無し、日英 30 標本の補修部品の測定で `adjacent_reaction` は 56/60 から 14/60 へ下がった。

**Build 442 はベンチマークの受入ゲートを満たさなかった。** `angular_pulse` は 14/60 のまま、`vanishing_trace` は 21/60 から 26/60 へ上がり、`visual_event` の平均は Build 441 の基準 93.0 から 77.8 へ落ちた。

Build 443 は `vanishing_trace` を締め、消失の文脈と、足跡・息・輪郭・人影・円といった痕跡の主体の**両方**を要求するようにした。汎用の `visual_event` フォールバックも、小さな角のパルスから入力由来の小さな印へ変えた。日英 30+30 のベンチマークは `adjacent_reaction` 11/60・`angular_pulse` 0/60・`vanishing_trace` 2/60 を報告し、補修の指紋のゲートを満たした。`visual_event` の平均は 77.93、`negative_space_pressure` は 88.97 のままで、**Build 441 の品質退行ガードは依然として満たしていない。** したがって v1.52 は「機能の提供と補修の指紋の抑制については完了、低品質の標本の調査は残る」と読むべきである。

Build 444 は、新しい全体の下限を足さずに残る低品質の標本へ狙いを定めた。汎用の小さな視覚的出来事は色循環と入力由来の対向中心を持つようになり、`brief_arrival_departure` の出来事型が一時的な到着と離脱の瞬間を覆い、既存の「二重の川と道」「傾いた部屋の落下」のレシピも色循環と対向配置を持つようになった。狙い撃ちのベンチマークで EN #06 は `visual_event` 98 / `negative_space_pressure` 100 へ、EN #27 は 1 回の再実行で 70 / 76 へ、JP #28 は 76 / 86 へ回復した。

Build 444 の日英 30+30 の全ベンチマーク（`cli/out/jp-en-30-equivalent-444/{jp,en}/`）は 60/60 で完了しフォールバック無し。補修部品は v1.52 の指紋ゲートの内側に留まった — `adjacent_reaction` 10/60（16.7%）・`angular_pulse` 0/60・`vanishing_trace` 2/60（3.3%）。品質の平均は `visual_event` 79.90・`negative_space_pressure` 89.97・`motion_energy` 94.57・`constraint_adherence` 93.33。Build 441 のガード基準（`visual_event` 93.0・`negative_space_pressure` 96.23・`motion_energy` 97.7・`constraint_adherence` 86.0）と比べると、`visual_event` と `negative_space_pressure` は依然として 5 以内の退行ガードに届かない。したがって v1.52 の現況は「Phase A〜D の実装・測定・vary・補修の指紋の受入は完了、品質退行ガードは未受入」である。今後は EN #21（`visual_event` 40 / `negative_space_pressure` 26）・JP #23（`negative_space_pressure` 42）・JP #02／#03（`visual_event` 48）のような低い行を調べ、**マーカー語彙や新しい governor を足すのではなく**、既存のレシピの配置・色循環・対向の関係を改善すべきである。

Build 445 は Build 444 の低スコア修正を、小さな点・円・楕円の DDL の覆いの扱いへ一般化した。英語 DDL の文の分割はより正確になり、`circle` と `ellipse` は 1 つのフォールバック図形へ潰れなくなり、`radius` / `半径` と `small dot` のような小さな印の覆いは、外向きの減衰と保たれた余白を持つ、小さく低密度の前景の印として保たれる。**これは既存の coerce フォールバック経路における形・大きさ・間隔の修正であって、新しいマーカー語彙でも全体の governor でもない。**

Build 445 の日英 30+30 の全ベンチマーク（`cli/out/jp-en-30-equivalent-445/{jp,en}/`）は 60/60 で完了。JP #27 と JP #28 は最後のサーバータイムアウト再試行でも stage2 のタイムアウトに当たり保存済みのフォールバック結果を使ったので、フォールバックは 2/60。補修部品は受入のまま — `adjacent_reaction` 8/60（13.3%）・`angular_pulse` 0/60・`vanishing_trace` 2/60（3.3%）。品質の平均は `visual_event` 80.43・`negative_space_pressure` 91.47・`motion_energy` 93.73・`constraint_adherence` 94.17・`color_resonance` 96.83・`figurative_risk` 1.33。Build 441 のガード基準に対して `negative_space_pressure`・`motion_energy`・`constraint_adherence` は許容の −5 の窓へ戻ったが、**`visual_event` はまだ必要な閾値を下回る**（`80.43` 対 `93.0`）。残る v1.52 の作業は、JP #02（`visual_event` 40）と JP #21 / EN #04 / EN #20 / EN #21（`visual_event` 48）のような低い行の意味的な出来事らしさの回復に集中する。

Build 446 / 446-2 は、**既存の命令と arrangement のメタデータだけを強めて**その粘る低出来事の行に当たった。小さな点・円・楕円の覆いは、出来事の文脈では小さな焦点の視覚的出来事として扱えるようになった。既存の焦点の出来事は対向する arrangement の中心・色循環・保たれた余白・低い密度・外向きの減衰を受け取り、構図上の釣り合いとして読めるようになる。受け継がれた記憶の場面では、新しい補修部品を足すのではなく、**既存の支えの命令が受け継がれた記憶の痕跡を担える。** これは新しい描画 primitive でも全体の下限でもなく、既存の要素に対する配置・色循環・意味のヒントの修正である。

Build 446-2 の日英 30+30 の全ベンチマーク（`cli/out/jp-en-30-equivalent-446-2/{jp,en}/`）は 60/60 で完了。JP #09 は最後の stage2 タイムアウト再試行のあともフォールバック結果を使ったので、フォールバックは 1/60。品質の平均は `visual_event` 92.85・`negative_space_pressure` 94.30・`motion_energy` 96.95・`constraint_adherence` 95.50・`color_resonance` 99.75 で、**Build 441 の −5 退行ガードを満たした。** 補修の指紋も受入のまま — `adjacent_reaction` 13/60（21.7%）・`angular_pulse` 0/60・`vanishing_trace` 1/60（1.7%）。fable5 が後継の指紋になりうると指摘した「受け継がれた記憶の弧」は、いま `inherited_memory_arc` として測っており、4/60 の標本（6.7%）に現れた。

残るリスクは**関係の脱落率**である。Build 446-2 の実測は JP 15/53（28.3%）・EN 22/51（43.1%）・合計 37/104（35.6%）で、fable5 が使う 20% の基準を上回る。v1.52 は関係の検証を落とすだけに保つ — **coerce は関係を補修も補完もしてはならない。** この率を阻害要因として扱うなら、手当ては「出力順で安全なときにだけ関係を出し、確信が無ければ省く」という Stage 2 のプロンプトの指示に限るべきである。

Build 447 は関係の脱落率を阻害要因として扱い、Stage 2 のプロンプトを強めた。斜めの帯に沿って・うねる痕跡に沿って・川岸・道端といった**通常の配置の言い回しは関係になってはならない**。`between` は直前の 2 つの輪郭の命令を要求する。確信が持てない場合は関係を省かねばならない。Build 447 の日英 30+30 のベンチマークでも脱落した関係は JP 13/55・EN 4/29・合計 17/84、すなわち 20.2% で、fable5 が使う 20% の基準をわずかに超えた。

Build 448 は Stage 2 の出力ゲートを足し、**正規化 DDL が固定の「前の対象」の句を文字どおり含むときにだけ**関係を残すようにした — `前の線に沿って` / `along the previous line`、`前の形に触れない` / `not touching the previous shape`、`前の線を切る` / `cutting the previous line`、`前の二つの間に` / `between the previous two`。まわり・同じ拍・前後・触れられていない・近い・遠いといった自然言語由来の観念は、代わりに位置・経路・回転・間隔で表す。coerce は関係については落とすだけのままで、依然として補修も補完もしない。

Build 448 の日英 30+30 の全ベンチマーク（`cli/out/jp-en-30-equivalent-448/{jp,en}/`）は 60/60 で完了。JP #01 は最後の stage2 タイムアウト再試行のあともフォールバック結果を使ったので、フォールバックは 1/60。合計の品質の平均は `visual_event` 92.40・`negative_space_pressure` 95.87・`motion_energy` 97.77・`constraint_adherence` 92.00・`color_resonance` 99.27 で、Build 441 の −5 退行ガードを満たした。補修の指紋も受入のまま — `adjacent_reaction` 14/60（23.3%）・`angular_pulse` 0/60・`vanishing_trace` 2/60（3.3%）・`inherited_memory_arc` 4/60（6.7%）。関係の脱落は JP 1/6（16.7%）・EN 0/2・合計 1/8（12.5%）へ改善し、阻害の 20% 基準を下回った。**関係の標本率が自然言語の寓話の集合で意図して低いのは、関係が再び固定の「前の対象」の句のために予約されたからである。** したがって v1.52 は、vary・補修の指紋の抑制・品質ガード・関係の脱落の阻害項目について受入とする。

### v1.60（2026-07-07）

v1.60 はプロジェクトを、品質ループの収束から**一人で遊べる 1.0 候補**へ移す — 他の人が README から inku を立ち上げ、視覚的な短歌を書き、歳時記を引き、解釈フィードバックを読み、vary で選び、保存し、結果を再演できるべきである、という水準である。

- `render_hash` を `rh2:<sha256>` の作品エディション識別子として定義し直した。材料は保存された JSON Score・`render_seed`・`composition_seed`（rh2 のペイロードは凍結された鍵名 `vary_seed` を保つ）・`render_build_number`・`render_color_catalog_id`・render engine のメタデータである。**SVG のテキスト・入力文・正規化 DDL・生の LLM 応答は除く。** 既存の 64 文字のハッシュは legacy の表示互換の値として残る
- 履歴が `composition_seed` を保存するようになり、履歴マネージャは保存された Score をその保存された seed で再演できる
- 入力パネルが、後処理による近似の解釈フィードバックを墨の濃淡で見せる。**Stage 1 の schema もプロンプトも変えない**
- キャンバスは既定で入力文をキャプションとして表示し、**言葉と像の関係を作品の一部として扱う**
- 日英の README に Quick Start の設定・プロバイダと API キーの案内・二段の再生成・歳時記の 6 色の制約・履歴の再演を入れた
- 最終的なギャラリーの選定は v1.70 以降へ送る。候補が記録された時点で v1.60 は完了であり、公開作品の選定は次の評価とリリースの周期に属する
- Phase E の疎な出力の扱いは E-2 の方針を採る — 既存の `visual_event` / `negative_space_pressure` の指標と目視だけを使い、**専用の指標もマーカーも足さない。** 疎な出力は v1.60 の阻害的な実装目標としない

### v1.70（2026-07-08）

v1.70 は美的選択の段階を実装する — **judge の指標を受入ゲートの外に置いたまま**、形・事後選択・比較を製品の中で見えるようにする。

- 言語と仕様の整合の見直しで、「ランダムに散らす」のような記述者に向けた語は妥当な入力のままであり、**無秩序なランダムさは内部の Score 表現としてのみ禁じられる**ことを明確にした。コアの色語彙は記述者に向けた 6 つの抽象色のままで、色カタログはサーバー所有の解決メタデータであって語彙の拡張ではない
- 記述面は、静かで妨げない長さのヒントだけを持つ — 日本語でおよそ 31 文字、英語でおよそ 12 語
- 歳時記の関係の項目は詩的な見出しを保ちつつ、例では到達可能な固定の「前の対象」の句を示す。Stage 1 は**明示的に書かれた要素間の関係だけ**を関係の句へ正規化する。川岸のような場所や情景の語における「沿って」は関係の述語ではない
- 事後選択が具体になった — 変化のグリッドは既定で 4 候補を生み、新しい解釈候補を任意で含め、複数選択を許し、選んだ作品を履歴へ保存できる。スター付きの履歴項目は、選んだ理由を説明する短い任意の注記を持てる
- 明示の解釈の変化は `interpretation_seed` を記録し、正規化 DDL の差分を表示する。**再現は、LLM の非決定的なテキスト出力の再生ではなく、保存された DDL / Score に錨を下ろす**
- 参照語彙プラグイン `Nature` が `Nature.wind`・`Nature.undulation`・`Nature.stillness` を決定的な Stage 1.5 のマクロとして足す。**明示の `Nature.` 名前空間が必須**で、素の自然言語の語ではプラグインは発火しない。実装は既存の DDL / Score の変化と arrangement だけを使うので、新しい primitive・Score のフィールド・coerce の規則は 1 つも足していない
- 歳時記は Nature プラグインの語を、別のプラグイン区分として控えめな独自の体裁で見せる
- 比較の領域は、前回と今回の描画を並べ、控えめな記述の差分と、2 つの Stage 1 モデルのための LLM Model Inspection ビューを見せる。**これは鑑賞の道具であって judge の面ではなく、judge 値を 1 つも表示しない**
- 主要な操作へ地域化されたツールチップを足した（4 候補のグリッド・解釈の変化・選択の保存・モデル比較・DDL の自動補修）。ツールチップの文言は主 UI の言語切替に従う
- 左の App rail はマウスのホバーで広がらなくなった。幅は左上の明示の開閉トグルが制御するので、**編集中も作業領域が安定したままでいられる**
- Build 458 で D-1 / D-2 の動作を確認済みである

### v1.71（2026-07-08）

- 対象の面とキャンバスの地の質感のために、JSON Score へ `instruction.surface` と `canvas.ground` を足した
- 質感のメタデータと決定的な seed の扱いを含め、display・editable・compat の質感プロファイルへ renderer が対応した
- **質感の語が、隠れた補助図形ではなく楽譜の属性になる**よう Stage 1 と Stage 2 のプロンプトを更新した
- 後方互換を保った — surface も ground も持たない既存の Score は従来どおり描かれる
- 使いやすさのため、AppRail のアイコン・入力パネルのタブとボタン・Canvas パネルの操作（ズーム・vary・ダウンロード・移動）へ Svelte のツールチップの覆いを広げた

---
