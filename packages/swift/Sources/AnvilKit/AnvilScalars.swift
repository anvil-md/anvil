import Foundation

/// Text read the reference's way.
///
/// The reference is JavaScript. It matches a delimiter by code unit, trims
/// and folds ECMAScript whitespace, and splits a source on `\n` alone. A
/// Swift `String` is read in Characters, extended grapheme clusters, and a
/// combining mark joins the delimiter before it into one Character: `"` +
/// U+0301 is not `"`, so it went into a stamp unescaped and closed the
/// attribute, and `|` + U+0301 split no cell. Every delimiter scan in
/// AnvilKit goes through these, which work on Unicode scalars.
extension String {
    /// ECMAScript WhiteSpace and LineTerminator: JavaScript's `\s`, the set
    /// `trim()` takes. Not `.whitespaces` (no U+FEFF, no `\r`), and not
    /// `.whitespacesAndNewlines` (which takes U+0085, a letter to JavaScript).
    static func isJSSpace(_ scalar: Unicode.Scalar) -> Bool {
        AnvilPattern.CharSet.space.contains(scalar.value)
    }

    /// JavaScript's `trim()`.
    var jsTrimmed: String {
        let s = unicodeScalars
        guard let start = s.firstIndex(where: { !Self.isJSSpace($0) }),
              let end = s.lastIndex(where: { !Self.isJSSpace($0) })
        else { return "" }
        return String(s[start ... end])
    }

    /// `replace(/\s+/g, ' ').trim()`: every run of JavaScript whitespace one
    /// space, none at either end.
    var jsSpaceFolded: String {
        var out = String.UnicodeScalarView()
        var gap = false
        for scalar in unicodeScalars {
            if Self.isJSSpace(scalar) {
                gap = true
                continue
            }
            if gap, !out.isEmpty { out.append(" ") }
            gap = false
            out.append(scalar)
        }
        return String(out)
    }

    /// Whether the first scalar is `scalar`: `startsWith` for one character.
    func starts(withScalar scalar: Unicode.Scalar) -> Bool {
        unicodeScalars.first == scalar
    }

    /// Everything after the first scalar.
    var droppingFirstScalar: String {
        String(unicodeScalars.dropFirst())
    }

    /// `split(separator)` as JavaScript splits: on every occurrence of the
    /// scalar, empty pieces kept.
    func jsSplit(_ separator: Unicode.Scalar) -> [String] {
        unicodeScalars.split(separator: separator, omittingEmptySubsequences: false).map { String($0) }
    }

    /// `trim().split(/\s+/)` on text that is not blank: the runs between
    /// JavaScript whitespace.
    var jsWords: [String] {
        unicodeScalars.split(whereSeparator: Self.isJSSpace).map { String($0) }
    }

    /// The text before and after the first `separator`, or nil.
    func splitOnce(_ separator: Unicode.Scalar) -> (before: String, after: String)? {
        let s = unicodeScalars
        guard let at = s.firstIndex(of: separator) else { return nil }
        return (String(s[s.startIndex ..< at]), String(s[s.index(after: at)...]))
    }
}
