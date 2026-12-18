#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// Says plainly that this phone has to be added before it can decide, and walks through it: ask, then
/// compare the code, then wait until it is added. Shown above the desk until the phone is ready.
struct PairingCard: View {
    let status: PairingStore.Status
    let isAsking: Bool
    let onAdd: () -> Void
    let onCheck: () -> Void

    var body: some View {
        switch status {
        case .checking, .ready:
            EmptyView()
        case .notRequested:
            card {
                Text(Ja.Device.heading).font(.headline)
                Text(Ja.Device.why).font(.subheadline).wrapping()
                Button(action: onAdd) {
                    Text(isAsking ? Ja.Device.adding : Ja.Device.add).font(.headline).frame(maxWidth: .infinity)
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
                .disabled(isAsking)
            }
        case .waiting(let code, let approval):
            card {
                Text(Ja.Pairing.waitingHeading).font(.headline)
                Text(code)
                    .font(.system(.largeTitle, design: .monospaced, weight: .bold))
                    // The code grows with the text and is never shrunk: at the largest sizes it wraps, at its hyphen, onto a second line.
                    .lineLimit(2)
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 6)
                    .accessibilityLabel(Ja.Pairing.codeCaption + " " + code.replacingOccurrences(of: "-", with: " "))
                Text(Ja.Pairing.instruction(approval)).font(.subheadline).wrapping()
                // The command to run at the node is set apart in monospace and can be selected and copied on its own, so that it need not be typed again.
                if case .atTheNode(let command) = approval { Text(command).font(.subheadline.monospaced()).textSelection(.enabled).wrapping() }
                Text(Ja.Pairing.compare).font(.footnote).foregroundStyle(Theme.warning).wrapping()
                Text(Ja.Pairing.autoUpdate).font(.footnote).foregroundStyle(.secondary).wrapping()
                Button(action: onCheck) {
                    Text(Ja.Pairing.checkNow).font(.subheadline).frame(maxWidth: .infinity)
                }
                .buttonStyle(.bordered)
            }
        case .failed(let reason):
            card {
                Text(Ja.Device.failed(reason)).font(.subheadline).foregroundStyle(Theme.danger).wrapping()
                Button(action: onCheck) {
                    Text(Ja.Desk.reload).font(.headline).frame(maxWidth: .infinity)
                }
                .buttonStyle(.bordered)
            }
        }
    }

    private func card<Content: View>(@ViewBuilder _ content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: Theme.spacing, content: content).card()
    }
}
#endif
