import 'common.just'

# Allow the local recipes below to override kit defaults shipped in common.just.
set allow-duplicate-recipes := true

dev:
    npm run tauri dev

# Override kit default: project uses a dedicated binary at src-tauri/dev/
# (outside src/bin/ to dodge the Tauri Windows NSIS bundler's filesystem walk).
generate-types:
    cd src-tauri && cargo run --features generate-bindings --bin generate_bindings

# Frontend coverage report (outputs coverage/frontend/lcov.info)
coverage-fe:
    npm run test:coverage

# No database here (locked decision) → no SQLX_OFFLINE wrapper needed.
# Backend coverage report (outputs coverage/backend/lcov.info)
coverage-be:
    mkdir -p coverage/backend && cd src-tauri && cargo tarpaulin --out Lcov --output-dir ../coverage/backend --lib --tests --exclude-files "build.rs" --exclude-files "dev/generate_bindings.rs"

# Generate both coverage reports (run before /prune)
coverage: coverage-fe coverage-be
