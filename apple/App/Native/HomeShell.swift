import AgencyKit
import AgencyModel
import SwiftUI
import UIKit

/// The app for one home node on the iPhone and the iPad: a tab for each screen.
struct HomeShell: View {
    @State private var model: ShellModel

    init(homeNode: HomeNodeURL, push: PushCoordinator, nodes: any HomeNodeSwitching) {
        _model = State(initialValue: ShellModel(homeNode: homeNode, push: push, deviceLabel: Ja.Device.label(isPad: UIDevice.current.userInterfaceIdiom == .pad), nodes: nodes))
    }

    var body: some View {
        Group {
            if let session = model.session {
                TabView(selection: Bindable(model.router).tab) {
                    ForEach(model.router.availableTabs, id: \.self) { tab in
                        ShellScreen(tab: tab, model: model, session: session)
                            .tabItem { Label(tab.title, systemImage: tab.symbol) }
                            .tag(tab)
                    }
                }
            } else {
                ProgressView()
            }
        }
        .shellChrome(model)
    }
}
