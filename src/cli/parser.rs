use std::path::PathBuf;

use clap::{ArgAction, Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "mukutistsh",
    version,
    disable_version_flag = true,
    about = "MukutistSh — Multi-language scripting orchestrator & universal CLI toolkit",
    arg_required_else_help = true
)]
pub struct Cli {
    /// Print version information
    #[arg(short = 'v', short_alias = 'V', long = "version", action = ArgAction::Version)]
    pub version_flag: (),

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Initialize a new MukutistSh project (mukti.json + src/main.mkti)
    Init {
        /// Target directory (defaults to current directory)
        path: Option<PathBuf>,
        /// Project name override
        #[arg(short, long)]
        name: Option<String>,
        /// Overwrite existing mukti.json and starter script
        #[arg(short, long)]
        force: bool,
    },

    /// Execute a .mkti script (or manifest entry script if omitted)
    Run {
        /// Path to .mkti script file
        #[arg(value_name = "SCRIPT")]
        script: Option<PathBuf>,
        /// Per-block execution timeout in seconds (0 disables timeout)
        #[arg(long)]
        timeout: Option<u64>,
        /// Maximum captured output bytes per stream per block
        #[arg(long, default_value_t = 4_194_304)]
        max_output: usize,
        /// Execute blocks concurrently across a bounded worker pool
        #[arg(long)]
        parallel: bool,
        /// Maximum concurrent workers when --parallel is enabled
        #[arg(short = 'j', long)]
        jobs: Option<usize>,
        /// Disable compiled binary build cache
        #[arg(long)]
        no_cache: bool,
        /// Load environment variables from a specific .env file
        #[arg(long)]
        env_file: Option<PathBuf>,
        /// Suppress [Mukti] status headers
        #[arg(short, long)]
        quiet: bool,
        /// Emit structured JSON summary after execution
        #[arg(long)]
        json: bool,
        /// Arguments passed to script blocks via MUKTI_ARGS_JSON
        #[arg(last = true)]
        args: Vec<String>,
    },

    /// Pre-compile C, Rust, Go, and Nim blocks into the build cache
    Build {
        /// Path to .mkti script file (defaults to mukti.json entry)
        script: Option<PathBuf>,
        /// Custom build cache directory (defaults to .mukti/cache)
        #[arg(long)]
        cache_dir: Option<PathBuf>,
        /// Per-block compilation timeout in seconds
        #[arg(long)]
        timeout: Option<u64>,
    },

    /// Package a .mkti script (and its @imports) into a standalone native executable
    Bundle {
        /// Path to .mkti script file (defaults to mukti.json entry)
        script: Option<PathBuf>,
        /// Output binary path (defaults to ./<script_stem> or <stem>.exe)
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Pre-compile C/C++/Rust/Go/Nim blocks and embed native binaries (zero compilers needed on target OS)
        #[arg(short, long)]
        precompile: bool,
    },

    /// Watch workspace files and automatically re-run script on save
    Watch {
        /// Path to .mkti script file (defaults to mukti.json entry)
        script: Option<PathBuf>,
        /// Polling interval in milliseconds
        #[arg(long, default_value_t = 500)]
        interval_ms: u64,
        /// Arguments passed to script blocks
        #[arg(last = true)]
        args: Vec<String>,
    },

    /// Generate a minimal production Dockerfile tailored to the script's languages
    Dockerfile {
        /// Path to .mkti script file (defaults to mukti.json entry)
        script: Option<PathBuf>,
        /// Output Dockerfile path (defaults to ./Dockerfile)
        #[arg(short, long)]
        output: Option<PathBuf>,
    },

    /// Validate .mkti syntax and check required runtimes/compilers
    Check {
        /// Path to .mkti script file (defaults to mukti.json entry)
        script: Option<PathBuf>,
    },

    /// Run a named command from mukti.json scripts
    Script {
        /// Script key defined in mukti.json (e.g. start, build, test)
        name: String,
        /// Extra arguments appended to the script run
        #[arg(last = true)]
        extra_args: Vec<String>,
    },

    /// Clean local .mukti cache/build artifacts
    Clean,

    /// Add and install a package dependency (local path, .zip, github:owner/repo, or git URL)
    Add {
        /// Package source specifier
        source: String,
    },

