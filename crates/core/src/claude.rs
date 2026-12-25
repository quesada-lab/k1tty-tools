use crate::{
    jsonl as j,
    provider::{
        truncate_preview_item, EntryRef, EntrySize, OpContext, Provider, ProviderPaths, SearchHint,
    },
};
use anyhow::{bail, ensure, Context, Result};
use regex::Regex;
use serde::de::{Deserialize, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    fmt,
    fs::{self, File},
    io::{BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::UNIX_EPOCH,
};

const PAGE_BYTE_BUDGET: usize = 2 * 1024 * 1024;
const PARTIAL_TAIL_MIN_FILE: u64 = 8 * 1024 * 1024;
const PARTIAL_TAIL_MAX_BYTES: u64 = 32 * 1024 * 1024;
const TAIL_IN_MEM_LIMIT: u64 = 32 * 1024 * 1024;

type DesktopCacheEntry = (u64, u128, Option<(String, String, String, Option<String>)>);

pub struct ClaudeProvider {
    paths: ProviderPaths,
    path_cache: Mutex<HashMap<String, PathBuf>>,
    title_cache: Mutex<HashMap<PathBuf, (u64, u128, String, String)>>,
    history_cache: Mutex<Option<(u64, u128, HashMap<String, String>)>>,
    desktop_cache: Mutex<HashMap<PathBuf, DesktopCacheEntry>>,
    subagent_meta_cache: Mutex<HashMap<PathBuf, (u64, u128, String, String)>>,
}
impl ClaudeProvider {
    pub fn new(paths: ProviderPaths) -> Self {
        Self {
            paths,
            path_cache: Mutex::new(HashMap::new()),
            title_cache: Mutex::new(HashMap::new()),
            history_cache: Mutex::new(None),
            desktop_cache: Mutex::new(HashMap::new()),
            subagent_meta_cache: Mutex::new(HashMap::new()),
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
    fn projects(&self) -> PathBuf {
        self.paths.root.join("projects")
    }
    fn history(&self) -> PathBuf {
        self.paths.root.join("history.jsonl")
    }
    fn test_mode(&self) -> bool {
        let n = self
            .paths
            .root
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        n == "sandbox" || n == "claude_sandbox" || n.contains("test")
    }
    fn scan_projects(&self) -> (Vec<PathBuf>, HashSet<PathBuf>, HashSet<PathBuf>) {
        let projects = self.projects();
        let mut files = Vec::new();
        let mut custom_titles = HashSet::new();
        let mut subagent_metas = HashSet::new();
        for entry in walkdir::WalkDir::new(&projects)
            .follow_links(false)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let p = entry.into_path();
            let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name == "custom-title.json" {
                custom_titles.insert(p);
            } else if name.ends_with(".meta.json") {
                subagent_metas.insert(p);
            } else if p.extension().and_then(|e| e.to_str()) == Some("jsonl")
                && !name.starts_with('.')
                && !name.contains(".tmp.")
                && !(name == "journal.jsonl" && subagent_info(&projects, &p).is_some())
            {
                files.push(p);
            }
        }
        files.sort();
        (files, custom_titles, subagent_metas)
    }
    fn files(&self) -> Vec<PathBuf> {
        self.scan_projects().0
    }
    fn session(&self, cid: &str) -> Result<PathBuf> {
        j::valid_id(cid)?;
        if let Some(p) = self
            .path_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(cid)
            .cloned()
        {
            if p.is_file() {
                return Ok(p);
            }
        }
        let projects = self.projects();
        let files = self.files();
        let mut found = None;
        let mut fallback = None;
        let mut cache = self.path_cache.lock().unwrap_or_else(|e| e.into_inner());
        for p in files {
            let key = session_cid(&projects, &p);
            if key == cid {
                found = Some(p.clone());
            } else if fallback.is_none() && p.file_stem().and_then(|n| n.to_str()) == Some(cid) {
                fallback = Some(p.clone());
            }
            cache.insert(key, p);
        }
        found
            .or(fallback)
            .with_context(|| format!("Файл сессии {cid} не найден"))
    }
    fn running(&self) -> Vec<String> {
        crate::process::snapshot()
            .remove("claude")
            .unwrap_or_default()
    }
    fn revision_path(path: &Path) -> Result<String> {
        j::fast_revision(path)
    }
    fn check_revision_path(path: &Path, expected: &str) -> Result<()> {
        if expected.is_empty() || Self::revision_path(path)? != expected {
            bail!("Сессия изменилась после предпросмотра. Обновите страницу и повторите действие.")
        }
        Ok(())
    }
    #[cfg(test)]
    fn revision(&self, cid: &str) -> Result<String> {
        Self::revision_path(&self.session(cid)?)
    }
    fn probe_lock_path(&self, path: &Path) -> Result<Option<String>> {
        if j::LockedFile::open(path, false).is_err() {
            return Ok(Some(
                "Файл сессии занят Claude. Закройте активную сессию Claude и повторите.".into(),
            ));
        }
        Ok(None)
    }
    fn desktop_session_files(&self) -> Vec<PathBuf> {
        let mut roots = Vec::new();
        if self.test_mode() {
            let local_test = self.paths.root.join("claude-code-sessions");
            if local_test.is_dir() {
                roots.push(local_test);
            }
        } else if let Some(home) = dirs::home_dir() {
            roots.extend([
                home.join("AppData").join("Local").join("Claude-Data"),
                home.join("AppData").join("Roaming").join("Claude"),
                home.join("Library")
                    .join("Application Support")
                    .join("Claude"),
                home.join(".config").join("Claude"),
            ]);
        }
        let mut out = Vec::new();
        for root in roots {
            if !root.is_dir() {
                continue;
            }
            let direct = root.join("claude-code-sessions");
            let walk_root = if direct.is_dir() { direct } else { root };
            for entry in walkdir::WalkDir::new(&walk_root)
                .max_depth(5)
                .follow_links(false)
                .into_iter()
                .filter_entry(|e| {
                    if !e.file_type().is_dir() {
                        return true;
                    }
                    let name = e.file_name().to_str().unwrap_or("");
                    !matches!(
                        name,
                        "Cache"
                            | "Code Cache"
                            | "GPUCache"
                            | "DawnGraphiteCache"
                            | "DawnWebGPUCache"
                            | "IndexedDB"
                            | "Local Storage"
                            | "Session Storage"
                            | "Service Worker"
                            | "blob_storage"
                            | "Dictionaries"
                            | "node_modules"
                            | ".git"
                    )
                })
                .filter_map(|e| e.ok())
            {
                if !entry.file_type().is_file() {
                    continue;
                }
                let path = entry.path();
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !name.starts_with("local_") || !name.ends_with(".json") {
                    continue;
                }
                if !path
                    .components()
                    .any(|c| c.as_os_str() == "claude-code-sessions")
                {
                    continue;
                }
                out.push(path.to_path_buf());
            }
        }
        out
    }
    fn find_desktop_sessions(&self, cid: &str) -> Vec<PathBuf> {
        if self.test_mode() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for path in self.desktop_session_files() {
            if let Ok(v) = j::load_json(&path) {
                if j::s(&v, "cliSessionId") == cid {
                    out.push(path);
                }
            }
        }
        out
    }
    fn load_desktop_tree(&self) -> HashMap<String, (String, Option<String>)> {
        let mut local_to_cli = HashMap::<String, String>::new();
        let mut raw = Vec::<(String, String, Option<String>)>::new();
        for path in self.desktop_session_files() {
            let Ok(meta) = path.metadata() else {
                continue;
            };
            let len = meta.len();
            let mtime_nanos = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let cached = self
                .desktop_cache
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(&path)
                .filter(|(l, m, _)| *l == len && *m == mtime_nanos)
                .map(|(_, _, val)| val.clone());
            let parsed = if let Some(val) = cached {
                val
            } else {
                let val = j::load_json(&path).ok().and_then(|v| {
                    let cli = j::s(&v, "cliSessionId").trim().to_owned();
                    if cli.is_empty() {
                        return None;
                    }
                    let local = j::s(&v, "sessionId").trim().to_owned();
                    let title = j::s(&v, "title")
                        .trim()
                        .lines()
                        .next()
                        .unwrap_or("")
                        .to_owned();
                    let parent_local = Some(j::s(&v, "displayParentSessionId").trim())
                        .filter(|s| !s.is_empty())
                        .or_else(|| {
                            Some(j::s(&v["spawnedFrom"], "sessionId").trim())
                                .filter(|s| !s.is_empty())
                        })
                        .map(str::to_owned);
                    Some((local, cli, title, parent_local))
                });
                self.desktop_cache
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(path, (len, mtime_nanos, val.clone()));
                val
            };
            if let Some((local, cli, title, parent_local)) = parsed {
                if !local.is_empty() {
                    local_to_cli.insert(local, cli.clone());
                }
                raw.push((cli, title, parent_local));
            }
        }
        let mut out = HashMap::new();
        for (cli, title, parent_local) in raw {
            let parent_cli = parent_local
                .and_then(|pl| local_to_cli.get(&pl).cloned())
                .filter(|p| p != &cli);
            out.insert(cli, (title, parent_cli));
        }
        out
    }
    fn touch_desktop_sessions(&self, cid: &str) {
        if self.test_mode() {
            return;
        }
        let now_ms = chrono::Utc::now().timestamp_millis();
        for p in self.find_desktop_sessions(cid) {
            if let Ok(mut v) = j::load_json(&p) {
                if let Some(obj) = v.as_object_mut() {
                    obj.insert("lastActivityAt".into(), json!(now_ms));
                    if let Ok(bytes) = serde_json::to_vec_pretty(&v) {
                        let _ = crate::storage::atomic_write(&p, &bytes);
                    }
                }
            }
        }
    }
    fn post_mutate_warns(&self) -> Vec<String> {
        let mut warns = Vec::new();
        if !self.running().is_empty() {
            warns.push(
                "Обнаружен запущенный процесс Claude Code. Перезапустите сессию в терминале."
                    .into(),
            );
        }
        if self.test_mode() {
            warns.push("ТЕСТ-РЕЖИМ: изменения сохранены в песочницу.".into());
        }
        warns
    }
    fn cached_history_titles(&self) -> Result<HashMap<String, String>> {
        let hist = self.history();
        let Ok(meta) = hist.metadata() else {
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
            .history_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            if *l == len && *m == mtime_nanos {
                return Ok(map.clone());
            }
        }
        #[derive(serde::Deserialize)]
        struct HistoryRow<'a> {
            #[serde(rename = "sessionId", default, borrow)]
            session_id: Option<Cow<'a, str>>,
            #[serde(default, borrow)]
            display: Option<Cow<'a, str>>,
        }
        let mut titles = HashMap::<String, String>::new();
        let mut reader = BufReader::with_capacity(512 * 1024, File::open(&hist)?);
        let mut raw = Vec::new();
        loop {
            raw.clear();
            let n = reader.read_until(b'\n', &mut raw)?;
            if n == 0 {
                break;
            }
            if let Ok(row) = serde_json::from_slice::<HistoryRow>(&raw) {
                let id = row.session_id.as_deref().unwrap_or("");
                let title = row
                    .display
                    .as_deref()
                    .unwrap_or("")
                    .trim()
                    .lines()
                    .next()
                    .unwrap_or("");
                if !id.is_empty() && !title.is_empty() && !title.starts_with('/') {
                    titles
                        .entry(id.into())
                        .or_insert_with(|| j::truncate(title, 100));
                }
            }
        }
        *self.history_cache.lock().unwrap_or_else(|e| e.into_inner()) =
            Some((len, mtime_nanos, titles.clone()));
        Ok(titles)
    }
    fn cached_subagent_meta(&self, path: &Path) -> (String, String) {
        let meta_path = path.with_extension("meta.json");
        let Ok(meta) = meta_path.metadata() else {
            return (String::new(), String::new());
        };
        let len = meta.len();
        let mtime_nanos = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        if let Some(pair) = self
            .subagent_meta_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&meta_path)
            .and_then(|(l, m, d, t)| {
                (*l == len && *m == mtime_nanos).then(|| (d.clone(), t.clone()))
            })
        {
            return pair;
        }
        let pair = subagent_meta(path);
        self.subagent_meta_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(
                meta_path,
                (len, mtime_nanos, pair.0.clone(), pair.1.clone()),
            );
        pair
    }
    fn list(&self) -> Result<Vec<Value>> {
        let (titles_res, (files, custom_titles, subagent_metas), desktop_tree) =
            std::thread::scope(|s| {
                let h_titles = s.spawn(|| self.cached_history_titles());
                let h_scan = s.spawn(|| self.scan_projects());
                let h_desk = s.spawn(|| self.load_desktop_tree());
                (
                    h_titles.join().unwrap(),
                    h_scan.join().unwrap(),
                    h_desk.join().unwrap(),
                )
            });
        let titles = titles_res?;
        let projects = self.projects();
        {
            let mut cache = self.path_cache.lock().unwrap_or_else(|e| e.into_inner());
            for p in &files {
                cache.insert(session_cid(&projects, p), p.clone());
            }
        }
        let file_stats: Vec<Result<(u64, u128, f64)>> = if files.len() >= 16 {
            j::parallel_for_each(&files, |p| {
                let meta = p.metadata()?;
                let file_len = meta.len();
                let mtime_dur = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok());
                let mtime_nanos = mtime_dur.map(|d| d.as_nanos()).unwrap_or(0);
                let ts = mtime_dur.map(|d| d.as_secs_f64()).unwrap_or(0.);
                Ok((file_len, mtime_nanos, ts))
            })
        } else {
            files
                .iter()
                .map(|p| {
                    let meta = p.metadata()?;
                    let file_len = meta.len();
                    let mtime_dur = meta
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok());
                    let mtime_nanos = mtime_dur.map(|d| d.as_nanos()).unwrap_or(0);
                    let ts = mtime_dur.map(|d| d.as_secs_f64()).unwrap_or(0.);
                    Ok((file_len, mtime_nanos, ts))
                })
                .collect()
        };
        let mut stats = Vec::with_capacity(files.len());
        for res in file_stats {
            stats.push(res?);
        }
        let mut title_pairs: Vec<Option<(String, String)>> = vec![None; files.len()];
        let mut misses: Vec<usize> = Vec::new();
        {
            let cache = self.title_cache.lock().unwrap_or_else(|e| e.into_inner());
            for (idx, p) in files.iter().enumerate() {
                let (file_len, mtime_nanos, _) = stats[idx];
                if let Some((l, m, t, c)) = cache.get(p) {
                    if *l == file_len && *m == mtime_nanos {
                        title_pairs[idx] = Some((t.clone(), c.clone()));
                        continue;
                    }
                }
                misses.push(idx);
            }
        }
        if !misses.is_empty() {
            let extracted = if misses.len() >= 8 {
                j::parallel_for_each(&misses, |&idx| (idx, extract_title(&files[idx])))
            } else {
                misses
                    .iter()
                    .map(|&idx| (idx, extract_title(&files[idx])))
                    .collect()
            };
            let mut cache = self.title_cache.lock().unwrap_or_else(|e| e.into_inner());
            for (idx, pair) in extracted {
                let (file_len, mtime_nanos, _) = stats[idx];
                cache.insert(
                    files[idx].clone(),
                    (file_len, mtime_nanos, pair.0.clone(), pair.1.clone()),
                );
                title_pairs[idx] = Some(pair);
            }
        }
        let mut main_indices = Vec::new();
        let mut sub_indices = Vec::new();
        for (idx, p) in files.iter().enumerate() {
            if let Some(info) = subagent_info(&projects, p) {
                sub_indices.push((idx, info));
            } else {
                main_indices.push(idx);
            }
        }
        let mut subagent_counts = HashMap::<String, usize>::new();
        for (_, (parent_id, _)) in &sub_indices {
            *subagent_counts.entry(parent_id.clone()).or_insert(0) += 1;
        }
        let mut parent_titles = HashMap::<String, String>::new();
        let mut list = Vec::with_capacity(files.len());
        let main_start = list.len();
        for idx in main_indices {
            let p = &files[idx];
            let (file_len, _, ts) = stats[idx];
            let (file_title, cwd) = title_pairs[idx].take().unwrap_or_default();
            let cid = session_cid(&projects, p);
            let slug = p
                .parent()
                .unwrap_or(Path::new(""))
                .file_name()
                .unwrap_or_default()
                .to_string_lossy();
            let custom = p.parent().unwrap().join(&cid).join("custom-title.json");
            let custom_title = if custom_titles.contains(&custom) {
                j::load_json(&custom)
                    .ok()
                    .map(|v| j::s(&v, "customTitle").to_string())
                    .filter(|t| !t.is_empty())
            } else {
                None
            };
            let desktop_title = desktop_tree
                .get(&cid)
                .map(|(t, _)| t.as_str())
                .filter(|t| !t.is_empty())
                .map(|t| j::truncate(t, 100));
            let title = custom_title
                .or(desktop_title)
                .or_else(|| titles.get(&cid).cloned())
                .or_else(|| (!file_title.is_empty()).then_some(file_title))
                .unwrap_or_else(|| format!("Сессия {}", j::truncate(&cid, 8)));
            parent_titles.insert(cid.clone(), title.clone());
            let project = if !cwd.is_empty() {
                cwd
            } else {
                decode_slug(&slug)
            };
            let badge = project.rsplit(['/', '\\']).next().unwrap_or("");
            let mut item = json!({"provider":"claude","id":cid,"title":title,"subtitle":project,"badge":if badge.is_empty(){"CL".to_string()}else{j::truncate(badge,16)},"size":file_len,"mtime":j::display_time(ts),"mtime_ts":ts,"writable":true});
            if let Some(&cnt) = subagent_counts.get(&cid) {
                if cnt > 0 {
                    item["subagent_count"] = json!(cnt);
                }
            }
            list.push(item);
        }
        let main_end = list.len();
        for item in &mut list[main_start..main_end] {
            let cid = j::s(item, "id").to_owned();
            if let Some((_, Some(parent_id))) = desktop_tree.get(&cid) {
                if parent_titles.contains_key(parent_id) {
                    let mut cur = parent_id.as_str();
                    let mut cycle = false;
                    let mut seen = HashSet::new();
                    seen.insert(cid.as_str());
                    while seen.insert(cur) {
                        if let Some((_, Some(next))) = desktop_tree.get(cur) {
                            cur = next.as_str();
                        } else {
                            break;
                        }
                    }
                    if cur == cid {
                        cycle = true;
                    }
                    if !cycle {
                        item["parent_id"] = json!(parent_id);
                        if let Some(pt) = parent_titles.get(parent_id) {
                            item["parent_title"] = json!(pt);
                        }
                    }
                }
            }
        }
        for (idx, (parent_id, proj_slug)) in sub_indices {
            let p = &files[idx];
            let (file_len, _, ts) = stats[idx];
            let (file_title, cwd) = title_pairs[idx].take().unwrap_or_default();
            let cid = session_cid(&projects, p);
            let stem = p
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let meta_path = p.with_extension("meta.json");
            let (meta_desc, agent_type) = if subagent_metas.contains(&meta_path) {
                self.cached_subagent_meta(p)
            } else {
                (String::new(), String::new())
            };
            let title = if !meta_desc.is_empty() {
                j::truncate(&meta_desc, 100)
            } else if !file_title.is_empty() {
                file_title
            } else {
                format!("Субагент {}", j::truncate(&stem, 14))
            };
            let parent_title = parent_titles
                .get(&parent_id)
                .cloned()
                .or_else(|| titles.get(&parent_id).cloned())
                .unwrap_or_else(|| j::truncate(&parent_id, 12));
            let project = if !cwd.is_empty() {
                cwd
            } else {
                decode_slug(&proj_slug)
            };
            let badge = project.rsplit(['/', '\\']).next().unwrap_or("");
            let mut item = json!({
                "provider": "claude",
                "id": cid,
                "title": title,
                "subtitle": project,
                "badge": if badge.is_empty() { "CL".to_string() } else { j::truncate(badge, 16) },
                "size": file_len,
                "mtime": j::display_time(ts),
                "mtime_ts": ts,
                "writable": true,
                "is_subagent": true,
                "parent_id": parent_id,
                "parent_title": parent_title
            });
            if !agent_type.is_empty() {
                item["agent_type"] = json!(agent_type);
            }
            list.push(item);
        }
        list.sort_by(|a, b| {
            b["mtime_ts"]
                .as_f64()
                .partial_cmp(&a["mtime_ts"].as_f64())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Ok(list)
    }
    fn title(&self, cid: &str) -> String {
        if let Ok(p) = self.session(cid) {
            let projects = self.projects();
            if subagent_info(&projects, &p).is_some() {
                let (meta_desc, _) = self.cached_subagent_meta(&p);
                if !meta_desc.is_empty() {
                    return j::truncate(&meta_desc, 100);
                }
                let (file_title, _) = extract_title(&p);
                if !file_title.is_empty() {
                    return file_title;
                }
                let stem = p
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                return format!("Субагент {}", j::truncate(&stem, 14));
            }
            let custom = p.parent().unwrap().join(cid).join("custom-title.json");
            if let Ok(v) = j::load_json(&custom) {
                let t = j::s(&v, "customTitle");
                if !t.is_empty() {
                    return t.to_owned();
                }
            }
            let desktop_tree = self.load_desktop_tree();
            if let Some((t, _)) = desktop_tree.get(cid) {
                if !t.is_empty() {
                    return j::truncate(t, 100);
                }
            }
            if let Ok(titles) = self.cached_history_titles() {
                if let Some(t) = titles.get(cid) {
                    if !t.is_empty() {
                        return t.clone();
                    }
                }
            }
            let (file_title, _) = extract_title(&p);
            if !file_title.is_empty() {
                return file_title;
            }
            return format!("Сессия {}", j::truncate(cid, 8));
        }
        cid.into()
    }
    fn read_page(
        path: &Path,
        data: &Value,
        writable: bool,
    ) -> Result<(Vec<Value>, Option<String>, usize)> {
        let include = data["include_tools"] == true;
        let limit = data["limit"].as_u64().unwrap_or(80).clamp(1, 150) as usize;
        let end = if let Some(b) = data["before"].as_str().filter(|b| !b.is_empty()) {
            Some(
                b.strip_prefix('b')
                    .context("Некорректный курсор истории")?
                    .parse::<u64>()?,
            )
        } else {
            None
        };
        let max_items = if include { 160 } else { limit * 2 };
        let mut items = Vec::new();
        let mut msgs = 0usize;
        let mut page_bytes = 0usize;
        let mut cursor = None;
        j::reverse_lines_filtered(
            File::open(path)?,
            end,
            |head| {
                if include {
                    claude_head_skip_non_entry(head)
                } else {
                    claude_head_skip_non_dialogue(head)
                }
            },
            |off, raw| {
                if include {
                    if !claude_raw_may_be_entry(raw) {
                        return Ok(true);
                    }
                } else if !claude_raw_may_be_dialogue(raw) {
                    return Ok(true);
                }
                let Ok(v) = serde_json::from_slice::<Value>(raw) else {
                    return Ok(true);
                };
                let Some(it) = history_item(&v, off) else {
                    return Ok(true);
                };
                let k = j::s(&it, "kind");
                if !include && !matches!(k, "user" | "assistant") {
                    return Ok(true);
                }
                if matches!(k, "user" | "assistant") {
                    msgs += 1;
                }
                let mut built = entry(it, writable);
                truncate_preview_item(&mut built);
                page_bytes += built["text"].as_str().map(str::len).unwrap_or(0);
                items.push(built);
                if msgs >= limit
                    || items.len() >= max_items
                    || (!items.is_empty() && page_bytes >= PAGE_BYTE_BUDGET)
                {
                    cursor = (off > 0).then(|| format!("b{off}"));
                    return Ok(false);
                }
                Ok(true)
            },
        )?;
        items.reverse();
        Ok((items, cursor, msgs))
    }
    fn resolve_key_offset(path: &Path, key: &str) -> Result<u64> {
        if let Some(off_str) = key.strip_prefix('b') {
            return Ok(off_str.parse::<u64>()?);
        }
        let needle = key.as_bytes();
        let mut reader = BufReader::with_capacity(256 * 1024, File::open(path)?);
        let mut raw = Vec::new();
        let mut off = 0u64;
        loop {
            raw.clear();
            let n = reader.read_until(b'\n', &mut raw)?;
            if n == 0 {
                break;
            }
            if contains_bytes(&raw, needle) {
                if let Ok(v) = serde_json::from_slice::<Value>(&raw) {
                    if j::s(&v, "uuid") == key
                        || history_item(&v, off).is_some_and(|it| j::s(&it, "key") == key)
                    {
                        return Ok(off);
                    }
                }
            }
            off += n as u64;
        }
        bail!("Запись с ключом {key} не найдена в сессии")
    }
    fn read_page_around(
        path: &Path,
        data: &Value,
        writable: bool,
        around_key: &str,
    ) -> Result<(Vec<Value>, Option<String>, usize, bool)> {
        let include = data["include_tools"] == true;
        let limit = data["limit"].as_u64().unwrap_or(80).clamp(1, 150) as usize;
        let target_off = Self::resolve_key_offset(path, around_key)?;

        let after_limit = (limit / 2).max(15);
        let after_max_items = if include { 120 } else { limit };
        let half_budget = PAGE_BYTE_BUDGET / 2;
        let mut after_items = Vec::new();
        let mut after_msgs = 0usize;
        let mut after_bytes = 0usize;
        let mut has_newer = false;

        let mut f = File::open(path)?;
        f.seek(SeekFrom::Start(target_off))?;
        let mut reader = BufReader::with_capacity(256 * 1024, f);
        let mut raw = Vec::new();
        let mut off = target_off;
        loop {
            raw.clear();
            let n = reader.read_until(b'\n', &mut raw)?;
            if n == 0 {
                break;
            }
            let cur_off = off;
            off += n as u64;
            let is_target = cur_off == target_off;
            if !is_target {
                if include {
                    if !claude_raw_may_be_entry(&raw) {
                        continue;
                    }
                } else if !claude_raw_may_be_dialogue(&raw) {
                    continue;
                }
            }
            let Ok(v) = serde_json::from_slice::<Value>(&raw) else {
                continue;
            };
            let Some(it) = history_item(&v, cur_off) else {
                continue;
            };
            let k = j::s(&it, "kind");
            if !is_target && !include && !matches!(k, "user" | "assistant") {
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
            if matches!(k, "user" | "assistant") {
                after_msgs += 1;
            }
            let mut built = entry(it, writable);
            truncate_preview_item(&mut built);
            after_bytes += built["text"].as_str().map(str::len).unwrap_or(0);
            after_items.push(built);
        }

        let before_limit = limit.saturating_sub(after_msgs).max(15);
        let before_max_items = if include { 120 } else { limit };
        let mut before_items = Vec::new();
        let mut before_msgs = 0usize;
        let mut before_bytes = 0usize;
        let mut cursor = None;
        j::reverse_lines_filtered(
            File::open(path)?,
            Some(target_off),
            |head| {
                if include {
                    claude_head_skip_non_entry(head)
                } else {
                    claude_head_skip_non_dialogue(head)
                }
            },
            |line_off, line_raw| {
                if include {
                    if !claude_raw_may_be_entry(line_raw) {
                        return Ok(true);
                    }
                } else if !claude_raw_may_be_dialogue(line_raw) {
                    return Ok(true);
                }
                let Ok(v) = serde_json::from_slice::<Value>(line_raw) else {
                    return Ok(true);
                };
                let Some(it) = history_item(&v, line_off) else {
                    return Ok(true);
                };
                let k = j::s(&it, "kind");
                if !include && !matches!(k, "user" | "assistant") {
                    return Ok(true);
                }
                if matches!(k, "user" | "assistant") {
                    before_msgs += 1;
                }
                let mut built = entry(it, writable);
                truncate_preview_item(&mut built);
                before_bytes += built["text"].as_str().map(str::len).unwrap_or(0);
                before_items.push(built);
                if before_msgs >= before_limit
                    || before_items.len() >= before_max_items
                    || (!before_items.is_empty() && before_bytes >= half_budget)
                {
                    cursor = (line_off > 0).then(|| format!("b{line_off}"));
                    return Ok(false);
                }
                Ok(true)
            },
        )?;

        before_items.reverse();
        before_items.extend(after_items);
        Ok((before_items, cursor, before_msgs + after_msgs, has_newer))
    }
    fn entries(&self, data: &Value) -> Result<Value> {
        let cid = j::required(data, "cid")?;
        let path = self.session(cid)?;
        let (items, cursor, msgs, has_newer) =
            if let Some(around) = data["around_key"].as_str().filter(|s| !s.is_empty()) {
                Self::read_page_around(&path, data, true, around)?
            } else {
                let (items, cursor, msgs) = Self::read_page(&path, data, true)?;
                (items, cursor, msgs, false)
            };
        let lock = self.probe_lock_path(&path)?;
        let mut resp = json!({"provider":"claude","cid":cid,"turns":j::turns(items),"page_msgs":msgs,"total_label":format!("загружено: {msgs}"),"cursor":cursor,"has_more":cursor.is_some(),"writable":true,"file_locked":lock.is_some(),"lock_reason":lock.unwrap_or_default()});
        if has_newer {
            resp["has_newer"] = json!(true);
        }
        Ok(resp)
    }
    fn edit_preview(&self, data: &Value) -> Result<Value> {
        let cid = j::required(data, "cid")?;
        let path = self.session(cid)?;
        let rev = Self::revision_path(&path)?;
        let key = j::required(data, "key")?;
        let off = Self::resolve_key_offset(&path, key)?;
        let v = j::read_at(&path, off)?.obj()?;
        let (text, kind) = edit_info(&v);
        Self::check_revision_path(&path, &rev)?;
        Ok(
            json!({"text":text,"kind":kind,"hint":"Изменение сохранится прямо в JSONL-файл сессии Claude Code. Перед записью создаётся автоматическая резервная копия.","revision":rev,"writable":true}),
        )
    }
    fn preview_cut(&self, data: &Value) -> Result<Value> {
        let cid = j::required(data, "cid")?;
        let mode = j::s(data, "mode");
        if !matches!(mode, "head" | "tail") {
            bail!("Недопустимый режим обрезки")
        };
        let path = self.session(cid)?;
        let rev = Self::revision_path(&path)?;
        let off = Self::resolve_key_offset(&path, j::required(data, "key")?)?;
        let _ = j::read_at(&path, off)?.obj()?;
        let (raw, _, _) = if mode == "tail" {
            stream_cut_report(&path, cid, mode, off, None, false)?
        } else {
            stream_cut_report(&path, cid, mode, 0, Some(off), false)?
        };
        Self::check_revision_path(&path, &rev)?;
        Ok(
            json!({"report":{"provider":"claude","mode":mode,"steps_count":raw["will_delete"]["steps_preview_count"],"raw_count":raw["rollout_lines"],"raw_label":"строк JSONL","bytes":raw["bytes"],"extra_label":"DAG-целостность сохраняется","steps_preview":raw["will_delete"]["steps_preview"],"raw":raw},"revision":rev,"writable":true,"hint":"Будут удалены записи из JSONL-файла сессии. При обрезке сверху выбранная запись станет новым корнем (parentUuid = null). Создаётся полная резервная копия."}),
        )
    }
    #[cfg(test)]
    fn backup(&self, cid: &str, tag: &str) -> Result<PathBuf> {
        let path = self.session(cid)?;
        self.backup_path(&path, cid, tag)
    }
    fn backup_delete_conv(
        &self,
        path: &Path,
        cid: &str,
        guard: j::LockedFile,
    ) -> Result<(PathBuf, bool)> {
        let bdir = self
            .paths
            .backup_root
            .join(cid)
            .join(format!("{}_delete_conv", j::stamp()));
        fs::create_dir_all(&bdir)?;
        let file_name = path
            .file_name()
            .context("Нет имени файла")?
            .to_string_lossy()
            .into_owned();
        let rel_path = path
            .strip_prefix(self.projects())?
            .to_string_lossy()
            .into_owned();
        let proj_slug = path
            .parent()
            .unwrap()
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let custom = path.parent().unwrap().join(cid).join("custom-title.json");
        if custom.is_file() {
            j::copy_checked(&custom, &bdir.join("custom-title.json"))?;
        }
        let sub = path.parent().unwrap().join(cid);
        if sub.is_dir() {
            copy_tree(&sub, &bdir.join("session-data"))?;
        }
        let mut history_lines = None;
        if self.history().is_file() {
            let saved: Vec<_> = j::read_lines(&self.history())?
                .into_iter()
                .filter(|l| l.obj().is_ok_and(|v| j::s(&v, "sessionId") == cid))
                .map(|l| {
                    String::from_utf8_lossy(&l.raw)
                        .trim_end_matches(['\r', '\n'])
                        .to_string()
                })
                .collect();
            history_lines = Some(saved);
        }
        let desktop_files = self.find_desktop_sessions(cid);
        let mut desktop_saved = Vec::new();
        for (idx, src) in desktop_files.iter().enumerate() {
            let fname = src.file_name().unwrap_or_default().to_string_lossy();
            let rel = format!("desktop-sessions/{idx}_{fname}");
            j::copy_checked(src, &bdir.join(&rel))?;
            desktop_saved.push(json!({
                "backup_file": rel,
                "original_path": src.to_string_lossy()
            }));
        }
        drop(guard);
        let (sha, line_count, file_size, moved) =
            j::move_into_backup(path, &bdir.join(&file_name))?;
        let mut meta = json!({"tid":cid,"tag":"delete_conv","created":bdir.file_name().unwrap().to_string_lossy(),"file_name":file_name,"project_slug":proj_slug,"relative_path":rel_path,"sha256":sha,"lines":line_count,"size":file_size});
        if moved {
            meta["moved"] = json!(true);
        }
        if let Some(saved) = history_lines {
            meta["history_lines"] = json!(saved);
        }
        if !desktop_saved.is_empty() {
            meta["desktop_sessions"] = json!(desktop_saved);
        }
        j::save_json(&bdir.join("backup.meta.json"), &meta)?;
        Ok((bdir, moved))
    }
    fn backup_path(&self, path: &Path, cid: &str, tag: &str) -> Result<PathBuf> {
        let bdir = self
            .paths
            .backup_root
            .join(cid)
            .join(format!("{}_{}", j::stamp(), tag));
        fs::create_dir_all(&bdir)?;
        let file_name = path
            .file_name()
            .context("Нет имени файла")?
            .to_string_lossy();
        let (sha, line_count, file_size) =
            j::copy_checked_with_stats(path, &bdir.join(file_name.as_ref()))?;
        let custom = path.parent().unwrap().join(cid).join("custom-title.json");
        if custom.is_file() {
            j::copy_checked(&custom, &bdir.join("custom-title.json"))?;
        }
        let mut meta = json!({"tid":cid,"tag":tag,"created":bdir.file_name().unwrap().to_string_lossy(),"file_name":file_name,"project_slug":path.parent().unwrap().file_name().unwrap_or_default().to_string_lossy(),"relative_path":path.strip_prefix(self.projects())?.to_string_lossy(),"sha256":sha,"lines":line_count,"size":file_size});
        if tag == "delete_conv" {
            let sub = path.parent().unwrap().join(cid);
            if sub.is_dir() {
                copy_tree(&sub, &bdir.join("session-data"))?;
            }
            if self.history().is_file() {
                let saved: Vec<_> = j::read_lines(&self.history())?
                    .into_iter()
                    .filter(|l| l.obj().is_ok_and(|v| j::s(&v, "sessionId") == cid))
                    .map(|l| {
                        String::from_utf8_lossy(&l.raw)
                            .trim_end_matches(['\r', '\n'])
                            .to_string()
                    })
                    .collect();
                meta["history_lines"] = json!(saved);
            }
            let desktop_files = self.find_desktop_sessions(cid);
            if !desktop_files.is_empty() {
                let mut desktop_saved = Vec::new();
                for (idx, src) in desktop_files.iter().enumerate() {
                    let fname = src.file_name().unwrap_or_default().to_string_lossy();
                    let rel = format!("desktop-sessions/{idx}_{fname}");
                    j::copy_checked(src, &bdir.join(&rel))?;
                    desktop_saved.push(json!({
                        "backup_file": rel,
                        "original_path": src.to_string_lossy()
                    }));
                }
                meta["desktop_sessions"] = json!(desktop_saved);
            }
        }
        j::save_json(&bdir.join("backup.meta.json"), &meta)?;
        Ok(bdir)
    }
    fn tail_backup_path(
        &self,
        path: &Path,
        cid: &str,
        tag: &str,
        tail_offset: u64,
        original_size: u64,
        cached_tail: Option<&[u8]>,
    ) -> Result<PathBuf> {
        let bdir = self
            .paths
            .backup_root
            .join(cid)
            .join(format!("{}_{}", j::stamp(), tag));
        fs::create_dir_all(&bdir)?;
        let file_name = path
            .file_name()
            .context("Нет имени файла")?
            .to_string_lossy();
        let dst = bdir.join(file_name.as_ref());
        let mut src = File::open(path)?;
        let edge_sha = prefix_edge_hash(&mut src, tail_offset)?;
        let (tail_sha, tail_lines, tail_size) = if let Some(bytes) = cached_tail {
            let mut out = File::create(&dst)?;
            out.write_all(bytes)?;
            out.flush()?;
            out.sync_all()?;
            let mut lines = bytes.iter().filter(|&&b| b == b'\n').count();
            if !bytes.is_empty() && bytes.last() != Some(&b'\n') {
                lines += 1;
            }
            (j::sha(bytes), lines, bytes.len() as u64)
        } else {
            src.seek(SeekFrom::Start(tail_offset))?;
            let out = File::create(&dst)?;
            let mut writer = BufWriter::with_capacity(256 * 1024, out);
            let mut hasher = Sha256::new();
            let mut buf = vec![0u8; 256 * 1024];
            let mut lines = 0usize;
            let mut total = 0u64;
            let mut last_byte = None;
            loop {
                let n = src.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                let chunk = &buf[..n];
                hasher.update(chunk);
                lines += chunk.iter().filter(|&&b| b == b'\n').count();
                total += n as u64;
                last_byte = Some(chunk[n - 1]);
                writer.write_all(chunk)?;
            }
            if total > 0 && last_byte != Some(b'\n') {
                lines += 1;
            }
            writer.flush()?;
            writer
                .into_inner()
                .map_err(|e| e.into_error())?
                .sync_all()?;
            (format!("{:x}", hasher.finalize()), lines, total)
        };
        let meta = json!({
            "tid": cid,
            "tag": tag,
            "created": bdir.file_name().unwrap().to_string_lossy(),
            "file_name": file_name,
            "project_slug": path.parent().unwrap().file_name().unwrap_or_default().to_string_lossy(),
            "relative_path": path.strip_prefix(self.projects())?.to_string_lossy(),
            "partial_tail": true,
            "tail_offset": tail_offset,
            "original_size": original_size,
            "tail_size": tail_size,
            "tail_sha256": tail_sha,
            "prefix_edge_sha256": edge_sha,
            "lines": tail_lines,
            "size": tail_size
        });
        j::save_json(&bdir.join("backup.meta.json"), &meta)?;
        Ok(bdir)
    }
    fn backup_for_tail(
        &self,
        path: &Path,
        cid: &str,
        tag: &str,
        tail_offset: u64,
        file_len: u64,
        cached_tail: Option<&[u8]>,
    ) -> Result<PathBuf> {
        let tail_len = file_len.saturating_sub(tail_offset);
        if tail_offset > 0
            && file_len >= PARTIAL_TAIL_MIN_FILE
            && tail_len <= PARTIAL_TAIL_MAX_BYTES
        {
            self.tail_backup_path(path, cid, tag, tail_offset, file_len, cached_tail)
        } else {
            self.backup_path(path, cid, tag)
        }
    }
    fn system_notices_info(&self, data: &Value) -> Result<Value> {
        let cid = j::required(data, "cid")?;
        let path = self.session(cid)?;
        let revision = Self::revision_path(&path)?;
        let mut counts = notice_counts();
        let mut total = 0;
        let mut reader = BufReader::with_capacity(256 * 1024, File::open(&path)?);
        let mut raw = Vec::new();
        loop {
            raw.clear();
            let n = reader.read_until(b'\n', &mut raw)?;
            if n == 0 {
                break;
            }
            if !claude_raw_may_be_notice(&raw) {
                continue;
            }
            if let Ok(value) = serde_json::from_slice::<Value>(&raw) {
                if let Some(kind) = system_notice_type(&value) {
                    counts[kind] = json!(counts[kind].as_u64().unwrap_or(0) + 1);
                    total += 1;
                }
            }
        }
        Self::check_revision_path(&path, &revision)?;
        let lock = if path.metadata()?.permissions().readonly() {
            Some("Файл сессии доступен только для чтения.".to_owned())
        } else {
            self.probe_lock_path(&path)?
        };
        Ok(json!({
            "provider":"claude","cid":cid,"revision":revision,
            "notice_count":total,"counts":counts,"types":system_notice_types(),
            "writable":lock.is_none(),"lock_reason":lock.unwrap_or_default()
        }))
    }
    fn system_notices_operation(&self, op: &str, data: &Value, ctx: &OpContext) -> Result<Value> {
        let cid = j::required(data, "cid")?;
        let revision = j::required(data, "revision")?;
        self.assert_writable(Some(cid))?;
        let path = self.session(cid)?;
        ensure!(
            !path.metadata()?.permissions().readonly(),
            "Файл сессии доступен только для чтения: {}",
            path.display()
        );
        let mut locked = j::LockedFile::open(&path, false)?;
        Self::check_revision_path(&path, revision)?;
        match op {
            "add_system_notice" => {
                let kind = j::required(data, "notice_type")?;
                ensure!(
                    NOTICE_TYPES.contains(&kind),
                    "Неподдерживаемый тип уведомления Claude: {kind}"
                );
                let text = data["text"].as_str().unwrap_or("");
                ensure!(
                    kind == "safety_classifier" || !text.trim().is_empty(),
                    "Введите текст уведомления."
                );
                let (row, ending, needs_leading_nl) =
                    make_system_notice_streaming(cid, &path, kind, text)?;
                let file_len = path.metadata()?.len();
                let mut payload = Vec::new();
                if needs_leading_nl {
                    payload.extend_from_slice(&ending);
                }
                let offset = file_len + payload.len() as u64;
                serde_json::to_writer(&mut payload, &row)?;
                payload.extend_from_slice(&ending);
                let added_entry = entry(
                    history_item(&row, offset).context("Не удалось создать уведомление Claude")?,
                    true,
                );
                let backup = if ctx.auto_backup {
                    ctx.phase("backup");
                    Some(self.backup_for_tail(&path, cid, op, file_len, file_len, Some(&[]))?)
                } else {
                    None
                };
                ctx.phase("write");
                Self::check_revision_path(&path, revision)?;
                if let Err(error) = locked.append_bytes(&payload) {
                    let _ = locked.truncate_at(file_len);
                    return Err(error).with_context(|| {
                        format!(
                            "Не удалось сохранить уведомления Claude: {}",
                            path.display()
                        )
                    });
                }
                drop(locked);
                let new_revision = Self::revision_path(&path)?;
                ctx.phase("done");
                Ok(json!({
                    "provider":"claude","cid":cid,"tid":cid,"revision":new_revision,
                    "changed":true,"no_op":false,"added":1,"entry":added_entry,
                    "deleted_count":0,"deleted_keys":[],
                    "deleted_uuids":[],"backup":backup,"warns":[]
                }))
            }
            "delete_system_notices" => {
                let mut deleted_keys = Vec::new();
                let mut deleted_uuids = Vec::new();
                let mut removed = HashMap::new();
                let mut logical_removed = HashMap::new();
                let mut retained = HashSet::new();
                let mut target_offsets = HashSet::new();
                let mut first_notice_off: Option<u64> = None;
                let mut pre_notice_has_refs = false;
                let mut reader = BufReader::with_capacity(256 * 1024, File::open(&path)?);
                let mut raw = Vec::new();
                let mut off = 0u64;
                loop {
                    raw.clear();
                    let n = reader.read_until(b'\n', &mut raw)?;
                    if n == 0 {
                        break;
                    }
                    let line_off = off;
                    off += n as u64;
                    let may_notice = claude_raw_may_be_notice(&raw);
                    if may_notice {
                        if let Ok(value) = serde_json::from_slice::<Value>(&raw) {
                            let id = j::s(&value, "uuid");
                            if system_notice_type(&value).is_some() {
                                if first_notice_off.is_none() {
                                    first_notice_off = Some(line_off);
                                }
                                target_offsets.insert(line_off);
                                deleted_keys.push(format!("b{line_off}"));
                                if !id.is_empty() {
                                    deleted_uuids.push(id.to_owned());
                                    removed.insert(
                                        id.to_owned(),
                                        value
                                            .get("parentUuid")
                                            .or_else(|| value.get("logicalParentUuid"))
                                            .cloned()
                                            .unwrap_or(Value::Null),
                                    );
                                    logical_removed.insert(
                                        id.to_owned(),
                                        value
                                            .get("logicalParentUuid")
                                            .or_else(|| value.get("parentUuid"))
                                            .cloned()
                                            .unwrap_or(Value::Null),
                                    );
                                }
                                continue;
                            }
                            if !id.is_empty() {
                                retained.insert(id.to_owned());
                            }
                        }
                    } else if contains_bytes(&raw, b"\"uuid\"") {
                        if let Ok(value) = serde_json::from_slice::<Value>(&raw) {
                            let id = j::s(&value, "uuid");
                            if !id.is_empty() {
                                retained.insert(id.to_owned());
                            }
                        }
                    }
                    if first_notice_off.is_none()
                        && (contains_bytes(&raw, b"parentUuid")
                            || contains_bytes(&raw, b"logicalParentUuid")
                            || contains_bytes(&raw, b"leafUuid"))
                    {
                        pre_notice_has_refs = true;
                    }
                }
                if deleted_keys.is_empty() {
                    return Ok(json!({
                        "provider":"claude","cid":cid,"tid":cid,"revision":revision,
                        "changed":false,"no_op":true,"added":0,"deleted_count":0,
                        "deleted_keys":[],"deleted_uuids":[],"backup":null,"warns":[]
                    }));
                }
                removed.retain(|id, _| !retained.contains(id));
                logical_removed.retain(|id, _| !retained.contains(id));
                deleted_uuids.retain(|id| !retained.contains(id));
                validate_removed_maps(&removed, &logical_removed)?;
                let start_off = if pre_notice_has_refs
                    && (!removed.is_empty() || !logical_removed.is_empty())
                {
                    0
                } else {
                    first_notice_off.unwrap_or(0)
                };
                let file_len = path.metadata()?.len();
                let tail_len = file_len.saturating_sub(start_off);
                let mut tmp_file: Option<File> = None;
                let mut in_mem_tail: Option<(Vec<u8>, Vec<u8>)> = None;
                if tail_len <= TAIL_IN_MEM_LIMIT {
                    let mut f = File::open(&path)?;
                    f.seek(SeekFrom::Start(start_off))?;
                    let mut old_tail = Vec::with_capacity(tail_len as usize);
                    f.read_to_end(&mut old_tail)?;
                    let new_tail = rewrite_tail_slice(
                        &old_tail,
                        start_off,
                        &target_offsets,
                        &removed,
                        &logical_removed,
                    )?;
                    in_mem_tail = Some((old_tail, new_tail));
                } else {
                    let mut tmp = tempfile::tempfile()?;
                    stream_rewrite_tail_to_file(
                        &path,
                        start_off,
                        &target_offsets,
                        &removed,
                        &logical_removed,
                        &mut tmp,
                    )?;
                    tmp_file = Some(tmp);
                }
                let backup = if ctx.auto_backup {
                    ctx.phase("backup");
                    let cached = in_mem_tail.as_ref().map(|(old, _)| old.as_slice());
                    Some(self.backup_for_tail(&path, cid, op, start_off, file_len, cached)?)
                } else {
                    None
                };
                ctx.phase("write");
                Self::check_revision_path(&path, revision)?;
                let write_res = if let Some((_, ref new_tail)) = in_mem_tail {
                    locked.replace_tail_bytes(start_off, new_tail)
                } else if let Some(ref mut tmp) = tmp_file {
                    locked.replace_tail_from_file(start_off, tmp).map(|_| ())
                } else {
                    Ok(())
                };
                if let Err(error) = write_res {
                    if let Some((ref old_tail, _)) = in_mem_tail {
                        let _ = locked.replace_tail_bytes(start_off, old_tail);
                    } else {
                        restore_locked_backup(&mut locked, &path, backup.as_ref());
                    }
                    return Err(error).with_context(|| {
                        format!(
                            "Не удалось сохранить уведомления Claude: {}",
                            path.display()
                        )
                    });
                }
                drop(locked);
                let new_revision = Self::revision_path(&path)?;
                ctx.phase("done");
                Ok(json!({
                    "provider":"claude","cid":cid,"tid":cid,"revision":new_revision,
                    "changed":true,"no_op":false,"added":0,"entry":Value::Null,
                    "deleted_count":deleted_keys.len(),"deleted_keys":deleted_keys,
                    "deleted_uuids":deleted_uuids,"backup":backup,"warns":[]
                }))
            }
            _ => bail!("Неизвестная операция уведомлений Claude: {op}"),
        }
    }
    fn delete_batch(&self, data: &Value, ctx: &OpContext) -> Result<Value> {
        let cid = j::required(data, "cid")?;
        let raw_keys: Vec<String> = data["keys"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        if raw_keys.is_empty() {
            bail!("Выберите хотя бы одно сообщение для удаления.");
        }
        self.assert_writable(Some(cid))?;
        let path = self.session(cid)?;
        let mut locked = j::LockedFile::open(&path, false)?;
        if !j::s(data, "revision").is_empty() {
            Self::check_revision_path(&path, j::s(data, "revision"))?;
        }
        let mut target_offsets = HashSet::new();
        let mut target_uuids = HashSet::new();
        for k in &raw_keys {
            if let Some(off) = k.strip_prefix('b').and_then(|s| s.parse::<u64>().ok()) {
                target_offsets.insert(off);
            } else {
                target_uuids.insert(k.clone());
            }
        }
        let file_len = path.metadata()?.len();
        if !target_uuids.is_empty() {
            let uuid_needles: Vec<&[u8]> = target_uuids.iter().map(String::as_bytes).collect();
            let mut reader = BufReader::with_capacity(256 * 1024, File::open(&path)?);
            let mut raw = Vec::new();
            let mut off = 0u64;
            loop {
                raw.clear();
                let n = reader.read_until(b'\n', &mut raw)?;
                if n == 0 {
                    break;
                }
                if uuid_needles
                    .iter()
                    .any(|needle| contains_bytes(&raw, needle))
                {
                    if let Ok(v) = serde_json::from_slice::<Value>(&raw) {
                        let id = j::s(&v, "uuid");
                        if !id.is_empty() && target_uuids.contains(id) {
                            target_offsets.insert(off);
                        }
                    }
                }
                off += n as u64;
            }
        }
        let Some(&min_off) = target_offsets.iter().min() else {
            bail!("Выбранные сообщения не найдены в сессии.");
        };
        if min_off >= file_len {
            bail!("Выбранные сообщения не найдены в сессии.");
        }
        let mut removed = HashMap::new();
        let mut logical_removed = HashMap::new();
        let mut retained = HashSet::new();
        let mut deleted_keys = Vec::new();
        let mut deleted_uuids = Vec::new();
        let mut removed_texts = Vec::new();
        let tail_len_from_min = file_len.saturating_sub(min_off);
        let mut preloaded_tail: Option<Vec<u8>> = None;
        if tail_len_from_min <= TAIL_IN_MEM_LIMIT {
            let mut f = File::open(&path)?;
            f.seek(SeekFrom::Start(min_off))?;
            let mut buf = Vec::with_capacity(tail_len_from_min as usize);
            f.read_to_end(&mut buf)?;
            let mut pos = 0usize;
            while pos < buf.len() {
                let rel_end = buf[pos..]
                    .iter()
                    .position(|&b| b == b'\n')
                    .map(|p| pos + p + 1)
                    .unwrap_or(buf.len());
                let line_raw = &buf[pos..rel_end];
                let line_off = min_off + pos as u64;
                pos = rel_end;
                if target_offsets.contains(&line_off) {
                    deleted_keys.push(format!("b{line_off}"));
                    if let Ok(val) = serde_json::from_slice::<Value>(line_raw) {
                        let old = edit_info(&val).0;
                        if !old.trim().is_empty() {
                            removed_texts.push(old);
                        }
                        let id = j::s(&val, "uuid").to_owned();
                        if !id.is_empty() {
                            deleted_uuids.push(id.clone());
                            removed.insert(
                                id.clone(),
                                val.get("parentUuid")
                                    .or_else(|| val.get("logicalParentUuid"))
                                    .cloned()
                                    .unwrap_or(Value::Null),
                            );
                            logical_removed.insert(
                                id,
                                val.get("logicalParentUuid")
                                    .or_else(|| val.get("parentUuid"))
                                    .cloned()
                                    .unwrap_or(Value::Null),
                            );
                        }
                    }
                } else if contains_bytes(line_raw, b"\"uuid\"") {
                    if let Ok(val) = serde_json::from_slice::<Value>(line_raw) {
                        let id = j::s(&val, "uuid");
                        if !id.is_empty() {
                            retained.insert(id.to_owned());
                        }
                    }
                }
            }
            preloaded_tail = Some(buf);
        } else {
            let mut f = File::open(&path)?;
            f.seek(SeekFrom::Start(min_off))?;
            let mut reader = BufReader::with_capacity(256 * 1024, f);
            let mut raw = Vec::new();
            let mut off = min_off;
            loop {
                raw.clear();
                let n = reader.read_until(b'\n', &mut raw)?;
                if n == 0 {
                    break;
                }
                let line_off = off;
                off += n as u64;
                if target_offsets.contains(&line_off) {
                    deleted_keys.push(format!("b{line_off}"));
                    if let Ok(val) = serde_json::from_slice::<Value>(&raw) {
                        let old = edit_info(&val).0;
                        if !old.trim().is_empty() {
                            removed_texts.push(old);
                        }
                        let id = j::s(&val, "uuid").to_owned();
                        if !id.is_empty() {
                            deleted_uuids.push(id.clone());
                            removed.insert(
                                id.clone(),
                                val.get("parentUuid")
                                    .or_else(|| val.get("logicalParentUuid"))
                                    .cloned()
                                    .unwrap_or(Value::Null),
                            );
                            logical_removed.insert(
                                id,
                                val.get("logicalParentUuid")
                                    .or_else(|| val.get("parentUuid"))
                                    .cloned()
                                    .unwrap_or(Value::Null),
                            );
                        }
                    }
                } else if contains_bytes(&raw, b"\"uuid\"") {
                    if let Ok(val) = serde_json::from_slice::<Value>(&raw) {
                        let id = j::s(&val, "uuid");
                        if !id.is_empty() {
                            retained.insert(id.to_owned());
                        }
                    }
                }
            }
        }
        if deleted_keys.is_empty() {
            bail!("Выбранные сообщения не найдены в сессии.");
        }
        removed.retain(|id, _| !retained.contains(id));
        logical_removed.retain(|id, _| !retained.contains(id));
        deleted_uuids.retain(|id| !retained.contains(id));
        validate_removed_maps(&removed, &logical_removed)?;

        let mut start_off = min_off;
        if start_off > 0 && (!removed.is_empty() || !logical_removed.is_empty()) {
            let needles: Vec<&[u8]> = removed.keys().map(String::as_bytes).collect();
            if head_references_any(&path, start_off, &needles) {
                start_off = 0;
                preloaded_tail = None;
            }
        }

        let bdir = if ctx.auto_backup {
            ctx.phase("backup");
            Some(self.backup_for_tail(
                &path,
                cid,
                "del_batch",
                start_off,
                file_len,
                preloaded_tail.as_deref(),
            )?)
        } else {
            None
        };
        ctx.phase("cut");
        let tail_len = file_len.saturating_sub(start_off);
        if let Some(old_tail) = preloaded_tail {
            let new_tail = rewrite_tail_slice(
                &old_tail,
                start_off,
                &target_offsets,
                &removed,
                &logical_removed,
            )?;
            if let Err(error) = locked.replace_tail_bytes(start_off, &new_tail) {
                let _ = locked.replace_tail_bytes(start_off, &old_tail);
                return Err(error);
            }
        } else if tail_len <= TAIL_IN_MEM_LIMIT {
            let mut f = File::open(&path)?;
            f.seek(SeekFrom::Start(start_off))?;
            let mut old_tail = Vec::with_capacity(tail_len as usize);
            f.read_to_end(&mut old_tail)?;
            let new_tail = rewrite_tail_slice(
                &old_tail,
                start_off,
                &target_offsets,
                &removed,
                &logical_removed,
            )?;
            if let Err(error) = locked.replace_tail_bytes(start_off, &new_tail) {
                let _ = locked.replace_tail_bytes(start_off, &old_tail);
                return Err(error);
            }
        } else {
            let mut tmp = tempfile::tempfile()?;
            stream_rewrite_tail_to_file(
                &path,
                start_off,
                &target_offsets,
                &removed,
                &logical_removed,
                &mut tmp,
            )?;
            if let Err(error) = locked.replace_tail_from_file(start_off, &mut tmp) {
                restore_locked_backup(&mut locked, &path, bdir.as_ref());
                return Err(error);
            }
        }
        drop(locked);
        self.touch_desktop_sessions(cid);
        ctx.phase("leak");
        let leak_off = if start_off > 0 && file_len >= PARTIAL_TAIL_MIN_FILE {
            start_off
        } else {
            0
        };
        let hist = self.history();
        let leaks = j::leak_check_from(&[(&path, leak_off), (&hist, 0)], &removed_texts);
        ctx.phase("done");
        Ok(json!({
            "thread": cid,
            "deleted_count": deleted_keys.len(),
            "deleted_keys": deleted_keys,
            "deleted_uuids": deleted_uuids,
            "backup": bdir,
            "leaks": leaks,
            "warns": self.post_mutate_warns()
        }))
    }
    fn mutate(&self, op: &str, data: &Value, ctx: &OpContext) -> Result<Value> {
        let cid = j::required(data, "cid")?;
        self.assert_writable(Some(cid))?;
        let path = self.session(cid)?;
        let key = j::required(data, "key")?;
        let mut locked = j::LockedFile::open(&path, false)?;
        if op != "delete_single" || !j::s(data, "revision").is_empty() {
            Self::check_revision_path(&path, j::s(data, "revision"))?;
        }
        let off = Self::resolve_key_offset(&path, key)?;
        let file_len = path.metadata()?.len();
        let target_line = j::read_at(&path, off)?;
        let old_line_len = target_line.raw.len();
        let obj = target_line.obj()?;
        let old = edit_info(&obj).0;
        let hist = self.history();

        match op {
            "apply_edit" => {
                let text = j::s(data, "text");
                if text.trim().is_empty() {
                    bail!("Пустой текст, сохранение отменено.")
                }
                let mut edited = obj;
                set_text(&mut edited, text)?;
                let mut new_raw = serde_json::to_vec(&edited)?;
                new_raw.extend_from_slice(j::ending(&target_line.raw));
                let tail_len = file_len.saturating_sub(off);
                let cached_tail = if tail_len <= TAIL_IN_MEM_LIMIT && new_raw.len() != old_line_len
                {
                    let mut f = File::open(&path)?;
                    f.seek(SeekFrom::Start(off))?;
                    let mut tail = Vec::with_capacity(tail_len as usize);
                    f.read_to_end(&mut tail)?;
                    Some(tail)
                } else {
                    None
                };
                let bdir = if ctx.auto_backup {
                    ctx.phase("backup");
                    Some(self.backup_for_tail(
                        &path,
                        cid,
                        "web_edit",
                        off,
                        file_len,
                        cached_tail.as_deref(),
                    )?)
                } else {
                    None
                };
                ctx.phase("edit");
                let write_res = if let Some(ref old_tail) = cached_tail {
                    let mut new_tail =
                        Vec::with_capacity(old_tail.len() - old_line_len + new_raw.len());
                    new_tail.extend_from_slice(&new_raw);
                    new_tail.extend_from_slice(&old_tail[old_line_len..]);
                    locked.replace_tail_bytes(off, &new_tail)
                } else {
                    locked.replace_tail(off, &new_raw, old_line_len)
                };
                if let Err(error) = write_res {
                    if let Some(ref tail) = cached_tail {
                        let _ = locked.replace_tail_bytes(off, tail);
                    } else {
                        restore_locked_backup(&mut locked, &path, bdir.as_ref());
                    }
                    return Err(error);
                }
                drop(locked);
                self.touch_desktop_sessions(cid);
                ctx.phase("leak");
                let mut rep = json!({"tid":cid,"key":key,"old":old,"updated":true});
                rep["leaks"] = j::leak_check_from(&[(&path, 0), (&hist, 0)], &[]);
                rep["backup"] = json!(bdir);
                rep["warns"] = json!(self.post_mutate_warns());
                ctx.phase("done");
                Ok(rep)
            }
            "delete_single" => {
                let uuid = obj["uuid"].clone();
                let parent = obj["parentUuid"].clone();
                let logical_parent = obj
                    .get("logicalParentUuid")
                    .or_else(|| obj.get("parentUuid"))
                    .cloned()
                    .unwrap_or(Value::Null);
                let mut removed = HashMap::new();
                let mut logical_removed = HashMap::new();
                if let Some(id) = uuid.as_str().filter(|s| !s.is_empty()) {
                    removed.insert(id.to_owned(), parent);
                    logical_removed.insert(id.to_owned(), logical_parent);
                }
                let mut target_offsets = HashSet::new();
                target_offsets.insert(off);
                let mut start_off = off;
                if start_off > 0 {
                    if let Some(id) = uuid.as_str().filter(|s| !s.is_empty()) {
                        if head_references_any(&path, start_off, &[id.as_bytes()]) {
                            start_off = 0;
                        }
                    }
                }
                let tail_len = file_len.saturating_sub(start_off);
                let cached_tail = if tail_len <= TAIL_IN_MEM_LIMIT {
                    let mut f = File::open(&path)?;
                    f.seek(SeekFrom::Start(start_off))?;
                    let mut tail = Vec::with_capacity(tail_len as usize);
                    f.read_to_end(&mut tail)?;
                    Some(tail)
                } else {
                    None
                };
                let bdir = if ctx.auto_backup {
                    ctx.phase("backup");
                    Some(self.backup_for_tail(
                        &path,
                        cid,
                        "del_single",
                        start_off,
                        file_len,
                        cached_tail.as_deref(),
                    )?)
                } else {
                    None
                };
                ctx.phase("cut");
                if let Some(old_tail) = cached_tail {
                    let new_tail = rewrite_tail_slice(
                        &old_tail,
                        start_off,
                        &target_offsets,
                        &removed,
                        &logical_removed,
                    )?;
                    if let Err(error) = locked.replace_tail_bytes(start_off, &new_tail) {
                        let _ = locked.replace_tail_bytes(start_off, &old_tail);
                        return Err(error);
                    }
                } else {
                    let mut tmp = tempfile::tempfile()?;
                    stream_rewrite_tail_to_file(
                        &path,
                        start_off,
                        &target_offsets,
                        &removed,
                        &logical_removed,
                        &mut tmp,
                    )?;
                    if let Err(error) = locked.replace_tail_from_file(start_off, &mut tmp) {
                        restore_locked_backup(&mut locked, &path, bdir.as_ref());
                        return Err(error);
                    }
                }
                drop(locked);
                self.touch_desktop_sessions(cid);
                ctx.phase("leak");
                let leak_off = if start_off > 0 && file_len >= PARTIAL_TAIL_MIN_FILE {
                    start_off
                } else {
                    0
                };
                let removed_texts = vec![old];
                let mut rep = json!({"thread":cid,"deleted_key":key,"deleted_uuid":uuid});
                rep["leaks"] = j::leak_check_from(&[(&path, leak_off), (&hist, 0)], &removed_texts);
                rep["backup"] = json!(bdir);
                rep["warns"] = json!(self.post_mutate_warns());
                ctx.phase("done");
                Ok(rep)
            }
            "apply_cut" => {
                let mode = j::s(data, "mode");
                if !matches!(mode, "head" | "tail") {
                    bail!("Недопустимый режим обрезки")
                }
                if mode == "tail" {
                    let (mut rep, removed_texts, _) =
                        stream_cut_report(&path, cid, "tail", off, None, true)?;
                    let bdir = if ctx.auto_backup {
                        ctx.phase("backup");
                        Some(self.backup_for_tail(&path, cid, "web_cut", off, file_len, None)?)
                    } else {
                        None
                    };
                    ctx.phase("cut");
                    if let Err(error) = locked.truncate_at(off) {
                        restore_locked_backup(&mut locked, &path, bdir.as_ref());
                        return Err(error);
                    }
                    drop(locked);
                    self.touch_desktop_sessions(cid);
                    ctx.phase("leak");
                    let leak_off = if off > 0 && file_len >= PARTIAL_TAIL_MIN_FILE {
                        off
                    } else {
                        0
                    };
                    rep["leaks"] =
                        j::leak_check_from(&[(&path, leak_off), (&hist, 0)], &removed_texts);
                    rep["backup"] = json!(bdir);
                    rep["warns"] = json!(self.post_mutate_warns());
                    ctx.phase("done");
                    return Ok(rep);
                }
                let (mut rep, removed_texts, preamble) =
                    stream_cut_report(&path, cid, "head", 0, Some(off), true)?;
                let mut target = obj;
                if target.get("parentUuid").is_some() {
                    target["parentUuid"] = Value::Null;
                }
                let mut target_raw = serde_json::to_vec(&target)?;
                target_raw.extend_from_slice(j::ending(&target_line.raw));
                let mut tmp = tempfile::tempfile()?;
                {
                    let mut writer = BufWriter::with_capacity(256 * 1024, &mut tmp);
                    for p_line in &preamble {
                        writer.write_all(p_line)?;
                    }
                    writer.write_all(&target_raw)?;
                    let rest_start = off + old_line_len as u64;
                    if rest_start < file_len {
                        let mut src = File::open(&path)?;
                        src.seek(SeekFrom::Start(rest_start))?;
                        let mut buf = vec![0u8; 256 * 1024];
                        loop {
                            let n = src.read(&mut buf)?;
                            if n == 0 {
                                break;
                            }
                            writer.write_all(&buf[..n])?;
                        }
                    }
                    writer.flush()?;
                }
                let bdir = if ctx.auto_backup {
                    ctx.phase("backup");
                    Some(self.backup_path(&path, cid, "web_cut")?)
                } else {
                    None
                };
                ctx.phase("cut");
                if let Err(error) = locked.replace_tail_from_file(0, &mut tmp) {
                    restore_locked_backup(&mut locked, &path, bdir.as_ref());
                    return Err(error);
                }
                drop(locked);
                self.touch_desktop_sessions(cid);
                ctx.phase("leak");
                rep["leaks"] = j::leak_check_from(&[(&path, 0), (&hist, 0)], &removed_texts);
                rep["backup"] = json!(bdir);
                rep["warns"] = json!(self.post_mutate_warns());
                ctx.phase("done");
                Ok(rep)
            }
            _ => bail!("Неизвестная операция"),
        }
    }
    fn delete_conv(&self, data: &Value, ctx: &OpContext) -> Result<Value> {
        let cid = j::required(data, "cid")?;
        self.assert_writable(Some(cid))?;
        let path = self.session(cid)?;
        let guard = j::LockedFile::open(&path, false)?;
        let is_sub = subagent_info(&self.projects(), &path).is_some();
        let (bdir, moved) = if ctx.auto_backup {
            ctx.phase("backup");
            let (dir, was_moved) = self.backup_delete_conv(&path, cid, guard)?;
            (Some(dir), was_moved)
        } else {
            drop(guard);
            (None, false)
        };
        ctx.phase("cut");
        if !moved {
            fs::remove_file(&path)?;
        }
        self.invalidate_paths(Some(cid));
        if is_sub {
            let meta = path.with_extension("meta.json");
            if meta.is_file() {
                let _ = fs::remove_file(meta);
            }
        } else {
            let sub = path.parent().unwrap().join(cid);
            if sub.is_dir() {
                fs::remove_dir_all(sub)?;
            }
            if self.history().is_file() {
                let lines = j::read_lines(&self.history())?;
                let kept: Vec<_> = lines
                    .into_iter()
                    .filter(|l| !l.obj().is_ok_and(|v| j::s(&v, "sessionId") == cid))
                    .collect();
                j::atomic_write(&self.history(), &j::write_lines(&kept))?;
            }
        }
        if !self.test_mode() {
            for p in self.find_desktop_sessions(cid) {
                let _ = fs::remove_file(p);
            }
        }
        ctx.phase("done");
        Ok(
            json!({"deleted":cid,"provider":"claude","backup":bdir,"warns":if self.running().is_empty(){Vec::<String>::new()}else{vec!["Запущен Claude. Перезапустите сессию в приложении или терминале.".into()]} }),
        )
    }
    fn backup_file(&self, bdir: &Path, meta: &Value) -> Option<PathBuf> {
        let name = j::s(meta, "file_name");
        if !name.is_empty() {
            if let Ok(p) = j::safe_join(bdir, name) {
                if p.is_file() {
                    return Some(p);
                }
            }
        }
        j::paths(bdir, "jsonl").into_iter().next()
    }
    fn backup_title(
        &self,
        bdir: &Path,
        cid: &str,
        src: Option<&Path>,
        titles: Option<&HashMap<String, String>>,
    ) -> String {
        let custom = j::load_json(&bdir.join("custom-title.json"))
            .ok()
            .map(|v| j::s(&v, "customTitle").to_string())
            .filter(|s| !s.is_empty());
        if let Some(t) = custom {
            return t;
        }
        if let Some(map) = titles {
            if let Some(t) = map.get(cid).filter(|s| !s.is_empty()) {
                return t.clone();
            }
        } else {
            let t = self.title(cid);
            if t != cid {
                return t;
            }
        }
        if let Some(src) = src {
            let (t, _) = extract_title(src);
            if !t.is_empty() {
                return t;
            }
        }
        cid.into()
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
        let mut groups = Vec::new();
        let mut count = 0;
        let mut size = 0;
        for dir in roots {
            let id = dir.file_name().unwrap_or_default().to_string_lossy();
            let mut backups = Vec::new();
            let mut title = String::new();
            for bdir in j::dirs(&dir) {
                let Ok(meta) = j::load_json(&bdir.join("backup.meta.json")) else {
                    continue;
                };
                let src = self.backup_file(&bdir, &meta);
                if title.is_empty() {
                    title = self.backup_title(&bdir, &id, src.as_deref(), Some(&title_map));
                }
                let sz = crate::storage::cached_backup_size(&bdir);
                count += 1;
                size += sz;
                backups.push(json!({"provider":"claude","cid":id,"dir":bdir,"name":bdir.file_name().unwrap_or_default().to_string_lossy(),"size":sz,"meta":meta,"restorable":true,"inspectable":src.is_some(),"reason":""}));
            }
            if !backups.is_empty() {
                groups.push(json!({"provider":"claude","cid":id,"title":title,"backups":backups}));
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
        let meta = j::load_json(&bdir.join("backup.meta.json")).unwrap_or(json!({}));
        let src = self
            .backup_file(&bdir, &meta)
            .context("Файл JSONL отсутствует в резервной копии Claude.")?;
        let cid = if !j::s(&meta, "tid").is_empty() {
            j::s(&meta, "tid").to_string()
        } else {
            bdir.parent()
                .unwrap()
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        };
        let (items, cursor, msgs) = Self::read_page(&src, data, false)?;
        Ok(
            json!({"provider":"claude","cid":cid,"backup_dir":bdir,"backup_name":bdir.file_name().unwrap().to_string_lossy(),"title":self.backup_title(&bdir,&cid,Some(&src),None),"readonly":true,"turns":j::turns(items),"page_msgs":msgs,"total_label":format!("загружено: {msgs}"),"cursor":cursor,"has_more":cursor.is_some(),"writable":false}),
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
        let name = j::required(&meta, "file_name")?;
        j::valid_id(name)?;
        let src = j::safe_join(&bdir, name)?;
        let rel = j::s(&meta, "relative_path");
        let slug = j::s(&meta, "project_slug");
        let target = if !rel.is_empty() {
            j::safe_join(&self.projects(), rel)?
        } else if !slug.is_empty() {
            j::safe_join(&self.projects(), &format!("{slug}/{name}"))?
        } else {
            self.session(cid)?
        };
        if target.file_stem().and_then(|n| n.to_str()) != Some(cid) {
            bail!("Резервная копия относится к другой сессии.")
        };
        if meta["partial_tail"] == true {
            let tail_offset = meta["tail_offset"]
                .as_u64()
                .context("Отсутствует tail_offset в резервной копии")?;
            let original_size = meta["original_size"]
                .as_u64()
                .context("Отсутствует original_size в резервной копии")?;
            let expected_tail_sha = j::s(&meta, "tail_sha256");
            if expected_tail_sha.is_empty() || j::hash_file(&src)? != expected_tail_sha {
                bail!("Контрольная сумма хвостовой резервной копии не совпадает")
            }
            if !target.is_file() {
                bail!("Исходный файл сессии отсутствует для восстановления частичной копии.");
            }
            ctx.phase("restore");
            let mut locked = j::LockedFile::open(&target, false)?;
            let cur_len = locked.file.metadata()?.len();
            if cur_len < tail_offset {
                bail!("Файл сессии был укорочен до точки частичной резервной копии.");
            }
            let expected_edge = j::s(&meta, "prefix_edge_sha256");
            if !expected_edge.is_empty()
                && prefix_edge_hash(&mut locked.file, tail_offset)? != expected_edge
            {
                bail!("Начало файла сессии изменилось после создания частичной копии.");
            }
            let mut src_file = File::open(&src)?;
            let written = locked.replace_tail_from_file(tail_offset, &mut src_file)?;
            if tail_offset + written != original_size {
                bail!("Размер восстановленного файла не совпадает с исходным.");
            }
            self.invalidate_paths(None);
            ctx.phase("done");
            return Ok(json!({"restored":bdir,"target":target,"partial_tail":true}));
        }
        let expected_sha = j::s(&meta, "sha256");
        if !expected_sha.is_empty() {
            if j::hash_file(&src)? != expected_sha {
                bail!("Контрольная сумма файла в резервной копии не совпадает")
            }
        } else if meta["moved"].as_bool() == Some(true) {
            if let Some(expected_size) = meta["size"].as_u64() {
                if src.metadata()?.len() != expected_size {
                    bail!("Размер файла в резервной копии не совпадает")
                }
            }
        } else {
            bail!("Контрольная сумма файла в резервной копии не совпадает")
        }
        ctx.phase("restore");
        if target.is_file() {
            let mut locked = j::LockedFile::open(&target, false)?;
            locked.replace_from(&src)?;
        } else {
            j::copy_atomic(&src, &target)?;
        }
        self.invalidate_paths(None);
        let custom = bdir.join("custom-title.json");
        if custom.is_file() {
            j::copy_checked(
                &custom,
                &target.parent().unwrap().join(cid).join("custom-title.json"),
            )?;
        }
        if bdir.join("session-data").is_dir() {
            copy_tree(
                &bdir.join("session-data"),
                &target.parent().unwrap().join(cid),
            )?;
        }
        if let Some(saved) = meta["history_lines"].as_array() {
            let mut raw = fs::read_to_string(self.history()).unwrap_or_default();
            let mut set: HashSet<String> = raw.lines().map(str::to_string).collect();
            for l in saved.iter().filter_map(Value::as_str) {
                if set.insert(l.into()) {
                    if !raw.is_empty() && !raw.ends_with('\n') {
                        raw.push('\n');
                    }
                    raw.push_str(l);
                    raw.push('\n');
                }
            }
            j::atomic_write(&self.history(), raw.as_bytes())?;
        }
        if !self.test_mode() {
            if let Some(arr) = meta.get("desktop_sessions").and_then(Value::as_array) {
                for item in arr {
                    let backup_file = j::s(item, "backup_file");
                    let original_path = j::s(item, "original_path");
                    if backup_file.is_empty() || original_path.is_empty() {
                        continue;
                    }
                    let Ok(src) = j::safe_join(&bdir, backup_file) else {
                        continue;
                    };
                    if !src.is_file() {
                        continue;
                    }
                    let dst = PathBuf::from(original_path);
                    let valid_dst = dst
                        .file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("local_") && n.ends_with(".json"))
                        && dst
                            .components()
                            .any(|c| c.as_os_str() == "claude-code-sessions");
                    if valid_dst {
                        if let Some(parent) = dst.parent() {
                            let _ = fs::create_dir_all(parent);
                        }
                        if let Ok(bytes) = fs::read(&src) {
                            let _ = crate::storage::atomic_write(&dst, &bytes);
                        }
                    }
                }
            }
        }
        ctx.phase("done");
        Ok(json!({"restored":bdir,"target":target}))
    }
    fn export(&self, data: &Value) -> Result<Value> {
        static REMINDER_RE: OnceLock<Regex> = OnceLock::new();
        let cid = j::required(data, "cid")?;
        let p = self.session(cid)?;
        let (_, cwd) = extract_title(&p);
        let remove = REMINDER_RE
            .get_or_init(|| Regex::new(r"<system-reminder>[\s\S]*?</system-reminder>\s*").unwrap());
        let mut entries = Vec::new();
        let mut reader = BufReader::with_capacity(256 * 1024, File::open(&p)?);
        let mut raw = Vec::new();
        let mut offset = 0u64;
        loop {
            raw.clear();
            let n = reader.read_until(b'\n', &mut raw)?;
            if n == 0 {
                break;
            }
            if let Ok(obj) = serde_json::from_slice::<Value>(&raw) {
                if let Some(it) = history_item(&obj, offset) {
                    let k = j::s(&it, "kind");
                    let mut text = j::s(&it, "text").to_string();
                    if k == "user" {
                        let c = remove.replace_all(&text, "").trim().to_string();
                        if !c.is_empty() {
                            text = c
                        }
                    }
                    if text.trim().is_empty() && j::s(&it, "tool").is_empty() {
                        offset += n as u64;
                        continue;
                    }
                    let mut exported = json!({"kind":k,"subtype":it.get("subtype").cloned().unwrap_or(json!(k)),"label":it.get("label").cloned().unwrap_or(json!(k)),"text":text,"ts":it["ts"],"tool":it["tool"],"status":it["status"],"code":""});
                    if j::s(&obj, "type") == "system"
                        && j::s(&obj, "subtype") == "informational"
                        && matches!(
                            j::s(&obj, "level"),
                            "info" | "notice" | "suggestion" | "warning"
                        )
                    {
                        exported["subtype"] = json!("informational");
                        exported["status"] = obj["level"].clone();
                    }
                    entries.push(exported);
                }
            }
            offset += n as u64;
        }
        Ok(j::normalized_doc(
            "claude",
            cid,
            &self.title(cid),
            &j::strip_long_prefix(&cwd),
            p.metadata()?.len(),
            entries,
            data["include_tools"] != false,
        ))
    }
    fn preview_slim(&self, data: &Value) -> Result<Value> {
        let cid = j::required(data, "cid")?;
        let path = self.session(cid)?;
        let threshold = (data["tool_threshold_kb"]
            .as_u64()
            .unwrap_or(4)
            .clamp(1, 512)
            * 1024) as usize;
        let mut thinking_count = 0usize;
        let mut thinking_bytes = 0usize;
        let mut heavy_tool_count = 0usize;
        let mut heavy_tool_bytes = 0usize;
        let mut reader = BufReader::with_capacity(1024 * 1024, File::open(&path)?);
        let mut raw = Vec::new();
        loop {
            raw.clear();
            let n = reader.read_until(b'\n', &mut raw)?;
            if n == 0 {
                break;
            }
            if !contains_bytes(&raw, b"\"thinking\"")
                && !contains_bytes(&raw, b"\"redacted_thinking\"")
                && !contains_bytes(&raw, b"\"tool_result\"")
            {
                continue;
            }
            let Ok(obj) = serde_json::from_slice::<Value>(&raw) else {
                continue;
            };
            if let Some(arr) = obj["message"]["content"].as_array() {
                for item in arr {
                    let typ = j::s(item, "type");
                    if matches!(typ, "thinking" | "redacted_thinking") {
                        let sz = j::json_serialized_len(item);
                        thinking_count += 1;
                        thinking_bytes += sz;
                    } else if typ == "tool_result" {
                        let sz = j::json_serialized_len(&item["content"]);
                        if sz > threshold {
                            heavy_tool_count += 1;
                            heavy_tool_bytes += sz.saturating_sub(48);
                        }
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
            "can_slim": true,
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
        let path = self.session(cid)?;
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
        let mut locked = j::LockedFile::open(&path, false)?;
        let original_len = path.metadata()?.len();
        let mut relinks: HashMap<String, Value> = HashMap::new();
        let mut thinking_removed = 0usize;
        let mut tools_trimmed = 0usize;
        let mut tmp1 = tempfile::tempfile()?;
        let mut new_len = 0u64;
        {
            let mut reader = BufReader::with_capacity(256 * 1024, File::open(&path)?);
            let mut writer = BufWriter::with_capacity(256 * 1024, &mut tmp1);
            let mut raw = Vec::new();
            loop {
                raw.clear();
                let n = reader.read_until(b'\n', &mut raw)?;
                if n == 0 {
                    break;
                }
                let may_hit = (remove_thinking
                    && (contains_bytes(&raw, b"\"thinking\"")
                        || contains_bytes(&raw, b"\"redacted_thinking\"")))
                    || (trim_heavy_tools && contains_bytes(&raw, b"\"tool_result\""));
                if !may_hit {
                    writer.write_all(&raw)?;
                    new_len += raw.len() as u64;
                    continue;
                }
                let Ok(mut obj) = serde_json::from_slice::<Value>(&raw) else {
                    writer.write_all(&raw)?;
                    new_len += raw.len() as u64;
                    continue;
                };
                let mut modified = false;
                let mut drop_line = false;
                if let Some(arr) = obj
                    .get_mut("message")
                    .and_then(|m| m.get_mut("content"))
                    .and_then(Value::as_array_mut)
                {
                    let mut next_arr = Vec::with_capacity(arr.len());
                    for mut item in arr.drain(..) {
                        let typ = j::s(&item, "type").to_owned();
                        if remove_thinking
                            && matches!(typ.as_str(), "thinking" | "redacted_thinking")
                        {
                            thinking_removed += 1;
                            modified = true;
                            continue;
                        }
                        if trim_heavy_tools && typ == "tool_result" {
                            let sz = j::json_serialized_len(&item["content"]);
                            if sz > threshold {
                                item["content"] = json!(format!(
                                    "[trimmed by K1tty Tools: {:.1} KB]",
                                    sz as f64 / 1024.0
                                ));
                                tools_trimmed += 1;
                                modified = true;
                            }
                        }
                        next_arr.push(item);
                    }
                    if modified && next_arr.is_empty() {
                        drop_line = true;
                    } else {
                        *arr = next_arr;
                    }
                }
                if trim_heavy_tools && modified {
                    for key in ["toolUseResult", "tool_use_result"] {
                        if let Some(v) = obj.get(key) {
                            let sz = j::json_serialized_len(v);
                            if sz > threshold {
                                obj[key] = json!(format!(
                                    "[trimmed by K1tty Tools: {:.1} KB]",
                                    sz as f64 / 1024.0
                                ));
                            }
                        }
                    }
                }
                if drop_line {
                    if let Some(id) = obj["uuid"].as_str().filter(|s| !s.is_empty()) {
                        relinks.insert(id.to_owned(), obj["parentUuid"].clone());
                    }
                } else if modified {
                    let end = j::ending(&raw);
                    let mut out_line = serde_json::to_vec(&obj)?;
                    out_line.extend_from_slice(end);
                    writer.write_all(&out_line)?;
                    new_len += out_line.len() as u64;
                } else {
                    writer.write_all(&raw)?;
                    new_len += raw.len() as u64;
                }
            }
            writer.flush()?;
        }
        if thinking_removed == 0 && tools_trimmed == 0 {
            return Ok(json!({
                "provider": "claude",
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
        let mut final_tmp = if relinks.is_empty() {
            tmp1
        } else {
            tmp1.seek(SeekFrom::Start(0))?;
            let mut tmp2 = tempfile::tempfile()?;
            new_len = 0;
            {
                let mut reader = BufReader::with_capacity(256 * 1024, &mut tmp1);
                let mut writer = BufWriter::with_capacity(256 * 1024, &mut tmp2);
                let mut raw = Vec::new();
                loop {
                    raw.clear();
                    let n = reader.read_until(b'\n', &mut raw)?;
                    if n == 0 {
                        break;
                    }
                    if contains_bytes(&raw, b"parentUuid") {
                        if let Ok(mut row) = serde_json::from_slice::<Value>(&raw) {
                            let mut changed_parent = false;
                            if let Some(mut cur) = row.get("parentUuid").cloned() {
                                let mut hops = 0;
                                while hops < 32 {
                                    let Some(cur_id) = cur.as_str() else {
                                        break;
                                    };
                                    if let Some(next_parent) = relinks.get(cur_id) {
                                        cur = next_parent.clone();
                                        changed_parent = true;
                                        hops += 1;
                                    } else {
                                        break;
                                    }
                                }
                                if changed_parent {
                                    row["parentUuid"] = cur;
                                    let end = j::ending(&raw);
                                    let mut out_line = serde_json::to_vec(&row)?;
                                    out_line.extend_from_slice(end);
                                    writer.write_all(&out_line)?;
                                    new_len += out_line.len() as u64;
                                    continue;
                                }
                            }
                        }
                    }
                    writer.write_all(&raw)?;
                    new_len += raw.len() as u64;
                }
                writer.flush()?;
            }
            tmp2
        };
        let backup = if ctx.auto_backup {
            ctx.phase("backup");
            Some(self.backup_path(&path, cid, "slim")?)
        } else {
            None
        };
        ctx.phase("cut");
        let freed_bytes = original_len.saturating_sub(new_len) as usize;
        if let Err(error) = locked.replace_tail_from_file(0, &mut final_tmp) {
            restore_locked_backup(&mut locked, &path, backup.as_ref());
            return Err(error);
        }
        drop(locked);
        self.touch_desktop_sessions(cid);
        let new_revision = Self::revision_path(&path)?;
        ctx.phase("done");
        Ok(json!({
            "provider": "claude",
            "cid": cid,
            "changed": true,
            "thinking_removed": thinking_removed,
            "tools_trimmed": tools_trimmed,
            "freed_bytes": freed_bytes,
            "freed_tokens": (freed_bytes + 3) / 4,
            "revision": new_revision,
            "backup": backup,
            "warns": if self.running().is_empty() { Vec::<String>::new() } else { vec!["Запущен Claude. Переоткройте сессию для обновления.".into()] }
        }))
    }
}
const CLAUDE_FIXED_TEXTS: [&str; 32] = [
    "Conversation compacted",
    "Результат инструмента",
    "Уведомление безопасности (Safety Classifier)",
    "Компакция (сводка)",
    "Локальная команда",
    "Сообщение агента (Peer)",
    "Системная заметка (Meta)",
    "Отчёт субагента",
    "Вы (в ходе ответа)",
    "Уведомление задачи",
    "Контекст хука / сессии",
    "Системное напоминание",
    "Инструкции (MEMORY / CLAUDE.md)",
    "Файл плана",
    "Режим плана",
    "Выход из режима плана",
    "Системный промпт (snapshot)",
    "Скиллы",
    "Контекст сессии",
    "Ошибка API Claude",
    "Вы",
    "Claude",
    "Размышления (thinking)",
    "Компакция",
    "Информация Claude",
    "Рекомендация Claude",
    "Предупреждение Claude",
    "Уведомление Claude (Notice)",
    "Система",
    "Инструмент",
    "Ошибка",
    "Прочее",
];
const CLAUDE_LABEL_PARTS: [&str; 5] = [
    "Вывод (",
    ")",
    "Команда: ",
    "Отчёт субагента (",
    "Сообщение агента (",
];

impl ClaudeProvider {
    fn visit_lines(&self, cid: &str, f: &mut dyn FnMut(u64, &[u8]) -> bool) -> Result<()> {
        let path = self.session(cid)?;
        let mut reader = BufReader::with_capacity(1024 * 1024, File::open(&path)?);
        let mut raw = Vec::new();
        let mut offset = 0u64;
        loop {
            raw.clear();
            let n = reader.read_until(b'\n', &mut raw)?;
            if n == 0 {
                break;
            }
            if claude_raw_may_be_entry(&raw) && !f(offset, &raw) {
                return Ok(());
            }
            offset += n as u64;
        }
        Ok(())
    }
}

fn claude_emit_entry(raw: &[u8], offset: u64, f: &mut dyn FnMut(EntryRef<'_>) -> bool) -> bool {
    let Ok(v) = serde_json::from_slice::<Value>(raw) else {
        return true;
    };
    let Some(it) = history_item(&v, offset) else {
        return true;
    };
    let k = j::s(&it, "kind");
    let subtype = it.get("subtype").and_then(Value::as_str).unwrap_or(k);
    let default_label;
    let label = match it.get("label").and_then(Value::as_str) {
        Some(l) => l,
        None => {
            default_label = j::label(k, "Claude");
            &default_label
        }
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

struct ClaudeToolSubLen(Option<usize>);

impl<'de> Deserialize<'de> for ClaudeToolSubLen {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = ClaudeToolSubLen;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("tool_result content item")
            }
            fn visit_str<E: serde::de::Error>(
                self,
                v: &str,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ClaudeToolSubLen(Some(v.len())))
            }
            fn visit_map<A: MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                let mut text_len = None;
                while let Some(k) = map.next_key::<Cow<'de, str>>()? {
                    if k == "text" {
                        if let j::RawLen::Str(n) = map.next_value::<j::RawLen>()? {
                            if n > 0 {
                                text_len = Some(n);
                            }
                        }
                    } else {
                        let _ = map.next_value::<IgnoredAny>()?;
                    }
                }
                Ok(ClaudeToolSubLen(text_len))
            }
            fn visit_unit<E: serde::de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(ClaudeToolSubLen(None))
            }
            fn visit_bool<E: serde::de::Error>(
                self,
                _: bool,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ClaudeToolSubLen(None))
            }
            fn visit_i64<E: serde::de::Error>(self, _: i64) -> std::result::Result<Self::Value, E> {
                Ok(ClaudeToolSubLen(None))
            }
            fn visit_u64<E: serde::de::Error>(self, _: u64) -> std::result::Result<Self::Value, E> {
                Ok(ClaudeToolSubLen(None))
            }
            fn visit_f64<E: serde::de::Error>(self, _: f64) -> std::result::Result<Self::Value, E> {
                Ok(ClaudeToolSubLen(None))
            }
            fn visit_seq<A: SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                while seq.next_element::<IgnoredAny>()?.is_some() {}
                Ok(ClaudeToolSubLen(None))
            }
        }
        d.deserialize_any(V)
    }
}

struct ClaudeToolContentLen {
    bytes: usize,
    parts: usize,
}

impl<'de> Deserialize<'de> for ClaudeToolContentLen {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = ClaudeToolContentLen;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("tool_result content")
            }
            fn visit_str<E: serde::de::Error>(
                self,
                v: &str,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ClaudeToolContentLen {
                    bytes: v.len(),
                    parts: 1,
                })
            }
            fn visit_seq<A: SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                let mut bytes = 0usize;
                let mut parts = 0usize;
                while let Some(ClaudeToolSubLen(len)) = seq.next_element()? {
                    if let Some(n) = len {
                        bytes += n;
                        parts += 1;
                    }
                }
                Ok(ClaudeToolContentLen { bytes, parts })
            }
            fn visit_unit<E: serde::de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(ClaudeToolContentLen { bytes: 0, parts: 0 })
            }
            fn visit_bool<E: serde::de::Error>(
                self,
                _: bool,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ClaudeToolContentLen { bytes: 0, parts: 0 })
            }
            fn visit_i64<E: serde::de::Error>(self, _: i64) -> std::result::Result<Self::Value, E> {
                Ok(ClaudeToolContentLen { bytes: 0, parts: 0 })
            }
            fn visit_u64<E: serde::de::Error>(self, _: u64) -> std::result::Result<Self::Value, E> {
                Ok(ClaudeToolContentLen { bytes: 0, parts: 0 })
            }
            fn visit_f64<E: serde::de::Error>(self, _: f64) -> std::result::Result<Self::Value, E> {
                Ok(ClaudeToolContentLen { bytes: 0, parts: 0 })
            }
            fn visit_map<A: MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(ClaudeToolContentLen { bytes: 0, parts: 0 })
            }
        }
        d.deserialize_any(V)
    }
}

