import Foundation

/// Stamps read back out of a turn's text.
///
/// A transcript is where a stamp LIVES (SPEC 7.1, law II: "the stamp lives on
/// the server"), so a client that wants to know whether a block is answered
/// reads the human turns it already has. This is that reader: the inverse of
/// `AnvilStamp.xml`, and nothing looser.
///
/// The input is untrusted text (SPEC 8.1) typed by whoever could type into the
/// conversation. So the reader is TOTAL, like the parser: no throw path, and
/// anything that is not a well-formed stamp is left in the prose, where it is
/// drawn as the words it is rather than dropped.
public struct AnvilStampRead: Sendable, Equatable {
    /// Every well-formed `<stamp>` in the turn, in touch order.
    public let stamps: [AnvilStamp]
    /// The turn with the stamps taken out, trimmed as JavaScript's `trim()`
    /// trims. Empty for a turn that was only stamps -- which then renders as
    /// the blocks it answered and nowhere else (SPEC 6.3).
    public let prose: String

    public var isOnlyStamps: Bool { !stamps.isEmpty && prose.isEmpty }
}

public extension AnvilStamp {
    /// Reads every stamp out of `text`, by SPEC 6.2's reading rule.
    ///
    /// A tag is read only when it is the shape the stamp writes:
    /// double-quoted attributes, each after white space and each named once,
    /// a `block=` and `kind=` that are not blank among them; child elements, each
    /// self-closing or closed by its own name; then the body; then
    /// `</stamp>`. Anything else is prose, so a label that tried to close the
    /// tag and forge a second `by=` makes the tag unreadable instead of
    /// letting one of the two win.
    ///
    /// Scalar by scalar, like the writer: read as Characters, a `"` with a
    /// combining mark on it was no quote, so an attribute ran on past it.
    static func read(_ text: String) -> AnvilStampRead {
        var stamps: [AnvilStamp] = []
        var prose = String.UnicodeScalarView()
        var rest = Substring(text).unicodeScalars
        while let open = rest.firstRange(of: "<stamp".unicodeScalars) {
            prose.append(contentsOf: rest[rest.startIndex ..< open.lowerBound])
            var scanner = StampScanner(rest[open.upperBound...])
            if let stamp = scanner.stamp() {
                stamps.append(stamp)
                rest = scanner.rest
            } else {
                // A refused tag is prose, and the scan goes on after its
                // `<stamp`: a stamp nested in it is read on its own.
                prose.append(contentsOf: rest[open])
                rest = rest[open.upperBound...]
            }
        }
        prose.append(contentsOf: rest)
        // JavaScript's trim() (SPEC 6.2): `.whitespacesAndNewlines` took a
        // U+0085, a letter to JavaScript, and called the turn only stamps,
        // and kept a U+FEFF, which JavaScript trims.
        return AnvilStampRead(stamps: stamps, prose: String(prose).jsTrimmed)
    }
}

/// A forward-only cursor over the XML a stamp is written in. Every delimiter
/// is one ASCII scalar, so a scan by scalar finds each one where the writer
/// put it.
private struct StampScanner {
    private(set) var rest: Substring.UnicodeScalarView

    init(_ rest: Substring.UnicodeScalarView) { self.rest = rest }

    /// XML's white space: what separates attributes and pads the body.
    static func isSpace(_ c: Unicode.Scalar) -> Bool {
        c == " " || c == "\t" || c == "\n" || c == "\r"
    }

    /// What ends a name: white space or one of `=></"'&`.
    static func endsName(_ c: Unicode.Scalar) -> Bool {
        isSpace(c) || "=></\"'&".unicodeScalars.contains(c)
    }

    mutating func eat(_ s: String) -> Bool {
        guard rest.starts(with: s.unicodeScalars) else { return false }
        rest = rest.dropFirst(s.unicodeScalars.count)
        return true
    }

    /// Skips white space; whether there was any.
    @discardableResult
    mutating func space() -> Bool {
        let after = rest.drop(while: Self.isSpace)
        defer { rest = after }
        return after.startIndex != rest.startIndex
    }

    mutating func name() -> Substring.UnicodeScalarView? {
        let name = rest.prefix { !Self.endsName($0) }
        rest = rest[name.endIndex...]
        return name.isEmpty ? nil : name
    }

