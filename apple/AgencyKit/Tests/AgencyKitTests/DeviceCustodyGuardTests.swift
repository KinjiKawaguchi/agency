import Foundation
import Testing

/// The apps' keys are made only in the Secure Enclave, so the app says `hardware` when it asks to be added (agency#853). `hardware` can be made only from a
/// key of the Secure Enclave (`DeviceKeyCustody.hardware(of:)`, agency#1040), which the compiler holds to: no other signer and no literal can claim it, and the
/// test seam that makes any claim is `package` access, which the app's targets cannot call. What is left is in the app target, where no test reaches it, so the
/// source is read here: that the pairing is made with the signer's claim, that the claim is of the key that signs, that the seam stays `package` and is not
/// used by the package, and that no source imports with `@testable`.
@Suite("The app says hardware when it asks to be added")
struct DeviceCustodyGuardTests {
    private static func root(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    /// The source without its comment lines.
    static func code(of text: String) -> String {
        text.split(separator: "\n", omittingEmptySubsequences: false)
            .filter { !$0.trimmingCharacters(in: .whitespaces).hasPrefix("//") }.joined(separator: "\n")
    }

    @Test("the pairing store of the app is made with the claim its signer says, with the key the signer signs with")
    func wired() throws {
        let text = try String(contentsOf: Self.root().appendingPathComponent("Shared/Native/NativeSession.swift"), encoding: .utf8)
        let code = Self.code(of: text)
        #expect(code.contains("PairingStore(client: client, key: $0.publicKey, label: deviceLabel, custody: $0.custody)"))
    }

    private static let enclave = "Shared/Native/SecureEnclaveSigner.swift"

    /// What the compiler does not guarantee about the enclave's claim: that it is made from the key the signer signs with. A signer that holds an enclave key
    /// and signs with another would still say `hardware`, and a claim is of one key (`covers`), so the public key and the claim have to come from the same one.
    private static let enclaveInit = "init(handle: Data, protection: KeyProtection) throws { let key = try SecureEnclave.P256.Signing.PrivateKey(dataRepresentation: handle) self.handle = handle self.protection = protection publicKey = try DevicePublicKey(p256X963: key.publicKey.x963Representation) custody = .hardware(of: key) }"

    @Test("the Secure Enclave's signer makes its claim and its public key from the same key, and makes the claim once")
    func claimIsOfTheSigningKey() throws {
        let sources = SignatureSheetGuardTests.sources()
        let enclaveCode = try #require(sources.first { $0.path == Self.enclave }?.code)
        #expect(enclaveCode.contains(Self.enclaveInit))
        #expect(enclaveCode.components(separatedBy: ".hardware(of:").count == 2, "one claim, made in the initializer")
    }

    /// The seam that lets tests make any claim is `package` access: a target outside the package, which is every target of the app (`Shared`, `App`, `Mac`,
    /// `Widgets`, `NotificationService`), cannot call it, and the compiler holds to that. What the compiler does not hold to is a source of the package itself:
    /// `AgencyModel` and `AgencyUI` may call it as the tests do, and it could be made `public`. So the word is looked for in the package's sources, outside the
    /// file that declares it, whatever is written around it (a space before the parenthesis, a reference to the function, called later), and the declaration is
    /// pinned as `package`. The seam always names a key, so even a call could not make a claim of `hardware` that covers every key.
    private static let seamWord = "claiming"
    private static let seamFile = "AgencyKit/Sources/AgencyProtocol/DeviceKeyCustody.swift"
    private static let packageSources = "AgencyKit/Sources/"
    private static let seamDeclaration = "package static func claiming(_ word: Custody, of key: DevicePublicKey) -> DeviceKeyCustody"

    static func seamUsers(in sources: [(path: String, code: String)]) -> [String] {
        sources.filter { $0.path.hasPrefix(packageSources) && $0.path != seamFile && $0.code.contains(seamWord) }.map(\.path)
    }

    /// Sources that read what is internal to a module: an app is built without it, and a test of the app's code reaches only what the app shows.
    static func testableUsers(in sources: [(path: String, code: String)]) -> [String] {
        sources.filter { $0.code.contains("@testable import") }.map(\.path)
    }

    @Test("the test seam is declared `package`, and no other source of the package uses it")
    func seamIsThePackages() {
        let sources = SignatureSheetGuardTests.sources()
        let declaring = sources.first { $0.path == Self.seamFile }?.code ?? ""
        #expect(declaring.contains(Self.seamDeclaration), "the seam is `package` (a `public` one would compile, and the app could call it)")
        #expect(!declaring.contains("_spi"), "it is no SPI, which any source may import")
        #expect(Self.seamUsers(in: sources).isEmpty, Comment(rawValue: "a source of the package uses the test seam: \(Self.seamUsers(in: sources))"))
    }

    /// What would open a `package` function to the app without a line of Swift: building an app target under the package's name (`-package-name`, which is also
    /// what `SWIFT_PACKAGE_NAME` sets), or flags the package itself adds (`unsafeFlags`). None is set; the compiler cannot say when one is.
    private static let packageNameSettings = ["-package-name", "SWIFT_PACKAGE_NAME", "unsafeFlags"]

    /// The files of the apple directory that say how a target is built, with their comment lines left out.
    static func buildSettingFiles() -> [(path: String, text: String)] {
        let base = root()
        guard let files = FileManager.default.enumerator(at: base, includingPropertiesForKeys: nil) else { return [] }
        return files.compactMap { $0 as? URL }.filter { url in
            !url.path.contains("/.build/")
                && (["project.yml", "Package.swift"].contains(url.lastPathComponent) || url.pathExtension == "xcconfig" || url.lastPathComponent.hasSuffix(".xcconfig.example"))
        }.compactMap { url in
            (try? String(contentsOf: url, encoding: .utf8)).map { (url.path.replacingOccurrences(of: base.path + "/", with: ""), withoutComments($0)) }
        }
    }

    private static func withoutComments(_ text: String) -> String {
        text.split(separator: "\n", omittingEmptySubsequences: false)
            .filter { let line = $0.trimmingCharacters(in: .whitespaces); return !line.hasPrefix("//") && !line.hasPrefix("#") }.joined(separator: "\n")
    }

    static func packageNameUsers(in files: [(path: String, text: String)]) -> [String] {
        files.filter { file in packageNameSettings.contains { file.text.contains($0) } }.map(\.path)
    }

    @Test("no build setting of the app, and no flag of the package, builds a target under the package's name")
    func noPackageNameSettings() {
        let files = Self.buildSettingFiles()
        let paths = Set(files.map(\.path))
        #expect(paths.isSuperset(of: ["project.yml", "Config/Shared.xcconfig", "AgencyKit/Package.swift"]), "the scan reads the files that say how a target is built: \(paths.sorted())")
        #expect(Self.packageNameUsers(in: files).isEmpty, Comment(rawValue: "a build setting names the package for an app target: \(Self.packageNameUsers(in: files))"))
    }

    @Test("the scan of the build settings sees each way to build a target under the package's name, and not a comment")
    func packageNameScanSees() {
        func clean(_ text: String) -> String { Self.withoutComments(text) }
        #expect(Self.packageNameUsers(in: [("project.yml", clean("settings:\n  base:\n    OTHER_SWIFT_FLAGS: -package-name AgencyKit"))]) == ["project.yml"])
        #expect(Self.packageNameUsers(in: [("Config/Shared.xcconfig", clean("OTHER_SWIFT_FLAGS = $(inherited) -package-name AgencyKit"))]) == ["Config/Shared.xcconfig"])
        #expect(Self.packageNameUsers(in: [("Config/Shared.xcconfig", clean("SWIFT_PACKAGE_NAME = AgencyKit"))]) == ["Config/Shared.xcconfig"])
        #expect(Self.packageNameUsers(in: [("AgencyKit/Package.swift", clean("swiftSettings: [.unsafeFlags([\"-enable-experimental-feature\", \"X\"])]"))]) == ["AgencyKit/Package.swift"], "any unsafe flag of the package")
        #expect(Self.packageNameUsers(in: [("Config/Shared.xcconfig", clean("// SWIFT_PACKAGE_NAME = AgencyKit"))]).isEmpty)
        #expect(Self.packageNameUsers(in: [("project.yml", clean("# OTHER_SWIFT_FLAGS: -package-name AgencyKit\nname: Agency"))]).isEmpty)
    }

    @Test("no source of the app or the package imports a module with `@testable`")
    func noTestableInTheApp() {
        let sources = SignatureSheetGuardTests.sources()
        #expect(sources.count > 50, "the scan reads the sources")
        #expect(Self.testableUsers(in: sources).isEmpty, Comment(rawValue: "a source imports with @testable: \(Self.testableUsers(in: sources))"))
    }

    @Test("the scans see a call of the seam from the package in any spelling, and @testable, and not a comment, the declaring file or the app's targets (the compiler's)")
    func scansSee() {
        func code(_ text: String) -> String { TicketsScreenGuardTests.code(text) }
        let inside = "AgencyKit/Sources/AgencyModel/Other.swift"
        #expect(Self.seamUsers(in: [(inside, code("struct S: DeviceSigner { var custody: DeviceKeyCustody { .claiming(.hardware, of: publicKey) } }"))]) == [inside])
        #expect(Self.seamUsers(in: [(inside, code("extension DeviceKeyCustody { static var any: Self { claiming(.hardware, of: key) } }"))]) == [inside], "a call without the dot")
        #expect(Self.seamUsers(in: [(inside, code("let made = DeviceKeyCustody.claiming (.hardware, of: key)"))]) == [inside], "a space before the parenthesis")
        #expect(Self.seamUsers(in: [(inside, code("let make = DeviceKeyCustody.claiming\nlet claim = make(.hardware, key)"))]) == [inside], "a reference to the function, called later")
        #expect(Self.seamUsers(in: [("AgencyKit/Sources/AgencyProtocol/Other.swift", code("let a = DeviceKeyCustody.claiming(.file, of: key)"))]) == ["AgencyKit/Sources/AgencyProtocol/Other.swift"], "inside the declaring module too")
        #expect(Self.seamUsers(in: [(Self.seamFile, code("package static func claiming(_ word: Custody, of key: DevicePublicKey)"))]).isEmpty, "the declaring file")
        #expect(Self.seamUsers(in: [(inside, code("// .claiming(.hardware, of: key)"))]).isEmpty, "a comment")
        #expect(Self.seamUsers(in: [("Shared/Other.swift", code("let a = DeviceKeyCustody.claiming(.hardware, of: key)"))]).isEmpty, "a target of the app is the compiler's: it does not see the symbol")
        #expect(Self.testableUsers(in: [("Shared/Other.swift", code("@testable import AgencyModel"))]) == ["Shared/Other.swift"])
        #expect(Self.testableUsers(in: [("Shared/Other.swift", code("// @testable import AgencyModel\nimport AgencyModel"))]).isEmpty)
    }

    @Test("the only signer the app makes is the Secure Enclave's, so that `hardware` is true")
    func onlyTheEnclave() throws {
        let vault = try String(contentsOf: Self.root().appendingPathComponent("Shared/Native/SecureEnclaveVault.swift"), encoding: .utf8)
        let signer = try String(contentsOf: Self.root().appendingPathComponent("Shared/Native/SecureEnclaveSigner.swift"), encoding: .utf8)
        #expect(Self.code(of: signer).contains("guard SecureEnclave.isAvailable else { throw SecureEnclaveError.unavailable }"), "a key is made only where the enclave is")
        #expect(!Self.code(of: vault).contains("SoftwareP256Signer"), "the app's vault has no software key to fall back to")
    }

    @Test("the request card says what the device claims of its key beside the pairing code")
    func claimIsShown() throws {
        let card = try String(contentsOf: Self.root().appendingPathComponent("AgencyKit/Sources/AgencyUI/Devices/DevicesContent.swift"), encoding: .utf8)
        let code = Self.code(of: card)
        let codeLine = try #require(code.range(of: "CodeView(code: request.pairingCode, caption: Ja.Devices.codeOf(request.label))"))
        let claimLine = try #require(code.range(of: "Text(request.custodyClaim)"))
        #expect(claimLine.lowerBound > codeLine.lowerBound, "the claim comes after the code, in the card of a request")
        let compare = try #require(code.range(of: "Text(Ja.Devices.compare)"))
        #expect(claimLine.lowerBound < compare.lowerBound, "and before the sentence that says to compare the codes")
        let viaLine = try #require(code.range(of: "Text(request.viaWords)"))
        #expect(viaLine.lowerBound > claimLine.lowerBound && viaLine.lowerBound < compare.lowerBound, "how it arrived is said with the claim, before the codes are compared")
    }
}