#[derive(serde::Deserialize)]
struct ClaudeToolBlock {
    #[serde(rename = "type", default)]
    typ: Option<String>,
    #[serde(default)]
    tool_use_id: Option<String>,
    #[serde(default)]
    content: Option<ClaudeToolContentLen>,
}

#[derive(serde::Deserialize)]
struct ClaudeToolMessage {
    #[serde(default)]
    content: Option<Vec<ClaudeToolBlock>>,
}

#[derive(serde::Deserialize)]
struct ClaudeToolLine {
    #[serde(rename = "type", default)]
    typ: Option<String>,
    #[serde(default)]
    message: Option<ClaudeToolMessage>,
}

fn claude_tool_result_size(raw: &[u8]) -> Option<(String, usize)> {
    if !contains_bytes(raw, b"\"tool_result\"") {
        return None;
    }
    let line: ClaudeToolLine = serde_json::from_slice(raw).ok()?;
    if line.typ.as_deref() != Some("user") {
        return None;
    }
    let blocks = line.message?.content?;
    let mut found = false;
    let mut tool = String::new();
    let mut bytes = 0usize;
    let mut parts = 0usize;
    for b in blocks {
        if b.typ.as_deref() != Some("tool_result") {
            continue;
        }
        found = true;
        if let Some(id) = b.tool_use_id {
            if !id.is_empty() {
                tool = id;
            }
        }
        if let Some(c) = b.content {
            bytes += c.bytes;
            parts += c.parts;
        }
    }
    if !found {
        return None;
    }
    Some((tool, bytes + parts.saturating_sub(1)))
}

