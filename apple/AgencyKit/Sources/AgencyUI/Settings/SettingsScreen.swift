#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// The settings: a list of rows under four headings, and the screen of the row that is open. In one column a row opens its screen over the list; from 720 points the list stands
/// on the left and the screen beside it, with the open row marked, as the inbox does. The screens themselves are the app's to give (they hold what only the app has: the
/// home nodes, the key, the notifications); this is how they are arranged.
public struct SettingsScreen<Detail: View>: View {
    private let groups: [SettingsGroup]
    private let values: SettingsValues
    private let detail: (SettingsRow) -> Detail
    private let onClose: (() -> Void)?
    /// The row that is open: one value for every width, from which the stack of one column and the row beside the list are both drawn.
    @Binding private var open: SettingsOpen
    @Environment(\.horizontalSizeClass) private var sizeClass

    /// - Parameters:
    ///   - groups: the rows under their headings (`SettingsGroups.standard`).
    ///   - values: what each row says at its right end.
    ///   - open: which row is open; the screen changes it when a row is chosen or the back button is pressed.
    ///   - onClose: closes the settings, when they are in a sheet.
    ///   - detail: the screen of a row, which scrolls by itself (a form, or a scroll view).
    public init(
        groups: [SettingsGroup] = SettingsGroups.standard, values: SettingsValues, open: Binding<SettingsOpen>, onClose: (() -> Void)? = nil,
        @ViewBuilder detail: @escaping (SettingsRow) -> Detail
    ) {
        self.groups = groups
        self.values = values
        self.onClose = onClose
        self.detail = detail
        _open = open
    }

    public var body: some View {
        GeometryReader { geometry in
            let layout = InboxLayout(width: geometry.size.width, isCompact: sizeClass == .compact)
            if layout.isSplit {
                VStack(spacing: 0) {
                    HStack {
                        Text(Ja.Settings.title).font(.headline)
                        Spacer(minLength: 0)
                        if let onClose { Button(Ja.Desk.close, action: onClose) }
                    }
                    .padding(.horizontal, Theme.gutter)
                    .frame(minHeight: 48)
                    Divider()
                    InboxSplit(layout: layout) {
                        ScrollView { list(selected: open.shown(in: layout)) { open.select($0) }.padding(Theme.gutter) }
                    } detail: {
                        if let row = open.shown(in: layout) { detail(row) }
                    }
                }
            } else {
                NavigationStack(path: Binding(get: { open.stack(in: layout) }, set: { open.follow(stack: $0, in: layout) })) {
                    ScrollView { list(selected: nil) { open.select($0) }.padding(Theme.gutter) }
                        .navigationTitle(Ja.Settings.title)
                        #if os(iOS)
                        .navigationBarTitleDisplayMode(.inline)
                        #endif
                        .toolbar {
                            if let onClose { ToolbarItem(placement: .cancellationAction) { Button(Ja.Desk.close, action: onClose) } }
                        }
                        .navigationDestination(for: SettingsRow.self) { row in
                            detail(row)
                                .navigationTitle(Ja.Settings.title(of: row))
                                #if os(iOS)
                                .navigationBarTitleDisplayMode(.inline)
                                #endif
                        }
                }
            }
        }
    }

    private func list(selected: SettingsRow?, open: @escaping (SettingsRow) -> Void) -> some View {
        SettingsList(groups: groups, values: values, selected: selected, open: open)
    }
}

/// The list: each heading with its rows in one card, the open row marked.
struct SettingsList: View {
    let groups: [SettingsGroup]
    let values: SettingsValues
    let selected: SettingsRow?
    let open: (SettingsRow) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            ForEach(groups) { group in
                VStack(alignment: .leading, spacing: 6) {
                    Text(group.heading).font(.footnote.weight(.bold)).foregroundStyle(.secondary).padding(.leading, 4).accessibilityAddTraits(.isHeader)
                    VStack(spacing: 0) {
                        ForEach(Array(group.rows.enumerated()), id: \.element) { index, row in
                            if index > 0 { Divider() }
                            SettingsRowView(row: row, value: values.text(of: row), isSelected: row == selected) { open(row) }
                        }
                    }
                    .background(Theme.card, in: RoundedRectangle(cornerRadius: Theme.panelCorner))
                    .overlay(RoundedRectangle(cornerRadius: Theme.panelCorner).stroke(Theme.hairline))
                }
            }
        }
    }
}

/// One row of the list: its title, what it says now, and that it opens.
struct SettingsRowView: View {
    let row: SettingsRow
    let value: String?
    var isSelected = false
    let onOpen: () -> Void

    var body: some View {
        Button(action: onOpen) {
            HStack(spacing: 10) {
                Text(Ja.Settings.title(of: row)).font(.body).multilineTextAlignment(.leading).wrapping()
                if let value { Text(value).font(.subheadline).foregroundStyle(.secondary).lineLimit(1) }
                Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(.tertiary).accessibilityHidden(true)
            }
            .padding(.horizontal, 16)
            .frame(minHeight: 52)
            .background(isSelected ? Color.accentColor.opacity(0.12) : Color.clear)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(isSelected ? .isSelected : [])
    }
}

/// The head of a screen of a row: its title and the sentence under it.
public struct SettingsHead: View {
    private let row: SettingsRow

    public init(_ row: SettingsRow) { self.row = row }

    public var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(Ja.Settings.title(of: row)).font(.title2.bold()).wrapping()
            Text(Ja.Settings.lead(of: row)).font(.subheadline).foregroundStyle(.secondary).wrapping()
        }
    }
}
#endif
