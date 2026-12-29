## 初めての作品を描く

このページは、UI モードを{{ui:web:uiModeFull}}にした画面で説明する。左のレールの{{ui:web:uiModeLabel}}のボタン（横棒のアイコン）を押し、{{ui:web:uiModeFull}}を選ぶ。描画の設定は、どれも変えずに既定のまま描く。

初めの 1 枚は、次の文で描いてみる。

```text
真っ赤な紙の上に、白い折り鶴が一羽。影だけが、黒い三角である。
```

記述は短い文でよい。描きたいものを、見たままの言葉で書く。同じ文でも、描くたびに違う絵になる。

1. 入力の欄の{{ui:web:inputSectionLabel}}の右にある{{ui:web:clearInputBtn}}を押す。前の作品と記述が空になる。
2. {{ui:web:inputSectionLabel}}の欄に、上の文を入れる。{{ui:web:clearInputBtn}}の左の{{ui:web:examplesTitle}}から選んでもよい。上の文も、その中にある。選ぶと、新しい作品の記述に入る。
3. {{ui:web:submitBtn}}を押す。

{{capture:first-work-input}}

描いている間は、進み具合が出る。描き終わると、右の{{ui:web:tabCanvas}}のタブに作品が出る。作品は自動で保存され、画面の下の{{ui:web:historyTitle}}に並ぶ。

{{capture:first-work-result}}

> **ヒント**
> 作品を出したまま{{ui:web:submitBtn}}を押すと、その作品の子として描く。新しい作品を描くときは、先に{{ui:web:clearInputBtn}}を押す。

### 位置と向きを直す

{{ui:web:drawDefaultsRead}}の{{ui:web:drawDefaultsPlacement}}は、設定の{{ui:web:settingsNavDrawDefaults}}だけで選ぶ。記述と記述のバッチに、それぞれ{{ui:web:placementWords}}（初期値）か{{ui:web:placementNumbers}}を選べる。入力欄から子を描くときも今のタブの設定を使う。

指示書で点線の付いた言葉を押すと数字が開く。同じ言葉をもう一度押すと数字が畳まれる。{{ui:web:placementWordsTag}}と{{ui:web:placementEmpty}}の句だけを描くときに置く。{{ui:web:placementShow}}を点け、十字・枠・線を掴んで動かす。破線は控え、実線は今の位置を示す。回転の度を書いた文で、物が一つで中心が決まるときは、中心から短い線が伸びる。先の取っ手を回すと度が変わる。

保存した範囲に控えがあれば、引用符がなくても言葉だけを直すと描画モデルが数字を書き直す。承認は要らない。ほかに補完が必要な箇所があるときは、その案を承認してから位置を決めるので、送信は2回になる。数字を直した範囲や控えのない範囲は、その数字で描く。

{{ui:web:ddlNewButton}}でも、引用内の言葉に歳時記の色は付かず、括弧の数字は畳まれる。描くときに置く句があれば、編集欄の下に「LLM を呼びます」と件数が出る。

{{ui:web:placementMoved}}の札を押して{{ui:web:placementBind}}を押すと今の言葉と数字を結ぶ。{{ui:web:placementOff}}には{{ui:web:placementFit}}で送信せずに戻せる。札のない句は言葉か印を押して推敲を開く。全句の操作もここにある。{{ui:web:placementAgain}}は選んだ句か全ての句をモデルが読み直して子の作品を作る。

### 展示で見る

絵を画面いっぱいに出し、曲と一緒に見る。音が鳴る。

1. {{ui:web:tabCanvas}}のタブで、作品の右下の{{ui:web:museumLaunch}}のボタン（イーゼルのアイコン）を押す。
2. {{ui:web:museumOptions}}を押すと、{{ui:web:museumView}}を選べる。初めは{{ui:web:museumViewAuto}}で、作品に合う方になる。{{ui:web:museumViewSolid}}は、描いた形が立体になって動く。{{ui:web:museumViewSpace}}は、空や海や地面が後ろに広がり、その中に物が立つ。
3. {{ui:web:museumExit}}を押すと、元の画面に戻る。

{{ui:web:museumView}}は曲の途中でも替えられ、作品ごとにこのブラウザに残る。保存した作品は変わらない。

### 複数の記述をまとめて描く

1. {{ui:web:modeBatch}}タブを開き、{{ui:web:batchSourceText}}を選ぶ。
2. 1 行に 1 作品の記述を書く。作品数と文字数が出る。上限は改行や空白を含めて 20,000 文字。
3. 長い記述は{{ui:web:batchFilePick}}を押し、UTF-8（BOM あり・なし）か Shift_JIS の `.txt` を 1 つ選ぶ。空行と番号やコメントだけの行は飛ばす。上限は 10,000 作品、全体 2,000,000 文字、1 行 20,000 文字。
4. {{ui:web:batchNewRunBtn}}を押す。ファイルが 100 作品を超えるときは、作品数とモデル名を確認し、{{ui:web:batchFileDraw}}を押す。
5. 停止したファイルのバッチを続けるときは{{ui:web:batchResumeBtn}}を押す。ファイルを選び直す必要はない。手入力の下書きに戻るときは{{ui:web:batchFileRemove}}を押す。
