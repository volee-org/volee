//! An invented change, for the demo and for the tests of the window: the
//! refunds of the mock-ups of volee 0.33.0. Every name, file and number is
//! made up; nothing here was read from a repository.

use volee_proto::change::{
    Anchor, ChangeTree, Counts, FileChange, FileDiff, Group, Hunk, Line, LineKind, Remark,
    RemarkState, Remarks, Rest, Sending, Span, Status,
};

use std::fmt::Write as _;

use super::{Answer, Asked};

/// The commit the invented change starts from, and the one it ends at.
const FROM: &str = "1d0f9aa4c2e17b5a9d3f6e8b0c4a7d1e5f9b2c6a";
const TO: &str = "4f1c2ab7d9e03a6c5b8f1d4e7a0c3b6d9e2f5a8c";

/// The file whose diff is written whole.
pub(crate) const GATEWAY: &str = "packages/payments/src/gateway.ts";
/// A file whose diff is longer than what is loaded at once.
pub(crate) const LONG: &str = "packages/api/openapi.yaml";
/// A file in another language, with a comment over two lines.
pub(crate) const LEDGER: &str = "packages/ledger/src/entry.rs";
/// A file in a language volee has no grammar for: it stays plain.
pub(crate) const SCHEMA: &str = "packages/db/schema.prisma";

fn file(path: &str, status: Status, added: u32, removed: u32, group: Group) -> FileChange {
    FileChange {
        path: path.to_owned(),
        status,
        added: Some(added),
        removed: Some(removed),
        group,
        old_object: (status != Status::Added).then(|| format!("{:040x}", path.len())),
        new_object: (status != Status::Deleted).then(|| format!("{:040x}", path.len() + 1)),
        ..FileChange::default()
    }
}

/// The tree of the invented change, in reading order.
pub(crate) fn tree() -> ChangeTree {
    use Group::{Code, Configuration, Generated, Interfaces, Lock, Tests};
    use Status::{Added, Deleted, Modified, Renamed};
    let mut files = vec![
        file(
            "packages/api/tests/orders/order_page.test.ts",
            Modified,
            12,
            2,
            Tests,
        ),
        file(
            "packages/api/tests/refunds/create_refund.test.ts",
            Added,
            84,
            0,
            Tests,
        ),
        file(LONG, Modified, 46, 0, Interfaces),
        file(
            "packages/db/migrations/0042_refunds.sql",
            Added,
            31,
            0,
            Interfaces,
        ),
        file(SCHEMA, Modified, 3, 1, Interfaces),
        file(
            "packages/api/src/orders/legacy_refund.ts",
            Deleted,
            0,
            57,
            Code,
        ),
        file("packages/api/src/orders/order.ts", Modified, 18, 6, Code),
        file("packages/api/src/refunds/policy.ts", Added, 41, 0, Code),
        file("packages/api/src/refunds/service.ts", Added, 96, 0, Code),
        file("packages/api/src/routes.ts", Modified, 14, 1, Code),
        file(GATEWAY, Modified, 16, 4, Code),
        file(
            "packages/payments/src/stripe_client.ts",
            Renamed,
            3,
            3,
            Code,
        ),
        file(LEDGER, Modified, 9, 3, Code),
        file(
            "packages/payments/package.json",
            Modified,
            2,
            1,
            Configuration,
        ),
        file("bun.lock", Modified, 38, 12, Lock),
        file(
            "packages/api/src/generated/client.ts",
            Modified,
            212,
            40,
            Generated,
        ),
    ];
    for file in &mut files {
        match file.group {
            Lock => file.reason = Some("lock file".to_owned()),
            Generated => file.reason = Some("linguist-generated in .gitattributes".to_owned()),
            _ => {}
        }
        if file.status == Renamed {
            file.old_path = Some("packages/payments/src/client.ts".to_owned());
            file.similarity = Some(94);
        }
    }
    let sum = |count: fn(&FileChange) -> Option<u32>| {
        files
            .iter()
            .map(|file| count(file).unwrap_or(0))
            .sum::<u32>()
    };
    let counts = Counts {
        files: 16,
        added: sum(|file| file.added),
        removed: sum(|file| file.removed),
        folded: 2,
        ..Counts::default()
    };
    ChangeTree {
        base: "main".to_owned(),
        from: FROM.to_owned(),
        to: TO.to_owned(),
        files,
        counts,
        ..ChangeTree::default()
    }
}

