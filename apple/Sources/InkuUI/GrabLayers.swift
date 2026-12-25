import CoreGraphics
import Foundation
import InkuHost
import InkuPersistence
import SwiftUI

// What every way of moving a picture's things shares: the core's answers, the paper, the light, the pictures in three.

/// A work's things and the moves laid over it (`PipelineHost`'s `GrabDraft`).
protocol GrabDrafting: Sendable {
    var moveCount: Int { get }
    func units(at point: CGPoint?, reach: Double?) async throws -> (units: [GrabUnit], picked: Int?)
    func layers(instructions: [Int]) async throws -> GrabLayers
    func shifted(lines: [Int], to destination: GrabDestination) async throws -> (draft: any GrabDrafting, dx: Double, dy: Double)
}

/// Where the page's drafts come from and go to.
struct GrabSource {
    let open: @MainActor (_ workID: String) async throws -> any GrabDrafting
    let save: @MainActor (any GrabDrafting) async throws -> SavedWork
    let describe: @MainActor (any Error) -> String
}

struct HostGrabDraft: GrabDrafting {
    let host: PipelineHost
    let draft: GrabDraft
    var moveCount: Int { draft.moveCount }

    func units(at point: CGPoint?, reach: Double?) async throws -> (units: [GrabUnit], picked: Int?) {
        try await host.grabUnits(draft, at: point, reach: reach)
    }
    func layers(instructions: [Int]) async throws -> GrabLayers { try await host.grabLayers(draft, instructions: instructions) }
    func shifted(lines: [Int], to destination: GrabDestination) async throws -> (draft: any GrabDrafting, dx: Double, dy: Double) {
        let moved = try await host.shifted(draft, lines: lines, to: destination)
        return (HostGrabDraft(host: host, draft: moved.draft), moved.dx, moved.dy)
    }
}

/// The nine places a thing can go to, as the core names them, in the order they are listed.
enum GrabPlace: String, CaseIterable, Sendable {
    case goldenUL = "golden_ul", goldenUR = "golden_ur", goldenLL = "golden_ll", goldenLR = "golden_lr"
    case thirdTop = "third_top", thirdLeft = "third_left", thirdRight = "third_right", thirdBottom = "third_bottom", center

    /// Where it is on the paper; a line asks for one direction alone.
    var target: (x: Double?, y: Double?) {
        switch self {
        case .goldenUL: (0.382, 0.382)
        case .goldenUR: (0.618, 0.382)
        case .goldenLL: (0.382, 0.618)
        case .goldenLR: (0.618, 0.618)
        case .thirdTop: (nil, 1 / 3)
        case .thirdLeft: (1 / 3, nil)
        case .thirdRight: (2 / 3, nil)
        case .thirdBottom: (nil, 2 / 3)
        case .center: (0.5, 0.5)
        }
    }

    /// Whether a box's middle is here (the core's 0.02).
    func holds(_ box: CGRect) -> Bool {
        func near(_ to: Double?, _ value: Double) -> Bool { to.map { abs($0 - value) <= 0.02 } ?? true }
        return near(target.x, box.midX) && near(target.y, box.midY)
    }

    /// The place a box's middle is at: a point before a line, as the core reads it.
    static func of(_ box: CGRect) -> GrabPlace? {
        let here = allCases.filter { $0.holds(box) }
        return here.first { $0.target.x != nil && $0.target.y != nil } ?? here.first
    }

    @MainActor func name(language: String) -> String { CompositionNames.placeName(rawValue, language: language) }
}

/// Between the finger on the screen and the fractions of the paper the core moves things by.
enum GrabGeometry {
    /// How far from a thing a finger still takes it, in points.
    static let reach: CGFloat = 14

    static func point(_ location: CGPoint, on paper: CGRect) -> CGPoint? {
        guard paper.contains(location) else { return nil }
        return CGPoint(x: (location.x - paper.minX) / paper.width, y: (location.y - paper.minY) / paper.height)
    }

    static func reach(on paper: CGRect) -> Double { Double(reach / min(paper.width, paper.height)) }

