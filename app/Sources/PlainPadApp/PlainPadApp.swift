import PlainPadKit
import SwiftUI

@main
struct PlainPadApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate
    @StateObject private var model = NoteDocument()

    var body: some Scene {
        WindowGroup("PlainPad") {
            ContentView(model: model)
                .onAppear {
                    model.applyThemeToApplication()
                    appDelegate.onOpenFile = { url in
                        model.open(url)
                    }
                }
        }
        .commands {
            PlainPadCommands(model: model)
        }
    }
}
