//! The names of the files that change what runs. The list is never complete:
//! that is why the commands volee guesses run no script (`guess.rs`), and why
//! the person reads what is not watched before they agree to more.

/// The files of the project's own folder that change what runs, or which
/// program runs it. The names a person may have of their own, out of git, are
/// looked for one by one. Under `cd` or `--prefix`, they count in any folder.
pub const SETTINGS: [&str; 46] = [
    "bun.lock",
    "bun.lockb",
    "pnpm-lock.yaml",
    "yarn.lock",
    "package-lock.json",
    "npm-shrinkwrap.json",
    "uv.lock",
    "bunfig.toml",
    ".bunfig.toml",
    ".npmrc",
    ".yarnrc",
    ".yarnrc.yml",
    "yarn.config.cjs",
    ".pnp.cjs",
    ".pnp.js",
    ".pnp.loader.mjs",
    ".pnp.data.json",
    ".pnpmfile.cjs",
    ".pnpmfile.mjs",
    "pnpm-workspace.yaml",
    ".cargo/config.toml",
    ".cargo/config",
    "rust-toolchain",
    "rust-toolchain.toml",
    "uv.toml",
    "go.mod",
    "go.work",
    ".env",
    ".env.yarn",
    ".env.local",
    ".env.development",
    ".env.development.local",
    ".env.production",
    ".env.production.local",
    ".node-version",
    ".nvmrc",
    ".python-version",
    ".python-versions",
    ".go-version",
    ".tool-versions",
    ".prototools",
    "mise.toml",
    ".mise.toml",
    ".config/mise.toml",
    ".config/mise/config.toml",
    ".volta.json",
];

/// The files that count in any folder of the project.
const ANYWHERE: [&str; 14] = [
    "package.json",
    "package.yaml",
    "package.json5",
    "pyproject.toml",
    "setup.py",
    "setup.cfg",
    "hatch_build.py",
    "pdm_build.py",
    "binding.gyp",
    ".npmrc",
    ".yarnrc.yml",
    ".pnpmfile.cjs",
    ".python-version",
    ".python-versions",
];

/// The ends of the packages, and of what is changed in them, that a lock file
/// may point at in the project.
const PACKED: [&str; 9] = [
    ".tgz", ".tar.gz", ".tar.xz", ".tar.bz2", ".tar", ".zip", ".whl", ".patch", ".diff",
];

/// What builds a package without a script of its own.
const GYP: [&str; 2] = [".gyp", ".gypi"];

/// The folders yarn runs or applies the files of.
const YARN: [&str; 3] = [".yarn/plugins/", ".yarn/releases/", ".yarn/patches/"];

/// Where programs are found first. Git has nothing to do there.
const INSTALLED: [&str; 2] = ["node_modules", ".venv"];

/// What a tool named in a command or a script reads by itself: whole names, or
/// ends when they start with `*`.
const TOOLS: [(&[&str], &[&str]); 16] = [
    (&["make", "gmake"], &["makefile", "gnumakefile", "*.mk"]),
    (&["just"], &["justfile", ".justfile", "*.just"]),
    (
        &["task"],
        &[
            "taskfile.yml",
            "taskfile.yaml",
            "taskfile.dist.yml",
            "taskfile.dist.yaml",
        ],
    ),
    (&["rake"], &["rakefile", "*.rake"]),
    (
        &["cmake", "make", "node-gyp"],
        &["cmakelists.txt", "*.cmake", "cmakepresets.json"],
    ),
    (&["meson", "ninja"], &["meson.build", "build.ninja"]),
    (&["turbo"], &["turbo.json", "turbo.jsonc"]),
    (&["nx"], &["nx.json", "project.json"]),
    (&["lerna"], &["lerna.json"]),
    (
        &["gradle", "gradlew"],
        &[
            "*.gradle",
            "*.gradle.kts",
            "gradle.properties",
            "gradle-wrapper.properties",
            "gradle-wrapper.jar",
        ],
    ),
    (
        &["mvn", "mvnw"],
        &["pom.xml", "maven.config", "jvm.config", "extensions.xml"],
    ),
    (
        &[
            "cargo",
            "maturin",
            "wasm-pack",
            "tauri",
            "napi",
            "make",
            "just",
        ],
        &["cargo.lock", "cargo.toml", "build.rs"],
    ),
    (&["go", "make", "just"], &["go.sum"]),
    (
        &["bundle", "bundler", "gem"],
        &["gemfile", "gemfile.lock", "gems.rb", "*.gemspec"],
    ),
    (
        &["composer", "poetry", "pdm", "pip", "pip3", "uv"],
        &[
            "composer.json",
            "composer.lock",
            "poetry.lock",
            "poetry.toml",
            "pdm.lock",
            "requirements.txt",
            "constraints.txt",
        ],
    ),
    (
        &["docker", "docker-compose", "podman"],
        &[
            "dockerfile",
            "compose.yml",
            "compose.yaml",
            "docker-compose.yml",
            "docker-compose.yaml",
        ],
    ),
];

/// The words after which another folder is the one files are read from.
pub(crate) const MOVES: [&str; 10] = [
    "cd",
    "pushd",
    "-C",
    "--cwd",
    "--prefix",
    "--dir",
    "--directory",
    "--project",
    "--workspace",
    "--filter",
];

/// `name` as a disk that does not tell the cases apart knows it, as those of
/// macOS and Windows: `Kelvin` signs and long s included.
pub(crate) fn fold(name: &str) -> String {
    if name.is_ascii() {
        name.to_ascii_lowercase()
    } else {
        name.to_uppercase().to_lowercase()
    }
}

fn last(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

fn is_env(base: &str) -> bool {
    let known = [".example", ".sample", ".template", ".dist"];
    (base == ".env" || base.starts_with(".env.")) && !known.iter().any(|end| base.ends_with(end))
}

fn of_yarn(name: &str) -> bool {
    YARN.iter()
        .any(|folder| name.starts_with(folder) || name.contains(&format!("/{folder}")))
}

/// Whether the file `name`, relative to the project and folded, changes what an
/// install runs. `scripts`: some may run, from any folder.
pub(crate) fn counts(name: &str, scripts: bool) -> bool {
    let base = last(name);
    let setting = |of: &&str| {
        name == *of
            || (scripts
                && name
                    .strip_suffix(*of)
                    .is_some_and(|rest| rest.ends_with('/')))
    };
    SETTINGS.iter().any(setting)
        || ANYWHERE.contains(&base)
        || PACKED.iter().any(|end| base.ends_with(end))
        || GYP.iter().any(|end| base.ends_with(end))
        || is_env(name)
        || (scripts && is_env(base))
        || of_yarn(name)
        || name.split('/').any(|part| INSTALLED.contains(&part))
}

/// Whether the files `name` calls are looked for in it: not in a lock file or an
/// archive, which name what they hold otherwise.
pub(crate) fn names_files(name: &str) -> bool {
    let base = last(name);
    !SETTINGS[..7].contains(&base)
        && !base.starts_with(".env")
        && !base.starts_with(".pnp.")
        && !PACKED.iter().any(|end| base.ends_with(end))
        && !of_yarn(name)
        && !name.split('/').any(|part| INSTALLED.contains(&part))
}

/// Whether a tool among `words` reads the file `name`, folded, by itself.
pub(crate) fn read_by(words: &[&str], name: &str) -> bool {
    let base = last(name);
    TOOLS.iter().any(|(tools, files)| {
        files.iter().any(|file| match file.strip_prefix('*') {
            Some(end) => base.ends_with(end),
            None => base == *file,
        }) && words.iter().any(|word| tools.contains(&last(word)))
    })
}
