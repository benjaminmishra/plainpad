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
                requestClose(workspace.state.selected, in: workspace)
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

            ForEach(1...max(1, workspace.state.maxTabs), id: \.self) { number in
                if let shortcut = Self.shortcut(for: number) {
                    Button("Tab \(number)") {
                        workspace.selectTab(number: number)
                    }
                    .keyboardShortcut(shortcut)
                } else {
                    Button("Tab \(number)") {
                        workspace.selectTab(number: number)
                    }
                }
            }
        }

        CommandGroup(after: .toolbar) {
            Menu("Theme") {
                ForEach(ThemeMode.allCases) { mode in
                    Button {
                        workspace.theme = mode
                    } label: {
                        if workspace.theme == mode {
                            Label(mode.title, systemImage: "checkmark")
                        } else {
                            Text(mode.title)
                        }
                    }
                }
            }
        }
    }

    /// Digit shortcuts: tabs 1-9 use their number, tab 10 uses 0.
    private static func shortcut(for number: Int) -> KeyEquivalent? {
        switch number {
        case 1...9: return KeyEquivalent(Character("\(number)"))
        case 10: return KeyEquivalent("0")
        default: return nil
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
            workspace.saveSelected()
        } else {
            saveWithPanel()
        }
    }

    private func saveWithPanel() {
        guard let tab = workspace.selectedTab,
              let url = savePanelURL(suggestedName: tab.url == nil ? "Untitled.txt" : tab.title)
        else { return }
        workspace.saveSelected(as: url)
    }
}
