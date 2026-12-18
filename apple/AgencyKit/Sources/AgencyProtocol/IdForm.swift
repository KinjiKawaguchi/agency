/// The node's one rule for an id of an account, an org, a team, a unit or a device (`Id::parse`, `docs/protocol.md`): lowercase letters, digits and hyphens, not starting with a
/// hyphen, at most 40 characters. A hyphen first would be read by a shell program as an option, and anything else would not be an id the node made.
public enum IdForm {
    public static func isValid(_ text: String) -> Bool {
        let scalars = Array(text.unicodeScalars)
        guard (1...40).contains(scalars.count) else { return false }
        func isLowerOrDigit(_ scalar: Unicode.Scalar) -> Bool { (scalar.value >= 0x61 && scalar.value <= 0x7A) || (scalar.value >= 0x30 && scalar.value <= 0x39) }
        return isLowerOrDigit(scalars[0]) && scalars.dropFirst().allSatisfy { isLowerOrDigit($0) || $0 == "-" }
    }
}
