# クライアント境界（Client boundaries）

## 4クライアントの責任差

```mermaid
flowchart LR
    USER["作者"]

    subgraph SERVER_CLIENTS["サーバー依存クライアント（HTTP 経由）"]
        WEB["Web\nSvelteKit UI"]
        CLI["CLI\nHTTP クライアント + 計測補助"]
        API["サーバー公開 HTTP API"]
        SERVER_HOST["サーバーホスト\nPython + inku_render wheel"]
        SERVER_DB[("正本 SQLite\n（v10）")]
    end

    subgraph DEVICE_CLIENTS["端末完結クライアント（サーバー不要）"]
        ANDROID["Android\nKotlin UI + ホスト + JNI"]
        ROOM[("Room DB\n（v18）")]
        APPLE["Apple（macOS / iPad / iPhone）\nSwiftUI + InkuHost + UniFFI"]
        GRDB[("GRDB\n（v13）")]
    end

    subgraph SHARED["共有 Rust コア（11 crate）"]
        CORE["inku-app-logic + inku-pipeline\n+ inku-ddl + inku-render\n+ inku-display + inku-svg-raster"]
    end

    LLM["LLM プロバイダー\n（クラウド API / ChatGPT / ローカル LLM）"]

    USER --> WEB
    USER --> CLI
    USER --> ANDROID
    USER --> APPLE

    WEB -->|"HTTP"| API
    CLI -->|"HTTP のみ"| API
    API --> SERVER_HOST
    SERVER_HOST --> SERVER_DB
    SERVER_HOST -->|"native wheel"| CORE
    SERVER_HOST --> LLM

    ANDROID --> ROOM
    ANDROID -->|"JNI"| CORE
    ANDROID --> LLM

    APPLE --> GRDB
    APPLE -->|"UniFFI"| CORE
    APPLE --> LLM
```

Web はサーバー作品を操作する参照 UI、CLI はサーバーの公開 API を測るクライアント、Android と Apple（macOS / iPad / iPhone）は端末内で全段を動かすホストである。記述から SVG までの意味の判断、既定値とアプリ規則（`inku-app-logic`）、保存作品の推敲の規則、プロバイダーへの要求本文と答えの読み（`provider_wire`）は、サーバー・Android・Apple で同じ共有 Rust コアが持ち、ホストはプロバイダー通信、保存、UI だけを持つ。Android と Apple がサーバー API を通常パイプラインとして呼ぶ関係は無い。言葉で描く・型で描く・画像から描く・DDL 直接編集はいずれのホストでも同じ共有コアを通る。

## Web 内部

```mermaid
flowchart LR
    subgraph SHELL["ルートシェル"]
        PAGE["+page.svelte\nライフサイクル・シェル状態・所有者配線"]
    end

    subgraph OWNERS["ルート単位ドメイン所有者（各1回生成）"]
        SESSION["session/state.svelte.ts\n認証・プロフィール・メンバー設定"]
        WORK["work/state.svelte.ts\n単一作品入力・送信/再演/停止・画像タブ"]
        PIPE_RUN["pipeline/{controller,api,diagnostics}.ts\n+ run/current-work.ts"]
        BATCH_DEMO["batch/state.svelte.ts\n+ demo/state.svelte.ts"]
        HISTORY["history/* + library/* + work-title/*\n一覧・系譜・更新・無状態作品操作"]
        CANVAS_OWN["canvas/{viewport,refinement-session,\nrefinement-coordinator,refinement-fanout,refinement-actions}"]
        SETTINGS["settings/state.svelte.ts\n集約 + 5スライス\n（navigation / server / model / user / chatgpt）"]
    end

    subgraph VIEWS["機能局所ビューと補助機能"]
        CANVAS_UI["CanvasPanel.svelte\n→ ArtworkWorkspace / GenerationInfo\n/ PresentationOverlay / RefinementWorkspace"]
        REFINE_VIEWS["推敲 7 ビュー\nAdjust / Place / ColorCatalog / Ground\n/ Tool / ModelCompare / Composition"]
        SETTINGS_UI["SettingsModal.svelte\n→ 機能局所 13 設定ビュー"]
        AUX_FEATS["補助機能\nddl-editor（CodeMirror 6）/ experimental-3d\ncomposition-record / image-provenance / export"]
    end

    subgraph IO["転送とブラウザ保存"]
        TRANSPORT["transport/api-fetch.ts\n認証済み HTTP 転送"]
        REGISTRIES["persisted-settings / user-settings\n/ render-payload"]
        LOCAL[("localStorage / IndexedDB")]
        API["サーバー API"]
    end

    PAGE --> SESSION
    PAGE --> WORK
    PAGE --> BATCH_DEMO
    PAGE --> HISTORY
    PAGE --> CANVAS_OWN
    PAGE --> SETTINGS
    PAGE --> CANVAS_UI
    PAGE --> SETTINGS_UI
    PAGE --> AUX_FEATS

    WORK --> PIPE_RUN
    WORK --> BATCH_DEMO
    WORK --> HISTORY
    WORK --> CANVAS_OWN
    CANVAS_OWN --> HISTORY

    CANVAS_UI --> REFINE_VIEWS
    CANVAS_UI --> CANVAS_OWN
    SETTINGS_UI --> SETTINGS

    SESSION --> TRANSPORT
    PIPE_RUN --> TRANSPORT
    HISTORY --> TRANSPORT
    CANVAS_OWN --> TRANSPORT
    SETTINGS --> TRANSPORT
    TRANSPORT --> API
    REGISTRIES --> LOCAL
    REGISTRIES --> API
```

