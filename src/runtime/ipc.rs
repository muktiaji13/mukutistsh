use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::error::{MuktiError, Result};

#[derive(Debug, Clone)]
pub struct BlockIpcPaths {
    pub input_file: PathBuf,
    pub output_file: PathBuf,
}

/// Run-scoped JSON IPC workspace shared sequentially across `.mkti` blocks.
pub struct IpcContext {
    dir: TempDir,
    args_json: String,
    latest_payload: serde_json::Value,
    has_emitted: bool,
}

impl IpcContext {
    pub fn new(args: Vec<String>) -> Result<Self> {
        let dir = TempDir::new().map_err(|e| MuktiError::io("Failed to create IPC temp dir", e))?;
        let args_json = serde_json::to_string(&args)?;
        Ok(Self {
            dir,
            args_json,
            latest_payload: serde_json::Value::Null,
            has_emitted: false,
        })
    }

    pub fn work_dir(&self) -> &Path {
        self.dir.path()
    }

    pub fn args_json(&self) -> &str {
        &self.args_json
    }

    pub fn prepare_block_files(&self, block_index: usize) -> Result<BlockIpcPaths> {
        let input_file = self.dir.path().join(format!("input_{block_index}.json"));
        let output_file = self.dir.path().join(format!("output_{block_index}.json"));

        let serialized = serde_json::to_string(&self.latest_payload)?;
        std::fs::write(&input_file, serialized)
            .map_err(|e| MuktiError::io("Failed to write IPC input file", e))?;

        if output_file.exists() {
            std::fs::remove_file(&output_file)
                .map_err(|e| MuktiError::io("Failed to clear IPC output file", e))?;
        }

        Ok(BlockIpcPaths {
            input_file,
            output_file,
        })
    }

    pub fn collect_block_output(
        &mut self,
        paths: &BlockIpcPaths,
    ) -> Result<Option<serde_json::Value>> {
        if !paths.output_file.exists() {
            return Ok(None);
        }

        let raw = std::fs::read_to_string(&paths.output_file)
            .map_err(|e| MuktiError::io("Failed to read IPC output file", e))?;
        if raw.trim().is_empty() {
            return Ok(None);
        }

        let val: serde_json::Value = serde_json::from_str(&raw).map_err(|e| MuktiError::Ipc {
            message: format!("Block emitted invalid JSON: {e}"),
        })?;
        self.latest_payload = val.clone();
        self.has_emitted = true;
        Ok(Some(val))
    }

    pub fn final_output(&self) -> Option<serde_json::Value> {
        if self.has_emitted {
            Some(self.latest_payload.clone())
        } else {
            None
        }
    }
}