/// Where `words` are in `text`, in bytes.
fn spans(text: &str, words: &[&str]) -> Vec<Span> {
    let found = words.iter().filter_map(|word| {
        let start = u32::try_from(text.find(word)?).ok()?;
        let end = start + u32::try_from(word.len()).ok()?;
        Some(Span { start, end })
    });
    found.collect()
}

fn same(old: u32, new: u32, text: &str) -> Line {
    Line {
        kind: LineKind::Context,
        old: Some(old),
        new: Some(new),
        text: text.to_owned(),
        ..Line::default()
    }
}

fn removed(old: u32, text: &str, facing: Option<u32>, words: &[&str]) -> Line {
    Line {
        kind: LineKind::Removed,
        old: Some(old),
        text: text.to_owned(),
        changed: spans(text, words),
        facing,
        ..Line::default()
    }
}

fn added(new: u32, text: &str, facing: Option<u32>, words: &[&str]) -> Line {
    Line {
        kind: LineKind::Added,
        new: Some(new),
        text: text.to_owned(),
        changed: spans(text, words),
        facing,
        ..Line::default()
    }
}

/// A hunk of `lines`, which says where it is from its first and last lines.
fn hunk(section: &str, lines: Vec<Line>) -> Hunk {
    let count = |side: fn(&Line) -> Option<u32>| {
        u32::try_from(lines.iter().filter(|line| side(line).is_some()).count()).unwrap_or(0)
    };
    let first = |side: fn(&Line) -> Option<u32>| lines.iter().find_map(side).unwrap_or(0);
    Hunk {
        old_start: first(|line| line.old),
        old_lines: count(|line| line.old),
        new_start: first(|line| line.new),
        new_lines: count(|line| line.new),
        section: Some(section.to_owned()),
        lines,
        continued: false,
    }
}

/// The diff of the gateway: two hunks, words that changed, lines that face
/// each other and lines that face nothing.
fn gateway() -> Vec<Hunk> {
    let class = "export class PaymentGateway {";
    let refund = [
        "  async refund(orderId: string, amount: Money, reason: RefundReason): Promise<Refund> {",
        "    const order = await this.orders.find(orderId);",
        "    if (amount.cents > order.captured.cents) {",
        "      throw new RefundTooLarge(order.id, amount);",
        "    }",
        "    const refund = await this.client.refund(order.paymentId, amount);",
        "    await this.ledger.record(\"refund\", order.id, amount);",
        "    return refund;",
        "  }",
        "",
    ];
    let mut first = vec![
        same(
            38,
            38,
            "  async capture(orderId: string, amount: Money): Promise<Capture> {",
        ),
        same(39, 39, "    const order = await this.orders.find(orderId);"),
        removed(
            40,
            "    return this.client.capture(order.paymentId, amount);",
            Some(40),
            &["return this.client"],
        ),
        added(
            40,
            "    const capture = await this.client.capture(order.paymentId, amount);",
            Some(40),
            &["const capture = await"],
        ),
        added(
            41,
            "    await this.ledger.record(\"capture\", order.id, amount);",
            None,
            &[],
        ),
        added(42, "    return capture;", None, &[]),
        same(41, 43, "  }"),
        same(42, 44, ""),
    ];
    first.extend(
        (45..)
            .zip(refund)
            .map(|(new, text)| added(new, text, None, &[])),
    );
    first.push(same(
        43,
        55,
        "  async void(orderId: string): Promise<void> {",
    ));
    let second = vec![
        same(
            71,
            83,
            "  private async retry<T>(call: () => Promise<T>): Promise<T> {",
        ),
        removed(
            72,
            "    for (let attempt = 0; attempt < 3; attempt++) {",
            Some(84),
            &["3"],
        ),
        added(
            84,
            "    for (let attempt = 0; attempt < this.retries; attempt++) {",
            Some(72),
            &["this.retries"],
        ),
        same(73, 85, "      try {"),
        same(74, 86, "        return await call();"),
        same(75, 87, "      } catch (error) {"),
        removed(
            76,
            "        if (!isTransient(error)) throw error;",
            Some(88),
            &[],
        ),
        added(
            88,
            "        if (!isTransient(error) || attempt === this.retries - 1) throw error;",
            Some(76),
            &[" || attempt === this.retries - 1"],
        ),
        added(89, "        await sleep(backoff(attempt));", None, &[]),
        same(77, 90, "      }"),
        same(78, 91, "    }"),
        removed(79, "    throw new Error(\"unreachable\");", None, &[]),
        same(80, 92, "  }"),
    ];
    vec![hunk(class, first), hunk(class, second)]
}

