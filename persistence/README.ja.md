# 共通保存契約


作品パックは [形の正本](workpack.ja.md) に従い、契約の共通の論理欄を運ぶ。注記・奥書はパック側の欄であり、host の他の拡張は運ばない。
このディレクトリはServer、Android、AppleクライアントのSwift adapterが共有する論理SQLite保存境界を定義する。全hostが同じDBファイルを開くという意味ではない。Swiftの共通packageはmacOS 15／iOS 18向けで、現在のmacOS appが使用する。iOS app自体は未実装である。

正本の優先順は、製品の意味を定義する`SPEC.ja.md`、論理項目・encoding・host mappingを定義する`contract.json`、制約を実行できる`reference/logical-projection-v2.sql`、小さい言語非依存の`fixtures/`、各hostの物理adapterである。v1のreference SQLは旧入力の歴史的定義として残す。

`fixtures/history-minimal.json`は現行v2、`fixtures/history-legacy-v1.json`は旧二本文JSONの入力例であり、新形式の出力ではない。

系譜の世代は core の `lineage_generations` で数える。host は数える節を順に並べ、読める主親の辺を渡す。同じ鎖で再訪する節に達したらそこで止まり、鎖を逆にたどって世代を割り振るため、輪の値は数え始める順で決まる。各 host が照合に使う共通例は [lineage-generations.json](fixtures/lineage-generations.json)。

## 論理保存と物理保存

Server registry v5の`image_provenance`と`image_ddl`はServerのhost拡張として列を分類する。共通historyの必須項目へは加えず、他hostへ同名の物理列を要求しない。来歴と画像参照・DDL経過を保存し、画像bytesは保存しないという既存の画像入力仕様に従う。

作品を描いた端末と build は、history の `optional_common` の欄 `render_platform`・`render_build_number`（2026-12-07、[作品パック](workpack.ja.md)）。Server は両方を列に対応づけるので、`render_build_number` は Server の host 拡張から外れた。Server registry v13 `render_platform_history` は null 可の列 `render_platform` を足し、その 1 回の移行の中だけで、`render_build_number` が空でない作品を `server` にする（それまでの取り込みは build を書かなかったので、build のある作品はどれもこの Server が描いた）。後の起動では繰り返さない。v13 の後に取り込んだ作品は、端末の名なしで build を持ちうるからである。Server registry v14 `history_model_indexes`（2026-12-08）は、ライブラリのモデルの絞り込みのために、モデルの 2 つの欄それぞれの式 `coalesce(trim(<欄>, ' \t\r\n'), '')` と `trashed` の索引 `ix_history_stage1_model_value`・`ix_history_stage2_model_value` を足し、行も列も変えない。論理契約の外の Server の物理の事柄である。Android と Swift の対応づけは各段で足す。

論理recordは`history`、`lineage_nodes`、`lineage_edges`。Serverの`history`に対しAndroidは`history_items`、`at`に対し`created_at`、`input`に対し`original_input`、`ddl`に対し`normalized_ddl`、`score`に対し`score_json`、`svg`に対し`display_svg`を使う。物理名の一致でなく、意味・NULL区別・encoding・制約が一致することを要求する。

Androidの現行物理正本は生成済み[Room schema 20](../android/app/schemas/app.inku.mobile.data.db.InkuDatabase/20.json)。`history_items.normalized_ddl`と`ddl_source_origin`はともにNULL可のTEXTであり、旧`expanded_ddl`列を持たない。共通checkerはServer、Android、Swiftの現行schemaを契約v2へ照合する。

Swiftの実装は[InkuPersistence](../apple/Packages/InkuPersistence/Package.swift)。GRDB 7.11.1を[SwiftPMの解決記録](../apple/Packages/InkuPersistence/Package.resolved)で固定する。[物理schema v1のSQL](../apple/Packages/InkuPersistence/Sources/InkuPersistence/Resources/schema-v1.sql)に順次移行v2〜v20を適用した[現行schema export](reference/swift-schema-v20.json)が正本である。v14 は保存文脈の定義本体と参照を保持する。v13 は保存文脈を共通 core の形に移行する。v12は取り込んだ推敲の文脈に加え、annotation・奥書・未読語とprovider送信予算を含む11 tableで、v8は作品ごとの描画条件を、v9は効果のACKに要約値を持つ。v10は歳時記を移行し、v11は実行の最終書込時刻を記録する。版は論理契約v2、Room 16やServer registry v4とは独立している。[SavedWork／LineageNode／LineageEdge](../apple/Packages/InkuPersistence/Sources/InkuPersistence/Records.swift)は全共通項目を保持する。各Apple hostのDBはローカルのApplication Supportに置き、Server／AndroidのDBをSwift DBとして直接開いたり、macOS／iOSでlive DBファイルを共有したりしない。

