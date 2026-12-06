use std::fs::File;
use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256, Sha512};

use crate::error::{MuktiError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HashAlgorithm {
    Sha256,
    Sha512,
}

impl HashAlgorithm {
    pub fn from_name(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "sha256" | "sha-256" => Some(Self::Sha256),
            "sha512" | "sha-512" => Some(Self::Sha512),
            _ => None,
        }
    }
}

pub fn sha256_file(path: &Path) -> Result<String> {
    hash_file(path, HashAlgorithm::Sha256)
}

/// Compute lowercase hex digest of a file using buffered streaming I/O.
pub fn hash_file(path: &Path, algo: HashAlgorithm) -> Result<String> {
    let mut file = File::open(path).map_err(|e| {
        MuktiError::io(
            format!("Failed to open file '{}' for hashing", path.display()),
            e,
        )
    })?;
    let mut buf = [0u8; 64 * 1024];

    match algo {
        HashAlgorithm::Sha256 => {
            let mut hasher = Sha256::new();
            loop {
                let n = file
                    .read(&mut buf)
                    .map_err(|e| MuktiError::io("Failed reading file during hashing", e))?;
                if n == 0 {
                    break;
                }
                hasher.update(&buf[..n]);
            }
            Ok(bytes_to_hex(&hasher.finalize()))
        }
        HashAlgorithm::Sha512 => {
            let mut hasher = Sha512::new();
            loop {
                let n = file
                    .read(&mut buf)
                    .map_err(|e| MuktiError::io("Failed reading file during hashing", e))?;
                if n == 0 {
                    break;
                }
                hasher.update(&buf[..n]);
            }
            Ok(bytes_to_hex(&hasher.finalize()))
        }
    }
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut hex = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}
