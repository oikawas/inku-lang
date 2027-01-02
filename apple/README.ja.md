# Appleクライアント


作品パックはライブラリで選んだ作品を書き出し、Mac・iPad・iPhone で取り込める。形式と重複・系譜の決まりは [作品パック](../persistence/workpack.ja.md) を参照。
macOS先行のSwiftUIクライアントです。DDL、Score、prompt、状態遷移、seed、SVG生成とrasterはServer／Androidと同じRust coreを使います。Swift hostがnetwork、Keychain、SQLite、OS lifecycleとnative表示を担当します。実行時にinku ServerやPython runtimeは不要です。macOSにcamera機能はありません。

Swift固有の仕様正本は[SWIFT_SPEC.ja.md](SWIFT_SPEC.ja.md)、対応英語版は[SWIFT_SPEC.md](SWIFT_SPEC.md)です。Androidと同じく、日本語の仕様を先に更新し、英語を同期します。製品の変更履歴はrepository rootの[CHANGELOG.ja.md](../CHANGELOG.ja.md)／[CHANGELOG.md](../CHANGELOG.md)へ日付付きで追記し、確定した仕様と未実装範囲はSwift SPECへ記します。共有DDL／Score／renderの意味はroot SPECを正本とします。

## 現在の範囲

M1のSwift／Rust基盤、M2のstandalone host／SQLite保存境界に続き、macOSの制作・全件履歴／library・系譜、DDL編集／補完承認、plugin／歳時記、比較／助言／奥書、batch／demo、表示／接続設定、全export方式を接続しています。保存作品の条件を次の入力条件と分け、通常表示と明示した再演奏を区別します。詳細と確認の範囲は[Swift SPEC](SWIFT_SPEC.ja.md)の2026-10-04の現行Server追随節を参照してください。

限定した確認で、DDL→Score／SVG→SQLite保存→アプリモデルの再作成後の読出し、native CGImage生成、保存canonical SVGの書出しが成立しています。Swift／Rust境界ではowned pixel buffer、入力エラーとUInt64のseed保持を確認しています。macOSのarm64／x86_64 Rust sliceとx86_64 Swift executableのlink、iOS device／simulatorのRust artifact生成も確認しています。Intel実機での性能・起動、実providerへのLLM送信、作者による通常画面操作の受入は別の確認です。

更新したUniversal appの隔離DBで、DDL生成→編集child→libraryのcomment／star→trash／復元→restart、日英切替と系譜表示、複数選択2作品のPNG2160保存を確認しています。機能のsource接続、限定したoffline確認、native操作、作者の通常利用の受入は別に記録します。旧Server／Android物理DBのimport、その他の実provider／OAuth経路、他exportのnative・性能、Intel／macOS14実機は未完了です。廃止済みhistory.json移行utilityの配列は現行Webの復元形式ではありません。iOSはiPadとiPhoneのアプリを、シミュレータと実機（iPad 9、iPhone 14 Pro Max）に入れて起動できます（下の「iPadとiPhoneのアプリ」）。iPhoneの実機での作者の受入と、iPadでまだ出ない機能は未完了です。

