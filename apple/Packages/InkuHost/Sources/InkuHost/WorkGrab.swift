import CoreGraphics
import Foundation
import InkuCore
import InkuPersistence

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
    public var workID: String { base.work.id }
    public var moveCount: Int { moves.count }
    /// The saved work as its refinements read it.
    let base: SavedScoreReplayPlan
    /// What the core reads beside the DDL and the Score: the configuration, the composition records and the lineage kind.
    let facts: [String: ExactJSON]
    let maximumSVGBytes: UInt64
    var ddl: String
    var score: ExactJSON
    /// `{titles, things, dx, dy}` in the order the things were held.
    var moves: [ExactJSON] = []

    func renderRequest() throws -> ExactJSON {
        var request = try ExactJSON(data: base.renderRequest)
        request["request"]["score"] = score
        return request
    }

    /// The core's answer; a refusal is thrown with the core's own reason.
    func ask(_ action: String, _ fields: [String: ExactJSON]) throws -> ExactJSON {
        var input = facts.merging(fields) { _, new in new }
        input["action"] = .string(action)
        input["ddl"] = .string(ddl)
        let output = try ExactJSON(data: InkuCore.chunkMoves(ExactJSON.object(input).data))
        guard output["outcome"].string == "ok" else { throw HostError(output["reason"].string ?? "grab_unavailable") }
        return output
    }
}

extension GrabPiece {
    init?(_ value: ExactJSON) throws {
        guard value.object != nil else { return nil }
        func numbers(_ key: String, count: Int) throws -> [Double] {
            let list = try JSONDecoder().decode([Double].self, from: value[key].data)
            guard list.count == count else { throw HostError("grab_unavailable") }
            return list
        }
        let area = try numbers("box", count: 4), dx = try numbers("dx", count: 2), dy = try numbers("dy", count: 2)
        guard dx[0] <= dx[1], dy[0] <= dy[1] else { throw HostError("grab_unavailable") }
        self.init(lines: try JSONDecoder().decode([Int].self, from: value["lines"].data),
                  instructions: try JSONDecoder().decode([Int].self, from: value["instructions"].data),
                  box: CGRect(x: area[0], y: area[1], width: area[2] - area[0], height: area[3] - area[1]),
                  dx: dx[0]...dx[1], dy: dy[0]...dy[1])
    }
}

extension PipelineHost {
    /// A work fitted onto another paper, or without its saved conditions, is refused here or by `grabUnits`.
    public func grabDraft(workID: String) async throws -> GrabDraft {
        let base = try await makeSavedScoreReplayPlan(workID: workID, derivationKind: "layout_change")
        let work = base.work
        guard !work.trashed else { throw HostError("saved_work_changed_or_unavailable") }
        guard work.renderSeed != nil, let ddl = work.ddl else { throw HostError("saved_refinement_options_unavailable") }
        let context = try await savedAuthoringContext(workID: workID)
        let record = try await compositionRecord(work: work)
        return GrabDraft(base: base, facts: [
            "config": try ExactJSON(data: context.configuration), "own_record": record.own ?? .null,
            "inherited_record": try await inheritedComposition(record),
            "derivation_kind": record.derivationKind.map(ExactJSON.string) ?? .null
        ], maximumSVGBytes: try await svgLimitBytes(), ddl: ddl, score: try ExactJSON(data: Data(work.score.utf8)))
    }

    /// The things that can be moved. `picked` is the one under `point`, looked for within `reach` of the short side.
    public func grabUnits(_ draft: GrabDraft, at point: CGPoint?, reach: Double?) throws -> (units: [GrabUnit], picked: Int?) {
        var fields: [String: ExactJSON] = ["render": try draft.renderRequest()]
        if let point { fields["point"] = .array([.number(String(Double(point.x))), .number(String(Double(point.y)))]) }
        if let reach { fields["reach"] = .number(String(reach)) }
        let output = try draft.ask("grab_map", fields)
        let units = try (output["units"].array ?? []).compactMap { unit -> GrabUnit? in
            guard let alone = try GrabPiece(unit["alone"]), let together = try GrabPiece(unit["together"]),
                  let id = unit["id"].number.flatMap(Int.init) else { return nil }
            return GrabUnit(id: id, title: unit["title"].string, text: try unit.requiredString("text"), alone: alone, together: together)
        }
        return (units, output["picked"].number.flatMap(Int.init))
    }

    public func grabLayers(_ draft: GrabDraft, instructions: [Int]) throws -> GrabLayers {
        let input: ExactJSON = .object(["render": try draft.renderRequest(), "held": .array(instructions.map { .number(String($0)) })])
        let output = InkuCore.renderSavedLayers(input.data, maxSvgBytes: draft.maximumSVGBytes)
        if let code = try ExactJSON(data: output.json)["error"].string {
            if code == "svg_output_too_large" { throw HostError("svg_too_large", svgLimitMiB: Int(draft.maximumSVGBytes / (1_024 * 1_024))) }
            throw HostError(code)
        }
        guard let held = output.held else { throw HostError("grab_unavailable") }
        return GrabLayers(below: output.below, held: held, above: output.above)
    }

    /// The draft with `lines` moved, and how far they really went.
    public func shifted(_ draft: GrabDraft, lines: [Int], to: GrabDestination) throws -> (draft: GrabDraft, dx: Double, dy: Double) {
        func numbers(_ lines: [Int]) -> ExactJSON { .array(lines.map { .number(String($0)) }) }
        let destination: ExactJSON = switch to {
        case .by(let dx, let dy): .object(["dx": .number(String(dx)), "dy": .number(String(dy))])
        case .place(let place, let about): .object(["at": .string(place), "about": numbers(about)])
        }
        let output = try draft.ask("shift", ["score": draft.score, "lines": numbers(lines), "to": destination])
        let move = try output.requiredObject("move")
        guard let dx = move["dx"].number.flatMap(Double.init), let dy = move["dy"].number.flatMap(Double.init) else {
            throw HostError("grab_unavailable")
        }
        var next = draft
        next.ddl = try output.requiredString("ddl")
        next.score = try output.requiredObject("score")
        next.moves.append(move)
        return (next, dx, dy)
    }

    /// One new candidate with every move, drawn from the parent's own colors, paper and seeds. No provider is called.
    public func previewGrab(_ draft: GrabDraft) async throws -> PreparedCandidate {
        guard draft.moveCount > 0 else { throw HostError("unchanged") }
        let parent = try ExactJSON(data: draft.base.context)
        // The moved DDL is the user's own, so that nothing reads the words again; the parent's composition is not the child's.
        var changes: ExactJSON = .object(["records": .object(["description_ddl": .null])])
        if parent["image_ddl"].object == nil, parent["authority"]["authority"].string != "ddl_authoritative" {
            changes["authority"] = .object(["protocol_version": .string("inku.variation-authority.v1"), "revision": .string("0"),
                "origin": .string(AuthoringOrigin.userAuthoredDDL.rawValue), "authority": .string("ddl_authoritative")])
        }
        let context = try SavedPerformance.coreContext(.object(["action": .string("derive"), "parent": .string(parent.text), "changes": changes]))
        var plan = SavedScoreReplayPlan(work: draft.base.work, parentNode: draft.base.parentNode, context: context.data,
            renderRequest: try draft.renderRequest().data, derivationKind: draft.base.derivationKind,
            derivationMetadata: ExactJSON.object(["moves": .array(draft.moves)]).data)
        plan.retouchedSource = draft.ddl
        return try await previewSavedScoreReplay(plan)
    }
}
