import AgencyModel
import LocalAuthentication

extension Biometry {
    /// What this device confirms with. The kind of biometry is known to a context only after it has been asked whether it can evaluate, which
    /// confirms nothing: this context is never used to confirm, and is not kept (`SignatureSheetGuardTests`).
    static var device: Biometry {
        let context = LAContext()
        _ = context.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: nil)
        switch context.biometryType {
        case .faceID: return .faceID
        case .touchID: return .touchID
        default: return .none
        }
    }
}

extension KeyProtection {
    /// How a key made on this platform asks the person to confirm each signature.
    static var platform: KeyProtection {
        #if os(macOS)
        .touchIDOrPassword
        #else
        .of(.passcode, biometry: .device)
        #endif
    }
}
