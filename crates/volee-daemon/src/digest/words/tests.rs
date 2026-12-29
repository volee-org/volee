use serde_json::json;

use super::*;

#[test]
fn a_clear_name_is_the_program_and_its_own_argument() {
    for (command, name) in [
        ("cargo test", "cargo test"),
        ("cargo test --workspace --all-features", "cargo test"),
        ("cargo +1.90 check --workspace", "cargo check"),
        ("cargo nextest run --workspace", "cargo nextest run"),
        ("npm run build", "npm run build"),
        ("npm run test:unit -- --watch", "npm run test:unit"),
        ("npm --prefix web run build", "npm run build"),
        ("docker compose up -d", "docker compose up"),
        ("go run ./cmd/main.go", "go run main.go"),
        ("make", "make"),
        ("make -C docs html", "make html"),
        ("git -C /work/shop status --short", "git status"),
        ("npx -y vite build", "npx vite"),
        // A script, by its name and not where it is.
        ("python3 import.py", "python3 import.py"),
        (
            "python3 -u /work/shop/tools/import.py --all",
            "python3 import.py",
        ),
        (
            "/opt/homebrew/bin/python3.12 tools/import.py",
            "python3.12 import.py",
        ),
        ("python3 -m http.server 8000", "python3 -m http.server"),
        ("node node_modules/.bin/vite", "node vite"),
        ("./tools/gate.sh --all", "gate.sh"),
        ("bash tools/gate.sh", "bash gate.sh"),
        ("tail notes/build.log", "tail build.log"),
        ("pytest tests/unit", "pytest"),
        // What comes before it says nothing.
        ("cd /work/shop && cargo test", "cargo test"),
        ("cd web\nnpm run dev", "npm run dev"),
        (
            "export A=1; source .venv/bin/activate; python3 import.py",
            "python3 import.py",
        ),
        ("sudo make install", "make install"),
        ("sudo -u postgres psql", "psql"),
        ("env RUST_LOG=debug cargo test", "cargo test"),
        ("env -i A=1 B=2 make all", "make all"),
        ("FOO=1 BAR='a b' cargo test", "cargo test"),
        ("time nice -n 10 cargo build", "cargo build"),
        ("timeout -k 5 300 cargo test", "cargo test"),
        ("nohup ./serve.sh > out.log 2>&1 &", "serve.sh"),
        (
            "lockf -k /w/a.lock nice -n 19 env A=4 cargo clippy",
            "cargo clippy",
        ),
        ("flock -n /w/a.lock make all", "make all"),
        ("$TOOLS/bin/gate.sh --all", "gate.sh"),
        ("\"$TOOLS\"/gate.sh --all", "gate.sh"),
        // What it reads is its last word.
        ("sed -n 1,80p src/query.rs", "sed query.rs"),
        ("sed -i '' 's/a/b/' src/query.rs", "sed query.rs"),
        ("tail -n 40 notes/build.log", "tail build.log"),
        ("sed -n 1,80p", "sed"),
        ("mkdir -p out && python3 import.py", "python3 import.py"),
        ("if true; then cargo test; fi", "cargo test"),
        ("for f in a b; do rustfmt $f; done", "rustfmt"),
        ("# the tests\ncargo test", "cargo test"),
        ("echo go; sleep 5; cargo test", "cargo test"),
        ("sleep 45; echo done", "sleep"),
        ("cd /work", "cd"),
        ("sleep 40; exit 3", "sleep"),
        ("make all || exit 1", "make all"),
        // A shell in a shell.
        ("bash -c \"cargo test\"", "cargo test"),
        ("bash -lc 'cd /work && npm run build'", "npm run build"),
        ("sh -c \"bash -c 'make all'\"", "make all"),
        // A pipe: what starts it.
        ("cargo test 2>&1 | tail -40", "cargo test"),
        ("cat rows.csv | python3 import.py", "cat rows.csv"),
        ("(cargo test; cargo clippy) | tee out.log", "cargo test"),
        ("cargo \\\n  test", "cargo test"),
    ] {
        assert_eq!(of_command(command).as_deref(), Some(name), "{command}");
    }
}

