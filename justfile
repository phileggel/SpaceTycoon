import 'common.just'

# Allow the local recipes below to override kit defaults shipped in common.just.
set allow-duplicate-recipes := true

dev:
    npm run tauri dev

# Override kit default: project uses a dedicated binary at src-tauri/dev/
# (outside src/bin/ to dodge the Tauri Windows NSIS bundler's filesystem walk).
generate-types:
    cd src-tauri && cargo run --features generate-bindings --bin generate_bindings
