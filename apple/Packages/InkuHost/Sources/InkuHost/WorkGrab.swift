import CoreGraphics
import Foundation

/// What moves with one hold: the instruction lines and the drawn instructions, their box, and how far they may go.
/// Lengths are fractions of the paper's width and height.
public struct GrabPiece: Sendable, Equatable {
    public let lines: [Int], instructions: [Int]
    public let box: CGRect
    public let dx: ClosedRange<Double>, dy: ClosedRange<Double>

    public init(lines: [Int], instructions: [Int], box: CGRect, dx: ClosedRange<Double>, dy: ClosedRange<Double>) {
        self.lines = lines; self.instructions = instructions; self.box = box; self.dx = dx; self.dy = dy
    }
}

/// One thing of a picture that can be held. `together` contains `alone`, and equals it when nothing comes along.
public struct GrabUnit: Sendable, Equatable, Identifiable {
    public let id: Int
    public let title: String?, text: String
    public let alone: GrabPiece, together: GrabPiece

    public init(id: Int, title: String?, text: String, alone: GrabPiece, together: GrabPiece) {
        self.id = id; self.title = title; self.text = text; self.alone = alone; self.together = together
    }
}

/// The picture in the order it is painted: under the held thing, the thing itself, and over it.
public struct GrabLayers: Sendable {
    public let below: String?, held: String, above: String?

    public init(below: String?, held: String, above: String?) { self.below = below; self.held = held; self.above = above }
}

public enum GrabDestination: Sendable { case by(dx: Double, dy: Double), place(String, about: [Int]) }

/// A work and the moves laid over it until it is saved. The original work is not touched.
public struct GrabDraft: Sendable {
    public let workID: String
    public let moveCount: Int
}

extension PipelineHost {
    public func grabDraft(workID: String) async throws -> GrabDraft { throw HostError("grab_unavailable") }

    /// The things that can be moved. `picked` is the one under `point`, looked for within `reach` of the short side.
    public func grabUnits(_ draft: GrabDraft, at point: CGPoint?, reach: Double?) throws -> (units: [GrabUnit], picked: Int?) {
        throw HostError("grab_unavailable")
    }

    public func grabLayers(_ draft: GrabDraft, instructions: [Int]) throws -> GrabLayers { throw HostError("grab_unavailable") }

    /// The draft with `lines` moved, and how far they really went.
    public func shifted(_ draft: GrabDraft, lines: [Int], to: GrabDestination) throws -> (draft: GrabDraft, dx: Double, dy: Double) {
        throw HostError("grab_unavailable")
    }

    public func previewGrab(_ draft: GrabDraft) async throws -> PreparedCandidate { throw HostError("grab_unavailable") }
}
