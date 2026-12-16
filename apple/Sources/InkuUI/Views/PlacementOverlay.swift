import SwiftUI
import InkuHost

/// Draw above the displayed paper only. The hit shape follows the stroke, leaving its interior to pan.
struct PlacementOverlay: View {
    let draft: PlacementDraft
    let paper: CGRect
    @Binding var text: String
    var thumbnail = false
    @State private var preview: (index: Int, mark: ExactJSON)?
    @State private var translation: (index: Int, delta: CGSize)?
    @State private var lastTurn: ContinuousClock.Instant?
    @Namespace private var space

    private func point(_ x: ExactJSON, _ y: ExactJSON) -> CGPoint {
        CGPoint(x: paper.minX + paper.width * CGFloat(x.number.flatMap(Double.init) ?? 0),
                y: paper.minY + paper.height * CGFloat(y.number.flatMap(Double.init) ?? 0))
    }
    private func center(_ mark: ExactJSON) -> CGPoint { point(mark["cx"], mark["cy"]) }

    private func path(_ mark: ExactJSON) -> Path {
        let a = point(mark["x"], mark["y"]), b = point(mark["x2"], mark["y2"])
        var path = Path()
        func end(_ p: CGPoint) { path.addEllipse(in: CGRect(x: p.x - 4, y: p.y - 4, width: 8, height: 8)) }
        switch mark["shape"].string {
        case "frame":
            let frame = CGRect(x: a.x, y: a.y, width: b.x - a.x, height: b.y - a.y)
            let inset = frame.intersection(paper.insetBy(dx: 2, dy: 2))
            path.addRect(thumbnail && !inset.isEmpty ? inset : frame)
        case "cross":
            path.move(to: CGPoint(x: a.x - 8, y: a.y)); path.addLine(to: CGPoint(x: a.x + 8, y: a.y))
            path.move(to: CGPoint(x: a.x, y: a.y - 8)); path.addLine(to: CGPoint(x: a.x, y: a.y + 8))
        case "polyline":
            path.addLines((mark["points"].array ?? []).compactMap {
                guard let pair = $0.array, pair.count == 2 else { return nil }
                return point(pair[0], pair[1])
            })
            end(a); end(b)
        case "line": path.move(to: a); path.addLine(to: b); end(a); end(b)
        case "turn": path.move(to: a); path.addLine(to: b); end(b)
        default: break
        }
        return path
    }

    var body: some View {
        if draft.visible, let rows = draft.states?.rows, draft.query?.source.utf8.elementsEqual(text.utf8) == true {
            ZStack {
                ForEach(rows) { row in
                    if row.hasMark { mark(row) }
                }
            }.coordinateSpace(name: space)
        }
    }

    @ViewBuilder private func mark(_ row: PlacementQuery.Row) -> some View {
        let current = preview?.index == row.id ? preview!.mark : row.raw["overlay"]
        let previous = row.raw["previous"]
        let color: Color = draft.selected == row.id ? .orange : .blue
        let delta = translation?.index == row.id ? translation?.delta ?? .zero : .zero
        let mid = CGPoint(x: center(current).x + delta.width, y: center(current).y + delta.height)
        if previous.object != nil {
            path(previous).stroke(color, style: StrokeStyle(lineWidth: 1.5, dash: [4, 3])).allowsHitTesting(false)
            Path { $0.move(to: center(previous)); $0.addLine(to: mid) }.stroke(color, lineWidth: 1).allowsHitTesting(false)
        }
        if !row.label.isEmpty {
            let label = Text(row.label).font(.caption2).lineLimit(1).minimumScaleFactor(0.65)
                .padding(2).background(.regularMaterial).allowsHitTesting(false)
            if thumbnail {
                let width = min(128, max(0, paper.width - 4))
                let height = min(18, paper.height)
                let x = min(paper.maxX - width / 2, max(paper.minX + width / 2, mid.x))
                let y = min(paper.maxY - height / 2, max(paper.minY + height / 2, mid.y - 24))
                label.frame(width: width, height: height).position(x: x, y: y)
            } else {
                label.position(x: mid.x, y: mid.y - 16)
            }
        }
        let stroke = path(current).applying(CGAffineTransform(translationX: delta.width, y: delta.height))
        let hit = row.kind == "angle" ? Path(ellipseIn: CGRect(x: mid.x - 11, y: mid.y - 11, width: 22, height: 22))
            : stroke.strokedPath(StrokeStyle(lineWidth: 15, lineCap: .round, lineJoin: .round))
        stroke.stroke(.white.opacity(0.85), lineWidth: 4).allowsHitTesting(false)
        stroke.stroke(color, lineWidth: 2).contentShape(hit)
            .accessibilityLabel(row.label)
            .gesture(DragGesture(minimumDistance: 0, coordinateSpace: .named(space))
                .onChanged { value in
                    draft.select(row)
                    guard draft.editable else { return }
                    // Translation is in displayed paper points. Only rotation needs a core preview.
                    guard row.raw["overlay"]["shape"].string == "turn" else {
                        translation = (row.id, value.translation)
                        return
                    }
                    if let lastTurn, lastTurn.duration(to: .now) < .milliseconds(32) { return }
                    lastTurn = .now
                    let drag = CanvasInteraction.placementDrag(from: value.startLocation, to: value.location, in: paper)
                    if let result = try? draft.move(row, drag: drag), result["overlay"].object != nil {
                        preview = (row.id, result["overlay"])
                    }
                }
                .onEnded { value in
                    defer { preview = nil; translation = nil; lastTurn = nil }
                    guard draft.editable, value.translation != .zero else { return }
                    let drag = CanvasInteraction.placementDrag(from: value.startLocation, to: value.location, in: paper)
                    do { try draft.apply(draft.move(row, drag: drag), index: row.id, source: text) { text = $0 } }
                    catch { draft.failure = true }
                })
    }
}
