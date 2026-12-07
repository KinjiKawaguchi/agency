import AgencyKit
import AgencyModel
import SwiftUI

/// Moving this device's key, made to take Face ID alone, to one that takes Face ID or the passcode: what it does, the button that asks first, and how the last try came
/// out. Shown only for a key of that kind (`NativeSession.keyMover`).
struct KeyMoveRow: View {
    let model: ShellModel
    @State private var asksFirst = false

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Button(model.isMovingKey ? Ja.Key.Move.moving : Ja.Key.Move.button) { asksFirst = true }
                .disabled(model.isMovingKey)
            Text(Ja.Key.Move.explain).font(.footnote).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            if let said = model.keyMoveNotice {
                Text(said).font(.footnote).fixedSize(horizontal: false, vertical: true)
            }
        }
        .confirmationDialog(Ja.Key.Move.title, isPresented: $asksFirst, titleVisibility: .visible) {
            Button(Ja.Key.Move.confirm) { Task { await model.moveKey() } }
        } message: {
            Text(Ja.Key.Move.explain)
        }
    }
}
