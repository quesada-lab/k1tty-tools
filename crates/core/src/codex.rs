use crate::{
    jsonl as j,
    provider::{
        truncate_preview_item, EntryRef, EntrySize, OpContext, Provider, ProviderPaths, SearchHint,
    },
};
use anyhow::{bail, Context, Result};
use chrono::Utc;
#[cfg(unix)]
use fs2::FileExt;
use rusqlite::{params, params_from_iter, Connection, OpenFlags, OptionalExtension};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, UNIX_EPOCH},
};
const PAGE_BYTE_BUDGET: usize = 2 * 1024 * 1024;
const ZST_CACHE_MAX_ENTRIES: usize = 4;
const ZST_CACHE_MAX_BYTES: u64 = 512 * 1024 * 1024;

pub(crate) fn is_zst_rollout(path: &Path) -> bool {
    path.file_name()
        .and_then(|s| s.to_str())
        .is_some_and(|n| n.ends_with(".jsonl.zst"))
}

fn is_rollout_filename(name: &str, require_dash: bool) -> bool {
    let prefix_ok = if require_dash {
        name.starts_with("rollout-")
    } else {
        name.starts_with("rollout")
    };
    prefix_ok && (name.ends_with(".jsonl") || name.ends_with(".jsonl.zst"))
}

fn rollout_stem(path: &Path) -> Option<&str> {
    let name = path.file_name()?.to_str()?;
    name.strip_suffix(".jsonl.zst")
        .or_else(|| name.strip_suffix(".jsonl"))
}

fn rollout_twin_path(path: &Path) -> Option<PathBuf> {
    let name = path.file_name()?.to_str()?;
    let parent = path.parent()?;
    if let Some(base) = name.strip_suffix(".jsonl.zst") {
        Some(parent.join(format!("{base}.jsonl")))
    } else if let Some(base) = name.strip_suffix(".jsonl") {
        Some(parent.join(format!("{base}.jsonl.zst")))
    } else {
        None
    }
}

pub(crate) fn open_rollout_reader(path: &Path, capacity: usize) -> Result<Box<dyn BufRead>> {
    let file = File::open(path)?;
    if is_zst_rollout(path) {
        let dec = zstd::stream::read::Decoder::new(BufReader::with_capacity(64 * 1024, file))
            .with_context(|| format!("Не удалось распаковать zstd-файл {}", path.display()))?;
        Ok(Box::new(BufReader::with_capacity(capacity, dec)))
    } else {
        Ok(Box::new(BufReader::with_capacity(capacity, file)))
    }
}

fn decompress_zst_to_file(src: &Path, dst: &mut File) -> Result<u64> {
    let file = File::open(src)?;
    let mut dec = zstd::stream::read::Decoder::new(BufReader::with_capacity(256 * 1024, file))
        .with_context(|| format!("Не удалось распаковать zstd-файл {}", src.display()))?;
    let mut writer = BufWriter::with_capacity(256 * 1024, dst);
    let written = std::io::copy(&mut dec, &mut writer)?;
    writer.flush()?;
    Ok(written)
}

fn compress_file_to_zst(src: &Path, dst: &mut File) -> Result<()> {
    let mut reader = BufReader::with_capacity(256 * 1024, File::open(src)?);
    let mut encoder =
        zstd::stream::write::Encoder::new(BufWriter::with_capacity(256 * 1024, &mut *dst), 3)?;
    std::io::copy(&mut reader, &mut encoder)?;
    let mut writer = encoder.finish()?;
    writer.flush()?;
    drop(writer);
    dst.sync_all()?;
    Ok(())
}

fn path_stat_key(path: &Path) -> Result<(u64, u128)> {
    let meta = path.metadata()?;
    let mtime_nanos = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    Ok((meta.len(), mtime_nanos))
}

struct ZstCacheEntry {
    len: u64,
    mtime_nanos: u128,
    plain_bytes: u64,
    temp: Arc<tempfile::NamedTempFile>,
    last_used: u64,
}

#[derive(Default)]
struct ZstCacheState {
    clock: u64,
    entries: HashMap<PathBuf, ZstCacheEntry>,
    inflight: HashMap<PathBuf, Arc<Mutex<()>>>,
}

struct ResolvedRollout {
    plain: PathBuf,
    _pin: Option<Arc<tempfile::NamedTempFile>>,
}

fn parse_versioned_sqlite_num(name: &str, prefix: &str) -> Option<u64> {
    let rest = name.strip_prefix(prefix)?.strip_suffix(".sqlite")?;
    if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    rest.parse::<u64>().ok()
}

pub(crate) fn discover_versioned_sqlite(root: &Path, prefix: &str) -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut found: Vec<(u64, PathBuf)> = rd
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name();
            let s = name.to_str()?;
            let ver = parse_versioned_sqlite_num(s, prefix)?;
            let p = e.path();
            p.is_file().then_some((ver, p))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    found.into_iter().map(|(_, p)| p).collect()
}

fn quote_ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

