use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::UNIX_EPOCH,
};

pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .with_context(|| format!("У файла «{}» нет родительской папки", path.display()))?;
    let parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    fs::create_dir_all(parent).with_context(|| {
        format!(
            "Не удалось создать папку «{}» для записи файла «{}»",
            parent.display(),
            path.display()
        )
    })?;
    #[cfg(windows)]
    let parent = parent.canonicalize().with_context(|| {
        format!(
            "Не удалось определить полный путь папки «{}» для записи файла «{}»",
            parent.display(),
            path.display()
        )
    })?;
    #[cfg(windows)]
    let destination =
        parent
            .join(path.file_name().with_context(|| {
                format!("Не удалось определить имя файла «{}»", path.display())
            })?);
    #[cfg(not(windows))]
    let destination = path;
    let mut tmp = tempfile::NamedTempFile::new_in(&parent).with_context(|| {
        format!(
            "Не удалось создать временный файл в папке «{}» для записи файла «{}»",
            parent.display(),
            path.display()
        )
    })?;
    if let Ok(meta) = fs::metadata(&destination) {
        if meta.is_file() {
            tmp.as_file()
                .set_permissions(meta.permissions())
                .with_context(|| {
                    format!(
                        "Не удалось сохранить права доступа файла «{}»",
                        path.display()
                    )
                })?;
        }
    }
    tmp.write_all(bytes).with_context(|| {
        format!(
            "Не удалось записать временный файл «{}» для файла «{}»",
            tmp.path().display(),
            path.display()
        )
    })?;
    tmp.as_file().sync_all().with_context(|| {
        format!(
            "Не удалось синхронизировать временный файл «{}» для файла «{}»",
            tmp.path().display(),
            path.display()
        )
    })?;
    tmp.persist(&destination)
        .map_err(|e| e.error)
        .with_context(|| format!("Не удалось атомарно сохранить файл «{}»", path.display()))?;
    #[cfg(unix)]
    fs::File::open(parent)
        .and_then(|directory| directory.sync_all())
        .with_context(|| {
            format!(
                "Не удалось синхронизировать папку «{}» после записи файла «{}»",
                parent.display(),
                path.display()
            )
        })?;
    Ok(())
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

pub fn dir_size(path: &Path) -> u64 {
    walkdir::WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}

pub fn read_json(path: &Path) -> Result<Value> {
    serde_json::from_slice(
        &fs::read(path).with_context(|| format!("Не удалось прочитать {}", path.display()))?,
    )
    .map_err(Into::into)
}

pub fn read_jsonl(path: &Path) -> Result<Vec<Value>> {
    use std::io::BufRead;
    let input = std::io::BufReader::with_capacity(256 * 1024, fs::File::open(path)?);
    let mut out = Vec::new();
    for line in input.split(b'\n') {
        let line = line?;
        if let Ok(value) = serde_json::from_slice(&line) {
            out.push(value);
        }
    }
    Ok(out)
}

pub fn timestamp() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Micros, true)
}

pub fn backup_path(root: &Path, requested: &str) -> Result<PathBuf> {
    let root = root
        .canonicalize()
        .context("Папка резервных копий не найдена")?;
    let p = Path::new(requested)
        .canonicalize()
        .context("Резервная копия не найдена")?;
    if !p.starts_with(&root) || p == root || p.parent() == Some(root.as_path()) || !p.is_dir() {
        bail!("Недопустимый путь резервной копии.");
    }
    Ok(p)
}

fn normalize_cache_key(p: &Path) -> PathBuf {
    let raw = p.to_string_lossy();
    let stripped = if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_owned()
    } else {
        raw.into_owned()
    };
    #[cfg(windows)]
    {
        PathBuf::from(stripped.replace('/', "\\").to_lowercase())
    }
    #[cfg(not(windows))]
    {
        PathBuf::from(stripped)
    }
}

fn backup_size_cache() -> &'static Mutex<HashMap<PathBuf, (u64, u128, u64)>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, (u64, u128, u64)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn cached_backup_size(bdir: &Path) -> u64 {
    let key = normalize_cache_key(bdir);
    let meta_path = bdir.join("backup.meta.json");
    let sig = fs::metadata(&meta_path).ok().map(|m| {
        let len = m.len();
        let mtime = m
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        (len, mtime)
    });
    if let Some((len, mtime)) = sig {
        let cache = backup_size_cache()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(&(clen, cmtime, csize)) = cache.get(&key) {
            if clen == len && cmtime == mtime {
                return csize;
            }
        }
    }
    let sz = dir_size(bdir);
    if let Some((len, mtime)) = sig {
        let mut cache = backup_size_cache()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if cache.len() >= 4096 {
            cache.clear();
        }
        cache.insert(key, (len, mtime, sz));
    }
    sz
}

pub fn evict_backup_size_cache(bdir: &Path) {
    let key = normalize_cache_key(bdir);
    backup_size_cache()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&key);
}

