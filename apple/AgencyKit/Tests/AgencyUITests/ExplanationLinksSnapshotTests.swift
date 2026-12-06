#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// An explanation with a web address in its free texts, drawn at phone width, and the same address in the labels of a change and of bars, which are not links. With
/// `AGENCY_SNAPSHOT_DIR` set, each test leaves PNGs to look at.
@MainActor
@Suite("Links in an explanation renderings", .serialized)
struct ExplanationLinksSnapshotTests {
    private static let address = "https://example.com/acme/app/pull/12"

    private func explanation(summary: String, parts: [[String: Any]]) throws -> Explanation {
        let json: [String: Any] = [
            "summary": summary,
            "background": ["about": "", "whyNow": "", "ifNobodyDecides": ""],
            "parts": parts,
        ]
        return try JSONDecoder().decode(Explanation.self, from: JSONSerialization.data(withJSONObject: json))
    }

    /// Every free text has the address, the javascript: and file: strings stay words, and the Markdown-shaped link shows its target.
    private func withLinks() throws -> Explanation {
        try explanation(
            summary: "Merge \(Self.address) after the review?",
            parts: [
                ["type": "text", "title": "Where", "text": "The change is at \(Self.address). Nothing runs from javascript:alert(1) or file:///etc/passwd, and [the report](https://evil.example/x) shows where it leads."],
                ["type": "checklist", "title": "Done so far", "items": [["text": "Review \(Self.address)", "done": true], ["text": "Release notes", "done": false]]],
                ["type": "table", "columns": ["Option", "Link"], "rows": [["A", Self.address]]],
                ["type": "caution", "text": "Read \(Self.address) first."],
                ["type": "source", "text": "Source: \(Self.address)"],
            ]
        )
    }

    /// The address only in a label of a change and of a bar (a bar of no length, so that the bar's own colour is not in the picture).
    private func labelsOnly() throws -> Explanation {
        try explanation(
            summary: "Merge it?",
            parts: [
                ["type": "delta", "rows": [["label": Self.address, "from": "3", "to": "4"]]],
                ["type": "bars", "items": [["label": Self.address, "value": 0]], "decimals": 0],
            ]
        )
    }

    /// How many pixels are blue enough to be the link colour: grey text, borders and the app's other colours are not.
    private func blue(_ result: Snapshot.Result) -> Int {
        guard let bitmap = NSBitmapImageRep(data: result.png), let data = bitmap.bitmapData else { return -1 }
        let step = bitmap.samplesPerPixel
        var count = 0
        for row in 0..<bitmap.pixelsHigh {
            let line = data + row * bitmap.bytesPerRow
            for column in 0..<bitmap.pixelsWide {
                let pixel = line + column * step
                let (red, green, blue) = (Int(pixel[0]), Int(pixel[1]), Int(pixel[2]))
                if blue > red + 60 && blue > green + 30 { count += 1 }
            }
        }
        return count
    }

    @Test("an address in a free text is drawn in the link colour, and the same address in a label of a change or of bars is not")
    func linkColour() throws {
        for scheme in [ColorScheme.light, .dark] {
            let linked = Snapshot.capture("explanation-links", ExplanationView(explanation: try withLinks(), author: "design").padding(Theme.gutter), scheme: scheme)
            let labels = Snapshot.capture("explanation-labels", ExplanationView(explanation: try labelsOnly(), author: "design").padding(Theme.gutter), scheme: scheme)
            #expect(linked.size.width == Snapshot.phoneWidth && !linked.png.isEmpty, "\(scheme)")
            #expect(blue(linked) > 300, "the addresses of the free texts are links, in the link colour (\(scheme)): \(blue(linked))")
            #expect(blue(labels) == 0, "an address in a label is plain text (\(scheme)): \(blue(labels))")
        }
    }
}
#endif
