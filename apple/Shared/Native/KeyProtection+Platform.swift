import AgencyModel

extension KeyProtection {
    /// How a key made on this platform asks the person to confirm each signature.
    static var platform: KeyProtection {
        #if os(macOS)
        .touchIDOrPassword
        #else
        .faceIDOrPasscode
        #endif
    }
}
