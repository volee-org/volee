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
 * crates/volee-tui/src that read its keys, `file:function`, or some of the keys
 * of one, `file:function[a b]`. `besides` holds the keys these functions name and
 * that the page leaves out, with the reason.
 */
const TYPED = "a letter of the text";
const SAYS = "does nothing but say where to go";
const TWIN = "the same key as the one written, without shift";
export const SCREENS = {
  "First of all": {
    read: ["gestures.rs"],
    besides: { ",": "written under Settings", "?": "written just above" },
  },
  "The tree and the list": {
    read: ["app.rs:press", "app.rs:key_down", "app.rs:take_key", "drawer.rs:key", "drawer.rs:everywhere",
      "act/mod.rs:other_key", "act/mod.rs:agent_key", "act/mod.rs:act_key[P z Z]", "gestures.rs"],
    besides: {
      ...Object.fromEntries([..."123456789"].map((digit) => [digit, SAYS])),
      y: SAYS, a: SAYS, t: SAYS, "=": TWIN, _: TWIN, R: "written under Finished work",
    },
  },
  Menu: { read: ["app.rs:leader_key"], besides: { esc: "written on the menu" } },
  Conversation: {
    read: ["live/mod.rs:normal_key", "live/mod.rs:ended_key", "live/mod.rs:leave_view"],
    besides: { enter: "closes a conversation whose agent left, as esc does" },
  },
  "Messages: For you": {
    read: ["messages/answer.rs:item_key", "messages/answer.rs:flown_key", "messages/answer.rs:box_key",
      "messages/mod.rs:inbox_key", "drawer.rs:everywhere"],
    besides: { E: SAYS, r: SAYS, "shift+tab": "does what tab does" },
  },
  "Messages: Between agents": {
    read: ["messages/story.rs:story_key", "messages/conversation.rs:conversation_key", "messages/mod.rs:inbox_key[tab]"],
    besides: { "shift+tab": "does what tab does" },
  },
  "Finished work": {
    read: ["act/mod.rs:agent_key", "act/mod.rs:act_key[up down j k enter i esc q y 1 2 3 4 5 6 7 8 9]"],
    besides: { a: SAYS, t: SAYS, w: "written under The tree and the list", x: "written under The tree and the list" },
  },
  Changes: { read: ["act/diff.rs:diff_key", "popup.rs:popup_key"] },
  "Actions of a mission": {
    read: ["missions/window.rs:next_key", "missions/sheet.rs:sheet_key", "act/mod.rs:other_key[o]", "app.rs:press[+]"],
    besides: { "shift+tab": "does what tab does", N: "does what n does", "?": "written under The tree and the list" },
  },
  Worktrees: {
    read: ["act/lists.rs:list_key", "act/mod.rs:is_tree_key", "act/mod.rs:BUILDS", "act/mod.rs:ALL_BUILDS",
      "act/lists.rs:entry_key[esc q]", "act/mod.rs:act_key[y]"],
  },
  "New agent": { read: ["launch/form.rs:key", "app.rs:press[o]"], besides: { backspace: TYPED } },
  Text: {
    read: ["act/mod.rs:text_key[enter esc u]", "write.rs:write_key"],
  },
  "Closing a mission": {
    read: ["act/mod.rs:text_key"],
    besides: { backspace: TYPED, u: "written under Text" },
  },
  "Linking a session": { read: ["link.rs:key"], besides: { backspace: TYPED, ".": TYPED, _: TYPED, "-": TYPED } },
  "Resuming agents": { read: ["act/again.rs:again_key"] },
  "Preparing a project": {
    read: ["prepare.rs:prepare_key", "prepare.rs:project_key", "prepare.rs:scrolled", "prepare.rs:agent_window_key"],
  },
  Settings: { read: ["settings/window.rs:settings_key"] },
  "Settings of an agent": { read: ["settings/agent.rs:agent_settings_key"] },
  Themes: { read: ["picker.rs:picker_key", "theme.rs:moved"] },
  Sound: { read: ["chime.rs:sound_key"] },
  Birds: {
    read: ["aviary/mod.rs:aviary_key", "aviary/mod.rs:film_key", "aviary/mod.rs:length_key", "gestures.rs[,]"],
    besides: { "=": TWIN },
  },
  "First start": { read: ["setup/mod.rs:key", "setup/mod.rs:step_key", "setup/mod.rs:prompt_key", "setup/theme.rs:theme_key"], besides: { n: "does what enter does" } },
};

/** The parts of the page Keys that no key is read for. */
export const NO_KEYS = ["Mouse"];
