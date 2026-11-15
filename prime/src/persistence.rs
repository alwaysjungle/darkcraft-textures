//! Immutable level snapshots committed by one atomic pointer replacement.
//! Legacy flat saves stay readable. A failed save leaves the previous snapshot
//! selected; a corrupt snapshot is rejected before the live world is changed.
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

static SERIAL: AtomicU64 = AtomicU64::new(0);
const POINTER: &str = "save.current";
const SNAPSHOTS: &str = ".snapshots";
const REQUIRED: [&str; 10] = [
    "world.wpv",
    "water.wpw",
    "pawns.txt",
    "lights.txt",
    "markers.txt",
    "props.txt",
    "fogs.txt",
    "fires.txt",
    "arch.txt",
    "overlays.bin",
];

#[derive(bevy::prelude::Resource, Default)]
pub struct WorldEpoch(pub u64);

fn unique() -> String {
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!(
        "{time:032x}-{}-{}",
        std::process::id(),
        SERIAL.fetch_add(1, Ordering::Relaxed)
    )
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn checksum(bytes: &[u8]) -> String {
    let hash = bytes.iter().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ *b as u64).wrapping_mul(0x100000001b3)
    });
    format!("{hash:016x}")
}

/// Replace a single file after flushing its complete contents. The temporary
/// file is a sibling so rename never crosses a filesystem boundary.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let temp = parent.join(format!(".write-{}", unique()));
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

pub fn commit<T>(level: &Path, write: impl FnOnce(&Path) -> io::Result<T>) -> io::Result<T> {
    let id = unique();
    let folder = level.join(SNAPSHOTS).join(&id);
    fs::create_dir_all(&folder)?;
    let value = write(&folder)?;
    for required in REQUIRED {
        if !folder.join(required).is_file() {
            return Err(invalid(format!("snapshot is missing {required}")));
        }
    }
    let mut entries = Vec::new();
    for entry in fs::read_dir(&folder)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            return Err(invalid("snapshot contains a non-file entry"));
        }
        let bytes = fs::read(entry.path())?;
        fs::OpenOptions::new()
            .write(true)
            .open(entry.path())?
            .sync_all()?;
        entries.push(serde_json::json!({"name": entry.file_name().to_string_lossy(), "bytes": bytes.len(), "hash": checksum(&bytes)}));
    }
    entries.sort_by_key(|e| e["name"].as_str().unwrap_or("").to_owned());
    let manifest = serde_json::to_vec(&serde_json::json!({"version": 1, "files": entries}))?;
    atomic_write(&folder.join("snapshot.json"), &manifest)?;
    // This is the commit point. No active save file has been touched until now.
    atomic_write(&level.join(POINTER), id.as_bytes())?;
    Ok(value)
}

pub fn resolve(level: &Path) -> io::Result<PathBuf> {
    let id = match fs::read_to_string(level.join(POINTER)) {
        Ok(s) => s,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(level.to_owned()),
        Err(e) => return Err(e),
    };
    let id = id.trim();
    if id.is_empty() || !id.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-') {
        return Err(invalid("invalid snapshot pointer"));
    }
    let folder = level.join(SNAPSHOTS).join(id);
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(folder.join("snapshot.json"))?)?;
    if manifest["version"] != 1 {
        return Err(invalid("unsupported level snapshot version"));
    }
    let files = manifest["files"]
        .as_array()
        .ok_or_else(|| invalid("snapshot has no file list"))?;
    let mut names = std::collections::HashSet::new();
    for item in files {
        let name = item["name"]
            .as_str()
            .ok_or_else(|| invalid("invalid snapshot filename"))?;
        if name.is_empty()
            || name.contains(['/', '\\', ':'])
            || name == "."
            || name == ".."
            || !names.insert(name)
        {
            return Err(invalid("invalid or duplicate snapshot filename"));
        }
        let bytes = fs::read(folder.join(name))?;
        if item["bytes"].as_u64() != Some(bytes.len() as u64)
            || item["hash"].as_str() != Some(checksum(&bytes).as_str())
        {
            return Err(invalid(format!(
                "snapshot file {name} is incomplete or corrupt"
            )));
        }
    }
    for required in [
        "world.wpv",
        "water.wpw",
        "pawns.txt",
        "lights.txt",
        "markers.txt",
        "props.txt",
        "fogs.txt",
        "fires.txt",
        "arch.txt",
        "overlays.bin",
    ] {
        if !names.contains(required) {
            return Err(invalid(format!("snapshot is missing {required}")));
        }
    }
    Ok(folder)
}

pub fn has_save(level: &Path) -> bool {
    level.join(POINTER).is_file() || level.join("world.wpv").is_file()
}

/// Sky-only saves must update the selected snapshot too. Copy only level state,
/// never terrain caches, prefabs, or the snapshot directory itself.
pub fn update_sky(level: &Path, write: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<()> {
    if !level.join(POINTER).is_file() {
        return write(level);
    }
    let current = resolve(level)?;
    commit(level, |folder| {
        for name in REQUIRED
            .into_iter()
            .chain(["sky_clouds.png", "sky_tint.png", "haze.txt"])
        {
            let source = current.join(name);
            if source.is_file() {
                fs::copy(source, folder.join(name))?;
            }
        }
        write(folder)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_save_keeps_previous_snapshot_and_corruption_is_rejected() {
        let root = std::env::temp_dir().join(format!("wp_snapshot_{}", unique()));
        let write = |folder: &Path| {
            for name in [
                "world.wpv",
                "water.wpw",
                "pawns.txt",
                "lights.txt",
                "markers.txt",
                "props.txt",
                "fogs.txt",
                "fires.txt",
                "arch.txt",
                "overlays.bin",
            ] {
                fs::write(folder.join(name), b"first")?;
            }
            Ok(())
        };
        commit(&root, write).unwrap();
        let original = resolve(&root).unwrap();
        let result = commit(&root, |folder| {
            fs::write(folder.join("world.wpv"), b"partial")?;
            Err::<(), _>(io::Error::other("simulated disk failure"))
        });
        assert!(result.is_err());
        assert_eq!(resolve(&root).unwrap(), original);
        // Also exercise replacing an existing pointer on Windows.
        commit(&root, write).unwrap();
        let latest = resolve(&root).unwrap();
        assert_ne!(latest, original);
        fs::write(latest.join("world.wpv"), b"broken").unwrap();
        assert!(resolve(&root).is_err());
        assert_eq!(fs::read(original.join("world.wpv")).unwrap(), b"first");
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn pointer_cannot_escape_level_directory() {
        let root = std::env::temp_dir().join(format!("wp_pointer_{}", unique()));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join(POINTER), "../../outside").unwrap();
        assert!(resolve(&root).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
