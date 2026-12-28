# Task runner for volee. Every recipe is a plain command: `just` is optional.
# Install just: https://github.com/casey/just

# List the recipes
default:
    @just --list

# Run what CI runs, on this system: the quick checks first
check: fmt-check typos deny clippy msrv test api-docs docs

# Lint for Linux from another system (needs zig, says what is missing)
check-linux:
    scripts/check-linux.sh

# Format the code
fmt:
    cargo fmt --all

# Check formatting without changing files
fmt-check:
    cargo fmt --all --check

# Lint every crate and target, warnings are errors
clippy:
    cargo clippy --workspace --all-targets --all-features --locked -- -D warnings

# Run the test suite (unit, integration and doc tests)
test:
    cargo nextest run --workspace --all-features --locked
    cargo test --doc --workspace --locked

# Build the API documentation, warnings are errors
api-docs:
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked

# Review pending insta snapshots
snapshots:
    cargo insta review

# Check licenses, advisories and duplicate dependencies
deny:
    cargo deny check

# Spell-check the repository
typos:
    typos

# Build the site into docs/dist, without the API reference (needs Node.js)
docs:
    cd docs && npm ci && npm run build

# Serve the site with live reload
docs-serve:
    cd docs && npm ci && npm run dev -- --open

# Check the minimum supported Rust version
msrv:
    cargo +1.90 check --workspace --all-features --locked

# Regenerate CHANGELOG.md from the commit history (see RELEASING.md)
changelog:
    git cliff -o CHANGELOG.md

# Show what the release workflow would build for the current version
release-plan:
    dist plan
