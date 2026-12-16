//! `volee mcp`: the MCP server of one agent, over stdio.
//!
//! An agent of any harness starts it with `--join <name>` to ask the person a
//! question (ADR 0008). Stdout is the MCP channel, so nothing else may be
//! printed on it.

use anyhow::{Context, Result};
use rmcp::ServiceExt;
use volee_mcp::VoleeMcp;
use volee_proto::questions::Asker;

use crate::connect::{connect_or_start, paths};

/// Serves the MCP tools as `name`, an agent of `harness` working in the
/// current directory, until the harness closes stdin.
pub(crate) async fn join(name: &str, harness: &str) -> Result<()> {
    drop(connect_or_start().await?);
    let asker = Asker {
        name: name.to_owned(),
        harness: harness.to_owned(),
        cwd: std::env::current_dir().context("cannot read the current directory")?,
    };
    let running = VoleeMcp::new(asker, paths()?.socket)
        .serve(rmcp::transport::stdio())
        .await
        .context("cannot start the MCP session on stdio")?;
    running
        .waiting()
        .await
        .context("the MCP session ended with an error")?;
    Ok(())
}
