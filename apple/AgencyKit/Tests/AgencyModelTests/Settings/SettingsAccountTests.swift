import Foundation
import Testing

@testable import AgencyAPI
import AgencyKit
@testable import AgencyModel

@Suite("The settings' account row says which account the app is signed in as")
struct SettingsAccountTests {
    private func values(_ account: SettingsAccount) -> SettingsValues {
        SettingsValues(deviceCount: nil, isConfirmationRequired: true, isNoticeOn: true, homeNodeHost: "h", account: account)
    }

    @Test("the row stands first, alone and under no heading, and the first screen beside the list is still the first heading's")
    func place() {
        let first = SettingsGroups.standard.first
        #expect(first?.heading == nil && first?.rows == [.account])
        #expect(SettingsGroups.standard.dropFirst().allSatisfy { $0.heading != nil })
        #expect(SettingsGroups.first == .devices)
        #expect(Ja.Settings.title(of: .account) == "アカウント")
    }

    @Test("the row says the name the node gave, a bar while it has not answered, that it could not be read, and never a word in place of a name")
    func words() {
        #expect(values(.named("Alice")).text(of: .account) == "Alice" && !values(.named("Alice")).isWaiting(for: .account))
        #expect(values(.unread).text(of: .account) == nil && values(.unread).isWaiting(for: .account))
        #expect(values(.unreadable).text(of: .account) == "読み込めません" && !values(.unreadable).isWaiting(for: .account))
    }

    @Test("the face beside the row is drawn only from a name the node gave")
    func face() {
        #expect(values(.named("Alice")).face(of: .account) == "Alice")
        #expect(values(.unread).face(of: .account) == nil && values(.unreadable).face(of: .account) == nil)
        #expect(values(.named("Alice")).face(of: .devices) == nil, "no other row has a face")
    }

    @Test("a guest has no account to name and no row")
    func guest() {
        #expect(SettingsGroups.offering(isSpeedOffered: false, isAccountOffered: false).flatMap(\.rows).contains(.account) == false)
        #expect(SettingsGroups.offering(isSpeedOffered: false, isAccountOffered: true).first?.rows == [.account])
    }

    @Test("what the row is follows the node's answer about the viewer: not yet told, a failed read, a member, a guest")
    func fromStanding() {
        func account(_ standing: Standing, _ label: String?, failing: Bool = false) -> SettingsAccount {
            SettingsAccount(standing: standing, label: label, isReadFailing: failing)
        }
        #expect(account(.loading, nil) == .unread)
        #expect(account(.unknown, nil, failing: true) == .unreadable)
        #expect(account(.loading, nil, failing: true) == .unreadable, "a sign-in that ended before the first answer")
        #expect(account(.member, "Alice") == .named("Alice"))
        #expect(account(.member, "Alice", failing: true) == .named("Alice"), "a later read that failed keeps the name the node gave")
        #expect(account(.member, nil) == .unread, "told to be a member by an earlier store, and no name read yet")
        #expect(account(.guest(GuestRef(member: "erin", org: "acme")), "Erin") == .absent)
    }
}

extension DeskStoreTests {
    @Test("the account's row follows the desk's read: a bar before the node answered, the name it gave, that it could not be read, and the name kept when a later read fails")
    func accountOfTheSettings() async throws {
        let store = makeStore()
        #expect(SettingsAccount(store) == .unread)
        source.set(me: .failure(NodeError.http(status: 500, message: nil)))
        await store.refresh()
        #expect(SettingsAccount(store) == .unreadable)
        let me = Fixture.decode(Me.self, "me")
        source.set(me: .success(me))
        await store.refresh()
        #expect(SettingsAccount(store) == .named(me.account.label))
        source.set(me: .failure(NodeError.http(status: 500, message: nil)))
        await store.refresh()
        #expect(SettingsAccount(store) == .named(me.account.label))
    }

    @Test("a new sign-in forgets the name, which may have been another account's: a read that then fails says so, and not the earlier name")
    func accountAfterSignIn() async {
        let store = makeStore()
        await store.refresh()
        #expect(SettingsAccount(store).name != nil)
        store.signedIn()
        #expect(SettingsAccount(store) == .unread)
        source.set(me: .failure(NodeError.http(status: 500, message: nil)))
        await store.refresh()
        #expect(SettingsAccount(store) == .unreadable)
    }
}