/// The diff of the ledger, in Rust: a comment over two lines, a string, a
/// number, types and functions, for the colours of code.
fn ledger() -> Vec<Hunk> {
    let lines = vec![
        same(12, 12, "/// One line of the ledger: what moved, and why."),
        same(13, 13, "#[derive(Debug, Clone, PartialEq)]"),
        same(14, 14, "pub struct Entry {"),
        same(15, 15, "    pub order: OrderId,"),
        removed(16, "    pub amount: i64,", Some(16), &["i64"]),
        added(16, "    pub amount: Money,", Some(16), &["Money"]),
        added(17, "    pub kind: Kind,", None, &[]),
        same(17, 18, "}"),
        same(18, 19, ""),
        same(19, 20, "impl Entry {"),
        removed(
            20,
            "    pub fn refund(order: OrderId, amount: i64) -> Self {",
            Some(23),
            &["i64", "Self"],
        ),
        removed(21, "        Self { order, amount: -amount }", None, &[]),
        added(
            21,
            "    /* A refund is written as a negative amount,",
            None,
            &[],
        ),
        added(22, "       never as a removed line. */", None, &[]),
        added(
            23,
            "    pub fn refund(order: OrderId, amount: Money) -> Result<Self, LedgerError> {",
            Some(20),
            &["Money", "Result<Self, LedgerError>"],
        ),
        added(24, "        if amount.cents == 0 {", None, &[]),
        added(
            25,
            "            return Err(LedgerError::Empty(\"refund of 0\"));",
            None,
            &[],
        ),
        added(26, "        }", None, &[]),
        added(
            27,
            "        Ok(Self { order, amount: amount.negated(), kind: Kind::Refund })",
            None,
            &[],
        ),
        same(22, 28, "    }"),
        same(23, 29, "}"),
    ];
    vec![hunk("", lines)]
}

/// The diff of the schema, in a language volee does not colour.
fn schema() -> Vec<Hunk> {
    let lines = vec![
        same(20, 20, "model Refund {"),
        same(21, 21, "  id        String   @id @default(cuid())"),
        same(22, 22, "  orderId   String"),
        removed(23, "  amount    Int", Some(23), &["amount   "]),
        added(23, "  amountCents Int", Some(23), &["amountCents"]),
        added(24, "  currency  String   @default(\"EUR\")", None, &[]),
        added(25, "  reason    String?", None, &[]),
        same(24, 26, "  createdAt DateTime @default(now())"),
        same(25, 27, "}"),
    ];
    vec![hunk("model Refund", lines)]
}

/// Lines that look like code, for the files nobody wrote: `count` of them,
/// all added or all removed.
fn invented(count: u32, gone: bool) -> Vec<Hunk> {
    const LINES: [&str; 8] = [
        "export async function handle(request: Request): Promise<Response> {",
        "  const input = await parse(request);",
        "  if (!input.ok) {",
        "    return invalid(input.errors);",
        "  }",
        "  const result = await run(input.value);",
        "  return json(result);",
        "}",
    ];
    let lines = (1..=count).zip(LINES.iter().cycle()).map(|(number, text)| {
        if gone {
            removed(number, text, None, &[])
        } else {
            added(number, text, None, &[])
        }
    });
    vec![hunk("", lines.collect())]
}

