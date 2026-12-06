use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::Duration;

use tempfile::TempDir;

use crate::cli::parser::{
    Cli, Command, FileCommand, ImageCommand, JsonCommand, PluginCommand, SystemCommand,
};
use crate::error::{MuktiError, Result};
use crate::languages::exe_filename;
use crate::package::installer::PackageManager;
use crate::project::init::{clean_project, init_project};
use crate::project::manifest::{find_manifest, MuktiManifest};
use crate::runtime::cache::build_script;
use crate::runtime::executor::{execute_script, ExecutionOptions};
use crate::runtime::resolver::{find_executable, resolve_runtime};
use crate::script::parser::{parse_script, parse_script_with_imports};
use crate::script::validator::validate_script;
use crate::utilities::bundler::{
    blocks_to_canonical_source, create_bundle_with_bins, EmbeddedBundle,
};
use crate::utilities::compression::{compress_path, extract_archive};
use crate::utilities::deploy::generate_dockerfile;
use crate::utilities::dotenv::load_dotenv_file;
use crate::utilities::file_analyze::analyze_path;
use crate::utilities::hashing::{hash_file, HashAlgorithm};
use crate::utilities::image::{compress_image, inspect_image, resize_image};
use crate::utilities::json::{format_json_file, validate_json_file};
use crate::utilities::system::{collect_processes, collect_system_info};
use crate::utilities::watcher::snapshot_workspace_mtime;

pub fn dispatch(cli: Cli) -> Result<()> {
    match cli.command {
        Command::Init { path, name, force } => cmd_init(path, name, force),
        Command::Run {
            script,
            timeout,
            max_output,
            parallel,
            jobs,
            no_cache,
            env_file,
            quiet,
            json,
            args,
        } => cmd_run(
            script, timeout, max_output, parallel, jobs, no_cache, env_file, quiet, json, args,
        ),
        Command::Build {
            script,
            cache_dir,
            timeout,
        } => cmd_build(script, cache_dir, timeout),
        Command::Bundle {
            script,
            output,
            precompile,
        } => cmd_bundle(script, output, precompile),
        Command::Watch {
            script,
            interval_ms,
            args,
        } => cmd_watch(script, interval_ms, args),
        Command::Dockerfile { script, output } => cmd_dockerfile(script, output),
        Command::Check { script } => cmd_check(script),
        Command::Script { name, extra_args } => cmd_script(&name, extra_args),
        Command::Clean => cmd_clean(),
        Command::Add { source } => cmd_add(&source),
        Command::Remove { name } => cmd_remove(&name),
        Command::Install => cmd_install(),
        Command::Update { name } => cmd_update(name.as_deref()),
        Command::List { global } => cmd_list(global),
        Command::Search { query } => cmd_search(&query),
        Command::Info { name } => cmd_info(&name),
        Command::Plugin { action } => cmd_plugin(action),
        Command::Compress { input, output } => cmd_compress(&input, output.as_deref()),
        Command::Extract { archive, output } => cmd_extract(&archive, output.as_deref()),
        Command::Image { action } => cmd_image(action),
        Command::File { action } => cmd_file(action),
        Command::Hash { file, algo } => cmd_hash(&file, &algo),
        Command::Json { action } => cmd_json(action),
        Command::System { action } => cmd_system(action),
        Command::Version => {
            println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
            Ok(())
        }
    }
}

fn current_project_root() -> Result<PathBuf> {
    let cwd = std::env::current_dir()
        .map_err(|e| MuktiError::io("Failed to read current directory", e))?;
    Ok(find_manifest(&cwd)
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or(cwd))
}

fn cmd_init(path: Option<PathBuf>, name: Option<String>, force: bool) -> Result<()> {
    let target = match path {
        Some(p) => p,
        None => std::env::current_dir()
            .map_err(|e| MuktiError::io("Failed to read current directory", e))?,
    };
    let manifest_path = init_project(&target, name.as_deref(), force)?;
    println!(
        "[Mukti] Initialized project at {}",
        manifest_path.parent().unwrap_or(&target).display()
    );
    Ok(())
}

