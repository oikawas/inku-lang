import SwiftUI

enum RenderNoticeLocation { case canvas, diagnostics }

@MainActor enum RenderNoticeLayout {
    static func codes(raw: String, phone: Bool, location: RenderNoticeLocation) -> [String] {
        guard (phone && location == .canvas) || (!phone && location == .diagnostics) else { return [] }
        return PipelineDiagnosticText.renderNotices(PipelineDiagnosticText.entries(raw))
    }
}

@MainActor struct RenderNotices: View {
    let codes: [String]
    let display: DisplaySettings
    var body: some View {
        ForEach(Array(codes.enumerated()), id: \.offset) { _, code in
            Text(display.webCopy("diagnosticNotice." + code, code)).foregroundStyle(.red)
                .fixedSize(horizontal: false, vertical: true)
        }
    }
}

@MainActor struct PipelineDiagnosticsView: View {
    let raw: String
    let display: DisplaySettings
    var pluginWords: [PluginWord] = []
    var phone = false
    var body: some View {
        let entries = PipelineDiagnosticText.entries(raw)
        if !entries.isEmpty {
            VStack(alignment: .leading, spacing: 8) {
                RenderNotices(codes: RenderNoticeLayout.codes(raw: raw, phone: phone, location: .diagnostics), display: display)
                DisclosureGroup(display.webCopy("pipelineDiagnostics", "診断")) {
                    ForEach(Array(PipelineDiagnosticText.notices(entries, display: display, pluginWords: pluginWords).enumerated()), id: \.offset) { _, notice in
                        VStack(alignment: .leading, spacing: 4) {
                            Text("• " + notice.text)
                            DisclosureGroup(display.webCopy("pipelineDiagnosticDetails", "詳細")) {
                                let pretty = notice.values.map(\.prettyText).joined(separator: "\n")
                                Text(pretty).inkuFont(12, design: .monospaced).textSelection(.enabled)
                            }.padding(.leading, 12)
                        }
                    }
                }.padding(12).overlay(RoundedRectangle(cornerRadius: 8).stroke(InkuColor.border))
            }
        }
    }
}
