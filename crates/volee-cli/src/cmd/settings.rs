//! `volee config ls | set | reset`: the settings chosen in volee (ADR 0066),
//! listed and changed by the daemon, which knows who asks.

use anyhow::{Result, bail};
use serde_json::Value;
use volee_config::settings as rules;
use volee_proto::methods::{Empty, Method};
use volee_proto::settings::{SetParams, Setting, SettingsList, SettingsSet, Source};

use crate::connect::connect_or_start;
use crate::text::printable;

/// Asks the daemon, started when none runs.
fn ask<M: Method>(params: M::Params) -> Result<M::Output> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async { Ok(connect_or_start().await?.call::<M>(params).await?) })
}

/// Prints every setting.
pub(crate) fn list() -> Result<()> {
    for line in lines(&ask::<SettingsList>(Empty {})?) {
        println!("{line}");
    }
    Ok(())
}

fn lines(settings: &[Setting]) -> Vec<String> {
    let mut lines = Vec::new();
    for setting in settings {
        let from = match (setting.source, setting.lines.first()) {
            (Source::ConfigLua, Some(line)) => format!("config.lua, line {}", line.number),
            (Source::ConfigLua, None) => "config.lua".to_owned(),
            (Source::Chosen, _) => match &setting.read_from {
                Some(file) => format!("chosen, in {file}"),
                None => "chosen in volee".to_owned(),
            },
            (Source::Default, _) => "default".to_owned(),
        };
        let row = rules::row_of(&setting.key);
        let choices = match setting.up_to {
            Some(most) => format!("0 to {most}"),
            // A machine has many sounds, which `volee sound ls` lists.
            None if row.is_some_and(|row| row.shape == rules::Shape::Sound) => {
                "a sound (`volee sound ls`), a file or none".to_owned()
            }
            None if row.is_some_and(rules::Row::takes_others) => {
                row.map_or_else(String::new, rules::Row::accepted)
            }
            None if setting.choices.is_empty() => "`volee theme ls` lists them".to_owned(),
            None => {
                let words: Vec<String> = setting.choices.iter().map(rules::shown).collect();
                words.join(", ")
            }
        };
        lines.push(
            printable(&format!(
                "{:<22} {:<12} {from:<21} {choices}",
                setting.key,
                rules::shown(&setting.value)
            ))
            .into_owned(),
        );
        if let Some(below) = &setting.config {
            let line = (setting.lines.first())
                .map_or_else(String::new, |line| format!(", line {}", line.number));
            let below = rules::shown(below);
            let line = format!("  chosen in volee; config.lua says {below}{line}");
            lines.push(printable(&line).into_owned());
        }
        if let Some(problem) = &setting.problem {
            lines.push(printable(&format!("  {problem}")).into_owned());
        }
    }
    lines
}

/// Changes `key`, or takes away what was chosen.
pub(crate) fn choose(key: &str, value: Option<Value>) -> Result<()> {
    let done = ask::<SettingsSet>(SetParams {
        key: key.to_owned(),
        value,
    })?;
    if !done.ok {
        bail!("{}", printable(&done.message));
    }
    println!("{}", printable(&done.message));
    Ok(())
}

/// `volee config set`.
pub(crate) fn set(key: &str, typed: &str) -> Result<()> {
    let read = match (rules::row_of(key), rules::find(key)) {
        (Some(row), _) => row.read(typed),
        (None, Some(spec)) => spec.read(typed),
        (None, None) => bail!(
            "there is no setting named {key}: `{} config ls` lists them",
            super::name()
        ),
    };
    choose(key, Some(read.map_err(anyhow::Error::msg)?))
}

/// `volee config reset`.
pub(crate) fn reset(key: &str) -> Result<()> {
    choose(key, None)
}

#[cfg(test)]
mod tests {
    use volee_proto::settings::{Group, Line};

    use super::*;

    #[test]
    fn each_setting_says_its_value_where_it_comes_from_and_what_it_can_be() {
        let setting = Setting {
            key: "lead.answers".to_owned(),
            group: Group::Decides,
            value: true.into(),
            default: false.into(),
            source: Source::ConfigLua,
            choices: vec![true.into(), false.into()],
            up_to: None,
            refused: None,
            config: None,
            problem: None,
            lines: vec![Line {
                number: 12,
                text: "answers = true".to_owned(),
            }],
            read_from: None,
        };
        let volume = Setting {
            key: "sound.volume".to_owned(),
            value: 70.into(),
            source: Source::Default,
            choices: Vec::new(),
            up_to: Some(100),
            problem: Some("sound.json cannot be read".to_owned()),
            lines: Vec::new(),
            ..setting.clone()
        };
        let over = Setting {
            value: false.into(),
            source: Source::Chosen,
            config: Some(true.into()),
            ..setting.clone()
        };
        assert_eq!(
            lines(&[over, setting, volume]),
            [
                "lead.answers           off          chosen in volee       on, off",
                "  chosen in volee; config.lua says on, line 12",
                "lead.answers           on           config.lua, line 12   on, off",
                "sound.volume           70           default               0 to 100",
                "  sound.json cannot be read",
            ]
        );
    }
}