`required_common`は宣言した全hostが保存または決定的に公開する事実、`optional_common`は共通の意味を予約しproducerのないhostによる省略を許す項目。認証・管理・端末固有のprovider/model/cacheはhost拡張である。

Androidの`render_seed`、`composition_seed`、`render_wild`は専用列が正本。`render_metadata_json`の一致値はrender identity用の整合性echoであり第二の書込authorityではない。専用列のない色map等は既存JSON pathで対応付ける。

## 契約v2の指示書

保存・表示・編集・再描画の本文は`ddl`だけ。旧JSONの入力境界と明示的なDB移行では、本文のある`ddl`を優先し、本文がない場合だけ旧`expanded_ddl`の本文を移す。両方に本文がなければ元の`ddl`のNULL・空文字・空白を保持する。採用した文字列をtrim、Unicode正規化、改行変換、compile、再描画しない。

本文なしの判定に使う空白は、U+0009–000D、0020、0085、00A0、1680、2000–200A、2028、2029、202F、205F、3000の固定集合だけ。`contract.json`のcodepoint一覧と`fixtures/ddl-selection.json`がServer・Android・Swift・旧JSONで共有する境界を定める。Swiftの`DDLSource`もこの固定集合で判定する。U+001CやU+200Bは本文あり。

`ddl_source_origin`はoptional commonで、NULLまたは`legacy_expanded`。旧expanded本文を移した事実だけを記録し、第二の本文やauthoring authorityではない。NULLから作者・工程を推測しない。export/importで由来を保持し、旧作品のauthorityは`legacy_unknown`のまま。過去の親子input DDL比較では`legacy_expanded`を入力不明として扱う。通常のfork/replayは統合`ddl`を使用し、新作品は現在のpipelineで確定したdocumentとauthorityを保存する。

## NULLとidentity

- NULLの`source_text`は独立したsource記録より古い作品を意味する。readerは`input`を返せるが保存NULLを書き換えない。
- NULLの`sketch_state`は`off`、NULLの`compose_fallback`は記録済みの`none`と異なる。
- 時刻`at`はUnix epoch millisecondsのINTEGER。`render_seed`、`composition_seed`、`variation_seed`は符号なし十進TEXTをそのまま保持し、signed INTEGERやJSONのDoubleへ変換しない。
- Swift adapterは未知のstate／fallback文字列や保存JSON内の未知項目を推測・正規化しない。保存文字列の空白・改行も保持する。
- `render_hash`は非unique。同じ描画を2回保存すれば2作品である。history主キー衝突は置換せず拒否する。
- 保存移行は`rh3`、`dh1`、Score、canonical SVGを再計算しない。

## 現行runtimeと確認の順序

Swift の現行物理 schema は [v20](reference/swift-schema-v20.json)。v20 は歳時記 v5 への移行の記録と一度だけ置くための印を `saijiki_migration` に保存する。v19 は null 可の列 `history.render_platform`・`history.render_build_number`（作品を描いた端末と build。`optional_common` なので作品パックには値がある時だけ載る）を足し、この移行の中で 1 回だけ、この DB で描いた作品のうち保存文脈に build がある物を埋める。replay 系の子・取り込んだ作品・build の無い作品は NULL のまま。v18 は null 可の列 `history.kotei_requested`（工程の語の記録、P9。`optional_common` なので作品パックには値がある時だけ載る）を足し、既存の行は NULL のままにして後から埋めない。v17 は null 可の列 `history.title`（Server の作品名。`optional_common` なので作品パックには名がある時だけ載る）を足し、既存の行は NULL のままにする。v16 は起動時に検査した revision の印を小さな別の表に持ち、検査が済んだ実行を読み直さない。v15 は経路の無い作品のうち保存文脈に記述の読みがあるものの経路を補い、その列だけを書く。v14 は保存文脈の定義本体を参照で共有し、読み出す時に共通 core で展開する。v13 は保存文脈を共通 core の形に移行する。v12 は取り込んだ作品の推敲の文脈を作品 ID ごとに保持する。v11 は実行記録の最終書込時刻を追加し、既存の行には移行時刻を入れる。v10 は検証した控えを作って歳時記 v3 の作品を v4 へ移し、effect の二つの digest と過去の実行記録を保持する。以下の旧版への移行説明は当時の記録である。

