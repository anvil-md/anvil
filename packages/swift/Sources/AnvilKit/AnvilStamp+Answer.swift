import Foundation

public extension AnvilAnswer {
    /// The stamp this answer sends back for `block`, per SPEC 6.2.
    ///
    /// - Parameters:
    ///   - at: when the human answered. Written as ISO 8601, so a stamp read
    ///     back days later still knows which day.
    ///   - by: who answered, where more than one human can act.
    ///   - body: the courtesy sentence. Nil writes the default one.
    /// - Throws: ``AnvilRefusal``, as the reference refuses: a block of a fence
    ///   still arriving (SPEC 5), the same row picked twice, a dial name the
    ///   block lacks, or a notch off the track (SPEC 8.1).
    func stamp(
        for block: AnvilDocument.Parsed, at: Date? = nil, by: String? = nil, body: String? = nil
    ) throws(AnvilRefusal) -> AnvilStamp {
        try stamp(for: block, shown: block.options, at: at, by: by, body: body)
    }

    /// `shown` is the rows the human actually saw: the written ones, or a live
    /// block's offered rows (SPEC 4.1.2). Defaults are matched against them.
    internal func stamp(
        for block: AnvilDocument.Parsed, shown: [AnvilOption], at: Date?, by: String?, body: String?
    ) throws(AnvilRefusal) -> AnvilStamp {
        if block.isPartial { throw .streaming }
        if case let .choices(picked) = self, Set(picked.map(\.id)).count != picked.count { throw .pickedTwice }
        if case let .scale(values) = self { try Self.checkDials(values, of: block) }
        let (attributes, children, courtesy) = payload(for: block, shown: shown)
        var tail: [AnvilStamp.Attribute] = []
        if let at { tail.append(.init("at", at.ISO8601Format())) }
        if let by, !by.isEmpty { tail.append(.init("by", by)) }
        return AnvilStamp(
            block: block.id,
            kind: block.kind,
            attributes: attributes + tail,
            children: children,
            body: body ?? courtesy
        )
    }

    /// SPEC 8.1, the reference's order and words: a name the block has no
    /// dial for first, then each dial's notch in row order. Several strays
    /// name the first in sorted order, so the refusal does not depend on a
    /// dictionary's iteration order.
    private static func checkDials(_ values: [String: Int], of block: AnvilDocument.Parsed) throws(AnvilRefusal) {
        let names = Set(block.scales.map(\.name))
        if let stray = values.keys.filter({ !names.contains($0) }).min() { throw .notADial(name: stray) }
        let steps = steps(of: block)
        for dial in block.scales {
            if let notch = values[dial.name] ?? dial.value, !(1 ... steps).contains(notch) {
                throw .notANotch(dial: dial.name, value: notch, steps: steps)
            }
        }
    }

    /// SPEC 7.6: "replaced by `••••••` in the stamp record, the rendered
    /// receipt, and the tag. The transcript is a permanent artifact."
    static let mask = "••••••"