/// A small change in the middle of a file, with `added` lines in the place
/// of `removed` ones.
fn small(added_lines: u32, removed_lines: u32) -> Vec<Hunk> {
    let mut lines = vec![
        same(10, 10, "import { z } from \"zod\";"),
        same(11, 11, ""),
        same(12, 12, "export const schema = z.object({"),
    ];
    for at in 0..removed_lines {
        let text = format!("  field{at}: z.string(),");
        let facing = (at < added_lines).then_some(13 + at);
        lines.push(removed(13 + at, &text, facing, &["string"]));
    }
    for at in 0..added_lines {
        let text = format!("  field{at}: z.string().min(1),");
        let facing = (at < removed_lines).then_some(13 + at);
        lines.push(added(13 + at, &text, facing, &["string().min(1)"]));
    }
    lines.push(same(13 + removed_lines, 13 + added_lines, "});"));
    vec![hunk("", lines)]
}

/// How many lines of the long file are given at once.
const PART: u32 = 30;

/// The diff of one file of the invented change, from the line `offset`; the
/// long one comes in two parts.
pub(crate) fn diff(path: &str, offset: u32) -> Option<FileDiff> {
    let tree = tree();
    let file = tree.files.iter().find(|file| file.path == path)?.clone();
    let (added_lines, removed_lines) = (file.added.unwrap_or(0), file.removed.unwrap_or(0));
    let mut hunks = match (path, file.status) {
        (GATEWAY, _) => gateway(),
        (LEDGER, _) => ledger(),
        (SCHEMA, _) => schema(),
        (_, Status::Added) => invented(added_lines, false),
        (_, Status::Deleted) => invented(removed_lines, true),
        _ => small(added_lines, removed_lines),
    };
    let lines = u32::try_from(hunks.iter().map(|hunk| hunk.lines.len()).sum::<usize>()).ok()?;
    let mut rest = None;
    if path == LONG {
        // One hunk, cut after its first lines.
        let all = std::mem::take(&mut hunks[0].lines);
        let from = usize::try_from(offset).ok()?.min(all.len());
        let to = (from + usize::try_from(PART).ok()?).min(all.len());
        hunks[0].lines = all[from..to].to_vec();
        hunks[0].continued = offset > 0;
        let left = u32::try_from(all.len() - to).ok()?;
        rest = (left > 0).then(|| Rest {
            offset: u32::try_from(to).unwrap_or(u32::MAX),
            lines: left,
        });
    }
    Some(FileDiff {
        file,
        from: tree.from,
        to: tree.to,
        hunks,
        offset,
        lines,
        rest,
        ..FileDiff::default()
    })
}

/// The file a diff of the invented change was made of, as far as the diff
/// tells: the lines it shows at their numbers, and nothing between them.
/// `None` for any other change. The colours of code read it in the place of
/// a file of a worktree, which an invented change has none of.
pub(crate) fn whole(diff: &FileDiff) -> Option<String> {
    if diff.from != FROM || diff.to != TO {
        return None;
    }
    let shown = diff.hunks.iter().flat_map(|hunk| &hunk.lines);
    let mut lines: Vec<&str> = Vec::new();
    for line in shown {
        let number = line.new.and_then(|number| usize::try_from(number).ok());
        let Some(at) = number.and_then(|number| number.checked_sub(1)) else {
            continue;
        };
        if lines.len() <= at {
            lines.resize(at + 1, "");
        }
        lines[at] = &line.text;
    }
    Some(lines.join("\n"))
}

/// Says in `tree` which files are read, as the daemon does: `read` answers
/// for a path.
pub(crate) fn mark(tree: &mut ChangeTree, read: impl Fn(&str) -> bool) {
    let mut count = 0;
    for file in &mut tree.files {
        file.read = read(&file.path);
        if file.read && !file.group.folded() {
            count += 1;
        }
    }
    tree.counts.read = count;
}

