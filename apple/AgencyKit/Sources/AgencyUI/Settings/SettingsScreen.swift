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
                    if let onClose {
                        HStack {
                            Spacer(minLength: 0)
                            Button(Ja.Desk.close, action: onClose)
                        }
                        .padding(.horizontal, Theme.gutter)
                        .frame(minHeight: 48)
                    }
                    InboxSplit(layout: layout) {
                        ScrollView { list(selected: open.shown(in: layout)) { open.select($0) }.padding(Theme.gutter) }
                    } detail: {
                        if let row = open.shown(in: layout) { detail(row) }
                    }
                }
            } else {
                NavigationStack(path: Binding(get: { open.stack(in: layout) }, set: { open.follow(stack: $0, in: layout) })) {
                    ScrollView { list(selected: nil) { open.select($0) }.padding(Theme.gutter) }
                        // The list starts with its first group, and its bar is drawn only to hold the button that closes the settings. Its title is what the way back of a page says.
                        .navigationTitle(Ja.Settings.title)
                        #if os(iOS)
                        .navigationBarTitleDisplayMode(.inline)
                        .toolbar(onClose == nil ? .hidden : .automatic, for: .navigationBar)
                        #endif
                        .toolbar {
                            if let onClose { ToolbarItem(placement: .cancellationAction) { Button(Ja.Desk.close, action: onClose) } }
                        }
                        .navigationDestination(for: SettingsRow.self) { row in
                            detail(row)
                                .navigationTitle(Ja.Settings.title(of: row))
                                // The bar says the page's name, so the head of the page does not say it again.
                                .environment(\.isSettingsPageStacked, true)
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

/// The list: each heading with its rows under it, a hairline above each row and no frame or fill, the open row marked by a rule and a light fill.
struct SettingsList: View {
    let groups: [SettingsGroup]
    let values: SettingsValues
    let selected: SettingsRow?
    let open: (SettingsRow) -> Void
    @Environment(\.accessibilityReduceMotion) private var reducesMotion

    var body: some View {
        VStack(alignment: .leading, spacing: 2 * Theme.spacing) {
            ForEach(groups) { group in
                VStack(alignment: .leading, spacing: 6) {
                    if let heading = group.heading {
                        Text(heading).font(.footnote.weight(.bold)).foregroundStyle(.secondary).padding(.leading, Theme.rowInset).accessibilityAddTraits(.isHeader)
                    }
                    VStack(spacing: 0) {
                        ForEach(group.rows, id: \.self) { row in
                            SettingsRowView(row: row, face: values.face(of: row), value: values.text(of: row), isWaiting: values.isWaiting(for: row), isSelected: row == selected) { open(row) }
                        }
                    }
                }
            }
        }
        // A row that comes or goes late moves the ones below it with the list's spring, not at once.
        .animation(reducesMotion ? nil : .spring(duration: 0.35), value: groups.flatMap(\.rows))
    }
}

/// One row of the list: its title, what it says now, and that it opens.
struct SettingsRowView: View {
    let row: SettingsRow
    /// The name whose face stands before the title: a mark beside the words, which say whose it is.
    var face: String?
    let value: String?
    /// The value is still to come from the node: a bar stands where it will be, and the row's words stay.
    var isWaiting = false
    var isSelected = false
    let onOpen: () -> Void

    var body: some View {
        Button(action: onOpen) {
            HStack(spacing: 10) {
                if let face { Face(label: face, kind: .human, size: .small) }
                Text(Ja.Settings.title(of: row)).font(.body).multilineTextAlignment(.leading).wrapping()
                if let value {
                    Text(value).font(.subheadline).foregroundStyle(.secondary).lineLimit(1)
                } else if isWaiting {
                    Text("0000").font(.subheadline).redacted(reason: .placeholder).accessibilityLabel(Ja.Settings.loading)
                }
                Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(.tertiary).accessibilityHidden(true)
            }
            .frame(minHeight: 28)
            .card(selected: isSelected)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(isWaiting && row == .recoveryKey)
        .accessibilityAddTraits(isSelected ? .isSelected : [])
    }
}

private struct SettingsPageStackedKey: EnvironmentKey {
    static let defaultValue = false
}

extension EnvironmentValues {
    /// Whether the page is a screen pushed on a navigation stack (the list alone on a phone), whose bar already says its name.
    var isSettingsPageStacked: Bool {
        get { self[SettingsPageStackedKey.self] }
        set { self[SettingsPageStackedKey.self] = newValue }
    }
}

/// The head of a screen of a row: its title, unless the bar over it says it, and the sentence under it.
public struct SettingsHead: View {
    private let row: SettingsRow
    @Environment(\.isSettingsPageStacked) private var isStacked

    public init(_ row: SettingsRow) { self.row = row }

    public var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            if !isStacked { Text(Ja.Settings.title(of: row)).font(.title2.bold()).wrapping() }
            let lead = Ja.Settings.lead(of: row)
            if !lead.isEmpty { Text(lead).font(.subheadline).foregroundStyle(.secondary).wrapping() }
        }
    }
}
#endif
