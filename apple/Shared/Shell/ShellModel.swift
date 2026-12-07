import AgencyKit
import AgencyModel
import AgencyUI
import Foundation
import Observation

/// What the app does for one home node, whatever the platform draws it with: the session, the screen that is
/// open, the sign-in, what a banner or a tapped notification opens, and the news polled while the app is in
/// front. The shells (a tab bar on the iPhone, a sidebar on the Mac) only show it.
@MainActor
@Observable
final class ShellModel {
    private(set) var session: NativeSession?
    /// Which screen is open, and where a banner or a notification leads.
    let router = ShellRouter()
    /// Said once when a tapped notification belongs to a home node this device does not have.
    var linkNotice: String?
    /// Whether the account has been read once (with an answer or without), after which a node's id is as settled as it will be.
    private var hasReadAccount = false

    let homeNode: HomeNodeURL
    @ObservationIgnored let push: PushCoordinator
    @ObservationIgnored private let deviceLabel: String
    /// Who holds the home nodes: the shell asks it to switch, leave, add and forget.
    let nodes: any HomeNodeSwitching
    @ObservationIgnored private var flow: AccessSignInFlow?
    @ObservationIgnored private var triedSignIn = false

    init(homeNode: HomeNodeURL, push: PushCoordinator, deviceLabel: String, nodes: any HomeNodeSwitching) {
        self.homeNode = homeNode
        self.push = push
        self.deviceLabel = deviceLabel
        self.nodes = nodes
    }

    /// What the desk says is wrong with the versions, this device's key or the sign-in, if anything.
    var notice: String? {
        guard let session else { return nil }
        let key = session.keyUnusable.map { _ in Ja.Key.Unusable.cannotDecide }
            ?? session.keyGone.map { _ in Ja.Key.Gone.cannotDecide }
            ?? session.keyProblem.map { _ in Ja.Key.noKey(.platform) }
        return DeskNotice.first(
            compatibility: session.compatibility, isGuest: session.desk.standing.isGuest,
            then: [key, session.signInProblem]
        )
    }

    // MARK: Start

    /// - Parameter standing: what the node said the viewer is, when this session replaces one of the same node and account.
    func start(standing: Standing = .loading) {
        guard session == nil, !isLoadingKey else { return }
        isLoadingKey = true
        let tokens = AccessTokenStore(host: homeNode.host)
        let flow = AccessSignInFlow(homeNode: homeNode, tokens: tokens)
        self.flow = flow
        Task {
            // The key is read, and read again if the store was busy, without holding the main actor while it waits.
            let key = await SecureEnclaveVault.loader.load(host: homeNode.host)
            isLoadingKey = false
            guard session == nil else { return }
            let made = NativeSession(homeNode: homeNode, tokens: tokens, signIn: flow, deviceLabel: deviceLabel, key: key, standing: standing)
            session = made
            takeDiagnostics(for: made)
            takeLink()
        }
    }

    /// What MetricKit says of this app's failures goes to this home node's reporter, which replaces the one of a node that was open before.
    private func takeDiagnostics(for session: NativeSession) {
        DiagnosticIntake.shared.attach(session.diagnostics)
        #if canImport(MetricKit)
        MetricKitSubscriber.start(into: .shared)
        #endif
    }

    /// What waits of the failures of this app is sent to the home node, when the node says the viewer is its owner.
    func sendDiagnostics() {
        guard let diagnostics = session?.diagnostics else { return }
        Task { await diagnostics.send() }
    }

    /// The key is being read for a session that is not made yet: a second start waits for it.
    @ObservationIgnored private var isLoadingKey = false

    /// The desk was read, or could not be.
    func deskLoaded(_ end: DeskStore.ReadEnd) {
        guard let session else { return }
        switch end {
        case .loaded:
            push.noteSignedIn()
            sendDiagnostics()
            checkNodeVersion()
            registerPush()
            publishWidgets()
            noteHomeNodes()
        case .failed:
            // A node whose answers this app cannot read may be one it no longer fits: the versions are compared whether or not the desk loaded.
            checkNodeVersion()
            // The first launch has no token: ask for the sign-in once, without waiting for a tap.
            if session.desk.needsSignIn, !triedSignIn {
                triedSignIn = true
                Task { await session.signInAgain() }
            }
        }
    }