#[test]
fn a_clear_name_shows_no_path_variable_nor_value() {
    // Every secret of the table has this in it.
    const SECRET: &str = "hunter2";
    for (command, name) in [
        ("TOKEN=hunter2 cargo test", Some("cargo test")),
        ("export TOKEN=hunter2 && ./deploy.sh", Some("deploy.sh")),
        ("env API_KEY=hunter2 node server.js", Some("node server.js")),
        (
            "curl -H 'Authorization: Bearer hunter2' https://a.example",
            Some("curl"),
        ),
        ("curl https://bob:hunter2@a.example/file.json", Some("curl")),
        (
            "git clone https://bob:hunter2@a.example/shop.git",
            Some("git clone"),
        ),
        ("git https://bob:hunter2@a.example/shop.git", Some("git")),
        ("mysql -phunter2 shop", Some("mysql")),
        ("mysql -p hunter2 shop", Some("mysql")),
        ("login hunter2", Some("login")),
        ("vault login hunter2", Some("vault")),
        (
            "echo hunter2 | docker login -u bob --password-stdin",
            Some("docker login"),
        ),
        ("echo hunter2", Some("echo")),
        ("docker --password hunter2 login", Some("docker")),
        ("npm run hunter2=1", Some("npm run")),
        ("npm --otp hunter2 publish", Some("npm")),
        ("python3 -c 'print(\"hunter2\")'", Some("python3")),
        ("python3 - hunter2", Some("python3")),
        ("node --eval hunter2", Some("node")),
        ("./sync.sh hunter2", Some("sync.sh")),
        // An option that nobody knows may take the word after it.
        ("sudo -p hunter2 make all", Some("sudo")),
        ("make -s hunter2", Some("make")),
        ("cargo run hunter2", Some("cargo run")),
        ("just deploy hunter2", Some("just deploy")),
        ("perl -E hunter2", Some("perl")),
        ("bash gate.sh -c hunter2", Some("bash gate.sh")),
        (
            "bash -o pipefail -c 'curl -u hunter2 a.example'",
            Some("curl"),
        ),
        ("sync --to=hunter2.txt", Some("sync")),
        (
            "scp key.pem bob@hunter2.example:key.pem",
            Some("scp key.pem"),
        ),
        ("bash -c \"curl -u bob:hunter2 a.example\"", Some("curl")),
        // A quote that is never closed: the program alone.
        ("bash -c \"cargo hunter2", Some("bash")),
        ("cargo 'hunter2", Some("cargo")),
        ("npm run \"hunter2", Some("npm run")),
        ("cat \"hunter2.txt", Some("cat")),
        // The text given to a command holds no command.
        ("read X <<EOF\nhunter2 it\nEOF", Some("read")),
        ("cat > a.env <<-'EOF'\nhunter2 it\nEOF\nmake", Some("cat")),
        (
            "cd a; python3 - <<EOF | tee b.log\nhunter2\nEOF",
            Some("python3"),
        ),
        ("sed -e s/a/hunter2.txt", Some("sed")),
        ("sed -i '' s/a/hunter2.txt", Some("sed")),
        ("sed -e p -e s/a/hunter2.txt", Some("sed")),
        ("$HUNTER2/hunter2", None),
        ("\"$(cat a/hunter2.sh)\" run", None),
        ("\"$(cat x) a/hunter2.sh\" run", None),
        // Nobody knows what it is.
        ("$HUNTER2 hunter2", None),
        ("$(cat hunter2.txt) run", None),
        ("`cat hunter2.txt` run", None),
        ("\"$BIN/hunter2\" run", None),
        ("'hunter2", None),
        ("cargo $(cat hunter2.txt)", Some("cargo")),
        ("python3 $HOME/hunter2.py", Some("python3")),
        ("", None),
        ("   \n  ", None),
        ("TOKEN=hunter2", None),
    ] {
        let found = of_command(command);
        assert_eq!(found.as_deref(), name, "{command}");
        assert!(!found.unwrap_or_default().contains(SECRET), "{command}");
    }
    // What looks drawn at random is no name either.
    for command in [
        "npm run a81f3cd29b7740e1a81f3cd29b7740e1",
        "python3 sk4f9a81f3cd29b7740e1.py",
    ] {
        let name = of_command(command).unwrap();
        assert!(!name.contains("f3cd29"), "{name}");
    }
}

#[test]
fn a_name_is_never_a_command_cut_in_its_middle() {
    let long = format!("cargo test {}", "--package orders ".repeat(2_000));
    assert_eq!(of_command(&long).as_deref(), Some("cargo test"));
    let quoted = format!("bash -c \"echo {}; cargo test\"", "x".repeat(READ));
    assert_eq!(of_command(&quoted).as_deref(), Some("bash"));
    let named = format!("./{}.sh", "x".repeat(200));
    assert_eq!(of_command(&named), None);
}

