// Every Web tooltip site (each `<Tooltip` with its `text=`, and each `title=`, in the `.svelte` files under web/src,
// in file order) and the Swift counterpart chosen for each, or why the single-user app has none.
// `apple/scripts/list-web-tooltips.py` lists the sites; `--compare` compares its per-component counts with this table.
// History (the table was first made from Build1162, 7a0f0180, 173 sites):
// AIRefineModal, RefinementAdjustView and WorkActionMenu follow the touch removal at
// 8273b3ef82b95ba1d729eed7a21a7755867bd3bf and reading removal at 074bc00a984c9a65cfbc31ae1cddd1f20503ca8e,
// verified through d7cd05f7b1ae198fe62cac6d2497748f30446313: 168 sites remain; other mappings keep their baseline.
// 2026-10-18 (Web Build1260): the share controls the single-user Web hides and the held note, a paragraph, are excluded.
// 2026-10-18 (Web Build1267, 6ce57e952): the 3D experiment's two sites, the 2D/3D switch's Tooltip and the viewer
// frame's `title=`, are added with the app's 3D view: 170 sites.
// 2026-10-20 (Web Build1294, fb2414e18): the juxtaposition menu item's `title=` (the held reason) is added with the
// app's juxtaposition: 171 sites.
// 2026-10-21: autonomous refinement no longer has color/layout cost tooltips: 169 sites.
// 2026-11-01: update moved markers and paths and restore the AppRail build tooltip.
// 2026-11-07: rebuilt against the Web at product d7971e497 (189 sites). The `web:` lines are that commit's lines,
// no longer Build1162's. Markers now point at the components that draw the tooltip (LibraryPreviewPanel,
// LineageDetailsView, the shared metaField), not at unused strings left in LibraryView. The check also counts the
// Web's sites per component, so a tooltip added to the Web fails it until the table has a row.
// 2026-11-12: the model choice's floats are gone (author, Web product 62fead382): the not-recommended card's and
// the chosen model's tooltips (ModelSelectionSettings) and the no-response purpose tooltip
// (ModelAdministrationSettings noResponseTitle): 186 sites.
// 2026-11-13: the juxtaposition item is gone from the work menu with the AI refinement process (author, Web product
// a3a2ef002; WorkActionMenu.svelte:148): 185 sites.
// 2026-12-06 (Web Build 1579, 9a71def1a): the library description's "…" and "▴" are two sites
// (HistoryDescription.svelte), the card's top-left number is the batch number (`.manager-batch-line`, in place of
// `.manager-generation`), and "G" with the generation follows "#" on the card and in the list (`.hash-generation`):
// 204 sites. The HistoryDescription and HistoryManager `web:` lines are that commit's lines.
// 2026-12-07 (Web Build 1592, 09b3ea29c): the lineage map's round close button in its top-right corner
// (LineagePanel.svelte:710); the header's "close map" button it replaces had no tooltip: 205 sites. The LineagePanel
// `web:` lines are that commit's lines.
// 2026-12-07 (Web Build 1595, 7a3c875b4): the status line's item icon (`StatusLineIcon.svelte:38`, its `title=` is
// the item's word, which the icon replaces): 206 sites. One row for the component; Swift's is the shared metaField's
// icon, named and with its bubble.
// 2026-12-08 (Web Build 1603, 77439c965): the model filter's menu in the library (HistoryManager.svelte:1099) and in
// the history strip (HistoryStrip.svelte:273), each a `Tooltip` round `LibraryModelFilterSelect`: 208 sites. Only
// these two rows carry that commit's lines.
// 2026-12-08 (Web Build 1608, 1c8aed426): the Work tab's button that folds the title and thesis lines
// (`CanvasPanel.svelte:819`, `.work-header-toggle`): 209 sites. The CanvasPanel `web:` lines, HistoryStrip's
// `text.full` line and the two model filter rows are product 575c5e968's lines.
// 2026-12-10 (Web Build 1642, 627b108ce): the rail's Help link (`AppRail.svelte:177`), macOS only in Swift: 210 sites. Only this
// row carries that commit's line.
// 2026-12-11: the macOS help bubble says "使い方をブラウザで開く" (author), adapted from tooltipAppRailHelp in
// ServerTips.adaptedKeys like tooltipSketchToggle; the row keeps its key and its count: 210 sites, 199 equal.
// Onpu adds the Listen/Stop bubble. The Web-only seek debug control is excluded.
// 2026-12-25 (Web Build 1761): 223 sites. The limits' and the unread words' "i" are one component (InfoMark), so their
// own rows are gone; the nine places moved to PlacePads; the importing button, the derivation in the lineage card, its
// details and the generation information carry a bubble. Moving things in the picture has four sites: the dot on the Work
// tab, the menu item, the hand button and "Change the placement" while things are moved. Only the rows changed that day
// carry that Web's lines.
// Bubbles of moving things that Swift has and the Web has no row for: the nine places of the list (one PlacePads row for
// both users on the Web), and Keep this while something is drawn.
// 2026-12-26 (Web Build 1765): 229 sites. The Examples button beside New and the two arrows of the examples' settings
// are added. The exhibition's three new bubbles (Museum, MoviePanel) are excluded as its other one is.

