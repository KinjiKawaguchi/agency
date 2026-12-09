import AgencyProtocol
import Crypto
import Foundation

/// `testdata/vectors.json`: keys from fixed seeds, and the canonical JSON and signatures of fixed
/// bodies, made by the Rust implementation.
struct Vectors {
    struct Signed {
        let canonical: String
        let signature: Data
        let signer: String
    }

    /// A document signed by the P-256 device: its canonical JSON and the signature.
    struct P256Signed {
        let canonical: String
        let signature: Data
        let signer: String
        let publicKey: String
    }

    /// A value and the exact canonical text it must encode to.
    struct CanonicalCase {
        let name: String
        let value: JSONValue
        let canonical: String
    }

    let accountPublicKey: Data
    let devicePublicKey: Data
    let devicePairingCode: String
    let fingerprint: String
    let envelope: Signed
    let commentEnvelope: Signed
    let prioritizeEnvelope: Signed
    let createTicketEnvelope: Signed
    let message: Signed
    let messageWithReply: Signed
    let messageP256: P256Signed
    let deviceChange: Signed
    /// An add that carries the custody of the device, signed by the device `laptop`.
    let deviceChangeHardware: Signed
    let deviceChangeBrowser: Signed
    let deviceChangeFile: Signed
    let org: Signed
    let canonicalCases: [CanonicalCase]
    let p256: P256Vector
    let deviceChangeSignerKey: String
    let deviceChangeAdd: SignedDeviceChangeVector
    let deviceChangeRemove: SignedDeviceChangeVector
    /// A rename of a device, signed by the P-256 device (`signerKey` above) and by the Ed25519 device `laptop`.
    let deviceChangeRenameP256: SignedDeviceChangeVector
    let deviceChangeRenameEd25519: Signed
    /// The removal of a device listed under a pairing-code id, as the Android app prepares one: signed by the Ed25519 device `laptop` and by a P-256 device.
    let deviceChangeRemoveBareIdEd25519: Signed
    let deviceChangeRemoveBareIdP256: P256Signed

    /// A device change by the P-256 device: its canonical JSON, the signed text, and the signature.
    struct SignedDeviceChangeVector {
        let canonical: String
        let signedText: String
        let signature: Data
        let signer: String
        /// The change as parsed from the canonical text.
        let body: JSONValue
    }

    /// A P-256 device key made from a fixed private scalar, and the Rust side's signature over the comment envelope.
    struct P256Vector {
        let privateKey: Data
        let publicKey: String
        let fingerprint: String
        let pairingCode: String
        let deviceId: String
        let commentSignature: Data
    }

    static let shared = try! Vectors.load()

    static func fileURL(_ path: String, from file: String = #filePath) -> URL {
        // Tests/AgencyProtocolTests/<file>.swift: five levels up is the repository root.
        var url = URL(fileURLWithPath: file)
        for _ in 0..<5 { url.deleteLastPathComponent() }
        return url.appendingPathComponent(path)
    }

