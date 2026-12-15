import AppKit
import PlainPadKit
import UniformTypeIdentifiers

/// Closes a tab, asking first when an untitled buffer would be lost.
@MainActor
func requestClose(_ tab: NoteTab, in workspace: Workspace) {
    guard tab.hasUnsavedChanges else {
        workspace.close(tab)
        return
    }

    let alert = NSAlert()
    alert.messageText = "Save changes to “Untitled”?"
    alert.informativeText = "Your changes will be lost if you don’t save them."
    alert.addButton(withTitle: "Save…")
    alert.addButton(withTitle: "Don’t Save")
    alert.addButton(withTitle: "Cancel")

    switch alert.runModal() {
    case .alertFirstButtonReturn:
        guard let url = savePanelURL(suggestedName: "Untitled.txt") else { return }
        workspace.save(tab, to: url)
        if workspace.errorMessage == nil {
            workspace.close(tab)
        }
    case .alertSecondButtonReturn:
        workspace.close(tab)
    default:
        return
    }
}

@MainActor
func savePanelURL(suggestedName: String) -> URL? {
    let panel = NSSavePanel()
    panel.nameFieldStringValue = suggestedName
    panel.allowedContentTypes = [.plainText]
    return panel.runModal() == .OK ? panel.url : nil
}