fn resolve_script_target(
    explicit: Option<PathBuf>,
) -> Result<(PathBuf, Option<(PathBuf, MuktiManifest)>)> {
    let cwd = std::env::current_dir()
        .map_err(|e| MuktiError::io("Failed to read current directory", e))?;
    let manifest_info = if let Some(mpath) = find_manifest(&cwd) {
        let mdir = mpath.parent().unwrap_or(&cwd).to_path_buf();
        let manifest = MuktiManifest::from_file(&mpath)?;
        Some((mdir, manifest))
    } else {
        None
    };

    if let Some(path) = explicit {
        return Ok((path, manifest_info));
    }

    if let Some((ref mdir, ref manifest)) = manifest_info {
        return Ok((mdir.join(&manifest.entry), manifest_info));
    }

    Err(MuktiError::Manifest {
        message: "No script path provided and no mukti.json found in current or parent directories"
            .into(),
    })
}

#[allow(clippy::too_many_arguments)]
fn cmd_run(
    script: Option<PathBuf>,
    timeout: Option<u64>,
    max_output: usize,
    parallel: bool,
    jobs: Option<usize>,
    no_cache: bool,
    env_file: Option<PathBuf>,
    quiet: bool,
    json: bool,
    args: Vec<String>,
) -> Result<()> {
    let extra_env = match env_file {
        Some(ref p) => load_dotenv_file(p)?,
        None => Vec::new(),
    };
    let (script_path, manifest_info) = resolve_script_target(script)?;
    let source = std::fs::read_to_string(&script_path).map_err(|e| {
        MuktiError::io(
            format!("Failed to read script '{}'", script_path.display()),
            e,
        )
    })?;

    let project_dir = manifest_info.as_ref().map(|(d, _)| d.as_path());
    let blocks = parse_script_with_imports(&source, None, project_dir)?;

    let resolved_timeout = timeout
        .or_else(|| {
            manifest_info
                .as_ref()
                .and_then(|(_, m)| m.settings.timeout_secs)
        })
        .unwrap_or(60);
    let effective_timeout = if resolved_timeout == 0 {
        None
    } else {
        Some(resolved_timeout)
    };

    let stop_on_error = manifest_info
        .as_ref()
        .map(|(_, m)| m.settings.stop_on_error)
        .unwrap_or(true);
    let use_parallel = parallel
        || manifest_info
            .as_ref()
            .map(|(_, m)| m.settings.parallel)
            .unwrap_or(false);
    let use_cache = !no_cache
        && manifest_info
            .as_ref()
            .map(|(_, m)| m.settings.cache)
            .unwrap_or(true);

    let working_dir = script_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(|p| project_dir.unwrap_or(p).to_path_buf());

    let cache_dir = if use_cache {
        project_dir.map(|d| d.join(".mukti").join("cache"))
    } else {
        None
    };

    if !quiet && !json {
        println!("[Mukti] Starting script: {}", script_path.display());
    }

    let opts = ExecutionOptions {
        timeout_secs: effective_timeout,
        max_output_bytes: max_output,
        args,
        stop_on_error,
        quiet,
        working_dir,
        cache_dir,
        parallel: use_parallel,
        max_jobs: jobs,
        extra_env,
        precompiled_binaries: HashMap::new(),
        stream_live: !json,
    };

    let summary = execute_script(&script_path, &blocks, &opts)?;

    if json {
        let out = serde_json::json!({
            "script": script_path.display().to_string(),
            "blocks_executed": summary.blocks_executed,
            "had_failures": summary.had_failures,
            "final_output": summary.final_output,
        });
        println!("{}", serde_json::to_string_pretty(&out)?);
    } else if !quiet {
        if summary.had_failures {
            println!("[Mukti] Script completed with errors");
        } else {
            println!("[Mukti] Script completed");
        }
    }

    if summary.had_failures {
        let first_err = summary
            .results
            .iter()
            .find(|r| r.error.is_some())
            .expect("had_failures guarantees at least one failed block");
        return Err(MuktiError::Execution {
            language: first_err.language.display_name().to_string(),
            block_index: first_err.block_index,
            start_line: blocks[first_err.block_index].start_line,
            code: Some(first_err.exit_code),
            message: first_err
                .error
                .clone()
                .unwrap_or_else(|| "block execution failed".into()),
        });
    }

    Ok(())
}

