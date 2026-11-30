import Foundation
import Testing

/// Voice input only writes the draft (agency#839). The model's rules are tested in `AgencyModel`; what is left is in files that no test compiles (the
/// recognizer and the project's settings in the app target) or is a property of the sources as a whole (nothing in them reads the words as a command), so the
/// source is read here, as `TicketsScreenGuardTests` does.
@Suite("Voice input writes the draft and nothing else")
struct VoiceGuardTests {
    private static func rootURL(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    private static func read(_ path: String) throws -> String { try String(contentsOf: rootURL().appendingPathComponent(path), encoding: .utf8) }

    private static func code(_ path: String) throws -> String { TicketsScreenGuardTests.code(try read(path)) }

    /// What the files of voice are given a name for in the code: the voice has the way to write a draft and to ask if it may listen, and none to sign, keep or send.
    static let sendingWords = ["send", "sign", "keep", "outbox", "Outbox", "ConversationStore", "DeviceMessageSigner", "submit", "flush", "willSign"]

    /// The words of `sendingWords` that a source of voice holds, a comment left out.
    static func sendingWordsIn(_ code: String) -> [String] { sendingWords.filter { code.contains($0) } }

    private static let voiceSources = [
        "AgencyKit/Sources/AgencyModel/Talk/Voice/SpeechInput.swift",
        "AgencyKit/Sources/AgencyModel/Talk/Voice/SpeechPreferences.swift",
        "AgencyKit/Sources/AgencyModel/Talk/Voice/VoiceInputStore.swift",
        "AgencyKit/Sources/AgencyUI/Talk/VoiceControls.swift",
        "Shared/Native/PlatformSpeechInput.swift",
        "Shared/Native/SpeechPreferencesDefaults.swift",
    ]

    @Test("no source of voice can sign, keep or send: recognition writes the draft through one closure and that is all")
    func voiceCannotSend() throws {
        for path in Self.voiceSources {
            let found = Self.sendingWordsIn(try Self.code(path))
            #expect(found.isEmpty, Comment(rawValue: "\(path) holds \(found)"))
        }
        let store = try Self.code(Self.voiceSources[2])
        #expect(store.contains("write: @escaping @MainActor (_ words: String, _ separator: String) -> Void"), "the one way voice has to write")
    }

    @Test("the scan of the sources of voice sees a send added to them, and not one in a comment")
    func sendScanSees() {
        func code(_ text: String) -> String { TicketsScreenGuardTests.code(text) }
        #expect(Self.sendingWordsIn(code("private func handle(_ e: SpeechEvent) { await conversation.send() }")) == ["send"])
        #expect(Self.sendingWordsIn(code("try outbox.keep(message)")).contains("keep"))
        #expect(Self.sendingWordsIn(code("let signed = try await signer.sign(draft)")).contains("sign"))
        #expect(Self.sendingWordsIn(code("// it never calls send, sign or keep")).isEmpty)
    }

    @Test("the composer is the one that sends: the conversation tells voice to let go before the words are read, and the screen joins the two")
    func wiring() throws {
        let screen = try Self.code("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift")
        #expect(screen.contains("conversation.willSign = { voice?.stopForSending() }"), "sending stops listening first")
        #expect(screen.contains("write: { [weak conversation] words, separator in conversation?.appendDictated(words, separator: separator) }"), "what is heard goes into the draft")
        #expect(screen.contains("canListen: { [weak conversation] in conversation?.isSigning == false }"), "not while a message is being signed")
        let composer = try Self.code("AgencyKit/Sources/AgencyUI/Talk/Composer.swift")
        #expect(composer.contains("if let voice { VoiceControls(voice: voice) }"), "the button is the composer's")
        let store = try Self.code("AgencyKit/Sources/AgencyModel/Talk/ConversationStore.swift")
        #expect(store.contains("willSign?() sendFailure = nil"), "voice lets go before the words are read to be signed")
        let controls = try Self.code("AgencyKit/Sources/AgencyUI/Talk/VoiceControls.swift")
        #expect(controls.contains(".onDisappear { voice.leave() }") && controls.contains("if phase != .active { voice.leave() }"), "it stops when the page goes, and when the app is not the one in front")
    }

    @Test("the recognizer is on the device where the language allows, goes off it only with the owner's word, and lets the audio go")
    func recognizer() throws {
        let code = try Self.code("Shared/Native/PlatformSpeechInput.swift")
        for (line, why) in [
            ("request.requiresOnDeviceRecognition = onDevice", "a language that can be recognized on the device is, whatever the owner accepted"),
            ("guard onDevice || mayUseServers else", "no silent fallback to the servers"),
            ("setCategory(.record, mode: .measurement, options: .duckOthers)", "the audio session records and is no more"),
            ("setActive(false, options: .notifyOthersOnDeactivation)", "the audio session is let go"),
            ("engine.stop() engine.inputNode.removeTap(onBus: 0)", "the engine stops at stop"),
            ("request?.endAudio()", "the recognizer is told the audio is over"),
            ("AVAudioSession.interruptionNotification", "an interruption ends the run"),
        ] {
            #expect(code.contains(line), Comment(rawValue: "\(line): \(why)"))
        }
    }

    @Test("the recognizer keeps no recording and puts no audio or words in a file, a log, a report or the defaults")
    func keepsNothing() throws {
        let forbidden = ["AVAudioFile", "AVAssetWriter", "print(", "NSLog", "os_log", "Logger", "OSLog", "FileHandle", ".write(to", "UserDefaults", "Keychain", "Telemetry", "SFSpeechURLRecognitionRequest"]
        for path in ["Shared/Native/PlatformSpeechInput.swift", "AgencyKit/Sources/AgencyModel/Talk/Voice/VoiceInputStore.swift", "AgencyKit/Sources/AgencyUI/Talk/VoiceControls.swift"] {
            let code = try Self.code(path)
            let found = forbidden.filter { code.contains($0) }
            #expect(found.isEmpty, Comment(rawValue: "\(path) holds \(found)"))
        }
        let preferences = try Self.code("Shared/Native/SpeechPreferencesDefaults.swift")
        #expect(!preferences.contains("transcript") && !preferences.contains("audio"), "the choices of the owner are the language and the servers, and nothing heard")
    }

    @Test("the project asks for the microphone and the speech recognition with words that are true, in both apps, in Japanese and in English, and the Mac gets only the audio input")
    func consent() throws {
        let project = try Self.code("project.yml")
        #expect(project.components(separatedBy: "NSMicrophoneUsageDescription:").count == 3, "the iPhone's and the Mac's")
        #expect(project.components(separatedBy: "NSSpeechRecognitionUsageDescription:").count == 3)
        #expect(project.components(separatedBy: "com.apple.security.device.audio-input: true").count == 2, "the Mac's entitlement, once")
        #expect(project.components(separatedBy: "Agency は音声を保存も送信もしません").count == 5, "each of the four says that Agency keeps and sends no audio")
        #expect(project.components(separatedBy: "音声が Apple のサーバーに送られます").count == 3, "and each of the two of recognition says that Apple's servers may be asked, after the owner confirms")
        for language in ["en", "ja"] {
            let strings = try Self.code("Shared/\(language).lproj/InfoPlist.strings")
            #expect(strings.contains("\"NSMicrophoneUsageDescription\" =") && strings.contains("\"NSSpeechRecognitionUsageDescription\" ="), Comment(rawValue: "\(language) has both"))
        }
        let english = try Self.code("Shared/en.lproj/InfoPlist.strings")
        #expect(english.contains("Agency does not keep or send the audio") && english.contains("sent to Apple's servers, after you confirm"))
        #expect(!project.contains("com.apple.security.personal-information") && !project.contains("device.camera") && !project.contains("device.bluetooth"), "no more of the sandbox than the audio input")
    }

    @Test("nothing listens for the screen to be locked or the app to be away: no audio background mode, and nothing that could send from a lock screen")
    func lockedScreen() throws {
        let project = try Self.code("project.yml")
        #expect(project.components(separatedBy: "UIBackgroundModes:").count == 2, "one list of background modes, the iPhone's")
        #expect(project.contains("UIBackgroundModes: - remote-notification - fetch BGTaskSchedulerPermittedIdentifiers:"), "the background modes are the two they were, and not audio")
        #expect(!project.lowercased().contains("- audio"))
    }

    /// Ways to give the words a meaning beyond text in a field: a spoken command, a shortcut, an action a screen reader or the system could take.
    static let commandSurfaces = ["AppIntent", "AppShortcut", "INIntent", "NSUserActivity", "SiriKit", "accessibilityAction", "accessibilityAdjustableAction", "UIAccessibilityCustomAction", "CSSearchableItem"]

    static func commandSurfacesIn(_ sources: [(path: String, code: String)]) -> [String] {
        sources.filter { source in commandSurfaces.contains { source.code.contains($0) } }.map(\.path)
    }

    @Test("no source of the app or the package makes a voice command, an intent, a shortcut or an accessibility action")
    func noVoiceCommands() {
        let sources = SignatureSheetGuardTests.sources()
        #expect(sources.count > 50, "the scan reads the sources")
        #expect(Self.commandSurfacesIn(sources).isEmpty, Comment(rawValue: "a source can be spoken to: \(Self.commandSurfacesIn(sources))"))
    }

    @Test("the scan of command surfaces sees each, and not a comment")
    func commandScanSees() {
        func code(_ text: String) -> String { TicketsScreenGuardTests.code(text) }
        for surface in Self.commandSurfaces {
            #expect(Self.commandSurfacesIn([("Shared/Other.swift", code("let x = \(surface)()"))]) == ["Shared/Other.swift"], Comment(rawValue: surface))
        }
        #expect(Self.commandSurfacesIn([("Shared/Other.swift", code("// an AppIntent that sends"))]).isEmpty)
    }
}
