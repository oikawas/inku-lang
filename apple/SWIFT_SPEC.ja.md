## 2026-12-26 例文

記述に入れる文を一覧から選ぶ（Web の `features/examples`、v2.15.673）。macOS・iPad・iPhone に共通の決まりと、画面ごとの違いを記す。

- **持ち方**（`ExampleTexts`、`AppModel.examples` に 1 つ）：初期の文、件数と長さの上限、正規化は共通 core にある（`settings_defaults`、`normalize_example_descriptions`）。Swift に文も数も写さない。端末は、変えた言語だけを `interface.json` の `exampleDescriptions` に持つ。変えていない言語は core の初期の文のまま。読む時は `round`、保存する時は `refuse` で通す。DB には入れないので、バックアップにも作品パックにも入らず、復元でも変わらない。
- **保存**：ファイルに書けたことを待ってから「例文を保存しました。」を出す（`DisplaySettings.saveExampleDescriptions`）。書けなければ理由をその頁に出し、書いた文を残す。設定の保存の失敗を知らせる窓は出さない。
- **選ぶ窓**（`ExamplePickerView`、macOS と iPad）：記述の見出しの右の「例文」で開く。「新規作成」と並ぶ。狭い幅では先に説明の文が折り返し、それでも収まらなければ 2 つ一緒に見出しの下へ移る（`LibraryBarRow` の `wraps` と `leadingLeast`）。画面の言語のタブが先に開く。Escape、×、窓の外で閉じ、フォーカスは「例文」のボタンへ戻る。
- **選んだ時**（`startFromExample`）：書きかけの確認、「新規作成」と同じ処理、記述に入れる、の順。描き始めない。確認は窓の前に出て、残る方を選ぶと窓も文も作品も変わらない。入れた文は、書き換えるまで書きかけに数えない。
- **設定の「例文」**（`ExampleTextsSettingsView`）：「制作」の群で「描画デフォルト」の次。書き換え、追加、削除、並べ替え、初期の例文に戻す操作は、「保存」を押すまで効かない。「保存」と「変更を戻す」の行は、一覧の下に常に出る（iPhone では、画面のキーボードで書いている間だけ畳む）。書いた文は、設定を閉じても残る。未保存の変更は、macOS のアプリを終える前の確認に入る。デモの間も聞く。
- **iPhone**：「作る」の窓の上の行、カメラの左に「例文」がある。選ぶと欄に入り、キーボードを出さずに文の先頭から見せる。欄に作者の書いた文がある時だけ、入れ替えてよいかを聞く。選ばずに閉じると、開く前の状態に戻る。設定の一覧にも「例文」の頁がある。「例文を編集」は「作る」の窓を閉じてその頁を開き、欄の文は残る。

## 2027-01-02 展示（Mac・iPad・iPhone）

作者の決定により、Mac と iPad のキャンバス右下の「3D」を Web と同じ「展示」に入れ替え、iPhone の作品の頁の「展示」（原画と曲）も同じ中身にした。下の日付付きの節にある 3D の記述は、その時の記録である。

- **中身**：画面は Web の展示の部品そのものを束ねた頁（`web/src/exhibit-page/`、`npm run build:exhibit`）である。頁、登録された 3D ビューアの配布物、音の wasm（`web/static/onpu/<版>/`）を、app が独自の scheme `inku-exhibit://page/` の一つの根から出す（`ExhibitSchemeHandler`）。どの応答にも Content-Security-Policy を付け、頁も worker も外へは出ない。WebKit の保存領域は持たない（`nonPersistent`）。
- **口**：頁の先頭の説明（`web/src/exhibit-page/host.ts`）のとおり。作品は保存した欄から `Ddl3DInput.snapshot`（種は 10 進の文字列）に `svg` を足して渡す。音譜は頁が返事付きの handler で頼み、app の core の `PipelineHost.onpu` の答えを返す。鑑賞の選びは app が中身を読まずに `UserDefaults` の `exhibit.settings` へ保存し、次に開く時に渡す。端末の外へは出ない。
- **印**：`btn-exhibit`、文言は `museumLaunch`。Web の CanvasPanel と同じく、ビューアが登録されていて、表示中の作品が保存済み・ごみ箱でなく・描画中でない時に出す（`ExhibitOffer`）。開発者モードは要らない。音の出入りの途中と、絵の中の物を動かしている間は押せない。狭い幅では「聴く」と同じく「⋯」に入る。
- **iPhone の入口**：作品の頁（`PhoneWorkPage`）の上の「展示」。写しの無い build では出さない。描いている間と、指を離していない物がある間は押せない。開いた後は Mac・iPad と同じ窓の状態で、作品が替わる、描画が始まる、設定などが重なると閉じる。
- **iPhone と iPad**：頁は再生の状態を `{type:'playing', on}` で知らせ、鳴っている間（準備中を含む）は画面を消さない。一時停止・終了・失敗で戻し、描画中の分（`InkuIdleTimer` の別の持ち主）とは混ぜない。消音の指定に関わらず鳴るように、頁は `navigator.audioSession` がある時だけ `type='playback'` にする（Web の展示は変えない）。イヤホンを抜くと app が `pause()` を送る（準備中なら、鳴り始めた所で止まる）。背面へ回ると頁が一時停止し、準備中なら展示を終える（Web と同じ）。VoiceOver の 2 本指の Z で閉じる。iPhone は展示の間も横に回る。
- **画面の状態**：展示は窓の中身を全部覆う。presentation と同じ窓の状態で、その間は下の画面の操作、新規、画面の移動、取り込みの落とし、作品のメニューの命令、「聴く」を止める。始める時に「聴く」の音と開いた引き出しを閉じる。アプリが後ろに回っただけでは閉じない。
- **閉じる**：頁の「終了」（と Esc）は、画面をすぐ戻し、頁が音を落とし終えた知らせ（`closed`）を受けてから web view を捨てる（上限 3 秒）。表示中の作品が替わる、ごみ箱へ入る、描画が始まる、別の画面が開く、窓を閉じる時は、app が頁に `close()` を送る。閉じた後はフォーカスを元へ戻す。
- **失敗**：頁が 15 秒で用意できない、WebContent が終了した、頁が自分の画面を失った時は、理由、「再試行」、「戻る」を出す。
- **build**：`apple/scripts/sync-exhibit.py` が頁を束ね（`web/node_modules` が lock と違う時だけ `npm ci`）、ビューアと音の wasm と一緒に `Sources/InkuUI/Resources/exhibit/`（Git の対象外）へ写す。次のどれかがずれると build を止める：ビューアの `viewer.engineVersion` と core の描画版、頁の Onpu の版と core、`build-onpu-wasm.mjs --check-current`、`exhibit-source.mjs`。`build-macos.sh`・`build-ios.sh`・`package-macos-release.sh` は、できた app の中の写しもファイルごとに比べる。写しの無い `swift build` は通り、その app は展示の印を出さない。
- **第三者の表示**：「inku について」のライセンス一覧と Release の添付の「展示」に、展示の頁（Svelte の runtime ほか）、3D ビューア、音の wasm の通知を載せる。
- **無くなった物**：作品タブの 3D 表示（2D との切り替え、手で回す、ガラス、PNG と GLB の保存、未保存の作品の立体、3D の全画面）。展示は保存した作品だけで、動画の保存はまだ無い。core の `ddl3d_snapshot` と `ddl3d.viewMode` の保存値は残るが、値は読まない。
- **確かめ**：`swift test --package-path apple --filter ExhibitSessionTests`（開く条件、閉じ方、画面を消さない印、イヤホン抜き）、`--filter PhoneWorkPageTests`（iPhone の作品の音譜）、`swift run --package-path apple InkuAppCheck --exhibit-only`（写しと一時 DB の作品で、窓を出して無音で演奏させる。先に `python3 apple/scripts/sync-exhibit.py`）。

## 2026-12-25 macOS と iPad の画面を Web に揃える

macOS と iPad の今の画面を記す。iPhone の画面は変わらず、共有する文だけが変わる。下の日付付きの節と違う所は、この節を優先する。「macOS だけ」と書いた所のほかは、macOS と iPad の両方に当たる。

### 形とアイコン

- **アイコン**：推敲マークとその絞り込みは旗（`btn-flag`）で、印の付いた作品は塗りつぶす（`btn-flag-filled`）。宝石（`btn-refine`）は「推敲する」だけに使う。元に戻せない完全削除は専用のごみ箱、作品の ID のコピーは `#`、置き直しは置きのアイコン（`btn-placement`）。
- **左のレール**：ボタンは 30pt の四角、中のアイコンは 20pt。
- **閉じる ×**（`InkuCloseButton`）：窓と引き出しは 30pt の四角、枠なし。絵の上に浮く丸い × と、文字の付いた「閉じる」は別の形のまま。
- **数の欄**（`InkuNumberField`）：− と ＋ の間に数を打つ。Return を押すか欄を離れると値を取る。範囲の外の数と読めない文は取らず、文を残して理由を出す。空にできる欄は「保存」で取る。
- **ツールチップ**：Web と同じ名の所に、同じ文を出す。ボタンを押すと消える。

### 書きかけの確認

- 作品にも下書きにもしていない文と選択が消える操作の前に、1 回だけ聞く（`UnfinishedWriting.swift`・`OpenWork.swift`、窓は `InkuConfirmer`）。見る物は、記述、指示書、画像の来歴、バッチの記述と、選んでまだ描いていない画像・フォルダ。前後の空白だけの差、空にした欄、アプリが入れた文、描いている途中の文は書きかけに数えない。絵の中で動かして残していない物も、同じ 1 回の窓で聞く（「絵の中の物を動かす」の項）。
- 聞く操作は、別の作品を開く（履歴の帯・矢印・ライブラリ・系譜・作品のメニューは `openWorkForAuthor` を通る）、「新規作成」、デモ・バッチ・フォルダの開始と再開、記述が固定された作品の描き直し、過去のバッチの記述の読み込み。その操作で消える物だけを数える。「書き続ける」を選ぶと、作品も文も履歴の帯の位置も元のまま残る。Return と Escape は、どちらも残る方を選ぶ。
- 指示書を編集したまま記述か画像から描く時は、「編集を捨てて描く」と「指示書から描画」を選べる。画像の送信の案内や用紙の確認も出る時は、1 つの窓にまとめる。
- 描いた作品が保存されると、描く元にした欄だけがその作品の文に替わる（`RunWriting`）。ほかの欄の書きかけは残り、残った指示書は、今出ている作品の編集になる。保存する前に失敗した時と止めた時は、欄は変わらない。

### 指示書の窓と下書き

- 「指示書エディタ」と「指示書を新規作成」の窓は、変えたまま閉じる時に「捨てて閉じる」「書き続ける」「下書きを保存して閉じる」を聞く。「記述を変える」の窓は、捨てるか続けるかを聞く。
- 窓の「保存」は下書きを残す（`DdlDraftStore`）。下書きは作品ごとに 1 つ、新規に 1 つで、この端末だけに置く（`UserDefaults`、鍵は `inku.ddlEditor.draft.v1:edit:<作品の id>` と `…:new`）。作品でも履歴でもなく、作品パックにもバックアップにも入らない。次に窓を開くと下書きから始まり、その旨を出す。描けた時、編集を破棄した時、作品を完全に削除した時に消える。
- 作品の無い指示書（書きかけのまま作品が消えた時、描画が作品にならずに終わった時）は、記述のタブに専用の箱で出す（`LooseInstructionsBox`）。そこから描くと、親の無い新しい作品になる。

### iPad だけの形

- 画面のキーボードを出して入力の欄（記述、指示書、バッチ）を書いている間は、下の履歴の帯と、入力の欄の下の「次に描く条件」を畳む（`CreationView.writingOnScreen`）。キーボードを閉じると戻る。ハードウェアのキーボードでは畳まない。
- 画面全体に関わる確認（サービスやキーの削除、復元、バッチの記録の置き換えなど）は、`inkuAsk` で画面の中央の窓に出す。`confirmationDialog` は iPad では吹き出しになり、押した所から離れて出て「キャンセル」も無い。ボタンに付けた確認（「編集を破棄」）はボタンの吹き出しのまま。
- 共有の画面は、付くまで最長 10 秒待ってから、出せなかったと見なす（`InkuShareSheet`）。
- ライブラリの 2 行の右側の操作は、左側の横に全部が収まらない時、まとめて次の行へ移る（`LibraryBarRow` の `wraps`）。「次に描く条件」の用紙も同じ並べ方で、macOS でも幅が足りなければ次の行へ移る。

### 終了と窓を閉じる時（macOS だけ）

- ⌘Q、Dock の終了、ログアウト、再起動の前に、書きかけ、開いている指示書の窓の文、打ちかけの作品名、保存していない推敲の候補、動かして残していない物があれば 1 回聞く（`AppEnding`、`MacAppDelegate`）。続ける方を選ぶと、開いている窓も残り、ログアウトと再起動は取りやめになる。動かした物を残している途中も、終えると失うかもしれないので聞く。デモの間は、未保存の例文のほかは聞かない。
- 主の窓の閉じるボタンも同じことを聞く。「捨てて終了」を選ぶとアプリが終わる。聞くことが無ければ窓だけが閉じる。
- 書き出しや取り込みなど、途中で切れない窓が開いている間は終了しない。
- iPad には、アプリを離れる時の確認は無い。下書きは残る。

### 描画の後に開く作品

- 出ている作品をごみ箱へ移すか完全に削除すると、一覧の先頭の作品を開く。それで書きかけが消える時は開かず、絵だけを下げて文を残す（`displayedWorkLeft`）。描いている間に移した時は、描画の終わりに 1 回だけ決める。
- バッチのタブを離れると、最後に出ていた作品がキャンバスに残り、次の描画はその子になる（`adoptBatchWork`）。記述と次に描く条件は変えない。描画のボタンの下に「表示中の作品の子として描きます」を出す。
- 打ちかけの作品名は、打ち始めた作品に付く。
- 描いている間も、保存した作品を書き出せる。DB の復元と作品パックの取り込みの間は書き出せない（`canReadSavedWorks`）。

### 設定

- 左の並びは 4 つの群（`SettingsGroup`）：「表示」（表示と操作）、「制作」（描画デフォルト、例文、デモ、書き出し）、「接続と管理」（ChatGPT、モデル設定、DB設定、その他と、詳細を出す時の制限値）、「拡張と詳細」（詳細を出す時だけ。プラグインと未読語台帳）。iPad は最後に「inkuについて」が付く。
- バッチの再試行と画像の来歴に入れる物は「描画デフォルト」、クリップボードは「書き出し」のタブ、テーマ・表示言語・ツールチップは「表示と操作」、描画の記録は「DB設定」にある。無くなったページの名を覚えていた時は、移った先を開く。
- 数は取った時に保存する。macOS の入切はチェックボックス、少ない選択肢はラジオボタンで出す。自動バックアップの予定は、変えた項目だけをその時に保存し、ページを見ただけでは前の予定を変えない。保存できなかった時は窓で知らせる。

### 書き出しと音

- 1 作品の書き出しメニュー（`SavedWorkExportMenu`）は「PNG」「SVG」「共有カード」「行ごとのアニメーション」「そのほか」に分ける。「そのほか」は DDL、音譜、作品パック。PNG は設定のテンプレート、SVG は 4 種の形をその場で選ぶ。
- 先頭の「前回と同じ：…」は、最後にファイルを保存できた形で書き出す（`LastExport`、鍵 `inku.export.last.v1`、この端末だけ）。取りやめた時と失敗した時は覚えない。覚えた PNG のテンプレートが無くなった時は出さない。
- 「音譜（ループする WAV）」は、繰り返しの 1 周期を 48 kHz・24 bit・ステレオで書き、ループの印を入れる。一度に 1 つだけ作り、用意している間はメニューに出す。別の作品に移ると取りやめる。

### ライブラリと推敲

- ライブラリの操作は 2 行に並ぶ。幅が狭くなると、注記、見出し、アイコンの横の文字の順に外し、語は途中で切らない。効いている条件だけを塗り、「条件を解除」で全部を外す（履歴の帯にも同じボタンがある）。何も無い時は理由を出す。
- ごみ箱へ移す、空にする、完全に削除する前の確認は、件数と元に戻せるかを書き、ボタンに操作の名を出す。スター、推敲マーク、元に戻す操作が失敗した時は窓で知らせる。
- 推敲の窓（`RefinementOptionsGrid`）は、押した候補を元の作品（「対象」）の横に同じ大きさで出す。「この候補を選ぶ」で選び、矢印のボタンか左右のキーで隣の候補へ移る。文を書いている欄では、左右のキーは欄の中で働く。描画と停止のボタンは、動く欄の外に常に出る。種は、候補ごとに違う物だけを出す。

### 絵の中の物を動かす（macOS と iPad）

保存した作品の絵の中の物を、キャンバスの上で引いて動かす（`GrabSession`、`AppModel.grab` に 1 つ）。動かした結果は「この形を残す」まで保存しない。LLM は使わない。iPhone は長押しで始まる別の画面（`PhoneGrabSession`）のまま。

- **入り口**（`GrabEntrance.swift`）：絵の左下の手のボタン（`btn-grab`）、「推敲する」のメニューと系譜のメニューの「物を動かす」。履歴の帯とライブラリの右クリックのメニューには出ない。系譜から始めると、その作品をキャンバスに開いてから始まる。
- **始められない時**（`GrabBlock`）：描いている間、保存していない絵、ごみ箱の作品。理由を手のボタンのツールチップとメニューに出す。はめ込みの作品、Score 0.10 より前の作品、描いた時の条件が足りない作品、動かせる物の無い絵は、始めた後に帯で断る。
- **引く**（`GrabCanvasLayer`・`GrabPointer`）：物の選び、一緒に動く物、動ける範囲は共通 core が答える。押したまま 3pt を超えて動かすと引きになり、紙の端で止まる。
  - Mac は指した物が光り、カーソルが手の形になる。物の無い所か、Space を押しながら引くと、拡大した絵が動く。ホイールとピンチは拡大に使える。
  - iPad は押した物が光る。1 本指で物を引き、物の無い所では拡大した絵を動かす。2 本目の指を置くと引きを取りやめ、ピンチになる。
  - 引いている間は拡大を変えない。
- **帯**（`GrabBandView`）：絵の下に、直前の結果か断り、「一覧から選ぶ」「やめる」「この形を残す」を出す。一緒に動く物がある時だけ「重なる物も／これだけ」が出る。初めは「重なる物も」で、切り替えは、いちばん後に動かした物に同じ動きのまま効く。
- **一覧と 9 つの置き場**（`GrabListView`・`GrabPlace`）：物を選び、黄金分割の交点 4 つ、三分割の線 4 本、中央のどれかへ動かす。紙の端で止まる置き場はツールチップで知らせ、動かせない置き場は押せない。キャンバスの欄の幅が 760pt を超える時と、520pt を超えて高さが 480pt 未満の時は絵の右に、それより狭い時は帯の中に出る。帯の中では物を 1 行のメニューから選び、幅 440pt 以下では置き場がその下に並ぶ。
- **回数**：1 枚で 32 回まで。同じ物を続けて動かす間は 1 回と数える。
- **使えない物**：字幕、スター、旗、置き、作品のほかの操作と書き出しのボタンは隠れる。推敲、指示書エディタと指示書の箱、「構図と法則を変える」「配置を変える」、作品の展示は止まり、推敲、構図の欄の 2 つ、展示の印はツールチップで理由を言う。系譜のタブへ移っても動かした物は残り、「作品」のタブに点が付く。描画が走っている間も動かした物は残り、「この形を残す」だけが押せない。
- **Escape**：1 回に 1 つずつ、生成情報、歳時記、引いている途中の物、一覧の順に閉じるか戻し、最後に動かすのをやめる。文の欄、メニュー、別の窓の中の Escape は、その物に働く。
- **残す**：動かした物を全部入れた 1 枚を、元の作品の子として保存し、キャンバスに開く。元の作品は変わらない。失敗した時は動かした物が残り、理由を帯に出す。残している間に別の作品へ移っても保存は続き、新しい作品は開かない。それが失敗した時だけ知らせる。
- **離れる前の確認**：残していない物がある時は、「やめる」、手のボタン、Escape で元の絵に戻る前に 1 回聞く。別の作品を開く、「新規作成」、系譜の「新しい起点にする」、新しい描画の開始、⌘Q、窓を閉じる時も同じ。指示書の書きかけを残したままバッチの作品の物を動かし、記述か画像のタブへ移る時も聞く（キャンバスが書きかけの作品へ戻るため）。DB の復元では、復元の確認の窓に書き添える。捨てる方を選ぶと、動かした物を元に戻してから進む。続ける方のボタンは、動かした物だけなら「動かし続ける」、書きかけもある時は 1 つの窓にまとめて「このまま続ける」。残している途中は、アプリの中の移動では聞かず、終了と窓を閉じる時だけ聞く。

### 物を動かした作品

- 記述が固定された作品は、理由を分けて出す（`heldWords`）：指示書を編集した、絵の中の物を動かした、その両方、画像から描いた、指示書から描いた。理由は共通 core が答える（`held_by`）。記述の箱、系譜のカード、作品のメニュー、履歴の帯が同じ理由を使う。
- 系譜のカードと生成情報の派生には、動かした物と向きを出す（「椿を右へ」、2 つ以上なら「椿 ほか 2 つ」。`HandMove`）。構図の欄は、手で動かした物に「手で動かした」と添える。

## 2026-12-24 iPhone の画面

iPhone の形（`inkuPhoneLayout`）の今の画面を記す。iPad と Mac の画面は変わらない。下の日付付きの節に残る iPhone の制作の頁・下のタブ・系譜の頁・作品の「⋯」・指示書エディタの記述は、その時点の記録で、この節を優先する。操作の手順は [iPhone アプリの使い方](../manual/ja/iphone-app.md) を参照。

- **殻**（`PhoneShellView`・`PhoneHomeView`）：いつも一覧があり、設定がその上に重なる。作品・指示書・推敲・歳時記は一覧の上に積む頁（`PhoneRoute`）で、戻るボタンか左端からの払いで 1 つずつ戻る。`CreationView`・`LibraryView`・`LineageView` は iPhone では作らない。DB を復元すると一覧へ戻る。外付けキーボードなどのコマンドは、設定・ライブラリ・描画ログだけが働く（`InkuCommandAction.phone`）。
- **一覧**：2 列。同じ系列（系譜の根が同じ作品）を最新の 1 枚に重ね、2 枚以上なら枚数を出す。並びは系列の最新の時刻の新しい順（`InkuDatabase.librarySeries`、120 系列ずつ続けて読む）。絵の下は記述の先頭 2 行で、写真から描いた作品は「写真から」、ほかの記述の無い作品は指示書の初めの文。上に星（スターの絞り込み）・歳時記・設定、下に「作る」と実行の帯。星がオンの間は、星の付いた中の最新を見せ、枚数は系列の全部を数える。保存済みのまとめ方・表示形式・順序は使わず、書き換えない。長押しはスター・推敲・共有・ごみ箱へ。スターと共有は見えている 1 枚、ごみ箱は系列の全部が相手。
- **作る**：「作る」は記述の窓（`PhoneDrawSheet`）を開く。接続・キー・サインイン・モデルが足りなければ「描く準備」（`PhoneDrawGuideView`）、確かめ待ちなら確かめの窓が開く。描いている間は押せない。条件は「描くときのデフォルト」の「記述」、窓の中のカメラは「画像」を使う。iPhone の形では推敲の条件も作品の選択でなくこの既定から読む（`AppModel.usesDrawDefaults`）。自動の作品名は付けない。打った記述は窓を閉じても、停止・失敗の後も残り、送った文のまま保存できた時に空になる。
- **描かれる様子**（`PhoneDrawingWaitView`・`PhoneDrawingStory`）：「言葉（または写真）→ 節 → 指示書 → 絵」の場面の下に、段・秒・詳細の行と停止を出す。節は読み取った語句がある時だけ出る。モデルが色カタログを選ぶと（`select_description_catalog`・`select_image_catalog`）、場面の名前の下に、カタログの名前と全色の帯（`ColorCatalogBar`）を描き上がるまで出す。固定のカタログでは出さない。戻っても描画は続く。保存の後に組み上がりを再生し、触覚で知らせて作品の頁へ移る。組み上がりは複数の行をまとめた最大 8 枚を 6 秒以内で再生し、絵を押すと飛ばす。保存から 1.5 秒以内に用意できない時と「描画の動きを見せる」がオフの時は全体を一度に出す。
- **実行の帯**（`PhoneRunBandView`）：一覧・作品・推敲・設定の下に、描画と推敲の進みと停止、描き上がり、確かめ待ち、失敗と中断の理由を出す。押すと、描かれる様子・その系列のタイル・作品・確かめの窓・記述の窓へ進む。写真の失敗は同じ写真で描き直す。アプリの外では、許可があれば iOS の通知で描き上がりを知らせる。
- **確かめの窓**（`PhoneReviewSheet`）：補完の案の採用・保持、補えなかった箇所、描けない指示書の理由を出す。出口は `AppModel.finishPhoneReview` の 1 つで、通った後は次を描ける。選ばずに閉じると帯に残る。
- **作品**（`PhoneWorkPage`）：黒い地に絵と全文の記述。上に戻る・▶・展示・星、下に指示書・推敲・共有。Score の版の注記は絵の下に出す。指示書の題と同じ語句には下線を引き、押すとその段を開く。絵の上では、左右の払いで開いた時の順に系列を移り、下への払いで閉じ、ピンチで拡大し、1 回押すと絵だけになり、長押しで物を掴む。横向きも絵だけになる。横に回るのはこの頁と描かれる様子だけ。共有は保存した作品の共有カードを iOS の共有シートへ渡す。描いている間もスターと共有は使える。
- **物を動かす**（`PhoneGrabSession`・`PhoneGrabSurface`・`PhoneGrabBand`、host は `WorkGrab.swift`）：作品の頁で絵を長押しすると、指の下の物を掴む。物の選び・一緒に動く物・動ける範囲は core の `grab_map` が答え（指の届く範囲は 14 pt）、動かした指示書と Score は `shift`、掴んでいる間の絵は `render_saved_layers` の 3 枚から作る。
  - **身振り**：長押しとその後の動きを 1 つの身振り（`PhoneGrabRecognizer`）で受ける。掴んだ物は形に沿って光り、3 枚が揃うまでは元の絵の上で四角の枠だけが動く。紙の端で止まる。指を離すと、動かした後の Score で 3 枚を描き直す（紙の端で切れていた所も、動かした後の形になる）。描き直す間は前の絵を出したままにし、細かい絵が揃ってから替える。拡大中も掴める。押している間は拡大と送りを止め、帯が出ている間は系列の送り・下への払い・1 回押しも止める。
  - **帯**：指を離すと絵の下に「やめる」「この形を残す」を出し、一緒に動く物がある時だけ「重なる物も／これだけ」も出す。初めは「重なる物も」で、切り替えはいちばん後に掴んだ物に、同じ動きの量のまま効く。帯がある間は ▶・展示・星・指示書・推敲・共有を押せない。続けて別の物を掴むと動きが重なり、同じ物を続けて掴むと 1 つの動きにまとまる。
  - **下書き**（`GrabDraft`）：動かした指示書と Score と動きの一覧をメモリにだけ持つ。「やめる」・戻る・左端からの払いで捨て、確かめずに保存してある絵へ戻す。帯が出ている間は、記述の下線を含め、別の頁への道を押せない。
  - **保存**：「この形を残す」は全部の動きを 1 つの作品として系列に足し、その作品へ替わる。道は色・てざわりの推敲と同じ `SavedScoreReplayPlan` で、provider へは何も送らない。種類は `layout_change`、辺の metadata は `moves`。記述・色カタログと色の表・紙・描画と構図の種・筆致制限の有無・モデルの記録は親から引き継ぎ、構図の記録（`description_ddl`）は写さない。写真から描いた作品でなければ記述固定になり、推敲は色とてざわりだけになる。絵は今の描画エンジンで描くので、古い版で描いた作品では、掴んだ時から今の描き方で見える。
  - **断り**：動かせる物が無い所（「ここに動かせる物はありません。」）、はめ込みの作品（「別の紙にはめ込んだ作品では、物を動かせません。」）、保存条件の無い作品（「この作品では、物を動かせません。」）では、長押しすると理由を絵の下端に 2.5 秒だけ重ねて出す。描いている間・ごみ箱の作品・横向き・絵だけの全面では掴めない（帯が出ている間に横に回すと、帯は残る）。置けない所（`undrawable`・`no_numeric_place`）では物を戻して「そこには置けません。」、同じ所（`unchanged`）では「もうそこにあります。」、ほかの失敗は理由を帯に出す。保存に失敗しても帯と下書きは残る。
  - **VoiceOver**：絵のアクション「物を動かす」が、物の一覧（節の題、無ければ指示書の文）と 9 つの置き場の一覧を順に開く。置くと同じ帯が出る。帯の断りは読み上げる。
- **▶**（`PhoneDrawingReplayView`）：保存した記録だけから場面を約 10 秒で再生し、何も送らない。記録の無い場面は省く。押すと絵へ進む。「描画の動きを見せる」がオフか OS の「視差効果を減らす」がオンの時は、動きなしで場面を替える。
- **展示**：Web と同じ立体の展示を開く（「展示」の節）。描いている間は開けない。立体にできない作品と音譜を作れない作品の扱いは、頁に任せる。
- **指示書**（`PhoneInstructionsView`）：全面で読むだけ。題を大きく、数を薄く、歳時記の語を色で出し、語を押すと図と説明の窓が開く。上の本のアイコンは歳時記へ進む。
- **歳時記**（`SaijikiView` の `page`）：分類ごとに語を大きく並べ、押すと図と説明の窓が開く。有効なプラグインの語も出す。
- **推敲**（`PhoneSeriesView`・`PhoneSeriesRun`）：系列のごみ箱以外の全作品を 2 列で、元の作品から古い順に並べる。札は変えた要素（`LineageChange` のアイコンと `LineageView.operation` の語。配色も「色」）。押すと作品、長押しで色・てざわり・構図・言葉・モデルを変える項目と、スター・ごみ箱へ（その 1 枚）。
  - 色とてざわりは窓を出さずに 3 枚を 1 枚ずつ描く。色は、系列でまだ使っていない色カタログと、この作品の子でまだ使っていない配色を候補にし、系列の作品とも互いにも色が離れた物から選ぶ（描かずに core の `saved_variants.color_choice` で比べる。候補を集めるのは `PhoneSeriesRun`）。両方の候補があれば両方から 1 枚以上選ぶ。てざわりは、この作品の子でまだ使っていない、作品全体を 1 つにする道具。選びは保存した記録で決まるので、再起動の後も続きから出る。
  - 構図・言葉・モデルは、記述を読み直せる作品にだけ出す。構図は画の型・主の法則・命題のどれかで 1 枚か 4 枚、言葉は 1 枚、モデルは 4 つまで。構図と言葉の窓の始めのモデルは「描くときのデフォルト」の物。
  - どの候補も描けた時に系列へ保存し、画面を離れても続ける。停止や一部の失敗では、保存した分が残る。失敗した札は理由を出す。
- **ごみ箱**：確かめの窓を出さずに移し、約 5 秒「元に戻す」を出す。戻すのは今移した分だけ。一覧は無く、設定の「データ」で枚数を見て「全部戻す」「空にする…」を選ぶ。空にする時は確かめる。
- **設定**（`SettingsSection.phone`）：テーマと言語、「文字の大きさと描画の動き」「描くときのデフォルト」（記述と画像）「モデル設定」「ChatGPT でサインイン」「共有カードと電子透かし」「データ」「inkuについて」、Build。「データ」にはごみ箱、作品パックの取り込みと全作品の書き出し、描画ログ、DB のバックアップと復元を置く。UI モードと表示モードは無く、出さない設定の保存値は残す。
- **読み上げ**：一覧のタイルは枚数・「スター」・言葉、推敲のタイルは「スター」・変えた要素を読む。枚数は英語の札では数だけだが、読みは「2 works」。▶ と展示の間、下の作品の頁は読み上げに出さない。隠すのは `accessibilityHiddenWhile` で、`accessibilityHidden(false)` を外側に置かない（内側で隠した物まで読み上げに出る）。
- **初めの描き方**：描くときのデフォルトを一度も保存していない iPhone は、記述を「言葉で描く」・ChatGPT の Terra 6.1 で始める。サインインの後に既定のモデルを使えなければ、一覧にあるモデルへ替えて保存する。使える既定は変えない。
- **iPhone に無い物**：指示書の編集と新規、「配置を変える」（配置の画面と置きの印）、支持体と写生の推敲、検索とほかの絞り込み、系譜の全体図、奥書、生成情報、コメント、作品名、詞書、3D、画像ファイルからの描画、バッチとデモ、SVG・PNG・アニメーションの書き出し。どれも Mac と iPad にあり、保存した値は変えない。

## 2026-12-22 製図ペン

歳時記 v5 の製図ペンを macOS・iOS の語と説明図に含め、Web の日英診断を同梱する。描画の上限画面は道具ごとの 1 痕のバイト数の最小と最大で幅を計算する。DDL 48、DDL engine 98、Score 0.32.0、render engine 134、音譜 18 に追随する。保存作品の文書・楽譜・絵は変更しない。

## Score の版の注記

描画結果の `render_warnings` は診断の一覧に残す。`newer_score_version` と `unsupported_score_version` は絵の近くに閉じない注記も表示する。iPhone の作品の頁では、保存した診断から注記を取り、絵のすぐ下、記述の上に出す。iPad と Mac は診断の上に出す。`score_version_mismatch` は診断の一覧だけに表示する。文言は Web の日英の文を使う。

## 詞書と置きのキャンバス操作

キャンバスとプレゼンテーションの詞書ボタンは、非表示から横書きを表示し、日本語を含む記述では次に縦書き、次に非表示へ切り替える。縦書きを使わない記述では横書きの次に非表示へ切り替える。ボタンの形と次の操作の文言は Web に揃える。位置の言葉または回転の印がある作品では、キャンバス左下の「置きを見せる／隠す」で印を切り替える。

## 2026-12-16 位置の書き方

「描くときのデフォルト」の「記述」と「記述のバッチ」で「位置の書き方」を別々に選ぶ。「言葉と数」（`words`）と「数だけ」（`numbers`）があり、未設定の項は以前からの利用者も「言葉と数」になる。設定を保存すると、描く画面の今の選択のうち「位置の書き方」だけを各タブの保存値に替える。描く画面では選ばない。

「言葉で描く」で指示書を書く時だけ、親の有無によらず今の設定を manifest に渡す。バッチは開始時に固定し、再開時は保存した構成を使う。方式のない旧バッチを再開すると、これから言葉で描く作品には「数だけ」と記録する。バッチ画面からでも、推敲・記述の編集・写生の切り替えで一作ずつ描く子には「記述」の設定を使う。作品情報、表示中の作品の条件、系譜は、言葉で描いた作品の保存文脈にある `config.description_ddl.placement` の有効な値だけを表示する。作品パックも同じ文脈を使い、DB の列は増やさない。

## 2026-12-16 引用符のない範囲の置き

- 指示書の箱とエディタは `placement_states` の札と pending を使う。引用符のない範囲の名は、表との一致にかかわらず「場所」の色を付ける。英語の冠詞は名に含めない。表の名と数が一致する時だけ点線と畳みを出す。名前があれば控えのない旧作でも印を動かせる。結び直しと明示の置き直しができる。数だけの範囲は従来の枠の予覧だけを出す。
- 控えのある範囲の言葉だけを直すと「言葉を直した」を出す。「描画する」を押すと、描画モデルが言葉と括弧を保って数を書き直す。通常の穴もあれば、その補完の案を承認した後に置き手に頼む。数も直した場合は「言葉から離れた」を優先し、自動では送らない。
- 旧作の `completion_ranges` は読み込みに使う。新しい控えは `placement_record` にだけ書く。旧欄しか持たない作品で、新しい実行を伴わない子を作る時と作品パックに書き出す時は、core が旧欄をそのまま写す。既存のパックの原本は変えない。`range_words_not_kept` は過去の記録の表示だけに使う。AppCheck の `--completion-ranges-only` は補完の承認、保存、再読、言葉の変更、置き手の一回の送信、子と作品パックを模擬応答で照合する。

## 指示書の置きと配置の選び直し

指示書で点線の言葉（引用付きの句または範囲の名）を押すと数が開き、同じ言葉をもう一度押すか句の外を押すと畳まれ、別の点線の言葉を押すとその句に切り替わる。

引用付きの句は共通の core が返した原文の範囲を使って畳み、言葉には点線を引く。引用の中の歳時記語には色を付けない。「置きを見せる」の印を動かした時、結び直した時、法則に合わせ直した時は、返った指示書と置きの控えを一緒に下書きに反映する。印は保存する画に含めない。状態と印の札は句の末に表示し、選択中と変換中は隠す。札は原文やコピーに含めない。句ごとの操作は編集欄の下に残す。作品編集メニューにも、選んだ句と全ての句の操作を出す。平行移動は指に合わせて印を動かし、離した時に指示書を書き換える。設定付きの照会は打鍵が 140 ms 止まってから主スレッド外で行う。引用符のない名付きの範囲も、置きの控えがあれば言葉だけを直した時に置き手に頼む。

新規の指示書と指示書の編集では、まだ置いていない句や言葉を直した句を置き手に頼む時に編集欄の下に「LLM を呼びます」とモデルの表示名、件数を示す。画像の作品の「見比べる前の指示書」にも、置き手が必要なら「この指示書で子を描く」の上に同じ知らせを出す。「描画する」を押すと、置き手の呼び出しを確認する窓を挟まずに描画を始める。数字だけの変更、設定だけの描き直し、配置の候補作成では置き手を呼ばない。保存作品の句の操作列または作品編集メニューから「置き直す」を選ぶと、「LLM を呼びます」とモデルの表示名を示す。確認画面で「置き直す」を押した時だけ指定した句または全句を描画モデルに頼み、採用できた時だけ「置き直し」の子に対象と変更前後のモデルを記録する。

「配置を変える」は親の控えを渡し、候補ごとに返った控えを指示書とともに保存する。構図が置いた記録がある場合に選び直しに失敗したら、理由を示して描画を止める。

## 歳時記 v5 と DB v20

macOS・iOS・iPadOS は歳時記 v5（82語）を使う。見本、語の強調、部類の名とアイコンは現行の語に合わせる。「どう置くか」の関係は鏡写しだけである。

DB v20 は検証した写しを取ってから、保存作品の指示書・定義・参照・分岐の控えを共通 core で移す。控えのない旧 DB の本文は v4 として扱う。変換結果の区分、理由、対象の UTF-8 バイト位置を保存する。原文保持や読み捨ても処理済みとする。失敗時は完了印も含めてロールバックする。下書き、保存 SVG、Score、種、実行記録を変えない。旧版のアプリは v20 の DB を開けない。

作品パックでは履歴の `migration_placement` に対象の言葉、消費の有無、種を替えて描き直せる印を保つ。記述を読み直さない子にも引き継ぐ。従来の作品に移行で位置の句が生じても、`legacy_redraw` があれば「配置を変える」で種を替えられる。移行で生じた空の句の自動送信は一度だけ。送信開始の記録と同じ取引で親の印を消費済みにし、子にも引き継ぐ。

## 開発者モード

設定の Build 表示を7回押すと開発者モードのスイッチが現れる。スイッチの設定は端末に残り、有効な間は常にスイッチを表示する。環境変数 `INKU_DEVELOPER_MODE` またはスイッチのどちらかが有効なら開発者モードとなり、環境変数で有効な時はスイッチを変更できない。切り替えは再起動なしで反映する。提供元とのやり取りの記録設定は残すが、開発者モードが無効の間は記録しない。

## 保存作品の音譜

「聴く」は、開発者モードでなくても作品操作に出る。保存した作品の Score・DDL と描き直しの条件から共通 core が音譜を作る。未保存・ごみ箱の作品と、描画中の新規再生は対象外。Mac と iPad はキャンバスの作品操作で流す。iPhone には「聴く」の単独のボタンは無く、作品の頁の「展示」が曲を流す。立体の「展示」の音は頁の中の別の音である（2027-01-02 の節）。Mac の「作品」メニューにも出る。キーボードショートカットは無い。「Inku について」はアプリ自身の core の Onpu engine ver. を表示する。

合成は 48 kHz のステレオで、出力機器の周波数への変換は AVAudioEngine が行う。再生は 2 秒かけて立ち上がり、「止める」でフェードする。作品の切替、バックグラウンド移行、音声割り込み、出力経路・エンジン構成の変更時は直ちに止まり、自動では再開しない。iOS はマナーモードでも鳴る。

## 2026-12-09 extra-v6 のアイコンを SF Symbol の代わりに置く（Web v2.15.553 / Build 1629）

デザインの extra-v6（`extra-icons-manifest.json` 2026-12-09-extra-v6：ボタン 6 種と系譜の変化の札 10 種）が product 31c520665 で Web の `inkuIconShapes.ts` に入り、`sync-inku-icons.py` で `InkuIconShapes.swift` を作り直した（16 の格子に 105 形、22 の格子に 17 形）。SF Symbol が立っていた所にこれらを描く。Mac・iPad・iPhone で共有する画面は同じく変わる。

- メニューの項目と、Mac も出す画面の `Menu` の見出しは `InkuMenuIcon` の template 画像（今のメニューの項目と同じ。Mac のメニューに `Canvas` を描かせない）。iPhone だけの画面と、ふつうのボタンは `InkuIcon`。
- ⋯：`btn-more`。ライブラリのごみ箱の「⋯」と作品ごとの「⋯」（リスト・格子・タイル・プレビューの行）、系譜のカードの「⋯」、狭いキャンバスの「⋯」、Mac と iPad の生成条件の詳細のボタン。系譜の全体図の「打ち切った」印（`LineageView`、グラフを打ち切った時の `ellipsis.circle`）はメニューではないので残す。
- 書き出し：`btn-export`。系譜の「書き出す」（`LineageView.exportButton`。Mac と iPad の帯の組）、ライブラリの作品のメニューの「書き出す」、キャンバスの書き出しのメニュー（`SavedWorkExportMenu` の `symbolOnly`）。
- 全画面：`btn-presentation`。キャンバスのボタン。
- 詞書：`btn-caption`。キャンバスの詞書の切り替え（`CreationControls`）と、プレゼンテーションの詞書の切り替え。
- 系譜の札：下の「系譜の札」の節。`LineageChange.icon` は `InkuIconName` を返し、起点は `LineageChange.originIcon`（`change-origin`。11 pt の「起点」の横で 0.75 倍）。`btn-refine` はどの種類にも当てない。
- 確かめ：`InkuIconShapesTests`（105 と 17 の名が Web の ts と一致、塗りの漏斗と 3 点、解釈の薄い 2 つ目の吹き出し、まとまりの手の薄い破線の枠）と `LineageChangeTests`。

## 2026-12-09 系譜の札と作品のメニュー

iPhone の推敲の頁（`PhoneSeriesView`）は次のアイコンを札に使う。作品ごとのメニューは Mac と iPad の系譜のカードにある。

- アイコン（`LineageChange.icon`）：推敲のメニューの操作が書く種類は、その操作のアイコン（Web の `WorkActionMenu.svelte` の `ACTION_ICON`）。色 `color-catalog`、配色 `label-color-scheme`、支持体 `menu-ground`、てざわり `menu-tool`、配置 `btn-change-layout`、DDL編集 `btn-ddl-editor`、記述編集 `tab-describe`、構図と法則 `btn-change-comp`、写生の有無 `sketch`、モデル `drawing-model`。ほかに Inku のアイコンが当たる物は、再描画 `btn-replay-ddl`、キャンバス変更 `canvas`、法則 `label-laws`。残りの種類はデザインの変化の札（extra-v6。上の節）：解釈 `change-reinterpretation`、タッチ `menu-tool`（てざわりと同じ筆）、言語 `change-language`、はめ込み `change-canvas-fit`、まとまりの手 `change-chunk-move`、描画エンジン `change-render-engine`、シード `change-seed`、連歌 `change-renga`、変奏（旧） `change-variation`、それ以外の種類 `change-unknown`。起点は `change-origin`。
- 作品ごとのメニューは `LineageNodeMenu`（中心に表示・起点・親・子の節点・保存情報とコメント・大きく見る・生成情報・制作で編集・推敲・書き出す・選択・スター・推敲の印・ハッシュのコピー・ごみ箱へ／戻す）。

## 2026-12-09 詞書の設定と生成情報の JSON

- 設定の「表示と操作」の詞書の節（`captionPositionSettings`、見出しは今までどおり `settingsCaptionPosition`）：先頭に「作品に詞書きを表示」と「縦書き」の切り替えを足し、その後に表示位置の説明と選びを置く。`.native`（iOS補助・macOS補助）の頁の同じ 2 つは外した。値は今までどおり `interface.json` の `captionVisible`・`captionVertical`・`captionPosition`。Mac と iPad で同じ。iPhone の設定には出さない。Mac・iPad のキャンバスの上の詞書のボタンは変えない。
- 生成情報の JSON タブ（`CreationWorkInfoView.score`）：iOS で長い Score が空になっていた。原因は、Score の全文を 1 つの選べる `Text` にして 2 方向の `ScrollView` に置いていたこと。iPhone のシミュレータで、本番の写しの最も長い Score と同じ長さ（整形して 5,531 行）の作品では、本文の `Text` が 576.7 × 118,298 pt（3 倍の画素で約 1,730 × 354,900）になり、iOS は何も描かなかった。同じ高さで細い行番号の列は描かれた。695 行（14,861 pt）と短い作品は描かれた。iOS（今は iPad だけが使う）は `ScoreLinesView` で 40 行ずつの塊（`ScoreDisplay.blockLines`。塊の行番号と色付けした行）を `LazyVStack` に並べ、画面の近くの塊だけを描く。40 で割り切れない時の端数の塊は先頭に置き（`ScoreDisplay.blockRanges`。5,531 行なら 11 行、その後に 40 行が 138）、`LazyVStack` の外に出す。lazy の中は全て同じ高さの塊になり、見積りが全体の高さに合う。端数の塊が lazy の中の最後にあった時は、そこに来るまで 40 行の高さと見積もられ、末尾の行の下に約 390 pt の空白が残った（12-09 の再確かめ。短い作品は全ての塊が並ぶので出ない）。端数の塊を lazy の中の先頭に置くと、逆に見積りが短くなり、最後の 2 行に届かなかった（シミュレータで測った）。末尾の 12 のうち 8 は lazy の外に置き、lazy の中の塊の下は全て 4 にそろえた（スクロールバーのつまみの位置が表示中の行の割合と合い、つまみを引くと 5,531 行目まで行く。シミュレータで確かめた）。行の幅は最も桁の多い行（CJK などの広い字は 2 と数える、`ScoreDisplay.widestLine`）を隠して 1 度置いて決める。塊の中は `lineSpacing(4)`、塊の下は 4、両端は 12 で、Mac の `lineSpacing(4)` と `padding(12)` に合わせた。行番号の列は文の上に重ね、`onScrollGeometryChange` で読んだ横の送りの分だけ動かして左端に留める（下地は `panel` に `bg2`。`bg2` だけでは下を通る文が透ける）。色付けは `JSONHighlight.attributedLine`（全文の色付けと同じ字の範囲・色）。長押しの選びは塊ごとになり、全文は上の「コピー」で取る。Mac は今までどおり 1 つの `Text`（コードは `#else` の同じ物）。
  - 生成情報のコピーのボタン（JSON・プロンプト・UUID・rh）が iOS で何もしなかった（`InkuPasteboard.copy(text:includingIOS: false)`）のを、iOS でも `UIPasteboard` に書くようにした。塊ごとの描画で長押しの選びが塊になるので、全文を取る道として要る。
  - コピーした後の知らせは Web の `.prompt-copy-btn.copied`（OutputTabsContent.svelte）に揃えた：1.2 秒、名は `promptCopied`（「コピーしました」）、字とアイコンが緑（明 #2f6f45・暗 #86d8a4）、下地が薄い緑（rgb 47,111,69 の 8 %・28 %）、角 4（`InkuCopyLabel`）。生成情報の全てのコピーのボタンで同じ。
- 確かめ：`PhoneUIPolishTests`（指示書の名の言語、詞書の 3 つの値の `interface.json` の往復）、`ScoreDisplayTests.testScoreBlocksMatchTheWholeColouring`（塊の色付けをつなぐと全文の色付けと同じ、塊の行番号、最も広い行）・`testTheLastBlockIsFullAndTheShortOneComesFirst`（端数の塊が先頭で最後の塊が 40 行）、iPhone 18 Pro のシミュレータの画（新しく作った作品パックの 695 行と 5,531 行の Score の作品で、直す前と後、つまみで末尾まで、横に送った時の行番号、ごみ箱の作品の生成情報、コピーの後）、macOS と iOS の Debug build、docs-gate。

## 2026-12-09 provider の HTTP の失敗の状態と断りの文を core に渡す（I-759）

Server の `pipeline_provider.py`（`http_failure_message`、product `cacf1b7b3`）に揃えた。計画は internal の swift-task の i759-http-failure-20261209。

- パイプラインの段の送り（`URLSessionProviderTransport.performAttempt`）が HTTP の 2xx 以外で断られた時、`provider_failed` に `http_status`（100〜599 で 2xx でない時だけ）と `http_message`（空でない時だけ）を足す。core は段が fallback で終わった時に、この 2 つを `run_finished.facts` に残す。
- 文（`ProviderHTTPFailureMessage`）：本文が JSON の object なら `error.message`（`error` が文字列ならそれ、無ければ `message`）、無ければ本文のまま。この送りで使った鍵（長い順）、`Bearer`・`Basic` の値、query の `key`・`api_key`・`apikey`・`access_token`、`sk`・`key`・`AIza` で始まる鍵の形の語を `***` に伏せ、前後の空白を落とし、Unicode のスカラー値で 1,000 個までに切る（core の `chars().take(1000)` と同じ数え方）。
- 画像の効果（core の `image_effects`）の送りは、断りの文が入力の画を映しうるので `http_status` だけを渡す。通信の失敗・時間切れ・成功には付けない。ChatGPT の個人プランの道と補助の送り、観測の記録（`ProviderSecretRedactor`・240 字の診断）は変えない。
- 確かめ：`ProviderHTTPFailureChecks`（文字の送りの 401、JSON でない本文の伏せ、1,000 個の切り、画像の送り、通信の失敗と成功、core を通した題の段の fallback の `run_finished.facts`）、docs-gate、macOS と iOS の Debug build。

## 2026-12-08 制作の欄から描いた作品の派生の種類（I-736）

Web の `derivation.ts` の `submitDerivationKind` と、その呼び元 `features/work/state.svelte.ts` の `submit` に揃えた。計画は internal の swift-task の i736-derivation-kind-20261208。

- 判定：制作の欄の記述から描く時（`generate(parentWorkID:fork:)`）の派生の種類は `DescriptionDrawDerivation.kind` で決める。親が無ければ `new`、記述を固めた作品からの描き直し（fork）は `description_edit`、記述が表示中の作品の `source_text`（無ければ `input`）と違えば `description_edit`、同じなら `replay`（「再描画」）。前は親があれば常に `description_edit` だった。比べは前後の空白だけを落とす（`DescriptionLabels.descriptionWhitespace`。Web の `trimBatchWhitespace` と同じ字の集合）。Apple にはキャンバスの縦横比の変更を派生として運ぶ道が無く、写生の粒度もこの欄から送らないので、`canvas_aspect_change`・`sketch_grain_change` の段は無い。DDL の欄・画像の欄は変えない。親の決め方（表示中の作品）も変えない。
- 自分の構図の記録：`CompositionRecords.ownRecord` は、`replay` の子の記録を、DDL が親と同じ時（保存した Score の再描画。文脈ごと写す）だけ写しとして捨てる。DDL が違えば自分の記録とする（core の `Reads::ByDdl`、`walk` と同じ比べ。空白で切って 1 つの空白でつなぐ）。Server は種類によらず自分の `description_ddl.composition` を出すので、その形に揃う。一覧・予備の道・描いている途中の候補の全てで親の DDL を渡す。
- 画像の記録：記述の描画は、親の `image_ddl`・`image_provenance` を受け継がない（Server の `start` が記述でない描画にだけ写すのと同じ。`PipelineHost.inheritedImage`）。core は `replay` の子にこの 2 つを渡すため、前の `description_edit` と同じ記録にするのに要る。DDL の欄の描画の受け継ぎは変えない。
- 保存済みの作品は書き換えない。DDL が親と違う既存の `replay` の子は、次に開いた時から自分の構図が出る。
- 確かめ：`DescriptionDrawDerivationTests`（Web の表の全ての段と前後の空白）、`CompositionUpdateTests` の `testReplayRecordIsCopiedOnlyWithTheParentsDDL`・`testDescriptionDrawTakesNoInheritedImage`、docs-gate、macOS と iOS の Debug build。

## 2026-12-08 作品名と命題の行の開閉と、開閉の記憶（Web v2.15.532 / Build 1608）

Web の `CanvasPanel.svelte` の `.work-header-toggle`（1c8aed426）に揃えた。計画は internal の swift-task の work-header-toggle-20261208。

- ボタン 1 つで、作品タブの作品名の行（`WorkTitleLine`）と命題の行（`CompositionThesisLine`）を一緒に仕舞う・出す。アイコンは履歴帯の開閉と同じ（開いている時 `history-collapse`、仕舞っている時 `history-expand`）、押す面も同じ 28 × 24（`LibraryGhostButtonStyle`、横の余白 0）。読み上げの名と吹き出しは Web の `workHeaderCollapse`「作品名と命題を仕舞う」／`workHeaderExpand`「作品名と命題を表示」。
- macOS・iPad：タブの行（`CreationView` の `tabsRow`）の 1 段目の最後。広い時は条件の帯の右（間 8）、狭い時・コンパクトの時は条件が下の段へ落ちてもタブの行の右端に残る。ボタンは作品タブの時だけ出し、作品が無くても出す（Web と同じ）。仕舞うと 2 行の分だけキャンバスが広がる。系譜タブの命題の行は開閉に関わらず今のまま出す（Web は系譜タブに 2 行が無い。系譜タブで消すのは範囲の外）。
- 覚える：`DisplayPreferences` の `workHeaderCollapsed`（Web `inku-work-header-collapsed`）と `historyStripCollapsed`（Web `inku-history-strip-collapsed`）を `interface.json` に書く。無い・`nil` は開く。端末ごとに 1 つで、作品ごとではない。再起動しても別の作品を開いても保つ。履歴帯（`HistoryStripView`、macOS・iPad だけ）の開閉は部品の中の `@State` だったのをこの値に替えた（前は起動し直すと開いていた）。
- 文言：`ui-reference.json` を `export-web-reference.mjs` で Web Build 1608（product 575c5e968）から書き出し直した（前は Build 1604）。増えた鍵は `workHeaderCollapse`・`workHeaderExpand` と、その間に Web に入った絞り込みを外した知らせの語（`historyClearedFilter*` の 5 鍵と書式 `historyFiltersClearedNotice`。Swift はまだ使わない）。`historyStarredFilterClearedNotice`・`historyForRevisionFilterClearedNotice` は Web から消えた（Swift は使っていない）。
- 吹き出しの表（`TooltipParityTable`）：`CanvasPanel.svelte:819` の行を足した（ライブラリのモデルの絞り込みの 2 行と合わせ 209 箇所、等しい 198、除く 11）。CanvasPanel の `web:` の行、HistoryStrip の `text.full`（366→368）、モデルの絞り込みの 2 行（HistoryManager 1099→1101、HistoryStrip 273→275）は product 575c5e968 の行に直した。
- 確かめ：`PanelFoldPreferenceTests`（古い `interface.json` は 2 つとも開く、2 つの値が別々に次の起動で戻る）、AppCheck `--tooltips-leftovers-only`、docs-gate、macOS の Release build と iOS の Debug build。

## 2026-12-08 ライブラリのモデルの絞り込み（I-773、Web v2.15.527 / Build 1603）

Web の `LibraryModelFilterSelect.svelte`・`features/library/model-filter.ts` と Server の `persistence/model_filter.py` に揃え、ライブラリと履歴帯にモデルの絞り込みを足した。決まりは internal の swift の計画（library-model-filter-20261208）。

- 一致：作品の `stage1_model` か `stage2_model` の前後の ` \t\r\n` を除いた値が、選んだ値のどれかと同じ。「モデルの記録なし」は両方が null か空。値と記録なしは OR、スター・推敲・検索とは AND。比べは SQL の `coalesce(trim(列, ' ' || char(9) || char(13) || char(10)), '')`（`LibraryModelFilter.valueSQL`）で、集計と絞り込みに同じ式を使う。Swift の側の空白も同じ 4 字（`LibraryModelFilter.blank`）。
- 問い合わせ：`LibraryQuery.modelFilter`（`LibraryModelFilter`：`models`・`unrecorded`。値は空白を除き、空と重複を落とし、コードユニット順に並べる）。`InkuDatabase.libraryFilter` の推敲の隣、canvas の分岐の前に足すので、時系列・系譜のグループと中身・記述ごと・位置合わせ・通常の検索・canvas の検索（履歴帯）の全てに効く。
- 集計：`InkuDatabase.libraryModelCounts()`（Server の `HistoryModelCounter.model_counts` の数え方）。ごみ箱を除く作品で、列ごとに値を出して UNION（1 作品が同じ値を両方に持てば 1 回、2 つの値を持てば両方に 1）。件数はほかの絞り込みに左右されない。記録なしは両方が空の作品の数。
- 候補：`LibraryModelFilterChoice.choices`（Web の `modelFilterChoices`）。同じ表示名（`ModelNaming.displayName`＝core の `resolve_display`。空なら値そのもの）に解ける値を 1 つにまとめ、件数の多い順、同数は表示名の UTF-16 のコードユニット順、記録なしは 1 件以上ある時だけ最後。まとめた候補で 1 作品を 2 回数える偏りは Web と同じに残す。選んだ候補が一覧に無い時は件数 0 で末尾に足す（`shown`）。
- 状態：`LibraryModel.modelFilter`（選んだ候補。値が変わると `changedFilter()`）。保存しない。ライブラリ（`AppModel.library`）と履歴帯（`HistoryModel.library`）はそれぞれの `LibraryModel` が持つ（スター・推敲と同じ）。候補の件数 `modelCounts` は、ライブラリの版（`libraryVersion`）が前の読みから動いた時に、一覧を読むたび・メニューが出た時・ポインタが乗った時に読み直す。
- 部品：`LibraryModelFilterMenu`（`Views/LibraryModelFilterMenu.swift`）。Web の `<select>` に当たり、閉じた面は選んだ項の文（件数つき）を出し、絞り込み中は隣の絞り込みボタンと同じ選択の面（`LibraryGhostSurface(active:)`）。中は `Picker`（先頭「すべてのモデル」、候補は `historyModelFilterChoice`、件数は en-US の桁区切り）。読み上げの名は `historyModelFilterLabel`。吹き出しは `tooltipHistoryModelFilter`。
  - macOS・iPad のライブラリ：推敲マークのみの後（`LibraryView`）。履歴帯：同じ位置（`HistoryStripView`）。iPhone には出さない。
  - 絞り込みが掛かっているかの判定（ライブラリの空の表示・「検索条件を解除」、履歴帯の `filtered`）にモデルの絞り込みも入れた。
- 文言：Web の `historyModelFilterLabel`・`historyModelFilterAll`・`historyModelFilterChoice`・`tooltipHistoryModelFilter` を `apple/scripts/export-web-reference.mjs` で `ui-reference.json` に書き出した（Web product 3364bca1e。同じ書き出しで `settingsModelCostFree` も入った）。記録なしは既存の `historyDescriptionModelNoRecord`。吹き出しの表（`TooltipParityTable`）に HistoryManager.svelte:1099 と HistoryStrip.svelte:273 の 2 行を足し、208 か所になった。
- 確かめ：`LibraryModelFilterTests`（空白・重複、集計、畳みと並び、記録なし、コードユニット順、選んだ候補の件数 0、スター・検索・ごみ箱との AND、canvas の検索、位置合わせ、系譜）、AppCheck の `--tooltips-leftovers-only`。

## 2026-12-07 描いた端末と build 番号・DB v19（段 3）

Server の段 1（v2.15.521 / Build 1597）・Android の段 2 に揃え、作品に描いた端末と build 番号を残す。正本の決まりは internal の Server の計画（draw-platform-build-20261207）。

- DB v19（`migration-v19.sql`）は null 可の TEXT 列 `history.render_platform`・`history.render_build_number` を足す。identifier は `swift-v19-render-platform-build`。新しい build が開いた DB を古い build は開けない。契約の `hosts.swift` は版 19・`swift-schema-v19.json`・2 列の対応を持つ。
- 値：端末の名は `RenderPlatform.current`（macOS は `apple-macos`、iPhone・iPad は `apple-ios`。作品パックの header の `producer.host` と同じ綴り）、build は今のアプリの `CFBundleVersion`（文字列。無ければ NULL、空文字は書かない）。対で読む。
- 書く所：描く道（`SavedRowFacts` で作った行）、replay 系の道（`previewSavedScoreReplay`。replay・色替え・紙合わせ・地・タッチ・catalog_change）と `generateRetained` の 3 か所で `SavedWork.recordRenderHost()` を呼ぶ。後の 2 つは親の行を写して子を作るので、書かないと子が親の値を継ぐ。`host_options` には入れず、保存済みの文脈の bytes・digest は変わらない（replay の子の文脈の provenance は親のまま）。
- 埋め戻し（`RenderPlatformBackfill`、v19 の段の中で 1 回だけ、報告は `-v19.json`）：この DB の `effect_acknowledgements` の文脈に `performance.host.presentation.provenance.build` がある作品に、その build とこの端末の名を書く。`lineage_edges.derivation_kind` が replay・catalog_change・color_arrangement_change・ground_change・tool_change・canvas_fit の子は、文脈の build が親の物なので空のまま。文脈の無い作品・取り込んだ作品・文脈どうしで build が食い違う作品も空のまま。バックアップの復元の中の移行も同じに扱う（作者の答え：バックアップは同じ端末へ戻す物）。
- 生成情報：「Score (JSON)」タブを Web の `scoreJsonPayload` と同じ包みにした（`ScoreJSONPayload`）。Swift に値のある欄を Web と同じ名・同じ順で出し、最後に `score`。値の無い欄は出さない（`render_hash_short` は Swift に無い）。`ui_lang`・`tokens_in/out`・`derivation_kind/metadata` は保存済みの情報を読んだ後に入る。詳細タブ（`CreationWorkInfoView`）と系譜の詳細（`LineageDetailsView`）の Build は作品の列から `RenderBuild.text`（Web の `buildWithPlatform`）で「608 (apple-macos)」と出す。ヒント文 `provenanceHintBuild` は Web の文に揃えた（`ui-reference.json` はこの鍵だけ）。
- 作品パック：書き出しは値のある時だけ 2 欄を書く（`WorkPackDatabase.omittedWhenAbsent`、空文字も書かない）。取り込みはパックの値をそのまま入れ、取り込んだ端末の値で埋めない。
- 確かめ：`RenderPlatformBuildTests`（v18 から v19 と埋め戻しの件数、replay 系の子が空、パックの往復と省き）、`HostBoundaryTests.testDrawnWorkAndReplayChildRecordThisDeviceAndBuild`（描いた作品と replay の子が親の値を継がない）、`ScoreJSONPayloadTests`（包みの並びと Build の表示）。

## 2026-12-07 アイコン 段 6：カメラ

Web の表の `btn-camera` を、Inku が自分で描くカメラのボタンに当てた。

- iPad の画像の欄の「撮影」（`InkuCameraButton`、`CreationView` から。iOS だけ）：SF `camera` を `btn-camera` に。名「撮影」は今のまま。
- 変えない物：iPhone は記述の窓（`PhoneDrawSheet`）の右上に `btn-camera` を置く。macOS の `InkuCameraButton` は何も描かない。
- 確かめ：InkuUITests、AppCheck の既定の組。

# inku Swift 実装仕様

## 2026-12-07 アイコン 段 5b：左端の操作列と iPad のロゴ

Web の `AppRail.svelte`（Build 1595）に揃えた。枠（30 の開閉ボタン、22 の丸の中のアイコン、間 8）は今のまま、中身だけを替えた。

- 開閉：文字「›」「‹」を `rail-expand`／`rail-collapse` に。名と吹き出しは今のまま。
- UI モード：自前の図形 `UIModeBars`（3 本の角丸の棒）を消し、`rail-ui-mode-simple`／`custom`／`full`（Web の `UI_MODE_ICON`。薄い所は点線と濃さ 0.35）に。メニューの選択の「✓」は Web も文字なので今のまま。
- ツールチップ：SF `questionmark`／`questionmark.circle.dashed` を `rail-tooltips-on`／`rail-tooltips-off` に。設定：SF `gearshape` を `rail-settings` に。テーマ：SF `sun.max.fill`／`moon.fill` を `rail-theme-light`（ダークの時）／`rail-theme-dark`（ライトの時）に。太陽の金色の指定は外した（Web の `.rail-icon` は `--fg2` で、太陽にも色の指定が無い）。
- 丸の中のアイコンの色：Web の `.rail-icon` と同じく、ボタンが選ばれている時（設定を開いている、UI モードのメニューを開いている）も secondary のまま。文字は今までどおり選ばれている時に primary。
- iPad のロゴ（iOS だけ）：文字「inku」を `rail-logo-inku`（22 × 22 の形、22 × 文字の倍率、朱の点は固定の色）に替え、30 の欄の中央に置く。広げた時の文字は Web と同じ「inku-lang」の 1 つの文字（今までは「inku」の後ろに「-lang」を足していた）。macOS にはロゴを足さない（10-05 に外したまま）。
- 変えない物：描画ログ（SF）・言語のボタン・Build の表示（Swift だけ、または Web に形が無い）。`rail-user` は Swift に当たる物が無い。iPhone は下のタブ（標準の部品）で、操作列は無い。
- 確かめ：InkuUITests、AppCheck の既定の組と `--tooltips-leftovers-only`。

## 2026-12-07 アイコン 段 5a：設定の左ナビ・大題・共通ボタン

Web の `SettingsModal.svelte`・`settings-modal.css`（Build 1595）と設定の各頁のボタンに揃えた。決め方は段 4b と同じ（Web に同じ働きの所があり Web がアイコンを付けていれば付ける。Swift にだけある所は今のまま）。

- 左ナビ（Mac・iPad の `navigation`）：Web に当たる 13 のタブに 16 の形を文字の前に置く（間 5、文字の色で dim にしない。`SettingsSection.navIcon`）。表示と操作 `set-display`、描画デフォルト `btn-change`、バッチの再試行 `set-batch-retry`、デモ `set-demo`、画像 `tab-image`、ChatGPT `set-chatgpt`、ファイル保存 `set-file-save`、クリップボード `set-clipboard`、モデル設定 `drawing-model`、DB設定 `set-db`、制限値 `set-limits`、プラグイン `set-plugins`、未読語 `set-unread`。Web に形の無い「その他」「この端末」「inkuについて」（iOS）はアイコンの幅（16 × 文字の倍率）だけ空けて文字の左端を揃える（`SettingsNavigationLabel`）。Web の 0.09em の持ち上げは CSS の行の箱の補いで、SwiftUI の中央揃えには要らないので付けない（段 2 の直しと同じ）。
- 左ナビの短い題：Web が左ナビにだけ使う `settingsNavDisplayOperation`・`settingsNavDrawDefaults`・`settingsNavChatgpt`・`settingsNavUnreadWords` を左ナビの文字に使う（`navigationTitle(_:)`。ja は「描画デフォルト」「ChatGPT」が変わり、en は Display・Drawing defaults・ChatGPT・Unread words）。大題・iPhone の一覧の行・区分の見出しは今までの題（`title(_:)`）のままで、見出しの線だけを出す判定（区分の題と 1 つだけのタブの題が同じ時）は変わらない。`settingsNavUsers` は Swift にユーザー管理が無いので使わない。
- 大題：頁の題（Mac・iPad と iPhone の頁）の前に同じ名の 22 × 22 の形（`INKU_HEADING_ICON_SHAPES`、`InkuIcon(heading:)`、22 × 文字の倍率）を間 8 で置く（Web の `h2` の `gap: 8px`）。Web に形の無い 3 つの頁には付けない。
- 共通ボタン（文字の前に、間 5、`InkuIconLabel`）：保存 `btn-save`（描くときのデフォルトの「もう一度保存」、PNG 保存テンプレートの「保存」、制限値の「変更を保存」、モデル設定のレート制限・接続先URL・APIキーの「保存」、サービスの編集とメモの「保存」（追加の時の「追加」には付けない）、モデルの選択の「保存」）、制限値の「既定値へ戻す」`btn-discard`、ChatGPT の「サインアウト」2 か所 `btn-unlink`、「モデル設定を開く」`drawing-model`、再読込 `btn-refresh`（プラグイン・未読語台帳・制限値の「再読込」と DB 設定の「状態を再読込」。文言は変えない）。
- 変えない物：Web に当たりの無い Swift だけの保存（同時処理数・バックアップの時刻・設定の「もう一度保存」、エクスポートの「もう一度保存」、モデル設定の描画の既定値の「既定値を保存」）、エクスポートの「変更を戻す」「解除」、iPhone の設定の一覧の行（`List` の行で標準の部品）。
- 確かめ：InkuUITests、AppCheck の既定の組と `--tooltips-leftovers-only`。

## 2026-12-07 アイコン 段 4b：推敲メニューと作品のメニュー

Web の `WorkActionMenu.svelte`（`ACTION_ICON`、Build 1595）と、同じ働きの所で Web が付けるアイコンに揃えた。決め方：Web に同じ働きの所があり、そこに Web がアイコンを付けていれば付ける。Web が文字だけ・直書きの記号の所と、Swift にだけある項目は今のまま。

- メニューの画像の口（`InkuMenuIcon`）：`Menu`・`contextMenu`・メニュー形の `Section` の項目は `Label` の icon を画像（`NSMenuItem.image`・`UIAction.image`）として描き、`Canvas` は描かない。そこで同じ形を 16 の格子で黒く描いた template の画像（macOS は `NSImage` の `isTemplate`、描く時の画面の倍率で描く。iOS は `UIImage` の `.alwaysTemplate`）にし、色は OS が項目の色（普通・選択中・無効）で付ける（SF Symbol と同じ）。要素の濃さは透明度として残り、固定色（ロゴの赤だけ）は消える。大きさはメニューの 16 で、文字の倍率には付いて行かない（メニューの文字も付いて行かない）。`Button(_:inkuIcon:role:action:)` と `InkuMenuIcon.label(_:_:)` で使う。確かめ（2026-12-07）：macOS は `contextMenu` が作る `NSMenuItem` に 16×16 の template の画像が入り、SF の項目（18×15、template）と同じ扱い。iOS は iPad Pro 11 の Simulator で `Menu` を開き、10 項目の形と無効の項目の薄さが描かれた。
- 推敲メニュー 10：Mac・iPad の popover（`SavedWorkRefinementPopover`、自前の行）は `InkuIcon` を言葉の左に置く（間 6、行の文字の色で dim にしない。LLM の札は言葉から 12 のまま。Web の `button[role='menuitem']` の gap 6 と札の margin 6）。メニュー形（`SavedWorkRefinementActions`）は SF を外し同じ形の画像に。色カタログを変える `color-catalog`、配色を変える `label-color-scheme`、支持体を変える `menu-ground`、てざわりを変える `menu-tool`、配置を変える `btn-change-layout`、指示書エディタ `btn-ddl-editor`、記述を変える `tab-describe`、構図と法則を変える `btn-change-comp`、写生なし／ありで描き直す `sketch`、モデルを変える `drawing-model`。
- 作品のメニュー（ライブラリの右クリックと「…」、iPhone の長押し、系譜のカード）：スターを付ける／外すは `btn-star`／`btn-star-filled`（今の状態。Web の星のボタンと同じ）、ごみ箱へ・完全に削除は `btn-delete-all`（完全に削除は今まで画像が無かった）、iPhone の推敲するは `btn-refine`。
- 推敲するのメニューの見出し：系譜の「表示中の作品」（Web の `LineagePanel` の `WorkActionMenu` header）と系譜の作品の詳細に `btn-refine`（詳細は SF `slider.horizontal.3` を外した）。
- iPhone：系譜の「表示中の作品」のメニューの奥書を読む `btn-okugaki`・新しい起点にする `btn-new-root`・ごみ箱 `btn-delete-all`、ライブラリの「…」の作品パックを取り込む `lib-import-pack` と推敲マークのみ `btn-refine`（Web の絞り込みと同じ）。Mac・iPad の同じボタンは段 4a の `InkuIconLabel` のまま。
- 変えない物（SF のまま）：系譜を開く「系譜」（Web の同じ働きの「系譜を開く」は文字だけ）、この系譜をすべて選択（Web は文字だけ）、推敲の印（Web は直書きの ⚑）、iPhone の「共有」（Web の `btn-share` は共有対象の絞り込みで、別の働き）、戻す・複数選択に追加・作品 UUID をコピー・生成情報・作品プレビュー・制作で開く・書き出す・節点の移動など（Web に当たる形が無い）。iPhone の「…」の中の `Picker`（まとめ方・表示形式）は標準の部品なので今のまま。
- 吹き出し・読み上げの名・`.help` の数（`TooltipLeftoverChecks`：SavedWorkActionState 5・LineageView 3・LibraryView 3）は今のまま。
- 確かめ：InkuUITests、AppCheck の既定の組と `--tooltips-leftovers-only`。

## 2026-12-07 アイコン 段 4a：系譜とライブラリのボタン、ごみ箱

Web の `LineagePanel.svelte`・`HistoryManager.svelte`・`WorkPackImport.svelte`（Build 1595。ごみ箱の `btn-delete-all` は Build 1594）に揃えた。アイコンは文字の前、間 5、文字の色（`InkuIconLabel`）。

- 系譜：向きの切り替えの「縦」「横」（`btn-lineage-vertical`・`btn-lineage-horizontal`。`InkuSegmentedButtons` に省略できる `icons` を足し、系譜だけが渡す。ほかの 5 か所の呼び出しは今のまま）、「全体図」（`btn-lineage-map`。SF `point.3.connected.trianglepath.dotted` を外した）、「奥書を読む」（`btn-okugaki`）、「新しい起点にする」（`btn-new-root`）、カードの「詳細」（`btn-card-detail`）、選択の「チェックした作品をゴミ箱へ移動」（`btn-delete-all`、アイコンだけ。SF `trash` を外した）。
- ライブラリ：「作品パックを取り込む」（`lib-import-pack`）、「すべて選択」（`btn-select-all`。Mac・iPad の道具の行と iPhone の選択の帯）、選択をごみ箱へ（`btn-delete-all` と件数、間 4。Web の `.bulk-trash`）、ごみ箱の「完全削除」（`btn-delete-all`。Web の `danger-btn has-icon`）。
- iPhone：系譜の「表示中の作品」の項目（奥書を読む・新しい起点にする・ごみ箱）と、ライブラリの「…」の「作品パックを取り込む」は iOS の標準のメニューの項目なので、今の文字と SF のまま。メニューの画像は段 4b で入れる。
- 変えない物：Mac・iPad のライブラリのリストの行のごみ箱（SF `trash`）。Web の行のごみ箱は `btn-delete-all` でなく直書きの記号（`⌫` と SVG）なので、計画の「Web に直書きで残る記号に当たる Swift の記号は変えない」に従う。作品のメニューの「完全に削除」「ごみ箱へ」は段 4b。
- 吹き出し・読み上げの名・`.help` の数（`TooltipLeftoverChecks`）は今のまま。
- 確かめ：InkuUITests、AppCheck の既定の組と `--tooltips-leftovers-only`。

## 2026-12-07 アイコン 段 3b-2：推敲の窓の「描画する」と記述タブのほかのボタン

段 3b の残り。Web の `Refinement*View.svelte` の `PaintButton`、`InputPanel.svelte`・`CanvasAspectPlugin.svelte`・`DdlViewer.svelte`・`routes/+page.svelte`・`CompositionSection.svelte` の `has-icon` のボタン（Build 1595）に揃えた。Mac・iPad・iPhone で同じ view は同じに変わる。

- 推敲の窓の描くボタン：SF `play.fill` を外し `InkuPaintLabel`（`btn-paint`、間 8）にした。配置を変えるの「1案を作る」「4案を作る」（`RefinementView`、1 つのボタンが数で題を替える）、構図と法則の 2 つ（`CompositionFormView`）、「ほかの色カタログで描く」と「選んだモデルで描く」（`ComparisonView`）、配色と支持体の「8案を作る」「次の8案」「候補を作る」（`SavedScoreVariantView`、1 つのボタン）、てざわりの「4案を作る」（`ToolChangeView`）。ボタンの地（`.borderedProminent`・`CompositionPaintButtonStyle`）は今のまま。
- 記述タブのボタン：アイコンを文字の前に置いた（`InkuIconLabel`、間 5、文字の色）。「新規作成」（`clearInputBtn`、`btn-new`）、「画像を選ぶ」（`btn-choose-image`）、条件の行とキャンバスの「変更」（`btn-change`、`DrawingConditionRows` の 2 か所）、「指示書を新規作成」（`btn-ddl-new`、`CreationView` と `CreationControls` の 2 か所）、「指示書エディタ」（`btn-ddl-editor`）、「編集を破棄」（`btn-discard`）、「指示書から描画」（`btn-replay-ddl`。SF `arrow.clockwise` を外した）、構図の記録の「構図と法則を変える」（`btn-change-comp`）と「配置を変える」（`btn-change-layout`）。
- 条件の行の「変更」は、ラベルにアイコンがある行（入力パネルとバッチ）だけに付ける。作品編集の窓の行（`WorkEditView`）は Web の窓にアイコンが無いので文字のまま。
- 変えない物：Web の比べの窓の「子として保存」（`btn-save-child`）は Swift に当たる物が無い。描き方の既定の設定と構図の窓の「変更」、指示書エディタの「編集を破棄」は Web に当たるアイコンが無い。
- 吹き出し・読み上げの名（ボタンの文字）・キーの割り当ては今のまま。吹き出しの表は動かない。
- 確かめ：InkuUITests、AppCheck の既定の組と `--tooltips-leftovers-only`。

## 2026-12-07 アイコン 段 3b-1：「描画する」（Web の `PaintButton`）

Web の `PaintButton.svelte`（Build 1595）の `btn-paint` を、Swift で同じ働きの「描画する」系のボタンに置いた。段 3b の残り（推敲の窓の「描画する」6 か所とほかの記述タブのボタン）は段 3b-2。

- 部品：`InkuPaintLabel`（`InkuControls.swift`）。`btn-paint` を文字の前に置き、間 8（Web の `.paint-btn` の gap）。アイコンはボタンの文字（14）の 0.05em 上げる（Web の `top: -0.05em`。`offset` なので並びは動かない）。色はボタンの文字の色を継ぎ（白、無効の時は薄い白）、読み上げには出さない（名はボタンの文字のまま）。
- 置いた所：記述の「描画する」（`submitBtn`）と、DDL を編集した作品の「この記述から新しい作品を作る」（文字の「▶」を外した）、画像の「描画する」、画像フォルダの「続きから描く」（`CreationView`）、バッチの「バッチを描く」（`BatchPanelView`。SF `play.fill` を外した）、デモの「デモを開始」（`AutomationView`。SF `play.fill` を外し、ボタンの地は今のまま）、iPhone の描く窓の「描画する」（`PhoneDrawSheet`。Web に当たる窓は無いが、記述の「描画する」と同じ働きの自前の view なので付けた。作者の留守の間に既定で決めた事）。
- 変えない物：画像フォルダの「最初から描く」（Web も ghost でアイコン無し）、停止（`stop.fill`）、作品編集の窓（`WorkEditView`）と指示書エディタ（`DdlAuthoringEditorSheet`）の「描画する」（Web の窓は文字だけ）。Web の画像フォルダの「描く（n 枚）」「最初から描く」（全部済み）「描く（0 枚）」の 3 つは Swift に当たる物が無い。
- ボタンの地・大きさ・吹き出し・キーの割り当ては今のまま。吹き出しの表は動かない。
- 確かめ：InkuUITests、AppCheck の既定の組と `--tooltips-leftovers-only`。

## 2026-12-07 アイコン 段 3a：入力パネルのタブとラベル

Web の `InputPanel.svelte`・`DrawConditions.svelte`・`CanvasAspectPlugin.svelte`・`DdlViewer.svelte`・`routes/+page.svelte`・`CompositionSection.svelte`（Build 1595）のタブとラベルに揃えた。Mac・iPad・iPhone で同じ view は同じに変わる（入力パネルは iPhone も同じ自前の view）。

- 部品：アイコンを文字の前に置く小さい view `InkuIconLabel`（`InkuControls.swift`。間 5、Web の `has-icon` と各ラベルの `gap: 5px`。アイコンが無ければ文字だけ）を足し、呼び出し側の型を深くしない。
- 入力のタブ 3（`InkuPanelTab` に `icon` の引数）：記述 `tab-describe`、画像 `tab-image`、バッチ `tab-batch` を文字の前に（間 6、Web の `.panel-tab` の gap）。選択中でも実行中でもないタブだけ dim（Web と同じ条件）。バッチの進み `(n/N ↻r)` と実行中の点は文字の後ろのまま。
- 記述の見出し「記述」の前に `tab-describe`（dim でない。Web の `.input-heading-word`）。画像タブの「来歴」は Web も付けないので文字のまま。
- 条件の行（`DrawingConditionRow` に `icon` の引数）：「モデル」に `drawing-model`、「色カタログ」に `color-catalog`、どちらも dim。記述・画像・画像フォルダ・バッチの 4 つの条件の欄に付けた。作品編集の窓（`WorkEditView`）の「モデル」は Web の窓に無いので付けない。
- 「キャンバス」（`DrawingConditionsHeading`）の前に `canvas`（dim、Web の `.aspect-label`）。
- 描き方（`DrawConditionsView`）：ラベルの「描き方」に `draw-route`、「通す段」に `label-steps`、「流れ」に `label-flow`（どれも dim、Web の `.draw-label`）。描き方の切り替えの「言葉で描く」に `route-in-words`、「型で描く」に `route-with-plan`（dim でない、文字の色を継ぐ。`InkuSegmentButton` の `icon`）。流れの中の区切り「›」は Web も文字のまま。
- 指示書の見出し：作品の指示書の見出し（`CreationControls` の `ddlHeader`）と、作品の無い時の「指示書」（`CreationView` の `newDDLHeading`）の前に `label-ddl`（dim でない）。指示書エディタ（`DdlEditorPane`）の見出しは Web に無いので付けない。
- 構図の記録（`CompositionSection`）：画の型 `label-comp-form`、主の法則 `label-main-law`、法則 `label-laws`、配色 `label-color-scheme`、理由 `label-reason`、物 `label-things`（どれも dim）。題の欄は幅 70 だったのを、アイコンと間（16 + 5）の分だけ広げて最小 91 にし、題が折れないようにした（Web の `max-content`）。
- 変えない物（Web にアイコンが無い）：作品編集の窓のラベル、構図の窓（`CompositionFormView`）の題、描くときのデフォルト（`DrawDefaultsSettingsView`）の Picker、画像の「来歴」。
- 吹き出しの表は動かない（Web の数は同じで、印の文字列も残る）。
- 確かめ：InkuUITests、AppCheck の既定の組と `--tooltips-leftovers-only`。

## 2026-12-07 アイコン 段 2b：星と絞り込み

Web の `HistoryStrip.svelte`・`HistoryManager.svelte`・`LineagePanel.svelte`（Build 1595）の星と絞り込みに揃えた。

- 履歴帯の題（`HistoryStripView`）：「履歴 (N) ▸」の前に `btn-history`（間 5）。文字の連結は `HStack` の中に移した。「▸」は Web も文字のまま。
- 絞り込みのボタン（履歴帯とライブラリ）：2 つの `filterButton` を 1 つの部品 `LibraryFilterButton`（`LibraryPresentation.swift`）にまとめ、オンの時に出していた「✓」を外して、文字の前に Web のアイコンを置いた（間 5）。スターのみは `btn-star`（オンの時は `btn-star-filled`）、推敲マークのみは `btn-refine`（オン・オフで形は変えない。Web も同じ）。オンは今までどおりボタンの面（active）と読み上げの「選択」で示す。吹き出しと最小の大きさ（履歴帯 76 × 28）は今のまま。iPhone のライブラリの「…」メニューの「推敲マークのみ」（`Toggle`）は標準の部品なので変えない。Web の共有の絞り込みは Swift に無く、足さない。
- 星：履歴帯のサムネイルの ★（18 の板）、系譜のカードの ★（22 の丸）、ライブラリのカード・行の星のボタン（`LibraryWorkMarks`。SF の `star`・`star.fill`）を `btn-star`／`btn-star-filled` にした。ライブラリの日付の行と iPhone のタイルの左下の見るだけの星（SF の `star.fill`）は `btn-star-filled` に。色（黄・橙・accent・secondary）、板と丸、読み上げの名、吹き出しは今のまま。
- 変えない物：推敲の印（`flag.fill`・`pencil.circle`。Web は文字の「⚑」）、作品のメニューの星の項目（SF。メニューは段 4b）、iPhone の作品の頁（`PhoneWorkPage`）の星のボタン（Web に当たる画面が無い）。
- 吹き出しの表は動かない（Web の数は同じで、印の文字列も残る）。
- 確かめ：InkuUITests、AppCheck の既定の組と `--tooltips-leftovers-only`。

## 2026-12-07 アイコン 段 2：ステータスライン・タブ・キャンバスのボタン・プレゼン表示

Web の `CanvasPanel.svelte`・`StatusLineIcon.svelte`・`CanvasArtworkWorkspace.svelte`・`CanvasPresentationOverlay.svelte`（Build 1595）に揃えた。macOS・iPad・iPhone で同じ view は同じに変わる。

- ステータスライン（`CreationView` の `metaStrip`・`metaField`・`modelMetaField`）：Web と同じく、9 項目の項目名の文字をアイコンに置き換えた（キャンバス `canvas`、描画モデル〔画像の時は画像を読むモデル〕`drawing-model`、色カタログ `color-catalog`、描き方 `draw-route`、写生 `sketch`、構図・法則・配色 `composition`、筆致制限を外す `lift-stroke-limit`、サイズ `svg-size`、作成 `created`）。項目名はアイコンの読み上げの名（画像）と吹き出し（`display.tooltipValue`。吹き出しを切ると出ない）になる。行の `.accessibilityElement(children: .combine)` は残り、項目名は値の前に読まれる。アイコンは薄い色（`dim`）、値との間 5（Web の `.render-meta-item` の gap）。大きさは Web の比（値の文字 11 の横に 16）を Swift の値の文字 12 に写した 16 × 12 / 11 × 文字の倍率（`InkuIcon.scaled`）。縦の位置：Web の共通の持ち上げ 0.09em は、CSS の行の箱（行の高さ 1.5、アイコンはその箱の中央）の中央が文字の中央より下に来るのを補う量で、SwiftUI の `HStack` はアイコンを文字の枠の中央に置き、そこが既に字の中央（4 倍の描画で 0.25pt の差）なので写さない。作成の時計だけの追い分（0.06em、平らな底の数字の横で低く見えるため）は、値の文字（12）に対して `offset` で付ける（並びは動かない。Web の `translate`）。段 2 では 0.09em・0.15em をそのまま付けていて、アイコンが Web より小さく、字の中央より 1〜2pt 上に出ていた（Mac の固定アプリの確かめで見つけ、2026-12-07 に直した）。2 つのモデルの項目のアイコンは 1 行目の中央に揃える。2 つのモデルの行の「解釈」「描画」は Web も文字なので文字のまま。値の吹き出しは今のまま。
- 外した物（作者の決め 2「Web に合わせて外す」）：世代の行（「系譜」「第N世代」と「独立作品」）。世代は系譜タブの題と吹き出し、生成情報の「世代」、ライブラリの世代番号で見られる。独立作品かどうかを言う所は、ほかに無い（生成情報の由来から読む）。工程の語は `DrawOptionPresentation.inputOrder` が Web の `INPUT_PANEL_ORDER` と同じ 7 つで前から出ておらず、`label` の `case "kotei"` は呼ばれない分岐だったので消した（見える変化は無い）。
- 見出し「表示中作品の条件」：Web は文字を出さず `aria-label` だけなので、行の中の文字を消し、行の読み上げの名の頭に置いた（`accessibilityLabel { label in … }`）。iPhone と狭いキャンバスの開閉（`DisclosureGroup`）の見出しは開閉の手掛かりなので文字のまま残し、その中の行には名を重ねない。
- 薄い色（`InkuColor.iconDim`）の決め：Web の `StatusLineIcon.svelte` の注記は「fg3 だけでは明るいテーマで 2.65:1、図形には 3:1 が要るので fg2 と fg3 の半々」。Swift の半々は明るい時にその 3:1 に届かないので、明るい時だけ 3:1 に届く所まで濃くした：macOS は黒の 0.378 → 0.44（白地で 2.66:1 → 3.24:1）、iOS は (60, 60, 67) の 0.45 → 0.58（(242, 242, 247) の地で 2.33:1 → 3.14:1、白地で 3.27:1）。暗い時は半々のまま（macOS 白の 0.398 で 3.75:1、iOS 0.45 で 3.89:1）。値の文字（secondary。macOS の明るい時 3.95:1）よりは静かなまま。この段で使うのはステータスラインのアイコンだけ（Web もこの範囲では `StatusLineIcon` だけが dim）。
- タブ（`CanvasHeaderTab`）：「作品」の前に `tab-work`、系譜の前に `btn-lineage-vertical`（間 6、Web の `.rtab`）。色は選択・非選択の文字の色を継ぐ（Web もタブは dim でない）。iPhone の toolbar の segmented の Picker は標準の部品なので変えない。
- 推敲する（Mac・iPad のキャンバスの右上、`CreationRefinementMenu`）：`btn-refine` を文字の前に（間 5、Web の `WorkActionMenu.svelte` の header）。Web の「▾」は Swift に無く、足さない。iPhone の toolbar の「推敲する」は標準の置き場なので変えない。
- キャンバスの ★（`CreationControls`）：`btn-star`／星を付けた時は `btn-star-filled` のアイコンだけ。金の色・丸・読み上げの名と値・吹き出しは今のまま。左右送り（`navigationLeft`・`navigationRight`）の「‹」「›」を `nav-chevron-left`・`nav-chevron-right` に（38 の丸、名と吹き出しは今のまま。iPhone は出ない）。
- プレゼン表示（`ContentView` の `presentationView`）：左右送りを文字つきの SF（`chevron.left`・`chevron.right`）から `nav-chevron-left`・`nav-chevron-right` のアイコンだけにし、「新しい作品」「古い作品」は読み上げの名に回した。★ を `btn-star`／`btn-star-filled` に（色は今の金と secondary）。‹ ›・★・詞書・終了を、Web の `.presentation-icon-btn` と同じ 34 の丸（`InkuFloatingCircleButtonStyle`）にした（詞書はアイコンが Web でも共通の形の外なので SF のまま、形だけ揃えた）。「最新」「最古」は文字のまま（Web も文字）。並びと帯の地は今のまま。Web の `.presentation-icon-btn svg`（18 × 18、線 2）は Svelte の scope で `InkuIcon` の svg に掛からないので、アイコンは 16 × 文字の倍率のまま。
- 吹き出しの表（`TooltipParityTable.swift`）：`StatusLineIcon.svelte:38` の行を 1 つ足した（marker は `metaField` のアイコンの `named(label, tooltip: display.tooltipValue(label))`）。表は 206 行（一致 195、除外 11）で、Web の 206 か所と部品ごとに一致した（I-767）。`metaField` の値の吹き出しの marker（`CanvasPanel.svelte` の 5 行）は残る。
- 確かめ：InkuUITests、AppCheck の既定の組と `--tooltips-leftovers-only`、`list-web-tooltips.py --compare`（206 と 206）。

## 2026-12-07 アイコン 段 1b：閉じるボタン（Web の `btn-close`）

Web が閉じるボタンに `btn-close`（16 × 文字の倍率、文字と同じ色）を置いた 24 か所のうち、Swift に当たりのある所を同じアイコンにした。macOS・iPad・iPhone で同じ view は同じに変わる。

- アイコンだけの所（SF の `xmark` を替えた）：色カタログ（`ColorCatalogView`）、DDL の編集の窓（`DdlEditorDialogLayout`）、系譜の全体図の右上の丸（`LineageView`）、系譜の作品の詳細（`LineageDetailsView`）、モデルを選ぶ窓（`BatchModelPickerView`）、歳時記（`SaijikiView`）、設定（`SettingsView`）、記述を変える窓（`WorkEditView`）、推敲の窓（`RefinementDialog`）、サービスの追加・名前・メモの窓（`ModelSettingsDialogs` の 1 か所。Web は 3 か所）、公開モデルの選択（`ModelSettingsDialogs`・`ChatGPTModelsSheet`）。読み上げの名・吹き出し・Esc・押す面の大きさは今のまま（大きさは最小にした。文字を大きくした時にアイコンが枠をはみ出さない）。
- 文字の前に置いた所（Web の `has-icon`。間 5）：書き出しの窓（`ExportView`）、ライブラリのプレビューの「閉じる」（`LibraryView`）、再現の比較（`ReplayComparisonView`）、第三者ライセンス（`ThirdPartyNoticesView`）、作品パックの取り込み（`ContentView`。Mac・iPad だけ）。
- 文字のボタンだった所で、Web がアイコンだけの所（作者の留守の間に既定で決めた事）：系譜の奥書の窓（`AuxiliaryView`）、生成情報（`CreationWorkInfoView`）、プレゼン表示の終了（`ContentView` の `presentationView`）をアイコンだけにし、今の文字を読み上げの名にした。吹き出しは、生成情報とプレゼン表示は今のもの（「閉じる」・`canvasPresentationClose`）、奥書は無かったので「閉じる」を足した。プレゼン表示の帯の形（Web の丸いボタン）は後の段で揃える。
- 変えない物：iOS の標準の置き場（iPhone の作品パックの取り込みの navigation bar の「閉じる」、`PhoneDrawGuideView` の toolbar の `xmark`、ライブラリ・制作の画面の toolbar の「閉じる」）、alert のボタン、「キャンセル」、閉じる以外の動作を持つ文言（推敲の「すべて破棄して閉じる」など）、Swift だけの窓（紙の選択・描画ログ・比較・構図の予備の閉じる）、検索欄の「×」と終わったモデルの印の「×」（Web も文字）。Web の当たりが Swift に無い 3 か所（プロフィール・共有・アプリ情報。Swift のアプリ情報は OS のパネルと sheet の標準の閉じ方）。
- 吹き出しの表（`TooltipParityTable`）は動かない（Web の数は同じで、印の文字列も残る）。

## 2026-12-07 アイコン 段 1：頁送りと履歴帯の開閉（Web Build 1590・1593・1594）

Web のアイコンを Swift に揃える仕事の段 1。この仕事から、iPhone でも Inku が自分で描く view には Web のアイコンを入れる（作者の決め、2026-12-07）。iOS の標準の部品（Picker・segmented・下タブ・toolbar の置き場）は今のまま。Build 1584 の節の「iPhone の view は変えない」は、その build の範囲の記録。

- 文言：`ui-reference.json` を `export-web-reference.mjs` で Web Build 1595 から書き出し直した。値が変わったのは `historyNewer`（「← 新しい」→「新しい」、en「← newer」→「newer」）と `historyOlder`（「古い →」→「古い」、en「older →」→「older」）の 2 鍵。増えたのは設定の左ナビの短い題 `settingsNavDisplayOperation`・`settingsNavDrawDefaults`・`settingsNavChatgpt`・`settingsNavUsers`・`settingsNavUnreadWords` の 5 鍵（使うかは後の段で決める）。減った鍵は無い。ほかは版・build・日時・source の欄だけ。使う所の無くなった Localizable の「古い →」「← 新しい」（ja・en の 4 行）は消した。
- ライブラリの頁送り（`LibraryPager`。Mac・iPad と、iPhone の系譜ごと・記述ごとの時に出る同じ view）：Web の `HistoryManager.svelte` の `.has-icon.history-nav-btn` と同じく、「新しい」の前に `nav-arrow-left`、「古い」の後ろに `nav-arrow-right`。間は 5、アイコンは 16 × 文字の倍率で文字と同じ色、読み上げには出さない（名はボタンの文字のまま）。最小幅 74（Web の `min-width: 74px`）、吹き出しは今のまま。ui-reference に鍵が無い時の予備の文字も矢印なし。
- 履歴帯の頁送り（`HistoryStripView`）：Web の `HistoryStrip.svelte` と同じく「新しいN件」の前に `nav-arrow-left`、「古いN件」の後ろに `nav-arrow-right`（文字から矢印の字を外した。間 5、最小幅 92）。
- 履歴帯の開閉：文字の「⌄」「⌃」を Web の `history-expand`（仕舞っている時）・`history-collapse`（開いている時）のアイコンだけにした。押す面は Web の `.history-collapse-btn` と同じ 28 × 24（`LibraryGhostButtonStyle` に横の余白の引数を足し、この 1 か所だけ 0 にした）。読み上げの名と吹き出し（`historyExpand`・`historyCollapse`）は今のまま。
- 確かめ：InkuUITests（`LocalizationKeyTests`・`ReadDrawPresentationTests` を含む）、AppCheck の既定の組と `--tooltips-leftovers-only`（吹き出しの表は動かない）。

## 2026-12-07 アイコンの土台：Web の 105 形を全て読む（Web Build 1595、画面は変わらない）

Web のアイコンを Swift に揃える仕事の段 0。正本は Web の `web/src/lib/icons/inkuIconShapes.ts`（16×16 の `INKU_ICON_SHAPES` 88 形〔2026-12-09 の extra-v6 から 105 形〕と、22×22 の `INKU_HEADING_ICON_SHAPES` 17 形）と `InkuIcon.svelte`・`StatusLineIcon.svelte`。この段では今の 5 か所（ライブラリの切り替え）のほかにアイコンを置かない。

- 表：`Views/InkuIconShapes.swift` は `apple/scripts/sync-inku-icons.py` が Web の ts から作る（手で書き換えない）。名の enum `InkuIconName`（88。extra-v6 から 105）と `InkuHeadingIconName`（17）の case と、各名の `source`（Web の文字列を一字も変えない raw string）を Web の並びで書く。2 つの表に同じ名が 16 組ある（`btn-change`・`tab-image`・`drawing-model`・`set-*`）が、22 の形は描き直された別の形なので、別の型で引く。`rail-logo-inku` は 22 にだけある。Web の表が変わったら道具を回す。`--check` は書かずに差の有無だけを返す（差があれば終了コード 1）。
- 読み手 `InkuIconGlyph`：文字列を、要素ごとに 1 つのレイヤー（path・塗り・線・線の太さ・点線・濃さ）に起こす。読めるのは rect（x・y・width・height・rx）、circle（cx・cy・r）、ellipse（cx・cy・rx・ry）、path の d（M・L・H・V・C・S・A・Z、絶対と相対、暗黙の繰り返し、`1.1.6` のような数の続き）と、要素ごとの `fill`・`stroke`（`currentColor`・`none`・`#rrggbb`）、`opacity`、`stroke-width`、`stroke-dasharray`。S の 1 つ目の制御点は直前の C・S の 2 つ目を今の点で折り返した点（直前が曲線でなければ今の点）。ほかの部品・属性・命令（`line`、Q・T、rect の ry、名前の色 など）は失敗にする（黙って捨てない）。rect・circle・ellipse は一般の path に写してから持つ（`Path(roundedRect:)` のままだと SwiftUI が専用の描き方で線を引き、1 倍で Chrome より線が重くなった）。
- 描き方 `InkuIcon`：`Canvas` 1 つでレイヤーを順に描く（SVG と同じく要素ごとに塗り、次に線。塗りと線を両方持ち濃さもある要素だけは 1 つの層にまとめて濃さを掛ける。今の 105 形には無い）。大きさは 16 × 文字の倍率（`inkuTextScale`）、22 の形（`InkuIcon(heading:)`、Web の `heading`）は 22 × 同じ倍率。線の既定は 16 が 1.4、22 が 2（Web の各 svg の値）で、倍率と同じ比で太る。端と継ぎ目は round、点線は奇数の並びを 2 回繋ぐ（SVG と同じ）。`currentColor` は `Canvas` の `.foreground` で、置かれた所の前景の色（`.secondary`・`.tertiary`・accent・無効のボタン）を `Shape` の重ねと同じに継ぐ（2026-12-07 に明暗で画素を比べて一致。差は 1/255 以下）。`InkuIcon` の側で `.foregroundStyle` を付け直さない（付けると primary に固まる）。固定色（ロゴの `#c44536`）はそのまま。
- 薄い色：`InkuIcon(name:dim: true)` は Web の `.dim`（`color-mix(in srgb, var(--fg2) 50%, var(--fg3))`）。Swift の fg2・fg3 に当たる secondary と tertiary の文字の色の半々を、見た目（明暗）ごとに作る `InkuColor.iconDim`。macOS は明るい時に黒の 0.378（白地で #9f9f9f、2.66:1）、暗い時に白の 0.398（#1e1e1e の地で #787878、3.75:1）。iOS は (60, 60, 67) と (235, 235, 245) の 0.45。Web の dim は明るいテーマで 4.49:1 あり、明るい時の Swift の半々は Web が理由に書く 3:1 に届かない。どこで使うかは後の段で決める。
- 名を付ける口：`InkuIcon(...).named(label, tooltip:)` は、言葉の代わりに立つアイコン（Web の `StatusLineIcon`：`role="img"`・`aria-label`・`title`）のためのもの。読み上げは `label` を画像として読み、吹き出しは `tooltip`（呼び出しが `DisplaySettings.tooltip` で作る。空なら出さない）。付けない時は今までどおり `accessibilityHidden(true)`。
- 確かめ：`InkuIconShapesTests`（105 形の名・並び・文字列が Web の ts と一致、全て読めてレイヤーが空でない、同じ名が 2 つの型で別の形、5 形の外形の枠、要素の塗り・固定色・点線・濃さ・太さがレイヤーに届く、弧の向き、S の折り返し、知らない物の拒否）。一度だけの確かめとして、105 形を並べた画を Swift と headless Chrome で描いて区画ごとに比べ（線の量の比 0.983〜1.050）、今の 5 形は作り替えの前後で 1・2・4 倍・明暗の画を比べた（rect と circle だけの形は差 0〜1/255。線と円が触れる `btn-lineage-vertical` などは重なりの数画素だけ濃くなり、Chrome に近づいた）。

## 2026-12-07 系譜の全体図を右上の × と Esc で閉じる（Web Build 1592）

系譜の全体図の閉じ方を Web の Build 1592（product `09b3ea29c`、`LineagePanel.svelte`）に揃えた。macOS と iPad で同じ。

- 全体図の sheet の中身の右上（端から 12）に丸い × を置く（`LineageView.overviewCloseButton`、`InkuFloatingCircleButtonStyle` の直径 34 に `xmark`）。吹き出し（下向き）と読み上げは既存の鍵「全体図を閉じる」（en: Close map）。全体図の時だけヘッダーの右を 36 空ける。読み込み中の表示は全体図では × の下へ下げる。
- Esc：× に `.keyboardShortcut(.cancelAction)` を付けた。macOS の sheet の標準の Esc と同じ閉じ（`closeLineageOverview` は値を false にするだけ）で、どちらで閉じても sheet の表示は 1 回で終わるので、`onDismiss`（`leaveNoFocus`）は 1 回だけ走る。iPad の外付けキーボードでも効く。開いたメニュー・確認の窓は Esc を先に受け、全体図は残る。
- ヘッダーの「全体図を閉じる」ボタンを消し、その吹き出しの鍵「枝の開閉とスクロール位置を保った通常表示に戻ります。」を ja・en から消した。「全体図」ボタンとダブルクリックで開く時に閉じてから開く振る舞いは変えない。
- 初期のフォーカスは × に置かない（sheet の `.task` の `leaveNoFocus` のまま）。
- 吹き出しの表（`TooltipParityTable.swift`）：× の行（`LineagePanel.svelte:710`）を足し、LineagePanel の `web:` の行番号を `09b3ea29c` の行に作り直した。表は 205 行（一致 194、除外 11）。Web は 206 か所で、残る 1 か所の差は `StatusLineIcon.svelte`（別の仕事）。この差は段 2 で行を足して無くなった（206 行、上の段 2 の節）。
- Web と構造が違うまま残す所：生成情報のドロワーは全体図の sheet の下に隠れるので、Esc は全体図を先に閉じる（Web は生成情報が先）。カードの詳細・奥書・編集の窓は全体図の上に重ならない。

## 2026-12-07 色カタログの自動選択の失敗の印・帯のキャッシュの作り直し（I-730）

Web と同じく、色カタログの自動選択に失敗し既定にした作品を帯と生成情報で示す。

- 印：`DrawOptionsCore.recorded` に省略できる `resolvedCatalogMode` を足し、core の `options_of_work` に `resolved_catalog_mode` として渡す。要求が `auto` で、保存文脈の `config.compiler.host.catalog_mode`（`DrawOptionsCore.resolvedCatalogMode(configuration:)`）が `auto_fallback_default` の作品だけ、core が `catalog.fallback` を付ける。
- キャッシュの作り直し（レビューの H1）：帯（`metaStrip`）の `.task` は、保存文脈が届く前に `prepareRecordedOptions` で印の無い値をキャッシュに作る。そこで `AppModel` の作品を開く道（`savedAuthoringContext` の後）では、resolved mode を渡す `prepareRecordedOptions(_:isImage:resolvedCatalogMode:)` でキャッシュを上書きする。上書きした鍵は `recordedOptionsResolved` に覚え、復元と作品パックの取り込みでキャッシュと一緒に消す。
- バッチの作品の帯：選んでいない作品なので上の道を通らない。帯の `.task` で、要求が `auto` の作品だけ保存文脈を 1 回読み（`resolveRecordedCatalog`）、印を付けて作り直す。
- 文言：帯の色カタログは「inku Default (自動に失敗し、既定)」。生成情報（`CreationWorkInfoView`）の色カタログの行は、印がある時だけ、作者が選んだ見本の形で「inku Default — 記述からの自動選択に失敗し、既定にした」（画像の作品は「inku Default — 画像からの…」）にする。「(自動に失敗し、既定)」は帯にだけ出す。印の無い作品は今までどおり名だけ。`ui-reference.json` は作り直さず、3 つの鍵（`colorCatalogAutoFailed`・`colorCatalogAutoFailedDescription`・`colorCatalogAutoFailedImage`）だけを日英に足した。
- 送りの直し（Sonnet の色カタログの段だけ `strict`）は core の `provider_wire` にあるので、macOS・iPhone は core を作り直して出すまで届かない。
- 確かめ：`DrawOptionsTests.testAnAutomaticCatalogChoiceThatFellBackIsMarked`、`LibraryClickWeightTests.testResolvedCatalogModeReplacesTheStripsCachedOptions`。画面の確かめは作品パックで f50a44a7 を取り込んで見る。

## 2026-12-06 ライブラリの切り替えのアイコンと、カードのプロバイダーを省いたモデル名（Web Build 1584）

Mac・iPad のライブラリを Web の Build 1584（product `0ad559b5c`、アイコンは `inkuIconShapes.ts`・`InkuIcon.svelte`、モデル名は `847fdc31f`）に揃えた。iPhone の一覧はこの形を使わない。

- アイコン（Web の `<InkuIcon>`）：「表示形式」「まとめ方」のボタンの文字の前にアイコンを置く（サムネイル `lib-thumbs`、リスト `lib-list`、時系列 `lib-chronological`、系譜ごと `btn-lineage-vertical`、記述ごと `tab-describe`）。「並べ方」には付けない。形は Web の `INKU_ICON_SHAPES` の SVG の部品の文字列を一字も変えずに写した表で、手で描き直さない。表と読み手・描き方は 2026-12-07 の段 0 で 105 形の全てを読む作りにした（上の「アイコンの土台」の節。表は `Views/InkuIconShapes.swift`、道具で作る）。既定は線（1.4、端と継ぎ目は round、塗りなし）。`InkuIcon` は 16 × 文字の倍率（`inkuTextScale`。Web の `calc(16px * var(--ui-text-scale))`）の大きさに拡げ、線の太さも同じ比で拡げる。色は文字と同じ前景の色。読み上げには出さない（`.accessibilityHidden(true)`）。
- ボタン：`InkuSegmentButton` に既定 nil の `icon` を足した。ある時は「アイコン・間 5・文字」（Web の `gap: 5px`）で、選んだ時に semibold になるのは文字だけ。無い時は前と同じ文字だけの view で、「描き方」（`DrawConditionsView.routeButton`）は渡さないので見た目は変わらない。`LibrarySegments` の options は `(value, icon, title, tooltip)` にした。吹き出しの表の行（`serverKey:` と `tooltip(` が同じ行）はそのまま。
- モデル名（Web の `modelLines(it, modelShortName)`）：`ModelNaming.cardLines` に、いつも見える `compact` の作り方を選ぶ `compactName`（`.shortModel` が既定でプロバイダー付き、`.modelShortName` は core の `resolve` の model id）を足した。Mac・iPad のサムネイルのカード（`LibraryView.gridCard` → `LibraryModelLineMemo.lines` → `LibraryModelLinesView`）だけが `.modelShortName` を渡し、「Gemini API / gemini-2.5-flash-lite」を「gemini-2.5-flash-lite」、「SIWC / gpt-5.1」を「gpt-5.1」と出す。ベンダー接頭辞は API の id の一部なので残る（`google/gemma-4-31b-it`）。行の吹き出しの全文（`full`）はプロバイダー付きのまま。「指示書のモデル:」「描画:」の札と、2 つのモデルが同じかの判定（記録された参照の比べ）は変えない。メモは iPhone の行と同じなので、キーに作り方を入れた。リスト（`Table`）・プレビュー・系譜・iPhone の行は今のまま。
- 確かめ：`InkuIconShapesTests`（InkuUITests。今は 105 形の全てを照らす。上の「アイコンの土台」の節）。`InkuAppCheck --library-release-only` にカード用の compact がプロバイダー無しで、全文はプロバイダー付きのままの照合を足した（既定の照合は残した）。

## 2026-12-06 工程の語・DB v18（相の筆 P9b）

Web・Server の P9a（Build 1585）に揃え、言葉で描くの書き手に工程の 3 語（削り跡・塗り残し・重ね描き）を使わせる切り替え `kotei` を macOS・iPhone に出した。

- 設定「描くときのデフォルト」の「記述」と「記述のバッチ」に「工程の語」（`drawDefaultsKotei`）を置く。Mac・iPad はオフ／オンの選択、iPhone はスイッチで、並びは構図・法則・配色の次。画像と画像フォルダには出さない（`DrawDefaultsSettingsView.optionKeys`）。既定はオフ。入力の欄と表示中作品の条件の帯（`DrawOptionPresentation.inputOrder`）には出さない。
- 送り方：親の無い新しい作品は、そのタブの今の選択（既定。作品を開いても core の `options_for_recorded` が既定のままにする）を送る。記述の描き直し・推敲（構図と法則・モデルの比べ）・開いた作品から描く子は、親の `kotei_requested` を引き継ぐ（`1` ならオン、ほかはオフ）。バッチは始めた時のタブの値、iPhone の記述は記述の既定を使う。`Bootstrap.request` は、オンの時だけ manifest に `kotei: true` を入れる（オフは今までと同じ設定）。デモはオフのまま送る。
- 記録：host は core の保存行に `host_options.kotei`（オンの時だけ `on`）を渡し、core の `saved_row` が効いた値を `kotei_requested` に書く（言葉で描くでオンの時だけ `1`、ほかの記述の作品は `0`、画像と DDL の直書きは無し）。`SavedRowFacts` は名前で読む。
- 記録の道：記述は、親の無い新しい作品も、開いた作品から入力欄の「描く」で描く子（`requestForCurrentInput` の親あり、`description_edit`。2026-12-08 から記述が同じなら `replay`）も、`recordsDrawOptions` を付けて、実際に使った描き方・写生・構図・工程の語・カタログの選び方を記録する（Server が子の実行でも `host_options` を記録するのと同じ）。前は親ありで付けず、子は言葉で描いても `draw_route` が `stages`・構図が `1`・工程の語が `0` になり、孫で工程の語が切れた。自動の題は今までどおり親の無い作品だけ。保存済みの作品は書き換えない。
- 作品の編集の窓（`makeSavedWorkEditRequest`、「記述を変える」・「写生なし／ありで描き直す」）も、型で描く・言葉で描くのどちらでも `recordsDrawOptions` を付ける。前は言葉で描くの時だけ付け、型で描くの子は写生をオフにしても `sketch_requested` が `1`、`catalog_mode` が無しになった。工程の語は、型で描くでは core の `saved_row` が `0` にする。保存済みの作品は書き換えない。
- DB v18（`migration-v18.sql`）は null 可の TEXT 列 `history.kotei_requested` を足す（v8 の描き方の列と同じ形）。既存の行は NULL のままで、後から埋めない（`SavedContextUpgrade` は変えない）。identifier は `swift-v18-kotei-requested`。新しい build が開いた DB を古い build は開けない。契約の `hosts.swift` は版 18・`swift-schema-v18.json`・`text_boolean_1_0` の対応を持つ。
- 作品パック：値の無い作品は `kotei_requested` を書かない（Server と同じ）ので、既存の作品のパックのバイトは変わらない。取り込みは値をそのまま入れる。
- 生成情報：「解釈」の「作曲フォールバック」の次に「工程の語」（説明は `provenanceHintKotei`）を出す。画像の作品には出さない。記録の無い作品は `N/A`。`ui-reference.json` は作り直さず、2 つの鍵（`drawDefaultsKotei`・`provenanceHintKotei`）だけを足した。
- 確かめ：`DrawOptionsTests`（作品の記録の照らしを戻した。開いても既定のまま）、`KoteiRequestedTests`（v17 から v18、パックの往復と省き）、`InkuAppCheck --read-and-draw-only`（既定オン・記録・開く・子の引き継ぎ）。

## 2026-12-06 ライブラリのカードの札とコメント、切り替えを描き方の形に（Web Build 1583）

Mac・iPad のライブラリを Web の Build 1583（product `5657c3044`、本体 `acce4b108`）に揃えた。iPhone の view（札もコメントも出さず、切り替えはヘッダーのメニューの Picker）は変えない。

- 札（Web の `isBatchLineLabel`）：サムネイルのカード（`LibraryGridCard`）は、記述の上のラベルが「#」と ASCII の数字だけ（`/^#\d+$/`）の時は出さない（`LibraryCardLabel.shown`）。バッチの通し番号は画像の左上に出ているため。「[demo]」「DDL」などほかのラベルはこれまでどおり出す。ホストの `savedDisplayLabels`、リスト（`Table`）の記述の列の札、系譜のカードは変えない。
- コメント：サムネイルのカードに作品へのコメントを出さない（カードは `note` を受け取らず、比べにも入れない）。リストの記述の列、プレビューのコメント欄（`historyPreviewCommentLabel`）、制作の作品情報のコメントは変えない。
- 切り替え（Web の `.library-segments`）：「表示形式」「まとめ方」「並べ方」を、記述パネルの「描き方」と同じ形にした。形は共通の部品 `InkuSegmentTrack`（`HStack` の間 2、内側の余白 2、地 `InkuColor.bg`、角 7、線 `InkuColor.border2`）と `InkuSegmentButton`（12pt・`.primary`、角 5、高さ 26、選んだ時は地 `InkuColor.bg2` と semibold。iPhone では accent に白字）で、「描き方」（`DrawConditionsView.routeButton`）もこれを使う（描き方の見た目は変わらない）。ライブラリの `LibrarySegments` は、ボタンを中身の幅にし（左右 8pt）、ボタンごとの吹き出しと選んだ時の `.isSelected` を残す。アイコンは付けない（Mac の描き方にも無い。表示形式・まとめ方には Build 1584 で付けた。上の節）。前の `LibrarySegmentTabs`（Web の旧 `.settings-tabs` の写し）は消した。
- 確かめ：`LibraryCardLabelTests`（隠す札・出す札）。吹き出しの表は 204 行のまま。

## 2026-12-06 ライブラリの記述を 1 行・左上はバッチの通し番号・「#」の右に G（Web Build 1579）

Mac・iPad のライブラリ（時系列のカードとリスト。iPhone の view は変えない）を Web の Build 1579（product `9a71def1a`、本体 `f8d36cd7c`）に揃えた。

- 記述（`LibraryExpandableTitle`、Web の `HistoryDescription.svelte`）：畳んだ時は 1 行目だけを改行せずに出し、行の幅で切る（省略の印は付けない）。1 行目は最初の `\r?\n` の前まで、改行以降を trim して空でない時だけ「2 行目以降あり」（`LibraryDescriptionLine.split`、Web の `descriptionFirstLine` の写し）。1 行目の自然な幅が行全体の幅 + 1 を超える時（「…」の幅は引かない）か 2 行目以降ありの時だけ、見えている字のすぐ後に押せる「…」（accent）を出す。押すと全文を折り返して出し、末尾に小さな「▴」（accent）を置く。「▴」は文の一部として折り返し、その上に押す的を重ねる（`Text.LayoutKey` で最後の字の位置を読む）。押すと 1 行に戻る。説明（吹き出しと読み上げ）は `historyDescriptionExpandTitle`・`historyDescriptionCollapseTitle`。「全文」「折りたたむ」の文字のボタンと、旧キー `historyDescriptionExpand`・`historyDescriptionCollapse` の引きは無くした。字の大きさ（14）・色・DDL の題の等幅は前のまま。
- カードの左上の数字（Web の `.manager-batch-line`）：世代番号から、バッチの通し番号に替えた。受領記録（取り込んだ作品は `imported_performance_contexts.context`）の `provenance.batchRunID` が文字列で `provenance.batchLineNumber` が整数の時だけ出す（`InkuDatabase.savedBatchLineNumbers`、`PipelineHost.savedBatchLineNumbers`、`AppModel.savedBatchLineNumbers`。頁の読み `loadWorkActionStates` で記述の上のラベルと一緒に読む）。記述の上の「#N」「DDL」のラベル（`savedDisplayLabels`）は今のまま（サムネイルのカードは Build 1583 から「#N」を出さない。上の節）。位置・大きさ・色は前の世代の印のまま、説明は `historyBatchLineNumberTitle`。
- 世代（Web の `.hash-generation`）：第 2 世代から、カードとリストの「#」のすぐ右に「G3」のように出す（押せない文字、secondary、semibold、カード 13・リスト 11、説明は `historyGenerationTitle`。読み上げは `historyGenerationTitle` に値として数を添える）。世代は `LibraryModel.generations`。リストの ID 列は幅 72 のまま。系譜のカードの丸い印、プレビューの「世代」、履歴帯は変えていない。
- 同梱の `ui-reference.json` を `export-web-reference.mjs` で `9a71def1a`（Web/Server v2.15.503、Build 1579）から作り直した。文言は日英とも、2 鍵が消え（`historyDescriptionExpand`・`historyDescriptionCollapse`）、1 鍵が加わった（`historyBatchLineNumberTitle`）。ほかの文言の差は無い。
- 吹き出しの表（`TooltipParityTable.swift`）：`HistoryDescription.svelte` の 2 か所（「▴」と「…」）、`HistoryManager.svelte` の通し番号と、カード・リストの G の 3 か所を足し、消えた `.manager-generation` の行を外した。2 つの部品の `web:` の行番号は `9a71def1a` の行に作り直した。表は 204 行（一致 193、除外 11）。Web は 205 か所で、残る 1 か所の差は `StatusLineIcon.svelte`（別の仕事）。
- 確かめ：`LibraryDescriptionLineTests`（1 行目の切り出し）、`InkuAppCheck --library-parity-only` にバッチの通し番号の読みの照合（run id の無い作品は出さない、ラベルは今のまま `#7`）を足した。

## 2026-12-04 描画の ChatGPT の失敗を接続の状態に出す範囲（I-738）

- 共通の試験データ`sign-in-cases.json`は60行（「failure scope: 」の9行を含む）で、`InkuAppCheck --sign-in-only`が通す。2026-11-14 の節の「21行」はその日の記録のまま残す。
- 失敗を出す側（`PipelineHost`の`onDiagnostic`の閉包）が、実行の開始時に固定した登録（`personalSession`の`profile_id`・`generation`）と今の登録（`ChatGPTPlanRuntime.state()`の active の`profile_id`・`generation`・`state`、無ければ null）を、coreの`sign_in_auth_failure_scope`（`ChatGPTPolicy.failureConnection`）に渡し、答えの`connection`を`PipelineProgress.providerDiagnostic`に添える。Swift は世代を比べない。coreを呼べない時は偽にしてログに残す。
- `AppModel`は、失敗の理由を実行ごとに常に`chatGPTFailureCodes`へ書く（その実行の画面）。画面全体の`errorText`は`connection`が真の時だけ書く。失敗した実行の文（`drawingFailureText`）も、ChatGPT の失敗は`connection`が真の時だけ`errorText`に書く（iPhone のホームも同じ）。ChatGPT 以外の失敗と`automationFailureMessage`は今のまま。

## 2026-12-04 作品名・DB v17・自動の作品名の設定（吹き出しの照合 段 3）

DB v17 は `history.title`（TEXT。名なしは NULL）を足す。Server の列と同じ置き場で、`history` の列であり、保存文脈の `config` の下ではない（core は平らな保存行に `title` を入れる。`saved_row.rs`）。`SavedWork.title` と契約の `hosts.swift` の対応が持ち、既存の行は NULL になる。規則は core の `work_title`（`InkuCore.workTitle`、uniffi の `work_title`）で、前後の空白を切り、空は名なし、100 字まで、制御文字・改行は誤り。`InkuDatabase.setTitle` が core に聞き、断られたら何も書かない（`PersistenceError.workTitle(.tooLong | .controlCharacter)`）。Swift に規則の写しは書かない。run が名を持たずに保存する子は親の名を引き継ぐ（`PipelineHost`。Server の `history.py` と同じ）。作品パックの取り込みは、他の host の名が core の規則を通れば保ち、断られた名は落とすだけで取り込みは失敗しない（Server の `stored_title`）。書き出しは名が NULL なら欄を省く。ライブラリの検索は名を見ない（core の検索計画 `library-search-cases.json` に title の欄が無い。Web と同じ）。

作品タブの記述の要旨の上に `WorkTitleLine`（Web の `WorkTitleLine.svelte`）を出す。名（押すと直す。吹き出しは「名 — 作品名を直す」）か「作品名を付ける」、1 行の入力と「保存」「取り消す」、Enter と Escape、空で保存すると名を外す、誤りの文 3 つは Web の `workTitle*` の鍵。iPhone には出さない。ライブラリのサムネイルのカードは、名があれば記述の上に出す。系譜グループは代表作品の名を先に出す（`HistoryManager.svelte:1273`）。

設定「作品名を自動で付ける」（`autoTitleLabel`・`autoTitleHint`。設定の描画の既定）は `DisplayPreferences.autoTitle` で、既定は切。`keepGenerationInfo` と同じく他の画面の設定と一緒に保存する（アプリにアカウントの `model_settings` は無い）。新しく描く保存する記述（作成タブ・バッチの 1 行・デモ。iPhone の形では持たない）は `GenerationRequest.autoTitle` を持ち、run の `authoring` へ `auto_title: true` を載せるのは親の無い保存する記述だけ（`GenerationRequest.asksForAutoTitle`。core は false を省く）。名を付ける流れそのものは core の状態機械のまま。スケッチの前に LLM を 1 回呼び、作られた名は保存行に入る（`saved_row.rs`、`SavedRowFacts.work`）。

## 2026-12-04 バッチの予測・記述ごとの並び・系譜の生成情報ボタン（吹き出しの照合 段 2）

Web にあって Swift に無かった 3 機能を、Web の規則を Swift に写して足した（Web は今の TypeScript のまま。core・Web・Server は変えない）。バッチのタイルに「残りの予測」「終了の予測」を足した（`BatchProgressCopy.forecast`・`remainingMinutes`・`endClock`。元は `features/batch/elapsed.ts`）。保存された作品の平均があり今の行が 1 以上の時に出て、1 秒ごとに更新する。残りは、今の 1 枚の後の枚数 × 平均に、今の 1 枚の平均の残りを足した値（平均を超えたら 0）で、分は切り上げ、終了は端末の時区の H:mm、日が違えば先頭に M/D を付ける。ライブラリの「記述ごと」に並べ方の切り替え（構図・モデル・時系列。`DescriptionOrder`・`DescriptionColumns`。元は `features/library/description-columns.ts`）を足した。形は「まとめ方」と同じ（Mac・iPad はセグメント、iPhone はヘッダーのメニューの Picker）で、「記述ごと」の時だけ出し、選んだ並べ方は表示設定の `libraryDescriptionOrder` に `libraryGrouping` と並べて覚える（既定と未知の値は構図）。今の 3 つの違いは Web に揃えた：名前の表に無い型は別の列（文字の昇順、「記録なし」の前）、列幅 160、列の見出しに型の図。モデルの列の見出しは `ModelNaming` の表示名を `modelHeadParts` で提供元とモデルの 2 行にし、吹き出しに完全な名を出す。iPhone の連続表示の順（`visibleIDs`）は選んだ並べ方に従う。Mac・iPad の系譜のタブに、作品のタブと同じ丸い「生成情報」ボタンを出し（右から 178、下から 14。系譜は下に 64pt の余白を空ける）、作品のタブのボタンと同じ処理を呼ぶ。iPhone は「作品の操作」のメニューに「生成情報」が既にあり、toolbar はタブに依らない。吹き出しの表は 201 行で、一致 188、除外 13（残りの 3 は段 3 の作品名）。試験：`BatchProgressCopyTests`（`elapsed.test.ts` の予測の事例）、`DescriptionColumnsTests`（`history-manager-description-mode.test.ts` の並びの事例）。

## 2026-12-04 吹き出しの対応表（tooltips-parity 段 1）

照合は、部品のタグの引数である `title=`（直前の `<` の次が大文字、例 `<WorkTitleLine title=...>`）を数えない。`apple/scripts/list-web-tooltips.py` も同じ規則にした。Web の対応先が吹き出しでなく `<a>` の本文だった行（`InputPanel.svelte:301`）は表から消した。部品はあって吹き出しが無かった 4 か所に吹き出しを足した：構図のチップ「型」「主の法則」（目標側・候補側。比べる相手があれば相手の値を添える）、止まった「構図と法則を変える」ボタン（編集した DDL の作品の時だけ理由を出す。Web と同じ）、構図の画面のモデル名（全文）。表は Web の 201 か所に対して 201 行で、一致 181、除外 20。除外のうち 10 は Web にあってアプリにまだ無い機能で、移す段を理由に書いた。「記述ごと」タブの吹き出しの文は Web の `tooltipHistoryDescriptionGrouped` に揃えた。

## 2026-12-04 DB v16 と起動時の中断の探し（step 5b）

DB v16 は小さな表 `execution_checks`（`execution_id` が主キーで `execution_snapshots(id)` を `ON DELETE CASCADE` で参照、`revision`）を足す。`execution_snapshots` の行は書き換えない。移行は最新 100 行（rowid の降順）を除く行の `(id, revision)` を入れる。起動の中断の探しは、`execution_snapshots` と `execution_checks` を LEFT JOIN して revision が違う行（印の無い行を含む）の id と revision だけを読み（snapshot の欄は読まない）、検査が済んだ行を読んだ時の revision で印づける（revision が進んでいれば何も書かない）。印を書くのは検査の後だけで、中断した実行を取り消した時は revision が進むので、次の起動でもう 1 回読まれる。探しは裏の検査より先に走る（AppModel）。裏の検査の長い読みに当たると印の書きが落ちたためだ。裏の検査は、通常に開いた query-only の接続を使う。SQLITE_OPEN_READONLY で開いた接続は、rollback journal では、別の接続の BEGIN IMMEDIATE を busy の待ちに入れず、すぐ SQLITE_IOERR_LOCK で落とす。core が `invalid/snapshot` と拒む記録（歳時記の移行がまだ要る物など）は取り消せないので、検査済みとして印を書く。`hasSavedWorks`・`executionHasSavedWork` は `id` の範囲引きで、別の実行の作品を拾わない。

## 2026-12-03 DB v15 と共通の表（K9 A2）

DB v15 は、経路が空で、保存文脈の最上位の `description_ddl` が null でないか `config.description_ddl` が null でない object の作品の `history.draw_route` を `read_and_draw` にする（Server の `draw_route_backfill` と同じ規則）。書くのはこの列だけで、移行の報告に埋めた数と飛ばした数を書く。host は文脈から経路を推測しなくなった。構図の形、画像の上限と形式、題・ラベルの UTF-16 の範囲、描く道筋の段の id、旧い設定のモデル参照の切りは core から読む。入力欄の行頭は Swift のままで、試験で `batch_line_positions` と照らす。

## 2026-12-02 保存文脈と DB v14

保存文脈の plugin 定義本体は内容の SHA-256 ごとに共有し、参照と共に同じ transaction で保存する。読み出しは core で使う形へ戻す。v13 の v1 文脈を移し、断られた行はそのまま残して報告する。VACUUM は行わない。

## 2026-12-01 モデルの送り先と一覧

macOS と iOS は、段と操作に応じたモデルの送り先と使用可否を共通 core の `send_target`、モデル一覧を `model_choices` から得る。API キーは渡さず、キーの有無だけを渡す。設定やサインインの状態が変わった後は、その状態から送り先を求め直す。前置のない古い参照の落ち先も core の段別の既定に従う。モデル一覧のサービスカードの並びは従来どおり Swift が整える。取得したモデルの ID と名前は core の `model_rows` で読む。URL は core と OS の両方の条件を満たす必要があり、LAN の HTTP に対する ATS の許可は維持する。ChatGPT プランのデモ記述生成は使用できない。

## 2026-12-01 作品のプラグイン文脈と DDL

新しい作品、保存作品、実行中の作品で使うプラグインの定義・lock・有効無効・診断と見本の可否を、共通 core の `work_plugin_context` から得る。保存作品の文脈は展開した使う形の bytes を渡し、実行中の文脈は保存された bytes のまま渡す。導入された package の読み取りと見本画像の置き場は Swift が扱う。取り込んだ定義が導入済みの定義と異なる場合や未導入の場合は診断に示す。DDL の書き出しと取り込みは共通 core の `ddl_export`・`ddl_import` で組み立てと検証を行う。壊れた定義を一つでも含む取り込みは全体を拒否する。書き出す歳時記は v4、版のないもの・v2・v3 の取り込みは v4 に移行する。

描画の保存行は `saved_work.build` の `row_facts` を既存の列へ写し、子作品への記録は `saved_work.read` の `inherit` から得る。色カタログの名と副題は `color_catalogs` の一致する ID から保存し、一致しなければ空とする。プラグイン診断は配列で保存し、旧 object も表示する。行の経過時間は引き続き実行全体の壁時計である。

旧 `inku.history_item` と `expanded_ddl` のみを持つ v2 package も core の選択に従って読み込み、取り込んだ語の表示名は DDL 本文の言語で決まる。DDL の書き出しでは null と旧本文の由来を保持する。

## 2026-11-26 保存した作品の文脈と DB v13

step 2c では保存した作品の文脈を共通 core の `inku.saved-work-context.v1` へ移す。DB v12 の保存文脈を検査し、effect の ACK と取り込んだ作品の文脈を共通 core の形へ書き直す。断りがあれば移行を拒否し、報告を残す。完了した移行は `migration-v13.sql` と識別子 `swift-v13-saved-work-context` に記録する。Swift の現行物理 schema の版は [`persistence/contract.json`](../persistence/contract.json) の `hosts.swift.schema_version` を正とする。後の節の v10 を現行とする記述は当時の記録である。

## 2026-11-26 取り込んだ作品の描き方の記録と DB v12

作品パックから取り込んだ作品の推敲の文脈は、作品 ID ごとに `imported_performance_contexts` に保存する。作品の削除時は対応する記録も削除する。移行は `migration-v12.sql` と識別子 `swift-v12-imported-performance-contexts` に記録する。

## 2026-11-24 系譜の世代

系譜の世代と木の最大世代は共有 core で数える。根を第 1 世代とし、祖先をたどって輪に当たった所で止める。iPad と Mac の制作画面の入口は「系譜 最大-今」と表示し、ツールチップで二つの数字を説明する。独立作品と未保存の作品は「系譜 1-1」、作品が無い時は「系譜」と表示する。

## 2026-11-24 作品欄の幅に合わせる操作

作品欄が 720 pt 未満の iPad と Mac では、表示中作品の条件を一行に畳む。開閉は作品を替えても保持し、開いた条件欄は高さ 96 pt の範囲でスクロールする。詞書は一つの丸ボタンで横書き・縦書き（対応する記述のみ）・非表示を切り替える。作品の操作は全画面を残し（展示は 2027-01-02 の節のとおり「⋯」に入る）、コピー、再現比較、生成情報、歳時記、書き出しを「⋯」にまとめる。詞書きの札は浮かぶ操作列の内側に寄せ、幅が足りない場合は列の上に置く。横書きの札を表示した fit では、作品と履歴送りが重ならないよう、画の幅から左右合計 120 pt を引く。広い作品欄は従来の操作列を使う。

## 2026-11-24 詞書きの表記と配置

縦書きでは文頭のバッチ番号（`#50` など）の各字を正立させる。角括弧の注と推敲方針の行は、縦横とも淡い色で表示する。制作画面の横書き札は中央に置き、文字は左揃えにする。置ける幅の 75% に収まるなら必要な幅だけを使い、それより長ければ置ける幅全体で折り返す。制作画面では、表示位置の設定は縦書きの置き場にだけ適用する。詞書きが表示されているとき、fit は札の外に作品を置く。横書きでは作品の上下の余白を等しくし、領域に余裕があれば各 24 pt 以上を確保する。縦書きでは作品を左右・上下中央に置き、札が指定した側の端の余白に収まるよう作品の幅を制限する。狭い画面では作品の表示幅を確保するため、縦書きの札の幅も抑える。札は fit 時の作品から 24 pt 離して置き、拡大・移動しても同じ位置に留まる。

## 2026-11-24 3D の見せ方

macOS と iPad の 3D ビューアは初回に立体で開く。選んだ見せ方（立体またはガラス）は `ddl3d.viewMode` に保存し、別の作品やアプリの再起動後にも使う。図形の選択と「選択に寄る」は廃止し、2026-10-18 の節に記録した選択操作を置き換える。

## 2026-11-17 歳時記 v4 と DB v10

iPad の歳時記は語をタップして作例を確認するよう案内する。挿入先の指示書がある場合、挿入できる語は同じタップで指示書に入る。iPhone の歳時記は読むだけで、語を押すと図と説明の窓が開く。

歳時記の窓と記述欄は、共有資産から束の順・見出しと類の並びを読み、同じ束の下に類を示す。あいだの束は資産の `relations_bundle`（現在 `where`）から読み、未定義の束は断る。画面比は `ground` の「じ」の末尾。語の説明は資産の `description` を優先し、無ければ Web の見本の効果の文に戻る。プラグインの語は最後に置く。

macOS・iOS は歳時記 v4 を使う。DB v10 は検証済みの控えを作ってから v3 の保存作品を共通 core で移し、断った作品、寄せた語の位置と定義内で寄せた参照の位置を記録する。Score・SVG・実行記録と effect の digest は変えない。v3 の DDL 書き出しも読み込み時に移し、変更数、寄せた語の位置と定義内で寄せた参照の数を結果に残す。寄せた語は画面に表示しない。

macOS の履歴帯は矢印キーでページをまたいで移動し、キャンバスとライブラリの `#` は作品 UUID をコピーする。生成情報にはコメントと段ごとのプロンプト digest を表示し、診断は Web の文で示す。自動バックアップの保持世代は確認のうえ削除または復元でき、復元前には現行 DB の控えを残す。作品編集メニューは Web と同じ3群・10項目で、AI自動推敲プロセスと取り合わせは無い（2026-11-13）。推敲の子はすべて通常の履歴に保存し、既存の中間作品は DB 移行で通常の履歴へ移す。移行前に SQLite の控えを作る。

このディレクトリは、macOS先行のnative SwiftUIクライアントとApple向け共通packageのworkspaceである。本書をSwift host固有の仕様正本とし、[SWIFT_SPEC.md](SWIFT_SPEC.md)を対応英語版とする。共有DDL、Score、prompt、authoring authority、pipeline状態遷移、seed、描画の意味は[製品仕様](../SPEC.ja.md)を正本とし、Serverを開発上のprimaryとして同じRust coreへ追随する。Swift側に意味処理を複製しない。

キャンバス上部は作品・系譜のタブの横に表示中作品の条件を入力欄の順に示し、狭い幅では帯を下へ折り返す。記録の無い値は N/A とし、画像作品には描き方・写生・構図を出さない。推敲メニューは作品の右上に重ねる。

最終更新: 2026-11-08。

binding／protocolの版は同梱Rust coreのversion report、描画層の版はrender metadataと[Serverの層定義](../server/src/inku_server/layer_versions.py)を参照する。本書へ共通engineの版定数を複製しない。macOSアプリの版とBuild番号は`apple/VERSION`・`apple/BUILD_NUMBER`を下限としてServer／Webとは別に採番する（初回は1.0.0／Build 1）。対応するServerの版はアプリの「inkuについて」と変更履歴に併記する。共有層の版が一致しても、host機能とnative UIの移植が完了したことにはならない。

作品識別`dh1`／`rh3`・正準JSON、指示言語の正規化と判定、記述ラベルの本文と除外位置はUniFFI経由で共有coreを呼ぶ。Swiftには同じ規則を複製せず、coreが返すUnicode scalar位置だけをmacOSエディタのUTF-16位置へ変換する。保存済みの識別値を書き換えない。`ExactJSON.text`は数値の表記を保持する転送用、`canonicalText`はcoreによる正準形とし、prompt用の空白付き`pythonText`は別の書式として保持する。

保存作品の「てざわりを変える」「支持体を変える」「配色を変える」の候補と差し替えも、UniFFIの`saved_variants`（`inku.saved-variants.v1`）へ委譲する。Swiftは保存した親の条件を渡し、てざわりの作成ボタンを押すたびに新しいUInt64乱数を渡す。支持体の地の文は保存した指示言語を渡し、無ければcoreの共通判定を使う。子の付記はcoreの答えを保持し、配色は`color_arrangement_index`と`catalog_id`だけとする。配色番号と総数はcoreの十進表記を保持し、UInt64へ切り詰めない。断りはcoreの`detail`をそのまま表示する。既存作品と保存済み付記を書き換える移行は行わない（2026-10-17）。

## 更新ルール

- `SWIFT_SPEC.ja.md`をSwift仕様の正本とする。
- Swift仕様を変更するときは日本語を先に更新し、その意図を保った翻訳・要約として`SWIFT_SPEC.md`を同期する。英語版だけに仕様・要件を追加しない。
- 確定した実装変更と残る範囲は本書の日付付き節へ記し、製品の変更履歴は共通の[CHANGELOG.ja.md](../CHANGELOG.ja.md)／[CHANGELOG.md](../CHANGELOG.md)へ同期して記す。Swift専用CHANGELOGを分けない。
- 共通の意味や保存契約を変更する場合は、それぞれの正本を更新する。本書はSwift hostの適用範囲を説明し、独自の共通仕様を作らない。
- sourceと再現手順を公開文書に記す。生成binary、model、log、credential、端末識別子や非公開の作業記録を追跡対象に含めない。

## 2026-11-15 構図と法則のアップデート

作者の指示「構図と法則のアップデートをswiftに実装」。作者の答え：範囲は Web の全ての部分（名と左の欄・命題の行・候補の札・系譜の辺、物のつなぎと親の構図、記述ごと、構図と法則を変える・物の置き場・命題）。Server にだけあった決まりは共通coreへ移し、Swift はその入口（`composition_names`、`chunk_moves` の `work_boxes`・`place`、`composition_rules` の `walk`・`metadata`、`description_groups` の `group`、`composition_theses` の `request`・`retry`・`digest`）を呼ぶ。決まりを Swift に写さない。

- 名と図：画の型・法則・配色の法則・役・種類・置き場の名は、coreの名の表から引く（表に無い時は記号のまま）。画の型と法則の図 26 は、Web の `figures.ts` を `export-web-reference.mjs` で `composition-figures.json` に写し、前景の色で描く。
- 左の欄：題は「表示中作品の写生・構図・指示書」。写生と指示書の間に「構図と法則」の節。畳むと命題（2 行まで）と画の型・主の法則、開くと命題・画の型・主の法則・法則・配色・理由・物の一覧。畳みの状態は表示の設定に保存する。直す入口（構図と法則を変える・配置を変える）は記録のある作品だけ。
- 命題の行：作品の画の上の条件の帯の下に 1 行。記録の無い作品では出さない。
- 自分の記録と親の構図：保存した Score の描き直し（再描画・道具・地・色カタログ・配色・はめ込み）の子は、親の記録を写して持つが、それを自分の記録とせず（再描画は DDL が親と同じ時だけ。2026-12-08 の I-736）、coreの `walk` で「親の構図」として出す（「この作品は『〈種類の名〉』の子です。」の文と印）。保存の道は変えていない。
- 生成情報・進み・系譜：法則は「名（記号）」。作者が名指した型・主の法則・命題に印、命題には「（作者が書いた）」「（AI が出した）」。系譜の `composition_form_change` の名は「構図と法則」で、「何から何へ」（画の型・主の法則・命題・配置）を出す。
- 候補のカード：構図の記録を持つ候補は、画の型・主の法則の札と命題を出し、押すと対象と候補を左右に並べる。
- 物のつなぎ：節を開いた時だけcoreの `work_boxes` を呼び、物の行・画の枠・指示書のまとまり・詞書きの語をつなぐ（Mac は載せる、iPad は押す）。紙にはめ込んだ作品では画の枠を出さない。
- 記述ごと：ライブラリのまとめ方を時系列・系譜ごと・記述ごとの 3 つにした（前の 2 択の値は読み替える）。束ねはcoreの `group`、組の中は画の型の順の列と「構図の記録なし」の列。割合・順位・グラフは出さない。
- 構図と法則を変える：前の「構図の形を変える」を作り替えた。「何を変えるか」は画の型・主の法則（18 の札と 1 行の説明）・命題（自分で書く 1 案、AI に別の命題を出させる 4 案）。命題の案は、coreの頼む文を作品の接続で 1 回送り（`generate_normalized_ddl` の印）、断られた答えは 1 度だけ問い直す。
- 配置を変える：言葉で描くの作品（物の枠が返る作品）では、物を選んで置き場（黄金分割の交点 4・三分割の線 4・中心）を押す画面になり、押すたびにcoreの `place` で 1 案を描く（送信なし）。今の置き場と押せない理由はcoreの答えから出す。保存した子は記述固定になる。物の枠が返らない作品では、今の画面（原理に沿う・偶然に委ねる）のまま。
- モデルを変える：候補を対象の作品と同じ描き方（描き方・構図のあり・なし・写生）で描き、子に構図の記録が残る。
- 保存する辺の記録（`composition_form_change`・`model_comparison`・`layout_change`）は、coreの `metadata` の答えを書く。coreが断った時は保存しない。
- 「構図と法則を変える」と「配置を変える」の窓の左のパネルは、Web の形にした（推敲対象は小さな画の横に今の札と命題、「何を変えるか」は 1 本の切り替え、型・法則の行と札は図つきで選んだ物に強調色の地、変わらないもの・決め直すものは枠のある表、1 案・4 案は幅いっぱい）。一覧は中身の高さで止まり、長い時だけ送る。変わらないもの・モデル・作るボタンは、一覧のすぐ下に続ける。「推敲する」のメニューは Web の形（題の帯、群の見出しと区切り、1 行の項目、右端の LLM の印）で、窓の中に出す（作者の指摘 2026-11-15「web版より貧相」「メニューが見づらい」）。新しく描いた子にも描き方の選びを記録し、その子を推敲する時に使う。
- 席のマスコットのずれは、席が描き始めた時に引く（Web と同じ）。

## 2026-11-15 推敲の LLM の窓のモデルの選び

作者の指示「swiftについても、変更を反映（モデル選択と演奏）」（Web は v2.15.351）。作者の答え：効く範囲は「この推敲だけ」。

- 「記述を変える」「写生なし／ありで描き直す」「構図の形を変える」の窓に、次に描く条件と同じ「モデル」の行（名前と「変更」）を置いた。記述・写生の窓は footer の頭、構図の形は「1案を作る」「4案を作る」の上。
- 初期値は、窓を開いた時の描画ボタンのモデル（次に描く条件）。「変更」は次に描く条件と同じモデルの選び（LLM）を開き、決めたモデルはその窓の描画（stage1・stage2 とも同じモデル）にだけ使う。次に描く条件のモデル、モデルの設定、思考の表示の設定は変えない。開き直すと初期値に戻る。
- 「構図の形を変える」は、前の親の作品のモデルをやめ、このモデルで描く。Web の「構図と法則を変える」の主の法則の選びと命題の案は、まだ移していない。
- 「モデルを変える」と「配置を変える」は変えない。
- 「写生なし／ありで描き直す」の実行のボタンを、「演奏する」から「描画する」（`submitBtn`。記述を変えると同じ）にした。

## 2026-11-15 ChatGPT でサインイン（step 6、片付け）

作者の指示「step6を実行」。共通coreが古い名（`chatgpt_*`）の action と、ホストから呼ばれない部品を断るようになったので、Swift は外から呼べる名だけを呼ぶ。作者に見える変化は無い。

- 名：coreへの呼び出しは全て`sign_in_<名>`に`"service":"chatgpt"`を付ける（`model_catalog`：`flow_start`・`flow_next`・`publication`・`publication_update`・`offered`・`usable`・`auth_constants`・`auth_session`・`auth_publication_input`・`auth_publication_active`・`auth_operation`・`auth_quota_failure`・`auth_endpoint`、`provider_wire`：`request`・`vision_request`・`stream`・`error`・`transport`・`failure`）。
- 消した物：試験からしか通らなかった ID token の確かめ（`ChatGPTIdentityVerifier.verify`。署名の確かめ`signatureValid`は手順の`verify`の todo のために残る）、email の数の書き直し、モデル一覧の送り先と読み（`ChatGPTWire.modelsEndpoint`・`catalog`）、使われなくなった関数。
- coreの値にした物：登録の上限（8 件）と戻りの頭の上限（16 KiB）は`sign_in_auth_constants`の`registrations`・`callback_header_bytes`から読む。手順の`http`の todo は`answer_limit`と`error_limit`を必ず持ち、無い時は送らない。2xx でない答えの上限は、前は全ての送信で 64 KiB だったが、coreの`error_limit`になった（描画・Vision と失効は 64 KiB のまま、サインインの token の交換と更新は 1 MiB）。session が今の登録のものかは`sign_in_auth_session`だけが決める（Swift の UUID と世代の確かめを外した）。
- 残した物（作者の答え）：送り先の二重の確かめ（`ChatGPTEndpoints`の`auth.openai.com`・`api.openai.com`の`/v1/models`・`/v1/responses`と、手順の`http`の確かめ直し）。その値がcoreの`issuer`・`resource`と食い違わないことを試験で確かめる。`"chatgpt"`の id の直書きもそのまま。
- 試験データ：閉じた部品の行はcoreの`sign-in-part-cases.json`に移った。Swift の確かめは、共通の`chatgpt`の節の送信・流れ・失敗・入出力の 166 行（一覧 8 行と送り先 1 行が無くなった）、認証と公開の 21 行と addendum の 4 行、11-15 の 14 行、手順の 122 行を読む。

## 2026-11-14 ChatGPT でサインイン（接続は 1 つ、client_id を捨てない）

作者の指示（2026-11-14「選択　再認証　接続解除　削除　の部分の挙動がゴミ」「アクションとして等価でも無いし、プロセスが繋がっているわけでもない。考え直して。」「複数登録ある前提がいらない。」）と、作者が選んだ「client_id を捨てない」。OpenAI の資料では登録を消す API が無く、inku が client_id を捨てて登録し直すたびに、OpenAI 側に消せない項目が増えていた。共通coreの`sign_in_connection_view`と手順の答えを使う。

- 接続の頁：登録の一覧・「選択」「削除」「接続状態を確認」・未完了の登録の行・「新しい個人プロファイルを接続」をやめた。状態の文と名札、その状態の操作 1 つ（coreの`primary`：「ChatGPTにサインイン」「プラン利用を許可」「利用枠を確認して再試行」「新しい登録でサインイン」）、サインインの最中の操作、「利用枠を管理」を出す。状態の文は毎回coreの`status`から出し、前の操作の結果を持ち越さない。
- サインアウト：離れた節に置き、押すと確かめの文と「サインアウトする」「やめる」を出す（1 行に 1 つ）。失効を送って token を消し、client_id と公開モデルの設定は残す。その下に「ChatGPT の設定で inku の接続を外せます。外した後のサインインは、新しい登録になります。」を出す。
- サインインは、coreが保管の 1 つの登録とその client_id でやり直す（profile id を渡さない）。前と違うアカウントの時は、状態「前と違うアカウントです。新しい登録でサインインしてください。」と「新しい登録でサインイン」（`new_registration`）。再認証の時は、coreが残した id token を`id_token_hint`に送る。認可の URL はログに出していない。
- 起動の時に 1 度、coreの手順`tidy`で、選んでいる登録のほかの登録と、完了しなかった登録を片付ける。
- 説明の文は、iOS では「保存作品はこの端末の同じライブラリに残ります。」（前は iOS でも「このMac」）。
- 登録ごとのボタンが iOS のフォームの 1 行に並び、1 つを押すと全部が応えていた不具合も、この形で無くなった。

## 2026-11-14 ChatGPT でサインイン（step 5、手順を「次にすること」の形で）

ログイン・tokenの利用と更新・モデル一覧の取り直し・接続の解除・削除・選択・上限の停止と再開を、共通coreの`sign_in_flow_start`・`sign_in_flow_next`（step 6 までの名は`chatgpt_flow_start`・`chatgpt_flow_next`）が答える「次にすること」（todo）を順に行う1つのdriverで回す（`ChatGPTFlowDriver.swift`。作者の答え：一度に作る、食い違いは推奨の表）。手順の順番と判定、HTTPの欄とフォームの符号化、保管に書く登録はcoreが決める。

- ホストに残す物：錠（`edit`・`refresh`・`wire-<登録>`のflock）、保管（`profiles.sealed`。core の形`profiles`・`registrations_pending`・`active`との写しは読み書きの時に行い、Swiftが読まない欄は`coreExtras`にそのまま持つ）、乱数、戻りのソケット（`ChatGPTLoopbackListener`は受けた要求の頭のバイトを渡し、coreの答えをそのまま書くだけになった）、HTTP（ephemeral、redirectを拒む、todoの締め切りと上限、入出力の失敗はcoreの3種）、署名の確かめ（CryptoKitと`SecKey`。鍵の形の確かめは残す）、ログインの窓（Macの既定のブラウザ、iOSのログインの画面）、時差（その日時の`TimeZone.current`）。
- 送信の途中の一覧の確かめは、送信が持つ`wire`の錠をcoreの一覧の手順にも使う（同じ錠を2度取らない）。
- 変わる物（推奨の表）：試みの数は本当の数を渡す。戻りの頁は、英語の1文の平文から、日英のHTML（表示の言語、`no-store`・`Referrer-Policy`・`Connection: close`）になる（作者に見える変化）。tokenの交換・更新・失効のフォームは、coreが欄の順のまま作る本文を送る（鍵の並べ替えと空白の`%20`をやめた）。再認証はcoreの`preserve`の答えを保存し、上限の停止と再開もcoreの答えを保存する。`chatgpt_auth_http`の`type_error`は`chatgpt_auth_unavailable`。登録の数はcoreが完了と未完了を分けて数え、Swiftの8件の確かめと締め切り300秒の補いは消した。失効の前にdiscoveryの答えを確かめる（Serverと同じ）。
- 確かめ：共通の試験データ`server/tests/data/sign-in-flow-cases.json`の106行（要求と答えの組）を、SwiftのUniFFIの口で通して答えの全体を照らす（`SignInFlowCasesChecks`）。ログインの全体は、本物のソケットと作り物のHTTPで`ChatGPTReauthCatalogTests`が通す。

## 2026-11-14 ChatGPT でサインイン（step 4、送信の道）

送信先・header・鍵の付け方と、入出力の失敗の分けを、共通coreの`provider_wire`の答えで作る（作者の答え：時間切れの文を足す、`Accept`は両方に付ける、読めない流れは再試行する）。2026-10-17の節の`provider_wire`のactionに、`chatgpt_models_request`と`chatgpt_transport`が加わった。

- 送信：`/responses`（描画・Vision）は`sign_in_request`・`sign_in_vision_request`（step 6 までは`chatgpt_request`・`chatgpt_vision_request`）の答えの`url`・`method`・`headers`・`auth`・`error_limit`で送る（`ChatGPTWire.Endpoint`）。モデル一覧は、この節では`chatgpt_models_request`の答えで送り、step 5 からはcoreの手順の`http`の todo で送る。`/models`に`Accept: application/json`が加わった。送る前のURLの確かめ（`ChatGPTEndpoints.validate`）は残る。一覧の答えの上限はcoreの`answer_limit`。
- 入出力の失敗：時間切れ（処理の締め切り・認証の錠・`URLError.timedOut`）、接続の失敗（ほかの`URLError`・ほかの例外・HTTPの答えでない）、上限を超えた答えは、coreの`sign_in_transport`（step 6 までは`chatgpt_transport`）の印・種類・次の行動で返す。
- 読めない答え：流れと一覧が読めない時は、coreの`code`・`failure`・`action`をそのまま持つ。流れがJSONとして読めない・形が違う時は`malformed_payload`（pipelineが再試行する。前は`provider_rejected`で再試行しなかった）、UTF-8でない時は`provider_rejected`のまま。失敗の答えの本文と一覧は、本文の文字列のままcoreに渡す（`body`）。
- 文言：失敗の表（`ChatGPTStatusCopy`）に、時間切れ（「ChatGPTの応答が制限時間内に返りませんでした。時間を置いて再試行してください。」）と、応答の形の失敗（`chatgpt_response_invalid`・`chatgpt_response_too_large`、「ChatGPTの応答を描画のデータとして受け取れませんでした。形式の診断が必要です。」）を足した。前は「ChatGPT でサインインの接続を確認してください。」に落ちていた。
- 確かめ：共通の試験データの`chatgpt`の節の送信・流れ・失敗・一覧・`chatgpt_failure`・`chatgpt_models_request`・`chatgpt_transport`の175行を、core自身とSwiftの受け手の両方で読み、送信先とheaderは`URLRequest`で照らす。

## 2026-11-14 ChatGPT でサインイン（step 2）

接続の状態の見せ方と公開の編集を、共通coreの`sign_in_connection_view`・`sign_in_publication_draft`の答えで出す（作者の決定：見せ方はWebに揃え、文言の表はホストに残す）。

- 接続の頁（`ChatGPTPlanSettingsView`・`ChatGPTPlanSettingsModel`）：上の状態の行・上の操作・試みの最中の操作・未完了の登録・登録ごとの状態の印と操作・接続済みの案内を、coreの答え（`SignInConnectionView`）から出す。上の状態の行は直前の失敗の印だけを`ChatGPTStatusCopy`で出し、自由文の知らせ（選んだ・再試行を許可した、など）はやめた。解除・削除の後は、失効を確かめられなかった時だけWebの「失効は未確認」の文を出す。
- Macでは、試みの最中に「認証画面をもう一度開く」を出す（ブラウザで開き直す）。iOSはログインの画面がアプリの上にあり、閉じると止まるので出さない。
- 未完了の登録は、登録の一覧の前に、client idを添えて出す。使用量の頁は、状態を読めていない時も上の操作に出す。
- サインアウトは、削除と同じく、押すと確かめの文と「サインアウトする」「やめる」を出し、確かめで実行する（作者の答え）。
- 「ChatGPT でサインインを有効にする」のトグルと、登録8件で新しい接続のボタンを止める所を外した（作者の答え、Webに揃える）。サインインの操作が接続を有効にし、予約の`chatgpt`のサービスを足す。登録の上限の確かめ（`chatgpt_profile_limit`）は残る。
- `ChatGPTModelsSheet` は `SignInPublicationDraft` から選択・未保存・取り直しと保存の可否を取得する。全選択は公開可能なモデルだけを選び、変更がなくても一覧順の公開モデルを保存できる。評価は `sign_in_publication` の行から読む。
- 確かめ：`InkuAppCheck --sign-in-only`が共通の試験データの48行と、Swiftが作る要求（見せ方・編集）をcoreで照らす。

## 2026-11-14 ChatGPT でサインイン（step 1）

作者の指示（2026-11-14「web/swift/androidのモデル設定、モデル選択で、chatGPTを先頭に変更。」）と、正式の名（日本語「ChatGPT でサインイン」、英語「Sign in with ChatGPT」、略称「SIWC」）。共通coreの`model_catalog_json`の`provider_groups`・`sign_in_services`・`resolve_display`を使う。

- 並び：設定の保存の読み書き（`ProviderCoreSettings.fromCore`）、ChatGPTの公開の写し（`SettingsModel.mirroringPersonalPlan`）、接続を有効にした時の足し（`ChatGPTPlanSettingsModel.setEnabled`）は、ChatGPTの接続を末尾に足さず、coreの`provider_groups`の並び（サインインの接続が先頭、ほかのサービスは今の順）にする（`ProviderCoreSettings.orderedBySignIn`）。モデル設定のカード（`SettingsModel.serviceCardProviders`。Ollamaを前に出す並べ方はその後ろで今のまま）、モデル選択（`BatchModelPickerView`）、比べ（`ComparisonModel`）も同じ並び。この写しは起動時と各モデル一覧の前（`BatchModelPickerView`、iPhone の描く準備）に走る。Serverと同じく、公開の読み取りに失敗した時は何も変えず、サインインしていないと分かった時だけ一覧を空にする。
- 名札：接続の名は、coreの記述の名札を表示の言語で使う（設定の節・ChatGPTの頁の見出し・モデル設定のカード・公開モデル選択の題）。モデル名の表示だけは、coreの`resolve_display`の`display_name`と`strip_label`を使い、ChatGPTは `SIWC / <id>` と表示する。端末に保存したmodel labelは画面に出さずAPIのidを使い、保存値は書き換えない。
- 文言：接続の名を言う字を替えた（「ChatGPT でサインインを有効にする」、有効・無効にした知らせ、失敗の文の既定・無効・起動入口・未接続。未接続は「ChatGPT でサインインしてください。」）。利用者のプランそのものを言う字（「本人のChatGPTプランで描画できます。…」など）は替えない。記述タブのモデルの横の使用量の頁へのリンクは「利用枠を管理」（Webの`chatgptManageUsage`）にし、頁のURLはcoreの記述から読む。使われていなかった訳の2行（「個人ChatGPTプラン」「Personal ChatGPTのモデルは…」）を消した。
- 変わらない物：id `chatgpt`、モデル名`chatgpt:…`、失敗の印、送信・保存・作品の記録。Webのコピー（`ui-reference.json`）の`chatgptPlanLabel`は名札に使わなくなった（Webの文言の写しは、WebのServerの変更と合わせて書き出し直す）。
- 確かめ：共通の試験データ`sign-in-cases.json`の21行を、アプリと同じ口（`InkuCore.modelCatalog`）で通し、答えの全体を照らす（`InkuAppCheck --sign-in-only`）。

## 2026-11-20 iPhone の画面の文字

iPhone の一覧・作品・指示書・歳時記・推敲の頁と、そこから開く窓では、inku の文字サイズ設定に 17/14 を掛け、`inkuFont` の最小を 13pt、標準部品の Dynamic Type の下限を xLarge とする。iPhone の主な小型操作は 44×44pt 以上の押せる範囲を持つ。iPhone の設定も 17/14 と xLarge の下限を使う。Mac・iPad は従来の倍率を使う。

制作の系譜は Mac・iPad のキャンバスの寸法に影響しない。起動時は、直近 100 件の描画ログの記録から前の起動で中断された実行を core の cancel イベントで「停止済み」にする。送信の再開は行わず、確認・編集待ちや終了済みの記録は保つ。

## 2026-11-13 iPhone のライブラリの全件スクロール

作者の指示（2026-11-13「iphoneのライブラリは、写真アプリのように全件スクロール表示として」）。並びは「新しい作品が上」（作者の選択）。ページ送りをやめて縦に続けて読む（`LibraryModel.continuous`）。今は系列を 2 列に並べる。形は上の「iPhone の画面」の節を参照。

## 2026-11-13 iPhone の描くときのデフォルトの保存

描くときのデフォルトは変更と同時に保存する。ページの先頭で自動保存と、記述・記述のバッチへの反映が次の「新規作成」になることを案内する。iPhone の案内は「作る」で次に描く時からの反映とする。保存に失敗したときだけ、変更した欄の下に赤い失敗メッセージと「もう一度保存」を表示する。起動時は作品データベースを開く前にデフォルトを復元する。

作者の報告（2026-11-13「iphoneの描くときのデフォルトのモデルの選択の設定が保存されない」）。シミュレータで再現した：頁を開いて下までスクロールする前は、モデルの行を押してもシートが開かず、下まで送ると遅れて開いた。上で変えた値（「構図・法則・配色」など）も、初めて下まで送ると保存済みの値に戻った。

- 原因：iPhoneのフォームは、画面に入った節だけを作る。2026-11-09の直し（節の並びに付けた修飾子が節ごとに配られ、シートが開いてすぐ閉じた）で、開いた時の読み込み・接続の名の読み込み・モデル選択のシートを、一番下の「デフォルトを保存」の節にだけ付けていた。その節が作られるまでシートは出ず、作られた時に読み込みが下書きを保存済みの値で上書きしていた。
- 直し：iPhoneでは、読み込みを各節（今は記述と画像）に付け（最初に見えた行が1度だけ読む）、モデル選択のシートと接続の名の読み込みは、その節のモデルの行（押すボタン）に付ける（`pickerTab == tab`）。節に付けた修飾子は節の各行に配られるので、シートを節に付けると1つの押しに6枚ほどのシートが応え、1回目の押しでは開かなかった（Build 154の画面の確かめ）。押した行は画面にあるので、そのシートは必ず効く。MacとiPadは今のまま。

## 2026-11-13 配置を変えた子の名

作者の選択（2026-11-13「伝える」）。Web（product `3a90dea84`）と同じく、派生の種類`layout_change`の日本語の名を「構図」から「配置」に替えた（生成情報の詳細と系譜の札）。step 3から、この子は物を1つ別の置き場へ動かした子である。英語は"Layout"のまま（Localizable.stringsの鍵「配置」はほかの所で"Composition"と訳すので、生成情報では日英を直に書く）。Webが同じcommitで足した、配置を変えた子の「親の構図」に動かした物を今の置き場で出す表示（Serverの`composition_inherited.places`）は、macOSでは作っていない。

## 2026-11-13 iPhone のカメラ

作者の指示（2026-11-13「iphone版に、andorid版と同じく、画面下のアイコンからカメラ撮影→画像から描く、の機能を実装。画像タブのカメラ撮影は削除。モデル選択機能はカメラ機能には付けず、デフォルト値として設定されたモデルを使用する。」）。

- 入口は記述の窓（`PhoneDrawSheet`）の右上。窓を閉じ終えてから `PhoneCameraFlow` を始める。
- 使う条件：設定「描くときのデフォルト」の「画像」の値（画像を読むモデル・色カタログ・キャンバス）。カメラにモデル選択は付けない。
- 押した時の確かめ（`PhoneCameraFlow`、この順。Androidと同じく撮影の前にモデルを確かめる）：描いている間・バッチの間・別の窓の間は「描いている間は撮影できません」。確かめ待ちなら確かめの窓を開く。既定の画像を読むモデルが空・使えない・APIキーが無い時は、窓の代わりに「描く準備」の頁（`PhoneDrawGuideView`、画像を読むモデル）を開く。「描けます」になったら「撮影する」で撮影の確かめをやり直す。起動して初めて画像を送る時は、送信の注意の窓。カメラを使えない機器（シミュレータ、スクリーンタイムで止めた機器）は「この機器ではカメラを使えません。」。通れば標準のカメラの画面（`UIImagePickerController`）を全面に出す。
  - カメラは画像タブの一時選択とは別に画像の既定を使う。保存した ChatGPT モデルが使えなければ、その名前と使えないことを示す。
  - 注意の窓の「了解して描画する」の後のカメラ（またはカメラを使えない窓）は、注意の窓が閉じてから0.45秒おいて開く。窓が閉じる途中に次を出すとSwiftUIが捨てる（2026-11-13の画面の確かめ、Build 146で次の窓が出なかった）。撮った後に出す窓も、カメラの覆いが閉じてから出す。
- 撮った後はすぐ描く：描かれる様子の頁を開き、「画像」の既定の条件の頼みを直に送る（`AppModel.drawPhonePhoto`）。言葉の代わりに写真を場面に出す。写真の来歴は Exif だけで、ファイル名は入らない。カメラを開いている間に描けなくなった時、停止や失敗で終わった時は、写真を残して理由を出し、同じ写真で描き直せる。写真を読めない時は失敗の文を出す。
- 確かめ：送信なしの試験`CameraDrawTests`（既定の画像の条件、使えない既定とほかの実行の時の断り、失敗の後に写真が残る事）。2026-11-13 に実機 iPhone 14 Pro Max（Release Build 149）で撮影から描くまでを確かめた。
- 画像タブの「撮影」は iPad にだけある。
- 撮った写真は今までどおり残さない（作品と一緒にも写真アプリにも。Androidは元の写真をアプリの中に残す）。
- Macの画面と振る舞いは変わらない。

## 2026-11-13 AI自動推敲プロセスと取り合わせの廃止

作者の決定（2026-11-13「メニューについては10種類に削減」、選択UIで「3 つのアプリとも消す」）で、Web（product `a3a2ef002`）に続いてmacOS・iPadからも消した（step 0 の 0c）。

- 作品編集メニューは3群・10項目（「色と質感」4、「形と指示書」2、「記述から描き直す」4）で、Webの`WorkActionMenu.svelte`と同じ並び。群「AIに任せる」と「AI自動推敲プロセス」（法則の手・取り合わせの手・まとまりの手）、「記述から描き直す」の「取り合わせ」を消した。
- 消した物：自動推敲の実行と画面（`AutonomousRefinementModel`・`AutonomousRefinementView`）、取り合わせの窓（`JuxtaposeModel`・`JuxtaposeView`・`InkuHost.Juxtaposition`・`AuxiliaryProvider.juxtaposition`）、保存作品からの法則の手の要求（`makeSavedLawsRequest`・`GenerationRequest.savedLawsDirection`・pipelineの`saved_laws`）、まとまりの手の送信（`sendChunkPrompt`）、取り合わせの候補の読み出し、辺の記録の書き換え（`setLineageEdgeMetadata`）、UniFFIの`juxtaposition`・`autonomousRefine`・`chunkMoves`のSwiftの包み、奥書の窓に残っていた画像助言の道（`AuxiliaryMode.advice`・`requestAdvice`・`adoptAdvice`）、その確かめ（`--shared-autonomous-refine-only`・`--saved-laws-stages-only`・`--auxiliary-provenance-only`・`--chunk-move-only`・`--shared-juxtaposition-only`・`--juxtaposition-only`）。coreのexportは、この統合の後に消す（0d）。
- 残した物：古い作品の記録と読み手。系譜の詳細の「AIの手」の行（`ai_move`、`ChunkMoveText`）、派生の種類の札（`laws_change`・`chunk_move`）、記述固定の判定。`--lineage-migration-only` は当時の検査で、現在は廃止。
- 端末の保存物は消さず、読まなくするだけ：実行の記録`<DB名>.autonomous-runs.json`と、`interface.json`の`autonomousRefine`（読み込んでも無視し、次に設定を書く時に落ちる）。
- 吹き出しの照合はWebの185か所（取り合わせの`title=`が1つ減った）。奥書の窓から「元の作品は保持し、新しい子を系譜に保存します。」を外した（奥書は子を描かない。画像助言の名残）。
- 前から落ちていた確かめ2つを直した（作者の指示）。`--lineage-migration-only`は、今のDBに`user_version = 4`を書く作り方が版6から表と移行の名の照合で断られていたので、同梱のSQL（`schema-v1`と`migration-v2〜v4`）で本物の版4のDBを作り、版4にある列だけを写してから版9まで移行する。描く前に次の描画モデルも選ぶ。`--refinement-only`は、作り物が古い形の答え（`normalized_ddl`の文）を返して親の指示書が用紙の1行だけになり、配置の候補がすべて親の指示書のまま親のモデルを記録していたので、段ごとに答える作り物（`LawsColorsCheckProvider`）に任せる。候補の指示書は、その候補が選び直した範囲（変えなければ親の指示書）と照らす。
- これより前の日付の節にあるAI自動推敲・取り合わせ・画像助言の記述は、その時点の記録である。

## 2026-11-09 Web にあって Swift 版に無かった部品（step 1）

Mac と iPad の両方に、Web と同じ形の部品を足す。

- バッチの進み：走っている間ずっと、描画中の表示の上に 2〜3 枚のタイル（「行」「開始から」「1 枚の平均」）を並べる。行は計画全体の中の位置で、再試行の巡や再開では「計画の行数 − その巡の行数 ＋ 巡の中の位置」と読む。開始からと平均は `m:ss`（1 時間からは `h:mm:ss`）で出し、吹き出しは文の形（「バッチ開始から 12 分 03 秒」）で出す。平均は保存できた作品だけで数え、最初の作品を保存するまでは出さない。画像フォルダのバッチも同じタイルを出す（止めた画像は平均に入れない）。今までの 1 行の文は無くす。
- 「Inku について」の版の行に、DDL engine と Render engine の間に「Score ver.」を足す。値はアプリが組み込んだ共有 core の、読み書きできる Score の最も新しい版（core の `score_version()`。Server の `/api/info` の `score_version` と同じ値）。作品の情報にも「Score version」の行を足す。値は作品が保存した Score の JSON の `version` そのもので、Score が無ければ「-」、版が記録されていなければ「記録なし」と出す（core の型に通すと、版の無い Score が 0.9.0 と読まれるため）。作品の情報の版の並びは Web と同じ（DDL Spec、DDL engine、Score、Render engine、Build）にする。
- モデル選択：一覧の上の選択の要約の箱を外し、キャンセル・決定の左に「選択中 <モデルの名前>」を出す（1 行で、はみ出たら省略し、吹き出しで全文）。推奨しないモデルのカードには、Web と同じ説明の吹き出しを付ける。
- 検索欄（ライブラリと作品の帯）：Web と同じく虫眼鏡の無い文字の欄（Mac は `NSTextField`。`NSSearchField` は消去のボタンを外すと虫眼鏡が打った字に重なった）にし、欄の右に「×」のボタンを置く。Esc は今までどおり欄を空にする（ライブラリの欄はライブラリを閉じる）。文字が無い時も見えていて、押せない。押すと欄を空にし、待たずに検索を消し、入力の位置を欄へ戻す。吹き出しは「検索をクリア」。ライブラリの「検索中」の札の吹き出しも同じ文にする。

吹き出しの照合表は、除外 19 か所のうち 8 か所を一致に替え、除外 11・一致 178 になる（残る作品の操作の「構図の形」は step 2）。

step 2 では、作品の操作に「構図の形を変える」を足す（Web `RefinementCompositionFormView`、Server `save_composition_form`）。

- 置き場：作品の操作の「記述から描き直す」の群の、「記述を変える」の次。LLM の印を付ける。記述固定の作品では押せず、理由を出す（ほかの記述の項目と同じ）。DDL から描いた作品では群ごと出ない。
- 窓：対象の画、親が構図ありで描いていない時の知らせ（「言葉で描く＋構図ありに切り替えて描きます」）、7 つの形（一角・全面・帯・分ける線・格子・群れと逸れ・不等辺の三角。名前と説明の 2 段で、親の形に「（今の形）」）、「1案を作る」「4案を作る」、進みとレーン、候補の格子、保存と破棄。最初に選ばれているのは親の形で、無ければ一角。描いている間と未保存の候補がある間は 1 案・4 案を押せない。
- 描き方：候補ごとに 1 回、親の記述を「言葉で描く＋構図あり」で読み直し、選んだ形を core の `authoring.composition.form` で決め打ちにする。写生は親の写生の文があればそれを使い、無ければ新しく写生する。モデルは親の stage1・stage2（無ければ今のモデル）、色カタログは親のものを固定、キャンバスと `render_seed` は親の値。候補は保存しない。派生は `composition_form_change`、記録は `{form_from, form_to}`。
- 保存：選んだ候補は、描いた実行をそのまま子として保存する（描き直さない。モデルを変えるの候補と同じ `saveComparisonCandidate`）。実行が見つからなければ「候補が見つかりません。もう一度候補を作ってください。」を出す。
- host の決まり（Server と同じ）：形は「言葉で描く＋構図あり」の時だけ受け、7 つの外は断る（`invalid_authoring_options`）。`composition_form_change` は記述固定の親を、記述が同じでも断る（`description_source_locked`）。形は子に継がない（描き方の条件を記録するのは新しい作品だけ）。
- 系譜の名前は「構図の形」（"Composition form"）。7 つの形の名前と説明は、Web の配列の文言を `ui-reference.json` に `compositionFormNames.<番号>`・`compositionFormDescriptions.<番号>` で書き出して読む（`export-web-reference.mjs`）。
- 吹き出しの照合表は、残る除外の「構図の形」を一致に替え、除外 10・一致 179 になる。

## 2026-11-07 iOS（iPad）のアプリ

iPadのアプリを足す。範囲はiOSシミュレータでbuildして起動するところまでで、iPhoneの画面と実機は後のstepで作る。

- target：`apple/project.yml`の`InkuIOS`（bundle ID `app.inku.ios`、最低iOS 18、対象の機器はiPadだけ）。入口は`apple/Sources/InkuIOS/InkuIOSApp.swift`で、1つのアプリモデルの上に窓を1枚だけ開き、Macと同じ`ContentView`と`InkuCommands`を使う。2枚目の窓は同じモデルを2回出すことになるので作らない。
- 窓：`apple/Configuration/Info-iOS.plist`で全画面だけにし（`UIRequiresFullScreen`）、窓を複数持たない。Macの配置は画面全体を要るので、狭い画面ができるまで画面の分割に入れない。手元のネットワークのLLMへの接続の許し（`NSAllowsLocalNetworking`と説明の文）はMacと同じ。
- アイコン：`docs/assets/incu-icon-512.png`を1024 pxに広げたもの（`apple/Resources/iOS/Assets.xcassets`）。
- build：`apple/scripts/build-ios.sh [Debug|Release] [--run [DEVICE_NAME]]`が、署名せずにiOSシミュレータ向けにbuildする。iOSのcoreの成果物が無いときと古いときだけ`build-core.sh all`を回す。`build-macos.sh`はcoreの成果物を毎回Macだけのものに作り直すので、Macのbuildの後にiOSをbuildするとcoreを作り直す。バージョンとBuild番号はMacと同じく`apple/VERSION`・`apple/BUILD_NUMBER`を下限にbuildのたびに割り当て、割り当ての無いbuild（Xcodeから直接）は止まる。`--run`はSimulator.appを開かずにシミュレータの機器（既定は`iPad Pro 11-inch (M5)`）を起動し、アプリを入れて起動し、10秒後に動き続けているかを確かめる。実機に入れる道は後のstep。
- DBの場所：アプリのApplication Supportの下の、アプリごとのフォルダ。Macは今までどおり`app.inku.macos`、iOSは`app.inku.ios`。
- Mac・Webと違う所：
  - 拡大の窓：iOSのアプリは別のプログラムを起動できないので、`inku-display-gpu`を使わず、CPUで区画に分けて描く（IntelのMacと同じ道）。Apple siliconのMacは今までどおりGPUで描く（2026-10-11の節）。
  - 窓は1枚で、いつも全画面に出す。
  - 入れられる機器はiPadだけで、iPhoneには入れられない。
- Macの画面と振る舞いは変わらない。
- まだiPadで出ない物（後のstep）：画像タブ、DDLの取り込み、書き出しの画面、プラグインの追加、バックアップの復元、3D（ファイルの許可の作りが要る）。ピンチでの拡大、2回押しで開く操作、記述・DDLの入力欄の色付けと補完、アプリが裏に回った時の扱い、ChatGPTプランの接続、カメラ、iPhoneの画面も後のstep。
- 2026-10-18の3Dの節の「iOSのアプリのターゲットは無く、今のcoreの成果物もmacOSだけで、iOS向けのbuildは確かめていない」と、2026-10-02の節の「iOS appとcamera自体は未実装である」は、その時の記録である。今はiPadのアプリがあり（cameraは未実装のまま）、iOSのcoreの成果物は`build-ios.sh`が用意する。iOSで3Dを出さないことは変わらない。

step 2（2026-11-08）では、ファイルの許可と、こちらが書くファイルの保存の道を作り、上の「まだiPadで出ない物」のうち画像タブ、DDLの読み込み、書き出しの画面、プラグインの追加、バックアップの復元、3Dを出す。上の項と、3Dを出さないと書いた前の項は、step 1の時の記録である。

- 出す物：画像タブ（画像1枚、画像のドロップ、設定の「画像」の節）、画像フォルダのバッチ、DDLの読み込み（⌘Oと窓への落とし）、書き出しの画面、既定の保存先、プラグインの追加と削除、DB設定の保存データ・バックアップの保存と復元・自動バックアップ、3D（`Ddl3DInstallation.available`はビューアが登録されていれば真）。
- ファイルの許可：iOSでは、作者が選んだアプリの外のファイルは許可を開けている間だけ読める。`Platform/SecurityScope.swift`の`InkuSecurityScope`が、許可を開けて閉じる（`access`）、ファイル全体を読む（`read`）、読み手が自分で開く前に落とす（`download`）を受け持つ。iOSでは`read`と`download`が`NSFileCoordinator`の読みを通すので、iCloud Driveのまだ落ちていないファイルも落としてから読む。使う所は画像1枚、プラグイン（`read`）、DDLの読み込みと指示書のシートの読み込み、復元するバックアップ（`download`）。Macはsandboxを使わないので、開けても閉じても何も起きず、今までどおりに読む。
- 画像フォルダのバッチ：`ImageFolderBatch`は、選んだフォルダの許可を、別のフォルダを選ぶか選びを消す（新規）まで開けたままにする。走りながら1枚ずつ読むため。中断の後に続ける時は、今までどおりフォルダを選び直す。
- 既定の保存先：bookmarkは`InkuFolderBookmark.make`で作る。Macは今までどおり`.withSecurityScope`、iOSは許可を開けた間に`options: []`で作る。
- こちらが書く保存：iOSにはアプリが書くファイルの保存の窓が無いので、`Platform/iOS/IOSNativeFilePanels.swift`の`NativeFilePanels.exportFile`と`backup`は、新しい一時のフォルダ（`tmp/inku-export-<UUID>/`）の中のURLを返す。1作品の書き出しは、そこへ書いた後に`NativeFilePanels.handOff(…, share: true)`が`Platform/iOS/IOSShareSheet.swift`の`InkuShareSheet`でiPadの共有のシート（`UIActivityViewController`）を出す。「画像を保存」で写真へ足すため、`Info-iOS.plist`に`NSPhotoLibraryAddUsageDescription`（「書き出した作品を写真に保存します。」）を置く（作者の選択 2026-11-08「書き出し後に共有シート」）。バックアップは、そこへ書いた後に`NativeFilePanels.handOff`が`Platform/FileDialogs.swift`の`InkuFileDialogs.move`（SwiftUIの`fileMover`）で「ファイル」の移す先の窓を出し、作者が置き場を選ぶ。移した後も取り消した後も一時のフォルダは消し、取り消した時は「保存を取り消しました。」と出す。一時のフォルダでないURL（選んだフォルダ、既定の保存先）は、`handOff`がそのまま返す。複数作品の書き出しと行ごとのアニメーションは、今までどおりフォルダを選んで直に書く。Macの`handOff`は受けたURLをそのまま返し、保存の窓（NSSavePanel）は変わらない。
- 写真：画像タブの画像ファイルを選ぶボタンの隣に「写真から選ぶ」（`Platform/iOS/IOSPhotoPicker.swift`の`InkuPhotoPickerButton`。`PhotosPicker`で画像1枚、HEICは`.compatible`でJPEGにして受ける）を置く。システムの選び手はアプリの外で動くので、写真のライブラリの許可（`NSPhotoLibraryUsageDescription`）は求めない。選んだ写真は、ファイルと同じ画像の道へ`Data`で渡す。来歴は`ImageProvenance.text(data:fileName:…)`で同じ項目を読み、写真には名が無いのでファイル名は入れない（画面の名は「写真」）。Macにはこのボタンが無い。
- 「ファイル」アプリ：`Info-iOS.plist`の`UIFileSharingEnabled`と`LSSupportsOpeningDocumentsInPlace`で、アプリの「書類」のフォルダが「この iPad 内」に出る。作品パック `.inkupack` の `app.inku.workpack` 型を宣言し、「このアプリで開く」とライブラリから取り込む。ライブラリから選択作品を作品パックに書き出す。形、重複と系譜の決まりは [作品パック](../persistence/workpack.ja.md)。取り込みは検証後に一つの transaction で行い、描画中は実行できない。
- 自動バックアップの既定：入り切りの既定は、どの端末でも今までどおり切。保存世代の既定は`InkuPlatform.defaultBackupGenerations`で、iOSはストレージが貴重なので1、MacはWebと同じ4のまま。作者は設定で世代を変えられる。
- 設定の名：`InkuPlatform.nativeSettingsTitle`で、「macOS補助」（英語 "Additional macOS settings"）をiOSでは「iOS補助」（"Additional iOS settings"）と出す。中身は変わらない。
- シミュレータ向けのbuildの署名：`apple/scripts/build-ios.sh`は、Xcodeの「Sign to Run Locally」（チームなしの簡易署名、`CODE_SIGN_IDENTITY=-`）で署名する。署名が無いと、シミュレータのKeychainがAPIキーを受け付けない（「APIキーの状態を確認できません。」）。署名の検査が平らな束のいちばん上の「Resources」フォルダを断るので、InkuExportはフォント・OFL・来歴の3ファイルを束のいちばん上に置き、`Bundle.module`から`subdirectory`なしで読む。
- 「ファイル」アプリでアプリのフォルダ（「この iPad 内」の「Inku」）を開けない事象がシミュレータで残る（2026-11-08、署名とアプリの入れ直しでも直らず、原因は分かっていない）。作者の指示で、写真から選ぶ・写真に保存を優先し、ここは追わない。
- まだiPadで出ない物：ライブラリの表の形（後のstepで、2回押しで開く操作と一緒に作る）。「Finderで表示」はiOSにFinderが無いので出さない。
- Macの画面と振る舞いは変わらない。

step 3（2026-11-08）では、指とキーボードの操作と、iPadの縦向きの形を作る。上の「まだiPadで出ない物」のライブラリの表の形は、ここで出す。

- ピンチ：キャンバスの拡大・縮小は、Macのトラックパッドと同じ共有の`MagnificationGesture`（2026-10-02から）で、指でも効く。拡大率は用紙に合わせた大きさの0.25〜10倍で止まり（用紙に合わせて62%の作品なら620%まで。Macの「＋」と同じ）、ホイールの±0.15の段は使わない（指の量に連れて動く）。1本指のドラッグは、拡大率が100%を超える時だけ絵を動かす。
- 作品を開く：ライブラリのカード・表の絵・系譜の絵は、1回のタップですぐプレビューし、2回のタップで作品を開く（`Platform/iOS/IOSLibraryClickPlatform.swift`。2回のタップの見分けはボタンと同時に受け、1回目を待たせない）。プレビューの欄の文は、iOSでは「ダブルタップで作品を開く」（`InkuPlatform.touchOpenHint`。Webには指の文が無い）。Macはマウスの押しの回数で見分ける今の形のまま。
- ライブラリの表：iPadでもMacと同じ9列の`Table`を出す。Macでは行の主の操作（2回押しとReturn）で開くが、iOSの表は主の操作を1回のタップで動かすので、iOSでは主の操作を付けず（`inkuTableMenu`）、画像の列の絵の2回のタップで開く（`LibraryTableThumbnail`）。外付けのキーボードの矢印キーで、カードの焦点を動かす。
- 検索欄：`Platform/iOS/IOSInkuSearchField.swift`は`UISearchTextField`。変換中は検索せず、確定してから検索する。履歴の帯の欄は打ってから250 ms待ち、200字まで。消す押しで空にし、Returnで検索する。外付けのキーボードのEscは、ライブラリの欄ではライブラリを閉じ、ほかの欄では欄を空にする（Macと同じ）。`inkuOnEscape`も、iOSでは外付けのキーボードのEscを受ける。
- 画像のコピー：作品の下の「クリップボードにコピー」は、Macと同じ書き出しのPNGを`UIPasteboard`に`public.png`で書く。
- モデル選び：ポインタを当てたカードに出るモデルの詳しい情報は、カードを押した時にも出る（指にはポインタを当てる時が無い）。歳時記の語は、Webの指の形と同じく押すとプレビューして挿入するので、変えない。
- シート：Webの式で決まった大きさを持つシート（`InkuDialogFrame`）は、iOSでは中身の大きさのシート（`presentationSizing(.fitted)`）にする。iPadのシートは既定でフォームの大きさで、大きい中身が切れるため。
- 縦向き：窓の幅がMacの窓の最小（1000）より狭い時（iPadの縦向き）は、左の列を畳んだ形（44 pt）で出し、開く押しを出さない。作者の開く・畳むの選びは書き換えず、広い窓で戻る。作品の下の左右の道具の列は、並べて入らない時に右の列を左の列の上に積む（`ViewThatFits`）。作品が無い時の文は、左右の履歴の矢印の幅だけ内側に余白を取る（作者の選択 2026-11-08「左の列を畳み、道具を折る」）。
- キーボードの近道：`InkuCommands`は、iPadの外付けのキーボードとメニューバーでも同じに効く。iOS用の作りは無い。
- Macの画面と振る舞いは変わらない（Macの窓は1000より狭くならず、表の操作と絵の押しも今のまま）。

step 4（2026-11-08）では、iPadの入力欄（記述、バッチ、DDLの編集のシート、作品の場所のDDLの欄、バッチの観察のカード）を、Macと同じ共有の決まりにつなぐ。

- 入力欄の作り：MacもiOSも、端末の文字の欄（Macは`NSTextView`、iOSは`UITextView`、どちらもTextKit 1）をSwiftUIに埋め込み、端末ごとに1つずつ作る（`Platform/iOS/IOSBatchNativeInputEditor.swift`）。SwiftUIの`TextEditor`1つでMac・iOSを共通にしない。色の付いた字を編集できる`TextEditor`はiOS 26・macOS 26からで、最低の対応のiOS 18・macOS 15では使えないうえ、範囲の折りたたみ（字を消さずに描かない）、行番号の欄、補完の一覧を字の位置に出すための字の位置の取り方が無いため（作者の指示 2026-11-08「iOS 26以上が必要になるため共通化を見送った点を明記」）。決まりそのもの（印、範囲、補完、行番号、語の挿入）は共有のファイルにあり、端末のファイルはそれを欄につなぐだけ。iOSのつなぎはMacのファイルを触らずに足した（作者の選択 2026-11-08「iOSだけ作る」）ので、つなぎ方を直す時はMacとiOSの2か所を直す。
- 欄の形：`InkuEditorStyle`の行番号の有無、字の大きさ（14 pt、等幅か普通の字か）×文字の大きさの設定、行の高さ（行の中で字を真ん中に置く）、余白、背景、空の時の番号の数をMacと同じに使う。行番号の無い記述の欄では行番号を出さないので、空の時の例文が行番号に重ならない。行番号の欄の幅もMacの欄と同じ（最小34、いちばん大きい番号の幅＋18）。iOSの欄はどのstyleでも折り返す（Macのバッチの欄は折り返さない）。
- 色付け：Macは字に触らない一時の属性（`NSLayoutManager.addTemporaryAttributes`、macOSだけのAPI）で塗る。iOSは字の属性（色・背景・下線だけ）で塗る。日本語の変換中は塗らず、塗る時は取り消しの記録を止めるので、色が取り消しに積まれない。色はMacと同じ値（`Platform/iOS/IOSDdlHighlightAttributes.swift`）。
- 範囲の折りたたみ：Macと同じく、共有の`RangeEditorState`が隠す字を決め、`NSLayoutManagerDelegate`の`shouldGenerateGlyphs`で描かない。字の位置が入ると開き、数を直した後に字の位置が離れると、名が数に合わせて書き換わる。ポインタを当てた範囲の枠は、指にポインタが無いので出さない。
- 補完：候補と置き換える所は、Macと同じく共有の`DdlCompletions`が決める。一覧は欄の上に浮かぶ小さな行の並び（`IOSCompletionList`、8行まで）で、字の位置の下に出し、キーボードか欄の下の縁に隠れる時は上に出す。作者が打った時と、日本語の変換を確定した時だけ出し（iOSは確定を「打った」と知らせないので、変換の終わりを見て出す）、打つのに連れて変わる。何も選んでいない間は、打ち続けても置き換えない。指で押すと入る。外付けのキーボードでは上下で選び、ReturnかTabで入れ、Escで閉じる。入る字は表示の名でなく元の値。
- 語の挿入：歳時記で選んだ語は、選びの所（まだ使っていない欄なら最後）に入り、取り消せる。
- Macの画面と振る舞いは変わらない（Macの入力欄のファイルは触らない）。

step 5（2026-11-09）では、iPadのアプリが裏に回った時、メモリが足りない時、自動バックアップ、ChatGPTプランの接続を扱う（`Platform/iOS/IOSBackgroundRuns.swift`・`IOSLoginPresenter.swift`）。

- 描いている間：描画・バッチなど停止のボタンのある仕事が動いている間（`AppModel.hasActiveRun`）は、画面を自動で消さない。
- 裏に回った時（作者の裁定 2026-11-07「裏でも続ける」）：iOS 26以上では、仕事を始めた時に続ける仕事（`BGContinuedProcessingTask`、名は`app.inku.ios.continued.*`）を頼み、裏でも描き続ける。iOSの進みの表示の下の文には、バッチは「今の行 / 全ての行」だけを出し、1枚の描画では何も出さない（状態の文を出すと、やり直しや既定の色カタログへの切り替えの文が、描き続けているのに失敗と読めた。作者の選択 2026-11-09「行だけにする」）。進みの数は1行を1000とし、行の中では5秒ごとに1進める（990まで。`ContinuedRunProgress`）。iOSは進みの知らせが約1分無い仕事を切るので、行の終わりだけを数えると、2分かかる行の途中で切られた（step 6の実機の確かめ）。iOSが続ける仕事を切った時は、停止を押した時と同じに止める。続ける仕事が受けられない時（シミュレータ、iOS 18〜25）は、裏に回ってから25秒の後に、停止を押した時と同じに止める（iOSが許す約30秒の内）。25秒の内に表に戻れば止めない。
- 停止は持ち主ごと：停止のボタンのある持ち主（バッチ、画像フォルダのバッチ、デモ、推敲、比べ、並置、道具替え、保存したScoreの描き分け、作品の描き直し、自律推敲、補助）は、走り始めに`AppModel.runStops`へ自分を弱い参照で載せる。止める時は、動いている持ち主それぞれの「停止」を呼び、最後に1枚の描画を`cancel()`で止める。持ち主の停止を通すので、比べやバッチが次の候補・次の行へ進まず、バッチは「中断時点から再開」で続きから描ける。途中の作品は、停止と同じく保存しない。Macは登録だけで、まとめて止めることは無い。
- メモリ：iOSがメモリの不足を知らせたら、作品の場所の表示のキャッシュ（`DisplayRenderer`の場面と全体の画）と歳時記の見本の画を捨てる。次に要る時に描き直す。
- 自動バックアップ：アプリが表に戻った時に、予定の時刻を過ぎていれば取る（60秒ごとの見回りと同じ判定）。
- ChatGPTプラン：「接続」「再認証」「同意を更新」は、iOSではアプリの中のログインの画面（`ASWebAuthenticationSession`）で開く。アプリは表にいたままなので、Macと同じ受け口（127.0.0.1）で戻りを受け、受けたらログインの画面を閉じる。作者がログインの画面を閉じた時は、「認証を停止」と同じに止める。Macは今までどおり既定のブラウザで開く。iOSの受け口は`acceptLocalOnly`を付けない（付けるとiOSは127.0.0.1からのつながりもリセットする。2026-11-09の画面の確かめで分かった）。127.0.0.1だけで受けるので、ほかの端末からは届かない。iOSはアプリを入れ直す時と更新の時に、データを残したままアプリの入れ物の場所を変えるので、ChatGPTの情報を封じる鍵のKeychainの名は、iOSではアプリのホームからの相対のパスで作る（Macは今までどおり絶対のパス）。
- Macの画面と振る舞いは変わらない。

step 6（2026-11-09）では、iPadの実機に入れ、カメラで撮った写真から描けるようにする。

- 実機：`apple/scripts/build-ios.sh --device [UDID|名前]`。署名はXcodeの自動の署名で、Team IDは環境変数`INKU_IOS_TEAM`で渡す（checkoutに書かない）。入れる前に、入っているアプリの`Library/Application Support`を`apple/build/iOS/device-backups/<日時>/`へコピーし、`devicectl`で入れて起動し、10秒後に動いているかを確かめる。共有coreの成果物は`build-core.sh all`が実機向け（`aarch64-apple-ios`）も作る。
- 撮影（作者の裁定 2026-11-07「入れる」）：画像タブの「写真から選ぶ」の左に「撮影」を置く。カメラの無い機器（シミュレータ）では出ない。撮った写真は、写真やファイルから選んだ画像と同じ道（共通coreの「画像から描く」）で描く。写真はカメラのmetadata（Exifと向き）を付けたJPEGで渡す（写真から選んだ物がExifを持つのと同じ。来歴にファイル名は入らない）。カメラを使う説明の文は`Info-iOS.plist`（日本語）と`Resources/iOS/Localization`の`InfoPlist.strings`（日英）。
- Macの画面と振る舞いは変わらない。

step 7（2026-11-09〜）で iPhone の画面を作り、2026-11-19 と 2026-12-24 に作り直した。今の画面は上の「2026-12-24 iPhone の画面」の節にある。ここには、今も使う共通の決まりを残す。

- 作品パック：iPhone は設定の「データ」の「取り込む…」か、iOS で `.inkupack` を inku で開く。確認頁は件数と見本を表示し、描画中は確定できない。同じ作品は飛ばす。見る・共有・スターは保存された作品で働く。推敲の記録と歳時記の版があり、保存条件を復元できた作品は、保存条件を使う推敲も行える。復元できない作品は通常どおり取り込む。Mac と Web の書き出し、受け取り方は [iPhone アプリの使い方](../manual/ja/iphone-app.md) を参照。 Swift は各行の検証と取り込みの判定、書き出しの一行を共通 core に委ねる。行の切り出しと一時 SQLite、取り込みの一括トランザクションは Swift が持つ。書き出すキーの並びは辞書順で、`/` はエスケープせず、空のコメントで推敲の印も無い注記は行と件数から省く。旧 Swift のファイルも読める。
- 形の切り替え：iOSで、横幅の区分が狭い時か、高さの区分が狭い時（iPhoneを横にした時。Pro Maxは横で横幅が「広い」になる）にiPhoneの形にする（`InkuPhoneLayoutReader`）。iPadは全画面だけなので、いつも今の形。Macはいつも今の形。
- 向き（作者の選択 2026-11-09「作品を見る画面だけ横も」）：iPhoneは縦に留め、作品の頁と描かれる様子を開いている間だけ横にも回す（`InkuOrientationDelegate`）。閉じると縦に戻す。iPadはどの向きにも回る。
- iPhoneの形かどうかは、主の画面が環境の値（`inkuPhoneLayout`）として持ち、そこから出すシートへ渡す。シートの中の幅と高さの区分はシートのもの（iPadのシートは狭いと読む）なので、区分では決めない。
- Webの式で大きさを決めるシート（`inkuDialogFrame(_:)`）は、iPhoneでは枠の大きさを付けず、全面の高さで止まる。
- 最小の幅・理想の大きさ（`inkuWideFrame`）と決まった幅（`inkuFixedWidth`）は、iPhoneでは付けず、画面の幅に合わせる（ChatGPTのモデル一覧、モデル設定の窓、ライセンスの一覧、ポップオーバーの中身）。
- ポップオーバーは、iPhoneでは半分と全面の高さで止まるシートになる（`inkuPopoverContent`）。
- 2列の画面：描画ログとライセンスの一覧は、一覧から1件の頁へ進み「一覧」で戻る。
- モデル一覧の取得・選択のボタンの行は横に送れる。
- 「inkuについて」のリポジトリのリンクとライセンスのボタンは、iOSのフォームの1行の中でも自分の押しだけを受ける（前は1回の押しで両方が動き、Safariも開いた）。

7dは実機と文書。

- `build-ios.sh --device`は、名前を書かない時、つないだ機器（iPadかiPhone）が1台だけならそれを使う（前はiPadだけを探した）。2台以上の時は名前かUDIDを書く。
- iPhone 14 Pro Max（iOS 27.2、同じネットワーク）にReleaseを入れて起動した。実機での作者の確かめ（画面の形、キーボード、撮影、裏で続ける、重い作品の拡大、Claude APIのSonnet 5.5で1枚）は7dの画面の確かめで行う。
- 文書：`apple/README`の日英に、iPhoneへの入れ方とiPhoneの画面の形を書いた。
- 「描くときのデフォルト」（作者の指摘 2026-11-09「プルダウン選択は考えが浅い。トルグスイッチ等、適切なUIで再設計」）：iPhoneでは、記述・画像を1つずつの節（見出しと説明）にし、1行に1つの操作を置く。描き方は2つの切り替え（セグメント）、写生・構図・法則・配色・筆致制限を外すはスイッチ、色カタログとキャンバスは一覧の頁、描画モデル・画像を読むモデルは押すと選びの窓を開く行。前は1つの欄に全てがあり、iOSのフォームでは1行が1つの押す的になるため、「変更」を押すと上のプルダウンが開いた。MacとiPadの形は変わらない。
- フォームの節の並び（`Group`）に付けた修飾子は、節ごとに配られる。描くときのデフォルトのモデル選びのシート・読み込みと、ChatGPTプランの頁の読み込み・認証の停止（頁を離れた時）は、いつも出る1つの節にだけ付ける（作者の指摘 2026-11-09。描くときのデフォルトでは、iPhoneでシートが5つになり、最初のモデル選びがすぐ閉じた。ChatGPTプランでは状態を節の数だけ読み、iOSでスクロールで外れた節がログインの途中でも認証を止めうる形だった）。

## 2026-11-07 吹き出しの照合を今の Web に合わせる

Web の吹き出しとの照合表を、今の `web/src` の 189 か所（各 `.svelte` の `<Tooltip` と `title=`）に合わせ直す。表の Web の行番号は Build 1162 のものから今のものに替え、目印は吹き出しを描く部品（作品のプレビュー、系譜の詳細、作品の下の生成条件の欄）を指す。照合は Web の部品ごとの吹き出しの数を数えて表と比べ、Web で吹き出しが増減すると落ちる。並べるには `apple/scripts/list-web-tooltips.py`（`--compare` で数の比べ）を使う。

除外は 19 か所で、新しく除外にしたのは macOS に部品の無いもの（バッチの進みのタイル、作品の操作の「構図の形」、「Inku について」の Score ver. の行、モデル選択の下の「選択中」の欄、検索欄の文字を消す押し）である。

コピーの後に、系譜とライブラリの状態の欄へ「ハッシュをコピーしました」を出さない（Web と同じく、押しの名か吹き出しの「コピーしました」だけ）。ページ番号の欄は、編集中に欄の外が押されると、押した所がフォーカスを取らない所でも欄を離れ、打った頁へ移る（Web の `onblur`）。押しはそのまま押した物にも届く。系譜の全体図を開いても閉じても、作品の詳細の小窓を閉じても、どこにもフォーカスを置かない（全体図の右上の閉じる × にも置かない）。ページ番号の欄は、フォーカスが来てから最初のキーで打った字が、キャレットが番号の後ろに置かれていても番号を置き換える（1 に 2 を打つと 21 でなく 2）。2 つ目からのキーは番号に足すので、頁 1 で 1、1 と打つと 11 になる（I-769）。iPad の画面のキーボードのようにキーの見えない変化はそのまま残す。

AppCheck `--display-only` の作品の切り替えの確かめ（C5）は、渡した作品の 4096 px の全体と拡大した窓がそれぞれ 0.5 秒以上かかることを先に確かめ、軽い作品では判定できないと言って止まる。

## 2026-11-02 描画中の進み具合

記述からの色カタログ自動選択は実行の種と core の色の読み・選択結果を保存し、作品情報と頼む文に読みと選択を分けて示す。

macOS の pipeline 描画では、モデル、完了した段と段ごとの token、現在の段、試行・経過・受信、合計を日誌の順に表示する。段と合計は送信ごとの使用量から集計し、未報告を区別する。
現在の段は12ポイントのセミボールドと標準の文字色で強調して1行に収まらない末尾を省略し、合計の行は右寄せにする。
バッチの描画中も実行中の作品の日誌を表示し、描画条件は単独描画と共通の行で開始時の固定値を示す。
記述バッチの描画中は日誌の上に総行数・現在の行と今回の開始または再開からの経過時間を1行で表示する。
中断したバッチの再開時は各行の実行記録と保存作品を照合し、保存済みの行を完了にして、見つからない行を描き直す。

## 2026-11-01 描画失敗の理由

macOS の描画失敗は core の phase の理由を Web の文で示す。モデルの失敗原因と試行回数は、その理由に対応する段で失敗した場合だけ添え、詳細には失敗した処理の名と診断を示す。

## 2026-11-01 ビルド番号の吹き出しと照合

macOS の左下のビルド番号に「Build N」の吹き出しを示す。Web の吹き出しとの照合表は移動した Swift 側の目印と場所、および現在の件数に合わせる。

## 2026-11-01 描画中の表示とキャンバスの吹き出し

制作・自動実行・比較・AI 推敲の進行表示は段の名を一度だけ示し、モデル・時間・トークンを内側の枠なしで表示する。バッチの進行表示は従来どおり。キャンバス全体のホイールとドラッグの案内を消し、拡大・縮小などのボタンの吹き出しは残す。

## 2026-11-01 色・道具の句（DDL 30）への追随

同梱の`ui-reference.json`を`export-web-reference.mjs`でmain `656c7242d`（Web/Server v2.15.300、Build 1376）から作り直した。新しい作品の来歴に記すDDLは29→30、DDL engineは75→76、Render engine ver.は95のまま。文言・関数の文言・キャンバスの情報・歳時記の見本の差は無く、変わったのはversions、build・source の欄だけ。色・道具の「で」・with・inの句のcompileは、build-macos.shがcheckoutのcoreを作るので固定アプリの作り直しで入る。

## 2026-11-01 歳時記 v3 と保存作品の移行

macOS は歳時記 v3 と描画エンジン 95 を使う。当時の DB v7 は検証済みの控えを作ってから、保存文書とその定義・lock を共通 core で v2 から移す。断られた作品は変えず理由を記録し、Score・SVG と過去の実行記録は保持する。DDL の書き出しに歳時記 v3 を記し、版の欄がない旧い v2 書き出しは読み込み時に core で移して変更数を示す。

core が旧組み込みの表から回復した定義は、保存していた定義の後に足す。移した lock の digest に対応する定義を core が返さなかった作品は、不完全な文脈で保存しないよう移行を断って保持する。

DDL の補完案が承認待ちになったら、保存作品の有無にかかわらず制作欄に現在の DDL と候補、承認・却下を表示する。エディタから始めた実行は制作欄へ戻り、補えなかった箇所も表示する。

描画の状態・次の動作・前の画の無効化は共有 core の step の `view`・`next`・`render_invalidated` に従う。復元時は保存 snapshot と送信印、SVG の拒否、手元の画と画像、保存状態を `pipeline_view` に渡す。送信印が残る場合は再送せず取り消しを求める。`next` が描画を求めた場合は補完前の安全な演奏も描いて保存し、その後に補完を送る。空の写生は core の状態を保存する。画像の保持と欠落時の取り消し、描画中の表示は host が担う。

iPhone の描画中の写生・読みの表示も `view.sketch` を使う。`pending` は未確定であり、失敗として表示せず、保存する結果にも写さない。完了後は core が返す状態と文を保存する。

## 2026-10-29 プラグイン v2 と保存作品の移行

同梱の葉、編集時の参照と診断は共有 core の答えを使う。歳時記・補完・設定・生成情報には括弧つきの名を出す。DDL の持ち運びは `inku.ddl-export.v2` と作品の lock に基づき、v1 ファイルを拒否する。当時の DB v6 は起動時に検証済み `.inku-before-v6-*.sqlite` を作ってから作品の DDL の写しを移し、core が断った作品は保持し理由を DB の横の JSON に記録する。定義・lock・Score・SVG は保持する。現在は v9 未満の DB と backup を開かず、既存の旧い移行前コピーには触れない。

## 2026-10-27 macOSのBuild番号

現行の左下表示はBuild番号の数字だけとし、版とラベルを付けない。ダークモードでは白、ライトモードでは標準の文字色を使う。

左下にはアプリのBuild番号だけを明るく表示する。`build-macos.sh`は変更の有無にかかわらず開始ごとに版のパッチ番号とBuild番号を一つずつ進め、Info.plistへ入れる。例えば1.1.6／Build 27の次は1.1.7／Build 28。`apple/VERSION`と`apple/BUILD_NUMBER`は採番の下限で、版の下限を上げた場合はその版の次のパッチから始める。採番記録はこのMacの`~/Library/Application Support/Inku/build-numbers`で作業木間に共有し、排他と原子的な保存で同時buildの重複を防ぐ。失敗したbuildの番号は再使用しない。直接のXcode buildは採番された版と番号が渡されなければ失敗する。配布用のpackageは完成appの版と番号を読む。採番記録を消した場合や別のMacでは、それまでの番号の継続は保証しない。

## 2026-10-27 ChatGPTプラン登録の管理

ChatGPTプラン設定では接続状態を再確認でき、接続解除とは別に登録を削除できる。削除前に公開モデル設定も消えることを示して確認する。削除はまずローカル接続を無効にし、提供元への失効を試み、失効が確認できなければその旨を知らせる。登録とその公開モデル設定、対応する未完了登録を取り除き、選択中だった場合は選択を空にする。他の登録と保存作品は保持する。失効待ちの間に新しい接続が成立した場合は新しい登録を消さない。

## 2026-10-27 macOSの画像から描く

制作の画像タブはJPEG・PNG・GIF・TIFFを受け、GIFの先頭、Exifの向きと白地の透明合成をImageIOで扱う。共有coreの画像方針と画面の関数に従って縮めたJPEGをVisionモデルへ渡す。指示書の言語は設定がja・enを名指せばそれを使い、autoならUIの言語、それ以外はjaとする。来歴の文は言語の手がかりにしない。画像の画素は実行中のメモリだけに置き、参照が失われたら送信前に`image_missing`で取り消す。見比べの画は共有coreのSVGをPNGにして同じ実行で渡す。開発者向けの生通信記録にも画像のリクエストを保存しない。

来歴は描画の入力にせず作品と保存する。ファイル名とExifの自動記入は設定の「画像」でそれぞれ切り替えられ、GPSを含めない。画像送信の警告はアプリ起動ごとの初回に出す。画像作品の保存記録は画像の参照と`image_ddl`を持ち、画像本体は持たない。指示書編集や見た目の子は来歴と画像記録を引き継ぐ。見比べ前の指示書があれば表示し、その指示書から子を描ける。

画像フォルダのバッチは下位フォルダを含め、隠し項目を除きパスの自然順に処理し、失敗を記録して次へ進む。フォルダ別のバッチ記録にパス・サイズ・更新日時と結果を残し、同じフォルダを選び直して続けられる。終了前の結果が不明な画像は不明のまま残し、自動では再送しない。「最初から描く」は明示的に全件をやり直す。`InkuAppCheck --image-run-only`は隔離DBと偽providerで画像の用意・保存と来歴の分離を確認する。

## 2026-10-23 画面比の宣言とはめ込み

親のない新しいdirect DDLは、coreのauthoringへ`declare_canvas: true`を渡し、選んだ紙の画面比を先頭に記録する。作者が書いた宣言はcoreが保つ。保存作品から描く・編集する道にはこの印を渡さない。モデルが記述や画像から指示書を書く時の宣言はcoreが書く。

主画面の「指示書から描画」は選んだ紙、保存作品の指示書エディタはその作品の紙、新規の指示書dialogは選んだ紙を対象にする。画面はWebと同じ小さい比の読み取りを使い、宣言の比と紙が違うときだけ「はめ込んで描く」「この紙に合わせて描く」「キャンセル」を出す。手を入れていない保存作品は、宣言が無ければ描いた紙の記録を使う。比が同じ・記録も宣言も無いときは問わない。問いをキャンセルすると描画・保存を始めず、dialogの文と持ち込み定義を残す。

新規・変更したDDLのはめ込みは`compiler.host.canvas_fit = "contain"`を渡し、宣言の読みと構図はcoreに任せる。紙へ合わせて描くときは前のはめ込み指定を持ち越さない。手を入れていない保存作品のはめ込みは、共有`saved_variants`の`fit_render`へ保存Score・描いた紙・今の紙を渡し、coreが返したScoreを描いて`canvas_fit`（はめ込み / Fit）の子として保存する。DDL・Score版・保存seed・配色・地・記述authority・法則の記録を保ち、親を変更しない。子のScore本体とhash、紙とfitのcontextを保存し、後の編集や再演奏もその記録を使う。記述を読み直さず、providerを呼ばない。

歳時記は「じ」の末尾に表示用の「画面比 / aspect ratio」を置き、資産のrelationsから「あいだ」を表示する。画面比の例文は`画面比16:9。` / `Aspect ratio 16:9.`。数を添えて先頭に書く宣言なので、語だけの挿入・補完はしない。類は16で、資産には画面比を足さない。ui-referenceのDDL・DDL engineの版と問いの文は、既定のWeb参照exportで更新する。`InkuAppCheck --canvas-ratio-authoring-only`が、実core・一時SQLite・送信しないproviderでこの境目を確認する。

## 2026-10-21 主の層を持たない法則・配色と、選べる地への追随

法則・配色の答えの型と意味は共有coreが持つ。macOSは、法則の答えに主の層を補わず、配色の法則が選んだ層と任意の`ground`を回答JSONのままcoreへ返す。記述が地の色を言ったかの判定・新しい地で見えるかの確認・背景の文の印字もcoreに任せ、その完成文書を保存・再演奏する。

新しい作品の`laws_chosen`・`colors_chosen`・`laws_basis`の`main_layer`は欄を残した`null`で、`colors_chosen.ground`は地を替えなければ`null`。自動推敲はbasisの`main_layer`をJSON値のまま`record`へ渡し、辺の`ai_move.laws.main_layer`にも`null`を保存する。辺の既存の履歴情報と追加分を合わせた完成JSONを保存し、nullを削除の指示とは扱わない。古いbasisの番号は読め、その親の記録を上書きしない。`--laws-colors-host-only`は保存されたbasisの継承を確認し、`--colors-ground-host-only`は地を選んだcoreの文書とScoreが保存・再演奏で保たれることを確認する。hostの試験にcoreの座標や配色理論の答えを持たない。

## 2026-10-21 構図の読みの提示を版の字に依存せず確かめる

`--composition-progress-only`は、プロンプト履歴に`read_composition`の項があり、そのmessage・systemがproviderへ送ったものと一致することを確かめる。coreの指示の名や文面・構図理論をSwiftの期待値に持たない。指示の改訂に追随しても、構図の読みを表示・保存するhostの境目を確認できる。

## 2026-10-21 AI自動推敲を共有coreの法則の手・取り合わせの手にする

- AI自動推敲プロセスは、UniFFIの`autonomous_refine`（`inku.autonomous-refine.v1`）を呼ぶ。`next`が手番と終端、`measure`が親子のSVGの見える差、`record`が子の辺の`ai_move`を決める。端末は送信・描画・保存・画面だけを担当し、Server APIは呼ばない。
- 手数は1〜10（既定5）、使う手は法則・取り合わせの1つ以上、方向性は前後を除いて1,000 UTF-16単位以内。モデルは既存の取り合わせと同じモデル一覧で1つ選び、一文の選択・指示書を書く送信・補完・法則の段をそのモデルに固定する。言語は画面の言語。「筆致制限を外す」は指定しなければ親のまま。手数・使う手・方向性を`interface.json`の`autonomousRefine`に覚える。
- 法則の手は親の指示書・記述・placement_record・laws_layers・laws_basisを共有pipelineの`saved_laws`へ渡す。親の保存条件・種・palette・キャンバス・限りを使い、子は記述固定で`laws_change`（札は「法則」／Laws）になる。取り合わせの手は既存の`juxtaposition`を使い、coreの`rank`・`reuse`・除外文と系譜ですでに足した文を尊重して`joined`から描く。子は`description_edit`で、辺に`edited_from_history_id`・`juxtaposition`とcoreの`ai_move`を残す。
- 法則の手は指示書を書く送信と構図の読みを再送しない。親の保存設定に`colors`があれば`choose_laws`の後に`choose_colors`も送り、無ければ`choose_laws`だけを送る。段を選ぶのは共有coreで、端末は保存設定を保つ。
- 子はすべて通常の履歴に保存する。`kept`だけを次の親にし、差が小さい子も系譜に残す。終端は`moves_done`・`nothing_available`・`stalled`・`stopped`・`interrupted`・`failed`。停止時は進行中の送信・描画を取り消す。可視差は品質・順位・採否の判定ではなく、スター等は作者が決める。
- runはAppModelが1つずつ回し、画面を閉じても続く。進み具合は作品DBと別の、DB名に対応する`.autonomous-runs.json`へatomic writeで残す。作品の正本は作品と辺の記録。次の起動で走行中のrunを`interrupted`にし、最後の`kept`を履歴へ出す。自動でLLM送信を再開しない。
- 画面はWebと同じ順に、題・説明・固定注記・モデル・使う手・手数と「筆致制限を外す」・方向性・開始を出す。実行中は試みごとの小さな画・手番・手・結果・見える差・一文か主の法則・理由、終端後は終わり方と最後の子を開くボタンを出す。Webの`aiRefine*`を同梱し直し、常駐先の文だけ「サーバー」から「アプリ」へ適応する。
- 旧Vision方式の自動実行と`aiRefine`の設定は廃止する。前の作品の`autonomous_refine_mode`（vision／random）や`vision_*`はそのまま読める。10-18節の自動推敲の方式・確認は、その時点の履歴である。
- かつて自動推敲と保存済み法則の手に使った AppCheck の option は退役した。実providerと作者の画面受入は別に確認する。

## 2026-10-20 作品編集メニューの「取り合わせ」

Webの「取り合わせ」（Build 1282。決まりはBuild 1294で共有coreへ移った）を入れた。作者の決定は「core機能を呼ぶ形にする」。

- 「記述から描き直す」の群の最後（「モデルを変える」の後）に置き、「LLM」のバッジを付ける。押せない条件と理由は「記述を変える」と同じ。開くだけでは送らず、描かない。
- 決まりはUniFFIの`juxtaposition`（`inku.juxtaposition.v1`）に任せ、Swiftに写さない。候補を集める`gather`、頼む文の`prompt`、答えを確かめて足した後の記述を返す`check`を、Serverの`juxtaposition.py`と同じ順に呼ぶ。Swiftは候補の元を集め、画を作り、Visionへ送り、子を描く。
- 候補の元は、ゴミ箱でない、系譜だけでない（`history_visibility`が`normal`）、札が`DDL`・`[demo]`でない、コメントに`test data`が無い（大文字小文字を問わない）、記述がある、今の作品でない作品。記述が固定されているかは、メニューと同じ保存条件（記述から指示書を書いた生成で`description_authoritative`）で決める。記述のラベルはcoreで除く。系譜は根から今の作品までの記述（ラベルを除き、続けて同じものは1つ）と、辺の記録の`juxtaposition.sentence`を渡す。seedは要求ごとのUInt64を十進の文字列で渡す。候補の上限はServerの設定の初期値の400に決める（macOSに設定は置かない）。
- Visionへは、作品の画（768×768のPNG、画像助言と同じ作り方）を添え、温度0.35、上限1200で送る。頼む言葉は画面の言葉。モデルは設定のVisionモデルが既定で、ダイアログで選ぶと設定にも保存する。coreが答えを断ったら、その理由を添えて1回だけ送り直し、2回目も断られたら理由を出して止まる。
- 一文を選んで「この記述で描く」を押すと、coreの`joined`（保存した記述にラベルごと一文を足したもの）から、「記述を変える」と同じ道で子を描いて保存する。辺の記録は`edited_from_history_id`と、Webの`juxtapositionMetadata`と同じ`juxtaposition`の7欄（`sentence`・`history_ids`・`rank`・`reason`・`position`・`candidates`・`model`）。「筆致制限を外す」・色カタログ・キャンバスは親のまま。「選び直す」は、このダイアログで出した一文をすべて除いて頼み直す。
- 同梱の`ui-reference.json`はBuild 1294から作り直した。取り合わせの鍵のほか、Webの履歴の絞り込みの札（「スターのみ」→「スター」、「推敲マークのみ」→「推敲」、「グループ共有のみ」→「共有」と、その吹き出し）の変化も入った。
- 取り合わせの旧 AppCheck は退役した。

## 2026-10-18 3DのPNG・GLBの保存が始まらない不具合を直す

作者の報告（「PNG保存、GLB保存のボタンが押せない」）を、窓に本物のクリックを送って再現した。ビューアは保存するファイルのblobを作り、`download`属性付きのリンクを押すところまで進むが、WKWebViewはそのクリックを遷移の判定（`decidePolicyFor`）に回さずに捨て、保存のパネルが出なかった。3Dを入れた最初からと見られる。ビューアの枠の中に小さなスクリプトを入れ、`download`属性付きのblobのリンクを、Androidと共有の親ページの`inku3d.download`に回すようにした。親ページはblobを読んでappへ渡し（Androidと同じ道）、appは今のmountの分だけ受けて保存先を聞くパネルで書き込む。読めなかったときは音で知らせる。ビューアと親ページは書き換えていない。「選択に寄る」は、3Dの中の図形をクリックして選んだときだけ働く（Webと同じ）。`--ddl3d-only`は、描けた後にPNGとGLBのボタンを押し、2つのファイルがPNGとglTFの頭を持ってappに届くことを見る。

## 2026-10-18 3Dのつなぎを、Androidと共有の親ページとcoreの関数に切り替える

作者の問い（部品の共通化）に答えた案のうち、案2と案3をAndroidで作り（`d33f06739`）、Swiftを切り替えた。

- 親ページ：`Ddl3DWebHost.swift`の文字列の親ページを消し、Androidと共有の`experiments/ddl-3d/host/`（host.html・host.js・host.css）を使う。ビューアと同じくbuildのときに`apple/Sources/InkuUI/Resources/ddl3d/host/`へ写し（Gitに入れない）、`inku-3d://viewer/host.html`で開く。写しの照合（buildの後の`--check --app`とリリースの検査）は、ビューアの10ファイルと親ページの3ファイルを、それぞれの正本と比べる。親ページの写しが無いappは3Dの切替を出さない。PNG・GLBの保存は、今のWKDownloadの道のまま（host.jsの`download`はAndroidの道）。
- 入力：`Ddl3DInput.snapshot`は、保存作品の列から描画の付記のJSONオブジェクトを組み、共有coreの`ddl3d_snapshot`に渡す。Androidは保存された付記の原文を渡すが、Swiftの保存作品には原文が無いので、組むのはSwiftに残る。保存された指示書の本文が空でなければ要求の`ddl`に加え、解決された指示書の言語`instruction_lang_resolved`を付記に含める。`render_build_number`・`ddl_version`・`ddl_engine_version`の記録はないので渡さない。欄の選び方と並び、nullを落とすこと、種の安全な整数の検査、文字列の外の空白を除くこと、16 MiBの上限はcoreに任せ、断る理由はcoreの語を出す。
- 確かめ：`--ddl3d-only`は前と同じ（見本で9物体、digestが一致、失敗は`invalid_score_or_version`、SwiftUIの器も同じ）。前のSwiftの写しとcoreの写しを5件で一度だけ比べ、4件はバイトで同じだった。違った1件は、保存されたScoreに文字列の外の空白がある作品で、違いは空白だけだった（coreの形はWebの`JSON.stringify`と同じ）。

## 2026-10-18 履歴帯のページ番号を入力欄にする

Web Build 1272（`60dfcf2db`）に合わせ、履歴帯のページ番号を、ライブラリと同じ入力欄（`LibraryPageField`）にした（作者の指示）。数字を入れて Return を押すか欄を離れると、そのページへ移る。範囲外は最初か最後へ丸め、数でない入力と Esc は表示中の番号へ戻す。検索・印の絞り込みは保つ。ブラウズのロック中（デモ・生成中）、読み込み中、作品が0件のときは入力できない。文字の大きさは履歴帯の 11 pt。移った後は、履歴帯の矢印のボタンと同じく、表示中の作品を変えない（Web は移った先の先頭作品を表示するが、Swift の矢印のボタンが今も変えないので、ボタンに揃えた）。同梱の `ui-reference.json` は Build 1272 から作り直した（文言の差は無い）。

## 2026-10-18 ランダムな自動推敲の廃止と、作品編集メニューの群分け

Web（`cc0972a71`、Build 1271。群分けは Build 1269・1270）に合わせた。

- AI自動推敲プロセスの方式は「AI Visionによる自動推敲」だけにした。方式の選択（ランダム／AI Vision）を外し、Visionモデルの選択と方向性の欄は常に出す。ダイアログの冒頭には Web の `aiRefineVisionModeHint` を出す。世代の種類は Vision が返す `suggested_kind` だけで決め、乱数では選ばない（作者はサイコロを勝手に振る機能を望まない）。前に覚えた方式（`interface.json` の `aiRefine.visionMode`）は読み捨て、ほかの選択は保つ。前にランダムで作った世代の記録（`autonomous_refine_mode: random`）は読めるまま残す。色の世代で別の色カタログを無作為に選ぶ所は、Web と同じく残す。
- 作品編集メニュー（作品ヘッダ、ライブラリ、系譜カードと詳細）は、軽い順に4つの群に分け、群ごとに見出しを置く。群の間の区切り線はメニューが引く。「色と質感」（色カタログ・配色・支持体・てざわり）、「形と指示書」（配置・指示書エディタ）、「記述から描き直す」（記述・写生なし／あり・モデル。2026-10-20に取り合わせを足した。上の節）、「AIに任せる」（AI自動推敲プロセス）の順とする。見出しは Web の `workActionGroup*` を引く。
- いつも LLM を呼ぶ4項目（記述・写生・モデル・AI自動推敲。2026-10-20 から取り合わせも）には、項目の右に「LLM」のバッジを付ける。読み上げは `workActionLlmMarkLabel`。配置と指示書エディタは、穴が残るときだけ LLM を呼ぶので付けない。DDLから直接描いた作品では、「記述から描き直す」の群を見出しごと出さない。
- `ui-reference.json` を Build 1271 から作り直した。日英とも4鍵が消え、5鍵が増えた。ほかの文言の差は無い。
- 確かめ：`--input-aids-only`は覚えた方式を読み捨てて、ほかの選択を保つことを見る。旧画像助言の AppCheck は退役した。群の見出し・区切り・バッジの見え方は作者が画面で確かめる。
- AI自動推敲そのものは作り直しが計画されていて、macOS も段4で共有 core の上に作り直す予定。今回は廃止と並べ替えだけにした。群「AIに任せる」の名前と項目は変わる見込み。

## 2026-10-18 3Dビューアの配布物をWebの1か所だけに置く

作者の問い（2026-10-18「Swiftの配布物は、Webの配布物を写してGitに入れたものです。この運用は無駄が多いように思う。」）に答えた案1で、作者の「進めてください。」による。凍結した計画`swift-task/ddl3d-single-source-20261018`に沿った。次の「作品タブの3D表示（実験）」の節のうち、配布物と登録の写しをcommitすること、写した登録の`viewerUrl`を空にしてappだけで3Dを切ること、第三者通知のJSONに配布物のnoticesの全文を入れることは、この節で置き換わる。

- 正本：Webの`web/src/lib/features/experimental-3d/installation.json`と、それが名指す`web/static/experimental/ddl-3d/<build>/`の2つだけにした。Swiftの側には配布物も登録の写しもcommitしない。`apple/Sources/InkuUI/Resources/ddl3d/`はbuildのときにできるだけの場所で、`apple/.gitignore`に入れた。Webが登録を変えても、Swiftの側でcommitし直すファイルは無く、次のbuildで新しい配布物が入る。
- build：`apple/scripts/build-macos.sh`は、xcodebuildの前に`apple/scripts/sync-ddl3d-viewer.py`を走らせ、登録の配布物と登録をそのまま`ddl3d/`へ写して、全ファイルのSHA-256をWebの配布物と比べる。xcodebuildの後には`--check --app`で完成したappの中の写しも比べ、違えば`--install`の前に止まる。release scriptの`--check --app`はそのまま残した。appだけで3Dを切る道は無くなり、Webの登録の`viewerUrl`を空にすると、次のbuildでappの切替も消える。
- 写しの無いbuild：Swift 6.4のSwiftPMは、`.copy`した道が無いと、警告の後でbuildを失敗させる（CpResource）。辞書の`description-meter`と同じ扱い（いつも`.copy`する）では、写しの無い`swift build`が通らない。そこで`Package.swift`は、`ddl3d/`があるときだけ資源に加える。写しの無い`swift build`・`swift run InkuAppCheck`はbuildでき、そのappは3Dの切替を出さない（`Ddl3DInstallation.registered`がnil）。SwiftPMのコマンドは読んだmanifestを`Package.swift`が変わるまで使い続けるので、写しの無いうちにbuildしたpackageは、後で写しても資源に入らない。Xcodeのbuildはそのときも読み直した（試しのpackageで確認）。build-macos.shは写した後にxcodebuildを走らせ、後の照合で確かめる。
- AppCheck `--ddl3d-only`：appの資源でなく、ソースの木の写し（`apple/Sources/InkuUI/Resources/ddl3d/`）をその場で読む。写した後はbuildし直さずに走り、上のmanifestの読み残しにも左右されない。写しが無いとき、写しがWebの登録と違う版のときは、`python3 apple/scripts/sync-ddl3d-viewer.py`を名指して失敗する。Webの登録が空なら、確かめるものが無いとして失敗する。
- 第三者の表示：第三者通知のJSON（`third-party-notices.json`）には、配布物の版の名前もnoticesの全文も入れない。「inkuについて」のライセンス一覧を開くと、appに入った写しの`THIRD_PARTY_NOTICES.txt`をその場で読み、「3D表示（実験）」の項に、前と同じ名前・版・ライセンス（見出しが名指すものとビューア自身のMIT）・注記・全文を出す（`Ddl3DViewerNotices`）。写しの無いappは配布物を含まないので、この項も群の見出しも出さない。Release添付の第三者通知には、`build-macos-notices.py --text`がWebの登録の配布物から同じ項を足す（release scriptは、その前に完成したappの写しをその登録とファイルごとに比べる）。
- buildの手順の変化：この変更を取り込むと、作業木にあった`ddl3d/`はGitが消す。build-macos.shは毎回写し直すので、appのbuildの手順は変わらない。`swift build`・`swift run InkuAppCheck`は写し無しで通るが、そのappに3Dは無い。`--ddl3d-only`の前には`python3 apple/scripts/sync-ddl3d-viewer.py`を走らせる。Webの登録が変わったときの写し直しのcommitと、第三者通知の作り直しは要らなくなった。
- 確認：`git ls-files apple/Sources/InkuUI/Resources/ddl3d`は11件から0件。`build-macos-notices.py`の作り直しで136部品・783,528 B（1,213,690 Bから430,162 B減）、`--check`は一致、JSONの中に配布物の版の名前は0件で、3Dの項を除いた前のJSONとバイトで同じ。`--text`のRelease添付は前とバイトで同じ（137部品）。写した後の`--ddl3d-only`は前と同じく通った（ready 236 ms、`rendered` 250 ms、digestの一致、9物体、17,058三角形。Scoreでない入力は`invalid_score_or_version`、保存作品の入力は14欄のうち11欄、SwiftUIの器も同じdigest）。そこで`Ddl3DViewerNotices`が写しから読んだ3Dの項は、前のJSONの項と名前・版・ライセンス・部品数（40）・全文（419,977 B、SHA-256）が同じ。`build-macos.sh Release --keep-running`は通り、xcodebuildの前の写しの照合と、後の完成appの写しの照合は、それぞれ10ファイルが一致した。完成appの配布物の10ファイルと登録は、今の固定アプリの中のものとSHA-256で同じで、完成appの第三者通知のJSONは作り直したものと同じ。写しの無い`swift build`は、作業木の写しを消すことになるので走らせていない（試しのpackageで、写しが無いときに資源を宣言しないbuildが通って`Bundle.module`が道を返さないことと、いつも`.copy`する形ではbuildが失敗することを見た）。ライセンスの画面と3Dの動きは、作者の画面での確認に残す。

## 2026-10-18 作品タブの3D表示（実験）

作者の指示（2026-10-18「3Dの実装に入って」）。凍結した計画`swift-task/ddl-3d-20261018`に沿い、WebのBuild 1267（`6ce57e952`）の3D表示の接続部（`web/src/lib/features/experimental-3d/`、`CanvasPanel.svelte`）に合わせた。前の作業で作者が選んだ「F8（2D/3D表示）はSwiftに移さない」は、作者の指示でこの節に置き換わる。下の「ライブラリを表示中の作品の位置で開く」の節の「Swiftに3D表示は無く、引かない」（`ddl3d*`の文言）も、この節で置き換わる。

- 配布物：Webが`installation.json`に登録したビューア（今は`shape-first-v1-6970f20c`。10ファイル、3.4 MB。Three.js・Worker・WASM入り）を、`apple/scripts/sync-ddl3d-viewer.py`で`Sources/InkuUI/Resources/ddl3d/<build>/`へそのまま写し、登録の写し（`ddl3d/installation.json`）と一緒に同梱する。3Dの形・奥行き・塗りはビューアとWebが正本で、Swiftは作り直さず、描き方の写しも持たない。`--check`は登録の一致と全ファイルのSHA-256をWebの配布物と比べ、比べたファイルの数を印字する。release scriptは`--check --app`で、完成したappの中の写しも比べる。Webの登録を変えたら写し直し、第三者通知を作り直す。
- 切り方：写した登録の`viewerUrl`を空にすると、切替のボタンを出さず、配布物も読まない（Webの`configuredViewer`と同じ形の版付きの道だけを受ける）。そのときは配布物を同梱しない（`--check`が確かめる）。撤去の範囲は[DDL 3D experiment](../experiments/ddl-3d/README.md)の「Disable or remove」に書いた。
- つなぎ：WKWebViewに、アプリ専用のスキーム`inku-3d://viewer/`で小さな親ページを読み込み、その中のiframeに同じスキームで配布物の`index.html#mount=<id>`を置く。ビューアは親が同じoriginの別の窓であることを検査するので（`main.ts`）、Webと同じ形にした。`file:`はoriginが`null`になるので使わない。スキームは親ページと登録した版のファイルだけを、バンドルから読み取りで返す（拡張子ごとの型。WASMは`application/wasm`。ほかの道は404）。データの置き場は保存しない（`nonPersistent`）。ビューアのPNG・GLBの保存は保存先を聞いてから書き、ほかの移動・新しい窓・ダウンロードは止める。WebContentのプロセスが落ちたら失敗として出す。
- 親ページと制御：親ページはWebの`Ddl3DHost`と同じく、origin・iframeの窓・mountの番号・protocolを確かめ、mountの後とiframeの読み込みの後に`request-ready`を送り、メッセージを中継する。要求の番号、古い応答を捨てること、15秒の待ちはSwiftの`Ddl3DController`が持つ（親ページ自体が読めなくても待ちが切れるように）。3Dの表示が現れるたびに新しいmount（番号・要求・待ち）で、消えると`dispose`を送る。再試行は次のmountの番号でiframeを作り直す。
- 入力：Webの`snapshot()`と同じ欄を、保存済み作品・新しく描いた作品・未保存の候補の`SavedWork`から作る（`Ddl3DInput.snapshot`）。Scoreと色の対応は保存したJSONの文字のまま入れ、種は10進の文字列のまま数に通さない。指示書の本文がnilまたは空なら`ddl`を入れず、それ以外は保存した本文をそのまま渡し、`instruction_lang_resolved`も記録があれば渡す。16 MiBを超えたら送らずに`input_budget_exceeded`の失敗を出す。Swiftの保存作品には描画のBuild番号・DDLの版の欄が無いので、`render_build_number`・`ddl_version`・`ddl_engine_version`は入らない（ビューアはこの3つを読まない）。保存したScoreがJSONのオブジェクトとして読めなければ`invalid_score_json`で失敗にする。
- 画面：作品タブで作品があるときだけ、右下のハッシュのボタンのすぐ左に「3D」／「2D」のボタン（読み上げは`ddl3dMode`、ツールチップは`ddl3dTitle`／`ddl3dReturn`）。表示の簡易・詳細を問わず出す（Webと同じ）。3Dの間は作品の画像の場所にビューアを置き、詞書・印・角の操作はそのまま重ねる。準備中は左上に`ddl3dPreparing`と「2Dに戻る」、失敗は作品の場所を覆って`ddl3dFailed`・再試行・2Dに戻る・`ddl3dDetails`（理由）を出す。文言は`ui-reference.json`の`ddl3d*`を引く。
- 拡大と全画面：3Dの間は中央の拡大の操作がビューアの拡大（`viewer-command`の`zoom`）へ向く。段はSwiftの2Dと同じ1.25倍、範囲も0.25〜10。表示する率は2Dと同じく当てはめの倍率を掛けた数で、切り替えた時点で2Dと同じ数から始まる。⊙は2Dに合わせた正面へ戻す（`reset`）。最初の正面は2Dの画像の表示の大きさ・位置・拡大から合わせる（Webの`initialView`）。全画面のボタンと「作品」メニューの「全画面で表示」は、3Dの間は2Dのプレゼンテーションでなく、キャンバスの領域だけを全画面の窓に出す（Webの`canvasAreaEl.requestFullscreen()`。レール・入力パネル・タブの行を外し、履歴帯は畳む）。Escはまず全画面を出る。3Dを離れたとき、窓の全画面を窓のボタンで出たときも、キャンバスの全画面は終わる。ビューア自身の全画面（ツールバーの「全画面」）はWKWebViewの要素の全画面で開く。
- Esc：3Dを選ぶとビューアにキーボードを渡し、ビューアにキーボードがある間はEscで2Dに戻る（ビューアの`return-2d`）。
- 見た目の状態：カメラ・厚み・レイヤー奥行き・背景は、同じ入力の間だけメモリに残し（Webの`remember`／`recall`）、2Dへ戻って3Dを開き直すと戻る。保存しない。2Dの拡大と位置は別に保つ。
- 第三者の表示：配布物の`THIRD_PARTY_NOTICES.txt`を、「inkuについて」のライセンス一覧の「3D表示（実験）」に全文で載せる（`build-macos-notices.py`が同梱の写しから読み、Release添付の第三者通知にも入る）。作り直しで、写しの入力の`core/Cargo.lock`のハッシュも今の値になった（部品の一覧は前と同じ136に、この1つが加わって137）。
- Webと違う所：iOSは3Dを出さない（WebKitのつなぎはmacOSだけ。iOSのアプリのターゲットは無く、今のcoreの成果物もmacOSだけで、iOS向けのbuildは確かめていない）。入力が作れないとき、Webは最初の15秒の待ちを残すが、Swiftは止める。同じ入力のままなら読み直さない（Webは作品のオブジェクトが替わるたびに送り直す）。拡大の段と表示の率はSwiftの2Dに合わせた（Webは0.25ずつ足し、当てはめを100%と出す）。全画面中のEscは、窓の中のどこにキーボードがあっても全画面を出る（ブラウザの全画面と同じく、ビューアには届かない）。
- 確認：AppCheck `--ddl3d-only`（窓に載せない画面外のWKWebView、960×640）。ready 216 ms、`fixtures/solids.json`の文字のままの入力で226 ms後に`rendered`、`inputDigest`はSwiftで計ったSHA-256と一致、9物体、17,058三角形、準備222 ms。Scoreでない入力は`invalid_score_or_version`の`failed`、再試行で新しいmountがreadyになり同じ入力はまた失敗する。種を2^53+1にした保存作品の入力は14欄のうち11欄（入らない3欄は上の版の欄）で、種は10進の文字列のまま、ビューアの`inputDigest`は入力のSHA-256と一致。作品タブと同じ組み立てのSwiftUIの器（このプロセスが作り、前に出さない窓）でも、別のmountで同じ入力を279 msで描き、`inputDigest`が一致した。module Worker・WASMはアプリ専用スキームで読めた。`--tooltips-leftovers-only`はWebの3Dの2か所（切替のツールチップとiframeの`title=`）の行を足して170か所・159一致・欠け0・除外11。`sync-ddl3d-viewer.py --check --app`は写しと完成appのそれぞれ10ファイルが一致。`build-macos-notices.py --check`は137部品で一致。Releaseのbuildは通り、同梱でappは約4.7 MB（resourceのbundleで3.8 MB。配布物3.4 MBと第三者通知の0.42 MB）大きくなった。切替の見た目、実際の窓での回す・拡大、Esc、キャンバスとビューアの全画面、PNG・GLBの保存先の確認、失敗の表示と再試行は、作者の画面での確認に残す。

## 2026-10-18 ライブラリのページ番号と番号の入力、履歴帯の作品の検索

macOS の時系列サムネイルでは、カードにフォーカスして矢印キーを押すと、左右は隣の作品、上下は同じ列の作品をプレビューし、ページの端では隣のページへ移る。

作者の指示（2026-10-18「以下の変更を反映」）。WebのBuild 1265〜1267のライブラリと履歴帯の変更（`72cc0ca77`、`0f579f3d8`、`c69ede09f`、`c265e28bb`、`f62812ed3`）に合わせた。次の節の「起点の後にWebへ入ったライブラリの変更（Build 1261〜1265…）は含めない」は、この節で取り込んだ。

- ページ番号：時系列・系譜ごとのページ送りの番号を、最新から数えた通し番号にする（Webの`libraryPagePosition`、Swiftの`LibraryPagePosition`）。選んだ作品から開いた位置は、その手前のページ数（始まりより前の件数をページの件数で割って切り上げた数）を含めて表示し、「新しい」で1減り、「古い」で1増える。最新に着いてページの区切りを揃え直すときだけ、総数が1減ることがある。ページの送り方そのものは変えない。
- 番号の入力：ページ番号を入力欄にし、後ろに「/ 総数」を置く。数を入れてReturnでそのページへ移る。番号はWebの`libraryRelativePage`と同じく始まりから数えたページに直して`setPage`へ渡すので、始まりより前のページは「新しい」と同じく始まりを動かす。系譜ごとでもどのページからでも移れる（Swiftの系譜ごとは時系列と同じ`setPage`で、もとから先頭のページに限らない）。範囲外は最初か最後のページに丸める。数でない入力・空・今のページは移らず、読み直しもせず、欄に今のページを書き戻す。欄を離れるとReturnと同じに扱う。Escは数を戻して欄を離れるだけで、ライブラリを閉じない（macOSの欄がライブラリより先にEscを受け取る）。欄に入ると数を選んだ状態にする。読み上げの名前とツールチップは`historyPageJumpLabel(総数)`。読み込み中は今までどおり「読み込み中」と出す。
- ライブラリの検索欄：履歴帯の検索と同じ部品（macOSの検索欄`InkuSearchField`）にし、枠・文字の大きさ・消去ボタンを揃えた。窓の外の見出しを消し、窓の中の薄い字を`historySearchPlaceholder`（作品名・記述・ハッシュ・作品ID）、読み上げの名前を末尾の「:」を外した`historySearchLabel`にした。説明のツールチップは今までどおり。入力のたびに検索語を反映し（ライブラリのモデルが180 msまとめる）、変換中の文字は反映しない。Escはライブラリを閉じ、検索語は保つ（Webと同じ）。Mac・iPad ではライブラリと履歴帯の両方で作品名の一部を検索でき、改名・削除は次の検索に反映する。% と _ は文字として扱い、履歴帯では作品 ID の全文を優先する。全文が収まらない欄では「検索」と表示する。2026-10-15の節の「検索は記述／hash／作品IDのラベル・説明と、入力欄内のクリア操作をWebへ揃える。クリア後も入力focusを保つ」は、ラベルが窓の中の薄い字になり、クリアが検索欄の消去ボタンになる点で、この節で置き換わる。
- 検索欄の文字の大きさ：両方の検索欄をWebの`--btn-sm-font-size`（12 px、文字の大きさの設定に従う）にした。履歴帯の検索はこれまでシステムの13 ptだった。高さは1行の操作の高さ（26 pt、文字を大きくすると高くなる）。
- 作品の検索の場所：キャンバス上部の系譜タブの右から、履歴帯の絞り込みボタンの右へ移した。2026-10-16の節の「キャンバスの系譜タブ横の検索」は、場所についてこの節で置き換わる。照合のしかたと、検索だけでは表示作品を切り替えないことは変えない。履歴帯の見出しは1行に収まらなければ2行に組むため検索欄はそれぞれの組み方に1つずつあり、入力していない方は適用中の検索語に合わせる。
- 0件と答え待ちの枠：検索か印の絞り込みで0件でも履歴帯を消さず、サムネイルの代わりに破線の空の枠を1つ置く（`HistoryStripPlaceholder`）。答えが出て0件なら「候補無し」、絞り込み中にサムネイルが無いまま答えを待つ間は「検索中…」、作品を持ったことのある履歴帯が絞り込み無しで答えを待つ間（検索を消した直後）は「読み込み中」。検索欄の下の「一致する作品がありません」は消した（失敗の「検索できませんでした」は残す）。
- 列の高さ：サムネイルの列は、選んだ表示項目の組ごとに、それまでの最も高い高さより低くしない。Swiftは文字の大きさも組の鍵に含める（表示項目の行の高さが文字の大きさで変わるため）。
- Webと違う所：Webは検索の答えを待つ前に履歴帯を空にするが、Swiftは答えが届くまで前のサムネイルを出したままにする。そのため「検索中…」は、前の答えも0件でサムネイルが無いときだけ出る。Swiftは絞り込みの変更から180 ms待って読み始めるので、その待ちも答え待ちに数える（`LibraryModel.awaitingRead`）。数えないと、0件の検索を消した直後、読み始めるまで履歴帯が消える。Swiftの検索欄はmacOSの検索欄で、Webの「×」の文字の代わりに虫眼鏡と検索欄の消去ボタンがある（2026-11-09の節で、虫眼鏡の無い欄と「×」に替えた）。
- 同梱の参照資料：`ui-reference.json`を`export-web-reference.mjs`で`6ce57e952`（Web/Server v2.15.191、Build 1267）から作り直した。記録した10個の入力のSHA-256はそのcommitのものと一致する。Render engine ver. 85、DDL 19、DDL engine 62は変わらず、「Inku について」の対応するServerはv2.15.191（Build 1267）になる。文言は日英とも、2鍵が変わり（`historySearchLabel`、`canvasSearchHint`）、1鍵が消え（`canvasSearchEmpty`）、4鍵が加わった（`historyNoCandidates`、`historySearching`、`historySearchPlaceholder`と、関数の`historyPageJumpLabel`。写しでは既存の関数の鍵と同じく`%@`が1つの型）。ほかの文言・関数の文言・キャンバスの情報・歳時記の見本・ツールチップの鍵の一覧は同じ。
- 確認：AppCheck `--library-pagination-only`（600件・1ページ56件・offset 112で開くと「3 / 11」〔これまでの数え方では「1 / 9」〕、「古い」で「4 / 11」、「新しい」で「3 / 11」「2 / 11」「1 / 11」、番号の入力で「1」は「1 / 11」、「99」は「11 / 11」、「abc」・空・空白・今のページは移らず読み直し0回、系譜ごとのリストで「15 / 75」から「16 / 75」へ進めて「14」を入れると始まりが104へ動き「14 / 75」）。`--library-parity-only`（今までの検索の照合に加えて、履歴帯のモデルで、検索の答えを待つ間は3枚のサムネイルを残し、0件で「候補無し」、続く検索を待つ間は「検索中…」、検索を消した直後は読み始める前から「読み込み中」、作品が戻ると枠が消える）。`--library-browsing-only`と`--tooltips-leftovers-only`は通ったまま（ツールチップの照合はBuild 1162のWebの168か所の表で、行は足していない）。Escでライブラリが閉じないこと、検索欄の見た目、枠が1つだけであること、列の高さが下がらないことは、作者の画面での確認に残す。

## 2026-10-18 ライブラリを表示中の作品の位置で開く

作者の指示（Serverとの UI の差）。Webの2026-10-17の変更（`02b22ca0d`、`f03146c24`、`fd2568535`）に合わせた。

- 開く位置：制作に表示中の保存作品が、ライブラリの今の検索・絞り込み・並び順に入るとき、その作品をページの先頭（サムネイルは左上、リストは最上部）にして開き、グリッドではそのカードにキーボードの焦点を移す。プレビューが開いていればその作品へ替え、閉じていれば開かない。位置は絞り込み後の順序で数える（`libraryIndex`。Webの`openWith(…, anchorId)`）。ごみ箱の表示、条件に入らない作品、未保存の候補、作品が無いときは、前のページのまま。開くたびにページを読み直す（Webと同じ）。この移動のために候補を保存しない。
- ページの始まり：開いた作品の位置か、その系譜の位置がページの始まり（`startOffset`）になり、「新しい」「最新」でその前へ戻れる（有効の条件はWebと同じで、始まりより前に作品があるとき）。グリッドが測った件数が変わるときは、窓やプレビューの開閉による表示枠の変化でも、高さの違うカードによる縮みでも、先頭の作品を保つ（Webの`setPageSize`）。手元の作品で足りれば読み直さず、足りなければページだけ読む（背後の系譜は読み直さない）。下の「ライブラリのページ送りを軽くする」の節の「窓の大きさやプレビューの開閉で表示枠が変わるとき、絞り込みや表示形式を変えたときは、今までどおり先頭から数え直す」は、表示枠と表示形式についてこの節で置き換わる。絞り込みを変えたときは今までどおり先頭から。
- 系譜ごと：開いた作品の系譜を先頭にし、それより新しい系譜は「新しい」で見る。サムネイルの系譜ごとは、派生の無い1作品の系譜でも開いた作品の系譜を残す（Serverの`include_id`。検索・絞り込み・ごみ箱を変えるまで）。見出しはWebの「（派生のある系譜と選択作品の系譜）」。リストの系譜ごとは、開いた作品の系譜を展開する。系譜の中の作品のカードへはスクロールで寄せ、キーボードの焦点は移さない（系譜のカードに焦点の枠が無いため）。InkuPersistenceで、Serverと同じanchor・includeの読みを1回で行う。
- 時系列と系譜ごとの往復：Webの時系列のページは系譜の一覧と別に保たれるので、Swiftでも系譜ごとへ移るときに時系列の位置を覚え、戻るときに戻す。開いた作品の焦点が残っていれば、戻ったときにもう一度焦点を移す。サムネイルとリストの切り替えは時系列の先頭の作品を保つ（これまではページの境目へずれた）。
- ダブルクリック：サムネイルの1回のクリックはプレビュー、ダブルクリックは時系列なら作品タブ、系譜ごとなら系譜タブでその作品を開く（Webの`openThumbnail`）。グリッドのカード、系譜のカードと行、リストの系譜の代表の画像に付けた。リストの表は行のダブルクリック（とReturn）で開く。ごみ箱では開かない。
- Webと違う所：Swiftには並び順（新しい順／古い順）があるので、位置はその並び順で数える。リストの表の行と系譜のカードにはキーボードの焦点を移さない（SwiftUIの表は行を選ぶとプレビューが開くため）。表は画像だけでなく行全体のダブルクリックで開く。
- 同梱の参照資料：`ui-reference.json`を`export-web-reference.mjs`で`f438d3221`から作り直した。この枝のweb・server・coreは起点`162daa66d`（Web/Server v2.15.184、Build 1260）と同じで、記録した10個の入力のSHA-256は`162daa66d`のものと一致する。「Inku について」の対応するServerはv2.15.184（Build 1260）、Render engine ver.は85。文言は日英とも7鍵が加わり（3D表示の`ddl3d*`。Swiftに3D表示は無く、引かない）、2鍵が変わった（`tooltipRefineSingle`、`historyLineageGroupsDerivedOnly`）。消えた鍵は無い。
- 起点の後にWebへ入ったライブラリの変更（Build 1261〜1265：ページ番号を最新から数える、ページ番号の入力、作品の検索を履歴帯へ）は含めない。
- 確認：AppCheck `--library-pagination-only`（開いた作品がページの先頭に来ること、広いページでも先頭を保つこと、「新しい」「最新」、星の絞り込みで外れる作品ではページが動かないこと、サムネイルの系譜ごとが1作品の系譜から始まること、時系列へ戻ると開いた位置を保つこと）。`--library-paging-perf-only`で送りの性能を測り直した（2172×1010で主スレッドのCPU時間の中央値203 ms、カードの作り直し56、同時の復号4、2ページ目のメモリの命中56/56、送り1回の読み込み1）。焦点、ダブルクリック、プレビューが付いて行くことは作者の画面での確認に残す。

## 2026-10-18 ライブラリのページ送りを軽くする

1回のページ送りで、ライブラリの56枚のカードのSwiftUIの木を3回作り直し、サムネイルの復号を56本同時に走らせていた（作者の指示「ライブラリのページ送りの遅さ」）。見た目・文言・操作は変えずに、次のように軽くした。

- ページの件数：同じ表示枠のまま、高さの違うカードのために件数が減るときは、Webの`setPageSize`と同じく先頭の作品をそのまま置き、収まらなくなった作品を次のページの先頭へ回す。ページも背後の系譜も読み直さない。ページの始まりはこのときだけずれ（Webの`startOffset`）、「新しい」でその前の作品へ戻れ、「最新」で先頭へ戻る。窓の大きさやプレビューの開閉で表示枠が変わるとき、絞り込みや表示形式を変えたときは、今までどおり先頭から数え直す。
- カード：カードは表示する値（作品・ラベル・世代・選択・表示中・押せるかどうか・モデルの行）を受け取り、値が変わったときだけ作り直す。作品のメニューは開いたときに組み立てる。メニューの可否と保存表示ラベルはページを読むときに一緒に読み、作品と同じ更新で出す。カードのキーボードの焦点は、カードに出ている作品のIDで持つ。ページが替わると焦点のカードは無くなり、Return・Spaceは焦点のカードの作品に効く。読み込み中の印はページャーなどの小さな部品だけが読む。
- ツールチップ：吹き出しの位置を測るAppKitの部品は、ポインタかキーボードの焦点が来たときに置く。外から押せなくされた部品だけは、ポインタを知るために常に置く。焦点の対応は、文字入力と、フルキーボードアクセスが有効なときの操作部品にだけ付ける。吹き出しの見た目・文言・位置・出る速さは変えない。
- サムネイル：画面のための復号は同時に4つまで。カードが別の作品に替わって待つ表示が無くなった読み込みは止める。読み終えた画像は50ミリ秒ごとにまとめて出す。ページを出した後、次のページの保存済みPNGを低い優先度（同時に2つまで、画面の読み込みの後）で復号してメモリに置き、画面に出ている作品は押し出さない。メモリの上限は96MiBから160MiB（512pxで約1MBの画像の2ページ分と、履歴帯・系譜の分）。
- 系譜：系譜の推敲の印とコメントは系譜のスナップショットから読む。これまでは、ライブラリのページを送ると、そのページに無い系譜の作品の推敲の印が外れて見えた。ラベル・ロック・推敲メニューの見出しは系譜のカードの中の小さな部品が読み、ライブラリのページの読み込みで系譜のカードを作り直さない。
- 測り方：AppCheck `--library-paging-perf-only`（600件の一時DBと保存PNG、画面に出さない窓、背後に系譜）。2172×1010（1ページ56枚）で、1回の送りの主スレッドのCPU時間の中央値は416 msから207 ms、カードの作り直しは168から56、NSViewは3486から2358、同時の復号は54から4、2ページ目を開いたときのメモリの命中は0/56から56/56。2172×960（3ページ目で56枚から42枚に縮む）では、その送りの読み込みが2回から1回、系譜の読み直しが1回から0回。AXクライアントがつながった状態は、プロセス内では再現できず測っていない（SwiftUIはAXクライアントが無いとAXの木を作らない）。残るNSViewは、AppKitの`.borderless`のボタン・`Menu`と、SwiftUIがそれらの前後に分けて作る描画の部品で、見た目を変えないため残した。
- 確認：AppCheck `--library-pagination-only`（縮みで先頭を保つこと、ページを送っても系譜がコメントを保つことを追加）、`--thumbnail-memory-only`（復号が4つまでであること、待つ表示が無くなった読み込みの後の再表示、先読みが画面の作品を押し出さないことを追加）。ツールチップの出方とカードのキーボード操作は作者の画面での確認に残す。

## 2026-10-17 ChatGPTプランの次の行動の表を共有coreへ移す

ChatGPTプランの失敗で画面に出す次の行動（再試行・接続し直す・同意・設定・モデル・書き直す・使用量・調べる）と、パイプラインが自動で再試行するか（`provider_rejected`・`transport_unavailable`・`transport_timeout`）は、UniFFIの`provider_wire`の`sign_in_failure`（step 6 までは`chatgpt_failure`）が答える。表の正本は共有coreの[`provider_wire/chatgpt.rs`](../core/crates/inku-pipeline/src/provider_wire/chatgpt.rs)で、ServerとAndroidも同じ表を引く（共通Rustの段5）。

- `ChatGPTPlanDiagnostic`の一時的な印の一覧と次の行動の表を消し、印と（coreが分類した失敗のときだけ）一時的かどうかを`sign_in_failure`へ渡す。表に無い印は`provider_rejected`と「調べる」。coreが流れやHTTPの失敗を自分で分類したときは、その答えの`failure`と`action`をそのまま使う。
- 自動で再試行するかは、次の行動から作らず、表の`failure`を使う。「再試行」を出す印でも、`chatgpt_cancelled`などは`provider_rejected`のままで、パイプラインは自動で再試行しない。
- Swiftが出す印で次の行動が変わるのは7個：`chatgpt_attempt_busy`（調べる→再試行）、`chatgpt_auth_rejected`（調べる→接続し直す）、`chatgpt_cancelled`（調べる→再試行）、`chatgpt_consent_declined`（調べる→同意）、`chatgpt_registration_incomplete`（調べる→接続し直す）、`chatgpt_session_changed`（接続し直す→再試行）、`chatgpt_session_stale`（調べる→接続し直す）。自動で再試行するかが変わる印は無い。
- coreは流れの応答IDと関数呼び出しのIDを確かめ、モデル一覧で公開できない行と同じslugの2行目以降を落とすようになった（段4で旧いSwiftとの違いとして伝えたもの）。Swiftの側の変更は無い。
- 確認：共通の試験データの`chatgpt`の節162行（要求16、流れ57、失敗9、一覧5、`chatgpt_failure` 75）を、core自身とSwiftの受け手の両方で読む。段4で外した、応答IDの食い違いを断る試験を戻した。

## 2026-10-17 ChatGPTプランの本文と流れの読みを共有coreへ移す

ChatGPTプランの描画とVisionの要求本文、SSEの流れの読み、HTTPの失敗の分類、モデル一覧の読みは、UniFFIの`provider_wire`（`inku.provider-wire.v1`）の`sign_in_request`・`sign_in_vision_request`・`sign_in_stream`・`sign_in_error`を呼ぶ（この節では`chatgpt_request`・`chatgpt_vision_request`・`chatgpt_limits`・`chatgpt_stream`・`chatgpt_error`・`chatgpt_catalog`。モデル一覧の読みは step 5 からcoreの手順の中にあり、step 6 で`chatgpt_catalog`は外から呼べなくなった）。正本は共有coreの[`provider_wire/chatgpt.rs`](../core/crates/inku-pipeline/src/provider_wire/chatgpt.rs)で、ServerとAndroidも同じ規則で読む（共通Rustの段4）。

- Swiftの`ChatGPTResponseDecoder`を消し、受け手を[`ChatGPTWire.swift`](Packages/InkuHost/Sources/InkuHost/ChatGPTWire.swift)にした。描画の本文はeffectのpromptを元のJSONのまま渡し、coreの本文の文字列をそのまま送って観測記録にも書く。
- 流れはこれまでどおり最後まで受けてから1回で読む。受けている間に守るのは、coreが返す流れ全体の上限（`wire_limit`）だけで、1つのeventと答えの上限はcoreが読むときに確かめる。最後の`response`は観測記録に渡す。道具の形の診断はcoreが返す形だけをログに書き、本文と引数は書かない。
- 一時的な失敗かどうか（再試行するか）はcoreの分類に従う（作者の決定）。画面に出す次の行動はSwiftの表のまま決める。項目が未完了の応答と、完了の印が`completed`でない要約は、これまでの再試行から断りに変わる（Serverと同じ）。流れが完了の前に終わった場合と`response.incomplete`は、これまでどおり再試行。
- 形の崩れた流れ（JSONでないevent、UTF-8でないバイト列など）は`chatgpt_response_invalid`にする。これまでJSONでないeventは内部の印`invalid_json`で止まっていた。
- これまでSwiftだけが断っていた形のうち、`response`を持たない`response.created`と、`response.created`と`response.completed`の応答IDの食い違いは、Serverと同じく断らない。Visionの画像はcoreのdata URLの判定に従い、型の無い`data:;base64,…`も送る。
- モデル一覧はcoreの答えをそのまま使う（作者の決定）。同じslugの重複や空の名前を落とさず、オブジェクトでない行があれば一覧全体を読めないものとして`chatgpt_response_invalid`にする。HTTPの失敗の本文は、`response.error`の`param`と、`type: "error"`の形の本文の印も読む。
- token・登録の保存・ロック・取消・時間切れ・使用量の上限での一時停止・観測記録は変えない。
- 確認：共通の試験データの`chatgpt`の節69行（要求8、Vision 8、流れ42、失敗9、一覧2）を、core自身とSwiftの受け手の両方で読む試験を足した。旧い読み手を直に試していた試験は、流れ全体を読む形に直した。旧いSwiftとの差は69行中23行で、内訳は段4のRESULTに残す。

## 2026-10-17 照合表にstroke-dashoffsetを足す（I-723）

カンバス地は2026-10-15の描き直しから、糸目の破線に`stroke-dasharray`と`stroke-dashoffset`を書く。照合表に`stroke-dashoffset`が無かったため、カンバス地の作品はすべて照合表の外になり、macOSの作品の画面では「Skiaで描けませんでした（attribute）」となって描かれなかった。作者の指示（I-723に対応）による。

- 照合表（共有coreの[`inku-display`の`check.rs`](../core/crates/inku-display/src/check.rs)）に属性`stroke-dashoffset`を足した。値の制限は置かない。
- Skiaの`SkSVGNode`は`stroke-dashoffset`を読み、`SkDashPathEffect`の位相として破線をずらす（Chromeと同じ）。今のcoreで7つの地を描くと、照合表の外はカンバスのこの属性だけだった。
- 描き比べ（2026-10-17）：カンバスの糸目は薄く、物差しに見えないので、同じ形の破線を濃く太く描いた合成の作品で、SkiaがChrome 155と一致することと、ずれを消すと一致しないことを確かめた。拡大の窓（Graphite）もCPUと一致した。
- 照合表は共有なので、Androidでもカンバス地の作品はresvgではなくSkiaで描かれる。
- 確認：共有coreの`inku-display`のSkiaの試験（ずれがChromeと一致し、消すと一致しない試験を足した）、今のcoreが7つの地をすべて照合表の中で描く試験（新規）、照合表の外の判定の試験（属性の見本を`stroke-miterlimit`に替えた）、`inku-display-gpu`の試験（G2に1件を足した）。

## 2026-10-16 Serverとのシングルユーザー整合

単作品PNGのUI設定はWebと同じく有効時に透明、無効時に白背景とする。旧UI設定はraw fieldの有無を確認して一度だけ移行し、旧fileのfield欠落と新規環境を区別する。保存作品・保存済みexport options・execution journalは変換しない。clipboard画像は白背景固定とし、共有カード・animation・複数作品PNGの既存背景契約へ同じflagを流用しない。PNG候補は保存templateから列挙する。

表示用 SVG に説明を付けるときは Server の `_inject_svg_desc` に従い、制御文字を除き前後の空白を取ってから、最初の `desc` を置き換える。無ければ `svg` 開始タグの直後に挿入し、空の説明では変えない。透かしの有無にかかわらず保存正本は変えない。

SVG・PNG・共有カード・コンタクトシート（`ExportSheets`）・クリップボード（`export_kind: "clipboard"`）・`AppModel.exportSVG(to:)`（`<desc>` 保持）の書き出しでは、共通 core の電子透かし（`WatermarkCore` 経由で `InkuCore.savedWork` の `watermark_svg` / `watermark_png`）を適用する。設定は `interface.json` の `ExportOptions.watermark` に保存し、`ExportSettingsView` の第 5 タブ（`電子透かし`）から切り替える。見えないメタデータと `render_hash` のみ既定オン、インスタンス特定項目（`work_id`・`created_at`・`export_kind`・`author`）と右下の見える署名は既定オフとする。PNG で見える署名がオンの時は同梱の Noto Serif JP（`AnimationEncoder.fontURL`＋`InkuCore.prepareRasterFonts`）で描画し、共有カードでは刻印との重複を避けて角の署名を省略する。macOS の `InkuPasteboard.copy(image:)` は、透かし（`iTXt`/`tEXt`）と `eXIf` チャンクを落とさないよう生の PNG バイト列を `NSPasteboard.general.setData(data, forType: .png)` で直接書き込む。共有カードは共通 core（`InkuCore.savedWork` の `card_svg`、`ExportService.cardImage`）が幅 1080px・周囲余白 32px・地色 `#fcfbf8` の下に淡い情報帯（`#f4f0e8` と上罫線 `#e6e0d5`）を配して組版し、同梱の可変フォント `NotoSerifJP-Variable.ttf` で描画する。記述（`headnote`）と右下の印（`inku_card_seal`、公式 5×5 カラーモザイクロゴ 15 マス＋`inku`）は既定オンとし、任意の題・日付・モデルは `ExportOptions`（`cardIncludeTitle`・`cardIncludeDate`・`cardIncludeModel`、既定オフ）に保持して `ExportSettingsView`（カード書き出し）と `ExportView`（`.shareCard`）の両方から切り替えられる（文言は `ui-reference.json` を通じて Web と揃える）。

候補並列数はローカルのclient上限として既定4、1〜16の整数を保存し、範囲外を拒否する。開始時に値を固定し、実行途中の設定変更は次回に適用する。Server全体のworker上限は追加しない。デモの新規UI編集は1〜999秒とし、保存済み1000〜3600秒は読取り・起動・無変更保存で保持する。

ライブラリのpage件数は各行の実測最大高をfractional値のまま積算する。同じ表示枠で高さの違うカードのために件数が減るときは、Webの`setPageSize`と同じく先頭の作品を保ち、収まらない作品を次のページへ回す（2026-10-18）。保存表示ラベルはbatch元行番号等のprovenanceからページ単位で投影し、欠落時は番号を捏造しない。別runで同じ番号があっても作品の操作・選択・コピーはUUIDを使う。キャンバスの系譜タブ横の検索はライブラリ検索から独立し、UUID完全一致、記述部分一致、hashの先頭・末尾・全体を大文字小文字によらず照合する。検索だけでは表示作品を切り替えず、履歴帯の選択時に開く。

配置の1案・4案とてざわりの次の4案は（Server SPEC 2026-10-17）、選択済み未保存候補の全保存に成功してから候補を置換する。途中失敗では残る候補と選択を保持し、成功済み候補を再保存しない。保存して閉じる処理とは分離する。保存作品の生成情報にはその作品UUIDのコピーと短時間の成功表示を置き、対象変更後に古い成功を表示しない。

自動backupの新方式は1〜365日・1〜100世代とローカル時刻で指定し、最終自動backupのローカル日付＋日数の指定時刻を期限とする。初回は即時対象、手動backupは自動期限を進めない。旧時間周期は利用者が新方式を保存するまで保持し、閲覧・移行だけで世代を削除しない。自動保存成功後だけ所有する自動世代を整理する。アプリ終了中は実行しない。作品・実行JSONへServer application logの削除・rotation・圧縮方針を適用しない。

Webと共通の内容・順序・文言を先に示し、system theme・初期出力形式/profile等はmacOS補助項目として保持する。local DB、Keychain、native保存panel/bookmark、Finder/OS共有、OSメニューとshortcut、系譜詳細の推敲メニュー、全batch行と結果不明の明示確認を保持する。同梱catalog/UI参照は確定したcleanなsource SHAから生成し、利用者のモデル名・用途・使用可否overrideを保持する。これらは改修の要求であり、build・実機確認・作者受入の完了を示さない。

## 2026-10-15 歳時記の例文ラベル

歳時記の一覧と指示書エディタ内の見本では、例文の先頭にWebの写しの`saijikiPreviewExampleLabel`を付ける。ラベルは画面の言語（「例文：」／"Example: "）、例文そのものは選んだ語の言語に従う。効き方の文と例文を区別でき、語や指示書は変更しない。

## 2026-10-15 ライブラリのページ送り

ライブラリの時系列・系譜ごとの一覧はWeb/Serverと同じくSVG本文を読み込まず、保存済みPNGサムネイルを表示する。容量表示は保存SVGのUTF-8 byte数を使う。PNGが欠落／古い場合だけ対象1件のSVGを読んで作り直す。制作・系譜・推敲・書出しへ渡す作品は、操作時にそのIDから完全な保存記録を読み直す。サムネイルのtask識別子にSVG本文を使わない。カード高さの記録だけでライブラリ全体を再構築しない。ページ送りでは背後の系譜を再取得せず、明示更新と作品変更時は従来どおり更新する。

メニューの可否は保存journalのorigin／authorityだけをページ単位で読み、結果も一括で反映する。指示書・Score・描画条件全体をカードごとに読み直さない。完全な保存条件と同じ必須object／文字列と作品IDを検証し、欠落・不正な記録を操作可能とは扱わない。

ページ内のカードの表示枠とボタン・メニューは再利用する。画像は描いた作品IDとhashが現在と一致するときだけ表示し、全文の展開は作品IDで作り直す。チェック・操作対象も保存作品IDで切り替え、前ページの状態を引き継がない。

Webの`HistoryThumbnail.svelte`と同じく、画像ごとの待機アニメーションは表示しない。既存96MiB上限の復号済みPNGキャッシュを表示時に同期参照し、訪問済み画像をtask待機のために消さない。未読画像は静かな背景を表示して非同期に取得する。SQLite読取・PNG復号・描き直しを同期参照の経路に入れず、512pxとID/hashの一致条件、LRU上限・孤児削除を保つ。限定確認はAppCheck `--thumbnail-memory-only`。

## 2026-10-15 ライブラリのプレビューと検索・履歴帯

作品プレビューは画像、開き方の補足、記述全文、系譜・推敲・書出し、作品情報の表、コメントの順に並べる。画像のダブルクリックまたはキーボード操作でその作品を制作で開く。調べるだけでは制作欄を置き換えない。同じ作品を閉じて開き直しても未保存のコメントを保持し、別の作品の情報を混ぜない。作品情報は保存時刻・段階ごとのモデル（同じなら1行）・色カタログ・キャンバス・秒数・SVG容量・描画版・世代・短いhashと全hashのコピーを示す。書出しは形式を選んで、その作品を対象に設定画面を開く。

検索は記述／hash／作品IDのラベル・説明と、入力欄内のクリア操作をWebへ揃える。クリア後も入力focusを保つ。既存の記述・DDL・モデル・色の検索に加えて、hashの先頭と作品IDの全体／先頭も照合する。履歴帯のモデル名はcoreの`strip_label`を使い、API名の版・サイズ・variant・量子化を保つ。長い名前は小さい文字で折り返す。保存モデルの表示はAPIのidを使い、描画モデルを登録／有効化しない。

共有の代わりに置いていたnativeの「書き出し用」の印・フィルタ・作品属性を廃止する。これは実際のServerの共有権限を表すものではない。Swift物理schema v4の[migration](Packages/InkuPersistence/Sources/InkuPersistence/Resources/migration-v4.sql)で`library_annotations.for_share`だけを削除し、コメント・推敲印と作品・系譜・実行記録は保持する。正本は[Swift schema export](../persistence/reference/swift-schema-v4.json)。既知のv1〜v3を移行し、旧backupの復元も隔離snapshotでv4へ移行する。v4 DBは古いbinaryでは開けないため、旧版へ戻す場合は移行前backupと旧版を組にする。実際のファイル書出し機能は保持する。

## 2026-10-15 起動時の作品表示

Webと同じく、起動時は通常の保存作品を保存時刻の新しい順で読み、先頭の1作品を開く。ごみ箱と系譜だけの作品は対象外とし、前回選んだ作品IDの復元では決めない。作品の画像・指示書・記述・保存情報は、その作品の記録から読む。通常作品がない場合は空表示にする。この選択は初期化時の一度だけで、新規作成や一覧の更新では自動的に作品を開き直さない。再描画・LLM呼出し・履歴保存は行わない。

## 2026-10-15 バッチタブ

バッチの見出し・補足・本文の字体と行間、空欄の3行の例と行番号、件数と入力履歴の順をWebへ揃える。入力欄の右下をドラッグすると高さを変えられる。入力履歴は高さをウインドウの半分までに抑えたスクロール一覧で、先頭行を表示し、選択すると入力欄だけを復元して閉じる。次の条件のモデル・色カタログと写生・「筆致制限を外す」・キャンバス・新規作成を同じ並びに置き、nativeのseed詳細は条件見出しの三点へ置く。実行中の無効な条件欄は開始時の記録を表示し、次回用の設定値を書き換えない。

再開cardは中断の札、元の行番号・残件・完了数、元の入力と条件を使い完了済みの作品を描き直さない説明と再開操作を示す。実行中は現在行をcompactに表示し、次の条件を編集不可で表示した下に進捗と停止をまとめる。その下に直前に保存できた行の写生と指示書を読み取り専用で表示し、次の処理行の番号へ付け替えない。指示書のトークンはその保存作品の実測記録を読み、欠落は`-`とする。全成功の固定summaryは出さず、失敗がある場合だけ元行・本文・理由を展開したreportと失敗行の再描画を出す。背景バッチの失敗を単一描画の全体エラー欄へ複写しない。nativeの全行結果と結果不明の行の明示した再試行／省略は保持する。開始・再開・停止・固定request・保存契約は変えない。

## 2026-10-15 記述タブと指示書エディタ

記述タブの次のモデルはサービスとモデルを区切って表示し、ChatGPTプランを選んだときは使用状況への入口を併記する。色カタログの自動選択とキャンバスの表記をWebへ揃え、条件の主な行は写生・「筆致制限を外す」・キャンバスの3操作とする。nativeのシード／配色の詳細は「次に描く条件」の見出しの三点ボタンから開ける。接続先の不足やローカルbackupの案内は保持する。

既存作品と新規DDLはWebと同じ大きい指示書エディタを使う。本文へ最初のfocusを置き、下に既定で開く歳時記、右に押した保存作品の画像と編集中の範囲の枠を置く。新規では描画後に画像が出る旨を示す。語彙と簡易ガイドは本文上のボタンで開閉し、語彙のhover／focusで作例、クリックで本文のcaret／選択へ挿入する。別sheetは開かない。

新規ではファイル読込を下部に置き、編集を破棄・キャンセル・描画するも同じ下部へ揃える。指示書エディタ（新規・編集）と配置の調整の描画モデルは入力欄のタブの次の描画モデルを使う。筆致制限は編集と配置の調整では作品の記録の値（記録が無ければオフ）、新規ではタブの値を使う。これらの画面に別のモデル選択と筆致の切り替えは置かない。モデルで比べる画面の筆致の切り替えは残す。狭い画面では操作を折り返し、画像と範囲の案内を本文の下へ置く。範囲のpreviewはeditorが固定した作品の中に保持し、背後の制作画面へ流さない。取消で制作欄のdraft／保存作品を変えず、破棄は保存DDLへの1回のundo可能な置換とし、不正な範囲・IME中・描画中の既存制約を保持する。

## 2026-10-15 推敲アクションと候補ダイアログ

系譜カードの三点メニューもWebと同じ作品編集メニューにし、そのカードの保存作品へ共通の推敲項目だけを出す。DDL作品の省略、記述ロックの理由と無効化も共用する。保存作品が無い節点とゴミ箱の作品には三点ボタンを出さない。系譜の移動・印・書出し・削除を含むnativeの節点操作は右クリックで扱う。

作品ヘッダ、ライブラリ、系譜カードと詳細の共通メニューは、配置・色カタログ・配色・支持体・てざわり・記述・指示書エディタ・写生・モデル・AI自動推敲プロセスの順とする（2026-10-18 に4つの群へ置き換えた。上の節）。ヘッダには重複する再演・生成情報・奥書・系譜・全画面を混ぜず、各閲覧入口を使う。DDLから描いた作品では記述・写生・モデルを出さず、記述を編集DDLで確定した作品では理由を添えて無効にする。メニューを開くだけでは描画・保存しない。各操作は押した保存作品を固定し、制作欄の書きかけを候補の元に使わない。

「配色を変える」は保存SVGと保存色カタログのsnapshotから元以外の色の割当を列挙し、Serverと同じ作品ID由来の出発点と黄金比に近い互いに素の刻みで全体へ散らす。開くと最大8案、次の8案はそろってから置換し、前の選択と拡大を戻す。作品ごとの次の番号はダイアログを閉じてもアプリ内に保持し、停止・失敗を含め予約した番号へ戻らない。保存済みの色置換は1回の置換へ合成し、退役したカタログも自身のsnapshotを使う。選択した案だけを`color_arrangement_change`の子とし、番号と割当を残す。

「支持体を変える」は同梱の歳時記のじの順で現在の支持体を除く6案、無指定なら7案を開いたときに描く。保存Scoreの`canvas.ground.material`だけを替え、指示書の地の一文も置換または先頭に追加する。指示書を再compileせず、配置・色・筆記具・seed・wild・描画上限を保持する。選択した案を`ground_change`の子にし、新旧素材を残す。どちらも既存の保存Score再演と選択保存を使い、LLMを呼ばない。

配置・色カタログ・配色・支持体・てざわり・モデルは独立した大きいダイアログを共有し、左へ推敲対象と条件、右へ候補を並べる。モデルを選ぶ一覧は上部全幅に置き、筆致制限と最大4件の選択を使う。候補は最大4列（配置・モデルは2列）、候補をクリックすると1案を拡大し、再クリックまたは「一覧へ戻る」で戻す。＋／チェックによる複数選択は拡大から独立する。保存と全破棄のボタンは候補の上へ置く。未保存候補がある間は通常の閉じる操作を無効にし、保存して閉じるか全破棄して閉じる。選択保存後は最新の子の系譜を表示する。

色カタログは開くと現在以外の全カタログを描く。配置とてざわり、モデルは明示ボタンまで描かない。配置・てざわり・モデルで描き直すと前の候補を置換する。てざわりは既存の全文統一／文ごとの方式を保持する。候補の停止、部分保存の確定結果、対象作品の更新検出は既存の比較tokenと保存transactionへ従う。

AI自動推敲プロセスは、記述ロック・DDL直接入力の作品もVision方式を選べる（2026-10-18 にランダムを廃止し、Vision だけになった。上の節）。現在の2要素（色カタログ・配置）はどの親でも保存DDLから描き、記述を読み直さないためである。Visionモデルと方向性はVision方式だけに表示し、助言は要素の選択と付記へ使う。保存記述が空なら観察の材料にその作品の保存DDLを渡し、保存記述自体は変えない。ランダムへ強制変更しない。共通のプロセス画面へ単独の画像助言／その採用操作を混ぜない。

## 2026-10-15 系譜の表示と操作をWebに合わせる

系譜はWebのLineagePanelと同じ操作群（表示、表示中の作品、起点からの経路、選択、奥書、新しい起点）を置く。「表示」の群は、全体図では縮小・倍率・拡大を、通常の表示では「全体図」を出し、全体図を閉じるボタンは置かない。狭い作品域では群を折り返す。表示中作品の推敲と大きく見る、表示作品／経路／チェックの独立した書出しを使える。系譜のチェックはライブラリの選択と共有せず、全体図だけで読み込んだ節点も同じ系譜へ戻った後の対象に保持する。書出しを開くときにIDと経路の順序を固定する。

カードは幅210、画像の高さ118、2行の本文とし、世代ごとに中央へ並べる。チェック・スター・推敲印・表示中／同じ記述／同じ Score と seed／中間作品の札を上部へ、派生とモデルを画像の上へ置く。札は保存されたhashと状態だけで決め、欠落hash同士を同一としない。時刻・節点ID・親移動などの詳細はカード本文へ並べず、詳細や節点メニューで扱う。1回のクリックは系譜を保った閲覧、2回のクリックと大きく見るは作品タブを開く。表示中を再クリックしても保存作品を再読込しない。

全体図は独立した大きなモーダルで、縦横と40〜140%の倍率を選ぶ。閉じるのは右上の丸い ×（直径34、`InkuFloatingCircleButtonStyle`、吹き出しと読み上げは「全体図を閉じる」）と Esc（× の `.keyboardShortcut(.cancelAction)`）で、macOS と iPad で同じ。ヘッダーは × のために右を36空け、閉じるボタンを置かない（Web Build 1592）。開いたメニューや確認の窓があれば Esc はそれだけを閉じ、全体図は残る。閉じると通常の枝とスクロールへ戻す。背景のドラッグで移動でき、カードやボタンの操作は奪わない。全体図中は枝開閉と詳細ボタンを出さない。詳細は記述、hashの末尾と完全なdigestのコピー、保存時のengine／Build／モデル／seed、派生、コメントの表とする。過去の欠落値を現行設定で埋めない。節点ごとの未保存コメントは閉じて開き直しても保持し、前の作者指定の推敲メニューも残す。新しい起点は制作欄の記述・指示書・写生を保って、次の描画の保存親だけを外す。

## 2026-10-14 系譜詳細から推敲メニューを開く

系譜の節点の「保存情報・コメント」にある「推敲する」は、共通の作品推敲メニューを開く。その作品で使える配置・色カタログ・てざわりなどの項目と制約を他の入口と共有する。選んだ操作には押した節点の保存作品を渡し、表示中の別作品や制作欄の書きかけを対象にしない。削除済みの描画パラメータ編集への経路は使わない。

## 2026-10-14 読み取りとタッチの推敲を削除

作者の決定（製品SPEC §8.4）に合わせ、推敲の「読み取りを変える」と「言葉でタッチを変える」を削除した。

- 中身がなくなった「描画パラメータの編集」メニューと要素選択・言葉入力・その保存設定を削除する。「配置を変える」は独立した入口に残る。記述そのものの編集と通常の新規描画、モデル比較は保つ。
- 自律推敲とVision助言の要素は色カタログ・配置の2つ。古い設定の`reinterpretation`と`touch_change`は選択と要求から除き、新しい手動／自律要求も受け付けない。方向性の入力欄はVision方式だけに表示し、助言の材料にだけ使う。方向性や助言を描画の記述に加えない。色の世代は記述の作品でも親の保存DDLから別の色カタログで描き、指示書を書き直さない。
- 保存済みの`touch_change`と`reinterpretation`の辺と「タッチ／Touch」「解釈／Reading」のラベル、作品に残る`seed_text`と`interpretation_seed`の生成情報表示は保持する。描き直しは保存した`render_seed`を使い、言葉を種へ変換しない。描画seedが未記録の旧作品は従来の暫定0と注意を保つ。
- 同梱Web文言とツールチップ照合表から削除済みキーを外す。以下の過去の確認記録は、その時点での記録として保持する。

## 2026-10-13 文言の写しをBuild 1190のWebから作り直す

作者の指示（Server Build 1190との差の取り込み、段G）。

- `ui-reference.json`を`export-web-reference.mjs --source-root`でmain `d5659751`（Web/Server v2.15.114、Build 1190）から作り直した。「Inku について」の対応するServerはv2.15.114（Build 1190）。
- Swiftが直書きの鍵で名指すWebの文言は206で、日英とも写しに全部ある。1162から文が変わったのは、ChatGPTプランの案内2つと「配置を変える」のツールチップ。
- 段E（モデル設定の表示：用途のバッジ、3段階の推奨度、概算コスト、平均秒数、計測で応答の無い用途、公開できないモデルの折りたたみ、ChatGPTプランの共有の評価）は作者の決定で後回し。対応するServerの表示がBuild 1190でも、これらはSwiftに無い。新しい表示の値はServerのコードの既定値に無く、Serverの設定の保存にだけある。
- 段A〜Cで`Localizable.strings`に足したWebと同じ文はそのまま使う。
- 確認：写しの版（1190・v2.15.114・`d5659751`）、名指す鍵の有無、AppCheck `--tooltips-leftovers-only`。

## 2026-10-13 指示書で歳時記の語とマクロの名を補完する

作者の指示（Server Build 1190との差の取り込み、段C-3）。正本はWebの`features/ddl-editor/codemirror.ts`の`ddlCompletions`。

- 指示書の箱とエディタでは、指示書の言語（`AppModel.instructionLanguage(for:)`）の歳時記の語と有効なプラグインの名を候補に出す。プラグインの主の名とほかの名で照合し、主の名を括弧ごと入れる。
- 一覧は作者が打った時だけ開き、選ぶまで文を変えない（初めは何も選ばない）。語を選んで入れた時・名前の追従・外から文を戻した時は開かない。読み取り専用・変換中・開いた範囲の数の中では出さない。
- 語の始まりは、カーソルの前の空白・句読点・記号の無い並びのうち、候補の始まりに合う最も長いもの。英字の語の途中からは始めない（`.`と`_`は語の中に含める）。日本語は区切りが無いので、候補に合う最も長い末尾を取る。Webは曖昧な一致で並べるが、Swiftは始まりの一致だけ。
- 確認：AppCheck `--ddl-box-only` は本物の歳時記とプラグインを使い、UI 試験は括弧の補完とほかの名を確かめる。

## 2026-10-13 指示書の数の範囲を畳み、絵の上で確かめ、打ち直す

作者の指示（Server Build 1190との差の取り込み、段C-2）。正本はWebの`composition-ranges.ts`・`codemirror-ranges.ts`・`DdlViewer.svelte`・`DdlRangePreview.svelte`。

- 指示書の箱とエディタは、共有coreの範囲の表（`InkuCore.compositionRanges`、`inku.composition-ranges.v1`、32の範囲）と名前と数が一致する範囲の数（と古い［構図］の印）を、文を変えずに隠す（glyphを出さない）。名前には点線の下線。カーソルが範囲に入ると開き、その場で数を打ち直せる。数を直した後に範囲を離れると、名前が表の数に追従する（表に無い有効な数は「指定の範囲」、自分で書いた語は保つ）。名前を直したら追従しない。変換中は書き換えない。コピー・保存・描画は数を含む全文。
- カーソルが入っている範囲、または名前に乗せている範囲の枠を、作品の絵の上（拡大・移動に従う）に出す。無効な数は最後の有効な枠を破線で保つ。無効な範囲があれば書き方の例の案内を出し、「指示書から描画」・確定・描くを押せない。日本語は「-」「－」、英語は`to`に加え`-`と`–`を範囲のつなぎに読む。
- 範囲の読みはWebの`composition-ranges.ts`を写した（数は分母100万までの整数の分数）。
- 確認：AppCheck `--composition-ranges-only`（Webの試験の例と、畳み・開き・枠・追従・最後の有効な枠、画面に出さない実際の編集欄で数だけが隠れること、40）。

## 2026-10-13 指示書の箱で全文を編集し、「指示書エディタ」と「編集を破棄」を入れる

作者の指示（Server Build 1190との差の取り込み、段C-1）。正本はWebの`DdlViewer.svelte`・`DdlEditorDialog.svelte`。

- 作品の指示書の箱は、行番号の無い編集欄（語の色分けと置きの札はエディタと同じ）。表示中の作品ごとの下書きとして全文を直せ、打つだけでは描かず、「指示書から描画」で下書きを一度描く。描画中・保存していない作品・ゴミ箱では読み取り専用。表示する作品が変われば、その作品の指示書から始まる。
- 箱のボタン・作品編集メニュー・作品のエディタの題は「指示書エディタ」。エディタは箱の下書きで開く。
- 作品画面の歳時記で選んだ語は、箱が編集できるとき箱のカーソル位置へ、箱をまだ触っていなければ末尾へ入る。そうでなければ見本だけ。
- 「編集を破棄」を箱と作品のエディタに置く。確認の後、作品を描いたときの指示書へ全文を戻す（1回の取り消し単位）。同じ文・読み取り専用・描画中は押せず、新規のDDLのエディタには出さない。エディタで戻しても箱の下書きは変わらない。
- 確認：AppCheck `--ddl-box-only`。

## 2026-10-13 構図の選び直し（原理に沿う／偶然に委ねる）と「配置を変える」の移動

作者の指示（Server Build 1190との差の取り込み、段B）。正本はServerの`_recompose`・`compose`とWebの`recomposition.ts`・`RefinementAdjustView.svelte`・`WorkActionMenu.svelte`。

- 「配置を変える」は作品編集メニューから配置だけの画面を開く。「描画パラメータの編集」は2026-10-14に読み取り・タッチの推敲とともに削除した。配置の画面は「原理に沿う」（既定）か「偶然に委ねる」を選ぶ。
- 候補ごとに新しい構図の種を引き、共有coreの`recompose`（その候補の設定、保存した指示書、選び方、種、作品のIDは`sha256:`と指示書のSHA-256）で、数で書いた範囲を選び直す。指示書が変わった候補は、選び直した指示書を保存した作品の子として直接のDDLで描く（置きの控えを渡す）。変わらない候補は保存した指示書の文書のまま描く。構図の控えがある時は読めない答えや呼び出しの失敗で描画を止める。継ぎ目の句のある指示書はcoreの`recompose`が組み直す。
- 候補の札には動いた層と範囲（`層: 前 → 後`、層は1から）を出し、動かせないときは理由と「指示書は変えず、配置の seed を変えて描き直しました。」を出す。`unplaced_sentence`は「範囲も場所も書かれていない文があるため、指示書の範囲は選び直せない。」と説明する。範囲を選び直せない場合も、元の指示書を配置の seed だけ変えて描き直す。採用した子の系譜の辺の付記に`composition_seed`と`recompose_mode`を残す。AIプロセスの配置も「原理に沿う」で選び直す。
- 確認：AppCheck `--recompose-only`（本物のcore）、`--refinement-only`。

## 2026-10-13 補えなかった箇所の原文と理由、問い直し中を表示する

作者の指示（Server Build 1190との差の取り込み、段D1）。正本はWebの`holeCompletionIssues`・`PipelineStatus.svelte`・`providerAttemptText`。

- 補完が止まったとき（段が`needs_user_edit`か`failed`で、理由が`hole_completion_failed`か`hole_completion_context_limit`）と、変更案の承認を待つときに、指示書の補完の画面へ「補えなかった箇所」を出す。共有coreの`hole_completion_check`のうち断られた（`rejected`）・解けなかった（`unresolved`）穴ごとに、作者の原文と平易な理由を出し、通った穴は出さない。理由の文はWebと同じ（文脈が長すぎた場合も含む）で、知らない理由は「検査で断られた（符号）」と出す。
- 案が検査で断られた後の試行（試行の報告の`asked_again`）は「断られた案を理由を添えて問い直し中 n/m」と出し、通信の再試行と分ける。
- 確認：InkuHostの`HoleCompletionIssueTests`（出す条件と出す穴）、AppCheck `--completion-issues-only`（理由の文と`asked_again`）。

## 2026-10-13 前回のバッチのエラー作品だけを再描画する

作者の指示（Server Build 1190との差の取り込み、段F）。正本はWebの`BatchState.retryFailed`と`BatchPanel.svelte`。

- バッチが止まっていて失敗の行が残っていれば、結果の数の下に「エラー作品を再描画」を出す。押すと、失敗の行だけを、元の本文・行番号と開始時に固定した要求（描画条件・モデル）のまま描き直す。描き直しの中でも再試行の回数の設定は効く。待ち・要確認・省略・成功の行には触れない。成功した行は失敗・要確認の一覧から外れ、残った失敗はまた試せる。
- 確認：AppCheck `--automation-only`（成功1・失敗1・待ち1の記録で、送るのは失敗の行だけ、開始時のモデル、待ちの行は待ちのまま）。この確かめは「登録したモデルだけで描く」の後に材料がモデルを登録しておらず落ちていたので、モデルを登録した。

## 2026-10-17 providerの要求本文と応答を共有coreへ移す

APIキーを使うproviderの描画・Vision（推敲助言・奥書）・デモの本文と応答は、UniFFIの`provider_wire`（`inku.provider-wire.v1`）を呼ぶ。正本は共有coreの[`provider_wire.rs`](../core/crates/inku-pipeline/src/provider_wire.rs)。以下のprovider別の説明もこの実装に従い、Swiftにモデル判定・出力枠・schema変形・応答抽出の規則を複製しない。ChatGPTプランの要求とSSEは、この時点では変えず、同じ日の次の段で移した（「ChatGPTプランの本文と流れの読みを共有coreへ移す」）。

- `pipeline_request`へ接続の公開条件・モデル・effectのprompt・出力上限を渡し、`text_request`へsystem・text・画像data URL・temperature・上限を渡す。schemaのキー順序を保つため、promptは元のeffectのJSONバイト列のまま渡す。
- 本文はcoreが返す文字列をUTF-8へ変換してそのまま送る。名前順への書き直しはしない。URL・秘密でないheader・応答format・出力予算・Gemini countTokensのURL/本文もcoreの答えを使う。鍵はcoreへ渡さず、指定されたheader/prefixへhostが足す。
- `pipeline_response`／`text_response`のanswer・cut・malformed・http_errorと入力使用量を使う。HTTPの失敗分類と拒否の要約はcoreへ任せる。既知の実鍵の追加マスク、送受信・締切・流量・観測記録はhostに残す。
- 打切りの記録はcoreの`cut`と`output_budget`をシステムログへ渡す。描画は打切りを`malformed_payload`で拒否し、Visionはcoreが読めた文章を返す。本文・推論文はこのログに入れない。
- デモはServerのSDK廃止後と同じ1回送信とし、旧SDKを真似た追加再試行を削除する。助言のprompt文・助言JSONの切り出しは今回の移行に含めない。
- 確認：共通`provider-wire-cases.json`の要求246・text要求81・応答97行、HTTP分類・使用量・countTokens・観測保存・補助送信の限定check。公開fixtureの鍵は合成`KEY`で、実鍵や実応答をfixtureへ保存しない。

## 2026-10-13 Claudeの思考の出力枠と、上限で切れた応答の記録をServerに揃える

作者の指示（Server Build 1190との差の取り込み、段A）。要求と応答の正本は、2026-10-17に上記の共有coreへ移した。

- Claude 5（opus・sonnet・haiku・fable・mythosの5）とMythos Previewは、描画・Vision・デモのどれでもcoreが`max_tokens`へ8,192を足す。Claude 4系は足さない。
- 描画で上限に当たって切れた応答（Claudeの`stop_reason: max_tokens`、Geminiの`finishReason: MAX_TOKENS`、OpenAI互換の`finish_reason: length`、Responsesの`incomplete`／`max_output_tokens`）は、どの社でも答えにせず`malformed_payload`で拒む（Geminiは前は`provider_output_limit`でprovider_rejectedに分かれていた）。
- 切れた応答は、システムログ（subsystem `app.inku`、category `provider`）にServerと同じ1行`provider_output_limit {…}`を残す。JSONは鍵を名前の順に詰めて書き、`action`・`provider`・`model`・送った本文の上限`max_tokens`と、社ごとの項目（出力・思考／推論のトークン数、本文・関数呼び出しの有無など、無い値は`null`）を持つ。本文・推論文は含めない。Visionは切れた応答をそのまま返し、同じ行（`action: vision`）を残す。デモは残さない。この節より前の節の書き方（`unknown`、Geminiの`provider_output_limit`）はこれに改めた。
- 有料プラン限定の確かめ（Ollama Cloudの1トークンの要求）は、402も403も有料プラン限定と読んでいたが、確かめも札も2026-12-05にやめた。
- 見送り：ChatGPTプランのストリームのerrorイベントの`param`は残さない。Swiftはこの値を画面にも記録にも出さない。
- 確認：InkuHostの`ProviderOutputLimitTests`（Claudeの出力枠、Claudeの切れた応答の拒否、4つの記録の項目と記録の行）、`ProviderModelCatalogChecks`（402）、`GeminiThinkingLevelTests`ほか。

## 2026-10-13 OpenAI APIの描画をResponsesへ移し、推論設定をServerに揃える

OpenAI互換の接続先ホストが`api.openai.com`のときだけ、共有coreの[`provider_wire.rs`](../core/crates/inku-pipeline/src/provider_wire.rs)と同じ要求・応答処理を使う。公式仕様は[推論モデル](https://developers.openai.com/api/docs/guides/reasoning)と[GPT-6案内](https://developers.openai.com/api/docs/guides/latest-model)を参照する。

- 描画pipelineは非streamの`POST /v1/responses`を使う。本文は`model`、`store: false`、システムプロンプトの`instructions`、ユーザー本文の`input`、`submit_pipeline_response`のfunction tool（coreのschemaをそのまま`parameters`へ、`strict: false`）、`tool_choice: required`、`parallel_tool_calls: false`、`max_output_tokens`。推論指定があるときは`reasoning: {effort}`、温度を送るときは`temperature`を加える。
- 推論系`^(gpt-5|gpt-6|o\d)`には温度を送らない。そのうち`^(gpt-5\.\d|gpt-6-(sol|luna)(-|$))`は推論を`none`、それ以外（GPT-6 Astra・GPT-6.1 Sol・GPT-5無印・o系など）は`low`とし、答えの上限に25,000を足す。推論系でないモデルには従来の温度を送り、推論指定を付けない。
- `status: completed`だけを採用する。`output`のfunction callがちょうど1件で、nameが一致し、argumentsが文字列なら、その文字列を返す。function callが無いときはmessageの`output_text`をつなぐ。未完了・不正なcall・空の答えは`malformed_payload`で拒否する。
- `status: incomplete`かつ`incomplete_details.reason: max_output_tokens`では、`provider_output_limit`、出力・推論トークン数、messageとfunction callの有無をシステムログへ記録する。本文・推論文は記録しない。入力使用量は`usage.input_tokens`から取り、既存のレート管理と使用量報告へ渡す。
- Vision・奥書・デモはChat Completionsのまま、同じモデル判定を`max_completion_tokens`と`reasoning_effort`へ反映する。他のOpenAI互換providerのChat形式と、ChatGPTプランのSSEは変更しない。
- 確認：InkuHostの`OpenAIResponsesTests`で、両APIの要求、modelごとの指定、公式ホスト以外の対照、HTTPを注入した実transportの応答採用・拒否、SQLiteの入力トークン記録と報告使用量を確認する。

## 2026-10-13 NVIDIA NIMのGemma 4の思考を切る

NVIDIA NIMへの描画・Vision（推敲の助言・奥書）・デモの指示文は、共有coreの[`provider_wire.rs`](../core/crates/inku-pipeline/src/provider_wire.rs)と同じくGemma 4の思考を切る（[NIM API仕様](https://docs.api.nvidia.com/nim/reference/google-gemma-4-31b-it-infer)）。

- OpenAI互換の接続IDが`nvidia`で、モデル名の最後の`/`より後ろが`^gemma[-_]?4([-_]|$)`に一致するときだけ、大文字小文字を問わず`chat_template_kwargs: {"enable_thinking": false}`を送る。3経路で同じ判定を使う。
- 他のNIMモデルや他providerにはこの指定を付けない。`max_tokens`と`temperature`は既存の値を保持する。公式OpenAIのURLでは既存の公式API指定を使う。
- coreが`chat_template_kwargs`を本文へ直接入れ、Swiftはそのバイト列を送る。SDK用の`extra_body`へは包まない。
- 確認：InkuHostの`NIMGemmaThinkingTests`で、3経路の送信JSON、出力枠・温度、他モデル・他providerの対照、大文字小文字とモデル名の境界を確認する。

## 2026-10-13 Ollamaの推論指定と出力枠をServerに揃える

Ollamaローカル・Cloudへの描画・Vision（推敲の助言・奥書）・デモの指示文は、共有coreの[`provider_wire.rs`](../core/crates/inku-pipeline/src/provider_wire.rs)と同じ推論指定を使う。

- OpenAI互換の接続IDが`ollama`または`ollama-cloud`のとき、モデル名が`^gpt-oss(:|-|$)`に一致すれば`reasoning_effort: low`を送り、`max_tokens`に8,192を足す（描画2,048→10,240、助言320→8,512、デモ180→8,372）。ほかのモデルは`none`を送り、出力枠を増やさない。判定は3経路で共通とする。
- このOllama向けの指定は、他providerへ付けない。公式OpenAIのURLでは、Serverと同じく公式API用の既存指定を使う。根拠となるproviderの仕様は[OpenAI互換API](https://docs.ollama.com/api/openai-compatibility)と[thinking](https://docs.ollama.com/capabilities/thinking)を参照する。
- OpenAI互換の描画応答の先頭候補が`finish_reason: length`なら、本文やtool callが揃っていても答えとして使わず、`malformed_payload`で拒否する。システムログ（subsystem `app.inku`、category `provider`）に`provider_output_limit`、終了理由、提供元が返した出力・推論トークン数（不明なら`unknown`）を残す。本文・推論文はログに含めない。2026-11-27から、上限で切れた答えはcoreの読み（`read`）を失敗に添えてcoreへ返す。coreが`output_limit_reached`と名付け、その段の残りを思考を浅くして送る。hostはactionの`thinking`を読まずに`pipeline_request`へ渡す。保存する送りごとの記録（`ProviderAttemptMetric`）は、あれば`outputLimitCut`と`thinking`を持ち、作品の生成情報はWebと同じ「出力の上限」の行を、答えが切れた段について出す。
- 確認：InkuHostの`OllamaReasoningEffortTests`で、3経路の送信JSON、Ollama以外の対照、モデル名の境界、推論だけ／本文あり／tool callありの打切り応答の拒否を確認する。

## 2026-10-13 Geminiの要求とデモのClaude要求をServerに揃える

Geminiへの描画pipeline・Vision・デモの指示文は、共有coreの[`provider_wire.rs`](../core/crates/inku-pipeline/src/provider_wire.rs)と同じモデル判定・出力枠を使う。2026-10-12の判定を更新する。

- 判定前に先頭の`models/`を外す。`^gemini-2\.5-flash-(lite|image)(-|$)`と`^antigravity-`は`thinkingConfig`を送らない。
- `minimal`を送るのは`gemma-`で始まるものと、次の13名の完全一致だけ：`gemini-3.6-flash`、`gemini-3.5-flash`、`gemini-3.5-flash-lite`、`gemini-flash-lite-latest`、`gemini-3-flash-preview`、`gemini-3.1-flash-lite`、`gemini-3.1-flash-lite-preview`、`gemini-3.1-flash-image`、`gemini-3.1-flash-image-preview`、`gemini-3.1-flash-lite-image`、`gemini-robotics-er-2-preview`、`nano-banana-pro-preview`、`gemini-nano-banana-2.1`。ほかは`low`を送る（新モデルとFlash／Proのlatest別名を含む）。
- 思考レベルを送るモデルは`maxOutputTokens`に8,192を足す。送らないモデルは答えの枠のまま。描画・Vision・デモはいずれもGeminiへ`temperature`を送らず、提供元の既定を使う（[GoogleのGemini 3案内](https://ai.google.dev/gemini-api/docs/gemini-3#temperature)）。
- 描画の応答の先頭候補が`finishReason: MAX_TOKENS`なら、関数呼び出しが揃っていても答えとして使わず、coreのcutを`malformed_payload`で拒否する。Vision・デモはcoreが`thought: true`の部分を本文から除く。
- デモのClaude要求は`temperature`を送らない。共有coreの[`provider_wire.rs`](../core/crates/inku-pipeline/src/provider_wire.rs)と同じ判定（`^claude-((opus|sonnet|haiku|fable|mythos)-5(-|$)|mythos-preview(-|$))`）に該当するモデルだけ、`max_tokens`へ8,192を足す。Claudeの描画・Visionの枠はこの変更の対象に含めない。
- 確認：InkuHostの`GeminiThinkingLevelTests`で3経路の送信JSON、設定の省略と出力枠、打切り応答の拒否、Claudeデモの温度省略と出力枠を確認。`AuxiliaryServerParityChecks.testAnswerTextFollowsServerReaders`でデモへの思考文の混入を拒ぐ。

## 2026-10-12 左下に版とBuildを常に出す

作者の指示「アプリの左下に、バージョン番号とビルド番号を常時表示する」による。
以下は当時の表示記録。現行の表示は上記「2026-10-27 macOSのBuild番号」に従う。

- 左端の操作列（[`AppRailView`](Sources/InkuUI/Views/AppRailView.swift)）の一番下、窓の左下に、アプリの版とBuild（`apple/VERSION`・`apple/BUILD_NUMBER`から入る`CFBundleShortVersionString`・`CFBundleVersion`）を出す。畳んだ列では`1.1.2`と`Build 4`の2行、広げた列では`1.1.2 · Build 4`の1行。
- 見た目はWebの操作列の一番下のBuildの表示（`.rail-build`）に合わせる：10pt、淡い文字、等幅の数字。ツールチップは`Build 4`。
- Webは開発者モードのときだけBuildを出すが、macOSはUIモードや補助表示に関わらず常に出す。
- 確認：AppCheck `--tooltips-leftovers-only`（Webのツールチップ173か所との照合。Buildの表示を除外から対応へ替えた）。

## 2026-10-12 照合表にlinearGradientを足す

作者の目視の間に、linearGradientを含む作品の表示が照合表の外として止まった。作者の指示（調べて計画を出す、実装する）による。

- 照合表（共有coreの[`inku-display`の`check.rs`](../core/crates/inku-display/src/check.rs)）に、要素`linearGradient`と属性`color-interpolation`を足した。`color-interpolation`は値が`sRGB`のときだけ照合表の中で、ほかの値は今までどおり外（符号`attribute`）。
- 描画はlinearGradientを、地の墨のにじみの帯と、computerの塗りで書く。どちらも止まりの`offset`・`stop-color`・`stop-opacity`だけを使い、塗る`path`の外接矩形に合わせる（既定の単位）。Skiaの`SkSVGLinearGradient`はこれをChromeと同じに描く。`color-interpolation`はSkiaのグラデーションでは読まれず、描画が書く値（`sRGB`）は既定と同じ。
- 描き比べ（2026-10-12）：linearGradientを含む作品38件をSkiaとChromeで描き、照合表に入る37件すべてが作者の物差しで一致した。墨のにじみは薄く、作品の中では物差しに見えないので、帯を濃く描いた合成の作品で、一致することと、帯を抜くと一致しないことを確かめた。拡大の窓（Graphite）もCPUと一致した。
- 照合表は共有なので、Androidでもこれらの作品はresvgではなくSkiaで描かれる。
- 残る範囲：古い作品（描画エンジン41まで）の`feFuncA`の`tableValues`は照合表の外のままで、macOSでは表示が止まる。
- 確認：共有coreの`inku-display`のSkiaの試験（C1・C2・C4と、2種のlinearGradientがChromeと一致し、抜くと一致しない試験）、照合表の外の判定の試験、`inku-display-gpu`の試験（G2に2件を足した）。

## 2026-10-11 拡大の窓をApple SiliconではGraphiteで別のプロセスに描かせる

作者の指示「Graphiteを導入して」と、作者の決定（2026-10-11）による。拡大の速さをWebのChromeに近づけるため。

- 範囲：Apple Siliconの作品域で、拡大した窓だけをSkiaのGraphite（GPU、Metal）で描く。100%の全体は今までどおりCPUのSkia（粗い全体の後にタイル）。Intel（x86_64）とRosettaでは、窓も今までどおりCPUのタイル並列。
- 線の縁：急な斜線の縁の覆いをCPUに近づけるため、Graphiteの窓はMSAA 8を指定する（I-726）。GPUが8に対応しない場合はSkiaが上限を使う。
- 別のプロセス：窓は、アプリの`Contents/MacOS/inku-display-gpu`（Rust。共有coreの[`inku-display-gpu`](../core/crates/inku-display-gpu/Cargo.toml)、arm64だけ）が描く。[`DisplayRenderer`](Sources/InkuUI/DisplayRenderer.swift)は最初の窓で起動し、標準入力でSVGのSHA-256・窓・SVG（そのプロセスに初めての作品だけ）を渡し、標準出力から窓の画素（premultiplied RGBA8）を受け取る（[`DisplayGPUProcess`](Sources/InkuUI/Platform/macOS/MacDisplayGPUProcess.swift)）。窓の置き方はCPUの窓と同じ関数（`DisplayScene::paint_region`）を通る。頼みは1度に1つで、待つ間に画面が先へ進んだ頼みは送らない。窓は途中の絵を出さず、完成した窓を1回渡す。
- 落ちたとき：GPUのドライバが描画用のプロセスを終わらせても、アプリは終わらない。その頼みは`gpu_process_exited`（60秒答えなければ止めて`gpu_process_timeout`）の失敗になり、表示の失敗ログ（`display-failures`）に終わり方と描画用のプロセスの標準エラーの末尾を書く。窓は描かず、引き伸ばした全体を残す（2026-10-06の裁定と同じく、CPUで描き直さない）。その作品はその起動の間は頼み直さず、別の作品の窓で描画用のプロセスを起動し直す。頼みの無い間に描画用のプロセスが終わっていたとき（システムが止めたときなど）は、どの作品も頼み直さない印を付けず、次の頼みで起動し直す（2026-10-18）。描画用のプロセスが描けなかったとき（`gpu_*`の符号）も、止めてログに書く。
- 見え方：Graphiteの窓は、feTurbulenceで作る質感の粒の位置が、CPUとChromeとわずかに違う（2026-10-11の調査で、作者の124件のうち43件がChromeとの一致の基準の外。縮小した全体ではほとんど同じ）。100%の全体はCPUのままなので、Chromeとの一致の確認（C1）は全体について今までどおり。
- 重さ（Apple M5 Pro、4倍の窓1800×1400）：作者の最大の作品で0.03秒（CPUのタイル並列は0.52秒）。描画用のプロセスの起動を含む最初の窓は0.45〜0.73秒。
- 部品：Graphite・Metal・SVG・WebPを一緒に含むSkiaの事前ビルドは公開されていない。`scripts/skia-graphite-binaries.sh`がskia-bindings 0.153.3のsourceから組み（macOS 26.5のSDKとninja v1.13.2が要る。Xcode 27のSDKではbindgenの出力がコンパイルできない）、ほかの事前ビルドと同じ置き場に置く。SHA-256は`core/crates/inku-display-gpu/skia-binaries.sha256`に書き、`build-core.sh`がbuildのたびに照合する。`build-core.sh`は置き場の部品だけを使い（`no-compile`）、Skiaを組まない。アプリはarm64の描画用のプロセスの分（strip前で約17MB）大きくなる。通知は自前のcrateが1件増えて136件。
- 確認：共有coreの`inku-display`のSkiaの試験（C1・C2・C4。CPUの描画を共有の関数に替えた後）、`inku-display-gpu`の試験（ノイズのない作品でGPUとCPUの窓が一致すること、受け渡しの形式）、AppCheck `--display-only <SVG>`（Apple Siliconでは加えて、窓が描画用のプロセスで1枚で描けること、画素の受け渡し、描画用のプロセスが落ちたときの扱い）。

## 2026-10-06 Skiaで描けない作品はresvgへ戻さず止め、原因を記録する

作者の裁定（2026-10-06）：「skiaが失敗した場合、フォールバックせずに、エラーの原因をログに書いて停止。それを元に、改修作業を行う。」

- 作品域（`DisplayRenderer`）は、Skiaで描けなかった全体・窓をresvgで描き直さない。照合表の外の作品、解析できない・Skiaで読めない作品、入力の上限、画素の領域を確保できない、coreの内部の不整合、CGImageを作れない、のどれでも同じ。全体は「作品を表示できません」と符号を出して止まる。窓は描かず、表示済みの全体を残す。
- 原因は、DBと同じフォルダの`display-failures/failures.jsonl`に1行ずつ書く（時刻、全体か窓か、符号、文、要求の大きさ、SVGのSHA-256と大きさ、表示APIの版、アプリの版とBuild、実行ファイルのSHA-256）。実行ファイルのSHA-256は、組み直しても表示APIの版とBuildが変わらないため、どのbinaryで起きたかをbuildの記録と照らすのに使う（2026-10-18）。失敗したSVGの写しを同じフォルダに`<SHA-256>.svg`として1つ置く。同じ起動の中で同じSVG・同じ段・同じ符号の失敗は1回だけ書く。設定に関係なく書く。システムのログ（subsystem `app.inku`、category `display`）にも出す。
- 診断の数は`fallbacks`から`failures`に改めた。`drawsWithSkia`を切ったときのresvgの経路（1箇所の切り替え）は残す。
- サムネイル、歳時記のプレビュー、書き出しはresvgのまま（変更なし）。
- 確認：AppCheck `--display-only`で、照合表の外の作品が止まり、ログに1行とSVGの写しが残ることを見る。

## 2026-10-06 窓の計算とタイルの合成をAndroidと共有する

作品域のSkia表示のうち、窓の密度・丸めとタイルの合成を共有coreへ移し、Androidと同じ実装を使う（AndroidへのSkia表示の導入のうち、Appleの受け持ち）。表示の結果と操作は変えない。

- `CanvasInteraction.detailPlan`は、拡大後の作品の矩形と見えている矩形をcoreの`display_detail_region`へ渡す。拡大率の判定と矩形の交差はSwiftに残る。式は前と同じ。
- `DisplayRenderer`は、タイルを複数のthreadからcoreの合成（`DisplayScene.composite`）へ渡す。タイルはcoreの中で描かれ、つないだ領域へ写される。タイルの画素はSwiftへ渡らない。完成した画像は、coreの領域をそのまま`CGImage`にする（写さない）。`CGDataProvider`がcoreの画像objectを保持し、最後の画像を手放すと領域も解放される。途中の絵はcoreで1回写したもの。取消はこれまでどおりタイルの境目で行う。
- coreは準備の失敗を`Unsupported`（照合表外・解析不可・Skiaで読めない）と`Refused`（入力の上限など）に分ける。Swiftの符号は前者が`code`のまま、後者が`refused_<code>`。失敗したときの扱いは次の節。
- Skiaとその中の部品の通知は、Androidと共有する一覧（`core/crates/inku-display/licenses/`、`scripts/skia_notices.py`）から読む。通知の内容は変わらない。
- 重さは変えていない（段5と同じ条件で、作者の最大の作品の全体2000pxが0.67秒→0.66秒、4倍の窓が0.52秒→0.51秒）。確認：AppCheck `--canvas-detail-only`、`--display-only`（debug・release。完成画像の領域の寿命も見る）、`build-macos-notices.py --check`。

## 2026-10-06 サムネイルを保存時にPNGへ焼いて持つ

サムネイル（`ArtworkThumbnail`の14箇所）は、Serverと同じく、作品ごとに一度PNGへ焼いて持つ（台帳I-718）。表示のたびに保存SVGを描き直すことはしない。

- 置き場所は、DBと同じフォルダの`thumbs.sqlite`（[`ThumbnailStore`](Packages/InkuPersistence/Sources/InkuPersistence/ThumbnailStore.swift)）。表の形はServerの`thumbs`と同じで、作品ID・scale・PNG・焼いた元のrender hash・焼いた時刻を持つ。正本のDBではなく派生物なので、バックアップには含めない。開けないファイルは空の保存先に置き換える。
- 大きさは幅512px（Serverのscale 2）。高さは作品の縦横比に従う。描き手はresvgで、Serverのサムネイルと同じ絵になる。
- 焼く時は3つ。保存の直後に裏で焼く。起動の後（と復元の後）に、裏で、無い作品と元のrender hashが変わった作品を4並列で焼き、消えた作品の分を捨てる。どちらより先に表示された作品は、その場で描いて保存する。
- 完全に削除した作品のサムネイルは、削除の後に捨てる。
- 読んだ画像はメモリにも控える（96MBまで）。描き手は[`ArtworkThumbnails`](Sources/InkuUI/ArtworkThumbnails.swift)。歳時記のプレビューは、今までどおり`ArtworkRenderer`で表示のたびに描く。
- 測定（Apple M5 Pro、作者の作品の写しで、ライブラリ1ページ分の24件が出揃うまで）：改修前は起動直後が1.10秒、2回目がメモリから0.003秒。改修後は、保存済みなら起動直後が0.037秒。更新の後に初めて起動し、まだ焼いていない作品を表示した場合は、その場で512pxを描くので1.7秒かかる。124件を裏で焼くのに17〜19秒かかり、保存先は21MB（1件あたり約170KB）。
- 確認：AppCheck `--thumbnails-only <SVG>`。

## 2026-10-06 作品域をSkiaで描く

作品を大きく見せる面（`ArtworkCanvas`の7箇所：制作の作品域、補助・一括・再現比較・ライブラリ・自動化の画面、プレゼンテーション）は、共有coreの表示部品[`inku-display`](../core/crates/inku-display/Cargo.toml)（Skia）で描く。WebのChromeと同じ見え方にするためで、保存SVGは変えない。表示の直前にメモリ上でだけ、3つの互換変換を掛ける。patternとuseの`href`を`xlink:href`へ、楕円を同じ形のpathへ、feTurbulenceの整数の`seed`をBlinkの読みの整数へ変える。

- 描き手は[`DisplayRenderer`](Sources/InkuUI/DisplayRenderer.swift)。専用のqueueで描き、要求が別の要求の後ろに並ぶことはない。全体は、粗い256pxを先に出し、続けて512pxのタイルを並列に描いてつなぐ。取り消された要求は、次のタイルの境目で止まる。
- 全体は100%の大きさで描く。拡大中は、見えている窓を画面の画素密度で描き直す。窓のタイルは中心から並列に描き、描けた分を0.15秒ごとに出す。描き終えた窓は作品に対する割合で位置を持ち、次の窓ができるまで同じ場所に残る。窓と全体の上限は、coreの値（`DisplayLayout`）に従う。
- 「作品を表示中」の印は、今の作品の全体か窓を実際に描いている間だけ出す。要求ごとに世代番号を付け、古い結果は捨てる。
- 照合表に無い要素・属性・style内の性質を含む作品と、Skiaで読めない作品は、resvg（共通raster）で描き、理由の符号を数える。数は画面には出さない。その作品は、拡大しても全体を引き伸ばす。（2026-10-06の後の節で、resvgへ戻さず止める扱いに変えた。）
- サムネイル、歳時記のプレビュー、PNGの書き出し、vision用の画像は、resvgのまま。
- SVGのconsumer上限は64 MiB（`inku-svg-raster`の`MAX_SVG_BYTES`。Skiaの表示とSwiftの書き出しの検査も同じ値）。最大32 MiBの生成本体に、説明・書き出しwrapper用の最大32 MiBを加えた枠で、pixel・寸法等の独立上限は保持する。
- Skiaの事前ビルドは、SHA-256で固定した写しを`~/Library/Application Support/inku/build-cache/skia-binaries/`に置き、`build-core.sh`がbuildのたびに照合する。Skiaとその中の8部品を、通知の「ネイティブライブラリ」に載せる。アプリはstrip後で、各アーキテクチャ約14MB大きくなる。
- 版は1.1.0（Build 2）。対応するServerはv2.15.86（Build 1162）のまま。
- 確認：AppCheck `--display-only <SVG>`（描き手、タイルのつなぎ、resvgへの戻し、作品の切り替えと印、窓）と`--canvas-detail-only`（窓の計画）。共有coreの`inku-display`の試験（Chromeとの一致、互換変換、タイルの継ぎ目、現行coreの出力と照合表の突き合わせ）。

## 2026-10-05 「inkuについて」の導線と生成情報のJSON表示

macOSの左の操作列からinkuのロゴを外し、「inkuについて」はメニューバーのアプリメニューからだけ開く。iOSは設定内の導線を保つ。生成情報の「Score (JSON)」タブは、Webの`highlightJsonLine`と同じ規則でkey・文字列・数値・真偽値・nullを色分けし、Webと同じ色（ライト／ダーク別）、太字・斜体、行番号の欄と背景を使う。表示する内容は従来どおり保存作品のScoreで、Webの生成情報が併せて出す実行の記録は含めない。

## 2026-10-05 初回配布に向けたWebとの整合とServer hostの照合

macOS版を初めて配布するにあたり、画面・操作・保存した選択をWeb（Build 1162）へ揃え、共有Rust core以外のhost処理をServer（Build 1162）と照合した。Webより詳しく役に立つ要素（モデルの実測記録、段階別の時間とusage、描画ログ、推敲方針の文字数）は残す。

### 画面の構成と密度

- Mac・iPad の左の欄は入力タブを固定し、入力と次の条件の送り、主の操作、表示中作品の写生・構図・指示書の送りを並べる。バッチでは下の送りを出さない。指示書の見出しと操作は下の送りの上下に残る。実行中は Web と同じく、モデル・済んだ工程・現在の工程・経過・停止とバッチ集計を固定の行に開いたまま出す。キャンバスは条件見出しの行で変更し、筆致制限はオンの時だけ流れの行に表示する。

- 左端は190ptの項目一覧をやめ、WebのAppRailと同じ44pt（展開164pt）のアイコン列にした。展開、UIモード、ツールチップ、設定、テーマ、言語を置く。ライブラリは窓全体を覆う重ね表示、系譜は作品域の「作品／系譜」タブで開く。設定とデモはWebと同じ大きさの設定モーダルに入れる。メニューバーの移動（⌘1〜⌘4）と描画ログ（⇧⌘L）は残す。
- 窓のツールバー、上部の記述／バッチ帯、下部の状態表示を撤去した。実行状況と状態文は左パネル内に置く。記述／バッチは入力パネル内の下線タブで、実行中は点と進捗を出す。入力パネルは幅440（窓幅1180以下ではmin(400, 42%)）で、開閉できる。
- 描画中の表示はWebの`RunStatus.svelte`と同じ形（マスコット・見出し・情報・停止）で、単一描画とDDLの再演、デモ、バッチ、作品の編集、DDLの編集、推敲、色カタログとモデルの比較に出す（作者の指示、2026-10-12。自律推敲は2026-11-13に廃止）。マスコットは設定で選んだ1体で、Webの`IncuMascot.svelte`・`YuragiMascot.svelte`のCSSの動き（時刻、keyframe、遅れ、変形の原点、easing）をそのまま写して描く。Incuは5×5の画素の立方体で15秒に1回転し、画素ごとに4秒で縮んで広がる。Yuragiは蟹で横に歩き、左の鋏を11秒ごと、右の鋏を8秒ごとに上げ、12秒ごとに泡を吹く。配色はinkuの標準色（`render_color_map`）で明暗のテーマで変わらず、「描画の動きを見せる」がオフのときは止まる。推敲と比較では候補ごとの列に選んでいない方の1体を出し、待ちは点、終わり（失敗も含む）は印にする。モデルの比較では列にモデル名を出す。停止ボタンはWebの`StopButton.svelte`と同じく、赤い枠と淡い赤の背景に輪の付いた点を添え、2.2秒ごとに背景と外の輪（最大5px）が脈打つ。色は明暗のテーマで変わり、「描画の動きを見せる」がオフのときは止まる（作者の指示、2026-10-13）。助言・奥書の読み取りとDDLの取り込み、バッチの準備は描画でないので標準の印のまま。
- 配置の候補づくり、色カタログとモデルの比較は、Webの`runRefinementFanout`と同じく候補を同時に走らせる（作者の報告、2026-10-12）。同時に走らせる数はServerの`render_fanout_limit`の既定と同じ4で、頼んだ順に始める。候補は終わった順でなく頼んだ順に並べ、失敗した候補はほかの候補を止めない。止めると残りを止め、遅れて来た答えは採らない。描画の土台は実行ごとに分かれ、サービスの回数の上限はDBで判定するので、同時の要求でも守る。ChatGPTプランは同じ登録への要求を順番に送る（Serverと同じ）。進捗の表示は最後に動いた候補のもので、候補ごとの状態は列が示す。
- 作品まわりの操作（拡大縮小、キャプション・印・書き出し、前後移動）は作品の上に重ねる。作品域の外側余白と枠をなくし、Webと同じ式（基準400、倍率min((幅−120)/基準幅, (高さ−96)/基準高さ)、0.25〜10）で合わせる。ズームのボタン・ホイール・ピンチは表示エリア中心の作品の位置を保つ。パンした後や倍率1を通過する場合も中央へ戻さず、明示した「用紙に合わせる」で位置と倍率を戻す。
- 文字はWebの`--ui-font-size-N`と同じ値に文字サイズ設定の倍率を掛ける。文字サイズ設定がすべての文字に効く。画面ごとの大見出しは置かない。
- 履歴帯はサムネ82×58、件数floor((窓幅−40)/89)。ライブラリはminmax(142,1fr)の格子で、1ページの件数を実寸から計算してページ送りし、スクロールに頼らない。件数の上限は、表示枠が変わった時と格子が現れた時（リスト・まとめ表示から戻る、ライブラリを開く）に100から計り直し、同じ表示枠の間は縮むだけ（Webの`pageSizeCeiling`、Swiftの`LibraryGridPageFit`）。カードの高さは測った時の列の幅と組で持ち、列の幅が違う高さは使わない（I-768：プレビューの脇の9列で測った高さを閉じた後の12列で使い、72件が60件に縮んで戻らなかった）。カードはcoreの`display_name`、履歴帯はcoreの`strip_label`を表示する。
- ダイアログはWebと同じ大きさの式（例: DDL編集min(1360, 窓−40)×min(940, 窓高−40)）で開く。推敲は作品域の中、生成情報は作品上の引き出し、歳時記は右端の引き出しとして出す。

### 選択の保存

- 描くときのデフォルトは `interface.json` に保存し、記述・画像・記述バッチ・画像フォルダの現在の選択はそれぞれ一時的に持つ。新規作成でそのタブのデフォルトに戻り、作品を開くと記録された条件をタブへ写す。core の action が旧設定の移行と記録の解釈を行う。履歴 DB 版 8 は新しい記述作品に描き方・写生・構図・カタログの選び方を記録し、旧行は変更しない。
- 表示設定とデモ設定は項目ごとに読み、欠けた項目や型の合わない項目だけを既定に戻す。読めないファイルは上書きせず、日時付きの名前で残す。版を上げても他の選択は失われない。
- デモで選んだモデルが一時的に使えないときは、表示だけを設定の描画モデル（`stage1Model`）にし、保存した選択は書き換えない。
- 新しく作る表示設定の既定は、Webと同じくテーマdark、写生欄を開く。既存の保存値は変えない。

### 入力補助とツールチップ

- 記述欄は番号・コメントの範囲をグレーで示し、コメント記法のヒントを出す。記述メーターは応答前と失敗時にWebと同じ推定を出し、4000字の上限をUTF-16で数える。番号・コメントを除いた本文が無い記述は生成できない。
- DDL編集済みの作品では記述を固定し、「この記述から新しい作品を作る」で元作品の子として新しい作品を作る（Serverの`fork_linked_history`と同じ）。
- 表示中作品の写生文をその場で直せる。直した文はそのまま解釈へ渡る。
- DDL editorは行数・文字数、行番号、ハイライト、言語ラベル、未登録プラグイン名、簡易ガイドを出し、語をキャレット位置へ挿入する。
- 題の行（DDL 27、前後の空白を除いた行の全体が`「名」`・`"名"`・`“名”`）は描かないので、DDLの表示では見出しの色と下線で出し、中の語に色を付けず、語を補完しない。名の無い`「」`を含めて作品一覧の題に使わず、履歴帯の題と未読語の判定は題の行を除いたDDLで読む（決まりはcoreの`chunk_title.rs`、写しは`DdlTitles`）。
- バッチは番号・コメントだけの行を送らず、件数もWebと同じく本文のある行だけを数える。行番号は保つ。
- ツールチップはWebと同じく、hoverから0.12秒で出て、キーボードのフォーカスでも出る。押せない部品では理由を出す。macOS標準のtool tipと同じく、操作中の窓（キーウインドウ）の上でだけ出し、背面の窓の上を通っても出さない。Webの173箇所のうち、単一利用者のアプリに無い9箇所を除いて対応する。メニュー項目の中だけはmacOS標準のtool tipを使う。macOS 27.2.1ではSwiftUIが文字の欄を編集した後、その起動の間ずっとhoverの知らせを送らなくなるため、文字の編集の始まりと終わりのたび、および文字の最後の変化から0.4秒後に、次のrun loopでアプリを一度非アクティブにして戻す（`MacHoverRevival`。AppKitのtracking areaは生きている。メニューの追跡中・シートがある間・入力メソッドの変換中は行わず、立て直しの最中に来た要求は終わった後に1回だけ行う）。戻した後にAppKitのキーウインドウの記録と窓自身のキーの状態が食い違うことがあるため、画面の外の見えないパネルへ一度キーを移して元の窓へ戻し、両者を揃える。吹き出しはこの間をキーウインドウの外れとは扱わない。

### Server hostとの照合

- 非正方形の用紙は、Serverと同じく既定の高さ1000を保ち、幅を偶数丸めで出す（16:9は1778×1000）。新規の生成と再演奏の両方に適用する。
- 指示書の言語はWebと同じく常に自動で、記述またはDDLの文字（日本語→英字→UI言語）で決める。言語の選択肢は置かない。
- Personal ChatGPTの応答解析、HTTP sessionの寿命（要求ごと）、失敗の分類（応答過大、期限0）、rateの待ち方とGeminiのtoken計数の順序、Ollama Cloudの同時2本、model一覧の取得（ページ送り、新しいmodelは無効で登録、消えたmodelはEOLとして残す）、model参照の解決、Gemini schemaの`propertyOrdering`、自動配色の`catalog_mode`、デモの再試行と「筆致制限を外す」切、推敲助言と奥書の文脈JSON、失敗文言、PNGの撮影日時、DDL書出しの`exported_from`、描画警告の保存をServer／Webに合わせた。
- 型の欄の並び：coreの型のJSONは欄を名前の順に書くので、hostは`propertyOrdering`を持つオブジェクトの`properties`をその順に書き直して送る（名の無い欄は後ろに名前の順、ほかの鍵と値は変えない）。Geminiだけでなく、OpenAI API（Responses）、OpenAI互換のtools、Ollama・mlxのresponse_format、Anthropicのinput_schema、Personal ChatGPTも同じに送る（作者の選択、2026-10-13）。今の`propertyOrdering`は構図の読みの型だけにあり、ほかの要求のバイトは変わらない。
- Geminiのrate設定で欄が欠けた場合は、旧版が0（無制限）を欄の省略で保存していたため、無制限として読む扱いを残す。独自のproviderでkindがanthropic／geminiのものは、kindに合わせて送る。

### 版・署名・配布

- 版とBuild番号は`apple/VERSION`・`apple/BUILD_NUMBER`を下限とするローカル採番からbuild時にInfo.plistへ入れる。完成appのBuild番号を作品の来歴の`build`とDDL書出しの`build_number`にも使う。
- 配布物は`apple/scripts/package-macos-release.sh`で作る。Universal Release build、第三者通知の照合、Developer ID署名（Hardened Runtime、timestamp、entitlementsは空）、`.dmg`の作成と署名、Appleの公証とstaple、Gatekeeperの確認、SHA-256の記録までを行う。署名identityと公証のprofileは引数か環境変数で渡し、sourceに書かない。
- 配布アプリはbundle ID `app.inku.macos`と既定のデータ場所を使う。`--database`起動引数とbundleの`InkuDatabasePath`は開発用に残すが、配布物には`InkuDatabasePath`を入れない。
- 第三者通知はRust crate（registry・git・path・vendored由来）、GRDB、辞書（SudachiDictのUniDic部分を含む）、フォントを網羅し、「inkuについて」の「ライセンス」から全文を読める。

### 確認範囲

画面の骨組み・ライブラリ・選択の保存・入力補助・ツールチップ・host照合は、それぞれ防ぐ失敗に対応した限定確認（ServerのPython・WebのTypeScriptを実際に動かした期待値との一致を含む）と型検査で確かめた。実providerへの送信、Intel／macOS14実機、iOSは今回の確認に含まない。hover・フォーカスでのツールチップの見え方は作者の画面確認に残す。

## 2026-10-05 「inkuについて」をmacOSアプリメニューへ移動

macOSではアプリメニューの「inkuについて」から専用ウインドウを開く。設定一覧から同項目を削除し、既存の版情報・概念説明・用語表・作者情報・repositoryリンクを引き継ぐ。繰り返し選択すると同じウインドウを前面へ出し、閉じた後も再度開ける。制作と同じアプリモデル、表示言語・テーマ・文字倍率を使い、設定画面の読込やmodel一覧取得を開始しない。iOSでは設定内の導線を維持する。

## 2026-10-05 macOS Universalビルドと固定アプリ更新

作者のbuild指示により、接続断診断・背景バッチ中の閲覧／設定／表示作品のスターと、先行の共通Rust改修を含むReleaseアプリを生成した。同梱Server参照snapshotを保持し、追加のmain変更を取り込んでいない。Rust archiveとSwift bindingを再生成し、署名なしUniversalのarm64／x86_64、両CPUの最低macOS14を確認した。固定アプリの更新では既存bundle ID、DB指定、外側directory、incuアイコンとDock登録を保持し、通常起動1件と同じDB接続を確認した。

今回の確認はcompile・artifact・導入・通常起動まで。新しい描画やバッチ再送、実provider通信は開始していない。接続断の解消、バッチ中の同時操作と画面の受入は別に確認が必要で、先行の未受入項目とiOSの残件を保持する。

## 2026-10-05 バッチの接続断対策と失敗診断

描画pipelineのHTTP clientはServerと同じくcoreの試行ごとに作成する。Geminiのtoken計数と生成要求はその試行内の同じephemeral sessionを使い、成功・失敗・取消しによるtaskの終了を待って破棄する。別の行や再試行へsessionを共有しない。要求の形式・model・token数・期限・保存したレート予算とcoreの再試行上限は保持し、transportで独自に再送しない。

終端失敗は同じexecutionのfailed eventと該当actionの最終metricから、処理段階・安全な原因・試行番号・診断codeを行エラーへ保存する。閲覧中の別エラーとは分け、背景描画が作品・prompt・保存metricsを差し替えない。最後のmetricが成功してcore検証で失敗した場合は、以前の再試行の接続断を原因に使わない。

新しい通信診断には、準備・受付待ち・token計数・生成要求の操作をoptionalで記録する。古い記録は操作不明として読み、pipeline段階から失敗HTTP操作を補完しない。全試行の期限切れも最後のHTTP操作へ誤帰属しない。HTTP応答を観測していない `sent=false` は未送信の証明とせず、描画ログと生成情報へ「送信状態不明／応答未確認」を表示する。診断に要求URL・header・provider本文・APIキーを追加しない。

接続断の記録だけでは切断元やsession再利用が根本原因かを確定できない。本変更はclient寿命の実装差と診断不足へ対処した。初回source保存ではbuild直前で停止し、その後の作者指示で上記Universal build・固定アプリ更新・通常起動まで完了した。試験実行と実providerでの解消確認は未実施。

## 2026-10-05 バッチ中の閲覧と次回設定を許可

バッチの行を描画している間も、制作の記述／バッチtab、作品／系譜表示、画面移動、履歴帯の選択・ページ・端への移動、保存作品の詳細・prompt・Score JSON、設定tabを操作できる。実行中の処理と表示中作品の識別子を分け、バッチの進捗・完了は閲覧中作品の画像、DDL、prompt、保存時の計測値を上書きしない。完成作品は履歴へ追加する。明示した新規バッチ／再開では最新結果への追従を開始し、履歴や過去の成功作品を選ぶとその表示を固定する。次の行の成功や画面へ戻る操作だけでは追従を再開しない。

キャンバスに表示中の保存作品には、バッチ中もスターを付ける／外す操作を許可する。押した時の作品IDとスター状態を固定して保存し、後から別の行が成功しても保存対象を移さない。保存中の重複操作を抑止し、保存後の表示更新は同じ作品を表示している場合だけ行う。スターは保存作品の属性だけを更新し、開始済み描画の条件を変更しない。

新規描画、再描画、編集の確定、取込、スター以外の作品の変更、バッチの入力・条件・再開判定は、行の間もバッチ全体の実行lockを維持する。設定の表示・通常のprovider／model／URL／rate／描画制限の保存は次回用として許可し、開始済みrequestのmodel、接続、budgetと再試行条件を変更しない。APIキーの保存・削除、個人ChatGPT接続、plugin変更、DB復元・backup、結果file logの切替は実行中に制限する。開始前から開いていたsheetでも、キー変更の開始時に現在の実行状態を再確認する。

初回保存はsourceと文書まででbuild直前に停止し、その後の作者指示で上記Universal build・固定アプリ更新・通常起動まで完了した。試験実行とnativeでの同時操作受入は未確認。現在は単独描画などの実行中にも作品を選べ、描画は停止せず保存まで進む。選んだ作品は表示し続け、進捗と失敗は引き続き知らせる。デモ中は作品の選択を止め、描画中の書く操作の制限は維持する。

## 2026-10-05 共通Rustの並列処理と試験用最適化への追随

Serverの追加変更に合わせ、描画capability matrixの再導出をshape単位の並列処理へ移植した。predicate・termの列挙順と結果の順序、asset identityを保持する。通常の描画が参照する同梱matrix、共有protocolと描画の意味は変更しない。

既存のDDL・pipeline corpusとraster比較の試験sourceへ、入力順で結果を回収する並列実行を取り込んだ。Swift側の限定fixtureとraster case指定を保持し、試験ケース・入力・期待値を増やさない。Cargoのtest profileでは `resvg`、`usvg`、`tiny-skia`、`tiny-skia-path` のみ `opt-level = 3` とする。release profileと依存関係は変更しない。

初回追随はsourceと文書の更新まででbuild直前に停止し、その後の作者指示で上記Rust artifact再生成・Universal build・固定アプリ更新・通常起動まで完了した。試験実行・実行速度・新binaryの描画結果は未確認であり、先行アプリの確認結果とは分けて扱う。

## 2026-10-04 現行Serverの共通core・保存作品・全体操作への追随

本更新は現行Serverの意味処理を共通Rustへ取り込み、SwiftのUniFFI、音数判定、native rasterの境界を保持する。更新時点のScoreは0.19、描画エンジンは73。Stage 1が応答を確定した時に保持fallbackを清掃してから構図読みに進み、構図prompt v2、明示した隅、Cellsの反復配置、日本語修飾語と縦長の角度制約へ追随する。既に保存された不正なsnapshotを自動修復したり、pending要求を自動再送するmigrationは設けない。

### 新しい操作のモデル・origin・seed

新規記述と再解釈は、今回選ぶ描画モデルを`stage1Model`・`stage2Model`の両方へ使う。新規の独立DDLは`stage2Model`を優先する。直接の指示書で、以前の実行からの引き継ぎも含め、置き手や補完などのLLMの送信がなく、親もないか親の両モデルが記録なしの場合は、保存する両モデルを記録なしにする。判定は保存する時点で行い、取り消した送信は数えない。送信せず親の行を写す再描画では両モデルを親から継ぐ。それ以外の保存DDLの編集と配置変更は親の`stage1_model`の来歴を保ち、今回選ぶ`stage2Model`だけを使う。DDL／配置のモデルchooserで確定した値は設定の`stage2Model`へ保存し、`stage1Model`を変更しない。通常制作の次モデル、保存既定、開始済みbatch／demoの凍結requestは別に保持する。

共通coreのauthoring originは正式な `stage1_generated`／`user_authored_ddl` を使い、portable欄 `ddl_source_origin` の移行情報とは混同しない。render seedはcanonicalなUInt64十進文字列、composition seedは独立したnullable文字列として境界を渡す。保存時の未設定をrender seedで埋めず、新操作のcompilerとrenderのcomposition seedが違う場合は拒否する。旧保存requestや作品本文はこの入口正規化で書き直さない。

新規requestの描画制限は、設定未記録でも9項目の既定値へ正規化し、実効hard budgetのcanonical JSONから `host-settings:SHA256` のpolicy identityを常に作る。既定値を明示した設定と未記録の設定で同じ制限なのにauthority／Score／描画hashが異なる分岐を除く。custom値も新規requestへ適用する。保存作品の凍結configはこの正規化の対象にせず、旧policyと再演条件を保持する。限定checkで既定値の一致・custom値の反映・保存条件の保持を確認した。

新しい描画用color mapは基本色のfallbackに加え、catalogの各named palette色を `palette:<name>` の別名として含める。名前をそのまま保持し、同名が重なるときは後の色を優先する。`Deep Red`等もseedによる色候補へ入るため、基本9色だけが一致しても同じ配色条件とはしない。選択catalog、自動配色候補、render用catalog mapと明示したreplay用の新mapに共通処理を使い、既存作品に保存された9色mapや履歴・書出し条件は書き換えない。限定checkで旧mapの保持を確認し、赤い正方形・seed43のCLI比較でServer1162とScore・SVG・19色map・描画条件の13項目が一致した。provider品質や全UIの受入をこの結果へ含めない。

「思考を表示」はmodel dialogのdraftと表示設定へ保存する。閉じる／取消しでは元へ戻し、確定したrequestへoptional値を保持する。現行Serverと同じくprovider reasoningへの接続はなく、この選択が推論結果や実token数を変えるとは表示しない。

### 保存作品を開くときの固定情報

新作品の送信prompt、compile delivery、render metadata、diagnostics、eventsを保存effectのACKへimmutableなpresentationとして入れる。作品の再選択はその作品のACKを読み、同じexecutionに後から保存したchildの情報や現在の設定で置き換えない。空配列は当該段を送っていない新記録、欠落は旧記録の未記録として区別する。構図・写生・自動配色のprivate requestを、指示書を書く送信／穴補完のauthor向けpromptへ混ぜない。保存前の取消しを確認し、commit後の取消し通知で保存済み作品とACKを消さない。

生成情報は開いた保存作品を固定し、「詳細」「プロンプト」「Score (JSON)」のtabで読む。詳細は写生、両段のmodel／言語、seed、色の対応、canvas、SVGのbyte／object／point数、hash、版、由来、batch ID／元行、保存comment、日時／時間と実usageを表示する。送信記録の欠落と空配列、読込中と取得失敗を区別し、promptの開閉・コピーとScoreの行番号・コピーを提供する。プロンプトのtabは、写生、指示書を書く送信、構図の読み、補完を処理の順に出し、写生と構図の読みは送った入力も出す（2026-10-13 作者の指示、SPEC §12.7.1）。保存作品は各段の最後の送信と記録した段の一覧を持ち、一覧にある段でmodelを呼ばなかったものは「呼んでいません」、一覧に無い段（それより前に保存した作品の写生と構図の読み）は記録なしと示す。色カタログの選択は出さない。読込みやtab変更で制作の選択、現在設定、provider送信を変えない。

工程ごとのトークン（2026-12-07、I-761、作者「サーバーに揃えて」）。送信ごとの記録（`ProviderAttemptMetric`）は、coreの答えの`thinking_sent`を持つ（`thinkingSent`。ChatGPTプランの送信も）。トークンはcoreの`usage`が送信の`format`（プランは`openai_responses`）で読み、入力はキャッシュから読んだ分と書いた分を、出力は思考を含め、`cachedInputTokens`も持つ。それより前に保存した記録はhostが読んだ数のまま。作品を保存するとき、終わった送信を順にcoreの`usage_add`へ通し（取り消した送信は答えが無いので数えない。usageの無い送信は報告なしとして数える）、時間と同じstageの名で積んだ結果を、保存行の入力とcontextの`host["provider_usage"]`に置く。2026-12-10から、送信ごとにaction（`metric.action`、送信のtag）も渡し、coreがServerと同じくstageの`actions`に数える。生成情報の「tokens in / out」は、その記録からcoreの`usage_totals`で出した合計で、Webと同じ3桁区切り、どの送信も報告しなかった数は`-`。記録の無い前の作品は、送信の記録からの合計のまま。表示の設定「生成情報のトークン数」（`generationInfoTokensLabel`、合計だけ／詳細。`DisplayPreferences.generationInfoTokenDetail`、既定は切、`keepGenerationInfo`と同じ端末の設定）が詳細なら、記録のある作品で合計の下にWebと同じ行を出す。段名、入力 / 出力、送信の回数（数の報告の無い回数も）、記録があれば思考レベル。型を埋める・写生・色カタログは1行にまとめ、並びはWebと同じで、名の無い段は鍵の名のまま。文言はWebのもの（`webCopy`）で、書き出しに無い単数の形と報告なしの部分はja.ts・en.tsから写す。「出力の上限」の行は変えない。

新規requestのoptional `GenerationProvenance` はDDL／DDL engine、native Bundle build、参照資料build、UI言語とbatch ID／行番号をsave ACKへ保持する。旧作品の欠落を現在値で補わず、再演は元のprovenanceを保つ。指示書を書く送信のpromptの基底digest（`stage1_prompt_base_digest`）はnativeでは未記録として示す。意味が異なる `base_source_digest` を代用しない。usageの部分記録から完全な総tokenを作らない。この生成情報UIの最終追加はsource実装であり、以下の途中の型検査や過去画面確認を最終build／実画面受入と読み替えない。

保存記述の空文字列を保持し、DDL作品の表示名だけに保存DDLの先頭行を使う。専用DDL editorは保存親とdraftを固定し、取消しで本文・表示作品・revision・履歴を変えない。確定DDLの記述ロックと直接DDLを区別し、保存条件の読込中／未記録も操作不可の理由として表示する。制作・library・系譜・previewの共通作品menuは同じ固定した保存対象へ接続し、直接DDLでは描画パラメータ・記述・写生・model再解釈を隠す。確定DDL編集では理由を添えて再解釈を抑止し、配置・配色・DDL編集を残す。

新しいvariationの生成・採用・自動推敲・AI助言を退役し、旧保存variation/seedと系譜の読取表示を保持する。読み取り・タッチの推敲と描画パラメータの編集は削除し、配置の1案または4案を独立した入口に置く。model比較は使用中登録LLM最大4件、catalog比較は元のcatalogを除く候補を使う。Vision助言と自動推敲は2026-11-13に廃止した。奥書は生成成功時に原文を新recordとして保存し、後の編集で上書きしない。旧採用本文は互換読取を保持する。

AIへ渡す方針はWebと同じ160 UTF-16 code unitまでとし、表示counterと上限を揃え、見える文字を途中で切らない。奥書は起点から対象作品までの固定経路を読み、その世代数を表示する。経路を読み直せない状態で新しい奥書を生成しない。

起動時のプラグインカタログの検証失敗は状態に表示して起動を続け、描画時には改めて検証する。

文のバッチの記録は共通の要求と行ごとの状態を分けて保存し、旧形式の記録からも開始時の条件で再開できる。

自律推敲の記録のファイル（`<DB名>.autonomous-runs.json`）は2026-11-13から読まず、消しもしない。

### 履歴・画面・書出しの対象

履歴stripは作品領域の幅から表示件数を決め、空白を埋めるため別の入力や表示作品を変更しない。libraryの検索・印・page・複数選択、previewと「制作で開く」を分ける。系譜の中心変更、枝開閉、保存情報previewと制作選択も別操作とする。書出し候補は開いている画面と固定targetからsnapshotにし、他画面のcheckboxを混ぜない。

presentationは開いた保存作品と独立した履歴viewerを使い、前後移動で制作の入力・選択作品・履歴状態を変更しない。開閉で制作のview階層を作り直さず、開く前の全画面状態を保持する。生成情報・library・canvasのhashコピーは、正本どおり先頭のdomain prefixだけを分離したdigest全体を使う。未読語台帳の再読込失敗は前の一覧と原因を保持し、記録が空だったと表示しない。

export dialog内の形式・resolution・card／animation条件は「今回だけ」のdraftで、保存defaultとPNG templateを変更しない。default／templateは設定画面で明示保存する。SVG用途の説明、単作品card、animationの150／300／500／1080／2160／4320とcustom、PNG templateの個別保存／resetを用意する。clipboardは画像／card形式と高さ256〜4096px・64px刻みを持ち、cardは保存作品を対象とする。full／simple／customの7項目、標準／詳細設定と文字倍率sliderはlocal表示設定として保持する。

demoは開始時条件を固定し、生成記述・描画中記述・完成指示書、経過／残時間・次回待ち・記録済み描画tokenを分ける。記述生成のusageを取得していないため総tokenの完全性を主張しない。間隔はiteration開始から測り、期限は次のiteration開始を止める。進行中の共通core処理をdemo期限で別timeoutへ置換しない。停止は処理の終了と保存結果を待ち、結果不明を成功・未送信と推定しない。

### Tips・同梱正本・保守状態

Tipsはbundle内のcurrent Server JA/EN辞書をsource keyから読込む。全静的textと動的template/key、source commitと対象fileのSHA-256を同梱し、単数形 `tooltip*` も落とさない。native固有のtarget／取消し／保存境界は専用fallbackを使い、group共有の説明をlocal書出し印へ明示適応する。account／ACL／server管理を実装したとみなさない。印は現在値別の付ける／外す、子buttonは個別説明とし、Tips offは空。作品本文と保存metadataは翻訳せず表示する。

通常のbuildはcommit済み `ui-reference.json`、provider default、model catalogのreview済みsnapshotを使う。別のServer sourceへ追随する場合だけ `INKU_APPLE_REFERENCE_ROOT` またはexporterの `--source-root` を指定して明示更新し、差分をreviewする。rebuildだけで同梱正本を取り直さない。Swift packageの直接buildも同じsnapshotを使い、音数辞書とRust artifactは別に準備する。

通常の`build-macos.sh`は実行中のInkuを止めない。`--install`では完成したappの検証後、入れ替え直前に[停止helper](scripts/stop-existing-macos.py)を呼ぶ。現在UIDの既知bundle IDと実行fileを検証し、PIDを再確認してSIGKILLで停止する。10秒以内に停止を確認できなければ入れ替えを中止する。未知のInku類似processにはsignalを送らず検証errorとし、停止結果を`apple/build/macOS/stop-existing.json`へ記録する。

自動backupは保存先、最新成功、次回予定、保持世代・各日時／容量を読み出す。状態再読込はbackupを新規作成せず、失敗理由を保持する。描画logも失敗表示を閉じる／もう一度読む操作を分け、読込失敗時に以前の記録を消さない。読込前を「記録なし」と認定せず、再読込でdriver再開やprovider再送を行わない。

今回の限定確認はStage 1保持fallback、明示した隅、日本語修飾語、縦長角度、Cellsの各1 Rust selectorと、作品別presentationを保存・Host再作成・cancel後に読む1 Host caseが成功した。最新appの型検査も成功。CLI同入力比較、最終native操作、実provider／OAuth、iOS、Intel実機、macOS14実機と作者受入は別の証拠を要する。過去の画面確認と旧variation checkを今回の完成根拠へ流用しない。

## 2026-10-04 macOSの処理エラー表示

macOSでは全体の処理エラーを画面下の閉じられる表示へ出す。本文を選択・縦scrollでき、同時に開いている作品dialogがある場合はその内側に表示する。エラー状態のownerはAppModelだけで、閉じる操作または次の操作開始で解除する。描画開始時の解除と直後の失敗でNSAlert sheetを閉じて再表示する経路を使わない。iOSの警告と、削除・復元等の明示確認は従来のまま。

## 2026-10-04 描画失敗の診断と実行ログ

結果ログの保存が無効な間は、描画中にファイル用の描画ログを読み込まない。

toolbarの「描画ログ」で直近100件のpipeline実行を新しい順に表示する。成功作品がない実行も、開始日時、記述、固定したモデル、完了・失敗・停止等の状態、失敗段階・分類、各試行の時間・HTTP状態・実測記録とcoreの経過を確認できる。読出しはSQLiteの既存snapshotだけを使い、driverの再開・provider送信・作品の変更を行わない。raw本文や凍結したprovider設定を通常logのdecode対象にも返却型にも含めない。

通常APIの失敗metricへ後方互換optionalの診断を付ける。OS通信errorのdomain／codeと固定した説明、既知host error、HTTP拒否のcode／type／param／statusと240文字以内のmessageを保存する。接続先はscheme／host／portだけとし、path／query／userinfo／headersを含めない。実credentialと秘密らしい文字列を切取り前にmaskする。HTTP応答を得られない通信では、要求を送れたと推測しない。古い実行には新しい詳細を補作せず、記録されなかった理由を明示する。共通Rustの失敗分類・再試行・fallbackは変更しない。

既存の「生成結果のログを保存」を有効にすると、成功作品の従来logに加えて、DBと同じdirectoryの `drawing-logs/` へ実行ごとの累積JSONを原子的に保存する。成功・失敗・停止までのcore経過と通常metricを含み、古いcallbackで新しいrevisionを上書きしない。file logは既定で無効、SQLiteの実行記録は従来どおり保存される。作品の完全削除時はその結果ログを消し、同じ実行の作品が残らない場合は描画ログも消す。検証済みDB backup後の片付けが有効な場合は同じ猶予より古いログファイルも消す。ログはDB backupに含まれない。詳細本文は従来の開発者専用・明示opt-inへ分離する。

限定確認は `InkuAppCheck --drawing-failure-log-only` の1失敗実行でSQLite・再起動後の読出し・terminal file logと再送信なしを確認する。hostの `ProviderObservationTransportChecks.testSafeFailureDiagnosticsWithoutRawCapture` は接続拒否1件とHTTP拒否1件、秘密除去と旧metricの読出しを確認する。実providerの再描画成功・native操作・OS実機の確認はそれぞれ分ける。

## 2026-10-04 バッチの入力・選択ダイアログをWebへ揃える

新規バッチは1行に1作品分の記述を入力する。DDLからの新規バッチ描画を選択できず、制作の入力mode・DDL・指定写生を引き継がない。写生はバッチ独立の「なし／あり」で既定は「なし」、各選択にWebと同じ説明を表示する。「筆致制限を外す」は「切／入」を切り替え、開始時の値を全行に固定する。言語とseedは詳細から変更する。

モデル変更はWebのモデル選択dialogへ揃え、全ての送信に共通の描画モデルのtab、仮選択の要約、説明、サービス別card、取消・決定を表示する。card選択はdraftだけを変え、決定で次のモデルへ適用し、×・取消・Escapeは破棄する。候補は設定の登録catalogまたは同じ標準接続の同梱catalogにある使用中LLMに限る。登録外の参照を候補や次のバッチの値へ補わず、登録外の既定値では使用中モデルを選ぶまで開始できない。提供終了・契約専用cardは選択不可とし、段別評価は低い段の順に並べる。ChatGPTの順序はcatalogを保つ。hover／keyboard focusで用途・段別評価・速度・表示言語のcommentを示す。dialogを開くだけでHTTP・Keychain・設定保存を行わない。保存済み設定と作品の参照は保持する。

色dialogは「記述から自動選択」の独立cardを先頭に置き、カタログ名・ID・説明と10色の見本・HEX・色名の行を続ける。日本語色名は日本語表示でだけ追加し、幅が狭いときは5列へ折り返す。ランダムの新選択肢は設けない。選択はdraftとし、決定と×で適用、キャンセル・Escapeで破棄する。制作と共有する色dialogでも新規のrandom選択を撤去する。新バッチはautoかfixedを捕捉し、旧random状態は固定されたcatalogとして扱う。

旧バッチ記録のDDL・指定写生・random条件や開始済みrequestは変換しない。再開は従来の凍結requestを使用する。限定確認は既存`InkuAppCheck --batch-ui-only`の2入力に、新規バッチと制作の条件分離・on/auto捕捉・登録外モデル拒否を加える。dialogのdraft確定／取消、写生・「筆致制限を外す」、色行の見た目はnativeとWebの実画面で比較し、実provider推論・作者のデザイン受入・iOSは別の確認とする。

## 2026-10-04 バッチの表示崩れと画面構成の修正

入力履歴は全幅で最低28ポイントの高さを確保し、新しいバッチの描画ボタンにも十分な高さを設ける。macOSの小型メニューボタンの高さへ縮んで操作箇所が見づらくならないようにする。

macOSのバッチ入力はNSScrollView、NSClipView、NSRulerViewとSwiftUI hostの描画境界を明示する。行番号と背景の描画は入力viewportとの交差領域へclipし、多数の行や横scrollで下の描画条件へ漏れない。本文、UTF-16の元行番号、IME・undoと2軸scrollの保存契約は保持する。

通常幅は左410ptの入力列と右の作品領域を使用する。入力220pt、件数、幅いっぱいの履歴、前回の再開card、次の描画条件、新しいバッチの操作、結果の順へWebと揃える。開始buttonは条件の直後に置き、結果一覧の後やpane底へ固定しない。モデル／色カタログはlabelと変更button、その下に選択値を表示し、compact操作は幅に応じて折り返す。狭い幅は全体を縦scrollし、低い通常幅では右側もscrollできる。

バッチの観測作品がないときは現在選択中の保存作品を右に表示し、バッチ成功行の番号は付けない。新しい記述バッチは使用可能な描画モデルを要求し、前回記録の置換確認でも同じ入力・モデルの条件を検証する。開始済みrequest、再開記録と結果不明行の明示操作は変更しない。表示修正はnativeとWebの実画面を比較して確認し、確認用の実API推論や保存作品生成を必要としない。

## 2026-10-04 モデル設定UIのWebへの追随

モデル設定はサービスcardから接続を選び、名前とID、使用モデル数、使用中のモデルの一覧、モデル選択、折りたたみのレート制限と接続設定、サービス追加の順に表示する。Ollama CloudとOllamaを優先して並べる。単一利用者の端末設定なので、Webの公開設定は「使用するモデル」と表示する。名前変更・メモ・追加は独立sheet、削除は対象IDを保持した確認操作とする。URL、レート制限、APIキー、描画の既定値はそれぞれ個別に保存し、他の未保存draftを含めない。

モデル選択sheetは検索、使用／不使用の絞り込み、表示中の一括使用／解除、評価・速度・日英commentの編集、取消・保存を持つ。検索と取消は設定を変更せず、保存成功時だけ閉じる。モデル一覧と使用設定・サービスメモは`providers.json`の後方互換optional fieldへ保存する。保存済みcatalogをその接続の正本とし、未保存の標準接続は同じIDと方式の同梱catalogを使用する。明示したモデルリスト取得は新しい候補をその時点で併合・保存し、既存metadataと使用設定を保持する。未保存の編集がある間は取得を抑止する。

非使用、提供終了、契約専用の登録モデルを新しい描画候補から除く。保存済みモデル参照と作品の記録は保持するが、そのモデルを非使用にした後の記述描画は別の使用中のモデルを選ぶまで開始しない。未登録の手入力model IDは登録済み接続のcustom参照として保持し、適性を推測しない。直接DDLの描画はこの使用設定に依存しない。

APIキーの存在は秘密値を取得せず照会する。設定済みキーを表示・再入力せず、変更は明示した削除確認後に新しいキーを保存する。接続・model・名前・メモ・rateの通常保存はKeychainを読み書きしない。サービス削除は、そのサービスのKeychain項目と描画既定参照も消す（Webと同じ）。ほかのサービスが同じ項目を使う時は、その項目を残す。項目を先に消し、消せなかった時はサービスも残るので、同じ操作をやり直せる。描画中は削除できない。APIキーと設定JSONは別資源なので、キー書込後に設定保存が失敗した場合はKeychain項目だけ残りうる。状態を再確認して同じ操作を完了する。取得・推論・OAuthを起動時に自動実行しない。

限定確認は`InkuAppCheck --model-settings-ui-only`を使用する。一時設定／SQLiteと秘密値を扱わないmockで個別保存、共有 core の URL 検査、正規化済み設定の読込、draftの破棄、用途・評価・使用設定の再読込、描画候補の制御、keyなし追加・削除を確認する。実APIキー・モデル取得・推論とnative画面の目視受入は別に行う。作品DB schemaは変更しない。

## 2026-10-04 Server準拠の標準providerセット

共有 core の provider 定義から OpenAI API Platform、Claude API、Gemini API、NVIDIA NIM、Ollama、Ollama Cloud の6接続を読む。環境変数や Server の実設定・credential は取り込まない。Personal ChatGPT は専用設定で明示して有効にする。

`providers.json` の読み込みと更新は共有 core で正規化し、既存の URL・方式・credential ID・モデル選択と plugin・描画設定を保持する。以前に削除した組み込み接続は無効のまま保存し、設定に戻さない。正規化後の全モデルに公開の真偽を記録し、以前に公開されていなかったモデルを勝手に公開しない。鍵の値は Keychain に置き、core の設定へ渡さない。

設定・制作のモデル候補、参照の引き当て、一覧取得の URL・ページと結果の併合は共有 core を使う。HTTP と credential の管理は Swift に残す。提供終了モデルは新選択候補から除くが、既存の選択値と手入力を保持する。

限定確認は`InkuAppCheck --provider-defaults-only`を使用する。一時設定とSQLiteで新規追加、旧設定の保持、再読込と明示削除、offline候補・一覧取得URLを確認する。実APIキーの入力・モデル取得・推論とnative画面の受入は別に行う。共有Rustと作品DB schemaは変更しない。

## 2026-10-04 バッチUIのWebへの追随

バッチ画面で、次の描画モデル、色カタログ、写生、Wildと用紙を選ぶ。入力と写生は上の記述専用契約に従い、モデルdialogでは登録済みの候補を仮選択して確定する。macOSでは入力・条件の列と作品canvasを横へ配置し、狭い幅では縦へ戻す。全行の結果は折りたたんで閲覧し、入力から描画までの操作を長い結果一覧の下へ押し出さない。

macOSの入力欄はnative editorを使い、空行を含む元の行番号を表示する。長い入力は折り返さず横へ、行番号と本文は縦へ同期してscrollする。CRLFを1改行として扱い、CR、LF、NEL、Unicodeの行・段落区切りも同じ物理行へ正規化して実行する。空行を除く最大1000作品と元の行番号は従来どおり保持する。

バッチ記述履歴は端末内の`batch-prompt-history.json`へ原子的に保存する。最新50件を重複排除し、空入力と20,000 UTF-16 code unitを超える入力は履歴へ含めない。履歴は前後の空白を除いて改行を正規化する。明示した復元は入力欄だけへ適用し、保存作品と再開記録を変えない。新しい実行の再開記録には、空行を含む元入力と開始時の条件を任意fieldとして保存し、古い記録も読み出せる。

実行中は処理中の元行をcompactに表示する。直前に成功した作品の行番号・SVG・DDL・写生は別の観測snapshotへ保持し、次の処理行に付け替えない。provider進行は既存の実経過時間・実usageを表示し、未取得を0と推定しない。再開cardには次の元行、残件、開始時のモデル・色カタログ・用紙等を示す。再開は成功行を描き直さず固定requestを使用し、失敗数と元行・理由を表示する。結果不明の行は従来の履歴確認・明示した再試行／省略を待ち、自動再送しない。準備中も画面移動と別作品操作を抑止する。

限定確認は`InkuAppCheck --batch-ui-only`を使用する。2入力だけを一時SQLiteとoffline provider mockで実行し、元行2／4、開始時のmodel／catalog／canvas、現在行と観測行の分離、履歴の再読込・入力だけの復元、旧journalから失敗行だけを再開する動作を確認する。nativeの行番号位置、IME、2軸scrollと画面配置、実providerの受入は別に扱う。共有Rust、作品DB schemaとdemoの生成動作は変更しない。

## 2026-10-04 制作・ライブラリ・系譜のWeb UIへの追随

制作の通常表示は記述／DDL、次のモデル・色カタログ・写生・Wild・用紙の要約、固定した描画操作をまとめる。言語・シード等は詳細popoverへ、保存作品の指示書・条件・計測は「表示中作品の生成情報」へ分ける。DDLは短い読取表示から独立editorを開き、取消しでは制作入力・表示SVG・revision・履歴を変更しない。確定時だけ既存のauthorityとrevision検証を通して子作品を描く。

ライブラリの選択は専用previewを開き、制作中の入力と作品を保持する。「制作で開く」を明示した場合だけ制作の選択を切り替える。previewを閉じると一覧の幅を戻し、書出しはチェックした作品、またはpreview作品を対象とする。一覧は保存日時、記述、役割別モデル、印と操作を列で揃える。未記録の解釈モデルをDDL入力と推定しない。コメントは読込状態・対象ID・編集draftを分け、未取得時の保存と遅い取得による編集中の上書きを防ぐ。

系譜は親子の矢印、スターの作品へ至る経路、削除節点へ接続する破線を表示し、既定は縦方向とする。枝の開閉は中心節点を保持し、未知の子だけを読み出す。全体図は40–140%で拡縮し、右上の × か Esc で閉じると通常の枝の開閉、中心、方向とスクロール位置へ戻る。通常表示と全体図のsnapshotを分け、最大200節点の読出し境界を維持する。

macOSのキャンバス上の縦ホイールは1回0.15の倍率変更を行い、25–1000%に丸める。pinch・drag・倍率buttonと同じ状態を使い、100%以下では移動を中央へ戻す。処理はキャンバスをhostするnative view内に限定する。保存SVGとraster予算は変更しない。

用紙chooserは名前・形・分類・意図を表示する。候補・順序・比率はRust registryを使用し、表示metadataはreview済みのWeb正本snapshotを同梱し、更新は明示したsource exportで行う。選択は次のcanvasだけへ適用し、閉じる操作と保存作品のcanvasを分ける。歳時記はcompactな語一覧と選んだ1語のpreview・効果・説明・例を表示する。主画面で指示書の箱を編集できるときとDDL editor内では、語のクリックで下書きへ挿入し、入口と語の案内にも挿入を明記する。指示書の箱を編集できない主画面と設定内では参照のみとする。同梱定義のないplugin語は参照のみとする。

対象画面の主要操作へTipsを補い、設定の`showTooltips`とtoolbarの表示切替に従う。「inkuについて」は同じcheckoutのWebの概念説明、5項目の用語表、作者情報とrepositoryリンクを取り込む。製品版・build・build日時とDDL／render層の版を生成resourceから、binding protocolは同梱coreのreportから表示する。

描画の制限値はServerの9項目、3分類、既定値と相互上限ルールをbuild resourceとして使用する。1–100000の整数を独立draftで編集し、保存・取消・再読込を分ける。既定値への復帰も保存するまで適用しない。新作品の要求ではServerと同じ4項目をhard／operational両budgetへ写し、適用値からbudget identityを作る。保存作品のconfigurationと既存の構造資源設定は保持する。DDLの意味・展開・描画は共有Rustのままとし、DB schemaを変えない。

同じ設定画面でSVG生成上限も編集する。既定・推奨12 MiB、1〜32 MiBの整数で、`providers.json`へ保存する。pipeline の描画 step は現在の上限を共通 core の `step_svg_limited_v2` に渡し、JSON の SVG または `svg_refusal` を受け取る。拒否の reason・limit_bytes・measured を保存し、旧 `svg_too_large` も読む。拒否後は取り消し操作を出さず、明示再開では現在の上限で描き直す。保存作品の再描画と画像レビューの最終長検査は従来どおり host に残す。超過した SVG を保存・成功結果へ取り込まず、拒否後に旧成功を今回の成功として表示しない。この設定はcompiler budgetや作品identityに混ぜず、保存済み作品の表示・書き出しは別の64 MiB consumer枠を使う。

表示resourceは`export-server-resources.py`と`export-web-reference.mjs`で明示したServer／Web正本から更新し、通常buildとSwift packageはcommit済みsnapshotを使う。限定確認selectorは`--library-browsing-only`、`--lineage-presentation-only`、`--ddl-editor-cancel-only`、`--drawing-limits-editing-only`、`--canvas-wheel-only`で、具体差分に必要なものだけを選ぶ。nativeの配置・操作感・実ホイールイベント、Intel／最低OS実機、実provider、iOSの受入は別に確認する。

## 2026-10-04 macOSアプリアイコンと固定install

macOSアプリアイコンは既存[incu画像](../docs/assets/incu-icon-512.png)から生成する。pixelの配色、暗い背景と透明な角を保持したicnsをbundle resourceへ含め、Info.plistから参照する。通常のbuild手順で再生成する。

`build-macos.sh --install`は成功したappを`~/Applications/Inku.app`へ更新する。既存のbundle IDとDB指定を保持し、固定app directoryの中身を更新するため、Dockの登録をrebuildごとにやり直さない。build前の停止helperとは別に、installerは実行中appや未知の既存appを上書きしない。作品DBをapp bundleへ移さない。

DB指定は`--database`、任意のbundle設定`InkuDatabasePath`、従来のApplication Support defaultの順に解決し、AppModelを1回だけ作成する。bundle設定は絶対file pathを使う。既存の試行DBをinstall時に指定すれば、Dockの引数なし起動でも同じDBと隣接設定を使える。共有Rustの意味処理と保存契約は変更しない。

## 2026-10-03 macOSの制作・全件履歴・周辺機能

### 保存作品の印とプロンプトの取得状態

推敲の印は、表示中のlibrary pageに含まれない保存作品もIDから読み出す。選択作品の注釈をpage更新後も保持し、印の反転はSQLiteの保存値を同じ書込みtransactionで読み替える。現在pageのcache欠落を印なしと判断しない。保存作品本文は変更しない。書き出し用の印の廃止とschema v4への移行は冒頭の規定に従う。

送信プロンプト欄は読込み中・記録あり・記録なし・取得不能を区別する。同じexecutionでDDL編集childへ進んだ後に過去親を選んでも、最新childの出力を親へ流用しない。記録がない、または親の記録を取得できないことから「モデルへ送信していません」と断定しない。共通coreの編集authorityと保存DDL／Score／SVGを保持し、作品の再選択だけでprovider要求や新しい履歴を作らない。

### 制作と保存作品の表示

制作画面は左に記述／直接DDLと次に描く条件、右に表示中作品の条件と作品／系譜canvasを置く。生成／停止は入力のscroll領域の外へ固定する。canvas下の操作列に一つの詞書切り替えボタン、保存作品の星／推敲印／書出し印、full hashコピー、再現比較、生成情報、歳時記、書出し、clipboard、presentationを置く。表示中作品の写生と指示書はcanvas下に表示し、写生は読み取り専用で、DDL編集・指示書からの描画はその保存作品を対象とする。写生の開閉はlocal表示設定に保存する。狭い幅では縦配置へ切り替える。保存作品のmodel、色catalog、用紙、サイズはcompactな要約と詳細popoverで読み、次の入力条件と区別する。画面上の記述caption、縦書き／横書き、配置、pan／zoom、プレゼンテーションは表示合成であり、保存SVGを変更しない。「用紙に合わせる」はzoomと移動を初期位置へ戻す。

制作画面で登録済みのserviceと描画modelを選択する。設定したmodelと明示取得したmodel一覧を表示し、一覧取得は利用者のbutton操作だけで始める。選択した次のmodelは記述解釈と構造化の両段へ渡し、設定画面の保存defaultや親作品のmodelを書き換えない。新しい生成要求・推敲・比較の初期選択は次のmodelを使い、開始済みbatch／demoのmodelはそのsnapshotへ固定する。未接続時はモデル設定へ案内する。

制作とモデル設定は共有 core の `model_catalog.json` から評価、日英コメント、平均秒数、概算費用、更新日時と提供状態を得る。描画と画像のモデルを別々に選べる。どちらも公開中で選べるモデルを同じ順に並べ、「速くて安い度」と費用、秒数は共通とする。画像の一覧には描画力を出さない。`levels`・`tiers`・`sort_keys` は `llm` のみを読む。概算費用は利用者が払う額としてセントまでの小数2桁のドル（10進の形から四捨五入。例「$0.01」、1セント未満は「$0.00」、小数点は言語の設定によらず「.」）で出す。値がないときは「N/A」、coreの一覧が`cost_free`の印とともに入れた0は単位を付けずに「無償」（英語「Free」）と出す。その0は札を決める入力にも保存にも送らない（2026-12-08 作者）。両段の評価は弱い段階の値、段階別評価がない場合はLLM評価を使う。正確なcatalog service ID・接続方式・model IDで照合し、Ollama tagの`:`を保持する。custom serviceや未登録modelを名前やURLから推測で評価しない。Serverのdeveloper専用速度情報は公開環境と同じく表示しない。登録資料と接続先から明示取得した入力上限・対応機能は別欄にし、案内を読むだけで選択・保存default・開始時snapshotを変更しない。

札の名前・順序・公開可否、段階と並べ順はcoreの答えを使い、端末のeolの観測を入力に重ねる。空配列・nullでも計測欄の存在として数える。設定の一覧はWebと同じ字の順で並べる。モデル設定・ChatGPTプランの公開選択・描画選択・比較は非空の折りたたみを表の順に件数付きで初期は閉じて表示し、行と詳細にすべての札を出す。公開できない札は警告色、ほかは控えめな色にする。保存済みの名前・明示的な利用可否補正を保ち、正本にあるモデルの評価と非アクセス札は最新正本で置き換える。正本評価は読取表示、カスタムモデルは端末で編集できる。ChatGPTプランの公開は本人の保存値を使い、正本defaultsから自動公開しない。`InkuAppCheck --model-catalog-only <core/crates/inku-pipeline/data/model-catalog-cases.json>`で共通の札・選択・並べ順とcoreの一覧、保存値との重ね合わせを確かめる。

旧設定の `purposes` と `model_purposes` は読み飛ばし、次の保存では用途を書かない。公開の選択は保つ。画像のモデルは保存した選択、出荷時の既定、利用者の描画モデル、一覧の先頭の順に使えるものを選ぶ。保存した ChatGPT のモデルは使えなくても他に替えない。電話の近道は描画と画像で同じモデルを勧める。

新規と描き直しでは `read_and_draw` ならモデルを問わず見比べる。中断後の再開は保存した設定を使う。作品情報は `description_ddl` の回と停止理由を基に見比べの結果を示す。画像を送って提供元が断り、詳しい理由や ChatGPT の診断がなければ、画像を読めない可能性を画像タブ・画像フォルダ・カメラ・奥書で知らせる。

状態欄は共通coreの試行回数とhostの開始時刻を用い、providerの段階、固定要求の呼出しmodel、試行／再試行、段階全体と今回の経過時間を表示する。同じ段階の再試行は段階の時計を保持し、今回の時計を開始し直す。完了・失敗・確認待ち・停止で時計を確定し、停止は遅い応答の終了を待つ。入力／出力token数はproviderが返した実usageを使い、未取得は「記録なし」、明示0は0と表示する。文字数や予算用の推定tokenを実usageへ置き換えない。通常生成と比較候補は同じ表示を使い、古いtokenの応答を除外する。新規・新しい処理開始は古い表示を消す。保存作品の選択とprovider不要の再現比較は、当該作品の保存時recordを読む。

新規生成の設定はServerから生成した`composition: {read: true}`を使用する。構造化した下絵の後、共通Rustが要求する`read_composition`を通常API／Personal ChatGPTへ渡し、同じaction identityの`composition_read`を返す。構図の読みは下絵（型を埋める）と同じ描画modelと上限を使い、再試行・既定値へのfallback・可視DDLへの構図反映は共通Rustが所有する。構図の意味と`［構図］`／`[composition]`の規則は[製品仕様](../SPEC.ja.md)に従う。

保存設定のcomposition欠落と`read:false`はそのまま保持する。欠落は従来の下絵、`read:false`はLLMの読みを行わない既定の構図として扱う。直接DDL、構造化済み応答からの継続、保存Scoreの再演奏へ構図要求を追加せず、既存の保存SVG・Score・DDLを変更しない。構図promptは耐久execution snapshotに保持し、作品の、指示書を書く送信と補完の送信prompt履歴へ混ぜない。

構図は独立した進行段階として表示し、下絵から切り替えた時に段階時計を開始し直す。通常生成と比較候補の両方で固定した描画model、試行、経過時間を表示する。保存`elapsedMS`は構図待ちを含む実行全体の経過時間であり、個々のprovider呼出し時間とは区別する。

新規生成の設定は、構図の読みの後に法則の段（`laws: {}`）と配色の段（`colors: {}`）も持つ（Serverの既定、2026-10-20）。`colors`がある実行では、hostが`colors.render_seed`にその実行のrender seedを10進の文字列で入れ、各カタログの解決済み`palette`に`paints`（観測した絵具のカタログでの名前を観測の順に並べたもの。jaは`name_ja`、ほかは`name`、カタログに無い絵具はnull）を足す。共通Rustが構図を読んだ計画にだけ要求する`choose_laws`・`choose_colors`を、構図の読みと同じく通常API／Personal ChatGPTへ渡し、同じaction identityの`laws_chosen`・`colors_chosen`を返す。2つの段は型を埋める送信と同じ描画modelと上限で送り、頼む文・答えの確かめ・送り直し・退きは共通Rustが所有する。保存設定に段の無い作品には段を足さない。進行の段階は「法則の選択」「配色の選択」、状態欄はWebと同じ「法則の選択中…」「配色の選択中…」と表示する。プロンプトtabは、構図の読みの後・補完の前に、法則の段と配色の段の送った入力とシステムプロンプトを出す。

法則を当てた実行のsnapshotの`laws_layers`・`laws_basis`は、`placement_record`と同じく作品のperformance contextへ保存する。保存作品からの直接DDL（DDLの編集・描き直し・配置の変更）は2つを共通Rustの`direct_ddl`へ渡し、実行の無い子（配色の並べ替え・地の変更・再演奏）は親の記録を持つ。タッチの変更は親の`laws_layers`を`tool_render`へ渡して返った記録に置き換え、配置の変更は`recompose`へ渡して法則が置いた層を動かさない。2つの記録は今は画面で使わない（自動推敲の法則の手の土台だったが、2026-11-13に手を廃止した）。`InkuAppCheck --laws-colors-host-only`が、偽の送り口と一時SQLiteで、送りの並び・配色の段の一度の断り・答えた配色・頼む文の記録・観測の段・記録の保存と受け継ぎを確かめる。

通常APIとPersonal ChatGPTは、action identityごとの実呼出し時間、実usage、要求model／応答model、HTTP statusと結果を記録する。段階はServerと同じく`read_composition`を`composition`、`choose_laws`を`laws`、`choose_colors`を`colors`、補完を`stage2`、そのほかのprovider actionを`stage1`へ分ける。通常の生成情報は本文を持たない`ProviderAttemptMetric`だけとし、作品保存時のperformance contextへ固定する。後のexecution更新で過去作品の記録を置き換えない。保存作品の再表示と読出し専用の再演奏比較は保存時の記録を読み、provider要求を追加しない。古いsnapshot／作品で記録が欠落していても読める。これはSwiftの型付きrecord形式であり、Serverの`metrics.composition`と物理JSON形式を同一とするものではない。

ChatGPT の失敗試行は、本文記録の設定にかかわらず、core の診断名、プロバイダが報告した安全な識別子、HTTP 状態、要求 ID、通知数と最後の通知、tool の種類・名前・名前空間と件数を取得できた範囲で保存する。診断に要求や応答の本文は含めない。旧記録は追加欄が無いまま読める。

通信の記録は、`INKU_DEVELOPER_MODE=1`で起動し、設定の「生成時の送受信を記録」を有効にした場合だけ端末内へ保存する。独立したdefault-offの設定を開始時requestへ固定し、通常環境での明示要求と記録に対応しないtransportは送信前に拒否する。画像を扱う試行では要求と応答をそれぞれ SHA-256 とバイト数で記録する。要求の耐久記録を送信前にSQLiteへ保存し、保存失敗時はHTTP要求を出さない。送信後の記録失敗を成功や通常のprovider retryへ読み替えない。共通coreのprompt／schema／有限retry／fallbackと結果のidentityを変更しない。

private executionの`ProviderAttemptObservation`は本文を任意に持ち、通常の履歴・prompt欄・結果logへ露出させない。開発者向けの折りたたみ欄を明示して開いた時だけ読み出し、処理中に開いた記録は「記録を更新」で再読込できる。request／response本文はそれぞれ16MiB以内で、途中切断・上限超過・取消しは不完全／省略の事実を残し、完全な記録とは表示しない。Swiftでは同じexecutionの本文UTF-8 byte合計を64MiB以内とし、送信前に応答16MiB分の余地を確保する。超過は送信前に拒否し、以前の記録を削除・省略しない。この予算は本文の合計であり、encoded snapshotやapp memory全体の上限ではない。接続先URL、header、認証情報、接続設定、例外本文は保存せず、既知のcredentialが本文へ返された場合も除く。画面は先頭32KiBのpreviewを表示し、保存されている本文全体の共有は開発者が明示した操作だけで行う。通常生成情報のAPIはraw本文を返さず、開発者モード外ではraw読出しを拒否する。

macOS menuはactive sceneの操作可否を使う。⌘Nは新規制作、⌘Oは画面buttonと共通のDDL file読込、⌘,は設定、⌘1〜4は制作／library／系譜／batch・demo、⇧⌘Eは書出し、⇧⌘Cは画像copy。既存の⌘Return生成、Escape停止、⇧⌘Fプレゼンテーションと併用する。生成・自動実行・読込・dialog・presentationの状態に合わせて対象操作を無効化し、menu経由で別の書込みを割り込ませない。設定はsystem sidebarとgrouped formを使い、モデル設定への導線は該当categoryを開く。

同梱の歳時記、13色catalog、11用紙と7語のMacro／plugin定義はServer sourceから生成し、共通Rustで定義とdigest lockを解決する。保存したDDLを使う派生は保存した定義で描き、記述からDDLを書き直す派生は新しい作品と同じく今有効なpluginだけを書き手とcompilerに渡す。DDL packageのimportは`inku.ddl-export.v2`の本文・付属定義・lock・整数表現を検証し、次の新作品へ添える。4MiB／64定義を超える入力や不完全な定義は拒否し、途中結果を採用しない。

macOS の設定では plugin package の JSON／zip を選び、共通 core の検査と provider を使わない例の描画の結果を語ごとに確認して追加・置き換えできる。追加した package は DB と同じ場所の `plugin-packages` に置き、有効な語を新作品の catalog、歳時記、DDL の補完と強調に使う。読み込めない package は理由を表示して削除できる。同梱 package は削除できず、有効・無効だけを切り替える。削除後も保存作品の定義は保持する。

例文の描画診断と資源省略の理由は、文字または構造化された物のまま共通 core の検査結果へ渡す。

色カタログのnative chooserはID、言語に応じた説明、順序付き色見本、HEXと日英の色名を表示する。固定／記述から自動選択をdraftとして編集し、決定・×で次の条件だけへ適用、キャンセル・Escapeで破棄する。新しいrandom選択は用意しない。直接DDLでは自動選択を使わず、入力をDDLへ切り替えた時に既存auto選択をfixedへ戻す。

macOSでは1つのDDL fileをwindowへdropでき、標準panelと同じURL読込・検証を通す。読込中の生成／batch開始を抑止し、取消し、scene終了、制作内容の変更後に遅い結果を採用しない。成功後に制作を表示し、定義を伴うimportの表示は現在のdraftへ結び付ける。「新規」または保存作品を開いた後は古い完了表示を消す。

DDLのdraft確認は読出しだけとし、変更確定を共通coreのrevision／authorityへ渡す。最初の確定DDL変更後は記述の権限へ戻さず、新しい作品と系譜childを保存する。補完は候補の表示と採用・却下を分け、採用前の本文を書き換えない。保存欄`ddl_source_origin`は従来どおりNULLまたは`legacy_expanded`だけであり、編集authorityをこの欄へ保存しない。

通常の「再演奏」はServerと同じ読出し専用の再現比較を開く。固定した保存作品のSVGと、保存Score・保存条件を共通Rustで描いた現行SVGを表示し、履歴・系譜・表示作品・元のexecutionを変更しない。保存時／現行の描画エンジンの版、版の不一致・記録なしを表示する。保存render_seedを使い、未記録なら暫定0とその注意を表示する。過去のseed_textは表示用の記録であり種へ変換しない。未保存のcomposition seedは未設定のままcoreのfallbackへ渡す。制作・library・系譜・作品menuは同じ比較へ接続し、系譜の保存情報sheetを閉じてから比較を開く。停止・closeは所有Taskの終了を待ち、遅い結果を除外する。「次の条件で再演奏」は明示した条件から新しい保存childを作る別操作として保持する。

保存作品の「記述を変える」「写生なし／ありで描き直す」は、制作toolbarとlibrary／系譜cardから同じdialogを開く。開いた作品を親として固定し、保存configuration、用紙、seed、budget、定義とlockを保持して共通coreから新しいchildを保存する。開始時の次の描画modelを両段へ固定する。記述が変わった場合は親の古い写生文を再利用せず、写生「あり」を明示した場合も生成し直す。保存contextのauthorityを確認し、直接DDL・確定DDL編集の作品を記述へ戻さない。取消しは作業の終了を待ち、成功したchildの保存後にだけdialogを閉じて制作を表示する。

編集childのedgeにはServerと同じ`edited_from_history_id`、写生操作では`from_sketch_state`／`to_sketch_mode`も保存する。GenerationRequestの追加項目はoptionalとし、既存の固定requestを読み出せる。

記述／写生dialogは題名と操作footerを固定し、親の画像・記述を入力と同じscroll領域へ置く。親画像は120角、記述は最大4行とtooltipで表示し、dialogの再表示でも入力に押し潰されない構成とする。

### 履歴・library・系譜

履歴stripはSQLite全件を対象に作品領域の幅からpage容量を決め、libraryは独立したpage容量を持つ。最新100件のapp内一覧を検索や作品移動の母集団にしない。最新／新しい／古い／最古への移動、作品名・記述・hash全文／先頭／末尾4桁・作品IDの検索、star・推敲のAND絞込、thumbnail／listと時系列／系譜groupの独立選択を提供する。

comment、mark、trash／復元、明示した完全削除、複数選択、系譜graph／pathをSQLiteへ接続する。完全削除後は作品本文を消し、nodeのidentity、root、日時と親子関係をtombstoneとして保持する。触れる辺のmetadataは空にし、残る子へ来る辺には、手で動かした`moves`（`layout_change`だけ）と法則の記録（`laws_layers`・`laws_basis`）だけを残す（2026-12-25、`DeletedNodeEdges`。Serverと同じ）。残る作品の記述の固定が削除で変わる所では、最も近い残る作品へ来る辺に、固定だったかどうかの印`description_locked`を足し、親が削除されている間だけ読む（`DescriptionLocks`。Serverの`keep_holds_below`と同じ）。保存条件が無く判定できない作品は、画面の「固定扱い」ではなくServerの答えを基準にする。ACL、group利用者やServerの共有権限は追加しない。

履歴の世代はServerと同じくrootを1とし、primary parentのedgeごとに1加算する。削除済みの祖先も数え、nodeのない作品は独立作品と表示する。初期表示は世代とmodel、保存済みの表示項目は保持する。世代をvariationの種類や幅で代用しない。libraryでは表示中の作品と複数選択のcheckbox、系譜では表示作品と範囲を決めるfocusを区別する。記述のないDDL作品は保存DDLの先頭行を表示名へ使い、保存本文を補わない。hash、comment、mark、親子への移動はcardとmenuから操作できる。

Swift物理schemaのv4の移行は、10table構成を保ち、local annotationの廃止した書き出し印`for_share`を削除する（現行の版はv16。下の「保存、読出し、保存Scoreの再演奏」と[共通保存契約](../persistence/contract.json)の`hosts.swift`）。正本は[bundled migration](Packages/InkuPersistence/Sources/InkuPersistence/Resources/migration-v4.sql)と[schema export](../persistence/reference/swift-schema-v4.json)。この v4 移行は過去の記録であり、現在は v9 未満の DB を開かない。未知schemaは引き続き拒否する。backup／restoreは全10tableを対象とし、v9 以上の旧 backup は隔離 snapshot を移行してから復元し、v9 未満は古すぎるとして拒否する。復元先の送信予算・待機期限も保守的に引き継ぎ、古い作品backupで当日の上限をリセットしない。Server／Android DBや旧作品JSONのimportは含めない。

### 比較・推敲・奥書と自動実行

「配置を変える」は明示した保存親を固定し、配置の1案／4案を用意する。生成前に全条件を固定し、候補を通常履歴・系譜へ入れず比較する。拡大はdialog内だけで行い、制作の表示作品を替えない。選択した候補だけを子として原子的・idempotentに保存し、残りは破棄する。途中で保存を停止した場合は保存済みの印を保持し、再試行で二重保存しない。停止／closeは所有Taskと遅い応答の終了を待つ。採用後と再表示後のDDL変更も、新しい保存childを作る。

配置は親の保存DDL、定義・lock・配色・タッチを保持し、新しい配置seedで共通coreから描く。dialogの描画model指定は構造化側にだけ適用し、親の読み取りmodelを保持する。DDL／配置のdialogでmodelを確定すると設定の`stage2Model`へ保存し、`stage1Model`は保持する。

読み取りと言葉によるタッチの推敲は2026-10-14に削除した。保存済みの辺・語句・interpretation_seed・数値seedは旧記録として保持し、再演では保存したrender_seedを使う。

「てざわりを変える」は旧タッチ推敲とは別の独立操作として、作品編集メニューの色カタログの次に置く。ラジオは「すべての文を同じ筆記具にする」（既定）／「文ごとに違う筆記具にする」。開いただけでは描かず、「4案を作る」を押したときだけ選んだ方式で4案を描く。再び押すと並んでいる案と選択を破棄し、新しい4案に置き換える。全文の案名は筆記具、文ごとの案名は「文ごと N」で、1から数える文番号と元→新の筆記具を示す。替えられる文と書き換えは保存作品の変形を扱う共有coreの `tool_plan`・`tool_render` に任せる。保存済みScoreのsource_instruction owner.instruction_indexに対応する命令のweightのみ替え、親の配置・色・支持体・用紙・seed・wild・描画上限を保ち、LLMを呼ばない。候補の指示書と保存document.sourceもcoreの読み戻せた書き換え結果にそろえる。明示採用だけをtool_changeの子として保存し、付記にtool_mode／tools／changesを記録する。系譜の札は「てざわり」／Touches。保存・破棄・未保存のまま閉じない約束は他の比較と同じで、制作欄のdraftを読まない。

新しい変奏は共通coreとHost入口で退役しており、生成・採用・助言の選択肢を用意しない。過去に保存されたvariation amplitude／seed、Score・SVGと系譜は読み出せる。旧記録を新しい操作や別の推敲要素へ変換しない。

catalog／model比較は開始時の作品・Score・設定を固定する。候補は採用前に通常履歴／系譜へ保存せず、選択した候補だけをidempotentに保存する。model比較は使用中の登録LLMを最大4件選び、catalog比較は元を除くcatalog候補を使う。Swiftでは逐次生成する。停止とdialogのcloseは処理の終了を待ち、遅れて届いた候補を混入させない。

model助言と奥書は通常生成と同じprovider transportを使う。補助のテキスト要求も描画と同じrate予算を使い、GeminiのcountTokens、精算と429後の待ちを行う。同時数の待ち合わせには通さず、ChatGPTプランは予算の対象外とする。random／Vision推敲と自動推敲は2026-11-13までに廃止した。前の自動推敲の子のedgeに残る`autonomous_refine_mode`・`vision_*`・`ai_move`は読むだけで、書き換えない。奥書は生成した原文を成功時にimmutable recordとして追記し、既存本文を上書きしない。旧採用本文は互換読取を保持し、DB backupへ含める。

batchは空行を除く最大1000入力を受け、元の行番号とmodel、provider、定義、seed等を開始時に固定する。一巡後の失敗行だけを既定0／最大5回再実行する。明示した再開でも固定条件を保持する。再起動時に実行結果が不明な行は利用者の再試行／省略選択を待ち、自動再送しない。demoは開始時の設定を固定し、生成記述と作品を表示する。履歴保存は既定で無効、間隔1〜3600秒、実行時間60〜86400秒。間隔はiteration開始から測り、満了は次の開始を止める。停止は実行と保存結果の終了を待つ。

### 辞書・表示・接続設定

日本語はServerと同じSudachi small辞書、英語は同じCMUdictの読みを使用し、Rustの薄い境界で音数・音節を数える。辞書・設定・license・hashを[resource manifest](scripts/description-meter-resources.json)で固定し、build時に生成する。Python runtimeはアプリへ含めない。4000文字までの判定を300ms debounceし、未読語の頻度・日時・文脈をSQLiteへ保存する。判定を無効にした場合は文字数／行数を表示する。

日本語／英語、theme、5段階にsnapする文字倍率slider、full／simple／customの7項目、標準／詳細設定、caption、履歴情報最大3項目、tooltip、mascot、画像／card clipboard、描画制限、export template／保存先をlocal設定とする。clipboard高さは256〜4096px・64px刻み。複数APIサービスの設定、入口別の描画model、明示したmodel一覧取得とRPM／入力TPM／RPDを提供する。通常設定は隣接JSON、API keyはKeychainであり、接続設定を保存するだけでは生成しない。

通常APIのrate制限は[製品仕様](../SPEC.ja.md)とServerの共有描画pipelineへ従う。同じservice IDの写生文、解釈、辞書選択、構図、補完と各再試行を集計し、送信前に作品DBのSQLite transactionで要求数・入力token予算を予約する。複数Host・接続・processからの要求も同じDBの状態を使い、待機中はtransactionを保持しない。旧`provider-usage.json`からの取り込みは終了し、DBに残る取り込み済みの記録は引き続き読む。読めない状態や保存失敗は送信前に拒否する。

RPM／入力TPMは62秒windowで設定値の90%を使用し、正の小さい設定は最低1とする。Geminiはsystem／本文／schemaを含むcountTokensに10%の余裕を加え、他方式は実際の送信JSONのUTF-8 byte数に128を加えた保守的な予算を用いる。成功時は実入力usageで精算し、入力usageや送信状態が不明な場合は入力TPMが有効なときだけ予約を保って62秒待つ。日次要求数は既知429と再試行も含み、GeminiはAmerica/Los_Angeles、他方式はUTCの午前0時に切り替える。429は62秒、Retry-Afterの秒数／HTTP日時、Gemini RetryInfoの最大値を待ち、既存の待機期限を短縮しない。待機は共通coreが定めた有限の試行期限へ含め、Host独自の再試行を追加しない。

これらの計算は共有 core の provider admission を使い、予約の判断と状態更新は既存 SQLite transaction 内で行う。保存状態と旧 JSON の取込記録は保ち、待機・期限・HTTP は Swift が扱う。Gemini の大きな countTokens は整数を丸めず上限判定へ渡す。429 の本文は UTF-8・UTF-16・UTF-32 を共通 core が読み、読めない RetryInfo の値では後続の値を使わない。

設定値は0〜1,000,000,000の整数で、0は上限なし。rate設定全体がない標準`gemini` serviceは30／16,000／14,400を使い、他serviceは0を使う。既存のrate設定objectで個々の値が欠落している場合は、従来の「0＝上限なし」を保持する。設定画面は3値と隣接する説明buttonを表示し、0を明示保存できる。

自動backupは既定で無効であり、アプリ起動中に生成・復元・自動実行の終了を待つ。検証済みbackupの成功後にmanifestを確定し、アプリ自身が記録した世代だけを削除する。手動backupを自動世代管理へ含めない。任意の生成結果logは実際に保存した作品だけを記録し、古い作品を開くだけでは作らない。

記述からの描画は言葉で読み指示書を書く方法を既定とし、写生と構図を選べる。従来の型で描く方法も選べ、作品に描き方と読みの記録を保持する。

### Personal ChatGPT

新規接続・再認証・同意の更新に成功した後、モデル一覧を一度更新して描画のモデル選びに反映する。一覧取得に失敗しても接続の成功は保ち、取得の失敗を表示する。設定を開いただけでは一覧を取得しない。



ChatGPT プランの公開と認証の判断は共有 core を使い、モデル評価、認可、戻り、claim、署名鍵の選択、token の期限と quota の状態を扱う。暗号署名の検証、端末の保存と HTTP は Swift に残す。再認証では既存の暗号化された登録と公開の選択を保持する。

戻りの対象と使用済みの判定、同時の認可試行、前の登録、操作の用途、公開入力、登録削除も共有 core の `model_catalog` に従う。戻りの対象や state が不正なら HTTP 400 を返して listener は待ち続け、state が正しく一度使用済みにした後の失敗は試みを終える。登録削除は接続解除後も signed out の登録だけを消し、別の接続済み登録は保持する。



Personal ChatGPTは通常のAPI key接続と別に扱い、既定は無効とする。利用者が明示して有効化・接続し、公開したmodelを描画modelとして選ぶ。指示書を書く送信と補完は同じ描画modelを使用する。本人の接続を複数保存しても、作品DBは一つのローカルlibraryであり、multi-user機能を追加しない。

設定の導線はServer／Webに合わせる（2026-10-12）。ChatGPTプランの設定は接続だけを扱い（有効化、接続・再認証・同意の更新・選択・接続解除・利用枠の後の再試行、利用状況）、選択中の登録が接続済みでプラン利用の許可があれば、案内と「モデル設定を開く」を出す。modelは「モデル」設定の「ChatGPTプラン」で選ぶ。開くだけでは外部取得せず保存済みの一覧を読み、「モデル一覧を更新」で取得し、チェックしたmodelを登録ごとの公開として保存する。一覧にないmodelと選択中でない登録への保存は拒否し、同じ本人の再認証は公開を保つ。公開したmodelだけが、描画のモデル選択・比較・描画の既定値の候補に「ChatGPTプラン」として出る（予約provider `chatgpt`のmodelsへ写す。名前・rate・URL・API keyの設定は無い）。描画の要求は、一覧にあって公開したmodelだけを送り、ほかは要求を送らず`chatgpt_model_not_offered`で止める。既存の接続でも公開を一度保存する。

ChatGPT の公開画面はすべて／使用中／不使用で絞り込む。描画にも画像にも同じ公開一覧を使う。送信前と奥書のキャッシュ利用前に固定した登録での公開を確かめ、公開されていない場合は `chatgpt_model_not_offered` で止める。奥書のキャッシュは登録ごとに分ける。画像は Responses へ `input_text` と `input_image`（data URL）で送り、tools・温度・出力上限を付けない。完了した assistant の `output_text` だけをつなぎ、UTF-8 で 512 KiB まで受け取る。

本人認証は127.0.0.1の一時listenerと`/auth/callback`、state／nonce／PKCE、発行済みclient ID、検証したidentityと許可scopeを使用する。資格情報は最大1MiBのAES-GCM暗号化vaultへ原子的に保存し、device-localの32byte keyをKeychainへ置く。平文token fallbackを持たず、SQLite backupに資格情報を含めない。初期無効状態で認証や推論を開始しない。

開始時にprofile ID／generationを固定し、queued要求やbatch／demoの再開で接続を付け替えない。接続解除・切替・quota後は古いrefreshや遅延応答を採用せず、別providerへ暗黙に切り替えない。共有Rustの記述解釈、写生、自動配色、構図の読み、DDL補完と、Vision推敲・奥書をResponses／SSEへ接続する。要求本文、SSEの読み、失敗の分類、モデル一覧の読みは共有coreの`provider_wire`が行う（2026-10-17）。demo用記述とmodel検査はこの接続では未対応として表示する。実本人OAuth、model取得、推論の受入はoffline確認と分ける。

ChatGPT プランの操作判定が共有 core に揃い、言葉で描く4操作と画像から描く3操作も送信できる。画像の操作は 公開したモデルを使い、画像を含む要求本文をモデル一覧取得や token 更新より先に検査する。画像を含む送信の生の記録は残さない。

### 保存作品の書出しとnative raster

[InkuExport](Packages/InkuExport/Package.swift)はDisplay／Editable／Compat／Live SVG、PNG、定義付きDDL、共有card、review／AI contact sheet、APNG／GIFを扱う。Displayは保存canonical SVGを再描画せず、保存時の記述（`sourceText`、nil時は`input`）をXML escapeして最初のSVG開始tag直後へ`<desc>`として追加する。空の記述は保持し、既存の`<desc>`と保存canonical SVGは変更しない。ほかのSVGは保存Scoreと固定contextを共通coreへ渡す。PNGはY軸1080／2160／4320、custom 64〜12000pxと用紙比率を保持する。大きい画像は元のsceneを用いるregion rasterで分割し、filter／clipを落とさない。静止画は144,000,000pixel、animationは合計600,000,000pixelを上限とし、取消し後の結果を公開しない。

1作品のAPNG／GIFは保存条件からDDLの行ごとに再描画し、完成画から始める。DDLの併記、間隔、繰り返し方と高さを選べる。保存画との差や描けなかった指示は書き出し画面に知らせる。複数作品は従来どおり作品間を切り替える。

1作品の行ごとのアニメーションは、Serverの`_layer_max_frames`と同じ式（`AnimationEncoder.layerMaxFrames`：用紙の幅は切り捨て・高さは切り上げで書き出しの高さに合わせた幅、`上限 ÷ (幅 × 高さ)`、reverseは÷2・ほかは−1、最小1）で入るフレームの数を求めてcoreの`max_frames`に渡し、coreが`too_many_frames`で断ったら描く前に画素の上限の文で断る（2026-12-11）。描いた後の上限の確かめも残す。

単作品animationのlayer進行／restart・reverse・once、複数作品のcut・crossfade・fade_white・slide、保存日時順と明示系譜path順を区別する。日本語文字はServerと同じNoto Serif JPをlicenseと共に同梱する。保存先folderのbookmarkとPNG templateを保持し、複数出力は新規folderへ保存する。Finder表示とOS共有へ接続する。

書出し対象は開いている画面で決める。制作は表示中の保存作品、libraryはcheckboxの選択作品（未選択なら表示作品）、系譜はfocusへ至るpathをsnapshotとして渡す。別画面のcheckboxを制作や系譜の対象へ混ぜない。未保存previewは保存作品の書出しへ含めない。書出しdialogもDDL作品の表示名をlibraryと揃える。

共通rasterにimmutableなprepared sceneを追加し、SVG parse結果を解像度間とexport tile間で再利用する。native rendererはscene推定cost16MiB／8件、image64MiB／256件を上限とし、保存SVGや画材効果を変更しない。表示はRetina scale、120ms resize debounce、要求寸法の8Mpixel枠に合わせる。限定したRelease計測では6000 pathの4解像度で準備時間込み約20%短縮し、pencilの重いfilterは改善が小さかった。全作品・全処理の同じ改善率を保証しない。

質感filterの共有worker poolはmacOSで最大4、他OSで最大2とし、利用可能なCPU並列数へ制限する。Androidの逐次実行、並列化の閾値、axis table上限と描画計算順を保持する。Apple Siliconの公開pencil一例を4320²・2048側・9tileで描く限定Release計測では、warm2回の平均が約3.75秒から約3.04秒へ19%短縮し、全tileを固定順に連結したraw pixel digestが一致した。独立したupstreamとの並列region1caseも全pixel一致。全作品の同率改善、実画面のp95、app全体memory、Intel実機の最適値を保証するものではない。[resvg改修記録](../core/vendor/resvg/INKU_PATCHES.md)に条件と再現入口を記す。

### 確認範囲

実coreと一時DBによるauthoring、比較候補の明示保存／取消し、batchの固定条件と不明行、保存pluginの固定、prepared scene／image cacheの限定確認は成功した。辞書、library、SQLite移行・backup、exportとtileの境界も具体的な失敗に対応する確認で扱った。Personal接続のidentity、SSE、loopback、refresh取消し・quota・model解決はsynthetic署名とmock transportで確認し、実本人認証へ読み替えない。

更新したunsigned Universal appは両CPUでlinkし、最低OS14を保持した。Apple Silicon／macOS27.0.1の一時DBでDDL生成、編集child、libraryのcomment／star、trash／復元、restart後の保持、日英切替、親子の系譜と全体表示、Stringの正しい改訂番号、複数選択2作品のPNG2160書出しを実画面で確認した。出力2fileは両方2160×2160で、画像の質感も視覚確認した。起動時のページサイズ再帰、シートの空選択、Foundationの保存option組合せによる終了を修正した。作者の通常利用、他exportのnative・性能、実provider／OAuth、Intel／macOS14実機、署名・配布、iOS app／cameraの受入は残る。

追加の限定確認では、制作で選んだmodelが実際のrequest両段へ反映され、保存default・開始済みtemplateが変わらず、provider呼出し0件であることを確認した。SQLiteの世代projectionはroot・child・欠落・削除祖先の1件を確認した。nativeでは1320×880と標準tileの1281×733で固定生成button・canvas・履歴、世代1／2、設定／移動／新規／読込取消し、model設定categoryへの導線、系譜focusと表示作品の分離、library2件と制作1件の書出し対象を確認した。小さい幅の全配置、VoiceOver、作者のデザイン受入をこの代表確認へ読み替えない。

保存作品編集の限定mock／共通core確認では、live executionのない親の再表示、固定した保存条件・plugin lockと次のmodel、写生の生成し直し、child保存後のDDL authority、停止後の遅い応答拒否を確認した。nativeでは記述／写生dialogのdraft取消し、色カタログの取消しと次の条件への確定、日英の色名とHEX、標準panelから単一DDLを読み込む操作を確認した。親cardをscroll領域へ移した後は、同じ親の記述→取消し→写生→取消し→記述で画像・記述と元draftを確認し、history・系譜全行は不変だった。Finder dropは操作ツールでは成立しなかったが、その後、作者が最新Release Universalアプリの制作画面へ単一DDLファイルをdropし、入力が `place one green square at center.` に変わったことを確認した。画面の読取確認でも期待DDLと「DDLを読み込みました。」の通知を確認し、隔離DBのhistory・系譜node・edgeの行数は読込前の2・2・1を保持した。生成前の単一DDL読込についてFinderからの実操作を受入済みとする。実providerの編集生成は未受入である。

描画要素の限定mock／共通core確認は、2^53を超える語句seed、seed0の配置fallback、保存Score／色／DDLとprovider0件、固定4案、現行変奏の同一性、読み取りmodel、採用前の通常履歴保持、二重採用・再表示後のDDL child、編集edge補助項目と旧Codable、停止の遅い応答を確認した。Rustの語句seedと新しいPyO3から実Server helperへの限定確認も成功した。Debug Universal appの一時DBでは、タッチ1案のseed表示と破棄、配置4案から選択2案だけの保存（通常履歴2件から4件）、640px幅の比較画面、候補への自動scroll、変奏の「動いたもの: なし」、閉じた後に準備中表示が残らないことを確認した。実provider・全幅・VoiceOver・作者受入は別の確認である。

追加の`--replay-comparison-only`は実Rust・一時SQLite・provider0件で、保存／現行SVG・版、seedの優先順と暫定0、未設定composition、履歴・系譜・表示・execution不変、古い親／tokenと停止後の応答拒否を確認した。当時の`--auxiliary-provenance-only`（現在は退役）は実Rustとmockで、2世代のVision来歴、randomへの古い助言混入防止、親子・中間作品・固定条件と呼出し予算を確認した。Release Universalのnative画面では制作と系譜の保存情報から比較を開き、狭い画面で両画像と版をscrollして確認した。close後もhistory2件・節点2件・edge1件・execution2件の全行が一致した。

Rust 1.95のmacOS host proc-macro stripによるLINKEDIT alignment失敗は、release buildのhost build dependencyだけ`strip="none"`へ変更して回避した。target archiveの最適化とstrip設定は保持し、最新Mac coreとunsigned Release Universal appの両CPU buildが成功した。最低OS14を保持する。これはIntel実機、macOS14実機、最新iOS artifactやRelease性能の受入ではない。

追加の`--provider-progress-only`は実Rustとmockで最初の失敗後の1回の再試行、固定model・段階／試行時計・未記録usage、完了／停止の時間確定、比較callback・終了待ち・古いtoken拒否と表示解除を確認した。`--model-guidance-only`は一時DBとprovider0件でServerの段階別評価、共通評価、日英comment、速度の公開範囲、未登録境界、両画面のIDと選択・保存default・既存snapshot保持を確認した。更新したRelease Universalの隔離画面では制作と設定の評価5／2・両段2、登録資料と未取得の接続先情報、loopback模擬providerの429後の再試行2／4と経過表示を確認した。停止後に時計が確定し、新規で状態cardが消え、history2件・節点2件・edge1件の全行が一致した。これは実providerの性能・model取得・推論や全幅の受入ではない。

構図のhost確認は実Rust／mock／一時DBでStage 1から構図・保存への接続、modelと上限、schemaの`propertyOrdering`、有限retry／fallback、欠落／`read:false`設定と保存Score再生の保持を確認した。最終Personal ChatGPT guardは非UUIDのfixtureを修正し、`--composition-personal-plan-gate-only`だけで未接続の拒否、action identity保持とHTTP／credential呼出し0件を確認した。`--composition-progress-only`は段階切替、構図の再試行、日英表示、prompt履歴からの除外と停止後の遅延応答拒否を確認した。更新したRelease Universalの別隔離画面ではloopback mockの2要求で構図の応答待ち・完了、固定model、構図印と明示した場所を含むDDL、作品と履歴への保存を確認した。historyとnodeは2件から3件へ、edgeは1件のままで、既存全行と既存execution2件を保持した。この構図接続確認の時点では、実ChatGPT／API providerの受入と段階別usage／raw SSE保存は未完了だった。

追加の`--provider-observation-only`は実Rust・mock・一時SQLiteで下絵／構図の別time・実usageと明示0、作品保存・Host再作成／再表示、rawを持たない通常metric、旧optional欠落の読出し、保存Scoreの再演奏／再現比較で新provider要求がないことを確認した。送信前CAS失敗はHTTP0／retryなし／restore時の自動再送なしで、開発者モード外の明示要求もtransport前に拒否した。通信側は限定XCTest1件で通常JSONとPersonalの完了SSE、実schema／上限／identity、既知credentialのescapeを含む除去、送信前保存失敗と途中SSEのstatus／受信prefixを確認した。記録確定時のSwift排他アクセス衝突を修正し、同じ1件が成功した。64MiB超過の実行確認や実provider／OAuthの受入は含まない。

更新したunsigned Release Universalの別隔離アプリでは、loopbackの下絵266ms／usage11・7、構図757ms／usage13・0を独立表示し、開発者欄の2件の通信記録と構図応答本文を読めた。「新規」で進行表示を解除し、保存作品の再表示で同じ実測値を保持した。history／node／executionは3件から4件、edgeは1件のままで、既存全行が一致した。元の作者手動drop用アプリとFinderは保持した。両CPU build・最低OS14を確認したが、Intel／macOS14実機・全幅・VoiceOver・作者の通常利用の受入は別である。

送信予算の限定XCTest1件は模擬HTTP・時計・一時SQLiteで成功した。既知schema2の作品保持とv3移行、別接続の最終枠の排他予約、62秒／90%・Gemini入力計測と精算、unknown usage、429・日次、旧JSONの一度限りの取込と旧backup復元時の予算保持を確認した。入力超過・期限・破損記録・書込失敗の代表ケースは生成HTTPを出さない。論理保存契約v2とSwift物理schema3／10tableの照合も成功し、既存9tableの定義を保った。

更新したunsigned Release Universalの隔離画面（1320×880）でGeminiの未設定時の30／16,000／14,400、独立した説明buttonとpopover／Escape、明示0の保存・設定再表示と負値の拒否を確認した。負値の保存試行は設定JSONを変更せず、作品4件・node4件・edge1件・execution4件・ACK8件を含む既存全行を保持した。送信予算tableは0行で、新しい生成や一覧取得を要求しなかった。両CPU・最低macOS14を保持し、実providerの利用枠・Intel／macOS14実機・全幅・VoiceOver・作者の受入は未確認である。

## 2026-10-02 macOS向けの共有Rust・standalone基盤（当時の記録）

以下は初期実装時点の記録であり、現在の接続機能は上の日付付き節を優先する。

### 対象と実装段階

最低OSはmacOS 15／iOS 18とする。SDKの版と最低OSは別に管理する。画面の部品はMacとiOSで同じコードにする。SwiftUIで今の振る舞いを作れない部品（記述・DDLの入力欄、吹き出し、検索欄、作品の押しの見分け、ホイールの拡大、3Dの表示、こちらで書く保存の窓、拡大窓のGPUの別プロセス）は`apple/Sources/InkuUI/Platform/macOS`と`Platform/iOS`に同じ名前で置き、画面のコードからは同じ名前で呼ぶ。ファイルを開く窓と3DのPNG・GLBの保存はSwiftUIの`fileImporter`・`fileExporter`で、主の窓とシートの根に1つずつ置く（`inkuFileDialogs`）。InkuUIはiOSシミュレータ向けにcompileできる。macOSのarm64／x86_64 Universal appを先にフル機能へ進め、その後iPad／iPhoneへ展開する。現在はM1のSwift／Rust接続、M2のstandalone host／SQLite保存境界と初期macOS UIを実装した段階で、M3のフル機能UIは未完了である。

Appleクライアントは単一利用者のローカルappであり、Serverの認証・管理・複数利用者機能を持ち込まない。実行時にinku ServerやPython runtimeは不要である。cameraは今後のiOS側の機能とし、macOSには設けない。iOS appとcamera自体は未実装である。

### packageと責務

| 部分 | 責務 |
| --- | --- |
| [InkuCore](Packages/InkuCore/Package.swift) | 同じcheckoutのRust coreをUniFFIで呼ぶowned `Data` API、version report、共通registry、compile／step／render／rasterの境界。 |
| [InkuHost](Packages/InkuHost/Package.swift) | provider transport、Keychain、provider設定、execution actor、coreが要求したeffectの実行。 |
| [InkuPersistence](Packages/InkuPersistence/Package.swift) | GRDB／SQLiteによる作品・系譜・execution／ACK／snapshot保存、CAS、manual backup／restore。 |
| [InkuUI](Package.swift) | native画面、app model、OS file panel／clipboard、表示用image cache。 |

UniFFI bindingは固定したCargo依存と同じRust archiveのmetadataから生成し、handwritten Swiftでunsafe FFIを追加しない。Rustの入力エラーとpanicは公開境界で封止する。DDLのcompile、保存Scoreの再描画、canvas／color registryは既存の共通facadeを使用する。巨大なpixel bufferをJSONやbase64のpayloadへ変換しない。

build用のdefault設定とcolor catalogはServer sourceから生成する。Macro定義・plugin等の全resource接続はM3で残る。生成処理に使うPythonは開発時だけの依存であり、appに組み込まない。固定依存とgeneratorの手順は[build手順](README.ja.md)および各package／`core/Cargo.lock`を参照する。

### execution、provider、取消

[PipelineHost](Packages/InkuHost/Sources/InkuHost/PipelineHost.swift)はexecutionごとのdriverでcore状態変更と保存を直列化する。prompt、schema、retryの判断、documentとauthoring authorityの意味はcoreに置き、Swiftは要求されたtransportや保存effectを実行する。coreのsnapshotはopaqueなowned bytesとして保存する。

provider adapterはOpenAI互換、MLXのAPI profile、Anthropic、Geminiを扱う。現在の設定画面は一つの接続先とStage1／Stage2共通のmodelを保存する。通常設定はDB隣の`providers.json`、API keyは独立したKeychain itemに保持する。接続設定の保存だけではLLM requestを送らない。実providerへの送信とmodelごとの受入は別の確認である。

provider requestの開始前にpending claimを保存し、旧responseが取消後の新しい状態へ適用されることを防ぐ。取消はtransport taskと共通coreのcancelへ伝え、app modelは停止が終わるまで新しい生成を開始しない。SwiftのJSON境界は整数の字面を保持し、UInt64のseedを`Double`経由で丸めない。

保存executionのrestoreは読出しだけを行い、中断したprovider requestを自動再送しない。明示resume APIはcoreの次の動作に従い、送信印の無いprovider作業は送る。旧保存でも`pendingProviderAction`が無ければ印なしとして読む。pending provider claimがあるexecutionはresumeを拒否する。この復旧APIの利用者向けUIは未接続である。

### 保存、読出し、保存Scoreの再演奏

保存の意味は[共通保存契約](../persistence/README.ja.md)、[contract.json](../persistence/contract.json)、[論理projection v2](../persistence/reference/logical-projection-v2.sql)に従う。Swiftの物理schemaは独立しており、現行は v19 である。[bundled SQL の v1 土台](Packages/InkuPersistence/Sources/InkuPersistence/Resources/schema-v1.sql)と順次 migration、[schema export](../persistence/reference/swift-schema-v19.json)、[record mapping](Packages/InkuPersistence/Sources/InkuPersistence/Records.swift)を参照する。物理schemaの版をportable契約や他hostのschema版と同一視しない。

保存・表示・編集・再演奏の指示書本文は`ddl`だけとする。optionalな`ddl_source_origin`は旧本文を採用した由来であり、第二の本文やauthorityではない。NULLと空文字、未知のstate／fallbackやJSON項目、元の改行と空白を保持する。`source_text`がNULLの作品は表示時に`input`へfallbackできるが、保存値を変更しない。seedは十進TEXT、`at`はUnix epoch millisecondsで保持する。

一つの`InkuDatabase` actorとGRDB `DatabaseQueue`がwriterを所有する。既存DBはwriterを開く前に読み取り専用でschemaを照合し、未知・将来・部分schemaを拒否する。起動で行う検査はschemaの照合だけで、全行の検査（integrity_check・foreign_key_check・全作品の検証）は、起動の後に別の読み取り専用接続で短い読みに区切って裏で行う。backup・復元・移行の時は従来どおり全部を検査する。裏の検査が壊れを見つけても描画と保存は止めず、画面の誤りの欄に知らせる。新規DBだけを現行schemaで作り、destructive fallbackを設けない。Server／AndroidのDBを直接開いたり、macOS／iOS間でlive DBを共有したりしない。

作品・lineage node・任意edgeは一つのtransactionで保存する。history主キー衝突を拒否し、render hashは非uniqueとする。`commitEffect`は次snapshot／保存revision、ACK、任意作品・系譜を原子的に確定し、成功ACKをDB commit後に返す。同一effectの同一内容の再試行は保存を重複させず、異なる内容や古い保存revisionはconflictとして拒否する。保存revisionとdocument authorityのrevisionを混同しない。

DB v9 は effect ごとの snapshot と保存 payload の全文を SHA-256 digest に置き換え、ACK と revision を保つ。再試行は digest と ACK を照合する。移行時、保存記録が一つもない失敗・停止した実行の snapshot と描画ログは削除する。v9 未満の DB は開かず、backup も復元できない。VACUUM は transaction 外で一度だけ行い、空き容量が不足すれば状態に表示して次回起動時に再試行する。

v9 以上の DB を移行する前に検査済み backup を1本作り、成功後は新しい命名の backup と移行報告を最新の1組だけ残す。失敗した移行の backup と報告は消し、以前の命名で保存された backup と報告には触れない。

保存作品の選択・再読出しは保存DDL、Score、canonical SVGをそのまま使い、compileや描画を起動しない。明示的な再演奏は保存Scoreと保存時のpolicy／clip／optionsを検証して共通`renderSaved`を呼び、新しい作品と系譜childを保存する。元の作品は書き換えず、描画contextが欠けている作品へ推測したpolicyを補わない。現在のUIは保存optionsのまま再演奏する。

### backupとrestore

DB v11 は実行の最終書込時刻を記録する。未保存の案を手放した時と作品を完全削除した時に、保存や実行中の参照、保存後に進んだ版を保護して実行と ACK を片付ける。1 つの実行が保存した作品を別々に消す時は、残る作品のために実行を残し、消した作品の保存の ACK は中身を `text_sha256`（実行の ID・記述・指示書の文を合わせた SHA-256）だけにし、行と版と digest を残す。指示書の無い作品では `{}` にする。最後の作品を消す時に、次のどれかに当たれば実行ごと消す（2026-12-25）。(1) その実行の全ての保存の ACK の最大の版と実行の版が同じ。(2) `savedWorkID` があり、指示書の確定の返事を待っていない（補完の失敗・見送り・承認待ち）。(3) phase が `cancelled` で、実行の記述と指示書の文から作った `text_sha256` が、保存の ACK のどれかと同じ。ただし、最後に確定へ送った指示書が今の文書と違えば残す。(3) は消す順によらない。起動時（`cleanUpAfterDeletedWorks`、2026-12-25）は、保存した作品が消えている実行だけを探し、消した作品の ACK を同じ形に空にして、同じ判定を掛ける。前の版が残した ACK には記述が無いので、最初の指示書の後に指示書を書かせる送信が一度も無い実行だけ、実行の記述から `text_sha256` を作る。それ以外は `{}` にする。絵が大きすぎて描き直せなかった記録（`inku.swift-svg-failure.v1`）も消す。使用中の実行、起動後に書いた物、作品を一度も保存していない実行、読めない記録には触れない。残っている作品を指す記録があれば、その作品の ID の形によらず実行を残す。1 実行ずつ短く書き、DB の全行の検査より前に走る。候補を採用した保存の ACK は、作品の ID が指す番号で書く。前に別の番号で書かれた ACK は、起動時に番号を直す（`renumberAdoptedSaves`）。直すのは、作品を指す記録が 1 つだけで、記録の指示書が作品の指示書とバイトで同じ時に限る。歳時記 v5 への移行は別の番号の記録を見つけられず、作品の指示書だけを書き換えたので、文が変わった作品の記録は番号を直さない（直すと `ddl_mismatch` で情報と音を読めない）。その作品は条件なしの作品として読み、完全に削除した時は `work_id` で記録を探して空にする。空の ACK は、同じ保存の再試行には答え、どの作品の記録としても読まない。検証済みバックアップ後の片付けは既定で有効、猶予は 7 日（1〜365 日）で、バックアップ内の全行と照合する。復元前の安全バックアップでは片付けない。

manual backupはSQLite Backup APIでWALを含む整合snapshotを作り、schema／integrity／保存値を検証した単一SQLiteファイルを新規保存先へ公開する。既存backupを上書きしない。DB本体だけのfile copyをbackupとしない。

restoreは生成中のUIから開始できず、hostの実行を停止してから行う。原backupを読み取り専用に保ち、隔離snapshotを検証してBackup APIでactive DBを置き換える。成功後はapp modelのexecutionと選択・表示をresetし、作品を再読出しする。Contentの復元revisionでlibrary previewを閉じ、demo／batchの観測作品、制作・プレゼンテーションの一時snapshotを破棄し、library状態・世代一覧・選択位置を復元DBから読み直す。DB backupには作品・系譜・execution／snapshot／ACKが入り、隣接provider JSONとKeychain credentialは含まれない。

自動backup世代管理は上記の端末保守機能で扱う。FTS、旧Server／Android DBや旧JSONのimportは未実装である。固定Unicode空白集合による旧本文選択helperは、import機能の完成を意味しない。

### rasterとnative表示

[共通raster crate](../core/crates/inku-svg-raster/Cargo.toml)でSVGを描画し、幅・高さ・stride・pixel formatを伴うpremultiplied RGBA8をcore所有の`DisplayImage`で返す。Swiftの`RasterImage.makeCGImage()`は画素をコピーせずsRGBの`CGImage`を作り、providerがcoreの画像を最後のimageの解放まで保持する。`byteCount`はコピーせずバイト数を返す。検査用の`pixels`は呼ばれた時にだけ`Data`へコピーし、製品の表示経路では使わない。表示経路でfilterや画材効果を省略しない。rasterは共通のSVGサイズ・寸法・pixel数制限に従い、外部networkやfilesystemからresourceを補わない。

[ArtworkRenderer](Sources/InkuUI/ArtworkRenderer.swift) actorはSVG digest、raster API版、要求寸法と色空間をkeyとする上限付きcacheを持つ。歳時記のプレビューは必要な表示時にrasterを要求する。作品域は2026-10-06から`DisplayRenderer`（Skia）で描き、サムネイルは同日から焼いて持つPNGを読む（上の日付付きの節）。現行PNG書出しは保存SVGを高さ1024でraster化し、SVG書出しは保存canonical SVGをそのまま出力する。custom寸法・animated exportなどの全export仕様を実装済みとはしない。

### 初期macOS UIと未接続項目

`NavigationSplitView`のrailに作成、ライブラリ、系譜、設定を置く。作成画面は記述／直接DDL、言語、共通catalog／canvas、seed、「筆致制限を外す」設定をapp modelへbindする。初期入力はmodel未接続でも試せる英語の直接DDLである。生成・取消、保存作品の選択と再演奏、read-onlyのDDL／Score、canvasの拡大・移動、最近の作品、library内検索、provider設定、SVG／PNG書出し、画像コピー、manual backup／restoreを接続している。

libraryと最近の作品は通常表示の非trash作品を扱い、処理中の選択を無効化する。検索は読出した作品内のローカル検索であり、DB全件のFTS／pagination UIではない。本文が空の作品は表示名を「無題」とし、保存本文を補わない。

M3で残る機能は系譜graph、favorite／trash操作、plugin／model助言dialog、batch／demo、custom・animated exportと共有cardなどである。系譜画面は未接続であることを明示し、未実装機能を成功した操作として見せない。iPad／iPhone app、camera、share、端末上のlifecycleと実機受入も今後の範囲である。

### buildと確認の境界

clean cloneの必要tool、固定依存、resource生成、generator、artifact、実行手順は[README.ja.md](README.ja.md)を参照する。[build-macos.sh](scripts/build-macos.sh)は既定でrelease RustとRelease appを作り、明示指定でdebugを選べる。[project.yml](project.yml)から生成したXcode projectをgeneric Mac destination、両architecture、`ONLY_ACTIVE_ARCH=NO`でbuildする。ローカルunsigned buildであり、署名、notarization、配布は別作業とする。生成binding、XCFramework、resource、project、build出力は再生成する成果物である。

Mac arm64／x86_64 Rust artifactとSwift link、Universal macOS appのbuildを限定して確認した。Apple Silicon上では直接DDLからのScore／SVG生成、SQLite保存とapp model再作成後の読出し、owned rasterのnative表示、保存canonical SVGの書出しが成立した。初期native画面でも生成画像・最近のthumbnail、library選択、保存Scoreの再演奏による新しい履歴を確認した。UInt64 seedの保持、pixel所有、入力エラー、保存境界は具体的な失敗に対応する小さい確認で扱う。

iOS device／simulatorのRust artifact生成は確認したが、iOS appのbuild・署名・実機受入は完了していない。Intel実機での起動・性能、実provider送信、作者による通常操作とフル機能の受入は別の確認である。CLI確認、Universal build、native画面確認、実機受入を互いの代用とせず、変更が防ぐ具体的な失敗に必要な確認を選ぶ。

隔離した試行はappの`--database`引数で一時DBを選べる。これはDBと隣接provider JSONの保存先を変え、Keychainの保存先は変えない。通常利用と隔離試行の具体的なcommandはREADMEに集約する。
