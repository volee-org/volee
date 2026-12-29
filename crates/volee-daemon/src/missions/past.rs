//! What is kept of a mission when it is closed, for the page History of an
//! interface: where it worked, what it prepared, who did it and what came of
//! each action. Written once, from what the daemon knew then.
//!
//! Pure but for [`web_of`], which asks git for the remote of a repository.

use std::path::Path;

use volee_proto::history::{Closed, Done, Link};
use volee_proto::mission::display_name;
use volee_proto::ui::{Place, Snapshot, UiAgent};

/// What whoever closes a mission says of it, beyond its line.
pub(crate) struct Said<'a> {
    /// The agent that closes it; `None` for the person.
    pub(crate) by: Option<&'a str>,
    /// What was stopped, tidied and kept.
    pub(crate) report: &'a str,
    /// The sessions and names of the workers whose work stays.
    pub(crate) keep: &'a [String],
}

/// What `mission` is in `snapshot`, about to be closed. `web` gives the address
/// of the repository a folder is in, on its forge, when it has one.
pub(crate) fn kept(
    snapshot: &Snapshot,
    mission: &str,
    said: &Said<'_>,
    web: &dyn Fn(&Path) -> Option<String>,
) -> Closed {
    let open = |card: &&volee_proto::ui::MissionCard| card.name == mission;
    let card = snapshot
        .missions
        .iter()
        .filter(|card| card.closed_on.is_none())
        .find(open);
    let mut agents: Vec<&UiAgent> = snapshot
        .agents
        .iter()
        .filter(|a| a.mission.as_deref() == Some(mission) && a.place != Place::Lead)
        .collect();
    // Its coordinator first, then by name.
    agents.sort_by_key(|a| (a.place != Place::Mission, display_name(a)));
    let mut closed = Closed {
        closed_by: said.by.map(str::to_owned),
        report: Some(said.report.trim().to_owned()).filter(|report| !report.is_empty()),
        ..Closed::default()
    };
    for tree in card.iter().flat_map(|card| &card.trees) {
        let name = tree.repo.file_name().map(|name| name.to_string_lossy());
        add(&mut closed.repos, name.as_deref());
    }
    for agent in &agents {
        add(&mut closed.repos, agent.repo.as_deref());
        add(&mut closed.by, Some(&display_name(agent)));
        let stays = said.keep.contains(&agent.session_id);
        if stays {
            add(&mut closed.left, Some(&display_name(agent)));
        }
    }
    if let Some(version) = card.and_then(|card| card.version.as_ref()) {
        closed.version = Some(version.version.number.clone());
        if version.released() {
            let tag = version.version.tag();
            let url = web(&version.version.repo).map(|web| format!("{web}/releases/tag/{tag}"));
            closed.links.push(Link { label: tag, url });
        }
    }
    for agent in &agents {
        let Some(number) = agent.changes.and_then(|changes| changes.pull_request) else {
            continue;
        };
        let label = format!("#{number}");
        if closed.links.iter().all(|link| link.label != label) {
            let url = web(agent.folder()).map(|web| format!("{web}/pull/{number}"));
            closed.links.push(Link { label, url });
        }
    }
    for action in card.iter().flat_map(|card| &card.actions) {
        closed.actions.push(Done {
            goal: action.goal.clone(),
            result: action.result.clone(),
            by: action
                .done_by
                .as_ref()
                .map(volee_proto::work::Asker::spoken),
        });
    }
    closed
}

/// Adds `name` once, in the order it came.
fn add(names: &mut Vec<String>, name: Option<&str>) {
    if let Some(name) = name.filter(|name| !name.is_empty())
        && names.iter().all(|known| known != name)
    {
        names.push(name.to_owned());
    }
}

/// The address of the repository of `folder` on its forge, read from its remote
/// `origin`. `None` without one, or when it is a path on this machine.
pub(crate) fn web_of(folder: &Path) -> Option<String> {
    let said = crate::acts::ask_git(folder, &["remote", "get-url", "origin"]);
    let (_, url) = said.filter(|(code, _)| *code == Some(0))?;
    address(&url)
}

/// `https://host/owner/name` from the address of a remote, in the forms git
/// takes: `git@host:owner/name.git`, `https://host/owner/name`,
/// `ssh://git@host:22/owner/name.git`. What a remote keeps to sign in (a user, a
/// password, a port) is never in it.
fn address(remote: &str) -> Option<String> {
    let remote = remote.trim();
    let (host, path) = match remote.split_once("://") {
        Some((scheme, _)) if scheme.eq_ignore_ascii_case("file") => return None,
        Some((_, rest)) => rest.split_once('/')?,
        None => {
            let (host, path) = remote.split_once(':')?;
            if host.contains('/') {
                return None;
            }
            (host, path)
        }
    };
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    let host = host.split_once(':').map_or(host, |(host, _)| host);
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let plain = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    let named = path.split('/').count() >= 2 && path.split('/').all(plain);
    (plain(host) && named).then(|| format!("https://{host}/{path}"))
}

/// What the store keeps of it, and gives back.
pub(crate) fn written(closed: &Closed) -> Option<String> {
    serde_json::to_string(closed).ok()
}

