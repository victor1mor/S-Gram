use std::io;
use std::path::Path;

#[cfg(windows)]
#[allow(unsafe_code)] // Win32 calls are confined to the ACL adapter.
mod windows;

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
    windows::prepare(&absolute, parent)?;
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
        #[cfg(windows)]
        {
            let acl = |path: &Path, args: &[&str]| {
                let status = std::process::Command::new("icacls.exe")
                    .arg(path)
                    .args(args)
                    .output()
                    .unwrap();
                assert!(status.status.success(), "{:?}", status);
            };
            acl(&file, &["/grant", "*S-1-1-0:(R)"]);
            assert_eq!(
                prepare(&file).unwrap_err().kind(),
                io::ErrorKind::PermissionDenied
            );
            acl(&file, &["/remove:g", "*S-1-1-0"]);
            prepare(&file).unwrap();
            acl(&root, &["/grant", "*S-1-1-0:(RX)"]);
            assert_eq!(
                prepare(&file).unwrap_err().kind(),
                io::ErrorKind::PermissionDenied
            );
        }
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(root).unwrap();
        #[cfg(unix)]
        assert!(prepare(&std::env::temp_dir().join("sgram-must-not-create.session")).is_err());
    }
}
