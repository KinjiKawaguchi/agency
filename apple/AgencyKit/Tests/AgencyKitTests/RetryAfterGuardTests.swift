import Foundation
import Testing

/// A busy node says how long to wait in `Retry-After` (agency#447), and the kept decisions are sent again after it. The client reads the wait from
/// `HTTPResponse.headers`, which only the app's transport can fill: it is in the app target, where no test reaches it, and a transport that never
/// fills it passes every other test. So the source is read here.
@Suite("The app's transport hands on Retry-After")
struct RetryAfterGuardTests {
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

    @Test("the transport reads the header the node names and puts it in the answer under the name the client reads")
    func wired() throws {
        let text = try String(contentsOf: Self.root().appendingPathComponent("Shared/Native/URLSessionTransport.swift"), encoding: .utf8)
        let code = Self.code(of: text)
        #expect(code.contains(#"value(forHTTPHeaderField: "Retry-After")"#), "the transport does not read Retry-After")
        #expect(code.contains(#"headers["retry-after"]"#), "the answer does not carry it as `retry-after`")
        #expect(code.contains("HTTPResponse(status: http.statusCode, body: data, headers: headers)"), "the answer is made without the headers")
    }

    @Test("the scan sees a transport that does not hand it on, and a comment is not one that does")
    func scanSees() {
        #expect(!Self.code(of: "return HTTPResponse(status: 200, body: data)").contains("headers"))
        #expect(!Self.code(of: "// headers[\"retry-after\"] = wait").contains("retry-after"))
        #expect(Self.code(of: "headers[\"retry-after\"] = wait").contains("retry-after"))
    }
}