ServerはSQLAlchemy/SQLite、AndroidはRoom/SQLiteの物理schemaを所有する。Serverの`db.init_db()`はcomposition façadeであり、新規DBを現行schemaで作り、旧二本文DBは明示的な手動DDL移行が必要として通常起動を拒否する。移行後の起動でもregistry/checksum、必要列、廃止列の不存在、FTSを確認する。凍結した旧schema/adapterは旧backupの隔離復元に使い、新規DBの定義で旧schemaを代用しない。

Serverの`db.add_item()`、Androidの`InkuRepository.saveResult()`、Swiftの[InkuDatabase.save／commitEffect](../apple/Packages/InkuPersistence/Sources/InkuPersistence/InkuDatabase.swift)はhistory・lineage node・任意edgeを1 transactionで保存する。thumbnailはcanonical保存後の派生物。全hostはhistory/nodeの一対一、childごとの親1つ、self-edge拒否、非unique render hash、主キー衝突拒否を保存境界で強制する。Androidのv1–9だけの一度きりresetと、v10以降の非破壊移行を区別する。

Swiftは一つの`InkuDatabase` actorとGRDB `DatabaseQueue`がwriterを所有する。新規DBは物理schema v3で作る。既存DBはwriterを開く前に読み取り専用で`user_version`、schema object、適用記録を照合し、既知の完全なv1／v2だけを保存値・snapshot・ACKを保持して原子的にv3へ移行する。未知・将来・部分schemaは版番号から推定せず拒否し、destructive fallbackを設けない。`provider_rate_state`はprovider IDごとの予約・日次要求数・待機期限・旧JSONの取込記録を保持するhost拡張であり、送信前の更新をSQLiteの即時transactionで直列化する。

Swiftの[PipelineHost](../apple/Packages/InkuHost/Sources/InkuHost/PipelineHost.swift)が扱うdocumentとauthoring authorityはopaqueなexecution snapshotに保持する。`ddl_source_origin`からauthorityを補わず、authorityのrevisionとSQLite保存revisionを混同しない。`compareAndSwapExecution`は保存revisionの一致を要求する。`commitEffect`は次snapshot／revision、ACK、任意のhistory／node／edgeを一つのtransactionで確定し、成功ACKはDB commit後に返す。同じeffect IDの同一snapshot・ACK・保存payloadによる再試行は元の結果を返し、保存を重複させない。同じIDの異なる内容、および新しい書込みの古い保存revisionはconflictとして拒否する。実行状態の読出しだけで中断したprovider requestを自動再送しない。

Swiftのmanual backupはSQLite Backup APIでWALを含む整合snapshotを作り、schema／integrity／保存値を検証した後、sidecar不要の単一SQLiteファイルとして新規保存先へ公開する。既存backupを上書きしない。restoreはpipelineを止め、原backupを読み取り専用で保持したまま隔離snapshotを検証し、Backup APIでactive DBを置き換える。DB本体だけのfile copyをbackupとして扱わない。

SQLite backupは作品・系譜・execution／snapshot／ACK、annotation・奥書・未読語とprovider送信予算を含む取り込んだ推敲の文脈も含む全11tableを対象とする。既知のv1／v2 backupは隔離snapshotをv3へ移行してから復元する。復元直前の送信予算・待機期限・旧JSON取込記録を隔離snapshotへ保守的に統合し、古い作品backupで当日の上限をリセットしない。DBに隣接する現在の`providers.json`は[ProviderSettingsStore](../apple/Packages/InkuHost/Sources/InkuHost/ProviderSettings.swift)が別に保存し、API keyはKeychain、Personal ChatGPTの資格情報は別の暗号化vaultに保持するため、SQLite backup／restoreにこれらのファイル・credentialは含まれない。Swiftの自動backupは検証成功したsnapshotだけを世代管理し、検索は全件SQLで行う。専用FTS indexと旧Server／Android物理DBのimportは未対応。旧history.json配列は現行Webの復元形式ではなく、`DDLSource`の旧本文選択helperやDDL＋plugin package importとは別の境界である。

## Serverの手動移行