    /// A stamp after its `<stamp`: attributes, children, body, `</stamp>`.
    mutating func stamp() -> AnvilStamp? {
        guard let (attributes, closed) = attributes(), !closed else { return nil }
        // Blank once trimmed is no name: `block=" "` named no block the
        // writer could have stamped (an id like that is no id, SPEC 11).
        func named(_ key: String) -> String? {
            attributes.first { $0.key.isExactly(key) }.map(\.value).flatMap { $0.jsTrimmed.isEmpty ? nil : $0 }
        }
        guard let block = named("block"), let kind = named("kind") else { return nil }
        var children: [AnvilStamp.Child] = []
        while true {
            space()
            if rest.starts(with: "</".unicodeScalars) || !eat("<") { break }
            guard let child = element() else { return nil }
            children.append(child)
        }
        // The body runs to the next `<`, which must close the stamp: the
        // stamp escapes every `<` it writes in a body.
        guard let end = rest.firstIndex(of: "<") else { return nil }
        let body = Self.unescape(Self.trimmed(rest[..<end]))
        rest = rest[end...]
        guard close("stamp".unicodeScalars[...]) else { return nil }
        return AnvilStamp(
            block: block,
            kind: kind,
            attributes: attributes.filter { !$0.key.isExactly("block") && !$0.key.isExactly("kind") },
            children: children,
            body: body
        )
    }

    /// A child after its `<`. A nested `stamp` refuses the tag: a second
    /// reader would take it for a tag of its own.
    mutating func element() -> AnvilStamp.Child? {
        guard let name = name(), !name.elementsEqual("stamp".unicodeScalars),
              let (attributes, closed) = attributes()
        else { return nil }
        if closed { return .init(String(name), attributes) }
        guard let end = rest.firstIndex(of: "<") else { return nil }
        let text = Self.unescape(rest[..<end])
        rest = rest[end...]
        guard close(name) else { return nil }
        return .init(String(name), attributes, text: text)
    }

    /// `</name>`, white space allowed before the `>`.
    mutating func close(_ name: Substring.UnicodeScalarView) -> Bool {
        guard eat("</"), rest.starts(with: name) else { return false }
        rest = rest.dropFirst(name.count)
        space()
        return eat(">")
    }

    /// `key="value"` pairs, each after white space, to `>` or `/>`, and
    /// whether the tag closed itself. A key written twice refuses the tag:
    /// the second is how a forged attribute reads, and neither copy can be
    /// trusted. XML refuses `<` in a value, and the stamp escapes it.
    mutating func attributes() -> (attributes: [AnvilStamp.Attribute], closed: Bool)? {
        var found: [AnvilStamp.Attribute] = []
        var keys: Set<AnvilKey> = []
        while true {
            let spaced = space()
            if eat(">") { return (found, false) }
            if eat("/>") { return (found, true) }
            guard spaced, let key = name() else { return nil }
            space()
            guard eat("=") else { return nil }
            space()
            guard eat("\""), let end = rest.firstIndex(of: "\"") else { return nil }
            let raw = rest[..<end]
            guard !raw.contains("<"), keys.insert(AnvilKey(String(key))).inserted else { return nil }
            rest = rest[rest.index(after: end)...]
            found.append(.init(String(key), Self.unescape(raw)))
        }
    }

    static func trimmed(_ s: Substring.UnicodeScalarView) -> Substring.UnicodeScalarView {
        let head = s.drop(while: isSpace)
        guard let last = head.lastIndex(where: { !isSpace($0) }) else { return head[head.endIndex...] }
        return head[...last]
    }

    static let entities: [(entity: String.UnicodeScalarView, scalar: Unicode.Scalar)] = [
        ("&amp;".unicodeScalars, "&"),
        ("&quot;".unicodeScalars, "\""),
        ("&lt;".unicodeScalars, "<"),
        ("&gt;".unicodeScalars, ">"),
        ("&#10;".unicodeScalars, "\n"),
        ("&#13;".unicodeScalars, "\r"),
        ("&#9;".unicodeScalars, "\t"),
    ]

    /// The inverse of the stamp's escaping, in one pass, entity by entity:
    /// `&amp;lt;` is `&lt;`. An `&` that opens none of the seven is kept as
    /// written, so `&apos;` stays `&apos;`.
    static func unescape(_ s: Substring.UnicodeScalarView) -> String {
        var out = String.UnicodeScalarView()
        var rest = s
        while let amp = rest.firstIndex(of: "&") {
            out.append(contentsOf: rest[..<amp])
            rest = rest[amp...]
            if let known = entities.first(where: { rest.starts(with: $0.entity) }) {
                out.append(known.scalar)
                rest = rest.dropFirst(known.entity.count)
            } else {
                out.append("&")
                rest = rest.dropFirst()
            }
        }
        out.append(contentsOf: rest)
        return String(out)
    }
}
