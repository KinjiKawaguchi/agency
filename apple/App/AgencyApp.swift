import AgencyKit
import AgencyWidget
import SwiftUI

@main
struct AgencyApp: App {
    @UIApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate
    @State private var store = HomeNodeStore(badges: BadgeKeeper())

    var body: some Scene {
        WindowGroup {
            RootView(store: store, push: appDelegate.push)
                // A widget's tap: it opens the request it names, or the inbox, as a tapped notification does.
                .onOpenURL { url in
                    if let link = WidgetLink.request(from: url) { appDelegate.push.open(NotificationTap(link: .request(link), node: nil)) }
                    if WidgetLink.opensInbox(url) { appDelegate.push.open(NotificationTap(link: .inbox, node: nil)) }
                }
        }
    }
}
