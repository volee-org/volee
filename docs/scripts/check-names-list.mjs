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
    read: ["gestures.rs[enter M L space]"],
  },
  Everywhere: {
    read: ["drawer.rs:key", "drawer.rs:everywhere", "app.rs:press[esc q c]"],
  },
  "The tree and the list": {
    read: ["app.rs:press", "app.rs:key_down", "app.rs:take_key", "drawer.rs:key", "drawer.rs:everywhere",
      "act/mod.rs:other_key", "act/mod.rs:agent_key", "act/mod.rs:act_key[P z Z]", "gestures.rs", "held.rs:KEY", "settings/practice/advice.rs:KEY"],
    besides: {
      ...Object.fromEntries([..."123456789"].map((digit) => [digit, "written under The tabs of leads"])),
      0: SAYS, y: SAYS, a: SAYS, t: SAYS, "=": TWIN, _: TWIN, z: "written under Projects",
      ...Object.fromEntries("M R J W H n N u q c".split(" ").map((key) => [key, "written under Everywhere"])),
      ...Object.fromEntries("enter i p o w x L S O d r f m K e E Z".split(" ").map((key) => [key, "written under The selected agent"])),
      "]": "written under The tabs of leads", "[": "written under The tabs of leads",
    },
  },
  "The tabs of leads": { read: ["gestures.rs[] []", "app.rs:press[1 2 3 4 5 6 7 8 9]"] },
  "The selected agent": {
    read: ["act/mod.rs:agent_key", "act/mod.rs:other_key", "app.rs:press[enter i p o]", "gestures.rs[L S]"],
    besides: { a: SAYS, t: SAYS },
  },
  "An open work": {
    read: ["act/mod.rs:agent_key", "act/mod.rs:act_key[up down j k enter i esc q y 1 2 3 4 5 6 7 8 9]"],
    besides: { a: SAYS, t: SAYS, x: "written under The selected agent", O: "written under The selected agent" },
  },
  "Messages, on M": {
    read: ["messages/answer.rs:item_key", "messages/answer.rs:flown_key", "messages/answer.rs:box_key",
      "messages/mod.rs:inbox_key", "drawer.rs:everywhere"],
    besides: { E: SAYS, r: SAYS, "shift+tab": "does what tab does" },
  },
  "In your own words": { read: ["act/mod.rs:text_key[enter esc u]"] },
  "Between agents": {
    read: ["messages/story.rs:story_key", "messages/conversation.rs:conversation_key", "messages/mod.rs:inbox_key[tab]"],
    besides: { "shift+tab": "does what tab does" },
  },
  "To review, on R": {
    read: ["messages/answer.rs:finished_key", "messages/answer.rs:box_key", "messages/answer.rs:flown_key[up down j k enter o i]",
      "act/mod.rs:agent_key[d m f r]", "drawer.rs:everywhere[u]", "messages/mod.rs:inbox_key[esc q]"],
    besides: {
      ...Object.fromEntries([..."123456789"].map((digit) => [digit, SAYS])),
      c: "says that a remark is written where a change is read",
    },
  },
  "The review window, on d": {
    read: ["review/mod.rs:review_pressed", "review/mod.rs:turn_stop", "review/remarks.rs:remark_key",
      "review/remarks.rs:send_key", "review/end.rs:end_key", "review/summary.rs:request_key"],
    besides: { space: "written on its line: marks the file read" },
  },
  "The explanation, on a": {
    read: ["review/explain.rs:explain_key", "review/explain.rs:ask_key"],
    besides: { space: "does what page down does" },
  },
  "The actions of a mission": {
    read: ["missions/sheet.rs:sheet_key", "act/mod.rs:other_key[o]", "app.rs:press[+ up down enter esc]", "act/mod.rs:agent_key[w]"],
  },
  "The result of an action": {
    read: ["missions/window.rs:next_key", "missions/window.rs:ask_key", "missions/window.rs:release_key"],
    besides: { "shift+tab": "does what tab does", "?": "written under The tree and the list", backspace: TYPED },
  },
  "What an agent launched, on O": { read: ["output/mod.rs:output_key"] },
  "While selecting": { read: ["output/select.rs:output_selecting_key", "visual/moves.rs:of"] },
  "The Journal and History, on J and H": {
    read: ["act/lists.rs:list_key[d u up k down j g G / enter y c]", "act/lists.rs:find_key", "act/lists.rs:entry_key[esc q enter]"],
    besides: { backspace: TYPED },
  },
  Worktrees: {
    read: ["act/lists.rs:list_key", "act/mod.rs:is_tree_key", "act/mod.rs:BUILDS", "act/mod.rs:ALL_BUILDS",
      "act/lists.rs:entry_key[esc q]", "act/mod.rs:act_key[y]"],
  },
  "Projects, on P": { read: ["act/mod.rs:act_key[P z Z up k down j esc q y]"] },
  "The menu, on space": { read: ["app.rs:leader_key"] },
  "The settings of volee, on the comma": { read: ["settings/window.rs:settings_key"] },
  "Good practice": {
    read: ["settings/practice.rs:practice_key", "settings/practice.rs:practice_question_key", "settings/practice/advice.rs:advice_key"],
  },
  "The settings of an agent, on S": { read: ["settings/agent.rs:agent_settings_key"] },
  "The live view": {
    read: ["live/mod.rs:normal_key", "live/mod.rs:ended_key", "live/mod.rs:leave_view"],
  },
  "Write to an agent": { read: ["act/mod.rs:text_key[enter esc u]", "write.rs:write_key"] },
  "A new lead or mission": { read: ["launch/form.rs:key", "launch/subject.rs:answer_key", "app.rs:press[o n]"], besides: { backspace: TYPED } },
  Link: { read: ["link.rs:key"], besides: { backspace: TYPED } },
  Resume: { read: ["act/again.rs:again_key"] },
  Prepare: {
    read: ["prepare.rs:prepare_key", "prepare.rs:project_key", "prepare.rs:scrolled", "prepare.rs:agent_window_key",
      "prepare.rs:type_command[enter j u]"],
  },
  "Closing a mission": {
    read: ["act/mod.rs:text_key"],
    besides: { backspace: TYPED, u: "written under Write to an agent" },
  },
  "Your diff tool": { read: ["act/diff.rs:diff_key"] },
  Themes: { read: ["picker.rs:picker_key", "theme.rs:moved"] },
  Sound: { read: ["chime.rs:sound_key"] },
  Birds: {
    read: ["aviary/mod.rs:aviary_key", "aviary/mod.rs:film_key", "aviary/mod.rs:length_key", "gestures.rs[, S]"],
    besides: { "=": TWIN },
  },
  "The guided start": {
    read: ["setup/mod.rs:key", "setup/mod.rs:step_key", "setup/mod.rs:prompt_key", "setup/theme.rs:theme_key"],
  },
};

/** The parts of the page Keys that no key is read for. */
export const NO_KEYS = ["Mouse", "If you come from 0.32.0"];
