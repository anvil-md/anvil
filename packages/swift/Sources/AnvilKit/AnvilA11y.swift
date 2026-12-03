import Foundation

/// What a block is to assistive technology (SPEC 9.13). A port of
/// `packages/parser/src/a11y.ts`, held to the same corpus cases.
///
/// Inferred first, authored second: the `?` prompt is the name and the `:`
/// subtext the description, and `alt=` / `desc=` replace them only when the
/// visible text is not enough. A SwiftUI host maps these straight onto
/// `accessibilityLabel`, `accessibilityHint` and `accessibilityHidden`, and
/// posts an announcement on arrival when `live` is not `.off`.
public struct AnvilA11y: Sendable, Hashable {
    public enum Live: String, Sendable, CaseIterable { case off, polite, assertive }

    /// `alt=`, else the prompt. Empty for a bare note.
    public let label: String
    /// `desc=`, else the subtext.
    public let description: String
    public let live: Live
    /// True only for `decorative` on a block that asks nothing.
    public let hidden: Bool
    /// True when `label` came from `alt=`. A host sets an explicit
    /// accessibility label only then; otherwise the visible prompt already is one.
    public let labelAuthored: Bool
    public let descriptionAuthored: Bool
}

enum AnvilA11yRules {
    static let askKinds: Set<AnvilKind> = [.choice, .gallery, .input, .scale, .upload, .link, .order, .connect]

    static func asks(kind: AnvilKind?, attributes: [String: AnvilAttribute]) -> Bool {
        guard let kind else { return false }
        if askKinds.contains(kind) { return true }
        if kind == .card || kind == .message { return !(attributes["ask"]?.text ?? "").isEmpty }
        return false
    }

    static func liveMode(_ attributes: [String: AnvilAttribute]) -> AnvilA11y.Live? {
        attributes["live"]?.text.flatMap { AnvilA11y.Live(rawValue: $0.lowercased()) }
    }

    /// The one inferred announcement: a danger note, the block an agent uses
    /// for "production is down".
    static func inferredLive(kind: AnvilKind?, attributes: [String: AnvilAttribute]) -> AnvilA11y.Live {
        kind == .note && attributes["tone"] == "danger" ? .assertive : .off
    }

    /// A switch: a bare `decorative` is on, and only `decorative=false` is off.
    static func isDecorative(_ attributes: [String: AnvilAttribute]) -> Bool {
        guard let value = attributes["decorative"] else { return false }
        return value != "false"
    }

    /// `alt=` or `desc=` when it holds words. A bare key holds none, and
    /// `alt="true"` is the word true.
    static func words(_ attributes: [String: AnvilAttribute], _ key: String) -> String? {
        guard let value = attributes[key]?.text, !value.jsTrimmed.isEmpty else { return nil }
        return value.jsTrimmed
    }

    static func problems(kind: AnvilKind?, attributes: [String: AnvilAttribute], line: Int?) -> [AnvilWarning] {
        var out: [AnvilWarning] = []
        for key in ["alt", "desc"] where attributes[key] != nil && words(attributes, key) == nil {
            out.append(AnvilWarning("\(key)= needs words; it is ignored", line: line))
        }
        if let live = attributes["live"], liveMode(attributes) == nil {
            let fallback = inferredLive(kind: kind, attributes: attributes).rawValue
            out.append(AnvilWarning(
                "live=\"\(live.said)\" is not one of off, polite, assertive; the block is announced as \(fallback)",
                line: line
            ))
        }
        if isDecorative(attributes) {
            if kind?.isContainer == true {
                out.append(AnvilWarning(
                    "decorative on a @\(kind?.rawValue ?? "") would hide every block inside it; it is ignored", line: line
                ))
            } else if asks(kind: kind, attributes: attributes) {
                out.append(AnvilWarning(
                    "decorative is ignored: a question cannot be hidden from a screen reader while the agent waits for its answer",
                    line: line
                ))
            }
        }
        return out
    }
}

public extension AnvilDocument.Parsed {
    var a11y: AnvilA11y {
        let resolved = AnvilKind(rawValue: kind)
        let alt = AnvilA11yRules.words(attributes, "alt")
        let desc = AnvilA11yRules.words(attributes, "desc")
        return AnvilA11y(
            label: alt ?? prompt,
            description: desc ?? subtext ?? "",
            live: AnvilA11yRules.liveMode(attributes) ?? AnvilA11yRules.inferredLive(kind: resolved, attributes: attributes),
            hidden: AnvilA11yRules.isDecorative(attributes)
                && !AnvilA11yRules.asks(kind: resolved, attributes: attributes)
                && resolved?.isContainer != true,
            labelAuthored: alt != nil,
            descriptionAuthored: desc != nil
        )
    }
}

public extension AnvilOption {
    /// The row's accessible name: its `alt=` cell, else its title.
    var accessibleName: String {
        let alt = attributes["alt"]?.trimmingCharacters(in: .whitespaces) ?? ""
        return alt.isEmpty ? title : alt
    }
}
