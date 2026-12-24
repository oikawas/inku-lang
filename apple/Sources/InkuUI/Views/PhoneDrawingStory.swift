import InkuHost
import InkuPersistence
import SwiftUI
#if os(iOS)
import UIKit
#endif

/// What the iPhone shows of a drawing: the words (or the photo), the phrases read in them, the instructions and the
/// picture. A running drawing makes it from its wait, a saved work from its records; neither sends anything.
struct PhoneDrawingStory {
    enum Scene: Hashable { case source, phrases, instructions, picture }
    struct Line: Identifiable, Equatable {
        let id: Int
        let text: String
        let isTitle: Bool
    }

    let words: String
    let fromPhoto: Bool
    let phrases: [String]
    let instructions: String
    let scenes: [Scene]

    @MainActor init(wait: PhoneDrawingWait) {
        words = wait.description
        fromPhoto = wait.photo != nil
        phrases = Self.phrases(wait.material["answer"], in: wait.description)
        instructions = wait.instructions ?? ""
        scenes = [.source] + (phrases.isEmpty ? [] : [.phrases]) + [.instructions, .picture]
    }

    /// Without the records (`context` nil) only the phrases are missing; `fromPhoto` is what the library knows of the work.
    init(work: SavedWork, context: SavedAuthoringContext?, fromPhoto: Bool = false) {
        words = work.effectiveSourceText.trimmingCharacters(in: DescriptionLabels.descriptionWhitespace)
        self.fromPhoto = fromPhoto || context?.imageDDL != nil
        let record = context?.descriptionDDL.flatMap { try? ExactJSON(data: $0) } ?? .null
        phrases = Self.phrases(record["composition"]["answer"], in: words)
        instructions = work.ddl ?? ""
        let hasInstructions = !instructions.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        scenes = (words.isEmpty && !self.fromPhoto ? [] : [.source]) + (phrases.isEmpty ? [] : [.phrases])
            + (hasInstructions ? [.instructions] : []) + [.picture]
    }

    /// The author's own words behind each thing, in the order they were written.
    static func phrases(_ answer: ExactJSON, in words: String) -> [String] {
        var found: [(text: String, at: String.Index)] = []
        for thing in answer["things"].array ?? [] {
            let quote = (thing["quote"].string ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
            let text = quote.isEmpty ? (thing["what"].string ?? "").trimmingCharacters(in: .whitespacesAndNewlines) : quote
            guard !text.isEmpty, !found.contains(where: { $0.text == text }) else { continue }
            found.append((text, words.range(of: text)?.lowerBound ?? words.endIndex))
        }
        return found.enumerated().sorted { ($0.element.at, $0.offset) < ($1.element.at, $1.offset) }.map(\.element.text)
    }

    /// The instructions that fit one scene: the start of every titled part, or the start of the text without titles.
    static func excerpt(_ source: String, limit: Int = 16) -> [Line] {
        let titles = Set(DdlTitles.lineRanges(source).map(\.location))
        var offset = 0
        var parts: [[Line]] = [[]]
        for (index, raw) in source.components(separatedBy: "\n").enumerated() {
            defer { offset += (raw as NSString).length + 1 }
            let text = raw.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !text.isEmpty else { continue }
            if titles.contains(offset) { parts.append([Line(id: index, text: DdlTitles.name(text) ?? text, isTitle: true)]) }
            else { parts[parts.count - 1].append(Line(id: index, text: text, isTitle: false)) }
        }
        parts.removeAll(where: \.isEmpty)
        let share = max(2, limit / max(1, parts.count))
        return Array(parts.flatMap { $0.prefix(share) }.prefix(limit))
    }

    /// How long a replay stays on a scene. With the picture's frames (`PhoneDrawingAssembly.frameInterval`) and its
    /// last pause, a replay takes about ten seconds.
    static func duration(_ scene: Scene) -> Duration {
        switch scene {
        case .source: .milliseconds(1700)
        case .phrases: .milliseconds(2000)
        case .instructions: .milliseconds(2900)
        case .picture: .milliseconds(1200)
        }
    }
    /// The frames are made while the first scenes play; this is how much longer the instructions wait for them.
    static let frameGrace: Duration = .seconds(3)
}

@MainActor
enum PhoneStoryText {
    /// Instruction lines in the saijiki's colors, for a black page.
    static func highlighted(_ source: String, model: AppModel) -> [AttributedString] {
        #if os(iOS)
        let dark = UITraitCollection(userInterfaceStyle: .dark)
        return source.components(separatedBy: "\n").map { line in
            var attributed = AttributedString(line)
            for mark in model.ddlHighlighter.marks(line) {
                guard let color = mark.style.attributes[.foregroundColor] as? UIColor,
                      let sourceRange = Range(mark.range, in: line),
                      let range = Range(sourceRange, in: attributed) else { continue }
                attributed[range].foregroundColor = Color(uiColor: color.resolvedColor(with: dark))
            }
            return attributed
        }
        #else
        return source.components(separatedBy: "\n").map { AttributedString($0) }
        #endif
    }
}

/// Which scene of the story is on.
@MainActor
struct PhoneStorySteps: View {
    let story: PhoneDrawingStory
    let scene: PhoneDrawingStory.Scene
    let display: DisplaySettings

