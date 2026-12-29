//! The person's own instructions for a role (ADR 0078): files they write in the
//! folder `instructions` beside `config.lua`, the general one, then the one of
//! each project. volee reads them at a launch and never writes one. They are
//! put first in the brief, whole and as written: nothing is cut, reordered or
//! rewritten. A file that is not text volee can read refuses the launch.

use std::path::{Path, PathBuf};

use super::Kind;

/// The folder of the person's instructions, in the folder of `config.lua`.
pub const FOLDER: &str = "instructions";

/// The line of volee's that says whose words follow, and what wins.
pub(super) const HEADING: &str = "THE PERSON'S OWN INSTRUCTIONS\n\
     The person you work for wrote what follows, for every agent of your role. Where it differs \
     from the rest about how to work, do as they say. What always holds, at the end, holds \
     whatever is written here.\n";

/// The role of `kind`, as the files are named.
pub const fn role(kind: Kind) -> &'static str {
    match kind {
        Kind::Worker => "worker",
        Kind::Mission => "coordinator",
        Kind::Lead => "lead",
    }
}

/// One file of the person that a launch reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Own {
    /// Where it is.
    pub path: PathBuf,
    /// The project it is for; none for the general one.
    pub project: Option<String>,
    /// Its words, as written.
    pub text: String,
}

impl Own {
    /// How the person is told of it: its name and its size, never its words.
    pub fn said(&self) -> String {
        let lines = self.text.lines().count();
        let lines = if lines == 1 {
            "1 line".to_owned()
        } else {
            format!("{lines} lines")
        };
        let role = self.path.file_name().unwrap_or_default().to_string_lossy();
        match &self.project {
            Some(project) => format!("{project}/{role} ({lines})"),
            None => format!("{role} ({lines})"),
        }
    }
}

/// Whether `project` can name a folder of its own: one plain name.
fn plain(project: &str) -> bool {
    !project.is_empty() && project != "." && project != ".." && !project.contains(['/', '\\'])
}

/// Where the file of `kind` is: the general one, or the one of `project`.
pub fn file(folder: &Path, kind: Kind, project: Option<&str>) -> PathBuf {
    let name = format!("{}.md", role(kind));
    match project {
        Some(project) => folder.join("projects").join(project).join(name),
        None => folder.join(name),
    }
}

/// The files a launch of `kind` in `projects` reads, the general one first. A
/// file that is not there, or holds nothing, is no file. A lead is of no
/// project. An error is one sentence for the person: nothing starts on half of
/// what they wrote.
pub fn read(folder: &Path, kind: Kind, projects: &[&str]) -> Result<Vec<Own>, String> {
    if folder.as_os_str().is_empty() {
        return Ok(Vec::new());
    }
    let mut places = vec![(file(folder, kind, None), None)];
    if kind != Kind::Lead {
        for project in projects.iter().filter(|project| plain(project)) {
            let place = (
                file(folder, kind, Some(project)),
                Some((*project).to_owned()),
            );
            if !places.contains(&place) {
                places.push(place);
            }
        }
    }
    let mut files = Vec::new();
    for (path, project) in places {
        match std::fs::read_to_string(&path) {
            Ok(text) if text.trim().is_empty() => {}
            Ok(text) => files.push(Own {
                path,
                project,
                text,
            }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(format!(
                    "cannot read your instructions {}: {error}. Nothing was launched: an agent \
                     never starts on half of what you wrote",
                    path.display()
                ));
            }
        }
    }
    Ok(files)
}

/// The part of a brief that is the person's: first, under one line of volee's.
/// Empty when they wrote nothing.
pub(super) fn part(files: &[Own]) -> String {
    if files.is_empty() {
        return String::new();
    }
    let mut text = HEADING.to_owned();
    for file in files {
        if let Some(project) = &file.project {
            text.push_str("For the project ");
            text.push_str(project);
            text.push_str(":\n");
        }
        text.push_str(&file.text);
        if !file.text.ends_with('\n') {
            text.push('\n');
        }
    }
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_general_file_comes_first_then_the_one_of_the_project_as_written() {
        let folder = tempfile::tempdir().unwrap();
        let general = file(folder.path(), Kind::Worker, None);
        let api = file(folder.path(), Kind::Worker, Some("api"));
        std::fs::create_dir_all(api.parent().unwrap()).unwrap();
        std::fs::write(&general, "Commit in  French.\n\n  - keep   my spaces").unwrap();
        std::fs::write(&api, "Never touch migrations/.\n").unwrap();
        // Another role's, and an empty one, are not read.
        std::fs::write(file(folder.path(), Kind::Lead, None), "Be brief.\n").unwrap();
        std::fs::write(file(folder.path(), Kind::Mission, None), "  \n").unwrap();
        let files = read(folder.path(), Kind::Worker, &["api", "web", "../x"]).unwrap();
        let said: Vec<String> = files.iter().map(Own::said).collect();
        assert_eq!(said, ["worker.md (3 lines)", "api/worker.md (1 line)"]);
        let part = part(&files);
        assert!(part.starts_with(HEADING));
        // Whole and as written: not a space is changed.
        let expected = "Commit in  French.\n\n  - keep   my spaces\nFor the project api:\n\
                        Never touch migrations/.\n\n";
        assert_eq!(part.strip_prefix(HEADING).unwrap(), expected);
        assert_eq!(read(folder.path(), Kind::Mission, &["api"]).unwrap(), []);
        // A lead is of no project.
        let lead = read(folder.path(), Kind::Lead, &["api"]).unwrap();
        assert_eq!(lead.len(), 1);
        assert_eq!(lead[0].project, None);
    }

    #[test]
    fn nothing_written_adds_nothing_and_a_file_that_is_not_text_refuses_the_launch() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(read(folder.path(), Kind::Worker, &["api"]).unwrap(), []);
        assert_eq!(read(Path::new(""), Kind::Worker, &["api"]).unwrap(), []);
        assert_eq!(part(&[]), "");
        let path = file(folder.path(), Kind::Worker, None);
        std::fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
        let why = read(folder.path(), Kind::Worker, &[]).unwrap_err();
        assert!(why.contains(&path.display().to_string()), "{why}");
        assert!(why.contains("Nothing was launched"), "{why}");
    }
}