    /// Remove a package dependency
    Remove {
        /// Package name
        name: String,
    },

    /// Install all dependencies declared in mukti.json
    Install,

    /// Update one or all dependencies declared in mukti.json
    Update {
        /// Optional specific package name to update
        name: Option<String>,
    },

    /// List installed packages
    List {
        /// List all global store packages even inside a project
        #[arg(short, long)]
        global: bool,
    },

    /// Search installed packages and local registry index
    Search {
        /// Search keyword
        #[arg(default_value = "")]
        query: String,
    },

    /// Show detailed metadata for an installed package
    Info {
        /// Package name
        name: String,
    },

    /// Manage and run installed MukutistSh CLI plugins
    Plugin {
        #[command(subcommand)]
        action: PluginCommand,
    },

    /// Compress a file or directory into a .zip archive
    Compress {
        /// File or directory to compress
        input: PathBuf,
        /// Destination archive path (defaults to <input>.zip)
        #[arg(short, long)]
        output: Option<PathBuf>,
    },

    /// Extract a .zip archive safely
    Extract {
        /// Archive path
        archive: PathBuf,
        /// Destination directory (defaults to current directory)
        #[arg(short, long)]
        output: Option<PathBuf>,
    },

    /// Image processing utilities (compress, resize, inspect)
    Image {
        #[command(subcommand)]
        action: ImageCommand,
    },

    /// File inspection and archive analysis utilities
    File {
        #[command(subcommand)]
        action: FileCommand,
    },

    /// Compute cryptographic checksum of a file
    Hash {
        /// File to hash
        file: PathBuf,
        /// Hash algorithm (sha256 or sha512)
        #[arg(long, default_value = "sha256")]
        algo: String,
    },

    /// Validate or format JSON files
    Json {
        #[command(subcommand)]
        action: JsonCommand,
    },

    /// Inspect host environment, memory, processes, and available runtimes
    System {
        #[command(subcommand)]
        action: SystemCommand,
    },

    /// Print version information
    Version,
}

#[derive(Debug, Subcommand)]
pub enum PluginCommand {
    /// List installed plugin packages
    List,
    /// Execute an installed plugin package by name
    Run {
        /// Installed package/plugin name
        name: String,
        /// Arguments forwarded to the plugin script
        #[arg(last = true)]
        args: Vec<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum ImageCommand {
    /// Optimize or convert image format (PNG, JPEG, WebP, BMP, GIF)
    Compress {
        /// Input image path
        input: PathBuf,
        /// Output image path (defaults to <stem>.compressed.<ext>)
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// JPEG quality (1-100)
        #[arg(short, long, default_value_t = 80)]
        quality: u8,
    },
    /// Resize an image (preserves aspect ratio if one dimension is omitted)
    Resize {
        /// Input image path
        input: PathBuf,
        /// Target width in pixels
        #[arg(long)]
        width: Option<u32>,
        /// Target height in pixels
        #[arg(long)]
        height: Option<u32>,
        /// Output image path (defaults to <stem>.resized.<ext>)
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Inspect image dimensions, format, and color model
    Info {
        /// Input image path
        input: PathBuf,
    },
}

#[derive(Debug, Subcommand)]
pub enum FileCommand {
    /// Analyze file type, checksum, line count, or archive entries
    Analyze {
        /// File or archive path
        path: PathBuf,
    },
}

#[derive(Debug, Subcommand)]
pub enum JsonCommand {
    /// Pretty-print or minify a JSON file
    Format {
        /// Path to JSON file
        file: PathBuf,
        /// Output compact single-line JSON
        #[arg(short, long)]
        compact: bool,
        /// Rewrite the input file in place
        #[arg(short = 'i', long)]
        in_place: bool,
    },
    /// Validate JSON syntax
    Validate {
        /// Path to JSON file
        file: PathBuf,
    },
}

#[derive(Debug, Subcommand)]
pub enum SystemCommand {
    /// Display OS, architecture, CPU cores, RAM, and runtime detection status
    Info,
    /// List active processes ordered by memory usage
    Process {
        /// Maximum number of processes to display
        #[arg(short, long, default_value_t = 15)]
        limit: usize,
        /// Case-insensitive process name filter
        #[arg(short, long)]
        filter: Option<String>,
    },
}
