//! Sources lifted from the reference's `packages/parser/src/parse.test.ts`:
//! its `FIXTURES` and `HOSTILE` lists, and the literal input of every one of
//! its behavior tests. `totality.rs` walks every prefix of each;
//! `differential/` replays each against the reference.

const CHOICE: &str = "@choice id=deploy-target
? Where should I ship this?
: Staging is wiped nightly.
- prod   | Production  | live traffic, no undo
- !wipe  | Start over  | we bin the existing brand
- hold   | Nowhere yet";

const CARD: &str = "@card id=ANV-114 type=story status=flight as=14:02
? Payment retry ladder
: Three attempts, then dead-letter.
+ 5 pts | high | Sprint 24
- [x] ANV-115 | Retry scheduler | Ana
- [~] ANV-117 | Dead-letter queue | Kit
> Needs the SQS policy from infra.
> PR 482.
- [!] ANV-118 | Alerting hook | blocked on ANV-117
- [ ] ANV-119 | Metrics";

const CHART: &str = "@chart id=signups render=bar unit=k
? Signups by week
- W21 | 3.2
- W22 | 4.8 | launch
- W23 | 4.1";

const FLOW: &str = "@flow id=retry dir=right
? Payment retry ladder
- [x] charge | Charge  | 1st attempt
- [~] retry1 | Retry 1
- [!] dlq    | Dead letter | shape=round
- charge -> retry1 | fails
- retry1 -> dlq | 2h
- retry1 -> charge | recovered";

pub(crate) const FIXTURES: [&str; 11] = [
    CHOICE,
    CARD,
    CHART,
    FLOW,
    "@grid cols=3 min=16rem\n@card id=a\n? A\n- [x] one\n@stack\n@note\n> hi\n@end\n@end",
    "@board id=s max=2\n? Sprint\n- [ ] a | A\n- [~] b | B\n- [x] c | C",
    "@gallery id=m render=image\n- a | A | img=https://x.test/a.jpg",
    "@input id=c\n_ a* | longtext | Notes",
    "@scale id=t steps=7\n% a | Lo | Hi | 2",
    "@note tone=warn\n> careful",
    "@choice id=x\n- a | A | b=|c\\| | img=",
];

/// Malformed, hostile and degenerate sources, plus the generated ones in
/// [`hostile`].
const HOSTILE: [&str; 54] = [
    "",
    "\n\n\n",
    "@",
    "@@@@",
    "- ",
    "_ ",
    "% ",
    "?",
    "#",
    "@choice id=\n- ",
    "@choice id=\"unclosed\n- a | A",
    "|||||",
    "\\|\\|\\|",
    "@choice\n- \\|",
    "@scale\n% a | Lo | Hi | NaN",
    "@gallery\n- a | img=javascript:alert(1)",
    "@gallery\n- a | swatch=#fff;}</style><script>alert(1)</script>",
    "@end",
    "@end\n@end\n@end",
    "@card\n- [",
    "@card\n- []",
    "@card\n- [ ]",
    "@card\n- [ ] | | |",
    "@card\n- [x] a | b | 1/0",
    "@card\n- [x] a | b | 0/0",
    "@card\n>",
    "@card\n+",
    "@grid min=100vw;background:url(x)\n@card id=a",
    "@chart\n- ",
    "@chart\n- a | b",
    "@chart\n- | |",
    "@chart values=",
    "@chart values=,,,",
    "@chart values=a,b,c",
    "@chart max=constructor\n- a | 1",
    "@chart min=__proto__ goal=toString\n- a | 1",
    "@chart render=constructor\n- a | 1",
    "@chart max=1e999\n- a | 1",
    "@chart\n- a | 0\n- b | 0",
    "@flow\n- ->",
    "@flow\n- -> b",
    "@flow\n- a ->",
    "@flow\n- a -> a",
    "@flow\n- a -> b -> a",
    "@flow\n- a -- b -- a",
    "@flow\n- a | A | shape=__proto__",
    "@flow dir=constructor\n- a -> b",
    "@flow\n- [x] a -> b",
    "@flow\n- a -> b\n- a -> b\n- a -> b",
    "@grid gap=constructor\n@note\n> x",
    "@grid gap=__proto__\n@note\n> x",
    "@note tone=toString\n> x",
    "@card id=c type=__proto__\n- [x] a",
    "@gallery id=g render=constructor\n- a | A",
];

