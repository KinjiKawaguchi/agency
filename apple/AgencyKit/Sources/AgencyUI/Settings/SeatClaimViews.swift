#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The people who wait for the owner in one org: the seat, the browser's name, and the pairing code to compare with that person's screen. Nothing is drawn when no one waits.
struct WaitingClaimsBlock: View {
    let org: String
    /// The changes that wait for the root key, as the org lists them.
    let held: [RootChangeRef]
    let store: SeatClaimsStore

    var body: some View {
        let claims = store.waiting.filter { $0.org == org }
        if !claims.isEmpty {
            SettingsBlock(heading: Ja.Settings.Members.claimsHeading) {
                // A newer link's claim on the same seat is another line: the code the owner is comparing never changes in place under the button.
                ForEach(claims, id: \.answerKey) { claim in
                    SettingsLine {
                        WaitingClaimLines(
                            claim: claim, standing: store.standing(of: claim, held: held), isSending: store.sending.contains(claim.id),
                            isFailed: store.outcomes[claim.answerKey] == .failed,
                            confirm: { Task { await store.confirm(claim) } }, reject: { Task { await store.reject(claim) } }
                        )
                    }
                }
            }
        }
    }
}

private struct WaitingClaimLines: View {
    let claim: WaitingClaim
    let standing: ClaimStanding
    let isSending: Bool
    let isFailed: Bool
    let confirm: () -> Void
    let reject: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(claim.seatLabel).font(.headline).wrapping()
            Text(claim.deviceLabel).font(.subheadline).foregroundStyle(.secondary).wrapping()
            Text(Ja.Settings.Members.claimCode).font(.footnote).foregroundStyle(.secondary).wrapping()
            Text(claim.pairingCode).font(.title3.monospaced().weight(.semibold)).wrapping()
            if let note { Text(note).font(.subheadline).wrapping() }
            HStack(spacing: Theme.spacing) {
                if standing == .open || standing == .askable {
                    Button(Ja.Settings.Members.claimConfirm, action: confirm).buttonStyle(.borderedProminent)
                }
                Button(Ja.Settings.Members.claimReject, action: reject).buttonStyle(.bordered)
            }
            .disabled(isSending)
            if isFailed { Text(Ja.Settings.Members.claimFailed).font(.subheadline).foregroundStyle(Theme.danger).wrapping() }
        }
    }

    private var note: String? {
        switch standing {
        case .open: nil
        case .held, .askable: Ja.Settings.Members.waitsForKey
        case .asking: Ja.Settings.Members.askingOnMac
        }
    }
}

/// The line that says the claims could not be read, and reads them again.
struct UnreadClaimsBlock: View {
    let onRetry: () -> Void

    var body: some View {
        SettingsBlock {
            SettingsLine {
                VStack(alignment: .leading, spacing: 6) {
                    Text(Ja.Settings.Members.claimsUnread).foregroundStyle(.secondary).wrapping()
                    Button(Ja.Settings.Members.claimsRetry, action: onRetry).buttonStyle(.bordered)
                }
            }
        }
    }
}

/// The seats no one has taken, each with the button that makes its claim link where one is offered.
struct OpenSeatsBlock: View {
    let seats: [OpenSeat]
    let isLinkable: (OpenSeat) -> Bool
    let onLink: (OpenSeat) -> Void

    var body: some View {
        SettingsBlock(heading: Ja.Settings.Members.seatsHeading) {
            if seats.isEmpty {
                SettingsLine { Text(Ja.Settings.Members.noSeats).foregroundStyle(.secondary).wrapping() }
            } else {
                ForEach(seats) { seat in
                    SettingsLine {
                        VStack(alignment: .leading, spacing: 6) {
                            Text(seat.label).wrapping()
                            if isLinkable(seat) {
                                Button(Ja.Settings.Members.makeLink) { onLink(seat) }.buttonStyle(.bordered)
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The sheet that makes one seat's claim link: the address, then the link to copy. The link is a secret the node answers once, so it is kept only while the sheet is open.
struct ClaimLinkSheet: View {
    let seatLabel: String
    let make: @MainActor (String) async -> ClaimLinkResult
    let onClose: () -> Void
    @State private var email = ""
    @State private var result: ClaimLinkResult?
    @State private var isSending = false

    var body: some View {
        ClaimLinkForm(seatLabel: seatLabel, email: $email, result: result, isSending: isSending, onMake: send, onClose: onClose)
            .padding(Theme.gutter)
            #if os(macOS)
            .frame(width: 420)
            #endif
            // What was refused was the address as it stood.
            .onChange(of: email) { _, _ in result = nil }
            .presentationDetents([.medium, .large])
            .roundSheet()
    }

    private func send() {
        let address = email.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !isSending, !address.isEmpty else { return }
        isSending = true
        result = nil
        Task {
            result = await make(address)
            isSending = false
        }
    }
}

/// What the sheet shows: the address and its button until a link is made, then the link and its copy.
struct ClaimLinkForm: View {
    let seatLabel: String
    @Binding var email: String
    let result: ClaimLinkResult?
    let isSending: Bool
    let onMake: () -> Void
    let onClose: () -> Void
    @FocusState private var isFocused: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            Text(seatLabel).font(.title3.weight(.semibold)).wrapping()
            if case .made(let made) = result {
                Text(made.link).font(.footnote.monospaced()).textSelection(.enabled).wrapping()
                if made.localOnly { Text(Ja.Settings.Members.linkLocalOnly).font(.subheadline).wrapping() }
                primary(Ja.Settings.Members.linkCopy) { Pasteboard.copy(made.link) }
            } else {
                address
                if case .refused(let words) = result { Text(words).font(.footnote).wrapping().notice(Theme.danger) }
                primary(Ja.Settings.Members.makeLink, action: onMake)
                    .disabled(isSending || email.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
            Button(action: onClose) {
                Text(Ja.Settings.Members.linkClose).font(.headline).frame(maxWidth: .infinity)
            }
            .buttonStyle(.bordered)
            .controlSize(.large)
        }
    }

    private var address: some View {
        TextField(Ja.Settings.Members.linkEmail, text: $email)
            .focused($isFocused)
            .roundField(focused: $isFocused)
            .autocorrectionDisabled()
            #if os(iOS)
            .keyboardType(.emailAddress)
            .textInputAutocapitalization(.never)
            #endif
            .accessibilityLabel(Ja.Settings.Members.linkEmail)
            .disabled(isSending)
            .onSubmit(onMake)
            .onAppear { isFocused = true }
    }

    private func primary(_ title: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(title).font(.headline).frame(maxWidth: .infinity)
        }
        .buttonStyle(.borderedProminent)
        .controlSize(.large)
    }
}
#endif
