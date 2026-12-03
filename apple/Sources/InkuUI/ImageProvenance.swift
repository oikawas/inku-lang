import Foundation
import ImageIO
import InkuCore
import InkuHost

/// Only the named camera fields are read; GPS is never requested or copied.
public enum ImageProvenance {
    public static func text(url: URL, includeFileName: Bool, includeExif: Bool, language: String) -> String {
        text(fileName: url.lastPathComponent, source: includeExif ? CGImageSourceCreateWithURL(url as CFURL, nil) : nil,
             includeFileName: includeFileName, includeExif: includeExif, language: language)
    }

    /// The same text from bytes already read: a chosen file (`fileName`), or a photo, which has no file name.
    public static func text(data: Data, fileName: String?, includeFileName: Bool, includeExif: Bool, language: String) -> String {
        text(fileName: fileName, source: includeExif ? CGImageSourceCreateWithData(data as CFData, nil) : nil,
             includeFileName: includeFileName, includeExif: includeExif, language: language)
    }

    private static func text(fileName: String?, source: CGImageSource?, includeFileName: Bool, includeExif: Bool, language: String) -> String {
        let en = language == "en"
        var first: [String] = []
        var second: [String] = []
        if includeFileName, let name = fileName?.trimmingCharacters(in: .whitespacesAndNewlines), !name.isEmpty {
            first.append("\(en ? "File name" : "ファイル名"): \(name)")
        }
        guard includeExif, let source,
              let props = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any] else { return first.joined(separator: " · ") }
        let tiff = props[kCGImagePropertyTIFFDictionary] as? [CFString: Any] ?? [:]
        let exif = props[kCGImagePropertyExifDictionary] as? [CFString: Any] ?? [:]
        var facts: [String: Any] = [:]
        func textFact(_ key: String, _ value: Any?) {
            guard let value = value as? String else { return }
            let trimmed = value.trimmingCharacters(in: .whitespacesAndNewlines)
            if !trimmed.isEmpty { facts[key] = trimmed }
        }
        textFact("taken_at", exif[kCGImagePropertyExifDateTimeOriginal] ?? tiff[kCGImagePropertyTIFFDateTime])
        textFact("make", tiff[kCGImagePropertyTIFFMake]); textFact("model", tiff[kCGImagePropertyTIFFModel])
        textFact("lens", exif[kCGImagePropertyExifLensModel])
        for (key, value) in [("f_number", exif[kCGImagePropertyExifFNumber]), ("exposure_time", exif[kCGImagePropertyExifExposureTime]),
                             ("iso", (exif[kCGImagePropertyExifISOSpeedRatings] as? [NSNumber])?.first),
                             ("focal_length", exif[kCGImagePropertyExifFocalLength])] {
            if let value = value as? NSNumber { facts[key] = value }
        }
        if let answer = try? lines(facts) {
            first.append(contentsOf: answer.0); second.append(contentsOf: answer.1)
        }
        return [first, second].filter { !$0.isEmpty }.map { $0.joined(separator: " · ") }.joined(separator: "\n")
    }
    static func lines(_ facts: [String: Any]) throws -> ([String], [String]) {
        let request = try JSONSerialization.data(withJSONObject: ["action": "image_provenance_lines", "facts": facts])
        let answer = try ExactJSON(data: InkuCore.savedWork(request))
        guard answer["outcome"].string == "ok" else { throw HostError("image_provenance_invalid") }
        return (answer["first"].array?.compactMap(\.string) ?? [], answer["second"].array?.compactMap(\.string) ?? [])
    }

}