    var body: some View {
        let current = story.scenes.firstIndex(of: scene) ?? 0
        HStack(spacing: 8) {
            ForEach(Array(story.scenes.enumerated()), id: \.element) { index, step in
                if index != 0 { Text("→").foregroundStyle(.secondary).accessibilityHidden(true) }
                VStack(spacing: 3) {
                    Text(label(step)).foregroundStyle(Color.white.opacity(index == current ? 1 : index < current ? 0.72 : 0.45))
                    Capsule().fill(index == current ? .white : .clear).frame(width: 18, height: 2)
                }
            }
        }.inkuFont(13).lineLimit(1).minimumScaleFactor(0.6).padding(.vertical, 8).padding(.horizontal, 8)
    }

    private func label(_ step: PhoneDrawingStory.Scene) -> String {
        switch step {
        case .source: story.fromPhoto ? display.localized("写真") : display.label("言葉", "Words")
        case .phrases: display.label("節", "Phrases")
        case .instructions: display.label("指示書", "Instructions")
        case .picture: display.label("絵", "Picture")
        }
    }
}

/// One scene of the story in the box it is given. The picture belongs to the page that shows it.
@MainActor
struct PhoneStorySceneView<Picture: View>: View {
    let model: AppModel
    let story: PhoneDrawingStory
    let scene: PhoneDrawingStory.Scene
    /// The photo while it is at hand; a saved work does not keep it.
    var photo: CGImage? = nil
    let moving: Bool
    @ViewBuilder let picture: () -> Picture

