use mukutistsh::error::MuktiError;
use mukutistsh::project::init::{clean_project, init_project};
use mukutistsh::project::manifest::{find_manifest, MuktiManifest};
use tempfile::TempDir;

#[test]
fn manifest_round_trips_and_applies_sensible_defaults() {
    let dir = TempDir::new().unwrap();
    let manifest_path = dir.path().join("mukti.json");

    let manifest = MuktiManifest::default_for("demo-app");
    assert_eq!(manifest.name, "demo-app");
    assert_eq!(manifest.entry, "src/main.mkti");
    assert_eq!(manifest.engine, "mukutistsh");
    assert!(!manifest.settings.parallel);
    assert!(manifest.settings.stop_on_error);

    manifest.to_file(&manifest_path).expect("write manifest");
    let loaded = MuktiManifest::from_file(&manifest_path).expect("read manifest");
    assert_eq!(loaded, manifest);
}

#[test]
fn init_creates_project_files_and_refuses_overwrite_without_force() {
    let dir = TempDir::new().unwrap();
    let project_dir = dir.path().join("my-proj");

    let created = init_project(&project_dir, Some("my-proj"), false).expect("init succeeds");
    assert_eq!(created, project_dir.join("mukti.json"));
    assert!(project_dir.join("mukti.json").is_file());
    assert!(project_dir.join("src/main.mkti").is_file());

    let loaded = MuktiManifest::from_file(&created).unwrap();
    assert_eq!(loaded.name, "my-proj");

    let err = init_project(&project_dir, Some("my-proj"), false).unwrap_err();
    assert!(matches!(err, MuktiError::ProjectExists { .. }));

    init_project(&project_dir, Some("renamed"), true).expect("force overwrites");
    let reloaded = MuktiManifest::from_file(&created).unwrap();
    assert_eq!(reloaded.name, "renamed");
}

#[test]
fn find_manifest_walks_parent_directories_and_clean_removes_cache() {
    let dir = TempDir::new().unwrap();
    init_project(dir.path(), Some("root-proj"), false).unwrap();
    let nested = dir.path().join("a/b");
    std::fs::create_dir_all(&nested).unwrap();

    let found = find_manifest(&nested).expect("should find mukti.json in ancestor");
    assert_eq!(found, dir.path().join("mukti.json"));

    let cache_dir = dir.path().join(".mukti/cache");
    std::fs::create_dir_all(&cache_dir).unwrap();
    std::fs::write(cache_dir.join("artifact.bin"), b"123").unwrap();

    let removed = clean_project(dir.path()).unwrap();
    assert!(removed >= 1);
    assert!(!dir.path().join(".mukti").exists());
}
