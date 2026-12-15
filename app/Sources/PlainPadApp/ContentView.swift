import AppKit
import PlainPadKit
import SwiftUI

struct ContentView: View {
    @ObservedObject var workspace: Workspace

    var body: some View {
        VStack(spacing: 0) {
            TabBarView(workspace: workspace)
            Divider()
            TextEditor(text: textBinding)
                .font(.system(size: 15, design: .monospaced))
                .background(WindowTitle(title: workspace.selectedTab?.label ?? "PlainPad"))
        }
        .modifier(AppliesTheme(theme: workspace.theme))
        .frame(minWidth: 560, minHeight: 380)
        .alert("Something Went Wrong", isPresented: errorPresented) {
            Button("OK", role: .cancel) {}
        } message: {
            Text(workspace.state.error ?? "")
        }
    }

    private var textBinding: Binding<String> {
        Binding(
            get: { workspace.state.text },
            set: { workspace.edit($0) }
        )
    }

    private var errorPresented: Binding<Bool> {
        Binding(
            get: { workspace.state.error != nil },
            set: { if !$0 { workspace.clearError() } }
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