pub(crate) fn hostile() -> Vec<String> {
    let mut out: Vec<String> = HOSTILE.map(str::to_owned).into();
    out.push(format!("@choice\n{}", "- a | A\n".repeat(500)));
    out.push(format!("@grid\n{}@card id=a", "@stack\n".repeat(200)));
    out.push(format!("@card\n{}", "- [x] a\n".repeat(500)));
    // A dense cycle: the ranking relaxation must terminate on every one.
    let cycle: Vec<String> = (0..60)
        .map(|i| format!("- n{i} -> n{}", (i + 7) % 60))
        .collect();
    out.push(format!("@flow\n{}", cycle.join("\n")));
    out
}

/// The literal input of each behavior test in parse.test.ts.
pub(crate) const BEHAVIOR: [&str; 57] = [
    "@card id=c progress=99/99 done=99\n- [x] a\n- [ ] b\n- [ ] c",
    "@card id=c\n- [ ] a\n- [x] b\n- [~] c\n- [!] d\n- [/] e\n- [-] f",
    "@card id=c\n- [ ] Write the runbook",
    "@card id=c\n- [~] A | Story | Kit · 6/6\n- [ ] B | Other | 0/9",
    "@card id=c\n- [z] ANV-1 | Something",
    "@card id=c\n- ANV-1 | Something",
    "@card id=c\n+ a | b\n+ c",
    "@card id=c\n> orphan\n- [ ] a",
    "@card id=e\n- [~] A | Story A | 3/7\n- [x] B | Story B | 6/6\n- [ ] C | Story C",
    "@card id=e\n- [~] A | Story A | 9/4",
    "@chart id=c goal=120\n- a | 40",
    "@chart id=c max=100\n- a | 40",
    "@chart id=c max=50\n- a | 90",
    "@chart id=c min=0\n- a | 4",
    "@chart id=c min=99 max=100\n- a | 99.21\n- b | 99.99",
    "@chart id=c min=99.5\n- a | 99.21\n- b | 99.99",
    "@chart id=c values=3,5,4",
    "@chart id=c values=3,5,4\n- a | 9",
    "@chart id=c\n- [x] a | 4",
    "@chart id=c\n- 12\n- 14\n- 11",
    "@chart id=c\n- a | -4\n- b | 8",
    "@chart id=c\n- a | 4.8k",
    "@chart id=c\n- a | 96\n- b | 98",
    "@chart id=c\n- Mon | lots\n- Tue | 4",
    "@choice id=c\n- [x] a | A",
    "@choice id=c\nx = y + 1\n- a | A",
    "@choice id=x select=many danger submit=\"Ship it\"",
    "@choice id=x\n- a | A",
    "@choice id=x\n- a | Either \\| or | pick one",
    "@choice id=x\n# secret note\n- a | A",
    "@choice id=x\nplain words\n- a | A",
    "@choice\n- x | X",
    "@choice\n- y | Y",
    "@end",
    "@flow id=f\n- [x] a -> b",
    "@flow id=f\n- a -- b",
    "@flow id=f\n- a -> a",
    "@flow id=f\n- a -> b -> c -> d",
    "@flow id=f\n- a -> b\n- b -> c\n- a -> c",
    "@flow id=f\n- a -> b\n- b -> c\n- c -> a",
    "@flow id=f\n- a | A | shape=hexagon\n- a -> b",
    "@flow id=f\n- build -> test",
    "@flow id=f\n- dead-letter -> sink",
    "@flow id=f\n- multi--word | Label",
    "@gallery id=m render=swatch\n- ink | swatch=#111,#f5f2ea | Ink and paper | warm",
    "@grid cols=2\n@card id=a\n? A",
    "@grid id=nope\n@card id=a\n? A",
    "@grid\n? Title\n@end",
    "@grid\n@card id=a\n? A\n@end\n@card id=b\n? B",
    "@grid\n@stack\n@grid\n@card id=deep\n? Deep\n@end\n@end\n@card id=after\n? After",
    "@grid\n@stack\n@grid\n@card id=deep\n? Deep\n@end\n@end\n@end",
    "@input id=c\n_ legal* | text | Legal name | Acme Ltd\n_ notes | wat\n_ site | url",
    "@message channel=email to=\"a@x\"\n         from=\"b@x\" ask=\"Send?\"\n> hi",
    "@note\n> filler\n\n@choice\n- x | X",
    "@scale id=t steps=5\n% a | Lo | Hi | 99\n% b | Lo | Hi | -4\n% c | Lo | Hi",
    "@stack\n? This sprint\n@card id=a\n? A",
    "@wormhole id=x\n? hi",
];