    static func distance(from start: CGPoint, to end: CGPoint, on paper: CGRect) -> CGSize {
        CGSize(width: (end.x - start.x) / paper.width, height: (end.y - start.y) / paper.height)
    }

    static func bounded(_ move: CGSize, for piece: GrabPiece) -> CGSize {
        CGSize(width: min(piece.dx.upperBound, max(piece.dx.lowerBound, move.width)),
               height: min(piece.dy.upperBound, max(piece.dy.lowerBound, move.height)))
    }
}

/// The picture in three parts, the middle one held.
struct GrabPicture {
    let below: CGImage?, held: CGImage, above: CGImage?
    let glow: GrabGlow?
    /// The move `held` was drawn with.
    var drawnAt = CGSize.zero
    /// Where the held thing stays while the pictures of another hold are drawn; nil follows the finger.
    var rest: CGSize?

    /// How far from where it was drawn the held thing stands when it is moved by `move`.
    func way(to move: CGSize) -> CGSize {
        let move = rest ?? move
        return CGSize(width: move.width - drawnAt.width, height: move.height - drawnAt.height)
    }
}

/// The three parts, drawn as the canvas draws a work.
@MainActor enum GrabPainter {
    @MainActor private final class Frames {
        let count: Int, at: CGSize, fineOnly: Bool
        let zoom: @MainActor () -> CGFloat, show: @MainActor (GrabPicture) -> Void
        var images: [Int: CGImage] = [:]
        var glow: GrabGlow?
        init(count: Int, at: CGSize, fineOnly: Bool, zoom: @escaping @MainActor () -> CGFloat, show: @escaping @MainActor (GrabPicture) -> Void) {
            self.count = count; self.at = at; self.fineOnly = fineOnly; self.zoom = zoom; self.show = show
        }
    }

    /// The coarse three replace the picture together, then each its own finer one.
    static func draw(_ layers: GrabLayers, at: CGSize, fineOnly: Bool, renderer: DisplayRenderer, pixels: (width: UInt32, height: UInt32),
                     zoom: @escaping @MainActor () -> CGFloat, show: @escaping @MainActor (GrabPicture) -> Void) async throws {
        let parts = [layers.below, layers.held, layers.above].enumerated().compactMap { index, svg in svg.map { (index, $0) } }
        let frames = Frames(count: parts.count, at: at, fineOnly: fineOnly, zoom: zoom, show: show)
        try await withThrowingTaskGroup(of: Void.self) { group in
            for (index, svg) in parts {
                let stream = renderer.whole(svg: svg, width: pixels.width, height: pixels.height)
                group.addTask { try await collect(stream, at: index, into: frames) }
            }
            try await group.waitForAll()
        }
    }

    private static func collect(_ stream: AsyncThrowingStream<DisplayRenderer.Frame, any Error>, at index: Int, into frames: Frames) async throws {
        var last: CGImage?
        for try await frame in stream {
            if frames.fineOnly { last = frame.image } else { try await show(frame.image, at: index, of: frames) }
        }
        if let last { try await show(last, at: index, of: frames) }
    }

    private static func show(_ image: CGImage, at index: Int, of frames: Frames) async throws {
        if index == 1 {
            let zoom = frames.zoom()
            frames.glow = await Task.detached { GrabGlow(image, zoom: zoom) }.value
        }
        try Task.checkCancellation()
        frames.images[index] = image
        if frames.images.count == frames.count, let held = frames.images[1] {
            frames.show(GrabPicture(below: frames.images[0], held: held, above: frames.images[2], glow: frames.glow, drawnAt: frames.at))
        }
    }
}

/// The held thing's own shape, widened twice: a light rim outside a colored one shows on any ground. The shape itself is
/// cut out, so that thin paint keeps its color while it is held.
struct GrabGlow: @unchecked Sendable {
    let rim: CGImage, color: CGImage

