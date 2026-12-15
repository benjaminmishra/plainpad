import PlainPadKit
import SwiftUI

/// Horizontal strip of open buffers with a close button per tab and a
/// new-tab button that disables at the core's tab limit.
struct TabBarView: View {
    @ObservedObject var workspace: Workspace

    var body: some View {
        HStack(spacing: 0) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 4) {
                    ForEach(Array(workspace.state.tabs.enumerated()), id: \.element.id) { index, tab in
                        TabItemView(
                            tab: tab,
                            isSelected: index == workspace.state.selected,
                            select: { workspace.select(index) },
                            close: { requestClose(index, in: workspace) }
                        )
                    }
                }
                .padding(.horizontal, 8)
            }

            Button {
                workspace.newTab()
            } label: {
                Image(systemName: "plus")
                    .frame(width: 24, height: 24)
            }
            .buttonStyle(.borderless)
            .disabled(!workspace.state.canAddTab)
            .help("New Tab")
            .padding(.horizontal, 8)
        }
        .padding(.vertical, 6)
        .background(Color(nsColor: .windowBackgroundColor))
    }
}

private struct TabItemView: View {
    let tab: TabInfo
    let isSelected: Bool
    let select: () -> Void
    let close: () -> Void

    var body: some View {
        HStack(spacing: 6) {
            Text(tab.label)
                .font(.system(size: 12.5))
                .lineLimit(1)

            Button(action: close) {
                Image(systemName: "xmark")
                    .font(.system(size: 8, weight: .bold))
                    .frame(width: 14, height: 14)
            }
            .buttonStyle(.borderless)
            .opacity(isSelected ? 1 : 0.5)
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 5)
        .background(
            RoundedRectangle(cornerRadius: 6)
                .fill(isSelected ? Color(nsColor: .textBackgroundColor) : Color.clear)
        )
        .overlay(
            RoundedRectangle(cornerRadius: 6)
                .stroke(isSelected ? Color.secondary.opacity(0.35) : Color.clear)
        )
        .contentShape(Rectangle())
        .onTapGesture(perform: select)
    }
}