    private func payload(
        for block: AnvilDocument.Parsed, shown: [AnvilOption]
    ) -> ([AnvilStamp.Attribute], [AnvilStamp.Child], String) {
        switch self {
        case let .choice(option):
            return (
                [.init("value", option.id), .init("label", option.title)],
                [],
                "I picked \(option.title)."
            )

        case let .choices(picked):
            // Row order, whatever the click order, as the reference writes it
            // (`stampAnswer`): the same answer is the same stamp, byte for byte,
            // from the phone or from a bridge on a server. A pick the shown rows
            // do not hold keeps its place after them. A value picked twice
            // was refused before this (SPEC 8.1).
            let rank = Dictionary(shown.enumerated().map { ($1.id, $0) }, uniquingKeysWith: { first, _ in first })
            let options = picked.enumerated()
                .sorted { (rank[$0.element.id] ?? Int.max, $0.offset) < (rank[$1.element.id] ?? Int.max, $1.offset) }
                .map(\.element)
            var attributes: [AnvilStamp.Attribute] = [
                .init("values", options.map(\.id).joined(separator: ",")),
                .init("labels", options.map(\.title).joined(separator: ",")),
            ]
            // The defaults the shown rows hold, through the same index: a scan
            // of the rows per default is quadratic in the agent's list.
            let verdict = Self.defaultVerdict(
                preset: block.defaulted.filter { rank[$0] != nil },
                submitted: options.map(\.id)
            )
            if let verdict { attributes.append(.init("default", verdict)) }
            // SPEC 4.1.3: "I picked" over an answer the human only accepted is
            // the record claiming a choice nobody made.
            let said = Self.list(options.map(\.title))
            return (attributes, [], verdict == "accepted" ? "I kept the defaults: \(said)." : "I picked \(said).")

        case let .input(values):
            // Block order, not dictionary order, and an empty field is not
            // part of the answer. The mask is applied HERE, from the block's
            // own declaration, so a caller that passes the raw secret still
            // cannot put it in the transcript.
            //
            // SPEC 4.1.3: a pre-set switch the answer leaves out keeps its
            // default, the way a dial left alone keeps its notch. A Set, not
            // a scan of the defaults per field: quadratic in the agent's list.
            let preset = Set(block.defaulted)
            func value(of field: AnvilDocument.Field) -> String? {
                values[field.name] ?? (preset.contains(field.name) ? "true" : nil)
            }
            let children = block.fields.compactMap { field -> AnvilStamp.Child? in
                guard let value = value(of: field), !value.isEmpty else { return nil }
                return AnvilStamp.Child(
                    "field",
                    [.init("name", field.name)],
                    text: field.fieldType == .secret ? Self.mask : value
                )
            }
            // Only the switches are compared: typing a name is never
            // "changing a default".
            let on = block.fields.filter { $0.fieldType == .bool && value(of: $0) == "true" }.map(\.name)
            let verdict = Self.defaultVerdict(preset: block.defaulted, submitted: on)
            return (verdict.map { [.init("default", $0)] } ?? [], children, "I filled it in.")

        case let .scale(values):
            let steps = Self.steps(of: block)
            // Every notch is on the track: `checkDials` refused the rest.
            let dials = block.scales.compactMap { dial -> (AnvilDocument.Scale, Int)? in
                (values[dial.name] ?? dial.value).map { (dial, $0) }
            }
            let children = dials.map { dial, notch in
                AnvilStamp.Child("dial", [
                    .init("name", dial.name),
                    .init("value", "\(notch)"),
                    .init("norm", Self.norm(notch, steps: steps)),
                    .init("poles", "\(dial.low)|\(dial.high)"),
                ])
            }
            let said = dials.map { "\($0.0.name) to \($0.1) of \(steps)" }
            return ([.init("steps", "\(steps)")], children, "I set \(Self.list(said)).")

        case let .connect(state, granted, account):
            let provider = block.attributes["provider"] ?? "unknown"
            let asked = block.options
            let kept = asked.filter { granted.contains($0.id) }
            let refused = state == "partial" ? asked.filter { !granted.contains($0.id) } : []
            var attributes: [AnvilStamp.Attribute] = [.init("state", state), .init("provider", provider)]
            if !kept.isEmpty {
                attributes.append(.init("values", kept.map(\.id).joined(separator: ",")))
                attributes.append(.init("labels", kept.map(\.title).joined(separator: ",")))
            }
            if !refused.isEmpty { attributes.append(.init("refused", refused.map(\.id).joined(separator: ","))) }
            if let account { attributes.append(.init("account", account)) }
            let courtesy = switch state {
            case "connected": "I connected \(provider)."
            case "partial": "I connected \(provider), but not all of it."
            default: "I would rather not connect that."
            }
            return (attributes, [], courtesy)
        }
    }

    /// SPEC 4.1.3: `accepted` when the human submitted exactly what arrived
    /// checked, `changed` otherwise, nil when nothing arrived checked. Derived
    /// from the answer and the block, never claimed by the client, so a server
    /// can recompute it from an answer it does not trust.
    ///
    /// Compared as SETS: both sides are "which values are checked", so a list
    /// that repeats one (two written rows answering to `a`) must not turn an
    /// untouched answer into `changed` on a count.
    static func defaultVerdict(preset: [String], submitted: [String]) -> String? {
        guard !preset.isEmpty else { return nil }
        return Set(preset) == Set(submitted) ? "accepted" : "changed"
    }

    /// SPEC 4.8: default 5, range 2-11.
    static func steps(of block: AnvilDocument.Parsed) -> Int {
        min(max(Int(block.attributes["steps"] ?? "") ?? 5, 2), 11)
    }

    /// The notch as `0..1`, two places at most and no trailing zeros: `0.25`,
    /// `0.5`, `1`.
    static func norm(_ notch: Int, steps: Int) -> String {
        let value = Double(notch - 1) / Double(max(steps - 1, 1))
        return (value * 100).rounded() / 100 == value.rounded()
            ? "\(Int(value.rounded()))"
            : String(format: "%.2f", value).replacingOccurrences(of: "0+$", with: "", options: .regularExpression)
    }

    private static func list(_ items: [String]) -> String {
        switch items.count {
        case 0: "nothing"
        case 1: items[0]
        default: items.dropLast().joined(separator: ", ") + " and " + items[items.count - 1]
        }
    }
}
