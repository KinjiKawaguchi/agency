#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

extension HapticKind {
    var system: SensoryFeedback {
        switch self {
        case .selection: .selection
        case .success: .success
        case .error: .error
        case .start: .start
        case .stop: .stop
        }
    }
}

extension View {
    /// A haptic at the moment the state that the screen draws changes (`HapticMoment` says which, and whether): on the same frame as the change, never for a press alone.
    func haptic<Trigger: Equatable>(trigger: Trigger, _ moment: @escaping (Trigger, Trigger) -> HapticKind?) -> some View {
        sensoryFeedback(trigger: trigger) { old, new in moment(old, new)?.system }
    }
}
#endif