#[test]
fn any_text_gives_a_short_name_or_none() {
    let signs: Vec<char> = "ab1 \t\n\\'\"$`(){}[]<>|&;#=-./:@~*?!é\u{1b}\u{202e}\u{7}"
        .chars()
        .collect();
    let mut seed: u64 = 88_172_645_463_325_252;
    let mut roll = |sides: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        usize::try_from(seed % sides as u64).unwrap()
    };
    for _ in 0..20_000 {
        let length = roll(40);
        let text: String = (0..length).map(|_| signs[roll(signs.len())]).collect();
        for name in [
            of_command(&text),
            Some(of_process(&text)),
            one_line(&text, 20),
        ] {
            let name = name.unwrap_or_default();
            assert!(name.chars().count() <= 3 * WORD, "{text:?} gave {name:?}");
            assert!(!name.chars().any(hides), "{text:?} gave {name:?}");
        }
        let name = of_command(&text).unwrap_or_default();
        assert!(
            !name.contains(['/', '$', '=', '`', '"']),
            "{text:?} gave {name:?}"
        );
    }
}

#[test]
fn a_program_is_named_by_its_words_in_the_process_table() {
    for (command, name) in [
        ("cargo test --workspace", "cargo test"),
        (
            "/usr/bin/python3 /work/import.py --token hunter2",
            "python3 import.py",
        ),
        (
            "/opt/bin/node /w/node_modules/.bin/vite --port 4010",
            "node vite",
        ),
        ("/bin/bash /w/gate.sh --all", "bash gate.sh"),
        ("/bin/bash /w/gate.sh -c hunter2", "bash gate.sh"),
        ("bash -c cd web && npm run dev", "npm run dev"),
        ("curl -H Authorization: Bearer hunter2", "curl"),
        ("sleep 300", "sleep"),
        ("postgres: bob shop hunter2", "a program"),
        ("", "a program"),
    ] {
        assert_eq!(of_process(command), name, "{command}");
    }
}

#[test]
fn what_an_agent_wrote_is_one_line_a_terminal_can_show() {
    assert_eq!(
        one_line("  Run \t the tests  ", 50).as_deref(),
        Some("Run the tests")
    );
    // Colours, a bell, a title of the window, a text turned round.
    let nasty = "Run\u{1b}[31m the\u{7} \u{202e}tests\u{200b}\u{9b}2J";
    assert_eq!(one_line(nasty, 50).as_deref(), Some("Run[31m the tests2J"));
    assert_eq!(one_line("\n\nFirst\nSecond", 50).as_deref(), Some("First…"));
    assert_eq!(one_line("First\r\n", 50).as_deref(), Some("First"));
    assert_eq!(one_line("abcdefghij", 5).as_deref(), Some("abcd…"));
    assert_eq!(one_line("\u{1b}\n\u{200b}", 5), None);
    assert_eq!(
        name_of(&json!({"command": "make", "description": "Build\nand more"})),
        "Build…"
    );
    assert_eq!(
        name_of(&json!({"command": "make all", "description": " \u{7} "})),
        "make all"
    );
    assert_eq!(name_of(&json!({"command": "$X"})), A_COMMAND);
}

#[test]
fn a_tool_call_is_said_in_words() {
    for (tool, input, words) in [
        (
            "Bash",
            json!({"command": "make", "description": "Build the guide"}),
            "Build the guide",
        ),
        (
            "Bash",
            json!({"command": "T=hunter2 make html"}),
            "runs make html",
        ),
        ("Bash", json!({"command": "$X hunter2"}), "runs a command"),
        (
            "Edit",
            json!({"file_path": "/work/src/query.rs"}),
            "changes query.rs",
        ),
        (
            "Write",
            json!({"file_path": "C:\\work\\a.txt"}),
            "writes a.txt",
        ),
        ("Read", json!({}), "reads a file"),
        ("Grep", json!({"pattern": "hunter2"}), "searches the files"),
        (
            "WebFetch",
            json!({"url": "https://bob:hunter2@a.example:80/x?k=hunter2"}),
            "opens a.example",
        ),
        ("WebFetch", json!({"url": "hunter2"}), "opens a web page"),
        (
            "SendMessage",
            json!({"to": "coord", "message": "hunter2"}),
            "writes to coord",
        ),
        (
            "SendMessage",
            json!({"to": "uds:/tmp/hunter2.sock"}),
            "writes to another agent",
        ),
        (
            "Agent",
            json!({"description": "cart totals"}),
            "starts a subagent: cart totals",
        ),
        (
            "Monitor",
            json!({"description": "the build"}),
            "watches: the build",
        ),
        (
            "mcp__shop__list_orders",
            json!({"k": "hunter2"}),
            "uses list_orders of shop",
        ),
        ("Brand\u{1b}New", json!({"k": "hunter2"}), "uses BrandNew"),
    ] {
        let said = did(tool, Some(&input));
        assert_eq!(said, words, "{tool} {input}");
        assert!(!said.contains("hunter2"));
    }
    assert_eq!(did("Bash", None), "runs a command");
}
