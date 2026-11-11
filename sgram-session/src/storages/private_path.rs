use std::io;
use std::path::Path;

// Protect the directory too: SQLite sidecars and temporary files inherit its permissions.
pub(super) fn prepare(path: &Path) -> io::Result<()> {
    let absolute = std::path::absolute(path)?;
    let parent = absolute
        .parent()
        .ok_or_else(|| io::Error::other("missing session directory"))?;
    for candidate in [parent, absolute.as_path()] {
        if let Ok(metadata) = std::fs::symlink_metadata(candidate)
            && metadata.file_type().is_symlink()
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "session paths must not be symbolic links",
            ));
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
        if !parent.exists() {
            std::fs::DirBuilder::new().mode(0o700).create(parent)?;
        }
        if std::fs::metadata(parent)?.permissions().mode() & 0o077 != 0 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "session directory requires mode 0700",
            ));
        }
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&absolute)
        {
            Ok(_) => (),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => (),
            Err(error) => return Err(error),
        }
        let metadata = std::fs::metadata(&absolute)?;
        if !metadata.is_file()
            || metadata.nlink() != 1
            || metadata.uid() != std::fs::metadata(parent)?.uid()
            || metadata.permissions().mode() & 0o077 != 0
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "session requires a regular file with mode 0600",
            ));
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let shell = std::env::var_os("SystemRoot")
            .map(std::path::PathBuf::from)
            .ok_or_else(|| io::Error::other("SystemRoot is unavailable"))?
            .join("System32/WindowsPowerShell/v1.0/powershell.exe");
        let result = std::process::Command::new(shell)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                include_str!("private_path.ps1"),
            ])
            .env("SGRAM_PRIVATE_PATH", &absolute)
            .creation_flags(0x08000000)
            .output()?;
        if !result.status.success() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "session requires a private directory and file; use the default location or restrict the explicit path ACL",
            ));
        }
    }
    #[cfg(not(any(unix, windows)))]
    return Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "private sessions require Windows or Unix",
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_private_session_and_rejects_shared_parent() {
        let root = std::env::temp_dir().join(format!(
            "sgram-private-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let file = root.join("test.session");
        prepare(&file).unwrap();
        prepare(&file).unwrap();
        assert!(file.is_file());
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(root).unwrap();
        #[cfg(unix)]
        assert!(prepare(&std::env::temp_dir().join("sgram-must-not-create.session")).is_err());
    }
}
