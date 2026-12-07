import AgencyAPI
import Foundation

extension DevicesStore {
    public func dismissRenamedNotice() { renamedNotice = nil }

    /// Whether a device can be renamed from here: this build has a way to, the node lists `deviceRename`, and the node's list has been read.
    public var offersRename: Bool { renamer != nil && nodeTakesRename && list != nil }

    /// What renaming this device to `typed` comes to, from the node's list as last read: `nil` until it is read.
    public func renamePlan(for row: DeviceFacts.Row, typed: String = "") -> DeviceRenamePlan? {
        list.map { DeviceRenamePlan(for: row.publicKey, in: $0, ownKey: ownKey, typed: typed) }
    }

    /// What is said on the device's row: where this app cannot sign at all, which names the orgs give it when they differ, and what the last rename said of each org.
    public func renameLines(for row: DeviceFacts.Row) -> [String] {
        guard let plan = renamePlan(for: row) else { return [] }
        var lines = renameNotes[row.id] ?? []
        if !plan.canSign { lines.append(Ja.Devices.Rename.notAddedIn(plan.stillIn.joined(separator: "、"))) }
        if !plan.apart.isEmpty { lines.append(Ja.Devices.Rename.apart(plan.apart.map { ($0.label, $0.orgs.joined(separator: "、")) })) }
        return lines.reduce(into: []) { if !$0.contains($1) { $0.append($1) } }
    }

    /// Gives the device its new name in every org that lists it and where this app is added. The list is read again first, and what is signed is made from it: a device
    /// removed meanwhile is told as gone, and an org that took the name meanwhile is not asked.
    public func rename(_ row: DeviceFacts.Row, to typed: String) async {
        guard offersRename, let renamer, !renaming.contains(row.id) else { return }
        guard renamePlan(for: row, typed: typed)?.canSave == true else { return }
        renameFailures[row.id] = nil
        renaming.insert(row.id)
        defer { renaming.remove(row.id) }
        await refresh()
        if let failure = loadFailure {
            renameFailures[row.id] = Ja.Devices.Rename.failed(failure)
            return
        }
        guard let fresh = renamePlan(for: row, typed: typed), !fresh.isGone else {
            renameFailures[row.id] = Ja.Devices.Rename.gone
            return
        }
        do {
            let answers = try await renamer.rename(fresh)
            let outcome = DeviceRenameOutcome(plan: fresh, answers: answers) { WriteFailure.tail(of: $0) }
            renameNotes[row.id] = outcome.notes
            renamedNotice = outcome.notice
            await refresh()
        } catch {
            renameFailures[row.id] = Ja.Devices.Rename.failed(WriteFailure.tail(of: error))
        }
    }
}
