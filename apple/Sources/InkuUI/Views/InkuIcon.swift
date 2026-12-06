import SwiftUI

/// The Inku icons the app draws, by their Web names (`web/src/lib/icons/inkuIconShapes.ts`).
enum InkuIconName: String, CaseIterable, Sendable {
    case libThumbs = "lib-thumbs"
    case libList = "lib-list"
    case libChronological = "lib-chronological"
    case btnLineageVertical = "btn-lineage-vertical"
    case tabDescribe = "tab-describe"
}

/// Web `INKU_ICON_SHAPES` (`web/src/lib/icons/inkuIconShapes.ts`, generated there from the icon design data): the
/// inside of an `<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4"
/// stroke-linecap="round" stroke-linejoin="round">`. Each value is copied character for character from the Web
/// value of the same name (the keys below) and read by `InkuIconGlyph`; it is never redrawn by hand, so a later
/// icon is added by copying its string. `InkuIconShapesTests` compares every value with the Web file.
enum InkuIconShapes {
    static let source: [InkuIconName: String] = [
        // "lib-thumbs"
        .libThumbs: #"<rect x="2.9" y="3" width="4.2" height="4.2" rx="0.9" /><rect x="8.9" y="3" width="4.2" height="4.2" rx="0.9" /><rect x="2.9" y="8.8" width="4.2" height="4.2" rx="0.9" /><rect x="8.9" y="8.8" width="4.2" height="4.2" rx="0.9" />"#,
        // "lib-list"
        .libList: #"<circle cx="3.3" cy="3.8" r="0.9" fill="currentColor" stroke="none" /><circle cx="3.3" cy="8" r="0.9" fill="currentColor" stroke="none" /><circle cx="3.3" cy="12.2" r="0.9" fill="currentColor" stroke="none" /><path d="M6 3.8h7.2M6 8h7.2M6 12.2h7.2" />"#,
        // "lib-chronological"
        .libChronological: #"<circle cx="6.2" cy="8" r="4" /><path d="M6.2 5.8V8l1.6 1" /><path d="M12.6 3.4v9.2M11.1 11.1l1.5 1.5 1.5-1.5" />"#,
        // "btn-lineage-vertical"
        .btnLineageVertical: #"<circle cx="8" cy="4.2" r="1.4" /><circle cx="4.5" cy="11.8" r="1.4" /><circle cx="11.5" cy="11.8" r="1.4" /><path d="M8 5.6V8M4.5 10.4V9a1 1 0 0 1 1-1h5a1 1 0 0 1 1 1v1.4" />"#,
        // "tab-describe"
        .tabDescribe: #"<path d="M3 3.2h6.5M3 5.8h4.8M3 8.4h3.2" /><path d="M11.6 6.2l1.4 1.4-4.7 4.7-2.1.6.6-2.1Z" />"#,
    ]
}

/// One icon read from its SVG string, in the 16-unit box: what is stroked (the `<svg>` default, line 1.4, round
/// caps and joins, no fill) and what is filled (`fill="currentColor"`). The reader knows only the parts the copied
/// icons use: `rect` (x, y, width, height, rx), `circle` (cx, cy, r) and `path` (d with M L H V A Z, absolute and
/// relative), plus `fill` / `stroke` of `currentColor` or `none` on each. Anything else is an error rather than
/// being skipped, so a newly copied icon that needs more cannot be drawn short without a test failing.
struct InkuIconGlyph {
    struct ReadError: Error, Equatable, CustomStringConvertible {
        let description: String
    }

    var stroked = Path()
    var filled = Path()

    @MainActor private static var memo: [InkuIconName: InkuIconGlyph] = [:]

    /// The glyph of a copied icon. A string the reader refuses draws nothing here; `InkuIconShapesTests` reads
    /// every copied string and fails on such a refusal.
    @MainActor static func named(_ name: InkuIconName) -> InkuIconGlyph {
        if let known = memo[name] { return known }
        let glyph = (try? read(InkuIconShapes.source[name] ?? "")) ?? InkuIconGlyph()
        memo[name] = glyph
        return glyph
    }

    static func read(_ source: String) throws -> InkuIconGlyph {
        var glyph = InkuIconGlyph()
        var scanner = MarkupScanner(Array(source.unicodeScalars))
        var count = 0
        while try scanner.nextElement(into: &glyph) { count += 1 }
        guard count > 0 else { throw ReadError(description: "no element") }
        return glyph
    }

