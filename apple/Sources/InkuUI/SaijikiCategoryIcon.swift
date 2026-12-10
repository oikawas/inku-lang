import Foundation

/// The icon beside a saijiki category's heading (the author, 2026-12-10), in both lists of `SaijikiView` (the
/// inline grid and the drawer / sheet). The Web's `web/src/lib/icons/saijikiCategoryIcons.ts`
/// `SAIJIKI_CATEGORY_ICON`, copied in its order (icon design data 2026-12-10-saijiki-v2 `category_mapping`): the
/// core's 17 categories and the server's aida. tezawari and ji reuse the refine menu's `menu-tool` and `menu-ground`.
enum SaijikiCategoryIcon {
    static let table: [(key: String, icon: InkuIconName)] = [
        ("katachi", .saijikiKatachi),
        ("katamuki", .saijikiKatamuki),
        ("tezawari", .menuTool),
        ("tsuranari", .saijikiTsuranari),
        ("omote", .saijikiOmote),
        ("sabaki", .saijikiSabaki),
        ("kime", .saijikiKime),
        ("ji", .menuGround),
        ("iro", .saijikiIro),
        ("yuragi", .saijikiYuragi),
        ("basho", .saijikiBasho),
        ("ugoki", .saijikiUgoki),
        ("jun", .saijikiJun),
        ("wariai", .saijikiWariai),
        ("futosa", .saijikiFutosa),
        ("ookisa", .saijikiOokisa),
        ("kotei", .saijikiKotei),
        ("aida", .saijikiAida),
    ]

    private static let byKey = Dictionary(uniqueKeysWithValues: table.map { ($0.key, $0.icon) })

    /// A category the table does not name (one the server adds later) keeps its heading without an icon, as on the Web.
    static func icon(_ key: String) -> InkuIconName? { byKey[key] }
}
