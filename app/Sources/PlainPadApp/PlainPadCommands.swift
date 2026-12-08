import AppKit
import PlainPadKit
import SwiftUI

struct PlainPadCommands: Commands {
    @ObservedObject var model: NoteDocument

    var body: some Commands {
        CommandGroup(replacing: .newItem) {
            Button("New") {
                model.newDocument()
            }
            .keyboardShortcut("n")

            Button("Open…") {
                openWithPanel()
            }
            .keyboardShortcut("o")
        }

        CommandGroup(replacing: .saveItem) {
            Button("Save") {
                save()
            }
            .keyboardShortcut("s")

            Button("Save As…") {
                saveWithPanel()
            }
            .keyboardShortcut("S")
        }

        CommandMenu("View") {
            Menu("Theme") {
                ForEach(ThemeMode.allCases) { mode in
                    Toggle(mode.title, isOn: Binding(
                        get: { model.theme == mode },
                        set: { _ in model.theme = mode }
                    ))
                    .keyboardShortcut(KeyEquivalent(Character(mode.shortcutKey)))
                }
            }
        }
    }

    private func openWithPanel() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = false
        panel.allowsMultipleSelection = false
        guard panel.runModal() == .OK, let url = panel.url else { return }
        model.open(url)
    }

    private func save() {
        if let url = model.currentURL {
            model.save(to: url)
        } else {
            saveWithPanel()
        }
    }

    private func saveWithPanel() {
        let panel = NSSavePanel()
        panel.nameFieldStringValue = model.currentURL?.lastPathComponent ?? "Untitled.txt"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        model.save(to: url)
    }
}
