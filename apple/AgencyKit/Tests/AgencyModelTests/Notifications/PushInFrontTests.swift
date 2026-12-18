import Foundation
import Testing

@testable import AgencyKit
@testable import AgencyModel

/// A push that arrives while the app is in front is one banner when the app's own news banner says the same event: the system's banner is left out for those, and only those.
@Suite("A push in front of the app and the news banner")
struct PushInFrontTests {
    private func payload(_ keys: [String: Any]) -> [AnyHashable: Any] { ["aps": ["alert": "x"], "agency": keys] }

    private static let said: [(keys: [String: String], kind: EventKind)] = [
        (["org": "acme", "team": "app", "request": "r-1"], .request),
        (["type": "device"], .device),
        (["type": "decision", "org": "acme", "team": "app", "id": "dc-1"], .decision),
    ]

    @Test("a request, a device and a decision are the kinds the news banner says", arguments: said)
    func kinds(item: (keys: [String: String], kind: EventKind)) {
        #expect(PushInFront.newsKind(of: payload(item.keys)) == item.kind)
    }

    @Test("a push of any other kind, and one this app cannot place, has no news banner of its own")
    func others() {
        let others: [[String: String]] = [
            ["type": "recovery", "org": "acme"], ["type": "root", "org": "acme"], ["type": "teamNode", "org": "acme"], ["type": "unit", "org": "acme"],
            ["type": "rule", "org": "acme", "unit": "web"], ["type": "reply", "org": "acme", "team": "app", "talkWith": "reviewer"], ["type": "reply"],
        ]
        for keys in others { #expect(PushInFront.newsKind(of: payload(keys)) == nil, "\(keys)") }
        #expect(PushInFront.newsKind(of: ["aps": ["alert": "x"]]) == nil)
    }

    @Test("the system's banner is left out only for a kind whose own banner is shown")
    func decision() {
        let all = Set(EventKind.allCases)
        for kind in [EventKind.request, .device, .decision] {
            #expect(!PushInFront.showsSystemBanner(kind: kind, newsKinds: all), "\(kind): one banner")
            #expect(PushInFront.showsSystemBanner(kind: kind, newsKinds: all.subtracting([kind])), "\(kind): its own banner is off or the screen shows it, so the system's stays")
            #expect(PushInFront.showsSystemBanner(kind: kind, newsKinds: []), "\(kind): before the app has a session the system's banner is the one")
        }
        #expect(PushInFront.showsSystemBanner(kind: nil, newsKinds: all), "a push with no banner of the app's own is shown by the system")
    }
}