    // MARK: Elements

    private struct MarkupScanner {
        let chars: [Unicode.Scalar]
        var index = 0

        init(_ chars: [Unicode.Scalar]) { self.chars = chars }

        private mutating func skipSpace() {
            while index < chars.count, chars[index].properties.isWhitespace { index += 1 }
        }

        private mutating func name() -> String {
            let start = index
            while index < chars.count, chars[index] == "-" || chars[index].properties.isAlphabetic || ("0"..."9").contains(chars[index]) {
                index += 1
            }
            return String(String.UnicodeScalarView(chars[start..<index]))
        }

        /// Reads one `<tag name="value" ... />` into the glyph; false at the end of the string.
        mutating func nextElement(into glyph: inout InkuIconGlyph) throws -> Bool {
            skipSpace()
            guard index < chars.count else { return false }
            guard chars[index] == "<" else { throw ReadError(description: "expected < at \(index)") }
            index += 1
            let tag = name()
            var attributes: [String: String] = [:]
            while true {
                skipSpace()
                guard index < chars.count else { throw ReadError(description: "unclosed <\(tag)>") }
                if chars[index] == "/" {
                    guard index + 1 < chars.count, chars[index + 1] == ">" else { throw ReadError(description: "expected /> in <\(tag)>") }
                    index += 2
                    break
                }
                let key = name()
                guard !key.isEmpty, index + 1 < chars.count, chars[index] == "=", chars[index + 1] == "\"" else {
                    throw ReadError(description: "unreadable attribute in <\(tag)> at \(index)")
                }
                index += 2
                let start = index
                while index < chars.count, chars[index] != "\"" { index += 1 }
                guard index < chars.count else { throw ReadError(description: "unclosed value of \(key)") }
                guard attributes[key] == nil else { throw ReadError(description: "repeated \(key) in <\(tag)>") }
                attributes[key] = String(String.UnicodeScalarView(chars[start..<index]))
                index += 1
            }
            try InkuIconGlyph.add(tag: tag, attributes: attributes, to: &glyph)
            return true
        }
    }

    private static func add(tag: String, attributes: [String: String], to glyph: inout InkuIconGlyph) throws {
        var rest = attributes
        func paint(_ key: String, default value: Bool) throws -> Bool {
            switch rest.removeValue(forKey: key) {
            case nil: return value
            case "currentColor": return true
            case "none": return false
            case let other?: throw ReadError(description: "\(key)=\"\(other)\" in <\(tag)>")
            }
        }
        func number(_ key: String, required: Bool = true) throws -> Double? {
            guard let text = rest.removeValue(forKey: key) else {
                if required { throw ReadError(description: "<\(tag)> without \(key)") }
                return nil
            }
            var reader = NumberReader(Array(text.unicodeScalars))
            guard let value = reader.number(), reader.atEnd else { throw ReadError(description: "\(key)=\"\(text)\" in <\(tag)>") }
            return value
        }
        let fills = try paint("fill", default: false)
        let strokes = try paint("stroke", default: true)
        let shape: Path
        switch tag {
        case "rect":
            let x = try number("x", required: false) ?? 0, y = try number("y", required: false) ?? 0
            let width = try number("width")!, height = try number("height")!
            let radius = min(max(try number("rx", required: false) ?? 0, 0), width / 2, height / 2)
            guard width > 0, height > 0 else { throw ReadError(description: "empty <rect>") }
            shape = Path(roundedRect: CGRect(x: x, y: y, width: width, height: height),
                         cornerSize: CGSize(width: radius, height: radius), style: .circular)
        case "circle":
            let cx = try number("cx", required: false) ?? 0, cy = try number("cy", required: false) ?? 0
            let r = try number("r")!
            guard r > 0 else { throw ReadError(description: "empty <circle>") }
            shape = Path(ellipseIn: CGRect(x: cx - r, y: cy - r, width: 2 * r, height: 2 * r))
        case "path":
            guard let data = rest.removeValue(forKey: "d") else { throw ReadError(description: "<path> without d") }
            shape = try pathData(data)
        default:
            throw ReadError(description: "unknown element <\(tag)>")
        }
        guard rest.isEmpty else { throw ReadError(description: "unknown attributes \(rest.keys.sorted()) in <\(tag)>") }
        guard fills || strokes else { throw ReadError(description: "<\(tag)> draws nothing") }
        if strokes { glyph.stroked.addPath(shape) }
        if fills { glyph.filled.addPath(shape) }
    }