pub(crate) fn table_columns(c: &Connection, schema: &str, table: &str) -> Result<Vec<String>> {
    let mut q = c.prepare(&format!(
        "PRAGMA {}.table_info({})",
        quote_ident(schema),
        quote_ident(table)
    ))?;
    let rows = q
        .query_map([], |r| r.get::<_, String>(1))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn discover_tables_with_column(c: &Connection, schema: &str, col: &str) -> Result<Vec<String>> {
    let mut q = c.prepare(&format!(
        "SELECT name FROM {}.sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' AND name != '_sqlx_migrations' ORDER BY name",
        quote_ident(schema)
    ))?;
    let names = q
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut out = Vec::new();
    let mut state_last = false;
    for name in names {
        if table_columns(c, schema, &name)?
            .iter()
            .any(|c_name| c_name == col)
        {
            if name == "thread_history_projection_state" {
                state_last = true;
            } else {
                out.push(name);
            }
        }
    }
    if state_last {
        out.push("thread_history_projection_state".into());
    }
    Ok(out)
}

pub(crate) fn clear_projection_tables(
    c: &Connection,
    cid: &str,
) -> Result<serde_json::Map<String, Value>> {
    let tables = discover_tables_with_column(c, "main", "thread_id")?;
    let mut counts = serde_json::Map::new();
    for table in tables {
        let count = c.execute(
            &format!("DELETE FROM {} WHERE thread_id=?", quote_ident(&table)),
            [cid],
        )?;
        counts.insert(table, json!(count));
    }
    Ok(counts)
}

type StringMap = HashMap<String, String>;

pub struct CodexProvider {
    paths: ProviderPaths,
    path_cache: Mutex<HashMap<String, Vec<PathBuf>>>,
    title_cache: Mutex<HashMap<PathBuf, (u64, u128, String, String)>>,
    index_cache: Mutex<Option<(u64, u128, Arc<StringMap>)>>,
    zst_cache: Mutex<ZstCacheState>,
}
impl CodexProvider {
    pub fn new(paths: ProviderPaths) -> Self {
        Self {
            paths,
            path_cache: Mutex::new(HashMap::new()),
            title_cache: Mutex::new(HashMap::new()),
            index_cache: Mutex::new(None),
            zst_cache: Mutex::new(ZstCacheState::default()),
        }
    }
    fn evict_zst_locked(state: &mut ZstCacheState, keep: Option<&Path>) {
        loop {
            let total: u64 = state.entries.values().map(|e| e.plain_bytes).sum();
            if state.entries.len() <= ZST_CACHE_MAX_ENTRIES && total <= ZST_CACHE_MAX_BYTES {
                break;
            }
            let victim = state
                .entries
                .iter()
                .filter(|(k, _)| keep.is_none_or(|kp| k.as_path() != kp))
                .min_by_key(|(_, v)| v.last_used)
                .map(|(k, _)| k.clone());
            match victim {
                Some(k) => {
                    state.entries.remove(&k);
                }
                None => break,
            }
        }
    }
    fn cached_zst_plain(&self, path: &Path) -> Option<ResolvedRollout> {
        if !is_zst_rollout(path) {
            return None;
        }
        let (len, mtime_nanos) = path_stat_key(path).ok()?;
        let mut state = self.zst_cache.lock().unwrap_or_else(|e| e.into_inner());
        state.clock = state.clock.wrapping_add(1);
        let tick = state.clock;
        if let Some(entry) = state.entries.get_mut(path) {
            if entry.len == len && entry.mtime_nanos == mtime_nanos && entry.temp.path().is_file() {
                entry.last_used = tick;
                return Some(ResolvedRollout {
                    plain: entry.temp.path().to_path_buf(),
                    _pin: Some(Arc::clone(&entry.temp)),
                });
            }
        }
        None
    }
    fn resolve_readable(&self, path: &Path) -> Result<ResolvedRollout> {
        if !is_zst_rollout(path) {
            return Ok(ResolvedRollout {
                plain: path.to_path_buf(),
                _pin: None,
            });
        }
        if let Some(hit) = self.cached_zst_plain(path) {
            return Ok(hit);
        }
        let key = path.to_path_buf();
        let file_lock = {
            let mut state = self.zst_cache.lock().unwrap_or_else(|e| e.into_inner());
            Arc::clone(
                state
                    .inflight
                    .entry(key.clone())
                    .or_insert_with(|| Arc::new(Mutex::new(()))),
            )
        };
        let _guard = file_lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(hit) = self.cached_zst_plain(path) {
            return Ok(hit);
        }
        let (len, mtime_nanos) = path_stat_key(path)?;
        let mut temp = tempfile::NamedTempFile::new()?;
        let plain_bytes = decompress_zst_to_file(path, temp.as_file_mut())?;
        let arc = Arc::new(temp);
        let out = ResolvedRollout {
            plain: arc.path().to_path_buf(),
            _pin: Some(Arc::clone(&arc)),
        };
        let mut state = self.zst_cache.lock().unwrap_or_else(|e| e.into_inner());
        state.clock = state.clock.wrapping_add(1);
        let tick = state.clock;
        state.entries.insert(
            key.clone(),
            ZstCacheEntry {
                len,
                mtime_nanos,
                plain_bytes,
                temp: arc,
                last_used: tick,
            },
        );
        Self::evict_zst_locked(&mut state, Some(&key));
        if Arc::strong_count(&file_lock) <= 2 {
            state.inflight.remove(&key);
        }
        Ok(out)
    }
    fn resolve_all_readable(
        &self,
        files: &[PathBuf],
    ) -> Result<(Vec<ResolvedRollout>, Vec<PathBuf>)> {
        let mut resolved = Vec::with_capacity(files.len());
        let mut plains = Vec::with_capacity(files.len());
        for p in files {
            let r = self.resolve_readable(p)?;
            plains.push(r.plain.clone());
            resolved.push(r);
        }
        Ok((resolved, plains))
    }
    fn store_zst_cache(&self, real: &Path, temp: tempfile::NamedTempFile) {
        if !is_zst_rollout(real) {
            return;
        }
        let Ok((len, mtime_nanos)) = path_stat_key(real) else {
            self.invalidate_zst_cache(Some(real));
            return;
        };
        let plain_bytes = temp.path().metadata().map(|m| m.len()).unwrap_or(0);
        let arc = Arc::new(temp);
        let key = real.to_path_buf();
        let mut state = self.zst_cache.lock().unwrap_or_else(|e| e.into_inner());
        state.clock = state.clock.wrapping_add(1);
        let tick = state.clock;
        state.entries.insert(
            key.clone(),
            ZstCacheEntry {
                len,
                mtime_nanos,
                plain_bytes,
                temp: arc,
                last_used: tick,
            },
        );
        Self::evict_zst_locked(&mut state, Some(&key));
    }
    fn invalidate_zst_cache(&self, path: Option<&Path>) {
        let mut state = self.zst_cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(p) = path {
            state.entries.remove(p);
        } else {
            state.entries.clear();
        }
    }
    fn open_stream_for_path(
        &self,
        path: &Path,
        capacity: usize,
    ) -> Result<(Option<ResolvedRollout>, Box<dyn BufRead>)> {
        if let Some(cached) = self.cached_zst_plain(path) {
            let reader = Box::new(BufReader::with_capacity(
                capacity,
                File::open(&cached.plain)?,
            ));
            return Ok((Some(cached), reader));
        }
        Ok((None, open_rollout_reader(path, capacity)?))
    }
    fn invalidate_paths(&self, cid: Option<&str>) {
        let mut cache = self.path_cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(cid) = cid {
            cache.remove(cid);
        } else {
            cache.clear();
        }
    }
    fn sessions(&self) -> PathBuf {
        self.paths.root.join("sessions")
    }
    fn projection_dbs(&self) -> Vec<PathBuf> {
        discover_versioned_sqlite(&self.paths.root, "thread_history_")
    }
    fn turn_metadata_dbs(&self) -> Vec<PathBuf> {
        discover_versioned_sqlite(&self.paths.root, "turn_metadata_")
    }
    fn state_dbs(&self) -> Vec<PathBuf> {
        discover_versioned_sqlite(&self.paths.root, "state_")
    }
    fn projection(&self) -> PathBuf {
        self.projection_dbs()
            .into_iter()
            .next()
            .unwrap_or_else(|| self.paths.root.join("thread_history_1.sqlite"))
    }
    fn index(&self) -> PathBuf {
        self.paths.root.join("session_index.jsonl")
    }
    fn test_mode(&self) -> bool {
        matches!(
            self.paths
                .root
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase()
                .as_str(),
            "sandbox" | "codex_sandbox"
        )
    }
    fn running(&self) -> Vec<String> {
        crate::process::snapshot()
            .remove("codex")
            .unwrap_or_default()
    }
    fn all_files(&self) -> Vec<(PathBuf, u64, u128, f64)> {
        let raw: Vec<_> = walkdir::WalkDir::new(self.sessions())
            .follow_links(false)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.file_type().is_file()
                    && e.file_name()
                        .to_str()
                        .is_some_and(|n| is_rollout_filename(n, true))
            })
            .filter_map(|e| {
                let meta = e.metadata().ok()?;
                let len = meta.len();
                let mtime_dur = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok());
                let nanos = mtime_dur.map(|d| d.as_nanos()).unwrap_or(0);
                let ts = mtime_dur.map(|d| d.as_secs_f64()).unwrap_or(0.);
                Some((e.into_path(), len, nanos, ts))
            })
            .collect();
        let plain_keys: HashSet<(PathBuf, String)> = raw
            .iter()
            .filter(|(p, _, _, _)| !is_zst_rollout(p))
            .filter_map(|(p, _, _, _)| {
                Some((p.parent()?.to_path_buf(), rollout_stem(p)?.to_owned()))
            })
            .collect();
        let mut p: Vec<_> = raw
            .into_iter()
            .filter(|(path, _, _, _)| {
                if !is_zst_rollout(path) {
                    return true;
                }
                let Some(parent) = path.parent() else {
                    return true;
                };
                let Some(stem) = rollout_stem(path) else {
                    return true;
                };
                !plain_keys.contains(&(parent.to_path_buf(), stem.to_owned()))
            })
            .collect();
        p.sort_by(|a, b| a.0.cmp(&b.0));
        p
    }
    fn resolve_scanned_ids(&self, scanned: &[(PathBuf, u64, u128, f64)]) -> Vec<Option<String>> {
        let mut ids: Vec<Option<String>> = vec![None; scanned.len()];
        let mut misses: Vec<usize> = Vec::new();
        {
            let cache = self.title_cache.lock().unwrap_or_else(|e| e.into_inner());
            for (idx, (p, len, nanos, _)) in scanned.iter().enumerate() {
                if let Some((l, m, id, _)) = cache.get(p) {
                    if *l == *len && *m == *nanos {
                        ids[idx] = Some(id.clone());
                        continue;
                    }
                }
                misses.push(idx);
            }
        }
        if !misses.is_empty() {
            let parsed = if misses.len() >= 8 {
                j::parallel_for_each(&misses, |&idx| (idx, file_meta(&scanned[idx].0).ok()))
            } else {
                misses
                    .iter()
                    .map(|&idx| (idx, file_meta(&scanned[idx].0).ok()))
                    .collect()
            };
            let mut cache = self.title_cache.lock().unwrap_or_else(|e| e.into_inner());
            for (idx, res) in parsed {
                if let Some((id, stamp)) = res {
                    let (ref p, len, nanos, _) = scanned[idx];
                    cache.insert(p.clone(), (len, nanos, id.clone(), stamp));
                    ids[idx] = Some(id);
                }
            }
        }
        ids
    }
    fn files(&self, cid: &str) -> Result<Vec<PathBuf>> {
        j::valid_id(cid)?;
        if let Some(paths) = self
            .path_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(cid)
            .cloned()
        {
            if !paths.is_empty() && paths.iter().all(|p| p.is_file()) {
                return Ok(paths);
            }
        }
        let scanned = self.all_files();
        let ids = self.resolve_scanned_ids(&scanned);
        let mut groups = HashMap::<String, Vec<PathBuf>>::new();
        for ((p, _, _, _), id) in scanned.into_iter().zip(ids) {
            if let Some(id) = id {
                if !id.is_empty() {
                    groups.entry(id).or_default().push(p);
                }
            }
        }
        let found = groups.get(cid).cloned().unwrap_or_default();
        let mut cache = self.path_cache.lock().unwrap_or_else(|e| e.into_inner());
        for (k, v) in groups {
            cache.insert(k, v);
        }
        Ok(found)
    }
    fn title(&self, cid: &str) -> String {
        if let Ok(titles) = self.cached_index_titles() {
            if let Ok(paths) = self.files(cid) {
                for p in &paths {
                    if let Some(stem) = rollout_stem(p) {
                        if let Some(u) = last_uuid_in_str(stem) {
                            if let Some(t) = titles.get(u).filter(|s| !s.is_empty()) {
                                return t.clone();
                            }
                        }
                    }
                }
            }
            if let Some(t) = titles.get(cid).filter(|s| !s.is_empty()) {
                return t.clone();
            }
        }
        cid.into()
    }
    fn revision_files(&self, files: &[PathBuf]) -> Result<String> {
        let mut h = Sha256::new();
        let full = self.test_mode() && files.len() != 1;
        for p in files {
            if full {
                h.update(
                    p.strip_prefix(self.sessions())?
                        .to_string_lossy()
                        .as_bytes(),
                );
                let mut reader = File::open(p)?;
                let mut buffer = [0_u8; 65_536];
                loop {
                    let n = reader.read(&mut buffer)?;
                    if n == 0 {
                        break;
                    }
                    h.update(&buffer[..n]);
                }
            } else {
                let metadata = p.metadata()?;
                let mtime = metadata
                    .modified()?
                    .duration_since(std::time::UNIX_EPOCH)?
                    .as_nanos();
                #[cfg(unix)]
                let ctime = {
                    use std::os::unix::fs::MetadataExt;
                    metadata.ctime() as i128 * 1_000_000_000 + metadata.ctime_nsec() as i128
                };
                #[cfg(not(unix))]
                let ctime = metadata
                    .created()
                    .or_else(|_| metadata.modified())?
                    .duration_since(std::time::UNIX_EPOCH)?
                    .as_nanos() as i128;
                h.update(
                    format!("{}|{}|{}|{}", p.display(), metadata.len(), mtime, ctime).as_bytes(),
                );
            }
        }
        Ok(format!("{:x}", h.finalize()))
    }
    #[cfg(test)]
    fn revision(&self, cid: &str) -> Result<String> {
        let files = self.files(cid)?;
        self.revision_files(&files)
    }
    fn check_revision_files(&self, files: &[PathBuf], rev: &str) -> Result<()> {
        if rev.is_empty() || self.revision_files(files)? != rev {
            bail!("История изменилась после предпросмотра.")
        }
        Ok(())
    }
    fn writable_files(&self, files: &[PathBuf]) -> bool {
        self.test_mode() || files.len() == 1
    }
    fn probe_lock_files(&self, files: Option<&[PathBuf]>) -> Result<Option<String>> {
        if let Some(files) = files {
            for p in files {
                if j::LockedFile::open(p, true).is_err() {
                    return Ok(Some("Файл диалога занят Codex. Закройте этот тред в Codex или закройте приложение.".into()));
                }
            }
        }
        for db in self.projection_dbs() {
            let probe = (|| -> Result<()> {
                let c = Connection::open(&db)?;
                c.busy_timeout(Duration::from_millis(100))?;
                c.execute_batch("BEGIN IMMEDIATE;ROLLBACK")?;
                Ok(())
            })();
            if probe.is_err() {
                return Ok(Some(
                    "База проекций Codex занята. Закройте Codex и повторите.".into(),
                ));
            }
        }
        for db in self.turn_metadata_dbs() {
            let probe = (|| -> Result<()> {
                let c = Connection::open(&db)?;
                c.busy_timeout(Duration::from_millis(100))?;
                c.execute_batch("BEGIN IMMEDIATE;ROLLBACK")?;
                Ok(())
            })();
            if probe.is_err() {
                return Ok(Some(
                    "База метаданных ходов Codex занята. Закройте Codex и повторите.".into(),
                ));
            }
        }
        Ok(None)
    }
    fn cached_index_titles(&self) -> Result<Arc<HashMap<String, String>>> {
        let idx = self.index();
        let Ok(meta) = idx.metadata() else {
            return Ok(Arc::new(HashMap::new()));
        };
        if !meta.is_file() {
            return Ok(Arc::new(HashMap::new()));
        }
        let len = meta.len();
        let mtime_nanos = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        if let Some((l, m, map)) = self
            .index_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            if *l == len && *m == mtime_nanos {
                return Ok(Arc::clone(map));
            }
        }
        #[derive(serde::Deserialize)]
        struct IndexRow<'a> {
            #[serde(default, borrow)]
            id: Option<Cow<'a, str>>,
            #[serde(default, borrow)]
            thread_name: Option<Cow<'a, str>>,
        }
        let mut titles = HashMap::<String, String>::new();
        let mut reader = BufReader::with_capacity(512 * 1024, File::open(&idx)?);
        let mut raw = Vec::new();
        loop {
            raw.clear();
            let n = reader.read_until(b'\n', &mut raw)?;
            if n == 0 {
                break;
            }
            if let Ok(row) = serde_json::from_slice::<IndexRow>(&raw) {
                titles.insert(
                    row.id.unwrap_or_default().into_owned(),
                    row.thread_name.unwrap_or_default().into_owned(),
                );
            }
        }
        let titles = Arc::new(titles);
        *self.index_cache.lock().unwrap_or_else(|e| e.into_inner()) =
            Some((len, mtime_nanos, Arc::clone(&titles)));
        Ok(titles)
    }
    fn list(&self) -> Result<Vec<Value>> {
        Ok(self.list_with_titles()?.0)
    }
    fn list_with_titles(&self) -> Result<(Vec<Value>, Arc<StringMap>)> {
        let (titles_res, scanned) = std::thread::scope(|s| {
            let h_titles = s.spawn(|| self.cached_index_titles());
            let h_files = s.spawn(|| self.all_files());
            (h_titles.join().unwrap(), h_files.join().unwrap())
        });
        let titles = titles_res?;
        let ids = self.resolve_scanned_ids(&scanned);
        let mut groups = BTreeMap::<String, Vec<(PathBuf, u64, f64)>>::new();
        for ((p, len, _, ts), id) in scanned.into_iter().zip(ids) {
            if let Some(id) = id {
                if !id.is_empty() {
                    groups.entry(id).or_default().push((p, len, ts));
                }
            }
        }
        {
            let mut cache = self.path_cache.lock().unwrap_or_else(|e| e.into_inner());
            cache.clear();
            for (cid, entries) in &groups {
                cache.insert(
                    cid.clone(),
                    entries.iter().map(|(p, _, _)| p.clone()).collect(),
                );
            }
        }
        let mut out = Vec::with_capacity(groups.len());
        for (cid, entries) in groups {
            let mut title = None;
            for (p, _, _) in &entries {
                if let Some(stem) = rollout_stem(p) {
                    if let Some(u) = last_uuid_in_str(stem) {
                        if let Some(t) = titles.get(u).filter(|s| !s.is_empty()) {
                            title = Some(t.clone());
                            break;
                        }
                    }
                }
            }
            let title = title
                .or_else(|| titles.get(&cid).cloned().filter(|s| !s.is_empty()))
                .unwrap_or_else(|| "(без названия)".into());
            let size: u64 = entries.iter().map(|(_, len, _)| *len).sum();
            let time = entries.iter().map(|(_, _, ts)| *ts).fold(0f64, f64::max);
            let count = entries.len();
            let has_zst = entries.iter().any(|(p, _, _)| is_zst_rollout(p));
            let subtitle = match (count == 1, has_zst) {
                (true, false) => format!("rollout-файлов: {count}"),
                (true, true) => format!("rollout-файлов: {count} (.zst)"),
                (false, false) => format!("rollout-файлов: {count} (только чтение)"),
                (false, true) => format!("rollout-файлов: {count} (только чтение, .zst)"),
            };
            let badge = if has_zst {
                format!("{count} ф. · zst")
            } else {
                format!("{count} ф.")
            };
            out.push(json!({"provider":"codex","id":cid,"title":title,"subtitle":subtitle,"badge":badge,"size":size,"mtime":j::display_time(time),"mtime_ts":time,"writable":self.test_mode()||count==1}));
        }
        out.sort_by(|a, b| {
            b["mtime_ts"]
                .as_f64()
                .partial_cmp(&a["mtime_ts"].as_f64())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Ok((out, titles))
    }
    fn entries(&self, data: &Value) -> Result<Value> {
        let cid = j::required(data, "cid")?;
        let files = self.files(cid)?;
        let writable = self.writable_files(&files);
        let (_pinned, plain_files) = self.resolve_all_readable(&files)?;
        let (items, cursor, msgs, has_newer) =
            if let Some(around) = data["around_key"].as_str().filter(|s| !s.is_empty()) {
                read_page_around(&plain_files, data, writable, around)?
            } else {
                let (items, cursor, msgs) = read_page(&plain_files, data, writable)?;
                (items, cursor, msgs, false)
            };
        let lock = self.probe_lock_files(Some(&files))?;
        let mut resp = json!({"provider":"codex","cid":cid,"turns":j::turns(items),"page_msgs":msgs,"total_label":format!("загружено: {msgs}"),"cursor":cursor,"has_more":cursor.is_some(),"writable":writable,"file_locked":lock.is_some(),"lock_reason":lock.unwrap_or_default(),"blocked_info":self.detect_block_files(cid,&plain_files)?,"block_presets":block_presets()});
        if has_newer {
            resp["has_newer"] = json!(true);
        }
        Ok(resp)
    }
    fn edit_preview(&self, data: &Value) -> Result<Value> {
        let cid = j::required(data, "cid")?;
        let files = self.files(cid)?;
        let rev = self.revision_files(&files)?;
        let (_pinned, plain_files) = self.resolve_all_readable(&files)?;
        let (fi, off) = byte_key(&plain_files, j::required(data, "key")?)?;
        let row = j::read_at(&plain_files[fi], off)?.obj()?;
        let info = edit_info(&row)?;
        self.check_revision_files(&files, &rev)?;
        let writable = self.writable_files(&files);
        Ok(
            json!({"text":info["old"],"kind":info["label"],"hint":if writable{"Текст обновится в rollout-файле с удержанием блокировок, проекция треда будет сброшена. Перед записью создаётся проверенная резервная копия."}else{"Правка недоступна: нужен однофайловый rollout и поддерживаемая платформа."},"revision":if writable{Some(rev)}else{None},"writable":writable}),
        )
    }
    fn preview_cut(&self, data: &Value) -> Result<Value> {
        let cid = j::required(data, "cid")?;
        let files = self.files(cid)?;
        let mode = j::s(data, "mode");
        let rev = self.revision_files(&files)?;
        let (_pinned, plain_files) = self.resolve_all_readable(&files)?;
        let ranges = cut_ranges(&plain_files, j::required(data, "key")?, mode)?;
        let raw = cut_report(cid, mode, &plain_files, &ranges)?;
        self.check_revision_files(&files, &rev)?;
        let writable = self.writable_files(&files);
        let preview = raw["will_delete"]["steps_preview"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|mut item| {
                item["text"] = json!(j::truncate(&j::s(&item, "text").replace('\n', " "), 130));
                item
            })
            .collect::<Vec<_>>();
        Ok(
            json!({"report":{"provider":"codex","mode":mode,"steps_count":raw["will_delete"]["steps_preview_count"],"raw_count":raw["rollout_lines"],"raw_label":"строк rollout","bytes":raw["bytes"],"extra_label":format!("файлов целиком: {}",raw["rollout_files"]),"count_incomplete":raw["count_incomplete"],"steps_preview":preview,"raw":raw},"revision":if writable{Some(rev)}else{None},"writable":writable,"hint":if writable{"Будут удалены записи в rollout-файле и сброшена проекция десктоп-приложения. Перед изменением создаётся SHA256-проверенная копия rollout и проекции."}else{"Изменение многосегментного треда вне песочницы недоступно (только чтение)."}}),
        )
    }
    fn backup_projection(&self, cid: &str, dest: &Path) -> Result<()> {
        let proj = self.projection();
        if !proj.is_file() {
            return Ok(());
        }
        let src = Connection::open_with_flags(&proj, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        src.busy_timeout(Duration::from_millis(1000))?;
        let tables = discover_tables_with_column(&src, "main", "thread_id")?;
        if tables.is_empty() {
            return Ok(());
        }
        let dst = Connection::open(dest)?;
        src.execute_batch("BEGIN")?;
        dst.execute_batch("BEGIN")?;
        for table in tables {
            let sql: String = src
                .query_row(
                    "SELECT sql FROM sqlite_master WHERE type='table' AND name=?",
                    [&table],
                    |r| r.get(0),
                )
                .with_context(|| format!("Не найдена таблица проекции: {table}"))?;
            dst.execute_batch(&sql)?;
            let qt = quote_ident(&table);
            let mut stmt = src.prepare(&format!("SELECT * FROM {qt} WHERE thread_id=?"))?;
            let cols = stmt.column_count();
            let mut rows = stmt.query([cid])?;
            let insert = format!("INSERT INTO {qt} VALUES ({})", vec!["?"; cols].join(","));
            let mut ins = dst.prepare(&insert)?;
            while let Some(row) = rows.next()? {
                let values: Vec<rusqlite::types::Value> = (0..cols)
                    .map(|i| row.get(i))
                    .collect::<std::result::Result<_, _>>()?;
                ins.execute(params_from_iter(values))?;
            }
        }
        dst.execute_batch("COMMIT")?;
        let check: String = dst.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
        if check != "ok" {
            bail!("Резервная копия проекции повреждена: {check}")
        }
        Ok(())
    }
    fn tail_backup_file(
        &self,
        cid: &str,
        tag: &str,
        files: &[PathBuf],
        path: &Path,
        offset: u64,
        orig_size: u64,
        cached_tail: Option<&[u8]>,
    ) -> Result<PathBuf> {
        let bdir = self
            .paths
            .backup_root
            .join(cid)
            .join(format!("{}-{tag}", j::stamp()));
        fs::create_dir_all(&bdir)?;
        let mut src = File::open(path)?;
        let edge_sha = j::prefix_edge_hash(&mut src, offset)?;
        let tail_dst = bdir.join("tail.bin");
        let (tail_sha, tail_len) = if let Some(bytes) = cached_tail {
            j::atomic_write(&tail_dst, bytes)?;
            (j::sha(bytes), bytes.len() as u64)
        } else {
            src.seek(SeekFrom::Start(offset))?;
            let out = File::create(&tail_dst)?;
            let mut writer = BufWriter::with_capacity(256 * 1024, out);
            let mut hasher = Sha256::new();
            let mut buf = vec![0u8; 256 * 1024];
            let mut total = 0u64;
            loop {
                let n = src.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                let chunk = &buf[..n];
                hasher.update(chunk);
                total += n as u64;
                writer.write_all(chunk)?;
            }
            writer.flush()?;
            writer
                .into_inner()
                .map_err(|e| e.into_error())?
                .sync_all()?;
            (format!("{:x}", hasher.finalize()), total)
        };
        let p = bdir.join("projection.sqlite");
        self.backup_projection(cid, &p)?;
        let phash = if p.is_file() {
            j::hash_file(&p)?
        } else {
            String::new()
        };
        let rel = path.strip_prefix(self.sessions())?.to_string_lossy();
        let meta = json!({
            "tid": cid,
            "created": j::stamp(),
            "files": files.len(),
            "tag": tag,
            "projection_sha256": phash,
            "tail_backup": {
                "rel": rel,
                "offset": offset,
                "orig_size": orig_size,
                "tail_len": tail_len,
                "sha256": tail_sha,
                "prefix_edge_sha256": edge_sha
            }
        });
        j::save_json(&bdir.join("backup.meta.json"), &meta)?;
        Ok(bdir)
    }
    fn backup_files_for(&self, cid: &str, tag: &str, files: &[PathBuf]) -> Result<PathBuf> {
        if files.is_empty() {
            bail!("Тред {cid} не найден")
        };
        let bdir = self
            .paths
            .backup_root
            .join(cid)
            .join(format!("{}-{tag}", j::stamp()));
        fs::create_dir_all(&bdir)?;
        let mut hashes = serde_json::Map::new();
        for p in files {
            let rel = p.strip_prefix(self.sessions())?;
            let (h, _, _) = j::copy_checked_with_stats(p, &bdir.join("sessions").join(rel))?;
            hashes.insert(rel.to_string_lossy().into_owned(), json!(h));
        }
        let snapshot = bdir.join("projection.sqlite");
        self.backup_projection(cid, &snapshot)?;
        let phash = if snapshot.is_file() {
            j::hash_file(&snapshot)?
        } else {
            String::new()
        };
        let hash = if hashes.len() == 1 {
            hashes.values().next().unwrap().clone()
        } else {
            json!("")
        };
        let mut meta = json!({"tid":cid,"created":j::stamp(),"files":files.len(),"tag":tag,"sha256":hash,"file_hashes":hashes,"projection_sha256":phash});
        if tag == "delete" && self.index().is_file() {
            let stems: Vec<_> = files.iter().filter_map(|p| rollout_stem(p)).collect();
            let idx: Vec<_> = j::read_lines(&self.index())?
                .into_iter()
                .filter(|l| index_line_matches(&l.raw, cid, &stems))
                .map(|l| {
                    String::from_utf8_lossy(&l.raw)
                        .trim_end_matches(['\r', '\n'])
                        .to_string()
                })
                .collect();
            meta["session_index_lines"] = json!(idx);
        }
        j::save_json(&bdir.join("backup.meta.json"), &meta)?;
        Ok(bdir)
    }
    fn projection_connection(&self) -> Result<Option<(PathBuf, Connection)>> {
        let proj = self.projection();
        if !proj.is_file() {
            return Ok(None);
        }
        let c = Connection::open(&proj)?;
        c.busy_timeout(Duration::from_secs(3))?;
        Ok(Some((proj, c)))
    }
    fn clear_extra_projections(&self, skip_path: Option<&Path>, cid: &str) {
        for db in self.projection_dbs() {
            if skip_path.is_some_and(|p| p == db) {
                continue;
            }
            if let Ok(c) = Connection::open(&db) {
                let _ = c.busy_timeout(Duration::from_millis(2000));
                if c.execute_batch("BEGIN IMMEDIATE").is_ok() {
                    if clear_projection_tables(&c, cid).is_ok() && c.execute_batch("COMMIT").is_ok()
                    {
                        wal_checkpoint_truncate(&c);
                    } else {
                        let _ = c.execute_batch("ROLLBACK");
                    }
                }
            }
        }
    }
    fn clear_turn_metadata(&self, cid: &str) {
        for db in self.turn_metadata_dbs() {
            if let Ok(c) = Connection::open(&db) {
                let _ = c.busy_timeout(Duration::from_millis(2000));
                let _ = c.execute_batch("PRAGMA foreign_keys = ON;");
                if c.execute_batch("BEGIN IMMEDIATE").is_ok() {
                    let res = (|| -> Result<()> {
                        let rollout_tables = discover_tables_with_column(&c, "main", "rollout")?;
                        if rollout_tables.iter().any(|t| t == "turns") {
                            if let Ok(fact_cols) = table_columns(&c, "main", "facts") {
                                if fact_cols.iter().any(|col| col == "turn") {
                                    let _ = c.execute(
                                        "DELETE FROM \"facts\" WHERE turn IN (SELECT id FROM \"turns\" WHERE rollout=?)",
                                        [cid],
                                    );
                                }
                            }
                        }
                        for table in rollout_tables {
                            c.execute(
                                &format!("DELETE FROM {} WHERE rollout=?", quote_ident(&table)),
                                [cid],
                            )?;
                        }
                        for table in discover_tables_with_column(&c, "main", "thread_id")? {
                            c.execute(
                                &format!("DELETE FROM {} WHERE thread_id=?", quote_ident(&table)),
                                [cid],
                            )?;
                        }
                        Ok(())
                    })();
                    if res.is_ok() && c.execute_batch("COMMIT").is_ok() {
                        wal_checkpoint_truncate(&c);
                    } else {
                        let _ = c.execute_batch("ROLLBACK");
                    }
                }
            }
        }
    }
    fn sync_after_mutation(&self, primary_proj: Option<&Path>, cid: &str) {
        self.clear_extra_projections(primary_proj, cid);
        self.clear_turn_metadata(cid);
        self.sync_state_db_touch(cid);
    }
    fn sync_state_db_delete(&self, cid: &str) {
        self.clear_turn_metadata(cid);
        for db in self.state_dbs() {
            if let Ok(c) = Connection::open(&db) {
                let _ = c.busy_timeout(Duration::from_millis(3000));
                let _ = c.execute_batch("PRAGMA foreign_keys = ON;");
                let _ = c.execute("DELETE FROM threads WHERE id = ?", [cid]);
                let _ = c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
            }
        }
    }
    fn sync_state_db_touch(&self, cid: &str) {
        let now_ts = Utc::now().timestamp();
        let now_ms = Utc::now().timestamp_millis();
        for db in self.state_dbs() {
            if let Ok(c) = Connection::open(&db) {
                let _ = c.busy_timeout(Duration::from_millis(1000));
                let cols = table_columns(&c, "main", "threads").unwrap_or_default();
                if cols.iter().any(|col| col == "updated_at_ms") {
                    let _ = c.execute(
                        "UPDATE threads SET updated_at = ?, updated_at_ms = ? WHERE id = ?",
                        params![now_ts, now_ms, cid],
                    );
                } else if cols.iter().any(|col| col == "updated_at") {
                    let _ = c.execute(
                        "UPDATE threads SET updated_at = ? WHERE id = ?",
                        params![now_ts, cid],
                    );
                }
                let _ = c.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");
            }
        }
    }
    fn sync_global_state_delete(&self, cid: &str) {
        let path = self.paths.root.join(".codex-global-state.json");
        if !path.is_file() {
            return;
        }
        if let Ok(mut v) = j::load_json(&path) {
            if strip_tid_refs(&mut v, cid) {
                if let Ok(bytes) = serde_json::to_vec(&v) {
                    let _ = crate::storage::atomic_write(&path, &bytes);
                }
            }
        }
    }
    fn remove_writer_lock_if_unlocked(&self, cid: &str) {
        let lock_path = self
            .paths
            .root
            .join("thread-writer-locks")
            .join(format!("{cid}.lock"));
        if !lock_path.is_file() {
            return;
        }
        #[cfg(unix)]
        {
            if let Ok(f) = OpenOptions::new()
                .read(true)
                .write(true)
                .open(&lock_path)
                .or_else(|_| File::open(&lock_path))
            {
                if f.try_lock_exclusive().is_ok() {
                    let _ = FileExt::unlock(&f);
                    drop(f);
                    let _ = fs::remove_file(&lock_path);
                }
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            if let Ok(f) = OpenOptions::new()
                .read(true)
                .write(true)
                .share_mode(0)
                .open(&lock_path)
            {
                drop(f);
                let _ = fs::remove_file(&lock_path);
            }
        }
    }
    fn mutate(&self, op: &str, data: &Value, ctx: &OpContext) -> Result<Value> {
        let cid = j::required(data, "cid")?;
        self.assert_writable(Some(cid))?;
        let files = self.files(cid)?;
        if files.is_empty() {
            bail!("Тред {cid} не найден")
        };
        if files.len() != 1 && !self.test_mode() {
            bail!("Изменение многосегментного треда вне песочницы недоступно (только чтение).")
        };
        let mut guards: Vec<_> = files
            .iter()
            .map(|p| j::LockedFile::open(p, true))
            .collect::<Result<_>>()?;
        self.check_revision_files(&files, j::s(data, "revision"))?;
        let mode = if op == "apply_edit" {
            "edit"
        } else {
            j::s(data, "mode")
        };
        let any_zst = files.iter().any(|p| is_zst_rollout(p));
        let (pinned, plain_files) = self.resolve_all_readable(&files)?;
        let key = j::required(data, "key")?;
        let (fi, off) = byte_key(&plain_files, key)?;
        for p in &plain_files {
            validate_ordinals(p)?;
        }
        let ranges = if mode == "edit" {
            Vec::new()
        } else {
            cut_ranges(&plain_files, key, mode)?
        };
        if mode == "head"
            && files.len() > 1
            && j::read_at(&plain_files[fi], 0)?
                .obj()?
                .get("ordinal")
                .is_some()
        {
            bail!("Обрезка начала многосегментного треда пока не поддерживается")
        };
        if mode == "tail" && files.len() == 1 && ranges.iter().any(|r| r.1 == 0) {
            bail!("Удаление всего файла треда не поддерживается")
        }
        let mut report = if mode == "edit" {
            json!({"thread":cid,"mode":"edit"})
        } else {
            cut_report(cid, mode, &plain_files, &ranges)?
        };
        if files.len() == 1 && !any_zst {
            let p = &files[0];
            let file_len = p.metadata()?.len();
            if mode == "tail"
                && ranges.len() == 1
                && ranges[0].0 == 0
                && ranges[0].1 > 0
                && ranges[0].2 == file_len
            {
                let cut_off = ranges[0].1;
                let tail_len = file_len - cut_off;
                let use_partial =
                    file_len >= j::PARTIAL_TAIL_MIN_FILE && tail_len <= j::PARTIAL_TAIL_MAX_BYTES;
                let backup =
                    if ctx.auto_backup {
                        ctx.phase("backup");
                        if use_partial {
                            Some(self.tail_backup_file(
                                cid, "stream", &files, p, cut_off, file_len, None,
                            )?)
                        } else {
                            Some(self.backup_files_for(cid, "stream", &files)?)
                        }
                    } else {
                        None
                    };
                let marker = backup.as_ref().map(|b| b.join("transaction.json"));
                if let Some(mp) = &marker {
                    j::save_json(mp, &json!({"status":"prepared","operation":mode}))?;
                }
                let mut undo_tail: Option<tempfile::NamedTempFile> = None;
                if backup.is_none() {
                    let mut t = tempfile::NamedTempFile::new_in(p.parent().unwrap())?;
                    let mut src = File::open(p)?;
                    src.seek(SeekFrom::Start(cut_off))?;
                    let mut buf = vec![0u8; 256 * 1024];
                    loop {
                        let n = src.read(&mut buf)?;
                        if n == 0 {
                            break;
                        }
                        t.write_all(&buf[..n])?;
                    }
                    t.as_file().sync_all()?;
                    undo_tail = Some(t);
                }
                let con = self.projection_connection()?;
                if let Some((_, c)) = &con {
                    c.execute_batch("BEGIN IMMEDIATE")?;
                }
                ctx.phase("cut");
                let result = (|| -> Result<Value> {
                    guards[0].truncate_at(cut_off)?;
                    let counts = if let Some((_, c)) = &con {
                        let counts = clear_projection_tables(c, cid)?;
                        c.execute_batch("COMMIT")?;
                        wal_checkpoint_truncate(c);
                        counts
                    } else {
                        serde_json::Map::new()
                    };
                    Ok(Value::Object(counts))
                })();
                match result {
                    Ok(counts) => {
                        report["projection"] = counts;
                    }
                    Err(error) => {
                        if let Some((_, c)) = &con {
                            let _ = c.execute_batch("ROLLBACK");
                        }
                        if let Some(bdir) = &backup {
                            let tail_bin = bdir.join("tail.bin");
                            if tail_bin.is_file() {
                                let mut f = File::open(&tail_bin)?;
                                guards[0].replace_tail_from_file(cut_off, &mut f)?;
                            } else {
                                let rel = p.strip_prefix(self.sessions())?;
                                let saved = bdir.join("sessions").join(rel);
                                if saved.is_file() {
                                    guards[0].replace_from(&saved)?;
                                }
                            }
                        } else if let Some(u) = undo_tail {
                            let mut f = File::open(u.path())?;
                            guards[0].replace_tail_from_file(cut_off, &mut f)?;
                        }
                        return Err(error);
                    }
                }
                drop(guards);
                self.sync_after_mutation(con.as_ref().map(|(p, _)| p.as_path()), cid);
                if let Some(mp) = marker {
                    j::save_json(&mp, &json!({"status":"complete","operation":mode}))?;
                }
                report["backup"] = json!(backup);
                report["leaks"] = Value::Null;
                report["warns"] = json!([if self.test_mode() {
                    "ТЕСТ-РЕЖИМ: изменения пишутся в песочницу."
                } else {
                    "После изменения заново откройте тред в Codex; перестроение проекции может занять время."
                }]);
                ctx.phase("done");
                return Ok(report);
            }
            if mode == "edit"
                && off > 0
                && file_len >= j::PARTIAL_TAIL_MIN_FILE
                && file_len.saturating_sub(off) <= j::PARTIAL_TAIL_MAX_BYTES
            {
                let text = j::s(data, "text");
                if text.trim().is_empty() {
                    bail!("Пустой текст, сохранение не выполнено.")
                }
                let (tail_off, old_tail, new_tail, edit_rep) = edit_tail_candidate(p, off, text)?;
                report
                    .as_object_mut()
                    .unwrap()
                    .extend(edit_rep.as_object().unwrap().clone());
                let backup = if ctx.auto_backup {
                    ctx.phase("backup");
                    Some(self.tail_backup_file(
                        cid,
                        "stream",
                        &files,
                        p,
                        tail_off,
                        file_len,
                        Some(&old_tail),
                    )?)
                } else {
                    None
                };
                let marker = backup.as_ref().map(|b| b.join("transaction.json"));
                if let Some(mp) = &marker {
                    j::save_json(mp, &json!({"status":"prepared","operation":mode}))?;
                }
                let con = self.projection_connection()?;
                if let Some((_, c)) = &con {
                    c.execute_batch("BEGIN IMMEDIATE")?;
                }
                ctx.phase("edit");
                let result = (|| -> Result<Value> {
                    guards[0].write_tail_bytes(tail_off, &new_tail)?;
                    let counts = if let Some((_, c)) = &con {
                        let counts = clear_projection_tables(c, cid)?;
                        c.execute_batch("COMMIT")?;
                        wal_checkpoint_truncate(c);
                        counts
                    } else {
                        serde_json::Map::new()
                    };
                    Ok(Value::Object(counts))
                })();
                match result {
                    Ok(counts) => {
                        report["projection"] = counts;
                    }
                    Err(error) => {
                        if let Some((_, c)) = &con {
                            let _ = c.execute_batch("ROLLBACK");
                        }
                        let _ = guards[0].write_tail_bytes(tail_off, &old_tail);
                        return Err(error);
                    }
                }
                drop(guards);
                self.sync_after_mutation(con.as_ref().map(|(p, _)| p.as_path()), cid);
                if let Some(mp) = marker {
                    j::save_json(&mp, &json!({"status":"complete","operation":mode}))?;
                }
                report["backup"] = json!(backup);
                report["leaks"] = Value::Null;
                report["warns"] = json!([if self.test_mode() {
                    "ТЕСТ-РЕЖИМ: изменения пишутся в песочницу."
                } else {
                    "После изменения заново откройте тред в Codex; перестроение проекции может занять время."
                }]);
                ctx.phase("done");
                return Ok(report);
            }
        }
        let mut candidates: Vec<
            Option<(tempfile::NamedTempFile, Option<tempfile::NamedTempFile>)>,
        > = Vec::new();
        for (idx, p) in files.iter().enumerate() {
            let plain_p = &plain_files[idx];
            let zst = is_zst_rollout(p);
            let mut work_plain = if zst {
                tempfile::NamedTempFile::new()?
            } else {
                tempfile::NamedTempFile::new_in(p.parent().unwrap())?
            };
            if mode == "edit" {
                if idx == fi {
                    let text = j::s(data, "text");
                    if text.trim().is_empty() {
                        bail!("Пустой текст, сохранение не выполнено.")
                    }
                    let r = edit_candidate(plain_p, work_plain.as_file_mut(), off, text)?;
                    report
                        .as_object_mut()
                        .unwrap()
                        .extend(r.as_object().unwrap().clone());
                } else {
                    std::io::copy(&mut File::open(plain_p)?, work_plain.as_file_mut())?;
                }
            } else {
                let my: Vec<_> = ranges.iter().filter(|r| r.0 == idx).copied().collect();
                if my
                    .iter()
                    .any(|r| r.1 == 0 && r.2 == plain_p.metadata().map(|m| m.len()).unwrap_or(0))
                {
                    candidates.push(None);
                    continue;
                }
                cut_candidate(
                    plain_p,
                    work_plain.as_file_mut(),
                    &my,
                    mode == "head" && idx == fi,
                )?;
            }
            if zst {
                work_plain.as_file_mut().flush()?;
                let mut zst_tmp = tempfile::NamedTempFile::new_in(p.parent().unwrap())?;
                compress_file_to_zst(work_plain.path(), zst_tmp.as_file_mut())?;
                candidates.push(Some((zst_tmp, Some(work_plain))));
            } else {
                work_plain.as_file().sync_all()?;
                candidates.push(Some((work_plain, None)));
            }
        }
        let backup = if ctx.auto_backup {
            ctx.phase("backup");
            Some(self.backup_files_for(cid, "stream", &files)?)
        } else {
            None
        };
        let marker = backup.as_ref().map(|b| b.join("transaction.json"));
        if let Some(p) = &marker {
            j::save_json(p, &json!({"status":"prepared","operation":mode}))?;
        }
        let con = self.projection_connection()?;
        if let Some((_, c)) = &con {
            c.execute_batch("BEGIN IMMEDIATE")?;
        }
        let mut changed = Vec::new();
        let mut undo = Vec::new();
        if backup.is_none() {
            for p in &files {
                let mut t = tempfile::NamedTempFile::new_in(p.parent().unwrap())?;
                let mut src = File::open(p)?;
                let mut buf = vec![0u8; 256 * 1024];
                loop {
                    let n = src.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    t.write_all(&buf[..n])?;
                }
                t.as_file().sync_all()?;
                undo.push(t);
            }
        }
        ctx.phase(if mode == "edit" { "edit" } else { "cut" });
        let result = (|| -> Result<Value> {
            for (i, candidate) in candidates.iter().enumerate() {
                if let Some((commit_file, _)) = candidate {
                    changed.push(i);
                    guards[i].replace_from(commit_file.path())?;
                }
            }
            let counts = if let Some((_, c)) = &con {
                let counts = clear_projection_tables(c, cid)?;
                c.execute_batch("COMMIT")?;
                wal_checkpoint_truncate(c);
                counts
            } else {
                serde_json::Map::new()
            };
            Ok(Value::Object(counts))
        })();
        match result {
            Ok(counts) => {
                report["projection"] = counts;
            }
            Err(error) => {
                if let Some((_, c)) = &con {
                    let _ = c.execute_batch("ROLLBACK");
                }
                for i in changed {
                    if let Some(bdir) = &backup {
                        let rel = files[i].strip_prefix(self.sessions())?;
                        let saved = bdir.join("sessions").join(rel);
                        if saved.is_file() {
                            guards[i].replace_from(&saved).context(
                                "Не удалось вернуть исходный rollout после ошибки записи",
                            )?;
                        }
                    } else if let Some(u) = undo.get(i) {
                        guards[i]
                            .replace_from(u.path())
                            .context("Не удалось вернуть исходный rollout после ошибки записи")?;
                    }
                }
                return Err(error);
            }
        }
        drop(pinned);
        drop(guards);
        self.sync_after_mutation(con.as_ref().map(|(p, _)| p.as_path()), cid);
        let mut removed_any_file = false;
        for (i, candidate) in candidates.into_iter().enumerate() {
            match candidate {
                None => {
                    self.invalidate_zst_cache(Some(&files[i]));
                    fs::remove_file(&files[i])?;
                    removed_any_file = true;
                }
                Some((_, Some(work_plain))) => {
                    self.store_zst_cache(&files[i], work_plain);
                }
                Some((_, None)) => {}
            }
        }
        if removed_any_file {
            self.invalidate_paths(Some(cid));
        }
        if let Some(p) = marker {
            j::save_json(&p, &json!({"status":"complete","operation":mode}))?;
        }
        report["backup"] = json!(backup);
        report["leaks"] = Value::Null;
        report["warns"] = json!([if self.test_mode() {
            "ТЕСТ-РЕЖИМ: изменения пишутся в песочницу."
        } else {
            "После изменения заново откройте тред в Codex; перестроение проекции может занять время."
        }]);
        ctx.phase("done");
        Ok(report)
    }
    fn delete_keys(&self, data: &Value, ctx: &OpContext, batch: bool) -> Result<Value> {
        let cid = j::required(data, "cid")?;
        self.assert_writable(Some(cid))?;
        let files = self.files(cid)?;
        if files.is_empty() {
            bail!("Тред {cid} не найден")
        }
        if files.len() != 1 && !self.test_mode() {
            bail!("Изменение многосегментного треда вне песочницы недоступно (только чтение).")
        }
        let mut guards: Vec<_> = files
            .iter()
            .map(|p| j::LockedFile::open(p, true))
            .collect::<Result<_>>()?;
        let rev = j::s(data, "revision");
        if !rev.is_empty() {
            self.check_revision_files(&files, rev)?;
        }
        let raw_keys: Vec<String> = if batch {
            data["keys"]
                .as_array()
                .context("Не передан список ключей для удаления.")?
                .iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        } else {
            vec![j::required(data, "key")?.trim().to_owned()]
        };
        if raw_keys.is_empty() {
            bail!("Не выбраны сообщения для удаления.")
        }
        let any_zst = files.iter().any(|p| is_zst_rollout(p));
        let (pinned, plain_files) = self.resolve_all_readable(&files)?;
        let mut by_file: BTreeMap<usize, BTreeSet<u64>> = BTreeMap::new();
        for key in &raw_keys {
            let (fi, off) = byte_key(&plain_files, key)?;
            if off == 0 {
                bail!("Нельзя удалить метаданные сессии")
            }
            by_file.entry(fi).or_default().insert(off);
        }
        for &fi in by_file.keys() {
            validate_ordinals(&plain_files[fi])?;
        }
        let tag = if batch { "del_batch" } else { "del_single" };
        let warns = vec![if self.test_mode() {
            "ТЕСТ-РЕЖИМ: изменения пишутся в песочницу."
        } else {
            "После изменения заново откройте тред в Codex; перестроение проекции может занять время."
        }];
        let clear_projection = |c: &Connection| -> Result<()> {
            let _ = clear_projection_tables(c, cid)?;
            Ok(())
        };

        let mut plans_by_file: BTreeMap<usize, DeleteFilePlan> = BTreeMap::new();
        for (&fi, offsets) in &by_file {
            plans_by_file.insert(fi, resolve_delete_plan_for_file(&plain_files[fi], offsets)?);
        }
        let deleted_keys: Vec<String> = by_file
            .iter()
            .flat_map(|(&fi, offsets)| offsets.iter().map(move |&off| format!("{fi}:b{off}")))
            .collect();

        if files.len() == 1 && !any_zst {
            let p = &files[0];
            let plan = plans_by_file
                .get(&0)
                .context("Не выбраны сообщения для удаления.")?;
            let min_off = plan
                .min_off()
                .context("Не выбраны сообщения для удаления.")?;
            let file_len = p.metadata()?.len();
            let tail_len = file_len.saturating_sub(min_off);
            let has_ordinals = j::read_at(p, 0)?
                .obj()
                .ok()
                .and_then(|v| v["ordinal"].as_u64())
                .is_some();
            let mut next_ordinal = if has_ordinals {
                j::read_at(p, min_off)?
                    .obj()
                    .ok()
                    .and_then(|v| v["ordinal"].as_u64())
            } else {
                None
            };
            let use_fast_mem = tail_len <= j::PARTIAL_TAIL_MAX_BYTES;
            let use_partial_backup =
                min_off > 0 && file_len >= j::PARTIAL_TAIL_MIN_FILE && use_fast_mem;

            if use_fast_mem {
                let mut f = File::open(p)?;
                f.seek(SeekFrom::Start(min_off))?;
                let mut old_tail = Vec::new();
                f.read_to_end(&mut old_tail)?;
                let mut spans: Vec<(usize, usize)> = Vec::new();
                let mut cursor = 0usize;
                while cursor < old_tail.len() {
                    let end = old_tail[cursor..]
                        .iter()
                        .position(|&b| b == b'\n')
                        .map(|i| cursor + i + 1)
                        .unwrap_or(old_tail.len());
                    spans.push((cursor, end));
                    cursor = end;
                }
                let mut new_tail = Vec::with_capacity(old_tail.len());
                for &(s, e) in &spans {
                    let line_off = min_off + s as u64;
                    let raw = &old_tail[s..e];
                    if plan.drop_offsets.contains(&line_off) {
                        continue;
                    }
                    if plan.clear_task_complete_offsets.contains(&line_off) {
                        let mut v: Value = serde_json::from_slice(raw)?;
                        if let Some(pl) = v.get_mut("payload").and_then(Value::as_object_mut) {
                            pl.insert("last_agent_message".into(), Value::Null);
                        }
                        if let Some(ord) = next_ordinal {
                            v["ordinal"] = json!(ord);
                            next_ordinal = Some(ord + 1);
                        }
                        let ending = j::ending(raw);
                        new_tail.extend_from_slice(&serde_json::to_vec(&v)?);
                        new_tail.extend_from_slice(ending);
                        continue;
                    }
                    if let Some(ord) = next_ordinal {
                        if let Some(patched) = patch_ordinal_bytes(raw, ord) {
                            new_tail.extend_from_slice(&patched);
                        } else {
                            let mut v: Value = serde_json::from_slice(raw)?;
                            if v["ordinal"].as_u64() != Some(ord) {
                                v["ordinal"] = json!(ord);
                                let ending = j::ending(raw);
                                new_tail.extend_from_slice(&serde_json::to_vec(&v)?);
                                new_tail.extend_from_slice(ending);
                            } else {
                                new_tail.extend_from_slice(raw);
                            }
                        }
                        next_ordinal = Some(ord + 1);
                    } else {
                        new_tail.extend_from_slice(raw);
                    }
                }
                let backup = if ctx.auto_backup {
                    ctx.phase("backup");
                    if use_partial_backup {
                        Some(self.tail_backup_file(
                            cid,
                            tag,
                            &files,
                            p,
                            min_off,
                            file_len,
                            Some(&old_tail),
                        )?)
                    } else {
                        Some(self.backup_files_for(cid, tag, &files)?)
                    }
                } else {
                    None
                };
                let con = self.projection_connection()?;
                if let Some((_, c)) = &con {
                    c.execute_batch("BEGIN IMMEDIATE")?;
                }
                ctx.phase("cut");
                let res = (|| -> Result<()> {
                    guards[0].write_tail_bytes(min_off, &new_tail)?;
                    if let Some((_, c)) = &con {
                        clear_projection(c)?;
                        c.execute_batch("COMMIT")?;
                        wal_checkpoint_truncate(c);
                    }
                    Ok(())
                })();
                if let Err(error) = res {
                    if let Some((_, c)) = &con {
                        let _ = c.execute_batch("ROLLBACK");
                    }
                    let _ = guards[0].write_tail_bytes(min_off, &old_tail);
                    return Err(error);
                }
                drop(guards);
                self.sync_after_mutation(con.as_ref().map(|(p, _)| p.as_path()), cid);
                ctx.phase("done");
                return Ok(json!({
                    "thread": cid,
                    "cid": cid,
                    "provider": "codex",
                    "deleted_count": deleted_keys.len(),
                    "deleted_keys": deleted_keys,
                    "backup": backup,
                    "warns": warns
                }));
            }
        }

        let backup = if ctx.auto_backup {
            ctx.phase("backup");
            Some(self.backup_files_for(cid, tag, &files)?)
        } else {
            None
        };
        enum DeletePrepared {
            PlainTail(u64, File),
            ZstFull(tempfile::NamedTempFile, tempfile::NamedTempFile),
        }
        let mut prepared_plans: Vec<(usize, DeletePrepared)> = Vec::new();
        for (&fi, plan) in &plans_by_file {
            let real_p = &files[fi];
            let p = &plain_files[fi];
            let zst = is_zst_rollout(real_p);
            let min_off = plan
                .min_off()
                .context("Не выбраны сообщения для удаления.")?;
            let has_ordinals = j::read_at(p, 0)?
                .obj()
                .ok()
                .and_then(|v| v["ordinal"].as_u64())
                .is_some();
            let mut next_ordinal = if has_ordinals {
                j::read_at(p, min_off)?
                    .obj()
                    .ok()
                    .and_then(|v| v["ordinal"].as_u64())
            } else {
                None
            };
            let write_filtered_tail =
                |writer: &mut BufWriter<&mut File>, next_ordinal: &mut Option<u64>| -> Result<()> {
                    let mut src = File::open(p)?;
                    src.seek(SeekFrom::Start(min_off))?;
                    let mut reader = BufReader::with_capacity(256 * 1024, src);
                    let mut raw = Vec::new();
                    let mut cur_off = min_off;
                    loop {
                        raw.clear();
                        let n = reader.read_until(b'\n', &mut raw)?;
                        if n == 0 {
                            break;
                        }
                        let line_off = cur_off;
                        cur_off += n as u64;
                        if plan.drop_offsets.contains(&line_off) {
                            continue;
                        }
                        if plan.clear_task_complete_offsets.contains(&line_off) {
                            let mut v: Value = serde_json::from_slice(&raw)?;
                            if let Some(pl) = v.get_mut("payload").and_then(Value::as_object_mut) {
                                pl.insert("last_agent_message".into(), Value::Null);
                            }
                            if let Some(ord) = *next_ordinal {
                                v["ordinal"] = json!(ord);
                                *next_ordinal = Some(ord + 1);
                            }
                            let ending = j::ending(&raw).to_vec();
                            let ser = serde_json::to_vec(&v)?;
                            writer.write_all(&ser)?;
                            writer.write_all(&ending)?;
                            continue;
                        }
                        if let Some(ord) = *next_ordinal {
                            if let Some(patched) = patch_ordinal_bytes(&raw, ord) {
                                writer.write_all(&patched)?;
                            } else {
                                let mut v: Value = serde_json::from_slice(&raw)?;
                                if v["ordinal"].as_u64() != Some(ord) {
                                    v["ordinal"] = json!(ord);
                                    let ending = j::ending(&raw).to_vec();
                                    let ser = serde_json::to_vec(&v)?;
                                    writer.write_all(&ser)?;
                                    writer.write_all(&ending)?;
                                } else {
                                    writer.write_all(&raw)?;
                                }
                            }
                            *next_ordinal = Some(ord + 1);
                        } else {
                            writer.write_all(&raw)?;
                        }
                    }
                    writer.flush()?;
                    Ok(())
                };
            if zst {
                let mut work_plain = tempfile::NamedTempFile::new()?;
                {
                    let mut writer = BufWriter::with_capacity(256 * 1024, work_plain.as_file_mut());
                    if min_off > 0 {
                        let mut prefix = File::open(p)?.take(min_off);
                        std::io::copy(&mut prefix, &mut writer)?;
                    }
                    write_filtered_tail(&mut writer, &mut next_ordinal)?;
                }
                let mut zst_tmp = tempfile::NamedTempFile::new_in(real_p.parent().unwrap())?;
                compress_file_to_zst(work_plain.path(), zst_tmp.as_file_mut())?;
                prepared_plans.push((fi, DeletePrepared::ZstFull(zst_tmp, work_plain)));
            } else {
                let mut tmp = tempfile::tempfile()?;
                {
                    let mut writer = BufWriter::with_capacity(256 * 1024, &mut tmp);
                    write_filtered_tail(&mut writer, &mut next_ordinal)?;
                }
                prepared_plans.push((fi, DeletePrepared::PlainTail(min_off, tmp)));
            }
        }
        let mut undo_files: Vec<(usize, Option<u64>, tempfile::NamedTempFile)> = Vec::new();
        if backup.is_none() {
            for (fi, prep) in &prepared_plans {
                let mut t = tempfile::NamedTempFile::new_in(files[*fi].parent().unwrap())?;
                let mut src = File::open(&files[*fi])?;
                let seek_off = match prep {
                    DeletePrepared::PlainTail(min_off, _) => {
                        src.seek(SeekFrom::Start(*min_off))?;
                        Some(*min_off)
                    }
                    DeletePrepared::ZstFull(_, _) => None,
                };
                let mut buf = vec![0u8; 256 * 1024];
                loop {
                    let n = src.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    t.write_all(&buf[..n])?;
                }
                t.as_file().sync_all()?;
                undo_files.push((*fi, seek_off, t));
            }
        }
        let con = self.projection_connection()?;
        if let Some((_, c)) = &con {
            c.execute_batch("BEGIN IMMEDIATE")?;
        }
        ctx.phase("cut");
        let mut written_files: Vec<usize> = Vec::new();
        let res = (|| -> Result<()> {
            for (fi, prep) in &mut prepared_plans {
                written_files.push(*fi);
                match prep {
                    DeletePrepared::PlainTail(min_off, tmp) => {
                        guards[*fi].replace_tail_from_file(*min_off, tmp)?;
                    }
                    DeletePrepared::ZstFull(zst_tmp, _) => {
                        guards[*fi].replace_from(zst_tmp.path())?;
                    }
                }
            }
            if let Some((_, c)) = &con {
                clear_projection(c)?;
                c.execute_batch("COMMIT")?;
                wal_checkpoint_truncate(c);
            }
            Ok(())
        })();
        if let Err(error) = res {
            if let Some((_, c)) = &con {
                let _ = c.execute_batch("ROLLBACK");
            }
            for fi in written_files {
                if let Some(bdir) = &backup {
                    let rel = files[fi].strip_prefix(self.sessions())?;
                    let saved = bdir.join("sessions").join(rel);
                    if saved.is_file() {
                        let _ = guards[fi].replace_from(&saved);
                    }
                } else if let Some((_, seek_off, u)) = undo_files.iter().find(|(i, _, _)| *i == fi)
                {
                    if let Some(min_off) = seek_off {
                        if let Ok(mut f) = File::open(u.path()) {
                            let _ = guards[fi].replace_tail_from_file(*min_off, &mut f);
                        }
                    } else {
                        let _ = guards[fi].replace_from(u.path());
                    }
                }
            }
            return Err(error);
        }
        drop(pinned);
        drop(guards);
        self.sync_after_mutation(con.as_ref().map(|(p, _)| p.as_path()), cid);
        for (fi, prep) in prepared_plans {
            if let DeletePrepared::ZstFull(_, work_plain) = prep {
                self.store_zst_cache(&files[fi], work_plain);
            }
        }
        ctx.phase("done");
        Ok(json!({
            "thread": cid,
            "cid": cid,
            "provider": "codex",
            "deleted_count": deleted_keys.len(),
            "deleted_keys": deleted_keys,
            "backup": backup,
            "warns": warns
        }))
    }
    fn delete_conv(&self, data: &Value, ctx: &OpContext) -> Result<Value> {
        let cid = j::required(data, "cid")?;
        self.assert_writable(Some(cid))?;
        let files = self.files(cid)?;
        if files.is_empty() {
            bail!("Тред {cid} не найден")
        };
        let guards: Vec<_> = files
            .iter()
            .map(|p| j::LockedFile::open(p, true))
            .collect::<Result<_>>()?;
        let mut prepared_bdir: Option<(PathBuf, String, Vec<String>)> = None;
        if ctx.auto_backup {
            ctx.phase("backup");
            let bdir = self
                .paths
                .backup_root
                .join(cid)
                .join(format!("{}-delete", j::stamp()));
            fs::create_dir_all(&bdir)?;
            let snapshot = bdir.join("projection.sqlite");
            self.backup_projection(cid, &snapshot)?;
            let phash = if snapshot.is_file() {
                j::hash_file(&snapshot)?
            } else {
                String::new()
            };
            let idx_lines = if self.index().is_file() {
                let stems: Vec<_> = files.iter().filter_map(|p| rollout_stem(p)).collect();
                j::read_lines(&self.index())?
                    .into_iter()
                    .filter(|l| index_line_matches(&l.raw, cid, &stems))
                    .map(|l| {
                        String::from_utf8_lossy(&l.raw)
                            .trim_end_matches(['\r', '\n'])
                            .to_string()
                    })
                    .collect()
            } else {
                Vec::new()
            };
            prepared_bdir = Some((bdir, phash, idx_lines));
        }
        ctx.phase("cut");
        let mut primary_proj = None;
        if let Some((proj_path, c)) = self.projection_connection()? {
            c.execute_batch("BEGIN IMMEDIATE")?;
            let _ = clear_projection_tables(&c, cid)?;
            c.execute_batch("COMMIT")?;
            wal_checkpoint_truncate(&c);
            primary_proj = Some(proj_path);
        }
        self.clear_extra_projections(primary_proj.as_deref(), cid);
        drop(guards);
        let backup = if let Some((bdir, phash, idx_lines)) = prepared_bdir {
            let mut hashes = serde_json::Map::new();
            let mut sizes = serde_json::Map::new();
            let mut any_moved = false;
            let mut moved_pairs: Vec<(PathBuf, PathBuf)> = Vec::new();
            let mut copied_removed_pairs: Vec<(PathBuf, PathBuf)> = Vec::new();
            let move_res = (|| -> Result<()> {
                for p in &files {
                    let rel = p.strip_prefix(self.sessions())?;
                    let rel_str = rel.to_string_lossy().into_owned();
                    let dst = bdir.join("sessions").join(rel);
                    let (h, _, sz, moved) = j::move_into_backup(p, &dst)?;
                    sizes.insert(rel_str.clone(), json!(sz));
                    if moved {
                        any_moved = true;
                        moved_pairs.push((p.clone(), dst));
                    } else {
                        hashes.insert(rel_str, json!(h));
                        fs::remove_file(p)?;
                        copied_removed_pairs.push((p.clone(), dst));
                    }
                }
                let hash = if hashes.len() == 1 && !any_moved {
                    hashes.values().next().unwrap().clone()
                } else {
                    json!("")
                };
                let mut meta = json!({"tid":cid,"created":j::stamp(),"files":files.len(),"tag":"delete","sha256":hash,"file_hashes":hashes,"file_sizes":sizes,"projection_sha256":phash});
                if any_moved {
                    meta["moved"] = json!(true);
                }
                if !idx_lines.is_empty() || self.index().is_file() {
                    meta["session_index_lines"] = json!(idx_lines);
                }
                j::save_json(&bdir.join("backup.meta.json"), &meta)?;
                Ok(())
            })();
            if let Err(err) = move_res {
                for (orig, moved_dst) in moved_pairs {
                    let _ = fs::rename(&moved_dst, &orig);
                }
                for (orig, copied_dst) in copied_removed_pairs {
                    if !orig.exists() {
                        let _ = j::copy_atomic(&copied_dst, &orig);
                    }
                }
                return Err(err);
            }
            Some(bdir)
        } else {
            for p in &files {
                fs::remove_file(p)?;
            }
            None
        };
        for p in &files {
            self.invalidate_zst_cache(Some(p));
        }
        self.invalidate_paths(Some(cid));
        if self.index().is_file() {
            let stems: Vec<_> = files.iter().filter_map(|p| rollout_stem(p)).collect();
            let kept: Vec<_> = j::read_lines(&self.index())?
                .into_iter()
                .filter(|l| !index_line_matches(&l.raw, cid, &stems))
                .collect();
            j::atomic_write(&self.index(), &j::write_lines(&kept))?;
        }
        self.sync_state_db_delete(cid);
        self.sync_global_state_delete(cid);
        self.remove_writer_lock_if_unlocked(cid);
        ctx.phase("done");
        Ok(
            json!({"deleted":cid,"provider":"codex","backup":backup,"files_removed":files.len(),"warns":if self.running().is_empty(){Vec::<String>::new()}else{vec!["Обнаружен запущенный Codex. Перезапустите приложение для обновления списка.".into()]} }),
        )
    }
    fn backup_files(&self, bdir: &Path) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = walkdir::WalkDir::new(bdir.join("sessions"))
            .follow_links(false)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.file_type().is_file()
                    && e.file_name()
                        .to_str()
                        .is_some_and(|n| is_rollout_filename(n, true))
            })
            .map(|e| e.into_path())
            .collect();
        if files.is_empty() {
            if let Ok(entries) = fs::read_dir(bdir) {
                for entry in entries.flatten() {
                    if entry.file_type().is_ok_and(|t| t.is_file())
                        && entry
                            .file_name()
                            .to_str()
                            .is_some_and(|n| is_rollout_filename(n, false))
                    {
                        files.push(entry.path());
                    }
                }
            }
        }
        files.sort();
        files
    }
    fn has_backup_rollout(bdir: &Path) -> bool {
        let sessions = bdir.join("sessions");
        if sessions.is_dir() {
            for entry in walkdir::WalkDir::new(&sessions)
                .follow_links(false)
                .into_iter()
                .filter_map(|e| e.ok())
            {
                if entry.file_type().is_file()
                    && entry
                        .file_name()
                        .to_str()
                        .is_some_and(|n| is_rollout_filename(n, true))
                {
                    return true;
                }
            }
        }
        if let Ok(entries) = fs::read_dir(bdir) {
            for entry in entries.flatten() {
                if entry.file_type().is_ok_and(|t| t.is_file())
                    && entry
                        .file_name()
                        .to_str()
                        .is_some_and(|n| is_rollout_filename(n, false))
                {
                    return true;
                }
            }
        }
        false
    }
    fn backups(&self, data: &Value) -> Result<Value> {
        let cid = j::s(data, "cid");
        if !cid.is_empty() {
            j::valid_id(cid)?;
        }
        let roots = if cid.is_empty() {
            j::dirs(&self.paths.backup_root)
        } else {
            let single = self.paths.backup_root.join(cid);
            if single.is_dir() {
                vec![single]
            } else {
                Vec::new()
            }
        };
        if roots.is_empty() {
            return Ok(
                json!({"groups":[],"root":self.paths.backup_root,"total_count":0,"total_bytes":0}),
            );
        }
        let (title_map, index_titles): (Option<StringMap>, Option<Arc<StringMap>>) =
            if cid.is_empty() {
                match self.list_with_titles() {
                    Ok((items, idx_titles)) => {
                        let map = items
                            .into_iter()
                            .filter_map(|v| {
                                let id = j::s(&v, "id");
                                let title = j::s(&v, "title");
                                (!id.is_empty() && !title.is_empty())
                                    .then(|| (id.to_owned(), title.to_owned()))
                            })
                            .collect();
                        (Some(map), Some(idx_titles))
                    }
                    Err(_) => (
                        Some(HashMap::new()),
                        Some(self.cached_index_titles().unwrap_or_default()),
                    ),
                }
            } else {
                (None, None)
            };
        let group_cids: Vec<String> = roots
            .iter()
            .map(|dir| {
                dir.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        let mut flat: Vec<(usize, PathBuf)> = Vec::new();
        for (gi, dir) in roots.iter().enumerate() {
            for bdir in j::dirs(dir) {
                flat.push((gi, bdir));
            }
        }
        let test_mode = self.test_mode();
        let probed = j::parallel_for_each(&flat, |&(gi, ref bdir)| {
            let meta_res = j::load_json(&bdir.join("backup.meta.json"));
            let has_meta = meta_res.is_ok();
            let meta = meta_res.unwrap_or_else(|_| json!({}));
            let tag = j::s(&meta, "tag");
            let is_tail = meta["tail_backup"].is_object();
            let restorable = has_meta
                && (tag == "delete"
                    || meta["moved"].as_bool() == Some(true)
                    || is_tail
                    || matches!(tag, "k1tty_unlock" | "k1tty_lock")
                    || (!j::s(&meta, "sha256").is_empty()
                        && (!j::s(&meta, "projection_sha256").is_empty()
                            || !bdir.join("projection.sqlite").is_file()))
                    || test_mode);
            let sz = crate::storage::cached_backup_size(bdir);
            let inspectable = !is_tail && Self::has_backup_rollout(bdir);
            let row = json!({
                "provider": "codex",
                "cid": group_cids[gi],
                "dir": bdir,
                "name": bdir.file_name().unwrap_or_default().to_string_lossy(),
                "size": sz,
                "meta": meta,
                "restorable": restorable,
                "inspectable": inspectable,
                "reason": if restorable {
                    ""
                } else if !has_meta {
                    "Копия без backup.meta.json"
                } else {
                    "Старая копия без контрольных сумм требует ручного восстановления"
                }
            });
            (gi, sz, row)
        });
        let mut per_group: Vec<Vec<Value>> = vec![Vec::new(); roots.len()];
        let mut count = 0;
        let mut size = 0;
        for (gi, sz, row) in probed {
            count += 1;
            size += sz;
            per_group[gi].push(row);
        }
        let mut groups = Vec::new();
        for (gi, rows) in per_group.into_iter().enumerate() {
            if rows.is_empty() {
                continue;
            }
            let cid = &group_cids[gi];
            let title = if let (Some(tm), Some(it)) = (&title_map, &index_titles) {
                tm.get(cid)
                    .or_else(|| it.get(cid))
                    .cloned()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| cid.clone())
            } else {
                let t = self.title(cid);
                if !t.is_empty() {
                    t
                } else {
                    cid.clone()
                }
            };
            groups.push(json!({"provider":"codex","cid":cid,"title":title,"backups":rows}));
        }
        Ok(
            json!({"groups":groups,"root":self.paths.backup_root,"total_count":count,"total_bytes":size}),
        )
    }
    fn backup_entries(&self, data: &Value) -> Result<Value> {
        let bdir = j::safe_backup(
            &self.paths.backup_root,
            Path::new(j::required(data, "backup_dir")?),
        )?;
        let files = self.backup_files(&bdir);
        if files.is_empty() {
            bail!("В этой резервной копии нет полного файла rollout для просмотра.")
        }
        let meta = j::load_json(&bdir.join("backup.meta.json")).unwrap_or(json!({}));
        let cid = if !j::s(&meta, "tid").is_empty() {
            j::s(&meta, "tid").into()
        } else {
            bdir.parent()
                .unwrap()
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        };
        let (_pinned, plain_files) = self.resolve_all_readable(&files)?;
        let (items, cursor, msgs) = read_page(&plain_files, data, false)?;
        Ok(
            json!({"provider":"codex","cid":cid,"backup_dir":bdir,"backup_name":bdir.file_name().unwrap_or_default().to_string_lossy(),"title":self.title(&cid),"readonly":true,"turns":j::turns(items),"page_msgs":msgs,"total_label":format!("загружено: {msgs}"),"cursor":cursor,"has_more":cursor.is_some(),"writable":false}),
        )
    }
    fn restore(&self, data: &Value, ctx: &OpContext) -> Result<Value> {
        let bdir = j::safe_backup(
            &self.paths.backup_root,
            Path::new(j::required(data, "backup_dir")?),
        )?;
        let meta = j::load_json(&bdir.join("backup.meta.json"))?;
        let cid = j::required(&meta, "tid")?;
        j::valid_id(cid)?;
        self.assert_writable(Some(cid))?;
        let snapshot = bdir.join("projection.sqlite");
        let expected = j::s(&meta, "projection_sha256");
        if !expected.is_empty() && (!snapshot.is_file() || j::hash_file(&snapshot)? != expected) {
            bail!("Контрольная сумма копии проекции не совпадает")
        };
        let tail = meta["tail_backup"].is_object();
        let files = self.backup_files(&bdir);
        if !tail && files.is_empty() {
            bail!("Резервная копия не содержит rollout-файлов.")
        }
        let mut targets = Vec::<(PathBuf, PathBuf)>::new();
        let mut tail_restore: Option<(PathBuf, u64, Vec<u8>, Option<u64>)> = None;
        if tail {
            let tb = &meta["tail_backup"];
            let target = j::safe_join(&self.sessions(), j::required(tb, "rel")?)?;
            let offset = tb["offset"]
                .as_u64()
                .context("Недопустимое смещение хвоста")?;
            if !target.is_file() {
                bail!("Текущий rollout отсутствует для восстановления хвоста")
            }
            if target.metadata()?.len() < offset {
                bail!("Текущий rollout короче сохранённого смещения")
            }
            let expected_edge = j::s(tb, "prefix_edge_sha256");
            if !expected_edge.is_empty() {
                let mut f = File::open(&target)?;
                if j::prefix_edge_hash(&mut f, offset)? != expected_edge {
                    bail!("Начало rollout изменилось после создания частичной копии")
                }
            }
            let bytes = fs::read(bdir.join("tail.bin"))?;
            if let Some(n) = tb["tail_len"].as_u64() {
                if n != bytes.len() as u64 {
                    bail!("Резервная копия хвоста повреждена")
                }
            }
            if let Some(hash) = tb["sha256"].as_str().filter(|s| !s.is_empty()) {
                if j::sha(&bytes) != hash {
                    bail!("Контрольная сумма хвоста не совпадает")
                }
            }
            let orig_size = tb["orig_size"].as_u64();
            targets.push((target.clone(), bdir.join("tail.bin")));
            tail_restore = Some((target, offset, bytes, orig_size));
        } else {
            if meta["files"]
                .as_u64()
                .is_some_and(|n| n != files.len() as u64)
            {
                bail!("Резервная копия неполная")
            };
            let is_moved = meta["moved"].as_bool() == Some(true);
            for src in &files {
                if file_meta(src)?.0 != cid {
                    bail!("Резервная копия относится к другому треду")
                };
                let rel = src
                    .strip_prefix(bdir.join("sessions"))
                    .or_else(|_| src.strip_prefix(&bdir))?;
                let rel_s = rel.to_string_lossy();
                let expected = meta["file_hashes"]
                    .get(rel_s.as_ref())
                    .and_then(Value::as_str)
                    .or_else(|| {
                        meta["file_hashes"]
                            .get(rel_s.replace('/', "\\"))
                            .and_then(Value::as_str)
                    })
                    .unwrap_or(if files.len() == 1 {
                        j::s(&meta, "sha256")
                    } else {
                        ""
                    });
                let allow_legacy = self.test_mode()
                    || matches!(j::s(&meta, "tag"), "k1tty_lock" | "k1tty_unlock" | "delete");
                if expected.is_empty() && !allow_legacy && !is_moved {
                    bail!("Старая копия без контрольных сумм требует ручного восстановления.")
                }
                if !expected.is_empty() {
                    if j::hash_file(src)? != expected {
                        bail!("Контрольная сумма {} не совпадает", rel.display())
                    }
                } else if is_moved {
                    let expected_size = meta["file_sizes"]
                        .get(rel_s.as_ref())
                        .and_then(Value::as_u64)
                        .or_else(|| {
                            meta["file_sizes"]
                                .get(rel_s.replace('/', "\\"))
                                .and_then(Value::as_u64)
                        });
                    if expected_size
                        .is_some_and(|n| src.metadata().map(|m| m.len()).ok() != Some(n))
                    {
                        bail!("Размер {} не совпадает", rel.display())
                    }
                }
                targets.push((j::safe_join(&self.sessions(), &rel_s)?, src.clone()));
            }
        }
        let con = self.projection_connection()?;
        let mut restore_tables: Option<(Vec<String>, bool)> = None;
        if let Some((_, c)) = &con {
            if snapshot.is_file() {
                restore_tables = Some(attach_checked(c, &snapshot)?);
            }
            c.execute_batch("BEGIN IMMEDIATE")?;
        }
        let live = self.files(cid)?;
        let undo = if !live.is_empty() {
            ctx.phase("backup");
            if let Some((ref target, offset, _, _)) = tail_restore {
                let cur_len = target.metadata().map(|m| m.len()).unwrap_or(0);
                if live.len() == 1
                    && offset > 0
                    && cur_len >= j::PARTIAL_TAIL_MIN_FILE
                    && cur_len.saturating_sub(offset) <= j::PARTIAL_TAIL_MAX_BYTES
                {
                    Some(self.tail_backup_file(
                        cid,
                        "before-restore",
                        &live,
                        target,
                        offset,
                        cur_len,
                        None,
                    )?)
                } else {
                    Some(self.backup_files_for(cid, "before-restore", &live)?)
                }
            } else {
                Some(self.backup_files_for(cid, "before-restore", &live)?)
            }
        } else {
            None
        };
        let mut guards = Vec::new();
        for (target, _) in &targets {
            if target.is_file() {
                guards.push(Some(j::LockedFile::open(target, true)?));
            } else {
                guards.push(None);
            }
        }
        ctx.phase("restore");
        let result = (|| -> Result<()> {
            if let Some((_, offset, ref bytes, orig_size)) = tail_restore {
                let g = guards[0]
                    .as_mut()
                    .context("Не удалось открыть rollout для восстановления хвоста")?;
                let cur_len = g.file.metadata()?.len();
                if cur_len < offset {
                    bail!("Текущий rollout короче сохранённого смещения")
                }
                g.write_tail_bytes(offset, bytes)?;
                if let Some(expected_len) = orig_size {
                    if offset + bytes.len() as u64 != expected_len {
                        bail!("Размер восстановленного rollout не совпадает с исходным")
                    }
                }
            } else {
                for (i, (target, src)) in targets.iter().enumerate() {
                    if let Some(g) = &mut guards[i] {
                        g.replace_from(src)?;
                    } else {
                        j::copy_atomic(src, target)?;
                    }
                }
            }
            if let Some((_, c)) = &con {
                let live_tables = discover_tables_with_column(c, "main", "thread_id")?;
                for table in &live_tables {
                    c.execute(
                        &format!("DELETE FROM main.{} WHERE thread_id=?", quote_ident(table)),
                        [cid],
                    )?;
                }
                if let Some((saved_tables, schema_matched)) = &restore_tables {
                    let all_live_covered =
                        *schema_matched && live_tables.iter().all(|t| saved_tables.contains(t));
                    if all_live_covered {
                        for table in saved_tables {
                            let qt = quote_ident(table);
                            c.execute(
                                &format!("INSERT INTO main.{qt} SELECT * FROM saved.{qt} WHERE thread_id=?"),
                                [cid],
                            )?;
                        }
                    }
                }
                c.execute_batch("COMMIT")?;
                wal_checkpoint_truncate(c);
            }
            Ok(())
        })();
        if let Err(error) = result {
            if let Some((_, c)) = &con {
                let _ = c.execute_batch("ROLLBACK");
            }
            if let Some(undo) = &undo {
                if let Some((_, offset, _, _)) = tail_restore {
                    let tail_bin = undo.join("tail.bin");
                    if tail_bin.is_file() {
                        if let Some(g) = &mut guards[0] {
                            let mut f = File::open(&tail_bin)?;
                            let _ = g.replace_tail_from_file(offset, &mut f);
                        }
                    } else {
                        let saved = undo
                            .join("sessions")
                            .join(targets[0].0.strip_prefix(self.sessions())?);
                        if saved.is_file() {
                            if let Some(g) = &mut guards[0] {
                                g.replace_from(&saved)?;
                            }
                        }
                    }
                } else {
                    for (i, (target, _)) in targets.iter().enumerate() {
                        let saved = undo
                            .join("sessions")
                            .join(target.strip_prefix(self.sessions())?);
                        if saved.is_file() {
                            if let Some(g) = &mut guards[i] {
                                g.replace_from(&saved)?;
                            } else {
                                j::copy_atomic(&saved, target)?;
                            }
                        }
                    }
                }
            }
            return Err(error);
        }
        drop(guards);
        for (target, _) in &targets {
            if let Some(twin) = rollout_twin_path(target) {
                if !targets.iter().any(|(t, _)| t == &twin) && twin.is_file() {
                    let _ = fs::remove_file(&twin);
                }
            }
        }
        self.invalidate_zst_cache(None);
        self.sync_after_mutation(con.as_ref().map(|(p, _)| p.as_path()), cid);
        self.invalidate_paths(None);
        if let Some(saved) = meta["session_index_lines"].as_array() {
            let mut raw = fs::read_to_string(self.index()).unwrap_or_default();
            let mut lines: HashSet<String> = raw.lines().map(str::to_string).collect();
            for line in saved.iter().filter_map(Value::as_str) {
                if lines.insert(line.into()) {
                    if !raw.is_empty() && !raw.ends_with('\n') {
                        raw.push('\n')
                    }
                    raw.push_str(line);
                    raw.push('\n');
                }
            }
            j::atomic_write(&self.index(), raw.as_bytes())?;
        }
        ctx.phase("done");
        Ok(json!({"restored":bdir,"provider":"codex","backup":undo,"warns":[]}))
    }
    #[cfg(test)]
    fn detect_block(&self, cid: &str) -> Result<Option<Value>> {
        let files = self.files(cid)?;
        let (_pinned, plain_files) = self.resolve_all_readable(&files)?;
        self.detect_block_files(cid, &plain_files)
    }
    fn detect_block_files(&self, cid: &str, files: &[PathBuf]) -> Result<Option<Value>> {
        if self.projection().is_file() {
            if let Ok(c) =
                Connection::open_with_flags(self.projection(), OpenFlags::SQLITE_OPEN_READ_ONLY)
            {
                let _ = c.busy_timeout(Duration::from_millis(1000));
                let row=c.query_row("SELECT turn_id,status,error_json FROM thread_turns WHERE thread_id=? ORDER BY rollout_ordinal DESC LIMIT 1",[cid],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,Option<String>>(2)?))).optional();
                if let Ok(Some((turn, status, err))) = row {
                    if status == "failed" || err.as_ref().is_some_and(|s| !s.is_empty()) {
                        let value = err
                            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                            .unwrap_or(json!({}));
                        let mut desc = describe_error(
                            value
                                .get("codexErrorInfo")
                                .or_else(|| value.get("codex_error_info"))
                                .unwrap_or(&json!("failed")),
                            &json!(if j::s(&value, "message").is_empty() {
                                format!("Статус хода: {status}")
                            } else {
                                j::s(&value, "message").into()
                            }),
                        );
                        desc["is_blocked"] = json!(true);
                        desc["turn_id"] = json!(turn);
                        desc["status"] = json!(status);
                        return Ok(Some(desc));
                    }
                }
            }
        }
        let mut answer = None;
        if let Some(p) = files.last() {
            answer = detect_block_in_tail(File::open(p)?)?;
        }
        Ok(answer)
    }
    fn lock_backup_files(
        &self,
        cid: &str,
        tag: &str,
        files: &[PathBuf],
        path: &Path,
        offset: u64,
    ) -> Result<PathBuf> {
        let orig_size = path.metadata().map(|m| m.len()).unwrap_or(0);
        let tail_len = orig_size.saturating_sub(offset);
        if files.len() != 1
            || offset == 0
            || orig_size < j::PARTIAL_TAIL_MIN_FILE
            || tail_len > j::PARTIAL_TAIL_MAX_BYTES
        {
            return self.backup_files_for(cid, tag, files);
        }
        self.tail_backup_file(cid, tag, files, path, offset, orig_size, None)
    }
    fn lock_operation(&self, data: &Value, ctx: &OpContext, unlock: bool) -> Result<Value> {
        let cid = j::required(data, "cid")?;
        self.assert_writable(Some(cid))?;
        let files = self.files(cid)?;
        let path = files.last().context("Тред не найден")?;
        let zst = is_zst_rollout(path);
        let mut guard = j::LockedFile::open(path, true)?;
        let resolved = self.resolve_readable(path)?;
        let plain_path = &resolved.plain;
        let orig_size = plain_path.metadata()?.len();
        let mut rows = Vec::new();
        j::reverse_lines(File::open(plain_path)?, None, |off, raw| {
            if rows.len() >= 80 {
                return Ok(false);
            }
            rows.push((off, serde_json::from_slice::<Value>(raw).ok()));
            Ok(true)
        })?;
        let mut patches = BTreeMap::<u64, Value>::new();
        let mut append = None;
        let code = if j::s(data, "code").is_empty() {
            "misalignmentPolicyViolation"
        } else {
            j::s(data, "code")
        };
        let (camel, snake) = code_variants(code);
        let message = j::s(data, "message").trim();
        let mut min_off = orig_size.saturating_sub(4096);
        if unlock {
            for (off, row) in &rows {
                if let Some(v) = row {
                    if j::s(&v["payload"], "type") == "task_complete"
                        && v["payload"].get("error").is_some()
                    {
                        let mut v = v.clone();
                        v["payload"].as_object_mut().unwrap().remove("error");
                        patches.insert(*off, v);
                    }
                }
            }
            if let Some(&o) = patches.keys().next() {
                min_off = o;
            }
        } else {
            if message.is_empty() {
                bail!("Укажите причину блокировки чата.")
            };
            let last_ordinal = rows
                .iter()
                .filter_map(|(_, v)| v.as_ref().and_then(|v| v["ordinal"].as_u64()))
                .next();
            let turn = rows
                .iter()
                .filter_map(|(_, v)| v.as_ref().map(|v| &v["payload"]))
                .find_map(|p| p["turn_id"].as_str().or_else(|| p["root_turn_id"].as_str()))
                .unwrap_or(cid);
            if let Some((off, Some(row))) = rows.iter().find(|(_, v)| {
                v.as_ref().is_some_and(|v| {
                    j::s(v, "type") == "event_msg" && j::s(&v["payload"], "type") == "task_complete"
                })
            }) {
                let mut v = row.clone();
                v["payload"]["error"] = json!({"message":message,"codex_error_info":snake});
                v["payload"]["last_agent_message"] = Value::Null;
                patches.insert(*off, v);
                min_off = *off;
            } else {
                let ts = Utc::now().timestamp();
                let mut v = json!({"timestamp":j::now(),"type":"event_msg","payload":{"type":"task_complete","root_turn_id":turn,"turn_id":turn,"last_agent_message":null,"error":{"message":message,"codex_error_info":snake},"started_at":ts,"completed_at":ts,"duration_ms":0}});
                if let Some(n) = last_ordinal {
                    v["ordinal"] = json!(n + 1)
                }
                append = Some(v);
                min_off = orig_size;
            }
        }
        let tag = if unlock { "k1tty_unlock" } else { "k1tty_lock" };
        let backup = if ctx.auto_backup {
            ctx.phase("backup");
            if zst {
                Some(self.backup_files_for(cid, tag, &files)?)
            } else {
                Some(self.lock_backup_files(cid, tag, &files, path, min_off)?)
            }
        } else {
            None
        };
        let mut old_tail = Vec::new();
        let mut new_tail = Vec::new();
        let mut last_newline = true;
        if orig_size > 0 && min_off == orig_size {
            let mut probe = File::open(plain_path)?;
            probe.seek(SeekFrom::Start(orig_size - 1))?;
            let mut last_b = [0u8; 1];
            probe.read_exact(&mut last_b)?;
            last_newline = last_b[0] == b'\n';
        }
        if min_off < orig_size {
            let mut f = File::open(plain_path)?;
            f.seek(SeekFrom::Start(min_off))?;
            f.read_to_end(&mut old_tail)?;
            let mut cursor = 0usize;
            while cursor < old_tail.len() {
                let end = old_tail[cursor..]
                    .iter()
                    .position(|&b| b == b'\n')
                    .map(|p| cursor + p + 1)
                    .unwrap_or(old_tail.len());
                let raw = &old_tail[cursor..end];
                last_newline = raw.ends_with(b"\n");
                let line_off = min_off + cursor as u64;
                if let Some(v) = patches.get(&line_off) {
                    let ending = if !unlock && j::ending(raw).is_empty() {
                        b"\n".as_slice()
                    } else {
                        j::ending(raw)
                    };
                    let core = serde_json::to_vec(v)?;
                    new_tail.extend_from_slice(&core);
                    let pad = raw.len().saturating_sub(core.len() + ending.len());
                    if pad > 0 {
                        new_tail.resize(new_tail.len() + pad, b' ');
                    }
                    new_tail.extend_from_slice(ending);
                } else {
                    new_tail.extend_from_slice(raw);
                }
                cursor = end;
            }
        }
        if let Some(v) = &append {
            if orig_size > 0 && !last_newline {
                new_tail.push(b'\n');
            }
            new_tail.extend_from_slice(&serde_json::to_vec(v)?);
            new_tail.push(b'\n');
        }
        let rollout_changed = !patches.is_empty() || append.is_some();
        let new_size = min_off + new_tail.len() as u64;
        let delta = new_size as i64 - orig_size as i64;
        let mut zst_commit: Option<(tempfile::NamedTempFile, tempfile::NamedTempFile)> = None;
        let mut zst_undo: Option<tempfile::NamedTempFile> = None;
        if zst && rollout_changed {
            let mut work_plain = tempfile::NamedTempFile::new()?;
            {
                let mut writer = BufWriter::with_capacity(256 * 1024, work_plain.as_file_mut());
                if min_off > 0 {
                    let mut prefix = File::open(plain_path)?.take(min_off);
                    std::io::copy(&mut prefix, &mut writer)?;
                }
                writer.write_all(&new_tail)?;
                writer.flush()?;
            }
            let mut zst_tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
            compress_file_to_zst(work_plain.path(), zst_tmp.as_file_mut())?;
            if backup.is_none() {
                let mut undo = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
                std::io::copy(&mut File::open(path)?, undo.as_file_mut())?;
                undo.as_file().sync_all()?;
                zst_undo = Some(undo);
            }
            zst_commit = Some((zst_tmp, work_plain));
        }
        let con = self.projection_connection()?;
        if let Some((_, c)) = &con {
            c.execute_batch("BEGIN IMMEDIATE")?;
        }
        ctx.phase(if unlock { "unlock" } else { "lock" });
        let result = (|| -> Result<usize> {
            if rollout_changed {
                if let Some((zst_tmp, _)) = &zst_commit {
                    guard.replace_from(zst_tmp.path())?;
                } else {
                    guard.write_tail_bytes(min_off, &new_tail)?;
                }
            }
            let mut changed = 0;
            if let Some((_, c)) = &con {
                let db_update = (|| -> Result<usize> {
                    let mut n = 0usize;
                    if unlock {
                        n = c.execute("UPDATE thread_turns SET status='completed',error_json=NULL WHERE thread_id=? AND (status='failed' OR error_json IS NOT NULL)", [cid])?;
                        let _ =
                            c.execute("DELETE FROM thread_realtime_items WHERE thread_id=?", [cid]);
                    } else {
                        let latest = c
                            .query_row(
                                "SELECT rowid,rollout_end_byte_offset FROM thread_turns WHERE thread_id=? ORDER BY rollout_ordinal DESC LIMIT 1",
                                [cid],
                                |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<i64>>(1)?)),
                            )
                            .optional()?;
                        if let Some((row, end)) = latest {
                            let err = serde_json::to_string(
                                &json!({"message":message,"codexErrorInfo":camel,"additionalDetails":null,"misalignment":null}),
                            )?;
                            c.execute(
                                "UPDATE thread_turns SET status='failed',error_json=?,rollout_end_byte_offset=? WHERE rowid=?",
                                params![err, end.map(|v| v + delta), row],
                            )?;
                            n = 1;
                        }
                    }
                    let state_cols = table_columns(c, "main", "thread_history_projection_state")
                        .unwrap_or_default();
                    let has_rev = state_cols.iter().any(|col| col == "items_revision")
                        && state_cols
                            .iter()
                            .any(|col| col == "items_revision_byte_offset");
                    if delta != 0 && files.len() == 1 {
                        if has_rev {
                            let _ = c.execute(
                                "UPDATE thread_history_projection_state SET next_rollout_byte_offset=?,items_revision=hex(randomblob(16)),items_revision_byte_offset=? WHERE thread_id=?",
                                params![new_size, new_size, cid],
                            );
                        } else {
                            let _ = c.execute(
                                "UPDATE thread_history_projection_state SET next_rollout_byte_offset=? WHERE thread_id=?",
                                params![new_size, cid],
                            );
                        }
                    } else if has_rev && n > 0 {
                        let _ = c.execute(
                            "UPDATE thread_history_projection_state SET items_revision=hex(randomblob(16)) WHERE thread_id=?",
                            [cid],
                        );
                    }
                    Ok(n)
                })();
                match db_update {
                    Ok(n) => changed = n,
                    Err(_) => {
                        let _ = clear_projection_tables(c, cid);
                    }
                }
                c.execute_batch("COMMIT")?;
                wal_checkpoint_truncate(c);
            }
            Ok(changed)
        })();
        let changed = match result {
            Ok(n) => n,
            Err(e) => {
                if let Some((_, c)) = &con {
                    let _ = c.execute_batch("ROLLBACK");
                }
                if rollout_changed {
                    if zst {
                        if let Some(bdir) = &backup {
                            if let Ok(rel) = path.strip_prefix(self.sessions()) {
                                let saved = bdir.join("sessions").join(rel);
                                if saved.is_file() {
                                    let _ = guard.replace_from(&saved);
                                }
                            }
                        } else if let Some(u) = &zst_undo {
                            let _ = guard.replace_from(u.path());
                        }
                    } else {
                        let _ = guard.write_tail_bytes(min_off, &old_tail);
                    }
                }
                return Err(e);
            }
        };
        drop(resolved);
        drop(guard);
        self.clear_extra_projections(con.as_ref().map(|(p, _)| p.as_path()), cid);
        self.clear_turn_metadata(cid);
        if let Some((_, work_plain)) = zst_commit {
            self.store_zst_cache(path, work_plain);
        }
        ctx.phase("done");
        let mut result = json!({"tid":cid,"backup":backup,"lines_patched":patches.len()+usize::from(append.is_some()),"warns":[if self.test_mode(){"ТЕСТ-РЕЖИМ: изменения сохраняются в песочницу."}else if unlock{"Чат успешно разблокирован K1tty Tools. Обновите диалог в приложении Codex."}else{"Чат заблокирован. Вы можете разбанить его в любой момент."}]});
        if unlock {
            result["unlocked"] = json!(true);
            result["turns_unlocked"] = json!(changed);
        } else {
            result["locked"] = json!(true);
            result["turns_locked"] = json!(changed);
            result["code"] = json!(camel);
            result["message"] = json!(message);
        }
        Ok(result)
    }
    fn export(&self, data: &Value) -> Result<Value> {
        let cid = j::required(data, "cid")?;
        let files = self.files(cid)?;
        if files.is_empty() {
            bail!("Тред Codex {cid} не найден.")
        };
        let directory = {
            let (_pin, mut r) = self.open_stream_for_path(&files[0], 16 * 1024)?;
            let mut first = Vec::new();
            r.read_until(b'\n', &mut first)?;
            serde_json::from_slice::<Value>(&first)
                .ok()
                .and_then(|v| {
                    v.get("payload")
                        .map(|p| j::strip_long_prefix(j::s(p, "cwd")))
                })
                .unwrap_or_default()
        };
        let size = files
            .iter()
            .filter_map(|p| p.metadata().ok())
            .map(|m| m.len())
            .sum();
        let include_tools = data["include_tools"] != false;
        let mut entries = Vec::new();
        let mut raw = Vec::new();
        for (fi, p) in files.iter().enumerate() {
            let (_pin, mut f) = self.open_stream_for_path(p, 256 * 1024)?;
            let mut offset = 0;
            loop {
                raw.clear();
                let n = f.read_until(b'\n', &mut raw)?;
                if n == 0 {
                    break;
                }
                if codex_visit_skip(&raw) || (!include_tools && !codex_raw_may_be_dialogue(&raw)) {
                    offset += n as u64;
                    continue;
                }
                if let Ok(v) = serde_json::from_slice::<Value>(&raw) {
                    if let Some(it) = history_item(&v, fi, &format!("b{offset}")) {
                        let k = j::s(&it, "kind");
                        let txt = j::s(&it, "text");
                        let label = j::s(&it, "label");
                        if !(txt.trim().is_empty() && k == "tool" && label == "reasoning") {
                            entries.push(json!({"kind":k,"subtype":if label=="reasoning"{"thinking"}else{it.get("subtype").and_then(Value::as_str).unwrap_or(k)},"label":if label.is_empty(){k}else{label},"text":txt,"ts":it["ts"],"tool":if k=="tool"{json!(label)}else{Value::Null},"status":it["status"],"code":it.get("code").cloned().unwrap_or(json!(""))}));
                        }
                    }
                }
                offset += n as u64;
            }
        }
        Ok(j::normalized_doc(
            "codex",
            cid,
            &self.title(cid),
            &directory,
            size,
            entries,
            include_tools,
        ))
    }
    fn preview_slim(&self, data: &Value) -> Result<Value> {
        let cid = j::required(data, "cid")?;
        let files = self.files(cid)?;
        if files.is_empty() {
            bail!("Тред {cid} не найден");
        }
        let can_slim = files.len() == 1 || self.test_mode();
        let threshold = (data["tool_threshold_kb"]
            .as_u64()
            .unwrap_or(4)
            .clamp(1, 512)
            * 1024) as usize;
        let mut thinking_count = 0usize;
        let mut thinking_bytes = 0usize;
        let mut heavy_tool_count = 0usize;
        let mut heavy_tool_bytes = 0usize;
        let mut raw = Vec::new();
        for p in &files {
            let (_pin, mut reader) = self.open_stream_for_path(p, 1024 * 1024)?;
            loop {
                raw.clear();
                let n = reader.read_until(b'\n', &mut raw)?;
                if n == 0 {
                    break;
                }
                if !contains_bytes(&raw, b"\"reasoning\"")
                    && !contains_bytes(&raw, b"\"k1tty_thinking\"")
                    && !contains_bytes(&raw, b"\"function_call_output\"")
                    && !contains_bytes(&raw, b"\"custom_tool_call_output\"")
                {
                    continue;
                }
                if let Some(hit) = codex_raw_slim_probe(&raw) {
                    match hit {
                        CodexSlimProbe::Skip => continue,
                        CodexSlimProbe::Thinking => {
                            thinking_count += 1;
                            thinking_bytes += raw.len();
                            continue;
                        }
                        CodexSlimProbe::ToolOutput(sz) => {
                            if sz > threshold {
                                heavy_tool_count += 1;
                                heavy_tool_bytes += sz.saturating_sub(48);
                            }
                            continue;
                        }
                    }
                }
                let Ok(obj) = serde_json::from_slice::<Value>(&raw) else {
                    continue;
                };
                if j::s(&obj, "type") == "event_msg" && local_reasoning(&obj["payload"]) {
                    thinking_count += 1;
                    thinking_bytes += raw.len();
                    continue;
                }
                if j::s(&obj, "type") != "response_item" {
                    continue;
                }
                let pt = j::s(&obj["payload"], "type");
                if pt == "reasoning" {
                    thinking_count += 1;
                    thinking_bytes += raw.len();
                } else if matches!(pt, "function_call_output" | "custom_tool_call_output") {
                    let sz = obj["payload"]["output"].as_str().map(str::len).unwrap_or(0);
                    if sz > threshold {
                        heavy_tool_count += 1;
                        heavy_tool_bytes += sz.saturating_sub(48);
                    }
                }
            }
        }
        let remove_thinking = data["remove_thinking"].as_bool().unwrap_or(true);
        let trim_heavy_tools = data["trim_heavy_tools"].as_bool().unwrap_or(true);
        let freed_bytes = (if remove_thinking { thinking_bytes } else { 0 })
            + (if trim_heavy_tools {
                heavy_tool_bytes
            } else {
                0
            });
        let total_affected = (if remove_thinking { thinking_count } else { 0 })
            + (if trim_heavy_tools {
                heavy_tool_count
            } else {
                0
            });
        Ok(json!({
            "can_slim": can_slim,
            "thinking_count": thinking_count,
            "thinking_bytes": thinking_bytes,
            "thinking_tokens": (thinking_bytes + 3) / 4,
            "heavy_tool_count": heavy_tool_count,
            "heavy_tool_bytes": heavy_tool_bytes,
            "heavy_tool_tokens": (heavy_tool_bytes + 3) / 4,
            "total_affected": total_affected,
            "freed_bytes": freed_bytes,
            "freed_tokens": (freed_bytes + 3) / 4
        }))
    }
    fn apply_slim(&self, data: &Value, ctx: &OpContext) -> Result<Value> {
        let cid = j::required(data, "cid")?;
        self.assert_writable(Some(cid))?;
        let files = self.files(cid)?;
        if files.is_empty() {
            bail!("Тред {cid} не найден");
        }
        if files.len() != 1 && !self.test_mode() {
            bail!("Очистка многосегментного треда вне песочницы недоступна.");
        }
        let remove_thinking = data["remove_thinking"].as_bool().unwrap_or(true);
        let trim_heavy_tools = data["trim_heavy_tools"].as_bool().unwrap_or(true);
        let threshold = (data["tool_threshold_kb"]
            .as_u64()
            .unwrap_or(4)
            .clamp(1, 512)
            * 1024) as usize;
        if !remove_thinking && !trim_heavy_tools {
            bail!("Выберите хотя бы одну опцию очистки.");
        }
        let mut guards: Vec<_> = files
            .iter()
            .map(|p| j::LockedFile::open(p, true))
            .collect::<Result<_>>()?;
        let (pinned, plain_files) = self.resolve_all_readable(&files)?;
        for p in &plain_files {
            validate_ordinals(p)?;
        }
        let mut thinking_removed = 0usize;
        let mut tools_trimmed = 0usize;
        let mut original_total = 0u64;
        let mut new_total = 0u64;
        let mut tmp_files: Vec<(tempfile::NamedTempFile, Option<tempfile::NamedTempFile>)> =
            Vec::with_capacity(files.len());
        for (fi, plain_p) in plain_files.iter().enumerate() {
            let zst = is_zst_rollout(&files[fi]);
            original_total += plain_p.metadata()?.len();
            let mut work_plain = tempfile::NamedTempFile::new()?;
            let mut next_ordinal: Option<u64> = None;
            let mut first_line = true;
            let mut any_dropped = false;
            {
                let mut reader = BufReader::with_capacity(256 * 1024, File::open(plain_p)?);
                let mut writer = BufWriter::with_capacity(256 * 1024, work_plain.as_file_mut());
                let mut raw = Vec::new();
                loop {
                    raw.clear();
                    let n = reader.read_until(b'\n', &mut raw)?;
                    if n == 0 {
                        break;
                    }
                    if first_line {
                        first_line = false;
                        if let Ok(obj) = serde_json::from_slice::<Value>(&raw) {
                            next_ordinal = obj["ordinal"].as_u64().map(|n| n + 1);
                        }
                        writer.write_all(&raw)?;
                        new_total += raw.len() as u64;
                        continue;
                    }
                    let may_hit = (any_dropped && next_ordinal.is_some())
                        || (remove_thinking
                            && (j::contains_bytes(&raw, b"\"reasoning\"")
                                || j::contains_bytes(&raw, b"\"Reasoning\"")))
                        || (trim_heavy_tools
                            && (j::contains_bytes(&raw, b"\"function_call_output\"")
                                || j::contains_bytes(&raw, b"\"custom_tool_call_output\"")));
                    if !may_hit {
                        if let Some(ord) = next_ordinal {
                            next_ordinal = Some(ord + 1);
                        }
                        writer.write_all(&raw)?;
                        new_total += raw.len() as u64;
                        continue;
                    }
                    if any_dropped
                        && next_ordinal.is_some()
                        && !(remove_thinking
                            && (j::contains_bytes(&raw, b"\"reasoning\"")
                                || j::contains_bytes(&raw, b"\"Reasoning\"")))
                        && !(trim_heavy_tools
                            && (j::contains_bytes(&raw, b"\"function_call_output\"")
                                || j::contains_bytes(&raw, b"\"custom_tool_call_output\"")))
                    {
                        let ord = next_ordinal.unwrap();
                        if let Some(patched) = patch_ordinal_bytes(&raw, ord) {
                            writer.write_all(&patched)?;
                            new_total += patched.len() as u64;
                            next_ordinal = Some(ord + 1);
                            continue;
                        }
                    }
                    let Ok(mut obj) = serde_json::from_slice::<Value>(&raw) else {
                        writer.write_all(&raw)?;
                        new_total += raw.len() as u64;
                        continue;
                    };
                    let mut modified = false;
                    if remove_thinking
                        && j::s(&obj, "type") == "event_msg"
                        && local_reasoning(&obj["payload"])
                    {
                        thinking_removed += 1;
                        any_dropped = true;
                        continue;
                    }
                    if remove_thinking
                        && j::s(&obj, "type") == "event_msg"
                        && j::s(&obj["payload"], "type") == "item_completed"
                        && j::s(&obj["payload"]["item"], "type") == "Reasoning"
                        && !local_reasoning(&obj["payload"])
                    {
                        any_dropped = true;
                        continue;
                    }
                    if j::s(&obj, "type") == "response_item" {
                        let pt = j::s(&obj["payload"], "type").to_owned();
                        if remove_thinking && pt == "reasoning" {
                            thinking_removed += 1;
                            any_dropped = true;
                            continue;
                        }
                        if trim_heavy_tools
                            && matches!(
                                pt.as_str(),
                                "function_call_output" | "custom_tool_call_output"
                            )
                        {
                            let sz = obj["payload"]["output"].as_str().map(str::len).unwrap_or(0);
                            if sz > threshold {
                                obj["payload"]["output"] = json!(format!(
                                    "[trimmed by K1tty Tools: {:.1} KB]",
                                    sz as f64 / 1024.0
                                ));
                                modified = true;
                                tools_trimmed += 1;
                            }
                        }
                    }
                    if let Some(ord) = next_ordinal {
                        if obj["ordinal"].as_u64() != Some(ord) {
                            obj["ordinal"] = json!(ord);
                            modified = true;
                        }
                        next_ordinal = Some(ord + 1);
                    }
                    if modified {
                        let end = j::ending(&raw);
                        let mut out_line = serde_json::to_vec(&obj)?;
                        out_line.extend_from_slice(end);
                        writer.write_all(&out_line)?;
                        new_total += out_line.len() as u64;
                    } else {
                        writer.write_all(&raw)?;
                        new_total += raw.len() as u64;
                    }
                }
                writer.flush()?;
            }
            if zst {
                let mut zst_tmp = tempfile::NamedTempFile::new_in(files[fi].parent().unwrap())?;
                compress_file_to_zst(work_plain.path(), zst_tmp.as_file_mut())?;
                tmp_files.push((zst_tmp, Some(work_plain)));
            } else {
                tmp_files.push((work_plain, None));
            }
        }
        if thinking_removed == 0 && tools_trimmed == 0 {
            return Ok(json!({
                "provider": "codex",
                "cid": cid,
                "changed": false,
                "thinking_removed": 0,
                "tools_trimmed": 0,
                "freed_bytes": 0,
                "freed_tokens": 0,
                "backup": null,
                "warns": []
            }));
        }
        let backup = if ctx.auto_backup {
            ctx.phase("backup");
            Some(self.backup_files_for(cid, "slim", &files)?)
        } else {
            None
        };
        let mut undo_files: Vec<(usize, tempfile::NamedTempFile)> = Vec::new();
        if backup.is_none() {
            for (i, p) in files.iter().enumerate() {
                let mut t = tempfile::NamedTempFile::new_in(p.parent().unwrap())?;
                let mut src = File::open(p)?;
                let mut buf = vec![0u8; 256 * 1024];
                loop {
                    let n = src.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    t.write_all(&buf[..n])?;
                }
                t.as_file().sync_all()?;
                undo_files.push((i, t));
            }
        }
        let con = self.projection_connection()?;
        if let Some((_, c)) = &con {
            c.execute_batch("BEGIN IMMEDIATE")?;
        }
        ctx.phase("cut");
        let mut written_files: Vec<usize> = Vec::new();
        let res = (|| -> Result<()> {
            for (i, (commit_tmp, zst_plain)) in tmp_files.iter_mut().enumerate() {
                written_files.push(i);
                if zst_plain.is_some() {
                    guards[i].replace_from(commit_tmp.path())?;
                } else {
                    guards[i].replace_tail_from_file(0, commit_tmp.as_file_mut())?;
                }
            }
            if let Some((_, c)) = &con {
                let _ = clear_projection_tables(c, cid)?;
                c.execute_batch("COMMIT")?;
                wal_checkpoint_truncate(c);
            }
            Ok(())
        })();
        if let Err(error) = res {
            if let Some((_, c)) = &con {
                let _ = c.execute_batch("ROLLBACK");
            }
            rollback_slim_files(
                self.sessions(),
                &files,
                &mut guards,
                &written_files,
                backup.as_deref(),
                &undo_files,
            );
            return Err(error);
        }
        drop(pinned);
        drop(guards);
        self.sync_after_mutation(con.as_ref().map(|(p, _)| p.as_path()), cid);
        for (i, (_, zst_plain)) in tmp_files.into_iter().enumerate() {
            if let Some(work_plain) = zst_plain {
                self.store_zst_cache(&files[i], work_plain);
            }
        }
        let freed_bytes = original_total.saturating_sub(new_total) as usize;
        ctx.phase("done");
        Ok(json!({
            "provider": "codex",
            "cid": cid,
            "changed": true,
            "thinking_removed": thinking_removed,
            "tools_trimmed": tools_trimmed,
            "freed_bytes": freed_bytes,
            "freed_tokens": (freed_bytes + 3) / 4,
            "backup": backup,
            "warns": [if self.test_mode() {
                "ТЕСТ-РЕЖИМ: изменения пишутся в песочницу."
            } else {
                "После изменения заново откройте тред в Codex."
            }]
        }))
    }
}
const CODEX_FIXED_LABELS: [&str; 9] = [
    "вывод",
    "reasoning",
    "Вы",
    "Codex",
    "Инструмент",
    "Компакция",
    "Система",
    "Ошибка",
    "Прочее",
];
impl CodexProvider {
    fn visit_lines(
        &self,
        cid: &str,
        f: &mut dyn FnMut(usize, u64, &[u8], CodexVisitClass) -> bool,
    ) -> Result<()> {
        let files = self.files(cid)?;
        let mut raw = Vec::new();
        for (fi, p) in files.iter().enumerate() {
            let (_pin, mut reader) = self.open_stream_for_path(p, 1024 * 1024)?;
            let mut offset = 0u64;
            loop {
                raw.clear();
                let n = reader.read_until(b'\n', &mut raw)?;
                if n == 0 {
                    break;
                }
                let class = codex_visit_class(&raw);
                if !codex_class_skip(&raw, class) && !f(fi, offset, &raw, class) {
                    return Ok(());
                }
                offset += n as u64;
            }
        }
        Ok(())
    }
}
fn codex_emit_entry(
    raw: &[u8],
    fi: usize,
    offset: u64,
    f: &mut dyn FnMut(EntryRef<'_>) -> bool,
) -> bool {
    let Ok(v) = serde_json::from_slice::<Value>(raw) else {
        return true;
    };
    let Some(it) = history_item(&v, fi, &format!("b{offset}")) else {
        return true;
    };
    let k = j::s(&it, "kind");
    let raw_label = j::s(&it, "label");
    let subtype = if raw_label == "reasoning" {
        "thinking"
    } else {
        it.get("subtype").and_then(Value::as_str).unwrap_or(k)
    };
    let default_label;
    let label = if matches!(k, "tool" | "error" | "system") && !raw_label.is_empty() {
        raw_label
    } else {
        default_label = j::label(k, "Codex");
        &default_label
    };
    f(EntryRef {
        key: j::s(&it, "key"),
        kind: k,
        subtype,
        label,
        ts: j::s(&it, "ts"),
        text: j::s(&it, "text"),
    })
}
const MAX_MIRROR_LINE_WINDOW: usize = 128;

struct DeleteFilePlan {
    drop_offsets: BTreeSet<u64>,
    clear_task_complete_offsets: BTreeSet<u64>,
}

impl DeleteFilePlan {
    fn min_off(&self) -> Option<u64> {
        let a = self.drop_offsets.iter().next().copied();
        let b = self.clear_task_complete_offsets.iter().next().copied();
        match (a, b) {
            (Some(x), Some(y)) => Some(x.min(y)),
            (x, y) => x.or(y),
        }
    }
}

fn response_turn_id(v: &Value) -> Option<String> {
    v.pointer("/payload/internal_chat_message_metadata_passthrough/turn_id")
        .or_else(|| v.pointer("/metadata/retained_source/id/turn_id"))
        .or_else(|| v.pointer("/metadata/turn_id"))
        .or_else(|| v.pointer("/payload/turn_id"))
        .or_else(|| v.pointer("/turn_id"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn mirror_item_text(item: &Value) -> String {
    if item.get("content").and_then(Value::as_array).is_some() {
        let joined = join_text(&item["content"]);
        if !joined.is_empty() {
            return joined;
        }
    }
    if let Some(s) = item.get("content").and_then(Value::as_str) {
        if !s.is_empty() {
            return s.to_owned();
        }
    }
    j::s(item, "text").to_owned()
}

fn first_text_block(content: &Value) -> String {
    content
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["text"].as_str())
        .find(|s| !s.is_empty())
        .unwrap_or("")
        .to_owned()
}

fn turn_id_compatible(a: Option<&str>, b: &str) -> bool {
    match a {
        Some(tid) if !tid.is_empty() && !b.is_empty() => tid == b,
        _ => true,
    }
}

fn is_tool_mirror_item_type(it: &str) -> bool {
    !it.is_empty()
        && !matches!(
            it,
            "UserMessage" | "AgentMessage" | "Reasoning" | "ContextCompaction" | "HookPrompt"
        )
}

fn resolve_delete_plan_for_file(
    path: &Path,
    target_offsets: &BTreeSet<u64>,
) -> Result<DeleteFilePlan> {
    let mut drop_offsets = target_offsets.clone();
    let mut clear_task_complete_offsets = BTreeSet::new();
    let mut claimed_mirrors: HashSet<u64> = HashSet::new();
    let mut expanded_targets = target_offsets.clone();

    for &off in target_offsets {
        let line = j::read_at(path, off)?;
        let Ok(v) = line.obj() else {
            continue;
        };
        if j::s(&v, "type") != "response_item" {
            continue;
        }
        let pl = &v["payload"];
        let pt = j::s(pl, "type");
        if matches!(pt, "custom_tool_call_output" | "function_call_output") {
            let call_id = j::s(pl, "call_id");
            if !call_id.is_empty() {
                let turn_id = response_turn_id(&v);
                let mut seen = 0usize;
                j::reverse_lines(File::open(path)?, Some(off), |pos, raw| {
                    if pos == 0 || seen >= MAX_MIRROR_LINE_WINDOW {
                        return Ok(false);
                    }
                    seen += 1;
                    let Ok(rv) = serde_json::from_slice::<Value>(raw) else {
                        return Ok(true);
                    };
                    let rtype = j::s(&rv, "type");
                    let rpl = &rv["payload"];
                    let rpt = j::s(rpl, "type");
                    if rtype == "turn_context"
                        || (rtype == "event_msg" && rpt == "task_started")
                        || (rtype == "response_item" && rpt == "message")
                    {
                        return Ok(false);
                    }
                    if rtype == "response_item"
                        && matches!(rpt, "custom_tool_call" | "function_call")
                        && j::s(rpl, "call_id") == call_id
                        && turn_id_compatible(
                            turn_id.as_deref(),
                            response_turn_id(&rv).as_deref().unwrap_or(""),
                        )
                    {
                        drop_offsets.insert(pos);
                        expanded_targets.insert(pos);
                        return Ok(false);
                    }
                    Ok(true)
                })?;
            }
        }
    }

    for &off in &expanded_targets {
        let line = j::read_at(path, off)?;
        let end_off = off + line.raw.len() as u64;
        let Ok(v) = line.obj() else {
            continue;
        };
        if j::s(&v, "type") != "response_item" {
            continue;
        }
        let pl = &v["payload"];
        let pt = j::s(pl, "type");
        let role = j::s(pl, "role");
        let id = j::s(pl, "id");
        let call_id = j::s(pl, "call_id");
        let turn_id = response_turn_id(&v);

        if pt == "message" && role == "assistant" {
            let text = join_text(&pl["content"]);
            let mut matched_agent_mirror = false;
            let mut seen = 0usize;
            j::reverse_lines(File::open(path)?, Some(off), |pos, raw| {
                if pos == 0 || seen >= MAX_MIRROR_LINE_WINDOW {
                    return Ok(false);
                }
                seen += 1;
                let Ok(rv) = serde_json::from_slice::<Value>(raw) else {
                    return Ok(true);
                };
                let rtype = j::s(&rv, "type");
                let rpl = &rv["payload"];
                let rpt = j::s(rpl, "type");
                if rtype == "turn_context"
                    || (rtype == "event_msg" && rpt == "task_started")
                    || (rtype == "response_item"
                        && rpt == "message"
                        && matches!(j::s(rpl, "role"), "assistant" | "user"))
                {
                    return Ok(false);
                }
                if rtype == "event_msg" && !claimed_mirrors.contains(&pos) {
                    if rpt == "item_completed" && j::s(&rpl["item"], "type") == "AgentMessage" {
                        let item = &rpl["item"];
                        let item_id = j::s(item, "id");
                        let id_conflict = !id.is_empty() && !item_id.is_empty() && item_id != id;
                        let id_hit = !id.is_empty() && item_id == id;
                        let text_hit = !id_conflict
                            && turn_id_compatible(turn_id.as_deref(), j::s(rpl, "turn_id"))
                            && !text.is_empty()
                            && mirror_item_text(item) == text;
                        if id_hit || text_hit {
                            drop_offsets.insert(pos);
                            claimed_mirrors.insert(pos);
                            matched_agent_mirror = true;
                            return Ok(false);
                        }
                    } else if rpt == "agent_message"
                        && !text.is_empty()
                        && j::s(rpl, "message") == text
                    {
                        drop_offsets.insert(pos);
                        claimed_mirrors.insert(pos);
                    }
                }
                Ok(true)
            })?;

            let mut src = File::open(path)?;
            src.seek(SeekFrom::Start(end_off))?;
            let mut reader = BufReader::with_capacity(64 * 1024, src);
            let mut raw = Vec::new();
            let mut cur = end_off;
            for _ in 0..MAX_MIRROR_LINE_WINDOW {
                raw.clear();
                let n = reader.read_until(b'\n', &mut raw)?;
                if n == 0 {
                    break;
                }
                let pos = cur;
                cur += n as u64;
                let Ok(fv) = serde_json::from_slice::<Value>(&raw) else {
                    continue;
                };
                let ftype = j::s(&fv, "type");
                let fpl = &fv["payload"];
                let fpt = j::s(fpl, "type");
                if ftype == "turn_context"
                    || (ftype == "event_msg" && fpt == "task_started")
                    || (ftype == "response_item"
                        && fpt == "message"
                        && matches!(j::s(fpl, "role"), "assistant" | "user"))
                {
                    break;
                }
                if ftype == "event_msg" {
                    if fpt == "item_completed"
                        && j::s(&fpl["item"], "type") == "AgentMessage"
                        && !matched_agent_mirror
                        && !claimed_mirrors.contains(&pos)
                    {
                        let item = &fpl["item"];
                        let item_id = j::s(item, "id");
                        let id_conflict = !id.is_empty() && !item_id.is_empty() && item_id != id;
                        let id_hit = !id.is_empty() && item_id == id;
                        let text_hit = !id_conflict
                            && turn_id_compatible(turn_id.as_deref(), j::s(fpl, "turn_id"))
                            && !text.is_empty()
                            && mirror_item_text(item) == text;
                        if id_hit || text_hit {
                            drop_offsets.insert(pos);
                            claimed_mirrors.insert(pos);
                            matched_agent_mirror = true;
                        }
                    } else if fpt == "agent_message"
                        && !claimed_mirrors.contains(&pos)
                        && !text.is_empty()
                        && j::s(fpl, "message") == text
                    {
                        drop_offsets.insert(pos);
                        claimed_mirrors.insert(pos);
                    } else if fpt == "task_complete"
                        && turn_id_compatible(turn_id.as_deref(), j::s(fpl, "turn_id"))
                        && !text.is_empty()
                        && j::s(fpl, "last_agent_message").trim() == text.trim()
                    {
                        clear_task_complete_offsets.insert(pos);
                    }
                }
            }
        } else if pt == "message" && role == "user" {
            let text = join_text(&pl["content"]);
            let first_txt = first_text_block(&pl["content"]);
            let match_user = |mpl: &Value, immediate: bool| -> (bool, bool) {
                let item = &mpl["item"];
                if !id.is_empty() && j::s(item, "id") == id {
                    return (true, false);
                }
                let mpl_turn = j::s(mpl, "turn_id");
                if !turn_id_compatible(turn_id.as_deref(), mpl_turn) {
                    return (false, false);
                }
                let mt = mirror_item_text(item);
                let text_hit = !mt.is_empty()
                    && (mt == text
                        || (!first_txt.is_empty() && mt == first_txt)
                        || text.starts_with(&mt));
                if text_hit {
                    return (true, false);
                }
                let turn_fallback = (turn_id.is_some() && !mpl_turn.is_empty()) || immediate;
                (false, turn_fallback)
            };

            let mut matched_user_mirror = false;
            let mut turn_fallback_pos: Option<u64> = None;
            let mut src = File::open(path)?;
            src.seek(SeekFrom::Start(end_off))?;
            let mut reader = BufReader::with_capacity(64 * 1024, src);
            let mut raw = Vec::new();
            let mut cur = end_off;
            for step in 0..MAX_MIRROR_LINE_WINDOW {
                raw.clear();
                let n = reader.read_until(b'\n', &mut raw)?;
                if n == 0 {
                    break;
                }
                let pos = cur;
                cur += n as u64;
                let Ok(fv) = serde_json::from_slice::<Value>(&raw) else {
                    continue;
                };
                let ftype = j::s(&fv, "type");
                let fpl = &fv["payload"];
                let fpt = j::s(fpl, "type");
                if (ftype == "event_msg" && fpt == "task_started")
                    || (ftype == "response_item" && fpt == "message" && j::s(fpl, "role") == "user")
                {
                    break;
                }
                if ftype == "event_msg" && !claimed_mirrors.contains(&pos) {
                    if fpt == "item_completed" && j::s(&fpl["item"], "type") == "UserMessage" {
                        if !matched_user_mirror {
                            let (exact, fallback) = match_user(fpl, step == 0);
                            if exact {
                                drop_offsets.insert(pos);
                                claimed_mirrors.insert(pos);
                                matched_user_mirror = true;
                            } else if fallback && turn_fallback_pos.is_none() {
                                turn_fallback_pos = Some(pos);
                            }
                        }
                    } else if fpt == "user_message"
                        && !text.is_empty()
                        && j::s(fpl, "message") == text
                    {
                        drop_offsets.insert(pos);
                        claimed_mirrors.insert(pos);
                    }
                }
            }
            if !matched_user_mirror {
                if let Some(pos) = turn_fallback_pos {
                    drop_offsets.insert(pos);
                    claimed_mirrors.insert(pos);
                    matched_user_mirror = true;
                }
            }
            if !matched_user_mirror {
                let mut back_fallback_pos: Option<u64> = None;
                let mut seen = 0usize;
                j::reverse_lines(File::open(path)?, Some(off), |pos, raw| {
                    if pos == 0 || seen >= MAX_MIRROR_LINE_WINDOW {
                        return Ok(false);
                    }
                    let immediate = seen == 0;
                    seen += 1;
                    let Ok(rv) = serde_json::from_slice::<Value>(raw) else {
                        return Ok(true);
                    };
                    let rtype = j::s(&rv, "type");
                    let rpl = &rv["payload"];
                    let rpt = j::s(rpl, "type");
                    if (rtype == "event_msg" && rpt == "task_started")
                        || (rtype == "response_item"
                            && rpt == "message"
                            && matches!(j::s(rpl, "role"), "user" | "assistant"))
                    {
                        return Ok(false);
                    }
                    if rtype == "event_msg" && !claimed_mirrors.contains(&pos) {
                        if rpt == "item_completed" && j::s(&rpl["item"], "type") == "UserMessage" {
                            let (exact, fallback) = match_user(rpl, immediate);
                            if exact {
                                drop_offsets.insert(pos);
                                claimed_mirrors.insert(pos);
                                matched_user_mirror = true;
                                return Ok(false);
                            } else if fallback && back_fallback_pos.is_none() {
                                back_fallback_pos = Some(pos);
                            }
                        } else if rpt == "user_message"
                            && !text.is_empty()
                            && j::s(rpl, "message") == text
                        {
                            drop_offsets.insert(pos);
                            claimed_mirrors.insert(pos);
                        }
                    }
                    Ok(true)
                })?;
                if !matched_user_mirror {
                    if let Some(pos) = back_fallback_pos {
                        drop_offsets.insert(pos);
                        claimed_mirrors.insert(pos);
                    }
                }
            }
        } else if pt == "reasoning" {
            if !id.is_empty() {
                let mut matched = false;
                let mut seen = 0usize;
                j::reverse_lines(File::open(path)?, Some(off), |pos, raw| {
                    if pos == 0 || seen >= MAX_MIRROR_LINE_WINDOW {
                        return Ok(false);
                    }
                    seen += 1;
                    let Ok(rv) = serde_json::from_slice::<Value>(raw) else {
                        return Ok(true);
                    };
                    let rtype = j::s(&rv, "type");
                    let rpl = &rv["payload"];
                    let rpt = j::s(rpl, "type");
                    if rtype == "turn_context"
                        || (rtype == "event_msg" && rpt == "task_started")
                        || (rtype == "response_item" && matches!(rpt, "reasoning" | "message"))
                    {
                        return Ok(false);
                    }
                    if rtype == "event_msg"
                        && rpt == "item_completed"
                        && j::s(&rpl["item"], "type") == "Reasoning"
                        && j::s(&rpl["item"], "id") == id
                        && !claimed_mirrors.contains(&pos)
                    {
                        drop_offsets.insert(pos);
                        claimed_mirrors.insert(pos);
                        matched = true;
                        return Ok(false);
                    }
                    Ok(true)
                })?;
                if !matched {
                    let mut src = File::open(path)?;
                    src.seek(SeekFrom::Start(end_off))?;
                    let mut reader = BufReader::with_capacity(64 * 1024, src);
                    let mut raw = Vec::new();
                    let mut cur = end_off;
                    for _ in 0..MAX_MIRROR_LINE_WINDOW {
                        raw.clear();
                        let n = reader.read_until(b'\n', &mut raw)?;
                        if n == 0 {
                            break;
                        }
                        let pos = cur;
                        cur += n as u64;
                        let Ok(fv) = serde_json::from_slice::<Value>(&raw) else {
                            continue;
                        };
                        let ftype = j::s(&fv, "type");
                        let fpl = &fv["payload"];
                        let fpt = j::s(fpl, "type");
                        if ftype == "turn_context"
                            || (ftype == "event_msg" && fpt == "task_started")
                            || (ftype == "response_item" && matches!(fpt, "reasoning" | "message"))
                        {
                            break;
                        }
                        if ftype == "event_msg"
                            && fpt == "item_completed"
                            && j::s(&fpl["item"], "type") == "Reasoning"
                            && j::s(&fpl["item"], "id") == id
                            && !claimed_mirrors.contains(&pos)
                        {
                            drop_offsets.insert(pos);
                            claimed_mirrors.insert(pos);
                            break;
                        }
                    }
                }
            }
        } else if matches!(pt, "custom_tool_call" | "function_call") {
            let mut src = File::open(path)?;
            src.seek(SeekFrom::Start(end_off))?;
            let mut reader = BufReader::with_capacity(64 * 1024, src);
            let mut raw = Vec::new();
            let mut cur = end_off;
            let mut fallback_mirrors: Vec<(u64, String)> = Vec::new();
            let mut sibling_call_ids: HashSet<String> = HashSet::new();
            let mut saw_sibling_tool = false;
            let mut matched_exact = false;
            let mut found_output = false;
            for _ in 0..MAX_MIRROR_LINE_WINDOW {
                raw.clear();
                let n = reader.read_until(b'\n', &mut raw)?;
                if n == 0 {
                    break;
                }
                let pos = cur;
                cur += n as u64;
                let Ok(fv) = serde_json::from_slice::<Value>(&raw) else {
                    continue;
                };
                let ftype = j::s(&fv, "type");
                let fpl = &fv["payload"];
                let fpt = j::s(fpl, "type");
                if ftype == "turn_context"
                    || (ftype == "event_msg" && matches!(fpt, "task_started" | "task_complete"))
                    || (ftype == "response_item" && fpt == "message")
                {
                    break;
                }
                if found_output {
                    if ftype == "token_usage_record"
                        || (ftype == "event_msg" && fpt == "token_count")
                    {
                        continue;
                    }
                    if ftype == "event_msg"
                        && fpt == "item_completed"
                        && turn_id_compatible(turn_id.as_deref(), j::s(fpl, "turn_id"))
                        && !claimed_mirrors.contains(&pos)
                    {
                        let item_type = j::s(&fpl["item"], "type");
                        let item_id = j::s(&fpl["item"], "id");
                        if !call_id.is_empty() && item_id == call_id {
                            drop_offsets.insert(pos);
                            claimed_mirrors.insert(pos);
                            matched_exact = true;
                            continue;
                        }
                        if is_tool_mirror_item_type(item_type)
                            && !saw_sibling_tool
                            && (item_id.is_empty() || !sibling_call_ids.contains(item_id))
                        {
                            fallback_mirrors.push((pos, item_id.to_owned()));
                            continue;
                        }
                    }
                    break;
                }
                if ftype == "response_item" && matches!(fpt, "custom_tool_call" | "function_call") {
                    let fturn = response_turn_id(&fv);
                    if !turn_id_compatible(turn_id.as_deref(), fturn.as_deref().unwrap_or("")) {
                        break;
                    }
                    saw_sibling_tool = true;
                    let sib_cid = j::s(fpl, "call_id");
                    if !sib_cid.is_empty() && sib_cid != call_id {
                        sibling_call_ids.insert(sib_cid.to_owned());
                    }
                    if call_id.is_empty() {
                        break;
                    }
                    continue;
                }
                if ftype == "event_msg"
                    && fpt == "item_completed"
                    && turn_id_compatible(turn_id.as_deref(), j::s(fpl, "turn_id"))
                    && !claimed_mirrors.contains(&pos)
                {
                    let item_type = j::s(&fpl["item"], "type");
                    let item_id = j::s(&fpl["item"], "id");
                    if !call_id.is_empty() && item_id == call_id {
                        drop_offsets.insert(pos);
                        claimed_mirrors.insert(pos);
                        matched_exact = true;
                        continue;
                    }
                    if is_tool_mirror_item_type(item_type)
                        && !saw_sibling_tool
                        && (item_id.is_empty() || !sibling_call_ids.contains(item_id))
                    {
                        fallback_mirrors.push((pos, item_id.to_owned()));
                    }
                } else if ftype == "response_item"
                    && matches!(fpt, "custom_tool_call_output" | "function_call_output")
                {
                    let out_cid = j::s(fpl, "call_id");
                    if !out_cid.is_empty() && out_cid != call_id {
                        sibling_call_ids.insert(out_cid.to_owned());
                    }
                    if !call_id.is_empty() && out_cid == call_id {
                        drop_offsets.insert(pos);
                        found_output = true;
                        if saw_sibling_tool {
                            break;
                        }
                    } else if call_id.is_empty() {
                        break;
                    }
                }
            }
            if !matched_exact && !call_id.is_empty() {
                let mut seen = 0usize;
                j::reverse_lines(File::open(path)?, Some(off), |pos, raw| {
                    if pos == 0 || seen >= MAX_MIRROR_LINE_WINDOW {
                        return Ok(false);
                    }
                    seen += 1;
                    let Ok(rv) = serde_json::from_slice::<Value>(raw) else {
                        return Ok(true);
                    };
                    let rtype = j::s(&rv, "type");
                    let rpl = &rv["payload"];
                    let rpt = j::s(rpl, "type");
                    if rtype == "turn_context"
                        || (rtype == "event_msg" && matches!(rpt, "task_started" | "task_complete"))
                        || (rtype == "response_item" && rpt == "message")
                    {
                        return Ok(false);
                    }
                    if rtype == "event_msg"
                        && rpt == "item_completed"
                        && turn_id_compatible(turn_id.as_deref(), j::s(rpl, "turn_id"))
                        && j::s(&rpl["item"], "id") == call_id
                        && !claimed_mirrors.contains(&pos)
                    {
                        drop_offsets.insert(pos);
                        claimed_mirrors.insert(pos);
                        matched_exact = true;
                        return Ok(false);
                    }
                    Ok(true)
                })?;
            }
            if !matched_exact && !saw_sibling_tool {
                for (pos, item_id) in fallback_mirrors {
                    if item_id.is_empty() || !sibling_call_ids.contains(&item_id) {
                        drop_offsets.insert(pos);
                        claimed_mirrors.insert(pos);
                    }
                }
            }
        }
    }

    drop_offsets.remove(&0);
    clear_task_complete_offsets.remove(&0);
    Ok(DeleteFilePlan {
        drop_offsets,
        clear_task_complete_offsets,
    })
}

impl Provider for CodexProvider {
    fn paths(&self) -> &ProviderPaths {
        &self.paths
    }
    fn visit_entries(&self, cid: &str, f: &mut dyn FnMut(EntryRef<'_>) -> bool) -> Result<()> {
        self.visit_lines(cid, &mut |fi, offset, raw, _| {
            codex_emit_entry(raw, fi, offset, f)
        })
    }
    fn visit_entries_hinted(
        &self,
        cid: &str,
        hint: &SearchHint<'_>,
        f: &mut dyn FnMut(EntryRef<'_>) -> bool,
    ) -> Result<()> {
        let active = !CODEX_FIXED_LABELS.iter().any(|l| (hint.text_may_match)(l));
        self.visit_lines(cid, &mut |fi, offset, raw, class| {
            if active
                && matches!(class, CodexVisitClass::Response | CodexVisitClass::Tool)
                && !(hint.raw_may_match)(raw)
            {
                return true;
            }
            codex_emit_entry(raw, fi, offset, f)
        })
    }
    fn visit_entry_sizes(&self, cid: &str, f: &mut dyn FnMut(EntrySize<'_>) -> bool) -> Result<()> {
        self.visit_lines(cid, &mut |fi, offset, raw, class| {
            if matches!(class, CodexVisitClass::Response | CodexVisitClass::Tool) {
                if let Some((kind, subtype, label, bytes)) = codex_fast_entry_size(raw) {
                    let key = format!("{fi}:b{offset}");
                    return f(EntrySize {
                        key: &key,
                        kind,
                        subtype,
                        label: label.as_ref(),
                        bytes,
                        text: None,
                    });
                }
            }
            if class == CodexVisitClass::Tool {
                if let Some((fallback_label, name, bytes)) = codex_tool_size(raw) {
                    let key = format!("{fi}:b{offset}");
                    let label = name.as_deref().unwrap_or(fallback_label);
                    let subtype = if label == "reasoning" {
                        "thinking"
                    } else {
                        "tool"
                    };
                    return f(EntrySize {
                        key: &key,
                        kind: "tool",
                        subtype,
                        label,
                        bytes,
                        text: None,
                    });
                }
            }
            codex_emit_entry(raw, fi, offset, &mut |e| {
                f(EntrySize {
                    key: e.key,
                    kind: e.kind,
                    subtype: e.subtype,
                    label: e.label,
                    bytes: e.text.len(),
                    text: Some(e.text),
                })
            })
        })
    }
    fn read_entry_text(&self, cid: &str, key: &str) -> Result<Option<String>> {
        let files = self.files(cid)?;
        let Some((fi, pos)) = key.split_once(':') else {
            return Ok(None);
        };
        let Ok(fi) = fi.parse::<usize>() else {
            return Ok(None);
        };
        let Some(path) = files.get(fi) else {
            return Ok(None);
        };
        let resolved = self.resolve_readable(path)?;
        let plain_path = &resolved.plain;
        let offset = if let Some(byte) = pos.strip_prefix('b') {
            byte.parse::<u64>()?
        } else {
            let count = pos.parse::<usize>()?;
            let mut f = BufReader::with_capacity(64 * 1024, File::open(plain_path)?);
            let mut off = 0u64;
            let mut raw = Vec::new();
            for _ in 0..count {
                raw.clear();
                let n = f.read_until(b'\n', &mut raw)?;
                if n == 0 {
                    return Ok(None);
                }
                off += n as u64;
            }
            off
        };
        let row = j::read_at(plain_path, offset)?.obj()?;
        if let Some(mut it) = history_item(&row, fi, &format!("b{offset}")) {
            if let Some(Value::String(text)) = it.as_object_mut().and_then(|m| m.remove("text")) {
                return Ok(Some(text));
            }
        }
        Ok(None)
    }
    fn probe_lock(&self, cid: Option<&str>) -> Result<Option<String>> {
        if let Some(cid) = cid {
            let files = self.files(cid)?;
            return self.probe_lock_files(Some(&files));
        }
        self.probe_lock_files(None)
    }
    fn content_signature(&self, cid: &str) -> Option<String> {
        let files = self.files(cid).ok()?;
        if files.is_empty() {
            return None;
        }
        if files.len() == 1 {
            return j::content_signature(&files[0]);
        }
        let sigs: Vec<String> = files
            .iter()
            .filter_map(|p| j::content_signature(p))
            .collect();
        (!sigs.is_empty()).then(|| sigs.join("|"))
    }
    fn after_external_import(&self, _cid: &str, _ctx: &OpContext) -> Result<()> {
        self.invalidate_paths(None);
        Ok(())
    }
    fn call(&self, op: &str, data: &Value, ctx: &OpContext) -> Result<Value> {
        match op {
            "state" => {
                let running = self.running();
                let avail = self.sessions().is_dir();
                let note = if !avail {
                    format!("Каталог сессий не найден: {}", self.sessions().display())
                } else if self.test_mode() {
                    "ТЕСТ-РЕЖИМ: изменения пишутся в песочницу.".into()
                } else if !running.is_empty() {
                    format!("Запущено: {}. Закройте тред в Codex перед правкой и откройте заново после.",running.join(", "))
                } else {
                    "Готов к потоковой правке и обрезке однофайловых тредов с проверкой контрольных сумм.".into()
                };
                Ok(
                    json!({"id":"codex","name":"Codex","short":"CX","available":avail,"writable":avail,"blocked":false,"running":running,"test":self.test_mode(),"appdata":self.paths.root,"backups_root":self.paths.backup_root,"note":note}),
                )
            }
            "convs" => {
                if data["refresh"].as_bool().unwrap_or(false) {
                    self.invalidate_paths(None);
                }
                Ok(json!(self.list()?))
            }
            "entries" => self.entries(data),
            "edit_preview" => self.edit_preview(data),
            "preview_cut" => self.preview_cut(data),
            "preview_slim" => self.preview_slim(data),
            "apply_slim" => self.apply_slim(data, ctx),
            "apply_edit" | "apply_cut" => self.mutate(op, data, ctx),
            "delete_single" => self.delete_keys(data, ctx, false),
            "delete_batch" => self.delete_keys(data, ctx, true),
            "delete_conv" => self.delete_conv(data, ctx),
            "backups" => self.backups(data),
            "backup_entries" => self.backup_entries(data),
            "restore" => self.restore(data, ctx),
            "unlock_chat" => self.lock_operation(data, ctx, true),
            "lock_chat" => self.lock_operation(data, ctx, false),
            "export_chat" => self.export(data),
            _ => bail!("Неизвестная операция Codex: {op}"),
        }
    }
}
fn last_uuid_in_str(s: &str) -> Option<&str> {
    let b = s.as_bytes();
    if b.len() < 36 {
        return None;
    }
    let is_hex = |c: u8| matches!(c, b'0'..=b'9' | b'a'..=b'f');
    let mut i = b.len() - 36;
    loop {
        if b[i + 8] == b'-'
            && b[i + 13] == b'-'
            && b[i + 18] == b'-'
            && b[i + 23] == b'-'
            && b[i..i + 8].iter().all(|&c| is_hex(c))
            && b[i + 9..i + 13].iter().all(|&c| is_hex(c))
            && b[i + 14..i + 18].iter().all(|&c| is_hex(c))
            && b[i + 19..i + 23].iter().all(|&c| is_hex(c))
            && b[i + 24..i + 36].iter().all(|&c| is_hex(c))
        {
            return Some(&s[i..i + 36]);
        }
        if i == 0 {
            break;
        }
        i -= 1;
    }
    None
}

struct IsSubagentSource(bool);

impl<'de> serde::Deserialize<'de> for IsSubagentSource {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = IsSubagentSource;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("source")
            }
            fn visit_str<E: serde::de::Error>(
                self,
                v: &str,
            ) -> std::result::Result<IsSubagentSource, E> {
                Ok(IsSubagentSource(v == "subagent"))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<IsSubagentSource, A::Error> {
                let mut sub = false;
                while let Some(k) = map.next_key::<Cow<'de, str>>()? {
                    if k == "subagent" {
                        sub = true;
                    }
                    let _ = map.next_value::<serde::de::IgnoredAny>()?;
                }
                Ok(IsSubagentSource(sub))
            }
            fn visit_unit<E: serde::de::Error>(self) -> std::result::Result<IsSubagentSource, E> {
                Ok(IsSubagentSource(false))
            }
            fn visit_none<E: serde::de::Error>(self) -> std::result::Result<IsSubagentSource, E> {
                Ok(IsSubagentSource(false))
            }
            fn visit_bool<E: serde::de::Error>(
                self,
                _: bool,
            ) -> std::result::Result<IsSubagentSource, E> {
                Ok(IsSubagentSource(false))
            }
            fn visit_i64<E: serde::de::Error>(
                self,
                _: i64,
            ) -> std::result::Result<IsSubagentSource, E> {
                Ok(IsSubagentSource(false))
            }
            fn visit_u64<E: serde::de::Error>(
                self,
                _: u64,
            ) -> std::result::Result<IsSubagentSource, E> {
                Ok(IsSubagentSource(false))
            }
            fn visit_f64<E: serde::de::Error>(
                self,
                _: f64,
            ) -> std::result::Result<IsSubagentSource, E> {
                Ok(IsSubagentSource(false))
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> std::result::Result<IsSubagentSource, A::Error> {
                while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
                Ok(IsSubagentSource(false))
            }
        }
        d.deserialize_any(V)
    }
}

#[derive(serde::Deserialize)]
struct CodexMetaPayload<'a> {
    #[serde(default)]
    source: Option<IsSubagentSource>,
    #[serde(default, borrow)]
    session_id: Option<Cow<'a, str>>,
    #[serde(default, borrow)]
    parent_thread_id: Option<Cow<'a, str>>,
    #[serde(default, borrow)]
    id: Option<Cow<'a, str>>,
}

#[derive(serde::Deserialize)]
struct CodexMetaLine<'a> {
    #[serde(default, borrow)]
    timestamp: Option<Cow<'a, str>>,
    #[serde(default, borrow)]
    payload: Option<CodexMetaPayload<'a>>,
}

fn raw_source_is_subagent(raw: &[u8], v: usize) -> Option<(usize, bool)> {
    match *raw.get(v)? {
        b'"' => {
            let (end, s) = j::raw_plain_str_with_end(raw, v)?;
            Some((end, s == b"subagent"))
        }
        b'{' => {
            let mut obj = j::RawObject::at(raw, v)?;
            let mut sub = false;
            while let Some((k, kv)) = obj.next_field()? {
                if k == b"subagent" {
                    sub = true;
                }
                obj.skip(kv)?;
            }
            Some((obj.end_pos(), sub))
        }
        b'n' | b't' | b'f' => {
            let end = j::raw_skip_value(raw, v)?;
            match &raw[v..end] {
                b"null" | b"true" | b"false" => Some((end, false)),
                _ => None,
            }
        }
        _ => None,
    }
}

fn raw_meta_str(raw: &[u8], v: usize) -> Option<(usize, Option<String>)> {
    match *raw.get(v)? {
        b'"' => {
            let (end, s) = j::raw_plain_str_with_end(raw, v)?;
            Some((end, Some(std::str::from_utf8(s).ok()?.to_owned())))
        }
        b'n' => {
            let end = j::raw_skip_value(raw, v)?;
            (&raw[v..end] == b"null").then_some((end, None))
        }
        _ => None,
    }
}

fn raw_file_meta(raw: &[u8]) -> Option<(String, String)> {
    let mut top = j::RawObject::at(raw, 0)?;
    let mut timestamp: Option<String> = None;
    let mut has_payload = false;
    let mut is_subagent = false;
    let mut session_id: Option<String> = None;
    let mut parent_thread_id: Option<String> = None;
    let mut id: Option<String> = None;
    while let Some((key, v)) = top.next_field()? {
        match key {
            b"timestamp" => {
                let (end, val) = raw_meta_str(raw, v)?;
                timestamp = val;
                top.set_pos(end);
            }
            b"payload" => match *raw.get(v)? {
                b'n' => {
                    let end = j::raw_skip_value(raw, v)?;
                    if &raw[v..end] != b"null" {
                        return None;
                    }
                    has_payload = false;
                    top.set_pos(end);
                }
                b'{' => {
                    has_payload = true;
                    is_subagent = false;
                    session_id = None;
                    parent_thread_id = None;
                    id = None;
                    let mut pl = j::RawObject::at(raw, v)?;
                    while let Some((pk, pv)) = pl.next_field()? {
                        match pk {
                            b"source" => {
                                let (end, sub) = raw_source_is_subagent(raw, pv)?;
                                is_subagent = sub;
                                pl.set_pos(end);
                            }
                            b"session_id" => {
                                let (end, val) = raw_meta_str(raw, pv)?;
                                session_id = val;
                                pl.set_pos(end);
                            }
                            b"parent_thread_id" => {
                                let (end, val) = raw_meta_str(raw, pv)?;
                                parent_thread_id = val;
                                pl.set_pos(end);
                            }
                            b"id" => {
                                let (end, val) = raw_meta_str(raw, pv)?;
                                id = val;
                                pl.set_pos(end);
                            }
                            _ => {
                                pl.skip(pv)?;
                            }
                        }
                    }
                    top.set_pos(pl.end_pos());
                }
                _ => return None,
            },
            _ => {
                top.skip(v)?;
            }
        }
    }
    if j::raw_ws(raw, top.end_pos()) != raw.len() {
        return None;
    }
    let ts = timestamp.unwrap_or_default();
    if !has_payload || is_subagent {
        return Some((String::new(), ts));
    }
    let chosen = session_id
        .as_deref()
        .filter(|s| !s.is_empty())
        .or_else(|| parent_thread_id.as_deref().filter(|s| !s.is_empty()))
        .or_else(|| id.as_deref().filter(|s| !s.is_empty()))
        .unwrap_or("");
    Some((chosen.into(), ts))
}

fn file_meta(path: &Path) -> Result<(String, String)> {
    let mut first = Vec::new();
    open_rollout_reader(path, 16 * 1024)?.read_until(b'\n', &mut first)?;
    if let Some(meta) = raw_file_meta(&first) {
        return Ok(meta);
    }
    let v: CodexMetaLine = serde_json::from_slice(&first)?;
    let ts = v.timestamp.unwrap_or_default().into_owned();
    let Some(pl) = v.payload else {
        return Ok((String::new(), ts));
    };
    if pl.source.is_some_and(|s| s.0) {
        return Ok((String::new(), ts));
    }
    let id = pl
        .session_id
        .as_deref()
        .filter(|s| !s.is_empty())
        .or_else(|| pl.parent_thread_id.as_deref().filter(|s| !s.is_empty()))
        .or_else(|| pl.id.as_deref().filter(|s| !s.is_empty()))
        .unwrap_or("");
    Ok((id.into(), ts))
}

fn join_text(content: &Value) -> String {
    content
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["text"].as_str())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}
fn output_text(v: &Value) -> String {
    if v.is_array() {
        let joined = join_text(v);
        if !joined.is_empty() {
            return joined;
        }
    }
    j::text(v)
}

fn local_reasoning(pl: &Value) -> bool {
    j::s(pl, "type") == "item_completed"
        && pl["k1tty_thinking"] == true
        && j::s(&pl["item"], "type") == "Reasoning"
}
fn local_reasoning_text(pl: &Value) -> String {
    pl["item"]["summary_text"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn auto_injected(text: &str) -> bool {
    let t = text.trim_start();
    ["<environment_context", "<app-context", "<user_instructions"]
        .iter()
        .any(|p| t.starts_with(p))
}
fn session_meta_instructions(pl: &Value) -> String {
    let bi = &pl["base_instructions"];
    if let Some(s) = bi.as_str() {
        s.to_owned()
    } else if let Some(s) = bi.get("text").and_then(Value::as_str) {
        s.to_owned()
    } else {
        String::new()
    }
}
fn compacted_summary_text(pl: &Value) -> String {
    let msg = j::s(pl, "message");
    if !msg.trim().is_empty() {
        return msg.to_owned();
    }
    let Some(arr) = pl["replacement_history"].as_array() else {
        return String::new();
    };
    if arr.is_empty() {
        return String::new();
    }
    let mut parts = Vec::new();
    for item in arr {
        let itype = j::s(item, "type");
        if itype == "message" {
            let role = j::s(item, "role");
            let txt = join_text(&item["content"]);
            if !txt.trim().is_empty() {
                parts.push(format!("[{role}]\n{txt}"));
            }
        } else if !itype.is_empty() {
            parts.push(format!("[{itype}] {}", j::text(item)));
        }
    }
    if parts.is_empty() {
        format!("Compacted history ({} items)", arr.len())
    } else {
        parts.join("\n\n")
    }
}
pub fn history_item(v: &Value, fi: usize, position: &str) -> Option<Value> {
    let typ = j::s(v, "type");
    let pl = &v["payload"];
    let pt = j::s(pl, "type");
    let out = json!({"key":format!("{fi}:{position}"),"ts":v.get("timestamp").cloned().unwrap_or(json!("")),"fi":fi,"line":position});
    let extra = if typ == "session_meta" {
        let txt = session_meta_instructions(pl);
        if txt.trim().is_empty() {
            return None;
        }
        json!({"kind":"system","subtype":"instructions","label":"Системный промпт (base_instructions)","text":txt})
    } else if typ == "compacted" {
        let txt = compacted_summary_text(pl);
        if txt.trim().is_empty() {
            return None;
        }
        json!({"kind":"system","subtype":"compact","label":"Компакция (Codex)","text":txt})
    } else if typ == "event_msg" {
        match pt {
            "task_complete" if !pl["error"].is_null() && pl["error"] != false => {
                let e = &pl["error"];
                let message = if e.is_object() {
                    e["message"].clone()
                } else {
                    e.clone()
                };
                let code = e
                    .get("codex_error_info")
                    .or_else(|| e.get("codexErrorInfo"))
                    .cloned()
                    .unwrap_or(json!("error"));
                let meta = describe_error(&code, &message);
                json!({"kind":"error","subtype":"codex_error","label":meta["category"],"code":meta["code"],"text":meta["message"],"turn_id":pl["turn_id"]})
            }
            "turn_aborted" => {
                let reason = pl
                    .get("reason")
                    .and_then(Value::as_str)
                    .unwrap_or("interrupted");
                json!({"kind":"system","subtype":"aborted","label":"Ход прерван","text":if reason=="interrupted"{"Генерация прервана пользователем"}else{reason},"turn_id":pl["turn_id"]})
            }
            "item_completed" if local_reasoning(pl) => {
                json!({"kind":"tool","label":"reasoning","text":local_reasoning_text(pl)})
            }
            _ => return None,
        }
    } else if typ == "response_item" {
        match pt {
            "message" => {
                let role = j::s(pl, "role");
                let txt = join_text(&pl["content"]);
                let kind = match role {
                    "user" if !auto_injected(&txt) => "user",
                    "assistant" => "assistant",
                    _ => "system",
                };
                json!({"kind":kind,"text":txt,"id":pl["id"],"role":role})
            }
            "reasoning" => {
                json!({"kind":"tool","label":"reasoning","text":join_text(&pl["summary"])})
            }
            "custom_tool_call" | "function_call" => {
                json!({"kind":"tool","label":if j::s(pl,"name").is_empty(){pt}else{j::s(pl,"name")},"text":j::text(pl.get("input").unwrap_or(&pl["arguments"]))})
            }
            "custom_tool_call_output" | "function_call_output" => {
                json!({"kind":"tool","label":"вывод","text":output_text(&pl["output"]),"status":pl["status"]})
            }
            "configuration_update" => {
                let mut obj = pl.as_object().cloned().unwrap_or_default();
                obj.remove("type");
                if obj.is_empty() {
                    return None;
                }
                let txt = serde_json::to_string_pretty(&Value::Object(obj))
                    .unwrap_or_else(|_| j::text(pl));
                json!({"kind":"system","subtype":"config","label":"Настройки модели","text":txt})
            }
            _ => return None,
        }
    } else {
        return None;
    };
    if let (Value::Object(mut out_map), Value::Object(extra_map)) = (out, extra) {
        out_map.extend(extra_map);
        Some(Value::Object(out_map))
    } else {
        None
    }
}
fn entry(it: Value, writable: bool) -> Value {
    let mut map = match it {
        Value::Object(m) => m,
        _ => return Value::Null,
    };
    let k = map
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let raw_subtype = map.remove("subtype");
    let raw_label = map.remove("label");
    let non_editable = matches!(
        raw_subtype.as_ref().and_then(Value::as_str),
        Some("aborted" | "compact" | "config")
    );
    let mut actions = Vec::new();
    let is_session_meta = raw_subtype.as_ref().and_then(Value::as_str) == Some("instructions")
        || map.get("line").and_then(Value::as_str) == Some("b0");
    if writable {
        if matches!(k.as_str(), "user" | "assistant" | "system" | "tool") && !non_editable {
            actions.push("edit");
        }
        if !is_session_meta {
            actions.push("del_single");
        }
        if k == "user" {
            actions.push("cut_head");
        }
        actions.push("cut_tail");
    }
    let raw_label_str = raw_label.as_ref().and_then(Value::as_str).unwrap_or("");
    let label = if matches!(k.as_str(), "tool" | "error" | "system") && !raw_label_str.is_empty() {
        raw_label_str.to_owned()
    } else {
        j::label(&k, "Codex")
    };
    let subtype = if raw_label_str == "reasoning" {
        Value::String("thinking".into())
    } else if let Some(s) = raw_subtype.as_ref().and_then(Value::as_str) {
        Value::String(s.to_owned())
    } else {
        Value::String(k.clone())
    };
    let mut out = serde_json::Map::with_capacity(11);
    out.insert("key".into(), map.remove("key").unwrap_or(Value::Null));
    out.insert("kind".into(), Value::String(k));
    out.insert("subtype".into(), subtype);
    out.insert("label".into(), Value::String(label));
    out.insert(
        "text".into(),
        map.remove("text").unwrap_or_else(|| json!("")),
    );
    out.insert("ts".into(), map.remove("ts").unwrap_or(Value::Null));
    out.insert("tool".into(), raw_label.unwrap_or(Value::Null));
    out.insert("code".into(), map.remove("code").unwrap_or(Value::Null));
    out.insert("status".into(), map.remove("status").unwrap_or(Value::Null));
    out.insert("in_db".into(), Value::Bool(true));
    out.insert("actions".into(), json!(actions));
    Value::Object(out)
}
#[derive(serde::Deserialize)]
struct CodexPayloadProbe<'a> {
    #[serde(rename = "type", borrow)]
    typ: Option<Cow<'a, str>>,
    #[serde(borrow)]
    role: Option<Cow<'a, str>>,
}
#[derive(serde::Deserialize)]
struct CodexKindProbe<'a> {
    #[serde(rename = "type", borrow)]
    typ: Option<Cow<'a, str>>,
    payload: Option<CodexPayloadProbe<'a>>,
}
const BLOCK_HEAD_SIZE: usize = 16 * 1024;

fn detect_block_in_tail(mut f: File) -> Result<Option<Value>> {
    let mut pos = f.metadata()?.len();
    const CHUNK: usize = 128 * 1024;
    let mut buf = vec![0u8; CHUNK];
    let mut head = Vec::<u8>::new();
    let mut head_tmp = Vec::<u8>::new();
    let mut scratch = Vec::<u8>::new();
    let mut pending_end: Option<u64> = None;
    let mut seen = 0usize;
    let prepend = |head: &mut Vec<u8>, front: &[u8], tmp: &mut Vec<u8>| {
        let take = front.len().min(BLOCK_HEAD_SIZE);
        tmp.clear();
        tmp.extend_from_slice(&front[..take]);
        let rest = BLOCK_HEAD_SIZE - take;
        tmp.extend_from_slice(&head[..head.len().min(rest)]);
        std::mem::swap(head, tmp);
    };
    let parse_task_complete = |raw: &[u8]| -> Option<Option<Value>> {
        if !contains_bytes(raw, b"\"task_complete\"") {
            return None;
        }
        let Ok(v) = serde_json::from_slice::<Value>(raw) else {
            return None;
        };
        let pl = &v["payload"];
        if j::s(pl, "type") != "task_complete" {
            return None;
        }
        if !pl["error"].is_null() && pl["error"] != false {
            let e = &pl["error"];
            let code = e
                .get("codex_error_info")
                .or_else(|| e.get("codexErrorInfo"))
                .cloned()
                .unwrap_or(json!("error"));
            let msg = if e.is_object() {
                e["message"].clone()
            } else {
                e.clone()
            };
            let mut d = describe_error(&code, &msg);
            d["is_blocked"] = json!(true);
            d["turn_id"] = pl["turn_id"].clone();
            d["status"] = json!("failed");
            Some(Some(d))
        } else {
            Some(None)
        }
    };
    while pos > 0 {
        let n = pos.min(CHUNK as u64) as usize;
        pos -= n as u64;
        f.seek(SeekFrom::Start(pos))?;
        f.read_exact(&mut buf[..n])?;
        let mut e = n;
        loop {
            let chunk = &buf[..n];
            if let Some(nl) = chunk[..e].iter().rposition(|&c| c == b'\n') {
                let start = pos + nl as u64 + 1;
                if let Some(line_end) = pending_end.take() {
                    if seen >= 40 {
                        return Ok(None);
                    }
                    let tail_len = e - (nl + 1);
                    prepend(&mut head, &chunk[nl + 1..e], &mut head_tmp);
                    let total = line_end - start;
                    let mut probe: &[u8] = &head;
                    if total as usize == probe.len() && probe.last() == Some(&b'\r') {
                        probe = &probe[..probe.len() - 1];
                    }
                    seen += 1;
                    if !codex_head_not_task_complete(probe) {
                        scratch.clear();
                        scratch.reserve(total as usize);
                        scratch.extend_from_slice(&chunk[nl + 1..e]);
                        let rest = total as usize - tail_len;
                        let old = scratch.len();
                        scratch.resize(old + rest, 0);
                        f.seek(SeekFrom::Start(pos + n as u64))?;
                        f.read_exact(&mut scratch[old..])?;
                        if scratch.last() == Some(&b'\r') {
                            scratch.pop();
                        }
                        if let Some(res) = parse_task_complete(&scratch) {
                            return Ok(res);
                        }
                    }
                    head.clear();
                } else {
                    let mut slice = &chunk[nl + 1..e];
                    if !slice.is_empty() {
                        if seen >= 40 {
                            return Ok(None);
                        }
                        if slice.last() == Some(&b'\r') {
                            slice = &slice[..slice.len() - 1];
                        }
                        seen += 1;
                        if !codex_head_not_task_complete(slice) {
                            if let Some(res) = parse_task_complete(slice) {
                                return Ok(res);
                            }
                        }
                    }
                }
                e = nl;
            } else {
                if e > 0 {
                    if seen >= 40 {
                        return Ok(None);
                    }
                    if pending_end.is_none() {
                        pending_end = Some(pos + e as u64);
                        head.clear();
                    }
                    prepend(&mut head, &chunk[..e], &mut head_tmp);
                }
                break;
            }
        }
    }
    if let Some(line_end) = pending_end {
        if seen >= 40 {
            return Ok(None);
        }
        let total = line_end as usize;
        let mut probe: &[u8] = &head;
        if total == probe.len() && probe.last() == Some(&b'\r') {
            probe = &probe[..probe.len() - 1];
        }
        if !codex_head_not_task_complete(probe) {
            scratch.clear();
            scratch.resize(total, 0);
            f.seek(SeekFrom::Start(0))?;
            f.read_exact(&mut scratch)?;
            if scratch.last() == Some(&b'\r') {
                scratch.pop();
            }
            if let Some(res) = parse_task_complete(&scratch) {
                return Ok(res);
            }
        }
    }
    Ok(None)
}

fn codex_head_not_task_complete(head: &[u8]) -> bool {
    let Some(mut top) = j::RawObject::at(head, 0) else {
        return false;
    };
    while let Some(Some((key, v))) = top.next_field() {
        match key {
            b"type" => {
                let Some(t) = j::raw_plain_str(head, v) else {
                    return false;
                };
                if t != b"event_msg" {
                    return true;
                }
                if top.skip(v).is_none() {
                    return false;
                }
            }
            b"payload" => {
                let Some(mut pl) = j::RawObject::at(head, v) else {
                    return false;
                };
                while let Some(Some((pk, pv))) = pl.next_field() {
                    if pk == b"type" {
                        let Some(pt) = j::raw_plain_str(head, pv) else {
                            return false;
                        };
                        return pt != b"task_complete";
                    }
                    if pl.skip(pv).is_none() {
                        return false;
                    }
                }
                return false;
            }
            _ => {
                if top.skip(v).is_none() {
                    return false;
                }
            }
        }
    }
    false
}

fn codex_fast_skip_inner(raw: &[u8]) -> Option<bool> {
    let mut top = j::RawObject::at(raw, 0)?;
    let mut seen_type = false;
    while let Some((key, v)) = top.next_field()? {
        match key {
            b"type" => {
                if seen_type {
                    return None;
                }
                seen_type = true;
                let t = j::raw_plain_str(raw, v)?;
                if t != b"response_item" && t != b"event_msg" {
                    return Some(true);
                }
                top.skip(v)?;
            }
            b"payload" => {
                let mut pl = j::RawObject::at(raw, v)?;
                let mut pt_val: Option<&[u8]> = None;
                let mut role_val: Option<&[u8]> = None;
                let mut truncated = false;
                loop {
                    let Some(field) = pl.next_field() else {
                        truncated = true;
                        break;
                    };
                    let Some((pk, pv)) = field else {
                        break;
                    };
                    if pk == b"type" {
                        let pt = j::raw_plain_str(raw, pv)?;
                        if pt != b"message" && pt != b"task_complete" {
                            return Some(true);
                        }
                        if pt == b"task_complete" {
                            return Some(false);
                        }
                        pt_val = Some(pt);
                        if role_val.is_some() {
                            break;
                        }
                    } else if pk == b"role" {
                        role_val = Some(j::raw_plain_str(raw, pv)?);
                        if pt_val.is_some() {
                            break;
                        }
                    }
                    if pl.skip(pv).is_none() {
                        truncated = true;
                        break;
                    }
                }
                if truncated && pt_val.is_none() {
                    return None;
                }
                if pt_val == Some(b"message") {
                    if let Some(role) = role_val {
                        return Some(role != b"user" && role != b"assistant");
                    }
                    return Some(false);
                }
                return Some(true);
            }
            _ => top.skip(v)?,
        }
    }
    Some(true)
}
fn codex_raw_fast_skip(raw: &[u8]) -> bool {
    codex_fast_skip_inner(raw).unwrap_or(false)
}
fn codex_raw_may_be_dialogue(raw: &[u8]) -> bool {
    if let Some(skip) = codex_fast_skip_inner(raw) {
        return !skip;
    }
    let Ok(probe) = serde_json::from_slice::<CodexKindProbe>(raw) else {
        return false;
    };
    let Some(pl) = probe.payload else {
        return false;
    };
    match (probe.typ.as_deref(), pl.typ.as_deref()) {
        (Some("response_item"), Some("message")) => {
            matches!(pl.role.as_deref(), Some("user" | "assistant"))
        }
        (Some("event_msg"), Some("task_complete")) => true,
        _ => false,
    }
}
fn read_page(
    files: &[PathBuf],
    data: &Value,
    writable: bool,
) -> Result<(Vec<Value>, Option<String>, usize)> {
    if files.is_empty() {
        return Ok((Vec::new(), None, 0));
    }
    let limit = data["limit"].as_u64().unwrap_or(80).clamp(1, 150) as usize;
    let include = data["include_tools"] == true;
    let mut last = files.len() - 1;
    let mut end = None;
    if let Some(before) = data["before"].as_str().filter(|s| !s.is_empty()) {
        let (fi, loc) = before
            .split_once(':')
            .context("Некорректный курсор истории")?;
        last = fi.parse()?;
        end = Some(
            loc.strip_prefix('b')
                .context("Некорректный курсор истории")?
                .parse::<u64>()?,
        );
        if last >= files.len() {
            bail!("Курсор больше не существует")
        }
    }
    let max_items = if include { 350 } else { limit * 2 };
    let (mut items, mut msgs, mut cursor) = (Vec::new(), 0, None);
    let mut page_bytes = 0usize;
    for fi in (0..=last).rev() {
        let mut stop = false;
        j::reverse_lines_filtered(
            File::open(&files[fi])?,
            if fi == last { end } else { None },
            |head| {
                if include {
                    codex_head_skip_non_entry(head)
                } else {
                    codex_raw_fast_skip(head)
                }
            },
            |off, raw| {
                if include {
                    if codex_visit_skip(raw) {
                        return Ok(true);
                    }
                } else if !codex_raw_may_be_dialogue(raw) {
                    return Ok(true);
                }
                let Ok(v) = serde_json::from_slice::<Value>(raw) else {
                    return Ok(true);
                };
                let Some(it) = history_item(&v, fi, &format!("b{off}")) else {
                    return Ok(true);
                };
                let kind = j::s(&it, "kind");
                if !include && !matches!(kind, "user" | "assistant" | "error") {
                    return Ok(true);
                }
                if matches!(kind, "user" | "assistant") {
                    msgs += 1;
                }
                let mut built = entry(it, writable);
                truncate_preview_item(&mut built);
                page_bytes += built["text"].as_str().map(str::len).unwrap_or(0);
                let item_key = built["key"].as_str().unwrap_or("").to_owned();
                items.push(built);
                if msgs >= limit
                    || items.len() >= max_items
                    || (!items.is_empty() && page_bytes >= PAGE_BYTE_BUDGET)
                {
                    cursor = (fi > 0 || off > 0).then_some(item_key);
                    stop = true;
                }
                Ok(!stop)
            },
        )?;
        if stop {
            break;
        }
    }
    items.reverse();
    Ok((items, cursor, msgs))
}
fn read_page_around(
    files: &[PathBuf],
    data: &Value,
    writable: bool,
    around_key: &str,
) -> Result<(Vec<Value>, Option<String>, usize, bool)> {
    if files.is_empty() {
        return Ok((Vec::new(), None, 0, false));
    }
    let limit = data["limit"].as_u64().unwrap_or(80).clamp(1, 150) as usize;
    let include = data["include_tools"] == true;
    let (target_fi, target_off) = byte_key(files, around_key)?;

    let after_limit = (limit / 2).max(15);
    let after_max_items = if include { 120 } else { limit };
    let half_budget = PAGE_BYTE_BUDGET / 2;
    let mut after_items = Vec::new();
    let mut after_msgs = 0usize;
    let mut after_bytes = 0usize;
    let mut has_newer = false;
    let mut raw = Vec::new();

    for fi in target_fi..files.len() {
        let mut f = File::open(&files[fi])?;
        let mut offset = if fi == target_fi {
            f.seek(SeekFrom::Start(target_off))?;
            target_off
        } else {
            0
        };
        let mut reader = BufReader::with_capacity(256 * 1024, f);
        loop {
            raw.clear();
            let n = reader.read_until(b'\n', &mut raw)?;
            if n == 0 {
                break;
            }
            let cur_off = offset;
            offset += n as u64;
            let is_target = fi == target_fi && cur_off == target_off;
            if !is_target {
                if include {
                    if codex_visit_skip(&raw) {
                        continue;
                    }
                } else if codex_raw_fast_skip(&raw) || !codex_raw_may_be_dialogue(&raw) {
                    continue;
                }
            }
            let Ok(v) = serde_json::from_slice::<Value>(&raw) else {
                continue;
            };
            let Some(it) = history_item(&v, fi, &format!("b{cur_off}")) else {
                continue;
            };
            let kind = j::s(&it, "kind");
            if !is_target && !include && !matches!(kind, "user" | "assistant" | "error") {
                continue;
            }
            if !after_items.is_empty()
                && (after_msgs >= after_limit
                    || after_items.len() >= after_max_items
                    || after_bytes >= half_budget)
            {
                has_newer = true;
                break;
            }
            if matches!(kind, "user" | "assistant") {
                after_msgs += 1;
            }
            let mut built = entry(it, writable);
            truncate_preview_item(&mut built);
            after_bytes += built["text"].as_str().map(str::len).unwrap_or(0);
            after_items.push(built);
        }
        if has_newer {
            break;
        }
    }

    let before_limit = limit.saturating_sub(after_msgs).max(15);
    let before_max_items = if include { 120 } else { limit };
    let mut before_items = Vec::new();
    let mut before_msgs = 0usize;
    let mut before_bytes = 0usize;
    let mut cursor = None;

    for fi in (0..=target_fi).rev() {
        let mut stop = false;
        j::reverse_lines_filtered(
            File::open(&files[fi])?,
            if fi == target_fi {
                Some(target_off)
            } else {
                None
            },
            |head| {
                if include {
                    codex_head_skip_non_entry(head)
                } else {
                    codex_raw_fast_skip(head)
                }
            },
            |off, line_raw| {
                if include {
                    if codex_visit_skip(line_raw) {
                        return Ok(true);
                    }
                } else if !codex_raw_may_be_dialogue(line_raw) {
                    return Ok(true);
                }
                let Ok(v) = serde_json::from_slice::<Value>(line_raw) else {
                    return Ok(true);
                };
                let Some(it) = history_item(&v, fi, &format!("b{off}")) else {
                    return Ok(true);
                };
                let kind = j::s(&it, "kind");
                if !include && !matches!(kind, "user" | "assistant" | "error") {
                    return Ok(true);
                }
                if matches!(kind, "user" | "assistant") {
                    before_msgs += 1;
                }
                let mut built = entry(it, writable);
                truncate_preview_item(&mut built);
                before_bytes += built["text"].as_str().map(str::len).unwrap_or(0);
                let item_key = built["key"].as_str().unwrap_or("").to_owned();
                before_items.push(built);
                if before_msgs >= before_limit
                    || before_items.len() >= before_max_items
                    || (!before_items.is_empty() && before_bytes >= half_budget)
                {
                    cursor = (fi > 0 || off > 0).then_some(item_key);
                    stop = true;
                }
                Ok(!stop)
            },
        )?;
        if stop {
            break;
        }
    }

    before_items.reverse();
    before_items.extend(after_items);
    Ok((before_items, cursor, before_msgs + after_msgs, has_newer))
}
fn byte_key(files: &[PathBuf], key: &str) -> Result<(usize, u64)> {
    let (fi, pos) = key.split_once(':').context("Недопустимый ключ сообщения")?;
    let fi = fi.parse::<usize>()?;
    let p = files
        .get(fi)
        .context("Ключ сообщения больше не существует")?;
    let offset = if let Some(byte) = pos.strip_prefix('b') {
        byte.parse::<u64>()?
    } else {
        let count = pos.parse::<usize>()?;
        let mut f = BufReader::with_capacity(64 * 1024, File::open(p)?);
        let mut off = 0;
        for _ in 0..count {
            let mut raw = Vec::new();
            let n = f.read_until(b'\n', &mut raw)?;
            if n == 0 {
                bail!("Ключ сообщения больше не существует")
            }
            off += n as u64;
        }
        off
    };
    let line = j::read_at(p, offset)?;
    if history_item(&line.obj()?, fi, &format!("b{offset}")).is_none() {
        bail!("Ключ сообщения больше не существует")
    }
    Ok((fi, offset))
}
fn extend_events(path: &Path, offset: u64, kind: &str, stop_before: Option<u64>) -> Result<u64> {
    let mut f = File::open(path)?;
    f.seek(SeekFrom::Start(offset))?;
    let mut f = BufReader::with_capacity(64 * 1024, f);
    let mut off = offset;
    let want = match kind {
        "user" => Some("UserMessage"),
        "assistant" => Some("AgentMessage"),
        _ => None,
    };
    if let Some(want) = want {
        loop {
            if stop_before.is_some_and(|lim| off >= lim) {
                return Ok(off);
            }
            let mut raw = Vec::new();
            let n = f.read_until(b'\n', &mut raw)?;
            if n == 0 {
                return Ok(off);
            }
            let Ok(v) = serde_json::from_slice::<Value>(&raw) else {
                return Ok(off);
            };
            if j::s(&v["payload"], "type") != "item_completed"
                || j::s(&v["payload"]["item"], "type") != want
            {
                break;
            }
            off += n as u64;
        }
    }
    if let Some(lim) = stop_before {
        if off < lim {
            let mut scan = File::open(path)?;
            scan.seek(SeekFrom::Start(off))?;
            let mut reader = BufReader::with_capacity(64 * 1024, scan);
            let mut cur = off;
            let mut task_complete_end: Option<u64> = None;
            let mut has_next_turn = false;
            let mut raw = Vec::new();
            while cur < lim {
                raw.clear();
                let n = reader.read_until(b'\n', &mut raw)?;
                if n == 0 {
                    break;
                }
                let next_cur = cur + n as u64;
                if let Ok(v) = serde_json::from_slice::<Value>(&raw) {
                    let t = j::s(&v, "type");
                    let pt = j::s(&v["payload"], "type");
                    if task_complete_end.is_none() {
                        if t == "token_usage_record" || (t == "event_msg" && pt == "token_count") {
                            cur = next_cur;
                            continue;
                        }
                        if t == "event_msg"
                            && pt == "task_complete"
                            && (v["payload"]["error"].is_null() || v["payload"]["error"] == false)
                        {
                            task_complete_end = Some(next_cur);
                            cur = next_cur;
                            continue;
                        }
                        break;
                    } else if t == "event_msg" && pt == "task_started" {
                        has_next_turn = true;
                        break;
                    } else if t == "turn_context"
                        || t == "world_state"
                        || (t == "event_msg" && pt == "thread_settings_applied")
                    {
                        cur = next_cur;
                        continue;
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
            if has_next_turn {
                if let Some(end) = task_complete_end {
                    return Ok(end);
                }
            }
        }
    }
    Ok(off)
}
fn is_turn_preamble_response(pl: &Value) -> bool {
    match j::s(pl, "type") {
        "additional_tools" | "configuration_update" => true,
        "message" => match j::s(pl, "role") {
            "developer" | "system" => true,
            "user" => auto_injected(&join_text(&pl["content"])),
            _ => false,
        },
        _ => false,
    }
}
fn head_cut_boundary(path: &Path, off: u64, meta_end: u64) -> Result<u64> {
    if off <= meta_end {
        return Ok(off);
    }
    let mut target_is_assistant = false;
    let mut target_id = String::new();
    if let Ok(v) = j::read_at(path, off)?.obj() {
        if j::s(&v, "type") == "response_item"
            && j::s(&v["payload"], "type") == "message"
            && j::s(&v["payload"], "role") == "assistant"
        {
            target_is_assistant = true;
            target_id = j::s(&v["payload"], "id").to_owned();
        }
    }
    let mut simple_boundary = off;
    let mut passed_preamble = false;
    let mut task_started_pos: Option<u64> = None;
    let mut seen = 0usize;
    j::reverse_lines(File::open(path)?, Some(off), |pos, raw| {
        if pos < meta_end || seen >= 32 {
            return Ok(false);
        }
        seen += 1;
        let Ok(v) = serde_json::from_slice::<Value>(raw) else {
            return Ok(false);
        };
        let t = j::s(&v, "type");
        let pl = &v["payload"];
        let pt = j::s(pl, "type");
        if !passed_preamble
            && target_is_assistant
            && seen == 1
            && t == "event_msg"
            && pt == "item_completed"
            && j::s(&pl["item"], "type") == "AgentMessage"
            && (target_id.is_empty() || j::s(&pl["item"], "id") == target_id)
        {
            simple_boundary = pos;
            return Ok(true);
        }
        if t == "turn_context"
            || t == "world_state"
            || (t == "event_msg" && pt == "thread_settings_applied")
        {
            if !passed_preamble {
                simple_boundary = pos;
            }
            return Ok(true);
        }
        if t == "response_item" && is_turn_preamble_response(pl) {
            passed_preamble = true;
            return Ok(true);
        }
        if t == "event_msg" && pt == "task_started" {
            task_started_pos = Some(pos);
            return Ok(false);
        }
        Ok(false)
    })?;
    let boundary = task_started_pos.unwrap_or(simple_boundary);
    Ok(boundary.max(meta_end))
}
type CutRange = (usize, u64, u64);
fn cut_ranges(files: &[PathBuf], key: &str, mode: &str) -> Result<Vec<CutRange>> {
    if !matches!(mode, "head" | "tail") {
        bail!("Недопустимый режим обрезки")
    };
    let (fi, off) = byte_key(files, key)?;
    let mut ranges = Vec::new();
    if mode == "tail" {
        let meta_end = j::read_at(&files[fi], 0)?.raw.len() as u64;
        let search_before = head_cut_boundary(&files[fi], off, meta_end)?;
        let mut previous = None;
        for j in (0..=fi).rev() {
            j::reverse_lines(
                File::open(&files[j])?,
                if j == fi { Some(search_before) } else { None },
                |pos, raw| {
                    if let Ok(v) = serde_json::from_slice::<Value>(raw) {
                        if let Some(it) = history_item(&v, j, &format!("b{pos}")) {
                            let len = j::read_at(&files[j], pos)?.raw.len() as u64;
                            let stop_before = (j == fi).then_some(off);
                            let end = extend_events(
                                &files[j],
                                pos + len,
                                j::s(&it, "kind"),
                                stop_before,
                            )?;
                            previous = Some((j, end));
                            return Ok(false);
                        }
                    }
                    Ok(true)
                },
            )?;
            if previous.is_some() {
                break;
            }
        }
        for (j, p) in files.iter().enumerate() {
            let size = p.metadata()?.len();
            match previous {
                Some((keep, end)) if j == keep && end < size => ranges.push((j, end, size)),
                Some((keep, _)) if j > keep => ranges.push((j, 0, size)),
                None => ranges.push((j, 0, size)),
                _ => {}
            }
        }
    } else {
        for (j, p) in files.iter().enumerate() {
            let size = p.metadata()?.len();
            if j < fi {
                ranges.push((j, 0, size));
            } else if j == fi {
                let meta = j::read_at(p, 0)?.raw.len() as u64;
                if off < meta {
                    bail!("Нельзя удалить метаданные сессии")
                };
                let cut_end = head_cut_boundary(p, off, meta)?;
                if cut_end > meta {
                    ranges.push((j, meta, cut_end));
                }
            }
        }
    }
    Ok(ranges)
}
fn cut_report(cid: &str, mode: &str, files: &[PathBuf], ranges: &[CutRange]) -> Result<Value> {
    let bytes: u64 = ranges.iter().map(|r| r.2 - r.1).sum();
    let exact = bytes <= 16 * 1024 * 1024;
    let (mut lines, mut messages, mut previews) = (0, 0, Vec::new());
    if exact {
        let mut raw = Vec::new();
        for &(fi, start, end) in ranges {
            let mut f = File::open(&files[fi])?;
            f.seek(SeekFrom::Start(start))?;
            let mut f = BufReader::with_capacity(256 * 1024, f.take(end - start));
            let mut off = start;
            loop {
                raw.clear();
                let n = f.read_until(b'\n', &mut raw)?;
                if n == 0 {
                    break;
                }
                lines += 1;
                if let Ok(v) = serde_json::from_slice::<Value>(&raw) {
                    if let Some(it) = history_item(&v, fi, &format!("b{off}")) {
                        if matches!(j::s(&it, "kind"), "user" | "assistant") {
                            messages += 1;
                            previews.push(json!({"key":it["key"],"label":if j::s(&it,"kind")=="user"{"Вы"}else{"Ассистент"},"text":j::truncate(j::s(&it,"text"),300)}));
                            if previews.len() > 30 {
                                previews.remove(0);
                            }
                        }
                    }
                }
                off += n as u64;
            }
        }
    }
    let whole = ranges
        .iter()
        .filter(|(i, s, e)| *s == 0 && files[*i].metadata().is_ok_and(|m| m.len() == *e))
        .count();
    Ok(
        json!({"thread":cid,"mode":mode,"files_total":files.len(),"rollout_lines":if exact{Some(lines)}else{None},"rollout_files":whole,"bytes":bytes,"count_incomplete":!exact,"will_delete":{"steps_preview":previews,"steps_preview_count":if exact{Some(messages)}else{None}}}),
    )
}
#[derive(serde::Deserialize)]
struct OrdinalOnly {
    ordinal: Option<u64>,
}
fn codex_raw_ordinal(raw: &[u8]) -> Option<Option<u64>> {
    let mut obj = j::RawObject::at(raw, 0)?;
    while let Some((k, v)) = obj.next_field()? {
        if k == b"ordinal" {
            return if raw.get(v..v + 4) == Some(b"null") {
                Some(None)
            } else {
                let (_, n) = j::raw_u64(raw, v)?;
                Some(Some(n))
            };
        }
        obj.skip(v)?;
    }
    Some(None)
}
fn patch_ordinal_bytes<'a>(raw: &'a [u8], new_ord: u64) -> Option<Cow<'a, [u8]>> {
    let mut obj = j::RawObject::at(raw, 0)?;
    while let Some((k, v)) = obj.next_field()? {
        if k == b"ordinal" {
            let (end, cur_ord) = j::raw_u64(raw, v)?;
            if cur_ord == new_ord {
                return Some(Cow::Borrowed(raw));
            }
            let digits = new_ord.to_string();
            let mut out = Vec::with_capacity(raw.len() - (end - v) + digits.len());
            out.extend_from_slice(&raw[..v]);
            out.extend_from_slice(digits.as_bytes());
            out.extend_from_slice(&raw[end..]);
            return Some(Cow::Owned(out));
        }
        obj.skip(v)?;
    }
    None
}
fn index_line_matches(raw: &[u8], cid: &str, stems: &[&str]) -> bool {
    if contains_bytes(raw, cid.as_bytes()) {
        if let Some(mut obj) = j::RawObject::at(raw, 0) {
            while let Some(Some((k, v))) = obj.next_field() {
                if k == b"id" {
                    if let Some(s) = j::raw_plain_str(raw, v) {
                        if let Ok(id) = std::str::from_utf8(s) {
                            return id == cid
                                || (!id.is_empty() && stems.iter().any(|st| st.contains(id)));
                        }
                    }
                    break;
                }
                if obj.skip(v).is_none() {
                    break;
                }
            }
        }
    } else {
        let has_uuid = stems
            .iter()
            .filter_map(|s| last_uuid_in_str(s))
            .any(|u| contains_bytes(raw, u.as_bytes()));
        if !has_uuid {
            return false;
        }
    }
    serde_json::from_slice::<Value>(raw).is_ok_and(|v| {
        let id = j::s(&v, "id");
        id == cid || (!id.is_empty() && stems.iter().any(|s| s.contains(id)))
    })
}
fn rollback_slim_files(
    sessions_dir: PathBuf,
    files: &[PathBuf],
    guards: &mut [j::LockedFile],
    written_files: &[usize],
    backup: Option<&Path>,
    undo_files: &[(usize, tempfile::NamedTempFile)],
) {
    for &i in written_files {
        let p = &files[i];
        if let Some(bdir) = backup {
            if let Ok(rel) = p.strip_prefix(&sessions_dir) {
                let src = bdir.join("sessions").join(rel);
                if src.is_file() {
                    let _ = guards[i].replace_from(&src);
                }
            }
        } else if let Some((_, u)) = undo_files.iter().find(|(idx, _)| *idx == i) {
            let _ = guards[i].replace_from(u.path());
        }
    }
}
fn validate_ordinals(path: &Path) -> Result<()> {
    let mut reader = BufReader::with_capacity(1024 * 1024, File::open(path)?);
    let mut first = Vec::new();
    if reader.read_until(b'\n', &mut first)? == 0 {
        bail!("Пустой rollout")
    };
    let meta: Value = serde_json::from_slice(&first)?;
    if let Some(start) = meta["ordinal"].as_u64() {
        if start != 0
            && meta["payload"]["history_base"].is_null()
            && meta["payload"]["forked_from_id"].is_null()
        {
            bail!("Недопустимая нумерация rollout")
        };
        let mut ordinal = start + 1;
        let mut raw = Vec::new();
        loop {
            raw.clear();
            if reader.read_until(b'\n', &mut raw)? == 0 {
                break;
            }
            let found = match codex_raw_ordinal(&raw) {
                Some(opt) => opt,
                None => {
                    let row: OrdinalOnly = serde_json::from_slice(&raw)?;
                    row.ordinal
                }
            };
            if found != Some(ordinal) {
                bail!("Нарушена нумерация rollout около записи {ordinal}; изменение отменено")
            };
            ordinal += 1;
        }
    }
    Ok(())
}
fn wal_checkpoint_truncate(c: &Connection) {
    let _ = c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
}
fn strip_tid_refs(v: &mut Value, tid: &str) -> bool {
    match v {
        Value::Array(arr) => {
            let before = arr.len();
            arr.retain(|item| {
                if item.as_str() == Some(tid) {
                    return false;
                }
                if let Some(obj) = item.as_object() {
                    if obj.get("id").and_then(Value::as_str) == Some(tid)
                        || obj.get("threadId").and_then(Value::as_str) == Some(tid)
                        || obj.get("thread_id").and_then(Value::as_str) == Some(tid)
                    {
                        return false;
                    }
                }
                true
            });
            let mut changed = arr.len() != before;
            for item in arr.iter_mut() {
                if strip_tid_refs(item, tid) {
                    changed = true;
                }
            }
            changed
        }
        Value::Object(map) => {
            let before = map.len();
            map.retain(|k, val| k != tid && val.as_str() != Some(tid));
            let mut changed = map.len() != before;
            for val in map.values_mut() {
                if strip_tid_refs(val, tid) {
                    changed = true;
                }
            }
            changed
        }
        _ => false,
    }
}
fn contains_bytes(hay: &[u8], needle: &[u8]) -> bool {
    j::contains_bytes(hay, needle)
}
fn codex_raw_skip_visit(raw: &[u8]) -> bool {
    (contains_bytes(raw, b"token_count")
        || contains_bytes(raw, b"turn_context")
        || (contains_bytes(raw, b"session_meta") && !contains_bytes(raw, b"base_instructions")))
        && !contains_bytes(raw, b"response_item")
        && !contains_bytes(raw, b"task_complete")
        && !contains_bytes(raw, b"turn_aborted")
        && !contains_bytes(raw, b"compacted")
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CodexVisitClass {
    NoItem,
    Response,
    Tool,
    Event,
    Unknown,
}
fn codex_visit_class_inner(raw: &[u8]) -> Option<CodexVisitClass> {
    let mut top = j::RawObject::at(raw, 0)?;
    let mut top_type: Option<&[u8]> = None;
    let mut payload_type: Option<&[u8]> = None;
    while let Some((key, v)) = top.next_field()? {
        match key {
            b"type" => {
                if top_type.is_some() {
                    return None;
                }
                let t = j::raw_plain_str(raw, v)?;
                if t == b"session_meta" {
                    return Some(if contains_bytes(raw, b"base_instructions") {
                        CodexVisitClass::Event
                    } else {
                        CodexVisitClass::NoItem
                    });
                }
                if t == b"compacted" {
                    return Some(CodexVisitClass::Event);
                }
                if t != b"response_item" && t != b"event_msg" {
                    return Some(CodexVisitClass::NoItem);
                }
                top_type = Some(t);
                top.skip(v)?;
            }
            b"payload" => {
                if payload_type.is_some() {
                    return None;
                }
                let mut pl = j::RawObject::at(raw, v)?;
                while let Some((pk, pv)) = pl.next_field()? {
                    if pk == b"type" {
                        payload_type = Some(j::raw_plain_str(raw, pv)?);
                        break;
                    }
                    pl.skip(pv)?;
                }
                let pt = payload_type?;
                if top_type.is_some() {
                    break;
                }
                let known = matches!(
                    pt,
                    b"task_complete"
                        | b"turn_aborted"
                        | b"item_completed"
                        | b"message"
                        | b"reasoning"
                        | b"custom_tool_call"
                        | b"function_call"
                        | b"custom_tool_call_output"
                        | b"function_call_output"
                        | b"configuration_update"
                );
                if !known {
                    return Some(CodexVisitClass::NoItem);
                }
                top.skip(v)?;
            }
            _ => top.skip(v)?,
        }
    }
    let (tt, pt) = (top_type?, payload_type?);
    if tt == b"event_msg" {
        return Some(match pt {
            b"task_complete" | b"turn_aborted" => CodexVisitClass::Event,
            b"item_completed" => {
                if contains_bytes(raw, b"k1tty_thinking") || contains_bytes(raw, b"\\u") {
                    CodexVisitClass::Unknown
                } else {
                    CodexVisitClass::NoItem
                }
            }
            _ => CodexVisitClass::NoItem,
        });
    }
    Some(match pt {
        b"message" | b"reasoning" => CodexVisitClass::Response,
        b"custom_tool_call"
        | b"function_call"
        | b"custom_tool_call_output"
        | b"function_call_output" => CodexVisitClass::Tool,
        b"configuration_update" => CodexVisitClass::Event,
        _ => CodexVisitClass::NoItem,
    })
}
fn codex_visit_class(raw: &[u8]) -> CodexVisitClass {
    codex_visit_class_inner(raw).unwrap_or(CodexVisitClass::Unknown)
}
fn codex_class_skip(raw: &[u8], class: CodexVisitClass) -> bool {
    match class {
        CodexVisitClass::NoItem => true,
        CodexVisitClass::Response | CodexVisitClass::Tool | CodexVisitClass::Event => false,
        CodexVisitClass::Unknown => codex_raw_skip_visit(raw),
    }
}
fn codex_head_skip_non_entry(head: &[u8]) -> bool {
    let Some(mut top) = j::RawObject::at(head, 0) else {
        return false;
    };
    let mut top_type: Option<&[u8]> = None;
    let mut payload_type: Option<&[u8]> = None;
    let mut item_type: Option<&[u8]> = None;
    while let Some(Some((key, v))) = top.next_field() {
        match key {
            b"type" => {
                if top_type.is_some() {
                    return false;
                }
                let Some(t) = j::raw_plain_str(head, v) else {
                    return false;
                };
                if matches!(t, b"session_meta" | b"compacted") {
                    return false;
                }
                if t != b"response_item" && t != b"event_msg" {
                    return true;
                }
                top_type = Some(t);
                if top.skip(v).is_none() {
                    break;
                }
            }
            b"payload" => {
                if payload_type.is_some() {
                    return false;
                }
                let Some(mut pl) = j::RawObject::at(head, v) else {
                    return false;
                };
                while let Some(Some((pk, pv))) = pl.next_field() {
                    if pk == b"type" {
                        payload_type = j::raw_plain_str(head, pv);
                        if payload_type != Some(b"item_completed") {
                            break;
                        }
                    } else if pk == b"item" {
                        if let Some(mut it) = j::RawObject::at(head, pv) {
                            while let Some(Some((ik, iv))) = it.next_field() {
                                if ik == b"type" {
                                    item_type = j::raw_plain_str(head, iv);
                                    break;
                                }
                                if it.skip(iv).is_none() {
                                    break;
                                }
                            }
                        }
                        if payload_type.is_some() {
                            break;
                        }
                    }
                    if pl.skip(pv).is_none() {
                        break;
                    }
                }
                if top_type.is_some() {
                    break;
                }
                if top.skip(v).is_none() {
                    break;
                }
            }
            _ => {
                if top.skip(v).is_none() {
                    break;
                }
            }
        }
    }
    let (Some(tt), Some(pt)) = (top_type, payload_type) else {
        return false;
    };
    if tt == b"event_msg" {
        if pt == b"item_completed" {
            return item_type.is_some_and(|it| it != b"Reasoning");
        }
        return !matches!(pt, b"task_complete" | b"turn_aborted");
    }
    !matches!(
        pt,
        b"message"
            | b"reasoning"
            | b"custom_tool_call"
            | b"function_call"
            | b"custom_tool_call_output"
            | b"function_call_output"
            | b"configuration_update"
    )
}
enum CodexSlimProbe {
    Skip,
    Thinking,
    ToolOutput(usize),
}
fn codex_raw_slim_probe_payload(raw: &[u8], pl_pos: usize) -> Option<(usize, CodexSlimProbe)> {
    let mut pl = j::RawObject::at(raw, pl_pos)?;
    let mut pt: Option<&[u8]> = None;
    let mut seen_out = false;
    let mut out_len = 0usize;
    while let Some((pk, pv)) = pl.next_field()? {
        match pk {
            b"type" => {
                if pt.is_some() {
                    return None;
                }
                let (end, s) = j::raw_plain_str_with_end(raw, pv)?;
                pt = Some(s);
                pl.set_pos(end);
                continue;
            }
            b"output" => {
                if seen_out {
                    return None;
                }
                seen_out = true;
                if raw.get(pv) == Some(&b'"') {
                    let (end, len) = j::raw_json_str_len(raw, pv)?;
                    out_len = len;
                    pl.set_pos(end);
                    continue;
                }
                out_len = 0;
            }
            _ => {}
        }
        pl.skip(pv)?;
    }
    let probe = match pt? {
        b"reasoning" => CodexSlimProbe::Thinking,
        b"function_call_output" | b"custom_tool_call_output" => CodexSlimProbe::ToolOutput(out_len),
        _ => CodexSlimProbe::Skip,
    };
    Some((pl.end_pos(), probe))
}
fn codex_raw_slim_probe(raw: &[u8]) -> Option<CodexSlimProbe> {
    let mut top = j::RawObject::at(raw, 0)?;
    let mut tt: Option<&[u8]> = None;
    let mut pl_seen = false;
    let mut pl_pos: Option<usize> = None;
    let mut parsed_pl: Option<CodexSlimProbe> = None;
    while let Some((k, v)) = top.next_field()? {
        match k {
            b"type" => {
                if tt.is_some() {
                    return None;
                }
                let (end, s) = j::raw_plain_str_with_end(raw, v)?;
                if s == b"event_msg" {
                    return None;
                }
                tt = Some(s);
                top.set_pos(end);
                continue;
            }
            b"payload" => {
                if pl_seen {
                    return None;
                }
                pl_seen = true;
                if tt == Some(b"response_item") {
                    let (end, probe) = codex_raw_slim_probe_payload(raw, v)?;
                    parsed_pl = Some(probe);
                    top.set_pos(end);
                    continue;
                }
                pl_pos = Some(v);
            }
            _ => {}
        }
        top.skip(v)?;
    }
    let t = tt?;
    if t != b"response_item" {
        return Some(CodexSlimProbe::Skip);
    }
    if let Some(probe) = parsed_pl {
        return Some(probe);
    }
    let (_, probe) = codex_raw_slim_probe_payload(raw, pl_pos?)?;
    Some(probe)
}
fn codex_raw_join_text_info(raw: &[u8], arr_pos: usize) -> Option<(usize, usize, usize, bool)> {
    if raw.get(arr_pos) != Some(&b'[') {
        return if raw.get(arr_pos..arr_pos + 4) == Some(b"null") {
            Some((arr_pos + 4, 0, 0, false))
        } else {
            None
        };
    }
    let mut p = j::raw_ws(raw, arr_pos + 1);
    if *raw.get(p)? == b']' {
        return Some((p + 1, 0, 0, false));
    }
    let mut total = 0usize;
    let mut parts = 0usize;
    let mut first_unsafe = false;
    loop {
        if *raw.get(p)? == b'{' {
            let mut obj = j::RawObject::at(raw, p)?;
            let mut seen_text = false;
            let mut text_len: Option<usize> = None;
            let mut text_unsafe = false;
            while let Some((k, v)) = obj.next_field()? {
                if k == b"text" {
                    if seen_text {
                        return None;
                    }
                    seen_text = true;
                    if raw.get(v) == Some(&b'"') {
                        let (end, len) = j::raw_json_str_len(raw, v)?;
                        if len > 0 {
                            if parts == 0 {
                                let inner = raw.get(v + 1..end - 1)?;
                                if inner[0] == b'<'
                                    || inner[0] == b'\\'
                                    || inner[0].is_ascii_whitespace()
                                {
                                    text_unsafe = true;
                                }
                            }
                            text_len = Some(len);
                        }
                        obj.set_pos(end);
                        continue;
                    }
                }
                obj.skip(v)?;
            }
            if let Some(len) = text_len {
                if parts == 0 {
                    first_unsafe = text_unsafe;
                }
                total += len;
                parts += 1;
            }
            p = obj.end_pos();
        } else {
            p = j::raw_skip_value(raw, p)?;
        }
        p = j::raw_ws(raw, p);
        match *raw.get(p)? {
            b',' => p = j::raw_ws(raw, p + 1),
            b']' => {
                return Some((
                    p + 1,
                    total + 2 * parts.saturating_sub(1),
                    parts,
                    first_unsafe,
                ))
            }
            _ => return None,
        }
    }
}
type CodexFastSizeTuple = (&'static str, &'static str, Cow<'static, str>, usize);
fn codex_fast_entry_size_payload(
    raw: &[u8],
    pl_pos: usize,
) -> Option<(usize, Option<CodexFastSizeTuple>)> {
    let mut pl = j::RawObject::at(raw, pl_pos)?;
    let mut pt: Option<&[u8]> = None;
    let mut role: Option<&[u8]> = None;
    let mut name: Option<&[u8]> = None;
    let mut content_seen = false;
    let mut content_info: Option<(usize, bool)> = None;
    let mut summary_seen = false;
    let mut summary_len: Option<usize> = None;
    let mut input_seen = false;
    let mut input_val: Option<Option<usize>> = None;
    let mut args_seen = false;
    let mut args_val: Option<Option<usize>> = None;
    let mut output_seen = false;
    let mut output_val: Option<Option<usize>> = None;
    while let Some((pk, pv)) = pl.next_field()? {
        match pk {
            b"type" => {
                if pt.is_some() {
                    return None;
                }
                let (end, s) = j::raw_plain_str_with_end(raw, pv)?;
                pt = Some(s);
                pl.set_pos(end);
                continue;
            }
            b"role" => {
                if role.is_some() {
                    return None;
                }
                let (end, s) = j::raw_plain_str_with_end(raw, pv)?;
                role = Some(s);
                pl.set_pos(end);
                continue;
            }
            b"name" => {
                if name.is_some() {
                    return None;
                }
                let (end, s) = j::raw_plain_str_with_end(raw, pv)?;
                name = Some(s);
                pl.set_pos(end);
                continue;
            }
            b"content" => {
                if content_seen {
                    return None;
                }
                content_seen = true;
                if let Some((end, len, _, first_unsafe)) = codex_raw_join_text_info(raw, pv) {
                    content_info = Some((len, first_unsafe));
                    pl.set_pos(end);
                    continue;
                }
            }
            b"summary" => {
                if summary_seen {
                    return None;
                }
                summary_seen = true;
                if let Some((end, len, _, _)) = codex_raw_join_text_info(raw, pv) {
                    summary_len = Some(len);
                    pl.set_pos(end);
                    continue;
                }
            }
            b"input" => {
                if input_seen {
                    return None;
                }
                input_seen = true;
                match *raw.get(pv)? {
                    b'"' => {
                        let (end, len) = j::raw_json_str_len(raw, pv)?;
                        input_val = Some(Some(len));
                        pl.set_pos(end);
                        continue;
                    }
                    b'n' if raw.get(pv..pv + 4) == Some(b"null") => {
                        input_val = Some(Some(0));
                        pl.set_pos(pv + 4);
                        continue;
                    }
                    _ => {
                        input_val = Some(None);
                    }
                }
            }
            b"arguments" => {
                if args_seen {
                    return None;
                }
                args_seen = true;
                match *raw.get(pv)? {
                    b'"' => {
                        let (end, len) = j::raw_json_str_len(raw, pv)?;
                        args_val = Some(Some(len));
                        pl.set_pos(end);
                        continue;
                    }
                    b'n' if raw.get(pv..pv + 4) == Some(b"null") => {
                        args_val = Some(Some(0));
                        pl.set_pos(pv + 4);
                        continue;
                    }
                    _ => {
                        args_val = Some(None);
                    }
                }
            }
            b"output" => {
                if output_seen {
                    return None;
                }
                output_seen = true;
                match *raw.get(pv)? {
                    b'"' => {
                        let (end, len) = j::raw_json_str_len(raw, pv)?;
                        output_val = Some(Some(len));
                        pl.set_pos(end);
                        continue;
                    }
                    b'n' if raw.get(pv..pv + 4) == Some(b"null") => {
                        output_val = Some(Some(0));
                        pl.set_pos(pv + 4);
                        continue;
                    }
                    b'[' => {
                        if let Some((end, len, parts, _)) = codex_raw_join_text_info(raw, pv) {
                            output_val = Some((parts > 0).then_some(len));
                            pl.set_pos(end);
                            continue;
                        }
                        output_val = Some(None);
                    }
                    _ => {
                        output_val = Some(None);
                    }
                }
            }
            _ => {}
        }
        pl.skip(pv)?;
    }
    let res = match pt {
        Some(b"message") => {
            let r = role.unwrap_or(b"");
            let bytes = if content_seen {
                let Some((len, first_unsafe)) = content_info else {
                    return Some((pl.end_pos(), None));
                };
                if r == b"user" && first_unsafe {
                    return Some((pl.end_pos(), None));
                }
                len
            } else {
                0
            };
            match r {
                b"user" => Some(("user", "user", Cow::Borrowed("Вы"), bytes)),
                b"assistant" => Some(("assistant", "assistant", Cow::Borrowed("Codex"), bytes)),
                _ => Some(("system", "system", Cow::Borrowed("Система"), bytes)),
            }
        }
        Some(b"reasoning") => {
            let bytes = if summary_seen {
                let Some(len) = summary_len else {
                    return Some((pl.end_pos(), None));
                };
                len
            } else {
                0
            };
            Some(("tool", "thinking", Cow::Borrowed("reasoning"), bytes))
        }
        Some(b"function_call_output" | b"custom_tool_call_output") => {
            let bytes = match output_val {
                None => 0,
                Some(Some(len)) => len,
                Some(None) => return Some((pl.end_pos(), None)),
            };
            Some(("tool", "tool", Cow::Borrowed("вывод"), bytes))
        }
        Some(b"function_call" | b"custom_tool_call") => {
            let bytes = match input_val.or(args_val) {
                None => 0,
                Some(Some(len)) => len,
                Some(None) => return Some((pl.end_pos(), None)),
            };
            let label = match name
                .filter(|s| !s.is_empty())
                .and_then(|s| std::str::from_utf8(s).ok())
            {
                Some(s) => Cow::Owned(s.to_owned()),
                None => Cow::Borrowed(if pt == Some(b"function_call") {
                    "function_call"
                } else {
                    "custom_tool_call"
                }),
            };
            let subtype = if label.as_ref() == "reasoning" {
                "thinking"
            } else {
                "tool"
            };
            Some(("tool", subtype, label, bytes))
        }
        _ => None,
    };
    Some((pl.end_pos(), res))
}
fn codex_fast_entry_size(raw: &[u8]) -> Option<CodexFastSizeTuple> {
    let mut top = j::RawObject::at(raw, 0)?;
    let mut tt: Option<&[u8]> = None;
    let mut pl_seen = false;
    let mut pl_pos: Option<usize> = None;
    let mut parsed_pl: Option<Option<CodexFastSizeTuple>> = None;
    while let Some((k, v)) = top.next_field()? {
        match k {
            b"type" => {
                if tt.is_some() {
                    return None;
                }
                let (end, s) = j::raw_plain_str_with_end(raw, v)?;
                if s != b"response_item" {
                    return None;
                }
                tt = Some(s);
                top.set_pos(end);
                continue;
            }
            b"payload" => {
                if pl_seen {
                    return None;
                }
                pl_seen = true;
                if tt == Some(b"response_item") {
                    let (end, res) = codex_fast_entry_size_payload(raw, v)?;
                    parsed_pl = Some(res);
                    top.set_pos(end);
                    continue;
                }
                pl_pos = Some(v);
            }
            _ => {}
        }
        top.skip(v)?;
    }
    if tt != Some(b"response_item") {
        return None;
    }
    if let Some(res) = parsed_pl {
        return res;
    }
    codex_fast_entry_size_payload(raw, pl_pos?)?.1
}
fn codex_visit_skip(raw: &[u8]) -> bool {
    codex_class_skip(raw, codex_visit_class(raw))
}
#[derive(Default)]
struct CodexToolPayload {
    typ: Option<Value>,
    name: Option<Value>,
    input: Option<j::RawLen>,
    arguments: Option<j::RawLen>,
    output: Option<j::RawLen>,
}
impl<'de> serde::Deserialize<'de> for CodexToolPayload {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = CodexToolPayload;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("payload object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<CodexToolPayload, A::Error> {
                use serde::de::Error;
                let mut out = CodexToolPayload::default();
                while let Some(key) = map.next_key::<Cow<'de, str>>()? {
                    match key.as_ref() {
                        "type" if out.typ.is_none() => out.typ = Some(map.next_value()?),
                        "name" if out.name.is_none() => out.name = Some(map.next_value()?),
                        "input" if out.input.is_none() => out.input = Some(map.next_value()?),
                        "arguments" if out.arguments.is_none() => {
                            out.arguments = Some(map.next_value()?)
                        }
                        "output" if out.output.is_none() => out.output = Some(map.next_value()?),
                        "type" | "name" | "input" | "arguments" | "output" => {
                            return Err(A::Error::custom("duplicate field"))
                        }
                        _ => {
                            map.next_value::<serde::de::IgnoredAny>()?;
                        }
                    }
                }
                Ok(out)
            }
        }
        d.deserialize_map(V)
    }
}
struct CodexToolLine {
    typ: Option<Value>,
    payload: Option<CodexToolPayload>,
}
impl<'de> serde::Deserialize<'de> for CodexToolLine {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = CodexToolLine;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("line object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<CodexToolLine, A::Error> {
                use serde::de::Error;
                let mut out = CodexToolLine {
                    typ: None,
                    payload: None,
                };
                while let Some(key) = map.next_key::<Cow<'de, str>>()? {
                    match key.as_ref() {
                        "type" if out.typ.is_none() => out.typ = Some(map.next_value()?),
                        "payload" if out.payload.is_none() => out.payload = Some(map.next_value()?),
                        "type" | "payload" => return Err(A::Error::custom("duplicate field")),
                        _ => {
                            map.next_value::<serde::de::IgnoredAny>()?;
                        }
                    }
                }
                Ok(out)
            }
        }
        d.deserialize_map(V)
    }
}
fn codex_tool_size(raw: &[u8]) -> Option<(&'static str, Option<String>, usize)> {
    let line: CodexToolLine = serde_json::from_slice(raw).ok()?;
    if line.typ.as_ref().and_then(Value::as_str) != Some("response_item") {
        return None;
    }
    let pl = line.payload?;
    let pt = pl.typ.as_ref().and_then(Value::as_str)?;
    let len_of = |v: Option<&j::RawLen>| match v {
        None | Some(j::RawLen::Null) => Some(0),
        Some(j::RawLen::Str(n)) => Some(*n),
        Some(j::RawLen::Other) => None,
    };
    match pt {
        "custom_tool_call" | "function_call" => {
            let bytes = match pl.input.as_ref() {
                Some(v) => len_of(Some(v))?,
                None => len_of(pl.arguments.as_ref())?,
            };
            let name = pl
                .name
                .as_ref()
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            let pt_static = if pt == "function_call" {
                "function_call"
            } else {
                "custom_tool_call"
            };
            Some((pt_static, name, bytes))
        }
        "custom_tool_call_output" | "function_call_output" => {
            Some(("вывод", None, len_of(pl.output.as_ref())?))
        }
        _ => None,
    }
}
fn cut_candidate(path: &Path, dst: &mut File, ranges: &[CutRange], renumber: bool) -> Result<()> {
    let mut f = BufReader::with_capacity(256 * 1024, File::open(path)?);
    let mut writer = BufWriter::with_capacity(256 * 1024, dst);
    let mut offset = 0;
    let mut new_ordinal = None;
    let mut raw = Vec::new();
    loop {
        raw.clear();
        let n = f.read_until(b'\n', &mut raw)?;
        if n == 0 {
            break;
        }
        let skip = ranges
            .iter()
            .any(|(_, start, end)| offset >= *start && offset < *end);
        if !skip {
            if offset == 0 && renumber {
                let v: Value = serde_json::from_slice(&raw)?;
                new_ordinal = v["ordinal"].as_u64().map(|n| n + 1);
                writer.write_all(&raw)?;
            } else if let Some(ord) = new_ordinal {
                if let Some(patched) = patch_ordinal_bytes(&raw, ord) {
                    writer.write_all(&patched)?;
                } else {
                    let mut v: Value = serde_json::from_slice(&raw)?;
                    v["ordinal"] = json!(ord);
                    let ending = j::ending(&raw);
                    let ser = serde_json::to_vec(&v)?;
                    writer.write_all(&ser)?;
                    writer.write_all(ending)?;
                }
                new_ordinal = Some(ord + 1);
            } else {
                writer.write_all(&raw)?;
            }
        }
        offset += n as u64;
    }
    writer.flush()?;
    Ok(())
}
fn edit_info(v: &Value) -> Result<Value> {
    if j::s(v, "type") == "session_meta" {
        let old = session_meta_instructions(&v["payload"]);
        if !old.trim().is_empty() {
            return Ok(
                json!({"old":old,"kind":"system","label":"Системный промпт (base_instructions)","role":null,"pt":"session_meta","mirror_events":false}),
            );
        }
    }
    if j::s(v, "type") == "event_msg" && local_reasoning(&v["payload"]) {
        return Ok(
            json!({"old":local_reasoning_text(&v["payload"]),"kind":"reasoning","label":"Размышления","role":null,"pt":"reasoning","mirror_events":false}),
        );
    }
    if j::s(v, "type") != "response_item" {
        bail!("Ключ не указывает на редактируемую запись истории")
    };
    let pl = &v["payload"];
    let pt = j::s(pl, "type");
    let info = match pt {
        "message" => {
            let role = j::s(pl, "role");
            let text = join_text(&pl["content"]);
            let (kind, label, mirror) = match role {
                "user" if auto_injected(&text) => ("environment", "Контекст окружения", false),
                "user" => ("user", "Сообщение пользователя", true),
                "assistant" => ("assistant", "Ответ Codex", true),
                "developer" => ("developer", "Системные инструкции", false),
                _ => ("system", "Системное сообщение", false),
            };
            json!({"old":text,"kind":kind,"label":label,"role":role,"pt":pt,"mirror_events":mirror})
        }
        "reasoning" => {
            json!({"old":join_text(&pl["summary"]),"kind":"reasoning","label":"Размышления","role":null,"pt":pt,"mirror_events":false})
        }
        "custom_tool_call" | "function_call" => {
            json!({"old":j::text(pl.get("input").unwrap_or(&pl["arguments"])),"kind":"tool_call","label":format!("Вызов инструмента: {}",if j::s(pl,"name").is_empty(){pt}else{j::s(pl,"name")}),"role":null,"pt":pt,"mirror_events":false})
        }
        "custom_tool_call_output" | "function_call_output" => {
            json!({"old":output_text(&pl["output"]),"kind":"tool_output","label":"Вывод инструмента","role":null,"pt":pt,"mirror_events":false})
        }
        _ => bail!("Запись типа {pt} не поддерживает редактирование текста"),
    };
    Ok(info)
}
fn patch_item(pl: &mut Value, text: &str) -> Result<()> {
    match j::s(pl, "type") {
        "message" => {
            let mut content = Vec::new();
            let mut did = false;
            for mut c in pl["content"].as_array().cloned().unwrap_or_default() {
                if matches!(j::s(&c, "type"), "text" | "input_text" | "output_text")
                    && c.get("text").is_some()
                {
                    if !did {
                        c["text"] = json!(text);
                        content.push(c);
                        did = true;
                    }
                } else {
                    content.push(c)
                }
            }
            if !did {
                content.push(json!({"type":if j::s(pl,"role")=="assistant"{"output_text"}else{"input_text"},"text":text}))
            };
            pl["content"] = json!(content);
        }
        "reasoning" => {
            let a = pl["summary"].as_array().cloned().unwrap_or_default();
            let kind = a
                .iter()
                .find_map(|v| v["type"].as_str())
                .unwrap_or("summary_text");
            let mut out = vec![json!({"type":kind,"text":text})];
            out.extend(a.into_iter().filter(|v| v.get("text").is_none()));
            pl["summary"] = json!(out);
        }
        "item_completed" if local_reasoning(pl) => {
            pl["item"]["summary_text"] = json!([text]);
        }
        "custom_tool_call" | "function_call" => {
            let field = if pl.get("input").is_some() {
                "input"
            } else {
                "arguments"
            };
            pl[field] = if pl[field].is_object() || pl[field].is_array() {
                serde_json::from_str(text).unwrap_or(json!(text))
            } else {
                json!(text)
            };
        }
        "custom_tool_call_output" | "function_call_output" => {
            pl["output"] = if pl["output"].is_object() || pl["output"].is_array() {
                serde_json::from_str(text).unwrap_or(json!(text))
            } else {
                json!(text)
            };
        }
        _ => bail!("Запись не поддерживает редактирование"),
    };
    Ok(())
}
fn deep_replace(v: &mut Value, old: &str, new: &str) -> bool {
    match v {
        Value::String(s) if s == old => {
            *s = new.into();
            true
        }
        Value::Array(a) => a
            .iter_mut()
            .fold(false, |hit, v| deep_replace(v, old, new) || hit),
        Value::Object(o) => o
            .values_mut()
            .fold(false, |hit, v| deep_replace(v, old, new) || hit),
        _ => false,
    }
}
fn align_line_start(path: &Path, approx: u64, limit: u64) -> Result<u64> {
    if approx == 0 {
        return Ok(0);
    }
    let mut f = File::open(path)?;
    f.seek(SeekFrom::Start(approx))?;
    let mut reader = BufReader::with_capacity(64 * 1024, f);
    let mut discard = Vec::new();
    let n = reader.read_until(b'\n', &mut discard)?;
    let next = approx + n as u64;
    Ok(if next > limit { limit } else { next })
}
fn edit_tail_candidate(
    path: &Path,
    offset: u64,
    text: &str,
) -> Result<(u64, Vec<u8>, Vec<u8>, Value)> {
    let target_line = j::read_at(path, offset)?;
    let mut target = target_line.obj()?;
    let info = edit_info(&target)?;
    let old = j::s(&info, "old");
    let mirror = info["mirror_events"] == true && !old.trim().is_empty();
    let role = j::s(&target["payload"], "role").to_string();
    let id = target["payload"]["id"].clone();
    let target_turn_id = response_turn_id(&target);
    if j::s(&target, "type") == "session_meta" {
        if target["payload"]["base_instructions"].is_object() {
            target["payload"]["base_instructions"]["text"] = json!(text);
        } else {
            target["payload"]["base_instructions"] = json!(text);
        }
    } else {
        patch_item(&mut target["payload"], text)?;
    }
    if !mirror {
        let mut f = File::open(path)?;
        f.seek(SeekFrom::Start(offset))?;
        let mut old_tail = Vec::new();
        f.read_to_end(&mut old_tail)?;
        let old_len = target_line.raw.len().min(old_tail.len());
        let ending = j::ending(&target_line.raw);
        let mut new_line = serde_json::to_vec(&target)?;
        new_line.extend_from_slice(ending);
        let mut new_tail =
            Vec::with_capacity(old_tail.len().saturating_sub(old_len) + new_line.len());
        new_tail.extend_from_slice(&new_line);
        new_tail.extend_from_slice(&old_tail[old_len..]);
        return Ok((
            offset,
            old_tail,
            new_tail,
            json!({"old":old,"new":text,"lines_changed":[offset]}),
        ));
    }
    let scan_start = align_line_start(path, offset.saturating_sub(512 * 1024), offset)?;
    let mut f = File::open(path)?;
    f.seek(SeekFrom::Start(scan_start))?;
    let mut window = Vec::new();
    f.read_to_end(&mut window)?;
    let mut lines: Vec<(usize, usize)> = Vec::new();
    let mut cursor = 0usize;
    while cursor < window.len() {
        let end = window[cursor..]
            .iter()
            .position(|&b| b == b'\n')
            .map(|p| cursor + p + 1)
            .unwrap_or(window.len());
        lines.push((cursor, end));
        cursor = end;
    }
    let old_snippet = json_plain_snippet(old);
    let mut duplicates = 0usize;
    for &(s, e) in &lines {
        let raw = &window[s..e];
        if !contains_bytes(raw, b"response_item") || !contains_bytes(raw, b"message") {
            continue;
        }
        if !old_snippet.is_empty()
            && !j::contains_backslash_u(raw)
            && !contains_bytes(raw, old_snippet)
        {
            continue;
        }
        if let Ok(v) = serde_json::from_slice::<Value>(raw) {
            if j::s(&v, "type") == "response_item"
                && j::s(&v["payload"], "type") == "message"
                && join_text(&v["payload"]["content"]) == old
            {
                duplicates += 1;
            }
        }
    }
    let mut replacements: Vec<(usize, Vec<u8>)> = Vec::new();
    let mut changed = Vec::new();
    for (idx, &(s, e)) in lines.iter().enumerate() {
        let pos = scan_start + s as u64;
        let raw = &window[s..e];
        let mut row = None;
        if pos == offset {
            row = Some(target.clone());
        } else {
            let may_mirror = contains_bytes(raw, b"event_msg")
                && if role == "assistant" {
                    contains_bytes(raw, b"AgentMessage")
                        || contains_bytes(raw, b"task_complete")
                        || contains_bytes(raw, b"agent_message")
                } else {
                    contains_bytes(raw, b"UserMessage") || contains_bytes(raw, b"user_message")
                };
            if may_mirror {
                if let Ok(mut v) = serde_json::from_slice::<Value>(raw) {
                    if j::s(&v, "type") == "event_msg" {
                        let pl = &v["payload"];
                        let item = &pl["item"];
                        let item_id = item["id"].clone();
                        let relevant = j::s(item, "type")
                            == if role == "user" {
                                "UserMessage"
                            } else {
                                "AgentMessage"
                            }
                            || if role == "assistant" {
                                matches!(j::s(pl, "type"), "task_complete" | "agent_message")
                            } else {
                                j::s(pl, "type") == "user_message"
                            };
                        let id_s = id.as_str().filter(|s| !s.is_empty());
                        let item_id_s = item_id.as_str().filter(|s| !s.is_empty());
                        let pl_turn = j::s(pl, "turn_id");
                        let turn_ok = turn_id_compatible(target_turn_id.as_deref(), pl_turn);
                        let mismatched_id = role != "user"
                            && id_s.is_some()
                            && item_id_s.is_some()
                            && item_id_s != id_s;
                        let disambiguated = (!item_id.is_null() && item_id == id)
                            || (role == "user"
                                && target_turn_id
                                    .as_deref()
                                    .is_some_and(|t| !t.is_empty() && pl_turn == t));
                        if turn_ok && !mismatched_id && relevant && deep_replace(&mut v, old, text)
                        {
                            if duplicates > 1 && !disambiguated {
                                bail!("Несколько сообщений имеют одинаковый текст; безопасно определить копию не удалось")
                            };
                            row = Some(v);
                        }
                    }
                }
            }
        }
        if let Some(v) = row {
            let ending = j::ending(raw);
            let mut ser = serde_json::to_vec(&v)?;
            ser.extend_from_slice(ending);
            replacements.push((idx, ser));
            changed.push(pos);
        }
    }
    let first_idx = replacements.first().map(|(i, _)| *i).unwrap_or(0);
    let first_rel = lines.get(first_idx).map(|(s, _)| *s).unwrap_or(0);
    let tail_off = scan_start + first_rel as u64;
    let old_tail = window[first_rel..].to_vec();
    let mut rep_iter = replacements.into_iter().peekable();
    let mut new_tail = Vec::with_capacity(old_tail.len() + 256);
    for (idx, &(s, e)) in lines.iter().enumerate().skip(first_idx) {
        if let Some((_, bytes)) = rep_iter.next_if(|(ri, _)| *ri == idx) {
            new_tail.extend_from_slice(&bytes);
        } else {
            new_tail.extend_from_slice(&window[s..e]);
        }
    }
    Ok((
        tail_off,
        old_tail,
        new_tail,
        json!({"old":old,"new":text,"lines_changed":changed}),
    ))
}
fn json_plain_snippet(s: &str) -> &[u8] {
    let bytes = s.as_bytes();
    let mut best: &[u8] = &[];
    let mut start = 0usize;
    for (i, &b) in bytes.iter().enumerate() {
        if b < 0x20 || b == b'"' || b == b'\\' {
            if i - start > best.len() {
                best = &bytes[start..i];
            }
            start = i + 1;
        }
    }
    if bytes.len() - start > best.len() {
        best = &bytes[start..];
    }
    &best[..best.len().min(64)]
}
fn edit_candidate(path: &Path, dst: &mut File, offset: u64, text: &str) -> Result<Value> {
    let mut target = j::read_at(path, offset)?.obj()?;
    let info = edit_info(&target)?;
    let old = j::s(&info, "old");
    let mirror = info["mirror_events"] == true && !old.trim().is_empty();
    let old_snippet = json_plain_snippet(old);
    let mut duplicates = 0;
    if mirror {
        let mut f = BufReader::with_capacity(1024 * 1024, File::open(path)?);
        let mut raw = Vec::new();
        loop {
            raw.clear();
            let n = f.read_until(b'\n', &mut raw)?;
            if n == 0 {
                break;
            }
            if !contains_bytes(&raw, b"response_item") || !contains_bytes(&raw, b"message") {
                continue;
            }
            if !old_snippet.is_empty()
                && !j::contains_backslash_u(&raw)
                && !contains_bytes(&raw, old_snippet)
            {
                continue;
            }
            if let Ok(v) = serde_json::from_slice::<Value>(&raw) {
                if j::s(&v, "type") == "response_item"
                    && j::s(&v["payload"], "type") == "message"
                    && join_text(&v["payload"]["content"]) == old
                {
                    duplicates += 1;
                }
            }
        }
    }
    let role = j::s(&target["payload"], "role").to_string();
    let id = target["payload"]["id"].clone();
    let target_turn_id = response_turn_id(&target);
    if j::s(&target, "type") == "session_meta" {
        if target["payload"]["base_instructions"].is_object() {
            target["payload"]["base_instructions"]["text"] = json!(text);
        } else {
            target["payload"]["base_instructions"] = json!(text);
        }
    } else {
        patch_item(&mut target["payload"], text)?;
    }
    let mut f = BufReader::with_capacity(256 * 1024, File::open(path)?);
    let mut writer = BufWriter::with_capacity(256 * 1024, dst);
    let (mut pos, mut changed) = (0, Vec::new());
    let mut raw = Vec::new();
    loop {
        raw.clear();
        let n = f.read_until(b'\n', &mut raw)?;
        if n == 0 {
            break;
        }
        let mut row = None;
        if pos == offset {
            row = Some(target.clone())
        } else if mirror {
            let may_mirror = contains_bytes(&raw, b"event_msg")
                && if role == "assistant" {
                    contains_bytes(&raw, b"AgentMessage")
                        || contains_bytes(&raw, b"task_complete")
                        || contains_bytes(&raw, b"agent_message")
                } else {
                    contains_bytes(&raw, b"UserMessage") || contains_bytes(&raw, b"user_message")
                };
            if may_mirror {
                if let Ok(mut v) = serde_json::from_slice::<Value>(&raw) {
                    if j::s(&v, "type") == "event_msg" {
                        let pl = &v["payload"];
                        let item = &pl["item"];
                        let item_id = item["id"].clone();
                        let relevant = j::s(item, "type")
                            == if role == "user" {
                                "UserMessage"
                            } else {
                                "AgentMessage"
                            }
                            || if role == "assistant" {
                                matches!(j::s(pl, "type"), "task_complete" | "agent_message")
                            } else {
                                j::s(pl, "type") == "user_message"
                            };
                        let id_s = id.as_str().filter(|s| !s.is_empty());
                        let item_id_s = item_id.as_str().filter(|s| !s.is_empty());
                        let pl_turn = j::s(pl, "turn_id");
                        let turn_ok = turn_id_compatible(target_turn_id.as_deref(), pl_turn);
                        let mismatched_id = role != "user"
                            && id_s.is_some()
                            && item_id_s.is_some()
                            && item_id_s != id_s;
                        let disambiguated = (!item_id.is_null() && item_id == id)
                            || (role == "user"
                                && target_turn_id
                                    .as_deref()
                                    .is_some_and(|t| !t.is_empty() && pl_turn == t));
                        if turn_ok && !mismatched_id && relevant && deep_replace(&mut v, old, text)
                        {
                            if duplicates > 1 && !disambiguated {
                                bail!("Несколько сообщений имеют одинаковый текст; безопасно определить копию не удалось")
                            };
                            row = Some(v);
                        }
                    }
                }
            }
        }
        if let Some(v) = row {
            let ending = j::ending(&raw).to_vec();
            raw = serde_json::to_vec(&v)?;
            raw.extend(ending);
            changed.push(pos);
        }
        writer.write_all(&raw)?;
        pos += n as u64;
    }
    writer.flush()?;
    Ok(json!({"old":old,"new":text,"lines_changed":changed}))
}
fn attach_checked(c: &Connection, path: &Path) -> Result<(Vec<String>, bool)> {
    c.execute(
        "ATTACH DATABASE ? AS saved",
        [path.to_string_lossy().as_ref()],
    )?;
    let check: String = c.query_row("PRAGMA saved.quick_check", [], |r| r.get(0))?;
    if check != "ok" {
        bail!("Повреждена копия проекции")
    };
    let saved_tables = discover_tables_with_column(c, "saved", "thread_id")?;
    let mut matched = Vec::new();
    let mut schema_matched = true;
    for table in saved_tables {
        let live = table_columns(c, "main", &table)?;
        let saved = table_columns(c, "saved", &table)?;
        if live.is_empty() || live != saved || !live.iter().any(|c| c == "thread_id") {
            schema_matched = false;
            continue;
        }
        matched.push(table);
    }
    Ok((matched, schema_matched))
}
fn block_presets_ref() -> &'static Value {
    static PRESETS: OnceLock<Value> = OnceLock::new();
    PRESETS.get_or_init(|| {
        serde_json::from_str(include_str!("codex_block_presets.json"))
            .expect("embedded block presets")
    })
}
pub fn block_presets() -> Value {
    block_presets_ref().clone()
}
fn normalized_code(v: &Value) -> String {
    if let Some(o) = v.as_object() {
        o.keys().next().cloned().unwrap_or_else(|| "other".into())
    } else {
        let s = j::text(v);
        if s.trim().is_empty() {
            "failed".into()
        } else {
            s.trim().into()
        }
    }
}
fn code_variants(raw: &str) -> (String, String) {
    for p in block_presets_ref().as_array().unwrap() {
        if [j::s(p, "code"), j::s(p, "rollout_code"), j::s(p, "id")]
            .iter()
            .any(|s| s.eq_ignore_ascii_case(raw))
        {
            return (j::s(p, "code").into(), j::s(p, "rollout_code").into());
        }
    }
    if raw.contains('_') {
        let mut parts = raw.split('_').filter(|s| !s.is_empty());
        let mut camel = parts.next().unwrap_or("").to_lowercase();
        for p in parts {
            let mut chars = p.chars();
            if let Some(c) = chars.next() {
                camel.extend(c.to_uppercase());
                camel.extend(chars.flat_map(char::to_lowercase));
            }
        }
        (camel, raw.to_lowercase())
    } else {
        let mut snake = String::new();
        let mut prev = false;
        for c in raw.chars() {
            if c.is_ascii_uppercase() && prev {
                snake.push('_')
            }
            snake.extend(c.to_lowercase());
            prev = c.is_ascii_lowercase() || c.is_ascii_digit();
        }
        (raw.into(), snake)
    }
}
pub fn describe_error(raw_code: &Value, raw_message: &Value) -> Value {
    let (code, _) = code_variants(&normalized_code(raw_code));
    let mut msg = j::text(raw_message).trim().to_string();
    if let Ok(v) = serde_json::from_str::<Value>(&msg) {
        if !j::s(&v, "detail").is_empty() {
            msg = j::s(&v, "detail").into()
        }
    }
    let low = code.to_lowercase();
    let m = msg.to_lowercase();
    let (cat, prompt) = if low.contains("misalignment")
        || m.contains("blocked by our safety")
        || m.contains("safety system")
    {
        ("Блокировка Safety Guard","Этот диалог заблокирован системой безопасности (Safety Guard). Хотите снять блокировку?")
    } else if low.contains("cyber") || m.contains("cybersecurity") {
        (
            "Ограничение Cyber Policy",
            "В диалоге сработало ограничение Cyber Policy. Хотите снять его?",
        )
    } else if low.contains("usagelimit") || m.contains("usage limit") {
        (
            "Лимит использования",
            "Последний ход остановлен из-за лимита использования. Хотите очистить ограничение?",
        )
    } else if low.contains("overload") || m.contains("at capacity") {
        (
            "Перегрузка сервера",
            "Последний ход прерван из-за перегрузки сервера. Хотите очистить ошибку?",
        )
    } else if low.contains("unauth") || m.contains("refresh token") || m.contains("access token") {
        (
            "Ошибка авторизации",
            "Последний ход завершился ошибкой авторизации. Хотите очистить ошибку?",
        )
    } else if low.contains("connection")
        || low.contains("http")
        || m.contains("stream disconnected")
        || m.contains("connection failed")
    {
        (
            "Сбой соединения",
            "Последний ход прерван из-за обрыва соединения. Хотите очистить ошибку?",
        )
    } else if m.contains("bad request") || m.contains("not supported") {
        (
            "Ошибка запроса",
            "Последний ход завершился ошибкой запроса. Хотите очистить ошибку?",
        )
    } else {
        (
            "Ограничение Codex",
            "Этот диалог заблокирован или завершился с ошибкой. Хотите снять блокировку?",
        )
    };
    json!({"code":code,"category":cat,"prompt":prompt,"message":if msg.is_empty(){cat.into()}else{msg}})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (tempfile::TempDir, CodexProvider, PathBuf, Vec<j::Line>) {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("codex_sandbox");
        let path = root.join("sessions/2026/01/01/rollout-2026-01-01-thread-one.jsonl");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let rows = vec![
            json!({"ordinal":0,"type":"session_meta","payload":{"id":"thread-one","cwd":"/tmp/проект"}}),
            json!({"ordinal":1,"type":"response_item","payload":{"type":"message","role":"user","id":"u1","content":[{"type":"input_text","text":"Привет 🐈"}]}}),
            json!({"ordinal":2,"type":"event_msg","payload":{"type":"item_completed","item":{"id":"u1","type":"UserMessage","content":"Привет 🐈"}}}),
            json!({"ordinal":3,"type":"response_item","payload":{"type":"reasoning","summary":[{"type":"summary_text","text":"analysis"}],"encrypted_content":"keep"}}),
            json!({"ordinal":4,"type":"response_item","payload":{"type":"message","role":"assistant","id":"a1","content":[{"type":"output_text","text":"Ответ"},{"type":"image","data":"keep"}]},"unknown":17}),
            json!({"ordinal":5,"type":"event_msg","payload":{"type":"item_completed","item":{"id":"a1","type":"AgentMessage","text":"Ответ"}}}),
            json!({"ordinal":6,"type":"event_msg","payload":{"type":"task_complete","turn_id":"turn-one","last_agent_message":"Ответ"}}),
        ];
        let raw = rows
            .iter()
            .map(|v| serde_json::to_string(v).unwrap() + "\r\n")
            .collect::<String>();
        fs::write(&path, raw).unwrap();
        fs::write(
            root.join("session_index.jsonl"),
            "{\"id\":\"thread-one\",\"thread_name\":\"Тестовая сессия\"}\n",
        )
        .unwrap();
        let c = Connection::open(root.join("thread_history_1.sqlite")).unwrap();
        c.execute_batch("CREATE TABLE thread_items(thread_id TEXT, data TEXT);CREATE TABLE thread_turns(thread_id TEXT,turn_id TEXT,status TEXT,error_json TEXT,rollout_ordinal INTEGER,rollout_end_byte_offset INTEGER);CREATE TABLE thread_realtime_items(thread_id TEXT,data TEXT);CREATE TABLE thread_history_projection_state(thread_id TEXT,next_rollout_byte_offset INTEGER);INSERT INTO thread_items VALUES('thread-one','ours'),('another','theirs');INSERT INTO thread_turns VALUES('thread-one','turn-one','completed',NULL,6,1000);INSERT INTO thread_history_projection_state VALUES('thread-one',1000);").unwrap();
        let lines = j::read_lines(&path).unwrap();
        let p = CodexProvider::new(ProviderPaths {
            id: "codex".into(),
            name: "Codex".into(),
            short: "CX".into(),
            root,
            backup_root: d.path().join("backups"),
        });
        (d, p, path, lines)
    }
    #[test]
    fn local_reasoning_is_visible_editable_and_slimmable_without_api_items() {
        let (_d, p, path, _) = fixture();
        let mut rows: Vec<Value> = j::read_lines(&path)
            .unwrap()
            .iter()
            .map(|l| l.obj().unwrap())
            .collect();
        rows.remove(3);
        rows.insert(
            3,
            json!({"type":"event_msg","payload":{"type":"item_completed","thread_id":"thread-one","turn_id":"turn-one","item":{"type":"Reasoning","id":"rs_local","summary_text":["local analysis"],"raw_content":[]},"k1tty_thinking":true}}),
        );
        for (i, row) in rows.iter_mut().enumerate() {
            row["ordinal"] = json!(i);
        }
        let raw = rows
            .iter()
            .map(|v| serde_json::to_string(v).unwrap() + "\n")
            .collect::<String>();
        fs::write(&path, raw).unwrap();
        let view = p
            .call(
                "entries",
                &json!({"cid":"thread-one","include_tools":true,"limit":80}),
                &OpContext::default(),
            )
            .unwrap();
        let items = view["turns"][0]["items"].as_array().unwrap();
        let thinking = items
            .iter()
            .find(|it| it["text"] == "local analysis")
            .expect("local reasoning entry is shown");
        let key = thinking["key"].as_str().unwrap().to_owned();
        let pre = p
            .call(
                "edit_preview",
                &json!({"cid":"thread-one","key":key}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(pre["text"], "local analysis");
        p.call(
            "apply_edit",
            &json!({"cid":"thread-one","key":key,"revision":pre["revision"],"text":"edited analysis"}),
            &OpContext::default(),
        )
        .unwrap();
        let edited = j::read_lines(&path).unwrap()[3].obj().unwrap();
        assert_eq!(
            edited["payload"]["item"]["summary_text"],
            json!(["edited analysis"])
        );
        assert_eq!(edited["payload"]["k1tty_thinking"], true);
        let preview = p
            .call(
                "preview_slim",
                &json!({"cid":"thread-one","remove_thinking":true,"trim_heavy_tools":false}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(preview["thinking_count"], 1);
        p.call(
            "apply_slim",
            &json!({"cid":"thread-one","remove_thinking":true,"trim_heavy_tools":false}),
            &OpContext::default(),
        )
        .unwrap();
        let after = fs::read_to_string(&path).unwrap();
        assert!(!after.contains("k1tty_thinking"));
        assert!(!after.contains("\"reasoning\""));
    }
    #[test]
    fn streaming_edit_mirrors_projection_and_restores_exactly() {
        let (_d, p, path, lines) = fixture();
        let original = fs::read(&path).unwrap();
        let key = format!("0:b{}", lines[4].offset);
        let pre = p
            .call(
                "edit_preview",
                &json!({"cid":"thread-one","key":key}),
                &OpContext::default(),
            )
            .unwrap();
        let r=p.call("apply_edit",&json!({"cid":"thread-one","key":key,"revision":pre["revision"],"text":"Новый ответ ✓"}),&OpContext::default()).unwrap();
        let current = j::read_lines(&path).unwrap();
        assert_eq!(current[0].raw, lines[0].raw);
        assert_eq!(current[3].raw, lines[3].raw);
        let v = current[4].obj().unwrap();
        assert_eq!(v["unknown"], 17);
        assert_eq!(v["payload"]["content"][1]["data"], "keep");
        assert_eq!(
            current[5].obj().unwrap()["payload"]["item"]["text"],
            "Новый ответ ✓"
        );
        assert_eq!(
            current[6].obj().unwrap()["payload"]["last_agent_message"],
            "Новый ответ ✓"
        );
        let c = Connection::open(p.projection()).unwrap();
        let n: i64 = c
            .query_row(
                "SELECT COUNT(*) FROM thread_items WHERE thread_id='thread-one'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 0);
        let n: i64 = c
            .query_row(
                "SELECT COUNT(*) FROM thread_items WHERE thread_id='another'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1);
        drop(c);
        p.call(
            "restore",
            &json!({"backup_dir":r["backup"]}),
            &OpContext::default(),
        )
        .unwrap();
        assert_eq!(fs::read(&path).unwrap(), original);
        let c = Connection::open(p.projection()).unwrap();
        let n: i64 = c
            .query_row("SELECT COUNT(*) FROM thread_items", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 2);
    }
    #[test]
    fn head_cut_renumbers_and_preserves_meta() {
        let (_d, p, path, lines) = fixture();
        let key = format!("0:b{}", lines[4].offset);
        let pre = p
            .call(
                "preview_cut",
                &json!({"cid":"thread-one","key":key,"mode":"head"}),
                &OpContext::default(),
            )
            .unwrap();
        p.call(
            "apply_cut",
            &json!({"cid":"thread-one","key":key,"mode":"head","revision":pre["revision"]}),
            &OpContext::default(),
        )
        .unwrap();
        let rows = j::read_lines(&path).unwrap();
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].raw, lines[0].raw);
        for (i, row) in rows.iter().enumerate() {
            assert_eq!(row.obj().unwrap()["ordinal"], i);
        }
        assert_eq!(
            rows[1].obj().unwrap()["payload"]["content"][0]["text"],
            "Ответ"
        );
    }
    #[test]
    fn invalid_ordinal_rejects_before_mutation() {
        let (_d, p, path, mut lines) = fixture();
        let mut v = lines[3].obj().unwrap();
        v["ordinal"] = json!(100);
        lines[3].set(&v).unwrap();
        let bytes = j::write_lines(&lines);
        fs::write(&path, &bytes).unwrap();
        let key = format!("0:b{}", j::read_lines(&path).unwrap()[4].offset);
        let rev = p.revision("thread-one").unwrap();
        assert!(p
            .call(
                "apply_edit",
                &json!({"cid":"thread-one","key":key,"revision":rev,"text":"bad"}),
                &OpContext::default()
            )
            .is_err());
        assert_eq!(fs::read(path).unwrap(), bytes);
        assert!(!p.paths.backup_root.exists());
    }
    #[test]
    fn lock_unlock_updates_rollout_and_projection() {
        let (_d, p, path, lines) = fixture();
        let r = p
            .call(
                "lock_chat",
                &json!({"cid":"thread-one","message":"A test block","code":"cyber_policy"}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(r["turns_locked"], 1);
        let block = p.detect_block("thread-one").unwrap().unwrap();
        assert_eq!(block["code"], "cyberPolicy");
        let r = p
            .call(
                "unlock_chat",
                &json!({"cid":"thread-one"}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(r["turns_unlocked"], 1);
        assert!(p.detect_block("thread-one").unwrap().is_none());
        let current = j::read_lines(&path).unwrap();
        for n in 0..6 {
            assert_eq!(current[n].raw, lines[n].raw);
        }
        assert!(current[6].obj().unwrap()["payload"].get("error").is_none());
    }
    #[test]
    fn delete_and_restore_index_and_projection() {
        let (_d, p, path, _) = fixture();
        let original = fs::read(&path).unwrap();
        let r = p
            .call(
                "delete_conv",
                &json!({"cid":"thread-one"}),
                &OpContext::default(),
            )
            .unwrap();
        assert!(!path.exists());
        assert!(fs::read_to_string(p.index()).unwrap().is_empty());
        p.call(
            "restore",
            &json!({"backup_dir":r["backup"]}),
            &OpContext::default(),
        )
        .unwrap();
        assert_eq!(fs::read(path).unwrap(), original);
        assert!(fs::read_to_string(p.index())
            .unwrap()
            .contains("Тестовая сессия"));
    }
    #[test]
    fn byte_pagination_and_exports() {
        let (_d, p, _, _) = fixture();
        let r = p
            .call(
                "entries",
                &json!({"cid":"thread-one","limit":1,"include_tools":true}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(r["page_msgs"], 1);
        let before = p
            .call(
                "entries",
                &json!({"cid":"thread-one","limit":1,"include_tools":true,"before":r["cursor"]}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(before["turns"][0]["items"][0]["text"], "Привет 🐈");
        let doc = p
            .call(
                "export_chat",
                &json!({"cid":"thread-one","include_tools":true}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(doc["meta"]["title"], "Тестовая сессия");
        assert_eq!(doc["entries"].as_array().unwrap().len(), 3);
        assert_eq!(doc["entries"][1]["subtype"], "thinking");
    }
    #[test]
    fn hidden_session_meta_compacted_and_config_are_visible_and_editable() {
        let (_d, p, path, _) = fixture();
        let rows = [
            json!({"ordinal":0,"type":"session_meta","timestamp":"2026-01-01T00:00:00Z","payload":{"id":"thread-one","cwd":"/tmp/проект","base_instructions":{"text":"You are Codex base prompt."}}}),
            json!({"ordinal":1,"type":"response_item","timestamp":"2026-01-01T00:00:01Z","payload":{"type":"configuration_update","reasoning":{"effort":"high"}}}),
            json!({"ordinal":2,"type":"compacted","timestamp":"2026-01-01T00:00:02Z","payload":{"message":"Compacted summary text","replacement_history":[]}}),
            json!({"ordinal":3,"type":"response_item","timestamp":"2026-01-01T00:00:03Z","payload":{"type":"message","id":"m1","role":"user","content":[{"type":"input_text","text":"Привет"}]}}),
        ];
        fs::write(
            &path,
            rows.iter()
                .map(|r| r.to_string())
                .collect::<Vec<_>>()
                .join("\n")
                + "\n",
        )
        .unwrap();

        let dialogue = p
            .call(
                "entries",
                &json!({"cid":"thread-one","limit":50,"include_tools":false}),
                &OpContext::default(),
            )
            .unwrap();
        let d_items: Vec<&Value> = dialogue["turns"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|t| t["items"].as_array().unwrap())
            .collect();
        assert_eq!(d_items.len(), 1);
        assert_eq!(d_items[0]["text"], "Привет");

        let full = p
            .call(
                "entries",
                &json!({"cid":"thread-one","limit":50,"include_tools":true}),
                &OpContext::default(),
            )
            .unwrap();
        let f_items: Vec<&Value> = full["turns"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|t| t["items"].as_array().unwrap())
            .collect();
        let meta_item = f_items
            .iter()
            .find(|it| it["label"] == "Системный промпт (base_instructions)")
            .unwrap();
        assert_eq!(meta_item["text"], "You are Codex base prompt.");
        assert!(f_items
            .iter()
            .any(|it| it["label"] == "Настройки модели"
                && it["text"].as_str().unwrap().contains("high")));
        assert!(
            f_items
                .iter()
                .any(|it| it["label"] == "Компакция (Codex)"
                    && it["text"] == "Compacted summary text")
        );

        let rev = p.revision("thread-one").unwrap();
        p.call(
            "apply_edit",
            &json!({
                "cid": "thread-one",
                "key": meta_item["key"],
                "text": "Updated Codex base prompt.",
                "revision": rev
            }),
            &OpContext {
                auto_backup: false,
                ..OpContext::default()
            },
        )
        .unwrap();
        let after = p
            .call(
                "entries",
                &json!({"cid":"thread-one","limit":50,"include_tools":true}),
                &OpContext::default(),
            )
            .unwrap();
        let updated = after["turns"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|t| t["items"].as_array().unwrap())
            .find(|it| it["label"] == "Системный промпт (base_instructions)")
            .unwrap();
        assert_eq!(updated["text"], "Updated Codex base prompt.");
    }

    #[test]
    fn large_codex_tail_edit_tail_cut_and_move_delete_restore_exact_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("codex");
        let sess_dir = root.join("sessions/2026/04/01");
        fs::create_dir_all(&sess_dir).unwrap();
        let path = sess_dir.join("rollout-2026-04-01-big-thread.jsonl");
        let filler = "A".repeat(64 * 1024);
        let mut raw = Vec::new();
        let meta_row = json!({
            "timestamp": "2026-04-01T10:00:00Z",
            "type": "session_meta",
            "payload": {"id": "big-thread", "cwd": "/work"}
        });
        raw.extend_from_slice(serde_json::to_string(&meta_row).unwrap().as_bytes());
        raw.push(b'\n');
        for idx in 0..145usize {
            let role = if idx % 2 == 0 { "user" } else { "assistant" };
            let ctype = if role == "user" {
                "input_text"
            } else {
                "output_text"
            };
            let row = json!({
                "timestamp": "2026-04-01T10:00:01Z",
                "type": "response_item",
                "payload": {"type": "message", "role": role, "id": format!("msg-{idx}"), "content": [{"type": ctype, "text": format!("bulk {idx} {filler}")}]}
            });
            raw.extend_from_slice(serde_json::to_string(&row).unwrap().as_bytes());
            raw.push(b'\n');
        }
        let user_off = raw.len() as u64;
        let tail_user = json!({
            "timestamp": "2026-04-01T10:05:00Z",
            "type": "response_item",
            "payload": {"type": "message", "role": "user", "id": "u-tail", "content": [{"type": "input_text", "text": "Tail original question"}]}
        });
        raw.extend_from_slice(serde_json::to_string(&tail_user).unwrap().as_bytes());
        raw.push(b'\n');
        let tail_user_mirror = json!({
            "timestamp": "2026-04-01T10:05:00Z",
            "type": "event_msg",
            "payload": {"type": "item_completed", "turn_id": "t-tail", "item": {"type": "UserMessage", "id": "u-tail", "content": [{"type": "text", "text": "Tail original question"}]}}
        });
        raw.extend_from_slice(serde_json::to_string(&tail_user_mirror).unwrap().as_bytes());
        raw.push(b'\n');
        let asst_off = raw.len() as u64;
        let tail_asst = json!({
            "timestamp": "2026-04-01T10:05:01Z",
            "type": "response_item",
            "payload": {"type": "message", "role": "assistant", "id": "a-tail", "content": [{"type": "output_text", "text": "Tail original answer"}]}
        });
        raw.extend_from_slice(serde_json::to_string(&tail_asst).unwrap().as_bytes());
        raw.push(b'\n');
        let tc = json!({
            "timestamp": "2026-04-01T10:05:02Z",
            "type": "event_msg",
            "payload": {"type": "task_complete", "turn_id": "t-tail", "last_agent_message": "Tail original answer"}
        });
        raw.extend_from_slice(serde_json::to_string(&tc).unwrap().as_bytes());
        raw.push(b'\n');

        assert!(raw.len() as u64 > j::PARTIAL_TAIL_MIN_FILE);
        fs::write(&path, &raw).unwrap();
        fs::write(
            root.join("session_index.jsonl"),
            "{\"id\":\"big-thread\",\"thread_name\":\"Huge Codex Chat\"}\n",
        )
        .unwrap();

        let provider = CodexProvider::new(ProviderPaths {
            id: "codex".into(),
            name: "Codex".into(),
            short: "CX".into(),
            root,
            backup_root: dir.path().join("backups"),
        });

        let user_key = format!("0:b{user_off}");
        let asst_key = format!("0:b{asst_off}");
        let rev = provider.revision("big-thread").unwrap();
        let edit_res = provider
            .call(
                "apply_edit",
                &json!({"cid":"big-thread","key":user_key,"text":"Tail edited question","revision":rev}),
                &OpContext::default(),
            )
            .unwrap();
        let edit_bdir = PathBuf::from(edit_res["backup"].as_str().unwrap());
        let edit_meta = j::load_json(&edit_bdir.join("backup.meta.json")).unwrap();
        assert!(edit_meta["tail_backup"].is_object());
        assert!(!j::s(&edit_meta["tail_backup"], "prefix_edge_sha256").is_empty());
        assert!(edit_bdir.join("tail.bin").metadata().unwrap().len() < 128 * 1024);
        assert_eq!(edit_res["lines_changed"].as_array().unwrap().len(), 2);

        provider
            .call(
                "restore",
                &json!({"backup_dir":edit_bdir}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(fs::read(&path).unwrap(), raw);

        let cut_pre = provider
            .preview_cut(&json!({"cid":"big-thread","key":asst_key,"mode":"tail"}))
            .unwrap();
        let cut_res = provider
            .call(
                "apply_cut",
                &json!({"cid":"big-thread","key":asst_key,"mode":"tail","revision":cut_pre["revision"]}),
                &OpContext::default(),
            )
            .unwrap();
        let cut_bdir = PathBuf::from(cut_res["backup"].as_str().unwrap());
        let cut_meta = j::load_json(&cut_bdir.join("backup.meta.json")).unwrap();
        assert!(cut_meta["tail_backup"].is_object());
        assert!(path.metadata().unwrap().len() < raw.len() as u64);

        provider
            .call(
                "restore",
                &json!({"backup_dir":cut_bdir}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(fs::read(&path).unwrap(), raw);

        let del_res = provider
            .call(
                "delete_conv",
                &json!({"cid":"big-thread"}),
                &OpContext::default(),
            )
            .unwrap();
        assert!(!path.exists());
        let del_bdir = PathBuf::from(del_res["backup"].as_str().unwrap());
        let del_meta = j::load_json(&del_bdir.join("backup.meta.json")).unwrap();
        assert_eq!(del_meta["moved"], true);

        provider
            .call(
                "restore",
                &json!({"backup_dir":del_bdir}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(fs::read(&path).unwrap(), raw);
    }

    #[test]
    fn delete_batch_preserves_monotonic_ordinals_drops_mirrors_and_restores_exact_bytes() {
        let (_d, p, path, lines) = fixture();
        let original = fs::read(&path).unwrap();
        let view = p
            .call(
                "entries",
                &json!({"cid":"thread-one","limit":80,"include_tools":true}),
                &OpContext::default(),
            )
            .unwrap();
        let items: Vec<&Value> = view["turns"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|t| t["items"].as_array().unwrap())
            .collect();
        assert!(items.iter().all(|it| it["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a == "del_single")));

        let k1 = format!("0:b{}", lines[1].offset);
        let k3 = format!("0:b{}", lines[3].offset);
        let rev = p.revision("thread-one").unwrap();
        let rep = p
            .call(
                "delete_batch",
                &json!({"cid":"thread-one","keys":[k1, k3],"revision":rev}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(rep["deleted_count"], 2);
        let bdir = PathBuf::from(rep["backup"].as_str().unwrap());

        validate_ordinals(&path).unwrap();
        let after_lines = j::read_lines(&path).unwrap();
        assert_eq!(after_lines.len(), 4);
        for (idx, l) in after_lines.iter().enumerate() {
            assert_eq!(l.obj().unwrap()["ordinal"].as_u64(), Some(idx as u64));
        }

        p.call(
            "restore",
            &json!({"backup_dir":bdir}),
            &OpContext::default(),
        )
        .unwrap();
        assert_eq!(fs::read(&path).unwrap(), original);
    }

    #[test]
    fn delete_single_and_batch_drop_preceding_and_mismatched_id_mirrors() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("codex_sandbox");
        let path = root.join("sessions/2026/12/27/rollout-2026-12-27-thread-dec.jsonl");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let rows = vec![
            json!({"ordinal":0,"type":"session_meta","payload":{"id":"thread-dec","cwd":"/tmp/app"}}),
            json!({
                "ordinal":1,
                "type":"response_item",
                "payload":{
                    "type":"message",
                    "id":"msg_u1",
                    "role":"user",
                    "content":[
                        {"type":"input_text","text":"Первое сообщение"},
                        {"type":"input_text","text":"<image name=[Image #1]>"},
                        {"type":"input_image","image_url":"data:image/png;base64,AAAA"},
                        {"type":"input_text","text":"</image>"}
                    ],
                    "internal_chat_message_metadata_passthrough":{"turn_id":"turn-1"}
                }
            }),
            json!({
                "ordinal":2,
                "type":"event_msg",
                "payload":{
                    "type":"item_completed",
                    "turn_id":"turn-1",
                    "item":{
                        "type":"UserMessage",
                        "id":"01a2b48f-different-uuid",
                        "content":[
                            {"type":"text","text":"Первое сообщение"},
                            {"type":"local_image","path":"img.png"}
                        ]
                    }
                }
            }),
            json!({
                "ordinal":3,
                "type":"event_msg",
                "payload":{
                    "type":"item_completed",
                    "turn_id":"turn-1",
                    "item":{"type":"Reasoning","id":"rs_1","summary_text":[],"raw_content":[]}
                }
            }),
            json!({
                "ordinal":4,
                "type":"response_item",
                "payload":{
                    "type":"reasoning",
                    "id":"rs_1",
                    "summary":[],
                    "encrypted_content":"enc",
                    "internal_chat_message_metadata_passthrough":{"turn_id":"turn-1"}
                }
            }),
            json!({
                "ordinal":5,
                "type":"event_msg",
                "payload":{
                    "type":"item_completed",
                    "turn_id":"turn-1",
                    "item":{
                        "type":"AgentMessage",
                        "id":"msg_a1",
                        "content":[{"type":"Text","text":"Ответ 1"}]
                    }
                }
            }),
            json!({
                "ordinal":6,
                "type":"response_item",
                "payload":{
                    "type":"message",
                    "id":"msg_a1",
                    "role":"assistant",
                    "content":[{"type":"output_text","text":"Ответ 1"}],
                    "internal_chat_message_metadata_passthrough":{"turn_id":"turn-1"}
                }
            }),
            json!({
                "ordinal":7,
                "type":"response_item",
                "payload":{
                    "type":"custom_tool_call",
                    "id":"ctc_1",
                    "call_id":"call_1",
                    "name":"exec",
                    "input":"echo hi",
                    "internal_chat_message_metadata_passthrough":{"turn_id":"turn-1"}
                }
            }),
            json!({
                "ordinal":8,
                "type":"event_msg",
                "payload":{
                    "type":"item_completed",
                    "turn_id":"turn-1",
                    "item":{"type":"CommandExecution","id":"exec-1","command":"echo hi"}
                }
            }),
            json!({
                "ordinal":9,
                "type":"response_item",
                "payload":{
                    "type":"custom_tool_call_output",
                    "id":"ctco_1",
                    "call_id":"call_1",
                    "output":[{"type":"input_text","text":"hi"}],
                    "internal_chat_message_metadata_passthrough":{"turn_id":"turn-1"}
                }
            }),
            json!({
                "ordinal":10,
                "type":"event_msg",
                "payload":{
                    "type":"item_completed",
                    "turn_id":"turn-1",
                    "item":{
                        "type":"AgentMessage",
                        "id":"msg_a2",
                        "content":[{"type":"Text","text":"Финальный ответ"}]
                    }
                }
            }),
            json!({
                "ordinal":11,
                "type":"response_item",
                "payload":{
                    "type":"message",
                    "id":"msg_a2",
                    "role":"assistant",
                    "content":[{"type":"output_text","text":"Финальный ответ"}],
                    "internal_chat_message_metadata_passthrough":{"turn_id":"turn-1"}
                }
            }),
            json!({
                "ordinal":12,
                "type":"event_msg",
                "payload":{
                    "type":"task_complete",
                    "turn_id":"turn-1",
                    "last_agent_message":"Финальный ответ"
                }
            }),
            json!({
                "ordinal":13,
                "type":"response_item",
                "payload":{
                    "type":"message",
                    "id":"msg_u2",
                    "role":"user",
                    "content":[{"type":"input_text","text":"Первое сообщение"}],
                    "internal_chat_message_metadata_passthrough":{"turn_id":"turn-2"}
                }
            }),
            json!({
                "ordinal":14,
                "type":"event_msg",
                "payload":{
                    "type":"item_completed",
                    "turn_id":"turn-2",
                    "item":{
                        "type":"UserMessage",
                        "id":"01a2b48f-second-uuid",
                        "content":[{"type":"text","text":"Первое сообщение"}]
                    }
                }
            }),
        ];
        let raw = rows
            .iter()
            .map(|v| serde_json::to_string(v).unwrap() + "\n")
            .collect::<String>();
        fs::write(&path, &raw).unwrap();
        let c = Connection::open(root.join("thread_history_1.sqlite")).unwrap();
        c.execute_batch("CREATE TABLE thread_items(thread_id TEXT, data TEXT);CREATE TABLE thread_turns(thread_id TEXT,turn_id TEXT,status TEXT,error_json TEXT,rollout_ordinal INTEGER,rollout_end_byte_offset INTEGER);CREATE TABLE thread_realtime_items(thread_id TEXT,data TEXT);CREATE TABLE thread_history_projection_state(thread_id TEXT,next_rollout_byte_offset INTEGER);INSERT INTO thread_items VALUES('thread-dec','item1');").unwrap();
        drop(c);
        let p = CodexProvider::new(ProviderPaths {
            id: "codex".into(),
            name: "Codex".into(),
            short: "CX".into(),
            root,
            backup_root: d.path().join("backups"),
        });
        let lines = j::read_lines(&path).unwrap();
        let original = fs::read(&path).unwrap();

        let rev = p.revision("thread-dec").unwrap();
        let rep1 = p
            .call(
                "delete_single",
                &json!({"cid":"thread-dec","key":format!("0:b{}", lines[11].offset),"revision":rev}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(rep1["deleted_count"], 1);
        validate_ordinals(&path).unwrap();
        let after1: Vec<Value> = j::read_lines(&path)
            .unwrap()
            .iter()
            .map(|l| l.obj().unwrap())
            .collect();
        assert_eq!(after1.len(), 13);
        assert!(!after1.iter().any(|v| v["payload"]["id"] == "msg_a2"));
        assert!(!after1
            .iter()
            .any(|v| v["payload"]["item"]["id"] == "msg_a2"));
        let tc = after1
            .iter()
            .find(|v| v["payload"]["type"] == "task_complete")
            .unwrap();
        assert!(tc["payload"]["last_agent_message"].is_null());
        let proj = Connection::open(p.projection()).unwrap();
        let proj_cnt: i64 = proj
            .query_row(
                "SELECT count(*) FROM thread_items WHERE thread_id='thread-dec'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(proj_cnt, 0);
        drop(proj);
        p.call(
            "restore",
            &json!({"backup_dir":rep1["backup"].as_str().unwrap()}),
            &OpContext::default(),
        )
        .unwrap();
        assert_eq!(fs::read(&path).unwrap(), original);

        let rev2 = p.revision("thread-dec").unwrap();
        let rep2 = p
            .call(
                "delete_single",
                &json!({"cid":"thread-dec","key":format!("0:b{}", lines[1].offset),"revision":rev2}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(rep2["deleted_count"], 1);
        validate_ordinals(&path).unwrap();
        let after2: Vec<Value> = j::read_lines(&path)
            .unwrap()
            .iter()
            .map(|l| l.obj().unwrap())
            .collect();
        assert_eq!(after2.len(), 13);
        assert!(!after2.iter().any(|v| v["payload"]["id"] == "msg_u1"));
        assert!(!after2
            .iter()
            .any(|v| v["payload"]["item"]["id"] == "01a2b48f-different-uuid"));
        assert!(after2.iter().any(|v| v["payload"]["id"] == "msg_u2"));
        assert!(after2
            .iter()
            .any(|v| v["payload"]["item"]["id"] == "01a2b48f-second-uuid"));
        p.call(
            "restore",
            &json!({"backup_dir":rep2["backup"].as_str().unwrap()}),
            &OpContext::default(),
        )
        .unwrap();
        assert_eq!(fs::read(&path).unwrap(), original);

        let rev3 = p.revision("thread-dec").unwrap();
        let rep3 = p
            .call(
                "delete_batch",
                &json!({
                    "cid":"thread-dec",
                    "keys":[
                        format!("0:b{}", lines[4].offset),
                        format!("0:b{}", lines[6].offset),
                        format!("0:b{}", lines[7].offset),
                        format!("0:b{}", lines[9].offset)
                    ],
                    "revision":rev3
                }),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(rep3["deleted_count"], 4);
        validate_ordinals(&path).unwrap();
        let after3: Vec<Value> = j::read_lines(&path)
            .unwrap()
            .iter()
            .map(|l| l.obj().unwrap())
            .collect();
        assert_eq!(after3.len(), 8);
        for (idx, v) in after3.iter().enumerate() {
            assert_eq!(v["ordinal"].as_u64(), Some(idx as u64));
        }
        assert!(!after3.iter().any(|v| v["payload"]["item"]["id"] == "rs_1"));
        assert!(!after3.iter().any(|v| v["payload"]["id"] == "rs_1"));
        assert!(!after3
            .iter()
            .any(|v| v["payload"]["item"]["id"] == "msg_a1"));
        assert!(!after3.iter().any(|v| v["payload"]["id"] == "msg_a1"));
        assert!(!after3.iter().any(|v| v["payload"]["id"] == "ctc_1"));
        assert!(!after3
            .iter()
            .any(|v| v["payload"]["item"]["id"] == "exec-1"));
        assert!(!after3.iter().any(|v| v["payload"]["id"] == "ctco_1"));
        p.call(
            "restore",
            &json!({"backup_dir":rep3["backup"].as_str().unwrap()}),
            &OpContext::default(),
        )
        .unwrap();
        assert_eq!(fs::read(&path).unwrap(), original);
    }

    #[test]
    fn patch_ordinal_bytes_splices_in_place_and_handles_missing() {
        let raw = br#"{"type":"response_item","ordinal":7,"payload":{"ok":true}}"#;
        assert_eq!(
            patch_ordinal_bytes(raw, 42).unwrap().as_ref(),
            br#"{"type":"response_item","ordinal":42,"payload":{"ok":true}}"#
        );
        let unchanged = patch_ordinal_bytes(raw, 7).unwrap();
        assert!(matches!(unchanged, Cow::Borrowed(_)));
        assert_eq!(unchanged.as_ref(), raw);
        let missing = br#"{"type":"response_item","payload":{"ok":true}}"#;
        assert_eq!(patch_ordinal_bytes(missing, 1), None);
    }

    #[test]
    fn codex_fast_skip_inner_returns_none_on_truncated_payload() {
        let raw = br#"{"type":"response_item","payload":{"bad":"unterminated"#;
        assert_eq!(codex_fast_skip_inner(raw), None);
        let ok = br#"{"type":"response_item","payload":{"type":"message","role":"user"}}"#;
        assert_eq!(codex_fast_skip_inner(ok), Some(false));
    }

    #[test]
    fn apply_slim_rollback_restores_from_sessions_backup_and_undo_tempfile() {
        let (dir, p, path, _) = fixture();
        let original = fs::read(&path).unwrap();
        let backup = p
            .backup_files_for("thread-one", "slim", &[path.clone()])
            .unwrap();
        fs::write(&path, b"corrupted").unwrap();
        let mut guards = vec![j::LockedFile::open(&path, true).unwrap()];
        rollback_slim_files(
            p.sessions(),
            &[path.clone()],
            &mut guards,
            &[0],
            Some(&backup),
            &[],
        );
        drop(guards);
        assert_eq!(fs::read(&path).unwrap(), original);

        let mut undo = tempfile::NamedTempFile::new_in(dir.path()).unwrap();
        undo.write_all(&original).unwrap();
        undo.as_file().sync_all().unwrap();
        fs::write(&path, b"corrupted-again").unwrap();
        let mut guards2 = vec![j::LockedFile::open(&path, true).unwrap()];
        rollback_slim_files(
            p.sessions(),
            &[path.clone()],
            &mut guards2,
            &[0],
            None,
            &[(0, undo)],
        );
        drop(guards2);
        assert_eq!(fs::read(&path).unwrap(), original);
    }

    #[test]
    fn parallel_tool_delete_preserves_sibling_item_completed_mirror() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("codex_sandbox");
        let path = root.join("sessions/2026/12/28/rollout-2026-12-28-thread-par.jsonl");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let rows = vec![
            json!({"ordinal":0,"type":"session_meta","payload":{"id":"thread-par","cwd":"/tmp/app"}}),
            json!({"ordinal":1,"type":"response_item","payload":{"type":"message","id":"u1","role":"user","content":[{"type":"input_text","text":"Run two tools"}],"internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":2,"type":"response_item","payload":{"type":"function_call","id":"fc1","call_id":"call_a","name":"exec","arguments":"{}","internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":3,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t1","item":{"type":"CommandExecution","id":"call_b","command":"echo b"}}}),
            json!({"ordinal":4,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t1","item":{"type":"CommandExecution","id":"call_a","command":"echo a"}}}),
            json!({"ordinal":5,"type":"response_item","payload":{"type":"function_call_output","id":"fco1","call_id":"call_a","output":"ok a","internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":6,"type":"response_item","payload":{"type":"message","id":"a1","role":"assistant","content":[{"type":"output_text","text":"Done"}],"internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
        ];
        let mut raw = Vec::new();
        for r in &rows {
            raw.extend_from_slice(serde_json::to_string(r).unwrap().as_bytes());
            raw.push(b'\n');
        }
        fs::write(&path, &raw).unwrap();
        let p = CodexProvider::new(ProviderPaths {
            id: "codex".into(),
            name: "Codex".into(),
            short: "CX".into(),
            root,
            backup_root: d.path().join("backups"),
        });
        let lines = j::read_lines(&path).unwrap();
        let fc1_off = lines[2].offset;
        let fco1_off = lines[5].offset;
        p.call(
            "delete_batch",
            &json!({"cid":"thread-par","keys":[format!("0:b{fc1_off}"), format!("0:b{fco1_off}")]}),
            &OpContext::default(),
        )
        .unwrap();
        let remaining: Vec<Value> = j::read_lines(&path)
            .unwrap()
            .into_iter()
            .map(|l| l.obj().unwrap())
            .collect();
        let mirror_ids: Vec<&str> = remaining
            .iter()
            .filter(|v| j::s(&v["payload"], "type") == "item_completed")
            .map(|v| j::s(&v["payload"]["item"], "id"))
            .collect();
        assert_eq!(mirror_ids, vec!["call_b"]);
    }

    #[test]
    fn delete_assistant_identical_text_preserves_sibling_agent_message_mirror() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("codex_sandbox");
        let path = root.join("sessions/2026/12/28/rollout-2026-12-28-thread-dup-asst.jsonl");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let rows = vec![
            json!({"ordinal":0,"type":"session_meta","payload":{"id":"thread-dup-asst","cwd":"/tmp/app"}}),
            json!({"ordinal":1,"type":"response_item","payload":{"type":"message","id":"u1","role":"user","content":[{"type":"input_text","text":"Hi"}],"internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":2,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t1","item":{"type":"AgentMessage","id":"asst_1","content":[{"type":"Text","text":"Done."}]}}}),
            json!({"ordinal":3,"type":"response_item","payload":{"type":"message","id":"asst_1","role":"assistant","content":[{"type":"output_text","text":"Done."}],"internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":4,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t1","item":{"type":"AgentMessage","id":"asst_2","content":[{"type":"Text","text":"Done."}]}}}),
            json!({"ordinal":5,"type":"response_item","payload":{"type":"message","id":"asst_2","role":"assistant","content":[{"type":"output_text","text":"Done."}],"internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":6,"type":"event_msg","payload":{"type":"task_complete","turn_id":"t1","last_agent_message":"Done."}}),
        ];
        let mut raw = Vec::new();
        for r in &rows {
            raw.extend_from_slice(serde_json::to_string(r).unwrap().as_bytes());
            raw.push(b'\n');
        }
        fs::write(&path, &raw).unwrap();
        let p = CodexProvider::new(ProviderPaths {
            id: "codex".into(),
            name: "Codex".into(),
            short: "CX".into(),
            root,
            backup_root: d.path().join("backups"),
        });
        let lines = j::read_lines(&path).unwrap();
        let rev = p.revision("thread-dup-asst").unwrap();
        p.call(
            "delete_single",
            &json!({"cid":"thread-dup-asst","key":format!("0:b{}", lines[3].offset),"revision":rev}),
            &OpContext::default(),
        )
        .unwrap();
        let remaining: Vec<Value> = j::read_lines(&path)
            .unwrap()
            .into_iter()
            .map(|l| l.obj().unwrap())
            .collect();
        let agent_mirror_ids: Vec<&str> = remaining
            .iter()
            .filter(|v| {
                j::s(&v["payload"], "type") == "item_completed"
                    && j::s(&v["payload"]["item"], "type") == "AgentMessage"
            })
            .map(|v| j::s(&v["payload"]["item"], "id"))
            .collect();
        assert_eq!(agent_mirror_ids, vec!["asst_2"]);
        assert!(remaining.iter().any(|v| v["payload"]["id"] == "asst_2"));
        assert!(!remaining.iter().any(|v| v["payload"]["id"] == "asst_1"));
    }

    #[test]
    fn parallel_sibling_tool_calls_delete_only_target_mirror() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("codex_sandbox");
        let path = root.join("sessions/2026/12/28/rollout-2026-12-28-thread-par2.jsonl");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let rows = vec![
            json!({"ordinal":0,"type":"session_meta","payload":{"id":"thread-par2","cwd":"/tmp/app"}}),
            json!({"ordinal":1,"type":"response_item","payload":{"type":"message","id":"u1","role":"user","content":[{"type":"input_text","text":"Run parallel"}],"internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":2,"type":"response_item","payload":{"type":"function_call","id":"fc_a","call_id":"call_a","name":"exec","arguments":"{}","internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":3,"type":"response_item","payload":{"type":"function_call","id":"fc_b","call_id":"call_b","name":"exec","arguments":"{}","internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":4,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t1","item":{"type":"CommandExecution","id":"call_a","command":"echo a"}}}),
            json!({"ordinal":5,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t1","item":{"type":"CommandExecution","id":"call_b","command":"echo b"}}}),
            json!({"ordinal":6,"type":"response_item","payload":{"type":"function_call_output","id":"fco_a","call_id":"call_a","output":"ok a","internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":7,"type":"response_item","payload":{"type":"function_call_output","id":"fco_b","call_id":"call_b","output":"ok b","internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
        ];
        let mut raw = Vec::new();
        for r in &rows {
            raw.extend_from_slice(serde_json::to_string(r).unwrap().as_bytes());
            raw.push(b'\n');
        }
        fs::write(&path, &raw).unwrap();
        let p = CodexProvider::new(ProviderPaths {
            id: "codex".into(),
            name: "Codex".into(),
            short: "CX".into(),
            root,
            backup_root: d.path().join("backups"),
        });
        let lines = j::read_lines(&path).unwrap();
        let rev = p.revision("thread-par2").unwrap();
        p.call(
            "delete_single",
            &json!({"cid":"thread-par2","key":format!("0:b{}", lines[2].offset),"revision":rev}),
            &OpContext::default(),
        )
        .unwrap();
        let remaining: Vec<Value> = j::read_lines(&path)
            .unwrap()
            .into_iter()
            .map(|l| l.obj().unwrap())
            .collect();
        let mirror_ids: Vec<&str> = remaining
            .iter()
            .filter(|v| j::s(&v["payload"], "type") == "item_completed")
            .map(|v| j::s(&v["payload"]["item"], "id"))
            .collect();
        assert_eq!(mirror_ids, vec!["call_b"]);
        assert!(!remaining.iter().any(|v| v["payload"]["id"] == "fc_a"));
        assert!(remaining.iter().any(|v| v["payload"]["id"] == "fc_b"));
    }

    #[test]
    fn raw_file_meta_rejects_truncated_json() {
        assert_eq!(raw_file_meta(b"{"), None);
        assert_eq!(raw_file_meta(br#"{"payload":{"id":"abc""#), None);
        assert_eq!(
            raw_file_meta(br#"{"timestamp":"2026-01-01T00:00:00Z","payload":{"id":"t1"}}"#),
            Some(("t1".to_owned(), "2026-01-01T00:00:00Z".to_owned()))
        );
    }

    #[test]
    fn clears_turn_metadata_and_versioned_projection_tables_and_survives_schema_upgrade() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("codex_sandbox");
        let path = root.join("sessions/2026/12/30/rollout-2026-12-30-thread-v2.jsonl");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let rows = vec![
            json!({"ordinal":0,"type":"session_meta","payload":{"id":"thread-v2","cwd":"/tmp/app"}}),
            json!({"ordinal":1,"type":"event_msg","payload":{"type":"task_started","turn_id":"t1"}}),
            json!({"ordinal":2,"type":"response_item","payload":{"type":"message","id":"msg_u1","role":"user","content":[{"type":"input_text","text":"Hi"}],"internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":3,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t1","item":{"type":"UserMessage","id":"u1-uuid","content":[{"type":"text","text":"Hi"}]}}}),
            json!({"ordinal":4,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t1","item":{"type":"AgentMessage","id":"msg_a1","content":[{"type":"Text","text":"Hello"}]}}}),
            json!({"ordinal":5,"type":"response_item","payload":{"type":"message","id":"msg_a1","role":"assistant","content":[{"type":"output_text","text":"Hello"}],"internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":6,"type":"event_msg","payload":{"type":"task_complete","turn_id":"t1","last_agent_message":"Hello"}}),
        ];
        let raw = rows
            .iter()
            .map(|v| serde_json::to_string(v).unwrap() + "\n")
            .collect::<String>();
        fs::write(&path, &raw).unwrap();
        let original = fs::read(&path).unwrap();

        let proj2 = root.join("thread_history_2.sqlite");
        let c = Connection::open(&proj2).unwrap();
        c.execute_batch(
            "CREATE TABLE thread_items(thread_id TEXT, data TEXT);\
             CREATE TABLE thread_turns(thread_id TEXT, turn_id TEXT, status TEXT, error_json TEXT, rollout_ordinal INTEGER, rollout_end_byte_offset INTEGER);\
             CREATE TABLE thread_future_cache(thread_id TEXT, val TEXT);\
             CREATE TABLE thread_history_projection_state(thread_id TEXT, next_rollout_byte_offset INTEGER, items_revision TEXT, items_revision_byte_offset INTEGER);\
             INSERT INTO thread_items VALUES('thread-v2','i1'),('other','keep');\
             INSERT INTO thread_future_cache VALUES('thread-v2','fc1'),('other','keep');\
             INSERT INTO thread_history_projection_state VALUES('thread-v2',500,'rev1',500);",
        )
        .unwrap();
        drop(c);

        let tm1 = root.join("turn_metadata_1.sqlite");
        let c = Connection::open(&tm1).unwrap();
        c.execute_batch(
            "CREATE TABLE turns(id INTEGER PRIMARY KEY, rollout TEXT NOT NULL, turn_id TEXT NOT NULL, position INTEGER NOT NULL, final_agent_ordinal INTEGER);\
             CREATE TABLE facts(turn INTEGER NOT NULL REFERENCES turns(id) ON DELETE CASCADE, ordinal INTEGER NOT NULL, fact_index INTEGER NOT NULL, item_id TEXT, payload BLOB);\
             INSERT INTO turns VALUES(1,'thread-v2','t1',6,4),(2,'other','t1',6,4);\
             INSERT INTO facts VALUES(1,4,0,'msg_a1',X'01'),(2,4,0,'msg_other',X'02');",
        )
        .unwrap();
        drop(c);

        let st6 = root.join("state_6.sqlite");
        let c = Connection::open(&st6).unwrap();
        c.execute_batch(
            "CREATE TABLE threads(id TEXT PRIMARY KEY, updated_at INTEGER, updated_at_ms INTEGER);\
             INSERT INTO threads VALUES('thread-v2', 100, 100000);",
        )
        .unwrap();
        drop(c);

        let p = CodexProvider::new(ProviderPaths {
            id: "codex".into(),
            name: "Codex".into(),
            short: "CX".into(),
            root,
            backup_root: d.path().join("backups"),
        });
        let lines = j::read_lines(&path).unwrap();
        let rev = p.revision("thread-v2").unwrap();
        let rep = p
            .call(
                "delete_single",
                &json!({"cid":"thread-v2","key":format!("0:b{}", lines[5].offset),"revision":rev}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(rep["deleted_count"], 1);
        validate_ordinals(&path).unwrap();

        let c = Connection::open(&proj2).unwrap();
        let items_cnt: i64 = c
            .query_row(
                "SELECT COUNT(*) FROM thread_items WHERE thread_id='thread-v2'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let future_cnt: i64 = c
            .query_row(
                "SELECT COUNT(*) FROM thread_future_cache WHERE thread_id='thread-v2'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let other_cnt: i64 = c
            .query_row(
                "SELECT COUNT(*) FROM thread_future_cache WHERE thread_id='other'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(items_cnt, 0);
        assert_eq!(future_cnt, 0);
        assert_eq!(other_cnt, 1);
        c.execute_batch("ALTER TABLE thread_items ADD COLUMN new_col TEXT;")
            .unwrap();
        c.execute(
            "INSERT INTO thread_items VALUES('thread-v2','stale','x')",
            [],
        )
        .unwrap();
        drop(c);

        let c = Connection::open(&tm1).unwrap();
        let tm_turns: i64 = c
            .query_row(
                "SELECT COUNT(*) FROM turns WHERE rollout='thread-v2'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let tm_facts: i64 = c
            .query_row("SELECT COUNT(*) FROM facts WHERE turn=1", [], |r| r.get(0))
            .unwrap();
        let tm_other: i64 = c
            .query_row("SELECT COUNT(*) FROM facts WHERE turn=2", [], |r| r.get(0))
            .unwrap();
        assert_eq!(tm_turns, 0);
        assert_eq!(tm_facts, 0);
        assert_eq!(tm_other, 1);
        drop(c);

        let c = Connection::open(&st6).unwrap();
        let (upd, upd_ms): (i64, i64) = c
            .query_row(
                "SELECT updated_at, updated_at_ms FROM threads WHERE id='thread-v2'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert!(upd > 100);
        assert!(upd_ms > 100000);
        drop(c);

        p.call(
            "restore",
            &json!({"backup_dir": rep["backup"]}),
            &OpContext::default(),
        )
        .unwrap();
        assert_eq!(fs::read(&path).unwrap(), original);
        let c = Connection::open(&proj2).unwrap();
        let after_restore_cnt: i64 = c
            .query_row(
                "SELECT COUNT(*) FROM thread_items WHERE thread_id='thread-v2'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(after_restore_cnt, 0);
    }

    #[test]
    fn delete_codex_0180_multi_mirrors_extension_async_input_and_paired_output() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("codex_sandbox");
        let path = root.join("sessions/2026/12/30/rollout-2026-12-30-thread-180.jsonl");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let rows = vec![
            json!({"ordinal":0,"type":"session_meta","payload":{"id":"thread-180","cwd":"/tmp/app"}}),
            json!({"ordinal":1,"type":"event_msg","payload":{"type":"task_started","turn_id":"t1"}}),
            json!({"ordinal":2,"type":"response_item","payload":{"type":"message","id":"u1","role":"user","content":[{"type":"input_text","text":"Work"}],"internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":3,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t1","item":{"type":"UserMessage","id":"u1-mirror","content":[{"type":"text","text":"Work"}]}}}),
            json!({"ordinal":4,"type":"response_item","payload":{"type":"custom_tool_call","id":"ctc1","call_id":"call_multi","name":"exec","input":"multi","internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":5,"type":"token_usage_record","payload":{}}),
            json!({"ordinal":6,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t1","item":{"type":"McpToolCall","id":"exec-m1"}}}),
            json!({"ordinal":7,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t1","item":{"type":"Extension","kind":"web.search","id":"exec-m2"}}}),
            json!({"ordinal":8,"type":"response_item","payload":{"type":"custom_tool_call_output","id":"ctco1","call_id":"call_multi","output":"ok","internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":9,"type":"event_msg","payload":{"type":"token_count","info":null}}),
            json!({"ordinal":10,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t1","item":{"type":"CommandExecution","id":"exec-tail1"}}}),
            json!({"ordinal":11,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t1","item":{"type":"CommandExecution","id":"exec-tail2"}}}),
            json!({"ordinal":12,"type":"response_item","payload":{"type":"function_call","id":"fc_async","call_id":"call_async","name":"request_user_input_async","arguments":"{}","internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":13,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t1","item":{"type":"AgentMessage","id":"call_async","content":[{"type":"Text","text":"Question?"}]}}}),
            json!({"ordinal":14,"type":"response_item","payload":{"type":"function_call_output","id":"fco_async","call_id":"call_async","output":"yes","internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":15,"type":"response_item","payload":{"type":"function_call","id":"fc_dyn","call_id":"call_dyn","name":"future_tool","arguments":"{}","internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":16,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t1","item":{"type":"DynamicToolCall","id":"dyn-1"}}}),
            json!({"ordinal":17,"type":"response_item","payload":{"type":"function_call_output","id":"fco_dyn","call_id":"call_dyn","output":"done","internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":18,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t1","item":{"type":"AgentMessage","id":"msg_final","content":[{"type":"Text","text":"All set"}]}}}),
            json!({"ordinal":19,"type":"response_item","payload":{"type":"message","id":"msg_final","role":"assistant","content":[{"type":"output_text","text":"All set"}],"internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":20,"type":"event_msg","payload":{"type":"task_complete","turn_id":"t1","last_agent_message":"All set"}}),
        ];
        let raw = rows
            .iter()
            .map(|v| serde_json::to_string(v).unwrap() + "\n")
            .collect::<String>();
        fs::write(&path, &raw).unwrap();
        let p = CodexProvider::new(ProviderPaths {
            id: "codex".into(),
            name: "Codex".into(),
            short: "CX".into(),
            root,
            backup_root: d.path().join("backups"),
        });
        let lines = j::read_lines(&path).unwrap();
        let rev = p.revision("thread-180").unwrap();
        p.call(
            "delete_batch",
            &json!({
                "cid":"thread-180",
                "keys":[
                    format!("0:b{}", lines[4].offset),
                    format!("0:b{}", lines[12].offset),
                    format!("0:b{}", lines[17].offset)
                ],
                "revision":rev
            }),
            &OpContext::default(),
        )
        .unwrap();
        validate_ordinals(&path).unwrap();
        let remaining: Vec<Value> = j::read_lines(&path)
            .unwrap()
            .into_iter()
            .map(|l| l.obj().unwrap())
            .collect();
        for forbidden in [
            "call_multi",
            "exec-m1",
            "exec-m2",
            "exec-tail1",
            "exec-tail2",
            "call_async",
            "call_dyn",
            "dyn-1",
            "fc_dyn",
            "fco_dyn",
        ] {
            let txt = serde_json::to_string(&remaining).unwrap();
            assert!(!txt.contains(forbidden), "unexpected leftover {forbidden}");
        }
        assert!(remaining.iter().any(|v| v["payload"]["id"] == "msg_final"));
        assert!(remaining
            .iter()
            .any(|v| v["payload"]["item"]["id"] == "msg_final"));
    }

    #[test]
    fn cut_head_and_cut_tail_preserve_codex_0180_turn_boundaries_and_preamble() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("codex_sandbox");
        let path = root.join("sessions/2026/12/30/rollout-2026-12-30-thread-turns.jsonl");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let rows = vec![
            json!({"ordinal":0,"type":"session_meta","payload":{"id":"thread-turns","cwd":"/tmp/app"}}),
            json!({"ordinal":1,"type":"event_msg","payload":{"type":"task_started","turn_id":"t1"}}),
            json!({"ordinal":2,"type":"turn_context","payload":{"turn_id":"t1"}}),
            json!({"ordinal":3,"type":"response_item","payload":{"type":"message","id":"u1","role":"user","content":[{"type":"input_text","text":"First"}],"internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":4,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t1","item":{"type":"UserMessage","id":"um1","content":[{"type":"text","text":"First"}]}}}),
            json!({"ordinal":5,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t1","item":{"type":"AgentMessage","id":"a1","content":[{"type":"Text","text":"Reply 1"}]}}}),
            json!({"ordinal":6,"type":"response_item","payload":{"type":"message","id":"a1","role":"assistant","content":[{"type":"output_text","text":"Reply 1"}],"internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":7,"type":"token_usage_record","payload":{}}),
            json!({"ordinal":8,"type":"event_msg","payload":{"type":"token_count","info":null}}),
            json!({"ordinal":9,"type":"event_msg","payload":{"type":"task_complete","turn_id":"t1","last_agent_message":"Reply 1"}}),
            json!({"ordinal":10,"type":"event_msg","payload":{"type":"thread_settings_applied","payload":{}}}),
            json!({"ordinal":11,"type":"event_msg","payload":{"type":"task_started","turn_id":"t2"}}),
            json!({"ordinal":12,"type":"response_item","payload":{"type":"additional_tools","role":"developer"}}),
            json!({"ordinal":13,"type":"response_item","payload":{"type":"message","id":"dev2","role":"developer","content":[{"type":"input_text","text":"dev instructions"}]}}),
            json!({"ordinal":14,"type":"response_item","payload":{"type":"message","id":"env2","role":"user","content":[{"type":"input_text","text":"<environment_context>win</environment_context>"}]}}),
            json!({"ordinal":15,"type":"world_state","payload":{}}),
            json!({"ordinal":16,"type":"turn_context","payload":{"turn_id":"t2"}}),
            json!({"ordinal":17,"type":"response_item","payload":{"type":"message","id":"u2","role":"user","content":[{"type":"input_text","text":"Second"}],"internal_chat_message_metadata_passthrough":{"turn_id":"t2"}}}),
            json!({"ordinal":18,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t2","item":{"type":"UserMessage","id":"um2","content":[{"type":"text","text":"Second"}]}}}),
            json!({"ordinal":19,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t2","item":{"type":"AgentMessage","id":"a2","content":[{"type":"Text","text":"Reply 2"}]}}}),
            json!({"ordinal":20,"type":"response_item","payload":{"type":"message","id":"a2","role":"assistant","content":[{"type":"output_text","text":"Reply 2"}],"internal_chat_message_metadata_passthrough":{"turn_id":"t2"}}}),
            json!({"ordinal":21,"type":"event_msg","payload":{"type":"task_complete","turn_id":"t2","last_agent_message":"Reply 2"}}),
        ];
        let raw = rows
            .iter()
            .map(|v| serde_json::to_string(v).unwrap() + "\n")
            .collect::<String>();
        fs::write(&path, &raw).unwrap();
        let original = fs::read(&path).unwrap();
        let p = CodexProvider::new(ProviderPaths {
            id: "codex".into(),
            name: "Codex".into(),
            short: "CX".into(),
            root,
            backup_root: d.path().join("backups"),
        });
        let lines = j::read_lines(&path).unwrap();
        let u2_key = format!("0:b{}", lines[17].offset);

        let pre_head = p
            .call(
                "preview_cut",
                &json!({"cid":"thread-turns","key":u2_key,"mode":"head"}),
                &OpContext::default(),
            )
            .unwrap();
        let rep_head = p
            .call(
                "apply_cut",
                &json!({"cid":"thread-turns","key":u2_key,"mode":"head","revision":pre_head["revision"]}),
                &OpContext::default(),
            )
            .unwrap();
        validate_ordinals(&path).unwrap();
        let after_head: Vec<Value> = j::read_lines(&path)
            .unwrap()
            .into_iter()
            .map(|l| l.obj().unwrap())
            .collect();
        assert_eq!(after_head[0]["type"], "session_meta");
        assert_eq!(after_head[1]["payload"]["type"], "task_started");
        assert_eq!(after_head[1]["payload"]["turn_id"], "t2");
        assert!(after_head.iter().any(|v| v["payload"]["id"] == "u2"));
        assert!(!after_head.iter().any(|v| v["payload"]["id"] == "u1"));

        p.call(
            "restore",
            &json!({"backup_dir":rep_head["backup"]}),
            &OpContext::default(),
        )
        .unwrap();
        assert_eq!(fs::read(&path).unwrap(), original);

        let pre_tail = p
            .call(
                "preview_cut",
                &json!({"cid":"thread-turns","key":u2_key,"mode":"tail"}),
                &OpContext::default(),
            )
            .unwrap();
        p.call(
            "apply_cut",
            &json!({"cid":"thread-turns","key":u2_key,"mode":"tail","revision":pre_tail["revision"]}),
            &OpContext::default(),
        )
        .unwrap();
        validate_ordinals(&path).unwrap();
        let after_tail: Vec<Value> = j::read_lines(&path)
            .unwrap()
            .into_iter()
            .map(|l| l.obj().unwrap())
            .collect();
        assert_eq!(
            after_tail.last().unwrap()["payload"]["type"],
            "task_complete"
        );
        assert_eq!(after_tail.last().unwrap()["payload"]["turn_id"], "t1");
        assert!(!after_tail.iter().any(|v| v["payload"]["id"] == "u2"));
    }

    #[test]
    fn edit_codex_0180_user_message_updates_mismatched_uuid_mirror_and_disambiguates_by_turn_id() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("codex_sandbox");
        let path = root.join("sessions/2026/12/30/rollout-2026-12-30-thread-edit.jsonl");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let rows = vec![
            json!({"ordinal":0,"type":"session_meta","payload":{"id":"thread-edit","cwd":"/tmp/app"}}),
            json!({"ordinal":1,"type":"response_item","payload":{"type":"message","id":"msg_u1","role":"user","content":[{"type":"input_text","text":"Repeat me"}],"internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":2,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t1","item":{"type":"UserMessage","id":"01a2c42f-diff-1","content":[{"type":"text","text":"Repeat me"}]}}}),
            json!({"ordinal":3,"type":"response_item","payload":{"type":"message","id":"msg_u2","role":"user","content":[{"type":"input_text","text":"Repeat me"}],"internal_chat_message_metadata_passthrough":{"turn_id":"t2"}}}),
            json!({"ordinal":4,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t2","item":{"type":"UserMessage","id":"01a2c42f-diff-2","content":[{"type":"text","text":"Repeat me"}]}}}),
        ];
        let raw = rows
            .iter()
            .map(|v| serde_json::to_string(v).unwrap() + "\n")
            .collect::<String>();
        fs::write(&path, &raw).unwrap();
        let p = CodexProvider::new(ProviderPaths {
            id: "codex".into(),
            name: "Codex".into(),
            short: "CX".into(),
            root,
            backup_root: d.path().join("backups"),
        });
        let lines = j::read_lines(&path).unwrap();
        let rev = p.revision("thread-edit").unwrap();
        p.call(
            "apply_edit",
            &json!({"cid":"thread-edit","key":format!("0:b{}", lines[1].offset),"revision":rev,"text":"Updated turn 1"}),
            &OpContext::default(),
        )
        .unwrap();
        let after: Vec<Value> = j::read_lines(&path)
            .unwrap()
            .into_iter()
            .map(|l| l.obj().unwrap())
            .collect();
        assert_eq!(after[1]["payload"]["content"][0]["text"], "Updated turn 1");
        assert_eq!(
            after[2]["payload"]["item"]["content"][0]["text"],
            "Updated turn 1"
        );
        assert_eq!(after[3]["payload"]["content"][0]["text"], "Repeat me");
        assert_eq!(
            after[4]["payload"]["item"]["content"][0]["text"],
            "Repeat me"
        );
    }

    #[test]
    fn zst_rollout_supports_full_lifecycle_edit_delete_cut_slim_lock_export_backup_restore() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("codex_sandbox");
        let tid = "01a2c42f-9fa8-7623-9efb-c1212712db9a";
        let zst_path = root.join(format!(
            "sessions/2026/12/30/rollout-2026-12-30-{tid}.jsonl.zst"
        ));
        fs::create_dir_all(zst_path.parent().unwrap()).unwrap();
        let big_out = "x".repeat(6 * 1024);
        let rows = vec![
            json!({"ordinal":0,"type":"session_meta","payload":{"id":tid,"cwd":"/tmp/zst-app"}}),
            json!({"ordinal":1,"type":"event_msg","payload":{"type":"task_started","turn_id":"t1"}}),
            json!({"ordinal":2,"type":"turn_context","payload":{"turn_id":"t1"}}),
            json!({"ordinal":3,"type":"response_item","payload":{"type":"message","id":"msg_u1","role":"user","content":[{"type":"input_text","text":"First zst question"}],"internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":4,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t1","item":{"type":"UserMessage","id":"u1-diff","content":[{"type":"text","text":"First zst question"}]}}}),
            json!({"ordinal":5,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t1","item":{"type":"Reasoning","id":"rs_1","summary_text":["think zst"]}}}),
            json!({"ordinal":6,"type":"response_item","payload":{"type":"reasoning","id":"rs_1","summary":[{"type":"summary_text","text":"think zst"}],"encrypted_content":"enc","internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":7,"type":"response_item","payload":{"type":"custom_tool_call","id":"ctc_1","call_id":"call_z1","name":"exec","input":"ls","internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":8,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t1","item":{"type":"CommandExecution","id":"exec-z1"}}}),
            json!({"ordinal":9,"type":"response_item","payload":{"type":"custom_tool_call_output","id":"ctco_1","call_id":"call_z1","output":big_out,"internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":10,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t1","item":{"type":"AgentMessage","id":"msg_a1","content":[{"type":"Text","text":"First zst answer"}]}}}),
            json!({"ordinal":11,"type":"response_item","payload":{"type":"message","id":"msg_a1","role":"assistant","content":[{"type":"output_text","text":"First zst answer"}],"internal_chat_message_metadata_passthrough":{"turn_id":"t1"}}}),
            json!({"ordinal":12,"type":"event_msg","payload":{"type":"task_complete","turn_id":"t1","last_agent_message":"First zst answer"}}),
            json!({"ordinal":13,"type":"event_msg","payload":{"type":"task_started","turn_id":"t2"}}),
            json!({"ordinal":14,"type":"turn_context","payload":{"turn_id":"t2"}}),
            json!({"ordinal":15,"type":"response_item","payload":{"type":"message","id":"msg_u2","role":"user","content":[{"type":"input_text","text":"Second zst question"}],"internal_chat_message_metadata_passthrough":{"turn_id":"t2"}}}),
            json!({"ordinal":16,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t2","item":{"type":"UserMessage","id":"u2-diff","content":[{"type":"text","text":"Second zst question"}]}}}),
            json!({"ordinal":17,"type":"event_msg","payload":{"type":"item_completed","turn_id":"t2","item":{"type":"AgentMessage","id":"msg_a2","content":[{"type":"Text","text":"Second zst answer"}]}}}),
            json!({"ordinal":18,"type":"response_item","payload":{"type":"message","id":"msg_a2","role":"assistant","content":[{"type":"output_text","text":"Second zst answer"}],"internal_chat_message_metadata_passthrough":{"turn_id":"t2"}}}),
            json!({"ordinal":19,"type":"event_msg","payload":{"type":"task_complete","turn_id":"t2","last_agent_message":"Second zst answer"}}),
        ];
        let raw_plain = rows
            .iter()
            .map(|v| serde_json::to_string(v).unwrap() + "\n")
            .collect::<String>();
        let encoded = zstd::stream::encode_all(raw_plain.as_bytes(), 3).unwrap();
        fs::write(&zst_path, &encoded).unwrap();
        fs::write(
            root.join("session_index.jsonl"),
            format!("{{\"id\":\"{tid}\",\"thread_name\":\"Compressed Chat\"}}\n"),
        )
        .unwrap();

        let read_zst_rows = |p: &Path| -> Vec<Value> {
            let plain = zstd::stream::decode_all(File::open(p).unwrap()).unwrap();
            plain
                .split(|&b| b == b'\n')
                .filter(|l| !l.is_empty())
                .map(|l| serde_json::from_slice(l).unwrap())
                .collect()
        };

        let p = CodexProvider::new(ProviderPaths {
            id: "codex".into(),
            name: "Codex".into(),
            short: "CX".into(),
            root: root.clone(),
            backup_root: d.path().join("backups"),
        });

        let convs = p.list().unwrap();
        assert_eq!(convs.len(), 1);
        assert_eq!(convs[0]["id"], tid);
        assert_eq!(convs[0]["title"], "Compressed Chat");
        assert_eq!(convs[0]["writable"], true);
        assert!(convs[0]["badge"].as_str().unwrap().contains("zst"));

        let view = p
            .call(
                "entries",
                &json!({"cid":tid,"include_tools":true,"limit":80}),
                &OpContext::default(),
            )
            .unwrap();
        let items: Vec<Value> = view["turns"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|t| t["items"].as_array().unwrap().iter().cloned())
            .collect();
        let u1_key = items
            .iter()
            .find(|it| it["text"] == "First zst question")
            .unwrap()["key"]
            .as_str()
            .unwrap()
            .to_owned();
        let u2_key = items
            .iter()
            .find(|it| it["text"] == "Second zst question")
            .unwrap()["key"]
            .as_str()
            .unwrap()
            .to_owned();
        let a2_key = items
            .iter()
            .find(|it| it["text"] == "Second zst answer")
            .unwrap()["key"]
            .as_str()
            .unwrap()
            .to_owned();
        let ctc_key = items.iter().find(|it| it["label"] == "exec").unwrap()["key"]
            .as_str()
            .unwrap()
            .to_owned();

        assert_eq!(
            p.read_entry_text(tid, &u1_key).unwrap().as_deref(),
            Some("First zst question")
        );
        let mut visited_count = 0usize;
        p.visit_entries(tid, &mut |_| {
            visited_count += 1;
            true
        })
        .unwrap();
        let mut sized_count = 0usize;
        p.visit_entry_sizes(tid, &mut |_| {
            sized_count += 1;
            true
        })
        .unwrap();
        assert_eq!(visited_count, sized_count);
        assert!(visited_count >= 6);

        let exported = p
            .call(
                "export_chat",
                &json!({"cid":tid,"include_tools":true}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(exported["meta"]["directory"], "/tmp/zst-app");
        assert_eq!(exported["meta"]["title"], "Compressed Chat");

        let pre_edit = p
            .call(
                "edit_preview",
                &json!({"cid":tid,"key":u1_key}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(pre_edit["text"], "First zst question");
        let edit_rep = p
            .call(
                "apply_edit",
                &json!({"cid":tid,"key":u1_key,"revision":pre_edit["revision"],"text":"Edited zst question"}),
                &OpContext::default(),
            )
            .unwrap();
        let after_edit = read_zst_rows(&zst_path);
        assert_eq!(
            after_edit[3]["payload"]["content"][0]["text"],
            "Edited zst question"
        );
        assert_eq!(
            after_edit[4]["payload"]["item"]["content"][0]["text"],
            "Edited zst question"
        );
        p.call(
            "restore",
            &json!({"backup_dir":edit_rep["backup"]}),
            &OpContext::default(),
        )
        .unwrap();
        assert_eq!(fs::read(&zst_path).unwrap(), encoded);

        let rev = p.revision(tid).unwrap();
        let del_rep = p
            .call(
                "delete_batch",
                &json!({"cid":tid,"keys":[ctc_key, a2_key],"revision":rev}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(del_rep["deleted_count"], 2);
        let after_del = read_zst_rows(&zst_path);
        for (idx, row) in after_del.iter().enumerate() {
            assert_eq!(row["ordinal"].as_u64(), Some(idx as u64));
        }
        let after_del_str = serde_json::to_string(&after_del).unwrap();
        assert!(!after_del_str.contains("call_z1"));
        assert!(!after_del_str.contains("exec-z1"));
        assert!(!after_del_str.contains("msg_a2"));
        p.call(
            "restore",
            &json!({"backup_dir":del_rep["backup"]}),
            &OpContext::default(),
        )
        .unwrap();
        assert_eq!(fs::read(&zst_path).unwrap(), encoded);

        let pre_cut = p
            .call(
                "preview_cut",
                &json!({"cid":tid,"key":u2_key,"mode":"head"}),
                &OpContext::default(),
            )
            .unwrap();
        let cut_rep = p
            .call(
                "apply_cut",
                &json!({"cid":tid,"key":u2_key,"mode":"head","revision":pre_cut["revision"]}),
                &OpContext::default(),
            )
            .unwrap();
        let after_cut = read_zst_rows(&zst_path);
        assert_eq!(after_cut[1]["payload"]["type"], "task_started");
        assert_eq!(after_cut[1]["payload"]["turn_id"], "t2");
        for (idx, row) in after_cut.iter().enumerate() {
            assert_eq!(row["ordinal"].as_u64(), Some(idx as u64));
        }
        p.call(
            "restore",
            &json!({"backup_dir":cut_rep["backup"]}),
            &OpContext::default(),
        )
        .unwrap();
        assert_eq!(fs::read(&zst_path).unwrap(), encoded);

        let slim_pre = p
            .call(
                "preview_slim",
                &json!({"cid":tid,"remove_thinking":true,"trim_heavy_tools":true,"tool_threshold_kb":4}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(slim_pre["thinking_count"], 1);
        assert_eq!(slim_pre["heavy_tool_count"], 1);
        let slim_rep = p
            .call(
                "apply_slim",
                &json!({"cid":tid,"remove_thinking":true,"trim_heavy_tools":true,"tool_threshold_kb":4}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(slim_rep["thinking_removed"], 1);
        assert_eq!(slim_rep["tools_trimmed"], 1);
        let after_slim = read_zst_rows(&zst_path);
        assert!(!after_slim
            .iter()
            .any(|v| v["payload"]["type"] == "reasoning"));
        p.call(
            "restore",
            &json!({"backup_dir":slim_rep["backup"]}),
            &OpContext::default(),
        )
        .unwrap();
        assert_eq!(fs::read(&zst_path).unwrap(), encoded);

        p.call(
            "lock_chat",
            &json!({"cid":tid,"message":"Blocked zst","code":"cyber_policy"}),
            &OpContext::default(),
        )
        .unwrap();
        assert_eq!(p.detect_block(tid).unwrap().unwrap()["code"], "cyberPolicy");
        p.call("unlock_chat", &json!({"cid":tid}), &OpContext::default())
            .unwrap();
        assert!(p.detect_block(tid).unwrap().is_none());

        let del_conv = p
            .call("delete_conv", &json!({"cid":tid}), &OpContext::default())
            .unwrap();
        assert!(!zst_path.exists());
        let bdir = PathBuf::from(del_conv["backup"].as_str().unwrap());
        let backups = p
            .call("backups", &json!({"cid":tid}), &OpContext::default())
            .unwrap();
        let entry_row = &backups["groups"][0]["backups"][0];
        assert_eq!(entry_row["inspectable"], true);
        let bview = p
            .call(
                "backup_entries",
                &json!({"backup_dir":bdir,"include_tools":false}),
                &OpContext::default(),
            )
            .unwrap();
        assert!(bview["page_msgs"].as_u64().unwrap() >= 4);

        let plain_twin = zst_path.with_extension("");
        fs::write(&plain_twin, raw_plain.as_bytes()).unwrap();
        p.call(
            "restore",
            &json!({"backup_dir":bdir}),
            &OpContext::default(),
        )
        .unwrap();
        assert!(zst_path.is_file());
        assert!(!plain_twin.exists());
    }

    #[test]
    fn all_files_deduplicates_plain_jsonl_over_zst_twin() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("codex_sandbox");
        let dir = root.join("sessions/2026/12/30");
        fs::create_dir_all(&dir).unwrap();
        let plain = dir.join("rollout-2026-12-30-dup-id.jsonl");
        let zst = dir.join("rollout-2026-12-30-dup-id.jsonl.zst");
        let row = "{\"ordinal\":0,\"type\":\"session_meta\",\"payload\":{\"id\":\"dup-id\",\"cwd\":\"/tmp\"}}\n";
        fs::write(&plain, row).unwrap();
        fs::write(&zst, zstd::stream::encode_all(row.as_bytes(), 3).unwrap()).unwrap();
        let p = CodexProvider::new(ProviderPaths {
            id: "codex".into(),
            name: "Codex".into(),
            short: "CX".into(),
            root,
            backup_root: d.path().join("backups"),
        });
        let files = p.files("dup-id").unwrap();
        assert_eq!(files, vec![plain]);
    }
}
