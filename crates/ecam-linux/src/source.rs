//! Cheap repeated reads of small kernel files.

use std::fs::{self, File};
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};

/// A kernel file kept open, so each read is a single system call.
pub struct Source(File);

impl Source {
    pub fn open(path: impl AsRef<Path>) -> Option<Self> {
        File::open(path).ok().map(Self)
    }

    /// The file's text, borrowed from `buf`. Files larger than `buf` are cut.
    pub fn read<'a>(&self, buf: &'a mut [u8]) -> Option<&'a str> {
        let mut n = 0;
        // procfs may return less than asked, so read until the end.
        while n < buf.len() {
            match self.0.read_at(&mut buf[n..], n as u64) {
                Ok(0) => break,
                Ok(k) => n += k,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => return None,
            }
        }
        let valid = match std::str::from_utf8(&buf[..n]) {
            Ok(_) => n,
            Err(e) => e.valid_up_to(),
        };
        std::str::from_utf8(&buf[..valid]).ok()
    }

    /// For files in sysfs, which come whole with the first read, so that a
    /// second one to find the end can be saved.
    pub fn number(&self) -> Option<f64> {
        let mut buf = [0; 64];
        let n = self.0.read_at(&mut buf, 0).ok()?;
        std::str::from_utf8(&buf[..n]).ok()?.trim().parse().ok()
    }

    /// A temperature in °C from a file in millidegrees.
    pub fn celsius(&self) -> Option<f32> {
        self.number().map(|v| (v / 1000.0) as f32)
    }
}

pub fn text(path: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_owned())
}

pub fn number(path: impl AsRef<Path>) -> Option<f64> {
    text(path)?.parse().ok()
}

/// Sorted entries of a directory; empty if it does not exist.
pub fn entries(dir: &str) -> Vec<PathBuf> {
    let mut v: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    v.sort();
    v
}

pub fn file_name(p: &Path) -> &str {
    p.file_name().and_then(|n| n.to_str()).unwrap_or_default()
}