## Web の状態と永続化

| 所有者 | 例 | 境界 |
|---|---|---|
| ルートシェルメモリ | 出力タブ、モーダル表示、短い表示用投影、ライフサイクル配線 | 再読込で消える。サーバー正本ではない。ドメインワークフローはルートごとに1回生成し、ルートへ複製しない |
| ルート単位 Session 所有者 | ログイン／ログアウト、現在の実行主体、プロフィール編集、メンバーの UI・履歴設定、保存先フォルダ設定 | ルートごとに1個の `createSessionState`。認証後処理は名前付き境界を通り、パスワード値は操作内に留まる |
| ルート単位 Work 所有者 | 単一作品入力、画像タブ（来歴、画像の受取、ブラウザのメモリにあるファイルの送り直し、見比べる前の指示書）、送信／再演／停止、現在の DDL・結果・写生の投影、タイマー／トークン、Batch・Demo との1作品 Paint 調停 | ルートごとに1個の `createWorkState`。単一作品の `AbortController` と古い実行の判定を所有する。単一作品の送信と DDL 編集は `PipelineController` へ、Batch・Demo・推敲の1作品 Paint は状態を持たない Paint 操作へ渡す |
| ルート単位パイプラインコントローラー | 現在の variation・実行・リビジョン・フェーズ、補完案の承認・辞退、記述からのフォーク、履歴と variation の対応、診断の表示用投影 | Work が1個の `PipelineController` を生成する。サーバースナップショットとリビジョンを正とし、保存済み状態を読み直し、作者の操作を転送し、完了した delivery の演奏を求めるだけで、プロバイダー effect を再試行しない |
| ルート単位 Batch 所有者 | 記述履歴、再開／再試行計画、行の進行、停止、失敗、最新結果の追従 | ルートごとに1個の `BatchState`。非公開の実行 ID が遅延結果を遮断し、Work から1作品 Paint と局所履歴コールバックだけを借りる |
| ルート単位 Demo 所有者 | デモ設定、デモ記述の選択、反復、タイムアウト／停止、トークン／経過時間、現在結果の保存 | ルートごとに1個の `DemoState`。非公開の実行 ID が停止済み実行の遅延結果を遮断し、Work から1作品 Paint と局所投影だけを借りる |
| 状態を持たない実行機能 | 1回の Paint リクエスト（`/api/paint/stream`）、ストリーム結果、保存直後の投影 | `runCurrentWork` は Work から解決済み既定値と名前付き機能を受ける。Batch・Demo・推敲がこれを使う。ルート／コンポーネント状態と外側実行の所有権は操作へ入らない |
| ルート単位系譜クエリ所有者 | 系譜グラフ・読込・エラー、古い応答の ID 判定、分岐・全体図マージ | ルートごとに1個の `LineageQueryState`。クエリ状態を履歴操作モジュールやページへ複製しない |
| ルート単位履歴閲覧所有者 | 帯の項目・件数・オフセット・選択、絞り込み、ページング／リサイズ、古い応答の ID 判定、ごみ箱要約、外部更新、印の投影、マネージャ連携 | ルートごとに1個の `HistoryBrowsingState` が既存 `HistoryManagerState` を必ず1個だけ生成する。マネージャのリクエスト抑止・キャッシュ・ページサイズ意味論は複製しない |
| ルート単位履歴更新調停者 | スター・リビジョン・共有の楽観的更新、ごみ箱・復元・完全削除の一括調停 | ルートごとに1個の `HistoryMutations`。状態を複製せず、閲覧・系譜所有者と現在作品機能へ名前付き投影だけを渡す |
| 状態を持たない履歴作品操作 | 保存用履歴ペイロード、保存作品の再演、履歴→現在作品への投影、保存済み子・昇格・メモ調停 | `save.ts`、`replay.ts`、`current-work.ts`、`lineage-actions.ts` が型付き入力と名前付き機能だけを受ける。ルート UI と該当する Work または Refinement 所有者が状態と適用判断を保持する |
| ルート単位キャンバスビューポート所有者 | ズーム、実測フィットズーム、パン、ポインタ捕捉、キーボードによるズーム／パン | ルートごとに1個の `CanvasViewportState`。`CanvasPanel` は型付き所有者を受け、ページは全体ショートカットの可否と作品切替時の `fit()` 要求だけを結線する |
| ルート単位推敲セッション所有者 | 単発・グリッド・保存の処理中状態、経過時間／トークン、ファンアウト枠、`AbortController`、候補選択 | ルートごとに1個の `RefinementSessionState`。有効なコントローラーだけが進行・エラー・完了を確定し、調停者とキャンバスビューが型付き所有者を共有する |
| ルート単位推敲調停者 | 対象 ID、前提条件、候補リクエスト転送、ファンアウト／セッション調停、採用・保存調停、履歴再着席、キャンバスフィット | ルートごとに1個の `createRefinementCoordinator`。明示的な型付き Work 部分集合と名前付き履歴・描画・カタログ機能を受け、可変状態やリクエストを複製しない |
| 状態を持たない推敲ファンアウト | 4種類の候補計画、構図シード除外、別カタログ順序、ラベル、有界インデックス実行 | `refinement-fanout.ts` が調停者から型付きスナップショット、1個の `AbortSignal`、名前付き候補ファクトリを受ける。ルート／セッション状態と HTTP 転送は所有しない |
| 状態を持たない推敲候補操作 | 候補→現在キャンバスへの投影、選択スナップショットの逐次履歴保存、古い結果・ID 調停 | `refinement-actions.ts` が型付き候補と名前付き保存・コンテキスト機能を受ける。調停者が投影と保存済み ID を正本 Work 所有者へ適用する |
| キャンバス現在作品ビュー | 現在の作品、四隅の操作子、状態の印、前後移動、書き出し、詞書、空の意匠、ズーム表示 | `CanvasArtworkWorkspace.svelte` が型付き表示プロパティと唯一の `CanvasViewportState` を受ける。`CanvasPanel` はタブ・オーバーレイ構成と共有作品選択を保持する |
| キャンバス生成情報ビュー | 詳細・プロンプト・Score タブ、作品由来情報の表示、ドロワー固有のスクロール要素 | `CanvasGenerationInfo.svelte` が型付き表示プロパティを受けて描画する。開閉、外側クリック／Escape、タブ別スクロール記憶、共有 SVG 計測は `CanvasPanel` が所有する |
| キャンバス鑑賞ビュー | 全画面の作品表示、詞書、前後移動・スター・詞書・閉じる操作子 | `CanvasPresentationOverlay.svelte` が最小限の作品の印と型付き表示プロパティ・コールバックを受けて描画する。開閉状態、ツールバー、Escape、現在の作品と更新は `CanvasPanel` が所有する |
| キャンバス推敲作業場ビュー | 状態を持たない作業場シェルと7個の機能局所ビュー（`Adjust`・`Place`・`ColorCatalog`・`Ground`・`Tool`・`ModelCompare`・`Composition`） | `CanvasRefinementWorkspace.svelte` が7個の機能局所ビューを合成する（旧 `RefinementLanguageCompareView.svelte` は廃止）。各ビューは自分の型付き状態・操作だけを受け、共有スタイルは機能スタイルシート1個に置く |
| ルート単位設定集約とスライス | ナビゲーション・詳細、サーバー・プラグイン操作、モデルプロバイダー操作、ユーザー・グループ操作、本人用 ChatGPT 連携（`chatgpt.svelte.ts`） | `createSettingsController` が5個のルート単位スライスを1回ずつ合成する。集約が唯一のドメイン入口で、スライス状態を複製しない |
| 機能局所の設定ビュー | モデル選択・管理、ChatGPT、描画既定値、画像設定、プラグイン管理、書き出し・クリップボード書き出し、外観、DB、ランタイム、制限値、ユーザー（計13ビュー） | `SettingsModal.svelte` はタブシェル。各機能局所ビューは局所の下書きとマークアップだけを所有し、集約全体ではなく型付き部分機能を受ける |
| 補助機能モジュール | DDL エディタ（`features/ddl-editor/`、CodeMirror 6）、実験的 3D 表示（`features/experimental-3d/`）、構図記録（`features/composition-record/`）、作品名（`features/work-title/`）、画像来歴（`features/image-provenance/`）、全画面ライブラリ（`features/library/`）、書き出し（`features/export/`） | 機能単位の閉じた状態と変換を持ち、ルートシェルへ直接肥大化させない |
| localStorage | UI 言語、設定ダイアログ詳細度、筆致制限を外す（`wild`）、一括再試行、結果ログ、書き出し設定、表示向き | ブラウザ局所 |
| IndexedDB | File System Access API のフォルダハンドル | structured clone が必要で localStorage 外 |
| ユーザーサーバー設定 | カタログ、モデル検査等の `model_settings` スライス | ログインユーザー単位、`user-settings.ts` で集約 |
| 描画ペイロード | カタログ、筆致制限を外す（`wild`）等のリクエスト項目 | `render-payload.ts` の種別ごとの寄与関数 |
| サーバー DB | 履歴、SVG、Score、系譜 | クライアントが信頼済み SVG を決めない |

