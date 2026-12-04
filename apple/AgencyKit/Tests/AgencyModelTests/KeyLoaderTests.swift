@testable import AgencyModel
import AgencyProtocol
import Foundation
import Testing

private struct Failure: Error, CustomStringConvertible {
    let description: String
}

/// A key store whose answers are scripted, and which counts what is done to it.
private final class ScriptedVault: KeyVault, @unchecked Sendable {
    private let lock = NSLock()
    private var reads: [KeyHandleRead]
    private var opens: [Bool]
    private var _readCount = 0
    private var _createCount = 0
    var createFails = false
    /// When set, `create` throws it instead (a handle stored between the read and the add).
    var createThrows: (any Error)?
    private let signer = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0b, count: 32))

    init(reads: [KeyHandleRead], opens: [Bool] = [true]) {
        self.reads = reads
        self.opens = opens
    }

    var readCount: Int { lock.withLock { _readCount } }
    var createCount: Int { lock.withLock { _createCount } }

    func readHandle(host: String) -> KeyHandleRead {
        lock.withLock {
            _readCount += 1
            return reads.count > 1 ? reads.removeFirst() : reads[0]
        }
    }

    var madeProtection: KeyProtection { .faceIDOrPasscode }

    func open(_ handle: Data, protection: KeyProtection) throws -> any DeviceSigner {
        let works = lock.withLock { opens.count > 1 ? opens.removeFirst() : opens[0] }
        guard works else { throw Failure(description: "the handle does not open") }
        return signer
    }

    func create(host: String) throws -> any DeviceSigner {
        lock.withLock { _createCount += 1 }
        if let createThrows { throw createThrows }
        if createFails { throw Failure(description: "no Secure Enclave") }
        return signer
    }
}

/// Where the key last used is noted, kept in memory.
private final class MemoryNotes: KeyNoteStorage, @unchecked Sendable {
    private let lock = NSLock()
    private var note: String?
    init(_ note: String? = nil) { self.note = note }
    var current: String? { lock.withLock { note } }
    func read(host: String) -> String? { lock.withLock { note } }
    func write(_ publicKey: String, host: String) { lock.withLock { note = publicKey } }
    func forget(host: String) { lock.withLock { note = nil } }
}

private final class Log: @unchecked Sendable {
    private let lock = NSLock()
    private var _lines: [String] = []
    private var _pauses = 0
    var lines: [String] { lock.withLock { _lines } }
    var pauses: Int { lock.withLock { _pauses } }
    func add(_ line: String) { lock.withLock { _lines.append(line) } }
    func paused() { lock.withLock { _pauses += 1 } }
}

@Suite("KeyLoader")
struct KeyLoaderTests {
    private let handle = Data([1, 2, 3])
    private let transient = KeyHandleRead.failed(reason: "the phone is locked", isTransient: true)

    private func load(_ vault: ScriptedVault, attempts: Int = 3, log: Log = Log()) async -> KeyLoad {
        await KeyLoader(vault: vault, attempts: attempts, pause: { log.paused() }, record: { log.add($0) }).load(host: "node.example")
    }

