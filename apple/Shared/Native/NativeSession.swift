import AgencyAPI
import AgencyKit
import AgencyModel
import AgencyProtocol
import Foundation
import Observation

/// Everything the native screens need for one home node: the API client with its Keychain token, this
/// phone's Secure Enclave key, the desk and the pairing.
@MainActor
@Observable
final class NativeSession {
    let desk: DeskStore
    /// `nil` when this phone cannot make the key that signs decisions (no Secure Enclave, or Face ID is not set up).
    let pairing: PairingStore?
    let keyProblem: String?
    /// What the key in use asks of the person for each signature (the words of the screens follow it); what a key made now asks while there is none in use.
    let keyProtection: KeyProtection
    /// This device's key is stored and cannot be used now: the whole app says so, and nothing is decided or signed meanwhile.
    let keyUnusable: KeyProblem?
    /// Set when a key was in use and the Keychain has none now: nothing was made, and the person chooses.
    let keyGone: KeyGone?
    /// Moves a key made to take the biometry alone to one that takes the passcode; `nil` for any other key.
    let keyMover: KeyMover?
    /// The devices screen's state; `nil` when this phone has no key.
    let devices: DevicesStore?
    /// Whether APNs takes the notices the node sends this phone, read from the node's list of the owner's tokens.
    let pushDelivery: PushDeliveryStore
    private(set) var signInProblem: String?
    /// Whether this app and the home node still fit each other, once the node has said what it serves.
    private(set) var compatibility: NodeCompatibility = .compatible

    /// The client of the home node, for the screens that read from it.
    @ObservationIgnored let client: NodeClient
    @ObservationIgnored private let signIn: AccessSignInFlow
    /// What was last told to the node about the push token, so that a change of the token or of the kinds is told again.
    @ObservationIgnored private var registeredPush: RegisteredPush?
    /// This phone's push token, once Apple has given it one: what `pushDelivery` looks for among the node's listed tokens.
    @ObservationIgnored private let ownPushToken = PushTokenBox()
    /// What the home node said of itself, once it has: what it serves, and whether it takes `device` in a registration.
    @ObservationIgnored private var nodeAbout: About?
    /// Whether the home node took the kinds of push the owner chose; `false` for a node that sends requests only.
    /// Whether the home node sends the kinds the owner chose, or `nil` until it has answered the registration.
    private(set) var nodeSendsPushKinds: Bool?
    /// The subscriptions the home node runs on, for the home node's page of the settings.
    let nodeSubscriptions: NodeSubscriptionsStore
    /// How fast the home node answers, for the settings' row of the node's speed.
    let nodeSpeed: NodeSpeedStore
    let orgPeople: OrgPeopleStore
    let seatClaims: SeatClaimsStore
    let recoveryKeys: OrgRecoveryKeysStore
    let orgHistory: OrgHistoryStore
    let pluginsSettings: PluginsSettingsStore
    /// The org chart: every org under the account, as the tree of units draws it, with what each team's view says its members are doing.
    let orgChart: OrgChartStore
    /// What the page of a unit draws its tabs from: the owner's tickets (read from the node at each refresh, and nothing of them kept on the device), the owner's numbers for what each
    /// org measures (offered only when the node lets the owner read them), and the unit budgets.
    let unitPage: UnitPageKit
    /// The agents the owner may talk to, read from the same client; offered only once the node has let the owner read them.
    let talk: TalkStore
    /// Approves a change that waits for the root key with this phone's key; `nil` when this phone has no key.
    let heldApprovals: HeldApprovalStore?
    /// The messages to agents signed on this phone that the node has not taken yet.
    let messageOutbox: MessageOutbox
    /// Signs a message with this phone's key; `nil` when this phone has no key, and a conversation then only reads.
    let messageSigner: DeviceMessageSigner?
    /// Where what was written to an agent and not sent is kept.
    let talkDrafts: any TalkDraftStorage
    /// What the owner chose about voice input: the one the voice row of the settings changes and the composer's microphone reads.
    let voice = VoiceSettingsStore(input: PlatformSpeechInput.shared, preferences: StoredSpeechPreferences(values: SpeechPreferencesDefaults()))
    /// What the app observed of its calls to this home node, for the node to show beside its own timing.
    let telemetry: ClientTelemetry
    /// What MetricKit says of this app's crashes and hangs, kept until this home node has taken it, and sent to it alone.
    let diagnostics: DiagnosticReporter
    /// What is new since the last read, as banners.
    let news: NewsStore
    /// What the widgets show, written after the desk is read.
    let widgets: WidgetPublisher
    private let cache: SnapshotCache
    /// What the owner wants to be told, for this home node.
    let notifications: NotificationPreferencesStore

