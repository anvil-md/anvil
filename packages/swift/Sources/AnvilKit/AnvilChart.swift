import Foundation

/// One `- Label | value | note` row of a `@chart`.
public struct AnvilDatum: Identifiable, Sendable, Hashable {
    /// Position in the series. NOT the label -- a `values=` chart has no
    /// labels at all, so labels are not unique and cannot be the identity.
    public let id: Int
    /// Empty for a `values=` series. Deliberately not an invented ordinal:
    /// "never draw what is not there" applies to axis text too.
    public let label: String
    public let value: Double
    /// The text the value was parsed out of.
    ///
    /// SPEC 4.16.1: "The printed value is what the agent typed. `4.8k` renders
    /// as `4.8k`, not as `4800`, because the row is the record and rounding it
    /// into a canonical form edits the record."
    public let raw: String
    public let note: String?
    /// `was=`: the value this one is compared with. The change itself is
    /// never authored -- SPEC 4.16.5, for the reason there is no `progress=`.
    public let was: Double?
    public let wasRaw: String?
    /// Per-row `better=up|down`, overriding the block's.
    public let better: String?

    public init(
        index: Int, label: String, value: Double, raw: String, note: String? = nil,
        was: Double? = nil, wasRaw: String? = nil, better: String? = nil
    ) {
        id = index
        self.label = label
        self.value = value
        self.raw = raw
        self.note = note
        self.was = was
        self.wasRaw = wasRaw
        self.better = better
    }

    /// The change from `was=`, computed. Nil when the row has no `was=`.
    ///
    /// SPEC 4.16.5: the verdict is only ever the author's. "Failed +2" goes up
    /// and is bad news, so without `better=` the change is neutral rather than
    /// coloured by a guess.
    public func delta(blockBetter: String?) -> AnvilDelta? {
        guard let was else { return nil }
        let diff = value - was
        let direction: AnvilDelta.Direction = diff > 0 ? .up : diff < 0 ? .down : .flat
        let wanted = better ?? AnvilParser.chartBetter(blockBetter)
        let tone: AnvilDelta.Tone
        if direction == .flat || wanted == nil {
            tone = .neutral
        } else {
            tone = direction.rawValue == wanted ? .good : .bad
        }
        return AnvilDelta(diff: diff, pct: was == 0 ? nil : (diff / abs(was)) * 100, direction: direction, tone: tone)
    }
}

/// What a `render=stat` tile prints under its number. Arithmetic, never authored.
public struct AnvilDelta: Sendable, Hashable {
    public enum Direction: String, Sendable { case up, down, flat }
    public enum Tone: String, Sendable { case good, bad, neutral }

    public let diff: Double
    /// Nil when `was` is zero: no base, no ratio.
    public let pct: Double?
    public let direction: Direction
    public let tone: Tone
}

/// The range a chart's bars are drawn against.
///
/// SPEC 4.16.2, one rule applied three times: **the range must contain every
/// value it draws.** The floor defaults to zero so a bar's length is its
/// magnitude; negative data lowers the floor to REACH the data, never to
/// flatter it; and neither authored bound may exclude a value, because a bar
/// clipped to fit prints a number at the end of a bar too short to be that
/// number.
public struct AnvilDomain: Sendable, Hashable {
    public let floor: Double
    public let top: Double
    /// True when a `min=` left the floor off zero, clamped to the data or
    /// not: a truncated axis announces itself either way.
    public let authoredFloor: Bool
    /// True when a `max=` set the top above everything drawn. One the data
    /// reached or overruled set no scale worth mentioning.
    public let authoredTop: Bool

    /// Where zero sits in the range, as a percentage from 0 to 100. A
    /// truncated axis has to announce itself, and this is the number the
    /// notch is drawn at.
    public var zeroPct: Double {
        guard top > floor else { return 0 }
        return Swift.min(100, Swift.max(0, ((0 - floor) / (top - floor)) * 100))
    }

