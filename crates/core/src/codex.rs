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
    sync::{Mutex, OnceLock},
    time::{Duration, UNIX_EPOCH},
};
const TABLES: [&str; 4] = [
    "thread_items",
    "thread_turns",
    "thread_realtime_items",
    "thread_history_projection_state",
];
const PAGE_BYTE_BUDGET: usize = 2 * 1024 * 1024;

pub struct CodexProvider {
    paths: ProviderPaths,
    path_cache: Mutex<HashMap<String, Vec<PathBuf>>>,
    title_cache: Mutex<HashMap<PathBuf, (u64, u128, String, String)>>,
    index_cache: Mutex<Option<(u64, u128, HashMap<String, String>)>>,
}
impl CodexProvider {
    pub fn new(paths: ProviderPaths) -> Self {
        Self {
            paths,
            path_cache: Mutex::new(HashMap::new()),
            title_cache: Mutex::new(HashMap::new()),
            index_cache: Mutex::new(None),
        }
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
    fn projection(&self) -> PathBuf {
        self.paths.root.join("thread_history_1.sqlite")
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
    fn all_files(&self) -> Vec<PathBuf> {
        j::paths(&self.sessions(), "jsonl")
            .into_iter()
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("rollout-"))
            })
            .collect()
    }
    fn cached_file_meta(&self, p: &Path) -> Result<(String, String, u64, f64)> {
        let meta = p.metadata()?;
        let len = meta.len();
        let mtime_dur = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok());
        let nanos = mtime_dur.map(|d| d.as_nanos()).unwrap_or(0);
        let ts = mtime_dur.map(|d| d.as_secs_f64()).unwrap_or(0.);
        if let Some((id, stamp)) = self
            .title_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(p)
            .and_then(|(l, m, id, st)| (*l == len && *m == nanos).then(|| (id.clone(), st.clone())))
        {
            return Ok((id, stamp, len, ts));
        }
        let (id, stamp) = file_meta(p)?;
        self.title_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(p.to_path_buf(), (len, nanos, id.clone(), stamp.clone()));
        Ok((id, stamp, len, ts))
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
        let mut groups = HashMap::<String, Vec<PathBuf>>::new();
        for p in self.all_files() {
            if let Ok((id, _, _, _)) = self.cached_file_meta(&p) {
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
            if let Some(cached_paths) = self
                .path_cache
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(cid)
                .cloned()
            {
                for p in &cached_paths {
                    if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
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
        self.list()
            .unwrap_or_default()
            .into_iter()
            .find(|v| j::s(v, "id") == cid)
            .map(|v| j::s(&v, "title").into())
            .unwrap_or_else(|| cid.into())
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
        if self.projection().is_file() {
            let probe = (|| -> Result<()> {
                let c = Connection::open(self.projection())?;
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
        Ok(None)
    }
    fn cached_index_titles(&self) -> Result<HashMap<String, String>> {
        let idx = self.index();
        let Ok(meta) = idx.metadata() else {
            return Ok(HashMap::new());
        };
        if !meta.is_file() {
            return Ok(HashMap::new());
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
                return Ok(map.clone());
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
        *self.index_cache.lock().unwrap_or_else(|e| e.into_inner()) =
            Some((len, mtime_nanos, titles.clone()));
        Ok(titles)
    }
    fn list(&self) -> Result<Vec<Value>> {
        let (titles_res, files) = std::thread::scope(|s| {
            let h_titles = s.spawn(|| self.cached_index_titles());
            let h_files = s.spawn(|| self.all_files());
            (h_titles.join().unwrap(), h_files.join().unwrap())
        });
        let titles = titles_res?;
        let stats: Vec<Option<(u64, u128, f64)>> = if files.len() >= 16 {
            j::parallel_for_each(&files, |p| {
                let meta = p.metadata().ok()?;
                let len = meta.len();
                let mtime_dur = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok());
                let nanos = mtime_dur.map(|d| d.as_nanos()).unwrap_or(0);
                let ts = mtime_dur.map(|d| d.as_secs_f64()).unwrap_or(0.);
                Some((len, nanos, ts))
            })
        } else {
            files
                .iter()
                .map(|p| {
                    let meta = p.metadata().ok()?;
                    let len = meta.len();
                    let mtime_dur = meta
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok());
                    let nanos = mtime_dur.map(|d| d.as_nanos()).unwrap_or(0);
                    let ts = mtime_dur.map(|d| d.as_secs_f64()).unwrap_or(0.);
                    Some((len, nanos, ts))
                })
                .collect()
        };
        let mut ids: Vec<Option<String>> = vec![None; files.len()];
        let mut misses: Vec<usize> = Vec::new();
        {
            let cache = self.title_cache.lock().unwrap_or_else(|e| e.into_inner());
            for (idx, p) in files.iter().enumerate() {
                let Some((len, nanos, _)) = stats[idx] else {
                    continue;
                };
                if let Some((l, m, id, _)) = cache.get(p) {
                    if *l == len && *m == nanos {
                        ids[idx] = Some(id.clone());
                        continue;
                    }
                }
                misses.push(idx);
            }
        }
        if !misses.is_empty() {
            let parsed = if misses.len() >= 8 {
                j::parallel_for_each(&misses, |&idx| (idx, file_meta(&files[idx]).ok()))
            } else {
                misses
                    .iter()
                    .map(|&idx| (idx, file_meta(&files[idx]).ok()))
                    .collect()
            };
            let mut cache = self.title_cache.lock().unwrap_or_else(|e| e.into_inner());
            for (idx, res) in parsed {
                if let (Some((len, nanos, _)), Some((id, stamp))) = (stats[idx], res) {
                    cache.insert(files[idx].clone(), (len, nanos, id.clone(), stamp));
                    ids[idx] = Some(id);
                }
            }
        }
        let mut groups = BTreeMap::<String, Vec<(PathBuf, u64, f64)>>::new();
        for ((p, st), id) in files.into_iter().zip(stats).zip(ids) {
            if let (Some((len, _, ts)), Some(id)) = (st, id) {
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
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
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
            out.push(json!({"provider":"codex","id":cid,"title":title,"subtitle":format!("rollout-файлов: {count}{}",if count==1{""}else{" (только чтение)"}),"badge":format!("{count} ф."),"size":size,"mtime":j::display_time(time),"mtime_ts":time,"writable":self.test_mode()||count==1}));
        }
        out.sort_by(|a, b| {
            b["mtime_ts"]
                .as_f64()
                .partial_cmp(&a["mtime_ts"].as_f64())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Ok(out)
    }
    fn entries(&self, data: &Value) -> Result<Value> {
        let cid = j::required(data, "cid")?;
        let files = self.files(cid)?;
        let writable = self.writable_files(&files);
        let (items, cursor, msgs, has_newer) =
            if let Some(around) = data["around_key"].as_str().filter(|s| !s.is_empty()) {
                read_page_around(&files, data, writable, around)?
            } else {
                let (items, cursor, msgs) = read_page(&files, data, writable)?;
                (items, cursor, msgs, false)
            };
        let lock = self.probe_lock_files(Some(&files))?;
        let mut resp = json!({"provider":"codex","cid":cid,"turns":j::turns(items),"page_msgs":msgs,"total_label":format!("загружено: {msgs}"),"cursor":cursor,"has_more":cursor.is_some(),"writable":writable,"file_locked":lock.is_some(),"lock_reason":lock.unwrap_or_default(),"blocked_info":self.detect_block_files(cid,&files)?,"block_presets":block_presets()});
        if has_newer {
            resp["has_newer"] = json!(true);
        }
        Ok(resp)
    }
    fn edit_preview(&self, data: &Value) -> Result<Value> {
        let cid = j::required(data, "cid")?;
        let files = self.files(cid)?;
        let rev = self.revision_files(&files)?;
        let (fi, off) = byte_key(&files, j::required(data, "key")?)?;
        let row = j::read_at(&files[fi], off)?.obj()?;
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
        let ranges = cut_ranges(&files, j::required(data, "key")?, mode)?;
        let raw = cut_report(cid, mode, &files, &ranges)?;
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
        if !self.projection().is_file() {
            return Ok(());
        }
        let src = Connection::open_with_flags(self.projection(), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        src.busy_timeout(Duration::from_millis(1000))?;
        let dst = Connection::open(dest)?;
        src.execute_batch("BEGIN")?;
        dst.execute_batch("BEGIN")?;
        for table in TABLES {
            let sql: String = src
                .query_row(
                    "SELECT sql FROM sqlite_master WHERE type='table' AND name=?",
                    [table],
                    |r| r.get(0),
                )
                .with_context(|| format!("Не найдена таблица проекции: {table}"))?;
            dst.execute_batch(&sql)?;
            let mut stmt = src.prepare(&format!("SELECT * FROM \"{table}\" WHERE thread_id=?"))?;
            let cols = stmt.column_count();
            let mut rows = stmt.query([cid])?;
            let insert = format!(
                "INSERT INTO \"{table}\" VALUES ({})",
                vec!["?"; cols].join(",")
            );
            while let Some(row) = rows.next()? {
                let values: Vec<rusqlite::types::Value> = (0..cols)
                    .map(|i| row.get(i))
                    .collect::<std::result::Result<_, _>>()?;
                dst.execute(&insert, params_from_iter(values))?;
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
            let stems: Vec<_> = files
                .iter()
                .filter_map(|p| p.file_stem().and_then(|s| s.to_str()))
                .collect();
            let idx: Vec<_> = j::read_lines(&self.index())?
                .into_iter()
                .filter(|l| {
                    l.obj().is_ok_and(|v| {
                        let id = j::s(&v, "id");
                        id == cid || (!id.is_empty() && stems.iter().any(|s| s.contains(id)))
                    })
                })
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
    fn projection_connection(&self) -> Result<Option<Connection>> {
        if !self.projection().is_file() {
            return Ok(None);
        }
        let c = Connection::open(self.projection())?;
        c.busy_timeout(Duration::from_secs(3))?;
        Ok(Some(c))
    }
    fn sync_state_db_delete(&self, cid: &str) {
        let db = self.paths.root.join("state_5.sqlite");
        if !db.is_file() {
            return;
        }
        if let Ok(c) = Connection::open(&db) {
            let _ = c.busy_timeout(Duration::from_millis(3000));
            let _ = c.execute("DELETE FROM threads WHERE id = ?", [cid]);
            let _ = c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        }
    }
    fn sync_state_db_touch(&self, cid: &str) {
        let db = self.paths.root.join("state_5.sqlite");
        if !db.is_file() {
            return;
        }
        if let Ok(c) = Connection::open(&db) {
            let _ = c.busy_timeout(Duration::from_millis(1000));
            let now_ts = Utc::now().timestamp();
            let _ = c.execute(
                "UPDATE threads SET updated_at = ? WHERE id = ?",
                params![now_ts, cid],
            );
            let _ = c.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");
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
        let key = j::required(data, "key")?;
        let (fi, off) = byte_key(&files, key)?;
        for p in &files {
            validate_ordinals(p)?;
        }
        let ranges = if mode == "edit" {
            Vec::new()
        } else {
            cut_ranges(&files, key, mode)?
        };
        if mode == "head"
            && files.len() > 1
            && j::read_at(&files[fi], 0)?.obj()?.get("ordinal").is_some()
        {
            bail!("Обрезка начала многосегментного треда пока не поддерживается")
        };
        if mode == "tail" && files.len() == 1 && ranges.iter().any(|r| r.1 == 0) {
            bail!("Удаление всего файла треда не поддерживается")
        }
        let mut report = if mode == "edit" {
            json!({"thread":cid,"mode":"edit"})
        } else {
            cut_report(cid, mode, &files, &ranges)?
        };
        if files.len() == 1 {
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
                if let Some(c) = &con {
                    c.execute_batch("BEGIN IMMEDIATE")?;
                }
                ctx.phase("cut");
                let result = (|| -> Result<Value> {
                    guards[0].truncate_at(cut_off)?;
                    let mut counts = serde_json::Map::new();
                    if let Some(c) = &con {
                        for table in TABLES {
                            let count = c.execute(
                                &format!("DELETE FROM \"{table}\" WHERE thread_id=?"),
                                [cid],
                            )?;
                            counts.insert(table.into(), json!(count));
                        }
                        c.execute_batch("COMMIT")?;
                        wal_checkpoint_truncate(c);
                    }
                    Ok(Value::Object(counts))
                })();
                match result {
                    Ok(counts) => {
                        report["projection"] = counts;
                    }
                    Err(error) => {
                        if let Some(c) = &con {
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
                self.sync_state_db_touch(cid);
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
                if let Some(c) = &con {
                    c.execute_batch("BEGIN IMMEDIATE")?;
                }
                ctx.phase("edit");
                let result = (|| -> Result<Value> {
                    guards[0].write_tail_bytes(tail_off, &new_tail)?;
                    let mut counts = serde_json::Map::new();
                    if let Some(c) = &con {
                        for table in TABLES {
                            let count = c.execute(
                                &format!("DELETE FROM \"{table}\" WHERE thread_id=?"),
                                [cid],
                            )?;
                            counts.insert(table.into(), json!(count));
                        }
                        c.execute_batch("COMMIT")?;
                        wal_checkpoint_truncate(c);
                    }
                    Ok(Value::Object(counts))
                })();
                match result {
                    Ok(counts) => {
                        report["projection"] = counts;
                    }
                    Err(error) => {
                        if let Some(c) = &con {
                            let _ = c.execute_batch("ROLLBACK");
                        }
                        let _ = guards[0].write_tail_bytes(tail_off, &old_tail);
                        return Err(error);
                    }
                }
                drop(guards);
                self.sync_state_db_touch(cid);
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
        let mut candidates: Vec<Option<tempfile::NamedTempFile>> = Vec::new();
        for (idx, p) in files.iter().enumerate() {
            let mut tmp = tempfile::NamedTempFile::new_in(p.parent().unwrap())?;
            if mode == "edit" {
                if idx == fi {
                    let text = j::s(data, "text");
                    if text.trim().is_empty() {
                        bail!("Пустой текст, сохранение не выполнено.")
                    }
                    let r = edit_candidate(p, tmp.as_file_mut(), off, text)?;
                    report
                        .as_object_mut()
                        .unwrap()
                        .extend(r.as_object().unwrap().clone());
                } else {
                    std::io::copy(&mut File::open(p)?, tmp.as_file_mut())?;
                }
            } else {
                let my: Vec<_> = ranges.iter().filter(|r| r.0 == idx).copied().collect();
                if my
                    .iter()
                    .any(|r| r.1 == 0 && r.2 == p.metadata().map(|m| m.len()).unwrap_or(0))
                {
                    candidates.push(None);
                    continue;
                }
                cut_candidate(p, tmp.as_file_mut(), &my, mode == "head" && idx == fi)?;
            }
            tmp.as_file().sync_all()?;
            candidates.push(Some(tmp));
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
        if let Some(c) = &con {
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
                if let Some(c) = candidate {
                    changed.push(i);
                    guards[i].replace_from(c.path())?;
                }
            }
            let mut counts = serde_json::Map::new();
            if let Some(c) = &con {
                for table in TABLES {
                    let count =
                        c.execute(&format!("DELETE FROM \"{table}\" WHERE thread_id=?"), [cid])?;
                    counts.insert(table.into(), json!(count));
                }
                c.execute_batch("COMMIT")?;
                wal_checkpoint_truncate(c);
            }
            Ok(Value::Object(counts))
        })();
        match result {
            Ok(counts) => {
                report["projection"] = counts;
            }
            Err(error) => {
                if let Some(c) = &con {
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
        drop(guards);
        self.sync_state_db_touch(cid);
        let mut removed_any_file = false;
        for (i, candidate) in candidates.iter().enumerate() {
            if candidate.is_none() {
                fs::remove_file(&files[i])?;
                removed_any_file = true;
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
        let mut by_file: BTreeMap<usize, BTreeSet<u64>> = BTreeMap::new();
        for key in &raw_keys {
            let (fi, off) = byte_key(&files, key)?;
            if off == 0 {
                bail!("Нельзя удалить метаданные сессии")
            }
            by_file.entry(fi).or_default().insert(off);
        }
        for &fi in by_file.keys() {
            validate_ordinals(&files[fi])?;
        }
        let tag = if batch { "del_batch" } else { "del_single" };
        let warns = vec![if self.test_mode() {
            "ТЕСТ-РЕЖИМ: изменения пишутся в песочницу."
        } else {
            "После изменения заново откройте тред в Codex; перестроение проекции может занять время."
        }];
        let clear_projection = |c: &Connection| -> Result<()> {
            for table in TABLES {
                let exists: bool = c
                    .query_row(
                        "SELECT 1 FROM sqlite_master WHERE type='table' AND name=?",
                        [table],
                        |_| Ok(true),
                    )
                    .optional()
                    .ok()
                    .flatten()
                    .unwrap_or(false);
                if exists {
                    let _ = c.execute(&format!("DELETE FROM \"{table}\" WHERE thread_id=?"), [cid]);
                }
            }
            Ok(())
        };

        let mut plans_by_file: BTreeMap<usize, DeleteFilePlan> = BTreeMap::new();
        for (&fi, offsets) in &by_file {
            plans_by_file.insert(fi, resolve_delete_plan_for_file(&files[fi], offsets)?);
        }
        let deleted_keys: Vec<String> = by_file
            .iter()
            .flat_map(|(&fi, offsets)| offsets.iter().map(move |&off| format!("{fi}:b{off}")))
            .collect();

        if files.len() == 1 {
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
                        let mut v: Value = serde_json::from_slice(raw)?;
                        if v["ordinal"].as_u64() != Some(ord) {
                            v["ordinal"] = json!(ord);
                            let ending = j::ending(raw);
                            new_tail.extend_from_slice(&serde_json::to_vec(&v)?);
                            new_tail.extend_from_slice(ending);
                        } else {
                            new_tail.extend_from_slice(raw);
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
                if let Some(c) = &con {
                    c.execute_batch("BEGIN IMMEDIATE")?;
                }
                ctx.phase("cut");
                let res = (|| -> Result<()> {
                    guards[0].write_tail_bytes(min_off, &new_tail)?;
                    if let Some(c) = &con {
                        clear_projection(c)?;
                        c.execute_batch("COMMIT")?;
                        wal_checkpoint_truncate(c);
                    }
                    Ok(())
                })();
                if let Err(error) = res {
                    if let Some(c) = &con {
                        let _ = c.execute_batch("ROLLBACK");
                    }
                    let _ = guards[0].write_tail_bytes(min_off, &old_tail);
                    return Err(error);
                }
                drop(guards);
                self.sync_state_db_touch(cid);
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
        let mut tail_plans: Vec<(usize, u64, File)> = Vec::new();
        for (&fi, plan) in &plans_by_file {
            let p = &files[fi];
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
            let mut tmp = tempfile::tempfile()?;
            {
                let mut src = File::open(p)?;
                src.seek(SeekFrom::Start(min_off))?;
                let mut reader = BufReader::with_capacity(256 * 1024, src);
                let mut writer = BufWriter::with_capacity(256 * 1024, &mut tmp);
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
                        if let Some(ord) = next_ordinal {
                            v["ordinal"] = json!(ord);
                            next_ordinal = Some(ord + 1);
                        }
                        let ending = j::ending(&raw).to_vec();
                        let ser = serde_json::to_vec(&v)?;
                        writer.write_all(&ser)?;
                        writer.write_all(&ending)?;
                        continue;
                    }
                    if let Some(ord) = next_ordinal {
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
                        next_ordinal = Some(ord + 1);
                    } else {
                        writer.write_all(&raw)?;
                    }
                }
                writer.flush()?;
            }
            tail_plans.push((fi, min_off, tmp));
        }
        let mut undo_files: Vec<(usize, u64, tempfile::NamedTempFile)> = Vec::new();
        if backup.is_none() {
            for &(fi, min_off, _) in &tail_plans {
                let mut t = tempfile::NamedTempFile::new_in(files[fi].parent().unwrap())?;
                let mut src = File::open(&files[fi])?;
                src.seek(SeekFrom::Start(min_off))?;
                let mut buf = vec![0u8; 256 * 1024];
                loop {
                    let n = src.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    t.write_all(&buf[..n])?;
                }
                t.as_file().sync_all()?;
                undo_files.push((fi, min_off, t));
            }
        }
        let con = self.projection_connection()?;
        if let Some(c) = &con {
            c.execute_batch("BEGIN IMMEDIATE")?;
        }
        ctx.phase("cut");
        let mut written_files: Vec<usize> = Vec::new();
        let res = (|| -> Result<()> {
            for (fi, min_off, tmp) in &mut tail_plans {
                written_files.push(*fi);
                guards[*fi].replace_tail_from_file(*min_off, tmp)?;
            }
            if let Some(c) = &con {
                clear_projection(c)?;
                c.execute_batch("COMMIT")?;
                wal_checkpoint_truncate(c);
            }
            Ok(())
        })();
        if let Err(error) = res {
            if let Some(c) = &con {
                let _ = c.execute_batch("ROLLBACK");
            }
            for fi in written_files {
                if let Some(bdir) = &backup {
                    let rel = files[fi].strip_prefix(self.sessions())?;
                    let saved = bdir.join("sessions").join(rel);
                    if saved.is_file() {
                        let _ = guards[fi].replace_from(&saved);
                    }
                } else if let Some((_, min_off, u)) = undo_files.iter().find(|(i, _, _)| *i == fi) {
                    if let Ok(mut f) = File::open(u.path()) {
                        let _ = guards[fi].replace_tail_from_file(*min_off, &mut f);
                    }
                }
            }
            return Err(error);
        }
        drop(guards);
        self.sync_state_db_touch(cid);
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
                let stems: Vec<_> = files
                    .iter()
                    .filter_map(|p| p.file_stem().and_then(|s| s.to_str()))
                    .collect();
                j::read_lines(&self.index())?
                    .into_iter()
                    .filter(|l| {
                        l.obj().is_ok_and(|v| {
                            let id = j::s(&v, "id");
                            id == cid || (!id.is_empty() && stems.iter().any(|s| s.contains(id)))
                        })
                    })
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
        if let Some(c) = self.projection_connection()? {
            c.execute_batch("BEGIN IMMEDIATE")?;
            for table in TABLES {
                c.execute(&format!("DELETE FROM \"{table}\" WHERE thread_id=?"), [cid])?;
            }
            c.execute_batch("COMMIT")?;
            wal_checkpoint_truncate(&c);
        }
        drop(guards);
        let backup = if let Some((bdir, phash, idx_lines)) = prepared_bdir {
            let mut hashes = serde_json::Map::new();
            let mut sizes = serde_json::Map::new();
            let mut any_moved = false;
            let mut moved_pairs: Vec<(PathBuf, PathBuf)> = Vec::new();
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
                    }
                }
                Ok(())
            })();
            if let Err(err) = move_res {
                for (orig, moved_dst) in moved_pairs {
                    let _ = fs::rename(&moved_dst, &orig);
                }
                return Err(err);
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
            Some(bdir)
        } else {
            for p in &files {
                fs::remove_file(p)?;
            }
            None
        };
        self.invalidate_paths(Some(cid));
        if self.index().is_file() {
            let stems: Vec<_> = files
                .iter()
                .filter_map(|p| p.file_stem().and_then(|s| s.to_str()))
                .collect();
            let kept: Vec<_> = j::read_lines(&self.index())?
                .into_iter()
                .filter(|l| {
                    !l.obj().is_ok_and(|v| {
                        let id = j::s(&v, "id");
                        id == cid || (!id.is_empty() && stems.iter().any(|s| s.contains(id)))
                    })
                })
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
        let mut files = j::paths(&bdir.join("sessions"), "jsonl")
            .into_iter()
            .filter(|p| {
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .starts_with("rollout-")
            })
            .collect::<Vec<_>>();
        if files.is_empty() {
            files = j::paths(bdir, "jsonl")
                .into_iter()
                .filter(|p| {
                    p.parent() == Some(bdir)
                        && p.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .starts_with("rollout")
                })
                .collect();
        }
        files
    }
    fn backups(&self, data: &Value) -> Result<Value> {
        let cid = j::s(data, "cid");
        if !cid.is_empty() {
            j::valid_id(cid)?;
        }
        let roots = if cid.is_empty() {
            j::dirs(&self.paths.backup_root)
        } else {
            vec![self.paths.backup_root.join(cid)]
        };
        let title_map: HashMap<String, String> = self
            .list()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|v| {
                let id = j::s(&v, "id");
                let title = j::s(&v, "title");
                (!id.is_empty() && !title.is_empty()).then(|| (id.to_owned(), title.to_owned()))
            })
            .collect();
        let index_titles = self.cached_index_titles().unwrap_or_default();
        let (mut groups, mut count, mut size) = (Vec::new(), 0, 0);
        for dir in roots {
            let cid = dir.file_name().unwrap_or_default().to_string_lossy();
            let mut rows = Vec::new();
            for bdir in j::dirs(&dir) {
                let has_meta = bdir.join("backup.meta.json").is_file();
                let meta = j::load_json(&bdir.join("backup.meta.json")).unwrap_or(json!({}));
                let tag = j::s(&meta, "tag");
                let restorable = has_meta
                    && (tag == "delete"
                        || meta["moved"].as_bool() == Some(true)
                        || meta["tail_backup"].is_object()
                        || matches!(tag, "k1tty_unlock" | "k1tty_lock")
                        || (!j::s(&meta, "sha256").is_empty()
                            && (!j::s(&meta, "projection_sha256").is_empty()
                                || !bdir.join("projection.sqlite").is_file()))
                        || self.test_mode());
                let sz = crate::storage::cached_backup_size(&bdir);
                count += 1;
                size += sz;
                rows.push(json!({"provider":"codex","cid":cid,"dir":bdir,"name":bdir.file_name().unwrap_or_default().to_string_lossy(),"size":sz,"meta":meta,"restorable":restorable,"inspectable":!self.backup_files(&bdir).is_empty(),"reason":if restorable{""}else if !has_meta{"Копия без backup.meta.json"}else{"Старая копия без контрольных сумм требует ручного восстановления"}}));
            }
            if !rows.is_empty() {
                let title = title_map
                    .get(cid.as_ref())
                    .or_else(|| index_titles.get(cid.as_ref()))
                    .cloned()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| cid.to_string());
                groups.push(json!({"provider":"codex","cid":cid,"title":title,"backups":rows}));
            }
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
        let (items, cursor, msgs) = read_page(&files, data, false)?;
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
        if let Some(c) = &con {
            if snapshot.is_file() {
                attach_checked(c, &snapshot)?;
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
            if let Some(c) = &con {
                for table in TABLES {
                    c.execute(
                        &format!("DELETE FROM main.\"{table}\" WHERE thread_id=?"),
                        [cid],
                    )?;
                    if snapshot.is_file() {
                        c.execute(&format!("INSERT INTO main.\"{table}\" SELECT * FROM saved.\"{table}\" WHERE thread_id=?"),[cid])?;
                    }
                }
                c.execute_batch("COMMIT")?;
                wal_checkpoint_truncate(c);
            }
            Ok(())
        })();
        if let Err(error) = result {
            if let Some(c) = &con {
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
        self.detect_block_files(cid, &files)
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
            let seen = std::cell::Cell::new(0usize);
            j::reverse_lines_filtered(
                File::open(p)?,
                None,
                |head| {
                    if seen.get() >= 40 {
                        return false;
                    }
                    if codex_head_not_task_complete(head) {
                        seen.set(seen.get() + 1);
                        return true;
                    }
                    false
                },
                |_, raw| {
                    let n = seen.get() + 1;
                    seen.set(n);
                    if n > 40 {
                        return Ok(false);
                    }
                    if !contains_bytes(raw, b"\"task_complete\"") {
                        return Ok(true);
                    }
                    let Ok(v) = serde_json::from_slice::<Value>(raw) else {
                        return Ok(true);
                    };
                    let pl = &v["payload"];
                    if j::s(pl, "type") == "task_complete" {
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
                            answer = Some(d);
                        }
                        return Ok(false);
                    }
                    Ok(true)
                },
            )?;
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
        let mut guard = j::LockedFile::open(path, true)?;
        let orig_size = path.metadata()?.len();
        let mut rows = Vec::new();
        j::reverse_lines(File::open(path)?, None, |off, raw| {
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
            Some(self.lock_backup_files(cid, tag, &files, path, min_off)?)
        } else {
            None
        };
        let mut old_tail = Vec::new();
        let mut new_tail = Vec::new();
        let mut last_newline = true;
        if orig_size > 0 && min_off == orig_size {
            let mut probe = File::open(path)?;
            probe.seek(SeekFrom::Start(orig_size - 1))?;
            let mut last_b = [0u8; 1];
            probe.read_exact(&mut last_b)?;
            last_newline = last_b[0] == b'\n';
        }
        if min_off < orig_size {
            let mut f = File::open(path)?;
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
        let con = self.projection_connection()?;
        if let Some(c) = &con {
            c.execute_batch("BEGIN IMMEDIATE")?;
        }
        ctx.phase(if unlock { "unlock" } else { "lock" });
        let result = (|| -> Result<usize> {
            if rollout_changed {
                guard.write_tail_bytes(min_off, &new_tail)?;
            }
            let mut changed = 0;
            if let Some(c) = &con {
                if unlock {
                    changed=c.execute("UPDATE thread_turns SET status='completed',error_json=NULL WHERE thread_id=? AND (status='failed' OR error_json IS NOT NULL)",[cid])?;
                    c.execute("DELETE FROM thread_realtime_items WHERE thread_id=?", [cid])?;
                } else {
                    let latest=c.query_row("SELECT rowid,rollout_end_byte_offset FROM thread_turns WHERE thread_id=? ORDER BY rollout_ordinal DESC LIMIT 1",[cid],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,Option<i64>>(1)?))).optional()?;
                    if let Some((row, end)) = latest {
                        let err = serde_json::to_string(
                            &json!({"message":message,"codexErrorInfo":camel,"additionalDetails":null,"misalignment":null}),
                        )?;
                        c.execute("UPDATE thread_turns SET status='failed',error_json=?,rollout_end_byte_offset=? WHERE rowid=?",params![err,end.map(|n|n+delta),row])?;
                        changed = 1;
                    }
                }
                if delta != 0 && files.len() == 1 {
                    c.execute("UPDATE thread_history_projection_state SET next_rollout_byte_offset=? WHERE thread_id=?",params![new_size,cid])?;
                }
                c.execute_batch("COMMIT")?;
                wal_checkpoint_truncate(c);
            }
            Ok(changed)
        })();
        let changed = match result {
            Ok(n) => n,
            Err(e) => {
                if let Some(c) = &con {
                    let _ = c.execute_batch("ROLLBACK");
                }
                if rollout_changed {
                    let _ = guard.write_tail_bytes(min_off, &old_tail);
                }
                return Err(e);
            }
        };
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
        let directory = j::read_at(&files[0], 0)?
            .obj()?
            .get("payload")
            .map(|v| j::strip_long_prefix(j::s(v, "cwd")))
            .unwrap_or_default();
        let size = files
            .iter()
            .filter_map(|p| p.metadata().ok())
            .map(|m| m.len())
            .sum();
        let mut entries = Vec::new();
        for (fi, p) in files.iter().enumerate() {
            let mut f = BufReader::new(File::open(p)?);
            let mut offset = 0;
            loop {
                let mut raw = Vec::new();
                let n = f.read_until(b'\n', &mut raw)?;
                if n == 0 {
                    break;
                }
                if codex_visit_skip(&raw) {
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
            data["include_tools"] != false,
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
            let mut reader = BufReader::with_capacity(1024 * 1024, File::open(p)?);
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
        let mut thinking_removed = 0usize;
        let mut tools_trimmed = 0usize;
        let mut original_total = 0u64;
        let mut new_total = 0u64;
        let mut tmp_files: Vec<File> = Vec::with_capacity(files.len());
        for p in &files {
            original_total += p.metadata()?.len();
            let mut tmp = tempfile::tempfile()?;
            let mut next_ordinal: Option<u64> = None;
            let mut first_line = true;
            let mut any_dropped = false;
            {
                let mut reader = BufReader::with_capacity(256 * 1024, File::open(p)?);
                let mut writer = BufWriter::with_capacity(256 * 1024, &mut tmp);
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
                    let may_hit = any_dropped
                        || (remove_thinking
                            && (j::contains_bytes(&raw, b"\"reasoning\"")
                                || j::contains_bytes(&raw, b"\"event_msg\"")))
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
            tmp_files.push(tmp);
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
        let con = self.projection_connection()?;
        if let Some(c) = &con {
            c.execute_batch("BEGIN IMMEDIATE")?;
        }
        ctx.phase("cut");
        let res = (|| -> Result<()> {
            for (i, tmp) in tmp_files.iter_mut().enumerate() {
                guards[i].replace_tail_from_file(0, tmp)?;
            }
            if let Some(c) = &con {
                for table in TABLES {
                    c.execute(&format!("DELETE FROM \"{table}\" WHERE thread_id=?"), [cid])?;
                }
                c.execute_batch("COMMIT")?;
                wal_checkpoint_truncate(c);
            }
            Ok(())
        })();
        if let Err(error) = res {
            if let Some(c) = &con {
                let _ = c.execute_batch("ROLLBACK");
            }
            if let Some(bdir) = &backup {
                for (i, p) in files.iter().enumerate() {
                    if let Some(name) = p.file_name() {
                        let src = bdir.join(name);
                        if src.is_file() {
                            let _ = guards[i].replace_from(&src);
                        }
                    }
                }
            }
            return Err(error);
        }
        drop(guards);
        self.sync_state_db_touch(cid);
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
            let mut reader = BufReader::with_capacity(1024 * 1024, File::open(p)?);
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
const MAX_MIRROR_LINE_WINDOW: usize = 24;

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
        .or_else(|| v.pointer("/payload/turn_id"))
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
    matches!(
        it,
        "CommandExecution" | "FileChange" | "Extension" | "McpToolCall" | "ImageView" | "WebSearch"
    )
}

fn resolve_delete_plan_for_file(
    path: &Path,
    target_offsets: &BTreeSet<u64>,
) -> Result<DeleteFilePlan> {
    let mut drop_offsets = target_offsets.clone();
    let mut clear_task_complete_offsets = BTreeSet::new();
    let mut claimed_mirrors: HashSet<u64> = HashSet::new();

    for &off in target_offsets {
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
                        let id_hit = !id.is_empty() && j::s(item, "id") == id;
                        let text_hit = turn_id_compatible(turn_id.as_deref(), j::s(rpl, "turn_id"))
                            && !text.is_empty()
                            && mirror_item_text(item) == text;
                        if id_hit || text_hit {
                            drop_offsets.insert(pos);
                            claimed_mirrors.insert(pos);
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
            let mut reader = BufReader::new(src);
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
                        && !claimed_mirrors.contains(&pos)
                    {
                        let item = &fpl["item"];
                        let id_hit = !id.is_empty() && j::s(item, "id") == id;
                        let text_hit = turn_id_compatible(turn_id.as_deref(), j::s(fpl, "turn_id"))
                            && !text.is_empty()
                            && mirror_item_text(item) == text;
                        if id_hit || text_hit {
                            drop_offsets.insert(pos);
                            claimed_mirrors.insert(pos);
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
                        && j::s(fpl, "last_agent_message") == text
                    {
                        clear_task_complete_offsets.insert(pos);
                    }
                }
            }
        } else if pt == "message" && role == "user" {
            let text = join_text(&pl["content"]);
            let first_txt = first_text_block(&pl["content"]);
            let match_user = |mpl: &Value| -> (bool, bool) {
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
                let turn_fallback = turn_id.is_some() && !mpl_turn.is_empty();
                (false, turn_fallback)
            };

            let mut matched_user_mirror = false;
            let mut turn_fallback_pos: Option<u64> = None;
            let mut src = File::open(path)?;
            src.seek(SeekFrom::Start(end_off))?;
            let mut reader = BufReader::new(src);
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
                if (ftype == "event_msg" && fpt == "task_started")
                    || (ftype == "response_item" && fpt == "message" && j::s(fpl, "role") == "user")
                {
                    break;
                }
                if ftype == "event_msg" && !claimed_mirrors.contains(&pos) {
                    if fpt == "item_completed" && j::s(&fpl["item"], "type") == "UserMessage" {
                        if !matched_user_mirror {
                            let (exact, fallback) = match_user(fpl);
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
                            let (exact, fallback) = match_user(rpl);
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
                    let mut reader = BufReader::new(src);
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
            let mut reader = BufReader::new(src);
            let mut raw = Vec::new();
            let mut cur = end_off;
            for _ in 0..16 {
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
                    || (ftype == "response_item"
                        && matches!(fpt, "custom_tool_call" | "function_call" | "message"))
                {
                    break;
                }
                if ftype == "event_msg"
                    && fpt == "item_completed"
                    && is_tool_mirror_item_type(j::s(&fpl["item"], "type"))
                    && turn_id_compatible(turn_id.as_deref(), j::s(fpl, "turn_id"))
                    && !claimed_mirrors.contains(&pos)
                {
                    drop_offsets.insert(pos);
                    claimed_mirrors.insert(pos);
                } else if ftype == "response_item"
                    && matches!(fpt, "custom_tool_call_output" | "function_call_output")
                    && (call_id.is_empty() || j::s(fpl, "call_id") == call_id)
                {
                    break;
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
        let offset = if let Some(byte) = pos.strip_prefix('b') {
            byte.parse::<u64>()?
        } else {
            let count = pos.parse::<usize>()?;
            let mut f = BufReader::new(File::open(path)?);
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
        let row = j::read_at(path, offset)?.obj()?;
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

fn file_meta(path: &Path) -> Result<(String, String)> {
    let mut first = Vec::new();
    BufReader::new(File::open(path)?).read_until(b'\n', &mut first)?;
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
                while let Some((pk, pv)) = pl.next_field()? {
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
                        break;
                    }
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
        let mut f = BufReader::new(File::open(p)?);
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
fn extend_events(path: &Path, offset: u64, kind: &str) -> Result<u64> {
    let mut f = File::open(path)?;
    f.seek(SeekFrom::Start(offset))?;
    let mut f = BufReader::new(f);
    let mut off = offset;
    let want = match kind {
        "user" => "UserMessage",
        "assistant" => "AgentMessage",
        _ => return Ok(offset),
    };
    loop {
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
            return Ok(off);
        }
        off += n as u64;
    }
}
type CutRange = (usize, u64, u64);
fn cut_ranges(files: &[PathBuf], key: &str, mode: &str) -> Result<Vec<CutRange>> {
    if !matches!(mode, "head" | "tail") {
        bail!("Недопустимый режим обрезки")
    };
    let (fi, off) = byte_key(files, key)?;
    let mut ranges = Vec::new();
    if mode == "tail" {
        let mut previous = None;
        for j in (0..=fi).rev() {
            j::reverse_lines(
                File::open(&files[j])?,
                if j == fi { Some(off) } else { None },
                |pos, raw| {
                    if let Ok(v) = serde_json::from_slice::<Value>(raw) {
                        if let Some(it) = history_item(&v, j, &format!("b{pos}")) {
                            let len = j::read_at(&files[j], pos)?.raw.len() as u64;
                            let end = extend_events(&files[j], pos + len, j::s(&it, "kind"))?;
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
                if off > meta {
                    ranges.push((j, meta, off));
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
        for &(fi, start, end) in ranges {
            let mut f = File::open(&files[fi])?;
            f.seek(SeekFrom::Start(start))?;
            let mut f = BufReader::new(f.take(end - start));
            let mut off = start;
            loop {
                let mut raw = Vec::new();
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
fn codex_raw_slim_probe(raw: &[u8]) -> Option<CodexSlimProbe> {
    let mut top = j::RawObject::at(raw, 0)?;
    let mut tt: Option<&[u8]> = None;
    let mut pl_pos: Option<usize> = None;
    while let Some((k, v)) = top.next_field()? {
        match k {
            b"type" => {
                if tt.is_some() {
                    return None;
                }
                tt = Some(j::raw_plain_str(raw, v)?);
            }
            b"payload" => {
                if pl_pos.is_some() {
                    return None;
                }
                pl_pos = Some(v);
            }
            _ => {}
        }
        top.skip(v)?;
    }
    let t = tt?;
    if t == b"event_msg" {
        return None;
    }
    if t != b"response_item" {
        return Some(CodexSlimProbe::Skip);
    }
    let mut pl = j::RawObject::at(raw, pl_pos?)?;
    let mut pt: Option<&[u8]> = None;
    let mut out_pos: Option<usize> = None;
    while let Some((pk, pv)) = pl.next_field()? {
        match pk {
            b"type" => {
                if pt.is_some() {
                    return None;
                }
                pt = Some(j::raw_plain_str(raw, pv)?);
            }
            b"output" => {
                if out_pos.is_some() {
                    return None;
                }
                out_pos = Some(pv);
            }
            _ => {}
        }
        pl.skip(pv)?;
    }
    match pt? {
        b"reasoning" => Some(CodexSlimProbe::Thinking),
        b"function_call_output" | b"custom_tool_call_output" => match out_pos {
            None => Some(CodexSlimProbe::ToolOutput(0)),
            Some(op) if raw.get(op) == Some(&b'"') => {
                let (_, len) = j::raw_json_str_len(raw, op)?;
                Some(CodexSlimProbe::ToolOutput(len))
            }
            Some(_) => Some(CodexSlimProbe::ToolOutput(0)),
        },
        _ => Some(CodexSlimProbe::Skip),
    }
}
fn codex_raw_join_text_len(
    raw: &[u8],
    arr_pos: usize,
    reject_auto_injected: bool,
) -> Option<(usize, usize)> {
    if raw.get(arr_pos) != Some(&b'[') {
        return if raw.get(arr_pos..arr_pos + 4) == Some(b"null") {
            Some((0, 0))
        } else {
            None
        };
    }
    let mut p = j::raw_ws(raw, arr_pos + 1);
    if *raw.get(p)? == b']' {
        return Some((0, 0));
    }
    let mut total = 0usize;
    let mut parts = 0usize;
    loop {
        if *raw.get(p)? == b'{' {
            let mut obj = j::RawObject::at(raw, p)?;
            let mut text_pos: Option<usize> = None;
            while let Some((k, v)) = obj.next_field()? {
                if k == b"text" {
                    if text_pos.is_some() {
                        return None;
                    }
                    text_pos = Some(v);
                }
                obj.skip(v)?;
            }
            if let Some(tp) = text_pos {
                if raw.get(tp) == Some(&b'"') {
                    let (end, len) = j::raw_json_str_len(raw, tp)?;
                    if len > 0 {
                        if reject_auto_injected && parts == 0 {
                            let inner = raw.get(tp + 1..end - 1)?;
                            if inner[0] == b'<'
                                || inner[0] == b'\\'
                                || inner[0].is_ascii_whitespace()
                            {
                                return None;
                            }
                        }
                        total += len;
                        parts += 1;
                    }
                }
            }
        }
        p = j::raw_skip_value(raw, p)?;
        p = j::raw_ws(raw, p);
        match *raw.get(p)? {
            b',' => p = j::raw_ws(raw, p + 1),
            b']' => return Some((total + 2 * parts.saturating_sub(1), parts)),
            _ => return None,
        }
    }
}
fn codex_fast_entry_size(
    raw: &[u8],
) -> Option<(&'static str, &'static str, Cow<'static, str>, usize)> {
    let mut top = j::RawObject::at(raw, 0)?;
    let mut tt: Option<&[u8]> = None;
    let mut pl_pos: Option<usize> = None;
    while let Some((k, v)) = top.next_field()? {
        match k {
            b"type" => {
                if tt.is_some() {
                    return None;
                }
                tt = Some(j::raw_plain_str(raw, v)?);
            }
            b"payload" => {
                if pl_pos.is_some() {
                    return None;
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
    let mut pl = j::RawObject::at(raw, pl_pos?)?;
    let mut pt: Option<&[u8]> = None;
    let mut role: Option<&[u8]> = None;
    let mut name: Option<&[u8]> = None;
    let mut content_pos: Option<usize> = None;
    let mut summary_pos: Option<usize> = None;
    let mut input_pos: Option<usize> = None;
    let mut args_pos: Option<usize> = None;
    let mut output_pos: Option<usize> = None;
    while let Some((pk, pv)) = pl.next_field()? {
        match pk {
            b"type" => {
                if pt.is_some() {
                    return None;
                }
                pt = Some(j::raw_plain_str(raw, pv)?);
            }
            b"role" => {
                if role.is_some() {
                    return None;
                }
                role = Some(j::raw_plain_str(raw, pv)?);
            }
            b"name" => {
                if name.is_some() {
                    return None;
                }
                name = Some(j::raw_plain_str(raw, pv)?);
            }
            b"content" => {
                if content_pos.is_some() {
                    return None;
                }
                content_pos = Some(pv);
            }
            b"summary" => {
                if summary_pos.is_some() {
                    return None;
                }
                summary_pos = Some(pv);
            }
            b"input" => {
                if input_pos.is_some() {
                    return None;
                }
                input_pos = Some(pv);
            }
            b"arguments" => {
                if args_pos.is_some() {
                    return None;
                }
                args_pos = Some(pv);
            }
            b"output" => {
                if output_pos.is_some() {
                    return None;
                }
                output_pos = Some(pv);
            }
            _ => {}
        }
        pl.skip(pv)?;
    }
    match pt? {
        b"message" => {
            let r = role.unwrap_or(b"");
            let reject_auto = r == b"user";
            let bytes = match content_pos {
                None => 0,
                Some(cp) => codex_raw_join_text_len(raw, cp, reject_auto)?.0,
            };
            match r {
                b"user" => Some(("user", "user", Cow::Borrowed("Вы"), bytes)),
                b"assistant" => Some(("assistant", "assistant", Cow::Borrowed("Codex"), bytes)),
                _ => Some(("system", "system", Cow::Borrowed("Система"), bytes)),
            }
        }
        b"reasoning" => {
            let bytes = match summary_pos {
                None => 0,
                Some(sp) => codex_raw_join_text_len(raw, sp, false)?.0,
            };
            Some(("tool", "thinking", Cow::Borrowed("reasoning"), bytes))
        }
        b"function_call_output" | b"custom_tool_call_output" => {
            let bytes = match output_pos {
                None => 0,
                Some(op) => match *raw.get(op)? {
                    b'"' => j::raw_json_str_len(raw, op)?.1,
                    b'n' if raw.get(op..op + 4) == Some(b"null") => 0,
                    b'[' => {
                        let (len, parts) = codex_raw_join_text_len(raw, op, false)?;
                        if parts == 0 {
                            return None;
                        }
                        len
                    }
                    _ => return None,
                },
            };
            Some(("tool", "tool", Cow::Borrowed("вывод"), bytes))
        }
        b"function_call" | b"custom_tool_call" => {
            let val_pos = input_pos.or(args_pos);
            let bytes = match val_pos {
                None => 0,
                Some(vp) => match *raw.get(vp)? {
                    b'"' => j::raw_json_str_len(raw, vp)?.1,
                    b'n' if raw.get(vp..vp + 4) == Some(b"null") => 0,
                    _ => return None,
                },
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
    }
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
    loop {
        let mut raw = Vec::new();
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
            } else if let Some(ord) = new_ordinal {
                let mut v: Value = serde_json::from_slice(&raw)?;
                v["ordinal"] = json!(ord);
                new_ordinal = Some(ord + 1);
                let ending = j::ending(&raw).to_vec();
                raw = serde_json::to_vec(&v)?;
                raw.extend(ending);
            }
            writer.write_all(&raw)?;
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
                        if relevant && deep_replace(&mut v, old, text) {
                            if duplicates > 1 && (item_id.is_null() || item_id != id) {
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
                        if relevant && deep_replace(&mut v, old, text) {
                            if duplicates > 1 && (item_id.is_null() || item_id != id) {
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
fn attach_checked(c: &Connection, path: &Path) -> Result<()> {
    c.execute(
        "ATTACH DATABASE ? AS saved",
        [path.to_string_lossy().as_ref()],
    )?;
    let check: String = c.query_row("PRAGMA saved.quick_check", [], |r| r.get(0))?;
    if check != "ok" {
        bail!("Повреждена копия проекции")
    };
    for table in TABLES {
        let cols = |schema: &str| -> Result<Vec<String>> {
            let mut q = c.prepare(&format!("PRAGMA {schema}.table_info(\"{table}\")"))?;
            let rows = q
                .query_map([], |r| r.get::<_, String>(1))?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            Ok(rows)
        };
        let live = cols("main")?;
        let saved = cols("saved")?;
        if live.is_empty() || live != saved || !live.iter().any(|c| c == "thread_id") {
            bail!("Не совпадает схема таблицы {table}")
        }
    }
    Ok(())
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
}
