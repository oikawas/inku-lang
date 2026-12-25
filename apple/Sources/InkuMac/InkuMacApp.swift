import SwiftUI
import InkuUI

@main
struct InkuMacApp: App {
    @NSApplicationDelegateAdaptor(MacAppDelegate.self) private var delegate
    @State private var model: AppModel

    init() {
        let arguments = ProcessInfo.processInfo.arguments
        let databaseURL: URL?
        if let index = arguments.firstIndex(of: "--database"), arguments.indices.contains(index + 1) {
            databaseURL = URL(fileURLWithPath: arguments[index + 1])
        } else if let path = Bundle.main.object(forInfoDictionaryKey: "InkuDatabasePath") as? String,
                  path.hasPrefix("/"), !path.contains("\0") {
            databaseURL = URL(fileURLWithPath: path)
        } else {
            databaseURL = nil
        }
        let model = AppModel(databaseURL: databaseURL)
        _model = State(initialValue: model)
        delegate.model = model
        MacHoverRevival.install()
    }

    var body: some Scene {
        Window("Inku", id: "main") {
            ContentView(model: model)
                .frame(minWidth: 1000, minHeight: 680)
                .inkuMainWindowEnding(model: model)
        }
        .defaultSize(width: 1320, height: 880)
        .commands {
            InkuCommands(display: model.display)
            InkuQuitCommands(display: model.display, delegate: delegate)
        }

        Window(Text(model.display.localized("inkuについて")), id: "about") {
            AboutInkuScreen(model: model)
                .frame(minWidth: 620, minHeight: 560)
        }
        .defaultSize(width: 760, height: 720)
        .windowResizability(.contentMinSize)
    }
}
