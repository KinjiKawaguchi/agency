#if canImport(SwiftUI)
import AgencyModel
import SwiftUI
#if os(iOS)
import UIKit
#endif

/// The device the question is asked on: its name is in the words and its shape in the picture.
enum VoiceConsentDevice: CaseIterable {
    case iPhone, iPad, mac

    @MainActor static var here: VoiceConsentDevice {
        #if os(iOS)
        UIDevice.current.userInterfaceIdiom == .pad ? .iPad : .iPhone
        #else
        .mac
        #endif
    }

    var name: String {
        switch self {
        case .iPhone: "iPhone"
        case .iPad: "iPad"
        case .mac: "Mac"
        }
    }
}

/// What the question says: where the speech goes, shown and told.
struct VoiceConsentWords: View {
    let device: VoiceConsentDevice
    let isStill: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            Text(Ja.Talk.VoiceConsent.title).font(.title3.bold()).wrapping()
            WhereSpeechGoes(device: device, isStill: isStill)
            Text(Ja.Talk.VoiceConsent.about(device.name)).font(.body).foregroundStyle(.secondary).wrapping()
        }
    }
}

/// The two answers.
struct VoiceConsentButtons: View {
    let onAgree: () -> Void
    let onCancel: () -> Void

    var body: some View {
        VStack(spacing: Theme.spacing) {
            Button(action: onAgree) { Text(Ja.Talk.VoiceConsent.agree).font(.headline).frame(maxWidth: .infinity) }
                .buttonStyle(.borderedProminent).controlSize(.large)
            Button(action: onCancel) { Text(Ja.Talk.VoiceConsent.cancel).font(.headline).frame(maxWidth: .infinity) }
                .buttonStyle(.bordered).controlSize(.large)
        }
    }
}

/// The question in its sheet. The words scroll and the buttons stay under them, so that at the largest text sizes neither is pushed below the edge.
struct VoiceConsentSheet: View {
    let device: VoiceConsentDevice
    let onAgree: () -> Void
    let onCancel: () -> Void
    @Environment(\.accessibilityReduceMotion) private var reducesMotion

    var body: some View {
        VStack(spacing: 0) {
            ScrollView { VoiceConsentWords(device: device, isStill: reducesMotion).padding(Theme.gutter) }
            VoiceConsentButtons(onAgree: onAgree, onCancel: onCancel)
                .padding(.horizontal, Theme.gutter).padding(.vertical, 8).background(.bar).overlay(alignment: .top) { Divider() }
        }
        // A Mac sheet takes its size from what it holds, and a scrolled column of text says none of its own.
        #if os(macOS)
        .frame(width: 420)
        .frame(minHeight: 440)
        #endif
        .presentationDetents([.medium, .large])
        .roundSheet()
    }
}

/// Shows the question while `isAsking`. Agreeing closes it first, and what agreeing goes on to do is done once it is gone: listening then starts with no window on
/// its way out, which on a Mac would end it.
struct AsksVoiceConsent: ViewModifier {
    let isAsking: Bool
    let agree: () -> Void
    let cancel: () -> Void
    @State private var hasAgreed = false

    init(isAsking: Bool, agree: @escaping () -> Void, cancel: @escaping () -> Void) {
        self.isAsking = isAsking
        self.agree = agree
        self.cancel = cancel
    }

    func body(content: Content) -> some View {
        content
            .sheet(
                isPresented: Binding(get: { isAsking && !hasAgreed }, set: { if !$0 && !hasAgreed { cancel() } }),
                onDismiss: {
                    guard hasAgreed else { return }
                    hasAgreed = false
                    agree()
                }
            ) {
                VoiceConsentSheet(device: .here, onAgree: { hasAgreed = true }, onCancel: cancel)
            }
            .onChange(of: isAsking) { _, isStillAsking in if !isStillAsking { hasAgreed = false } }
    }
}
#endif