    /// Asks the home node what it serves and compares it with this app, for the desk to say when one of them is to be updated.
    private func checkNodeVersion() {
        guard let session else { return }
        Task { await session.checkNodeVersion() }
    }

    /// The desk's requests changed, or were read: the widgets show them.
    func publishWidgets() {
        guard let session else { return }
        Task { await session.publishWidgets() }
    }

    /// Tells the node this device's push token and the kinds the owner chose, when there is a token.
    func registerPush() {
        guard let session, let registration = push.registration else { return }
        Task { await session.registerPush(registration) }
    }

    // MARK: Where things lead

    /// A banner was tapped: go where it leads.
    func open(_ banner: NewsBanner) {
        session?.news.dismiss()
        router.open(banner)
    }

    /// A notification was tapped: go where it leads, on the node that sent it. A tap that names another node of this device goes
    /// to that node first (clearing the icon number and the widgets of this one, as a switch by hand does) and stays pending until
    /// its shell is up, which opens it; one that names a node this device does not have opens nothing of it and says so. While the
    /// open node has not yet said its own id, a tap that is none of the others' waits for the account read, and a tap that has
    /// waited longer than a minute is dropped.
    func takeLink(now: Date = Date()) {
        guard session != nil, let tap = push.pendingTap else { return }
        guard !tap.isStale(now: now) else {
            push.takePendingTap()
            return
        }
        let others = nodes.others.map(\.url)
        let action = NotificationRouting.action(
            forNode: tap.node, current: homeNode, others: others, idOf: nodes.nodeID(of:),
            hasCurrentSaid: nodes.hasSaidID(of: homeNode), isAccountRead: hasReadAccount
        )
        switch action {
        case .openHere:
            push.takePendingTap()
            router.open(tap.link)
        case .switchTo(let node):
            switchHomeNode(to: node)
        case .waitForAccount:
            break
        case .unknownNode:
            push.takePendingTap()
            linkNotice = Ja.HomeNodes.notificationOfAnotherNode(org: tap.org)
        }
    }

    // MARK: News

    /// Reads the news while the app is in front: now, and every 30 seconds.
    func watchNews() async {
        guard let session else { return }
        while !Task.isCancelled {
            await session.news.poll()
            try? await Task.sleep(for: .seconds(30))
        }
    }

    /// Sends what was decided and the node has not yet taken, while the app is in front: now, and again whenever a failed send is due, at
    /// the latest every 30 seconds.
    func watchOutbox() async {
        guard let session else { return }
        let (outbox, messages) = (session.desk.outbox, session.messageOutbox)
        // Another run (a wake that sent some while the app was suspended) may have changed what is kept.
        outbox.reload()
        messages.reload()
        while !Task.isCancelled {
            await outbox.flush()
            await messages.flush()
            var seconds = 30.0
            if let due = [outbox.nextDue, messages.nextDue].compactMap({ $0 }).min() { seconds = min(max(1, due.timeIntervalSinceNow), 30) }
            try? await Task.sleep(for: .seconds(seconds))
        }
    }

    /// The app has left the screen: what is due is sent in the time the system gives, and a later run is asked for what still waits.
    func keepSending() {
        guard let session else { return }
        OutboxBackground.finish(decisions: session.desk.outbox, messages: session.messageOutbox)
    }

    /// The app has left the screen: what it observed of its calls to the home node is reported once.
    func reportCalls() {
        guard let telemetry = session?.telemetry else { return }
        Task { await telemetry.leftForeground() }
    }

    /// A banner stays a few seconds, long enough to read and not long enough to be in the way.
    func dismissBannersSoon() async {
        guard let session, !session.news.banners.isEmpty else { return }
        try? await Task.sleep(for: .seconds(7))
        if !Task.isCancelled { session.news.dismiss() }
    }

    /// The devices screen shows a device that asks to be added by itself, so it makes no banner there.
    func tabChanged() {
        session?.news.suppressedKinds = router.suppressedNewsKinds
    }

    // MARK: Settings

    /// Whether this device's key was replaced because its own removal took effect: the Devices screen then says that the new key is not
    /// added yet.
    private(set) var hasRenewedKeyAfterRemoval = false

    /// The removed key can never sign again: a new one is made, and it has to be added as a new device.
    func renewKeyAfterRemoval() {
        if replaceKey() { hasRenewedKeyAfterRemoval = true }
    }