    /// - Parameter deviceLabel: what this device is called in the list of devices (`iPhone`, `Mac`).
    /// - Parameters:
    ///   - key: this device's key for the home node, as the loader found it: in use, stored and unusable now (nothing is replaced and the
    ///     person is asked), or not makeable here (the desk can only be read).
    ///   - standing: what the node said the viewer is, for a session that replaces one of the same node and account (a key reset); the
    ///     screens the viewer had are then not closed while the node is asked again.
    init(homeNode: HomeNodeURL, tokens: AccessTokenStore, signIn: AccessSignInFlow, deviceLabel: String, key: KeyLoad, standing: Standing = .loading) {
        self.signIn = signIn
        // Every call to the home node is timed on its way out and back; what is seen goes to `telemetry`, made below, through a tap that
        // starts empty because the telemetry needs the client that this transport is for.
        let tap = TelemetryTap()
        let transport = URLSessionTransport(homeNode: homeNode)
        let renewal = SignInRenewal(signIn: signIn, tokens: tokens)
        let client = NodeClient(
            transport: ClientTelemetry.reports(from: Self.platform)
                ? TimedTransport(transport) { sample in Task { @MainActor in tap.telemetry?.record(sample) } } : transport,
            accessToken: { tokens.current()?.value }, signInAgain: SignInAgain(renew: { await renewal.run() }, renewedTokenRefused: { token in await renewal.renewedTokenRefused(token) }), clientIdentity: ClientIdentity.current()
        )
        self.client = client
        let signer: (any DeviceSigner)?
        var problem: String?
        var unusable: KeyProblem?
        var gone: KeyGone?
        var protection = KeyProtection.platform
        switch key {
        case .ready(let ready, let kept): (signer, protection) = (ready, kept)
        case .cannotMake(let reason): (signer, problem) = (nil, reason)
        case .unusable(let reason): (signer, unusable) = (nil, reason)
        case .gone(let previous): (signer, gone) = (nil, previous)
        }
        keyProblem = problem
        keyProtection = protection
        keyUnusable = unusable
        keyGone = gone
        pairing = signer.map { PairingStore(client: client, key: $0.publicKey, label: deviceLabel, custody: $0.custody) }
        // The decisions kept on this phone until the node has taken them: a device that signed one is not removed while it waits.
        let outbox = DecisionOutbox(storage: FileOutboxStorage(host: homeNode.host), submitter: client)
        let sender = signer.map { DeviceChangeSender(poster: client, signer: $0) }
        // A key of the kind made now, with the handle of a key that took the biometry alone still kept: the node's row of that one is named as this app's earlier key.
        let earlierKey = signer != nil && protection.kind != .biometryAlone ? SecureEnclaveSigner.earlierPublicKey(host: homeNode.host) : nil
        devices = signer.flatMap { signer in
            sender.map { sender in
                DevicesStore(
                    source: client, adder: sender, ownKey: signer.publicKey, isKeyInHardware: signer.ownCustody?.word == .hardware, earlierKey: earlierKey, forgetEarlierKey: { try SecureEnclaveSigner.deleteEarlier(host: homeNode.host) }, remover: sender, renamer: sender, keptDecisions: { outbox.keptDecisions(signedBy: $0) }
                )
            }
        }
        keyMover = Self.mover(signer: signer, sender: sender, protection: protection, homeNode: homeNode, client: client, label: deviceLabel, outbox: outbox)
        let ownToken = ownPushToken
        pushDelivery = PushDeliveryStore(source: client, ownToken: { ownToken.value })
        // The screens read the account and every team through one shared cache, so the app asks the node once
        // for what several screens want, and a decision drops what was read before it.
        let sent = SentDecisions()
        let cache = SnapshotCache(source: client)
        self.cache = cache
        let cached = CachedSource(cache: cache, client: client)
        // The one signer of decisions: the desk's, and the picks of a priority. With no key, one that cannot be used now, or one that is gone, it says why when a decision is made.
        let deviceSigner: (any DeskSigner)? = signer.map { DeviceDecisionSigner(poster: client, signer: $0, sent: sent) }
        let decisionSigner: any DeskSigner = deviceSigner ?? NoKeySigner(message: Self.noKeyMessage(unusable: unusable, gone: gone))
        desk = DeskStore(
            source: cached,
            signer: decisionSigner,
            outbox: outbox,
            storage: DraftDefaultsStorage(host: homeNode.host),
            afterSend: { await cache.invalidate() },
            standing: standing,
            seen: InboxSeen(storage: InboxSeenDefaultsStorage(host: homeNode.host)),
            confirmation: DecisionConfirmation(storage: DecisionConfirmationDefaults()),
            heldNames: client
        )
        let inbox = desk
        heldApprovals = signer.map { signer in
            HeldApprovalStore(approver: HeldApprovalSender(poster: client, signer: signer)) {
                await cache.invalidate()
                await inbox.refresh()
            }
        }
        // Whoever signed in now may be another account: nothing read for the one before is kept to be said again.
        signIn.didSignIn = { [weak cache, weak desk] in
            await cache?.invalidate()
            desk?.signedIn()
        }
        let telemetry = ClientTelemetry(sender: client, standing: { [desk] in desk.standing })
        tap.telemetry = telemetry
        self.telemetry = telemetry
        diagnostics = DiagnosticReporter(
            sender: client, storage: DiagnosticFiles.storage(host: homeNode.host), client: DiagnosticDevice.client, deviceClass: DiagnosticDevice.deviceClass,
            standing: { [desk] in desk.standing }
        )
        nodeSubscriptions = NodeSubscriptionsStore(source: client)
        nodeSpeed = NodeSpeedStore(source: client)
        orgPeople = OrgPeopleStore(source: client)
        seatClaims = SeatClaimsStore(source: client, people: orgPeople)
        recoveryKeys = OrgRecoveryKeysStore(source: client)
        orgHistory = OrgHistoryStore(source: client)
        pluginsSettings = PluginsSettingsStore(source: client)
        orgChart = OrgChartStore(source: CachedOrgChartSource(cache: cache, client: client))
        unitPage = UnitPageKit(
            tickets: TicketsStore(source: client, signer: decisionSigner, outbox: outbox, progress: ProjectsProgressStore(source: client), aims: ProjectAimsStore(source: client)),
            outcomes: OutcomesStore(source: CachedOutcomesSource(cache: cache, client: client)),
            budgets: UnitBudgetKit(budgets: UnitBudgetsStore(source: client), spend: TeamSpendStore(source: client), funding: OrgFundingStore(source: client), change: UnitBudgetChangeStore(source: client)),
            plugins: UnitPluginsStore(source: client),
            activity: ActivityStreamStore(source: client, options: .recentActivity),
            convergence: ConvergenceStore(source: client),
            talkCustody: TalkCustodyStore(source: client)
        )
        talk = TalkStore(source: client, search: client)
        messageOutbox = MessageOutbox(storage: FileMessageOutboxStorage(host: homeNode.host), submitter: client)
        messageSigner = signer.map { DeviceMessageSigner(poster: client, signer: $0) }
        talkDrafts = TalkDraftDefaults(host: homeNode.host)
        let pairing = pairing
        let ownKey = signer?.publicKey.string ?? ""
        let news = NewsStore(source: CachedNewsSource(cache: cache, client: client)) {
            NotificationOwn(deviceKey: ownKey, canApprove: pairing?.isReady ?? false, sentDecisionIds: sent.ids)
        }
        notifications = NotificationPreferencesStore(storage: NotificationDefaultsStorage(host: homeNode.host)) { news.enabledKinds = $0.bannerKinds }
        news.enabledKinds = notifications.preferences.bannerKinds
        self.news = news
        widgets = WidgetPublisher(
            host: homeNode.host, preferences: WidgetPreferencesStore(storage: WidgetDefaultsStorage(host: homeNode.host)),
            sink: WidgetAppGroupSink()
        )
    }