fn cmd_build(
    script: Option<PathBuf>,
    custom_cache: Option<PathBuf>,
    timeout: Option<u64>,
) -> Result<()> {
    let (script_path, manifest_info) = resolve_script_target(script)?;
    let source = std::fs::read_to_string(&script_path).map_err(|e| {
        MuktiError::io(
            format!("Failed to read script '{}'", script_path.display()),
            e,
        )
    })?;

    let project_dir = manifest_info.as_ref().map(|(d, _)| d.as_path());
    let blocks = parse_script_with_imports(&source, None, project_dir)?;

    let cache_dir = match custom_cache {
        Some(dir) => dir,
        None => {
            let base = project_dir
                .map(Path::to_path_buf)
                .or_else(|| script_path.parent().map(Path::to_path_buf))
                .unwrap_or_else(|| PathBuf::from("."));
            base.join(".mukti").join("cache")
        }
    };

    let resolved_timeout = timeout
        .or_else(|| {
            manifest_info
                .as_ref()
                .and_then(|(_, m)| m.settings.timeout_secs)
        })
        .unwrap_or(60);
    let effective_timeout = if resolved_timeout == 0 {
        None
    } else {
        Some(resolved_timeout)
    };

    let summary = build_script(&script_path, &blocks, &cache_dir, effective_timeout)?;
    println!(
        "[Mukti] Build OK: {} block(s) total, {} compiled, {} cached -> {}",
        summary.total_blocks,
        summary.compiled_blocks,
        summary.cache_hits,
        cache_dir.display()
    );
    Ok(())
}

pub fn run_embedded_bundle(bundle: EmbeddedBundle) -> Result<()> {
    let blocks = parse_script(&bundle.script_source)?;
    let cwd = std::env::current_dir()
        .map_err(|e| MuktiError::io("Failed reading current directory", e))?;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cache_dir = cwd.join(".mukti").join("cache");

    let mut precompiled_binaries = HashMap::new();
    let _bin_guard = if !bundle.precompiled_bins.is_empty() {
        let dir = TempDir::new()
            .map_err(|e| MuktiError::io("Failed creating precompiled bin temp dir", e))?;
        for (&idx, bytes) in &bundle.precompiled_bins {
            let p = dir.path().join(exe_filename(&format!("precompiled_{idx}")));
            std::fs::write(&p, bytes)
                .map_err(|e| MuktiError::io("Failed extracting precompiled binary", e))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755))
                    .map_err(|e| MuktiError::io("Failed chmod on precompiled binary", e))?;
            }
            precompiled_binaries.insert(idx, p);
        }
        Some(dir)
    } else {
        None
    };

    let opts = ExecutionOptions {
        timeout_secs: None,
        args,
        working_dir: Some(cwd),
        cache_dir: Some(cache_dir),
        precompiled_binaries,
        stream_live: true,
        ..ExecutionOptions::default()
    };

    let _ = execute_script(Path::new(&bundle.app_name), &blocks, &opts)?;
    Ok(())
}

