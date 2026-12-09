//! Optimistic own-file save protection; verification happens after staging.
//! This does not lock out another process racing the final verification/rename.
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Version {
    path: PathBuf,
    hash: [u8; 32],
}

/// Sharing the own-file baseline with guard snapshots records a successful write
/// even if a later panic rolls back the document. Save As gets a separate baseline.
#[derive(Clone, Debug, Default)]
pub(crate) struct DiskVersion(Arc<Mutex<Option<Version>>>);

impl DiskVersion {
    pub(crate) fn new(version: Option<Version>) -> Self {
        Self(Arc::new(Mutex::new(version)))
    }
    pub(crate) fn get(&self) -> Option<Version> {
        self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn read(path: &str, bytes: &[u8]) -> crate::Result<Self> {
        Ok(Self::new(Some(Version { path: target(Path::new(path)).map_err(|e| crate::EngineError::Other(e.to_string()))?, hash: digest(bytes) })))
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn digest(bytes: &[u8]) -> [u8; 32] {
    use sha2::Digest;
    sha2::Sha256::digest(bytes).into()
}

/// Resolve existing aliases as the atomic writer does. For a deleted own file,
/// resolve its parent so deletion cannot turn Save into an unchecked recreation.
#[cfg(not(target_arch = "wasm32"))]
fn target(path: &Path) -> std::io::Result<PathBuf> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => std::fs::canonicalize(path),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let name = path.file_name().ok_or_else(|| std::io::Error::other("document path has no filename"))?;
            let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
            Ok(std::fs::canonicalize(parent)?.join(name))
        }
        Err(e) => Err(e),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn same(a: &Path, b: &Path) -> bool {
    if a == b || same_file::is_same_file(a, b).unwrap_or(false) {
        return true;
    }
    #[cfg(any(windows, target_os = "macos"))]
    if !a.exists()
        && !b.exists()
        && a.parent() == b.parent()
        && let (Some(a), Some(b)) = (a.file_name(), b.file_name())
    {
        return caseless::canonical_caseless_match_str(&a.to_string_lossy(), &b.to_string_lossy());
    }
    false
}

#[cfg(not(target_arch = "wasm32"))]
fn verify(version: &Version, path: &Path, resolved: &Path) -> std::io::Result<()> {
    use sha2::Digest;
    use std::io::Read;
    let check = || -> std::io::Result<bool> {
        if target(path)? != resolved || !same(&version.path, resolved) {
            return Ok(false);
        }
        let mut file = std::fs::File::open(resolved)?;
        let metadata = file.metadata()?;
        const LIMIT: u64 = 512 * 1024 * 1024;
        if !metadata.is_file() || metadata.len() > LIMIT {
            return Err(std::io::Error::other("not a regular document within the 512 MiB read budget"));
        }
        let mut hash = sha2::Sha256::new();
        let mut buffer = [0; 64 * 1024];
        let mut total = 0u64;
        loop {
            let count = file.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            total += count as u64;
            if total > LIMIT {
                return Err(std::io::Error::other("document exceeds its actual-read budget"));
            }
            hash.update(&buffer[..count]);
        }
        let hash: [u8; 32] = hash.finalize().into();
        Ok(hash == version.hash)
    };
    match check() {
        Ok(true) => Ok(()),
        result => Err(std::io::Error::other(format!(
            "onDiskChanged: {}: {}. Reopen or Revert to load the disk version, or use Save As with a different path to keep this document.",
            path.display(),
            match result {
                Err(e) => format!("cannot verify the file on disk ({e})"),
                _ => "the file on disk changed".into(),
            }
        ))),
    }
}

/// Different-path Save As retains its existing explicit replacement policy.
/// Save, same-target Save As/Copy and IDML export share the own-file guard.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn write(source: &crate::DocState, path: &str, bytes: &[u8]) -> crate::Result<Version> {
    let path = Path::new(path);
    let run = || -> std::io::Result<Version> {
        let resolved = target(path)?;
        let previous = source.disk_version.get();
        let own = source.path.as_deref().is_some_and(|p| Path::new(p) == path)
            || previous.as_ref().is_some_and(|v| same(&v.path, &resolved))
            || source.path.as_deref().and_then(|p| target(Path::new(p)).ok()).is_some_and(|p| same(&p, &resolved));
        let expected = if own {
            Some(previous.as_ref().ok_or_else(|| {
                std::io::Error::other(format!(
                    "diskVersionUnavailable: {}: this document has no verified disk version. Reopen/Revert, or Save As with a different path.",
                    path.display()
                ))
            })?)
        } else {
            None
        };
        let written = Version { path: resolved.clone(), hash: digest(bytes) };
        crate::native_save::write_checked(path, bytes, |staged_target| {
            if target(staged_target)? != resolved {
                return Err(std::io::Error::other("document destination changed during staging"));
            }
            expected.map_or(Ok(()), |v| verify(v, path, &resolved))
        })?;
        // Atomic replacement separates a hard-link copy from the original file.
        if previous.as_ref().is_some_and(|v| v.path == written.path) {
            *source.disk_version.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(written.clone());
        }
        Ok(written)
    };
    run().map_err(|e| crate::EngineError::Other(format!("{}: {e}", path.display())))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests;