    /// The reference's `chartClip` and `chartDomain`, in one pass.
    ///
    /// The warnings are every bound the DATA overrules, max first, quoting
    /// the bound as written. The range holds the data and `goal=` (a target
    /// you cannot see is not a target); an authored bound is clamped to it,
    /// never discarded; a flat series gets a span of one.
    static func resolve(
        values: [Double],
        goal: Double?,
        min authoredMin: (value: Double, raw: String)?,
        max authoredMax: (value: Double, raw: String)?,
        line: Int?
    ) -> (domain: AnvilDomain, warnings: [AnvilWarning]) {
        var warnings: [AnvilWarning] = []
        if let lowest = values.min(), let highest = values.max() {
            if let authoredMax, authoredMax.value < highest {
                warnings.append(AnvilWarning(
                    "max=\"\(authoredMax.raw)\" is below the largest value "
                        + "(\(trim(highest))); using \(trim(highest)) so nothing is clipped",
                    line: line
                ))
            }
            if let authoredMin, authoredMin.value > lowest {
                warnings.append(AnvilWarning(
                    "min=\"\(authoredMin.raw)\" is above the smallest value "
                        + "(\(trim(lowest))); using \(trim(lowest)) so nothing is clipped",
                    line: line
                ))
            }
        }

        let drawn = values + (goal.map { [$0] } ?? [])
        let lowest = drawn.min() ?? 0
        let highest = drawn.max() ?? 0
        // Zero by default; negative data lowers it to reach the data.
        let floor = authoredMin.map { Swift.min($0.value, lowest) } ?? Swift.min(lowest, 0)
        var top = authoredMax.map { Swift.max($0.value, highest) } ?? highest
        if top <= floor { top = floor + 1 }
        return (
            AnvilDomain(
                floor: floor, top: top,
                authoredFloor: authoredMin != nil && floor != 0,
                authoredTop: authoredMax != nil && top > highest
            ),
            warnings
        )
    }

    /// Prints 90 rather than 90.0, so a warning quotes the number the author
    /// would recognise.
    private static func trim(_ value: Double) -> String {
        value == value.rounded() && abs(value) < 1e15
            ? String(Int(value))
            : String(value)
    }
}

public extension AnvilParser {
    /// Reads a chart value cell.
    ///
    /// Accepts thousands separators and a magnitude suffix, because an agent
    /// writes `4.8k` and `1,204` and both are numbers a human means. Returns
    /// nil for anything that is not a number at all -- SPEC 4.16.2 refuses
    /// that row rather than drawing it at zero, because "zero is a claim, and
    /// a bar of length nothing under `Mon` says Monday was nought rather than
    /// unreadable".
    ///
    /// The reference's `chartNumber`, its pattern spelled out by scalar:
    /// `^([+-]?)(\d{1,3}(?:,\d{3})+|\d+)(\.\d+)?\s*([kmb])?\s*%?$`, case
    /// insensitive, ASCII digits, JavaScript's `\s`, after JavaScript's trim.
    /// Read with `Double()` after stripping every `,` and `%`, `1e5`, `inf`,
    /// `.5` and `1,2,3` were numbers here and refused rows there.
    static func chartValue(_ cell: String) -> Double? {
        let s = Array(cell.jsTrimmed.unicodeScalars)
        var i = 0
        let isDigit = { (c: Unicode.Scalar) in ("0" ... "9").contains(c) }
        func digits() -> String {
            var run = ""
            while i < s.count, isDigit(s[i]) { run.unicodeScalars.append(s[i]); i += 1 }
            return run
        }
        func skipSpace() { while i < s.count, String.isJSSpace(s[i]) { i += 1 } }

        let negative = i < s.count && s[i] == "-"
        if i < s.count, s[i] == "-" || s[i] == "+" { i += 1 }

        // The whole part: `\d+`, or groups of three after one to three digits.
        // Any comma makes it the grouped form, because nothing that may follow
        // the number starts with one.
        var whole = digits()
        guard !whole.isEmpty else { return nil }
        if i < s.count, s[i] == "," {
            guard whole.unicodeScalars.count <= 3 else { return nil }
            while i < s.count, s[i] == "," {
                i += 1
                let group = digits()
                guard group.unicodeScalars.count == 3 else { return nil }
                whole += group
            }
        }
        var fraction = ""
        if i < s.count, s[i] == "." {
            i += 1
            fraction = digits()
            guard !fraction.isEmpty else { return nil }
        }
        skipSpace()
        var multiplier = 1.0
        if i < s.count, let scale = magnitudes[s[i]] {
            multiplier = scale
            i += 1
        }
        skipSpace()
        if i < s.count, s[i] == "%" { i += 1 }
        guard i == s.count, let number = Double(fraction.isEmpty ? whole : "\(whole).\(fraction)"), number.isFinite
        else { return nil }
        return (negative ? -1 : 1) * number * multiplier
    }

    /// `better=up|down`, read loosely. Anything else is nobody saying.
    static func chartBetter(_ raw: String?) -> String? {
        let value = (raw ?? "").jsTrimmed.lowercased()
        return value == "up" || value == "down" ? value : nil
    }

    /// ASCII only, either case, as the reference's `/[kmb]/i` matches: a
    /// lowercase mapping would take the Kelvin sign `K` for `k`.
    private static var magnitudes: [Unicode.Scalar: Double] {
        ["k": 1_000, "K": 1_000, "m": 1_000_000, "M": 1_000_000, "b": 1_000_000_000, "B": 1_000_000_000]
    }
}
