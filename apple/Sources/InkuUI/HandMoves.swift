import Foundation
import InkuHost
import InkuPersistence

/// One move an edge keeps as made by hand (Web `features/history/hand-moves.ts`): the names of the things that moved
/// whole, and how far as fractions of the paper (down is positive).
struct HandMove: Equatable {
    /// `key` tells a thing from another of the same title.
    struct Named: Equatable { let title: String, key: String }
    let named: [Named]
    let dx: Double, dy: Double

    /// The moves by hand an edge records, those whose amount can be read. A layout change's own `moves` (layer, from,
    /// to) are another thing.
    static func recorded(on edge: LineageEdge?) -> [HandMove] {
        guard let edge, edge.derivationKind == "layout_change", let metadata = try? ExactJSON(data: Data(edge.metadataJSON.utf8)) else { return [] }
        return (metadata["moves"].array ?? []).compactMap { move in
            guard let dx = move["dx"].number.flatMap(Double.init), let dy = move["dy"].number.flatMap(Double.init), dx.isFinite, dy.isFinite else { return nil }
            let titles = move["titles"].array ?? [], things = move["things"].array ?? []
            var seen: [String: Int] = [:]
            let named = titles.enumerated().compactMap { index, value -> Named? in
                guard let title = value.string, !title.isEmpty else { return nil }
                let again = seen[title, default: 0]
                seen[title] = again + 1
                let thing = titles.count == things.count ? things[index].number.flatMap(Double.init).flatMap(Int.init(exactly:)) : nil
                return Named(title: title, key: thing.map(String.init) ?? "\(title) \(again)")
            }
            return HandMove(named: named, dx: dx, dy: dy)
        }
    }

    /// "椿を右へ" or "椿 ほか 2 つ": what moved, each thing's moves put together. Things without names say only where to.
    @MainActor static func text(_ moves: [HandMove], whole: Bool = false, display: DisplaySettings) -> String? {
        var ways: [(key: String, title: String, dx: Double, dy: Double)] = []
        for move in moves {
            for thing in move.named {
                if let index = ways.firstIndex(where: { $0.key == thing.key }) { ways[index].dx += move.dx; ways[index].dy += move.dy }
                else { ways.append((thing.key, thing.title, move.dx, move.dy)) }
            }
        }
        let moved = ways.compactMap { way in
            direction(way.dx, way.dy, display: display).map { (title: whole ? way.title : GrabCopy.cut(way.title), to: $0) }
        }
        if let first = moved.first {
            return moved.count > 1 ? display.label("\(first.title) ほか \(moved.count - 1) つ", "\(first.title) and \(moved.count - 1) more")
                : display.label("\(first.title)を\(first.to)", "\(first.title): \(first.to)")
        }
        var nameless: [String] = []
        for move in moves where move.named.isEmpty {
            if let to = direction(move.dx, move.dy, display: display), !nameless.contains(to) { nameless.append(to) }
        }
        return nameless.isEmpty ? nil : nameless.joined(separator: display.label("・", ", "))
    }

    /// The core keeps four decimals; less than that is no move. Two directions are named when the shorter one is at
    /// least half of the longer.
    @MainActor private static func direction(_ dx: Double, _ dy: Double, display: DisplaySettings) -> String? {
        let x = abs(dx), y = abs(dy), least = 0.00005, both = 0.5
        guard x >= least || y >= least else { return nil }
        let across = x >= y * both ? (dx < 0 ? ("左", "left") : ("右", "right")) : nil
        let along = y >= x * both ? (dy < 0 ? ("上", "up") : ("下", "down")) : nil
        guard let across else { return display.label((along?.0 ?? "") + "へ", along?.1 ?? "") }
        let height = along.map { $0.1 == "up" ? "upper " : "lower " } ?? ""
        return display.label(across.0 + (along?.0 ?? "") + "へ", "to the " + height + across.1)
    }
}

/// Web `derivationText`: the kind's name with what was moved by hand, "配置（椿を右へ）". `whole` leaves long names uncut.
/// What the other kinds record stays with `compositionDerivationDetail`.
@MainActor
func derivationText(_ edge: LineageEdge?, whole: Bool = false, display: DisplaySettings) -> String {
    let label = derivationKindLabel(edge?.derivationKind, display: display)
    return HandMove.text(HandMove.recorded(on: edge), whole: whole, display: display).map { label + display.inParentheses($0) } ?? label
}

/// Web `derivationWhole`: the same uncut, for a tooltip over the line; empty when the line already says all of it.
@MainActor
func derivationWhole(_ edge: LineageEdge?, display: DisplaySettings) -> String {
    let whole = derivationText(edge, whole: true, display: display)
    return whole == derivationText(edge, display: display) ? "" : whole
}