/// Answers what the window asks about the remarks, as the daemon does, with
/// `kept` as what it keeps. The text of the request is a stand-in: the real
/// one is the daemon's.
pub(crate) fn answer(kept: &mut Vec<Remark>, asked: &Asked) -> Answer {
    let remarks = |kept: &[Remark]| Remarks {
        ok: true,
        remarks: kept.to_vec(),
        note: None,
    };
    match asked {
        Asked::Read(_) => Answer::Remarks(Ok(remarks(kept))),
        Asked::Write(wrote) => {
            match wrote.number {
                Some(number) if wrote.text.is_empty() => kept.retain(|r| r.number != number),
                Some(number) => {
                    if let Some(remark) = kept.iter_mut().find(|r| r.number == number) {
                        remark.text.clone_from(&wrote.text);
                    }
                }
                None => kept.push(Remark {
                    number: kept.iter().map(|r| r.number).max().unwrap_or(0) + 1,
                    anchor: wrote.anchor.clone(),
                    text: wrote.text.clone(),
                    commit: wrote.commit.clone(),
                    ..Remark::default()
                }),
            }
            Answer::Remarks(Ok(remarks(kept)))
        }
        Asked::Send(send) => {
            let drafts = kept.iter().filter(|r| r.state == RemarkState::Draft);
            let mut text = String::new();
            let mut count = 0_u32;
            for draft in drafts {
                count += 1;
                let place = match &draft.anchor {
                    Anchor::Line { path, line, .. } => format!("{path}:{line}"),
                    Anchor::File { path } => format!("{path} (the whole file)"),
                    Anchor::Change | Anchor::Unknown => "The whole change".to_owned(),
                };
                let _ = write!(text, "\n{}. {place}\n", draft.number);
                if let Anchor::Line { quoted, .. } = &draft.anchor {
                    let _ = writeln!(text, "   > {quoted}");
                }
                for line in draft.text.lines() {
                    let _ = writeln!(text, "   {line}");
                }
            }
            if count == 0 {
                return Answer::Sending(Ok(Sending {
                    message: Some("There is no remark to send.".to_owned()),
                    remarks: kept.clone(),
                    ..Sending::default()
                }));
            }
            let many = if count == 1 { "remark" } else { "remarks" };
            let text = format!(
                "{count} {many} on your work.\nAnswer each one by its number when you are done \
                 with it: what you did, or why you did not.\n{}",
                text.trim_end()
            );
            let agreed = send.text.is_some();
            if agreed {
                for remark in kept.iter_mut() {
                    if remark.state == RemarkState::Draft {
                        remark.state = RemarkState::Sent;
                    }
                }
            }
            Answer::Sending(Ok(Sending {
                ok: true,
                sent: agreed,
                text,
                count,
                remarks: kept.clone(),
                message: agreed
                    .then(|| "Fix request delivered (the sample has no agent).".to_owned()),
            }))
        }
    }
}

/// The request of the invented work, as its person wrote it.
const REQUEST: &str = "Let a customer be refunded from the order page, with the reason kept.

- a button on the order page, only for an order that was paid
- POST /orders/:id/refunds, with an amount and a reason
- never more than what was captured, and not after 30 days (make it a setting)
- go through the payment gateway we have, do not write a new client
- keep every refund in the database: who, when, how much, why
- remove the old refund script once the new path works

Tests first. Do not touch the checkout. Gift cards can wait:
say so in your report if you leave them out.

Ask me before any change to the orders table itself.
When done, tell me what I should read first.";

/// What the agent of the invented work said when it ended.
const REPORT: &str = "Endpoint, policy and gateway written, migration 0042 added, the old \
refund path removed. Left open: gift cards.

Read the tests first, then packages/payments/src/gateway.ts: the refund goes \
through the client we have. The orders table is not changed.";

