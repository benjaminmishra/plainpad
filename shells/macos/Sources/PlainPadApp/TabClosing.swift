import AppKit
import PlainPadKit
import UniformTypeIdentifiers

enum CloseChoice {
    case saved
    case discarded
    case cancelled
}

/// Saves the selected tab, prompting for a destination when it is untitled.
@MainActor
@discardableResult
func saveSelectedOrPrompt(in workspace: Workspace) -> Bool {
    guard let tab = workspace.selectedTab else { return false }
    if tab.url != nil {
        return workspace.saveSelected()
    }
    return saveSelectedAsPrompt(in: workspace)
}

/// Prompts for a destination and saves the selected tab there.
@MainActor
@discardableResult
func saveSelectedAsPrompt(in workspace: Workspace) -> Bool {
    guard let tab = workspace.selectedTab,
          let url = savePanelURL(suggestedName: tab.url == nil ? "Untitled.txt" : tab.title)
    else { return false }
    return workspace.saveSelected(as: url)
}

/// Closes a tab, flushing pending autosaves first and asking only when
/// unsaved changes would actually be lost.
@MainActor
func requestClose(_ index: Int, in workspace: Workspace) {
    workspace.flushAutosave()
    guard workspace.state.tabs.indices.contains(index) else { return }
    let tab = workspace.state.tabs[index]
    guard tab.dirty else {
        workspace.close(index)
        return
    }
    workspace.select(index)
    guard let selected = workspace.selectedTab else { return }
    switch promptToSave(selected, in: workspace) {
    case .saved, .discarded:
        workspace.close(index)
    case .cancelled:
        return
    }
}

/// True when it is safe to quit: every pending autosave is flushed and every
/// remaining unsaved tab was saved or discarded.
@MainActor
func confirmQuit(workspace: Workspace) -> Bool {
    workspace.flushAutosave()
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
        return saveSelectedOrPrompt(in: workspace) ? .saved : .cancelled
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
