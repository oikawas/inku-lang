import SwiftUI

/// The two grids of the Web's icons (`InkuIcon.svelte`): the 16 x 16 shapes drawn with stroke-width 1.4, and the
/// heading shapes (`<InkuIcon heading>`) on a 22 x 22 grid with stroke-width 2.
enum InkuIconGrid: Sendable {
    case icon, heading

    /// The side of the `viewBox`, which is also the side in points at text scale 1.
    var side: Double { self == .icon ? 16 : 22 }
    /// The `<svg>`'s stroke-width, the line of every part that does not set its own.
    var lineWidth: Double { self == .icon ? 1.4 : 2 }
}

/// One element of an icon with the paint the `<svg>` and the element give it, in the grid's units. SVG paints the
/// fill, then the stroke, and `opacity` applies to the element as a whole.
struct InkuIconLayer {
    enum Paint: Equatable {
        /// `currentColor`: the foreground of the place the icon stands in.
        case foreground
        /// `#rrggbb` (only the logo's red `#c44536` today), sRGB.
        case fixed(red: Double, green: Double, blue: Double)
    }

    var path: Path
    var fill: Paint?
    var stroke: Paint?
    /// `stroke-width`; nil takes the grid's line.
    var lineWidth: Double?
    /// `stroke-dasharray`, empty for a solid line.
    var dash: [Double] = []
    /// `opacity`, 1 when absent.
    var opacity: Double = 1
}

/// One icon read from its Web SVG string (`InkuIconShapes.swift`), as layers in its grid. The reader knows the
/// parts the Web's shapes use: `rect` (x, y, width, height, rx), `circle` (cx, cy, r), `ellipse` (cx, cy, rx, ry),
/// `path` (d with M L H V C S A Z, absolute and relative, with implied repeats and numbers run together such as
/// "1.1.6"), and on each element `fill` / `stroke` of `currentColor`, `none` or `#rrggbb`, `opacity`,
/// `stroke-width` and `stroke-dasharray`. Anything else is an error rather than being skipped, so a Web shape that
/// needs more cannot be drawn short without `InkuIconShapesTests` failing.
struct InkuIconGlyph {
    struct ReadError: Error, Equatable, CustomStringConvertible {
        let description: String
    }

    var grid: InkuIconGrid = .icon
    var layers: [InkuIconLayer] = []

    /// The union of every layer's outline (without the line's width), in grid units.
    var bounds: CGRect {
        layers.map(\.path.boundingRect).reduce(CGRect.null) { $0.union($1) }
    }

    @MainActor private static var memo: [InkuIconName: InkuIconGlyph] = [:]
    @MainActor private static var headingMemo: [InkuHeadingIconName: InkuIconGlyph] = [:]

    /// The glyph of a Web icon. A string the reader refuses draws nothing here; `InkuIconShapesTests` reads every
    /// string and fails on such a refusal.
    @MainActor static func named(_ name: InkuIconName) -> InkuIconGlyph {
        if let known = memo[name] { return known }
        let glyph = (try? read(name.source, grid: .icon)) ?? InkuIconGlyph(grid: .icon)
        memo[name] = glyph
        return glyph
    }

    @MainActor static func named(_ name: InkuHeadingIconName) -> InkuIconGlyph {
        if let known = headingMemo[name] { return known }
        let glyph = (try? read(name.source, grid: .heading)) ?? InkuIconGlyph(grid: .heading)
        headingMemo[name] = glyph
        return glyph
    }

    static func read(_ source: String, grid: InkuIconGrid = .icon) throws -> InkuIconGlyph {
        var glyph = InkuIconGlyph(grid: grid)
        var scanner = MarkupScanner(Array(source.unicodeScalars))
        while let (tag, attributes) = try scanner.nextElement() {
            glyph.layers.append(try layer(tag: tag, attributes: attributes))
        }
        guard !glyph.layers.isEmpty else { throw ReadError(description: "no element") }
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

        /// Reads one `<tag name="value" ... />`; nil at the end of the string.
        mutating func nextElement() throws -> (String, [String: String])? {
            skipSpace()
            guard index < chars.count else { return nil }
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
            return (tag, attributes)
        }
    }