pub fn backup_summary(paths: &crate::provider::ProviderPaths) -> Value {
    let mut bdirs = Vec::new();
    if let Ok(dirs) = fs::read_dir(&paths.backup_root) {
        for dir in dirs.flatten() {
            if dir.file_type().is_ok_and(|t| t.is_dir()) {
                if let Ok(entries) = fs::read_dir(dir.path()) {
                    for entry in entries.flatten() {
                        if entry.file_type().is_ok_and(|t| t.is_dir()) {
                            bdirs.push(entry.path());
                        }
                    }
                }
            }
        }
    }
    let count = bdirs.len() as u64;
    if count == 0 {
        return json!({"provider":paths.id,"name":paths.name,"short":paths.short,"root":paths.backup_root,"count":0,"bytes":0});
    }
    let probed: Vec<(PathBuf, Option<(u64, u128)>)> = if bdirs.len() >= 16 {
        crate::jsonl::parallel_for_each(&bdirs, |bdir| {
            let sig = fs::metadata(bdir.join("backup.meta.json")).ok().map(|m| {
                let mtime = m
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                (m.len(), mtime)
            });
            (bdir.clone(), sig)
        })
    } else {
        bdirs
            .into_iter()
            .map(|bdir| {
                let sig = fs::metadata(bdir.join("backup.meta.json")).ok().map(|m| {
                    let mtime = m
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map(|d| d.as_nanos())
                        .unwrap_or(0);
                    (m.len(), mtime)
                });
                (bdir, sig)
            })
            .collect()
    };
    let mut bytes = 0u64;
    let mut misses: Vec<(PathBuf, Option<(u64, u128)>)> = Vec::new();
    {
        let cache = backup_size_cache()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        for (bdir, sig) in probed {
            let key = normalize_cache_key(&bdir);
            if let Some((len, mtime)) = sig {
                if let Some(&(clen, cmtime, csize)) = cache.get(&key) {
                    if clen == len && cmtime == mtime {
                        bytes += csize;
                        continue;
                    }
                }
            }
            misses.push((bdir, sig));
        }
    }
    if !misses.is_empty() {
        let computed = crate::jsonl::parallel_for_each(&misses, |(bdir, sig)| {
            (bdir.clone(), *sig, dir_size(bdir))
        });
        let mut cache = backup_size_cache()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if cache.len() + computed.len() >= 4096 {
            cache.clear();
        }
        for (bdir, sig, sz) in computed {
            bytes += sz;
            if let Some((len, mtime)) = sig {
                cache.insert(normalize_cache_key(&bdir), (len, mtime, sz));
            }
        }
    }
    json!({"provider":paths.id,"name":paths.name,"short":paths.short,"root":paths.backup_root,"count":count,"bytes":bytes})
}

pub fn delete_backup(paths: &crate::provider::ProviderPaths, requested: &str) -> Result<Value> {
    let p = backup_path(&paths.backup_root, requested)?;
    let bytes = cached_backup_size(&p);
    evict_backup_size_cache(&p);
    fs::remove_dir_all(&p)?;
    if let Some(parent) = p.parent() {
        let _ = fs::remove_dir(parent);
    }
    Ok(
        json!({"provider":paths.id,"name":paths.name,"deleted_count":1,"freed_bytes":bytes,"backup_dir":p}),
    )
}

pub fn delete_all_backups(paths: &crate::provider::ProviderPaths) -> Result<Value> {
    let mut count = 0u64;
    let mut freed = 0u64;
    if paths.backup_root.is_dir() {
        for dir in fs::read_dir(&paths.backup_root)?.flatten() {
            if !dir.file_type()?.is_dir() {
                continue;
            }
            for entry in fs::read_dir(dir.path())?.flatten() {
                if !entry.file_type()?.is_dir() {
                    continue;
                }
                let report = delete_backup(paths, &entry.path().to_string_lossy())?;
                count += 1;
                freed += report["freed_bytes"].as_u64().unwrap_or(0);
            }
            let _ = fs::remove_dir(dir.path());
        }
    }
    Ok(json!({"provider":paths.id,"name":paths.name,"deleted_count":count,"freed_bytes":freed}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_cache_key_strips_windows_verbatim_prefixes() {
        #[cfg(windows)]
        {
            assert_eq!(
                normalize_cache_key(Path::new(r"\\?\C:\backups\cid\snap")),
                PathBuf::from(r"c:\backups\cid\snap")
            );
            assert_eq!(
                normalize_cache_key(Path::new("C:/Backups/CID/Snap")),
                PathBuf::from(r"c:\backups\cid\snap")
            );
            assert_eq!(
                normalize_cache_key(Path::new(r"\\?\UNC\server\share\snap")),
                PathBuf::from(r"\\server\share\snap")
            );
            assert_eq!(
                normalize_cache_key(Path::new("/tmp/backups/snap")),
                PathBuf::from(r"\tmp\backups\snap")
            );
        }
        #[cfg(not(windows))]
        {
            assert_eq!(
                normalize_cache_key(Path::new(r"\\?\C:\backups\cid\snap")),
                PathBuf::from(r"C:\backups\cid\snap")
            );
            assert_eq!(
                normalize_cache_key(Path::new(r"\\?\UNC\server\share\snap")),
                PathBuf::from(r"\\server\share\snap")
            );
            assert_eq!(
                normalize_cache_key(Path::new("/tmp/backups/snap")),
                PathBuf::from("/tmp/backups/snap")
            );
        }
    }

    #[test]
    fn backup_size_cache_hits_and_evicts_across_verbatim_paths() {
        let tmp = tempfile::tempdir().unwrap();
        let bdir = tmp.path().join("snap");
        fs::create_dir_all(&bdir).unwrap();
        fs::write(bdir.join("backup.meta.json"), b"{}").unwrap();
        fs::write(bdir.join("data.bin"), vec![1u8; 128]).unwrap();
        let verbatim = PathBuf::from(format!(r"\\?\{}", bdir.to_string_lossy()));
        let key = normalize_cache_key(&bdir);
        let sz = cached_backup_size(&bdir);
        assert_eq!(sz, 130);
        assert!(backup_size_cache().lock().unwrap().contains_key(&key));
        assert_eq!(cached_backup_size(&verbatim), 130);
        evict_backup_size_cache(&verbatim);
        assert!(!backup_size_cache().lock().unwrap().contains_key(&key));
    }
}
