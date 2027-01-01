use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicU32;
use std::time::Duration;

use volee_proto::explain::Cost;
use volee_store::review_status;

use super::session::Answered;
use super::*;
use crate::review::{Requested, ReviewOutput, ReviewRequest, Reviewer, parse_findings};
use crate::rules::RulesService;

const EXPLANATION: &str = r#"```json
{"what": "Refunds go through the shop.", "why": "The commits say the script lost money.",
 "look_first": [{"file": "src/refund.ts", "line": 2, "says": "the check"},
                {"file": "src/gone.ts", "line": 1, "says": "not there"}],
 "not_in_it": "",
 "flow": {"title": "A refund", "other_paths": ["the coupons"], "steps": [
   {"from": "Api", "verb": "asks", "to": "mayRefund", "file": "src/refund.ts", "line": 2, "name": "mayRefund"},
   {"from": "Api", "verb": "writes", "to": "record", "file": "src/refund.ts", "line": 2, "name": "record"}]},
 "words": {"what": "Ce qui change"}}
```"#;

/// A session that answers what it is told to, and counts.
#[derive(Default)]
pub(crate) struct FakeSession {
    pub(crate) calls: AtomicU32,
    pub(crate) asked: Mutex<Vec<Asked>>,
    /// Waits until it is stopped.
    pub(crate) waits: AtomicBool,
    pub(crate) fails: AtomicBool,
}

impl Session for FakeSession {
    fn run(&self, asked: &Asked, stop: &AtomicBool) -> Result<Answered, Failure> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.asked.lock().unwrap().push(asked.clone());
        while self.waits.load(Ordering::SeqCst) {
            if stop.load(Ordering::SeqCst) {
                return Err(Failure::Stopped);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        if self.fails.load(Ordering::SeqCst) {
            return Err(Failure::Failed("the fake failed".to_owned()));
        }
        let both = asked.args.iter().any(|arg| arg.ends_with("-both"));
        let text = if both {
            format!(
                "src/refund.ts:2 \u{2014} important \u{2014} no check of the amount\n\n{}\n{EXPLANATION}",
                read::MARK
            )
        } else {
            EXPLANATION.to_owned()
        };
        Ok(Answered {
            text,
            cost: Cost {
                seconds: 30,
                read_tokens: 40_000,
                written_tokens: 5000,
                ..Cost::default()
            },
        })
    }
}

/// The review alone, for the tests that ask it beside.
#[derive(Default)]
struct FakeReviewer {
    calls: AtomicU32,
}

impl Reviewer for FakeReviewer {
    fn review(&self, _: &ReviewRequest) -> Result<ReviewOutput, String> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(ReviewOutput {
            text: "src/refund.ts:1 - nit - a name".to_owned(),
            cost_usd: None,
        })
    }
}

fn run_git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .stdout(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

fn commit(root: &Path, file: &str, text: &str) {
    std::fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
    std::fs::write(root.join(file), text).unwrap();
    run_git(root, &["add", "-A"]);
    run_git(root, &["commit", "-qm", "work"]);
}

struct Bench {
    dir: tempfile::TempDir,
    target: Target,
    session: Arc<FakeSession>,
    reviewer: Arc<FakeReviewer>,
    reviews: Arc<Reviews>,
    explains: Arc<Explains>,
    when: Arc<Mutex<When>>,
    parts: Arc<AtomicU32>,
}

fn bench(auto: bool) -> Bench {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    run_git(&root, &["init", "-q", "-b", "main"]);
    commit(&root, "README.md", "shop\n");
    run_git(&root, &["switch", "-qc", "refunds"]);
    commit(
        &root,
        "src/refund.ts",
        "export function refund(order) {\n  if (!policy.mayRefund(order)) return;\n}\n",
    );
    let target = Target {
        guessed: false,
        repo_name: "shop".to_owned(),
        repo_root: root.clone(),
        cwd: root,
        branch: "refunds".to_owned(),
        base: "main".to_owned(),
    };
    let state = dir.path().join("state");
    std::fs::create_dir_all(&state).unwrap();
    let settings = volee_config::Review {
        auto,
        ..volee_config::Review::default()
    };
    let reviewer = Arc::new(FakeReviewer::default());
    let reviews = Arc::new(
        Reviews::open(
            settings,
            RulesService::new(dir.path().join("config")),
            &state.join("volee.db"),
            reviewer.clone(),
        )
        .unwrap(),
    );
    let session = Arc::new(FakeSession::default());
    let when = Arc::new(Mutex::new(When::OnAKey));
    let parts = Arc::new(AtomicU32::new(1));
    let facts = Facts {
        language: Box::new(|| Some("français".to_owned())),
        parts: {
            let parts = Arc::clone(&parts);
            Box::new(move |_, _| parts.load(Ordering::SeqCst))
        },
        when: {
            let when = Arc::clone(&when);
            Box::new(move || *when.lock().unwrap())
        },
    };
    let explains = Arc::new(Explains::open(
        &state,
        session.clone(),
        Arc::clone(&reviews),
        facts,
    ));
    Bench {
        dir,
        target,
        session,
        reviewer,
        reviews,
        explains,
        when,
        parts,
    }
}

impl Bench {
    async fn ask(&self, ask: Ask, again: bool) -> ExplainView {
        let handle = tokio::runtime::Handle::current();
        let (explains, target) = (Arc::clone(&self.explains), self.target.clone());
        tokio::task::spawn_blocking(move || explains.request(&handle, &target, ask, again))
            .await
            .unwrap()
    }

    async fn view(&self) -> ExplainView {
        let (explains, target) = (Arc::clone(&self.explains), self.target.clone());
        tokio::task::spawn_blocking(move || explains.view(&target, None))
            .await
            .unwrap()
    }

    /// The view once nothing is being written.
    async fn settled(&self) -> ExplainView {
        for _ in 0..1200 {
            let view = self.view().await;
            if view.state != State::Writing {
                return view;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("the explanation never settled");
    }

    async fn finished(&self, review: bool) -> bool {
        let handle = tokio::runtime::Handle::current();
        let (explains, target) = (Arc::clone(&self.explains), self.target.clone());
        tokio::task::spawn_blocking(move || explains.finished(&handle, &target, review))
            .await
            .unwrap()
    }

    fn sessions(&self) -> u32 {
        self.session.calls.load(Ordering::SeqCst)
    }

    fn one_more_commit(&self) {
        commit(&self.target.cwd, "src/more.ts", "export const more = 1;\n");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn asked_twice_for_one_commit_the_second_costs_nothing() {
    let bench = bench(false);
    assert_eq!(bench.view().await.state, State::Nothing);
    let asked = bench.ask(Ask::Explain, false).await;
    assert_eq!(
        (asked.state, asked.asked),
        (State::Writing, Some(Ask::Explain))
    );
    assert!(asked.since.is_some());
    let written = bench.settled().await;
    assert_eq!(written.state, State::Written);
    assert!(written.current && written.of == written.tip);
    let explanation = written.explanation.clone().unwrap();
    assert_eq!(explanation.what, "Refunds go through the shop.");
    assert_eq!(
        explanation.places.len(),
        1,
        "the file that is not there is dropped"
    );
    assert_eq!(explanation.places_dropped, 1);
    let flow = explanation.flow.unwrap();
    assert_eq!((flow.found, flow.steps.len()), (1, 2), "1 of 2 links found");
    assert_eq!(flow.other_paths, ["the coupons"]);
    assert_eq!(explanation.words["what"], "Ce qui change");
    assert_eq!(explanation.language_asked, "français");
    assert_eq!(explanation.cost.seconds, 30);
    assert!(!explanation.with_review);

    let again = bench.ask(Ask::Explain, false).await;
    assert_eq!(bench.sessions(), 1, "no second session");
    assert_eq!(again.explanation, written.explanation, "the same answer");
    assert!(again.message.unwrap().contains("nothing was asked"));

    // The request of the explanation alone: the data on its input, no shell.
    let asked = bench.session.asked.lock().unwrap()[0].clone();
    assert!(
        asked
            .args
            .windows(2)
            .any(|w| w == ["--tools", "Read,Grep,Glob"])
    );
    let input = asked.input.unwrap();
    assert!(
        input.contains("Write this whole answer in the language named \"français\" (these quotes hold the name of a language and nothing else).")
    );
    assert!(input.contains("+export function refund(order) {"));
    assert_eq!(asked.cwd, bench.target.cwd);
}

#[tokio::test(flavor = "multi_thread")]
async fn one_more_commit_and_it_is_the_explanation_of_the_older_one() {
    let bench = bench(false);
    bench.ask(Ask::Explain, false).await;
    let written = bench.settled().await;
    bench.one_more_commit();
    let after = bench.view().await;
    assert_eq!(after.state, State::Written);
    assert!(!after.current, "never shown as current");
    assert_eq!(after.of, written.tip);
    assert_ne!(after.tip, written.tip);
    assert_eq!(after.explanation, written.explanation);
    assert_eq!(bench.sessions(), 1, "nothing is asked by a commit");
    // Asked again, the new commit gets its own, and the old one stays kept.
    bench.ask(Ask::Explain, false).await;
    let new = bench.settled().await;
    assert!(new.current && bench.sessions() == 2);
    let key = Explains::key(&bench.target);
    assert_eq!(bench.explains.files.of(&key.0, &key.1).len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_review_and_the_explanation_come_in_one_session() {
    let bench = bench(false);
    let asked = bench.ask(Ask::Both, false).await;
    assert_eq!(asked.asked, Some(Ask::Both));
    let written = bench.settled().await;
    assert!(written.explanation.unwrap().with_review);
    assert_eq!(bench.sessions(), 1);
    let review = bench.reviews.current(&bench.target).unwrap();
    assert_eq!(review.status, review_status::DONE);
    assert_eq!(review.findings.len(), 1);
    assert_eq!(review.findings[0].file, "src/refund.ts");
    assert_eq!(review.findings[0].summary, "no check of the amount");
    assert!(
        !review.raw.unwrap_or_default().contains("what"),
        "the findings only"
    );
    let asked = bench.session.asked.lock().unwrap()[0].clone();
    let input = asked.input.unwrap_or_default();
    assert!(input.starts_with("Review a change before a person reads it."));
    assert!(input.contains("`## Explanation`") && !asked.args.iter().any(|a| a == "Bash"));

    // The review asked after it finds the one of that session: no reviewer runs.
    let handle = tokio::runtime::Handle::current();
    let (reviews, target) = (Arc::clone(&bench.reviews), bench.target.clone());
    let requested = tokio::task::spawn_blocking(move || reviews.request(&handle, &target, false));
    assert_eq!(requested.await.unwrap(), Requested::Exists);
    assert_eq!(bench.reviewer.calls.load(Ordering::SeqCst), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_commit_that_has_its_review_is_explained_alone() {
    let bench = bench(false);
    let handle = tokio::runtime::Handle::current();
    let (reviews, target) = (Arc::clone(&bench.reviews), bench.target.clone());
    tokio::task::spawn_blocking(move || reviews.request(&handle, &target, false))
        .await
        .unwrap();
    let asked = bench.ask(Ask::Both, false).await;
    assert_eq!(asked.asked, Some(Ask::Explain));
    assert!(asked.message.unwrap().contains("has a review already"));
    let written = bench.settled().await;
    assert!(!written.explanation.unwrap().with_review);
    assert_eq!(
        bench.reviewer.calls.load(Ordering::SeqCst),
        1,
        "one review, not two"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_that_is_too_large_is_not_asked_and_says_why() {
    let bench = bench(false);
    let large = "const line = 'a made-up line of a made-up file';\n".repeat(6000);
    commit(&bench.target.cwd, "src/large.ts", &large);
    let view = bench.ask(Ask::Explain, false).await;
    assert_eq!(view.state, State::TooLarge);
    assert!(view.diff_bytes > MOST_DIFF_BYTES && view.estimates.is_empty());
    let why = view.message.unwrap();
    assert!(
        why.contains("more than the 250 KB") && why.contains("nothing is asked"),
        "{why}"
    );
    assert_eq!(bench.sessions(), 0);
    assert!(!bench.finished(true).await && bench.sessions() == 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_person_stops_a_writing_and_it_says_so() {
    let bench = bench(false);
    bench.session.waits.store(true, Ordering::SeqCst);
    let asked = bench.ask(Ask::Both, false).await;
    assert_eq!(asked.state, State::Writing);
    for _ in 0..500 {
        if bench.sessions() == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let (explains, target) = (Arc::clone(&bench.explains), bench.target.clone());
    let stopping = tokio::task::spawn_blocking(move || explains.stop(&target))
        .await
        .unwrap();
    assert!(stopping.message.unwrap().contains("being stopped"));
    let stopped = bench.settled().await;
    assert_eq!(stopped.state, State::Failed);
    assert_eq!(stopped.message.as_deref(), Some("stopped by the person"));
    let review = bench.reviews.current(&bench.target).unwrap();
    assert_eq!(
        review.status,
        review_status::FAILED,
        "its review is not left running"
    );
    // Nothing is being written any more: stopping again says so.
    let (explains, target) = (Arc::clone(&bench.explains), bench.target.clone());
    let nothing = tokio::task::spawn_blocking(move || explains.stop(&target))
        .await
        .unwrap();
    assert!(
        nothing
            .message
            .unwrap()
            .contains("nothing is being written")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_that_fails_says_why_and_can_be_asked_again() {
    let bench = bench(false);
    bench.session.fails.store(true, Ordering::SeqCst);
    bench.ask(Ask::Explain, false).await;
    let failed = bench.settled().await;
    assert_eq!(failed.state, State::Failed);
    assert_eq!(failed.message.as_deref(), Some("the fake failed"));
    bench.session.fails.store(false, Ordering::SeqCst);
    bench.ask(Ask::Explain, false).await;
    assert_eq!(bench.settled().await.state, State::Written);
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_written_ahead_of_time_unless_the_setting_says_so() {
    let bench = bench(true);
    // Only on a key, the default: the review is left to the review.
    assert!(!bench.finished(true).await);
    assert_eq!(bench.sessions(), 0);
    // The setting changes: what finished before stays left to the person.
    *bench.when.lock().unwrap() = When::Always;
    assert!(!bench.finished(true).await);
    assert_eq!(bench.sessions(), 0);
    // And it is remembered by a daemon that starts again.
    let state = bench.dir.path().join("state");
    assert_eq!(Files::in_state(&state).passed().len(), 1);

    // A work that finishes now is explained, with its review, in one session.
    bench.one_more_commit();
    assert!(
        bench.finished(true).await,
        "the review is taken care of here"
    );
    let written = bench.settled().await;
    assert!(written.current && written.explanation.unwrap().with_review);
    assert_eq!(
        bench.reviews.current(&bench.target).unwrap().status,
        review_status::DONE
    );
    // Seen again and again, as the daemon sees it: nothing more.
    assert!(!bench.finished(true).await);
    assert_eq!(bench.sessions(), 1);
    assert_eq!(
        bench.reviewer.calls.load(Ordering::SeqCst),
        0,
        "never two sessions"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn several_parts_is_asked_only_when_several_parts_are_touched() {
    let bench = bench(false);
    *bench.when.lock().unwrap() = When::SeveralParts;
    assert!(!bench.finished(false).await);
    assert_eq!(bench.sessions(), 0, "one part: on a key");
    bench.parts.store(3, Ordering::SeqCst);
    assert!(!bench.finished(false).await);
    assert_eq!(
        bench.sessions(),
        0,
        "it was left to the person at that commit"
    );
    bench.one_more_commit();
    assert!(!bench.finished(false).await, "no review was due");
    let written = bench.settled().await;
    assert!(written.current && bench.sessions() == 1);
    let explanation = written.explanation.unwrap();
    assert!(!explanation.with_review);
    assert_eq!(explanation.flow.unwrap().parts, 3);
}

#[test]
fn the_setting_is_only_on_a_key_unless_it_says_otherwise() {
    assert_eq!(When::default(), When::OnAKey);
    assert_eq!(When::of("always"), When::Always);
    assert_eq!(When::of("several_parts"), When::SeveralParts);
    for word in ["on_a_key", "", "Always", "true"] {
        assert_eq!(When::of(word), When::OnAKey, "{word}");
    }
    let words = volee_config::settings::EXPLAIN_WHEN_WORDS;
    assert_eq!(
        words.map(When::of),
        [When::OnAKey, When::SeveralParts, When::Always]
    );
}

#[test]
fn the_estimate_is_the_trial_then_this_machine() {
    let trial = estimates(19_000, &[]);
    let asks: Vec<Ask> = trial.iter().map(|estimate| estimate.ask).collect();
    assert_eq!(asks, Ask::ALL);
    assert_eq!(
        (trial[0].seconds, trial[0].read_tokens, trial[0].sessions),
        (35, 73_000, 0)
    );
    assert_eq!(estimates(1900, &[])[0].seconds, 19);
    assert_eq!(estimates(125_000, &[])[0].read_tokens, 138_000);
    assert!(
        trial[2].read_tokens < trial[0].read_tokens,
        "the review alone reads less"
    );

    let figure = |ask, diff_bytes, seconds| Figure {
        ask,
        diff_bytes,
        seconds,
        read_tokens: u64::from(seconds) * 1000,
        written_tokens: 10,
    };
    let own = [
        figure(Ask::Both, 20_000, 50),
        figure(Ask::Both, 9000, 40),
        figure(Ask::Both, 30_000, 90),
        figure(Ask::Both, 100, 5),
        figure(Ask::Explain, 20_000, 12),
    ];
    let measured = estimates(19_000, &own);
    assert_eq!(
        (measured[0].seconds, measured[0].read_tokens),
        (50, 50_000),
        "the median"
    );
    assert_eq!(measured[0].sessions, 3, "of the sessions of that size");
    assert_eq!((measured[1].seconds, measured[1].sessions), (12, 1));
    assert_eq!(measured[2].sessions, 0, "the review alone is not measured");
}

/// A real answer kept as a fixture: what a session of the trial wrote about
/// the made-up repository of that trial (a shop, no real project), with the
/// forbidden dash written `{DASH}`.
fn fixture(name: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/explain/{name}.txt",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(path)
        .unwrap()
        .replace("{DASH}", "\u{2014}")
}

/// The form the session writes its findings in today, on the real answers
/// of the trial: `path:line`, a dash, the severity, a dash, the text, with
/// or without a list mark and backticks.
#[test]
fn the_findings_the_session_writes_today_are_read() {
    let cwd = Path::new("/work/shop");
    let expect = [
        (
            "small-both",
            vec![("packages/web/src/cart/totals.ts", "important")],
        ),
        (
            "large-both",
            vec![
                ("packages/db/src/coupons_repo.ts", "important"),
                ("packages/payments/src/gateway.ts", "important"),
                ("packages/api/src/refunds/policy.ts", "important"),
                ("packages/api/src/returns/policy.ts", "important"),
            ],
        ),
        // The form volee's own request asks for, as two real sessions with
        // no shell wrote it: every finding has its line.
        (
            "medium-no-shell",
            vec![
                ("packages/api/src/refunds/policy.ts", "important"),
                ("packages/payments/src/gateway.ts", "important"),
                ("packages/api/src/routes.ts", "important"),
                ("packages/payments/src/gateway.ts", "important"),
                ("packages/web/src/orders/order_page.ts", "important"),
            ],
        ),
        (
            "large-no-shell",
            vec![
                ("packages/api/src/returns/service.ts", "important"),
                ("packages/payments/src/gateway.ts", "important"),
                ("packages/api/src/refunds/policy.ts", "important"),
                ("packages/api/src/returns/policy.ts", "important"),
                ("packages/shared/src/coupons.ts", "important"),
                ("packages/db/src/coupons_repo.ts", "important"),
            ],
        ),
        (
            "medium-review",
            vec![
                ("packages/api/src/refunds/policy.ts", "important"),
                ("packages/payments/src/gateway.ts", "important"),
                ("packages/payments/src/gateway.ts", "important"),
                ("packages/web/src/orders/order_page.ts", "nit"),
            ],
        ),
    ];
    for (name, wanted) in expect {
        let text = fixture(name);
        let findings = parse_findings(read::cut(&text).0, cwd);
        let found: Vec<(&str, &str)> = findings
            .iter()
            .map(|finding| (finding.file.as_str(), finding.severity.as_str()))
            .collect();
        assert_eq!(found, wanted, "{name}");
        for finding in &findings {
            assert!(finding.line.is_some(), "{name}: every finding has its line");
            let first = finding.summary.chars().next().unwrap();
            assert!(
                !"-:*\u{2014} ".contains(first),
                "{name}: {}",
                finding.summary
            );
            assert!(
                !finding.summary.to_lowercase().starts_with("important"),
                "{name}"
            );
        }
    }
    // Nothing of the explanation is taken for a finding.
    let text = fixture("large-both");
    let all = parse_findings(&text, cwd).len();
    assert!(all >= 4, "the whole text has at least the findings");
    let german = fixture("medium-both-german");
    assert_ne!(parse_findings(read::cut(&german).0, cwd), []);
}

/// What `/code-review medium` answered in 0.33.0 on the large change: a JSON
/// list and no line of the form `path:line`. A finding is never lost.
#[test]
fn the_json_list_of_the_old_second_pass() {
    let findings = parse_findings(
        &fixture("large-review-medium-json"),
        Path::new("/work/shop"),
    );
    assert_eq!(findings.len(), 10, "none was read before");
    assert_eq!(findings[0].file, "packages/api/src/returns/service.ts");
    assert_eq!(findings[0].line, Some(39));
    assert_eq!(findings[0].severity, "important");
    assert!(findings[0].failure_scenario.is_some());
}
