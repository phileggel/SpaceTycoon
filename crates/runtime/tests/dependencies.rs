//! The running game goes under any interface (#196): Tauri is in nothing it is built or
//! tested with, directly or not.

use std::process::Command;

#[test]
fn test_the_running_game_is_built_without_tauri() {
    let tree = Command::new(env!("CARGO"))
        .args(["tree", "--offline", "--edges", "normal,build,dev"])
        .args(["--prefix", "none", "--format", "{p}"])
        .args(["--package", env!("CARGO_PKG_NAME")])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo runs");
    let tree = String::from_utf8(tree.stdout).expect("the tree is text");
    let names: Vec<&str> = tree.lines().filter_map(|l| l.split(' ').next()).collect();

    assert!(names.contains(&"tokio"), "the tree was read: {tree}");
    for name in names {
        assert!(
            !name.starts_with("tauri"),
            "the running game depends on {name}"
        );
    }
}