`+page.svelte` はルート構成シェルとなった。ルート単位所有者を各1回生成し、最上位ライフサイクル、認証画面切替、モーダル・ビュー表示、ビルド表示、短い所有者横断の投影、名前付き機能配線を保持する。`features/work/state.svelte.ts` が現在の単一作品状態と送信／再演／停止を所有し、`features/batch/state.svelte.ts` と `features/demo/state.svelte.ts` が各実行の非同期ライフサイクルを所有する。Work は両所有者へ1作品 Paint と局所コールバックだけを貸す。`features/run/current-work.ts` は状態を持たない1回の Paint 操作に留まる。`features/session/state.svelte.ts` が認証とメンバー設定を所有する。`features/canvas/refinement-coordinator.svelte.ts` が対象 ID と推敲調停を所有し、既存セッション・操作モジュールを再利用する。

2026-09-13 に共有パイプラインへ接続し、`features/pipeline/` を加えた。`PipelineController` は1つのブラウザタブから見たサーバー所有の実行を表し、`POST /api/pipeline/variations` で始め、実行が落ち着くまで保存済みビューを読み直す。DDL の編集は `DdlEditorDialog`（CodeMirror 6 ベースの `features/ddl-editor/`）から送り、選択中の作品に応じて、共有パイプラインで保存した作品なら履歴リンクからのフォーク、旧作品なら `legacy/{id}/fork`、実行中の variation なら `author-ddl`、どれでもなければ direct DDL の新しい variation になる。補完案は `PipelineStatus` が保存済み DDL と変更案を並べて示し、作者の承認・辞退だけを `/executions/{id}/commands` へ送る。同じ `PipelineStatus` が当該リビジョンの診断を示す。

