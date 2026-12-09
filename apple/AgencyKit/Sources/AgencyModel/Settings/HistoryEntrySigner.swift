import AgencyAPI

extension HistoryEntry {
    /// The node's line for whose key signed this version, for a version whose signature is valid; a version whose signature is not valid, or was not checked, names no signer, since
    /// the line is what the signature vouches for. A valid signature of an agent's key and of the root's look alike without it.
    public var validSigner: String? { signature == .valid ? signedBy : nil }
}