enum ClaudeFastSize {
    Skip,
    Entry {
        kind: &'static str,
        subtype: &'static str,
        label: Cow<'static, str>,
        bytes: usize,
    },
}

fn claude_raw_tool_result_content_len(raw: &[u8], pos: usize) -> Option<(usize, usize)> {
    match *raw.get(pos)? {
        b'"' => {
            let (_, len) = j::raw_json_str_len(raw, pos)?;
            Some((len, 1))
        }
        b'n' => {
            if raw.get(pos..pos + 4) == Some(b"null") {
                Some((0, 0))
            } else {
                None
            }
        }
        b'[' => {
            let mut p = j::raw_ws(raw, pos + 1);
            let mut bytes = 0usize;
            let mut parts = 0usize;
            if *raw.get(p)? == b']' {
                return Some((0, 0));
            }
            loop {
                match *raw.get(p)? {
                    b'"' => {
                        let (end, len) = j::raw_json_str_len(raw, p)?;
                        bytes += len;
                        parts += 1;
                        p = end;
                    }
                    b'{' => {
                        let mut obj = j::RawObject::at(raw, p)?;
                        let mut text_len = None;
                        while let Some((k, v)) = obj.next_field()? {
                            if k == b"text" {
                                if text_len.is_some() {
                                    return None;
                                }
                                if raw.get(v) == Some(&b'"') {
                                    let (_, len) = j::raw_json_str_len(raw, v)?;
                                    if len > 0 {
                                        text_len = Some(len);
                                    }
                                }
                            }
                            obj.skip(v)?;
                        }
                        if let Some(len) = text_len {
                            bytes += len;
                            parts += 1;
                        }
                        p = j::raw_skip_value(raw, p)?;
                    }
                    _ => {
                        p = j::raw_skip_value(raw, p)?;
                    }
                }
                p = j::raw_ws(raw, p);
                match *raw.get(p)? {
                    b',' => p = j::raw_ws(raw, p + 1),
                    b']' => return Some((bytes, parts)),
                    _ => return None,
                }
            }
        }
        _ => None,
    }
}

