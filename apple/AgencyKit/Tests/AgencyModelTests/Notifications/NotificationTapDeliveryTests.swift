import AgencyKit
@testable import AgencyModel
import Foundation
import Testing

/// What a tap on a notification does once the system has handed it over: every kind the node sends, and every payload it does not, is placed on a screen, and the system's
/// handler is called after that and on the main actor, whatever thread the call came from. (The delegates take the handler as it is: `NotificationDelegateGuardTests`.)
@Suite("NotificationTapDelivery")
struct NotificationTapDeliveryTests {
    private static func payload(_ keys: [String: Any]) -> [AnyHashable: Any] { ["aps": ["alert": "x"], "agency": keys] }

    /// What each kind of payload opens: the tab, as the router says it for a viewer the node has said is a member.
    private enum Opens: Sendable { case desk, devices, talkOrDesk }

    private static var kinds: [(name: String, userInfo: [AnyHashable: Any], opens: Opens)] { [
        ("a request", payload(["org": "acme", "team": "app", "request": "r-1"]), .desk),
        ("a device asking to be added", payload(["type": "device"]), .devices),
        ("a refused decision", payload(["type": "decision", "org": "acme", "team": "app", "id": "d-1"]), .desk),
        ("a recovery", payload(["type": "recovery", "org": "acme"]), .desk),
        ("a held root change", payload(["type": "root", "org": "acme", "id": "h-1"]), .desk),
        ("a team's node that does not answer", payload(["type": "teamNode", "org": "acme"]), .desk),
        ("a reply", payload(["type": "reply", "org": "acme", "team": "app", "talkWith": "agent-1"]), .talkOrDesk),
        ("a reply that names no conversation", payload(["type": "reply"]), .talkOrDesk),
        ("a type this app does not know", payload(["type": "mystery"]), .desk),
        ("a type that is not text", payload(["type": 5]), .desk),
        ("a decision with an odd identifier", payload(["type": "decision", "org": "../x y", "team": "app", "id": "d-1"]), .desk),
        ("a request with a missing identifier", payload(["org": "acme"]), .desk),
        ("an agency key that is not a dictionary", ["agency": "x"], .desk),
        ("a payload that is not ours", [:], .desk),
        ("a payload with nothing but the system's part", ["aps": ["alert": "x"]], .desk),
    ] }

    @Test("a tap of any kind opens a screen, then calls the system's handler once, on the main actor, when the call came from another thread", arguments: kinds.indices)
    func opensThenFinishes(index: Int) async {
        let kind = Self.kinds[index]
        let tap = NotificationTap.opening(userInfo: kind.userInfo)
        let seen = await Task.detached { () -> (steps: [String], tab: AppTab, settings: SettingsRow?) in
            await withCheckedContinuation { continuation in
                Task { @MainActor in
                    let router = ShellRouter(standing: .member)
                    var steps: [String] = []
                    let delivered = NotificationTapDelivery.deliver(
                        tap, open: { router.open($0.link); steps.append("open") },
                        finish: { steps.append("finish"); continuation.resume(returning: (steps, router.tab, router.settings?.row)) }
                    )
                    await delivered.value
                }
            }
        }.value
        #expect(seen.steps == ["open", "finish"], Comment(rawValue: kind.name))
        switch kind.opens {
        case .desk: #expect(seen.tab == .desk, Comment(rawValue: kind.name))
        case .devices: #expect(seen.tab == .settings && seen.settings == .devices, Comment(rawValue: kind.name))
        case .talkOrDesk: #expect([AppTab.talk, .desk].contains(seen.tab), Comment(rawValue: kind.name))
        }
    }

    @Test("the handler is called even when nothing can place the tap yet: a tap that waits for the shell does not hold the system")
    func finishesWhileTheTapWaits() async {
        let tap = NotificationTap.opening(userInfo: Self.payload(["org": "acme", "team": "app", "request": "r-1"]))
        let order = await Task { @MainActor () -> [String] in
            var steps: [String] = []
            var pending: NotificationTap?
            await NotificationTapDelivery.deliver(tap, open: { pending = $0; steps.append("kept") }, finish: { steps.append("finish") }).value
            steps.append(pending == nil ? "lost" : "still waiting")
            return steps
        }.value
        #expect(order == ["kept", "finish", "still waiting"])
    }

    @Test("a tap the router is told twice leaves the inbox open, and an item that is not on the desk is not kept open")
    func unknownTargetLeavesTheInbox() async {
        let tap = NotificationTap.opening(userInfo: Self.payload(["type": "mystery"]))
        await MainActor.run {
            let router = ShellRouter(standing: .member)
            router.tab = .settings
            router.open(tap.link)
            router.open(tap.link)
            #expect(router.tab == .desk)
            #expect(router.openItemID == nil && router.openConversation == nil && router.deskScope == nil)
        }
    }
}
