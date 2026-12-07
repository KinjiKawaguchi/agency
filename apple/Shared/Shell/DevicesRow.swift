import AgencyKit
import AgencyModel
import AgencyUI
import SwiftUI

/// The devices row of the settings, 署名に使うブラウザとアプリ: its title and sentence, this phone and the others with the app's own state (that this device's key was
/// replaced after its own removal, or why there is no key), and the way to make this device's key again.
struct DevicesRow: View {
    let model: ShellModel
    let session: NativeSession
    @State private var confirmsReset = false

    var body: some View {
        DevicesPane(
            store: session.devices, pairing: session.pairing, notice: notice,
            noticeIsFailure: !(model.hasRenewedKeyAfterRemoval && session.keyProblem == nil) && !showsMoveNotice, pushDelivery: session.pushDelivery,
            keyUnusable: session.keyUnusable.map { KeyUnusableSupport(problem: $0, onTryAgain: model.retryKey, onMakeNew: model.resetKey) },
            keyGone: session.keyGone.map { KeyGoneSupport(gone: $0, onMakeNew: model.resetKey) },
            header: { SettingsHead(.devices) },
            footer: {
                VStack(alignment: .leading, spacing: 16) {
                    // A key that takes Face ID alone and works is moved, not made again: making it again deletes it before the node's list has lost it.
                    if session.keyMover != nil { KeyMoveRow(model: model) } else { resetKey }
                }
            }
        )
        .confirmationDialog(Ja.Device.reset, isPresented: $confirmsReset, titleVisibility: .visible) {
            Button(Ja.Device.resetConfirm, role: .destructive, action: model.resetKey)
        } message: {
            Text(Ja.Key.resetExplain(session.keyProtection))
        }
    }

    /// How the move of the key came out, once the key in use is the new one and the row of the move is gone: said above the devices, as no trouble.
    private var showsMoveNotice: Bool { model.keyMoveNotice != nil && session.keyMover == nil }

    /// The key of this device can be made again from here.
    private var resetKey: some View {
        VStack(alignment: .leading, spacing: 6) {
            Button(Ja.Device.reset, role: .destructive) { confirmsReset = true }
            Text(Ja.Key.resetExplain(session.keyProtection)).font(.footnote).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }
    }

    /// Something to say above the devices: that this device's key was replaced after its own removal and is not added yet, or why there is
    /// no key (which, after a removal, is that the new key could not be made).
    private var notice: String? {
        if showsMoveNotice { return model.keyMoveNotice }
        if model.hasRenewedKeyAfterRemoval {
            return session.keyProblem.map { _ in Ja.Devices.Remove.keyNotMade(Ja.Key.noKey(.platform)) } ?? Ja.Devices.Remove.thisDeviceRemoved
        }
        // A stored key that cannot be used is said by its own card, above.
        return session.keyProblem.map { _ in Ja.Key.noKey(.platform) }
    }
}