    /// The mover of the key in use, when it is one made to take the biometry alone: the passcode kind needs none, and with no key there is nothing to move.
    private static func mover(
        signer: (any DeviceSigner)?, sender: DeviceChangeSender?, protection: KeyProtection, homeNode: HomeNodeURL, client: NodeClient, label: String, outbox: DecisionOutbox
    ) -> KeyMover? {
        guard let signer, let sender, protection.kind == .biometryAlone else { return nil }
        let earlierID = signer.publicKey.fingerprint.deviceID
        return KeyMover(
            host: homeNode.host, vault: SecureEnclaveVault(), node: client, adder: sender, remover: sender, label: label, earlier: signer.publicKey,
            keptDecisions: { outbox.keptDecisions(signedBy: earlierID) }
        )
    }

    /// What a decision says while there is no key to sign it: the key cannot be used, it is gone, or none could be made.
    private static func noKeyMessage(unusable: KeyProblem?, gone: KeyGone?) -> String {
        if unusable != nil { return Ja.Key.Unusable.cannotDecide }
        return gone != nil ? Ja.Key.Gone.cannotDecide : Ja.Key.noKey(.platform)
    }

    /// The platform this app was built for.
    private static var platform: ClientIdentity.Platform {
        #if os(macOS)
        .macos
        #else
        .ios
        #endif
    }

