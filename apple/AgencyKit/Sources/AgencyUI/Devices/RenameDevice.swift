#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// What the devices list needs to offer the rename of a device: what it comes to for a row and a name, what is under way, and what was said.
struct RenameSupport {
    /// What renaming the row's device to this name comes to; with an empty name, only where this app can sign and what the orgs call the device now.
    let plan: (DeviceFacts.Row, String) -> DeviceRenamePlan?
    let renaming: Set<String>
    /// What is said on a device's row: what the last rename did, org by org, and where the orgs give it different names.
    let lines: (DeviceFacts.Row) -> [String]
    let failures: [String: String]
    let onRename: (DeviceFacts.Row, String) -> Void
}

/// The rename of one device on its row: the button (where this app is added in an org that lists the device), or that it is being saved, what was said of it, and why it failed.
struct RenameControl: View {
    let row: DeviceFacts.Row
    let support: RenameSupport
    @State private var isAsking = false

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            if support.renaming.contains(row.id) {
                Text(Ja.Devices.Rename.saving).font(.footnote).foregroundStyle(.secondary)
            } else if support.plan(row, "")?.canSign == true {
                Button { isAsking = true } label: { Text(Ja.Devices.Rename.button) }
                    .buttonStyle(SmallActionStyle())
                    .accessibilityLabel(Ja.Devices.Rename.buttonFor(row.label))
            }
            ForEach(support.lines(row), id: \.self) { line in
                Text(line).font(.footnote).foregroundStyle(.secondary).wrapping()
            }
            if let failure = support.failures[row.id] {
                Label(failure, systemImage: "exclamationmark.triangle.fill").font(.footnote).foregroundStyle(Theme.danger).wrapping()
            }
        }
        .sheet(isPresented: $isAsking) {
            RenameSheet(row: row, plan: { support.plan(row, $0) }) {
                isAsking = false
                support.onRename(row, $0)
            } onCancel: {
                isAsking = false
            }
        }
    }
}

/// The field with the device's name and Save: a name that cannot be sent is said before it is, and Save waits until there is a name that changes something.
struct RenameSheet: View {
    let row: DeviceFacts.Row
    let plan: (String) -> DeviceRenamePlan?
    let onSave: (String) -> Void
    let onCancel: () -> Void
    @State private var draft: String
    @FocusState private var isFocused: Bool

    /// - Parameter typed: what the field holds as it opens; the device's current name when none is given. The title is the device's current name whatever is typed.
    init(row: DeviceFacts.Row, typed: String? = nil, plan: @escaping (String) -> DeviceRenamePlan?, onSave: @escaping (String) -> Void, onCancel: @escaping () -> Void) {
        self.row = row
        self.plan = plan
        self.onSave = onSave
        self.onCancel = onCancel
        _draft = State(initialValue: typed ?? row.label)
    }

    private var current: DeviceRenamePlan? { plan(draft) }

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            Text(Ja.Devices.Rename.formFor(row.label)).font(.title3.weight(.semibold)).wrapping()
            TextField(Ja.Devices.Rename.field, text: $draft)
                .focused($isFocused)
                .roundField(focused: $isFocused)
                .autocorrectionDisabled()
                .accessibilityLabel(Ja.Devices.Rename.field)
                .onSubmit(save)
            if let problem = current?.problem {
                Text(problem == .empty ? Ja.Devices.Rename.empty : Ja.Devices.Rename.long).font(.footnote).foregroundStyle(Theme.danger).wrapping()
            }
            Button(action: save) {
                Text(Ja.Devices.Rename.save).font(.headline).frame(maxWidth: .infinity)
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.large)
            .disabled(current?.canSave != true)
            Button(action: onCancel) {
                Text(Ja.Devices.Rename.cancel).font(.headline).frame(maxWidth: .infinity)
            }
            .buttonStyle(.bordered)
            .controlSize(.large)
        }
        .padding(Theme.gutter)
        .onAppear { isFocused = true }
        .presentationDetents([.medium, .large])
        .roundSheet()
    }

    private func save() {
        guard let current, current.canSave else { return }
        onSave(current.label)
    }
}
#endif