保存済み作品を選ぶと、共有パイプラインで保存した作品は履歴リンクから variation へ、それ以外は旧作品として `/legacy/{id}` へ対応づける。判別中・失敗・選択の失効を新規作品として扱わない。診断は `diagnostics.ts` が上流・下流・資源・relation・レンダラー・カタログの6経路に分けて表示する。画像タブ（2026-10-24）では、Work が `POST /api/pipeline/images` で画像を預け、`PipelineController.fromImage` で `kind: image` の variation を始める。実験的な 3D 表示は `features/experimental-3d/` が持つ。AI 自動推敲と取り合わせは 2026-11-13 に Web から外し、前の AI 自動推敲の子の手の記録は `features/history/ai-move.ts` が系譜のカードの詳細に出す。

以下の Stage 5〜7 の段落は、各分割直後の境界を記録した履歴である。現在の収束後の境界は、上の責務表と Stage 10 の段落を正とする。

Stage 5A では系譜と近い作品のクエリ状態をルート単位の `LineageQueryState` へ置く。リクエスト ID、読込／エラー、グラフ置換、分岐・全体図マージ、リセット無効化、同一履歴の近傍重複除去をここが所有する。`runCurrentWork` には `loadNearby` メソッドを直接渡す。

2026-09-22 に Web の「近い作品」を廃止し、近傍状態、`loadNearby`、作品切替・生成完了時の呼出し、専用 neighbors API と候補リーダーを削除した。現在の `LineageQueryState` は系譜だけを所有し、Work と `runCurrentWork` は近傍取得の機能を受け取らない。上記 Stage 5A の近傍部分は当時の記録である。

