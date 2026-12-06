import AgencyAPI
import Foundation

/// One step of a path, in absolute coordinates: arcs are already cubic curves and every relative command is already absolute.
public enum PathSegment: Equatable, Sendable {
    case move(x: Double, y: Double)
    case line(x: Double, y: Double)
    case cubic(x1: Double, y1: Double, x2: Double, y2: Double, x: Double, y: Double)
    case close
}

/// Reads the `d` attribute of an SVG path (`M m L l H h V v C c S s Q q T t A a Z z`) into absolute segments. A number may follow another without a space (`1.5.5`, `-2-3`),
/// and the flags of an arc are single digits that may follow each other without one (`a3 3 0 012.3-1.9`), as the icon sheet writes them.
public enum SVGPath {
    public static func segments(_ d: String) -> [PathSegment] {
        var reader = Reader(Array(d.unicodeScalars))
        var out: [PathSegment] = []
        var current = (x: 0.0, y: 0.0), start = (x: 0.0, y: 0.0)
        var lastCubicControl: (x: Double, y: Double)?
        var lastQuadControl: (x: Double, y: Double)?
        var command: Character?

        while true {
            reader.skipSeparators()
            if reader.isAtEnd { break }
            if let letter = reader.letter() {
                // A path starts with a move: anything else is not one.
                if out.isEmpty && letter != "M" && letter != "m" { return out }
                command = letter
                if letter == "z" || letter == "Z" {
                    out.append(.close)
                    current = start
                    lastCubicControl = nil
                    lastQuadControl = nil
                    continue
                }
            } else if command == nil {
                break
            }
            guard let active = command else { break }
            let isRelative = active.isLowercase
            let (ox, oy) = isRelative ? current : (0.0, 0.0)
            switch active.lowercased() {
            case "m":
                guard let x = reader.number(), let y = reader.number() else { return out }
                current = (ox + x, oy + y)
                start = current
                out.append(.move(x: current.x, y: current.y))
                // Further pairs after a move are lines.
                command = isRelative ? "l" : "L"
                lastCubicControl = nil
                lastQuadControl = nil
            case "l":
                guard let x = reader.number(), let y = reader.number() else { return out }
                current = (ox + x, oy + y)
                out.append(.line(x: current.x, y: current.y))
                lastCubicControl = nil
                lastQuadControl = nil
            case "h":
                guard let x = reader.number() else { return out }
                current.x = ox + x
                out.append(.line(x: current.x, y: current.y))
                lastCubicControl = nil
                lastQuadControl = nil
            case "v":
                guard let y = reader.number() else { return out }
                current.y = (isRelative ? current.y : 0) + y
                out.append(.line(x: current.x, y: current.y))
                lastCubicControl = nil
                lastQuadControl = nil
            case "c":
                guard let x1 = reader.number(), let y1 = reader.number(), let x2 = reader.number(), let y2 = reader.number(), let x = reader.number(), let y = reader.number() else { return out }
                let c1 = (ox + x1, oy + y1), c2 = (ox + x2, oy + y2), end = (ox + x, oy + y)
                out.append(.cubic(x1: c1.0, y1: c1.1, x2: c2.0, y2: c2.1, x: end.0, y: end.1))
                lastCubicControl = (c2.0, c2.1)
                lastQuadControl = nil
                current = end
            case "s":
                guard let x2 = reader.number(), let y2 = reader.number(), let x = reader.number(), let y = reader.number() else { return out }
                let c1 = lastCubicControl.map { (2 * current.x - $0.x, 2 * current.y - $0.y) } ?? (current.x, current.y)
                let c2 = (ox + x2, oy + y2), end = (ox + x, oy + y)
                out.append(.cubic(x1: c1.0, y1: c1.1, x2: c2.0, y2: c2.1, x: end.0, y: end.1))
                lastCubicControl = (c2.0, c2.1)
                lastQuadControl = nil
                current = end
            case "q":
                guard let x1 = reader.number(), let y1 = reader.number(), let x = reader.number(), let y = reader.number() else { return out }
                let q = (ox + x1, oy + y1), end = (ox + x, oy + y)
                out.append(quadratic(from: current, control: q, to: end))
                lastQuadControl = q
                lastCubicControl = nil
                current = end
            case "t":
                guard let x = reader.number(), let y = reader.number() else { return out }
                let q = lastQuadControl.map { (2 * current.x - $0.x, 2 * current.y - $0.y) } ?? (current.x, current.y)
                let end = (ox + x, oy + y)
                out.append(quadratic(from: current, control: q, to: end))
                lastQuadControl = q
                lastCubicControl = nil
                current = end
            case "a":
                guard let rx = reader.number(), let ry = reader.number(), let rotation = reader.number(), let large = reader.flag(), let sweep = reader.flag(),
                      let x = reader.number(), let y = reader.number() else { return out }
                let end = (ox + x, oy + y)
                out.append(contentsOf: arc(from: current, rx: rx, ry: ry, rotation: rotation, isLarge: large, isSweep: sweep, to: end))
                lastCubicControl = nil
                lastQuadControl = nil
                current = end
            default:
                return out
            }
        }
        return out
    }

    private static func quadratic(from p0: (x: Double, y: Double), control q: (Double, Double), to p: (Double, Double)) -> PathSegment {
        .cubic(
            x1: p0.x + 2.0 / 3.0 * (q.0 - p0.x), y1: p0.y + 2.0 / 3.0 * (q.1 - p0.y),
            x2: p.0 + 2.0 / 3.0 * (q.0 - p.0), y2: p.1 + 2.0 / 3.0 * (q.1 - p.1), x: p.0, y: p.1
        )
    }