/// One Web tooltip site and the Swift source that carries it, or why the single-user app has none.
struct TooltipParityEntry {
    let web: String
    let swift: String?
    let marker: String?
    let excluded: String?
    init(web: String, swift: String, marker: String) { self.web = web; self.swift = swift; self.marker = marker; self.excluded = nil }
    init(web: String, excluded: String) { self.web = web; self.swift = nil; self.marker = nil; self.excluded = excluded }
    var component: String { String(web.split(separator: ".").first ?? "") }
}

let tooltipParityTable: [TooltipParityEntry] = [
    .init(web: "ListenButton.svelte:120", swift: "Audio/OnpuListenButton.swift", marker: "tooltipCanvasListen"),
    .init(web: "ListenButton.svelte:139", excluded: "Apple の音譜再生には開発用の継ぎ目シーク操作が無い"),
    .init(web: "ListenButton.svelte:152", excluded: "Apple の音譜再生には早送り操作が無い"),
    // The Mac and the iPad show the Web's exhibition page as it is; only its launcher is the app's own button.
    .init(web: "MoviePanel.svelte:64", excluded: "Apple の展示の頁は動画の保存をまだ出さない"),
    .init(web: "Museum.svelte:312", excluded: "展示の中の操作は Web の頁がそのまま出す"),
    .init(web: "Museum.svelte:319", swift: "Views/CreationControls.swift", marker: "model.display.webCopy(\"museumLaunch\", \"\")"),
    .init(web: "Museum.svelte:370", excluded: "展示の中の操作は Web の頁がそのまま出す"),
    .init(web: "AppRail.svelte:85", swift: "Views/AppRailView.swift", marker: "serverKey: \"tooltipAppRailToggle\""),
    .init(web: "AppRail.svelte:98", swift: "Views/AppRailView.swift", marker: "serverKey: \"tooltipAppRailLogo\""),
    .init(web: "AppRail.svelte:112", excluded: "単一利用者アプリに利用者メニュー・プロフィールが無い"),
    .init(web: "AppRail.svelte:136", swift: "Views/AppRailView.swift", marker: "serverKey: \"uiModeLabel\""),
    .init(web: "AppRail.svelte:160", swift: "Views/AppRailView.swift", marker: "\"tooltipsHide\" : \"tooltipsShow\""),
    // The key is shared; the macOS text is adapted (the browser, not a new tab).
    .init(web: "AppRail.svelte:177", swift: "Views/AppRailView.swift", marker: "serverKey: \"tooltipAppRailHelp\""),
    .init(web: "AppRail.svelte:175", swift: "Views/AppRailView.swift", marker: "serverKey: \"tooltipAppRailSettings\""),
    .init(web: "AppRail.svelte:183", swift: "Views/AppRailView.swift", marker: "serverKey: \"tooltipAppRailTheme\""),
    .init(web: "AppRail.svelte:192", swift: "Views/AppRailView.swift", marker: "serverKey: \"tooltipAppRailLang\") + \": \" + name"),
    .init(web: "AppRail.svelte:204", swift: "Views/AppRailView.swift", marker: "tooltipValue(\"\\(display.webCopy(\"appInfoBuildLabel\""),
    .init(web: "AuthPanel.svelte:46", excluded: "ログイン画面（AuthPanel）は単一利用者アプリに無い"),
    .init(web: "AuthPanel.svelte:79", excluded: "ログイン画面（AuthPanel）は単一利用者アプリに無い"),
    .init(web: "BatchPanel.svelte:248", swift: "Views/BatchPanelView.swift", marker: "serverKey: \"tooltipInputClear\""),
    // The three tiles share one tile builder; each carries its own sentence (2026-11-09).
    .init(web: "BatchRunSummary.svelte:15", swift: "Views/BatchRunSummaryView.swift", marker: "inkuTooltip(display.tooltipValue(sentence))"),
    .init(web: "BatchRunSummary.svelte:19", swift: "Views/BatchRunSummaryView.swift", marker: "inkuTooltip(display.tooltipValue(sentence))"),
    .init(web: "BatchRunSummary.svelte:24", swift: "Views/BatchRunSummaryView.swift", marker: "inkuTooltip(display.tooltipValue(sentence))"),
    .init(web: "BatchRunSummary.svelte:33", swift: "Views/BatchRunSummaryView.swift", marker: "inkuTooltip(display.tooltipValue(sentence))"),
    .init(web: "BatchRunSummary.svelte:37", swift: "Views/BatchRunSummaryView.swift", marker: "inkuTooltip(display.tooltipValue(sentence))"),
    .init(web: "CanvasPanel.svelte:761", swift: "Views/CreationView.swift", marker: "serverKey: \"tooltipCanvasTabCanvas\""),
    .init(web: "CanvasPanel.svelte:764", swift: "Views/CreationView.swift", marker: "display.tooltip(lineageTab.tooltip)"),
    .init(web: "CanvasPanel.svelte:775", swift: "Views/CreationView.swift", marker: "inkuTooltip(display.tooltipValue(tooltip ?? value))"),
    .init(web: "CanvasPanel.svelte:787", swift: "Views/CreationView.swift", marker: "inkuTooltip(display.tooltipValue(tooltip ?? value))"),
    .init(web: "CanvasPanel.svelte:789", swift: "Views/CreationView.swift", marker: "inkuTooltip(display.tooltipValue(tooltip ?? value))"),
    .init(web: "CanvasPanel.svelte:791", swift: "Views/CreationView.swift", marker: "inkuTooltip(display.tooltipValue(tooltip ?? value))"),
    .init(web: "CanvasPanel.svelte:793", swift: "Views/CreationView.swift", marker: "inkuTooltip(display.tooltipValue(tooltip ?? value))"),
    .init(web: "StatusLineIcon.svelte:38", swift: "Views/CreationView.swift", marker: "named(label, tooltip: display.tooltipValue(label))"),
    .init(web: "CanvasPanel.svelte:819", swift: "Views/CreationView.swift", marker: "tooltipValue(display.webCopy(workHeaderCollapsed ? \"workHeaderExpand\" : \"workHeaderCollapse\""),
    .init(web: "CanvasPanel.svelte:874", swift: "Views/CreationView.swift", marker: "serverKey: \"tooltipCanvasNavLatest\""),
    .init(web: "CanvasPanel.svelte:877", swift: "Views/CreationView.swift", marker: "serverKey: \"tooltipCanvasNavNewer\""),
    .init(web: "CanvasPanel.svelte:1034", swift: "Views/CreationView.swift", marker: "serverKey: \"tooltipCanvasNavOldest\""),
    .init(web: "CanvasPanel.svelte:1021", swift: "Views/CreationControls.swift", marker: "display.tooltip(\"選択中作品の生成情報を表示\")"),
    .init(web: "CanvasPanel.svelte:1037", swift: "Views/CreationView.swift", marker: "serverKey: \"tooltipCanvasNavOlder\""),
    .init(web: "CanvasPanel.svelte:845", swift: "Views/CreationView.swift", marker: "markTooltip: display.tooltipValue(display.webCopy(\"grabTabMark\""),
    .init(web: "DdlEditor.svelte:128", swift: "Views/DdlEditorPane.swift", marker: "serverKey: \"tooltipDdlLang\""),
    .init(web: "DdlViewer.svelte:74", swift: "Views/CreationControls.swift", marker: "serverKey: \"tooltipDdlLang\""),
    .init(web: "DdlViewer.svelte:82", swift: "Views/CreationControls.swift", marker: "serverKey: \"tooltipDdlEdit\""),
    .init(web: "DdlViewer.svelte:113", swift: "Views/CreationControls.swift", marker: "serverKey: \"tooltipDdlPaint\""),
    .init(web: "DrawConditions.svelte:38", swift: "Views/DrawConditionsView.swift", marker: "webCopy(\"tooltipInputRoute\""),
    .init(web: "DrawConditions.svelte:53", swift: "Views/DrawConditionsView.swift", marker: "webCopy(\"tooltipInputSketch\""),
    .init(web: "DrawConditions.svelte:57", swift: "Views/DrawConditionsView.swift", marker: "webCopy(\"tooltipInputComposition\""),
    .init(web: "HistoryDescription.svelte:30", swift: "Views/LibraryPresentation.swift", marker: "serverKey: \"historyDescriptionCollapseTitle\""),
    .init(web: "HistoryDescription.svelte:41", swift: "Views/LibraryPresentation.swift", marker: "serverKey: \"historyDescriptionExpandTitle\""),
    // The unread words' "?" is the same mark.
    .init(web: "InfoMark.svelte:12", swift: "Views/OperationalLimitsView.swift", marker: "showTooltips ? tip : \"\""),
    .init(web: "HistoryManager.svelte:932", excluded: "他の利用者の作品（共有）は単一利用者アプリに無い"),
    .init(web: "HistoryManager.svelte:933", excluded: "利用者・グループへの個別共有は単一利用者アプリに無い"),
    .init(web: "HistoryManager.svelte:934", excluded: "グループ共有は単一利用者アプリに無い"),
    .init(web: "HistoryManager.svelte:947", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistoryThumbsTab\""),
    .init(web: "HistoryManager.svelte:950", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistoryListTab\""),
    .init(web: "HistoryManager.svelte:958", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistoryChronological\""),
    .init(web: "HistoryManager.svelte:961", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistoryLineageGrouped\""),
    .init(web: "HistoryManager.svelte:964", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistoryDescriptionGrouped\""),
    .init(web: "HistoryManager.svelte:973", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistoryOrderComposition\""),
    .init(web: "HistoryManager.svelte:976", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistoryOrderModel\""),
    .init(web: "HistoryManager.svelte:979", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistoryOrderChronological\""),
    .init(web: "HistoryManager.svelte:1006", swift: "Views/LibraryView.swift", marker: "tooltip(\"検索をクリア\", serverKey: \"historySearchClear\")"),
    .init(web: "HistoryManager.svelte:1010", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistoryLatestPage\""),
    .init(web: "HistoryManager.svelte:1013", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistoryNewerPage\""),
    .init(web: "HistoryManager.svelte:1017", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistoryOlderPage\""),
    .init(web: "HistoryManager.svelte:1020", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistoryOldestPage\""),
    .init(web: "HistoryManager.svelte:1024", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistoryLatestPage\""),
    .init(web: "HistoryManager.svelte:1027", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistoryNewerPage\""),
    .init(web: "HistoryManager.svelte:1031", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistoryOlderPage\""),
    .init(web: "HistoryManager.svelte:1034", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistoryOldestPage\""),
    .init(web: "HistoryManager.svelte:1039", swift: "Views/LibraryView.swift", marker: "serverKey: \"historyLibraryReturn\""),
    .init(web: "HistoryManager.svelte:1046", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistorySelectAll\""),
    .init(web: "HistoryManager.svelte:1049", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistoryClearSelection\""),
    .init(web: "HistoryManager.svelte:1054", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistoryStarredOnly\""),
    .init(web: "HistoryManager.svelte:1062", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistoryForRevisionOnly\""),
    .init(web: "HistoryManager.svelte:1071", excluded: "単一利用者モードのWebは共有のみの絞り込みを出さない（daf6469d1）"),
    .init(web: "HistoryManager.svelte:1081", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistoryTrashView\""),
    .init(web: "HistoryManager.svelte:1089", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistoryMoveToTrash\""),
    .init(web: "HistoryManager.svelte:1101", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistoryModelFilter\""),
    .init(web: "HistoryManager.svelte:1102", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistoryRestoreSelected\""),
    .init(web: "HistoryManager.svelte:1105", swift: "Views/LibraryView.swift", marker: "serverKey: \"tooltipHistoryPermanentDelete\""),
    .init(web: "HistoryManager.svelte:1130", swift: "Views/LibraryView.swift", marker: "webCopy(\"historySearchHint\""),
    .init(web: "HistoryManager.svelte:1135", swift: "Views/InkuClearableSearchField.swift", marker: "tooltip(\"検索をクリア\", serverKey: \"historySearchClear\")"),
    .init(web: "HistoryManager.svelte:1159", swift: "Views/LibraryPreviewPanel.swift", marker: "tooltip(\"ダブルクリックで作品を開く\")"),
    .init(web: "HistoryManager.svelte:1211", swift: "Views/LibraryPreviewPanel.swift", marker: "inkuTooltip(display.tooltipValue(work.id))"),
    .init(web: "HistoryManager.svelte:1214", swift: "Views/LibraryPreviewPanel.swift", marker: "copiedHash == work.id ? display.webCopy(\"promptCopied\""),
    .init(web: "HistoryManager.svelte:1267", swift: "Views/LibraryView.swift", marker: "serverKey: \"historyPreviewTitle\""),
    .init(web: "HistoryManager.svelte:1279", swift: "Views/LibraryView.swift", marker: "serverKey: \"historyLineageExpandTitle\""),
    .init(web: "HistoryManager.svelte:1285", swift: "Views/LibraryView.swift", marker: "serverKey: \"historySelectLineageTitle\""),
    .init(web: "HistoryManager.svelte:1300", swift: "Views/DescriptionLibraryGroup.swift", marker: ".inkuTooltip(model.display.tooltipValue(reference.map(naming.displayName) ?? \"\"))"),
    .init(web: "HistoryManager.svelte:1332", swift: "Views/LibraryView.swift", marker: "selected ? \"作品の選択を解除\" : \"作品を選択\""),
    .init(web: "HistoryManager.svelte:1333", swift: "Views/LibraryView.swift", marker: "serverKey: \"historyGenerationTitle\""),
    .init(web: "HistoryManager.svelte:1335", swift: "Views/LibraryView.swift", marker: "serverKey: \"historyPreviewTitle\""),
    .init(web: "HistoryManager.svelte:1348", swift: "Views/LibraryPresentation.swift", marker: "work.starred ? \"starOn\" : \"starOff\""),
    .init(web: "HistoryManager.svelte:1349", swift: "Views/LibraryPresentation.swift", marker: "marked ? \"forRevisionOn\" : \"forRevisionOff\""),
    .init(web: "HistoryManager.svelte:1352", swift: "Views/LibraryView.swift", marker: "serverKey: \"historyTrashItemTitle\""),
    .init(web: "HistoryManager.svelte:1354", swift: "Views/LibraryView.swift", marker: "serverKey: \"historyRestoreTitle\""),
    .init(web: "HistoryManager.svelte:1355", swift: "Views/LibraryView.swift", marker: "serverKey: \"historyPermanentDeleteTitle\""),
    .init(web: "HistoryManager.svelte:1381", swift: "Views/LibraryView.swift", marker: "selected ? \"作品の選択を解除\" : \"作品を選択\""),
    .init(web: "HistoryManager.svelte:1388", swift: "Views/LibraryView.swift", marker: ".inkuTooltip(strings.batchLine, focus: .none)"),
    .init(web: "HistoryManager.svelte:1394", swift: "Views/LibraryView.swift", marker: "serverKey: \"historyPreviewTitle\""),
    .init(web: "HistoryManager.svelte:1406", swift: "Views/LibraryView.swift", marker: ".inkuTooltip(display.tooltipValue(title))"),
    .init(web: "HistoryManager.svelte:1415", swift: "Views/LibraryPresentation.swift", marker: "work.starred ? \"starOn\" : \"starOff\""),
    .init(web: "HistoryManager.svelte:1424", swift: "Views/LibraryPresentation.swift", marker: "marked ? \"forRevisionOn\" : \"forRevisionOff\""),
    .init(web: "HistoryManager.svelte:1428", swift: "Views/LibraryView.swift", marker: "inkuTooltip(strings.copy)"),
    .init(web: "HistoryManager.svelte:1431", swift: "Views/LibraryView.swift", marker: "LibraryHashGeneration(generation: generation, size: 13, title: strings.generationLabel, tooltip: strings.generation)"),
    .init(web: "HistoryManager.svelte:1459", swift: "Views/LibraryView.swift", marker: "selected ? \"作品の選択を解除\" : \"作品を選択\""),
    .init(web: "HistoryManager.svelte:1469", swift: "Views/LibraryView.swift", marker: "serverKey: \"historyPreviewTitle\""),
    .init(web: "HistoryManager.svelte:1478", swift: "Views/LibraryPresentation.swift", marker: "work.starred ? \"starOn\" : \"starOff\""),
    .init(web: "HistoryManager.svelte:1498", swift: "Views/LibraryView.swift", marker: "inkuTooltip(hashCopyTooltip(row.work.id))"),
    .init(web: "HistoryManager.svelte:1501", swift: "Views/LibraryView.swift", marker: "tooltip: display.tooltip(\"世代番号\", serverKey: \"historyGenerationTitle\"))"),
    .init(web: "HistoryManager.svelte:1509", swift: "Views/LibraryPresentation.swift", marker: "marked ? \"forRevisionOn\" : \"forRevisionOff\""),
    .init(web: "HistoryManager.svelte:1513", excluded: "作品ごとの共有設定は単一利用者アプリに無い"),
    .init(web: "HistoryManager.svelte:1516", swift: "Views/LibraryView.swift", marker: "serverKey: \"historyTrashItemTitle\""),
    .init(web: "HistoryManager.svelte:1526", swift: "Views/LibraryView.swift", marker: "serverKey: \"historyRestoreTitle\""),
    .init(web: "HistoryManager.svelte:1527", swift: "Views/LibraryView.swift", marker: "serverKey: \"historyPermanentDeleteTitle\""),
    .init(web: "HistoryStrip.svelte:275", swift: "Views/HistoryStripView.swift", marker: "serverKey: \"tooltipHistoryModelFilter\""),
    .init(web: "HistoryStrip.svelte:303", swift: "Views/HistoryStripView.swift", marker: "collapsed ? \"historyExpand\" : \"historyCollapse\""),
    .init(web: "HistoryStrip.svelte:350", swift: "Views/HistoryStripView.swift", marker: "tooltipValue(mark)"),
    .init(web: "HistoryStrip.svelte:356", swift: "Views/HistoryStripView.swift", marker: "work.starred ? \"starOn\" : \"starOff\""),
    .init(web: "HistoryStrip.svelte:368", swift: "Views/HistoryStripView.swift", marker: "tooltipValue(line.full)"),
    .init(web: "HistoryThumbnail.svelte:78", swift: "Views/ArtworkCanvas.swift", marker: "tooltipValue(label)"),
    .init(web: "InputPanel.svelte:263", swift: "Views/CreationView.swift", marker: "serverKey: \"tooltipInputTabSingle\""),
    .init(web: "InputPanel.svelte:296", swift: "Views/DrawingConditionRows.swift", marker: "tooltipValue(value)"),
    .init(web: "InputPanel.svelte:301", swift: "Views/CreationView.swift", marker: "serverKey: \"tooltipInputModel\""),
    .init(web: "InputPanel.svelte:307", swift: "Views/DrawingConditionRows.swift", marker: "tooltipValue(value)"),
    .init(web: "InputPanel.svelte:308", swift: "Views/CreationView.swift", marker: "tip(\"次の作品の配色を選びます。\")"),
    .init(web: "InputPanel.svelte:287", swift: "Views/DrawingConditionRows.swift", marker: "serverKey: \"tooltipInputCanvas\""),
    .init(web: "InputPanel.svelte:360", swift: "Views/CreationView.swift", marker: "serverKey: \"tooltipExamples\""),
    .init(web: "InputPanel.svelte:363", swift: "Views/CreationView.swift", marker: "serverKey: \"tooltipInputClear\""),
    .init(web: "InputPanel.svelte:404", swift: "Views/CreationView.swift", marker: "held.map { display.tooltipValue($0.fork) }"),
    .init(web: "InputPanel.svelte:388", swift: "Views/CreationView.swift", marker: "tip(\"入力と次の生成条件から作品を描きます。\")"),
    .init(web: "LibraryPageInput.svelte:72", swift: "Views/LibraryView.swift", marker: "inkuTooltip(display.tooltipValue(label), placement: .bottom)"),
    .init(web: "LineagePanel.svelte:710", swift: "Views/LineageView.swift", marker: "tip(\"全体図を閉じる\")"),
    .init(web: "LineagePanel.svelte:792", swift: "Views/LineageView.swift", marker: "tip(\"チェックした作品をゴミ箱へ移動\")"),
    .init(web: "LineagePanel.svelte:798", swift: "Views/LineageView.swift", marker: "serverKey: \"okugakiTooltip\""),
    .init(web: "LineagePanel.svelte:858", swift: "Views/LibraryPresentation.swift", marker: "work.starred ? \"starOn\" : \"starOff\""),
    .init(web: "LineagePanel.svelte:870", swift: "Views/LibraryPresentation.swift", marker: "marked ? \"forRevisionOn\" : \"forRevisionOff\""),
    .init(web: "LineagePanel.svelte:898", swift: "Views/LineageView.swift", marker: "tooltipValue(held.reason)"),
    .init(web: "LineagePanel.svelte:918", swift: "Views/LineageView.swift", marker: "tooltipValue(derivationWhole(parentEdge"),
    .init(web: "LineagePanel.svelte:997", swift: "Views/LineageDetailsView.swift", marker: "inkuTooltip(model.display.tooltipValue(whole)"),
    .init(web: "LineagePanel.svelte:904", swift: "Views/LineageView.swift", marker: "tooltipValue(modelTitle)"),
    .init(web: "LineagePanel.svelte:912", swift: "Views/LineageView.swift", marker: "work.descriptionHash ?? \"\""),
    .init(web: "LineagePanel.svelte:953", swift: "Views/LineageDetailsView.swift", marker: "tooltip(\"描画ハッシュ全体をコピー\", serverKey: \"historyHashCopyTitle\")"),
    .init(web: "LineagePanel.svelte:962", swift: "Views/LineageDetailsView.swift", marker: "tooltip(\"描画ハッシュ全体をコピー\", serverKey: \"historyHashCopyTitle\")"),
    .init(web: "LineagePanel.svelte:1012", swift: "Views/AuxiliaryView.swift", marker: "serverKey: \"okugakiDelete\""),
    .init(web: "OutputTabsContent.svelte:100", swift: "Views/CreationWorkInfoView.swift", marker: "serverKey: \"promptDigestHint\""),
    .init(web: "OutputTabsContent.svelte:120", swift: "Views/CreationWorkInfoView.swift", marker: "serverKey: \"promptCopy\""),
    .init(web: "OutputTabsContent.svelte:177", swift: "Views/CreationWorkInfoView.swift", marker: "serverKey: \"promptCopied\""),
    .init(web: "OutputTabsContent.svelte:213", swift: "Views/CreationWorkInfoView.swift", marker: "serverKey: \"promptCopied\""),
    .init(web: "OutputTabsContent.svelte:250", swift: "Views/CreationWorkInfoView.swift", marker: "serverKey: \"promptCopied\""),
    .init(web: "ExampleTextsSettings.svelte:76", swift: "Views/ExampleTextsViews.swift", marker: "tooltipValue(up)"),
    .init(web: "ExampleTextsSettings.svelte:77", swift: "Views/ExampleTextsViews.swift", marker: "tooltipValue(down)"),
    .init(web: "SavedWorkExportMenu.svelte:240", swift: "Views/CreationControls.swift", marker: "serverKey: \"exportLabel\""),
    .init(web: "SavedWorkExportMenu.svelte:260", swift: "Views/ExportView.swift", marker: "tooltipValue(work.id)"),
    .init(web: "SavedWorkExportMenu.svelte:261", swift: "Views/ExportView.swift", marker: "tooltipValue(work.effectiveSourceText)"),
    .init(web: "SettingsModal.svelte:272", excluded: "表示設定の詳細ヒント（settingsDetailHint）は Server 設定画面のもので対象外"),
    .init(web: "SketchSelect.svelte:47", swift: "Views/WorkEditView.swift", marker: "tooltips: [model.display.tooltip(\"写生を通さず、記述だけで描く\")"),
    .init(web: "UnreadWordsPanel.svelte:88", swift: "Views/UnreadWordsView.swift", marker: "\"settingsUnreadWordsFirstSeen\""),
    .init(web: "UnreadWordsPanel.svelte:90", swift: "Views/UnreadWordsView.swift", marker: "tooltipValue(context)"),
    .init(web: "VariationLanes.svelte:85", swift: "Views/RunStatusView.swift", marker: ".inkuTooltip(display.tooltipValue(label))"),
    .init(web: "WorkActionMenu.svelte:141", swift: "Views/CreationView.swift", marker: "serverKey: \"workActionGenerationLocked\""),
    .init(web: "WorkActionMenu.svelte:186", swift: "SavedWorkActionState.swift", marker: "inkuTooltip(held ? model.display.tooltipValue(why ?? reason)"),
    .init(web: "WorkActionMenu.svelte:194", swift: "SavedWorkActionState.swift", marker: "tooltip(\"記述を変える\") : reason"),
    .init(web: "WorkActionMenu.svelte:195", swift: "SavedWorkActionState.swift", marker: ".help(state?.canReadDescription != true ? reason : \"\")"),
    .init(web: "WorkActionMenu.svelte:196", swift: "SavedWorkActionState.swift", marker: "tooltip(\"写生なし／ありで描き直す\") : reason"),
    .init(web: "WorkActionMenu.svelte:197", swift: "SavedWorkActionState.swift", marker: "tooltip(\"モデルを変える\") : reason"),
    .init(web: "CanvasArtworkWorkspace.svelte:218", swift: "Views/CreationControls.swift", marker: "FallbackCopy.interpretHint(interpret"),
    .init(web: "CanvasArtworkWorkspace.svelte:223", swift: "Views/CreationControls.swift", marker: "FallbackCopy.composeHint(compose"),
    .init(web: "CanvasArtworkWorkspace.svelte:273", swift: "Views/CreationControls.swift", marker: "serverKey: actionKey"),
    .init(web: "CanvasArtworkWorkspace.svelte:262", swift: "Views/CreationControls.swift", marker: "starred ? \"starOn\" : \"starOff\""),
    .init(web: "CanvasArtworkWorkspace.svelte:276", swift: "Views/LibraryPresentation.swift", marker: "marked ? \"forRevisionOn\" : \"forRevisionOff\""),
    .init(web: "CanvasArtworkWorkspace.svelte:291", excluded: "単一利用者モードのWebは共有対象の印を出さない（daf6469d1）"),
    .init(web: "CanvasArtworkWorkspace.svelte:341", swift: "Views/CreationControls.swift", marker: "serverKey: key"),
    .init(web: "CanvasArtworkWorkspace.svelte:321", swift: "Views/CreationControls.swift", marker: "serverKey: model.library.copiedHash == id ? \"promptCopied\" : \"historyIdCopyTitle\""),
    .init(web: "CanvasArtworkWorkspace.svelte:331", swift: "Views/CreationControls.swift", marker: "serverKey: \"historyReplayTitle\""),
    .init(web: "CanvasArtworkWorkspace.svelte:345", swift: "Views/CreationControls.swift", marker: "tooltip(\"選択中作品の生成情報を表示\")"),
    .init(web: "CanvasArtworkWorkspace.svelte:355", swift: "Views/CreationControls.swift", marker: "tooltipValue(moving ? model.display.webCopy(\"grabMoveThing\""),
    .init(web: "CanvasArtworkWorkspace.svelte:362", swift: "Views/CreationControls.swift", marker: "tooltip(\"歳時記の語と説明を参照します。\", serverKey: \"tooltipSaijikiToggle\")"),
    .init(web: "CanvasArtworkWorkspace.svelte:383", swift: "Views/CreationControls.swift", marker: "serverKey: \"historyCardExport\""),
    .init(web: "CanvasArtworkWorkspace.svelte:402", swift: "Views/CreationControls.swift", marker: "serverKey: \"exportSaveFirst\""),
    .init(web: "CanvasArtworkWorkspace.svelte:411", swift: "Views/CreationControls.swift", marker: "serverKey: $0)"),
    .init(web: "CanvasArtworkWorkspace.svelte:425", swift: "Views/CreationControls.swift", marker: "serverKey: \"tooltipCanvasPresentation\""),
    .init(web: "CanvasArtworkWorkspace.svelte:448", swift: "Views/ArtworkCanvas.swift", marker: "serverKey: \"tooltipCanvasZoomOut\""),
    .init(web: "CanvasArtworkWorkspace.svelte:452", swift: "Views/ArtworkCanvas.swift", marker: "serverKey: \"tooltipCanvasZoomIn\""),
    .init(web: "CanvasArtworkWorkspace.svelte:455", swift: "Views/ArtworkCanvas.swift", marker: "serverKey: \"tooltipCanvasZoomReset\""),
    .init(web: "CanvasGenerationInfo.svelte:342", swift: "Views/CreationWorkInfoView.swift", marker: "tooltip(label, serverKey: hint)"),
    .init(web: "CanvasGenerationInfo.svelte:570", swift: "Views/CreationWorkInfoView.swift", marker: "tooltipValue(code)"),
    .init(web: "CanvasGenerationInfo.svelte:619", swift: "Views/CreationWorkInfoView.swift", marker: "inkuTooltip(model.display.tooltipValue(whole)"),
    .init(web: "CanvasPresentationOverlay.svelte:77", swift: "Views/ContentView.swift", marker: "serverKey: \"tooltipCanvasNavNewer\""),
    .init(web: "CanvasPresentationOverlay.svelte:82", swift: "Views/ContentView.swift", marker: "serverKey: \"tooltipCanvasNavLatest\""),
    .init(web: "CanvasPresentationOverlay.svelte:85", swift: "Views/ContentView.swift", marker: "serverKey: \"tooltipCanvasNavOlder\""),
    .init(web: "CanvasPresentationOverlay.svelte:91", swift: "Views/ContentView.swift", marker: "starred ? \"starOn\" : \"starOff\""),
    .init(web: "CanvasPresentationOverlay.svelte:125", swift: "Views/CreationControls.swift", marker: "serverKey: actionKey"),
    .init(web: "CanvasPresentationOverlay.svelte:127", swift: "Views/ContentView.swift", marker: "serverKey: \"canvasPresentationClose\""),
    .init(web: "CanvasWorkSearch.svelte:36", swift: "Views/CanvasWorkSearchView.swift", marker: "webCopy(\"canvasSearchHint\""),
    .init(web: "CanvasWorkSearch.svelte:38", swift: "Views/InkuClearableSearchField.swift", marker: "tooltip(\"検索をクリア\", serverKey: \"historySearchClear\")"),
    .init(web: "RefinementAdjustView.svelte:63", swift: "Views/RefinementView.swift", marker: "serverKey: \"tooltipCanvasVaryComposition\""),
    .init(web: "RefinementAdjustView.svelte:77", swift: "Views/RefinementView.swift", marker: "serverKey: \"tooltipRefineSingle\""),
    .init(web: "RefinementAdjustView.svelte:87", swift: "Views/RefinementView.swift", marker: "serverKey: \"tooltipVariationGridDefault\""),
    .init(web: "RefinementCandidateGrid.svelte:35", swift: "Views/RefinementDialog.swift", marker: "serverKey: \"tooltipRefineDiscardAndClose\""),
    .init(web: "RefinementCandidateGrid.svelte:40", swift: "Views/RefinementDialog.swift", marker: "serverKey: \"tooltipVariationGridSaveSelected\""),
    .init(web: "RefinementCandidateGrid.svelte:70", swift: "Views/RefinementDialog.swift", marker: "tooltip(\"保存済み\")"),
    .init(web: "RefinementModelCompareView.svelte:55", swift: "Views/ComparisonView.swift", marker: "serverKey: \"tooltipModelCompare\""),
    .init(web: "CompositionChips.svelte:26", swift: "Views/RefinementDialog.swift", marker: "inkuTooltip(compositionChipTitle(.form, display: model.display, against: compare))"),
    .init(web: "CompositionChips.svelte:29", swift: "Views/RefinementDialog.swift", marker: "inkuTooltip(compositionChipTitle(.law, display: model.display, against: compare))"),
    .init(web: "CompositionSection.svelte:97", swift: "Views/CompositionSection.swift", marker: "inkuTooltip(model.grab.isOpen ? waitsForGrab : model.heldWords(for: work).map { display.tooltipValue($0.reason) }"),
    .init(web: "CompositionSection.svelte:101", swift: "Views/CompositionSection.swift", marker: "inkuTooltip(model.grab.isOpen ? waitsForGrab : \"\")"),
    .init(web: "RefinementModelSelection.svelte:12", swift: "Views/CompositionFormView.swift", marker: "inkuTooltip(model.display.tooltipValue(form.modelReference"),
    .init(web: "RefinementCompositionView.svelte:112", swift: "Views/CompositionFormView.swift", marker: "inkuTooltip(model.display.tooltipValue(CompositionNames.lawSummary"),
    .init(web: "PlacePads.svelte:27", swift: "Views/RefinementPlaceView.swift", marker: "inkuTooltip(model.display.tooltipValue(PlacePresentation.title"),
    .init(web: "WorkThesisLine.svelte:20", swift: "Views/CompositionThesisLine.swift", marker: "inkuTooltip(thesis)"),
    .init(web: "WorkTitleLine.svelte:108", swift: "Views/WorkTitleLine.swift", marker: ".inkuTooltip(display.tooltipValue(title + \" — \" + display.webCopy(\"workTitleEdit\""),
    .init(web: "WorkTitleLine.svelte:110", excluded: "Web は編集できない時（共有された作品）だけ出す。単一利用者アプリに共有された作品が無く、作品名は常に押して直せる"),
    .init(web: "Ddl3DHost.svelte:75", excluded: "Web の 3D は休止して画面に無く、Apple は展示に置き換えた"),
    .init(web: "Ddl3DModeSwitch.svelte:8", excluded: "Web の 3D は休止して画面に無く、Apple は展示に置き換えた"),
    .init(web: "DatabaseAdministrationSettings.svelte:202", swift: "Views/SettingsView.swift", marker: "serverKey: \"settingsDbBackupEstimatedDiskHint\""),
    .init(web: "ModelAdministrationSettings.svelte:673", swift: "Views/ModelSettingsDialogs.swift", marker: "serverKey: \"settingsModelFetchDisabledWhileDirty\""),
    .init(web: "WorkPackImport.svelte:75", swift: "Views/LibraryView.swift", marker: "inkuTooltip(display.tooltipValue(importTitle)"),
    .init(web: "+page.svelte:2930", swift: "Views/CreationView.swift", marker: "serverKey: \"tooltipDdlNew\""),
    .init(web: "+page.svelte:2984", swift: "Views/CreationControls.swift", marker: "serverKey: \"tooltipSketchToggle\""),
    .init(web: "+page.svelte:3066", swift: "Views/CreationControls.swift", marker: "serverKey: \"tooltipStatsToggle\""),
    .init(web: "+page.svelte:3122", swift: "Views/CreationView.swift", marker: "showTooltips ? title : \"\""),
    .init(web: "+page.svelte:3486", swift: "Views/AboutInkuView.swift", marker: "\"appInfoHintDdlSpec\""),
    .init(web: "+page.svelte:3488", swift: "Views/AboutInkuView.swift", marker: "\"appInfoHintDdlEngine\""),
    .init(web: "+page.svelte:3490", swift: "Views/AboutInkuView.swift", marker: "\"appInfoHintScoreVersion\""),
    .init(web: "+page.svelte:3492", swift: "Views/AboutInkuView.swift", marker: "\"appInfoHintRenderEngine\""),
    .init(web: "+page.svelte:4039", swift: "Views/AboutInkuView.swift", marker: "\"appInfoHintOnpuEngine\""),
    .init(web: "+page.svelte:3494", swift: "Views/AboutInkuView.swift", marker: "\"appInfoHintBindingProtocol\""),
]
