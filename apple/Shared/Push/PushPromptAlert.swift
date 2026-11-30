import AgencyModel
import SwiftUI

extension View {
    /// The one-line explanation before the system asks for permission to notify (see `PushPromptPolicy`).
    func pushPrompt(_ push: PushCoordinator) -> some View {
        modifier(PushPromptAlert(push: push))
    }
}

private struct PushPromptAlert: ViewModifier {
    @Bindable var push: PushCoordinator

    func body(content: Content) -> some View {
        content.alert(Ja.PushPrompt.title, isPresented: $push.isShowingPrompt) {
            Button(Ja.PushPrompt.turnOn) { push.acceptPrompt() }
            Button(Ja.PushPrompt.notNow, role: .cancel) { push.deferPrompt() }
        } message: {
            Text(Ja.PushPrompt.message)
        }
    }
}
