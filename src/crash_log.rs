//! Keeps the reason for a Rust panic on disk: release builds abort, so nothing else records it.

use objc2_foundation::NSDate;
use std::{
    backtrace::Backtrace,
    fs::{self, OpenOptions},
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

/// Past this size the log starts over, so a crash loop cannot fill the disk.
const MAX_BYTES: u64 = 256 * 1024;

pub fn install() {
    let Some(home) = std::env::var_os("HOME") else {
        return;
    };
    let path = PathBuf::from(home).join("Library/Logs/DooTube/crash.log");
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let entry = format!(
            "{} DooTube {}\n{info}\n{}\n",
            NSDate::date().description(),
            env!("CARGO_PKG_VERSION"),
            Backtrace::force_capture(),
        );
        // A failed write must not panic inside the panic hook.
        let _ = append(&path, &entry);
        previous(info);
    }));
}

fn append(path: &Path, entry: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let full = fs::metadata(path).is_ok_and(|meta| meta.len() > MAX_BYTES);
    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .append(!full)
        .truncate(full)
        .mode(0o600)
        .open(path)?;
    file.write_all(entry.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_then_starts_over_when_full() {
        let folder = std::env::temp_dir().join(format!("dootube-crash-{}", std::process::id()));
        let path = folder.join("crash.log");
        append(&path, "one\n").unwrap();
        append(&path, "two\n").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "one\ntwo\n");

        append(&path, &"x".repeat(MAX_BYTES as usize)).unwrap();
        append(&path, "new\n").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "new\n");
        fs::remove_dir_all(folder).unwrap();
    }
}
