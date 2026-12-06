use std::fmt;

pub type Result<T> = std::result::Result<T, MuktiError>;

#[derive(Debug)]
pub enum MuktiError {
    Io {
        context: String,
        source: std::io::Error,
    },
    Parse {
        line: usize,
        message: String,
    },
    Validation {
        message: String,
    },
    Manifest {
        message: String,
    },
    RuntimeNotFound {
        language: String,
        candidates: Vec<String>,
    },
    Compilation {
        language: String,
        block_index: usize,
        start_line: usize,
        stderr: String,
    },
    Execution {
        language: String,
        block_index: usize,
        start_line: usize,
        code: Option<i32>,
        message: String,
    },
    Timeout {
        language: String,
        block_index: usize,
        seconds: u64,
    },
    Ipc {
        message: String,
    },
    Package {
        message: String,
    },
    Utility {
        message: String,
    },
    ProjectExists {
        path: String,
    },
}

impl MuktiError {
    pub fn io(context: impl Into<String>, source: std::io::Error) -> Self {
        Self::Io {
            context: context.into(),
            source,
        }
    }

    pub fn exit_code(&self) -> i32 {
        match self {
            Self::Parse { .. } | Self::Validation { .. } => 2,
            Self::RuntimeNotFound { .. } => 3,
            Self::Compilation { .. } => 4,
            Self::Timeout { .. } => 124,
            Self::Execution { code: Some(c), .. } if *c != 0 => *c,
            _ => 1,
        }
    }
}

impl fmt::Display for MuktiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { context, source } => write!(f, "{context}: {source}"),
            Self::Parse { line, message } => {
                write!(f, "Parse error at line {line}: {message}")
            }
            Self::Validation { message } => write!(f, "Validation error: {message}"),
            Self::Manifest { message } => write!(f, "Manifest error: {message}"),
            Self::RuntimeNotFound {
                language,
                candidates,
            } => write!(
                f,
                "Required runtime/compiler for {language} not found (tried: {})",
                candidates.join(", ")
            ),
            Self::Compilation {
                language,
                block_index,
                start_line,
                stderr,
            } => write!(
                f,
                "Compilation failed in {language} block #{block_index} (line {start_line}):\n{}",
                stderr.trim()
            ),
            Self::Execution {
                language,
                block_index,
                start_line,
                code,
                message,
            } => match code {
                Some(c) => write!(
                    f,
                    "{language} block #{block_index} (line {start_line}) failed with exit code {c}: {message}"
                ),
                None => write!(
                    f,
                    "{language} block #{block_index} (line {start_line}) terminated unexpectedly: {message}"
                ),
            },
            Self::Timeout {
                language,
                block_index,
                seconds,
            } => write!(
                f,
                "{language} block #{block_index} timed out after {seconds}s"
            ),
            Self::Ipc { message } => write!(f, "IPC error: {message}"),
            Self::Package { message } => write!(f, "Package error: {message}"),
            Self::Utility { message } => write!(f, "Utility error: {message}"),
            Self::ProjectExists { path } => {
                write!(f, "Project already exists at {path}")
            }
        }
    }
}

impl std::error::Error for MuktiError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl From<serde_json::Error> for MuktiError {
    fn from(err: serde_json::Error) -> Self {
        Self::Utility {
            message: format!("JSON error: {err}"),
        }
    }
}

impl From<zip::result::ZipError> for MuktiError {
    fn from(err: zip::result::ZipError) -> Self {
        Self::Utility {
            message: format!("Archive error: {err}"),
        }
    }
}

impl From<image::ImageError> for MuktiError {
    fn from(err: image::ImageError) -> Self {
        Self::Utility {
            message: format!("Image error: {err}"),
        }
    }
}
