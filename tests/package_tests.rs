use std::path::Path;
use std::process::Command;

use mukutistsh::package::installer::PackageManager;
use mukutistsh::package::manifest::PackageManifest;
use mukutistsh::project::init::init_project;
use mukutistsh::runtime::executor::{execute_script, ExecutionOptions};
use mukutistsh::script::parser::parse_script_with_imports;
use mukutistsh::utilities::compression::compress_path;
use tempfile::TempDir;

fn create_sample_package(dir: &Path, name: &str, factor: i32) {
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let pkg = PackageManifest {
        name: name.to_string(),
        version: "1.0.0".to_string(),
        description: format!("{name} utility package"),
        author: "Mukutist".to_string(),
        license: "MIT".to_string(),
        main: "src/main.mkti".to_string(),
        dependencies: Default::default(),
        runtime: [("python".to_string(), true)].into_iter().collect(),
    };
    std::fs::write(
        dir.join("package.json"),
        serde_json::to_string_pretty(&pkg).unwrap(),
    )
    .unwrap();
    std::fs::write(
        dir.join("src/main.mkti"),
        format!(
            "@python\nprev = mukti.input() or 5\nmukti.emit({{\"pkg\": \"{name}\", \"val\": prev * {factor}}})\n@end\n"
        ),
    )
    .unwrap();
}

#[test]
fn package_manager_add_list_info_search_remove_and_import_workflow() {
    let tmp = TempDir::new().unwrap();
    let store_dir = tmp.path().join("store");
    let pkg_src = tmp.path().join("math-tools");
    create_sample_package(&pkg_src, "math-tools", 3);

    let proj_dir = tmp.path().join("app");
    init_project(&proj_dir, Some("app"), false).unwrap();

    let pm = PackageManager::with_store_dir(store_dir.clone());
    let installed = pm
        .add(&proj_dir, pkg_src.to_str().unwrap())
        .expect("add local package");
    assert_eq!(installed.name, "math-tools");
    assert!(proj_dir.join("mukti.lock").is_file());

    let listed = pm.list(Some(&proj_dir)).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].name, "math-tools");

    let info = pm.info("math-tools").unwrap();
    assert_eq!(info.version, "1.0.0");

    let matches = pm.search("math").unwrap();
    assert!(matches.iter().any(|m| m.name == "math-tools"));

    // Use @import math-tools inside a script
    let app_script = "\
@python
mukti.emit(7)
@end

@import math-tools

@node
const res = mukti.input();
console.log('imported_val=' + res.val);
@end
";
    let blocks =
        parse_script_with_imports(app_script, Some(&store_dir), Some(&proj_dir)).unwrap();
    assert_eq!(blocks.len(), 3);
    let summary = execute_script(
        &proj_dir.join("src/main.mkti"),
        &blocks,
        &ExecutionOptions::default(),
    )
    .unwrap();
    assert!(summary.results[2].stdout.contains("imported_val=21"));

    pm.remove(&proj_dir, "math-tools").unwrap();
    assert!(pm.list(Some(&proj_dir)).unwrap().is_empty());
}

#[test]
fn package_manager_installs_from_zip_archive_and_git_repo() {
    let tmp = TempDir::new().unwrap();
    let store_dir = tmp.path().join("store");
    let pm = PackageManager::with_store_dir(store_dir);

    // 1. Archive package (.zip)
    let zip_pkg_src = tmp.path().join("zip-pkg-src");
    create_sample_package(&zip_pkg_src, "zip-utils", 2);
    let archive = tmp.path().join("zip-utils.zip");
    compress_path(&zip_pkg_src, &archive).unwrap();

    let proj_dir = tmp.path().join("proj");
    init_project(&proj_dir, Some("proj"), false).unwrap();
    let added_zip = pm.add(&proj_dir, archive.to_str().unwrap()).unwrap();
    assert_eq!(added_zip.name, "zip-utils");

    // 2. Local Git repository package
    let git_repo = tmp.path().join("git-pkg");
    create_sample_package(&git_repo, "git-utils", 4);
    assert!(Command::new("git")
        .args(["init", "-q"])
        .current_dir(&git_repo)
        .status()
        .unwrap()
        .success());
    assert!(Command::new("git")
        .args(["config", "user.email", "test@example.com"])
        .current_dir(&git_repo)
        .status()
        .unwrap()
        .success());
    assert!(Command::new("git")
        .args(["config", "user.name", "Test"])
        .current_dir(&git_repo)
        .status()
        .unwrap()
        .success());
    assert!(Command::new("git")
        .args(["add", "."])
        .current_dir(&git_repo)
        .status()
        .unwrap()
        .success());
    assert!(Command::new("git")
        .args(["commit", "-q", "-m", "init pkg"])
        .current_dir(&git_repo)
        .status()
        .unwrap()
        .success());

    let git_spec = format!("git+file://{}", git_repo.display());
    let added_git = pm.add(&proj_dir, &git_spec).unwrap();
    assert_eq!(added_git.name, "git-utils");

    // Fresh store install from mukti.json dependencies
    let store2 = tmp.path().join("store2");
    let pm2 = PackageManager::with_store_dir(store2);
    let count = pm2.install_project(&proj_dir).unwrap();
    assert_eq!(count, 2);
    let updated = pm2.update(&proj_dir, Some("git-utils")).unwrap();
    assert_eq!(updated, 1);
}