    // MARK: Path data

    private struct NumberReader {
        let chars: [Unicode.Scalar]
        var index = 0

        init(_ chars: [Unicode.Scalar]) { self.chars = chars }

        var atEnd: Bool {
            var probe = self
            probe.skipSeparators()
            return probe.index >= chars.count
        }

        mutating func skipSeparators() {
            while index < chars.count, chars[index].properties.isWhitespace || chars[index] == "," { index += 1 }
        }

        private func digit(_ at: Int) -> Bool { at < chars.count && ("0"..."9").contains(chars[at]) }

        /// An SVG number: sign, digits, a fraction, an exponent. "-2.1.6" is -2.1 followed by .6.
        mutating func number() -> Double? {
            skipSeparators()
            let start = index
            var at = index
            if at < chars.count, chars[at] == "-" || chars[at] == "+" { at += 1 }
            var digits = 0
            while digit(at) { at += 1; digits += 1 }
            if at < chars.count, chars[at] == "." {
                at += 1
                while digit(at) { at += 1; digits += 1 }
            }
            guard digits > 0 else { return nil }
            if at < chars.count, chars[at] == "e" || chars[at] == "E" {
                var exponent = at + 1
                if exponent < chars.count, chars[exponent] == "-" || chars[exponent] == "+" { exponent += 1 }
                if digit(exponent) {
                    at = exponent
                    while digit(at) { at += 1 }
                }
            }
            index = at
            return Double(String(String.UnicodeScalarView(chars[start..<at])))
        }

        /// An arc flag: a single 0 or 1, which may run into the next number ("1 1-1", "011").
        mutating func flag() -> Bool? {
            skipSeparators()
            guard index < chars.count, chars[index] == "0" || chars[index] == "1" else { return nil }
            defer { index += 1 }
            return chars[index] == "1"
        }

        /// The next command letter, or nil when a number follows (the previous command repeats).
        mutating func command() -> Unicode.Scalar? {
            skipSeparators()
            guard index < chars.count, chars[index].properties.isAlphabetic else { return nil }
            defer { index += 1 }
            return chars[index]
        }
    }

    static func pathData(_ data: String) throws -> Path {
        var reader = NumberReader(Array(data.unicodeScalars))
        var path = Path()
        var current = CGPoint.zero, start = CGPoint.zero
        var command: Unicode.Scalar?
        var started = false
        func need(_ value: Double?) throws -> Double {
            guard let value else { throw ReadError(description: "missing number in d=\"\(data)\"") }
            return value
        }
        while !reader.atEnd {
            if let letter = reader.command() {
                command = letter
            } else {
                guard let previous = command, previous != "Z", previous != "z" else {
                    throw ReadError(description: "number without a command in d=\"\(data)\"")
                }
            }
            guard let letter = command else { throw ReadError(description: "d=\"\(data)\" starts without a command") }
            guard started || letter == "M" || letter == "m" else { throw ReadError(description: "d=\"\(data)\" does not start with M") }
            started = true
            let relative = letter.properties.isLowercase
            let origin = relative ? current : .zero
            switch letter {
            case "M", "m":
                current = CGPoint(x: origin.x + (try need(reader.number())), y: origin.y + (try need(reader.number())))
                start = current
                path.move(to: current)
                command = relative ? "l" : "L"  // further pairs are lines
            case "L", "l":
                current = CGPoint(x: origin.x + (try need(reader.number())), y: origin.y + (try need(reader.number())))
                path.addLine(to: current)
            case "H", "h":
                current = CGPoint(x: origin.x + (try need(reader.number())), y: current.y)
                path.addLine(to: current)
            case "V", "v":
                current = CGPoint(x: current.x, y: origin.y + (try need(reader.number())))
                path.addLine(to: current)
            case "A", "a":
                let rx = try need(reader.number()), ry = try need(reader.number()), rotation = try need(reader.number())
                guard let large = reader.flag(), let sweep = reader.flag() else {
                    throw ReadError(description: "unreadable arc flags in d=\"\(data)\"")
                }
                let end = CGPoint(x: origin.x + (try need(reader.number())), y: origin.y + (try need(reader.number())))
                addArc(to: &path, from: current, rx: rx, ry: ry, rotation: rotation, large: large, sweep: sweep, end: end)
                current = end
            case "Z", "z":
                path.closeSubpath()
                current = start
            default:
                throw ReadError(description: "unknown path command \(letter) in d=\"\(data)\"")
            }
        }
        return path
    }