fn cmd_bundle(script: Option<PathBuf>, output: Option<PathBuf>, precompile: bool) -> Result<()> {
    let (script_path, manifest_info) = resolve_script_target(script)?;
    let source = std::fs::read_to_string(&script_path).map_err(|e| {
        MuktiError::io(
            format!("Failed to read script '{}'", script_path.display()),
            e,
        )
    })?;

    let project_dir = manifest_info.as_ref().map(|(d, _)| d.as_path());
    let blocks = parse_script_with_imports(&source, None, project_dir)?;
    let _ = validate_script(&blocks)?;

    let mut precompiled_bins = BTreeMap::new();
    if precompile {
        let tmp_build = TempDir::new()
            .map_err(|e| MuktiError::io("Failed creating precompile cache dir", e))?;
        let summary = build_script(&script_path, &blocks, tmp_build.path(), None)?;
        let strip_bin = find_executable(&["strip"]);

        for (block, artifact) in blocks
            .iter()
            .filter(|b| b.language.is_compiled())
            .zip(summary.artifacts.iter())
        {
            if let Some(ref sbin) = strip_bin {
                let _ = std::process::Command::new(sbin).arg(artifact).status();
            }
            let bytes = std::fs::read(artifact)
                .map_err(|e| MuktiError::io("Failed reading compiled block binary", e))?;
            precompiled_bins.insert(block.index, bytes);
        }
    }

    let app_name = output
        .as_ref()
        .and_then(|p| p.file_stem())
        .and_then(|s| s.to_str())
        .or_else(|| {
            manifest_info
                .as_ref()
                .map(|(_, m)| m.name.as_str())
                .filter(|s| !s.is_empty())
        })
        .or_else(|| script_path.file_stem().and_then(|s| s.to_str()))
        .unwrap_or("mukti-app")
        .to_string();

    let out_bin = output.unwrap_or_else(|| PathBuf::from(exe_filename(&app_name)));
    let current_exe = std::env::current_exe()
        .map_err(|e| MuktiError::io("Failed locating running mksh binary", e))?;
    let flattened = blocks_to_canonical_source(&blocks);

    let size =
        create_bundle_with_bins(&current_exe, &app_name, &flattened, &precompiled_bins, &out_bin)?;
    println!(
        "[Mukti] Bundled standalone executable '{}' ({} bytes, {} block(s), {} precompiled)",
        out_bin.display(),
        size,
        blocks.len(),
        precompiled_bins.len()
    );
    Ok(())
}

fn cmd_dockerfile(script: Option<PathBuf>, output: Option<PathBuf>) -> Result<()> {
    let (script_path, manifest_info) = resolve_script_target(script)?;
    let source = std::fs::read_to_string(&script_path).map_err(|e| {
        MuktiError::io(
            format!("Failed to read script '{}'", script_path.display()),
            e,
        )
    })?;
    let project_dir = manifest_info.as_ref().map(|(d, _)| d.as_path());
    let blocks = parse_script_with_imports(&source, None, project_dir)?;
    let report = validate_script(&blocks)?;

    let app_name = manifest_info
        .as_ref()
        .map(|(_, m)| m.name.as_str())
        .or_else(|| script_path.file_stem().and_then(|s| s.to_str()))
        .unwrap_or("mukti-app");
    let entry_rel = manifest_info
        .as_ref()
        .map(|(_, m)| m.entry.clone())
        .unwrap_or_else(|| script_path.display().to_string());

    let content = generate_dockerfile(app_name, &entry_rel, &report.languages);
    let dest = output.unwrap_or_else(|| PathBuf::from("Dockerfile"));
    std::fs::write(&dest, content).map_err(|e| {
        MuktiError::io(
            format!("Failed writing Dockerfile '{}'", dest.display()),
            e,
        )
    })?;
    println!(
        "[Mukti] Generated {} for languages: {}",
        dest.display(),
        report
            .languages
            .iter()
            .map(|l| l.display_name())
            .collect::<Vec<_>>()
            .join(", ")
    );
    Ok(())
}

fn cmd_watch(script: Option<PathBuf>, interval_ms: u64, args: Vec<String>) -> Result<()> {
    let (script_path, manifest_info) = resolve_script_target(script)?;
    let watch_root = manifest_info
        .as_ref()
        .map(|(d, _)| d.clone())
        .or_else(|| script_path.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));

    println!(
        "[Mukti] Watching '{}' (press Ctrl+C to stop)...",
        watch_root.display()
    );
    let _ = cmd_run(
        Some(script_path.clone()),
        None,
        4_194_304,
        false,
        None,
        false,
        None,
        false,
        false,
        args.clone(),
    );

    let mut prev = snapshot_workspace_mtime(&watch_root)?;
    let poll = Duration::from_millis(interval_ms.max(100));

    loop {
        std::thread::sleep(poll);
        let next = snapshot_workspace_mtime(&watch_root)?;
        if next != prev {
            prev = next;
            println!("\n[Mukti] Change detected — re-running {}...", script_path.display());
            if let Err(err) = cmd_run(
                Some(script_path.clone()),
                None,
                4_194_304,
                false,
                None,
                false,
                None,
                false,
                false,
                args.clone(),
            ) {
                eprintln!("[Mukti Watch Error] {err}");
            }
        }
    }
}

