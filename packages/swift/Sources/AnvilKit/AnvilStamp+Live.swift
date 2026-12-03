import Foundation

/// The rows a live block showed the human (SPEC 4.1.2). Handed to
/// `stamp(for:offered:)` so the record carries them: calling the function
/// again tomorrow returns tomorrow's rows, and law IV (SPEC 7.1) says the rows
/// the human chose BETWEEN are part of the record.
public struct AnvilLiveOffer: Sendable, Hashable {
    public let fn: String
    public let rows: [AnvilOption]

    public init(fn: String, rows: [AnvilOption]) {
        self.fn = fn
        self.rows = rows
    }
}

public extension AnvilAnswer {
    /// The stamp for a block whose rows came from `offered`. Nil `offered`
    /// means the written rows were shown, and the stamp is the plain one, as
    /// it is for an answer that picks no row: only a pick was offered rows.
    ///
    /// - Throws: ``AnvilRefusal/streaming`` for a block of a fence still
    ///   arriving (SPEC 5); ``AnvilRefusal/notQueried(function:)`` for rows
    ///   from a function the block's `query=` does not call.
    func stamp(
        for block: AnvilDocument.Parsed,
        offered: AnvilLiveOffer?,
        at: Date? = nil,
        by: String? = nil,
        body: String? = nil
    ) throws(AnvilRefusal) -> AnvilStamp {
        guard let offered, isPick else { return try stamp(for: block, at: at, by: by, body: body) }
        if block.isPartial { throw .streaming }
        // The stamp writes `query=` as the rows' source: only the function
        // the agent asked for can have offered them.
        guard block.liveSource?.fn == offered.fn else { throw .notQueried(function: offered.fn) }
        // SPEC 4.1.3: only the defaults the human was SHOWN count, so the
        // verdict is taken against the live rows. One row per value, the first
        // winning, as the parser holds written rows to: the host's rows are
        // untrusted (SPEC 8.1), and two rows answering to `a` stamped
        // `values="a,a"` with two `<offered value="a">`.
        let shown = AnvilFirstOfEach.kept(offered.rows, by: \.id)
        let plain = try stamp(for: block, shown: shown, at: at, by: by, body: body)
        // `query=` sits with the payload, ahead of `at` and `by`, which close
        // every stamp.
        let tail: Set<String> = ["at", "by"]
        let payload = plain.attributes.filter { !tail.contains($0.key) }
        let closing = plain.attributes.filter { tail.contains($0.key) }
        return AnvilStamp(
            block: plain.block,
            kind: plain.kind,
            attributes: payload + [.init("query", offered.fn)] + closing,
            children: shown.map(AnvilStamp.offeredChild) + plain.children,
            body: plain.body
        )
    }

    /// A row pick: the only answer a function's rows can be offered for.
    private var isPick: Bool {
        switch self {
        case .choice, .choices: true
        default: false
        }
    }
}

public extension AnvilStamp {
    /// The function a live block's rows came from, when they did.
    var query: String? { attribute("query") }

    /// The rows the human was shown, read back from `<offered>`, in order. Nil
    /// when the stamp has none, which means the block's written rows were the
    /// ones shown: draw those.
    var offered: [AnvilOption]? {
        let rows = children.filter { $0.name == "offered" }.compactMap { child -> AnvilOption? in
            guard let value = child.attribute("value"), !value.isEmpty else { return nil }
            var attributes: [String: String] = [:]
            for key in Self.offeredFaceKeys {
                if let v = child.attribute(key) { attributes[key] = v }
            }
            return AnvilOption(
                id: value,
                title: child.attribute("label") ?? value,
                subtitle: child.attribute("hint"),
                destructive: child.attribute("danger") == "true",
                attributes: attributes
            )
        }
        return rows.isEmpty ? nil : rows
    }

    /// What a row looks like, beyond its words. Written in this order.
    internal static let offeredFaceKeys = ["img", "swatch", "font", "sample", "alt"]

    internal static func offeredChild(_ row: AnvilOption) -> Child {
        var attributes: [Attribute] = [.init("value", row.id), .init("label", row.title)]
        if let hint = row.subtitle, !hint.isEmpty { attributes.append(.init("hint", hint)) }
        for key in offeredFaceKeys {
            if let v = row.attributes[key], !v.isEmpty { attributes.append(.init(key, v)) }
        }
        if row.destructive { attributes.append(.init("danger", "true")) }
        return Child("offered", attributes)
    }
}