Stage 5B では履歴閲覧をルート単位の `HistoryBrowsingState` へ置く。帯・ごみ箱クエリ、ページング、選択同期、絞り込み、リサイズ時のオフセット整列、古い応答の ID 判定、外部保存更新、保存・実行後の一覧更新、印の投影をここが所有する。既存 `HistoryManagerState` を必ず1個だけ生成し、そのリクエスト抑止・キャッシュ・実測ページサイズ規則を複製せずに初期化・更新する。ページは現在作品とブラウザライフサイクルの機能を渡す。

Stage 5C では `HistoryMutations` がスター・リビジョン・共有の楽観的 PATCH とロールバック、ごみ箱・復元・完全削除の一括 POST と更新順を所有する。可変状態は複製せず、`HistoryBrowsingState` と `LineageQueryState` へ名前付き投影を送り、現在キャンバスの再着席だけをページ機能へ返す。

Stage 5D では状態を持たない4モジュールが、保存用 `POST /api/history` ペイロードと一覧再同期、保存作品の再演リクエスト／版比較、履歴項目から現在作品への型付き投影、保存済み子・昇格・メモの複数所有者調停を所有する。ページは解決済みブラウザ設定、翻訳済み文言、ルート対象 ID を渡し、モーダル・タブ・読込状態、`AbortController`、Svelte 代入、キャンバス適用・遅延 SVG、系譜からの描画・推敲操作を保持する。履歴モジュールは `HistoryBrowsingState`、`HistoryMutations`、`LineageQueryState` の状態を複製しない。

Stage 6A ではルート単位の `CanvasViewportState` がズーム、フィットズーム、パン、ドラッグ起点、ポインタ捕捉、キーボード割当を所有する。`CanvasPanel` は個別状態・コールバック群ではなく型付き所有者を受け、`ResizeObserver` の計測とホイール・ポインタイベントを名前付き操作へ渡す。ページは入力欄・モーダル等を除外する全体ショートカットの門と、作品・結果切替時にビューポートをフィットへ戻す合成だけを保持する。推敲、variation、現在結果、キャンバスマークアップはこの段では移動しない。

Stage 6B ではルート単位の `RefinementSessionState` が単発・グリッド・保存の処理中状態、経過時間／トークン合計、ファンアウトの待機・実行・完了、取消し ID、状態、候補選択を所有する。対象リセットは有効なコントローラーを中断・無効化し、遅延コールバックは ID 検査で新しいセッションへ書けない。`CanvasPanel` は個別セッションプロパティではなく型付き所有者を受ける。候補エンドポイント・計画、履歴保存、キャンバス適用、フォールバック確認、対象コンテキスト版、単発描き直し結果の写像はページに残る。

Stage 6C では状態を持たない `refinement-actions.ts` が候補から現在キャンバスへの項目投影と、選択スナップショットの逐次履歴保存ペイロード・順序を所有する。各保存直後のページ所有のコンテキスト述語で古い結果を止め、表示中の同一結果だけが保存済み ID を受ける。ページはセッションロック・状態、対象版、履歴操作、現在状態代入、履歴同期、出力タブ、ビューポートを保持する。候補生成転送・計画・ファンアウトと単発描き直し結果の写像はページに残る。

Stage 6D では状態を持たない `refinement-fanout.ts` が4種類の候補計画、構図シード除外、別カタログのシャッフル・巡回、ラベル、ファクトリ振分け、有界インデックス実行を所有する。ページは現在スナップショット、翻訳済みラベル、1個の `AbortSignal`、解決済み描画上限、名前付き候補ファクトリを渡す。候補の HTTP 転送、入力・フォールバック・対象検証、セッション開始・タイマー・進行・完了、取消し所有権、トークン・状態処理、現在キャンバス適用はページに残る。変奏の操作とシード採番は廃止した。