fn claude_raw_user_str_safe(raw: &[u8], pos: usize, check_trim: bool) -> Option<usize> {
    let (end, len) = j::raw_json_str_len(raw, pos)?;
    let inner = raw.get(pos + 1..end - 1)?;
    if inner.is_empty() {
        return Some(0);
    }
    let first = inner[0];
    if first == b'\\' || first == b'<' || first.is_ascii_whitespace() {
        return None;
    }
    if inner.starts_with(b"Your response above") {
        return None;
    }
    if check_trim {
        let last = *inner.last()?;
        if last == b'\\' || last.is_ascii_whitespace() {
            return None;
        }
        if first >= 0x80 {
            let s = std::str::from_utf8(inner.get(..inner.len().min(4))?).ok();
            if s.and_then(|s| s.chars().next())
                .is_none_or(char::is_whitespace)
            {
                return None;
            }
        }
        if last >= 0x80 {
            let start = inner.len().saturating_sub(4);
            let mut k = start;
            while k < inner.len() && (inner[k] & 0xC0) == 0x80 {
                k += 1;
            }
            let s = std::str::from_utf8(&inner[k..]).ok();
            if s.and_then(|s| s.chars().next_back())
                .is_none_or(char::is_whitespace)
            {
                return None;
            }
        }
    }
    Some(len)
}

fn claude_fast_entry_size(raw: &[u8]) -> Option<ClaudeFastSize> {
    let mut top = j::RawObject::at(raw, 0)?;
    let mut typ: Option<&[u8]> = None;
    let mut msg_pos: Option<usize> = None;
    let mut has_user_flag = false;
    while let Some((k, v)) = top.next_field()? {
        match k {
            b"type" => {
                if typ.is_some() {
                    return None;
                }
                typ = Some(j::raw_plain_str(raw, v)?);
            }
            b"message" => {
                if msg_pos.is_some() {
                    return None;
                }
                msg_pos = Some(v);
            }
            b"refusedMessageId"
            | b"ownNote"
            | b"isCompactSummary"
            | b"isVisibleInTranscriptOnly"
            | b"origin"
            | b"turnOrigin"
            | b"promptSource"
            | b"rowSource"
            | b"isMeta"
            | b"turnCompanion" => {
                has_user_flag = true;
            }
            _ => {}
        }
        top.skip(v)?;
    }
    let t = typ?;
    if t != b"user" && t != b"assistant" {
        return None;
    }
    let mp = msg_pos?;
    let mut msg = j::RawObject::at(raw, mp)?;
    let mut content_pos: Option<usize> = None;
    while let Some((k, v)) = msg.next_field()? {
        if k == b"content" {
            if content_pos.is_some() {
                return None;
            }
            content_pos = Some(v);
        }
        msg.skip(v)?;
    }
    let Some(cp) = content_pos else {
        return if t == b"assistant" {
            Some(ClaudeFastSize::Skip)
        } else {
            None
        };
    };
    if t == b"assistant" {
        match *raw.get(cp)? {
            b'"' => {
                let (_, bytes) = j::raw_json_str_len(raw, cp)?;
                return Some(ClaudeFastSize::Entry {
                    kind: "assistant",
                    subtype: "reply",
                    label: Cow::Borrowed("Claude"),
                    bytes,
                });
            }
            b'[' => {
                let mut p = j::raw_ws(raw, cp + 1);
                if *raw.get(p)? == b']' {
                    return Some(ClaudeFastSize::Skip);
                }
                loop {
                    if *raw.get(p)? == b'{' {
                        let mut blk = j::RawObject::at(raw, p)?;
                        let mut bt: Option<&[u8]> = None;
                        let mut text_pos: Option<usize> = None;
                        let mut think_pos: Option<usize> = None;
                        let mut name_str: Option<&[u8]> = None;
                        let mut input_pos: Option<usize> = None;
                        while let Some((bk, bv)) = blk.next_field()? {
                            match bk {
                                b"type" => {
                                    if bt.is_some() {
                                        return None;
                                    }
                                    bt = Some(j::raw_plain_str(raw, bv)?);
                                }
                                b"text" => {
                                    if text_pos.is_some() {
                                        return None;
                                    }
                                    text_pos = Some(bv);
                                }
                                b"thinking" => {
                                    if think_pos.is_some() {
                                        return None;
                                    }
                                    think_pos = Some(bv);
                                }
                                b"name" => {
                                    if name_str.is_some() {
                                        return None;
                                    }
                                    name_str = Some(j::raw_plain_str(raw, bv)?);
                                }
                                b"input" => {
                                    if input_pos.is_some() {
                                        return None;
                                    }
                                    input_pos = Some(bv);
                                }
                                _ => {}
                            }
                            blk.skip(bv)?;
                        }
                        match bt {
                            Some(b"text") => {
                                let bytes = match text_pos {
                                    None => 0,
                                    Some(tp) if raw.get(tp) == Some(&b'"') => {
                                        j::raw_json_str_len(raw, tp)?.1
                                    }
                                    Some(tp) if raw.get(tp..tp + 4) == Some(b"null") => 0,
                                    _ => return None,
                                };
                                return Some(ClaudeFastSize::Entry {
                                    kind: "assistant",
                                    subtype: "reply",
                                    label: Cow::Borrowed("Claude"),
                                    bytes,
                                });
                            }
                            Some(b"thinking") => {
                                let bytes = match think_pos {
                                    None => 0,
                                    Some(tp) if raw.get(tp) == Some(&b'"') => {
                                        j::raw_json_str_len(raw, tp)?.1
                                    }
                                    Some(tp) if raw.get(tp..tp + 4) == Some(b"null") => 0,
                                    _ => return None,
                                };
                                return Some(ClaudeFastSize::Entry {
                                    kind: "tool",
                                    subtype: "thinking",
                                    label: Cow::Borrowed("Размышления (thinking)"),
                                    bytes,
                                });
                            }
                            Some(b"tool_use") => {
                                let ip = input_pos?;
                                let mut inp = j::RawObject::at(raw, ip)?;
                                let mut cmd_pos: Option<usize> = None;
                                while let Some((ik, iv)) = inp.next_field()? {
                                    if ik == b"command" {
                                        if cmd_pos.is_some() {
                                            return None;
                                        }
                                        cmd_pos = Some(iv);
                                    }
                                    inp.skip(iv)?;
                                }
                                let cmdp = cmd_pos?;
                                if raw.get(cmdp) != Some(&b'"') {
                                    return None;
                                }
                                let (_, bytes) = j::raw_json_str_len(raw, cmdp)?;
                                let name = name_str
                                    .and_then(|s| std::str::from_utf8(s).ok())
                                    .unwrap_or("Tool");
                                return Some(ClaudeFastSize::Entry {
                                    kind: "tool",
                                    subtype: "tool_use",
                                    label: Cow::Owned(format!("Команда: {name}")),
                                    bytes,
                                });
                            }
                            _ => {}
                        }
                    }
                    p = j::raw_skip_value(raw, p)?;
                    p = j::raw_ws(raw, p);
                    match *raw.get(p)? {
                        b',' => p = j::raw_ws(raw, p + 1),
                        b']' => return Some(ClaudeFastSize::Skip),
                        _ => return None,
                    }
                }
            }
            _ => return Some(ClaudeFastSize::Skip),
        }
    }
    match *raw.get(cp)? {
        b'"' if !has_user_flag => {
            let bytes = claude_raw_user_str_safe(raw, cp, false)?;
            Some(ClaudeFastSize::Entry {
                kind: "user",
                subtype: "prompt",
                label: Cow::Borrowed("Вы"),
                bytes,
            })
        }
        b'[' => {
            let mut p = j::raw_ws(raw, cp + 1);
            if *raw.get(p)? == b']' {
                return if has_user_flag {
                    None
                } else {
                    Some(ClaudeFastSize::Entry {
                        kind: "user",
                        subtype: "prompt",
                        label: Cow::Borrowed("Вы"),
                        bytes: 0,
                    })
                };
            }
            let mut found_tool_result = false;
            let mut tool_id: Option<&[u8]> = None;
            let mut tr_bytes = 0usize;
            let mut tr_parts = 0usize;
            let mut text_blocks = 0usize;
            let mut single_text_len: Option<usize> = None;
            let mut text_safe = !has_user_flag;
            loop {
                if *raw.get(p)? == b'{' {
                    let mut blk = j::RawObject::at(raw, p)?;
                    let mut bt: Option<&[u8]> = None;
                    let mut tid: Option<&[u8]> = None;
                    let mut bcontent: Option<usize> = None;
                    let mut btext: Option<usize> = None;
                    while let Some((bk, bv)) = blk.next_field()? {
                        match bk {
                            b"type" => {
                                if bt.is_some() {
                                    return None;
                                }
                                bt = Some(j::raw_plain_str(raw, bv)?);
                            }
                            b"tool_use_id" => {
                                if tid.is_some() {
                                    return None;
                                }
                                tid = Some(j::raw_plain_str(raw, bv)?);
                            }
                            b"content" => {
                                if bcontent.is_some() {
                                    return None;
                                }
                                bcontent = Some(bv);
                            }
                            b"text" => {
                                if btext.is_some() {
                                    return None;
                                }
                                btext = Some(bv);
                            }
                            _ => {}
                        }
                        blk.skip(bv)?;
                    }
                    if bt == Some(b"tool_result") {
                        found_tool_result = true;
                        if let Some(id) = tid.filter(|s| !s.is_empty()) {
                            tool_id = Some(id);
                        }
                        if let Some(bc) = bcontent {
                            let (b, pts) = claude_raw_tool_result_content_len(raw, bc)?;
                            tr_bytes += b;
                            tr_parts += pts;
                        }
                    } else if bt == Some(b"text") && text_safe {
                        text_blocks += 1;
                        if text_blocks == 1 {
                            if let Some(tp) = btext {
                                single_text_len = claude_raw_user_str_safe(raw, tp, true);
                                if single_text_len.is_none() {
                                    text_safe = false;
                                }
                            } else {
                                text_safe = false;
                            }
                        } else {
                            text_safe = false;
                        }
                    }
                }
                p = j::raw_skip_value(raw, p)?;
                p = j::raw_ws(raw, p);
                match *raw.get(p)? {
                    b',' => p = j::raw_ws(raw, p + 1),
                    b']' => break,
                    _ => return None,
                }
            }
            if found_tool_result {
                let label = match tool_id.and_then(|s| std::str::from_utf8(s).ok()) {
                    Some(id) => Cow::Owned(format!("Вывод ({id})")),
                    None => Cow::Borrowed("Результат инструмента"),
                };
                return Some(ClaudeFastSize::Entry {
                    kind: "tool",
                    subtype: "tool_result",
                    label,
                    bytes: tr_bytes + tr_parts.saturating_sub(1),
                });
            }
            if text_safe && text_blocks == 1 {
                if let Some(bytes) = single_text_len {
                    return Some(ClaudeFastSize::Entry {
                        kind: "user",
                        subtype: "prompt",
                        label: Cow::Borrowed("Вы"),
                        bytes,
                    });
                }
            }
            None
        }
        _ => None,
    }
}

