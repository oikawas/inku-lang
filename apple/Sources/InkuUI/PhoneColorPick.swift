import Foundation
import InkuCore
import InkuHost
import InkuPersistence

/// Which color options the iPhone draws: the ones that look least like the series and like each other. The colors a
/// color map gives a work follow from the map, the seed and the catalog alone (the core's `resolve_palette`, the
/// assignment the renderer uses), so nothing is drawn to compare them.
struct PhoneColorPick {
    /// The colors one map gives the work, in OKLab: the ground, then the drawn colors in a fixed order.
    struct Look: Equatable, Sendable {
        let ground: SIMD3<Double>
        let marks: [SIMD3<Double>]

        /// The ground and the drawn colors weigh half each, however many colors are drawn.
        func distance(to other: Look) -> Double {
            func apart(_ a: SIMD3<Double>, _ b: SIMD3<Double>) -> Double { ((a - b) * (a - b)).sum().squareRoot() }
            let ground = apart(ground, other.ground)
            guard !marks.isEmpty, marks.count == other.marks.count else { return ground }
            return (ground + zip(marks, other.marks).map(apart).reduce(0, +) / Double(marks.count)) / 2
        }
    }

    private let background: String
    private let marks: [String]
    private let seed: String?

    init(work: SavedWork) throws {
        let score = try ExactJSON(data: Data(work.score.utf8))
        let background = score["background"].string ?? "white"
        self.background = background
        seed = work.renderSeed
        guard let map = work.renderColorMap, let catalog = work.renderColorCatalogID ?? work.catalogID else {
            throw HostError("saved_refinement_options_unavailable")
        }
        let palette = try Self.palette(map: Data(map.utf8), catalogID: catalog, seed: work.renderSeed, background: background)
        let drawn = Self.colors(inSVG: work.svg)
        // Two names can share one color; the Score's own names then decide which of them the work draws with.
        let named = palette.colors.filter { work.score.contains("\"\($0.name)\"") }
        var marks: [String] = []
        for color in Set(palette.colors.map(\.rgb)).intersection(drawn) {
            let own = named.filter { $0.rgb == color }
            marks += own.isEmpty ? palette.colors.filter { $0.rgb == color }.prefix(1).map(\.name) : own.map(\.name)
        }
        self.marks = marks.filter { $0 != background }.sorted()
    }

    func look(map: Data, catalogID: String) throws -> Look {
        let palette = try Self.palette(map: map, catalogID: catalogID, seed: seed, background: background)
        let colors = Dictionary(uniqueKeysWithValues: palette.colors.map { ($0.name, $0.rgb) })
        return Look(ground: Self.oklab(palette.ground), marks: marks.compactMap { colors[$0] }.map(Self.oklab))
    }

    /// The places in `options` of up to `count` looks, the farthest first: each is the one whose nearest look among
    /// `taken` and those already chosen is farthest away; the earlier one wins a tie. `groups` names each option's
    /// kind, and a choice of several takes at least one of every kind there is.
    static func choose(_ options: [Look], groups: [Int], taken: [Look], count: Int) -> [Int] {
        var nearest = options.map { option in taken.map(option.distance).min() ?? .infinity }
        var chosen: [Int] = []
        while chosen.count < min(count, options.count) {
            let missing = Set(groups).subtracting(chosen.map { groups[$0] })
            let open = options.indices.filter { !chosen.contains($0) && (missing.count < count - chosen.count || missing.contains(groups[$0])) }
            guard let next = open.max(by: { nearest[$0] < nearest[$1] || (nearest[$0] == nearest[$1] && $0 > $1) }) else { break }
            chosen.append(next)
            for index in options.indices { nearest[index] = min(nearest[index], options[index].distance(to: options[next])) }
        }
        return chosen
    }

    private static func palette(map: Data, catalogID: String, seed: String?, background: String) throws
        -> (ground: UInt32, colors: [(name: String, rgb: UInt32)]) {
        let answer = try ExactJSON(data: InkuCore.resolvePalette(ExactJSON.object([
            "color_map": try ExactJSON(data: map), "catalog_id": .string(catalogID), "render_seed": .optional(seed),
            "background": .string(background),
        ]).data))
        if let error = answer["error"].string { throw HostError(error) }
        func rgb(_ color: ExactJSON) throws -> UInt32 {
            let channels = (color["concrete_rgb"].array ?? []).compactMap { $0.number.flatMap(UInt32.init) }
            guard channels.count == 3 else { throw HostError("invalid_palette_input") }
            return channels[0] << 16 | channels[1] << 8 | channels[2]
        }
        return (try rgb(answer["background"]), try (answer["observations"].array ?? []).map {
            (try $0.requiredString("abstract_color"), try rgb($0))
        })
    }

    /// Every `#rrggbb` written in the picture.
    static func colors(inSVG svg: String) -> Set<UInt32> {
        var found = Set<UInt32>()
        var value: UInt32 = 0, digits = -1
        for byte in svg.utf8 {
            if byte == UInt8(ascii: "#") { value = 0; digits = 0; continue }
            guard digits >= 0 else { continue }
            let digit: UInt32
            switch byte {
            case 48...57: digit = UInt32(byte) - 48
            case 65...70: digit = UInt32(byte) - 55
            case 97...102: digit = UInt32(byte) - 87
            default:
                if digits == 6 { found.insert(value) }
                digits = -1
                continue
            }
            digits += 1
            if digits > 6 { digits = -1 } else { value = value << 4 | digit }
        }
        return found
    }

    static func oklab(_ rgb: UInt32) -> SIMD3<Double> {
        func linear(_ shift: UInt32) -> Double {
            let value = Double((rgb >> shift) & 0xff) / 255
            return value <= 0.04045 ? value / 12.92 : pow((value + 0.055) / 1.055, 2.4)
        }
        let r = linear(16), g = linear(8), b = linear(0)
        let l = cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b)
        let m = cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b)
        let s = cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b)
        return SIMD3(0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
                     1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
                     0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s)
    }
}