Stage 6E では状態を持たない `refinement-redraw.ts` がタッチ・配置・読みの単発描き直しシード選択、タッチの `render-svg` リクエストと派生結果 ID、配置・読みの Paint オプション、共通の現在結果投影を所有する。ページは解決済み作品・カタログ・描画入力と名前付き転送・シード・Paint 機能を渡す。前提条件、フォールバック確認、可視系譜親の具現化、単発セッションと読込・エラー状態、履歴再着席、解釈差分、最終 Svelte 代入、出力タブ、タイマー、ビューポート調停はページに残る。候補グリッドリクエスト転送はこの段で移動しない。

2026-09-28 に、ボタンが 2026-07-11 に外れていたキャンバスのその場の演奏・配置・読みの描き直しを、`refinement-redraw.ts`、読みの差分の表示、どこからも開かれない手動推敲のダイアログとともに削除した。上記 Stage 6E は当時の記録である。

Stage 7A では `CanvasGenerationInfo.svelte` が生成情報ドロワーの詳細・プロンプト・Score 表示、作品由来の表示用投影、ドロワー固有スタイルを所有する。`CanvasPanel` は開閉、外側クリック／Escape、選択中タブ、タブ別スクロール記憶、表示中作品からの共有 SVG 計測を保持し、型付きプロパティと名前付きコールバックだけを渡す。抽出したビューはルート／セッション状態、HTTP、現在作品変更を所有しない。

Stage 7B では `CanvasPresentationOverlay.svelte` が全画面の作品表示、詞書、操作子マークアップ、鑑賞専用スタイルを所有する。`CanvasPanel` は開閉、ツールバー、Escape 優先度、現在の作品、前後移動・スター・詞書更新を保持し、最小限の印の投影と名前付きコールバックだけを渡す。抽出したビューは可変所有者、ルート状態、HTTP を持たない。

Stage 7C では `CanvasRefinementWorkspace.svelte` が背景幕、シェル、調整・候補表示、モデル・言語比較表示、推敲専用スタイルを所有する。`CanvasPanel` は出力・ビュー・開閉状態、推敲種別の永続化と DDL 起点補正、振幅・タッチ語所有権、Escape・閉じる、現在作品の URL、全操作を保持する。機能局所ビューは既存の型付き推敲セッション・モデル検査所有者、解決済み表示プロパティ、名前付きコールバックを受け取り、可変所有者や転送を追加しない。

Stage 10 では行数ではなく変更理由に沿って5つの高変更面を収束させた。推敲作業場は状態を持たないシェル配下の機能局所ビュー群（現行7ビュー）、キャンバス現在作品表示は1機能局所作業場、設定状態は1集約配下のルート単位スライス群（現行5スライス）、設定表示はタブシェル配下の機能局所ビュー群（現行13ビュー）、ルートワークフローは Session・Work・Refinement の各1所有者になった。転送だけの層、rune 状態の複製、リクエスト、シリアライズ、ポーリング、追加の await 境界は導入しない。

`features/settings/state.svelte.ts` の設定集約はナビゲーション、サーバー、モデルプロバイダー、ユーザー・グループ、本人用 ChatGPT の5スライスを各1回生成する。ページはログイン済み実行主体と名前付き外部ローダーだけを渡す。`SettingsModal.svelte` はモーダル・タブ構成だけを行い、機能局所ビューへ型付き部分機能を渡す。アカウント・パスワード、API キー、プラグイン、書き出し、外観の下書きは描画する機能局所ビュー内だけに留まる。秘密値は既存操作境界だけを通り、集約状態、確認ダイアログ、エラーへ複製しない。

## CLI 境界

- `ApiClient` は `urllib.request` で `/api/*` と `/health` だけを扱う。
- ランタイムコードは `inku_server` を import しない。`inku_analysis` はラスタ化・解析用の共有パッケージで、サーバーパイプラインを迂回するものではない。
- `paint` / `batch` の自然文モードは `/api/paint`、DDL モードは `/api/compose`、保存時は `/api/history` を利用する。どちらもサーバー内で共有パイプラインを通り、補完案の承認が要る場合は 409 と現在のビューを受ける。画像から描く `paint --image` は `/api/pipeline/images` で画像を預け、`/api/pipeline/variations`（`kind: image`）で始め、`/api/pipeline/executions/{id}/commands` で演奏を求める。作品の DDL 書き出しは `/api/pipeline/history/{id}/ddl-export`、プラグイン検証・プレビューは `plugin --base-url ... validate|preview` を使う。
- 機能試験の送信者として `test_cli_sender_census.py` に検査される。CLI テストがサーバーソースを読む箇所はテスト上の契約照合であり、製品ランタイム依存ではない。