    /// Runs the Access sign-in again (the session ended, or there is no token yet) and reads the desk.
    func signInAgain() async {
        signInProblem = nil
        switch await signIn.signIn() {
        case .signedIn:
            // What was decided while the sign-in was over goes now.
            await desk.outbox.signInRan()
            await messageOutbox.signInRan()
            await desk.refresh()
            await pairing?.refresh()
            // A member the node hosts has the desk and the devices: the owner's screens are not offered, and what they read would be refused.
            guard !desk.standing.isGuest else { break }
            await orgChart.refresh()
            await talk.refresh()
        case .canceled:
            break
        case .unavailable:
            signInProblem = Ja.Desk.signInUnavailable
        case .noWindow:
            signInProblem = Ja.Desk.signInNoWindow
        }
    }

    /// The account as the node last said it (through the shared cache), or `nil` when it cannot be read now.
    func readAccount() async -> Me? { try? await cache.me() }

    /// Writes the desk for the widgets, once the node has said whether it keeps titles off devices. When the node cannot be
    /// asked nothing is written, so no title leaves the app on a guess.
    func publishWidgets() async {
        guard let me = try? await cache.me() else { return }
        widgets.preferences.nodeSays(hidesTitles: me.hidesTitles)
        widgets.publish(items: desk.items)
    }

    /// Compares what the home node serves with this app's Client API version and own version, and keeps the answer for the desk to say. A node
    /// that cannot be read now is judged at the next desk read.
    func checkNodeVersion() async {
        await readAbout()
        compatibility = NodeCompatibility.judge(
            about: nodeAbout, clientApi: ClientApi.spoken, appVersion: ClientIdentity.currentVersion(), platform: ClientIdentity.platform
        )
    }

    /// What the node says of itself, read until it has answered: a node that has no such route (404) has no capabilities, once and for good,
    /// and any other failure is tried again at the next registration.
    private func readAbout() async {
        guard nodeAbout == nil else { return }
        do {
            nodeAbout = try await client.about()
        } catch NodeError.http(let status, _) where status == 404 {
            nodeAbout = About(capabilities: [])
        } catch {
            // Not registered until it has been read.
        }
        desk.nodeSaid(nodeAbout)
    }

    /// The kinds of push the node sends, for the settings: a reply only when it lists `agentMessages`.
    var offeredPushKinds: [PushKind] { PushKind.offered(by: nodeAbout) }

    /// Tells the node this phone's push token and the kinds of notification the owner wants, once the desk can be
    /// read. Registering a known token only updates it, so a change of the kinds is told the same way.
    func registerPush(_ registration: PushRegistration) async {
        ownPushToken.value = registration.token
        guard desk.readEnd == .loaded else { return }
        await readAbout()
        let device: String?
        switch PushDeviceChoice.decide(about: nodeAbout, thisDeviceID: devices?.thisDeviceID, registered: registeredPush?.device) {
        case .notYet: return
        case .withoutDevice: device = nil
        case .withDevice(let id): device = id
        }
        let state = RegisteredPush(registration: registration, events: notifications.preferences.pushEventNames(offeredBy: nodeAbout), device: device)
        guard state != registeredPush else { return }
        do {
            let outcome = try await PushRegistrar(poster: client).register(
                token: registration.token, environment: registration.environment.rawValue,
                label: registration.label, events: state.events, device: device
            )
            registeredPush = state
            nodeSendsPushKinds = outcome == .withKinds
        } catch NodeError.http(let status, _) where status == 400 && device != nil {
            // The node refused the device: it is not one of the account's now, and the list is read again. Not registered without it. A 400
            // for another reason reads the list again at each try, which is a read and nothing more.
            await devices?.refresh()
        } catch {
            // Tried again at the next change or the next launch.
        }
    }
}

/// A place for the telemetry, which is made after the client whose transport reports to it.
@MainActor
private final class TelemetryTap {
    var telemetry: ClientTelemetry?
}

/// A place for this phone's push token, which `NativeSession` learns after it has built what asks for it.
@MainActor
private final class PushTokenBox {
    var value: String?
}

private struct RegisteredPush: Equatable {
    let registration: PushRegistration
    let events: [String]
    /// The device the registration names, for a node that takes one.
    let device: String?
}

/// Stands in for the signer when this phone has no key: the desk can be read and nothing can be decided.
private struct NoKeySigner: DeskSigner {
    /// Why nothing can be decided: there is no key to make, or the stored key cannot be used now.
    let message: String

    func sign(_ decision: PreparedDecision) async throws -> SignedDecision {
        throw CannotSignError(message: message)
    }
}

