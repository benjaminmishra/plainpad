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
                if let tab = workspace.selectedTab { requestClose(tab, in: workspace) }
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

            ForEach(1..<Workspace.maxTabs, id: \.self) { number in
                Button("Tab \(number)") {
                    workspace.selectTab(number: number)
                }
                .keyboardShortcut(KeyEquivalent(Character("\(number)")))
            }

            Button("Tab \(Workspace.maxTabs)") {
                workspace.selectTab(number: Workspace.maxTabs)
            }
            .keyboardShortcut("0")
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
        guard let tab = workspace.selectedTab,
              let url = savePanelURL(suggestedName: tab.url == nil ? "Untitled.txt" : tab.displayName)
        else { return }
        workspace.save(tab, to: url)
    }
}