    /// Reads the stored key again, for when it could not be used and may be now (the phone was locked, the store was busy). It keeps the
    /// stored key whatever comes of it.
    func retryKey() {
        guard session?.keyUnusable != nil else { return }
        session = nil
        start()
    }

    /// Makes this device's key again, for when the biometrics were changed and the old key can no longer sign.
    func resetKey() {
        if replaceKey() { hasRenewedKeyAfterRemoval = false }
    }

    /// What the last move of the key said, and whether one is under way.
    private(set) var keyMoveNotice: String?
    private(set) var isMovingKey = false

    /// Moves this device's key, made to take Face ID alone, to a new one that takes Face ID or the passcode (`KeyMover`). The session is started again with the
    /// new key only when it is the one in use; while the node has not taken the new key's addition, the earlier key goes on, and the person is told.
    func moveKey() async {
        guard let mover = session?.keyMover, !isMovingKey else { return }
        isMovingKey = true
        defer { isMovingKey = false }
        do {
            let outcome = try await mover.move()
            keyMoveNotice = Ja.Key.Move.said(outcome)
            guard outcome != .additionNotTaken else { return }
            restartSessionWithTheKeyInUse()
        } catch {
            keyMoveNotice = KeyMover.said(error)
        }
    }

    /// Reads the key that is in use again, as the new session does: the one that was just moved to.
    private func restartSessionWithTheKeyInUse() {
        let standing = session?.desk.standing ?? .loading
        session = nil
        start(standing: standing)
    }

    /// Why the Keychain would not delete the key when the person chose to make it again: said in an alert, since the key is still there.
    var keyResetFailure: String?

    /// Deletes the key and starts a session that makes a new one. When the Keychain refuses, nothing else happens: the key is still there,
    /// the person is told, and nothing is made. `false` then.
    private func replaceKey() -> Bool {
        do {
            try SecureEnclaveSigner.deleteKey(host: homeNode.host)
            // The person chose a new key: the note of the key that was here is forgotten, so that the session makes one.
            KeyNoteDefaults().forget(host: homeNode.host)
        } catch {
            SecureEnclaveVault.logger.error("The device key could not be deleted: \("\(error)", privacy: .public)")
            keyResetFailure = "\(error)"
            return false
        }
        router.closeSettings()
        // This device is no longer trusted with the home node: nothing of its desk stays on a widget.
        session?.widgets.clear()
        // The same node and the same account: what the node said the viewer is stays, so that an owner's open screen is not closed to the desk
        // while the new session asks again.
        let standing = session?.desk.standing ?? .loading
        session = nil
        start(standing: standing)
        return true
    }

    /// Asks the node to stop sending to this device's push token, before the sign-in goes: the node's alerts would otherwise
    /// keep arriving and set the number on the icon. `false` when it could not be told.
    func stopPush(at node: HomeNodeURL) async -> Bool {
        await PushUnregistration.stop(token: push.registration?.token, at: node)
    }

    /// The sign-in, the widgets and this node's count on the icon belong to the node that is being left.
    func leave() {
        router.closeSettings()
        session?.widgets.clear()
        flow?.forget()
        nodes.leave()
    }

    // MARK: The owner's other home nodes

    /// Goes to another home node. Its sign-in, key and choices are as they were; what this node showed on a widget is not the
    /// other node's. The icon keeps the sum over the nodes: this node's count stays in it until the node says another.
    func switchHomeNode(to node: HomeNodeURL) {
        router.closeSettings()
        session?.widgets.clear()
        nodes.switchTo(node)
    }

    /// Writes down what the node says about the owner's other nodes, once the desk has been read: it is how the list shows
    /// them (the owner's own entries are the device's).
    private func noteHomeNodes() {
        guard let session else { return }
        let nodes = nodes
        let homeNode = homeNode
        Task {
            let me = await session.readAccount()
            if let me {
                nodes.note(configured: me.homeNodes)
                nodes.note(nodeID: me.nodeId, of: homeNode)
                // A node known by an address other than its own changes id here, and the count recorded under the worked-out id is gone.
                if let count = session.desk.knownWaitingCount { nodes.recordWaiting(count, for: homeNode) }
            }
            // Finished, with an answer or without: a tap that waited for it is placed now, or said not to be of this device.
            hasReadAccount = true
            takeLink()
        }
    }
}
