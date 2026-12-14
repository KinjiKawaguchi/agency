import Foundation
import Testing

/// The page relay on Apple is the web's own, and a copy that drifted would draw a page under a guard no other client has (agency#4111). The two files the scheme serves are held here to their
/// originals, byte for byte, where CI reads them on Linux; a change to the web's relay fails this until the copy follows (`cp web/public/frame/page.* apple/AgencyKit/Sources/AgencyUI/Page/frame/`).
/// The same folder never reads the status or a header of the scheme's response from a navigation delegate: WebKit gives a plain `NSURLResponse` for a scheme that is not http, so such a
/// read is always `nil`, and a check that rested on it (such as "the relay answered 200") would fail closed or open by accident.
@Suite("The page relay is the web's, byte for byte")
struct PageRelayCopyTests {
    private static func root(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<5 { url.deleteLastPathComponent() }
        return url
    }

    private static let copy = "apple/AgencyKit/Sources/AgencyUI/Page"

    /// The originals are named as whole paths, not built from a file name, so that the check of reads across areas (`ReadsAcrossAreasTest`) finds this read and fails if the Apple area is ever
    /// not selected by a change to them.
    @Test("page.html and page.js are the web's", arguments: ["web/public/frame/page.html", "web/public/frame/page.js"])
    func sameBytes(original path: String) throws {
        let file = URL(fileURLWithPath: path).lastPathComponent
        let original = try Data(contentsOf: Self.root().appendingPathComponent(path))
        let ours = try Data(contentsOf: Self.root().appendingPathComponent("\(Self.copy)/frame/\(file)"))
        #expect(!original.isEmpty && original == ours, "\(file) differs from \(path)")
    }

    /// The spellings of a read of a response's status or headers from a delegate.
    static let responseReads = ["as? HTTPURLResponse", "as! HTTPURLResponse", "as HTTPURLResponse", "statusCode", "allHeaderFields", "value(forHTTPHeaderField"]

    static func reads(_ code: String) -> [String] { responseReads.filter { code.contains($0) } }

    @Test("the guard names each way of reading a response")
    func guardCatches() {
        for sample in ["navigationResponse.response as? HTTPURLResponse", "(r as! HTTPURLResponse)", "http.statusCode", "r.allHeaderFields", "r.value(forHTTPHeaderField: \"x\")"] {
            #expect(!Self.reads(sample).isEmpty, "\(sample)")
        }
        #expect(Self.reads("HTTPURLResponse(url: url, statusCode: 200, httpVersion: nil, headerFields: [:])").count == 1)
    }

    @Test("no file of the page folder reads a response's status or headers, but the handler that makes one")
    func noResponseRead() throws {
        let folder = Self.root().appendingPathComponent(Self.copy)
        let files = try #require(FileManager.default.enumerator(at: folder, includingPropertiesForKeys: nil))
        for case let file as URL in files where file.pathExtension == "swift" {
            let code = try String(contentsOf: file, encoding: .utf8)
            let found = Self.reads(code)
            if file.lastPathComponent == "PageRelayScheme.swift" {
                #expect(found == ["statusCode"], "\(file.lastPathComponent) reads: \(found)")
            } else {
                #expect(found == [], "\(file.lastPathComponent) reads: \(found)")
            }
        }
    }
}
