// What the check of the names cannot find by itself.

/** What exists and is left out of the pages on purpose, and why. */
export const UNWRITTEN = {};

/** The variables volee sets or reads for itself. */
export const INTERNAL_VARIABLES = {
  VOLEE_LONG_VERSION: "set by the build",
  VOLEE_RUNNER_TEST: "set by a test",
  VOLEE_SETUP_MODEL: "for the journeys",
};

/** The variables that are not in volee's code. */
export const OTHER_VARIABLES = {
  VOLEE_CLI_NO_MODIFY_PATH: "read by the installer, which dist writes",
  VOLEE_LOCAL_HOME: "read by the wrapper of scripts/install-local.sh",
};

/**
 * The screens of the page Keys: its title there, and the functions of
 * crates/volee-tui/src that read its keys. `besides` holds the keys these
 * functions name and that the page leaves out, with the reason.
 */
export const SCREENS = {};
