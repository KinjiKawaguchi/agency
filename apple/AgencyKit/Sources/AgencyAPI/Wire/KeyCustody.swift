import Foundation

/// Where a device keeps its key, as a team's node orders them: `hardware` above `browser` above `file` (docs/protocol.md, "Key custody").
public enum KeyCustody: String, Sendable, Equatable, Hashable, CaseIterable {
    case hardware, browser, file
}