/// What that invented work is: asked by the person two hours before `now`,
/// done in the words of its agent, and what volee would have checked.
pub(crate) fn summary(session: &str, now: i64) -> volee_proto::change::WorkSummary {
    use volee_proto::change::{Facts, Piece, Told, Voice, WorkSummary, Writer, from};
    let tree = tree();
    let first = |text: &str| text.lines().next().unwrap_or_default().to_owned();
    let fact = |text: String, from: &str| Piece {
        text,
        voice: Voice::Volee,
        from: from.to_owned(),
    };
    let proof = volee_proto::act::ProofView {
        key: "tested".to_owned(),
        says: "tested on this result: bun test, 212 passed, at 4f1c2ab".to_owned(),
    };
    let counts = tree.counts;
    let size = format!(
        "{} files \u{b7} +{} \u{2212}{} \u{b7} 5 commits",
        counts.files, counts.added, counts.removed
    );
    WorkSummary {
        session_id: session.to_owned(),
        tip: Some(tree.to.clone()),
        subject: None,
        asked: Some(Told {
            sentence: first(REQUEST),
            whole: REQUEST.to_owned(),
            cut: false,
            voice: Voice::Request,
            from: from::FIRST_PROMPT.to_owned(),
            by: Writer::Person,
            at: Some(now - 2 * 3_600_000),
            line: None,
            ..Told::default()
        }),
        done: vec![Told {
            sentence: first(REPORT),
            whole: REPORT.to_owned(),
            cut: false,
            voice: Voice::Agent,
            from: from::RESULT.to_owned(),
            by: Writer::Unknown,
            at: Some(now - 9 * 60_000),
            line: None,
            ..Told::default()
        }],
        know: vec![
            fact(proof.says.clone(), from::CHECK),
            fact(size, from::GIT),
            fact("3 parts touched".to_owned(), from::MANIFESTS),
            fact(
                "start with packages/api/tests/orders/order_page.test.ts (tests)".to_owned(),
                from::ORDER,
            ),
        ],
        facts: Facts {
            proof: Some(proof),
            commits: 5,
            counts,
            to_read: counts.files.saturating_sub(counts.folded),
            parts: Some(3),
            start: Some("packages/api/tests/orders/order_page.test.ts".to_owned()),
            ..Facts::default()
        },
        notes: Vec::new(),
    }
}

/// The change is not explained yet: the three things to ask, each with what
/// it would cost.
pub(crate) fn not_explained() -> volee_proto::explain::ExplainView {
    use volee_proto::explain::{Ask, Estimate, ExplainView, State};
    let estimate = |ask, seconds, read_tokens, written_tokens| Estimate {
        ask,
        seconds,
        read_tokens,
        written_tokens,
        sessions: 32,
    };
    ExplainView {
        state: State::Nothing,
        tip: Some(TO.to_owned()),
        diff_bytes: 48 * 1024,
        estimates: vec![
            estimate(Ask::Both, 35, 180_000, 7000),
            estimate(Ask::Explain, 30, 45_000, 5000),
            estimate(Ask::Review, 20, 90_000, 3500),
        ],
        language: "English".to_owned(),
        when: "on_a_key".to_owned(),
        ..ExplainView::default()
    }
}

/// The one path of the invented explanation: eight links, one not found.
fn flow() -> volee_proto::explain::Flow {
    use volee_proto::explain::{Flow, Step};
    let step = |from: &str, verb: &str, to: &str, file: &str, line, found| Step {
        from: from.to_owned(),
        verb: verb.to_owned(),
        to: to.to_owned(),
        file: file.to_owned(),
        line,
        name: to.to_owned(),
        found,
    };
    let service = "packages/api/src/refunds/service.ts";
    Flow {
        title: "The path of a refund".to_owned(),
        steps: vec![
            step(
                "order page",
                "sends",
                "POST /orders/:id/refunds",
                "packages/api/src/routes.ts",
                88,
                true,
            ),
            step("routes", "calls", "RefundService.create", service, 24, true),
            step(
                "RefundService",
                "asks",
                "RefundPolicy.allows",
                "packages/api/src/refunds/policy.ts",
                12,
                true,
            ),
            step(
                "RefundService",
                "refunds through",
                "PaymentGateway.refund",
                GATEWAY,
                45,
                true,
            ),
            step(
                "PaymentGateway",
                "calls",
                "StripeClient.refund",
                "packages/payments/src/stripe_client.ts",
                61,
                true,
            ),
            step(
                "PaymentGateway",
                "records",
                "ledger.record",
                GATEWAY,
                51,
                true,
            ),
            step(
                "ledger",
                "writes in",
                "table refunds",
                "packages/db/migrations/0042_refunds.sql",
                3,
                true,
            ),
            step(
                "RefundService",
                "tells",
                "notifyCustomer",
                service,
                71,
                false,
            ),
        ],
        found: 7,
        other_paths: vec![
            "listing the refunds of an order".to_owned(),
            "the form of the order page".to_owned(),
        ],
        parts: 3,
        steps_left: 0,
        paths_left: 0,
    }
}

