//! Every statement of the store keeps its plan under SQLite's stable planner.
//!
//! The store turns that planner on (`Store::configure`). Without it, SQLite
//! looks at the values bound to a statement to know whether an index that
//! covers part of the rows may be used, and then prepares the statement again
//! each time a value is bound: the hooks of a session, read at each build of
//! what the interfaces show, were parsed and planned again at every call.
//!
//! The setting holds for every statement, so every statement is checked: the
//! statements are read from the sources of this crate, so one that is added
//! is checked without being listed here, and each is planned by a store with
//! the setting and by one without, with several values bound. A plan that
//! differs fails the test, with the statement and both plans.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use rusqlite::config::DbConfig;
use rusqlite::types::Value;
use rusqlite::{Connection, params_from_iter};

use crate::Store;

/// How a statement starts.
const STARTS: [&str; 5] = ["SELECT ", "INSERT ", "UPDATE ", "DELETE ", "WITH "];

/// The parts of the one statement that is built for several tables
/// (`went_on::carry`), as it names them.
const PARTS: [&str; 4] = ["{table}", "{column}", "{how}", "{only}"];

/// The string literals of a Rust source, its comments left out and a line that
/// goes on joined to the one before.
fn literals(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '/' if chars.peek() == Some(&'/') => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            // The character '"' starts no string.
            '\'' => {
                let mut ahead = chars.clone();
                if ahead.next() == Some('"') && ahead.next() == Some('\'') {
                    chars = ahead;
                }
            }
            '"' => {
                let mut text = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => match chars.next() {
                            Some('\n') => while chars.next_if(|c| c.is_whitespace()).is_some() {},
                            Some('n') => text.push('\n'),
                            Some(other) => text.push(other),
                            None => {}
                        },
                        c => text.push(c),
                    }
                }
                found.push(text);
            }
            _ => {}
        }
    }
    found
}

/// The text constants of a source, by their name: statements are built with them.
fn constants(source: &str) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for (at, word) in source.match_indices("const ") {
        let Some((name, value)) = source[at + word.len()..].split_once(": &str =") else {
            continue;
        };
        let named = !name.is_empty() && name.chars().all(|c| c.is_ascii_uppercase() || c == '_');
        if let Some(text) = literals(value).into_iter().next().filter(|_| named) {
            found.insert(name.to_owned(), text);
        }
    }
    found
}

/// What `went_on::carry` builds its statement with, one row for each table:
/// the table, the column, how, and only where.
fn built(source: &str) -> Vec<Vec<String>> {
    source
        .match_indices("to(\"")
        .filter_map(|(at, _)| source[at..].split_once(')'))
        .map(|(call, _)| literals(call))
        .filter(|parts| parts.len() == PARTS.len())
        .collect()
}

/// `text` with the constants it names put in, once for each table when it is
/// the statement built for several.
fn filled(file: &str, text: &str, source: &str) -> Vec<String> {
    let mut text = text.to_owned();
    for (name, value) in constants(source) {
        text = text.replace(&format!("{{{name}}}"), &value);
    }
    let all = if PARTS.iter().all(|part| text.contains(part)) {
        built(source)
            .iter()
            .map(|row| {
                PARTS
                    .iter()
                    .zip(row)
                    .fold(text.clone(), |text, (part, with)| text.replace(part, with))
            })
            .collect()
    } else {
        vec![text.clone()]
    };
    assert!(
        !all.is_empty() && all.iter().all(|sql| !sql.contains('{')),
        "{file}: this test cannot build the statement `{text}`: teach it how"
    );
    all
}

/// Every statement the store runs once its tables are made, with the file it
/// is in. What makes the tables (`migrations.rs`) runs once and binds nothing.
fn statements() -> Vec<(String, String)> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files: Vec<_> = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    files.sort();
    let mut found = Vec::new();
    for path in files {
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        let rust = path.extension().is_some_and(|extension| extension == "rs");
        if !rust || ["migrations.rs", "plans.rs"].contains(&file.as_str()) {
            continue;
        }
        let source = fs::read_to_string(&path).unwrap();
        // The tests of a file come last, and their statements are not the store's.
        let source = source.split("#[cfg(test)]").next().unwrap_or_default();
        for literal in literals(source) {
            let text = literal.split_whitespace().collect::<Vec<_>>().join(" ");
            if STARTS.iter().any(|start| text.starts_with(start)) {
                for sql in filled(&file, &text, source) {
                    found.push((file.clone(), sql));
                }
            }
        }
    }
    found
}

