import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers
import InkuCore
import InkuHost
import OSLog

enum AnimationEncoder {
    private static let logger = Logger(subsystem: "app.inku", category: "export")

    static func checkCoreResponse(_ result: ExactJSON, workID: String, limit: Int = ExportService.maximumAnimationPixels) throws {
        guard let error = result["error"].string else { return }
        let detail = result["message"].string
        // Escape line breaks so a core response remains one log entry on one line.
        let logDetail = (detail ?? "").replacingOccurrences(of: "\n", with: "\\n").replacingOccurrences(of: "\r", with: "\\r")
        logger.error("Line animation refused work=\(workID, privacy: .public) error=\(error, privacy: .public) message=\(logDetail, privacy: .public)")
        // Refused before drawing (`max_frames`), with the answer the check after drawing would give.
        if error == "too_many_frames" { throw pixelBudgetFailure(limit: limit) }
        throw ExportFailure(error, detail: detail)
    }

    static var fontURL: URL? { Bundle.module.url(forResource: "NotoSerifJP-Variable", withExtension: "ttf") }
    static func checkPixelBudget(width: Int, height: Int, count: Int, limit: Int) throws {
        guard width * height <= limit / count else { throw pixelBudgetFailure(limit: limit) }
    }

    private static func pixelBudgetFailure(limit: Int) -> ExportFailure {
        ExportFailure("この解像度とフレーム数はアニメーションの上限（\(ExportService.animationPixelLimitPhrase(limit))）を超えます。")
    }

    /// The most core frames whose encoded pixels stay within `limit` (Server `_layer_max_frames`, 12-11), or nil
    /// when the request's canvas cannot be read. The check after drawing takes the width of the core's last frame
    /// at `height`: the canvas of `options.canvas`, widened by the DDL panel when it is shown. `height × floor(w) ÷
    /// ceil(h)` rounded down is never wider than that, so the core refuses only an animation that check would refuse;
    /// the check stays for the rest. Encoded frames are the core's frames and the completed picture shown first
    /// (F + 1), and on reverse the way back without its two ends (2F); at least one frame is allowed, so an animation
    /// whose two frames do not fit still gets the check's refusal.
    static func layerMaxFrames(request: ExactJSON, height: Int, replay: String, limit: Int) -> Int? {
        let canvas = request["options"]["canvas"]
        guard let width = canvas["width"].number.flatMap(Double.init), let tall = canvas["height"].number.flatMap(Double.init),
              width.isFinite, tall.isFinite, width < Double(Int32.max), tall < Double(Int32.max), height > 0 else { return nil }
        let canvasWidth = Int(width.rounded(.down)), canvasHeight = Int(tall.rounded(.up))
        guard canvasWidth >= 1, canvasHeight >= 1 else { return nil }
        let encoded = limit / (max(1, height * canvasWidth / canvasHeight) * height)
        return max(1, replay == "reverse" ? encoded / 2 : encoded - 1)
    }

    static func order(frameCount: Int, replay: String) -> [Int] {
        guard frameCount > 0 else { return [] }
        let forward = [frameCount - 1] + Array(0..<frameCount)
        return replay == "reverse" && forward.count > 2 ? forward + forward.dropFirst().dropLast().reversed() : forward
    }

