import AppKit
import PlainPadKit
import SwiftUI

struct ContentView: View {
    @ObservedObject var workspace: Workspace

    var body: some View {
        VStack(spacing: 0) {
            TabBarView(workspace: workspace)
            Divider()
            EditorView(workspace: workspace, revision: workspace.textRevision)
                .background(WindowTitle(title: workspace.selectedTab?.label ?? "PlainPad"))
        }
        .modifier(AppliesTheme(workspace: workspace))
        .frame(minWidth: 560, minHeight: 380)
        .alert("Something Went Wrong", isPresented: errorPresented) {
            Button("OK", role: .cancel) {}
        } message: {
            Text(workspace.state.error ?? "")
        }
    }

    private var errorPresented: Binding<Bool> {
        Binding(
            get: { workspace.state.error != nil },
            set: { if !$0 { workspace.clearError() } }
        )
    }
}

/// Owns the local SwiftUI `TextEditor` state so typing does not re-evaluate
/// parent chrome views, syncing from `workspace.text` only when `revision`
/// changes (tab switch, open, or close).
private struct EditorView: View {
    let workspace: Workspace
    let revision: UInt64
    @State private var text: String

    @MainActor
    init(workspace: Workspace, revision: UInt64) {
        self.workspace = workspace
        self.revision = revision
        self._text = State(initialValue: workspace.text)
    }

    var body: some View {
        TextEditor(text: $text)
            .font(.system(size: 15, design: .monospaced))
            .onChange(of: text) { newValue in
                workspace.edit(newValue)
            }
            .onChange(of: revision) { _ in
                if text != workspace.text {
                    text = workspace.text
                }
            }
    }
}

/// Applies the theme to the window content and to the app, so menus match.
private struct AppliesTheme: ViewModifier {
    let workspace: Workspace

    func body(content: Content) -> some View {
        content
            .preferredColorScheme(workspace.theme.colorScheme)
            .onAppear {
                workspace.applyThemeToApplication()
            }
            .onChange(of: workspace.theme) { _ in
                workspace.applyThemeToApplication()
            }
    }
}