    private static func load() throws -> Vectors {
        let root = try JSONParser.parse(Data(contentsOf: fileURL("testdata/vectors.json")))
        func string(_ value: JSONValue?) -> String { value!.text! }
        func signed(_ key: String) -> Signed {
            let fields = root[key]!
            return Signed(
                canonical: string(fields["canonical"]),
                signature: Data(base64Encoded: string(fields["signature"]))!,
                signer: fields["signer"]?.text ?? ""
            )
        }
        let device = root["device"]!
        let cases = root["canonical"]!.items.map {
            CanonicalCase(name: string($0["name"]), value: $0["value"]!, canonical: string($0["canonical"]))
        }
        let p256 = root["p256Device"]!
        let privateHex = string(p256["privateKey"])
        let privateKey = Data(stride(from: 0, to: privateHex.count, by: 2).map {
            UInt8(privateHex[privateHex.index(privateHex.startIndex, offsetBy: $0)...][..<privateHex.index(privateHex.startIndex, offsetBy: $0 + 2)], radix: 16)!
        })
        let changes = root["deviceChangeP256"]!
        func change(_ key: String, in group: JSONValue? = nil) -> SignedDeviceChangeVector {
            let fields = (group ?? changes)[key]!
            let canonical = string(fields["canonical"])
            return SignedDeviceChangeVector(
                canonical: canonical, signedText: string(fields["signedText"]),
                signature: Data(base64Encoded: string(fields["signature"]))!, signer: string(fields["signer"]),
                body: try! JSONParser.parse(Data(canonical.utf8))
            )
        }
        return Vectors(
            accountPublicKey: Data(base64Encoded: string(root["publicKey"]))!,
            devicePublicKey: Data(base64Encoded: string(device["publicKey"]))!,
            devicePairingCode: string(device["pairingCode"]),
            fingerprint: string(root["fingerprint"]),
            envelope: signed("envelope"),
            commentEnvelope: signed("commentEnvelope"),
            prioritizeEnvelope: signed("prioritizeEnvelope"),
            createTicketEnvelope: signed("createTicketEnvelope"),
            message: signed("message"),
            messageWithReply: signed("messageWithReply"),
            messageP256: P256Signed(
                canonical: string(root["messageP256"]!["canonical"]), signature: Data(base64Encoded: string(root["messageP256"]!["signature"]))!,
                signer: string(root["messageP256"]!["signer"]), publicKey: string(root["messageP256"]!["publicKey"])
            ),
            deviceChange: signed("deviceChange"),
            deviceChangeHardware: signed("deviceChangeHardware"),
            deviceChangeBrowser: signed("deviceChangeBrowser"),
            deviceChangeFile: signed("deviceChangeFile"),
            org: signed("org"),
            canonicalCases: cases,
            p256: P256Vector(
                privateKey: privateKey, publicKey: string(p256["publicKey"]), fingerprint: string(p256["fingerprint"]),
                pairingCode: string(p256["pairingCode"]), deviceId: string(p256["deviceId"]),
                commentSignature: Data(base64Encoded: string(p256["commentSignature"]))!
            ),
            deviceChangeSignerKey: string(changes["signerKey"]),
            deviceChangeAdd: change("add"),
            deviceChangeRemove: change("remove"),
            deviceChangeRenameP256: change("p256", in: root["deviceChangeRename"]!),
            deviceChangeRenameEd25519: Signed(
                canonical: string(root["deviceChangeRename"]!["ed25519"]!["canonical"]),
                signature: Data(base64Encoded: string(root["deviceChangeRename"]!["ed25519"]!["signature"]))!,
                signer: string(root["deviceChangeRename"]!["ed25519"]!["signer"])
            ),
            deviceChangeRemoveBareIdEd25519: Signed(
                canonical: string(root["deviceChangeRemove"]!["ed25519"]!["canonical"]),
                signature: Data(base64Encoded: string(root["deviceChangeRemove"]!["ed25519"]!["signature"]))!,
                signer: string(root["deviceChangeRemove"]!["ed25519"]!["signer"])
            ),
            deviceChangeRemoveBareIdP256: P256Signed(
                canonical: string(root["deviceChangeRemove"]!["p256"]!["canonical"]),
                signature: Data(base64Encoded: string(root["deviceChangeRemove"]!["p256"]!["signature"]))!,
                signer: string(root["deviceChangeRemove"]!["p256"]!["signer"]),
                publicKey: string(root["deviceChangeRemove"]!["p256"]!["publicKey"])
            )
        )
    }

    /// Whether `key` made `signature` over the text of `kind` and `canonical`.
    static func verifies(_ key: Data, signature: Data, kind: String, canonical: String) -> Bool {
        guard let publicKey = try? Curve25519.Signing.PublicKey(rawRepresentation: key) else { return false }
        return publicKey.isValidSignature(signature, for: Data("agency/v1/\(kind)\n\(canonical)".utf8))
    }
}
