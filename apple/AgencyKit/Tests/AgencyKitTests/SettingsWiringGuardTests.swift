import Foundation
import Testing

/// The settings are the rows of what the owner keeps on this device: the confirmation before a decision is sent, the devices, and which row is open. The rules are tested in `AgencyModel`; the lines that connect them to a screen are in SwiftUI and app files that no test here compiles. A line that is missing leaves a
/// screen that does not do what its rules say, and nothing else fails, so the source is read here, as `TicketsScreenGuardTests` does.
@Suite("The app wires the settings")
struct SettingsWiringGuardTests {
    private static func rootURL(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    private static func read(_ path: String) throws -> String {
        TicketsScreenGuardTests.code(try String(contentsOf: rootURL().appendingPathComponent(path), encoding: .utf8))
    }

    /// Lines that have to be in the source, each with why.
    static let required: [(file: String, code: String, why: String)] = [
        ("AgencyKit/Sources/AgencyUI/Settings/SettingsPages.swift", "SettingsSwitch(isOn: Binding(get: { confirmation.isRequired }, set: { confirmation.set(isRequired: $0) }))", "the settings' row is the same value as the checkbox"),
        ("Shared/Shell/ShellScreen.swift", "confirmation: session.desk.confirmation,", "the settings are given the desk's confirmation"),
        ("AgencyKit/Sources/AgencyUI/Settings/SettingsScreen.swift", "let layout = InboxLayout(width: geometry.size.width, isCompact: sizeClass == .compact) if layout.isSplit {", "the settings follow the width and the size class, as the inbox does, never the device"),
        ("AgencyKit/Sources/AgencyUI/Settings/SettingsScreen.swift", "SettingsRowView(row: row, face: values.face(of: row), value: values.text(of: row), isWaiting: values.isWaiting(for: row), isSelected: row == selected) { open(row) }", "a row says its value from the model, waits for it with a bar, and is marked when it is the open one"),
        ("AgencyKit/Sources/AgencyUI/Settings/SettingsScreen.swift", "} else if isWaiting { Text(\"0000\").font(.subheadline).redacted(reason: .placeholder)", "the value that is still to come is a bar and the row's words stay"),
        ("AgencyKit/Sources/AgencyUI/Settings/SettingsScreen.swift", ".animation(reducesMotion ? nil : .spring(duration: 0.35), value: groups.flatMap(\\.rows))", "a row that comes or goes late moves the ones below with the spring, and not at all with reduced motion"),
        ("Shared/Native/SettingsEntry.swift", "isDevicesUnreadable: devices?.isUnreadable == true", "a list of devices that could not be read says so in the row"),
        ("AgencyKit/Sources/AgencyUI/Settings/SettingsPages.swift", "case .viaServers: SettingsBlock { SettingsLine { Text(Ja.Settings.Voice.note).wrapping() } }", "where the language goes to the maker's servers, the row says so"),
        ("Shared/Native/NativeSession.swift", "preferences: StoredSpeechPreferences(values: SpeechPreferencesDefaults()))", "the choices about voice are the ones kept on this device"),
        ("Shared/Native/SpeechPreferencesDefaults.swift", "func object(forKey key: String) -> Any? { UserDefaults.standard.object(forKey: key) } func set(_ value: Any?, forKey key: String) { UserDefaults.standard.set(value, forKey: key) } func removeObject(forKey key: String) { UserDefaults.standard.removeObject(forKey: key) }", "read, written and removed in the app's own defaults"),
        ("Shared/Native/SettingsEntry.swift", "SettingsDestructiveLine(Ja.Desk.changeNode) { isConfirmingLeave = true }.disabled(isStoppingPush)", "leaving the home node asks first, as forgetting another does, and is never one tap"),
        ("Shared/Native/SettingsEntry.swift", ".confirmationDialog(Ja.Desk.changeNode, isPresented: $isConfirmingLeave, titleVisibility: .visible) { Button(Ja.HomeNodes.leaveConfirm, role: .destructive, action: leave) } message: { Text(Ja.HomeNodes.leaveMessage(homeNode.host)) }", "the confirmation names the node and says what goes, and only its button leaves"),
        ("Shared/Native/SettingsEntry.swift", "if isStoppingPush { SettingsLine { HStack { ProgressView(); Text(Ja.HomeNodes.working).foregroundStyle(.secondary) } } }", "while the node is told to stop its notifications the page says so"),
        ("Shared/Native/SettingsEntry.swift", "open: $open) { row in detail(row) }", "the settings entry is the screen of rows, with no sheet to close"),
        ("Shared/Native/SettingsEntry.swift", "SettingsSpeed(nodeSpeed?.reading(forDays: 1) ?? .loading)", "the speed row says the median of the last day, from what the node answered for it"),
        ("Shared/Native/SettingsEntry.swift", "SettingsGroups.offering(speed: nodeSpeed, people: orgPeople, history: orgHistory, plugins: pluginsSettings, recoveryKeys: recoveryKeys, account: account)", "the speed, members, history, plugins and recovery key rows are the owner's: left out when the node refuses them, and when there is none (the rule is the model's)"),
        ("Shared/Shell/ShellScreen.swift", "account: SettingsAccount(session.desk),", "the settings are given what the desk's read says of the account"),
        ("Shared/Native/SettingsEntry.swift", "noticeAuthorization: systemNotice.authorization, account: account", "the account's row says what that read says"),
        ("Shared/Access/AccessSignInFlow.swift", "now: Date())) await didSignIn?()", "every sign-in that makes a token is told, the button's and the one the node asked for"),
        ("Shared/Native/NativeSession.swift", "signIn.didSignIn = { [weak cache, weak desk] in await cache?.invalidate() desk?.signedIn() }", "a new sign-in may be another account: the cached account and the name read before are dropped"),
        ("Shared/Native/SettingsEntry.swift", "case .account: AccountSettingsPage(account: account)", "the account's row is the account's own screen"),
        ("Shared/Native/SettingsEntry.swift", ".task { await orgPeople?.refresh() }", "the node is asked for the people of the orgs whose root it holds once the settings open"),
        ("Shared/Native/SettingsEntry.swift", "people: SettingsPeople(orgPeople)", "the members row says the counts from what the node answered"),
        ("Shared/Native/SettingsEntry.swift", "case .members: MembersSettingsPage(store: orgPeople, claims: seatClaims, onOpenOrganization: onOpenOrganization)", "the members row is the people's own screen"),
        ("Shared/Native/SettingsEntry.swift", ".task { await pluginsSettings?.refresh() }", "the node is asked which plugins it can run once the settings open"),
        ("Shared/Native/SettingsEntry.swift", "plugins: SettingsPlugins(pluginsSettings)", "the plugins row says how many are on from what the node answered"),
        ("Shared/Native/SettingsEntry.swift", "case .plugins: PluginsSettingsPage(store: pluginsSettings)", "the plugins row is the plugins' own screen"),
        ("Shared/Shell/ShellScreen.swift", "pluginsSettings: session.pluginsSettings,", "the settings are given the session's store of the plugins, which reads and switches on the home node"),
        ("Shared/Native/NativeSession.swift", "pluginsSettings = PluginsSettingsStore(source: client)", "the plugins of the settings are read from the home node's own client"),
        ("Shared/Native/SettingsEntry.swift", ".task { await orgHistory?.refresh() }", "the node is asked for the history of the orgs whose root it holds once the settings open"),
        ("Shared/Native/SettingsEntry.swift", "history: SettingsHistory(orgHistory)", "the history row says the newest version from what the node answered"),
        ("AgencyKit/Sources/AgencyUI/Settings/HistorySettingsPage.swift", "if let signer = entry.validSigner { note(Ja.Settings.History.signedBy(signer)) }", "a version whose signature is valid says whose key signed it, in the node's line, so that an agent's and the root's do not look alike"),
        ("Shared/Native/SettingsEntry.swift", "case .history: HistorySettingsPage(store: orgHistory)", "the history row is the versions' own screen"),
        ("Shared/Shell/ShellScreen.swift", "orgHistory: session.orgHistory,", "the settings are given the session's store of the orgs' history, which reads the home node"),
        ("Shared/Native/NativeSession.swift", "orgHistory = OrgHistoryStore(source: client)", "the history of the settings is read from the home node's own client"),
        ("Shared/Shell/ShellScreen.swift", "orgPeople: session.orgPeople,", "the settings are given the session's store of the orgs' people, which reads the home node"),
        ("AgencyKit/Sources/AgencyUI/Settings/MembersSettingsPage.swift", "person.id == people.viewerId ? Ja.Settings.Members.rootKey : Ja.Settings.Members.role(person.role)", "the viewer's own line says that they hold the org's root key, as the mock's does"),
        ("Shared/Native/NativeSession.swift", "orgPeople = OrgPeopleStore(source: client)", "the people of the settings are read from the home node's own client"),
        ("Shared/Native/NativeSession.swift", "seatClaims = SeatClaimsStore(source: client, people: orgPeople)", "the claims are read from the home node's own client, and an answer reads the same people again"),
        ("Shared/Shell/ShellScreen.swift", "seatClaims: session.seatClaims,", "the settings are given the session's store of the claims"),
        ("AgencyKit/Sources/AgencyUI/Settings/MembersSettingsPage.swift", ".task { await claims?.refresh() }", "the claims are read once the page is shown"),
        ("AgencyKit/Sources/AgencyUI/Settings/MembersSettingsPage.swift", ".task(id: claims?.isAsking) { await claims?.followPrompt() }", "while the node has its prompt up, the page follows what is done there"),
        ("AgencyKit/Sources/AgencyUI/Settings/MembersSettingsPage.swift", "readings: store.readings, heldOrgs: store.heldOrgs,", "this node's line names the orgs the store offered"),
        ("AgencyKit/Sources/AgencyUI/Settings/MembersSettingsPage.swift", "SettingsBlock { NodeLine(name: Ja.Settings.Members.thisNode, note: Ja.Settings.Members.heldOrgs(heldOrgs)) }", "this node and the orgs it holds are said once, outside the orgs' parts"),
        ("Shared/Native/SettingsEntry.swift", ".task { await readSpeed() }", "the node is asked for the speed once the settings open"),
        ("Shared/Native/SettingsEntry.swift", "await nodeSpeed.refresh(days: 1)", "the last day is read for the row without choosing it: the evaluation's period stays the owner's"),
        ("Shared/Native/SettingsEntry.swift", "deviceCount: devices.flatMap { $0.isLoaded ? $0.rows.count : nil }", "the count of devices is said only once the list is read"),
        ("AgencyKit/Sources/AgencyUI/Settings/SettingsPages.swift", "Text(confirmation.isRequired ? Ja.Settings.confirmShown : Ja.Settings.confirmHidden)", "the confirmation's screen says what the switch does now"),
        ("Shared/Shell/ShellScreen.swift", "open: Binding(get: { model.router.settings ?? SettingsOpen() }, set: { model.router.settings = $0 })", "the settings' open row is the router's, so that a banner or a tapped notification opens the devices row"),
        ("Shared/Shell/ShellScreen.swift", "devicesRow: AnyView(DevicesRow(model: model, session: session))", "the devices are a row of the settings, with the app's state of this device's key"),
        ("AgencyKit/Sources/AgencyUI/Settings/SettingsScreen.swift", "NavigationStack(path: Binding(get: { open.stack(in: layout) }, set: { open.follow(stack: $0, in: layout) }))", "the stack of one column is derived from the one open row, so a change of width carries it over"),
        ("Shared/Native/SettingsEntry.swift", "case .devices: devicesRow", "the devices row is the devices' own screen, with its cards and the way to make this device's key again"),
        ("Shared/Native/SettingsEntry.swift", "SettingsHead(.node) NodeSubscriptionsSection(store: subscriptions) HomeNodeSwitcherSections(", "the home node's page draws the subscriptions the node runs on, between its head and the other nodes (the web's order)"),
        ("Shared/Native/SettingsEntry.swift", ".task { await subscriptions.refresh() }", "the node is asked for its subscriptions once the settings open"),
        ("Shared/Shell/ShellScreen.swift", "subscriptions: session.nodeSubscriptions,", "the settings are given the session's store of the home node's subscriptions, which reads the home node"),
        ("Shared/Native/NativeSession.swift", "nodeSubscriptions = NodeSubscriptionsStore(source: client)", "the subscriptions of the settings are read from the home node's own client"),
        ("Shared/Native/SettingsEntry.swift", ".task { await recoveryKeys?.refresh() }", "the node is asked which orgs' root keys it holds, and whether each has a recovery key, once the settings open"),
        ("Shared/Native/SettingsEntry.swift", "recoveryKey: SettingsRecoveryKey(recoveryKeys)", "the recovery key row says the worst of the orgs' keys from what the node answered"),
        ("Shared/Native/SettingsEntry.swift", "case .recoveryKey: RecoveryKeySettingsPage(store: recoveryKeys)", "the recovery key row is the keys' own screen"),
        ("Shared/Shell/ShellScreen.swift", "recoveryKeys: session.recoveryKeys,", "the settings are given the session's store of the orgs' recovery keys, which reads the home node"),
        ("Shared/Native/NativeSession.swift", "recoveryKeys = OrgRecoveryKeysStore(source: client)", "the recovery keys of the settings are read from the home node's own client"),
        ("App/Native/HomeShell.swift", "Ja.Device.label(isPad: UIDevice.current.userInterfaceIdiom == .pad)", "an iPad is listed as an iPad"),
    ]

    /// Lines that must not come back, each with why.
    static let forbidden: [(file: String, code: String, why: String)] = [
        ("AgencyKit/Sources/AgencyUI/Settings/SettingsScreen.swift", "@State private var path", "the open row is one value (`open`); a stack of its own would disagree with the list beside it after a change of width"),
        ("Shared/Shell/ShellScreen.swift", "DevicesScreen(", "the devices are a row of the settings, not a tab"),
    ]

    static func found(in files: [String: String]) -> [String] {
        forbidden.filter { (files[$0.file] ?? "").contains($0.code) }.map { "\($0.file): \($0.code) (\($0.why))" }
    }

    static func missing(in files: [String: String]) -> [String] {
        required.filter { !(files[$0.file] ?? "").contains($0.code) }.map { "\($0.file): \($0.code) (\($0.why))" }
    }

    @Test("every line that connects the settings is in the app")
    func wired() throws {
        var files: [String: String] = [:]
        for path in Set(Self.required.map(\.file)) { files[path] = try Self.read(path) }
        #expect(Self.missing(in: files).isEmpty, Comment(rawValue: Self.missing(in: files).joined(separator: "\n")))
    }

    @Test("no line that the settings must not have comes back")
    func forbiddenAbsent() throws {
        var files: [String: String] = [:]
        for path in Set(Self.forbidden.map(\.file)) { files[path] = try Self.read(path) }
        #expect(Self.found(in: files).isEmpty, Comment(rawValue: Self.found(in: files).joined(separator: "\n")))
    }

    @Test("the scan sees a file that misses a line and a file that has a banned one, and not a line in a comment")
    func scanSees() {
        let complete = Dictionary(grouping: Self.required, by: \.file).mapValues { $0.map(\.code).joined(separator: " ") }
        #expect(Self.missing(in: complete).isEmpty)
        let first = Self.required[0]
        #expect(Self.missing(in: [first.file: ""]).contains { $0.contains(first.code) }, "a file without the line misses it")
        #expect(Self.missing(in: [first.file: TicketsScreenGuardTests.code("// " + first.code)]).contains { $0.contains(first.code) }, "a line in a comment is not the line")
        let banned = Self.forbidden[0]
        #expect(Self.found(in: [banned.file: TicketsScreenGuardTests.code(banned.code)]).count == 1)
        #expect(Self.found(in: [banned.file: TicketsScreenGuardTests.code("// " + banned.code)]).isEmpty, "a comment is not the line")
    }
}
