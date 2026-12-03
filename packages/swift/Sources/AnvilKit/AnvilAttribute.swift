import Foundation

/// A header attribute as written (SPEC 3.2): a value, or the key alone.
///
/// The reference holds a bare key as the boolean `true` and a value as a
/// string. This is that distinction. Held as the TEXT "true", a bare `id` (and
/// `id=` with nothing after it) was the id "true", so every `@choice id` in a
/// conversation was one block; a bare `default` named a row called "true"; and
/// an authored `query="true"` or `alt="true"` read as bare.
///
/// An attribute that takes text reads `.bare` as no text (`text` is nil). A
/// switch such as `decorative` reads it as on. A warning that quotes a bare
/// key quotes it as `true`, as the reference's `String(true)` does.
public enum AnvilAttribute: Sendable, Hashable, ExpressibleByStringLiteral {
    /// `key`, or `key=` with nothing after it.
    case bare
    /// `key=value`, `key="value"` or `key='value'`. `key=""` is `.text("")`.
    case text(String)

    public init(stringLiteral value: String) {
        self = .text(value)
    }

    /// The written value; nil for a bare key.
    public var text: String? {
        switch self {
        case .bare: nil
        case let .text(value): value
        }
    }

    /// How a warning quotes it.
    var said: String { text ?? "true" }
}