fn cmd_check(script: Option<PathBuf>) -> Result<()> {
    let (script_path, manifest_info) = resolve_script_target(script)?;
    let source = std::fs::read_to_string(&script_path).map_err(|e| {
        MuktiError::io(
            format!("Failed to read script '{}'", script_path.display()),
            e,
        )
    })?;

    let project_dir = manifest_info.as_ref().map(|(d, _)| d.as_path());
    let blocks = parse_script_with_imports(&source, None, project_dir)?;
    let report = validate_script(&blocks)?;

    println!(
        "[Mukti] Syntax OK: {} ({} blocks)",
        script_path.display(),
        report.block_count
    );
    for lang in &report.languages {
        let spec = resolve_runtime(*lang)?;
        println!(
            "  - {} -> {}",
            lang.display_name(),
            spec.executable.display()
        );
    }
    for warning in &report.warnings {
        eprintln!("[Mukti] Warning: {warning}");
    }
    Ok(())
}

fn cmd_script(name: &str, extra_args: Vec<String>) -> Result<()> {
    let cwd = std::env::current_dir()
        .map_err(|e| MuktiError::io("Failed to read current directory", e))?;
    let mpath = find_manifest(&cwd).ok_or_else(|| MuktiError::Manifest {
        message: "No mukti.json found in current or parent directories".into(),
    })?;
    let mdir = mpath.parent().unwrap_or(&cwd);
    let manifest = MuktiManifest::from_file(&mpath)?;

    let cmd_str = manifest
        .scripts
        .get(name)
        .ok_or_else(|| MuktiError::Manifest {
            message: format!("Script '{name}' is not defined in mukti.json"),
        })?;

    let parts: Vec<&str> = cmd_str.split_whitespace().collect();
    if parts.is_empty() {
        return Err(MuktiError::Manifest {
            message: format!("Script '{name}' in mukti.json is empty"),
        });
    }

    match parts[0] {
        "run" => {
            let target = parts
                .get(1)
                .map(|p| mdir.join(p))
                .unwrap_or_else(|| mdir.join(&manifest.entry));
            let mut args: Vec<String> = parts.iter().skip(2).map(|s| (*s).to_string()).collect();
            args.extend(extra_args);
            cmd_run(
                Some(target),
                manifest.settings.timeout_secs,
                4_194_304,
                manifest.settings.parallel,
                None,
                !manifest.settings.cache,
                None,
                false,
                false,
                args,
            )
        }
        "build" => {
            let target = parts
                .get(1)
                .map(|p| mdir.join(p))
                .unwrap_or_else(|| mdir.join(&manifest.entry));
            cmd_build(Some(target), None, manifest.settings.timeout_secs)
        }
        "check" => {
            let target = parts
                .get(1)
                .map(|p| mdir.join(p))
                .unwrap_or_else(|| mdir.join(&manifest.entry));
            cmd_check(Some(target))
        }
        "clean" => cmd_clean(),
        other => Err(MuktiError::Manifest {
            message: format!(
                "Unsupported script action '{other}' in '{name}' (expected 'run', 'build', 'check', or 'clean')"
            ),
        }),
    }
}

fn cmd_clean() -> Result<()> {
    let root = current_project_root()?;
    let removed = clean_project(&root)?;
    println!("[Mukti] Cleaned {removed} cached item(s)");
    Ok(())
}

fn cmd_add(source: &str) -> Result<()> {
    let root = current_project_root()?;
    let pm = PackageManager::new();
    let pkg = pm.add(&root, source)?;
    println!(
        "[Mukti] Added package {}@{} -> {}",
        pkg.name,
        pkg.version,
        pm.store_dir().join(&pkg.name).display()
    );
    Ok(())
}

fn cmd_remove(name: &str) -> Result<()> {
    let root = current_project_root()?;
    let pm = PackageManager::new();
    pm.remove(&root, name)?;
    println!("[Mukti] Removed package '{name}'");
    Ok(())
}

