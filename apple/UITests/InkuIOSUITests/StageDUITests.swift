import XCTest

@MainActor
final class StageDUITests: XCTestCase {
    private var app: XCUIApplication!
    private var markedTestWork = false

    override func setUpWithError() throws {
        continueAfterFailure = false
        app = XCUIApplication()
        let application = app!
        addTeardownBlock {
            let image = XCTAttachment(screenshot: application.screenshot())
            image.name = "Stage D final screen"
            image.lifetime = .keepAlways
            XCTContext.runActivity(named: "Final screen") { $0.add(image) }
        }
    }

    private func launch() {
        app.launch()
    }

    private func required(_ element: XCUIElement, _ name: String, timeout: TimeInterval = 8,
                          file: StaticString = #filePath, line: UInt = #line) throws {
        guard element.waitForExistence(timeout: timeout), element.isHittable, element.isEnabled else {
            let image = XCTAttachment(screenshot: app.screenshot())
            image.name = "Cannot interact with \(name)"
            image.lifetime = .keepAlways
            XCTContext.runActivity(named: "Failed interaction") { $0.add(image) }
            XCTFail("Cannot interact with \(name)", file: file, line: line)
            throw TestFailure.missingControl
        }
    }

    private enum TestFailure: Error { case missingControl }

    private func tap(_ element: XCUIElement, _ name: String,
                     file: StaticString = #filePath, line: UInt = #line) throws {
        try required(element, name, file: file, line: line)
        element.tap()
    }

    private func settings() throws {
        try tap(app.buttons["ui.library.settings"], "settings")
        try required(app.navigationBars["設定"], "settings page")
    }

    private func scrollTo(_ element: XCUIElement, in scroll: XCUIElement, name: String) throws {
        for _ in 0..<12 {
            if element.exists && element.isHittable { return }
            guard scroll.waitForExistence(timeout: 8) else {
                XCTFail("Missing scroll view for \(name)")
                throw TestFailure.missingControl
            }
            scroll.swipeUp()
        }
        try required(element, name)
    }

