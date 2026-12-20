//! The engine runs under any interface (#195): neither Tauri nor an async runtime is in
//! what it is built or tested with, directly or not.

use std::process::Command;

#[test]
fn test_the_engine_is_built_without_tauri_or_tokio() {
    let tree = Command::new(env!("CARGO"))
        .args(["tree", "--offline", "--edges", "normal,build,dev"])
        .args(["--prefix", "none", "--format", "{p}"])
        .args(["--package", env!("CARGO_PKG_NAME")])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo runs");
    let tree = String::from_utf8(tree.stdout).expect("the tree is text");
    let names: Vec<&str> = tree.lines().filter_map(|l| l.split(' ').next()).collect();

    assert!(names.contains(&"serde"), "the tree was read: {tree}");
    for name in names {
        assert!(
            !name.starts_with("tauri") && !name.starts_with("tokio"),
            "the engine depends on {name}"
        );
    }
}
