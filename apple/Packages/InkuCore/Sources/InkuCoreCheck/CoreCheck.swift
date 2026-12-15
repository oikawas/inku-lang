import CryptoKit
import Foundation
import InkuCore

private struct CheckFailure: Error {
    let reason: String
}

@main
enum CoreCheck {
    static func require(_ condition: Bool, _ reason: String) throws {
        if !condition { throw CheckFailure(reason: reason) }
    }

    static func object(_ bytes: Data) throws -> [String: Any] {
        guard let value = try JSONSerialization.jsonObject(with: bytes) as? [String: Any] else {
            throw CheckFailure(reason: "expected an object")
        }
        if let error = value["error"] {
            throw CheckFailure(reason: "core refused: \(error): \(value["message"] ?? "")")
        }
        return value
    }

    static func bytes(_ value: [String: Any]) throws -> Data {
        try JSONSerialization.data(withJSONObject: value, options: [.sortedKeys])
    }

    private struct OnpuGolden: Decodable {
        let name: String
        let frames: UInt32
        let sha256: String
    }

    // inku-onpu-compose/src/digest.rs: domain, NUL, big-endian length, canonical JSON.
    private static func materialDigest(_ material: [String: Any]) throws -> String {
        let json = try JSONSerialization.data(withJSONObject: material, options: [.sortedKeys, .withoutEscapingSlashes])
        var hash = SHA256()
        hash.update(data: Data("inku.onpu.material.v1\0".utf8))
        withUnsafeBytes(of: UInt64(json.count).bigEndian) { hash.update(bufferPointer: $0) }
        hash.update(data: json)
        return hash.finalize().map { String(format: "%02x", $0) }.joined()
    }

    private static func expectedOnpu(_ name: String, frozen: Data, materialURL: URL) throws -> Data {
        let score = try object(frozen)
        var material = try object(Data(contentsOf: materialURL))
        let oldDigest = try materialDigest(material)
        guard score["engine_version"] as? Int == 9,
              let provenance = score["provenance"] as? [String: Any],
              provenance["render_engine_version"] as? String == "108",
              material["render_engine_version"] as? String == "108",
              provenance["material_digest"] as? String == oldDigest else {
            throw CheckFailure(reason: "\(name) unexpected frozen Onpu or material")
        }
        material["render_engine_version"] = "110"
        let newDigest = try materialDigest(material)
        // Preserve field order and every musical byte of the v9 oracle.
        var expected = String(decoding: frozen, as: UTF8.self)
        for (key, old, new) in [("engine_version", "9", "10"), ("render_engine_version", "\"108\"", "\"110\""),
                                ("material_digest", "\"\(oldDigest)\"", "\"\(newDigest)\"")] {
            guard let range = expected.range(of: "\"\(key)\":\(old)") else {
                throw CheckFailure(reason: "\(name) missing frozen \(key)")
            }
            expected.replaceSubrange(range, with: "\"\(key)\":\(new)")
        }
        return Data(expected.utf8)
    }

    static func checkOnpu(crates: URL) throws {
        try require(InkuCore.onpuEngineVersion == "10", "unexpected Onpu engine version")
        let works = crates.appendingPathComponent("inku-onpu-compose/tests/fixtures/works")
        let materials = crates.appendingPathComponent("inku-onpu-compose/tests/fixtures/materials")
        let onpu = crates.appendingPathComponent("inku-onpu/tests/fixtures/onpu")
        let goldens = try JSONDecoder().decode([OnpuGolden].self, from: Data(contentsOf: onpu.appendingPathComponent("pcm_sha256.json")))
        let inputs = try FileManager.default.contentsOfDirectory(at: works, includingPropertiesForKeys: nil)
            .filter { $0.pathExtension == "json" }.sorted { $0.lastPathComponent < $1.lastPathComponent }
        try require(inputs.count == 12, "Onpu needs 12 saved-work fixtures")
        var differences: [String] = []
        for input in inputs {
            let name = String(input.lastPathComponent.prefix(3))
            guard let golden = goldens.first(where: { $0.name == name }), golden.frames == 96_000 else {
                throw CheckFailure(reason: "missing two-second golden for \(name)")
            }
            var frozen = try Data(contentsOf: onpu.appendingPathComponent(name + ".json"))
            // Fixtures add a terminating newline. The Server response is the JSON bytes alone.
            if frozen.last == 10 { frozen.removeLast() }
            let expected = try expectedOnpu(name, frozen: frozen, materialURL: materials.appendingPathComponent(name + ".json"))
            let composed = InkuCore.onpuFromWork(try Data(contentsOf: input))
            if composed != expected {
                let got = try object(composed)["provenance"] as? [String: Any]
                let want = try object(expected)["provenance"] as? [String: Any]
                differences.append("\(name) Onpu bytes; material \(got?["material_digest"] ?? "-") vs \(want?["material_digest"] ?? "-")")
            }

            // T-DET-3, as also used by the Web WASM harness: no playback fade.
            let synth = try InkuCore.onpuSynth(expected)
            let pcm = synth.render(frames: golden.frames)
            let sha = SHA256.hash(data: pcm).map { String(format: "%02x", $0) }.joined()
            if pcm.count != Int(golden.frames) * 8 || sha != golden.sha256 {
                differences.append("\(name) two-second PCM SHA-256 \(sha) vs \(golden.sha256)")
            }
            let streamed = try InkuCore.onpuSynth(expected)
            var chunks = Data()
            var remaining = golden.frames
            while remaining > 0 {
                let frames = min(8192, remaining)
                chunks.append(streamed.render(frames: frames))
                remaining -= frames
            }
            if chunks != pcm || streamed.cyclePosition != Double(golden.frames) {
                differences.append("\(name) 8192-frame PCM or cycle position")
            }
        }
        try require(differences.isEmpty, differences.joined(separator: "\n"))
        print("Onpu: 12 work JSON byte matches; 12 first-two-second PCM SHA-256 matches; 12 8192-frame byte matches.")
    }

