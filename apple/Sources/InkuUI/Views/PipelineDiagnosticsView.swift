import SwiftUI

@MainActor struct PipelineDiagnosticsView: View {
    let raw: String
    let display: DisplaySettings
    var pluginWords: [PluginWord] = []
    var body: some View {
        let entries = PipelineDiagnosticText.entries(raw)
        if !entries.isEmpty {
            DisclosureGroup(display.webCopy("pipelineDiagnostics", "診断")) {
                ForEach(Array(entries.enumerated()), id: \.offset) { _, entry in
                    VStack(alignment: .leading, spacing: 4) {
                        Text("• " + PipelineDiagnosticText.format(entry.value, channel: entry.channel, display: display, pluginWords: pluginWords))
                            .accessibilityIdentifier(entry.channel == "plugin" ? "ui.diagnostics.plugin" : "ui.diagnostics.other")
                        DisclosureGroup(display.webCopy("pipelineDiagnosticDetails", "詳細")) {
                            let pretty = entry.value.prettyText
                            Text(pretty).inkuFont(12, design: .monospaced).textSelection(.enabled)
                        }.padding(.leading, 12)
                    }
                }
            }.accessibilityIdentifier(entries.contains { $0.channel == "plugin" } ? "ui.diagnostics.withPlugin" : "ui.diagnostics.otherDisclosure")
                .padding(12).overlay(RoundedRectangle(cornerRadius: 8).stroke(InkuColor.border))
        }
    }
}
