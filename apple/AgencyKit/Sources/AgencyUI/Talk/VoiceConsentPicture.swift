#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// One moment of the picture's round: what has left the device, what Apple is doing with it, and what has come back.
struct SpeechRound: Equatable {
    var outOffset = 0.0
    var outOpacity = 1.0
    var workOpacity = 1.0
    var backOffset = 0.0
    var backOpacity = 1.0
    /// The share of the field's words that are written.
    var written = 1.0
    var wordsOpacity = 1.0
    var ringOpacity = 0.0

    static let seconds = 7.0
    /// The picture standing still: both ways, their words, and the text in the field.
    static let still = SpeechRound()

    /// The moment `time` seconds into the rounds: the speech goes out, is worked on, comes back as text, and is written.
    static func at(_ time: Double) -> SpeechRound {
        let share = time.truncatingRemainder(dividingBy: seconds) / seconds
        return SpeechRound(
            outOffset: -30 + 60 * ramp(share, 0.06, 0.38), outOpacity: pulse(share, 0.06, 0.12, 0.32, 0.38),
            workOpacity: pulse(share, 0.34, 0.40, 0.50, 0.56),
            backOffset: 30 - 60 * ramp(share, 0.52, 0.73), backOpacity: pulse(share, 0.52, 0.57, 0.68, 0.73),
            written: ramp(share, 0.70, 0.80), wordsOpacity: 1 - ramp(share, 0.96, 1.0),
            ringOpacity: 0.35 * pulse(share, 0.03, 0.08, 0.24, 0.32)
        )
    }

    /// 0 until `from`, 1 from `to`, and straight between.
    private static func ramp(_ share: Double, _ from: Double, _ to: Double) -> Double { min(max((share - from) / (to - from), 0), 1) }

    /// Comes up between the first two, holds, and goes between the last two.
    private static func pulse(_ share: Double, _ rise: Double, _ up: Double, _ down: Double, _ gone: Double) -> Double {
        ramp(share, rise, up) * (1 - ramp(share, down, gone))
    }
}

/// Where the speech goes, as it goes: out of the device to Apple, and back into the field as text.
struct WhereSpeechGoes: View {
    let device: VoiceConsentDevice
    let isStill: Bool

    var body: some View {
        Group {
            if isStill {
                drawing(.still)
            } else {
                TimelineView(.animation) { context in drawing(.at(context.date.timeIntervalSinceReferenceDate)) }
            }
        }
        .padding(12)
        // The panel lies on `.background` as what travels in it does, so the two are one colour whatever fills the sheet behind them.
        .background(Theme.card, in: RoundedRectangle(cornerRadius: Theme.panelCorner))
        .background(.background, in: RoundedRectangle(cornerRadius: Theme.panelCorner))
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Ja.Talk.VoiceConsent.picture)
        .accessibilityAddTraits(.isImage)
    }

    func drawing(_ round: SpeechRound) -> some View {
        HStack(alignment: .top, spacing: 8) {
            end(Ja.Talk.VoiceConsent.here(device.name)) { DeviceWithField(device: device, round: round) }
                .frame(maxWidth: .infinity)
            VStack(spacing: 4) {
                lane(Ja.Talk.VoiceConsent.speech, pointsOn: true, offset: round.outOffset, opacity: round.outOpacity) { Waves().foregroundStyle(Color.accentColor) }
                lane(Ja.Talk.VoiceConsent.text, pointsOn: false, offset: round.backOffset, opacity: round.backOpacity) { Text(Ja.Talk.VoiceConsent.letter).bold() }
            }
            .frame(width: 72)
            .padding(.top, 8)
            end(Ja.Talk.VoiceConsent.company) {
                ZStack {
                    CloudOutline().fill(.background)
                    CloudOutline().stroke(Color.primary, lineWidth: 1.3)
                    Waves().foregroundStyle(Color.accentColor).opacity(round.workOpacity).padding(.top, 10)
                }
                .frame(width: 84, height: 56)
            }
        }
    }

    private func end<Picture: View>(_ name: String, @ViewBuilder picture: () -> Picture) -> some View {
        VStack(spacing: 8) {
            picture()
            Text(name).font(.caption.weight(.semibold)).multilineTextAlignment(.center)
        }
    }

    /// One way between the two: a dashed line with its arrow, what travels on it, and its word.
    private func lane<Packet: View>(_ word: String, pointsOn: Bool, offset: Double, opacity: Double, @ViewBuilder packet: () -> Packet) -> some View {
        VStack(spacing: 2) {
            ZStack {
                DashLine().stroke(Theme.gaugeFrame, style: StrokeStyle(lineWidth: 1.5, dash: [4, 3]))
                ArrowHead(pointsOn: pointsOn).stroke(Theme.gaugeFrame, style: StrokeStyle(lineWidth: 1.5, lineCap: .round, lineJoin: .round))
                // Opaque, in the colour of the panel: what travels hides the line under it.
                packet().padding(.horizontal, 4).background(Theme.card).background(.background).offset(x: offset).opacity(opacity)
            }
            .frame(height: 20)
            Text(word).font(.caption2.weight(.semibold))
        }
    }
}