## Android 境界

- `InkuRepository` → `AndroidWorkPipeline` → `SharedAuthoringPipeline` / `SharedPipelineHost` → `NativePipelineBridge`（JNI）→ 共有 `inku-app-logic` / `inku-pipeline` / `inku-ddl` / `inku-render` / `inku-display` / `inku-svg-raster` → Room（スキーマ v18）という端末内フロー。
- `SharedPipelineHost` は1実行の呼出しを直列化し、コアが返した effect を実行する。プロバイダー effect は `SingleAttemptModelEffectProvider` が1回だけ送り、再試行・フォールバック・応答の判定は Rust に残す。可視 DDL と authority の CAS 保存、アクション ACK、実行スナップショットは `RoomSharedPipelineStore` が持つ。
- `RoutingModelProvider` は端末内 LiteRT-LM（Gemma 系、「型で描く」専用）、Gemini、Anthropic、OpenAI 互換の外部プロバイダーを選ぶ。OpenAI 互換・Anthropic・Gemini の要求本文と応答の読み方（temperature、thinking 量、スキーマ変換、出力上限）は JNI の `providerWire` から共有コアの `provider_wire`（`inku.provider-wire.v1`）を呼ぶ。ホストはコアの本文バイト列へ鍵を指定ヘッダーに足して送り、受けた本文をコアへ返す。鍵・HTTP・流量・観測はホスト、LiteRT-LM はホストに残る。ChatGPT でサインインの本文、SSE の流れの読み、失敗の分類、本人のモデル一覧の読みも、2026-10-17 から同じ `provider_wire` を使う（2026-11-15 から名は `service: "chatgpt"` を付けた `sign_in_request` 等。古い `chatgpt_*` の名はコアが断る）。
- 端末内の Vision モデルでは構図を読まない（作者の決定 2026-10-17）。`composition.read` は `!isLocalVisionModel(modelId)` で、外部プロバイダーでは true を保つ。サーバーの常に true という設定との意図的な差であり、プロバイダー解決はサーバーに揃えたままとする。
- 保存済み Score の再演は復元した資源ポリシーの下で `renderSaved` を使う。端末専用の旧 9:5 形式だけ `AndroidRenderHost`（JNI の `renderWithSvgLimit`）を使う。
- エンジン同一性とレンダラー参照は同梱 Rust コアから取得し、Kotlin に版リテラルを持たない。
- 通常の画面表示は共有 `inku-display` の Skia（`AndroidDisplayRenderer`、`NativeDisplayBridge`）で、Web の Chrome と同じ見え方にする。サムネイル、推敲、PNG 書き出しは保存済み／現行 SVG を `inku-svg-raster` でピクセル化する。AndroidSVG と Kotlin レンダラーフォールバックは無い。
- 記述からの実行は、サーバーと同じく構図の読みの後に法則の段（`choose_laws`）と配色の段（`choose_colors`）を通す（2026-10-21 から）。AI 自動推敲と取り合わせは 2026-11-13 に全アプリから外した。古い作品の記録は読む。
- 記述ハッシュ `dh1`、描画ハッシュ `rh3`、正準 JSON、指示言語の正規化・判定は `NativePipelineBridge`（JNI）から共有コアを呼ぶ。Kotlin に同じ規則の写しは持たず、系譜の正準 JSON も同じ入口を使う。
- 保存作品のてざわり・支持体・配色の候補と差し替えは、JNI の `savedVariants` から共有コアの `inku.saved-variants.v1` へ委譲する。Kotlin は JSON と大きな整数を保つ転送・保存を担い、規則の写しを持たない。配色の子はコアの `{color_arrangement_index, catalog_id}` を保存する。
- プラグインの常駐インストールは持たず、DDL ファイル読込時に同梱定義を一時解決する（既定同梱の `Nature.leaves` は利用可能）。3D ビューア、作品バックアップ、標準カメラからの画像タブ起動を備える。
- Kotlin が所有するのは UI、プロバイダー設定と通信、カメラ画像の前処理と端末内ローカル LLM、ホストオプション、Room・履歴、コアへ渡す JSON の転送である。保存済みのハッシュを書き換える移行は行わない。旧 Kotlin の型を埋める／中間フィルタ／補完（旧 Stage 1 / 1.5 / 2）と Score coerce は廃止済みで、ランタイムフォールバックは無い。

