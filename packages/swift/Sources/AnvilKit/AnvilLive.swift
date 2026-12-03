import Foundation

/// Live rows (SPEC 4.1.2). A port of `packages/parser/src/live.ts`, held to the
/// same corpus cases.
///
/// `query="calendar.free date=2026-11-20"` names a READ-ONLY function the host
/// owns. The host calls it once, when the block becomes answerable, and its
/// rows replace the written ones; the written rows are the fallback. The model
/// is never in the loop, and the stamp records every row that was offered
/// (`AnvilLiveOffer`), because calling the function again tomorrow returns
/// tomorrow's rows.
public struct AnvilLiveSource: Sendable, Hashable {
    /// Dotted lowercase: `calendar.free`.
    public let fn: String
    /// As written. Strings, always: the host's schema types them.
    public let args: [String: String]
}

public extension AnvilDocument.Parsed {
    /// The function this block's rows come from, or nil.
    var liveSource: AnvilLiveSource? {
        AnvilLiveRules.source(kind: kind, attributes: attributes)
    }
}

enum AnvilLiveRules {
    static let kinds = Set(AnvilKind.allCases.filter(\.hasPickRows).map(\.rawValue))
    static let maxArgs = 12

    /// What `query=` says, or nil when it says nothing usable. A bare `query`
    /// names nothing; `query="true"` names the function `true`.
    static func raw(_ attributes: [String: AnvilAttribute]) -> String? {
        guard let trimmed = attributes["query"]?.text?.jsTrimmed, !trimmed.isEmpty else { return nil }
        return trimmed
    }

    static func source(kind: String, attributes: [String: AnvilAttribute]) -> AnvilLiveSource? {
        guard let raw = raw(attributes), kinds.contains(kind) else { return nil }
        let words = raw.jsWords
        guard let head = words.first, isFunctionName(head) else { return nil }
        var args: [String: String] = [:]
        for arg in arguments(in: words.dropFirst().joined(separator: " ")).matches {
            guard args.count < maxArgs, args[arg.key] == nil else { continue }
            args[arg.key] = arg.value
        }
        return AnvilLiveSource(fn: head, args: args)
    }

    static func problems(kind: String, attributes: [String: AnvilAttribute], hasRows: Bool, line: Int?) -> [AnvilWarning] {
        guard attributes["query"] != nil else { return [] }
        guard let raw = raw(attributes) else {
            return [AnvilWarning("query= names no function; the written rows are shown", line: line)]
        }
        guard kinds.contains(kind) else {
            return [AnvilWarning("query= only fills @choice and @gallery rows; on @\(kind) it is ignored", line: line)]
        }
        let words = raw.jsWords
        let head = words.first ?? ""
        guard isFunctionName(head) else {
            return [AnvilWarning(
                "query=\"\(head)\" is not a function name like calendar.free; the written rows are shown", line: line
            )]
        }
        var out: [AnvilWarning] = []
        let scan = arguments(in: words.dropFirst().joined(separator: " "))
        let stray = scan.stray.jsTrimmed
        if !stray.isEmpty { out.append(AnvilWarning("query= arguments are key=value; \"\(stray)\" is ignored", line: line)) }
        var seen: Set<String> = []
        var twice: String?
        for arg in scan.matches {
            if seen.contains(arg.key), twice == nil { twice = arg.key }
            seen.insert(arg.key)
        }
        if let twice { out.append(AnvilWarning("query= names \(twice) twice; the first is used", line: line)) }
        if seen.count > maxArgs {
            out.append(AnvilWarning("query= takes at most \(maxArgs) arguments; the rest are ignored", line: line))
        }
        if !hasRows {
            out.append(AnvilWarning(
                "query=\(head) has no written rows to fall back on; a host without it shows no options", line: line
            ))
        }
        return out
    }

    /// `[a-z][a-z0-9_]*` segments joined by dots.
    static func isFunctionName(_ s: String) -> Bool {
        let segments = s.split(separator: ".", omittingEmptySubsequences: false)
        return !segments.isEmpty && segments.allSatisfy { segment in
            guard let first = segment.first, first.isASCII, first.isLowercase else { return false }
            return segment.allSatisfy { $0.isASCII && ($0.isLowercase || $0.isNumber || $0 == "_") }
        }
    }

    struct Argument { let key: String, value: String }

    /// The reference's `([A-Za-z_][\w-]*)=(?:"([^"]*)"|'([^']*)'|(\S+))`,
    /// scanned the way a global regex scans: try at each position, and on a
    /// miss move one scalar on. By scalar with JavaScript's `\s`: read by
    /// Character, a quote with a combining mark on it closed nothing and a
    /// U+0085 ended a value the reference reads on through.
    static func arguments(in text: String) -> (matches: [Argument], stray: String) {
        let scalars = Array(text.unicodeScalars)
        var matches: [Argument] = []
        var stray = String.UnicodeScalarView()
        var i = 0
        while i < scalars.count {
            if let (arg, end) = argument(scalars, at: i) {
                matches.append(arg)
                i = end
            } else {
                stray.append(scalars[i])
                i += 1
            }
        }
        return (matches, String(stray))
    }

    private static func argument(_ s: [Unicode.Scalar], at start: Int) -> (Argument, Int)? {
        let isWord = { (c: Unicode.Scalar) in AnvilPattern.CharSet.word.contains(c.value) }
        guard start < s.count, s[start] == "_" || (isWord(s[start]) && !("0" ... "9").contains(s[start])) else { return nil }
        var j = start + 1
        while j < s.count, isWord(s[j]) || s[j] == "-" { j += 1 }
        guard j < s.count, s[j] == "=" else { return nil }
        let key = String(String.UnicodeScalarView(s[start ..< j]))
        let k = j + 1
        guard k < s.count else { return nil }
        if s[k] == "\"" || s[k] == "'", let close = s[(k + 1)...].firstIndex(of: s[k]) {
            return (Argument(key: key, value: String(String.UnicodeScalarView(s[(k + 1) ..< close]))), close + 1)
        }
        var end = k
        while end < s.count, !String.isJSSpace(s[end]) { end += 1 }
        guard end > k else { return nil }
        return (Argument(key: key, value: String(String.UnicodeScalarView(s[k ..< end]))), end)
    }
}