    /// SVG 1.1 F.6.5: the endpoint arc turned into its centre form, then drawn as cubic curves of at most 90°.
    private static func addArc(to path: inout Path, from p0: CGPoint, rx: Double, ry: Double, rotation: Double,
                               large: Bool, sweep: Bool, end p1: CGPoint) {
        if p0 == p1 { return }
        var rx = abs(rx), ry = abs(ry)
        if rx == 0 || ry == 0 { path.addLine(to: p1); return }
        let phi = rotation * .pi / 180, cosPhi = cos(phi), sinPhi = sin(phi)
        let dx = (p0.x - p1.x) / 2, dy = (p0.y - p1.y) / 2
        let x1 = cosPhi * dx + sinPhi * dy, y1 = -sinPhi * dx + cosPhi * dy
        let lambda = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry)
        if lambda > 1 { rx *= lambda.squareRoot(); ry *= lambda.squareRoot() }
        let numerator = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1
        let denominator = rx * rx * y1 * y1 + ry * ry * x1 * x1
        let coefficient = (large == sweep ? -1.0 : 1.0) * max(0, numerator / denominator).squareRoot()
        let cxPrime = coefficient * rx * y1 / ry, cyPrime = -coefficient * ry * x1 / rx
        let cx = cosPhi * cxPrime - sinPhi * cyPrime + (p0.x + p1.x) / 2
        let cy = sinPhi * cxPrime + cosPhi * cyPrime + (p0.y + p1.y) / 2
        func angle(_ ux: Double, _ uy: Double, _ vx: Double, _ vy: Double) -> Double { atan2(ux * vy - uy * vx, ux * vx + uy * vy) }
        let ux = (x1 - cxPrime) / rx, uy = (y1 - cyPrime) / ry, vx = (-x1 - cxPrime) / rx, vy = (-y1 - cyPrime) / ry
        let theta = angle(1, 0, ux, uy)
        var delta = angle(ux, uy, vx, vy)
        if !sweep, delta > 0 { delta -= 2 * .pi }
        if sweep, delta < 0 { delta += 2 * .pi }
        let segments = max(1, Int((abs(delta) / (.pi / 2)).rounded(.up)))
        let step = delta / Double(segments), handle = 4.0 / 3.0 * tan(step / 4)
        func map(_ x: Double, _ y: Double) -> CGPoint {
            CGPoint(x: cx + rx * cosPhi * x - ry * sinPhi * y, y: cy + rx * sinPhi * x + ry * cosPhi * y)
        }
        for segment in 0..<segments {
            let a = theta + Double(segment) * step, b = a + step
            let (cosA, sinA, cosB, sinB) = (cos(a), sin(a), cos(b), sin(b))
            let target = segment == segments - 1 ? p1 : map(cosB, sinB)
            path.addCurve(to: target, control1: map(cosA - handle * sinA, sinA + handle * cosA),
                          control2: map(cosB + handle * sinB, sinB - handle * cosB))
        }
    }
}

/// Web `InkuIcon.svelte`: a decorative icon beside its word, 16 × the text-size setting (Web
/// `calc(16px * var(--ui-text-scale))`), the line 1.4 of the 16-unit box widened in the same ratio, in the
/// foreground colour of the word. Hidden from VoiceOver; the word stays the label.
struct InkuIcon: View {
    let name: InkuIconName
    @Environment(\.inkuTextScale) private var scale

    var body: some View {
        let glyph = InkuIconGlyph.named(name)
        let side = 16 * scale
        ZStack {
            InkuIconShape(path: glyph.stroked)
                .stroke(style: StrokeStyle(lineWidth: 1.4 * scale, lineCap: .round, lineJoin: .round))
            InkuIconShape(path: glyph.filled).fill()
        }
        .frame(width: side, height: side)
        .accessibilityHidden(true)
    }
}

/// A path in the 16-unit box, stretched to the frame it is given.
private struct InkuIconShape: Shape {
    let path: Path

    func path(in rect: CGRect) -> Path {
        path.applying(CGAffineTransform(translationX: rect.minX, y: rect.minY).scaledBy(x: rect.width / 16, y: rect.height / 16))
    }
}