    private static func layer(tag: String, attributes: [String: String]) throws -> InkuIconLayer {
        var rest = attributes
        func paint(_ key: String, default value: InkuIconLayer.Paint?) throws -> InkuIconLayer.Paint? {
            guard let text = rest.removeValue(forKey: key) else { return value }
            switch text {
            case "currentColor": return .foreground
            case "none": return nil
            default:
                let digits = Array(text.unicodeScalars.dropFirst())
                guard text.hasPrefix("#"), digits.count == 6, let value = UInt32(String(String.UnicodeScalarView(digits)), radix: 16) else {
                    throw ReadError(description: "\(key)=\"\(text)\" in <\(tag)>")
                }
                return .fixed(red: Double(value >> 16 & 0xff) / 255, green: Double(value >> 8 & 0xff) / 255,
                              blue: Double(value & 0xff) / 255)
            }
        }
        func numbers(_ key: String) throws -> [Double]? {
            guard let text = rest.removeValue(forKey: key) else { return nil }
            var reader = NumberReader(Array(text.unicodeScalars))
            var values: [Double] = []
            while !reader.atEnd {
                guard let value = reader.number() else { throw ReadError(description: "\(key)=\"\(text)\" in <\(tag)>") }
                values.append(value)
            }
            guard !values.isEmpty else { throw ReadError(description: "\(key)=\"\(text)\" in <\(tag)>") }
            return values
        }
        func number(_ key: String, required: Bool = true) throws -> Double? {
            guard let values = try numbers(key) else {
                if required { throw ReadError(description: "<\(tag)> without \(key)") }
                return nil
            }
            guard values.count == 1 else { throw ReadError(description: "\(key) of \(values.count) numbers in <\(tag)>") }
            return values[0]
        }
        let fill = try paint("fill", default: nil)
        let stroke = try paint("stroke", default: .foreground)
        let opacity = try number("opacity", required: false) ?? 1
        guard (0...1).contains(opacity) else { throw ReadError(description: "opacity \(opacity) in <\(tag)>") }
        let lineWidth = try number("stroke-width", required: false)
        if let lineWidth, lineWidth <= 0 { throw ReadError(description: "stroke-width \(lineWidth) in <\(tag)>") }
        let dash = try numbers("stroke-dasharray") ?? []
        guard dash.allSatisfy({ $0 >= 0 }), dash.isEmpty || dash.contains(where: { $0 > 0 }) else {
            throw ReadError(description: "stroke-dasharray \(dash) in <\(tag)>")
        }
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
        case "ellipse":
            let cx = try number("cx", required: false) ?? 0, cy = try number("cy", required: false) ?? 0
            let rx = try number("rx")!, ry = try number("ry")!
            guard rx > 0, ry > 0 else { throw ReadError(description: "empty <ellipse>") }
            shape = Path(ellipseIn: CGRect(x: cx - rx, y: cy - ry, width: 2 * rx, height: 2 * ry))
        case "path":
            guard let data = rest.removeValue(forKey: "d") else { throw ReadError(description: "<path> without d") }
            shape = try pathData(data)
        default:
            throw ReadError(description: "unknown element <\(tag)>")
        }
        guard rest.isEmpty else { throw ReadError(description: "unknown attributes \(rest.keys.sorted()) in <\(tag)>") }
        guard fill != nil || stroke != nil else { throw ReadError(description: "<\(tag)> draws nothing") }
        // A `Path(roundedRect:)` or `Path(ellipseIn:)` left as it is keeps its kind, and SwiftUI strokes such a path
        // with its own rounded-rectangle and ellipse drawing, a heavier line at 1x than the general path the Web's
        // SVG and the two-path icon of Build 1584 drew (lib-thumbs 109.6 against Chrome's 86.5, 2026-12-07). The
        // outline is copied into a general path.
        var general = Path()
        shape.forEach { element in
            switch element {
            case .move(let to): general.move(to: to)
            case .line(let to): general.addLine(to: to)
            case .quadCurve(let to, let control): general.addQuadCurve(to: to, control: control)
            case .curve(let to, let control1, let control2): general.addCurve(to: to, control1: control1, control2: control2)
            case .closeSubpath: general.closeSubpath()
            }
        }
        return InkuIconLayer(path: general, fill: fill, stroke: stroke, lineWidth: lineWidth, dash: dash, opacity: opacity)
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
        // The second control point of the last C or S, which a following S reflects (SVG 1.1 8.3.6).
        var lastCubicControl: CGPoint?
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
            func point() throws -> CGPoint {
                CGPoint(x: origin.x + (try need(reader.number())), y: origin.y + (try need(reader.number())))
            }
            var cubicControl: CGPoint?
            switch letter {
            case "M", "m":
                current = try point()
                start = current
                path.move(to: current)
                command = relative ? "l" : "L"  // further pairs are lines
            case "L", "l":
                current = try point()
                path.addLine(to: current)
            case "H", "h":
                current = CGPoint(x: origin.x + (try need(reader.number())), y: current.y)
                path.addLine(to: current)
            case "V", "v":
                current = CGPoint(x: current.x, y: origin.y + (try need(reader.number())))
                path.addLine(to: current)
            case "C", "c":
                let control1 = try point(), control2 = try point(), end = try point()
                path.addCurve(to: end, control1: control1, control2: control2)
                cubicControl = control2
                current = end
            case "S", "s":
                // The first control point mirrors the last C or S's second one about the current point; after any
                // other command it is the current point.
                let control1 = lastCubicControl.map { CGPoint(x: 2 * current.x - $0.x, y: 2 * current.y - $0.y) } ?? current
                let control2 = try point(), end = try point()
                path.addCurve(to: end, control1: control1, control2: control2)
                cubicControl = control2
                current = end
            case "A", "a":
                let rx = try need(reader.number()), ry = try need(reader.number()), rotation = try need(reader.number())
                guard let large = reader.flag(), let sweep = reader.flag() else {
                    throw ReadError(description: "unreadable arc flags in d=\"\(data)\"")
                }
                let end = try point()
                addArc(to: &path, from: current, rx: rx, ry: ry, rotation: rotation, large: large, sweep: sweep, end: end)
                current = end
            case "Z", "z":
                path.closeSubpath()
                current = start
            default:
                throw ReadError(description: "unknown path command \(letter) in d=\"\(data)\"")
            }
            lastCubicControl = cubicControl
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

/// Web `InkuIcon.svelte`: an icon in the foreground colour of the place it stands in, 16 × the text-size setting
/// (Web `calc(16px * var(--ui-text-scale))`), or 22 × the setting for a heading shape (`<InkuIcon heading>`), with
/// the grid's line (1.4 or 2) widened in the same ratio. One `Canvas` draws every layer with its own paint:
/// `currentColor` is the `.foreground` shading, which follows `.secondary`, `.tertiary`, an accent and a disabled
/// button exactly as stroked and filled `Shape`s do (measured 2026-12-07, light and dark).
///
/// Beside a word it is decoration and hidden from VoiceOver; the word stays the label. Where the icon stands for
/// the word (Web `StatusLineIcon`: `role="img"`, `aria-label`, `title`), `named(_:tooltip:)` gives it the word as
/// its accessibility label and the bubble. `dim` is Web `.dim`, `InkuColor.iconDim`.
struct InkuIcon: View {
    private enum Shape {
        case icon(InkuIconName)
        case heading(InkuHeadingIconName)
    }

