import Foundation

public extension AnvilAnswer {
    /// The stamp this answer sends back for `block`, per SPEC 6.2.
    ///
    /// - Parameters:
    ///   - at: when the human answered. Written as ISO 8601, so a stamp read
    ///     back days later still knows which day.
    ///   - by: who answered, where more than one human can act.
    ///   - body: the courtesy sentence. Nil writes the default one.
    /// - Throws: ``AnvilRefusal``, as the reference refuses and in its order
    ///   (SPEC 6.5): a block of a fence still arriving, a block with no id, an
    ///   answer for another kind of block, then the answer's own checks.
    func stamp(
        for block: AnvilDocument.Parsed, at: Date? = nil, by: String? = nil, body: String? = nil
    ) throws(AnvilRefusal) -> AnvilStamp {
        try stamp(for: block, offered: nil, at: at, by: by, body: body)
    }

    /// The stamp for a block whose rows came from `offered` (SPEC 4.1.2). Nil
    /// `offered` means the written rows were shown. Only a pick reads it: no
    /// function offers fields or dials.
    ///
    /// - Throws: ``AnvilRefusal`` as `stamp(for:at:by:body:)` does, and
    ///   ``AnvilRefusal/notQueried(function:)`` for rows from a function the
    ///   block's `query=` does not call.
    func stamp(
        for block: AnvilDocument.Parsed,
        offered: AnvilLiveOffer?,
        at: Date? = nil,
        by: String? = nil,
        body: String? = nil
    ) throws(AnvilRefusal) -> AnvilStamp {
        if block.isPartial { throw .streaming }
        // `block=` would name nothing: a grid, a stack, a stray `@end`'s note.
        if block.id.isEmpty { throw .noId }
        let (attributes, children, courtesy) = try payload(for: block, offered: offered)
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

    /// Every dial with the notch it is set to, in row order, checked as the
    /// reference checks and in its words (SPEC 6.5, 8.1): a name the block has
    /// no dial for first, the first in the order given, then each dial's notch.
    private static func dials(
        _ values: Named<Int>, _ given: [AnvilKey: Int], of block: AnvilDocument.Parsed
    ) throws(AnvilRefusal) -> [(dial: AnvilDocument.Scale, notch: Int)] {
        let names = Set(block.scales.map { AnvilKey($0.name) })
        if let stray = values.entries.first(where: { !names.contains(AnvilKey($0.name)) }) { throw .notADial(name: stray.name) }
        let steps = steps(of: block)
        return try block.scales.map { dial throws(AnvilRefusal) in
            let notch = given[AnvilKey(dial.name)] ?? dial.value
            guard (1 ... steps).contains(notch) else { throw .notANotch(dial: dial.name, value: notch, steps: steps) }
            return (dial, notch)
        }
    }

    /// A host's answer keyed as the reference keys it, scalar for scalar
    /// (`AnvilKey`): looked up by String, a field named `é` took the value
    /// sent for `e` + U+0301. A name given twice is badShape (SPEC 6.5): the
    /// reference's answer is an object, which cannot hold one name twice.
    private static func once<Value>(_ values: Named<Value>) throws(AnvilRefusal) -> [AnvilKey: Value] {
        var given: [AnvilKey: Value] = [:]
        for entry in values.entries where given.updateValue(entry.value, forKey: AnvilKey(entry.name)) != nil {
            throw .badShape(reason: "\"\(entry.name)\" is answered twice")
        }
        return given
    }

    /// SPEC 7.6: "replaced by `••••••` in the stamp record, the rendered
    /// receipt, and the tag. The transcript is a permanent artifact."
    static let mask = "••••••"

    typealias Payload = (attributes: [AnvilStamp.Attribute], children: [AnvilStamp.Child], body: String)

    private func payload(for block: AnvilDocument.Parsed, offered: AnvilLiveOffer?) throws(AnvilRefusal) -> Payload {
        switch self {
        // One pick or several, the block's select= decides the stamp's shape,
        // as it decides the reference's: `.choice` is how a select=one host
        // hands its pick over, not a second kind of answer.
        case let .choice(option):
            return try Self.pick([option.id], on: block, offered: offered)

        case let .choices(options):
            return try Self.pick(options.map(\.id), on: block, offered: offered)

        case let .input(values):
            return try Self.fill(values, on: block)

        case let .scale(values):
            let given = try Self.once(values)
            guard block.kind == AnvilKind.scale.rawValue else { throw .wrongKind(kind: block.kind, lacks: "dials") }
            let steps = Self.steps(of: block)
            let dials = try Self.dials(values, given, of: block)
            let children = dials.map { dial, notch in
                AnvilStamp.Child("dial", [
                    .init("name", dial.name),
                    .init("value", "\(notch)"),
                    .init("norm", Self.norm(notch, steps: steps)),
                    .init("poles", "\(dial.low)|\(dial.high)"),
                ])
            }
            let said = dials.map { "\($0.dial.name) to \($0.notch) of \(steps)" }
            return ([.init("steps", "\(steps)")], children, "I set \(Self.list(said)).")

        case let .connect(state, granted, account):
            // SPEC 6.5 order: the shape, then the kind, then the answer's own
            // checks. A state is one of three (SPEC 4.18.3); `sent` stamped.
            guard ["connected", "partial", "declined"].contains(where: { $0.isExactly(state) }) else {
                throw .badShape(reason: "\"\(state)\" is not a connect state: connected, partial or declined")
            }
            guard block.kind == AnvilKind.connect.rawValue else { throw .wrongKind(kind: block.kind, lacks: "scopes to grant") }
            let provider = block.attributes["provider"]?.text ?? "unknown"
            let asked = block.options
            let scopes = Set(asked.map { AnvilKey($0.id) })
            if let unknown = granted.first(where: { !scopes.contains(AnvilKey($0)) }) { throw .notOffered(value: unknown) }
            let given = Set(granted.map { AnvilKey($0) })
            let kept = asked.filter { given.contains(AnvilKey($0.id)) }
            let refused = state == "partial" ? asked.filter { !given.contains(AnvilKey($0.id)) } : []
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

    /// A pick on a `@choice` or `@gallery`, checked against the rows the human
    /// was shown (SPEC 6.5), in the reference's order.
    private static func pick(
        _ values: [String], on block: AnvilDocument.Parsed, offered: AnvilLiveOffer?
    ) throws(AnvilRefusal) -> Payload {
        guard AnvilKind(rawValue: block.kind)?.hasPickRows == true else {
            throw .wrongKind(kind: block.kind, lacks: "rows to pick")
        }
        // The stamp writes `query=` as the rows' source: only the function the
        // agent asked for can have offered them, and a block with no `query=`
        // was offered none.
        if let offered, block.liveSource?.fn != offered.fn { throw .notQueried(function: offered.fn) }
        // One row per value, the first winning, as the parser holds written
        // rows to: the host's rows are untrusted (SPEC 8.1), and two rows
        // answering to `a` stamped `values="a,a"` with two `<offered value="a">`.
        let rows = AnvilFirstOfEach.kept(offered?.rows ?? block.options, by: \.id)
        let shown = Set(rows.map { AnvilKey($0.id) })
        let chosen = Set(values.map { AnvilKey($0) })
        if chosen.count != values.count { throw .pickedTwice }
        // SPEC 4.1: a value holding a comma is offered for nothing, even by a
        // host that skipped AnvilLiveRows: values="a,b" for one row reads back as two.
        if let unknown = values.first(where: { !AnvilParser.pickableValue($0) || !shown.contains(AnvilKey($0)) }) {
            throw .notOffered(value: unknown)
        }
        // Row order, not click order, and the row's own label: the same answer
        // is the same stamp, from the phone or from a bridge on a server.
        let picked = rows.filter { chosen.contains(AnvilKey($0.id)) }
        let many = block.selectMany
        if !many, picked.count != 1 { throw .wrongCount }
        if many {
            let least = number(block, "min") ?? 1
            let most = number(block, "max") ?? rows.count
            if picked.count < least || picked.count > most {
                throw .outOfRange(picked: picked.count, min: least, max: most)
            }
        }

        let labels = picked.map(\.title)
        var attributes: [AnvilStamp.Attribute] = many
            ? [.init("values", picked.map(\.id).joined(separator: ",")), .init("labels", labels.joined(separator: ","))]
            : [.init("value", picked[0].id), .init("label", labels[0])]
        // SPEC 4.1.3: only the defaults the human was SHOWN count, so a live
        // block whose function did not return a defaulted row carries none.
        let verdict = defaultVerdict(
            preset: block.defaulted.filter { shown.contains(AnvilKey($0)) },
            submitted: picked.map(\.id)
        )
        if let verdict { attributes.append(.init("default", verdict)) }
        var children: [AnvilStamp.Child] = []
        if let offered {
            attributes.append(.init("query", offered.fn))
            children = rows.map(AnvilStamp.offeredChild)
        }
        // SPEC 4.1.3: "I picked" over an answer the human only accepted is the
        // record claiming a choice nobody made.
        let said = list(labels)
        return (attributes, children, verdict == "accepted" ? "I kept the defaults: \(said)." : "I picked \(said).")
    }

    /// An `@input`'s fields, each held to its own check (SPEC 4.3.1).
    ///
    /// Block order, not dictionary order, and an empty field is not part of
    /// the answer. The mask is applied HERE, from the block's own declaration,
    /// so a caller that passes the raw secret still cannot put it in the
    /// transcript. SPEC 4.1.3: a pre-set switch the answer leaves out keeps its
    /// default, the way a dial left alone keeps its notch.
    private static func fill(_ values: Named<String>, on block: AnvilDocument.Parsed) throws(AnvilRefusal) -> Payload {
        let given = try once(values)
        guard block.kind == AnvilKind.input.rawValue else { throw .wrongKind(kind: block.kind, lacks: "fields") }
        let names = Set(block.fields.map { AnvilKey($0.name) })
        // The first stray in the order given, as the reference names the
        // first key of its object.
        if let stray = values.entries.first(where: { !names.contains(AnvilKey($0.name)) }) { throw .notAField(name: stray.name) }
        let preset = Set(block.defaulted.map { AnvilKey($0) })
        var children: [AnvilStamp.Child] = []
        var on: [String] = []
        for field in block.fields {
            let key = AnvilKey(field.name)
            let value = given[key] ?? (preset.contains(key) ? "true" : "")
            if case let .failed(reason, error) = field.check(value) {
                throw .failsCheck(field: field.name, reason: error ?? reason.rawValue)
            }
            if field.fieldType == .bool, value == "true" { on.append(field.name) }
            if value.isEmpty { continue }
            children.append(AnvilStamp.Child(
                "field", [.init("name", field.name)], text: field.fieldType == .secret ? mask : value
            ))
        }
        // Only the switches are compared: typing a name is never "changing a
        // default".
        let verdict = defaultVerdict(preset: block.defaulted, submitted: on)
        return (verdict.map { [.init("default", $0)] } ?? [], children, "I filled it in.")
    }

    /// `min=` / `max=` as SPEC 11 reads a whole number; nil when absent or not one.
    private static func number(_ block: AnvilDocument.Parsed, _ key: String) -> Int? {
        block.attributes[key]?.text.flatMap(AnvilParser.wholeNumber)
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
        return Set(preset.map { AnvilKey($0) }) == Set(submitted.map { AnvilKey($0) }) ? "accepted" : "changed"
    }

    /// SPEC 4.8: the notch count the parser settled and wrote back onto
    /// `steps=`, 5 when none was written. Not clamped a second time: one
    /// number, resolved once, in the parser.
    static func steps(of block: AnvilDocument.Parsed) -> Int {
        block.attributes["steps"]?.text.flatMap(AnvilParser.wholeNumber) ?? 5
    }

    /// The notch as `0..1`, two places at most and no trailing zeros: `0.25`,
    /// `0.5`, `1`. Half up on the exact ratio, in integers (SPEC 6.2): `%.2f`
    /// rounded the tie `0.125` to even, `0.12`, where the reference says `0.13`.
    static func norm(_ notch: Int, steps: Int) -> String {
        let d = max(steps - 1, 1)
        let hundredths = (200 * (notch - 1) + d) / (2 * d)
        let (whole, cents) = hundredths.quotientAndRemainder(dividingBy: 100)
        if cents == 0 { return String(whole) }
        return cents % 10 == 0 ? "\(whole).\(cents / 10)" : "\(whole).\(cents < 10 ? "0" : "")\(cents)"
    }

    private static func list(_ items: [String]) -> String {
        switch items.count {
        case 0: "nothing"
        case 1: items[0]
        default: items.dropLast().joined(separator: ", ") + " and " + items[items.count - 1]
        }
    }
}