/// The explanation a review session would have written of the invented
/// change, with one link of its flow that is not in the code.
pub(crate) fn explained() -> volee_proto::explain::ExplainView {
    use volee_proto::explain::{Cost, Explanation, ModelUse, Place, State};
    let place = |file: &str, line, says: &str| Place {
        file: file.to_owned(),
        line,
        says: says.to_owned(),
    };
    let explanation = Explanation {
        what: "A customer can be refunded from the order page. The route POST \
               /orders/:id/refunds calls RefundService.create, which asks RefundPolicy.allows \
               whether the amount is allowed, then goes through PaymentGateway.refund. Each \
               refund is written in the table refunds, made by the migration \
               0042_refunds.sql. The old path, legacy_refund.ts, is removed."
            .to_owned(),
        why: "The request: refund without going through support. The refund goes through \
              PaymentGateway and not a service of its own, to keep one place that talks to \
              the payment provider: it is the decision the agent declared."
            .to_owned(),
        places: vec![
            place(
                GATEWAY,
                47,
                "The check compares with the captured amount, not with what is left after \
                 other refunds: two whole refunds would pass.",
            ),
            place(
                "packages/db/migrations/0042_refunds.sql",
                3,
                "A new table: the foreign key to orders and the index on order_id are to be \
                 checked before anything.",
            ),
            place(
                "packages/api/src/refunds/policy.ts",
                12,
                "The rule of 30 days is written in the code, and the request spoke of a setting.",
            ),
        ],
        not_in_it: "Gift cards are not covered, the agent says so itself. notifyCustomer is \
                    named in the report and is not in the code."
            .to_owned(),
        flow: Some(flow()),
        language_asked: "English".to_owned(),
        language_back: Some("en".to_owned()),
        cost: Cost {
            seconds: 41,
            read_tokens: 227_000,
            written_tokens: 7000,
            models: vec![ModelUse {
                model: "claude-haiku-5-5".to_owned(),
                ..ModelUse::default()
            }],
            usd: Some(0.019),
            ..Cost::default()
        },
        ..Explanation::default()
    };
    volee_proto::explain::ExplainView {
        state: State::Written,
        of: Some(TO.to_owned()),
        current: true,
        explanation: Some(explanation),
        ..not_explained()
    }
}

/// The parts the invented change touches, and the link it adds.
pub(crate) fn parts() -> volee_proto::change::Parts {
    use volee_proto::change::{Link, LinkChange, Part, PartKind, Parts};
    let part = |name: &str, files, added, removed| Part {
        name: name.to_owned(),
        path: format!("packages/{name}"),
        kind: PartKind::Npm,
        files,
        added,
        removed,
        new: false,
        gone: false,
    };
    let link = |from: &str, to: &str, change| Link {
        from: from.to_owned(),
        to: to.to_owned(),
        change,
    };
    Parts {
        from: FROM.to_owned(),
        to: TO.to_owned(),
        parts: vec![
            part("web", 0, 0, 0),
            part("api", 8, 311, 66),
            part("payments", 3, 21, 8),
            part("db", 1, 31, 0),
        ],
        links: vec![
            link("web", "api", LinkChange::Kept),
            link("api", "payments", LinkChange::Kept),
            link("api", "db", LinkChange::Kept),
            link("payments", "db", LinkChange::Added),
        ],
        declared: 4,
        touched: 3,
        outside: 2,
        notes: Vec::new(),
    }
}