/// What the store kept, read again. One nobody understands is as none.
pub(crate) fn read(detail: Option<&str>) -> Option<Closed> {
    serde_json::from_str(detail?).ok()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use volee_proto::ui::{Changes, MissionCard};
    use volee_proto::work::{Action, Asker, Step, TreeCard, Version, VersionCard};

    use super::*;

    fn agent(name: &str, place: Place, pull_request: Option<u64>) -> UiAgent {
        UiAgent {
            session_id: format!("s-{name}"),
            name: Some(name.to_owned()),
            place,
            mission: Some("cart".to_owned()),
            repo: Some("shop".to_owned()),
            cwd: PathBuf::from("/w").join(name),
            changes: Some(Changes {
                pull_request,
                ..Changes::default()
            }),
            ..UiAgent::default()
        }
    }

    fn snapshot(tagged: bool) -> Snapshot {
        let version = Version {
            repo: PathBuf::from("/src/shop"),
            number: "1.4.0".to_owned(),
            v: true,
            tagged_at: tagged.then_some(5),
            ..Version::default()
        };
        let action = Action {
            id: 1,
            goal: "Sell in euros".to_owned(),
            state: Step::Done,
            result: Some("Prices are in euros.".to_owned()),
            done_by: Some(Asker {
                session: Some("s-prices".to_owned()),
                name: Some("prices".to_owned()),
            }),
            ..Action::default()
        };
        Snapshot {
            agents: vec![
                agent("prices", Place::Worker, Some(12)),
                agent("cart-lead", Place::Mission, None),
                agent("basket", Place::Worker, Some(12)),
                UiAgent {
                    mission: Some("other".to_owned()),
                    ..agent("elsewhere", Place::Worker, Some(3))
                },
            ],
            missions: vec![MissionCard {
                name: "cart".to_owned(),
                trees: vec![TreeCard {
                    repo: PathBuf::from("/src/api"),
                    ..TreeCard::default()
                }],
                version: Some(VersionCard::of(version, &[])),
                actions: vec![action],
                ..MissionCard::default()
            }],
            ..Snapshot::default()
        }
    }

    fn said(keep: &[String]) -> Said<'_> {
        Said {
            by: Some("cart-lead"),
            report: " 2 stopped, 1 kept. ",
            keep,
        }
    }

    #[test]
    fn a_closed_mission_keeps_where_who_what_and_what_it_left() {
        let web = |_: &Path| Some("https://git.example.org/team/shop".to_owned());
        let keep = ["s-basket".to_owned()];
        let closed = kept(&snapshot(true), "cart", &said(&keep), &web);
        assert_eq!(closed.repos, ["api", "shop"]);
        assert_eq!(closed.by, ["cart-lead", "basket", "prices"]);
        assert_eq!(closed.left, ["basket"]);
        assert_eq!(closed.closed_by.as_deref(), Some("cart-lead"));
        assert_eq!(closed.report.as_deref(), Some("2 stopped, 1 kept."));
        assert_eq!(closed.mark(), Some("v1.4.0"));
        let links: Vec<_> = closed.links.iter().map(|l| l.url.as_deref()).collect();
        assert_eq!(
            links,
            [
                Some("https://git.example.org/team/shop/releases/tag/v1.4.0"),
                Some("https://git.example.org/team/shop/pull/12"),
            ],
            "one pull request is named once"
        );
        assert_eq!(closed.actions[0].by.as_deref(), Some("prices"));
        assert_eq!(read(written(&closed).as_deref()), Some(closed));
    }

    #[test]
    fn a_version_that_never_went_out_is_named_without_a_link() {
        let none = |_: &Path| None;
        let closed = kept(&snapshot(false), "cart", &said(&[]), &none);
        assert_eq!(closed.version.as_deref(), Some("1.4.0"));
        assert_eq!(closed.mark(), Some("#12"));
        assert_eq!(closed.address(), None, "no remote, no address");
        assert_eq!(closed.left, Vec::<String>::new());
    }

    #[test]
    fn a_mission_nobody_knows_keeps_only_what_was_said() {
        let none = |_: &Path| None;
        let closed = kept(&Snapshot::default(), "gone", &said(&[]), &none);
        assert_eq!(closed.by, Vec::<String>::new());
        assert_eq!(closed.closed_by.as_deref(), Some("cart-lead"));
    }

    #[test]
    fn the_address_of_a_remote_has_no_user_no_port_and_no_secret() {
        let cases = [
            (
                "git@git.example.org:team/shop.git",
                "https://git.example.org/team/shop",
            ),
            (
                "https://git.example.org/team/shop",
                "https://git.example.org/team/shop",
            ),
            (
                "https://me:secret@git.example.org/team/shop.git\n",
                "https://git.example.org/team/shop",
            ),
            (
                "ssh://git@git.example.org:22/team/sub/shop.git",
                "https://git.example.org/team/sub/shop",
            ),
        ];
        for (remote, web) in cases {
            assert_eq!(address(remote).as_deref(), Some(web), "{remote}");
        }
        for local in [
            "/src/shop",
            "file:///src/shop",
            "../shop",
            "host:alone",
            "a b:c/d",
        ] {
            assert_eq!(address(local), None, "{local}");
        }
    }

    #[test]
    fn what_nobody_understands_is_as_nothing() {
        assert_eq!(read(None), None);
        assert_eq!(read(Some("not json")), None);
    }
}
