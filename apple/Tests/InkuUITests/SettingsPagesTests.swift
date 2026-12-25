import XCTest
@testable import InkuUI

@MainActor final class SettingsPagesTests: XCTestCase {
    func testThePagesStandInTheWebsFourGroups() {
        let groups: [SettingsGroup] = [.display, .making, .administration, .extensions]
        XCTAssertEqual(Array(SettingsGroup.shown(detailed: true).prefix(4)), groups)
        XCTAssertEqual(groups.map { $0.pages(detailed: true) }, [
            [.display], [.drawDefaults, .examples, .demo, .export],
            [.personalPlan, .models, .database, .other, .limits], [.plugins, .unread]])
        XCTAssertEqual(groups.map { $0.pages(detailed: false) }, [
            [.display], [.drawDefaults, .examples, .demo, .export], [.personalPlan, .models, .database, .other], []])
        XCTAssertFalse(SettingsGroup.shown(detailed: false).contains(.extensions))
        // Every page is on the list once.
        let listed = SettingsGroup.shown(detailed: true).flatMap { $0.pages(detailed: true) }
        XCTAssertEqual(listed.count, SettingsSection.allCases.count)
        XCTAssertEqual(Set(listed), Set(SettingsSection.allCases))
        let display = DisplaySettings()
        XCTAssertEqual(groups.map { $0.label(display) }, ["表示", "制作", "接続と管理", "拡張と詳細"])
    }

    func testARememberedOldPageOpensTheOneThatTookItIn() {
        let old = ["making": SettingsSection.drawDefaults, "image": .drawDefaults, "clipboard": .export, "native": .display, "other": .other]
        for (name, page) in old { XCTAssertEqual(SettingsSection(rawValue: name), page, name) }
        for page in SettingsSection.allCases { XCTAssertEqual(SettingsSection(rawValue: page.rawValue), page) }
        XCTAssertNil(SettingsSection(rawValue: "connection"))
    }
}
