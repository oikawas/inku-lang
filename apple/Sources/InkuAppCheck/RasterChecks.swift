import CoreGraphics
import Foundation
import InkuCore
import InkuUI

private enum RasterCheckFailure: Error { case failed(String) }

/// Failure: resizing reparses a work, an uncachable frame evicts thumbnails, or cancellation retains output.
func runRasterChecks(fixtureURL: URL) async throws {
    let svg = try String(contentsOf: fixtureURL, encoding: .utf8)
    let renderer = ArtworkRenderer(byteLimit: 1024 * 1024, sceneCostLimit: 1024 * 1024, sceneCountLimit: 2, imageCountLimit: 4)
    let first = try await renderer.image(svg: svg, targetWidth: 96, targetHeight: 96)
    _ = try await renderer.image(svg: svg, targetWidth: 384, targetHeight: 384)
    let large = try await renderer.image(svg: svg, targetWidth: 768, targetHeight: 768)
    let reused = try await renderer.image(svg: svg, targetWidth: 96, targetHeight: 96)
    guard first === reused, large.width > first.width else {
        throw RasterCheckFailure.failed("Image reuse changed")
    }
    let cancelled = Task {
        withUnsafeCurrentTask { $0?.cancel() }
        return try await renderer.image(svg: svg, targetWidth: 512, targetHeight: 512)
    }
    do { _ = try await cancelled.value; throw RasterCheckFailure.failed("Cancelled request produced an image") }
    catch is CancellationError {}
    await renderer.purge()
    let afterPurge = try await renderer.image(svg: svg, targetWidth: 96, targetHeight: 96)
    guard first !== afterPurge else { throw RasterCheckFailure.failed("Purge retained the cached image") }
    print("Native cache passed: image reuse, cancellation and purge.")
}