## Apple 境界（macOS / iPad / iPhone）

- 4つの Swift パッケージ（`Packages/InkuCore`・`Packages/InkuHost`・`Packages/InkuPersistence`・`Packages/InkuExport`）を共有 UI（`Sources/InkuUI`）が束ね、プラットフォーム別のシェル（macOS の `Sources/InkuMac`、iPad / iPhone の `Sources/InkuIOS`）が起動する。
- 実行フローは `SwiftUI（InkuUI）` → `PipelineHost.swift`（`InkuHost`）→ UniFFI（`InkuCore` の XCFramework）→ 共有 `inku-app-logic` / `inku-pipeline` / `inku-ddl` / `inku-render` / `inku-display` / `inku-svg-raster` → GRDB（`InkuPersistence`、スキーマ v13）という端末内完結フローであり、サーバー API は呼ばない。
- プロバイダー通信は `InkuHost` が `URLSession` と Keychain（API キー・OAuth トークン保存）で担い、OpenAI・Sign in with ChatGPT・Anthropic・Gemini・Ollama・LM Studio・MLX に対応する。要求本文の組み立て、SSE の読み、失敗の分類はすべて UniFFI 経由で共有コアの `provider_wire`（`inku.provider-wire.v1`）を呼ぶ。
- 作品の同一性（`dh1`・`rh3`・正準 JSON）、指示言語、記述ラベル、保存作品のてざわり・支持体・配色（`inku.saved-variants.v1`）、既定値と制限値（`shipping_defaults.rs`）、作品パック（`.inku`）の規則はすべて UniFFI で共有コアを呼ぶ。Swift には同じ規則の写しを持たない。
- 記述からの実行は、言葉で描く・型で描くの両経路と構図の読み・法則の段・配色の段を持つ（サーバー既定と同一）。画像から書く作品も端末内ホストで実行する。
- 通常の画面表示は `inku-display` の Skia。macOS 限定で、Apple silicon の拡大の窓は `inku-display-gpu` を別プロセスとして起動し、標準入出力で窓の要求とピクセルを受け渡す（GPU ドライバがそのプロセスを終わらせてもアプリは落ちない。100% の画は CPU のまま）。
- `InkuExport` が SVG（`display`・`editable`・`compat`・`live` の4プロファイル）・PNG・カード・アニメーション・作品パック（`.inku`）の書き出しと取込を担う。macOS はさらに v2 プラグインパッケージ（JSON / zip）のインストール・管理と Web 登録済みの 3D ビューア資産（`Sources/InkuUI/Resources/ddl3d`）の埋め込み表示を持つ。
- Swift が所有するのは UI、プロバイダー設定と通信（URLSession・Keychain）、GRDB の保存と SQLite Backup API によるバックアップ、ホストオプション、OS のライフサイクルである。Apple アプリの版（`apple/VERSION` = `1.1.6`、`apple/BUILD_NUMBER` = `22`）はサーバー／Web と別に採番する。

## i18n と UI トークン

| 正本 | 実装 |
|---|---|
| 日本語／英語 UI パック | `web/src/lib/i18n/ja.ts`, `en.ts`, `types.ts` |
| 英語 UI 用語 | `docs/i18n/glossary.md`（対応表）、`web/src/lib/i18n/GLOSSARY.md`（規則）、`npm run lint:i18n` |
| 歳時記表示 | ログイン後の `GET /api/saijiki` でサーバーテーブルから読み込み |
| ボタン寸法・アクション／アクセント色 | `web/src/routes/+page.svelte` の `:root` トークン |

## 根拠対応

`SYS-WEB`, `SYS-CLI`, `SYS-ANDROID`, `SYS-MACOS`, `PIPE-HOST`, `PIPE-MACHINE`, `PIPE-WIRE`, `PIPE-REFINE`, `PIPE-DISPLAY`, `PIPE-IMAGE`, `WEB-FEATURES`, `WEB-REGISTRY`, `WEB-I18N`。主要パスは図中に記載した。