    static func encode(sources: [ExportSource], options: ExportOptions) throws -> (data: Data, matches: Bool?, outcome: String?) {
        let single = sources.count == 1
        var states: [String] = []; var matches: Bool?; var outcome: String?; var fonts: PreparedRasterFonts?
        if single {
            guard var request = sources[0].lineAnimationRequest,
                  let font = fontURL else {
                throw ExportFailure("行ごとのアニメーションの保存条件または字体がありません。")
            }
            request["show_ddl"] = .bool(options.showDDL)
            request["font_family"] = .string("Noto Serif JP")
            request["font_files"] = .array([.string(font.path)])
            if let maxFrames = layerMaxFrames(request: request, height: options.pixelHeight, replay: options.layerReplay,
                                              limit: ExportService.maximumAnimationPixels) {
                request["max_frames"] = .integer(maxFrames)
            }
            let result = try ExactJSON(data: InkuCore.lineAnimation(request.data))
            try checkCoreResponse(result, workID: sources[0].work.id)
            guard let frames = result["frames"].array, !frames.isEmpty,
                  let match = result["matches_saved_svg"].bool, let resultOutcome = result["outcome"].string else {
                throw ExportFailure("行ごとのアニメーションの応答が不正です。")
            }
            states = try frames.map { try $0.requiredString("svg") }
            matches = match; outcome = resultOutcome
            fonts = try InkuCore.prepareRasterFonts([font.path])
        }
        let layerOrder = order(frameCount: states.count, replay: options.layerReplay)
        let prepared: [PreparedSVG]
        if let fonts { prepared = try states.map { try fonts.prepareSVG($0) } }
        else { prepared = [] }
        let (width, height): (Int, Int)
        if let last = prepared.last {
            (width, height) = try ExportRaster.dimensions(scene: last, height: options.pixelHeight, maximumPixels: ExportService.maximumAnimationPixels)
        } else { (width, height) = try ExportRaster.dimensions(svg: sources[0].work.svg, height: options.pixelHeight) }
        let steps = options.pixelHeight <= 1080 ? 6 : options.pixelHeight <= 2160 ? 4 : 2
        let transitions = options.transition == "cut" ? 0 : steps
        let count = single ? layerOrder.count : sources.count + (sources.count - 1) * transitions
        try checkPixelBudget(width: width, height: height, count: count, limit: ExportService.maximumAnimationPixels)
        let holdMS = max(100, Int((1000 * (single ? options.layerIntervalSeconds : options.holdSeconds)).rounded(.toNearestOrEven)))
        let data = NSMutableData()
        let gif = options.format == .gif
        guard let destination = CGImageDestinationCreateWithData(data, (gif ? UTType.gif.identifier : UTType.png.identifier) as CFString, count, nil) else { throw ExportFailure("アニメーションエンコーダーを準備できませんでした。") }
        let once = single && options.layerReplay == "once"
        if gif {
            if !once { CGImageDestinationSetProperties(destination, [kCGImagePropertyGIFDictionary: [kCGImagePropertyGIFLoopCount: 0]] as CFDictionary) }
        } else {
            CGImageDestinationSetProperties(destination, [kCGImagePropertyPNGDictionary: [kCGImagePropertyAPNGLoopCount: once ? 1 : 0]] as CFDictionary)
        }
        func add(_ image: CGImage, durationMS: Int) throws {
            try Task.checkCancellation()
            let timing = gif ? [kCGImagePropertyGIFDelayTime: Double(durationMS) / 1000, kCGImagePropertyGIFUnclampedDelayTime: Double(durationMS) / 1000] : [kCGImagePropertyAPNGDelayTime: Double(durationMS) / 1000, kCGImagePropertyAPNGUnclampedDelayTime: Double(durationMS) / 1000]
            CGImageDestinationAddImage(destination, image, [(gif ? kCGImagePropertyGIFDictionary : kCGImagePropertyPNGDictionary): timing] as CFDictionary)
        }
        if single {
            guard fonts != nil else { throw ExportFailure("字体を準備できませんでした。") }
            for index in layerOrder {
                try autoreleasepool { try add(ExportRaster.image(scene: prepared[index], height: height, maximumPixels: ExportService.maximumAnimationPixels), durationMS: holdMS) }
            }
        } else {
            var current = try ExportRaster.fitted(svg: sources[0].work.svg, width: width, height: height)
            for index in sources.indices {
                try add(current, durationMS: holdMS)
                guard index + 1 < sources.count else { break }
                let following = try ExportRaster.fitted(svg: sources[index + 1].work.svg, width: width, height: height)
                for step in 1..<(transitions + 1) {
                    let progress = Double(step) / Double(steps + 1)
                    try autoreleasepool { try add(transition(current: current, following: following, pattern: options.transition, progress: progress), durationMS: max(40, min(120, holdMS / 4))) }
                }
                current = following
            }
        }
        try Task.checkCancellation()
        guard CGImageDestinationFinalize(destination) else { throw ExportFailure("アニメーションを書き出せませんでした。") }
        return (data as Data, matches, outcome)
    }

    private static func transition(current: CGImage, following: CGImage, pattern: String, progress: Double) throws -> CGImage {
        let context = try ExportRaster.bitmap(width: current.width, height: current.height)
        let rect = CGRect(x: 0, y: 0, width: current.width, height: current.height)
        context.setFillColor(CGColor(gray: 1, alpha: 1)); context.fill(rect)
        switch pattern {
        case "crossfade":
            context.draw(current, in: rect)
            context.setAlpha(progress); context.draw(following, in: rect)
        case "fade_white":
            context.setAlpha(progress < 0.5 ? 1 - progress * 2 : (progress - 0.5) * 2)
            context.draw(progress < 0.5 ? current : following, in: rect)
        default:
            let offset = (Double(current.width) * progress).rounded(.toNearestOrEven)
            context.draw(current, in: rect.offsetBy(dx: -offset, dy: 0))
            context.draw(following, in: rect.offsetBy(dx: Double(current.width) - offset, dy: 0))
        }
        guard let result = context.makeImage() else { throw ExportFailure("トランジション画像を作れませんでした。") }
        return result
    }
}