    private let shape: Shape
    private let dim: Bool
    private var label: String?
    private var tooltip = ""
    private var factor = 1.0
    @Environment(\.inkuTextScale) private var scale

    init(name: InkuIconName, dim: Bool = false) {
        shape = .icon(name)
        self.dim = dim
    }

    init(heading name: InkuHeadingIconName, dim: Bool = false) {
        shape = .heading(name)
        self.dim = dim
    }

    /// The icon in place of a word: VoiceOver reads `label` as an image, and the pointer (or focus) shows
    /// `tooltip`, which the caller takes from `DisplaySettings.tooltip` so the rail switch can hide it ("" shows
    /// nothing). Web `StatusLineIcon` uses the label for both.
    func named(_ label: String, tooltip: String) -> InkuIcon {
        var named = self
        named.label = label
        named.tooltip = tooltip
        return named
    }

    /// The side times `factor`, for a place whose words are set in another size than the Web's beside the same
    /// icon (the status line: the Web's 16 beside 11, Swift's values are 12, so 16 × 12 / 11).
    func scaled(_ factor: Double) -> InkuIcon {
        var scaled = self
        scaled.factor = factor
        return scaled
    }

    var body: some View {
        let glyph: InkuIconGlyph = switch shape {
        case .icon(let name): InkuIconGlyph.named(name)
        case .heading(let name): InkuIconGlyph.named(name)
        }
        let side = glyph.grid.side * scale * factor
        // The foreground is left to the place unless dim: setting `.foreground` again would pin it to the
        // primary colour and lose `.secondary`, an accent or a disabled button around it.
        let canvas = InkuIconCanvas(glyph: glyph, dim: dim)
            .frame(width: side, height: side)
        if let label {
            canvas
                .accessibilityElement()
                .accessibilityLabel(label)
                .accessibilityAddTraits(.isImage)
                .inkuTooltip(tooltip, focus: .none)
        } else {
            canvas.accessibilityHidden(true)
        }
    }
}

/// The layers of one glyph, its grid stretched to the frame. SVG order: each element's fill, then its stroke, the
/// pair at the element's opacity as one group (only `btn-paint` and `btn-star-filled` fill and stroke one element,
/// and neither sets an opacity, so the group is only drawn for such a pair).
private struct InkuIconCanvas: View {
    let glyph: InkuIconGlyph
    let dim: Bool

