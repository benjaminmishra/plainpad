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
                    appDelegate.onOpenFile = { url in
                        workspace.open(url)
                    }
                    appDelegate.shouldTerminate = {
                        confirmQuit(workspace: workspace)
                    }
                    appDelegate.onResignActive = {
                        workspace.flushAutosave()
                    }
                }
        }
        .commands {
            PlainPadCommands(workspace: workspace)
        }
    }
}