/// The device the person speaks to, with the message field and the words in it.
private struct DeviceWithField: View {
    let device: VoiceConsentDevice
    let round: SpeechRound

    var body: some View {
        VStack(spacing: 6) {
            top
            Spacer(minLength: 0)
            field
        }
        .padding(6)
        .frame(maxWidth: width)
        .frame(height: 88)
        .background(.background, in: RoundedRectangle(cornerRadius: corner))
        .overlay(RoundedRectangle(cornerRadius: corner).stroke(Color.primary, lineWidth: 1.3))
    }

    private var width: CGFloat {
        switch device {
        case .iPhone: 112
        case .iPad: 140
        case .mac: 172
        }
    }

    private var corner: CGFloat { device == .mac ? Theme.rowCorner : Theme.panelCorner }

    /// A window's three buttons on a Mac, the speaker's slot on a phone; a tablet has neither.
    @ViewBuilder
    private var top: some View {
        switch device {
        case .mac:
            HStack(spacing: 4) {
                ForEach(0..<3, id: \.self) { _ in Circle().fill(Theme.hairline).frame(width: 6, height: 6) }
                Spacer(minLength: 0)
            }
        case .iPhone:
            Capsule().fill(Color.primary).frame(width: 28, height: 6)
        case .iPad:
            EmptyView()
        }
    }

    private var field: some View {
        HStack(spacing: 4) {
            Text(Ja.Talk.VoiceConsent.said).font(.caption2).lineLimit(1).minimumScaleFactor(0.7)
                .mask(alignment: .leading) { GeometryReader { box in Rectangle().frame(width: box.size.width * round.written) } }
                .opacity(round.wordsOpacity)
            Spacer(minLength: 0)
            Icon(.mic, size: 14)
                .padding(3)
                .background(Circle().stroke(Color.accentColor, lineWidth: 4).opacity(round.ringOpacity))
        }
        .padding(.horizontal, 6).padding(.vertical, 3)
        .overlay(Theme.controlCorner.stroke(Theme.hairline))
    }
}

/// Sound, as bars.
private struct Waves: View {
    var body: some View {
        HStack(spacing: 2) {
            ForEach(Array([6, 12, 16, 10, 6].enumerated()), id: \.offset) { _, height in
                Capsule().frame(width: 2, height: CGFloat(height))
            }
        }
        .frame(height: 16)
    }
}

private struct DashLine: Shape {
    func path(in rect: CGRect) -> Path {
        var path = Path()
        path.move(to: CGPoint(x: rect.minX, y: rect.midY))
        path.addLine(to: CGPoint(x: rect.maxX, y: rect.midY))
        return path
    }
}

/// The head of a way, at the end it goes to.
private struct ArrowHead: Shape {
    let pointsOn: Bool

    func path(in rect: CGRect) -> Path {
        let tip = pointsOn ? rect.maxX : rect.minX
        let back = pointsOn ? tip - 5 : tip + 5
        var path = Path()
        path.move(to: CGPoint(x: back, y: rect.midY - 4))
        path.addLine(to: CGPoint(x: tip, y: rect.midY))
        path.addLine(to: CGPoint(x: back, y: rect.midY + 4))
        return path
    }
}

/// The settings sample's cloud, on its own grid of 48 by 32.
private struct CloudOutline: Shape {
    private static let outline = SVGPath.segments("M14 28a9 9 0 0 1-1.200-17.900A12 12 0 0 1 35.600 12 8.100 8.100 0 0 1 36 28z")

    func path(in rect: CGRect) -> Path { IconShape(shape: .path(Self.outline), grid: 48).path(in: rect) }
}
#endif
