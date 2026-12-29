@testable import AgencyModel
import Foundation
import Testing

@Suite("The icon sheet")
struct IconSheetTests {
    private static func root(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<6 { url.deleteLastPathComponent() }
        return url
    }

    @Test("the sheet in the source is the owner's sheet, byte for byte")
    func sourceIsTheFile() throws {
        let file = try String(contentsOf: Self.root().appendingPathComponent("design/icons/icons.svg"), encoding: .utf8)
        #expect(IconSheetSource.svg == file.trimmingCharacters(in: .newlines), "run apple/scripts/embed-icon-sheet.sh")
    }

    @Test("the icons and the state marks are the symbols of the sheet, each with a drawing, and the sheet has no other")
    func everyNameHasADrawing() {
        let named = IconName.allCases.map(\.symbolID) + StateMarkName.allCases.map(\.symbolID)
        #expect(Set(named) == Set(IconSheet.all.keys), "a symbol without a name, or a name without a symbol")
        #expect(IconSheetSource.svg.components(separatedBy: "<symbol ").count - 1 == named.count, "a symbol is in the sheet twice")
        for name in IconName.allCases { #expect(!(IconSheet.drawing(name)?.parts.isEmpty ?? true), "\(name)") }
        for mark in StateMarkName.allCases { #expect(!(IconSheet.drawing(mark)?.parts.isEmpty ?? true), "\(mark)") }
    }

    @Test("four icons are drawn and not adopted: a decision, a comment, a re-send and a discard stay word buttons")
    func notAdopted() {
        #expect(IconName.allCases.filter { !$0.isAdopted } == [.seal, .comment, .resend, .discard])
        #expect(IconName.adopted == IconName.allCases.filter { ![.seal, .comment, .resend, .discard].contains($0) })
    }

    @Test("the word of each icon is the sheet's title, which the web says too")
    func wordsAreTheTitles() {
        for name in IconName.allCases { #expect(IconSheet.drawing(name)?.title == Ja.Icon.word(name), "\(name)") }
        for mark in StateMarkName.allCases { #expect(IconSheet.drawing(mark)?.title == Ja.Icon.word(mark), "\(mark)") }
        #expect(Set(IconName.allCases.map(Ja.Icon.word)).count == IconName.allCases.count, "one meaning, one word: no two icons have the same")
    }

    @Test("every drawing stays on the 24 by 24 grid")
    func onTheGrid() {
        for (id, drawing) in IconSheet.all {
            for part in drawing.parts {
                for (x, y) in Self.points(of: part.shape) {
                    #expect(x >= -0.01 && x <= 24.01 && y >= -0.01 && y <= 24.01, "\(id): (\(x), \(y))")
                }
            }
        }
    }

    @Test("the icons are drawn with a line of 1.5, a soft fill of 13% or a solid one, and nothing dashed")
    func drawingRules() {
        for name in IconName.allCases {
            let drawing = IconSheet.drawing(name)
            for part in drawing?.parts ?? [] {
                if part.strokes { #expect(part.lineWidth == 1.5 && part.hasRoundEnds, "\(name): a line of 1.5 with round ends and joins") }
                if let fill = part.fillOpacity { #expect(fill == IconSheet.softFill || fill == 1, "\(name): a fill that is neither soft nor solid") }
                #expect(part.dash.isEmpty, "\(name)")
            }
            // The soft fill is on the main shape: on a group of shapes (the organization's three boxes) it is on each of them, and never on more than a few.
            #expect((drawing?.parts.filter { $0.fillOpacity == IconSheet.softFill }.count ?? 0) <= 3, "\(name): the soft fill is on the main shape")
            #expect(drawing?.parts.contains { $0.strokes } == true || name == .more, "\(name): drawn with a line (the dots of 'more' are solid)")
        }
    }

    @Test("the state marks: working is a solid dot, idle a ring, not running a dashed ring")
    func stateMarks() {
        let working = IconSheet.drawing(StateMarkName.working)?.parts
        #expect(working?.count == 1 && working?[0].fillOpacity == 1 && working?[0].strokes == false)
        let idle = IconSheet.drawing(StateMarkName.idle)?.parts
        #expect(idle?.count == 1 && idle?[0].fillOpacity == nil && idle?[0].strokes == true && idle?[0].dash == [])
        let away = IconSheet.drawing(StateMarkName.away)?.parts
        #expect(away?.count == 1 && away?[0].fillOpacity == nil && away?[0].strokes == true && away?[0].dash == [2.2, 1.8], "never colour alone: the ring is dashed")
        #expect(away?[0].hasRoundEnds == false, "with plain ends, so that the gaps stay open")
    }

    @Test("a small sheet is read: the symbol's defaults, a part's own, and a dashed ring")
    func parsesASheet() {
        let svg = """
        <svg><symbol id="a" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><title>A</title><desc>d</desc>
        <circle fill="currentColor" fill-opacity="0.5" cx="1" cy="2" r="3"/><path d="M0 0h5"/><rect x="1" y="2" width="3" height="4" rx="1" fill="currentColor" stroke="none"/>
        <circle cx="12" cy="12" r="5" stroke-dasharray="2 1"/></symbol></svg>
        """
        let a = IconSheet.parse(svg)["a"]
        #expect(a?.title == "A" && a?.meaning == "d" && a?.parts.count == 4)
        #expect(a?.parts[0] == IconPart(shape: .circle(cx: 1, cy: 2, r: 3), fillOpacity: 0.5, strokes: true, lineWidth: 2, hasRoundEnds: false, dash: []))
        #expect(a?.parts[1] == IconPart(shape: .path([.move(x: 0, y: 0), .line(x: 5, y: 0)]), fillOpacity: nil, strokes: true, lineWidth: 2, hasRoundEnds: false, dash: []))
        #expect(a?.parts[2] == IconPart(shape: .rect(x: 1, y: 2, width: 3, height: 4, cornerRadius: 1), fillOpacity: 1, strokes: false, lineWidth: 2, hasRoundEnds: false, dash: []))
        #expect(a?.parts[3].dash == [2, 1])
        let ends = IconSheet.parse("""
        <svg><symbol id="cap" stroke="currentColor" stroke-linecap="round"><circle cx="1" cy="1" r="1"/></symbol>
        <symbol id="join" stroke="currentColor" stroke-linejoin="round"><circle cx="1" cy="1" r="1"/></symbol>
        <symbol id="both" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"><circle cx="1" cy="1" r="1"/><circle stroke-linecap="butt" cx="1" cy="1" r="1"/></symbol></svg>
        """)
        #expect(ends["cap"]?.parts[0].hasRoundEnds == false && ends["join"]?.parts[0].hasRoundEnds == false, "ends and joins are both round, or the line is plain")
        #expect(ends["both"]?.parts[0].hasRoundEnds == true && ends["both"]?.parts[1].hasRoundEnds == false, "a part may say its own")
    }

    private static func points(of shape: IconPart.Shape) -> [(Double, Double)] {
        switch shape {
        case .circle(let cx, let cy, let r): [(cx - r, cy - r), (cx + r, cy + r)]
        case .rect(let x, let y, let width, let height, _): [(x, y), (x + width, y + height)]
        case .path(let segments):
            segments.flatMap { segment -> [(Double, Double)] in
                switch segment {
                case .move(let x, let y), .line(let x, let y): [(x, y)]
                case .cubic(let x1, let y1, let x2, let y2, let x, let y): [(x1, y1), (x2, y2), (x, y)]
                case .close: []
                }
            }
        }
    }
}
