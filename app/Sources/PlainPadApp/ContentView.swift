import AppKit
import PlainPadKit
import SwiftUI

struct ContentView: View {
    @ObservedObject var workspace: Workspace

    var body: some View {
        VStack(spacing: 0) {
            TabBarView(workspace: workspace)
            Divider()
            if let tab = workspace.selectedTab {
                EditorView(tab: tab) {
                    workspace.autosaveSelectedTab()
                }
            }
        }
        .background(WindowTitle(title: workspace.selectedTab?.displayName ?? "PlainPad"))
        .modifier(AppliesTheme(theme: workspace.theme))
        .frame(minWidth: 560, minHeight: 380)
        .alert("Something Went Wrong", isPresented: errorPresented) {
            Button("OK", role: .cancel) {}
        } message: {
            Text(workspace.errorMessage ?? "")
        }
    }

    private var errorPresented: Binding<Bool> {
        Binding(
            get: { workspace.errorMessage != nil },
            set: { if !$0 { workspace.errorMessage = nil } }
        )
    }
}

/// Applies the theme to the window content and to the app, so menus match.
private struct AppliesTheme: ViewModifier {
    let theme: ThemeMode

    func body(content: Content) -> some View {
        content
            .preferredColorScheme(theme.colorScheme)
            .onAppear(perform: apply)
            .onChange(of: theme) { _ in apply() }
    }

    private func apply() {
        guard let app = NSApp else { return }
        app.appearance = theme.appearance
    }
}

/// One buffer's editor. Observes its tab so external changes (open, save as)
/// show up, and reports edits to the workspace, which owns persistence.
private struct EditorView: View {
    @ObservedObject var tab: NoteTab
    let autosave: () -> Void

    var body: some View {
        TextEditor(text: $tab.text)
            .font(.system(size: 15, design: .monospaced))
            .onChange(of: tab.text) { _ in
                autosave()
            }
    }
}
