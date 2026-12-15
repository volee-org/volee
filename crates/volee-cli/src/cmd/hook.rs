//! `volee hook`: what the hooks an earlier volee gave a session still call.
//! It reads the payload and succeeds in silence, so that such a session is
//! neither blocked nor slowed down: an unknown command would exit 2, which
//! Claude Code reads as "block this".

use std::process::ExitCode;

/// Reads the payload, so that the caller's write does not fail, and succeeds.
pub(crate) fn run() -> ExitCode {
    let _ = std::io::copy(&mut std::io::stdin().lock(), &mut std::io::sink());
    ExitCode::SUCCESS
}
