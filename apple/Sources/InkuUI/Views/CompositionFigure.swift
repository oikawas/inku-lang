import SwiftUI

/// The approved Web figures rendered in the current theme's foreground.
struct CompositionFigure: View {
    let id: String
    @Environment(\.colorScheme) private var colorScheme
    @State private var image: CGImage?
    private static let renderer = ArtworkRenderer()
    private static let figures: [String: String] = {
        guard let url = Bundle.module.url(forResource: "composition-figures", withExtension: "json"),
              let data = try? Data(contentsOf: url) else { return [:] }
        return (try? JSONDecoder().decode([String: String].self, from: data)) ?? [:]
    }()

    var body: some View {
        Group {
            if let image = CompositionFigureCache.image(id: id, dark: colorScheme == .dark) ?? image { Image(decorative: image, scale: 2).resizable().aspectRatio(contentMode: .fit) }
            else { Color.clear }
        }
        .task(id: "\(id)-\(colorScheme)") {
            guard let body = Self.figures[id] else { image = nil; return }
            if let kept = CompositionFigureCache.image(id: id, dark: colorScheme == .dark) { image = kept; return }
            let foreground = colorScheme == .dark ? "#ffffff" : "#000000"
            let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 48 48\">\(body.replacingOccurrences(of: "currentColor", with: foreground))</svg>"
            image = try? await Self.renderer.image(svg: svg, targetWidth: 96, targetHeight: 96)
            if let image { CompositionFigureCache.store(image, id: id, dark: colorScheme == .dark) }
        }
    }
}

/// Drawn figures kept per figure and per light or dark foreground, so reopening or scrolling the composition
/// choices shows them at once. A figure drawn for one scheme is never served for the other.
enum CompositionFigureCache {
    nonisolated(unsafe) private static let images: NSCache<NSString, CGImage> = {
        let cache = NSCache<NSString, CGImage>()
        cache.countLimit = 256
        return cache
    }()

    static func key(id: String, dark: Bool) -> NSString { "\(id)\u{1}\(dark ? "dark" : "light")" as NSString }
    static func image(id: String, dark: Bool) -> CGImage? { images.object(forKey: key(id: id, dark: dark)) }
    static func store(_ image: CGImage, id: String, dark: Bool) { images.setObject(image, forKey: key(id: id, dark: dark)) }
    static func removeAll() { images.removeAllObjects() }
}