    var body: some View {
        Canvas { context, size in
            let unit: CGFloat = size.width / glyph.grid.side
            let scale = CGAffineTransform(scaleX: unit, y: size.height / glyph.grid.side)
            for layer in glyph.layers {
                let path = layer.path.applying(scale)
                // SVG repeats an odd dash list to make it even.
                let dash: [CGFloat] = (layer.dash.count % 2 == 1 ? layer.dash + layer.dash : layer.dash).map { CGFloat($0) * unit }
                let style = StrokeStyle(lineWidth: (layer.lineWidth ?? glyph.grid.lineWidth) * unit, lineCap: .round,
                                        lineJoin: .round, dash: dash)
                func draw(_ context: inout GraphicsContext) {
                    if let fill = layer.fill { context.fill(path, with: shading(fill)) }
                    if let stroke = layer.stroke { context.stroke(path, with: shading(stroke), style: style) }
                }
                var element = context
                element.opacity = layer.opacity
                if layer.opacity < 1, layer.fill != nil, layer.stroke != nil {
                    element.drawLayer { draw(&$0) }
                } else {
                    draw(&element)
                }
            }
        }
    }

    private func shading(_ paint: InkuIconLayer.Paint) -> GraphicsContext.Shading {
        switch paint {
        case .foreground: dim ? .style(InkuColor.iconDim) : .foreground
        case let .fixed(red, green, blue): .color(Color(.sRGB, red: red, green: green, blue: blue))
        }
    }
}