impl Provider for ClaudeProvider {
    fn paths(&self) -> &ProviderPaths {
        &self.paths
    }
    fn visit_entries(&self, cid: &str, f: &mut dyn FnMut(EntryRef<'_>) -> bool) -> Result<()> {
        self.visit_lines(cid, &mut |offset, raw| claude_emit_entry(raw, offset, f))
    }
    fn visit_entries_hinted(
        &self,
        cid: &str,
        hint: &SearchHint<'_>,
        f: &mut dyn FnMut(EntryRef<'_>) -> bool,
    ) -> Result<()> {
        let active = !CLAUDE_FIXED_TEXTS.iter().any(|t| (hint.text_may_match)(t))
            && !CLAUDE_LABEL_PARTS.iter().any(|t| hint.shares_char(t));
        self.visit_lines(cid, &mut |offset, raw| {
            if active && !(hint.raw_may_match)(raw) {
                return true;
            }
            claude_emit_entry(raw, offset, f)
        })
    }
    fn visit_entry_sizes(&self, cid: &str, f: &mut dyn FnMut(EntrySize<'_>) -> bool) -> Result<()> {
        self.visit_lines(cid, &mut |offset, raw| {
            if let Some(fast) = claude_fast_entry_size(raw) {
                return match fast {
                    ClaudeFastSize::Skip => true,
                    ClaudeFastSize::Entry {
                        kind,
                        subtype,
                        label,
                        bytes,
                    } => {
                        let key = format!("b{offset}");
                        f(EntrySize {
                            key: &key,
                            kind,
                            subtype,
                            label: label.as_ref(),
                            bytes,
                            text: None,
                        })
                    }
                };
            }
            if let Some((tool, bytes)) = claude_tool_result_size(raw) {
                let key = format!("b{offset}");
                let label = if tool.is_empty() {
                    "Результат инструмента".to_owned()
                } else {
                    format!("Вывод ({tool})")
                };
                return f(EntrySize {
                    key: &key,
                    kind: "tool",
                    subtype: "tool_result",
                    label: &label,
                    bytes,
                    text: None,
                });
            }
            claude_emit_entry(raw, offset, &mut |e| {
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
        let path = self.session(cid)?;
        if let Some(off_str) = key.strip_prefix('b') {
            if let Ok(offset) = off_str.parse::<u64>() {
                let line = j::read_at(&path, offset)?;
                let v = line.obj()?;
                if let Some(mut it) = history_item(&v, offset) {
                    if let Some(Value::String(text)) =
                        it.as_object_mut().and_then(|m| m.remove("text"))
                    {
                        return Ok(Some(text));
                    }
                }
                return Ok(None);
            }
        }
        let mut reader = BufReader::with_capacity(256 * 1024, File::open(&path)?);
        let mut raw = Vec::new();
        let mut offset = 0u64;
        loop {
            raw.clear();
            let n = reader.read_until(b'\n', &mut raw)?;
            if n == 0 {
                break;
            }
            if contains_bytes(&raw, key.as_bytes()) {
                if let Ok(v) = serde_json::from_slice::<Value>(&raw) {
                    if j::s(&v, "uuid") == key {
                        if let Some(mut it) = history_item(&v, offset) {
                            if let Some(Value::String(text)) =
                                it.as_object_mut().and_then(|m| m.remove("text"))
                            {
                                return Ok(Some(text));
                            }
                        }
                        return Ok(None);
                    }
                }
            }
            offset += n as u64;
        }
        Ok(None)
    }
    fn probe_lock(&self, cid: Option<&str>) -> Result<Option<String>> {
        if let Some(cid) = cid {
            if let Ok(p) = self.session(cid) {
                if j::LockedFile::open(&p, false).is_err() {
                    return Ok(Some(
                        "Файл сессии занят Claude. Закройте активную сессию Claude и повторите."
                            .into(),
                    ));
                }
            }
        }
        Ok(None)
    }
    fn content_signature(&self, cid: &str) -> Option<String> {
        self.session(cid)
            .ok()
            .and_then(|p| j::content_signature(&p))
    }
    fn call(&self, op: &str, data: &Value, ctx: &OpContext) -> Result<Value> {
        match op {
            "state" => {
                let running = self.running();
                let avail = self.projects().is_dir();
                let note = if !avail {
                    format!("Каталог проектов не найден: {}", self.projects().display())
                } else if self.test_mode() {
                    "ТЕСТ-РЕЖИМ: изменения сохраняются в песочницу.".into()
                } else if !running.is_empty() {
                    format!(
                        "Запущено: {}. Закройте активную сессию перед правкой.",
                        running.join(", ")
                    )
                } else {
                    "Готов к работе: правка сообщений, команд, выводов, thinking и safeguards."
                        .into()
                };
                Ok(
                    json!({"id":"claude","name":"Claude","short":"CL","available":avail,"writable":avail,"blocked":false,"running":running,"test":self.test_mode(),"appdata":self.paths.root,"backups_root":self.paths.backup_root,"note":note}),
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
            "system_notices_info" => self.system_notices_info(data),
            "add_system_notice" | "delete_system_notices" => {
                self.system_notices_operation(op, data, ctx)
            }
            "apply_edit" | "apply_cut" | "delete_single" => self.mutate(op, data, ctx),
            "delete_batch" => self.delete_batch(data, ctx),
            "delete_conv" => self.delete_conv(data, ctx),
            "backups" => self.backups(data),
            "backup_entries" => self.backup_entries(data),
            "restore" => self.restore(data, ctx),
            "export_chat" => self.export(data),
            _ => bail!("Неизвестная операция Claude: {op}"),
        }
    }
}

const NOTICE_TYPES: [&str; 5] = [
    "info",
    "notice",
    "suggestion",
    "warning",
    "safety_classifier",
];
const SAFETY_CLASSIFIER_PREFIX: &str = "Your response above was stopped by a safety classifier.";

fn classifier_notice_text(text: &str) -> String {
    if is_classifier_text(text) {
        text.to_owned()
    } else if text.trim().is_empty() {
        SAFETY_CLASSIFIER_PREFIX.to_owned()
    } else {
        format!("{SAFETY_CLASSIFIER_PREFIX}\n\n{text}")
    }
}

fn notice_counts() -> Value {
    json!({"info":0,"notice":0,"suggestion":0,"warning":0,"safety_classifier":0})
}

fn system_notice_types() -> Value {
    json!([
        {"id":"info","label":"Информация","level":"info","subtype":"informational","prefix":"","default_text":""},
        {"id":"notice","label":"Уведомление","level":"notice","subtype":"informational","prefix":"","default_text":""},
        {"id":"suggestion","label":"Рекомендация","level":"suggestion","subtype":"informational","prefix":"","default_text":""},
        {"id":"warning","label":"Предупреждение","level":"warning","subtype":"informational","prefix":"","default_text":""},
        {"id":"safety_classifier","label":"Шаблон Safety Classifier","level":"warning","subtype":"informational","prefix":SAFETY_CLASSIFIER_PREFIX,"default_text":""}
    ])
}

pub(crate) fn is_classifier_text(text: &str) -> bool {
    let prefix = SAFETY_CLASSIFIER_PREFIX.trim_end_matches('.');
    let mut trimmed = text.trim_start();
    if let Some(rest) = trimmed.strip_prefix("<system-reminder>") {
        trimmed = rest.trim_start();
    }
    trimmed.strip_prefix(prefix).is_some_and(|rest| {
        rest.is_empty()
            || rest.chars().next().is_some_and(|c| {
                matches!(c, '.' | ':' | '-' | '\u{2014}' | '\u{2013}') || c.is_whitespace()
            })
    })
}

fn is_human_origin(v: &Value) -> bool {
    j::s(&v["origin"], "kind") == "human" || j::s(v, "turnOrigin") == "human"
}

fn user_content_plain_text(c: &Value) -> String {
    if let Some(s) = c.as_str() {
        return s.to_owned();
    }
    if let Some(arr) = c.as_array() {
        let mut out = Vec::new();
        for b in arr {
            if j::s(b, "type") == "text" {
                let t = j::s(b, "text");
                if !t.is_empty() {
                    out.push(t);
                }
            }
        }
        return out.join("\n\n");
    }
    String::new()
}

fn is_local_command_text(text: &str) -> bool {
    let trimmed = text.trim_start();
    [
        "<local-command-caveat>",
        "<command-name>",
        "<local-command-stdout>",
        "<local-command-stderr>",
    ]
    .iter()
    .any(|p| trimmed.starts_with(p))
}

fn is_user_tool_result(v: &Value) -> bool {
    v["message"]["content"]
        .as_array()
        .is_some_and(|a| a.iter().any(|b| j::s(b, "type") == "tool_result"))
}

fn is_user_safeguard_meta(v: &Value) -> bool {
    if j::s(v, "type") != "user" || is_user_tool_result(v) {
        return false;
    }
    if !j::s(v, "refusedMessageId").is_empty() || v["ownNote"] == true {
        return true;
    }
    !is_human_origin(v) && classifier_content(&v["message"]["content"]).is_some()
}

fn is_user_compact_summary(v: &Value) -> bool {
    j::s(v, "type") == "user"
        && !is_user_tool_result(v)
        && (v["isCompactSummary"] == true || v["isVisibleInTranscriptOnly"] == true)
}

fn is_user_peer_message(v: &Value) -> bool {
    j::s(v, "type") == "user"
        && !is_user_tool_result(v)
        && (j::s(&v["origin"], "kind") == "peer"
            || j::s(v, "turnOrigin") == "peer"
            || j::s(v, "promptSource") == "system")
}

fn is_user_local_command(v: &Value) -> bool {
    j::s(v, "type") == "user"
        && !is_user_tool_result(v)
        && (is_local_command_text(&user_content_plain_text(&v["message"]["content"]))
            || j::s(v, "rowSource") == "harness")
}

fn is_user_meta_record(v: &Value) -> bool {
    j::s(v, "type") == "user"
        && !is_user_tool_result(v)
        && (v["isMeta"] == true || v["turnCompanion"] == true)
}

fn system_text_raw(v: &Value) -> String {
    if !v["content"].is_null() {
        j::text(&v["content"])
    } else if let Some(s) = v["message"].as_str() {
        s.to_owned()
    } else if !v["message"]["content"].is_null() {
        j::text(&v["message"]["content"])
    } else if !v["message"].is_null() {
        j::text(&v["message"])
    } else if j::s(v, "subtype") == "api_error" {
        let formatted = j::s(&v["error"], "formatted");
        if !formatted.trim().is_empty() {
            formatted.to_owned()
        } else {
            let msg = j::s(&v["error"], "message");
            if !msg.trim().is_empty() {
                msg.to_owned()
            } else if !v["error"].is_null() {
                j::text(&v["error"])
            } else {
                String::new()
            }
        }
    } else {
        String::new()
    }
}

fn classifier_content(content: &Value) -> Option<String> {
    if let Some(text) = content.as_str() {
        return is_classifier_text(text).then(|| text.to_owned());
    }
    let parts = content.as_array()?;
    let mut texts = Vec::new();
    for part in parts {
        if j::s(part, "type") != "text" {
            return None;
        }
        let text = part["text"].as_str()?;
        if text.trim().is_empty() {
            continue;
        }
        if !is_classifier_text(text) {
            return None;
        }
        texts.push(text);
    }
    (!texts.is_empty()).then(|| texts.join("\n"))
}

fn system_notice_type(value: &Value) -> Option<&'static str> {
    match j::s(value, "type") {
        "user" => is_user_safeguard_meta(value).then_some("safety_classifier"),
        "system" => {
            let subtype = j::s(value, "subtype");
            if !matches!(
                subtype,
                "informational" | "notice" | "warning" | "error" | "safeguard" | "api_error"
            ) {
                return None;
            }
            let text = system_text_raw(value);
            if text.trim().is_empty() {
                return None;
            }
            if subtype == "safeguard"
                || (is_classifier_text(&text) && j::s(value, "level") == "warning")
            {
                return Some("safety_classifier");
            }
            Some(match j::s(value, "level") {
                "info" => "info",
                "notice" => "notice",
                "suggestion" => "suggestion",
                "warning" | "warn" | "error" => "warning",
                _ if matches!(subtype, "warning" | "error" | "api_error") => "warning",
                _ => "notice",
            })
        }
        _ => None,
    }
}

fn surviving_reference(value: &Value, removed: &HashMap<String, Value>) -> Result<Value> {
    let mut current = value.clone();
    let mut visited = HashSet::new();
    while let Some(id) = current.as_str() {
        let Some(parent) = removed.get(id) else {
            break;
        };
        ensure!(
            visited.insert(id.to_owned()),
            "В цепочке уведомлений Claude обнаружена циклическая ссылка. Изменение отменено."
        );
        current = parent.clone();
    }
    Ok(current)
}

fn prefix_edge_hash(file: &mut File, tail_offset: u64) -> Result<String> {
    let mut hasher = Sha256::new();
    hasher.update(tail_offset.to_le_bytes());
    let head_len = tail_offset.min(4096) as usize;
    if head_len > 0 {
        file.seek(SeekFrom::Start(0))?;
        let mut head = vec![0u8; head_len];
        file.read_exact(&mut head)?;
        hasher.update(&head);
    }
    let edge_start = tail_offset.saturating_sub(4096);
    let edge_len = (tail_offset - edge_start) as usize;
    if edge_len > 0 {
        file.seek(SeekFrom::Start(edge_start))?;
        let mut edge = vec![0u8; edge_len];
        file.read_exact(&mut edge)?;
        hasher.update(&edge);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn restore_locked_backup(locked: &mut j::LockedFile, path: &Path, bdir: Option<&PathBuf>) {
    let Some(b) = bdir else {
        return;
    };
    let Some(name) = path.file_name() else {
        return;
    };
    let src = b.join(name);
    if !src.is_file() {
        return;
    }
    if let Ok(meta) = j::load_json(&b.join("backup.meta.json")) {
        if meta["partial_tail"] == true {
            if let Some(off) = meta["tail_offset"].as_u64() {
                if let Ok(mut f) = File::open(&src) {
                    let _ = locked.replace_tail_from_file(off, &mut f);
                    return;
                }
            }
        }
    }
    let _ = locked.replace_from(&src);
}

fn head_references_any(path: &Path, limit: u64, needles: &[&[u8]]) -> bool {
    if limit == 0 || needles.is_empty() {
        return false;
    }
    let Ok(mut f) = File::open(path) else {
        return true;
    };
    let take = limit.min(64 * 1024) as usize;
    let mut buf = vec![0u8; take];
    let Ok(n) = f.read(&mut buf) else {
        return true;
    };
    let slice = &buf[..n];
    needles
        .iter()
        .any(|needle| !needle.is_empty() && contains_bytes(slice, needle))
}

fn validate_removed_maps(
    removed: &HashMap<String, Value>,
    logical_removed: &HashMap<String, Value>,
) -> Result<()> {
    for id in removed.keys() {
        let _ = surviving_reference(&Value::String(id.clone()), removed)?;
    }
    for id in logical_removed.keys() {
        let _ = surviving_reference(&Value::String(id.clone()), logical_removed)?;
    }
    Ok(())
}

fn relink_line_bytes(
    raw: &[u8],
    removed: &HashMap<String, Value>,
    logical_removed: &HashMap<String, Value>,
) -> Result<Option<Vec<u8>>> {
    if (removed.is_empty() && logical_removed.is_empty())
        || (!contains_bytes(raw, b"parentUuid")
            && !contains_bytes(raw, b"logicalParentUuid")
            && !contains_bytes(raw, b"leafUuid"))
    {
        return Ok(None);
    }
    let Ok(mut value) = serde_json::from_slice::<Value>(raw) else {
        return Ok(None);
    };
    let mut changed = false;
    for field in ["parentUuid", "logicalParentUuid", "leafUuid"] {
        if let Some(previous) = value.get(field) {
            let next = surviving_reference(
                previous,
                if field == "logicalParentUuid" {
                    logical_removed
                } else {
                    removed
                },
            )?;
            if next != *previous {
                value[field] = next;
                changed = true;
            }
        }
    }
    if !changed {
        return Ok(None);
    }
    let end = j::ending(raw);
    let mut out = serde_json::to_vec(&value)?;
    out.extend_from_slice(end);
    Ok(Some(out))
}

fn rewrite_tail_slice(
    old_tail: &[u8],
    start_off: u64,
    target_offsets: &HashSet<u64>,
    removed: &HashMap<String, Value>,
    logical_removed: &HashMap<String, Value>,
) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(old_tail.len());
    let mut pos = 0usize;
    while pos < old_tail.len() {
        let end = old_tail[pos..]
            .iter()
            .position(|&b| b == b'\n')
            .map(|p| pos + p + 1)
            .unwrap_or(old_tail.len());
        let line_raw = &old_tail[pos..end];
        let line_off = start_off + pos as u64;
        pos = end;
        if target_offsets.contains(&line_off) {
            continue;
        }
        if let Some(updated) = relink_line_bytes(line_raw, removed, logical_removed)? {
            out.extend_from_slice(&updated);
        } else {
            out.extend_from_slice(line_raw);
        }
    }
    Ok(out)
}

fn stream_rewrite_tail_to_file(
    path: &Path,
    start_off: u64,
    target_offsets: &HashSet<u64>,
    removed: &HashMap<String, Value>,
    logical_removed: &HashMap<String, Value>,
    dst: &mut File,
) -> Result<()> {
    let mut f = File::open(path)?;
    f.seek(SeekFrom::Start(start_off))?;
    let mut reader = BufReader::with_capacity(256 * 1024, f);
    let mut writer = BufWriter::with_capacity(256 * 1024, dst);
    let mut raw = Vec::new();
    let mut off = start_off;
    loop {
        raw.clear();
        let n = reader.read_until(b'\n', &mut raw)?;
        if n == 0 {
            break;
        }
        let line_off = off;
        off += n as u64;
        if target_offsets.contains(&line_off) {
            continue;
        }
        if let Some(updated) = relink_line_bytes(&raw, removed, logical_removed)? {
            writer.write_all(&updated)?;
        } else {
            writer.write_all(&raw)?;
        }
    }
    writer.flush()?;
    Ok(())
}

fn stream_cut_report(
    path: &Path,
    cid: &str,
    mode: &str,
    start_off: u64,
    end_off: Option<u64>,
    collect_removed: bool,
) -> Result<(Value, Vec<String>, Vec<Vec<u8>>)> {
    let mut f = File::open(path)?;
    if start_off > 0 {
        f.seek(SeekFrom::Start(start_off))?;
    }
    let mut reader = BufReader::with_capacity(256 * 1024, f);
    let mut raw = Vec::new();
    let mut off = start_off;
    let mut rollout_lines = 0usize;
    let mut bytes = 0usize;
    let mut count = 0usize;
    let mut preview = Vec::new();
    let mut removed = Vec::new();
    let mut preamble = Vec::new();
    let want_preamble = mode == "head" && start_off == 0 && collect_removed;
    loop {
        if let Some(limit) = end_off {
            if off >= limit {
                break;
            }
        }
        raw.clear();
        let n = reader.read_until(b'\n', &mut raw)?;
        if n == 0 {
            break;
        }
        let line_off = off;
        off += n as u64;
        if want_preamble && rollout_lines < 5 {
            if let Ok(v) = serde_json::from_slice::<Value>(&raw) {
                if v["uuid"].is_null()
                    && v["parentUuid"].is_null()
                    && matches!(j::s(&v, "type"), "mode" | "permission-mode" | "atis-latch")
                {
                    preamble.push(raw.clone());
                }
            }
        }
        rollout_lines += 1;
        bytes += raw.len();
        if claude_raw_may_be_entry(&raw) {
            if let Ok(v) = serde_json::from_slice::<Value>(&raw) {
                if let Some(it) = history_item(&v, line_off) {
                    count += 1;
                    if preview.len() < 12 {
                        preview.push(json!({"key":"b0","label":it["label"],"text":j::truncate(&j::s(&it,"text").replace('\n'," "),120)}));
                    }
                    if collect_removed {
                        removed.push(j::s(&it, "text").to_string());
                    }
                }
            }
        }
    }
    let rep = json!({"thread":cid,"mode":mode,"rollout_lines":rollout_lines,"rollout_files":0,"bytes":bytes,"will_delete":{"steps_preview_count":count,"steps_preview":preview}});
    Ok((rep, removed, preamble))
}

fn claude_raw_may_be_notice(raw: &[u8]) -> bool {
    contains_bytes(raw, b"\"type\":\"system\"")
        || contains_bytes(raw, b"\"type\": \"system\"")
        || contains_bytes(raw, b"\"refusedMessageId\"")
        || contains_bytes(raw, b"\"ownNote\"")
        || contains_bytes(raw, b"Your response above")
        || contains_bytes(raw, b"\\u0059")
}

fn claude_head_skip_non_entry(head: &[u8]) -> bool {
    let Some(mut obj) = j::RawObject::at(head, 0) else {
        return false;
    };
    while let Some(Some((k, v))) = obj.next_field() {
        if k == b"type" {
            let Some(t) = j::raw_plain_str(head, v) else {
                return false;
            };
            return !matches!(t, b"user" | b"assistant" | b"system" | b"attachment");
        }
        if obj.skip(v).is_none() {
            break;
        }
    }
    false
}

fn claude_head_skip_non_dialogue(head: &[u8]) -> bool {
    let Some(mut obj) = j::RawObject::at(head, 0) else {
        return false;
    };
    let mut typ: Option<&[u8]> = None;
    let mut msg_pos: Option<usize> = None;
    while let Some(Some((k, v))) = obj.next_field() {
        if k == b"type" {
            typ = j::raw_plain_str(head, v);
            if let Some(t) = typ {
                if !matches!(t, b"user" | b"assistant" | b"attachment") {
                    return true;
                }
            }
        } else if k == b"message" {
            msg_pos = Some(v);
        }
        if typ.is_some() && msg_pos.is_some() {
            break;
        }
        if obj.skip(v).is_none() {
            break;
        }
    }
    let Some(t) = typ else {
        return false;
    };
    if t != b"user" && t != b"assistant" {
        return false;
    }
    let Some(mp) = msg_pos else {
        return false;
    };
    let Some(mut msg) = j::RawObject::at(head, mp) else {
        return false;
    };
    let mut content_pos = None;
    while let Some(Some((k, v))) = msg.next_field() {
        if k == b"content" {
            content_pos = Some(v);
            break;
        }
        if msg.skip(v).is_none() {
            break;
        }
    }
    let Some(cp) = content_pos else {
        return false;
    };
    let cp = j::raw_ws(head, cp);
    if head.get(cp) != Some(&b'[') {
        return false;
    }
    let first = j::raw_ws(head, cp + 1);
    let Some(mut block) = j::RawObject::at(head, first) else {
        return false;
    };
    while let Some(Some((k, v))) = block.next_field() {
        if k == b"type" {
            let Some(bt) = j::raw_plain_str(head, v) else {
                return false;
            };
            return (t == b"user" && bt == b"tool_result")
                || (t == b"assistant" && matches!(bt, b"thinking" | b"tool_use"));
        }
        if block.skip(v).is_none() {
            break;
        }
    }
    false
}

fn make_system_notice_streaming(
    cid: &str,
    path: &Path,
    kind: &str,
    text: &str,
) -> Result<(Value, Vec<u8>, bool)> {
    let mut common = serde_json::Map::new();
    let mut parent = Value::Null;
    j::reverse_lines(File::open(path)?, None, |_, raw| {
        if !claude_raw_may_be_entry(raw) {
            return Ok(true);
        }
        let Ok(value) = serde_json::from_slice::<Value>(raw) else {
            return Ok(true);
        };
        if value["isSidechain"] == true {
            return Ok(true);
        }
        if !matches!(j::s(&value, "type"), "user" | "assistant" | "system") {
            return Ok(true);
        }
        for key in ["cwd", "version", "gitBranch", "entrypoint", "userType"] {
            if !common.contains_key(key) {
                if let Some(val) = value.get(key).filter(|v| !v.is_null()) {
                    common.insert(key.to_owned(), val.clone());
                }
            }
        }
        if parent.is_null()
            && !j::s(&value, "uuid").is_empty()
            && (value.get("parentUuid").is_some()
                || matches!(j::s(&value, "type"), "user" | "assistant"))
        {
            parent = value["uuid"].clone();
        }
        Ok(parent.is_null() || common.len() < 5)
    })?;
    let mut ending = b"\n".to_vec();
    let mut needs_leading_nl = false;
    let mut f = File::open(path)?;
    let file_len = f.metadata()?.len();
    if file_len > 0 {
        let mut first_line = Vec::new();
        let _ = BufReader::new(&mut f).read_until(b'\n', &mut first_line);
        let e = j::ending(&first_line);
        if !e.is_empty() {
            ending = e.to_vec();
        }
        f.seek(SeekFrom::End(-1))?;
        let mut last_byte = [0u8; 1];
        f.read_exact(&mut last_byte)?;
        needs_leading_nl = last_byte[0] != b'\n';
    }
    let mut row = Value::Object(common);
    row["uuid"] = json!(uuid::Uuid::new_v4().to_string());
    row["parentUuid"] = parent;
    row["sessionId"] = json!(cid);
    row["timestamp"] = json!(j::now());
    row["isSidechain"] = json!(false);
    row["type"] = json!("system");
    row["subtype"] = json!("informational");
    row["isMeta"] = json!(false);
    if kind == "safety_classifier" {
        row["level"] = json!("warning");
        row["content"] = json!(classifier_notice_text(text));
    } else {
        row["level"] = json!(kind);
        row["content"] = json!(text);
    }
    Ok((row, ending, needs_leading_nl))
}

fn subagent_info(projects_root: &Path, path: &Path) -> Option<(String, String)> {
    let rel = path.strip_prefix(projects_root).ok()?;
    let comps: Vec<&str> = rel
        .components()
        .filter_map(|c| c.as_os_str().to_str())
        .collect();
    if comps.len() >= 4 && comps[2] == "subagents" {
        Some((comps[1].to_owned(), comps[0].to_owned()))
    } else {
        None
    }
}

fn session_cid(projects_root: &Path, path: &Path) -> String {
    let stem = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    if let Some((parent_id, _)) = subagent_info(projects_root, path) {
        format!("{parent_id}__{stem}")
    } else {
        stem
    }
}

fn subagent_meta(path: &Path) -> (String, String) {
    let meta = path.with_extension("meta.json");
    let Ok(v) = j::load_json(&meta) else {
        return (String::new(), String::new());
    };
    let desc = j::s(&v, "description")
        .trim()
        .lines()
        .next()
        .unwrap_or("")
        .to_owned();
    let agent_type = j::s(&v, "agentType").trim().to_owned();
    (desc, agent_type)
}

fn decode_slug(slug: &str) -> String {
    let b = slug.as_bytes();
    if b.len() > 3 && b[0].is_ascii_alphabetic() && &b[1..3] == b"--" {
        format!(
            "{}:\\{}",
            (b[0] as char).to_ascii_uppercase(),
            slug[3..].replace('-', "\\")
        )
    } else {
        slug.replace('-', "/")
    }
}
fn extract_title(path: &Path) -> (String, String) {
    let (mut title, mut cwd) = (String::new(), String::new());
    if let Ok(file) = File::open(path) {
        let mut reader = BufReader::with_capacity(64 * 1024, file);
        let mut raw = Vec::new();
        for _ in 0..41 {
            raw.clear();
            let Ok(n) = reader.read_until(b'\n', &mut raw) else {
                break;
            };
            if n == 0 {
                break;
            }
            let mut is_non_user = false;
            if let Some(mut obj) = j::RawObject::at(&raw, 0) {
                while let Some(Some((k, v))) = obj.next_field() {
                    if k == b"cwd" && cwd.is_empty() {
                        if let Some(s) = j::raw_plain_str(&raw, v) {
                            if let Ok(text) = std::str::from_utf8(s) {
                                cwd = text.to_owned();
                            }
                        }
                    } else if k == b"type" {
                        if let Some(t) = j::raw_plain_str(&raw, v) {
                            if t != b"user" {
                                is_non_user = true;
                            }
                        }
                    }
                    if (!cwd.is_empty() && (is_non_user || !title.is_empty()))
                        || obj.skip(v).is_none()
                    {
                        break;
                    }
                }
            }
            if !title.is_empty() && !cwd.is_empty() {
                break;
            }
            if is_non_user && !cwd.is_empty() {
                continue;
            }
            if !cwd.is_empty() && claude_head_skip_non_dialogue(&raw) {
                continue;
            }
            let Ok(v) = serde_json::from_slice::<Value>(&raw) else {
                continue;
            };
            if cwd.is_empty() {
                cwd = j::s(&v, "cwd").into();
            }
            if title.is_empty()
                && j::s(&v, "type") == "user"
                && !is_user_tool_result(&v)
                && !is_user_safeguard_meta(&v)
                && !is_user_compact_summary(&v)
                && !is_user_local_command(&v)
                && !is_user_peer_message(&v)
                && !is_user_meta_record(&v)
            {
                let content = &v["message"]["content"];
                let txt = if let Some(t) = content.as_str() {
                    t.to_string()
                } else {
                    content
                        .as_array()
                        .into_iter()
                        .flatten()
                        .find(|b| {
                            j::s(b, "type") == "text"
                                && !j::s(b, "text").starts_with("<system-reminder>")
                        })
                        .map(|b| j::s(b, "text").to_string())
                        .unwrap_or_default()
                };
                let t = txt.trim();
                if ![
                    "<local-command-",
                    "<system-reminder>",
                    "<command-name>",
                    "Your response above",
                ]
                .iter()
                .any(|p| t.starts_with(p))
                {
                    title = j::truncate(t.lines().next().unwrap_or(""), 100);
                }
            }
            if !title.is_empty() && !cwd.is_empty() {
                break;
            }
        }
    }
    (title, cwd)
}

fn clean_human(c: &Value) -> (String, Option<String>) {
    if let Some(s) = c.as_str() {
        if s.starts_with("<system-reminder>") {
            if let Some(end) = s.find("</system-reminder>") {
                let end = end + "</system-reminder>".len();
                let reminder = s[..end].trim().to_string();
                let human = s[end..].trim().to_string();
                return if human.is_empty() {
                    (reminder, None)
                } else {
                    (human, Some(reminder))
                };
            }
        }
        (s.into(), None)
    } else if let Some(a) = c.as_array() {
        let mut human = Vec::new();
        let mut reminder = Vec::new();
        for b in a {
            if j::s(b, "type") == "text" {
                let t = j::s(b, "text");
                if t.starts_with("<system-reminder>") {
                    reminder.push(t)
                } else {
                    human.push(t)
                }
            }
        }
        let h = human.join("\n\n").trim().to_string();
        let r = reminder.join("\n\n").trim().to_string();
        (
            if h.is_empty() { r.clone() } else { h },
            (!r.is_empty()).then_some(r),
        )
    } else {
        (String::new(), None)
    }
}
fn attachment_rendered_text(v: &Value) -> String {
    v.get("rendered")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.get("content").and_then(Value::as_str))
                .filter(|s| !s.trim().is_empty())
                .collect::<Vec<_>>()
                .join("\n\n")
        })
        .unwrap_or_default()
}
fn join_str_or_array(v: &Value) -> String {
    if let Some(s) = v.as_str() {
        return s.to_owned();
    }
    if let Some(arr) = v.as_array() {
        return arr
            .iter()
            .filter_map(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
    }
    String::new()
}
fn attachment_info(v: &Value) -> Option<(&'static str, &'static str, String, String)> {
    if j::s(v, "type") != "attachment" {
        return None;
    }
    let att = &v["attachment"];
    match j::s(att, "type") {
        "queued_command" => {
            let origin = &att["origin"];
            let okind = j::s(origin, "kind");
            let prompt = j::s(att, "prompt");
            if okind == "peer" || prompt.contains("<agent-message") {
                let name = j::s(origin, "name");
                let is_handback =
                    origin["handback"] == true || prompt.contains("[Subagent hand-back]");
                let report = j::s(origin, "handbackReportText");
                let body = j::s(origin, "body");
                let text = if !report.trim().is_empty() {
                    report
                } else if !body.trim().is_empty() {
                    body
                } else {
                    prompt
                };
                if text.trim().is_empty() {
                    return None;
                }
                let label = if is_handback {
                    if name.is_empty() {
                        "Отчёт субагента".into()
                    } else {
                        format!("Отчёт субагента ({name})")
                    }
                } else if name.is_empty() {
                    "Сообщение агента (Peer)".into()
                } else {
                    format!("Сообщение агента ({name})")
                };
                return Some(("system", "notice", label, text.to_owned()));
            }
            if okind == "human" || att["humanTurn"] == true {
                if prompt.trim().is_empty() {
                    return None;
                }
                return Some((
                    "user",
                    "prompt",
                    "Вы (в ходе ответа)".into(),
                    prompt.to_owned(),
                ));
            }
            if okind == "task-notification" || j::s(att, "commandMode") == "task-notification" {
                if prompt.trim().is_empty() {
                    return None;
                }
                return Some((
                    "system",
                    "notice",
                    "Уведомление задачи".into(),
                    prompt.to_owned(),
                ));
            }
            None
        }
        "hook_additional_context" => {
            let text = join_str_or_array(&att["content"]);
            let text = if !text.trim().is_empty() {
                text
            } else {
                attachment_rendered_text(v)
            };
            if text.trim().is_empty() {
                return None;
            }
            Some(("system", "notice", "Контекст хука / сессии".into(), text))
        }
        "critical_system_reminder" => {
            let text = join_str_or_array(&att["content"]);
            let text = if !text.trim().is_empty() {
                text
            } else {
                attachment_rendered_text(v)
            };
            if text.trim().is_empty() {
                return None;
            }
            Some(("system", "notice", "Системное напоминание".into(), text))
        }
        "instructions" => {
            let text = att["files"]
                .as_array()
                .map(|files| {
                    files
                        .iter()
                        .filter_map(|f| {
                            let content = j::s(f, "content");
                            let path = j::s(f, "path");
                            let ftype = j::s(f, "type");
                            if content.trim().is_empty() && path.is_empty() {
                                return None;
                            }
                            if path.is_empty() {
                                Some(content.to_owned())
                            } else if ftype.is_empty() {
                                Some(format!("{path}\n{content}"))
                            } else {
                                Some(format!("[{ftype}] {path}\n{content}"))
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("\n\n")
                })
                .unwrap_or_default();
            let text = if !text.trim().is_empty() {
                text
            } else {
                attachment_rendered_text(v)
            };
            if text.trim().is_empty() {
                return None;
            }
            Some((
                "system",
                "notice",
                "Инструкции (MEMORY / CLAUDE.md)".into(),
                text,
            ))
        }
        "plan_file_reference" => {
            let plan = j::s(att, "planContent");
            let path = j::s(att, "planFilePath");
            let text = if !plan.trim().is_empty() {
                plan.to_owned()
            } else if !path.trim().is_empty() {
                path.to_owned()
            } else {
                attachment_rendered_text(v)
            };
            if text.trim().is_empty() {
                return None;
            }
            Some(("system", "notice", "Файл плана".into(), text))
        }
        "plan_mode" | "plan_mode_exit" => {
            let is_exit = j::s(att, "type") == "plan_mode_exit";
            let rendered = attachment_rendered_text(v);
            let path = j::s(att, "planFilePath");
            let text = if !rendered.trim().is_empty() {
                rendered
            } else if !path.trim().is_empty() {
                path.to_owned()
            } else {
                return None;
            };
            Some((
                "system",
                "notice",
                if is_exit {
                    "Выход из режима плана".into()
                } else {
                    "Режим плана".into()
                },
                text,
            ))
        }
        "prompt_snapshot" => {
            let text = join_str_or_array(&att["systemPrompt"]);
            if text.trim().is_empty() {
                return None;
            }
            Some((
                "system",
                "notice",
                "Системный промпт (snapshot)".into(),
                text,
            ))
        }
        "invoked_skills" => {
            let text = att["skills"]
                .as_array()
                .map(|skills| {
                    skills
                        .iter()
                        .filter_map(|sk| {
                            let name = j::s(sk, "name");
                            let content = j::s(sk, "content");
                            if name.is_empty() && content.trim().is_empty() {
                                return None;
                            }
                            if name.is_empty() {
                                Some(content.to_owned())
                            } else {
                                Some(format!("# {name}\n{content}"))
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("\n\n")
                })
                .unwrap_or_default();
            let text = if !text.trim().is_empty() {
                text
            } else {
                attachment_rendered_text(v)
            };
            if text.trim().is_empty() {
                return None;
            }
            Some(("system", "notice", "Скиллы".into(), text))
        }
        "session_context" => {
            let rendered = attachment_rendered_text(v);
            let text = if !rendered.trim().is_empty() {
                rendered
            } else if let Some(obj) = att["context"].as_object() {
                obj.iter()
                    .filter_map(|(k, val)| {
                        let s = val
                            .as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| j::text(val));
                        (!s.trim().is_empty()).then(|| format!("{k}: {s}"))
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            } else {
                String::new()
            };
            if text.trim().is_empty() {
                return None;
            }
            Some(("system", "notice", "Контекст сессии".into(), text))
        }
        _ => None,
    }
}
pub fn history_item(v: &Value, offset: u64) -> Option<Value> {
    let base = json!({"key":format!("b{offset}"),"uuid":v["uuid"],"parent_uuid":v["parentUuid"],"offset":offset,"ts":v.get("timestamp").cloned().unwrap_or(json!(""))});
    let typ = j::s(v, "type");
    let c = &v["message"]["content"];
    let extra = match typ {
        "user" => {
            if let Some(arr) = c
                .as_array()
                .filter(|a| a.iter().any(|b| j::s(b, "type") == "tool_result"))
            {
                let mut texts = Vec::new();
                let mut tool = String::new();
                let mut error = false;
                for b in arr {
                    if j::s(b, "type") != "tool_result" {
                        continue;
                    }
                    if !j::s(b, "tool_use_id").is_empty() {
                        tool = j::s(b, "tool_use_id").into();
                    }
                    error |= b["is_error"] == true;
                    let c = &b["content"];
                    if let Some(s) = c.as_str() {
                        texts.push(s.to_string())
                    } else if let Some(a) = c.as_array() {
                        for sub in a {
                            if let Some(t) = sub.as_str() {
                                texts.push(t.into())
                            } else if !j::s(sub, "text").is_empty() {
                                texts.push(j::s(sub, "text").into());
                            }
                        }
                    }
                }
                json!({"kind":"tool","subtype":"tool_result","label":if tool.is_empty(){"Результат инструмента".into()}else{format!("Вывод ({tool})")},"tool":if tool.is_empty(){"tool_result".into()}else{tool},"text":texts.join("\n"),"status":if error{"error"}else{"ok"}})
            } else if is_user_safeguard_meta(v) {
                let text = classifier_content(c).unwrap_or_else(|| user_content_plain_text(c));
                json!({"kind":"system","subtype":"safeguard","notice_type":"safety_classifier","level":"warning","label":"Уведомление безопасности (Safety Classifier)","text":text})
            } else if is_user_compact_summary(v) {
                json!({"kind":"compact","subtype":"compact_summary","label":"Компакция (сводка)","text":user_content_plain_text(c)})
            } else if is_user_local_command(v) {
                json!({"kind":"system","subtype":"command","label":"Локальная команда","text":user_content_plain_text(c)})
            } else if is_user_peer_message(v) {
                json!({"kind":"system","subtype":"notice","label":"Сообщение агента (Peer)","text":user_content_plain_text(c)})
            } else if is_user_meta_record(v) {
                json!({"kind":"system","subtype":"notice","label":"Системная заметка (Meta)","text":user_content_plain_text(c)})
            } else {
                let (h, r) = clean_human(c);
                json!({"kind":"user","subtype":"prompt","label":"Вы","text":h,"reminder":r})
            }
        }
        "assistant" => {
            if let Some(arr) = c.as_array() {
                let mut found = None;
                for b in arr {
                    found = match j::s(b, "type") {
                        "text" => Some(
                            json!({"kind":"assistant","subtype":"reply","label":"Claude","model":v["message"].get("model").cloned().unwrap_or(json!("Claude")),"text":b.get("text").cloned().unwrap_or(json!(""))}),
                        ),
                        "thinking" => Some(
                            json!({"kind":"tool","subtype":"thinking","label":"Размышления (thinking)","tool":"thinking","text":b.get("thinking").cloned().unwrap_or(json!(""))}),
                        ),
                        "tool_use" => {
                            let name = b.get("name").and_then(Value::as_str).unwrap_or("Tool");
                            let input = &b["input"];
                            let text = if let Some(cmd) = input["command"].as_str() {
                                cmd.to_string()
                            } else {
                                j::text(input)
                            };
                            Some(
                                json!({"kind":"tool","subtype":"tool_use","label":format!("Команда: {name}"),"tool":name,"tool_id":b["id"],"text":text}),
                            )
                        }
                        _ => None,
                    };
                    if found.is_some() {
                        break;
                    }
                }
                found?
            } else if let Some(s) = c.as_str() {
                json!({"kind":"assistant","subtype":"reply","label":"Claude","model":v["message"].get("model").cloned().unwrap_or(json!("Claude")),"text":s})
            } else {
                return None;
            }
        }
        "system" => {
            let raw = system_text_raw(v);
            if j::s(v, "subtype") == "compact_boundary" {
                json!({"kind":"compact","subtype":"compact_boundary","label":"Компакция","text":if raw.is_empty(){"Conversation compacted"}else{&raw}})
            } else if j::s(v, "subtype") == "api_error" {
                if raw.trim().is_empty() {
                    return None;
                }
                json!({"kind":"error","subtype":"api_error","label":"Ошибка API Claude","text":raw})
            } else {
                if raw.trim().is_empty() {
                    return None;
                }
                let notice_type = system_notice_type(v);
                let level = notice_type.map(|kind| {
                    if kind == "safety_classifier" {
                        "warning"
                    } else {
                        kind
                    }
                });
                let informational = j::s(v, "subtype") == "informational"
                    && matches!(
                        j::s(v, "level"),
                        "info" | "notice" | "suggestion" | "warning"
                    );
                let safe = raw.to_lowercase().contains("safeguard")
                    || j::s(v, "subtype") == "informational";
                let (label, subtype) = if notice_type == Some("safety_classifier") {
                    ("Уведомление безопасности (Safety Classifier)", "safeguard")
                } else if informational {
                    (
                        match notice_type {
                            Some("info") => "Информация Claude",
                            Some("suggestion") => "Рекомендация Claude",
                            Some("warning") => "Предупреждение Claude",
                            _ => "Уведомление Claude (Notice)",
                        },
                        "notice",
                    )
                } else if safe {
                    ("Уведомление Claude (Notice)", "safeguard")
                } else {
                    ("Система", "notice")
                };
                json!({"kind":"system","subtype":subtype,"notice_type":notice_type,"level":level,"label":label,"text":raw})
            }
        }
        "attachment" => {
            let (kind, subtype, label, text) = attachment_info(v)?;
            json!({"kind":kind,"subtype":subtype,"label":label,"text":text})
        }
        _ => return None,
    };
    if let (Value::Object(mut base_map), Value::Object(extra_map)) = (base, extra) {
        base_map.extend(extra_map);
        Some(Value::Object(base_map))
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
    let mut actions = Vec::new();
    if writable {
        actions.extend(["edit", "del_single"]);
        if k == "user" {
            actions.push("cut_head");
        }
        actions.push("cut_tail");
    }
    let key = map.remove("key").unwrap_or(Value::Null);
    let uuid = map.remove("uuid").unwrap_or(Value::Null);
    let subtype = map.remove("subtype").unwrap_or_else(|| json!(k));
    let label = map
        .remove("label")
        .unwrap_or_else(|| json!(j::label(&k, "Claude")));
    let text = map.remove("text").unwrap_or_else(|| json!(""));
    let ts = map.remove("ts").unwrap_or(Value::Null);
    let tool = map.remove("tool").unwrap_or(Value::Null);
    let status = map.remove("status").unwrap_or(Value::Null);
    let mut out = serde_json::Map::with_capacity(13);
    out.insert("key".into(), key);
    out.insert("uuid".into(), uuid);
    out.insert("kind".into(), Value::String(k));
    out.insert("subtype".into(), subtype);
    out.insert("label".into(), label);
    out.insert("text".into(), text);
    out.insert("ts".into(), ts);
    out.insert("tool".into(), tool);
    out.insert("status".into(), status);
    out.insert("in_db".into(), Value::Bool(true));
    out.insert("actions".into(), json!(actions));
    for field in ["notice_type", "level"] {
        if let Some(value) = map.remove(field).filter(|v| !v.is_null()) {
            out.insert(field.into(), value);
        }
    }
    Value::Object(out)
}
fn contains_bytes(hay: &[u8], needle: &[u8]) -> bool {
    j::contains_bytes(hay, needle)
}
fn claude_raw_may_be_entry_fast(raw: &[u8]) -> Option<bool> {
    let mut obj = j::RawObject::at(raw, 0)?;
    let mut typ: Option<&[u8]> = None;
    let mut att_pos: Option<usize> = None;
    while let Some((k, v)) = obj.next_field()? {
        if k == b"type" {
            let t = j::raw_plain_str(raw, v)?;
            if matches!(t, b"user" | b"assistant" | b"system") {
                return Some(true);
            }
            if t != b"attachment" {
                return Some(false);
            }
            typ = Some(t);
            if att_pos.is_some() {
                break;
            }
        } else if k == b"attachment" {
            att_pos = Some(v);
            if typ.is_some() {
                break;
            }
        }
        obj.skip(v)?;
    }
    if typ != Some(b"attachment") {
        return Some(false);
    }
    let ap = att_pos?;
    let mut att = j::RawObject::at(raw, ap)?;
    while let Some((ak, av)) = att.next_field()? {
        if ak == b"type" {
            let at = j::raw_plain_str(raw, av)?;
            return Some(matches!(
                at,
                b"queued_command"
                    | b"hook_additional_context"
                    | b"critical_system_reminder"
                    | b"instructions"
                    | b"plan_file_reference"
                    | b"plan_mode"
                    | b"plan_mode_exit"
                    | b"prompt_snapshot"
                    | b"invoked_skills"
                    | b"session_context"
            ));
        }
        att.skip(av)?;
    }
    Some(false)
}

fn claude_raw_may_be_entry(raw: &[u8]) -> bool {
    if let Some(hit) = claude_raw_may_be_entry_fast(raw) {
        return hit;
    }
    contains_bytes(raw, b"\"type\":\"user\"")
        || contains_bytes(raw, b"\"type\": \"user\"")
        || contains_bytes(raw, b"\"type\":\"assistant\"")
        || contains_bytes(raw, b"\"type\": \"assistant\"")
        || contains_bytes(raw, b"\"type\":\"system\"")
        || contains_bytes(raw, b"\"type\": \"system\"")
        || ((contains_bytes(raw, b"\"type\":\"attachment\"")
            || contains_bytes(raw, b"\"type\": \"attachment\""))
            && (contains_bytes(raw, b"\"queued_command\"")
                || contains_bytes(raw, b"\"hook_additional_context\"")
                || contains_bytes(raw, b"\"critical_system_reminder\"")
                || contains_bytes(raw, b"\"instructions\"")
                || contains_bytes(raw, b"\"plan_file_reference\"")
                || contains_bytes(raw, b"\"plan_mode\"")
                || contains_bytes(raw, b"\"plan_mode_exit\"")
                || contains_bytes(raw, b"\"prompt_snapshot\"")
                || contains_bytes(raw, b"\"invoked_skills\"")
                || contains_bytes(raw, b"\"session_context\"")))
}
#[derive(serde::Deserialize)]
struct ClaudeBlockProbe<'a> {
    #[serde(rename = "type", borrow)]
    typ: Option<Cow<'a, str>>,
}
enum ClaudeContentKind {
    Str,
    Blocks {
        has_tool_result: bool,
        first_assistant_is_text: bool,
    },
    Other,
}
impl<'de> Deserialize<'de> for ClaudeContentKind {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        struct ContentVisitor;
        impl<'de> Visitor<'de> for ContentVisitor {
            type Value = ClaudeContentKind;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("string or content blocks")
            }
            fn visit_str<E: serde::de::Error>(
                self,
                _v: &str,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ClaudeContentKind::Str)
            }
            fn visit_borrowed_str<E: serde::de::Error>(
                self,
                _v: &'de str,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ClaudeContentKind::Str)
            }
            fn visit_seq<A: SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                let mut has_tool_result = false;
                let mut first_block: Option<bool> = None;
                while let Some(block) = seq.next_element::<ClaudeBlockProbe<'de>>()? {
                    match block.typ.as_deref() {
                        Some("tool_result") => has_tool_result = true,
                        Some("text") => {
                            if first_block.is_none() {
                                first_block = Some(true);
                            }
                        }
                        Some("thinking" | "tool_use") => {
                            if first_block.is_none() {
                                first_block = Some(false);
                            }
                        }
                        _ => {}
                    }
                }
                Ok(ClaudeContentKind::Blocks {
                    has_tool_result,
                    first_assistant_is_text: first_block.unwrap_or(false),
                })
            }
            fn visit_map<A: MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(ClaudeContentKind::Other)
            }
            fn visit_unit<E: serde::de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(ClaudeContentKind::Other)
            }
            fn visit_none<E: serde::de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(ClaudeContentKind::Other)
            }
            fn visit_bool<E: serde::de::Error>(
                self,
                _v: bool,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ClaudeContentKind::Other)
            }
            fn visit_i64<E: serde::de::Error>(
                self,
                _v: i64,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ClaudeContentKind::Other)
            }
            fn visit_u64<E: serde::de::Error>(
                self,
                _v: u64,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ClaudeContentKind::Other)
            }
            fn visit_f64<E: serde::de::Error>(
                self,
                _v: f64,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ClaudeContentKind::Other)
            }
        }
        deserializer.deserialize_any(ContentVisitor)
    }
}
#[derive(serde::Deserialize)]
struct ClaudeMessageProbe {
    content: Option<ClaudeContentKind>,
}
#[derive(serde::Deserialize)]
struct ClaudeKindProbe<'a> {
    #[serde(rename = "type", borrow)]
    typ: Option<Cow<'a, str>>,
    message: Option<ClaudeMessageProbe>,
}
fn claude_raw_may_be_dialogue_fast(raw: &[u8]) -> Option<bool> {
    let mut obj = j::RawObject::at(raw, 0)?;
    let mut typ: Option<&[u8]> = None;
    let mut msg_pos: Option<usize> = None;
    while let Some((k, v)) = obj.next_field()? {
        if k == b"type" {
            let t = j::raw_plain_str(raw, v)?;
            if t == b"attachment" {
                return None;
            }
            if t != b"user" && t != b"assistant" {
                return Some(false);
            }
            typ = Some(t);
            if msg_pos.is_some() {
                break;
            }
        } else if k == b"message" {
            msg_pos = Some(v);
            if typ.is_some() {
                break;
            }
        }
        obj.skip(v)?;
    }
    let t = typ?;
    let mp = msg_pos?;
    let mut msg = j::RawObject::at(raw, mp)?;
    let mut content_pos = None;
    while let Some((k, v)) = msg.next_field()? {
        if k == b"content" {
            content_pos = Some(v);
            break;
        }
        msg.skip(v)?;
    }
    let cp = content_pos?;
    match *raw.get(cp)? {
        b'"' => Some(true),
        b'[' => {
            let mut p = j::raw_ws(raw, cp + 1);
            if *raw.get(p)? == b']' {
                return Some(t == b"user");
            }
            loop {
                if *raw.get(p)? == b'{' {
                    let mut blk = j::RawObject::at(raw, p)?;
                    while let Some((bk, bv)) = blk.next_field()? {
                        if bk == b"type" {
                            let bt = j::raw_plain_str(raw, bv)?;
                            if t == b"user" {
                                if bt == b"tool_result" {
                                    return Some(false);
                                }
                            } else if bt == b"text" {
                                return Some(true);
                            } else if matches!(bt, b"thinking" | b"tool_use") {
                                return Some(false);
                            }
                            break;
                        }
                        blk.skip(bv)?;
                    }
                }
                p = j::raw_skip_value(raw, p)?;
                p = j::raw_ws(raw, p);
                match *raw.get(p)? {
                    b',' => p = j::raw_ws(raw, p + 1),
                    b']' => break,
                    _ => return None,
                }
            }
            Some(t == b"user")
        }
        _ => Some(t == b"user"),
    }
}

fn claude_raw_may_be_dialogue(raw: &[u8]) -> bool {
    if contains_bytes(raw, b"\"queued_command\"")
        && (contains_bytes(raw, b"\"humanTurn\":true")
            || contains_bytes(raw, b"\"humanTurn\": true")
            || contains_bytes(raw, b"\"kind\":\"human\"")
            || contains_bytes(raw, b"\"kind\": \"human\""))
    {
        return true;
    }
    if !contains_bytes(raw, b"\"text\"") && !contains_bytes(raw, b"\"user\"") {
        return false;
    }
    if raw.len() < 1024 {
        return true;
    }
    if let Some(hit) = claude_raw_may_be_dialogue_fast(raw) {
        return hit;
    }
    let Ok(probe) = serde_json::from_slice::<ClaudeKindProbe>(raw) else {
        return false;
    };
    match probe.typ.as_deref() {
        Some("user") => match probe.message.and_then(|m| m.content) {
            Some(ClaudeContentKind::Blocks {
                has_tool_result: true,
                ..
            }) => false,
            _ => true,
        },
        Some("assistant") => matches!(
            probe.message.and_then(|m| m.content),
            Some(ClaudeContentKind::Str)
                | Some(ClaudeContentKind::Blocks {
                    first_assistant_is_text: true,
                    ..
                })
        ),
        _ => false,
    }
}
fn edit_info(v: &Value) -> (String, String) {
    let typ = j::s(v, "type");
    let c = if !v["message"]["content"].is_null() {
        &v["message"]["content"]
    } else {
        &v["content"]
    };
    if typ == "attachment" {
        if let Some((_, _, label, text)) = attachment_info(v) {
            return (text, label);
        }
    }
    if typ == "system" {
        let text = system_text_raw(v);
        let label = if system_notice_type(v) == Some("safety_classifier") {
            "Уведомление безопасности (Safeguard)"
        } else {
            "Системное уведомление"
        };
        return (text, label.into());
    }
    if typ == "user" {
        if let Some(a) = c.as_array() {
            for b in a {
                if j::s(b, "type") == "tool_result" {
                    let text = if let Some(a) = b["content"].as_array() {
                        a.iter()
                            .map(|b| {
                                if b.get("text").is_some() {
                                    j::text(&b["text"])
                                } else {
                                    j::text(b)
                                }
                            })
                            .collect::<Vec<_>>()
                            .join("\n")
                    } else {
                        j::text(&b["content"])
                    };
                    return (text, "Вывод инструмента (tool_result)".into());
                }
            }
        }
        if is_user_safeguard_meta(v) {
            return (
                user_content_plain_text(c),
                "Уведомление безопасности (Safeguard)".into(),
            );
        }
        if is_user_compact_summary(v) {
            return (user_content_plain_text(c), "Компакция (сводка)".into());
        }
        if is_user_local_command(v) {
            return (
                user_content_plain_text(c),
                "Системная команда / контекст".into(),
            );
        }
        if is_user_peer_message(v) {
            return (user_content_plain_text(c), "Сообщение агента (Peer)".into());
        }
        if is_user_meta_record(v) {
            return (
                user_content_plain_text(c),
                "Системная заметка (Meta)".into(),
            );
        }
        if c.is_array() {
            return (clean_human(c).0, "Сообщение пользователя".into());
        }
        if let Some(t) = c.as_str() {
            return (
                t.into(),
                if t.starts_with("<system-reminder>") {
                    "Системная команда / контекст"
                } else {
                    "Сообщение пользователя"
                }
                .into(),
            );
        }
    }
    if typ == "assistant" {
        if let Some(a) = c.as_array() {
            for b in a {
                match j::s(b, "type") {
                    "text" => return (j::s(b, "text").into(), "Ответ Claude".into()),
                    "thinking" => {
                        return (
                            j::s(b, "thinking").into(),
                            "Размышления модели (thinking)".into(),
                        )
                    }
                    "tool_use" => {
                        let name = b.get("name").and_then(Value::as_str).unwrap_or("Tool");
                        let inp = &b["input"];
                        return if let Some(c) = inp["command"].as_str() {
                            (c.into(), format!("Команда инструмента ({name})"))
                        } else {
                            (j::text(inp), format!("Параметры инструмента ({name})"))
                        };
                    }
                    _ => {}
                }
            }
        } else if c.is_string() {
            return (j::text(c), "Ответ Claude".into());
        }
    }
    (j::text(c), "Запись".into())
}
fn set_text(v: &mut Value, text: &str) -> Result<()> {
    let typ = j::s(v, "type").to_string();
    if typ == "attachment" {
        let Some((_, _, _, old_text)) = attachment_info(v) else {
            bail!("Ключ не указывает на редактируемое вложение Claude.");
        };
        let att_type = j::s(&v["attachment"], "type").to_owned();
        if att_type == "queued_command" {
            let old_prompt = j::s(&v["attachment"], "prompt").to_owned();
            let old_report = j::s(&v["attachment"]["origin"], "handbackReportText").to_owned();
            let old_body = j::s(&v["attachment"]["origin"], "body").to_owned();
            let new_prompt = if !old_body.is_empty() && old_prompt.contains(&old_body) {
                old_prompt.replace(&old_body, text)
            } else if !old_report.is_empty() && old_prompt.contains(&old_report) {
                old_prompt.replace(&old_report, text)
            } else {
                text.to_owned()
            };
            if let Some(att) = v["attachment"].as_object_mut() {
                att.insert("prompt".into(), json!(new_prompt));
                if let Some(origin) = att.get_mut("origin").and_then(Value::as_object_mut) {
                    if origin
                        .get("handbackReportText")
                        .is_some_and(Value::is_string)
                    {
                        origin.insert("handbackReportText".into(), json!(text));
                    }
                    if origin.get("body").is_some_and(Value::is_string) {
                        origin.insert("body".into(), json!(text));
                    }
                }
            }
            if let Some(rendered) = v.get_mut("rendered").and_then(Value::as_array_mut) {
                for item in rendered.iter_mut() {
                    if let Some(content) = item.get("content").and_then(Value::as_str) {
                        let updated = if !old_prompt.is_empty() && content.contains(&old_prompt) {
                            content.replace(&old_prompt, &new_prompt)
                        } else if !old_body.is_empty() && content.contains(&old_body) {
                            content.replace(&old_body, text)
                        } else if !old_report.is_empty() && content.contains(&old_report) {
                            content.replace(&old_report, text)
                        } else {
                            text.to_owned()
                        };
                        item["content"] = json!(updated);
                    }
                }
            }
            return Ok(());
        }
        match att_type.as_str() {
            "hook_additional_context" | "critical_system_reminder" => {
                if v["attachment"]["content"].is_array() {
                    v["attachment"]["content"] = json!([text]);
                } else {
                    v["attachment"]["content"] = json!(text);
                }
            }
            "plan_file_reference" => {
                v["attachment"]["planContent"] = json!(text);
            }
            "prompt_snapshot" => {
                if v["attachment"]["systemPrompt"].is_array() {
                    v["attachment"]["systemPrompt"] = json!([text]);
                } else {
                    v["attachment"]["systemPrompt"] = json!(text);
                }
            }
            "instructions" => {
                if let Some(files) = v["attachment"]["files"].as_array_mut() {
                    if let Some(first) = files.first_mut() {
                        first["content"] = json!(text);
                        files.truncate(1);
                    }
                }
            }
            "invoked_skills" => {
                if let Some(skills) = v["attachment"]["skills"].as_array_mut() {
                    if let Some(first) = skills.first_mut() {
                        first["content"] = json!(text);
                        skills.truncate(1);
                    }
                }
            }
            _ => {}
        }
        if let Some(rendered) = v.get_mut("rendered").and_then(Value::as_array_mut) {
            for item in rendered.iter_mut() {
                if let Some(content) = item.get("content").and_then(Value::as_str) {
                    let updated = if !old_text.is_empty() && content.contains(&old_text) {
                        content.replace(&old_text, text)
                    } else {
                        text.to_owned()
                    };
                    item["content"] = json!(updated);
                }
            }
        }
        return Ok(());
    }
    if typ == "system" {
        if v.get("content").is_some_and(|c| !c.is_null()) {
            v["content"] = json!(text);
        } else if v.get("message").is_some_and(Value::is_string) {
            v["message"] = json!(text);
        } else if v
            .get("message")
            .and_then(|m| m.get("content"))
            .is_some_and(|c| !c.is_null())
        {
            v["message"]["content"] = json!(text);
        } else {
            v["content"] = json!(text);
        }
        return Ok(());
    }
    if !matches!(typ.as_str(), "user" | "assistant") || !v["message"].is_object() {
        bail!("Ключ не указывает на редактируемое сообщение Claude.");
    }
    let preserve_as_meta = typ == "user"
        && (is_user_safeguard_meta(v)
            || is_user_local_command(v)
            || is_user_peer_message(v)
            || is_user_meta_record(v));
    let preserve_as_safeguard = typ == "user" && is_user_safeguard_meta(v);
    if preserve_as_meta {
        v["isMeta"] = json!(true);
    }
    if let Some(a) = v["message"]["content"].as_array_mut() {
        if preserve_as_safeguard && !a.is_empty() && a.iter().all(|b| j::s(b, "type") == "text") {
            a[0]["text"] = json!(text);
            a.truncate(1);
            return Ok(());
        }
        for b in a.iter_mut() {
            match (typ.as_str(), j::s(b, "type")) {
                ("user", "tool_result") => {
                    b["content"] = json!(text);
                    return Ok(());
                }
                ("user", "text") if !j::s(b, "text").starts_with("<system-reminder>") => {
                    b["text"] = json!(text);
                    return Ok(());
                }
                ("assistant", "text") => {
                    b["text"] = json!(text);
                    return Ok(());
                }
                ("assistant", "thinking") => {
                    b["thinking"] = json!(text);
                    return Ok(());
                }
                ("assistant", "tool_use") => {
                    if b["input"].get("command").is_some() && !text.trim().starts_with('{') {
                        b["input"]["command"] = json!(text)
                    } else if let Ok(value) = serde_json::from_str::<Value>(text) {
                        b["input"] = value
                    } else if let Some(o) = b["input"].as_object_mut().filter(|o| o.len() == 1) {
                        let k = o.keys().next().unwrap().clone();
                        o.insert(k, json!(text));
                    } else {
                        b["input"] = json!({"command":text});
                    }
                    return Ok(());
                }
                _ => {}
            }
        }
        if typ == "user" {
            if let Some(first) = a.first_mut().filter(|v| v.get("text").is_some()) {
                first["text"] = json!(text)
            } else {
                a.push(json!({"type":"text","text":text}))
            }
            return Ok(());
        }
    }
    v["message"]["content"] = json!(text);
    Ok(())
}
fn copy_tree(src: &Path, dst: &Path) -> Result<()> {
    for e in walkdir::WalkDir::new(src).follow_links(false) {
        let e = e?;
        let p = dst.join(e.path().strip_prefix(src)?);
        if e.file_type().is_dir() {
            fs::create_dir_all(p)?;
        } else if e.file_type().is_file() {
            j::copy_checked(e.path(), &p)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (tempfile::TempDir, ClaudeProvider, PathBuf, Vec<j::Line>) {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("claude_test");
        let p = root.join("projects/-tmp-проект/session-one.jsonl");
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        let rows = vec![
            json!({"type":"mode","value":"normal"}),
            json!({"type":"user","uuid":"u1","parentUuid":null,"cwd":"/tmp/проект","timestamp":"2026-01-01T00:00:00Z","message":{"content":[{"type":"text","text":"<system-reminder>Keep this metadata</system-reminder>"},{"type":"text","text":"Привет 🐈"}]},"unknown":{"keep":42}}),
            json!({"type":"assistant","uuid":"a1","parentUuid":"u1","message":{"content":[{"type":"thinking","thinking":"analysis","signature":"original"}]}}),
            json!({"type":"assistant","uuid":"a2","parentUuid":"a1","message":{"content":[{"type":"tool_use","id":"tool1","name":"Bash","input":{"command":"pwd","timeout":42}}]}}),
            json!({"type":"user","uuid":"u2","parentUuid":"a2","message":{"content":[{"type":"tool_result","tool_use_id":"tool1","content":"/tmp/проект"}]}}),
            json!({"type":"assistant","uuid":"a3","parentUuid":"u2","message":{"content":[{"type":"text","text":"Ответ"},{"type":"image","source":{"data":"original"}}]}}),
        ];
        let raw = rows
            .iter()
            .map(|r| serde_json::to_string(r).unwrap() + "\r\n")
            .collect::<String>();
        fs::write(&p, raw).unwrap();
        let lines = j::read_lines(&p).unwrap();
        let provider = ClaudeProvider::new(ProviderPaths {
            id: "claude".into(),
            name: "Claude".into(),
            short: "CL".into(),
            root,
            backup_root: d.path().join("backups"),
        });
        (d, provider, p, lines)
    }
    #[test]
    fn edit_preserves_metadata_and_restores_bytes() {
        let (_d, p, path, lines) = fixture();
        let original = fs::read(&path).unwrap();
        let key = format!("b{}", lines[1].offset);
        let preview = p
            .call(
                "edit_preview",
                &json!({"cid":"session-one","key":key}),
                &OpContext::default(),
            )
            .unwrap();
        let result=p.call("apply_edit",&json!({"cid":"session-one","key":key,"revision":preview["revision"],"text":"Новый вопрос ✓"}),&OpContext::default()).unwrap();
        let current = j::read_lines(&path).unwrap();
        assert_eq!(current[0].raw, lines[0].raw);
        assert_eq!(current[2].raw, lines[2].raw);
        let v = current[1].obj().unwrap();
        assert_eq!(v["unknown"]["keep"], 42);
        assert_eq!(
            v["message"]["content"][0]["text"],
            "<system-reminder>Keep this metadata</system-reminder>"
        );
        assert_eq!(v["message"]["content"][1]["text"], "Новый вопрос ✓");
        p.call(
            "restore",
            &json!({"backup_dir":result["backup"]}),
            &OpContext::default(),
        )
        .unwrap();
        assert_eq!(fs::read(path).unwrap(), original);
    }
    #[test]
    fn delete_single_relinks_dag_and_keeps_tools() {
        let (_d, p, path, lines) = fixture();
        p.call(
            "delete_single",
            &json!({"cid":"session-one","key":format!("b{}",lines[3].offset)}),
            &OpContext {
                auto_backup: false,
                ..Default::default()
            },
        )
        .unwrap();
        let rows = j::read_lines(&path).unwrap();
        assert_eq!(rows.len(), 5);
        let tool_result = rows[3].obj().unwrap();
        assert_eq!(tool_result["uuid"], "u2");
        assert_eq!(tool_result["parentUuid"], "a1");
        assert_eq!(
            tool_result["message"]["content"][0]["content"],
            "/tmp/проект"
        );
    }
    #[test]
    fn head_cut_keeps_preamble_and_creates_new_root() {
        let (_d, p, path, lines) = fixture();
        let key = format!("b{}", lines[4].offset);
        let pre = p
            .call(
                "preview_cut",
                &json!({"cid":"session-one","key":key,"mode":"head"}),
                &OpContext::default(),
            )
            .unwrap();
        p.call(
            "apply_cut",
            &json!({"cid":"session-one","key":key,"mode":"head","revision":pre["revision"]}),
            &OpContext::default(),
        )
        .unwrap();
        let rows = j::read_lines(&path).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].raw, lines[0].raw);
        assert_eq!(rows[1].obj().unwrap()["parentUuid"], Value::Null);
        assert_eq!(rows[2].raw, lines[5].raw);
    }
    #[test]
    fn stale_revision_and_backup_corruption_refuse_write() {
        let (_d, p, path, lines) = fixture();
        let key = format!("b{}", lines[1].offset);
        let rev = p.revision("session-one").unwrap();
        let mut raw = fs::read(&path).unwrap();
        raw.extend(b"\n");
        fs::write(&path, &raw).unwrap();
        assert!(p
            .call(
                "apply_edit",
                &json!({"cid":"session-one","key":key,"revision":rev,"text":"wrong"}),
                &OpContext::default()
            )
            .is_err());
        assert_eq!(fs::read(&path).unwrap(), raw);
        let b = p.backup("session-one", "test").unwrap();
        fs::write(b.join("session-one.jsonl"), b"corrupt").unwrap();
        assert!(p
            .call("restore", &json!({"backup_dir":b}), &OpContext::default())
            .is_err());
        assert_eq!(fs::read(path).unwrap(), raw);
    }
    #[test]
    fn pagination_and_export_include_thinking() {
        let (_d, p, _path, _lines) = fixture();
        let r = p
            .call(
                "entries",
                &json!({"cid":"session-one","limit":1,"include_tools":true}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(r["page_msgs"], 1);
        assert_eq!(r["has_more"], true);
        let earlier = p
            .call(
                "entries",
                &json!({"cid":"session-one","limit":1,"include_tools":true,"before":r["cursor"]}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(earlier["page_msgs"], 1);
        let doc = p
            .call(
                "export_chat",
                &json!({"cid":"session-one","include_tools":true}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(doc["entries"].as_array().unwrap().len(), 5);
        assert_eq!(doc["entries"][0]["text"], "Привет 🐈");
        assert_eq!(doc["entries"][1]["subtype"], "thinking");
        let plain = p
            .call(
                "export_chat",
                &json!({"cid":"session-one","include_tools":false}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(plain["entries"].as_array().unwrap().len(), 2);
    }
    #[test]
    fn slim_strips_thinking_and_trims_heavy_tools_preserving_dag() {
        let (_d, p, path, _lines) = fixture();
        let big = "x".repeat(6000);
        let extra = serde_json::to_string(&json!({
            "type": "user",
            "uuid": "u-big",
            "parentUuid": "u5",
            "timestamp": "2026-04-01T10:05:00Z",
            "message": {
                "role": "user",
                "content": [{
                    "type": "tool_result",
                    "tool_use_id": "tu-big",
                    "content": big
                }]
            }
        }))
        .unwrap();
        let mut raw = fs::read_to_string(&path).unwrap();
        raw.push_str(&extra);
        raw.push('\n');
        fs::write(&path, raw).unwrap();

        let prev = p
            .call(
                "preview_slim",
                &json!({"cid":"session-one","remove_thinking":true,"trim_heavy_tools":true,"tool_threshold_kb":4}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(prev["can_slim"], true);
        assert_eq!(prev["thinking_count"], 1);
        assert_eq!(prev["heavy_tool_count"], 1);
        assert!(prev["freed_bytes"].as_u64().unwrap() > 5000);

        let res = p
            .call(
                "apply_slim",
                &json!({"cid":"session-one","remove_thinking":true,"trim_heavy_tools":true,"tool_threshold_kb":4,"confirm":true}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(res["changed"], true);
        assert_eq!(res["thinking_removed"], 1);
        assert_eq!(res["tools_trimmed"], 1);

        let after_lines = j::read_lines(&path).unwrap();
        assert!(after_lines.iter().all(|l| {
            let Ok(v) = l.obj() else { return true };
            v["message"]["content"]
                .as_array()
                .map(|a| a.iter().all(|b| b["type"] != "thinking"))
                .unwrap_or(true)
        }));
        let trimmed_row = after_lines
            .iter()
            .filter_map(|l| l.obj().ok())
            .find(|v| v["uuid"] == "u-big")
            .unwrap();
        assert_eq!(
            trimmed_row["message"]["content"][0]["tool_use_id"],
            "tu-big"
        );
        assert!(trimmed_row["message"]["content"][0]["content"]
            .as_str()
            .unwrap()
            .contains("[trimmed by K1tty Tools:"));
    }

    #[test]
    fn subagents_are_listed_with_parent_metadata_unique_ids_and_safe_delete() {
        let (_t, p, main_path, _) = fixture();
        let proj = main_path.parent().unwrap();
        let second_main = proj.join("session-two.jsonl");
        fs::write(
            &second_main,
            format!(
                "{}\n",
                json!({"type":"user","uuid":"u2","parentUuid":null,"cwd":"/tmp/проект","timestamp":"2026-01-02T00:00:00Z","message":{"role":"user","content":"Вторая сессия"}})
            ),
        )
        .unwrap();

        let sub1_dir = proj.join("session-one").join("subagents");
        let wf_dir = sub1_dir.join("workflows").join("wf_abc");
        let sub2_dir = proj.join("session-two").join("subagents");
        fs::create_dir_all(&wf_dir).unwrap();
        fs::create_dir_all(&sub2_dir).unwrap();

        let dup1 = sub1_dir.join("agent-a111.jsonl");
        fs::write(
            &dup1,
            format!(
                "{}\n",
                json!({"type":"user","isSidechain":true,"agentId":"a111","sessionId":"session-one","uuid":"sa1","parentUuid":null,"cwd":"/tmp/проект","timestamp":"2026-01-01T00:01:00Z","message":{"role":"user","content":"Первое задание субагента"}})
            ),
        )
        .unwrap();
        fs::write(
            sub1_dir.join("agent-a111.meta.json"),
            json!({"agentType":"Explore","description":"Аудит парсера"}).to_string(),
        )
        .unwrap();

        let wf_agent = wf_dir.join("agent-a222.jsonl");
        fs::write(
            &wf_agent,
            format!(
                "{}\n",
                json!({"type":"user","isSidechain":true,"agentId":"a222","sessionId":"session-one","uuid":"sa2","parentUuid":null,"cwd":"/tmp/проект","timestamp":"2026-01-01T00:02:00Z","message":{"role":"user","content":"Задача из workflow"}})
            ),
        )
        .unwrap();
        fs::write(wf_dir.join("journal.jsonl"), "{\"type\":\"launched\"}\n").unwrap();

        let dup2 = sub2_dir.join("agent-a111.jsonl");
        fs::write(
            &dup2,
            format!(
                "{}\n",
                json!({"type":"user","isSidechain":true,"agentId":"a111","sessionId":"session-two","uuid":"sa3","parentUuid":null,"cwd":"/tmp/проект","timestamp":"2026-01-02T00:01:00Z","message":{"role":"user","content":"Копия в другой сессии"}})
            ),
        )
        .unwrap();

        let list = p.list().unwrap();
        assert!(!list.iter().any(|v| j::s(v, "id").contains("journal")));

        let parent1 = list.iter().find(|v| v["id"] == "session-one").unwrap();
        assert_eq!(parent1["subagent_count"], 2);
        assert!(parent1.get("is_subagent").is_none());

        let sub1 = list
            .iter()
            .find(|v| v["id"] == "session-one__agent-a111")
            .unwrap();
        assert_eq!(sub1["is_subagent"], true);
        assert_eq!(sub1["parent_id"], "session-one");
        assert_eq!(sub1["parent_title"], parent1["title"]);
        assert_eq!(sub1["title"], "Аудит парсера");
        assert_eq!(sub1["agent_type"], "Explore");

        let sub2 = list
            .iter()
            .find(|v| v["id"] == "session-two__agent-a111")
            .unwrap();
        assert_eq!(sub2["is_subagent"], true);
        assert_eq!(sub2["parent_id"], "session-two");
        assert_eq!(sub2["parent_title"], "Вторая сессия");
        assert_eq!(sub2["title"], "Копия в другой сессии");

        let entries1 = p
            .entries(&json!({"cid":"session-one__agent-a111","limit":20,"include_tools":true}))
            .unwrap();
        let entries2 = p
            .entries(&json!({"cid":"session-two__agent-a111","limit":20,"include_tools":true}))
            .unwrap();
        assert_eq!(
            entries1["turns"][0]["items"][0]["text"],
            "Первое задание субагента"
        );
        assert_eq!(
            entries2["turns"][0]["items"][0]["text"],
            "Копия в другой сессии"
        );

        p.delete_conv(
            &json!({"cid":"session-one__agent-a111","confirm":true}),
            &OpContext {
                auto_backup: false,
                ..OpContext::default()
            },
        )
        .unwrap();
        assert!(!dup1.exists());
        assert!(!sub1_dir.join("agent-a111.meta.json").exists());
        assert!(main_path.exists());
        assert!(dup2.exists());
    }

    #[test]
    fn desktop_tree_links_spawned_child_sessions_and_titles() {
        let (_t, p, main_path, _) = fixture();
        let proj = main_path.parent().unwrap();
        fs::write(
            proj.join("session-child.jsonl"),
            format!(
                "{}\n",
                json!({"type":"user","uuid":"uc","parentUuid":null,"cwd":"/tmp/проект","timestamp":"2026-01-02T00:00:00Z","message":{"role":"user","content":"raw child prompt"}})
            ),
        )
        .unwrap();
        let desktop_dir = p
            .paths
            .root
            .join("claude-code-sessions")
            .join("acc")
            .join("org");
        fs::create_dir_all(&desktop_dir).unwrap();
        fs::write(
            desktop_dir.join("local_parent.json"),
            json!({"sessionId":"local_parent","cliSessionId":"session-one","title":"Рагу 3"})
                .to_string(),
        )
        .unwrap();
        fs::write(
            desktop_dir.join("local_child.json"),
            json!({"sessionId":"local_child","cliSessionId":"session-child","title":"Починить автобай","spawnedFrom":{"sessionId":"local_parent","sideSession":true}}).to_string(),
        )
        .unwrap();

        let list = p.list().unwrap();
        let parent = list.iter().find(|v| v["id"] == "session-one").unwrap();
        let child = list.iter().find(|v| v["id"] == "session-child").unwrap();
        assert_eq!(parent["title"], "Рагу 3");
        assert_eq!(child["title"], "Починить автобай");
        assert_eq!(child["parent_id"], "session-one");
        assert_eq!(child["parent_title"], "Рагу 3");
        assert!(child.get("is_subagent").is_none());
    }

    #[test]
    fn queued_command_attachments_visible_editable_and_deletable() {
        let (_t, p, main_path, _) = fixture();
        let report_text = "I am stopping this task and will not continue it.";
        let indented_body = "  I am stopping this task and will not continue it.";
        let agent_prompt = format!(
            "<agent-message from=\"sub-1\">\n[Subagent hand-back] general-purpose\n{indented_body}\n</agent-message>"
        );
        let rendered_peer = format!(
            "<system-reminder id=\"r1\">\nAnother Claude session sent a message while you were working:\n{agent_prompt}\n</system-reminder>"
        );
        let extra_lines = [
            json!({
                "type": "attachment",
                "uuid": "att-env",
                "parentUuid": "a2",
                "timestamp": "2026-01-01T00:00:05Z",
                "attachment": {"type": "environment", "cwd": "/tmp"}
            }),
            json!({
                "type": "attachment",
                "uuid": "att-peer",
                "parentUuid": "att-env",
                "timestamp": "2026-01-01T00:00:06Z",
                "attachment": {
                    "type": "queued_command",
                    "prompt": agent_prompt,
                    "origin": {
                        "kind": "peer",
                        "from": "sub-1",
                        "name": "general-purpose",
                        "handback": true,
                        "handbackReportText": report_text,
                        "body": indented_body
                    }
                },
                "rendered": [{"content": rendered_peer}]
            }),
            json!({
                "type": "attachment",
                "uuid": "att-human",
                "parentUuid": "att-peer",
                "timestamp": "2026-01-01T00:00:07Z",
                "attachment": {
                    "type": "queued_command",
                    "prompt": "чини хайдшутс ещё",
                    "humanTurn": true,
                    "origin": {"kind": "human"}
                },
                "rendered": [{"content": "<system-reminder>\nThe user sent a new message:\nчини хайдшутс ещё\n</system-reminder>"}]
            }),
            json!({
                "type": "attachment",
                "uuid": "att-task",
                "parentUuid": "att-human",
                "timestamp": "2026-01-01T00:00:08Z",
                "attachment": {
                    "type": "queued_command",
                    "prompt": "<task-notification>build done</task-notification>",
                    "commandMode": "task-notification",
                    "origin": {"kind": "task-notification"}
                }
            }),
        ];
        let mut content = fs::read_to_string(&main_path).unwrap();
        for row in extra_lines {
            content.push_str(&row.to_string());
            content.push('\n');
        }
        fs::write(&main_path, content).unwrap();

        let dialogue = p
            .entries(&json!({"cid":"session-one","limit":50,"include_tools":false}))
            .unwrap();
        let d_items: Vec<&Value> = dialogue["turns"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|t| t["items"].as_array().unwrap())
            .collect();
        assert!(d_items.iter().any(|it| it["uuid"] == "att-human"
            && it["kind"] == "user"
            && it["text"] == "чини хайдшутс ещё"));
        assert!(!d_items.iter().any(|it| it["uuid"] == "att-peer"));
        assert!(!d_items.iter().any(|it| it["uuid"] == "att-env"));

        let full = p
            .entries(&json!({"cid":"session-one","limit":50,"include_tools":true}))
            .unwrap();
        let f_items: Vec<&Value> = full["turns"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|t| t["items"].as_array().unwrap())
            .collect();
        let peer_item = f_items.iter().find(|it| it["uuid"] == "att-peer").unwrap();
        assert_eq!(peer_item["kind"], "system");
        assert_eq!(peer_item["subtype"], "notice");
        assert_eq!(peer_item["label"], "Отчёт субагента (general-purpose)");
        assert_eq!(peer_item["text"], report_text);
        assert!(f_items
            .iter()
            .any(|it| it["uuid"] == "att-task" && it["label"] == "Уведомление задачи"));
        assert!(!f_items.iter().any(|it| it["uuid"] == "att-env"));

        let peer_key = peer_item["key"].as_str().unwrap().to_owned();
        let preview = p
            .edit_preview(&json!({"cid":"session-one","key":peer_key}))
            .unwrap();
        assert_eq!(preview["text"], report_text);
        assert_eq!(preview["kind"], "Отчёт субагента (general-purpose)");

        let rev = p.revision("session-one").unwrap();
        p.mutate(
            "apply_edit",
            &json!({
                "cid": "session-one",
                "key": peer_key,
                "text": "Все модули проверены, всё готово.",
                "revision": rev
            }),
            &OpContext {
                auto_backup: false,
                ..OpContext::default()
            },
        )
        .unwrap();
        let raw_after_edit = fs::read_to_string(&main_path).unwrap();
        assert!(!raw_after_edit.contains("I am stopping this task"));
        assert!(raw_after_edit.contains("Все модули проверены, всё готово."));
        let after_edit = p
            .entries(&json!({"cid":"session-one","limit":50,"include_tools":true}))
            .unwrap();
        let edited_peer = after_edit["turns"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|t| t["items"].as_array().unwrap())
            .find(|it| it["uuid"] == "att-peer")
            .unwrap();
        assert_eq!(edited_peer["text"], "Все модули проверены, всё готово.");

        let del_key = edited_peer["key"].as_str().unwrap().to_owned();
        let rev2 = p.revision("session-one").unwrap();
        p.mutate(
            "delete_single",
            &json!({"cid":"session-one","key":del_key,"revision":rev2}),
            &OpContext {
                auto_backup: false,
                ..OpContext::default()
            },
        )
        .unwrap();
        let lines_after_del = j::read_lines(&main_path).unwrap();
        assert!(!lines_after_del
            .iter()
            .any(|l| l.obj().is_ok_and(|v| v["uuid"] == "att-peer")));
        let human_line = lines_after_del
            .iter()
            .find_map(|l| l.obj().ok().filter(|v| v["uuid"] == "att-human"))
            .unwrap();
        assert_eq!(human_line["parentUuid"], "att-env");
    }

    #[test]
    fn hidden_claude_attachments_and_api_error_visible_and_editable() {
        let (_t, p, main_path, _) = fixture();
        let rows = [
            json!({
                "type": "attachment",
                "uuid": "att-snap",
                "parentUuid": "a2",
                "timestamp": "2026-01-01T00:01:00Z",
                "attachment": {"type": "prompt_snapshot", "systemPrompt": ["Base Claude prompt", "Second block"]}
            }),
            json!({
                "type": "attachment",
                "uuid": "att-hook",
                "parentUuid": "att-snap",
                "timestamp": "2026-01-01T00:01:01Z",
                "attachment": {"type": "hook_additional_context", "content": ["Session briefing"]},
                "rendered": [{"content": "<system-reminder>Session briefing</system-reminder>"}]
            }),
            json!({
                "type": "attachment",
                "uuid": "att-crit",
                "parentUuid": "att-hook",
                "timestamp": "2026-01-01T00:01:02Z",
                "attachment": {"type": "critical_system_reminder", "content": "[SYSTEM NOTIFICATION]"}
            }),
            json!({
                "type": "attachment",
                "uuid": "att-inst",
                "parentUuid": "att-crit",
                "timestamp": "2026-01-01T00:01:03Z",
                "attachment": {"type": "instructions", "files": [{"type": "AutoMem", "path": "MEMORY.md", "content": "Remember this"}]}
            }),
            json!({
                "type": "attachment",
                "uuid": "att-plan",
                "parentUuid": "att-inst",
                "timestamp": "2026-01-01T00:01:04Z",
                "attachment": {"type": "plan_file_reference", "planFilePath": "plan.md", "planContent": "# Plan body"}
            }),
            json!({
                "type": "system",
                "subtype": "api_error",
                "uuid": "sys-err",
                "parentUuid": "att-plan",
                "timestamp": "2026-01-01T00:01:05Z",
                "error": {"formatted": "Connection dropped (ECONNRESET)"}
            }),
        ];
        let mut content = fs::read_to_string(&main_path).unwrap();
        for r in rows {
            content.push_str(&r.to_string());
            content.push('\n');
        }
        fs::write(&main_path, content).unwrap();

        let full = p
            .entries(&json!({"cid":"session-one","limit":50,"include_tools":true}))
            .unwrap();
        let items: Vec<&Value> = full["turns"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|t| t["items"].as_array().unwrap())
            .collect();
        let snap = items.iter().find(|it| it["uuid"] == "att-snap").unwrap();
        assert_eq!(snap["label"], "Системный промпт (snapshot)");
        assert!(snap["text"]
            .as_str()
            .unwrap()
            .contains("Base Claude prompt"));
        let hook = items.iter().find(|it| it["uuid"] == "att-hook").unwrap();
        assert_eq!(hook["label"], "Контекст хука / сессии");
        assert!(items
            .iter()
            .any(|it| it["uuid"] == "att-crit" && it["label"] == "Системное напоминание"));
        assert!(
            items
                .iter()
                .any(|it| it["uuid"] == "att-inst"
                    && it["label"] == "Инструкции (MEMORY / CLAUDE.md)")
        );
        assert!(items
            .iter()
            .any(|it| it["uuid"] == "att-plan" && it["label"] == "Файл плана"));
        assert!(items.iter().any(|it| it["uuid"] == "sys-err"
            && it["kind"] == "error"
            && it["text"] == "Connection dropped (ECONNRESET)"));

        let rev = p.revision("session-one").unwrap();
        p.mutate(
            "apply_edit",
            &json!({
                "cid": "session-one",
                "key": hook["key"],
                "text": "Updated hook context",
                "revision": rev
            }),
            &OpContext {
                auto_backup: false,
                ..OpContext::default()
            },
        )
        .unwrap();
        let raw = fs::read_to_string(&main_path).unwrap();
        assert!(!raw.contains("Session briefing"));
        assert!(raw.contains("Updated hook context"));
    }

    #[test]
    fn delete_batch_removes_chain_and_relinks_dag_in_single_pass() {
        let (_t, p, main_path, _) = fixture();
        let extra = [
            json!({"type":"assistant","uuid":"b1","parentUuid":"a3","timestamp":"2026-01-01T00:00:05Z","message":{"role":"assistant","content":[{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"echo 1"}}]}}),
            json!({"type":"user","uuid":"b2","parentUuid":"b1","timestamp":"2026-01-01T00:00:06Z","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t1","content":"1"}]}}),
            json!({"type":"assistant","uuid":"b3","parentUuid":"b2","timestamp":"2026-01-01T00:00:07Z","message":{"role":"assistant","content":[{"type":"text","text":"Финальный ответ"}]}}),
        ];
        let mut content = fs::read_to_string(&main_path).unwrap();
        for r in extra {
            content.push_str(&r.to_string());
            content.push('\n');
        }
        fs::write(&main_path, content).unwrap();

        let full = p
            .entries(&json!({"cid":"session-one","limit":50,"include_tools":true}))
            .unwrap();
        let items: Vec<&Value> = full["turns"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|t| t["items"].as_array().unwrap())
            .collect();
        let k_b1 = items.iter().find(|it| it["uuid"] == "b1").unwrap()["key"]
            .as_str()
            .unwrap()
            .to_owned();
        let k_b2 = items.iter().find(|it| it["uuid"] == "b2").unwrap()["key"]
            .as_str()
            .unwrap()
            .to_owned();

        let rep = p
            .delete_batch(
                &json!({"cid":"session-one","keys":[k_b1, k_b2]}),
                &OpContext {
                    auto_backup: false,
                    ..OpContext::default()
                },
            )
            .unwrap();
        assert_eq!(rep["deleted_count"], 2);
        let lines = j::read_lines(&main_path).unwrap();
        assert!(!lines.iter().any(|l| l
            .obj()
            .is_ok_and(|v| matches!(j::s(&v, "uuid"), "b1" | "b2"))));
        let b3 = lines
            .iter()
            .find_map(|l| l.obj().ok().filter(|v| v["uuid"] == "b3"))
            .unwrap();
        assert_eq!(b3["parentUuid"], "a3");
    }

    #[test]
    fn partial_tail_backup_and_restore_are_exact_on_large_claude_files() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("claude_test");
        let p = root.join("projects/-tmp-big/big-session.jsonl");
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        let pad = "P".repeat(200_000);
        let mut raw = String::with_capacity(9 * 1024 * 1024);
        let mut prev: Option<String> = None;
        for i in 0..45 {
            let uid = format!("pad-{i}");
            let row = json!({
                "type": "user",
                "uuid": uid,
                "parentUuid": prev,
                "cwd": "/tmp/big",
                "timestamp": "2026-01-01T00:00:00Z",
                "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": format!("tu-{i}"), "content": pad}]}
            });
            raw.push_str(&row.to_string());
            raw.push('\n');
            prev = Some(uid);
        }
        let tail_rows = [
            json!({"type":"user","uuid":"t1","parentUuid":prev,"cwd":"/tmp/big","timestamp":"2026-01-01T01:00:00Z","message":{"role":"user","content":"Вопрос у хвоста файла"}}),
            json!({"type":"assistant","uuid":"t2","parentUuid":"t1","cwd":"/tmp/big","timestamp":"2026-01-01T01:00:01Z","message":{"role":"assistant","content":[{"type":"text","text":"Промежуточный ответ для удаления"}]}}),
            json!({"type":"assistant","uuid":"t3","parentUuid":"t2","cwd":"/tmp/big","timestamp":"2026-01-01T01:00:02Z","message":{"role":"assistant","content":[{"type":"text","text":"Второй промежуточный ответ"}]}}),
            json!({"type":"assistant","uuid":"t4","parentUuid":"t3","cwd":"/tmp/big","timestamp":"2026-01-01T01:00:03Z","message":{"role":"assistant","content":[{"type":"text","text":"Финальный ответ"}]}}),
        ];
        for r in &tail_rows {
            raw.push_str(&r.to_string());
            raw.push('\n');
        }
        let original = raw.into_bytes();
        assert!(original.len() as u64 > PARTIAL_TAIL_MIN_FILE);
        fs::write(&p, &original).unwrap();

        let provider = ClaudeProvider::new(ProviderPaths {
            id: "claude".into(),
            name: "Claude".into(),
            short: "CL".into(),
            root,
            backup_root: d.path().join("backups"),
        });

        let page = provider
            .entries(&json!({"cid":"big-session","limit":10,"include_tools":false}))
            .unwrap();
        let items: Vec<&Value> = page["turns"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|t| t["items"].as_array().unwrap())
            .collect();
        let k_t2 = items.iter().find(|i| i["uuid"] == "t2").unwrap()["key"]
            .as_str()
            .unwrap()
            .to_owned();
        let k_t3 = items.iter().find(|i| i["uuid"] == "t3").unwrap()["key"]
            .as_str()
            .unwrap()
            .to_owned();

        let edit_pre = provider
            .edit_preview(&json!({"cid":"big-session","key":k_t2}))
            .unwrap();
        let edit_res = provider
            .call(
                "apply_edit",
                &json!({"cid":"big-session","key":k_t2,"revision":edit_pre["revision"],"text":"Отредактированный хвост"}),
                &OpContext::default(),
            )
            .unwrap();
        let edit_bdir = PathBuf::from(edit_res["backup"].as_str().unwrap());
        let edit_meta = j::load_json(&edit_bdir.join("backup.meta.json")).unwrap();
        assert_eq!(edit_meta["partial_tail"], true);
        assert!(edit_meta["tail_size"].as_u64().unwrap() < 64 * 1024);
        provider
            .call(
                "restore",
                &json!({"backup_dir":edit_bdir}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(fs::read(&p).unwrap(), original);

        let del_res = provider
            .call(
                "delete_single",
                &json!({"cid":"big-session","key":k_t2}),
                &OpContext::default(),
            )
            .unwrap();
        let del_bdir = PathBuf::from(del_res["backup"].as_str().unwrap());
        let del_meta = j::load_json(&del_bdir.join("backup.meta.json")).unwrap();
        assert_eq!(del_meta["partial_tail"], true);
        let after_del = j::read_lines(&p).unwrap();
        let t3_row = after_del
            .iter()
            .find_map(|l| l.obj().ok().filter(|v| v["uuid"] == "t3"))
            .unwrap();
        assert_eq!(t3_row["parentUuid"], "t1");
        provider
            .call(
                "restore",
                &json!({"backup_dir":del_bdir}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(fs::read(&p).unwrap(), original);

        let batch_res = provider
            .call(
                "delete_batch",
                &json!({"cid":"big-session","keys":[k_t2, k_t3]}),
                &OpContext::default(),
            )
            .unwrap();
        let batch_bdir = PathBuf::from(batch_res["backup"].as_str().unwrap());
        let batch_meta = j::load_json(&batch_bdir.join("backup.meta.json")).unwrap();
        assert_eq!(batch_meta["partial_tail"], true);
        let after_batch = j::read_lines(&p).unwrap();
        let t4_row = after_batch
            .iter()
            .find_map(|l| l.obj().ok().filter(|v| v["uuid"] == "t4"))
            .unwrap();
        assert_eq!(t4_row["parentUuid"], "t1");
        provider
            .call(
                "restore",
                &json!({"backup_dir":batch_bdir}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(fs::read(&p).unwrap(), original);

        let cut_pre = provider
            .preview_cut(&json!({"cid":"big-session","key":k_t2,"mode":"tail"}))
            .unwrap();
        let cut_res = provider
            .call(
                "apply_cut",
                &json!({"cid":"big-session","key":k_t2,"mode":"tail","revision":cut_pre["revision"]}),
                &OpContext::default(),
            )
            .unwrap();
        let cut_bdir = PathBuf::from(cut_res["backup"].as_str().unwrap());
        let cut_meta = j::load_json(&cut_bdir.join("backup.meta.json")).unwrap();
        assert_eq!(cut_meta["partial_tail"], true);
        provider
            .call(
                "restore",
                &json!({"backup_dir":cut_bdir}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(fs::read(&p).unwrap(), original);

        let notice_info = provider
            .system_notices_info(&json!({"cid":"big-session"}))
            .unwrap();
        let notice_res = provider
            .call(
                "add_system_notice",
                &json!({"cid":"big-session","revision":notice_info["revision"],"notice_type":"info","text":"Быстрая заметка"}),
                &OpContext::default(),
            )
            .unwrap();
        let notice_bdir = PathBuf::from(notice_res["backup"].as_str().unwrap());
        let notice_meta = j::load_json(&notice_bdir.join("backup.meta.json")).unwrap();
        assert_eq!(notice_meta["partial_tail"], true);
        assert_eq!(notice_meta["tail_size"], 0);
        provider
            .call(
                "restore",
                &json!({"backup_dir":notice_bdir}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(fs::read(&p).unwrap(), original);

        let mut tampered = original.clone();
        tampered[10] = b'X';
        fs::write(&p, &tampered).unwrap();
        assert!(provider
            .call(
                "restore",
                &json!({"backup_dir":del_bdir}),
                &OpContext::default(),
            )
            .is_err());
    }

    #[test]
    fn large_delete_conv_uses_move_backup_and_restores_exact_bytes_while_keeping_sha_checks() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("claude");
        let proj = root.join("projects/p");
        fs::create_dir_all(&proj).unwrap();
        let big_path = proj.join("big-del.jsonl");
        let small_path = proj.join("small-del.jsonl");

        let filler = "Z".repeat(64 * 1024);
        let mut raw = Vec::new();
        for idx in 0..80usize {
            let uuid = format!("m{idx}");
            let parent = if idx == 0 {
                Value::Null
            } else {
                json!(format!("m{}", idx - 1))
            };
            let row = json!({
                "type": if idx % 2 == 0 { "user" } else { "assistant" },
                "uuid": uuid,
                "parentUuid": parent,
                "timestamp": "2026-04-01T10:00:00Z",
                "message": {"role": if idx % 2 == 0 { "user" } else { "assistant" }, "content": [{"type":"text","text": format!("msg {idx} {filler}")}]}
            });
            raw.extend_from_slice(serde_json::to_string(&row).unwrap().as_bytes());
            raw.push(b'\n');
        }
        assert!(raw.len() as u64 > j::MOVE_BACKUP_MIN_BYTES);
        fs::write(&big_path, &raw).unwrap();

        let small_raw = format!(
            "{}\n",
            serde_json::to_string(&json!({
                "type": "user",
                "uuid": "s1",
                "parentUuid": null,
                "timestamp": "2026-04-01T10:00:00Z",
                "message": {"role": "user", "content": [{"type":"text","text":"small hello"}]}
            }))
            .unwrap()
        );
        fs::write(&small_path, &small_raw).unwrap();

        let provider = ClaudeProvider::new(ProviderPaths {
            id: "claude".into(),
            name: "Claude".into(),
            short: "CL".into(),
            root,
            backup_root: dir.path().join("backups"),
        });

        let del_big = provider
            .call(
                "delete_conv",
                &json!({"cid":"big-del"}),
                &OpContext::default(),
            )
            .unwrap();
        assert!(!big_path.exists());
        let big_bdir = PathBuf::from(del_big["backup"].as_str().unwrap());
        let big_meta = j::load_json(&big_bdir.join("backup.meta.json")).unwrap();
        assert_eq!(big_meta["moved"], true);
        assert_eq!(big_meta["size"].as_u64(), Some(raw.len() as u64));

        provider
            .call(
                "restore",
                &json!({"backup_dir":big_bdir}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(fs::read(&big_path).unwrap(), raw);

        let del_small = provider
            .call(
                "delete_conv",
                &json!({"cid":"small-del"}),
                &OpContext::default(),
            )
            .unwrap();
        let small_bdir = PathBuf::from(del_small["backup"].as_str().unwrap());
        let small_meta = j::load_json(&small_bdir.join("backup.meta.json")).unwrap();
        assert!(!j::s(&small_meta, "sha256").is_empty());
        assert!(small_meta.get("moved").is_none());

        fs::write(small_bdir.join("small-del.jsonl"), b"tampered").unwrap();
        assert!(provider
            .call(
                "restore",
                &json!({"backup_dir":small_bdir}),
                &OpContext::default(),
            )
            .is_err());
    }
}
