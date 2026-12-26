//! The version a mission prepares (ADR 0061).

use volee_proto::records::LaunchRecord;
use volee_proto::ui::Place;
use volee_proto::work::{Step, Version, frozen};

use super::acts::{Did, Here, rewritten};

/// `1.2.3`, with or without its `v`, as numbers.
pub(crate) fn parse(number: &str) -> Option<[u64; 3]> {
    let number = number.strip_prefix('v').unwrap_or(number);
    let mut parts = number.split('.').map(|part| {
        let digits = !part.is_empty() && part.chars().all(|c| c.is_ascii_digit());
        part.parse::<u64>().ok().filter(|_| digits)
    });
    let found = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(found)
}

/// The number, written.
pub(crate) fn written([major, minor, patch]: [u64; 3]) -> String {
    format!("{major}.{minor}.{patch}")
}

/// The other open missions that prepare a version of the same repository.
pub(super) fn others<'a>(
    mission: Option<&'a str>,
    repo: &'a std::path::Path,
    launches: &'a [LaunchRecord],
) -> impl Iterator<Item = (&'a LaunchRecord, &'a Version)> {
    launches
        .iter()
        .filter(move |l| l.kind == Place::Mission && Some(l.id.as_str()) != mission)
        .filter_map(|l| Some((l, l.version.as_ref()?)))
        .filter(move |(_, version)| version.repo == repo)
}

/// Changes the number a mission shows. Its name and its branch stay.
pub(super) fn renumber(here: &Here, mission: &LaunchRecord, number: &str) -> Result<Did, String> {
    let name = mission.mission.clone().unwrap_or_default();
    let Some(version) = &mission.version else {
        return Err(format!("the mission {name} prepares no version"));
    };
    let Some(wanted) = parse(number.trim()) else {
        return Err(format!(
            "{number} is not a version: three numbers, such as 1.2.3"
        ));
    };
    if frozen(&mission.actions) {
        let released = mission
            .actions
            .iter()
            .any(|a| a.release && a.state == Step::Done);
        return Err(if released {
            "this version is released".to_owned()
        } else {
            "the release started: drop it to change the number".to_owned()
        });
    }
    let wanted = written(wanted);
    let mut others = others(Some(&mission.id), &version.repo, here.launches);
    if let Some((other, _)) = others.find(|(_, version)| version.number == wanted) {
        return Err(format!(
            "the mission {} prepares {wanted} already",
            other.mission.as_deref().unwrap_or_default()
        ));
    }
    let before = version.number.clone();
    rewritten(here, mission, |record| {
        if let Some(version) = &mut record.version {
            version.number.clone_from(&wanted);
        }
    })?;
    let mut did = Did::done(
        &name,
        None,
        format!("the version is {wanted} now, no longer {before}. Its name and its branch stay"),
    );
    did.noted = Some(format!("{name}: {}", did.answer.message));
    Ok(did)
}
