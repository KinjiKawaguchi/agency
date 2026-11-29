import Foundation

extension DecisionOutbox {
    /// What removing the device `deviceID` asks of the kept decisions: only the ones it signed make its removal wait, since the node refuses
    /// those for good once its key is revoked. A kept decision of another device is not in the way. Kept decisions that cannot be read now are
    /// not known to be none, so they wait every removal.
    public func keptDecisions(signedBy deviceID: String) -> KeptDecisions {
        switch keptDecisions {
        case .unreadable: .unreadable
        case .noneKept: .noneKept
        case .kept: isSigned(by: deviceID) ? .kept : .noneKept
        }
    }
}
