use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};

use crate::error::{MuktiError, Result};
use crate::script::block::Language;

pub const DEFAULT_MAX_OUTPUT_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone)]
pub enum StreamMode {
    Buffered,
    LivePrefixed(String),
}

#[derive(Debug, Clone)]
pub struct ProcessConfig {
    pub timeout: Option<Duration>,
    pub max_output_bytes: usize,
    pub working_dir: Option<PathBuf>,
    pub env: Vec<(String, String)>,
    pub stream: StreamMode,
}

impl Default for ProcessConfig {
    fn default() -> Self {
        Self {
            timeout: Some(Duration::from_secs(60)),
            max_output_bytes: DEFAULT_MAX_OUTPUT_BYTES,
            working_dir: None,
            env: Vec::new(),
            stream: StreamMode::Buffered,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProcessOutput {
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub truncated: bool,
}

pub fn run_subprocess(
    program: &Path,
    args: &[String],
    config: &ProcessConfig,
    block_context: Option<(Language, usize)>,
) -> Result<ProcessOutput> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    if let Some(dir) = &config.working_dir {
        cmd.current_dir(dir);
    }
    for (k, v) in &config.env {
        cmd.env(k, v);
    }

    let mut child = cmd.spawn().map_err(|e| {
        MuktiError::io(
            format!("Failed to start '{}'", program.display()),
            e,
        )
    })?;

    let stdout_pipe = child.stdout.take().expect("stdout piped");
    let stderr_pipe = child.stderr.take().expect("stderr piped");
    let truncated = Arc::new(AtomicBool::new(false));
    let cap = config.max_output_bytes;

    let out_mode = config.stream.clone();
    let out_trunc = Arc::clone(&truncated);
    let out_handle = std::thread::spawn(move || {
        read_stream_capped(stdout_pipe, cap, out_mode, false, out_trunc)
    });

    let err_mode = config.stream.clone();
    let err_trunc = Arc::clone(&truncated);
    let err_handle = std::thread::spawn(move || {
        read_stream_capped(stderr_pipe, cap, err_mode, true, err_trunc)
    });

    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) => {
                if let Some(limit) = config.timeout {
                    if started.elapsed() >= limit {
                        let _ = child.kill();
                        let _ = child.wait();
                        let _ = out_handle.join();
                        let _ = err_handle.join();
                        return match block_context {
                            Some((lang, idx)) => Err(MuktiError::Timeout {
                                language: lang.display_name().to_string(),
                                block_index: idx,
                                seconds: limit.as_secs(),
                            }),
                            None => Err(MuktiError::Utility {
                                message: format!("Subprocess timed out after {}s", limit.as_secs()),
                            }),
                        };
                    }
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = out_handle.join();
                let _ = err_handle.join();
                return Err(MuktiError::io("Failed waiting for subprocess", e));
            }
        }
    };

    let stdout = out_handle.join().unwrap_or_default();
    let stderr = err_handle.join().unwrap_or_default();

    Ok(ProcessOutput {
        exit_code: status.and_then(|s| s.code()),
        stdout,
        stderr,
        truncated: truncated.load(Ordering::Relaxed),
    })
}

fn read_stream_capped<R: Read>(
    reader: R,
    cap: usize,
    stream: StreamMode,
    is_stderr: bool,
    truncated: Arc<AtomicBool>,
) -> String {
    let mut buf_reader = BufReader::new(reader);
    let mut collected = Vec::new();
    let mut line_buf = Vec::new();

    loop {
        line_buf.clear();
        match buf_reader.read_until(b'\n', &mut line_buf) {
            Ok(0) => break,
            Ok(_) => {
                if let StreamMode::LivePrefixed(ref prefix) = stream {
                    let text = String::from_utf8_lossy(&line_buf);
                    let trimmed = text.trim_end_matches(['\r', '\n']);
                    if is_stderr {
                        eprintln!("[{prefix}] {trimmed}");
                    } else {
                        println!("[{prefix}] {trimmed}");
                    }
                }

                let remaining = cap.saturating_sub(collected.len());
                if remaining > 0 {
                    let take = remaining.min(line_buf.len());
                    collected.extend_from_slice(&line_buf[..take]);
                    if take < line_buf.len() {
                        truncated.store(true, Ordering::Relaxed);
                    }
                } else {
                    truncated.store(true, Ordering::Relaxed);
                }
            }
            Err(_) => break,
        }
    }

    String::from_utf8_lossy(&collected).into_owned()
}