/// What is bound to every parameter of a statement, one after the other:
/// nothing, a number, the id of a session, and each of the two words the
/// index of the messages is made with (the only values an index of the store
/// names).
fn bound() -> [Value; 5] {
    [
        Value::Null,
        Value::Integer(1),
        Value::Text("s1".into()),
        Value::Text("SendMessage".into()),
        Value::Text("cross-session-message".into()),
    ]
}

/// The plan of `sql` with `values` bound, as SQLite words it.
fn plan(connection: &Connection, sql: &str, values: Vec<Value>) -> rusqlite::Result<Vec<String>> {
    let mut statement = connection.prepare(&format!("EXPLAIN QUERY PLAN {sql}"))?;
    statement
        .query_map(params_from_iter(values), |row| row.get(3))?
        .collect()
}

/// The plan of `sql` with `value` bound to each of its parameters.
fn plan_with(connection: &Connection, sql: &str, value: &Value) -> rusqlite::Result<Vec<String>> {
    let parameters = connection.prepare(sql)?.parameter_count();
    plan(connection, sql, vec![value.clone(); parameters])
}

/// A store as it is opened, and one whose planner looks at what is bound.
fn both() -> (Store, Store) {
    let stable = Store::open_in_memory().unwrap();
    let looks = Store::open_in_memory().unwrap();
    looks
        .connection
        .set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_QPSG, false)
        .unwrap();
    (stable, looks)
}

#[test]
fn the_store_opens_with_the_stable_planner() {
    let store = Store::open_in_memory().unwrap();
    let on = store
        .connection
        .db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_QPSG)
        .unwrap();
    assert!(on);
}

#[test]
fn every_statement_of_the_store_keeps_its_plan_under_the_stable_planner() {
    let (stable, looks) = both();
    let statements = statements();
    let mut differ = Vec::new();
    for (file, sql) in &statements {
        for value in bound() {
            let of = |store: &Store| {
                plan_with(&store.connection, sql, &value)
                    .unwrap_or_else(|error| panic!("{file}: cannot plan `{sql}`: {error}"))
            };
            let (with, without) = (of(&stable), of(&looks));
            if with != without {
                differ.push(format!(
                    "{file}: {sql}\n  bound: {value:?}\n  stable planner: {with:?}\n  \
                     planner that looks at what is bound: {without:?}"
                ));
            }
        }
    }
    assert!(
        differ.is_empty(),
        "the stable planner changes a plan:\n{}",
        differ.join("\n")
    );

    // It did read the statements: those of the three files that ask the tables
    // with an index that covers part of their rows, and the one this is for.
    let about = |table: &str| {
        statements
            .iter()
            .filter(|(_, sql)| sql.contains(table))
            .count()
    };
    assert!(
        statements.len() >= 120 && about("hook_events") >= 16 && about("questions") >= 24,
        "{} statements, {} of the hook events, {} of the questions",
        statements.len(),
        about("hook_events"),
        about("questions")
    );
    assert!(
        statements
            .iter()
            .any(|(_, sql)| sql == crate::hooks::OF_A_SESSION_AFTER),
        "the hooks of a session are not among them"
    );
    let carried = statements
        .iter()
        .filter(|(_, sql)| sql.contains("FROM went_on WHERE went_on."));
    assert_eq!(carried.count(), 5, "the statement built for each table");
}

#[test]
fn a_plan_that_depends_on_what_is_bound_would_be_seen() {
    // An index of the rows where `b` is five. A planner that looks at what is
    // bound uses it when five is bound; the stable one cannot know. No
    // statement of the store asks so: this only shows that the comparison
    // above, which binds and plans the same way, sees such a difference.
    const SQL: &str = "SELECT a FROM t WHERE a = ?1 AND b = ?2";
    let (stable, looks) = both();
    let of = |store: &Store, b: i64| {
        plan(
            &store.connection,
            SQL,
            vec![Value::Integer(1), Value::Integer(b)],
        )
        .unwrap()
    };
    for store in [&stable, &looks] {
        store
            .connection
            .execute_batch(
                "CREATE TEMP TABLE t (a, b); CREATE INDEX temp.t_five ON t (a) WHERE b = 5;",
            )
            .unwrap();
    }
    assert_eq!(of(&looks, 5), ["SEARCH t USING INDEX t_five (a=?)"]);
    assert_eq!(of(&looks, 6), ["SCAN t"]);
    assert_eq!(of(&stable, 5), ["SCAN t"]);
    assert_eq!(of(&stable, 6), ["SCAN t"]);
}
