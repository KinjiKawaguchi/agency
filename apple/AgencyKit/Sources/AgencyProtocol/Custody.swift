import Foundation

/// Where a device's key is kept, as the device that asked to be added says it and as the approving device signs it into the change
/// (`docs/protocol.md`, "Key custody"). A word this app does not know is `unknown`: it is read, and it is never signed.
public enum Custody: String, OpenWireEnum {
    /// A key the platform's hardware keeps and never gives out: the Secure Enclave of the iPhone and the Mac app.
    case hardware
    /// A non-extractable key of a browser.
    case browser
    /// A key in a file: the CLI device.
    case file
    case unknown

    /// How well the key is kept: hardware above a browser above a file (`docs/protocol.md`, "Key custody"). A word this app does not know has no
    /// rank: it is never signed.
    public var rank: Int? {
        switch self {
        case .hardware: 2
        case .browser: 1
        case .file: 0
        case .unknown: nil
        }
    }
}