fn cmd_install() -> Result<()> {
    let root = current_project_root()?;
    let pm = PackageManager::new();
    let count = pm.install_project(&root)?;
    println!("[Mukti] Installed {count} package(s)");
    Ok(())
}

fn cmd_update(name: Option<&str>) -> Result<()> {
    let root = current_project_root()?;
    let pm = PackageManager::new();
    let count = pm.update(&root, name)?;
    println!("[Mukti] Updated {count} package(s)");
    Ok(())
}

fn cmd_list(global: bool) -> Result<()> {
    let root = if global {
        None
    } else {
        Some(current_project_root()?)
    };
    let pm = PackageManager::new();
    let pkgs = pm.list(root.as_deref())?;
    if pkgs.is_empty() {
        println!("[Mukti] No packages installed");
    } else {
        for pkg in pkgs {
            println!("{}@{} - {}", pkg.name, pkg.version, pkg.description);
        }
    }
    Ok(())
}

fn cmd_search(query: &str) -> Result<()> {
    let pm = PackageManager::new();
    let results = pm.search(query)?;
    if results.is_empty() {
        println!("[Mukti] No matching packages found");
    } else {
        for r in results {
            let status = if r.installed { "[installed]" } else { "" };
            println!("{}@{} {} - {}", r.name, r.version, status, r.description);
        }
    }
    Ok(())
}

fn cmd_info(name: &str) -> Result<()> {
    let pm = PackageManager::new();
    let pkg = pm.info(name)?;
    println!("Name: {}", pkg.name);
    println!("Version: {}", pkg.version);
    println!("Description: {}", pkg.description);
    println!("Author: {}", pkg.author);
    println!("License: {}", pkg.license);
    println!("Main: {}", pkg.main);
    if !pkg.runtime.is_empty() {
        let reqs: Vec<String> = pkg
            .runtime
            .iter()
            .filter(|(_, &req)| req)
            .map(|(k, _)| k.clone())
            .collect();
        println!("Required runtimes: {}", reqs.join(", "));
    }
    Ok(())
}

fn cmd_plugin(action: PluginCommand) -> Result<()> {
    let pm = PackageManager::new();
    match action {
        PluginCommand::List => cmd_list(true),
        PluginCommand::Run { name, args } => {
            let root = current_project_root().ok();
            let main_script = pm.resolve_plugin_script(&name, root.as_deref())?;
            cmd_run(
                Some(main_script),
                None,
                4_194_304,
                false,
                None,
                false,
                None,
                false,
                false,
                args,
            )
        }
    }
}

fn cmd_compress(input: &Path, output: Option<&Path>) -> Result<()> {
    let default_out = PathBuf::from(format!("{}.zip", input.display()));
    let dest = output.unwrap_or(&default_out);
    let stats = compress_path(input, dest)?;
    println!(
        "[Mukti] Compressed {} file(s) -> {} ({} bytes)",
        stats.files_added,
        dest.display(),
        stats.output_bytes
    );
    Ok(())
}

fn cmd_extract(archive: &Path, output: Option<&Path>) -> Result<()> {
    let dest = output.unwrap_or_else(|| Path::new("."));
    let stats = extract_archive(archive, dest)?;
    println!(
        "[Mukti] Extracted {} file(s) -> {}",
        stats.files_extracted,
        dest.display()
    );
    Ok(())
}

fn default_derived_image_path(input: &Path, suffix: &str) -> PathBuf {
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("image");
    let ext = input.extension().and_then(|e| e.to_str()).unwrap_or("png");
    let parent = input.parent().unwrap_or_else(|| Path::new("."));
    parent.join(format!("{stem}.{suffix}.{ext}"))
}

