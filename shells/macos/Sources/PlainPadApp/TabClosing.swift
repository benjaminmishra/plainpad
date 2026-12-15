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
func requestClose(_ index: Int, in workspace: Workspace) {
    workspace.select(index)
    guard let tab = workspace.selectedTab else { return }
    guard tab.dirty else {
        workspace.close(index)
        return
    }
    switch promptToSave(tab, in: workspace) {
    case .saved, .discarded:
        workspace.close(index)
    case .cancelled:
        return
    }
}

/// True when it is safe to quit: every unsaved tab was saved or discarded.
@MainActor
func confirmQuit(workspace: Workspace) -> Bool {
    for index in workspace.state.tabs.indices where workspace.state.tabs[index].dirty {
        workspace.select(index)
        if promptToSave(workspace.state.tabs[index], in: workspace) == .cancelled {
            return false
        }
    }
    return true
}

@MainActor
@discardableResult
func promptToSave(_ tab: TabInfo, in workspace: Workspace) -> CloseChoice {
    let alert = NSAlert()
    alert.messageText = "Save changes to “\(tab.title)”?"
    alert.informativeText = "Your changes will be lost if you don’t save them."
    alert.addButton(withTitle: "Save…")
    alert.addButton(withTitle: "Don’t Save")
    alert.addButton(withTitle: "Cancel")

    switch alert.runModal() {
    case .alertFirstButtonReturn:
        if tab.url != nil {
            workspace.saveSelected()
        } else {
            guard let url = savePanelURL(suggestedName: "\(tab.title).txt") else { return .cancelled }
            workspace.saveSelected(as: url)
        }
        return workspace.state.error == nil ? .saved : .cancelled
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