    var body: some View {
        ZStack {
            switch scene {
            case .source:
                source.transition(.opacity)
            case .phrases:
                VStack(spacing: 20) {
                    ForEach(Array(story.phrases.enumerated()), id: \.offset) { index, phrase in
                        Text(phrase).inkuFont(20, design: .serif).multilineTextAlignment(.center).minimumScaleFactor(0.4)
                            .modifier(PhoneStoryAppear(index: index, moving: moving, step: 0.35))
                    }
                }.padding(.horizontal, 26).transition(.opacity)
            case .instructions:
                instructions.transition(.opacity)
            case .picture:
                picture().transition(.opacity)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity).clipped()
        .animation(moving ? .easeOut(duration: 0.4) : nil, value: scene)
    }

    @ViewBuilder private var source: some View {
        if let photo {
            Image(decorative: photo, scale: 1).resizable().scaledToFit()
        } else {
            Text(story.fromPhoto ? model.display.label("写真から", "From a photo") : story.words)
                .inkuFont(20, design: .serif).lineSpacing(6).multilineTextAlignment(.center).minimumScaleFactor(0.3)
                .padding(.horizontal, 26)
        }
    }

    private var instructions: some View {
        let lines = PhoneDrawingStory.excerpt(story.instructions)
        return VStack(alignment: .leading, spacing: 5) {
            ForEach(Array(lines.enumerated()), id: \.element.id) { index, line in
                Group {
                    if line.isTitle { Text(line.text).inkuFont(16, weight: .semibold, design: .serif).padding(.top, 8) }
                    else { Text(PhoneStoryText.highlighted(line.text, model: model).first ?? AttributedString(line.text)).inkuFont(12) }
                }
                .lineLimit(2).modifier(PhoneStoryAppear(index: index, moving: moving, step: 0.1))
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading).padding(.horizontal, 26)
    }
}

private struct PhoneStoryAppear: ViewModifier {
    let index: Int
    let moving: Bool
    let step: Double
    @State private var shown = false
    func body(content: Content) -> some View {
        content.opacity(shown || !moving ? 1 : 0).offset(y: shown || !moving ? 0 : 8)
            .onAppear { withAnimation(moving ? .easeOut(duration: 0.5).delay(Double(index) * step) : nil) { shown = true } }
    }
}

/// ▶: how a saved work was drawn, from its own records. The first scene needs only the work and shows at once, while
/// the records are read and the picture is made ready; what the records do not give is left out. A press goes on at once.
@MainActor
struct PhoneDrawingReplayView: View {
    let model: AppModel
    let work: SavedWork
    let onFinish: () -> Void

    @Environment(\.inkuDrawingMotion) private var showDrawingMotion
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.displayScale) private var scale
    @State private var scene: PhoneDrawingStory.Scene?
    @State private var context: SavedAuthoringContext?
    @State private var frame: PhoneDrawingAssembly.Frame?
    @State private var assembled = false
    @State private var whole = CanvasPicture()
    @State private var ended = false

    private var moving: Bool { showDrawingMotion && !reduceMotion }

    var body: some View {
        let story = story
        let current = scene ?? story.scenes[0]
        let aspect = work.renderCanvasAspectRatio ?? 1
        GeometryReader { geometry in
            let side = min(geometry.size.width, geometry.size.height * 0.8)
            let paper = CGSize(width: max(1, side * min(1, aspect)), height: max(1, side / max(1, aspect)))
            VStack(spacing: 12) {
                PhoneStorySteps(story: story, scene: current, display: model.display)
                PhoneStorySceneView(model: model, story: story, scene: current, moving: moving) {
                    ZStack {
                        if let image = (assembled ? whole.image : nil) ?? frame?.image ?? whole.image {
                            Image(decorative: image, scale: 1).resizable().interpolation(.high).scaledToFit()
                                .accessibilityLabel(model.display.localized("作品"))
                        }
                    }.frame(width: paper.width, height: paper.height)
                }.frame(height: side)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .contentShape(Rectangle())
            .onTapGesture(perform: finish)
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(.isButton)
            .accessibilityHint(model.display.label("押すと絵へ進みます", "Press to go to the picture"))
            .accessibilityAction { finish() }
            .task(id: work.id) {
                await play(paper: paper, pixels: UInt32(max(1, min(CGFloat(PhoneDrawingAssembly.previewPixels), side * scale))))
            }
        }
        .background { Color.black.ignoresSafeArea() }
        .foregroundStyle(.white)
        .environment(\.colorScheme, .dark)
    }

    private var story: PhoneDrawingStory {
        PhoneDrawingStory(work: work, context: context, fromPhoto: model.imageWorkProvenance[work.id] != nil)
    }

    private func finish() {
        guard !ended else { return }
        ended = true
        onFinish()
    }

    private func play(paper: CGSize, pixels: UInt32) async {
        let clock = ContinuousClock()
        let work = work
        let first = story.scenes[0]
        scene = first
        var until = clock.now.advanced(by: PhoneDrawingStory.duration(first))
        async let drawn: Void = whole.load(svg: work.svg, width: UInt32(ceil(paper.width * scale)), height: UInt32(ceil(paper.height * scale)),
                                           renderer: model.displayRenderer)
        context = await model.phoneAssemblyContext(work.id)
        guard !Task.isCancelled else { return }
        var loading: Task<[PhoneDrawingAssembly.Frame], Error>?
        if moving, let context {
            loading = Task.detached(priority: .userInitiated) {
                try PhoneDrawingAssembly.frames(work: work, context: context, pixels: pixels)
            }
        }
        defer { loading?.cancel() }
        // The records may name an earlier scene than the one already on; the story goes on from that one.
        for next in story.scenes.drop(while: { $0 != first }) where next != .picture {
            if next != first {
                scene = next
                until = clock.now.advanced(by: PhoneDrawingStory.duration(next))
            }
            do { try await clock.sleep(until: until) } catch { return }
        }
        var frames: [PhoneDrawingAssembly.Frame] = []
        if let loading {
            // `prepare` counts its limit from a save; a replay has its own.
            let start = clock.now.advanced(by: PhoneDrawingStory.frameGrace - PhoneDrawingAssembly.preparationLimit)
            frames = await PhoneDrawingAssembly.prepare(savedAt: start, now: { clock.now },
                                                        sleep: { try await clock.sleep(until: $0) }) { try await loading.value }
        }
        // The first frame is a picture already; without frames the instructions stay until there is one.
        if frames.isEmpty { await drawn }
        guard !Task.isCancelled else { return }
        frame = frames.first
        scene = .picture
        let start = clock.now, interval = PhoneDrawingAssembly.frameInterval(count: frames.count)
        for (index, image) in frames.enumerated() {
            frame = image
            do { try await clock.sleep(until: start.advanced(by: interval * (index + 1))) } catch { return }
        }
        await drawn
        assembled = true
        do { try await clock.sleep(for: PhoneDrawingStory.duration(.picture)) } catch { return }
        finish()
    }
}
