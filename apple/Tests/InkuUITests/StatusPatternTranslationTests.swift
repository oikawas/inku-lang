import XCTest
@testable import InkuUI

final class StatusPatternTranslationTests: XCTestCase {
    func testStatusPatterns() throws {
        let samples = [
            "画像をコピーしました（Y軸 42px）",
            "モデルの応答待ち（期限 sample）",
            "応答を受信中（42 bytes）",
            "比較候補のモデル応答待ち（期限 sample）",
            "比較候補を受信中（42 bytes）",
            "42個のモデルを取得しました。",
            "42 / 42（元の42行目）・再試行42",
            "42 / 42（元の42行目）",
            "バッチ完了: 42件成功・42件失敗",
            "42作品を表示しました。次の生成まで42秒",
            "42作品を表示しました。",
            "42 / 42 世代: モデルが観察しています",
            "42 / 42 世代: sampleを生成中",
            "42 世代の推敲を完了しました。作品の選択は利用者が行います。",
            "候補 42/42: sample",
            "候補 42/42",
            "42件の候補を用意しました。保存する候補を選択してください。",
            "保存中: sample",
            "保存を停止しました。保存済み 42件は履歴と系譜に残ります。",
            "選択した42件を保存しました。",
            "保存済み 42件",
            "42作品を描画・エンコードしています…",
            "42ファイルを書き出しました。",
            "42 件をごみ箱へ移しました",
            "42 件を戻しました",
            "42 件を完全に削除しました",
            "自動バックアップ: sample",
            "バックアップの状態を読み込めませんでした: sample",
            "作品は生成されましたが、未読語の記録に失敗しました: sample",
            "バッチの記録を読み込めませんでした: sample",
            "この作品には比較用の保存設定がありません: sample",
            "生成結果のログを保存できませんでした: sample",
            "表示設定を読み込めませんでした: sample",
            "表示設定を保存できませんでした: sample",
            "形式判定の設定を読み込めませんでした: sample",
            "形式判定の設定を保存できませんでした: sample",
            "保存先を記録できませんでした: sample"
        ]
        let expected: [String] = [
            "Image copied (height 42 px)",
            "Waiting for the model (deadline sample)",
            "Receiving response (42 bytes)",
            "Waiting for the comparison model (deadline sample)",
            "Receiving comparison candidate (42 bytes)",
            "Loaded 42 models.",
            "42 / 42 (source line 42) · retry 42",
            "42 / 42 (source line 42)",
            "Batch complete: 42 succeeded · 42 failed",
            "Displayed 42 works. Next generation in 42 seconds.",
            "Displayed 42 works.",
            "Generation 42 / 42: the model is observing",
            "Generation 42 / 42: generating sample",
            "Completed 42 generations of refinement. You choose the works to use.",
            "Candidate 42/42: sample",
            "Candidate 42/42",
            "Prepared 42 candidates. Choose which candidates to save.",
            "Saving: sample",
            "Saving stopped. 42 saved works remain in history and lineage.",
            "Saved 42 selected works.",
            "42 saved",
            "Rendering and encoding 42 works…",
            "Exported 42 files.",
            "Moved 42 works to Trash",
            "Restored 42 works",
            "Permanently deleted 42 works",
            "Automatic backup: sample",
            "Could not load the backup status: sample",
            "The work was painted, but unread words could not be recorded: sample",
            "Could not load the batch records: sample",
            "This work has no saved settings for comparison: sample",
            "Could not save result logs: sample",
            "Could not load display settings: sample",
            "Could not save display settings: sample",
            "Could not load form detection settings: sample",
            "Could not save form detection settings: sample",
            "Could not save the destination: sample"
        ]
        XCTAssertEqual(samples.map { InkuLocalization.message($0, language: "en") }, expected)
    }

    func testStatusPatternsCountOneInTheSingular() {
        let expected = [
            "1個のモデルを取得しました。": "Loaded 1 model.",
            "1作品を表示しました。次の生成まで1秒": "Displayed 1 work. Next generation in 1 second.",
            "1作品を表示しました。次の生成まで42秒": "Displayed 1 work. Next generation in 42 seconds.",
            "42作品を表示しました。次の生成まで1秒": "Displayed 42 works. Next generation in 1 second.",
            "1作品を表示しました。": "Displayed 1 work.",
            "1 世代の推敲を完了しました。作品の選択は利用者が行います。":
                "Completed 1 generation of refinement. You choose the works to use.",
            "1件の候補を用意しました。保存する候補を選択してください。":
                "Prepared 1 candidate. Choose which candidates to save.",
            "保存を停止しました。保存済み 1件は履歴と系譜に残ります。":
                "Saving stopped. 1 saved work remains in history and lineage.",
            "選択した1件を保存しました。": "Saved 1 selected work.",
            "1作品を描画・エンコードしています…": "Rendering and encoding 1 work…",
            "1ファイルを書き出しました。": "Exported 1 file.",
            "1 件をごみ箱へ移しました": "Moved 1 work to Trash",
            "1 件を戻しました": "Restored 1 work",
            "1 件を完全に削除しました": "Permanently deleted 1 work",
        ]
        for (status, english) in expected {
            XCTAssertEqual(InkuLocalization.message(status, language: "en"), english)
            XCTAssertEqual(InkuLocalization.message(status, language: "ja"), status)
        }
    }
}
