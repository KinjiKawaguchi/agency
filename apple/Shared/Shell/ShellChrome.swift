import AgencyModel
import AgencyUI
import SwiftUI

/// What the news polling runs for: it starts when the app is in front and a session exists, and starts again for
/// a new session (the key was made again). A task that only knew the scene phase would find no session at the
/// first launch, return, and not run again until the app went to the background and back.
private struct NewsWatch: Hashable {
    let phase: ScenePhase
    let session: ObjectIdentifier?
}

/// What the banners' timer runs for: it starts again when the banners change, and it does not run while VoiceOver is on, since a banner that is being
/// read must not leave before it has been.
private struct BannerWatch: Equatable {
    let banners: [NewsBanner]?
    let isVoiceOverOn: Bool
}

/// What every shell has around its screens: the banners over them, the news polled while the app is in
/// front, and the lifecycle that starts the session and follows the push registration and a
/// tapped notification.
private struct ShellChrome: ViewModifier {
    @Bindable var model: ShellModel
    @Environment(\.scenePhase) private var scenePhase
    @Environment(\.accessibilityVoiceOverEnabled) private var isVoiceOverOn

    func body(content: Content) -> some View {
        content
            .environment(\.keyProtection, model.session?.keyProtection ?? .platform)
            .overlay(alignment: .top) {
                if let session = model.session {
                    NewsBannerStack(
                        banners: session.news.banners,
                        onOpen: { model.open($0) },
                        onClose: { session.news.dismiss() }
                    )
                }
            }
            .task { model.start() }
            .task(id: NewsWatch(phase: scenePhase, session: model.session.map(ObjectIdentifier.init))) {
                if scenePhase == .active { await model.watchNews() }
            }
            .task(id: NewsWatch(phase: scenePhase, session: model.session.map(ObjectIdentifier.init))) {
                if scenePhase == .active { await model.watchOutbox() }
            }
            .onChange(of: scenePhase) { _, phase in
                if phase == .background {
                    model.keepSending()
                    model.reportCalls()
                } else if phase == .active {
                    model.sendDiagnostics()
                }
            }
            .task(id: BannerWatch(banners: model.session?.news.banners, isVoiceOverOn: isVoiceOverOn)) {
                if !isVoiceOverOn { await model.dismissBannersSoon() }
            }
            .onChange(of: model.session?.notifications.preferences.pushKinds) { model.registerPush() }
            // These follow the desk whichever screen is open: the Mac's sidebar keeps only the open screen alive.
            .onChange(of: model.session?.desk.waitingCount) { _, count in if let count { model.nodes.recordWaiting(count, for: model.homeNode) } }
            .onChange(of: model.session?.desk.readEnd) { _, end in if let end { model.deskLoaded(end) } }
            // Which screens are offered follows what the node says the viewer is.
            .onChange(of: model.session?.desk.standing, initial: true) { _, standing in if let standing { model.router.standing = standing } }
            // A device's own removal that took effect: its key can never sign again, so a new one is made.
            .onChange(of: model.session?.devices?.didRemoveThisDevice) { _, removed in if removed == true { model.renewKeyAfterRemoval() } }
            .onChange(of: model.session?.desk.items) { model.publishWidgets() }
            .onChange(of: model.router.tab) { model.tabChanged() }
            // A key that could not be read while the phone was locked is read again once the app is in front.
            .onChange(of: scenePhase) { _, phase in if phase == .active, model.session?.keyUnusable?.isTransient == true { model.retryKey() } }
            .onChange(of: model.push.registration) { model.registerPush() }
            // This phone is added to the node's devices: its registration then names it.
            .onChange(of: model.session?.devices?.thisDeviceID) { model.registerPush() }
            .onChange(of: model.push.pendingTap) { model.takeLink() }
            .followsPush(model, scenePhase: scenePhase)
            .linkNoticeAlert(model)
            .keyResetFailureAlert(model)
    }
}

private extension View {
    /// What the push coordinator is told, apart from the rest of the chrome so that the body stays a size the compiler can check.
    func followsPush(_ model: ShellModel, scenePhase: ScenePhase) -> some View {
        // What the system lets the app do about notifications is read again on coming to the front: the owner changes it in the system's settings.
        self.onChange(of: scenePhase) { _, phase in if phase == .active { Task { await model.push.refreshAuthorization() } } }
            // What the system shows of a push while the app is in front leaves out what the news banner says.
            .onChange(of: model.session?.news.shownKinds, initial: true) { _, kinds in model.push.setNewsKinds(kinds) }
    }

    /// Said when the Keychain would not delete the key the person chose to make again: the key is still there.
    func keyResetFailureAlert(_ model: ShellModel) -> some View {
        alert(
            Ja.Device.reset,
            isPresented: Binding(get: { model.keyResetFailure != nil }, set: { if !$0 { model.keyResetFailure = nil } }),
            presenting: model.keyResetFailure
        ) { _ in
            Button(Ja.Desk.close) {}
        } message: { reason in
            Text(Ja.Key.Unusable.resetFailed(reason))
        }
    }

    /// Said once when a tapped notification belongs to a home node this device does not have.
    func linkNoticeAlert(_ model: ShellModel) -> some View {
        alert(
            Ja.HomeNodes.notificationNotOpened,
            isPresented: Binding(get: { model.linkNotice != nil }, set: { if !$0 { model.linkNotice = nil } }),
            presenting: model.linkNotice
        ) { _ in
            Button(Ja.Desk.close) {}
        } message: { text in
            Text(text)
        }
    }
}

extension View {
    /// Adds what every shell has around its screens (see `ShellChrome`).
    func shellChrome(_ model: ShellModel) -> some View {
        modifier(ShellChrome(model: model))
    }
}
