// The bench of the measures of 2027-01-01 (docs/plans/review-reading-trial.md,
// "Measured again through the code"). It is not a test of volee: it starts one
// real session of Claude Code, so it is never committed where the tests are.
// `measure.sh` appends it to crates/volee-daemon/src/explain/tests.rs, runs it
// once and takes it out again.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "a real session"]
async fn zz_measure() {
    let var = |name: &str| std::env::var(name).unwrap();
    let (repo, branch, what, language) = (var("VM_REPO"), var("VM_BRANCH"), var("VM_ASK"), var("VM_LANG"));
    let root = std::path::PathBuf::from(&repo);
    let state = std::path::PathBuf::from(var("VM_STATE"));
    std::fs::create_dir_all(&state).unwrap();
    let target = Target {
        guessed: false,
        repo_name: "shop".to_owned(),
        repo_root: root.clone(),
        cwd: root.clone(),
        branch: branch.clone(),
        base: "main".to_owned(),
    };
    let tip = target.tip().unwrap();
    let (_tx, stop) = tokio::sync::watch::channel(false);
    let real = Arc::new(session::ClaudeSession::new("claude".to_owned(), Duration::from_secs(600), stop));
    let mut out = serde_json::json!({"branch": branch, "ask": what, "tip": tip});
    if what == "review" || what == "thorough" {
        let depth = if what == "thorough" { session::Depth::Thorough } else { session::Depth::Quick };
        let language = tongue::bounded(Some(&language));
        let subject = session::Subject { base: "main", tip: &tip, language: &language, model: "haiku" };
        let diff = gitread::diff(&root, "main", &tip).unwrap();
        let commits = gitread::commits(&root, "main", &tip).unwrap();
        let instructions = gitread::instructions(&root, "main");
        let asked = Asked {
            cwd: root.clone(),
            args: session::args_of(&subject, Ask::Review, &instructions.text),
            input: Some(session::prompt(&subject, Ask::Review, depth, &commits, &diff)),
        };
        let stop = AtomicBool::new(false);
        let answered = tokio::task::spawn_blocking(move || real.run(&asked, &stop)).await.unwrap().unwrap();
        let mut file_at = |file: &str| gitread::blob(&root, &tip, file);
        let findings = crate::review::read_review(&answered.text, &root, &mut file_at);
        out["diff_bytes"] = diff.len().into();
        out["cost"] = serde_json::to_value(&answered.cost).unwrap();
        out["text"] = answered.text.into();
        out["findings"] = findings
            .iter()
            .map(|f| format!("{}:{:?} {} {}", f.file, f.line, f.severity, f.summary))
            .collect::<Vec<_>>()
            .into();
    } else {
        let reviews = Arc::new(
            Reviews::open(
                volee_config::Review::default(),
                RulesService::new(state.join("config")),
                &state.join("volee.db"),
                Arc::new(FakeReviewer::default()),
            )
            .unwrap(),
        );
        let facts = Facts {
            language: Box::new(move || Some(language.clone())),
            parts: Box::new(|target, tip| {
                let params = volee_proto::change::PartsParams { session_id: String::new(), from: None, to: Some(tip.to_owned()) };
                crate::work::change::read_parts(&volee_git::GitCli::new(), target, &params).map_or(0, |p| p.touched)
            }),
            when: Box::new(When::default),
        };
        let explains = Arc::new(Explains::open(&state, real, Arc::clone(&reviews), facts));
        let ask = if what == "both" { Ask::Both } else { Ask::Explain };
        let handle = tokio::runtime::Handle::current();
        let (e, t) = (Arc::clone(&explains), target.clone());
        let first = tokio::task::spawn_blocking(move || e.request(&handle, &t, ask, false)).await.unwrap();
        out["first"] = serde_json::to_value(&first).unwrap();
        let mut view = first;
        while view.state == State::Writing {
            tokio::time::sleep(Duration::from_millis(500)).await;
            let (e, t) = (Arc::clone(&explains), target.clone());
            view = tokio::task::spawn_blocking(move || e.view(&t, None)).await.unwrap();
        }
        out["view"] = serde_json::to_value(&view).unwrap();
        // Asked again for the same commit: nothing is asked.
        let handle = tokio::runtime::Handle::current();
        let (e, t) = (Arc::clone(&explains), target.clone());
        let again = tokio::task::spawn_blocking(move || e.request(&handle, &t, ask, false)).await.unwrap();
        out["again"] = serde_json::json!({"state": again.state, "message": again.message});
        out["review"] = reviews.current(&target).map_or(serde_json::Value::Null, |review| {
            review
                .findings
                .iter()
                .map(|f| format!("{}:{:?} {} {}", f.file, f.line, f.severity, f.summary))
                .collect::<Vec<_>>()
                .into()
        });
    }
    std::fs::write(var("VM_OUT"), serde_json::to_string_pretty(&out).unwrap()).unwrap();
}