    /// An elliptical arc as cubic curves of at most a quarter turn each (the endpoint form of SVG, section F.6 of its implementation notes).
    static func arc(from p0: (x: Double, y: Double), rx rx0: Double, ry ry0: Double, rotation: Double, isLarge: Bool, isSweep: Bool, to p: (Double, Double)) -> [PathSegment] {
        if p0.x == p.0 && p0.y == p.1 { return [] }
        var rx = abs(rx0), ry = abs(ry0)
        if rx == 0 || ry == 0 { return [.line(x: p.0, y: p.1)] }
        let phi = rotation * Double.pi / 180
        let (cosPhi, sinPhi) = (cos(phi), sin(phi))
        let dx = (p0.x - p.0) / 2, dy = (p0.y - p.1) / 2
        let x1p = cosPhi * dx + sinPhi * dy, y1p = -sinPhi * dx + cosPhi * dy
        let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry)
        if lambda > 1 { rx *= lambda.squareRoot(); ry *= lambda.squareRoot() }
        let numerator = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p
        let denominator = rx * rx * y1p * y1p + ry * ry * x1p * x1p
        var coefficient = denominator == 0 ? 0 : (max(0, numerator / denominator)).squareRoot()
        if isLarge == isSweep { coefficient = -coefficient }
        let cxp = coefficient * rx * y1p / ry, cyp = -coefficient * ry * x1p / rx
        let cx = cosPhi * cxp - sinPhi * cyp + (p0.x + p.0) / 2, cy = sinPhi * cxp + cosPhi * cyp + (p0.y + p.1) / 2
        func angle(_ ux: Double, _ uy: Double, _ vx: Double, _ vy: Double) -> Double {
            let a = atan2(ux * vy - uy * vx, ux * vx + uy * vy)
            return a
        }
        let theta1 = angle(1, 0, (x1p - cxp) / rx, (y1p - cyp) / ry)
        var delta = angle((x1p - cxp) / rx, (y1p - cyp) / ry, (-x1p - cxp) / rx, (-y1p - cyp) / ry)
        if !isSweep && delta > 0 { delta -= 2 * Double.pi }
        if isSweep && delta < 0 { delta += 2 * Double.pi }
        let pieces = max(1, WireNumber.rounded(abs(delta) / (Double.pi / 2) - 1e-9, .up))
        let step = delta / Double(pieces)
        let k = 4.0 / 3.0 * tan(step / 4)
        var out: [PathSegment] = []
        var t = theta1
        for index in 0..<pieces {
            let (c1, s1) = (cos(t), sin(t)), (c2, s2) = (cos(t + step), sin(t + step))
            func point(_ ux: Double, _ uy: Double) -> (Double, Double) {
                (cosPhi * rx * ux - sinPhi * ry * uy + cx, sinPhi * rx * ux + cosPhi * ry * uy + cy)
            }
            let a = point(c1 - k * s1, s1 + k * c1), b = point(c2 + k * s2, s2 - k * c2)
            // The last piece ends exactly at the endpoint: rounding does not move it.
            let end = index == pieces - 1 ? p : point(c2, s2)
            out.append(.cubic(x1: a.0, y1: a.1, x2: b.0, y2: b.1, x: end.0, y: end.1))
            t += step
        }
        return out
    }

    private struct Reader {
        let scalars: [Unicode.Scalar]
        var index = 0

        init(_ scalars: [Unicode.Scalar]) { self.scalars = scalars }

        var isAtEnd: Bool { index >= scalars.count }

        mutating func skipSeparators() {
            while index < scalars.count, scalars[index] == " " || scalars[index] == "," || scalars[index] == "\n" || scalars[index] == "\t" { index += 1 }
        }

        mutating func letter() -> Character? {
            guard index < scalars.count else { return nil }
            let scalar = scalars[index]
            guard (scalar.value >= 65 && scalar.value <= 90) || (scalar.value >= 97 && scalar.value <= 122) else { return nil }
            index += 1
            return Character(scalar)
        }

        /// An arc flag: one digit, 0 or 1, with no separator needed after it.
        mutating func flag() -> Bool? {
            skipSeparators()
            guard index < scalars.count, scalars[index] == "0" || scalars[index] == "1" else { return nil }
            defer { index += 1 }
            return scalars[index] == "1"
        }

        mutating func number() -> Double? {
            skipSeparators()
            let begin = index
            var seenDot = false, seenExponent = false, hasDigit = false
            if index < scalars.count, scalars[index] == "-" || scalars[index] == "+" { index += 1 }
            while index < scalars.count {
                let scalar = scalars[index]
                if scalar.value >= 48 && scalar.value <= 57 {
                    hasDigit = true
                } else if scalar == "." && !seenDot && !seenExponent {
                    seenDot = true
                } else if (scalar == "e" || scalar == "E") && hasDigit && !seenExponent {
                    seenExponent = true
                    if index + 1 < scalars.count, scalars[index + 1] == "-" || scalars[index + 1] == "+" { index += 1 }
                } else {
                    break
                }
                index += 1
            }
            guard hasDigit else { index = begin; return nil }
            return Double(String(String.UnicodeScalarView(scalars[begin..<index])))
        }
    }
}