Personal ChatGPTは設定の専用画面で明示して有効化・接続し、公開するモデルを選びます。描画と画像の読み取りは同じ一覧から別々に選べます。通常のAPI key接続とは別で、初期状態は無効です。接続には本人の同意が必要です。認証では発行されたclient IDを使用し、利用者が事前に入力する必要はありません。作者はmacOSアプリでChatGPTプランを利用できていると確認しています（2026-11-04）。コード上は記述、写生、自動配色、構図の読み、DDL補完に加え、公開したmodelによるVision推敲・奥書を接続しています。画像とテキストをResponsesへ送る実装の各用途の受入は別に確認します。デモの記述生成は対象外です。詳細は[Swift仕様](SWIFT_SPEC.ja.md#personal-chatgpt)を参照してください。

今回の現行Server追随では、Score 0.19／描画エンジン73の共通core、Stage 1から構図読みへの保持fallback清掃、作品別のimmutable表示snapshotを取り込んでいます。具体差分のRust5 selector、保存／再作成／cancelのHost1 caseと最新appの型検査が成功しています。最終native操作・CLI同入力比較・実providerの確認は別の証拠を要し、iOS／Intel／macOS14実機の完成を意味しません。

macOSの版情報・概念説明・用語表・作者情報は、画面上部のアプリメニュー→「inkuについて」で開きます。設定一覧には表示しません。専用ウインドウを閉じても、同じメニューから再度開けます。iOSでは設定内の「inkuについて」を使います。

## macOS版の導入

配布版は[GitHub Releases](https://github.com/oikawas/inku-lang/releases)のmacOS版のリリース（タグ`macos-v<版>`）の`Inku-macOS-<版>.dmg`です。同じ場所の`SHA256SUMS`と、両方を置いたフォルダで照合してから開いてください。`SHA256SUMS`には第三者通知のファイルも載っており、`--ignore-missing`はダウンロードしていないファイルを飛ばします。

```sh
shasum -a 256 --ignore-missing -c SHA256SUMS
```

dmgを開き、Inkuを「アプリケーション」へドラッグします。macOS 15以降のApple SiliconとIntelで動くUniversalアプリで、Developer IDで署名し、Appleの公証を受けています。Intel実機とmacOS 15実機での動作は未確認です。

最初に、描画に使うモデルの接続先へAPIキーを入れてください。キーが無いと生成ボタンの上に案内が出て、「接続設定を開く」から設定できます。キーはログインキーチェーン（service `app.inku.provider-credentials`）に保存し、ファイルには書きません。

作品と設定は`~/Library/Application Support/app.inku.macos/`に保存します。作品のSQLite（`inku.sqlite`）、接続設定（`providers.json`）、表示と選択の設定（`interface.json`）、デモ設定、バッチの記録、有効にした場合の`drawing-logs/`があります。自動更新はありません。新しい版はアプリを終了し、新しいdmgのInkuで置き換えてください。データはそのまま残り、設定ファイルは版を上げても項目ごとに読み込みます。削除する場合はアプリ、上のフォルダ、キーチェーンの項目を消します。

アプリの版は「inkuについて」に、対応するServerの版と並べて表示します。inkuはMITライセンスです。同梱した第三者のソフトウェア・辞書・フォントのライセンスは「inkuについて」の「ライセンス」で読めます。

## 描画が失敗したとき

左の操作列の「描画ログ」（またはメニューの⇧⌘L）を開き、失敗した記述の実行を選んでください。日時、使ったmodel、失敗した段階、再試行やfallbackの経過を確認できます。新しい通常APIの実行には通信のOS error codeやHTTP拒否理由も残ります。古い記録にない詳細は追加せず、未記録と表示します。ログを開いても生成・再送信は行いません。

設定→制作の「生成結果のログを保存」を有効にすると、成功・失敗・停止の累積JSONもDBと同じdirectoryの `drawing-logs/` に保存します。切ってもSQLiteの実行記録は「描画ログ」で読めます。通常logに通信本文、APIキー、接続先のpath／queryやheadersは含めません。詳しい本文保存は開発者用の明示設定に限ります。

描画logの読込に失敗した場合は原因が残り、「もう一度読み込む」で再取得、「エラーを閉じる」で表示だけを閉じます。以前に読めた記録は保持します。まだ読み込んでいない状態を「記録なし」と推定せず、読出し操作で描画や再送信を始めません。

## 対応OSとbuild環境

最低OSはmacOS 15／iOS 18です。SDKの版は最低OSとは別です。確認した環境はXcode 27.0／Swift 6.4、Rust 1.99.1、XcodeGen 2.46.0です。Swift packageはtools 6.1、projectはXcodeGen 2.44.0以上を要求します。

buildにはmacOS、XcodeのCLI tools、XcodeGen、Python 3.11以上、Node.js 22.13以上、uv、公式rustupが必要です。Node.jsの[`stripTypeScriptTypes`](https://nodejs.org/download/release/v22.14.0/docs/api/module.html#modulestriptypescripttypescode-options)は明示したreference更新でWeb文言・用紙情報・歳時記previewを抽出します。通常buildはreview済み同梱snapshotを使い、Pythonとuvは固定辞書の準備にも使います。いずれのruntimeもアプリへ組み込みません。初回はCargo、SwiftPMとServerのuv.lock依存を取得するnetwork接続が必要です。

主な固定依存はUniFFI 0.32.0、GRDB 7.11.1です。Rustのtoolchain／依存は`core/rust-toolchain.toml`と`core/Cargo.lock`、GRDBは`Packages/InkuPersistence/Package.swift`とSwiftPMの解決記録で管理します。UniFFI generatorは同じcheckoutのCargo.lockからbuildし、そのRust archiveのmetadataを読みます。

## clean cloneからのmacOS build

以下はproduct repository rootから実行します。必要なtoolとXcodeを用意した後、固定Rust toolchainとMac targetを導入してください。scriptはtoolchain導入やXcode／Apple accountの設定変更を自動実行しません。

```sh
rustup toolchain install 1.99.1 --profile minimal --component rustfmt --component clippy
rustup target add --toolchain 1.99.1 aarch64-apple-darwin x86_64-apple-darwin
apple/scripts/build-macos.sh Release
```

通常の`build-macos.sh`は実行中のInkuを止めません。`--install`では完成したappを検証した後、入れ替えの直前に[停止helper](scripts/stop-existing-macos.py)を実行します。現在のユーザーの既知のInku bundle IDと実行fileを検証し、PIDを再確認してSIGKILLで停止します。10秒以内に停止を確認できなければ入れ替えを中止し、結果を`apple/build/macOS/stop-existing.json`へ記録します。未知のInku類似processにはsignalを送らず、検証errorにします。

通常のbuildはcommit済みのreview済みreference／default／catalog snapshotを使い、`uv sync --project server --frozen`で固定したbuild用依存を用意します。[辞書準備script](scripts/prepare-meter-resources.py)がSudachi small（約113MiB）、読み設定とCMUdictをhash検証し、licenseと共にInkuHost resourceへコピーします。[展示のscript](scripts/sync-exhibit.py)が展示の頁を束ね、3Dビューア・音のwasmと一緒にInkuUI resourceへ写します（下の展示の段落）。共通RustとSwift binding／XCFrameworkを生成し、`project.yml`からXcode projectを作ってmacOS appをbuildします。generic Mac destination、`ARCHS=arm64 x86_64`、`ONLY_ACTIVE_ARCH=NO`を指定し、最後に両sliceの存在を検査します。Apple account、Team、証明書を使わないunsigned local buildです。署名・公証した配布物は下の「配布物の作成」で作ります。

defaultはRelease appとrelease Rustです。XcodeのDebug appを選んでも、Rustは明示指定しない限りreleaseのままです。両方をdebugにする場合は次を使います。

```sh
INKU_APPLE_PROFILE=debug apple/scripts/build-macos.sh Debug
```

Release appは`apple/build/macOS/DerivedData/Build/Products/Release/Inku.app`に生成されます。Xcodeで開く場合は生成後の`apple/Inku.xcodeproj`を使います。build出力、Swift bindingとXCFrameworkは再生成する成果物です。同梱reference／provider default／model catalogの3JSONはreviewしてcommitするsnapshotで、通常のrebuildでは更新しません。

別のServer sourceからreferenceを更新する場合だけ、絶対pathを明示します。source commitとfileのSHA-256、TipsのJA/EN、default／catalog差分をreviewしてから採用してください。

```sh
INKU_APPLE_REFERENCE_ROOT=/absolute/path/to/server-checkout apple/scripts/build-macos.sh Release
```

```sh
open apple/build/macOS/DerivedData/Build/Products/Release/Inku.app
```

### 配布物の作成

配布用のdmgは次で作ります。Universal Release build、第三者通知の照合、Developer ID署名（Hardened Runtime）、dmgの作成と署名、公証とstaple、Gatekeeperの確認、SHA-256とRelease添付用の第三者通知テキストの作成までを行い、`apple/build/release/Inku-<版>-<build>/`へ出力します。版とBuild番号は完成appから読みます。署名identityと公証のkeychain profileは引数か環境変数（`INKU_MACOS_SIGN_IDENTITY`／`INKU_MACOS_NOTARY_PROFILE`）で渡します。

```sh
apple/scripts/package-macos-release.sh --identity "Developer ID Application: <name> (<team>)" --notary-profile <profile>
```

第三者通知は`apple/scripts/build-macos-notices.py`で作るreview済みsnapshotです。依存を変えたら再生成し、release scriptは古いsnapshotを`--check`で止めます。

Mac と iPad の展示は、Web の展示の部品を束ねた頁、Web が登録した 3D ビューアの配布物、音の wasm で、`apple/` には commit しません。`apple/scripts/sync-exhibit.py` が頁を束ね（要 Node.js と npm。`web/node_modules` が lock と違う時だけ `npm ci`）、3 つを `Sources/InkuUI/Resources/exhibit/`（Git の対象外）へ写します。ビューアと core の描画版、頁と core の Onpu の版、wasm と頁の出どころのどれかがずれていると止まります。`build-macos.sh`・`build-ios.sh` は毎回これを走らせ、できた app の中の写しもファイルごとに比べます（`--check --app`。release script も同じ）。写しの無い `swift build` も build でき、その app は展示の印を出しません。`swift run --package-path apple InkuAppCheck --exhibit-only` は写しをその場で読むので、先に `python3 apple/scripts/sync-exhibit.py` を走らせます。

### Dockから同じアプリを起動する

既存のincu画像からmacOS用アイコンを生成し、appに含めます。固定先へinstallして使う場合は次を実行します。

```sh
apple/scripts/build-macos.sh Release --install
open ~/Applications/Inku.app
```

最初にこの固定appをDockへ登録すれば、その後も同じ登録を使えます。rebuildは上記helperで検証済みのInkuを停止してから進みます。installは既存app directoryを保持して中身を更新し、bundle IDとDB指定を引き継ぎます。installer単独の実行は実行中appや未知の既存appを拒否します。通常のbuildだけではinstall先を更新しません。installerはInfo.plistを書き換えた後、keychainの「Apple Development」証明書でstage上のappに署名します（入れ子のcodeを先に署名、entitlementsとhardened runtimeとtimestampは付けません）。署名とdesignated requirement（bundle IDと証明書）を確かめてからinstallするので、API keyのKeychain「常に許可」がrebuild後も有効です。`INKU_CODESIGN_IDENTITY`に証明書名かSHA-1を指定すると選べます。証明書が無い時は従来どおり署名なしでinstallします。install前のbuild成果物は署名なしのままです。

build済みappを既存の試行DBへ接続してinstallする場合は、[install helper](scripts/install-macos.py)へDBの絶対pathを渡します。

```sh
python3 apple/scripts/install-macos.py \
  --app apple/build/macOS/DerivedData/Build/Products/Release/Inku.app \
  --database /absolute/path/to/inku.sqlite
```

DBのcopyや移動は行いません。指定はbundleの`InkuDatabasePath`へ保持し、Dock起動でも同じDBを開きます。明示した`--database`起動はbundle指定より優先します。

## 通常利用と隔離した試行

バッチでは1行に1作品分の記述を入力し、幅いっぱいの履歴、前回の再開情報、次の描画条件、新しいバッチの操作の順に使います。新規バッチのDDL入力はありません。モデルの「変更」はStage 1/2共通のサービス別card dialogを開き、仮選択して「決定」で適用します。取消・×は元の選択を保ちます。登録済みで使用中のLLMモデルが必要で、登録外の既定値は選択待ちになります。色の「変更」は先頭の「記述から自動選択」かカタログの10色見本から選び、決定または×で適用、キャンセルで破棄します。ランダムの選択肢はありません。

写生の「なし／あり」と「筆致制限を外す」の「切／入」、キャンバスを確認して「バッチを描く」を押します。写生は制作とは独立し、指定写生は新バッチへ引き継ぎません。seedは条件欄の「詳細」にあります。指示書の言語は記述の文字から自動で決まります。開始操作は条件直後に置き、狭い幅では作品領域まで縦へscrollできます。空行も元の行番号に含み、長い行は横へscrollできます。行番号は入力枠内だけに表示します。

履歴からの明示復元は入力欄だけを置き換えます。中断した記録は残件と開始時条件を確認して再開し、完成済み作品を描き直しません。処理中の行と表示中の成功作品の番号を区別し、結果不明の行は履歴を確認して再試行／省略を選んでください。バッチの観測作品がない場合は現在選択中の保存作品を右に残します。

バッチ中も記述／バッチtab、画面移動、履歴帯、保存作品の生成情報、設定tabを使えます。履歴や過去の成功行を選ぶと表示を固定し、次の行の完了や画面へ戻る操作ではその選択を変えません。新規バッチ／再開を明示すると最新結果へ追従します。キャンバス下のスターで、表示中の保存作品へスターを付ける／外す操作もできます。押した時の作品へ保存し、次の成功作品へ対象を移しません。新規描画・編集確定・取込・スター以外の作品変更・バッチ条件は処理中に変更できません。通常設定の保存は次回用として行い、APIキー、個人接続、plugin、DB復元・backupと結果file logは処理終了後に変更します。

バッチの失敗行には、記録された処理段階・原因・試行番号・診断codeを残します。「描画ログ」や生成情報で、今後の記録はtoken計数と生成要求など失敗した操作を区別できます。旧記録の操作は不明とし、応答を確認できなかった通信を未送信と断定しません。試行ごとに通信sessionを作り直しますが、接続断の根本原因や解消は実行確認が必要です。

バッチ中の操作開放と接続断対策を含むRelease Universal版は、両CPU／最低macOS14のbuildと固定アプリ更新、通常起動まで確認しました。同じDB指定・incuアイコン・Dock登録を保持しています。試験実行、native画面の操作受入、実providerでの接続断解消は未確認です。詳細は[Swift SPEC](SWIFT_SPEC.ja.md)の2026-10-05のUniversal build・接続断診断・バッチ中閲覧節を参照してください。

初期入力は英語の直接DDLです。モデル接続なしで生成を試せます。OpenAI API Platform、Claude API、Gemini API、NVIDIA NIM、Ollama、Ollama Cloudを標準接続として用意し、旧設定にも不足分を一度だけ追加します。既存のURL・モデル選択を保持し、削除した標準接続を再起動で復活させません。

記述から生成する場合は「設定」→「モデル設定」でサービスcardを選びます。「モデル選択」で検索・用途・使用設定を編集し、保存してください。取消しでは編集内容を保存しません。「モデルリスト取得」は現在の接続先へ明示取得して新しい候補を保存する操作です。未保存の編集がある間は取得できません。名前変更・サービスメモ・サービス追加は別sheetを開きます。

必要なAPIキーは「接続設定」を開いて作者が入力し、隣の「保存」でKeychainへ保存します。設定済みキーは表示せず、変更する場合は「削除…」で確認後に新しいキーを保存します。URLとレート制限はそれぞれの「保存」、通常の描画modelとtoken上限は「描画の既定値」→「既定値を保存」で確定します。Ollamaの初期URLはこのMacの`http://localhost:11434/v1`なので、別のホストを使う場合は変更してください。複数のAPIサービスを登録でき、Stage1／Stage2は共通の描画modelを使用します。起動・標準接続の追加・接続設定の保存だけではLLM requestを送りません。モデルを非使用にしても既存参照と作品を保持しますが、次の記述描画には使用中のLLMモデルを選んでください。

制作画面の「次の生成条件」で次に使うservice／modelを選びます。この選択は設定の保存defaultや開始済みbatch／demoを変えません。条件は要約と詳細popover、保存情報は「表示中作品の生成情報」へ分け、生成／停止buttonは入力のscroll領域の外にあります。canvas下の詞書、星／印、hash、再現比較、生成情報、書出し、clipboard、presentationは表示中作品の操作です。その下の写生と指示書から、保存作品の写生を読み、DDLを編集し、指示書のまま描き直せます。DDLは「編集」から独立draftを開き、取消しでは表示作品を変更しません。⌘Nで新規、⌘OでDDL読込、⌘,で設定、⌘1〜4で画面移動、⇧⌘Eで書出しを開けます。libraryのcheckboxと表示作品を区別し、制作からの書出しは表示中の保存作品を使います。

「生成情報」は開いた保存作品を固定し、「詳細」「プロンプト」「Score (JSON)」を切り替えます。詳細のmodel／seed／色／canvas／SVG構造量／hash／版／batch元行／commentと実測記録、promptの開閉・コピー、行番号付きScoreとコピーは読出しです。旧未記録と、当該段を送っていない記録、読込中・取得失敗を区別し、現在の設定で補いません。nativeで保存していないStage 1 promptの基底digestも「記録なし」です。tabや再読込で制作選択や作品を変えず、providerを呼びません。

presentationは開いた保存作品を独立した履歴で閲覧し、戻った制作の入力と選択を保ちます。hashコピーは先頭のdomain prefixを外したdigest全体です。未読語台帳も再読込の失敗で以前の一覧を消さず、原因を残します。

ライブラリは作品をpreviewしても制作中の入力を保持します。「制作で開く」で明示的に切り替え、previewは閉じて一覧へ戻れます。系譜は枝の開閉と全体図を使用でき、全体図を閉じると通常の閲覧位置へ戻ります。canvasのマウスホイールで拡縮し、100%以下で中央へ戻します。用紙は形と意図を見て次の条件へ選び、通常の歳時記は参照のみです。左の操作列のツールチップ切替と設定の描画制限値を使用できます。制限値は編集後に「変更を保存」を押すと新作品へ適用します。

SVG生成上限も「設定 → 制限値」で編集できます。既定・推奨12 MiB、1〜32 MiBで、超過した試行は上限値とともに失敗として残り、作品を保存しません。保存済み作品の表示・書き出しは別の64 MiB枠を使います。

制作とモデル設定で「モデルの適性・用途」を開くと、Serverの登録評価・用途・commentと接続先から取得した情報を別々に読めます。未登録のservice／modelは推測で評価しません。処理中は段階・呼出しmodel・試行回数・経過時間を表示し、未取得token数は「記録なし」とします。停止で時間が確定し、新規制作で前の進行表示を消します。

制作の「モデルの実測記録」は通常API／Personal ChatGPTの実呼出し時間と返されたtoken数を、下絵・構図・補完に分けて表示します。保存作品や再演奏比較では保存時の記録を読み、明示0と未取得を区別します。通信本文の保存が必要な開発時だけ、`INKU_DEVELOPER_MODE=1`を付けてアプリを起動し、設定の「生成時の送受信を記録」を有効にしてください。既定は無効です。開発者向けの折りたたみ欄から端末内の本文を読めます。送信前の保存に失敗した場合は要求を出さず、途中応答は不完全と表示し、接続先・header・認証情報は記録しません。[Swift仕様](SWIFT_SPEC.ja.md)に保存境界を記します。

保存作品の操作から「記述を変える」「写生なし／ありで描き直す」を開くと、その作品を親とする新しい子を描けます。直接DDLや確定DDL編集の作品は記述へ戻せません。色カタログは色名・HEX・説明を見て次の生成条件へ確定します。DDLは標準panelまたは1つのfileのwindow dropから読み込み、まだ保存されていない制作draftへ反映します。

「描画パラメータの編集」では配置・読み取りの1案／4案と言葉によるタッチ1案を比較し、選んだ候補だけを子として保存します。候補の準備・拡大だけでは表示作品や通常履歴を変えません。新しい変奏は選べず、過去の保存作品と来歴は引き続き読めます。停止・破棄と採用を区別し、model設定へ移る場合は未保存候補を先に採用または破棄してください。DDL／配置のモデルchooserで決定するとStage 2既定だけを保存し、親のStage 1来歴を保持します。

作品menuの記述・写生・model再解釈は、保存時のoriginと確定状態で使用可否を決めます。直接DDLでは表示せず、編集DDLで記述がロックされた場合は理由を表示します。保存条件の読込中や未記録を、記述作品と推定しません。専用DDL editorの取消しは保存親を変更せず、確定した新しい子だけを保存します。空記述のDDL作品は表示名にDDLの先頭行を使い、記述本文を補いません。

作品menuは Web と同じ3群・10項目で、AI自動推敲プロセスと取り合わせは2026-11-13に廃止しました。奥書は画像を扱える登録modelを選択して使います。奥書は起点から表示作品までの固定経路と世代数を確認して生成し、成功時に追記して保存されます。既存本文を編集して上書きしません。model比較は使用中LLMを4件まで選択します。通常の描画model dialogは思考表示もdraftとして確定・取消しできますが、この設定をproviderの推論制御としては使用していません。

書出しdialogで形式・サイズ・card／animationを変更しても「今回だけ」の条件です。defaultとPNG templateは設定画面で保存してください。clipboardも設定で画像／cardと高さ256〜4096px・64px刻みを選べます。Tipsは同梱のServer日英正本を使用し、星・印・hash・系譜の各buttonに操作別の説明を表示します。書き出し印はlocalの印で、グループ共有を実行するものではありません。

demoは開始時の条件を固定し、記述を作るmodelと描画model、生成記述・完成指示書、経過／残り／次回待ちを分けて表示します。履歴保存・ファイル保存・現在作品の明示保存を使い分けます。表示tokenは記録された描画分で、記述生成のtokenは未記録です。実行期限は次の作品の開始を止め、進行中処理にはcoreの期限を使います。停止後は履歴で保存結果を確認できます。旧不正snapshotの自動修復・自動再送は行いません。

モデル設定の「レート制限」は、毎分の要求数（RPM）、毎分の入力トークン数（TPM）、日次の要求数（RPD）を設定します。隣の説明buttonで対象や日次の切替時刻を読めます。0は上限なしで、標準Geminiの未設定時は30／16,000／14,400です。契約プランに合わせ、0〜1,000,000,000の整数を設定してください。描画と再試行の予約はSQLiteへ保存し、再起動や古い作品backupの復元で当日の上限・待機時間をリセットしません。待機は生成の試行期限へ含まれます。

作品のDBはアプリのApplication Supportに、通常のprovider設定はDBと同じdirectoryの`providers.json`に保存します。API keyはKeychainの別itemです。SQLite backupは作品・系譜・execution／ACK／snapshot、comment／mark、奥書、未読語と送信予算を含むDBの整合したcopyであり、隣接設定JSONやKeychainのbackupではありません。

自動backupの設定には保存先、最新成功、次回予定、保持世代と各日時／容量を表示します。「状態を再読込」は保存済み状態を読む操作で、新backupを作りません。読込失敗やbackup失敗の原因を保持し、作品復元と状態確認を区別します。作品DBの復元成功後はlibrary previewを閉じ、demo／batchの観測作品と制作・プレゼンテーションの一時作品を破棄して、library・世代一覧・選択位置を復元DBから読み直します。

通常の作品DBを使わずに試す場合は、実行fileへ`--database`を渡します。

```sh
preview_dir="$(mktemp -d)"
apple/build/macOS/DerivedData/Build/Products/Release/Inku.app/Contents/MacOS/Inku \
  --database "$preview_dir/inku.sqlite"
```

この指定はDBと隣接するprovider JSONの保存先を変えます。Keychainは独立したままです。保存作品の読出しだけでDDLを再compileしたり、保存SVGを再生成したりしません。通常の「再演奏」は保存SVGと現行エンジンの再現を比較し、保存・履歴・系譜を変更しません。「次の条件で再演奏」は新しい保存childを作ります。

## 共通packageとiOS artifact

`Packages/InkuCore`がowned `Data` APIとgenerated UniFFI binding、`Packages/InkuHost`がprovider transportとexecution actor、`Packages/InkuPersistence`がGRDB／SQLite adapter、`Packages/InkuExport`が保存作品のSVG／PNG／DDL／card／sheet／animation、`Sources/InkuUI`がnative画面とapp modelです。public Swift sourceから意味処理を複製しません。

共通Rustだけを生成する場合は次を使います。Swift packageを直接buildする場合も、先にartifact生成が必要です。

```sh
apple/scripts/build-core.sh macos
```

iOS artifactを含める場合はtargetを追加して`all`を指定します。

```sh
rustup target add --toolchain 1.99.1 aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios
apple/scripts/build-core.sh all
```

XCFrameworkはmacOS arm64／x86_64、iOS arm64 device、iOS arm64／x86_64 simulatorを別variantに保持します。異なるplatformのsliceをlipoで混ぜません。`Packages/InkuCore/Artifacts/build-manifest.json`にproduct commit、core source fingerprint、toolchain／generator、archive hash、profileと最低OSを記録します。`macos`を再実行するとMacのみのartifactへ置き換わるため、iOS build前には`all`を実行してください。

Rust artifactは作品表示のSkia（`core/crates/inku-display`、feature `display`）を含みます。`build-core.sh`は、対象ごとのSkia事前ビルドの写しを`~/Library/Application Support/inku/build-cache/skia-binaries/`に置き、`core/crates/inku-display/skia-binaries.sha256`と毎回照合します。写しが無いときだけGitHubから取得します（`scripts/skia-binaries.sh`）。一致しない写しがあると止まります。CIとServerのbuildはこのfeatureを使わず、Skiaを取得しません。Skiaを含む試験はmacOSで次のように走らせます。

```sh
SKIA_BINARIES_URL="$(scripts/skia-binaries.sh aarch64-apple-darwin)" scripts/rust-toolchain.sh test --locked -p inku-display --features skia
```

Apple Siliconの拡大の窓は、アプリに同梱する別のプロセス`inku-display-gpu`（`core/crates/inku-display-gpu`、feature `graphite`）がSkiaのGraphiteで描きます。`build-core.sh`がarm64で組み、`apple/scripts/.build/core/display-gpu/`に置き、Xcodeがアプリの`Contents/MacOS/`へ写します。Graphite入りのSkiaは公開の事前ビルドが無いので、最初に一度`scripts/skia-graphite-binaries.sh`で組んで置き場へ入れます（macOS 26.5のSDKを含むCommand Line Toolsが要ります。ninjaは版とSHA-256を固定して取得します。所要は約1分）。出てきたSHA-256を`core/crates/inku-display-gpu/skia-binaries.sha256`と照らし、違えば書き換えます。`build-core.sh`はこの写しを照合して使うだけで、無ければ止まり、Skiaを組みません。描画用のプロセスの試験はmacOSで次のように走らせます。

```sh
scripts/skia-graphite-binaries.sh
SKIA_BINARIES_URL="$(scripts/skia-binaries.sh --with-local aarch64-apple-darwin)" scripts/rust-toolchain.sh test --locked -p inku-display-gpu --features graphite,skia-safe/no-compile
```

作品域の表示（Skia）は、Rust artifactを用意した後に、AppCheckの`--display-only <SVG path>`と`--canvas-detail-only`で確かめます。前者は、照合表に入る作品のSVGを1つ取ります（例：`core/crates/inku-display/tests/data/public/p07.svg`）。作品は、4096 px の全体と深く拡大した窓をそれぞれ描くのに 0.5 秒以上かかるものにします。これより軽い作品では、切り替えそのものに約 0.13 秒かかるため切り替えを判定できないと言って止まります。描き手がSkiaであること、タイルをつないだ全体と窓が一括の絵と一致すること、照合の外の作品がresvgへ戻らずに止まり、原因が失敗ログに1行とSVGの写しとして残ること、描画中に作品を替えても新しい作品が待たされず、印が残らないこと、coreでつないだ完成画像の画素が合成の後も残り、最後の画像とともに解放されることを確かめます（ここまでの窓はCPU）。Apple Siliconでは加えて、`inku-display-gpu`（`--display-gpu-helper <path>`、無ければ`INKU_DISPLAY_GPU_HELPER`、無ければ`build-core.sh`が組んだもの）で、4倍の窓が1枚で描けること、ノイズの無い作品の窓がCPUの窓と一致すること（画素の受け渡し）、描画用のプロセスが落ちると失敗ログに1行残り、同じ作品では起動し直さず、次の作品では起動し直して描けることを確かめます。落とす確かめのたびに、macOSが`inku-display-gpu`の異常終了のレポートを1つ残します。後者は、拡大した窓の計画が画面の画素密度になり、coreの上限に収まることを確かめます。

```sh
swift run --package-path apple InkuAppCheck --display-only core/crates/inku-display/tests/data/public/p07.svg
swift run --package-path apple InkuAppCheck --canvas-detail-only
```

サムネイルを焼いて持つ処理は、`--thumbnails-only <SVG path>`で確かめます。仮のDBに作品を置き、起動の後の一括でDBの隣の`thumbs.sqlite`に幅512pxのPNGが焼かれること、次の起動では描かずに読むこと、元が変わった作品だけ焼き直すこと、表示した作品が無ければその場で描いて保存すること、保存した作品が焼かれること、完全に削除した作品の分が消えること、開けない保存先が空の保存先に置き換わることを確かめます。

```sh
swift run --package-path apple InkuAppCheck --thumbnails-only core/crates/inku-display/tests/data/public/p07.svg
```

Swift packageを直接buildする場合は、commit済みreferenceに加えてRust artifactと固定辞書を先に用意してください。reference更新は通常の準備に含めません。

```sh
uv sync --project server --frozen
python3 apple/scripts/prepare-meter-resources.py
```

UI差分の限定確認は`--library-browsing-only`、`--lineage-presentation-only`、`--ddl-editor-cancel-only`、`--drawing-limits-editing-only`、`--canvas-wheel-only`です。隔離DBでpreview・コメント・系譜復帰・取消・制限値の保存を確認し、ホイールは倍率と位置の計算だけを確認します。nativeの実イベントや見た目は別に確認してください。

追加のAppCheck選択は`--provider-progress-only`と`--model-guidance-only`です。前者はmock／共通Rustで再試行の表示・時計・停止と遅いcallback、後者は生成したServer評価資料と一時DBで適性・未登録境界・選択とsnapshotの保持を確認します。実providerへの呼出しは行いません。

構図への追随は`--composition-host-only`と`--composition-progress-only`で確認します。hostは実Rust／mock／一時DBで構図要求・固定Stage 1 modelと上限・schema・保存・有限retry／fallback・旧設定／保存Score再生を、progressは段階時計・再試行・日英表示・prompt履歴の分離・停止を確認します。`--composition-personal-plan-gate-only`は未接続の有効UUIDと空の一時vaultでPersonal ChatGPTの最終routing拒否だけを確認し、実HTTP／OAuth／Keychainを使いません。

送信予算の限定確認は`swift test --package-path apple/Packages/InkuHost --filter ProviderRateLimitChecks/testDurableAdmissionDeadlineAndRetryAccounting`です。一時SQLite、模擬HTTPと時計で同時接続の予約、期限・日次・入力上限、旧記録の取込とbackup／restoreを扱い、実provider、認証情報、通常作品DBを使いません。

限定したCLI確認は、artifactと固定辞書の準備後の`apple/scripts/check-core.sh`と`swift run --package-path apple InkuAppCheck`です。具体差分に必要なものだけを選びます。`--model-selection-only`は保存default・開始時snapshotの分離、`--work-edit-only`は保存親の編集・写生・DDL authority・取消し、`--replay-comparison-only`はprovider不要の再現比較の保存／表示不変を扱います。ほかに`--authoring-only`、`--comparison-only`、`--automation-only`、`--plugin-only`、`--raster-only <SVG path>`があります。旧`--refinement-only`の無変更variation確認は過去実装の確認であり、新variationを退役した現行の受入証拠へ流用しません。native画面、実providerと実機の受入は別です。変更が防ぐ具体的な失敗に合わせて必要な確認だけを選択してください。

#### モデル未選択・未接続での直接 DDL と配置変更

`swift test --package-path apple --filter OfflineDDLTests` は Mac と iPhone の初期設定を別々の一時 DB で試します。通信を拒否するテスト用の接続先と HTTP クライアントを使い、呼び出しが両方とも 0 件であることを確認します。

端末の表示確認では、新規の iOS シミュレータと隔離した Mac 環境で、接続先を設定せず、サインインもモデルの選択もせずに次を行います。模擬モデルを選ぶ検査より先に行ってください。

1. 「指示書を新規作成」で `「月」（横0.1、縦0.2）に、半径0.03の青の円を1個置く。` と `画面の横0.4、縦0.5の位置に、半径0.03の青の円を1個置く。` を別々に描き、両方が保存されることを確かめます。
2. 「配置を変える」で、控えのない引用の句では理由だけが出て、旧形の点では指示書を保ち配置の種を変えた候補が描けることを確かめます。
3. `OfflineDDLTests` の `ranges` の文を描き、「原理に沿う」で範囲が変わった候補を確認します。未読語や未配置の句は端末の入力例には加えません。

`--image-opus-only`は本物のprovider APIに送信し、料金が発生する場合があります。`--refinement-only`から退役した推敲の種類の確認は除いています。

今も走らせるAppCheckのoption（2026-12-04、step 5dの後）です。「送信」は本物のprovider APIへ送ることです。「失敗」と書いた行は理由を書いています。ほかの行は今のmainで通ります。

| option | 確かめること | 送信 |
|---|---|---|
| `--laws-colors-host-only` | 本物のcoreで法則と配色の段、fallback、保存した指示と計測 | なし |
| `--colors-ground-host-only` | 選んだ地がhostへ届き、再生しても変わらないこと | なし |
| `--composition-host-only` | 本物のcoreで構図の読み、保存、再試行、fallback | なし |
| `--provider-settings-core-only <cases.json>` | 共有のprovider設定の例と、隔離した移行（`server/tests/data/provider-settings-cases.json`を渡す） | なし |
| `--catalog-reading-host-only` | 目録の読みの選択と指示が作品とともに保存されること | なし |
| `--history-model-name-only` | 共有の履歴のモデル名の例 | なし |
| `--library-parity-only` | 検索を読む間の履歴帯の札の状態 | なし |
| `--saijiki-v3-only` | 歳時記のv2・v3の書き出しがv4へ移ること | なし |
| `--saijiki-v3-display-only <新しいfolder>` | 11個の道具の語が描け、表示の対応に通ること（folderに`works.sqlite`が無いこと） | なし |
| `--replay-comparison-only` | 再生がSVGを比べるだけで、保存・選択・履歴の変更をしないこと | なし |
| `--saved-output-availability-only` | 保存した指示の記録が「記録あり」「記録なし」「読めない」に分かれること | なし |
| `--png-preferences-parity-only` | PNGとアニメーションの書き出しの設定 | なし |
| `--automation-only`、`--comparison-only`、`--authoring-only`、`--plugin-only`、`--raster-only <SVG path>` | バッチ・比較・制作・プラグイン・ラスターの道 | なし |
| `--lineage-presentation-only` | 系譜の経路、地図からの戻り、書き出しの範囲、切り離し | なし |
| `--provider-progress-only`、`--model-guidance-only`、`--composition-progress-only` | 進みの表示とモデルの向き不向き | なし |
| `--display-only <SVG path>`、`--canvas-detail-only`、`--thumbnails-only <SVG path>`、`--exhibit-only` | 表示（Skia）、拡大した窓、サムネイル、展示（窓を出して無音で演奏） | なし |
| `--tooltips-leftovers-only` | Webとの吹き出しの対応と、残りのUI項目 | なし。表はWebの229か所を覆う（一致212、除外17）。除外のうち1か所は、編集できない作品の作品名で、単一利用者アプリに無い状態である |
| `--fanout-demo-parity-only` | デモの間隔の境界と、次の4案の配置 | なし。step 5dの前から失敗：「Layout fixture did not prepare four」 |
| `--image-opus-only` | 本物の画像の1回の実行 | あり（本物のprovider、費用がかかりうる） |

step 5aで消した物：`--saved-context-upgrade-dry-run`、`--saved-variants-inventory`、`--work-identity-inventory`、`--read-and-draw-replay-only`。ここに無いoptionは、具体的な失敗のために残してあり、いつもの組には入れません。

### iPadとiPhoneのアプリ

iOS のアプリ（target `InkuIOS`、bundle ID `app.inku.ios`、iOS 18 以降）は、iPad と iPhone に入ります。iPad は Mac と同じ画面とメニューを 1 枚の窓で開きます。iPhone は作品の一覧を開き、言葉や撮影した写真から描けます。描かれる様子を見る、指示書と歳時記を読む、作品から推敲で枝分かれさせる、曲を流す、共有するといった操作ができます。指示書の編集や検索、書き出しなどは Mac と iPad で行います。操作の手順は [iPhone アプリの使い方](../manual/ja/iphone-app.md)、実装の詳細は [Swift 仕様](SWIFT_SPEC.ja.md) を参照してください。

product repository root から次を実行すると、署名せずに iOS シミュレータ向けに build します。Apple account、Team、証明書は使いません。先に上の `rustup target add` で iOS の target を入れておいてください。

```sh
apple/scripts/build-ios.sh Release
apple/scripts/build-ios.sh Debug --run
apple/scripts/build-ios.sh Release --run "iPad Pro 11-inch (M5)"
```

最初の引数は`Debug`か`Release`です。iOSのRust artifactが無いときと、今のsourceより古いときだけ、先に`build-core.sh all`を実行します。`build-macos.sh`は毎回artifactをMacだけのものに作り直すので、Macをbuildした後にiOSをbuildすると、artifactをもう一度作り直します。バージョンとBuild番号はMacと同じく、buildのたびに割り当てます。この割り当てが無いので、Xcodeから`InkuIOS`を直接buildすると止まります。

`--run`はSimulator.appを開かずにシミュレータの機器を起動し、buildしたアプリを入れて起動し、10秒後にアプリが動き続けているかを確かめます。機器の既定は`iPad Pro 11-inch (M5)`で、名前を続けて書くと別の機器（`"iPhone 18 Pro"`など）を使います。同じ名前のシミュレータが2台ある時は、起動している方を使います。

つないだiPadとiPhoneの実機には`--device`で入れます。署名のTeam IDは環境変数`INKU_IOS_TEAM`で渡し、checkoutには書きません。Xcodeにそのチームのアカウントを入れ、機器の開発者モードを入にしておきます。初めて入れた後は、機器の「設定」→「一般」→「VPNとデバイス管理」で開発者を信頼します。iPhoneはケーブルでも、同じネットワークでも入れられます（ネットワークでは、つながってすぐ切れることがあり、入れ直すと入ります）。

```sh
INKU_IOS_TEAM=<Team ID> apple/scripts/build-ios.sh Release --device
INKU_IOS_TEAM=<Team ID> apple/scripts/build-ios.sh Release --device "iPad 9"
INKU_IOS_TEAM=<Team ID> apple/scripts/build-ios.sh Release --device "iPhone 14 Pro Max"
```

実機にはReleaseを入れます。Debugのbuildは、iPad 9（iPadOS 27.2）で最初の画面を描く時に落ちました。最適化の無いSwiftが、制作の画面の深いSwiftUIの型の名を実行時に読み解き、実機のメインスレッドのスタック（シミュレータより小さい）を使い切るためです（2026-11-09）。

`--device`の後にUDIDか名前を書くと、その機器を使います。書かなければ、つないだ機器（iPadかiPhone）が1台だけの時にそれを使います。2台以上つないでいる時は名前を書きます。Xcodeの自動の署名で、チームに開発用のプロファイルを作るか、今のものを使います。既定では、端末のアプリのデータを読まず、コピーもせず、そのまま入れます。コピーを取るのは、作者が移行を明示した時だけで（作者の決まり、2027-01-02）、`--device`に`--backup`を足します（`--backup`だけでは使えません）。`--backup`を付けると、すでにアプリが入っていれば、先にアプリの`Library/Application Support`を`<コピーの置き場>/<UDID>/<日時>/`へコピーします（入れた後の起動でDBが移行されることがあるため）。端末のデータを読めない時は読み直し、3回とも読めなければ、何も入れずに止まります。コピーの置き場は`INKU_IOS_DEVICE_BACKUPS`（作業木の外の絶対パス）で、無ければ`~/Library/Application Support/Inku Development/ios-device-backups`です。作業木の中には置きません（作業木を消すと、Gitが無視するファイルも一緒に消えるため）。`--backup`のコピーは機器ごとに1日1回までで、その日のコピーがもうあれば写さずに入れます。新しいコピーを取った後、古い物から消して新しい2つを残します（作者の決まり、2026-11-15。名に`-before-check`などが付いた物も1つと数えます。`apple/scripts/device_backups.py`）。`--backup`の有無にかかわらず、`devicectl`で入れて起動し、10秒後に動いているかを確かめます。

作品と設定は、アプリのApplication Supportの下の`app.inku.ios/`に保存します（Macは今までどおり`app.inku.macos/`）。iOSのアプリは別のプログラムを起動できないので、拡大の窓はCPUで区画に分けて描きます（IntelのMacと同じ）。Macの画面と振る舞いは変わりません。画像タブには「撮影」（カメラのある機器だけ）と「写真から選ぶ」があります。iPadで出ない物とMacとの違いは、[Swift仕様](SWIFT_SPEC.ja.md)の「2026-11-07 iOS（iPad）のアプリ」の節にあります。
