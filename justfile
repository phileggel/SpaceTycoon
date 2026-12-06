# SpaceTycoon - Command Runner
# Install just: https://github.com/casey/just

# List all available commands
default:
    @just --list

# Start the application with hot reload
dev:
    npm run tauri dev

# Run fast quality check (lint/format only, no tests)
check:
    python3 scripts/check.py --fast

# Run full quality check (tests + build + lint)
check-full:
    python3 scripts/check.py

# Check the mechanical architecture rules (scripts/arch-check.py); pass --write-allowlist to lower arch-allowlist.json to today's state
arch-check *ARGS:
    python3 scripts/arch-check.py {{ARGS}}

# Every rule ID defined once, every script, skill, agent prompt and hook listed in docs/agentic-setup.md
rule-homes:
    python3 scripts/rule-homes.py

# Run the unit tests of the scripts in scripts/
test-scripts:
    python3 -m unittest discover -s scripts/tests -p "test_*.py"

# Inner loop: the backend tests, or only those whose name contains FILTER (the gate is check-full)
test-rust FILTER="":
    cd src-tauri && cargo test --lib --tests {{FILTER}}

# Inner loop: the frontend tests, or only the files matching PATHS (the gate is check-full)
test-fe *PATHS:
    npm test -- {{PATHS}}

# Capture the committed preview (src/__preview__/) into screenshots/, state by state; no STATES captures them all
visual-proof *STATES:
    node scripts/visual-proof-capture.mjs {{STATES}}

# Build the game and drive it through its real window (e2e/**/*.test.ts), on a virtual display.
# Needs tauri-driver (`cargo install tauri-driver --version 2.2.0 --locked`, as CI), webkit2gtk-driver, xvfb and dbus; not part of check-full: CI runs it.
e2e:
    npm run test:e2e:ci

# Auto-fix formatting and linting
format:
    cd src-tauri && cargo fmt
    cd src-tauri && cargo clippy --fix --allow-dirty --quiet
    npm run format:fix
    npm run format:docs

# The binding generator is a dedicated binary at src-tauri/dev/ (outside
# src/bin/ to dodge the Tauri Windows NSIS bundler's filesystem walk).
# Regenerate Specta bindings (src/bindings.ts)
generate-types:
    cd src-tauri && cargo run --features generate-bindings --bin generate_bindings

# Frontend coverage report (outputs coverage/frontend/lcov.info)
coverage-fe:
    npm run test:coverage

# Backend coverage report (outputs coverage/backend/lcov.info); needs `cargo install cargo-llvm-cov --version 0.9.2 --locked`, as CI
coverage-be:
    mkdir -p coverage/backend && cd src-tauri && cargo llvm-cov --locked --lib --tests --lcov --output-path ../coverage/backend/lcov.info --ignore-filename-regex '(^|/)(build\.rs|dev/)'

# Generate both coverage reports (run before /prune)
coverage: coverage-fe coverage-be

# Where the queue stands: queued, ready, blocked, debt, flow, open pull requests (/plan-queue proposes the order);
# `just queue close TODO-NNN` deletes a shipped entry's file; `just queue next-id DEBT` prints the next free id;
# `just queue remaining` the queued references not shipped yet; `just queue new debt "<title>"` files an entry
queue *ARGS:
    python3 scripts/work-queue.py {{ARGS}}

# The ci-* recipes are what the shared Quality workflow of phileggel/tauri-ci runs, one per job.

# Frontend job (Node, npm ci done): build, lint, format, types, A1, rule homes, then the tests with coverage
ci-frontend:
    python3 scripts/check.py --frontend --skip-tests
    npm run test:coverage

# Backend job (Rust of rust-toolchain.toml, the Linux packages): clippy and fmt; ci-coverage runs the tests
ci-backend:
    python3 scripts/check.py --backend --skip-tests

# Backend job, after ci-backend (cargo-llvm-cov installed): the Rust tests under coverage
ci-coverage: coverage-be

# E2E job (Rust, Node, WebKitWebDriver, Xvfb, dbus, tauri-driver): the built game through its window
ci-e2e: e2e

# Refuses unless the pull request is open and every check is green; folds fixup! commits.
# Rebase, fast-forward merge the current branch into main, push, delete the branch
merge:
    python3 scripts/merge.py

# Release new version (interactive)
release *ARGS:
    python3 scripts/release.py {{ARGS}}
