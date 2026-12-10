import AgencyProtocol

/// Why a node could not read another node, as a code of the closed list in `docs/protocol.md` ("Reason codes"). A node writes it next to the sentence it wrote about the same
/// failure; the app says a code it knows in its own words (`Ja.ReasonCode`) and draws none of the node's text then. A code this app does not know, which a newer node writes, is `unknown`.
public enum ReasonCode: String, OpenWireEnum, CaseIterable {
    case couldNotReach, refused, notServed, badAnswer, notAsked, unknown
}