    private let key = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0b, count: 32)).publicKey

    private func load(_ vault: ScriptedVault, notes: MemoryNotes) async -> KeyLoad {
        await KeyLoader(vault: vault, pause: {}, notes: notes).load(host: "node.example")
    }

    private func isReady(_ load: KeyLoad) -> Bool {
        if case .ready = load { true } else { false }
    }

    @Test("a stored key that opens is the key, and nothing is made")
    func stored() async {
        let vault = ScriptedVault(reads: [.found(handle, .faceID)])
        #expect(isReady(await load(vault)) && vault.createCount == 0 && vault.readCount == 1)
    }

    @Test("the words follow the key that is used: a stored key keeps what it was made with, and a new one takes what a key made now asks")
    func protectionFollowsTheKey() async {
        guard case .ready(_, let kept) = await load(ScriptedVault(reads: [.found(handle, .faceID)])) else { Issue.record("should be ready"); return }
        #expect(kept == .faceID)
        guard case .ready(_, let made) = await load(ScriptedVault(reads: [.notFound])) else { Issue.record("should be ready"); return }
        #expect(made == .faceIDOrPasscode)
    }

    @Test("a key that takes the passcode is noted when it is in use or made, and one made to take the biometry alone is not")
    func noteIsOfTheKeyThatGoesWithThePasscode() async {
        let made = MemoryNotes()
        _ = await load(ScriptedVault(reads: [.notFound]), notes: made)
        #expect(made.current == key.string, "a key made now takes the passcode")
        let stored = MemoryNotes()
        _ = await load(ScriptedVault(reads: [.found(handle, .touchIDOrPasscode)]), notes: stored)
        #expect(stored.current == key.string)
        let earlier = MemoryNotes()
        _ = await load(ScriptedVault(reads: [.found(handle, .faceID)]), notes: earlier)
        #expect(earlier.current == nil, "that key survives the passcode's removal, so there is nothing to tell apart")
    }

    @Test("a key that was in use and is gone from the Keychain is told, with the code of the one the node still lists, and none is made by itself")
    func goneKeyIsNotMadeAgain() async {
        let vault = ScriptedVault(reads: [.notFound])
        guard case .gone(let gone) = await load(vault, notes: MemoryNotes(key.string)) else { Issue.record("should be gone"); return }
        #expect(gone.previousCode == key.fingerprint.pairingCode)
        #expect(vault.createCount == 0, "a new key is a new device to the node: the person chooses it")
    }

    @Test("with no note, or a note that is no key, a missing key is a first launch, and one is made")
    func noNoteIsAFirstLaunch() async {
        for note in [nil, "not a key"] {
            let vault = ScriptedVault(reads: [.notFound])
            #expect(isReady(await load(vault, notes: MemoryNotes(note))) && vault.createCount == 1, "note: \(note ?? "none")")
        }
    }

    @Test("a note that was forgotten, as the person's choice of a new key does, lets one be made")
    func forgottenNote() async {
        let notes = MemoryNotes(key.string)
        notes.forget(host: "node.example")
        let vault = ScriptedVault(reads: [.notFound])
        #expect(isReady(await load(vault, notes: notes)) && vault.createCount == 1)
    }

    @Test("a key is made only when there is none stored")
    func firstLaunch() async {
        let vault = ScriptedVault(reads: [.notFound])
        #expect(isReady(await load(vault)) && vault.createCount == 1)
    }

    @Test("when a key cannot be made it is said, and the desk can only be read")
    func cannotMake() async {
        let vault = ScriptedVault(reads: [.notFound])
        vault.createFails = true
        let log = Log()
        guard case .cannotMake(let reason) = await load(vault, log: log) else { Issue.record("should be cannotMake"); return }
        #expect(reason == "no Secure Enclave" && log.lines == ["The device key could not be made: no Secure Enclave"])
    }

    @Test("a read that fails for a reason that may pass is tried again, and a key that then reads is the key: nothing is made")
    func transientThenReads() async {
        let vault = ScriptedVault(reads: [transient, transient, .found(handle, .faceID)])
        let log = Log()
        #expect(isReady(await load(vault, log: log)) && vault.createCount == 0 && vault.readCount == 3 && log.pauses == 2)
    }

    @Test("a read that keeps failing is reported with its reason and written to the log, and no key is made or replaced")
    func transientForever() async {
        let vault = ScriptedVault(reads: [transient])
        let log = Log()
        guard case .unusable(let problem) = await load(vault, log: log) else { Issue.record("should be unusable"); return }
        #expect(problem == KeyProblem(reason: "the phone is locked", isTransient: true))
        #expect(vault.createCount == 0 && vault.readCount == 3, "tried the number of times asked, and no more")
        #expect(log.lines == ["The device key is stored and cannot be used: the phone is locked"])
    }

    @Test("a refusal that will not pass is reported at once, and no key is made")
    func refused() async {
        let vault = ScriptedVault(reads: [.failed(reason: "authentication failed", isTransient: false)])
        guard case .unusable(let problem) = await load(vault) else { Issue.record("should be unusable"); return }
        #expect(!problem.isTransient && vault.readCount == 1 && vault.createCount == 0)
    }

    @Test("a handle that is stored and does not open is not a missing key: it is tried again, then reported, and never replaced")
    func doesNotOpen() async {
        let always = ScriptedVault(reads: [.found(handle, .faceID)], opens: [false])
        guard case .unusable(let problem) = await load(always) else { Issue.record("should be unusable"); return }
        #expect(problem.reason == "the handle does not open" && always.createCount == 0 && always.readCount == 3)
        let once = ScriptedVault(reads: [.found(handle, .faceID)], opens: [false, true])
        #expect(isReady(await load(once)) && once.createCount == 0)
    }

    @Test("a handle stored between the read and the add is read, not replaced and not reported as a key that could not be made")
    func storedMeanwhile() async {
        let vault = ScriptedVault(reads: [.notFound, .found(handle, .faceID)])
        vault.createThrows = KeyCreateError.alreadyStored
        let log = Log()
        #expect(isReady(await load(vault, log: log)) && vault.createCount == 1 && vault.readCount == 2 && log.lines.isEmpty)
    }

    @Test("a handle that is said to be stored and is then not found is reported, and no second key is made")
    func storedThenGone() async {
        let vault = ScriptedVault(reads: [.notFound])
        vault.createThrows = KeyCreateError.alreadyStored
        guard case .unusable(let problem) = await load(vault) else { Issue.record("should be unusable"); return }
        #expect(vault.createCount == 1, "one try to make a key, and no more")
        #expect(problem.reason == Ja.Failure.keyWentMissing, "the card says why in Japanese")
    }

    @Test("a single attempt is the least there is")
    func attempts() async {
        let vault = ScriptedVault(reads: [transient])
        _ = await load(vault, attempts: 0)
        #expect(vault.readCount == 1)
    }

    @Test("the Keychain's own statuses that pass are the locked phone and a store that is busy, and no other")
    func statuses() async {
        for status: Int32 in [-25308, -25291, -67585, -36, -108, -49] { #expect(KeychainFailure.isTransient(status: status), "\(status)") }
        for status: Int32 in [-25300 /* not found */, -25293 /* auth failed */, -25299 /* duplicate */, -34018 /* missing entitlement */, -50] {
            #expect(!KeychainFailure.isTransient(status: status), "\(status)")
        }
    }
}