    init?(_ image: CGImage, zoom: CGFloat = 1) {
        let zoom = max(1, zoom), side = 640 * min(zoom, 2)
        guard let small = Self.spread(image, side: side, radius: 0), let solid = Self.solid(small),
              let color = Self.spread(solid, side: side, radius: 0.006 / zoom, cut: solid),
              let rim = Self.spread(solid, side: side, radius: 0.011 / zoom, cut: solid) else { return nil }
        self.rim = rim; self.color = color
    }

    /// The shape with even its thinnest paint made opaque: each pass lays the picture over itself.
    private static func solid(_ image: CGImage) -> CGImage? {
        var image = image
        for _ in 0..<7 {
            guard let twice = spread(image, side: .infinity, radius: 0, twice: true) else { return nil }
            image = twice
        }
        return image
    }

    private static func spread(_ image: CGImage, side: CGFloat, radius: CGFloat, twice: Bool = false, cut: CGImage? = nil) -> CGImage? {
        let scale = min(1, side / CGFloat(max(image.width, image.height)))
        let size = CGSize(width: max(1, (CGFloat(image.width) * scale).rounded()), height: max(1, (CGFloat(image.height) * scale).rounded()))
        guard let context = CGContext(data: nil, width: Int(size.width), height: Int(size.height), bitsPerComponent: 8, bytesPerRow: 0,
                                      space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
        context.interpolationQuality = .high
        let frame = CGRect(origin: .zero, size: size), distance = max(size.width, size.height) * radius
        context.draw(image, in: frame)
        if twice { context.draw(image, in: frame) }
        if distance > 0 {
            for step in 0..<16 {
                let angle = CGFloat(step) * .pi / 8, reach = step.isMultiple(of: 2) ? distance : distance * 0.6
                context.draw(image, in: frame.offsetBy(dx: cos(angle) * reach, dy: sin(angle) * reach))
            }
        }
        if let cut {
            context.setBlendMode(.destinationOut)
            context.draw(cut, in: frame)
        }
        return context.makeImage()
    }
}

/// The picture in three parts over the saved one, or, until they are drawn, only the frame of what is held.
@MainActor
struct GrabPictureView: View {
    let picture: GrabPicture?
    /// The held thing's whole move, in fractions of the paper, and its box before it.
    let move: CGSize, box: CGRect?
    let glows: Bool
    /// Raised when a thing goes back by itself, so that only that movement is animated.
    let returns: Int
    let paper: CGRect
    var light = Color.accentColor
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        ZStack(alignment: .topLeading) {
            if let picture {
                ZStack {
                    if let below = picture.below { part(below) }
                    ZStack {
                        if glows, picture.rest == nil, let glow = picture.glow {
                            part(glow.rim, tinted: true).foregroundStyle(.white.opacity(0.85))
                            part(glow.color, tinted: true).foregroundStyle(light)
                        }
                        part(picture.held)
                    }
                    .offset(offset(picture.way(to: move)))
                    if let above = picture.above { part(above) }
                }
                .transition(.opacity)
            }
            if picture == nil || picture?.rest != nil, let box {
                let frame = CGRect(x: box.minX * paper.width, y: box.minY * paper.height,
                                   width: max(2, box.width * paper.width), height: max(2, box.height * paper.height))
                RoundedRectangle(cornerRadius: 4).stroke(light, lineWidth: 2)
                    .shadow(color: light, radius: 5)
                    .frame(width: frame.width, height: frame.height)
                    .offset(x: frame.minX, y: frame.minY).offset(offset(move))
            }
        }
        .frame(width: paper.width, height: paper.height, alignment: .topLeading)
        .clipped()
        .position(x: paper.midX, y: paper.midY)
        .animation(reduceMotion ? nil : .easeOut(duration: 0.2), value: returns)
        .animation(reduceMotion ? nil : .easeInOut(duration: 0.2), value: picture != nil)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }

    private func part(_ image: CGImage, tinted: Bool = false) -> some View {
        Image(decorative: image, scale: 1).renderingMode(tinted ? .template : .original).resizable().interpolation(.high).frame(width: paper.width, height: paper.height)
    }

    private func offset(_ move: CGSize) -> CGSize { CGSize(width: move.width * paper.width, height: move.height * paper.height) }
}
