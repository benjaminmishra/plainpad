import AppKit
import PlainPadKit
import UniformTypeIdentifiers

enum CloseChoice {
    case saved
    case discarded
    case cancelled
}

/// Closes a tab, asking first when the buffer would be lost.
@MainActor
func requestClose(_ tab: NoteTab, in workspace: Workspace) {
    guard tab.hasUnsavedChanges else {
        workspace.close(tab)
        return
    }
    switch promptToSave(tab, in: workspace) {
    case .saved, .discarded:
        workspace.close(tab)
    case .cancelled:
        return
    }
}

/// True when it is safe to quit: every unsaved tab was saved or discarded.
@MainActor
func confirmQuit(workspace: Workspace) -> Bool {
    for tab in workspace.tabs where tab.hasUnsavedChanges {
        if promptToSave(tab, in: workspace) == .cancelled {
            return false
        }
    }
    return true
}

@MainActor
@discardableResult
func promptToSave(_ tab: NoteTab, in workspace: Workspace) -> CloseChoice {
    let alert = NSAlert()
    alert.messageText = "Save changes to “\(tab.displayName)”?"
    alert.informativeText = "Your changes will be lost if you don’t save them."
    alert.addButton(withTitle: "Save…")
    alert.addButton(withTitle: "Don’t Save")
    alert.addButton(withTitle: "Cancel")

    switch alert.runModal() {
    case .alertFirstButtonReturn:
        let url: URL?
        if let existing = tab.url {
            url = existing
        } else {
            url = savePanelURL(suggestedName: "\(tab.displayName).txt")
        }
        guard let url else { return .cancelled }
        workspace.save(tab, to: url)
        return workspace.errorMessage == nil ? .saved : .cancelled
    case .alertSecondButtonReturn:
        return .discarded
    default:
        return .cancelled
    }
}

@MainActor
func savePanelURL(suggestedName: String) -> URL? {
    let panel = NSSavePanel()
    panel.nameFieldStringValue = suggestedName
    panel.allowedContentTypes = [.plainText]
    return panel.runModal() == .OK ? panel.url : nil
}
