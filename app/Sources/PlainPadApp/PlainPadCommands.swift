import AppKit
import PlainPadKit
import SwiftUI
import UniformTypeIdentifiers

struct PlainPadCommands: Commands {
    @ObservedObject var workspace: Workspace

    var body: some Commands {
        CommandGroup(replacing: .newItem) {
            Button("New Tab") {
                workspace.newTab()
            }
            .keyboardShortcut("t")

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
            .keyboardShortcut("s", modifiers: [.command, .shift])
        }

        CommandMenu("Tab") {
            Button("Close Tab") {
                if let tab = workspace.selectedTab { workspace.close(tab) }
            }
            .keyboardShortcut("w")

            Button("Next Tab") {
                workspace.selectNextTab()
            }
            .keyboardShortcut("]")

            Button("Previous Tab") {
                workspace.selectPreviousTab()
            }
            .keyboardShortcut("[")

            Divider()

            ForEach(1...9, id: \.self) { number in
                Button("Tab \(number)") {
                    workspace.selectTab(at: number - 1)
                }
                .keyboardShortcut(KeyEquivalent(Character("\(number)")))
            }
        }

        CommandGroup(after: .toolbar) {
            Menu("Theme") {
                ForEach(ThemeMode.allCases) { mode in
                    Toggle(mode.title, isOn: Binding(
                        get: { workspace.theme == mode },
                        set: { _ in workspace.theme = mode }
                    ))
                }
            }
        }
    }

    private func openWithPanel() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = false
        panel.allowsMultipleSelection = false
        panel.allowedContentTypes = [.text]
        guard panel.runModal() == .OK, let url = panel.url else { return }
        workspace.open(url)
    }

    private func save() {
        guard let tab = workspace.selectedTab else { return }
        if tab.url != nil {
            workspace.save(tab)
        } else {
            saveWithPanel()
        }
    }

    private func saveWithPanel() {
        guard let tab = workspace.selectedTab else { return }
        let panel = NSSavePanel()
        panel.nameFieldStringValue = tab.url?.lastPathComponent ?? "\(tab.displayName).txt"
        panel.allowedContentTypes = [.plainText]
        guard panel.runModal() == .OK, let url = panel.url else { return }
        workspace.save(tab, to: url)
    }
}
