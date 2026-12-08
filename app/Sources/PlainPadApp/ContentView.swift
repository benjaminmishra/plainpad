import AppKit
import PlainPadKit
import SwiftUI

struct ContentView: View {
    @ObservedObject var model: NoteDocument

    var body: some View {
        TextEditor(text: $model.text)
            .font(.system(size: 15, design: .monospaced))
            .onChange(of: model.text) { _ in
                model.autosave()
            }
            .background(WindowTitle(title: model.displayName))
            .preferredColorScheme(model.theme.colorScheme)
            .frame(minWidth: 520, minHeight: 360)
            .alert("Something Went Wrong", isPresented: errorPresented) {
                Button("OK", role: .cancel) {}
            } message: {
                Text(model.errorMessage ?? "")
            }
    }

    private var errorPresented: Binding<Bool> {
        Binding(
            get: { model.errorMessage != nil },
            set: { if !$0 { model.errorMessage = nil } }
        )
    }
}