    private func openDrawingLog() throws {
        try settings()
        let button = app.buttons["ui.settings.drawingLog"]
        try scrollTo(button, in: app.collectionViews.firstMatch, name: "drawing log")
        try tap(button, "drawing log")
        let loaded = app.scrollViews["ui.drawingLog.list"]
        let empty = app.staticTexts["描画の実行記録はまだありません。"]
        let error = app.staticTexts.matching(NSPredicate(format: "label CONTAINS %@", "描画ログを読み込めませんでした。")).firstMatch
        let result = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in loaded.exists || empty.exists || error.exists }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [result], timeout: 15), .completed, "Drawing log did not finish loading")
        XCTAssertFalse(error.exists, "Drawing log could not be loaded")
        XCTAssertTrue(loaded.exists || empty.exists, "Drawing log list is missing")
    }

    private func libraryCount() throws -> Int {
        try tap(app.buttons["ui.library.menu"], "library menu")
        let count = app.staticTexts.matching(NSPredicate(format: "label MATCHES %@", "[0-9]+ / [0-9]+" )).firstMatch
        guard count.waitForExistence(timeout: 8) else {
            XCTFail("Library count is missing")
            throw TestFailure.missingControl
        }
        let parts = count.label.split(separator: "/")
        guard parts.count == 2, let total = Int(parts[1].trimmingCharacters(in: .whitespaces)) else {
            XCTFail("Library must show the ungrouped work count")
            throw TestFailure.missingControl
        }
        try tap(app.buttons["新しい順"], "select newest order")
        return total
    }

    private func firstWorkID() throws -> String {
        let work = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH %@", "ui.library.work.")).firstMatch
        try required(work, "first saved work")
        return work.identifier
    }

    private func openCreation() throws {
        try tap(app.buttons["ui.library.drawInput"], "drawing input")
        if app.navigationBars["描く準備"].waitForExistence(timeout: 3) {
            throw XCTSkip("The selected drawing model needs a connection or sign-in.")
        }
        try tap(app.buttons["ui.phoneDraw.details"], "drawing details")
        try required(app.navigationBars.buttons["ライブラリ"].firstMatch, "creation workspace")
    }

    private func replaceText(_ field: XCUIElement, with text: String) throws {
        try tap(field, "text field")
        let old = (field.value as? String) ?? ""
        if !old.isEmpty { field.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: old.count)) }
        field.typeText(text)
    }

    private func returnToLibrary() throws {
        try tap(app.navigationBars.buttons["ライブラリ"].firstMatch, "return to library")
        try required(app.buttons["ui.library.menu"], "library")
    }

    /// Called only after the count grew by one and the newest ID changed.
    private func markNewWork(previousID: String, previousCount: Int) throws {
        let count = try libraryCount()
        XCTAssertEqual(count, previousCount + 1, "Exactly one work should have been saved")
        let newest = try firstWorkID()
        XCTAssertNotEqual(newest, previousID, "The new work must be the newest work")
        guard count == previousCount + 1, newest != previousID else { throw TestFailure.missingControl }
        try tap(app.buttons[newest], "new work")
        try tap(app.buttons["ui.work.menu"], "work menu")
        try tap(app.buttons["ui.work.information"], "work information")
        let comment = app.descendants(matching: .any)["ui.work.comment"].firstMatch
        try scrollTo(comment, in: app.scrollViews.firstMatch, name: "work comment")
        try tap(comment, "work comment")
        let old = (comment.value as? String) ?? ""
        if !old.contains("test data") {
            comment.typeText(old.isEmpty ? "test data" : "\ntest data")
            try tap(app.buttons["ui.work.comment.save"], "save test data comment")
            let saved = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in
                !self.app.buttons["ui.work.comment.save"].isEnabled
            }, object: nil)
            XCTAssertEqual(XCTWaiter.wait(for: [saved], timeout: 8), .completed, "Test data comment was not saved")
        }
        markedTestWork = true
        try tap(app.buttons["閉じる"].firstMatch, "close work information")
    }

    /// If an assertion fails after a work is saved, mark that new work before leaving the test.
    private func protectNewWork(previousID: String, previousCount: Int) {
        markedTestWork = false
        addTeardownBlock { [self] in
            guard !markedTestWork else { return }
            app.terminate()
            app.launch()
            let count = try libraryCount()
            if count == previousCount + 1 {
                try markNewWork(previousID: previousID, previousCount: previousCount)
            } else if count != previousCount {
                XCTFail("Cannot identify a single test work to annotate")
            }
        }
    }

    private func openNewestInCreation() throws {
        try tap(app.buttons["ui.work.menu"], "work menu")
        try tap(app.buttons["ui.work.openCreation"], "open work in creation")
        try required(app.navigationBars.buttons["ライブラリ"].firstMatch, "creation workspace")
    }

    private func setSVGLimit(_ value: String) throws {
        try settings()
        let limits = app.buttons["ui.settings.section.limits"]
        try scrollTo(limits, in: app.collectionViews.firstMatch, name: "limits")
        try tap(limits, "limits")
        let field = app.textFields["ui.limits.svg"]
        try scrollTo(field, in: app.collectionViews.firstMatch, name: "SVG limit")
        try replaceText(field, with: value)
        let save = app.buttons["ui.limits.save"]
        try scrollTo(save, in: app.collectionViews.firstMatch, name: "save limits")
        try tap(save, "save limits")
        XCTAssertTrue(app.staticTexts["制限値を保存しました"].waitForExistence(timeout: 8), "Limits were not saved")
    }

    private func describe(_ text: String, sketch: Bool) throws {
        try tap(app.buttons["ui.library.drawInput"], "drawing input")
        if app.navigationBars["描く準備"].waitForExistence(timeout: 3) {
            throw XCTSkip("The selected drawing model needs a connection or sign-in.")
        }
        try replaceText(app.textViews["ui.phoneDraw.description"], with: text)
        try tap(app.buttons["ui.phoneDraw.details"], "drawing details")
        let control = app.buttons["ui.conditions.sketch"]
        try scrollTo(control, in: app.scrollViews["ui.creation.input"], name: "sketch condition")
        if control.isSelected != sketch { try tap(control, "sketch condition") }
        XCTAssertEqual(control.isSelected, sketch, "Sketch condition did not change")
        let submit = app.buttons["ui.creation.submit"]
        if submit.exists && !submit.isEnabled,
           app.staticTexts.matching(NSPredicate(format: "label CONTAINS %@ OR label CONTAINS %@", "APIキー", "接続先")).firstMatch.exists {
            throw XCTSkip("The selected drawing model cannot send without a connection or API key.")
        }
        try tap(submit, "draw description")
    }

    private func skipIfConnectionUnavailable() throws {
        let message = app.staticTexts.matching(NSPredicate(format:
            "label CONTAINS %@ OR label CONTAINS %@ OR label CONTAINS %@ OR label CONTAINS %@",
            "サインインしてください", "APIキーがありません", "接続先を追加してください", "モデルサービスに接続できませんでした" )).firstMatch
        if message.exists { throw XCTSkip("The selected model could not send or needs sign-in.") }
    }

    private func drawingLogIDs() throws -> Set<String> {
        let rows = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH %@", "ui.drawingLog.record."))
        let list = app.scrollViews["ui.drawingLog.list"]
        var ids = Set<String>()
        for _ in 0..<30 {
            let before = ids.count
            ids.formUnion(rows.allElementsBoundByIndex.map(\.identifier))
            if ids.count == before { return ids }
            guard list.exists else { break }
            list.swipeUp()
        }
        return ids
    }

    func testCompletion() throws {
        launch()
        let before = try libraryCount(), previous = try firstWorkID()
        protectNewWork(previousID: previous, previousCount: before)
        try openCreation()
        try scrollTo(app.buttons["ui.creation.newDDL"], in: app.scrollViews["ui.creation.input"], name: "new instructions")
        try tap(app.buttons["ui.creation.newDDL"], "new instructions")
        try replaceText(app.textViews["ui.ddl.editor"], with: "右下に橙色の小さな円を十個ランダムに散らす。")
        try tap(app.buttons["ui.ddl.new.submit"], "draw instructions")
        let proposal = app.staticTexts["ui.completion.title"]
        if !proposal.waitForExistence(timeout: 180) {
            try skipIfConnectionUnavailable()
            XCTFail("Completion proposal did not appear")
            return
        }
        for label in ["保存済みのDDL", "候補のDDL", "この候補を採用する"] {
            XCTAssertTrue(app.staticTexts[label].exists || app.buttons[label].exists, "Missing \(label)")
        }
        try returnToLibrary()
        let beforeAnswer = try libraryCount()
        XCTAssertEqual(beforeAnswer, before + 1, "The work must be saved before answering the proposal")
        let review = app.buttons["ui.library.drawInput"]
        try required(review, "pending completion review")
        XCTAssertTrue(review.label.contains("確かめることがあります"), "The completion review is not pending")
        try tap(review, "return to completion review")
        try scrollTo(app.buttons["ui.completion.keep"], in: app.scrollViews["ui.creation.input"], name: "keep saved DDL")
        try tap(app.buttons["ui.completion.keep"], "keep saved DDL")
        try returnToLibrary()
        XCTAssertEqual(try libraryCount(), beforeAnswer, "Keeping the saved DDL must not add another work")
        try markNewWork(previousID: previous, previousCount: before)
    }

    func testSketch() throws {
        launch()
        let before = try libraryCount(), previous = try firstWorkID()
        protectNewWork(previousID: previous, previousCount: before)
        try describe("湿原の鶴", sketch: true)
        let stop = app.buttons["停止"].firstMatch
        if !stop.waitForExistence(timeout: 15) {
            try skipIfConnectionUnavailable()
            XCTFail("Drawing did not start")
            return
        }
        let failure = app.staticTexts.matching(NSPredicate(format: "label CONTAINS %@", "失敗")).firstMatch
        let deadline = Date().addingTimeInterval(180)
        while stop.exists && Date() < deadline {
            XCTAssertFalse(failure.exists, "Sketch failed while running")
            RunLoop.current.run(until: Date().addingTimeInterval(1))
        }
        XCTAssertFalse(stop.exists, "Drawing did not finish")
        XCTAssertFalse(failure.exists, "Sketch failed")
        try returnToLibrary()
        try markNewWork(previousID: previous, previousCount: before)
        try openNewestInCreation()
        try tap(app.buttons["表示中作品の条件"], "saved work conditions")
        let sketch = app.staticTexts.matching(NSPredicate(format: "label == %@ OR label == %@", "通した", "通した（補いなし）")).firstMatch
        XCTAssertTrue(sketch.waitForExistence(timeout: 10), "Saved work did not record a successful sketch")
    }

    func testStop() throws {
        launch()
        let before = try libraryCount(), previous = try firstWorkID()
        protectNewWork(previousID: previous, previousCount: before)
        try tap(app.buttons["ui.library.drawInput"], "drawing input")
        if app.navigationBars["描く準備"].waitForExistence(timeout: 3) { throw XCTSkip("Drawing model is not connected.") }
        try replaceText(app.textViews["ui.phoneDraw.description"], with: "湿原の鶴")
        try tap(app.buttons["ui.phoneDraw.submit"], "draw description")
        if !app.buttons["ui.phoneDraw.stop"].waitForExistence(timeout: 8) { try skipIfConnectionUnavailable() }
        try tap(app.buttons["ui.phoneDraw.stop"], "stop drawing")
        try tap(app.buttons["戻る"].firstMatch, "return from drawing")
        try openDrawingLog()
        let rows = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH %@", "ui.drawingLog.record."))
        let first = rows.firstMatch
        try required(first, "latest drawing log")
        XCTAssertTrue(first.label.contains("停止済み"), "The latest drawing log is not stopped")
        XCTAssertTrue(first.label.contains("湿原の鶴"), "The latest drawing log is not the requested run")
        let ids = try drawingLogIDs()
        app.terminate()
        app.launch()
        try openDrawingLog()
        XCTAssertEqual(try drawingLogIDs(), ids, "Relaunch changed the drawing log records")
    }

    func testSVGLimit() throws {
        launch()
        addTeardownBlock { [self] in
            app.terminate()
            app.launch()
            try setSVGLimit("12")
        }
        try setSVGLimit("1")
        app.terminate()
        app.launch()
        let before = try libraryCount(), previous = try firstWorkID()
        protectNewWork(previousID: previous, previousCount: before)
        try describe("画面一面に無数の細い草と葉をびっしりと描く。", sketch: false)
        let refusal = app.staticTexts.matching(NSPredicate(format: "label CONTAINS %@", "生成SVGが1 MiBの上限を超えました")).firstMatch
        if !refusal.waitForExistence(timeout: 180) {
            try skipIfConnectionUnavailable()
            try returnToLibrary()
            try markNewWork(previousID: previous, previousCount: before)
            throw XCTSkip("The generated SVG did not exceed 1 MiB.")
        }
        XCTAssertFalse(app.buttons["停止"].exists, "Stop is still visible after SVG refusal")
    }

    func testDrawingLog() throws {
        launch()
        try openDrawingLog()
    }

    func testPluginDiagnostics() throws {
        launch()
        let total = try libraryCount()
        var seen = Set<String>()
        let works = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH %@", "ui.library.work."))
        let list = app.scrollViews["ui.library.items"]
        var swipesWithoutNewWork = 0
        while seen.count < total {
            let visible = works.allElementsBoundByIndex.first { $0.isHittable && !seen.contains($0.identifier) }
            guard let work = visible else {
                guard list.waitForExistence(timeout: 8) else {
                    XCTFail("Library list is missing")
                    throw TestFailure.missingControl
                }
                guard swipesWithoutNewWork < 12 else {
                    XCTFail("Could not inspect every saved work for plugin diagnostics")
                    throw TestFailure.missingControl
                }
                list.swipeUp()
                swipesWithoutNewWork += 1
                continue
            }
            swipesWithoutNewWork = 0
            seen.insert(work.identifier)
            try tap(work, "saved work")
            try tap(app.buttons["ui.work.menu"], "work menu")
            try tap(app.buttons["ui.work.openCreation"], "open in creation")
            try required(app.navigationBars.buttons["ライブラリ"].firstMatch, "creation workspace")
            let diagnostics = app.descendants(matching: .any)["ui.diagnostics.withPlugin"].firstMatch
            let afterDiagnostics = app.buttons["ui.creation.newDDL"]
            let creationScroll = app.scrollViews["ui.creation.input"]
            var passedDiagnostics = false
            for _ in 0..<12 {
                if diagnostics.exists {
                    try scrollTo(diagnostics, in: creationScroll, name: "plugin diagnostics")
                    try tap(diagnostics, "plugin diagnostics")
                    XCTAssertTrue(app.staticTexts["ui.diagnostics.plugin"].firstMatch.waitForExistence(timeout: 5),
                                  "Plugin diagnostic text is missing")
                    return
                }
                if afterDiagnostics.exists && afterDiagnostics.isHittable { passedDiagnostics = true; break }
                guard creationScroll.exists else {
                    XCTFail("Creation input is missing")
                    throw TestFailure.missingControl
                }
                creationScroll.swipeUp()
            }
            guard passedDiagnostics else {
                XCTFail("Could not inspect the complete diagnostic area")
                throw TestFailure.missingControl
            }
            try returnToLibrary()
        }
        throw XCTSkip("None of the \(total) saved works has plugin diagnostics.")
    }
}