    static func main() throws {
        let versions = try object(Data(InkuCore.versionReport.utf8))
        try require(versions["binding_version"] as? String == "1.1.0", "binding identity mismatch")
        try require(versions["protocol_version"] as? String == "1.0.0", "protocol identity mismatch")
        let registry = try object(InkuCore.canvasRegistry)
        guard let digest = registry["digest"] as? String else {
            throw CheckFailure(reason: "missing canonical registry digest")
        }

        // This is a bounded fixture policy, not a default chosen for a user execution.
        let budget: [String: Any] = ["maximum": [
            "logical_objects": 400, "primitive_marks": 400, "object_templates": 64,
            "maximum_per_template_primitive_marks": 240, "maximum_resolved_count": 2000,
            "template_nodes": 512, "anchor_instances": 400, "transform_instances": 400,
            "placement_instances": 400, "fill_instances": 400,
        ]]
        let seed = "18446744073709551615"
        let palette = try object(InkuCore.resolvePalette(try bytes([
            "color_map": [:], "catalog_id": "default", "render_seed": seed, "background": "white",
        ])))
        let compiler: [String: Any] = [
            "host": [
                "canvas_format_id": "square", "canvas_format_registry_id": "inku.canvas-format-registry.v1",
                "canvas_format_registry_digest": digest, "resolved_catalog_id": "default",
                "catalog_mode": "default", "background": "white", "palette": palette,
            ],
            "composition_seed": seed,
            "macro_expansion_limits": [
                "max_invocations": "16", "max_depth": "16", "max_evaluation_steps": "1000",
                "max_nodes_per_invocation": "100", "max_total_nodes": "500",
            ],
            "stage15_variation": NSNull(), "error_policy": "omit_and_continue",
            "hard_resource_policy": ["identity": "apple.core-check.v1", "budget": budget],
            "operational_resource_budget": budget,
        ]
        let compileInput = try bytes([
            "document": [
                "source": "Place one red circle at horizontal 0.5, vertical 0.5.", "language": "en",
                "macro_locks": [], "saijiki": "inku.saijiki.v5",
            ],
            "definitions": [], "compiler": compiler,
        ])
        let delivery = try object(InkuCore.compile(compileInput))
        let repeated = try object(InkuCore.compile(compileInput))
        guard let score = delivery["score"] as? [String: Any],
              let instructions = score["instructions"] as? [Any],
              let scoreDigest = delivery["score_digest"] as? String,
              let returnedCompiler = delivery["compiler_options"] as? [String: Any]
        else { throw CheckFailure(reason: "no compiled Score: \(delivery)") }
        try require(!instructions.isEmpty, "compiled Score has no marks")
        try require(returnedCompiler["composition_seed"] as? String == seed, "seed was rounded")
        try require(repeated["score_digest"] as? String == scoreDigest, "compile changed a fixed seed")

        let options: [String: Any] = [
            "resolved_color_map": [:], "catalog_id": "default",
            "canvas": ["width": 256, "height": 256], "canvas_aspect_id": "square",
            "svg_profile": "display", "render_seed": seed, "composition_seed": seed,
            "wild": false, "error_policy": "omit_and_continue",
        ]
        let clip: [String: Any] = [
            "tolerance_pixels": 0.1, "max_nodes": "50000", "max_path_elements": "200000",
            "max_flattened_points": "200000", "max_work": "10000000", "max_output_vertices": "200000",
        ]
        var combinedInput = try object(compileInput)
        combinedInput["options"] = options; combinedInput["clip"] = clip
        let output = InkuCore.compileAndRenderSvgLimited(try bytes(combinedInput), maxSvgBytes: 32 * 1_024 * 1_024)
        let combined = try object(output.json)
        guard let combinedDelivery = combined["delivery"] as? [String: Any],
              let rendered = combined["rendered"] as? [String: Any] else {
            throw CheckFailure(reason: "missing combined output")
        }
        try require(try bytes(combinedDelivery) == bytes(delivery), "combined compile changed delivery")
        guard rendered["error"] == nil, let svg = output.svg else {
            throw CheckFailure(reason: "missing SVG")
        }
        let artwork = try InkuCore.rasterize(svg: svg, targetWidth: 64, targetHeight: 64)
        try require(artwork.width == 64 && artwork.height == 64, "wrong artwork geometry")
        try require(artwork.makeCGImage() != nil, "owned raster did not form a CGImage")

        let redSVG = #"<svg xmlns="http://www.w3.org/2000/svg" width="2" height="1"><rect width="2" height="1" fill="red"/></svg>"#
        let owned = try InkuCore.rasterize(svg: redSVG, targetWidth: 2)
        _ = try InkuCore.rasterize(svg: svg, targetWidth: 8)
        try require(owned.pixels == Data([255, 0, 0, 255, 255, 0, 0, 255]), "pixels lost ownership or byte order")
        try require(owned.stride == 8 && owned.pixelFormat == "rgba8-premultiplied", "wrong raster layout")
        let cgPixels: Data = try {
            let temporary = try InkuCore.rasterize(svg: redSVG, targetWidth: 2)
            guard let image = temporary.makeCGImage(), let pixels = image.dataProvider?.data else {
                throw CheckFailure(reason: "CGImage has no pixels")
            }
            return pixels as Data
        }()
        try require(cgPixels == Data([255, 0, 0, 255, 255, 0, 0, 255]), "CGImage pixels differ from baseline RGBA")
        if let directory = ProcessInfo.processInfo.environment["INKU_I732_WRITE_BASELINE"] {
            try cgPixels.write(to: URL(fileURLWithPath: directory).appendingPathComponent("q2-rgba.bin"))
        }
        if let directory = ProcessInfo.processInfo.environment["INKU_I732_BASELINE"] {
            try require(cgPixels == Data(contentsOf: URL(fileURLWithPath: directory).appendingPathComponent("q2-rgba.bin")),
                        "CGImage pixels changed from baseline")
        }
        print("I732 Q2 CGImage RGBA=\(cgPixels as NSData)")
        do {
            _ = try InkuCore.rasterize(svg: redSVG, targetWidth: 0)
            throw CheckFailure(reason: "zero raster width was accepted")
        } catch CoreFailure.rasterRefused(let code, _) {
            try require(code == "invalid_target_dimension", "wrong raster refusal")
        }
        let invalid = try JSONSerialization.jsonObject(with: InkuCore.compile(Data("{".utf8))) as? [String: Any]
        try require(invalid?["error"] as? String == "invalid_compile_input", "malformed compile escaped the boundary")
        print("InkuCoreCheck OK binding=1.1.0 protocol=1.0.0 raster=\(InkuCore.rasterAPIVersion)")
        print("DDL -> Score(\(instructions.count) instructions, \(scoreDigest)) -> SVG(\(svg.utf8.count) bytes) -> RGBA(\(artwork.width)x\(artwork.height), \(artwork.pixels.count) owned bytes)")
        print("UInt64.max seed preserved; owned pixels and typed error checked; native CGImage created.")
        let crates: URL
        if let path = CommandLine.arguments.dropFirst().first {
            crates = URL(fileURLWithPath: path, isDirectory: true)
        } else {
            let root = (0..<6).reduce(URL(fileURLWithPath: #filePath)) { url, _ in url.deletingLastPathComponent() }
            crates = root.appendingPathComponent("core/crates")
        }
        let reference = crates.deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("apple/Sources/InkuUI/Resources/ui-reference.json")
        let layers = try object(Data(contentsOf: reference))["versions"] as? [String: String]
        try require(layers?["ddlSpec"] == "40" && layers?["ddlEngine"] == "86" && layers?["renderEngine"] == "110",
                    "unexpected Apple DDL, DDL engine or render reference")
        try require(InkuCore.scoreVersion == "0.26.0", "unexpected Score version")
        try checkOnpu(crates: crates)
    }
}