新規DBはregistry v7 `draw_options_history`。既存v4 `single_history_ddl`・v5 `image_input_provenance`・v6 `all_works_in_history`は通常起動で`migration-backups/<stem>-pre-v7-<ns>.db`へ確認済みsnapshotを作る。nullableなTEXT列`image_provenance`・`image_ddl`（v4のみ）と、nullableな`draw_route`・`sketch_requested`・`composition_requested`を追加し、registryをv7へ進める。v5以前では`lineage_only`の作品・節を`normal`・`active`へ変える。これらは一つのtransactionで行い、既存行の追加列はNULLのまま。失敗時は変更をrollbackし、snapshotは保持する。以後の起動は照合だけを行う。

旧二本文のv3からの手動移行はv3行を保持してv4行を追加し、その後の通常起動でv7へ進む。`server/scripts/migrate_history_ddl.py`は通常APIを起動せず、明示したcanonicalな既存DBだけを扱う。SQLite 3.35以降の`DROP COLUMN`が必要。既知の元schema fingerprintとregistry/checksumを照合し、未知・部分状態を拒否する。

Serverの`server/`から、まず読み取り専用で確認する。SHAには選択したproduct commitの40桁を指定する。

```sh
uv run python scripts/migrate_history_ddl.py \
  --database /absolute/path/inku.db --source-commit '<exact-product-sha>' --dry-run
```

本番でのapplyは書き込みをロックし、処理中の保存を終え、APIを停止した後に行う。確認したfingerprintと、新規のprivate report pathを指定する。

```sh
uv run python scripts/migrate_history_ddl.py \
  --database /absolute/path/inku.db --source-commit '<exact-product-sha>' \
  --expect-fingerprint '<verified-source-fingerprint>' \
  --report /absolute/private/path/migration-report.json --apply
```

SQLite Backup APIでWALを含む写しを作り、DB隣の`migration-backups/`へowner-onlyで保持する。writer lock取得後、schema・registry・全persistent値がその写しと一致することを確認する。不一致は変更前に拒否する。本文選択・由来列の追加・旧列削除・全保存値とrowid/link/FTS/integrityの照合・registry更新は一つのtransactionで行う。reportは準備済み・commit中・成功またはrollbackの状態を記録する。移行済みDBへの二度目のapplyは変更せず終了する。

旧v1/v2や受入済みpre-registry backupは、`--database`に原本、`--restore-copy`に存在しないcanonicalな保存先を指定して`--apply`する。凍結した旧schema/coordinatorで新コピーをv3へ復元し、その検証済みpostimageを統合する。原本を変更しない。登録済み旧DBも既知の物理schemaだけを受け入れ、未登録の形を旧版と推定しない。復元とDDL統合は別phaseであり、reportに双方の識別を残す。

コピー・backup・失敗reportを自動削除しない。不明な終了状態から自動再送・再起動しない。commit前の失敗はrollbackを確認し、commit後の切り戻しは新DBを保全して移行前backupと旧コードを組で復元する。新版を起動する前にregistryと物理schemaと成功reportの一致を確認する。

## 旧Server schema fingerprint

`sha256-canonical-sqlite-master-v1`は行でなくschema objectをfingerprintする。`sqlite_master`のtable/index/trigger/viewを読み、`sqlite_`と派生`history_fts` prefixを除き、identifier/literalを変えずSQLの空白を折り畳み、type/name/table順のcanonical UTF-8 JSONをSHA-256でhashする。FTSの存在は別に確認する。明示的に受入済みのfingerprintだけ移行を許し、registryがないだけでは対応版と見なさない。

本番fingerprintの実行証拠はprivate記録に置き、公開ファイルにhost path、行本文、credential、配備構成を含めない。

## 検証

`server/`から実行する。checkerはsourceとexport済みschemaだけを読み、開発・本番DBを開かない。宣言したhost mappingと実際のschemaが違う状態を成功としない。

```sh
uv run python scripts/check_portable_persistence_contract.py
uv run pytest tests/test_portable_persistence_contract.py -q
```

Swift mappingだけを確認する場合は`uv run python scripts/check_portable_persistence_contract.py --swift-only`を使う。checkerはbundled SQLから一時的なin-memory DBを作ってschema export、Codable mapping、固定DDL空白集合と制約を照合する。Swift adapterの限定した確認は[PersistenceBoundaryTests](../apple/Packages/InkuPersistence/Tests/InkuPersistenceTests/PersistenceBoundaryTests.swift)にあり、DDL／NULL、衝突と系譜rollback、ACK／CAS、WAL backup／restore、未知schema拒否を一時DBで扱う。変更が防ぐ具体的な失敗に必要な確認だけを選ぶ。