fn cmd_image(action: ImageCommand) -> Result<()> {
    match action {
        ImageCommand::Compress {
            input,
            output,
            quality,
        } => {
            let derived = default_derived_image_path(&input, "compressed");
            let dest = output.as_deref().unwrap_or(&derived);
            let stats = compress_image(&input, dest, quality)?;
            println!(
                "[Mukti] Image compressed ({}x{}): {} bytes -> {} bytes ({})",
                stats.width,
                stats.height,
                stats.input_bytes,
                stats.output_bytes,
                dest.display()
            );
            Ok(())
        }
        ImageCommand::Resize {
            input,
            width,
            height,
            output,
        } => {
            let derived = default_derived_image_path(&input, "resized");
            let dest = output.as_deref().unwrap_or(&derived);
            let meta = resize_image(&input, dest, width, height)?;
            println!(
                "[Mukti] Image resized -> {} ({}x{}, {} bytes)",
                dest.display(),
                meta.width,
                meta.height,
                meta.file_bytes
            );
            Ok(())
        }
        ImageCommand::Info { input } => {
            let meta = inspect_image(&input)?;
            println!("Path: {}", input.display());
            println!("Format: {}", meta.format);
            println!("Dimensions: {}x{}", meta.width, meta.height);
            println!("Color: {}", meta.color_type);
            println!("Size: {} bytes", meta.file_bytes);
            Ok(())
        }
    }
}

fn cmd_file(action: FileCommand) -> Result<()> {
    match action {
        FileCommand::Analyze { path } => {
            let rep = analyze_path(&path)?;
            println!("Path: {}", rep.path);
            println!("Type: {}", rep.detected_kind);
            println!("Size: {} bytes", rep.size_bytes);
            println!("SHA-256: {}", rep.sha256);
            println!("Binary: {}", if rep.is_binary { "yes" } else { "no" });
            if let Some(lines) = rep.line_count {
                println!("Lines: {lines}");
            }
            if let Some(entries) = rep.archive_entries {
                println!("Entries: {entries}");
            }
            if let Some(uncomp) = rep.archive_uncompressed_bytes {
                println!("Uncompressed Size: {uncomp} bytes");
            }
            Ok(())
        }
    }
}

fn cmd_hash(file: &Path, algo: &str) -> Result<()> {
    let parsed = HashAlgorithm::from_name(algo).ok_or_else(|| MuktiError::Utility {
        message: format!("Unsupported hash algorithm '{algo}' (supported: sha256, sha512)"),
    })?;
    let digest = hash_file(file, parsed)?;
    println!("{digest}  {}", file.display());
    Ok(())
}

fn cmd_json(action: JsonCommand) -> Result<()> {
    match action {
        JsonCommand::Format {
            file,
            compact,
            in_place,
        } => {
            let formatted = format_json_file(&file, in_place, compact)?;
            if in_place {
                println!("[Mukti] Formatted {}", file.display());
            } else {
                println!("{formatted}");
            }
            Ok(())
        }
        JsonCommand::Validate { file } => {
            validate_json_file(&file)?;
            println!("[Mukti] Valid JSON: {}", file.display());
            Ok(())
        }
    }
}

fn cmd_system(action: SystemCommand) -> Result<()> {
    match action {
        SystemCommand::Info => {
            let info = collect_system_info();
            let total_mib = info.total_memory_bytes / (1024 * 1024);
            let used_mib = info.used_memory_bytes / (1024 * 1024);
            println!("OS: {} ({})", info.os, info.family);
            println!("Arch: {}", info.arch);
            println!("CPU Cores: {}", info.cpu_cores);
            println!("Memory: {used_mib} MiB / {total_mib} MiB");
            println!("Termux: {}", if info.is_termux { "yes" } else { "no" });
            println!("Runtimes:");
            for rt in info.runtimes {
                match rt.path {
                    Some(p) => println!("  - {}: {p}", rt.language.display_name()),
                    None => println!("  - {}: not found", rt.language.display_name()),
                }
            }
            Ok(())
        }
        SystemCommand::Process { limit, filter } => {
            let procs = collect_processes(limit, filter.as_deref());
            println!("{:<8} {:>10} {:>7}  NAME", "PID", "MEM(MiB)", "CPU%");
            for p in procs {
                let mem_mib = p.memory_bytes as f64 / (1024.0 * 1024.0);
                println!(
                    "{:<8} {:>10.1} {:>6.1}%  {}",
                    p.pid, mem_mib, p.cpu_usage, p.name
                );
            }
            Ok(())
        }
    }
}
