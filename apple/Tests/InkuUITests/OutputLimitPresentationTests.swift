import XCTest
import InkuHost
@testable import InkuUI

/// 2026-11-27: the generation information names a stage whose answer was cut at
/// the output limit, and the sends the core made again with reduced thinking.
final class OutputLimitPresentationTests: XCTestCase {
    private func metric(_ action: String, cut: Bool? = nil, thinking: String? = nil) throws -> ProviderAttemptMetric {
        var metric = ProviderAttemptMetric(
            identity: ProviderActionIdentity(actionID: action, attempt: 1, requestDigest: "r"),
            action: action, stage: try XCTUnwrap(ProviderObservationStage(action: action)),
            requestedModelReference: "anthropic:claude-opus-5-5", timeoutMS: 1000, sent: true)
        metric.outputLimitCut = cut
        metric.thinking = thinking
        return metric
    }

    func testOnlyStagesWithACutAnswerAreNamed() throws {
        let plain = [try metric("write_description_ddl"), try metric("choose_colors")]
        XCTAssertNil(SavedGenerationInformation.outputLimitText(metrics: plain, japanese: true))

        let cut = [try metric("choose_colors", cut: true), try metric("write_description_ddl", cut: true),
                   try metric("write_description_ddl", thinking: "reduced"), try metric("write_description_ddl", thinking: "reduced")]
        XCTAssertEqual(SavedGenerationInformation.outputLimitText(metrics: cut, japanese: true),
                       "言葉で描く：1 回切れた、思考を浅くして 2 回送り直した。配色：1 回切れた")
        XCTAssertEqual(SavedGenerationInformation.outputLimitText(metrics: cut, japanese: false),
                       "In words: cut 1 time, sent again with less thinking 2 times; Colors: cut 1 time")
    }

    func testAnOlderRecordWithoutTheFieldsStillReads() throws {
        let saved = try JSONEncoder().encode(try metric("write_description_ddl"))
        XCTAssertFalse(String(decoding: saved, as: UTF8.self).contains("outputLimitCut"))
        let read = try JSONDecoder().decode(ProviderAttemptMetric.self, from: saved)
        XCTAssertNil(read.outputLimitCut)
        XCTAssertNil(read.thinking)
    }
}
