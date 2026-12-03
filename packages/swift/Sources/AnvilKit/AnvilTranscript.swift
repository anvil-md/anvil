import Foundation

/// A conversation, read for its ANVIL state.
///
/// Hosts differ in everything except this: a list of turns, in order, some
/// written by the agent (which may ask with blocks) and some by humans (which
/// may answer with stamps). Owner chat, a meeting's chat, a support widget --
/// each hands its turns here and gets back the same answer.
///
/// Markdown is the host's business. The agent turn arrives as the SOURCES of
/// its ```anvil fences, already cut out by whatever markdown parser the host
/// renders with, so this never second-guesses what the host drew.
public struct AnvilTranscript: Sendable {
    public enum Turn: Sendable {
        /// An agent turn: the source of each ```anvil fence in it, in order.
        case agent(id: String, fences: [String])
        /// A human turn, as sent. `by` is the host's name for its author and
        /// `at` its time, each used when the stamp itself does not say.
        case human(id: String, text: String, by: String? = nil, at: Date? = nil)
    }

    /// How each block resolved. First in history order wins.
    public let ledger: AnvilLedger
    /// Every block id an agent turn asked, for knowing what is on screen.
    /// Ids are compared scalar for scalar, as the reference compares them.
    public let asked: Set<AnvilKey>
    /// Per human turn that carried a stamp, by turn id: what is left to draw.
    public let folds: [AnvilKey: Fold]
    /// What the turns got wrong. Today one thing: human turns that share an
    /// id, none of which is folded.
    public let warnings: [AnvilWarning]

    /// What a human turn with stamps in it renders as (SPEC 6.3).
    public struct Fold: Sendable, Equatable {
        /// The words around the stamps. Drawn as the turn.
        public let prose: String
        /// Stamps whose block is not in this transcript -- an answer to a
        /// question scrolled out of history. Folding those away would be
        /// "parsed and then not drawn", so their courtesy sentence stays.
        public let orphans: [AnvilStamp]

        /// A turn that is only stamps, all folded into blocks on screen.
        public var isHidden: Bool { prose.isEmpty && orphans.isEmpty }
    }

    public init(_ turns: [Turn]) {
        var ledger = AnvilLedger()
        var asked: Set<AnvilKey> = []
        var stamped: [(turn: String, read: AnvilStampRead)] = []
        // Every human turn's id, stamped or not: a host finds a fold by its
        // turn's id, so a turn with no stamp sharing one would be drawn with
        // another turn's fold.
        var humans: [String] = []

        for turn in turns {
            switch turn {
            case let .agent(_, fences):
                for block in fences.flatMap({ AnvilParser.parse($0).blocks }).flatMap(Self.flatten) {
                    if block.kind == AnvilKind.void.rawValue {
                        // `@void id=<target>`: the id names the block it withdraws.
                        if !block.derivedId {
                            ledger.void(block.id, reason: block.attributes["reason"]?.text ?? "Withdrawn")
                        }
                    } else if !block.isContainer {
                        asked.insert(AnvilKey(block.id))
                    }
                }
            case let .human(id, text, by, at):
                humans.append(id)
                let read = AnvilStamp.read(text)
                guard !read.stamps.isEmpty else { continue }
                for stamp in read.stamps { ledger.record(Self.attributed(stamp, by: by, at: at)) }
                stamped.append((id, read))
            }
        }

        self.ledger = ledger
        self.asked = asked
        // A fold is found by its turn's id, so an id two human turns share
        // finds one fold for both. Kept, the first turn's fold drew the second
        // in the first one's words; built with `uniqueKeysWithValues`, it
        // trapped. So a shared id gets no fold: each of its turns is drawn as
        // sent, and that is said once per id. Every stamp is in the ledger
        // either way; it is keyed by block, not by turn.
        var seen: Set<AnvilKey> = []
        var unfolded: Set<AnvilKey> = []
        var shared: [String] = []
        for id in humans where !seen.insert(AnvilKey(id)).inserted {
            if unfolded.insert(AnvilKey(id)).inserted { shared.append(id) }
        }
        var folds: [AnvilKey: Fold] = [:]
        for (turn, read) in stamped where !unfolded.contains(AnvilKey(turn)) {
            folds[AnvilKey(turn)] = Fold(prose: read.prose, orphans: read.stamps.filter { !asked.contains(AnvilKey($0.block)) })
        }
        let warnings = shared.map {
            AnvilWarning("more than one turn has the id \"\($0)\"; none of them is folded, each is drawn as sent")
        }
        self.folds = folds
        self.warnings = warnings
    }

    /// A stamp that does not say who answered, or when, takes its turn's
    /// author and time. One that does keeps its own word: it was written at
    /// the moment of the answer, and the turn may have been delivered hours
    /// later, or by a relay.
    static func attributed(_ stamp: AnvilStamp, by author: String?, at time: Date?) -> AnvilStamp {
        var added: [AnvilStamp.Attribute] = []
        if stamp.at == nil, let time { added.append(.init("at", time.ISO8601Format())) }
        if stamp.by == nil, let author, !author.isEmpty { added.append(.init("by", author)) }
        guard !added.isEmpty else { return stamp }
        return AnvilStamp(
            block: stamp.block,
            kind: stamp.kind,
            attributes: stamp.attributes + added,
            children: stamp.children,
            body: stamp.body
        )
    }

    private static func flatten(_ block: AnvilDocument.Parsed) -> [AnvilDocument.Parsed] {
        [block] + block.children.flatMap(flatten)
    }
}
