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
                EditorView(tab: tab)
            } else {
                Text("No tabs open")
                    .foregroundColor(.secondary)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .background(WindowTitle(title: workspace.selectedTab?.displayName ?? "PlainPad"))
        .preferredColorScheme(workspace.theme.colorScheme)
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

private struct EditorView: View {
    @ObservedObject var tab: NoteTab

    var body: some View {
        TextEditor(text: $tab.text)
            .font(.system(size: 15, design: .monospaced))
            .onChange(of: tab.text) { _ in
                tab.autosave()
            }
            .alert("Could Not Save", isPresented: tabErrorPresented) {
                Button("OK", role: .cancel) {}
            } message: {
                Text(tab.errorMessage ?? "")
            }
    }

    private var tabErrorPresented: Binding<Bool> {
        Binding(
            get: { tab.errorMessage != nil },
            set: { if !$0 { tab.errorMessage = nil } }
        )
    }
}
