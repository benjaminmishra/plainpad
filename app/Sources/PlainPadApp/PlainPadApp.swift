import PlainPadKit
import SwiftUI

@main
struct PlainPadApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate
    @StateObject private var workspace = Workspace()

    var body: some Scene {
        WindowGroup("PlainPad") {
            ContentView(workspace: workspace)
                .onAppear {
                    workspace.applyThemeToApplication()
                    appDelegate.onOpenFile = { url in
                        workspace.open(url)
                    }
                }
        }
        .commands {
            PlainPadCommands(workspace: workspace)
        }
    }
}
