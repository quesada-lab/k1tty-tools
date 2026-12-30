use crate::pbwire::{self, bytes_at, encode_field, parse_fields, string_at};
use crate::provider::{
    truncate_preview_item, EntryRef, EntrySize, OpContext, Provider, ProviderPaths, SearchHint,
};
use anyhow::{anyhow, bail, ensure, Context, Result};
use chrono::{DateTime, Local, Utc};
use regex::Regex;
use rusqlite::{params, types::Value as SqlValue, Connection, OpenFlags, OptionalExtension};
use serde_json::{json, Value};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet, HashMap},
    fs::{self, File, FileTimes},
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    marker::PhantomData,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex, OnceLock,
    },
    time::{Duration, UNIX_EPOCH},
};

struct AgLineIdx {
    offset: u64,
    len: u32,
    step_index: i64,
    is_dialogue: bool,
    is_dialogue_nonempty: bool,
}

#[derive(Clone)]
enum CachedEntries {
    Indexed {
        path: PathBuf,
        rows: Arc<Vec<AgLineIdx>>,
        types: Arc<HashMap<i64, i64>>,
    },
    Materialized {
        items: Arc<Vec<Value>>,
    },
}

struct CachedTurns {
    sig: Vec<(u128, u64)>,
    data: CachedEntries,
    turns: usize,
    last_used: u64,
}

pub struct AntigravityProvider {
    paths: ProviderPaths,
    turns_cache: Mutex<HashMap<String, CachedTurns>>,
    turns_build_locks: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    cache_tick: AtomicU64,
    count_cache: Mutex<BTreeMap<String, (Vec<(u128, u64)>, Option<i64>)>>,
    live_unlocked: Mutex<BTreeSet<String>>,
    auto_restart_hub: AtomicBool,
}

fn txt<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}
fn num(value: &Value) -> i64 {
    value
        .as_i64()
        .or_else(|| value.as_f64().map(|n| n as i64))
        .or_else(|| value.as_str().and_then(|s| s.parse().ok()))
        .unwrap_or(-1_000_000_000)
}
fn safe_id(cid: &str) -> Result<()> {
    ensure!(
        !cid.is_empty()
            && cid != "."
            && cid != ".."
            && !cid.contains(['/', '\\', '\0', ':'])
            && Path::new(cid).file_name().and_then(|v| v.to_str()) == Some(cid),
        "Недопустимый ID диалога."
    );
    Ok(())
}
fn required<'a>(d: &'a Value, key: &str) -> Result<&'a str> {
    d.get(key)
        .and_then(Value::as_str)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| anyhow!("Требуется {key}."))
}
fn parse_step_key_val(v: &Value) -> Result<i64> {
    if let Some(i) = v.as_i64() {
        return Ok(i);
    }
    let s = v
        .as_str()
        .context("Недопустимый номер шага")?
        .trim()
        .trim_start_matches('#');
    s.parse().context("Недопустимый номер шага")
}
fn parse_step_keys(d: &Value, batch: bool) -> Result<BTreeSet<i64>> {
    let mut out = BTreeSet::new();
    if batch {
        let arr = d["keys"]
            .as_array()
            .context("Не передан список шагов для удаления.")?;
        for item in arr {
            out.insert(parse_step_key_val(item)?);
        }
    } else {
        out.insert(key_idx(d)?);
    }
    ensure!(!out.is_empty(), "Не выбраны шаги для удаления.");
    Ok(out)
}
fn key_idx(d: &Value) -> Result<i64> {
    if let Some(i) = d["key"].as_i64() {
        return Ok(i);
    }
    required(d, "key")?
        .parse()
        .context("Недопустимый номер шага")
}
fn ro_meta(db: &Path) -> Result<Connection> {
    let con = Connection::open_with_flags(
        db,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    con.busy_timeout(Duration::from_secs(5))?;
    Ok(con)
}
fn ro(db: &Path) -> Result<Connection> {
    let con = Connection::open_with_flags(
        db,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    con.busy_timeout(Duration::from_secs(30))?;
    let _ = con.execute_batch(
        "PRAGMA temp_store = MEMORY; PRAGMA cache_size = -32000; PRAGMA mmap_size = 268435456;",
    );
    Ok(con)
}
fn rw(db: &Path) -> Result<Connection> {
    let con = Connection::open_with_flags(
        db,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    con.busy_timeout(Duration::from_secs(30))?;
    Ok(con)
}
fn db_probe_with_timeout(db: &Path, timeout: Duration) -> Result<()> {
    if !db.is_file() {
        return Ok(());
    }
    let con = Connection::open_with_flags(
        db,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    con.busy_timeout(timeout)?;
    con.execute_batch("BEGIN IMMEDIATE; ROLLBACK;")?;
    Ok(())
}
fn db_probe(db: &Path) -> Result<()> {
    db_probe_with_timeout(db, Duration::from_millis(120))
}
fn wal_checkpoint_passive(con: &Connection) {
    let _ = con.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");
}
fn wal_checkpoint_truncate(db: &Path) {
    if !db.is_file() {
        return;
    }
    if let Ok(con) = Connection::open_with_flags(
        db,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) {
        let _ = con.busy_timeout(Duration::from_millis(1500));
        let _ = con.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
    }
}
fn remove_from_summaries_proto(proto_path: &Path, cid: &str) -> Result<()> {
    if !proto_path.is_file() {
        return Ok(());
    }
    let data = fs::read(proto_path)?;
    let fields = pbwire::try_parse_fields(&data)?;
    let mut out = Vec::with_capacity(data.len());
    let mut removed = false;
    for f in fields {
        if f.number == 1
            && f.wire_type == 2
            && bytes_at(f.bytes().unwrap_or_default(), &[1]).as_deref() == Some(cid.as_bytes())
        {
            removed = true;
            continue;
        }
        out.extend_from_slice(&f.raw);
    }
    if removed {
        atomic(proto_path, &out)?;
    }
    Ok(())
}
fn update_summaries_proto_counts(
    proto_path: &Path,
    cid: &str,
    step_count: u64,
    last_user: u64,
) -> Result<()> {
    if !proto_path.is_file() {
        return Ok(());
    }
    let data = fs::read(proto_path)?;
    let fields = pbwire::try_parse_fields(&data)?;
    let mut out = Vec::with_capacity(data.len());
    let mut changed = false;
    let updates = BTreeMap::from([(2, step_count), (16, last_user)]);
    for f in fields {
        if f.number == 1 && f.wire_type == 2 {
            let entry_bytes = f.bytes().unwrap_or_default();
            if bytes_at(entry_bytes, &[1]).as_deref() == Some(cid.as_bytes()) {
                let mut new_entry = Vec::with_capacity(entry_bytes.len());
                let mut patched_summary = false;
                for ef in pbwire::try_parse_fields(entry_bytes)? {
                    if ef.number == 2 && ef.wire_type == 2 {
                        let patched =
                            pbwire::patch_varints(ef.bytes().unwrap_or_default(), &updates);
                        new_entry.extend(encode_field(2, 2, &patched));
                        patched_summary = true;
                    } else {
                        new_entry.extend_from_slice(&ef.raw);
                    }
                }
                if patched_summary {
                    out.extend(encode_field(1, 2, &new_entry));
                    changed = true;
                    continue;
                }
            }
        }
        out.extend_from_slice(&f.raw);
    }
    if changed {
        atomic(proto_path, &out)?;
    }
    Ok(())
}
fn sql_bytes(v: &SqlValue) -> Vec<u8> {
    match v {
        SqlValue::Text(s) => s.as_bytes().to_vec(),
        SqlValue::Blob(b) => b.clone(),
        SqlValue::Null => Vec::new(),
        x => format!("{x:?}").into_bytes(),
    }
}
fn sql_text(v: &SqlValue) -> String {
    String::from_utf8_lossy(&sql_bytes(v)).into_owned()
}
fn sql_num(v: &SqlValue) -> i64 {
    match v {
        SqlValue::Integer(n) => *n,
        SqlValue::Real(n) => *n as i64,
        _ => sql_text(v)
            .parse::<f64>()
            .map(|v| v as i64)
            .unwrap_or(-1_000_000_000),
    }
}
fn body_like(source: &SqlValue, bytes: Vec<u8>) -> SqlValue {
    if matches!(source, SqlValue::Blob(_)) {
        SqlValue::Blob(bytes)
    } else {
        SqlValue::Text(String::from_utf8_lossy(&bytes).into_owned())
    }
}
fn file_list(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .collect();
    out.sort();
    out
}
fn size(path: &Path) -> u64 {
    if path.is_file() {
        return fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    }
    walkdir::WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}
#[cfg(windows)]
fn is_win_sharing_or_access_error(err: &anyhow::Error) -> bool {
    err.chain().any(|cause| {
        cause
            .downcast_ref::<std::io::Error>()
            .is_some_and(|ioe| matches!(ioe.raw_os_error(), Some(5 | 32 | 33 | 145)))
    })
}
fn atomic(path: &Path, data: &[u8]) -> Result<()> {
    match crate::storage::atomic_write(path, data) {
        Ok(()) => Ok(()),
        #[cfg(windows)]
        Err(err) if is_win_sharing_or_access_error(&err) => {
            let mut last_err = err;
            for _ in 0..3 {
                std::thread::sleep(Duration::from_millis(40));
                match crate::storage::atomic_write(path, data) {
                    Ok(()) => return Ok(()),
                    Err(e) if is_win_sharing_or_access_error(&e) => last_err = e,
                    Err(e) => return Err(e),
                }
            }
            if path.is_file() {
                let mut f = fs::OpenOptions::new()
                    .write(true)
                    .truncate(true)
                    .open(path)?;
                f.write_all(data)?;
                f.sync_all()?;
                return Ok(());
            }
            Err(last_err)
        }
        Err(err) => Err(err),
    }
}
fn remove_file_retry(path: &Path) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    #[cfg(windows)]
    {
        let mut last_err = None;
        for attempt in 0..8 {
            match fs::remove_file(path) {
                Ok(()) => return Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33)) && attempt < 7 => {
                    last_err = Some(e);
                    std::thread::sleep(Duration::from_millis(60));
                }
                Err(e) => return Err(e.into()),
            }
        }
        if let Some(e) = last_err {
            return Err(e.into());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}
fn remove_dir_all_retry(path: &Path) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    #[cfg(windows)]
    {
        let mut last_err = None;
        for attempt in 0..8 {
            match fs::remove_dir_all(path) {
                Ok(()) => return Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33 | 145)) && attempt < 7 => {
                    last_err = Some(e);
                    std::thread::sleep(Duration::from_millis(60));
                }
                Err(e) => return Err(e.into()),
            }
        }
        if let Some(e) = last_err {
            return Err(e.into());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        match fs::remove_dir_all(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}
fn sync_tree_safe(src: &Path, dst: &Path) -> Result<()> {
    if !src.exists() {
        return Ok(());
    }
    if !dst.exists() || remove_dir_all_retry(dst).is_ok() {
        return copy_tree(src, dst);
    }
    let mut expected = BTreeSet::new();
    for e in walkdir::WalkDir::new(src).follow_links(false) {
        let e = e?;
        let rel = e.path().strip_prefix(src)?.to_path_buf();
        if e.file_type().is_symlink() {
            bail!(
                "Символические ссылки в данных диалога не копируются: {}",
                e.path().display()
            );
        }
        if e.file_type().is_dir() {
            expected.insert(rel.clone());
            fs::create_dir_all(dst.join(&rel))?;
        } else if e.file_type().is_file()
            && e.path().extension().and_then(|s| s.to_str()) != Some("tmp")
        {
            expected.insert(rel.clone());
            let target = dst.join(&rel);
            let bytes = fs::read(e.path())?;
            atomic(&target, &bytes)?;
            let _ = preserve_times(e.path(), &target);
        }
    }
    for e in walkdir::WalkDir::new(dst)
        .follow_links(false)
        .contents_first(true)
        .into_iter()
        .filter_map(Result::ok)
    {
        let Ok(rel) = e.path().strip_prefix(dst) else {
            continue;
        };
        if rel.as_os_str().is_empty() || expected.contains(rel) {
            continue;
        }
        if e.file_type().is_dir() {
            let _ = fs::remove_dir(e.path());
        } else {
            let _ = remove_file_retry(e.path());
        }
    }
    Ok(())
}
fn preserve_times(src: &Path, dst: &Path) -> Result<()> {
    let meta = fs::metadata(src)?;
    let mut times = FileTimes::new();
    if let Ok(t) = meta.modified() {
        times = times.set_modified(t);
    }
    if let Ok(t) = meta.accessed() {
        times = times.set_accessed(t);
    }
    File::options().write(true).open(dst)?.set_times(times)?;
    Ok(())
}
fn copy_tree(src: &Path, dst: &Path) -> Result<()> {
    if !src.exists() {
        return Ok(());
    }
    for e in walkdir::WalkDir::new(src).follow_links(false) {
        let e = e?;
        let rel = e.path().strip_prefix(src)?;
        if e.file_type().is_symlink() {
            bail!(
                "Символические ссылки в данных диалога не копируются: {}",
                e.path().display()
            );
        }
        if e.file_type().is_dir() {
            fs::create_dir_all(dst.join(rel))?;
        } else if e.file_type().is_file()
            && e.path().extension().and_then(|s| s.to_str()) != Some("tmp")
        {
            let target = dst.join(rel);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(e.path(), &target)?;
            preserve_times(e.path(), &target)?;
        }
    }
    Ok(())
}
fn copy_db(src: &Path, dst: &Path) -> Result<()> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    let src_con = ro(src)?;
    let mut temp = tempfile::NamedTempFile::new_in(dst.parent().unwrap())?;
    {
        let mut dest = Connection::open(temp.path())?;
        let backup = rusqlite::backup::Backup::new(&src_con, &mut dest)?;
        backup.run_to_completion(2048, Duration::ZERO, None)?;
    }
    temp.flush()?;
    temp.as_file().sync_all()?;
    for suffix in ["-wal", "-shm"] {
        let p = PathBuf::from(format!("{}{suffix}", dst.display()));
        if p.exists() {
            fs::remove_file(p)?;
        }
    }
    temp.persist(dst).map_err(|e| e.error)?;
    preserve_times(src, dst)?;
    Ok(())
}
fn restore_db_safe(src: &Path, dst: &Path) -> Result<()> {
    if !dst.is_file() {
        copy_db(src, dst)?;
        if let Ok(con) = rw(dst) {
            let _ = con.execute_batch("PRAGMA journal_mode=WAL;");
        }
        return Ok(());
    }
    let src_con = ro(src)?;
    let mut dst_con = rw(dst)?;
    {
        let backup = rusqlite::backup::Backup::new(&src_con, &mut dst_con)?;
        backup.run_to_completion(128, Duration::from_millis(5), None)?;
    }
    let check: String = dst_con.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
    ensure!(check == "ok", "quick_check после восстановления: {check}");
    wal_checkpoint_passive(&dst_con);
    Ok(())
}
fn visit_jsonl_values_filtered(
    path: &Path,
    mut prefilter: impl FnMut(&[u8]) -> bool,
    mut f: impl FnMut(Value) -> bool,
) {
    let Ok(file) = File::open(path) else {
        return;
    };
    let cap = file
        .metadata()
        .map(|m| (m.len() as usize).clamp(8192, 512 * 1024))
        .unwrap_or(64 * 1024);
    let mut reader = BufReader::with_capacity(cap, file);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        let Ok(n) = reader.read_until(b'\n', &mut buf) else {
            break;
        };
        if n == 0 {
            break;
        }
        let mut slice = buf.as_slice();
        while slice.first().is_some_and(u8::is_ascii_whitespace) {
            slice = &slice[1..];
        }
        while slice.last().is_some_and(u8::is_ascii_whitespace) {
            slice = &slice[..slice.len() - 1];
        }
        if slice.is_empty() || !prefilter(slice) {
            continue;
        }
        if let Ok(v) = serde_json::from_slice::<Value>(slice) {
            if !f(v) {
                break;
            }
        }
    }
}
fn visit_jsonl_values(path: &Path, f: impl FnMut(Value) -> bool) {
    visit_jsonl_values_filtered(path, |_| true, f);
}
fn read_values(path: &Path) -> Vec<Value> {
    let mut out = Vec::new();
    visit_jsonl_values(path, |v| {
        out.push(v);
        true
    });
    out
}
fn read_value(path: &Path) -> Value {
    fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(json!({}))
}
fn stat_signature(path: &Path) -> (u128, u64) {
    fs::metadata(path)
        .map(|m| {
            (
                m.modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_nanos())
                    .unwrap_or(0),
                m.len(),
            )
        })
        .unwrap_or((0, 0))
}
fn local_time(ts: f64) -> String {
    DateTime::from_timestamp(ts as i64, 0)
        .map(|d| d.with_timezone(&Local).format("%d.%m.%Y %H:%M").to_string())
        .unwrap_or_default()
}
fn kind_str(s: &str) -> &'static str {
    match s {
        "USER_INPUT" => "user",
        "PLANNER_RESPONSE" => "assistant",
        "GENERIC" => "tool",
        "CHECKPOINT" => "compact",
        "SYSTEM_MESSAGE" => "system",
        "ERROR" | "ERROR_MESSAGE" => "error",
        _ => "other",
    }
}
fn kind(t: &Value) -> &'static str {
    match t.as_str() {
        Some(s) => kind_str(s),
        None => kind_num(num(t)),
    }
}
struct ProbeStepIndex(i64);
impl<'de> serde::Deserialize<'de> for ProbeStepIndex {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = ProbeStepIndex;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("step_index")
            }
            fn visit_i64<E: serde::de::Error>(self, v: i64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeStepIndex(v))
            }
            fn visit_u64<E: serde::de::Error>(self, v: u64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeStepIndex(i64::try_from(v).unwrap_or(-1_000_000_000)))
            }
            fn visit_f64<E: serde::de::Error>(self, v: f64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeStepIndex(v as i64))
            }
            fn visit_str<E: serde::de::Error>(
                self,
                v: &str,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ProbeStepIndex(v.parse().unwrap_or(-1_000_000_000)))
            }
            fn visit_unit<E: serde::de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(ProbeStepIndex(-1_000_000_000))
            }
            fn visit_none<E: serde::de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(ProbeStepIndex(-1_000_000_000))
            }
            fn visit_bool<E: serde::de::Error>(
                self,
                _: bool,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ProbeStepIndex(-1_000_000_000))
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
                Ok(ProbeStepIndex(-1_000_000_000))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                while map
                    .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
                    .is_some()
                {}
                Ok(ProbeStepIndex(-1_000_000_000))
            }
        }
        d.deserialize_any(V)
    }
}
struct ProbeKind(&'static str);
impl<'de> serde::Deserialize<'de> for ProbeKind {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = ProbeKind;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("type")
            }
            fn visit_str<E: serde::de::Error>(
                self,
                v: &str,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ProbeKind(kind_str(v)))
            }
            fn visit_i64<E: serde::de::Error>(self, v: i64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeKind(kind_num(v)))
            }
            fn visit_u64<E: serde::de::Error>(self, v: u64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeKind(kind_num(
                    i64::try_from(v).unwrap_or(-1_000_000_000),
                )))
            }
            fn visit_f64<E: serde::de::Error>(self, v: f64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeKind(kind_num(v as i64)))
            }
            fn visit_unit<E: serde::de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(ProbeKind("other"))
            }
            fn visit_none<E: serde::de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(ProbeKind("other"))
            }
            fn visit_bool<E: serde::de::Error>(
                self,
                _: bool,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ProbeKind("other"))
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
                Ok(ProbeKind("other"))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                while map
                    .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
                    .is_some()
                {}
                Ok(ProbeKind("other"))
            }
        }
        d.deserialize_any(V)
    }
}
struct ProbeNonEmpty<'a>(bool, PhantomData<&'a ()>);
impl<'de: 'a, 'a> serde::Deserialize<'de> for ProbeNonEmpty<'a> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct V<'a>(PhantomData<&'a ()>);
        impl<'de: 'a, 'a> serde::de::Visitor<'de> for V<'a> {
            type Value = ProbeNonEmpty<'a>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("text")
            }
            fn visit_borrowed_str<E: serde::de::Error>(
                self,
                v: &'de str,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ProbeNonEmpty(!v.trim().is_empty(), PhantomData))
            }
            fn visit_str<E: serde::de::Error>(
                self,
                v: &str,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ProbeNonEmpty(!v.trim().is_empty(), PhantomData))
            }
            fn visit_unit<E: serde::de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(ProbeNonEmpty(false, PhantomData))
            }
            fn visit_none<E: serde::de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(ProbeNonEmpty(false, PhantomData))
            }
            fn visit_bool<E: serde::de::Error>(
                self,
                _: bool,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ProbeNonEmpty(false, PhantomData))
            }
            fn visit_i64<E: serde::de::Error>(self, _: i64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeNonEmpty(false, PhantomData))
            }
            fn visit_u64<E: serde::de::Error>(self, _: u64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeNonEmpty(false, PhantomData))
            }
            fn visit_f64<E: serde::de::Error>(self, _: f64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeNonEmpty(false, PhantomData))
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
                Ok(ProbeNonEmpty(false, PhantomData))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                while map
                    .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
                    .is_some()
                {}
                Ok(ProbeNonEmpty(false, PhantomData))
            }
        }
        d.deserialize_any(V(PhantomData))
    }
}
struct ProbeToolName(bool);
impl<'de> serde::Deserialize<'de> for ProbeToolName {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = ProbeToolName;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("tool name")
            }
            fn visit_str<E: serde::de::Error>(
                self,
                v: &str,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ProbeToolName(!v.is_empty()))
            }
            fn visit_unit<E: serde::de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(ProbeToolName(false))
            }
            fn visit_none<E: serde::de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(ProbeToolName(false))
            }
            fn visit_bool<E: serde::de::Error>(
                self,
                _: bool,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ProbeToolName(false))
            }
            fn visit_i64<E: serde::de::Error>(self, _: i64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeToolName(false))
            }
            fn visit_u64<E: serde::de::Error>(self, _: u64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeToolName(false))
            }
            fn visit_f64<E: serde::de::Error>(self, _: f64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeToolName(false))
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
                Ok(ProbeToolName(false))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                while map
                    .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
                    .is_some()
                {}
                Ok(ProbeToolName(false))
            }
        }
        d.deserialize_any(V)
    }
}
struct ProbeToolEntry(bool);
impl<'de> serde::Deserialize<'de> for ProbeToolEntry {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = ProbeToolEntry;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("tool entry")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                let mut has = false;
                while let Some(k) = map.next_key::<Cow<'de, str>>()? {
                    if k == "name" {
                        let name: ProbeToolName = map.next_value()?;
                        has = name.0;
                    } else {
                        let _ = map.next_value::<serde::de::IgnoredAny>()?;
                    }
                }
                Ok(ProbeToolEntry(has))
            }
            fn visit_str<E: serde::de::Error>(
                self,
                _: &str,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ProbeToolEntry(false))
            }
            fn visit_unit<E: serde::de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(ProbeToolEntry(false))
            }
            fn visit_none<E: serde::de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(ProbeToolEntry(false))
            }
            fn visit_bool<E: serde::de::Error>(
                self,
                _: bool,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ProbeToolEntry(false))
            }
            fn visit_i64<E: serde::de::Error>(self, _: i64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeToolEntry(false))
            }
            fn visit_u64<E: serde::de::Error>(self, _: u64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeToolEntry(false))
            }
            fn visit_f64<E: serde::de::Error>(self, _: f64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeToolEntry(false))
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
                Ok(ProbeToolEntry(false))
            }
        }
        d.deserialize_any(V)
    }
}
struct ProbeHasTools(bool);
impl<'de> serde::Deserialize<'de> for ProbeHasTools {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = ProbeHasTools;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("tool_calls")
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                let mut has = false;
                while let Some(item) = seq.next_element::<ProbeToolEntry>()? {
                    if item.0 {
                        has = true;
                    }
                }
                Ok(ProbeHasTools(has))
            }
            fn visit_str<E: serde::de::Error>(
                self,
                _: &str,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ProbeHasTools(false))
            }
            fn visit_unit<E: serde::de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(ProbeHasTools(false))
            }
            fn visit_none<E: serde::de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(ProbeHasTools(false))
            }
            fn visit_bool<E: serde::de::Error>(
                self,
                _: bool,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ProbeHasTools(false))
            }
            fn visit_i64<E: serde::de::Error>(self, _: i64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeHasTools(false))
            }
            fn visit_u64<E: serde::de::Error>(self, _: u64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeHasTools(false))
            }
            fn visit_f64<E: serde::de::Error>(self, _: f64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeHasTools(false))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                while map
                    .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
                    .is_some()
                {}
                Ok(ProbeHasTools(false))
            }
        }
        d.deserialize_any(V)
    }
}
struct ProbeTypeInfo<'a>(&'static str, Option<Cow<'a, str>>);
impl<'de: 'a, 'a> serde::Deserialize<'de> for ProbeTypeInfo<'a> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct V<'a>(PhantomData<&'a ()>);
        impl<'de: 'a, 'a> serde::de::Visitor<'de> for V<'a> {
            type Value = ProbeTypeInfo<'a>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("type")
            }
            fn visit_borrowed_str<E: serde::de::Error>(
                self,
                v: &'de str,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ProbeTypeInfo(kind_str(v), Some(Cow::Borrowed(v))))
            }
            fn visit_str<E: serde::de::Error>(
                self,
                v: &str,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ProbeTypeInfo(kind_str(v), Some(Cow::Owned(v.to_owned()))))
            }
            fn visit_i64<E: serde::de::Error>(self, v: i64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeTypeInfo(kind_num(v), None))
            }
            fn visit_u64<E: serde::de::Error>(self, v: u64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeTypeInfo(
                    kind_num(i64::try_from(v).unwrap_or(-1_000_000_000)),
                    None,
                ))
            }
            fn visit_f64<E: serde::de::Error>(self, v: f64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeTypeInfo(kind_num(v as i64), None))
            }
            fn visit_unit<E: serde::de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(ProbeTypeInfo("other", None))
            }
            fn visit_none<E: serde::de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(ProbeTypeInfo("other", None))
            }
            fn visit_bool<E: serde::de::Error>(
                self,
                _: bool,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ProbeTypeInfo("other", None))
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
                Ok(ProbeTypeInfo("other", None))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                while map
                    .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
                    .is_some()
                {}
                Ok(ProbeTypeInfo("other", None))
            }
        }
        d.deserialize_any(V(PhantomData))
    }
}
struct ProbeTextStats<'a>(usize, bool, PhantomData<&'a ()>);
impl<'de: 'a, 'a> serde::Deserialize<'de> for ProbeTextStats<'a> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct V<'a>(PhantomData<&'a ()>);
        impl<'de: 'a, 'a> serde::de::Visitor<'de> for V<'a> {
            type Value = ProbeTextStats<'a>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("text")
            }
            fn visit_borrowed_str<E: serde::de::Error>(
                self,
                v: &'de str,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ProbeTextStats(v.len(), !v.trim().is_empty(), PhantomData))
            }
            fn visit_str<E: serde::de::Error>(
                self,
                v: &str,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ProbeTextStats(v.len(), !v.trim().is_empty(), PhantomData))
            }
            fn visit_unit<E: serde::de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(ProbeTextStats(0, false, PhantomData))
            }
            fn visit_none<E: serde::de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(ProbeTextStats(0, false, PhantomData))
            }
            fn visit_bool<E: serde::de::Error>(
                self,
                _: bool,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ProbeTextStats(0, false, PhantomData))
            }
            fn visit_i64<E: serde::de::Error>(self, _: i64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeTextStats(0, false, PhantomData))
            }
            fn visit_u64<E: serde::de::Error>(self, _: u64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeTextStats(0, false, PhantomData))
            }
            fn visit_f64<E: serde::de::Error>(self, _: f64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeTextStats(0, false, PhantomData))
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
                Ok(ProbeTextStats(0, false, PhantomData))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                while map
                    .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
                    .is_some()
                {}
                Ok(ProbeTextStats(0, false, PhantomData))
            }
        }
        d.deserialize_any(V(PhantomData))
    }
}
struct ProbeTrimmedLen<'a>(usize, PhantomData<&'a ()>);
impl<'de: 'a, 'a> serde::Deserialize<'de> for ProbeTrimmedLen<'a> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct V<'a>(PhantomData<&'a ()>);
        impl<'de: 'a, 'a> serde::de::Visitor<'de> for V<'a> {
            type Value = ProbeTrimmedLen<'a>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("thinking")
            }
            fn visit_borrowed_str<E: serde::de::Error>(
                self,
                v: &'de str,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ProbeTrimmedLen(v.trim().len(), PhantomData))
            }
            fn visit_str<E: serde::de::Error>(
                self,
                v: &str,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ProbeTrimmedLen(v.trim().len(), PhantomData))
            }
            fn visit_unit<E: serde::de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(ProbeTrimmedLen(0, PhantomData))
            }
            fn visit_none<E: serde::de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(ProbeTrimmedLen(0, PhantomData))
            }
            fn visit_bool<E: serde::de::Error>(
                self,
                _: bool,
            ) -> std::result::Result<Self::Value, E> {
                Ok(ProbeTrimmedLen(0, PhantomData))
            }
            fn visit_i64<E: serde::de::Error>(self, _: i64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeTrimmedLen(0, PhantomData))
            }
            fn visit_u64<E: serde::de::Error>(self, _: u64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeTrimmedLen(0, PhantomData))
            }
            fn visit_f64<E: serde::de::Error>(self, _: f64) -> std::result::Result<Self::Value, E> {
                Ok(ProbeTrimmedLen(0, PhantomData))
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
                Ok(ProbeTrimmedLen(0, PhantomData))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                while map
                    .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
                    .is_some()
                {}
                Ok(ProbeTrimmedLen(0, PhantomData))
            }
        }
        d.deserialize_any(V(PhantomData))
    }
}
#[derive(serde::Deserialize)]
struct AgSizeProbe<'a> {
    #[serde(default)]
    step_index: Option<ProbeStepIndex>,
    #[serde(rename = "type", default, borrow)]
    step_type: Option<ProbeTypeInfo<'a>>,
    #[serde(default, borrow)]
    content: Option<ProbeTextStats<'a>>,
    #[serde(default, borrow)]
    thinking: Option<ProbeTrimmedLen<'a>>,
    #[serde(default)]
    tool_calls: Option<ProbeHasTools>,
}
#[derive(serde::Deserialize)]
struct AgIdxProbe<'a> {
    #[serde(default)]
    step_index: Option<ProbeStepIndex>,
    #[serde(rename = "type", default)]
    step_type: Option<ProbeKind>,
    #[serde(default, borrow)]
    content: Option<ProbeNonEmpty<'a>>,
    #[serde(default, borrow)]
    thinking: Option<ProbeNonEmpty<'a>>,
    #[serde(default)]
    tool_calls: Option<ProbeHasTools>,
}
fn scan_history_index(path: &Path) -> (Vec<AgLineIdx>, usize) {
    let Ok(file) = File::open(path) else {
        return (Vec::new(), 0);
    };
    let cap = file
        .metadata()
        .map(|m| (m.len() as usize).clamp(8192, 512 * 1024))
        .unwrap_or(64 * 1024);
    let mut reader = BufReader::with_capacity(cap, file);
    let mut buf = Vec::new();
    let mut rows = Vec::new();
    let mut turns = 0usize;
    let mut offset = 0u64;
    let mut line_idx = 0usize;
    loop {
        buf.clear();
        let Ok(n) = reader.read_until(b'\n', &mut buf) else {
            break;
        };
        if n == 0 {
            break;
        }
        let line_offset = offset;
        offset += n as u64;
        let mut lead = 0usize;
        while lead < buf.len() && buf[lead].is_ascii_whitespace() {
            lead += 1;
        }
        let mut end = buf.len();
        while end > lead && buf[end - 1].is_ascii_whitespace() {
            end -= 1;
        }
        if lead == end {
            continue;
        }
        let slice = &buf[lead..end];
        let Ok(len) = u32::try_from(slice.len()) else {
            continue;
        };
        if let Ok(probe) = serde_json::from_slice::<AgIdxProbe<'_>>(slice) {
            let orig_kind = probe.step_type.map(|t| t.0).unwrap_or("other");
            let is_user = orig_kind == "user";
            if line_idx == 0 || is_user {
                turns += 1;
            }
            line_idx += 1;
            let content_nonempty = probe.content.is_some_and(|c| c.0);
            let thinking_nonempty = probe.thinking.is_some_and(|t| t.0);
            let has_tools = probe.tool_calls.is_some_and(|t| t.0);
            let tool_only = orig_kind == "assistant" && !content_nonempty && has_tools;
            let thinking_only =
                orig_kind == "assistant" && !content_nonempty && !has_tools && thinking_nonempty;
            let entry_kind = if tool_only || thinking_only || orig_kind == "tool" {
                "tool"
            } else {
                orig_kind
            };
            let is_dialogue = matches!(entry_kind, "user" | "assistant");
            let is_dialogue_nonempty = is_dialogue && content_nonempty;
            rows.push(AgLineIdx {
                offset: line_offset + lead as u64,
                len,
                step_index: probe.step_index.map(|s| s.0).unwrap_or(-1_000_000_000),
                is_dialogue,
                is_dialogue_nonempty,
            });
        }
    }
    (rows, turns)
}
fn kind_num(t: i64) -> &'static str {
    match t {
        14 => "user",
        15 => "assistant",
        132 => "tool",
        23 => "compact",
        101 => "system",
        17 => "error",
        _ => "other",
    }
}
fn step_name(t: i64) -> &'static str {
    match t {
        14 => "USER_INPUT",
        15 => "PLANNER_RESPONSE",
        132 => "GENERIC",
        23 => "CHECKPOINT",
        101 => "SYSTEM_MESSAGE",
        17 => "ERROR_MESSAGE",
        _ => "OTHER",
    }
}
fn service_spec(t: i64) -> Option<(&'static str, Vec<Vec<u32>>)> {
    match t {
        101 => Some(("Системное сообщение", vec![vec![114, 1]])),
        23 => Some(("Компакция (сводка)", vec![vec![30, 5]])),
        17 => Some(("Сообщение об ошибке", vec![vec![24, 3, 2], vec![24, 3, 1]])),
        132 => Some(("Вывод инструмента", vec![vec![140, 2, 1]])),
        _ => None,
    }
}
fn service_text(t: i64, p: &[u8]) -> Option<(Vec<u32>, String)> {
    service_spec(t).and_then(|(_, paths)| {
        paths
            .into_iter()
            .find_map(|path| string_at(p, &path).map(|s| (path, s)))
    })
}
fn extract_request(s: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?s)<USER_REQUEST>(.*?)</USER_REQUEST>").unwrap())
        .captures(s)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().trim().to_owned())
        .unwrap_or_else(|| s.trim().to_owned())
}
fn clean_user(s: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    if s.contains("<USER_REQUEST>") {
        return extract_request(s);
    }
    let cleaned = RE
        .get_or_init(|| {
            Regex::new(r"(?s)<ADDITIONAL_METADATA>.*?</ADDITIONAL_METADATA>\s*").unwrap()
        })
        .replace_all(s, "")
        .trim()
        .to_owned();
    if cleaned.is_empty() {
        s.to_owned()
    } else {
        cleaned
    }
}
fn tool_names(e: &Value) -> Vec<String> {
    e["tool_calls"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| {
            c["name"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        })
        .collect()
}
fn unquote_json_str(s: &str) -> String {
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        serde_json::from_str::<String>(s).unwrap_or_else(|_| s.to_owned())
    } else {
        s.to_owned()
    }
}
fn format_tool_call(call: &Value, include_name: bool) -> String {
    let name = txt(call, "name");
    let args = call
        .get("args")
        .filter(|v| !v.is_null())
        .or_else(|| call.get("arguments").filter(|v| !v.is_null()));
    let body = match args {
        Some(Value::Object(map)) => {
            if let Some(cmd) = map
                .get("CommandLine")
                .or_else(|| map.get("command"))
                .and_then(Value::as_str)
                .map(unquote_json_str)
                .filter(|s| !s.trim().is_empty())
            {
                let summary = map
                    .get("toolSummary")
                    .and_then(Value::as_str)
                    .map(unquote_json_str)
                    .unwrap_or_default();
                let summary = summary.trim();
                if !summary.is_empty() {
                    format!("{summary}\n{cmd}")
                } else {
                    cmd
                }
            } else if map.is_empty() {
                String::new()
            } else {
                serde_json::to_string_pretty(map).unwrap_or_default()
            }
        }
        Some(Value::String(s)) => unquote_json_str(s),
        Some(v) => serde_json::to_string_pretty(v).unwrap_or_default(),
        None => String::new(),
    };
    if include_name && !name.is_empty() {
        if body.is_empty() {
            name.to_owned()
        } else {
            format!("[{name}]\n{body}")
        }
    } else if !body.is_empty() {
        body
    } else {
        name.to_owned()
    }
}
fn format_tool_calls(e: &Value, always_name: bool) -> String {
    let Some(calls) = e["tool_calls"].as_array() else {
        return String::new();
    };
    let include_name = always_name || calls.len() > 1;
    calls
        .iter()
        .map(|c| format_tool_call(c, include_name))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn line_has_step_index_pred(line: &[u8], mut pred: impl FnMut(i64) -> bool) -> bool {
    const KEY: &[u8] = b"\"step_index\"";
    let mut pos = 0;
    while pos + KEY.len() <= line.len() {
        let Some(rel) = line[pos..].windows(KEY.len()).position(|w| w == KEY) else {
            return false;
        };
        let mut cur = pos + rel + KEY.len();
        while cur < line.len() && line[cur].is_ascii_whitespace() {
            cur += 1;
        }
        if line.get(cur) != Some(&b':') {
            pos = cur;
            continue;
        }
        cur += 1;
        while cur < line.len() && line[cur].is_ascii_whitespace() {
            cur += 1;
        }
        let quoted = line.get(cur) == Some(&b'"');
        let num_start = if quoted { cur + 1 } else { cur };
        let mut num_end = num_start;
        if line.get(num_end) == Some(&b'-') {
            num_end += 1;
        }
        let digits_start = num_end;
        while num_end < line.len() && line[num_end].is_ascii_digit() {
            num_end += 1;
        }
        if num_end > digits_start {
            let after = if quoted {
                (line.get(num_end) == Some(&b'"')).then_some(num_end + 1)
            } else {
                Some(num_end)
            };
            if let Some(after) = after {
                if after >= line.len()
                    || matches!(line[after], b',' | b'}' | b' ' | b'\t' | b'\r' | b'\n')
                {
                    if let Ok(s) = std::str::from_utf8(&line[num_start..num_end]) {
                        if let Ok(val) = s.parse::<i64>() {
                            if pred(val) {
                                return true;
                            }
                        }
                    }
                }
            }
        }
        pos = cur;
    }
    false
}

fn line_has_step_index(line: &[u8], idx: i64) -> bool {
    line_has_step_index_pred(line, |cand| cand == idx)
}

fn split_transcript_chunks(src: &Path, chunks_dir: &Path) -> Result<()> {
    fs::create_dir_all(chunks_dir)?;
    let mut reader = File::open(src)?;
    let mut buf = vec![0u8; 102400];
    let mut existing_buf = Vec::new();
    let mut idx = 0usize;
    loop {
        let mut filled = 0usize;
        while filled < buf.len() {
            let n = std::io::Read::read(&mut reader, &mut buf[filled..])?;
            if n == 0 {
                break;
            }
            filled += n;
        }
        if filled == 0 {
            break;
        }
        let chunk_path = chunks_dir.join(format!("{idx:08}.jsonl"));
        let mut unchanged = false;
        if let Ok(mut ef) = File::open(&chunk_path) {
            if ef
                .metadata()
                .ok()
                .is_some_and(|m| m.is_file() && m.len() == filled as u64)
            {
                existing_buf.resize(filled, 0);
                if ef.read_exact(&mut existing_buf).is_ok()
                    && existing_buf.as_slice() == &buf[..filled]
                {
                    unchanged = true;
                }
            }
        }
        if !unchanged {
            fs::write(&chunk_path, &buf[..filled])?;
        }
        idx += 1;
        if filled < buf.len() {
            break;
        }
    }
    for p in file_list(chunks_dir) {
        if p.extension().and_then(|x| x.to_str()) != Some("jsonl") {
            continue;
        }
        let keep = p.file_stem().and_then(|s| s.to_str()).is_some_and(|stem| {
            stem.len() == 8
                && stem.bytes().all(|b| b.is_ascii_digit())
                && stem.parse::<usize>().ok().is_some_and(|n| n < idx)
        });
        if !keep {
            remove_file_retry(&p)?;
        }
    }
    Ok(())
}

fn raw_step_info(raw: &[u8]) -> Option<(i64, bool)> {
    let mut obj = crate::jsonl::RawObject::at(raw, 0)?;
    let mut step_index = -1_000_000_000i64;
    let mut is_user = false;
    while let Some((key, val)) = obj.next_field()? {
        if key == b"step_index" {
            if let Some((end, n)) = crate::jsonl::raw_u64(raw, val) {
                step_index = i64::try_from(n).ok()?;
                obj.set_pos(end);
                continue;
            }
            if raw.get(val) == Some(&b'-') {
                if let Some((end, n)) = crate::jsonl::raw_u64(raw, val + 1) {
                    step_index = i64::try_from(n).ok()?.checked_neg()?;
                    obj.set_pos(end);
                    continue;
                }
            }
            if let Some((end, bytes)) = crate::jsonl::raw_plain_str_with_end(raw, val) {
                let s = std::str::from_utf8(bytes).ok()?;
                step_index = s.parse::<i64>().ok()?;
                obj.set_pos(end);
                continue;
            }
            return None;
        }
        if key == b"type" {
            if let Some((end, bytes)) = crate::jsonl::raw_plain_str_with_end(raw, val) {
                is_user = bytes == b"USER_INPUT";
                obj.set_pos(end);
                continue;
            }
            return None;
        }
        obj.skip(val)?;
    }
    Some((step_index, is_user))
}

fn rewrite_transcript_streaming(
    src: &Path,
    chunks_dir: &Path,
    always_write: bool,
    mut transform: impl FnMut(&[u8]) -> Result<(Option<Vec<u8>>, bool)>,
) -> Result<bool> {
    let parent = src.parent().unwrap_or_else(|| Path::new("."));
    let parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    fs::create_dir_all(parent)?;
    #[cfg(windows)]
    let tmp_parent = parent
        .canonicalize()
        .unwrap_or_else(|_| parent.to_path_buf());
    #[cfg(not(windows))]
    let tmp_parent = parent.to_path_buf();
    let reader_file = File::open(src)?;
    let reader_cap = reader_file
        .metadata()
        .map(|m| (m.len() as usize).clamp(8192, 512 * 1024))
        .unwrap_or(64 * 1024);
    let mut reader = BufReader::with_capacity(reader_cap, reader_file);
    let mut tmp = tempfile::NamedTempFile::new_in(&tmp_parent)?;
    if let Ok(meta) = fs::metadata(src) {
        if meta.is_file() {
            let _ = tmp.as_file().set_permissions(meta.permissions());
        }
    }
    let mut writer = std::io::BufWriter::with_capacity(256 * 1024, &mut tmp);
    let mut buf = Vec::new();
    let mut any_changed = false;
    loop {
        buf.clear();
        let n = reader.read_until(b'\n', &mut buf)?;
        if n == 0 {
            break;
        }
        let mut slice = buf.as_slice();
        while slice.last().is_some_and(|b| matches!(*b, b'\r' | b'\n')) {
            slice = &slice[..slice.len() - 1];
        }
        if slice.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let (out_opt, changed) = transform(slice)?;
        if changed {
            any_changed = true;
        }
        if let Some(out_line) = out_opt {
            writer.write_all(&out_line)?;
            writer.write_all(b"\n")?;
        }
    }
    if !always_write && !any_changed {
        return Ok(false);
    }
    writer.flush()?;
    drop(writer);
    tmp.as_file().sync_all()?;
    drop(reader);
    #[cfg(windows)]
    let dest = tmp_parent.join(src.file_name().unwrap_or_default());
    #[cfg(not(windows))]
    let dest = src.to_path_buf();
    #[cfg(not(windows))]
    {
        tmp.persist(&dest).map_err(|pe| pe.error)?;
    }
    #[cfg(windows)]
    {
        let mut pending = Some(tmp);
        for attempt in 0..4 {
            let cur = pending.take().expect("tempfile present");
            match cur.persist(&dest) {
                Ok(_) => break,
                Err(pe) => {
                    let retryable = pe.error.kind() == std::io::ErrorKind::PermissionDenied
                        || matches!(pe.error.raw_os_error(), Some(5 | 32 | 33 | 145));
                    if !retryable {
                        return Err(pe.error.into());
                    }
                    if attempt < 3 {
                        pending = Some(pe.file);
                        std::thread::sleep(Duration::from_millis(40));
                        continue;
                    }
                    if !dest.is_file() {
                        return Err(pe.error.into());
                    }
                    pending = Some(pe.file);
                    break;
                }
            }
        }
        if let Some(mut fallback_tmp) = pending {
            fallback_tmp.as_file_mut().seek(SeekFrom::Start(0))?;
            let mut out = fs::OpenOptions::new()
                .write(true)
                .truncate(true)
                .open(&dest)?;
            std::io::copy(fallback_tmp.as_file_mut(), &mut out)?;
            out.sync_all()?;
        }
    }
    split_transcript_chunks(&dest, chunks_dir)?;
    Ok(any_changed)
}

fn collect_protected_refs_from_str(text: &str, out: &mut BTreeSet<i64>) {
    static STEP_RE: OnceLock<Regex> = OnceLock::new();
    static TASK_RE: OnceLock<Regex> = OnceLock::new();
    let step = STEP_RE.get_or_init(|| Regex::new(r"steps/(\d+)/output\.txt").unwrap());
    let task = TASK_RE.get_or_init(|| Regex::new(r"task-(\d+)\.log").unwrap());
    for re in [step, task] {
        for c in re.captures_iter(text) {
            if let Ok(n) = c[1].parse() {
                out.insert(n);
            }
        }
    }
}

fn collect_protected_refs_from_value(v: &Value, out: &mut BTreeSet<i64>) {
    if let Some(c) = v.get("content").and_then(Value::as_str) {
        collect_protected_refs_from_str(c, out);
    }
    if let Some(tc) = v.get("tool_calls") {
        let s = tc.to_string();
        collect_protected_refs_from_str(&s, out);
    }
}

fn leak_fragment(text: &str) -> Option<String> {
    if text.chars().count() > 120 {
        Some(
            text.chars()
                .skip(40)
                .take(80)
                .collect::<String>()
                .replace('\n', " "),
        )
    } else {
        None
    }
}

impl AntigravityProvider {
    pub fn new(paths: ProviderPaths) -> Self {
        Self {
            paths,
            turns_cache: Mutex::new(HashMap::new()),
            turns_build_locks: Mutex::new(HashMap::new()),
            cache_tick: AtomicU64::new(0),
            count_cache: Mutex::new(BTreeMap::new()),
            live_unlocked: Mutex::new(BTreeSet::new()),
            auto_restart_hub: AtomicBool::new(false),
        }
    }
    fn invalidate(&self, cid: Option<&str>) {
        let mut turns = self.turns_cache.lock().unwrap_or_else(|e| e.into_inner());
        let mut counts = self.count_cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(cid) = cid {
            turns.remove(cid);
            counts.remove(cid);
        } else {
            turns.clear();
            counts.clear();
        }
    }
    fn conv_dir(&self) -> PathBuf {
        self.paths.root.join("conversations")
    }
    fn db(&self, cid: &str) -> PathBuf {
        self.conv_dir().join(format!("{cid}.db"))
    }
    fn summaries(&self) -> PathBuf {
        self.paths.root.join("conversation_summaries.db")
    }
    fn brain(&self, cid: &str) -> PathBuf {
        self.paths
            .root
            .join("brain")
            .join(cid)
            .join(".system_generated")
    }
    fn annotation(&self, cid: &str) -> PathBuf {
        self.paths
            .root
            .join("annotations")
            .join(format!("{cid}.pbtxt"))
    }
    fn summaries_proto_path(&self) -> PathBuf {
        self.paths.root.join(if self.paths.id == "antigravity_cli" {
            "jetbox_summaries_proto.pb"
        } else {
            "agyhub_summaries_proto.pb"
        })
    }
    fn chapter_title_path(&self, cid: &str) -> PathBuf {
        self.paths
            .root
            .join("chapter_titles")
            .join(format!("{cid}.pb"))
    }
    fn test_mode(&self) -> bool {
        std::env::var("ANTIGRAVITY_WEB_TEST").as_deref() == Ok("1")
            && self
                .paths
                .root
                .to_string_lossy()
                .to_lowercase()
                .contains("sandbox")
    }
    fn running(&self) -> Vec<String> {
        crate::process::snapshot()
            .remove(&self.paths.id)
            .unwrap_or_default()
    }
    fn label(&self, k: &str) -> String {
        match k {
            "user" => "Вы",
            "assistant" => &self.paths.name,
            "tool" => "Инструмент",
            "compact" => "Компакция",
            "system" => "Система",
            "error" => "Ошибка",
            _ => "Прочее",
        }
        .to_owned()
    }
    fn history_path(&self, cid: &str) -> PathBuf {
        let logs = self.brain(cid).join("logs");
        let full = logs.join("transcript_full.jsonl");
        if full.is_file() {
            full
        } else {
            logs.join("transcript.jsonl")
        }
    }
    pub fn read_history(&self, cid: &str) -> Vec<Value> {
        read_values(&self.history_path(cid))
    }
    fn find_history_step(&self, cid: &str, idx: i64) -> Option<Value> {
        let path = self.history_path(cid);
        let Ok(file) = File::open(&path) else {
            return None;
        };
        let cap = file
            .metadata()
            .map(|m| (m.len() as usize).clamp(8192, 512 * 1024))
            .unwrap_or(64 * 1024);
        let mut reader = BufReader::with_capacity(cap, file);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            let Ok(n) = reader.read_until(b'\n', &mut buf) else {
                break;
            };
            if n == 0 {
                break;
            }
            if !line_has_step_index(&buf, idx) {
                continue;
            }
            let mut slice = buf.as_slice();
            while slice.first().is_some_and(u8::is_ascii_whitespace) {
                slice = &slice[1..];
            }
            while slice.last().is_some_and(u8::is_ascii_whitespace) {
                slice = &slice[..slice.len() - 1];
            }
            if slice.is_empty() {
                continue;
            }
            if let Ok(v) = serde_json::from_slice::<Value>(slice) {
                if num(&v["step_index"]) == idx {
                    return Some(v);
                }
            }
        }
        None
    }
    fn presence_guard(&self, cid: &str) -> Result<Option<File>> {
        safe_id(cid)?;
        let p = self.paths.root.join("presence").join(format!("{cid}.lock"));
        if !p.is_file() {
            return Ok(None);
        }
        #[cfg(windows)]
        let file = match fs::OpenOptions::new().read(true).write(true).open(&p) {
            Ok(f) => f,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(err) if matches!(err.raw_os_error(), Some(32 | 33)) => {
                bail!("presence lock активен ({err})");
            }
            Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => {
                match File::open(&p) {
                    Ok(f) => f,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                    Err(e) => bail!("presence lock активен ({e})"),
                }
            }
            Err(err) => return Err(err.into()),
        };
        #[cfg(not(windows))]
        let file = match File::open(&p) {
            Ok(f) => f,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(err.into()),
        };
        file.try_lock().context("presence lock активен")?;
        Ok(Some(file))
    }
    fn is_live_unlocked(&self, cid: &str) -> bool {
        self.live_unlocked
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(cid)
    }
    fn is_auto_restart_hub(&self) -> bool {
        self.auto_restart_hub.load(Ordering::Relaxed)
    }
    fn is_effective_live_unlocked(&self, cid: &str) -> bool {
        self.is_auto_restart_hub() || self.is_live_unlocked(cid)
    }
    fn is_isolated_root(&self) -> bool {
        if self.test_mode() || std::env::var_os("K1TTY_TEST_ROOT").is_some() {
            return true;
        }
        let tmp = std::env::temp_dir();
        if self.paths.root.starts_with(&tmp) {
            return true;
        }
        if let (Ok(root_canon), Ok(tmp_canon)) =
            (self.paths.root.canonicalize(), tmp.canonicalize())
        {
            if root_canon.starts_with(&tmp_canon) {
                return true;
            }
        }
        false
    }
    fn is_presence_locked(&self, cid: &str) -> bool {
        self.presence_guard(cid).is_err()
    }
    fn presence_guard_for_write(&self, cid: &str) -> Result<(Option<File>, bool)> {
        match self.presence_guard(cid) {
            Ok(guard) => Ok((guard, false)),
            Err(_err) if self.is_effective_live_unlocked(cid) => Ok((None, true)),
            Err(err) => Err(err),
        }
    }
    fn restart_hub_with_flag(
        &self,
        cid: Option<&str>,
        enabled: bool,
        warns: &mut Vec<String>,
    ) -> (bool, Vec<u32>) {
        if !enabled {
            return (false, Vec::new());
        }
        let Ok(res) = self.restart_hub(cid) else {
            if let Some(c) = cid {
                wal_checkpoint_truncate(&self.db(c));
            }
            wal_checkpoint_truncate(&self.summaries());
            return (false, Vec::new());
        };
        let pids: Vec<u32> = res["pids"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_u64().and_then(|n| u32::try_from(n).ok()))
                    .collect()
            })
            .unwrap_or_default();
        if pids.is_empty() {
            return (false, Vec::new());
        }
        warns
            .retain(|w| !w.contains("переоткройте диалог") && !w.contains("после его перезапуска"));
        let pid_str = pids
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        warns.push(format!(
            "Авто-рестарт Hub: перезапущен language_server (PID: {pid_str}). {} перечитает обновлённую БД.",
            self.paths.name
        ));
        (true, pids)
    }
    fn maybe_auto_restart_hub(
        &self,
        cid: Option<&str>,
        ctx: &OpContext,
        warns: &mut Vec<String>,
    ) -> (bool, Vec<u32>) {
        self.restart_hub_with_flag(cid, ctx.auto_restart_hub, warns)
    }
    fn unlock_db(&self, cid: &str) -> Result<Value> {
        safe_id(cid)?;
        ensure!(self.db(cid).is_file(), "Диалог {cid} не найден.");
        db_probe_with_timeout(&self.db(cid), Duration::from_millis(800)).with_context(|| {
            format!(
                "SQLite-база {} сейчас физически занята. Подождите секунду или перезапустите Hub.",
                self.paths.name
            )
        })?;
        db_probe_with_timeout(&self.summaries(), Duration::from_millis(800)).with_context(
            || {
                format!(
                "База сводок {} сейчас физически занята. Подождите секунду или перезапустите Hub.",
                self.paths.name
            )
            },
        )?;
        self.live_unlocked
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(cid.to_owned());
        let presence_locked = self.is_presence_locked(cid);
        Ok(json!({
            "ok": true,
            "provider": self.paths.id,
            "cid": cid,
            "locked": false,
            "file_locked": false,
            "reason": "",
            "lock_reason": "",
            "live_unlocked": true,
            "presence_locked": presence_locked,
            "can_unlock_db": true,
            "can_restart_hub": true,
        }))
    }
    fn relock_db(&self, cid: &str) -> Result<Value> {
        safe_id(cid)?;
        self.live_unlocked
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(cid);
        let status = self.lock_status(Some(cid))?;
        Ok(json!({
            "ok": true,
            "provider": self.paths.id,
            "cid": cid,
            "locked": status["locked"],
            "file_locked": status["locked"],
            "reason": status["reason"],
            "lock_reason": status["reason"],
            "live_unlocked": status["live_unlocked"],
            "presence_locked": status["presence_locked"],
            "can_unlock_db": true,
            "can_restart_hub": true,
        }))
    }
    fn restart_hub(&self, cid: Option<&str>) -> Result<Value> {
        if let Some(cid) = cid {
            safe_id(cid)?;
        }
        let daemon_dir = self.paths.root.join("daemon");
        let pids = crate::process::stop_antigravity_hubs(
            &self.paths.id,
            &daemon_dir,
            !self.is_isolated_root(),
        );
        if !pids.is_empty() {
            for _ in 0..30 {
                let alive = crate::process::any_pid_alive(&pids);
                let pres = cid.is_some_and(|c| self.is_presence_locked(c));
                if !alive && !pres {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        if let Some(c) = cid {
            wal_checkpoint_truncate(&self.db(c));
        }
        wal_checkpoint_truncate(&self.summaries());
        crate::process::snapshot_force(true);
        if let Some(c) = cid {
            if !self.is_presence_locked(c) {
                self.live_unlocked
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .remove(c);
            }
        }
        self.invalidate(cid);
        let status = self.lock_status(cid)?;
        Ok(json!({
            "ok": true,
            "provider": self.paths.id,
            "cid": cid,
            "pids": pids,
            "restarted": !pids.is_empty(),
            "locked": status["locked"],
            "file_locked": status["locked"],
            "reason": status["reason"],
            "lock_reason": status["reason"],
            "live_unlocked": status["live_unlocked"],
            "presence_locked": status["presence_locked"],
            "can_unlock_db": true,
            "can_restart_hub": true,
        }))
    }
    fn write_gate(&self, cid: &str) -> Result<(Option<File>, Vec<String>)> {
        let (guard, bypassed_presence) = self.presence_guard_for_write(cid)?;
        ensure!(self.db(cid).is_file(), "Диалог {cid} не найден.");
        db_probe_with_timeout(&self.db(cid), Duration::from_millis(800)).with_context(|| {
            format!(
                "Файл диалога {} занят. Закройте приложение и повторите.",
                self.paths.name
            )
        })?;
        db_probe_with_timeout(&self.summaries(), Duration::from_millis(800))?;
        let mut warns = Vec::new();
        if bypassed_presence {
            warns.push(format!(
                "Live Unlock: правка записана в WAL-БД {} при активном диалоге. Чтобы приложение подхватило изменения из БД, переоткройте диалог или перезапустите Hub.",
                self.paths.name
            ));
        } else if !self.running().is_empty() {
            warns.push(format!(
                "{} запущен, но файлы этого диалога свободны. Изменения появятся в приложении после его перезапуска.",
                self.paths.name
            ));
        }
        if self.test_mode() {
            warns.push("Тест-режим: данные пишутся в песочницу.".to_owned());
        }
        Ok((guard, warns))
    }
    fn any_presence_lock_active(&self) -> bool {
        let pdir = self.paths.root.join("presence");
        let Ok(entries) = fs::read_dir(&pdir) else {
            return false;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|x| x.to_str()) != Some("lock") {
                continue;
            }
            if let Some(cid) = path.file_stem().and_then(|x| x.to_str()) {
                if !self.is_effective_live_unlocked(cid) && self.presence_guard(cid).is_err() {
                    return true;
                }
            }
        }
        false
    }
    fn state(&self) -> Value {
        let running = self.running();
        let avail = self.conv_dir().is_dir();
        let blocked = !self.test_mode()
            && !self.is_auto_restart_hub()
            && !running.is_empty()
            && (db_probe(&self.summaries()).is_err() || self.any_presence_lock_active());
        let note = if !avail {
            format!("Каталог не найден: {}", self.paths.root.display())
        } else if self.test_mode() {
            "Тест-режим: изменения пишутся в песочницу.".into()
        } else if blocked {
            format!(
                "Файлы диалогов заняты ({}). Закройте приложение для правки.",
                crate::process::format_running(&running)
            )
        } else if !running.is_empty() {
            format!(
                "Запущено: {}, файлы свободны. Изменения применятся после перезапуска.",
                crate::process::format_running(&running)
            )
        } else {
            "Файлы свободны.".into()
        };
        json!({"id":self.paths.id,"name":self.paths.name,"short":self.paths.short,"available":avail,"writable":avail&&!blocked,"blocked":blocked,"running":running,"test":self.test_mode(),"appdata":self.paths.root,"backups_root":self.paths.backup_root,"note":note})
    }
    fn titles_with_counts(&self) -> (BTreeMap<String, (String, Option<i64>)>, u128) {
        let mut out = BTreeMap::new();
        let sum_path = self.summaries();
        let wal_path = PathBuf::from(format!("{}-wal", sum_path.display()));
        let file_mtime = |p: &Path| {
            fs::metadata(p)
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        };
        let sum_mtime = file_mtime(&sum_path).max(file_mtime(&wal_path));
        if let Ok(con) = ro_meta(&sum_path) {
            if let Ok(mut stmt) =
                con.prepare("SELECT conversation_id,title,step_count FROM conversation_summaries")
            {
                if let Ok(rows) = stmt.query_map([], |r| {
                    let id = sql_text(&r.get::<_, SqlValue>(0)?);
                    let title = sql_text(&r.get::<_, SqlValue>(1)?);
                    let cnt = r.get::<_, Option<i64>>(2).ok().flatten();
                    Ok((id, title, cnt))
                }) {
                    for (id, title, cnt) in rows.flatten() {
                        out.insert(id, (title, cnt));
                    }
                }
            } else if let Ok(mut stmt) =
                con.prepare("SELECT conversation_id,title FROM conversation_summaries")
            {
                if let Ok(rows) = stmt.query_map([], |r| {
                    Ok((
                        sql_text(&r.get::<_, SqlValue>(0)?),
                        sql_text(&r.get::<_, SqlValue>(1)?),
                    ))
                }) {
                    for (id, title) in rows.flatten() {
                        out.insert(id, (title, None));
                    }
                }
            }
        }
        (out, sum_mtime)
    }
    fn titles(&self) -> BTreeMap<String, String> {
        let mut titles = BTreeMap::new();
        if let Ok(con) = ro_meta(&self.summaries()) {
            if let Ok(mut stmt) =
                con.prepare("SELECT conversation_id,title FROM conversation_summaries")
            {
                if let Ok(rows) = stmt.query_map([], |r| {
                    Ok((
                        sql_text(&r.get::<_, SqlValue>(0)?),
                        sql_text(&r.get::<_, SqlValue>(1)?),
                    ))
                }) {
                    for (id, title) in rows.flatten() {
                        titles.insert(id, title);
                    }
                }
            }
        }
        titles
    }
    fn convs(&self) -> Result<Value> {
        let ((titles_meta, sum_nanos), raw_files) = std::thread::scope(|s| {
            let h_titles = s.spawn(|| self.titles_with_counts());
            let h_files = s.spawn(|| file_list(&self.conv_dir()));
            (h_titles.join().unwrap(), h_files.join().unwrap())
        });
        let db_files: Vec<(PathBuf, String)> = raw_files
            .into_iter()
            .filter_map(|p| {
                if p.extension().and_then(|x| x.to_str()) != Some("db") {
                    return None;
                }
                let cid = p.file_stem().and_then(|x| x.to_str())?.to_owned();
                Some((p, cid))
            })
            .collect();
        let meta_probe = |(p, cid): &(PathBuf, String)| -> Option<(PathBuf, String, u64, f64, u128, u64, Vec<(u128, u64)>)> {
            let meta = fs::metadata(p).ok()?;
            let len = meta.len();
            let mtime_dur = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok());
            let db_nanos = mtime_dur.map(|d| d.as_nanos()).unwrap_or(0);
            let db_ts = mtime_dur.map(|d| d.as_secs_f64()).unwrap_or(0.);
            let wal = PathBuf::from(format!("{}-wal", p.display()));
            let (wal_nanos, wal_len) = stat_signature(&wal);
            let wal_ts = wal_nanos as f64 / 1_000_000_000.0;
            let total_len = len.saturating_add(wal_len);
            let ts = db_ts.max(wal_ts);
            let sig = vec![(db_nanos, len), (wal_nanos, wal_len)];
            Some((p.clone(), cid.clone(), total_len, ts, db_nanos, wal_len, sig))
        };
        let probed: Vec<_> = if db_files.len() >= 16 {
            crate::jsonl::parallel_for_each(&db_files, meta_probe)
        } else {
            db_files.iter().map(meta_probe).collect()
        }
        .into_iter()
        .flatten()
        .collect();
        let mut counts: Vec<Option<Option<i64>>> = vec![None; probed.len()];
        let mut misses: Vec<usize> = Vec::new();
        {
            let cache = self.count_cache.lock().unwrap_or_else(|e| e.into_inner());
            for (idx, (_, cid, _, _, db_nanos, wal_len, sig)) in probed.iter().enumerate() {
                if *wal_len == 0
                    && sum_nanos > 0
                    && db_nanos.saturating_add(2_000_000_000) < sum_nanos
                {
                    if let Some((_, Some(sc))) = titles_meta.get(cid) {
                        if *sc > 0 {
                            counts[idx] = Some(Some(*sc));
                            continue;
                        }
                    }
                }
                if let Some((old_sig, count)) = cache.get(cid) {
                    if old_sig == sig {
                        counts[idx] = Some(*count);
                        continue;
                    }
                }
                misses.push(idx);
            }
        }
        if !misses.is_empty() {
            let queried = if misses.len() >= 4 {
                crate::jsonl::parallel_for_each(&misses, |&idx| {
                    let count = ro_meta(&probed[idx].0).ok().and_then(|con| {
                        con.query_row("SELECT count(*) FROM steps", [], |r| r.get::<_, i64>(0))
                            .ok()
                    });
                    (idx, count)
                })
            } else {
                misses
                    .iter()
                    .map(|&idx| {
                        let count = ro_meta(&probed[idx].0).ok().and_then(|con| {
                            con.query_row("SELECT count(*) FROM steps", [], |r| r.get::<_, i64>(0))
                                .ok()
                        });
                        (idx, count)
                    })
                    .collect()
            };
            let mut cache = self.count_cache.lock().unwrap_or_else(|e| e.into_inner());
            for (idx, count) in queried {
                cache.insert(probed[idx].1.clone(), (probed[idx].6.clone(), count));
                counts[idx] = Some(count);
            }
        }
        let mut rows = Vec::with_capacity(probed.len());
        for ((_, cid, len, ts, _, _, _), count_slot) in probed.into_iter().zip(counts) {
            let count = count_slot.flatten();
            let title = titles_meta
                .get(&cid)
                .map(|(t, _)| t.as_str())
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| format!("Диалог {}", cid.chars().take(8).collect::<String>()));
            rows.push(json!({"provider":self.paths.id,"id":cid,"title":title,"subtitle":count.map(|n|format!("шагов: {n}")).unwrap_or_else(||"SQLite + transcript".into()),"badge":count.map(|n|format!("{n} ш.")).unwrap_or_else(||self.paths.short.clone()),"size":len,"mtime":local_time(ts),"mtime_ts":ts,"writable":true}));
        }
        rows.sort_by(|a, b| {
            b["mtime_ts"]
                .as_f64()
                .partial_cmp(&a["mtime_ts"].as_f64())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Ok(json!(rows))
    }
    #[cfg(test)]
    fn db_types(&self, cid: &str) -> BTreeMap<i64, i64> {
        let mut map = BTreeMap::new();
        if let Ok(c) = ro(&self.db(cid)) {
            if let Ok(mut s) = c.prepare("SELECT idx,step_type FROM steps") {
                if let Ok(rows) = s.query_map([], |r| Ok((r.get(0)?, r.get(1)?))) {
                    for (idx, t) in rows.flatten() {
                        map.insert(idx, t);
                    }
                }
            }
        }
        map
    }
    fn db_types_map(&self, cid: &str) -> HashMap<i64, i64> {
        let mut map = HashMap::new();
        if let Ok(c) = ro(&self.db(cid)) {
            if let Ok(mut s) = c.prepare("SELECT idx,step_type FROM steps") {
                if let Ok(rows) = s.query_map([], |r| Ok((r.get(0)?, r.get(1)?))) {
                    for (idx, t) in rows.flatten() {
                        map.insert(idx, t);
                    }
                }
            }
        }
        map
    }
    fn entry_fields(
        &self,
        e: &Value,
    ) -> (
        i64,
        &'static str,
        &'static str,
        String,
        String,
        String,
        Value,
    ) {
        let orig_kind = kind(&e["type"]);
        let idx = num(&e["step_index"]);
        let tools = tool_names(e);
        let content = txt(e, "content");
        let thinking = txt(e, "thinking").trim();
        let tool_only = orig_kind == "assistant" && content.trim().is_empty() && !tools.is_empty();
        let thinking_only = orig_kind == "assistant"
            && content.trim().is_empty()
            && tools.is_empty()
            && !thinking.is_empty();
        let (k, subtype, label, text, tool_field) = if tool_only {
            let head = tools.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
            let extra = if tools.len() > 3 {
                format!(" (+{})", tools.len() - 3)
            } else {
                String::new()
            };
            let calls_text = format_tool_calls(e, false);
            let body = if !thinking.is_empty() && !calls_text.is_empty() {
                format!("{calls_text}\n\n[thinking]\n{thinking}")
            } else if !calls_text.is_empty() {
                calls_text
            } else {
                tools.join(", ")
            };
            (
                "tool",
                "tool_use".to_owned(),
                format!("Инструмент: {head}{extra}"),
                body,
                json!(tools.join(", ")),
            )
        } else if thinking_only {
            (
                "tool",
                "thinking".to_owned(),
                "Размышления".to_owned(),
                thinking.to_owned(),
                json!("thinking"),
            )
        } else if orig_kind == "tool" {
            let mut label = "Вывод инструмента".to_owned();
            if !tools.is_empty() {
                label.push_str(": ");
                label.push_str(&tools.iter().take(3).cloned().collect::<Vec<_>>().join(", "));
            }
            (
                "tool",
                "tool_result".to_owned(),
                label,
                content.to_owned(),
                if tools.is_empty() {
                    json!("tool_result")
                } else {
                    json!(tools.join(", "))
                },
            )
        } else {
            let mut label = self.label(orig_kind);
            if !tools.is_empty() && orig_kind != "user" {
                label.push_str(": ");
                label.push_str(&tools.iter().take(3).cloned().collect::<Vec<_>>().join(", "));
            }
            let body = if orig_kind == "assistant" && !tools.is_empty() {
                let calls_text = format_tool_calls(e, true);
                if calls_text.is_empty() {
                    content.to_owned()
                } else {
                    format!("{content}\n\n{calls_text}")
                }
            } else {
                content.to_owned()
            };
            (
                orig_kind,
                e["type"].as_str().unwrap_or(orig_kind).to_lowercase(),
                label,
                body,
                if tools.is_empty() {
                    Value::Null
                } else {
                    json!(tools.join(", "))
                },
            )
        };
        (idx, orig_kind, k, subtype, label, text, tool_field)
    }
    fn entry_size_fields(&self, e: &Value) -> (i64, &'static str, String, String, usize) {
        let orig_kind = kind(&e["type"]);
        let idx = num(&e["step_index"]);
        let tools = tool_names(e);
        let content = txt(e, "content");
        let thinking = txt(e, "thinking").trim();
        let tool_only = orig_kind == "assistant" && content.trim().is_empty() && !tools.is_empty();
        let thinking_only = orig_kind == "assistant"
            && content.trim().is_empty()
            && tools.is_empty()
            && !thinking.is_empty();
        if tool_only {
            let head = tools.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
            let extra = if tools.len() > 3 {
                format!(" (+{})", tools.len() - 3)
            } else {
                String::new()
            };
            let calls_text = format_tool_calls(e, false);
            let bytes = if !thinking.is_empty() && !calls_text.is_empty() {
                calls_text.len() + "\n\n[thinking]\n".len() + thinking.len()
            } else if !calls_text.is_empty() {
                calls_text.len()
            } else {
                tools.iter().map(String::len).sum::<usize>() + tools.len().saturating_sub(1) * 2
            };
            (
                idx,
                "tool",
                "tool_use".to_owned(),
                format!("Инструмент: {head}{extra}"),
                bytes,
            )
        } else if thinking_only {
            (
                idx,
                "tool",
                "thinking".to_owned(),
                "Размышления".to_owned(),
                thinking.len(),
            )
        } else if orig_kind == "tool" {
            let mut label = "Вывод инструмента".to_owned();
            if !tools.is_empty() {
                label.push_str(": ");
                label.push_str(&tools.iter().take(3).cloned().collect::<Vec<_>>().join(", "));
            }
            (idx, "tool", "tool_result".to_owned(), label, content.len())
        } else {
            let mut label = self.label(orig_kind);
            if !tools.is_empty() && orig_kind != "user" {
                label.push_str(": ");
                label.push_str(&tools.iter().take(3).cloned().collect::<Vec<_>>().join(", "));
            }
            let bytes = if orig_kind == "assistant" && !tools.is_empty() {
                let calls_text = format_tool_calls(e, true);
                if calls_text.is_empty() {
                    content.len()
                } else {
                    content.len() + 2 + calls_text.len()
                }
            } else {
                content.len()
            };
            (
                idx,
                orig_kind,
                e["type"].as_str().unwrap_or(orig_kind).to_lowercase(),
                label,
                bytes,
            )
        }
    }
    fn entry(&self, e: &Value, types: &HashMap<i64, i64>, readonly: bool) -> Value {
        let (idx, orig_kind, k, subtype, label, text, tool_field) = self.entry_fields(e);
        let stype = types.get(&idx);
        let content = txt(e, "content");
        let thinking = txt(e, "thinking").trim();
        let has_tools = e["tool_calls"].as_array().is_some_and(|a| !a.is_empty());
        let mut actions = Vec::<&str>::new();
        if !readonly {
            if stype == Some(&14)
                || (stype == Some(&15)
                    && (!content.trim().is_empty() || has_tools || !thinking.is_empty()))
                || (stype.is_some_and(|t| service_spec(*t).is_some()) && !content.trim().is_empty())
            {
                actions.push("edit");
            }
            if stype.is_some() {
                actions.push("del_single");
            }
            if orig_kind == "user" {
                actions.push("cut_head");
            }
            actions.push("cut_tail");
        }
        json!({"key":idx.to_string(),"step_index":e["step_index"],"kind":k,"subtype":subtype,"label":label,"text":text,"ts":txt(e,"created_at"),"tool":tool_field,"status":e["status"],"in_db":readonly||stype.is_some(),"actions":actions})
    }
    fn read_indexed_rows(
        &self,
        path: &Path,
        rows: &[&AgLineIdx],
        types: &HashMap<i64, i64>,
    ) -> Vec<Value> {
        if rows.is_empty() {
            return Vec::new();
        }
        let Ok(mut file) = File::open(path) else {
            return Vec::new();
        };
        let mut buf = Vec::new();
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            buf.resize(row.len as usize, 0);
            if file.seek(SeekFrom::Start(row.offset)).is_err() {
                continue;
            }
            if file.read_exact(&mut buf).is_err() {
                continue;
            }
            if let Ok(e) = serde_json::from_slice::<Value>(&buf) {
                let mut item = self.entry(&e, types, false);
                truncate_preview_item(&mut item);
                out.push(item);
            }
        }
        out
    }
    fn cached_entries(&self, cid: &str) -> (CachedEntries, usize) {
        let history_path = self.history_path(cid);
        let db_path = self.db(cid);
        let sig = vec![
            stat_signature(&history_path),
            stat_signature(&db_path),
            stat_signature(&PathBuf::from(format!("{}-wal", db_path.display()))),
        ];
        {
            let mut cache = self.turns_cache.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(cached) = cache.get_mut(cid).filter(|c| c.sig == sig) {
                cached.last_used = self.cache_tick.fetch_add(1, Ordering::Relaxed) + 1;
                return (cached.data.clone(), cached.turns);
            }
        }
        let build_lock = {
            let mut locks = self
                .turns_build_locks
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if locks.len() > 32 {
                locks.retain(|_, v| Arc::strong_count(v) > 1);
            }
            Arc::clone(
                locks
                    .entry(cid.to_owned())
                    .or_insert_with(|| Arc::new(Mutex::new(()))),
            )
        };
        let _build_guard = build_lock.lock().unwrap_or_else(|e| e.into_inner());
        {
            let mut cache = self.turns_cache.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(cached) = cache.get_mut(cid).filter(|c| c.sig == sig) {
                cached.last_used = self.cache_tick.fetch_add(1, Ordering::Relaxed) + 1;
                return (cached.data.clone(), cached.turns);
            }
        }
        let (types_map, (rows, mut turns)) = std::thread::scope(|s| {
            let h_types = s.spawn(|| self.db_types_map(cid));
            let hist = scan_history_index(&history_path);
            (h_types.join().unwrap(), hist)
        });
        let types = Arc::new(types_map);
        let data = if rows.is_empty() && db_path.is_file() {
            let mut entries = Vec::new();
            let mut idx = 0usize;
            turns = 0;
            for e in self.db_history_fallback(cid) {
                if idx == 0 || kind(&e["type"]) == "user" {
                    turns += 1;
                }
                idx += 1;
                let mut item = self.entry(&e, &types, false);
                truncate_preview_item(&mut item);
                entries.push(item);
            }
            CachedEntries::Materialized {
                items: Arc::new(entries),
            }
        } else {
            CachedEntries::Indexed {
                path: history_path,
                rows: Arc::new(rows),
                types,
            }
        };
        let tick = self.cache_tick.fetch_add(1, Ordering::Relaxed) + 1;
        let mut cache = self.turns_cache.lock().unwrap_or_else(|e| e.into_inner());
        while cache.len() >= 4 {
            if let Some(old_key) = cache
                .iter()
                .min_by_key(|(_, v)| v.last_used)
                .map(|(k, _)| k.clone())
            {
                cache.remove(&old_key);
            } else {
                break;
            }
        }
        cache.insert(
            cid.to_owned(),
            CachedTurns {
                sig,
                data: data.clone(),
                turns,
                last_used: tick,
            },
        );
        (data, turns)
    }
    #[cfg(test)]
    fn flat_entries(&self, cid: &str) -> (Arc<Vec<Value>>, usize) {
        let (data, turns) = self.cached_entries(cid);
        match data {
            CachedEntries::Materialized { items } => (items, turns),
            CachedEntries::Indexed { path, rows, types } => {
                let refs: Vec<&AgLineIdx> = rows.iter().collect();
                let items = self.read_indexed_rows(&path, &refs, &types);
                (Arc::new(items), turns)
            }
        }
    }
    fn page_indexed(
        &self,
        path: &Path,
        rows: &[AgLineIdx],
        types: &HashMap<i64, i64>,
        d: &Value,
    ) -> (Vec<Value>, usize, usize, usize, bool) {
        let tools = d["include_tools"].as_bool().unwrap_or(false);
        let around = d["around_key"].as_str().filter(|s| !s.is_empty());
        let around_target = around.and_then(|k| {
            let parsed = k.parse::<i64>().ok()?;
            (parsed.to_string() == k).then_some(parsed)
        });
        let filtered: Vec<&AgLineIdx> = rows
            .iter()
            .filter(|row| {
                tools || around_target == Some(row.step_index) || row.is_dialogue_nonempty
            })
            .collect();
        let total = filtered.len();
        let limit = d["limit"].as_u64().unwrap_or(80).clamp(1, 150) as usize;
        if let Some(target_idx) = around_target {
            if let Some(idx) = filtered.iter().position(|row| row.step_index == target_idx) {
                let after_limit = (limit / 2).max(15);
                let half_items = if tools { 120 } else { limit };
                let mut end = idx + 1;
                let mut after_msgs = usize::from(filtered[idx].is_dialogue);
                while end < total && after_msgs < after_limit && end - idx < half_items {
                    if filtered[end].is_dialogue {
                        after_msgs += 1;
                    }
                    end += 1;
                }
                let before_limit = limit.saturating_sub(after_msgs).max(15);
                let mut start = idx;
                let mut before_msgs = 0;
                while start > 0 && before_msgs < before_limit && idx - start < half_items {
                    start -= 1;
                    if filtered[start].is_dialogue {
                        before_msgs += 1;
                    }
                }
                let items = self.read_indexed_rows(path, &filtered[start..end], types);
                return (items, before_msgs + after_msgs, total, start, end < total);
            }
        }
        let end = if d["before"].is_null() {
            total
        } else {
            num(&d["before"]).max(0) as usize
        }
        .min(total);
        let max_items = if tools { 350 } else { limit * 2 };
        let mut start = end;
        let mut msgs = 0;
        while start > 0 && msgs < limit && end - start < max_items {
            start -= 1;
            if filtered[start].is_dialogue {
                msgs += 1;
            }
        }
        let items = self.read_indexed_rows(path, &filtered[start..end], types);
        (items, msgs, total, start, end < total)
    }
    fn page(&self, flat: &[Value], d: &Value) -> (Vec<Value>, usize, usize, usize, bool) {
        let tools = d["include_tools"].as_bool().unwrap_or(false);
        let around = d["around_key"].as_str().filter(|s| !s.is_empty());
        let flat: Vec<&Value> = flat
            .iter()
            .filter(|it| {
                tools
                    || around.is_some_and(|k| txt(it, "key") == k)
                    || (matches!(txt(it, "kind"), "user" | "assistant")
                        && !txt(it, "text").trim().is_empty())
            })
            .collect();
        let total = flat.len();
        let limit = d["limit"].as_u64().unwrap_or(80).clamp(1, 150) as usize;
        if let Some(target_key) = around {
            if let Some(idx) = flat.iter().position(|it| txt(it, "key") == target_key) {
                let after_limit = (limit / 2).max(15);
                let half_items = if tools { 120 } else { limit };
                let mut end = idx + 1;
                let mut after_msgs =
                    usize::from(matches!(txt(flat[idx], "kind"), "user" | "assistant"));
                while end < total && after_msgs < after_limit && end - idx < half_items {
                    if matches!(txt(flat[end], "kind"), "user" | "assistant") {
                        after_msgs += 1;
                    }
                    end += 1;
                }
                let before_limit = limit.saturating_sub(after_msgs).max(15);
                let mut start = idx;
                let mut before_msgs = 0;
                while start > 0 && before_msgs < before_limit && idx - start < half_items {
                    start -= 1;
                    if matches!(txt(flat[start], "kind"), "user" | "assistant") {
                        before_msgs += 1;
                    }
                }
                return (
                    flat[start..end].iter().map(|v| (*v).clone()).collect(),
                    before_msgs + after_msgs,
                    total,
                    start,
                    end < total,
                );
            }
        }
        let end = if d["before"].is_null() {
            total
        } else {
            num(&d["before"]).max(0) as usize
        }
        .min(total);
        let max_items = if tools { 350 } else { limit * 2 };
        let mut start = end;
        let mut msgs = 0;
        while start > 0 && msgs < limit && end - start < max_items {
            start -= 1;
            if matches!(txt(flat[start], "kind"), "user" | "assistant") {
                msgs += 1;
            }
        }
        (
            flat[start..end].iter().map(|v| (*v).clone()).collect(),
            msgs,
            total,
            start,
            end < total,
        )
    }
    fn entries(&self, cid: &str, d: &Value) -> Result<Value> {
        let (data, turns) = self.cached_entries(cid);
        let (window, msgs, total, start, has_newer) = match &data {
            CachedEntries::Indexed { path, rows, types } => self.page_indexed(path, rows, types, d),
            CachedEntries::Materialized { items } => self.page(items, d),
        };
        let status = self.lock_status(Some(cid))?;
        let mut resp = json!({
            "provider": self.paths.id,
            "cid": cid,
            "turns": if window.is_empty() { json!([]) } else { json!([{ "items": window }]) },
            "page_msgs": msgs,
            "total_label": format!("ходов: {turns} · записей: {total}"),
            "cursor": if start > 0 { json!(start.to_string()) } else { Value::Null },
            "has_more": start > 0,
            "writable": true,
            "file_locked": status["locked"],
            "lock_reason": status["reason"],
            "live_unlocked": status["live_unlocked"],
            "presence_locked": status["presence_locked"],
            "auto_restart_hub": status["auto_restart_hub"],
            "can_unlock_db": status["can_unlock_db"],
            "can_restart_hub": status["can_restart_hub"],
        });
        if has_newer {
            resp["has_newer"] = json!(true);
        }
        Ok(resp)
    }
    fn step(&self, cid: &str, idx: i64) -> Result<(i64, Vec<u8>)> {
        let con = ro(&self.db(cid))?;
        con.query_row(
            "SELECT step_type,step_payload FROM steps WHERE idx=?",
            [idx],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get::<_, Option<Vec<u8>>>(1)?.unwrap_or_default(),
                ))
            },
        )
        .optional()?
        .ok_or_else(|| {
            anyhow!(
                "Шага #{idx} нет в базе данных (существует только в транскрипте), править нечего."
            )
        })
    }
    fn edit_preview(&self, cid: &str, idx: i64) -> Result<Value> {
        let (stype, payload) = self.step(cid, idx)?;
        if stype == 14 {
            let text = self
                .find_history_step(cid, idx)
                .map(|e| txt(&e, "content").to_owned())
                .unwrap_or_default();
            let hint = "Показан полный текст сообщения включая блоки <ADDITIONAL_METADATA> и <USER_SETTINGS_CHANGE>. Блок <USER_REQUEST> должен остаться. В базу пишется текст запроса, метаданные в транскрипты.";
            return Ok(
                json!({"text":text,"kind":"Сообщение пользователя","hint":hint,"revision":idx.to_string(),"writable":true,"full_user":true}),
            );
        }
        if stype == 15 {
            let entry = self.find_history_step(cid, idx).unwrap_or(Value::Null);
            let content = txt(&entry, "content").to_owned();
            if !content.trim().is_empty() {
                return Ok(
                    json!({"text":content,"kind":format!("Ответ {}",self.paths.name),"hint":"Текст обновится в SQLite (protobuf), обоих транскриптах, чанках и поисковом индексе FTS5.","revision":idx.to_string(),"writable":true,"full_user":false}),
                );
            }
            if let Some(calls) = entry["tool_calls"].as_array().filter(|a| !a.is_empty()) {
                let mut obj = serde_json::Map::new();
                let clean_calls: Vec<Value> = calls
                    .iter()
                    .map(|c| {
                        let name = c["name"].as_str().unwrap_or("");
                        let args = c
                            .get("args")
                            .or_else(|| c.get("arguments"))
                            .cloned()
                            .unwrap_or(json!({}));
                        json!({"name": name, "args": args})
                    })
                    .collect();
                obj.insert("tool_calls".into(), Value::Array(clean_calls));
                let th = txt(&entry, "thinking").trim();
                if !th.is_empty() {
                    obj.insert("thinking".into(), json!(th));
                }
                let text = serde_json::to_string_pretty(&Value::Object(obj))?;
                return Ok(
                    json!({"text":text,"kind":"Вызов инструмента","hint":"Отредактируйте JSON аргументов tool_calls (и thinking при наличии). Обновится в SQLite (protobuf) и транскриптах.","revision":idx.to_string(),"writable":true,"full_user":false}),
                );
            }
            let th = {
                let t = txt(&entry, "thinking");
                if !t.trim().is_empty() {
                    t.to_owned()
                } else {
                    string_at(&payload, &[20, 3]).unwrap_or_default()
                }
            };
            return Ok(
                json!({"text":th,"kind":"Размышления","hint":"Текст размышлений обновится в SQLite (protobuf) и транскриптах.","revision":idx.to_string(),"writable":true,"full_user":false}),
            );
        }
        let (label, _) = service_spec(stype)
            .ok_or_else(|| anyhow!("Шаг типа {stype} не поддерживает редактирование текста."))?;
        let(_,text)=service_text(stype,&payload).ok_or_else(||anyhow!("В этом служебном шаге нет редактируемого текстового поля в БД (возможно, бинарные данные или вложение)."))?;
        Ok(
            json!({"text":text,"kind":label,"hint":"Текст обновится в SQLite (protobuf) и транскриптах. Перед записью создаётся полная резервная копия.","revision":idx.to_string(),"writable":true,"full_user":false}),
        )
    }
    #[cfg(test)]
    fn write_transcript(&self, cid: &str, name: &str, lines: &[String]) -> Result<()> {
        let path = self.brain(cid).join("logs").join(name);
        let data = if lines.is_empty() {
            String::new()
        } else {
            format!("{}\n", lines.join("\n"))
        };
        atomic(&path, data.as_bytes())?;
        let chunks = self
            .brain(cid)
            .join("logs/chunks")
            .join(name.trim_end_matches(".jsonl"));
        fs::create_dir_all(&chunks)?;
        for p in file_list(&chunks) {
            if p.extension().and_then(|x| x.to_str()) == Some("jsonl") {
                remove_file_retry(&p)?;
            }
        }
        for (i, b) in data.as_bytes().chunks(102400).enumerate() {
            fs::write(chunks.join(format!("{i:08}.jsonl")), b)?;
        }
        Ok(())
    }
    fn move_backup_for_delete(&self, cid: &str) -> Result<(PathBuf, bool, bool)> {
        let stamp = Local::now().format("%Y%m%d-%H%M%S-%3f");
        let dir = self
            .paths
            .backup_root
            .join(cid)
            .join(format!("{stamp}-delete_conv"));
        fs::create_dir_all(&dir)?;
        struct MoveGuard {
            dir: Option<PathBuf>,
            db_pair: Option<(PathBuf, PathBuf)>,
            brain_pair: Option<(PathBuf, PathBuf)>,
        }
        impl MoveGuard {
            fn disarm(&mut self) {
                self.dir = None;
                self.db_pair = None;
                self.brain_pair = None;
            }
        }
        impl Drop for MoveGuard {
            fn drop(&mut self) {
                let mut all_restored = true;
                if let Some((src, dst)) = self.brain_pair.take() {
                    if fs::rename(&dst, &src).is_err() {
                        all_restored = false;
                    }
                }
                if let Some((src, dst)) = self.db_pair.take() {
                    if fs::rename(&dst, &src).is_err() {
                        all_restored = false;
                    }
                }
                if all_restored {
                    if let Some(dir) = self.dir.take() {
                        let _ = remove_dir_all_retry(&dir);
                    }
                }
            }
        }
        let mut move_guard = MoveGuard {
            dir: Some(dir.clone()),
            db_pair: None,
            brain_pair: None,
        };
        if self.summaries().is_file() {
            copy_db(&self.summaries(), &dir.join("conversation_summaries.db"))?;
        }
        if self.annotation(cid).is_file() {
            fs::create_dir_all(dir.join("annotations"))?;
            fs::copy(
                self.annotation(cid),
                dir.join("annotations").join(format!("{cid}.pbtxt")),
            )?;
        }
        let chapter = self.chapter_title_path(cid);
        if chapter.is_file() {
            fs::create_dir_all(dir.join("chapter_titles"))?;
            fs::copy(
                &chapter,
                dir.join("chapter_titles").join(format!("{cid}.pb")),
            )?;
        }
        let proto = self.summaries_proto_path();
        if proto.is_file() {
            if let Some(fname) = proto.file_name() {
                fs::copy(&proto, dir.join(fname))?;
            }
        }
        let db_src = self.db(cid);
        let db_dst = dir.join(format!("{cid}.db"));
        let mut db_moved = false;
        let db_len = fs::metadata(&db_src).map(|m| m.len()).unwrap_or(0);
        if db_len >= crate::jsonl::MOVE_BACKUP_MIN_BYTES {
            wal_checkpoint_truncate(&db_src);
            let wal_path = PathBuf::from(format!("{}-wal", db_src.display()));
            let wal_empty = fs::metadata(&wal_path).map(|m| m.len()).unwrap_or(0) == 0;
            if wal_empty && fs::rename(&db_src, &db_dst).is_ok() {
                db_moved = true;
                move_guard.db_pair = Some((db_src.clone(), db_dst.clone()));
                let _ = remove_file_retry(&wal_path);
                let _ = remove_file_retry(&PathBuf::from(format!("{}-shm", db_src.display())));
            }
        }
        if !db_moved {
            copy_db(&db_src, &db_dst)?;
        }
        let brain_src = self.brain(cid);
        let brain_dst = dir.join("brain").join(cid).join(".system_generated");
        let mut brain_moved = false;
        if brain_src.is_dir() {
            let try_move = db_moved
                || crate::storage::dir_size(&brain_src) >= crate::jsonl::MOVE_BACKUP_MIN_BYTES;
            if try_move {
                if let Some(parent) = brain_dst.parent() {
                    fs::create_dir_all(parent)?;
                }
                if fs::rename(&brain_src, &brain_dst).is_ok() {
                    brain_moved = true;
                    move_guard.brain_pair = Some((brain_src.clone(), brain_dst.clone()));
                }
            }
            if !brain_moved {
                copy_tree(&brain_src, &brain_dst)?;
            }
        }
        let title = self
            .titles()
            .get(cid)
            .filter(|s| !s.trim().is_empty())
            .cloned()
            .unwrap_or_default();
        let mut meta = json!({"conversation_id":cid,"title":title,"created":Local::now().to_rfc3339(),"original_db":self.db(cid),"appdata":self.paths.root});
        if db_moved || brain_moved {
            meta["moved"] = json!(true);
        }
        atomic(
            &dir.join("backup.meta.json"),
            &serde_json::to_vec_pretty(&meta)?,
        )?;
        move_guard.disarm();
        Ok((dir, db_moved, brain_moved))
    }
    fn full_backup(&self, cid: &str, tag: &str) -> Result<PathBuf> {
        let stamp = Local::now().format("%Y%m%d-%H%M%S-%6f");
        let dir = self
            .paths
            .backup_root
            .join(cid)
            .join(format!("{stamp}-{tag}"));
        fs::create_dir_all(&dir)?;
        copy_db(&self.db(cid), &dir.join(format!("{cid}.db")))?;
        copy_tree(
            &self.brain(cid),
            &dir.join("brain").join(cid).join(".system_generated"),
        )?;
        if self.summaries().is_file() {
            copy_db(&self.summaries(), &dir.join("conversation_summaries.db"))?;
        }
        if self.annotation(cid).is_file() {
            fs::create_dir_all(dir.join("annotations"))?;
            fs::copy(
                self.annotation(cid),
                dir.join("annotations").join(format!("{cid}.pbtxt")),
            )?;
        }
        let chapter = self.chapter_title_path(cid);
        if chapter.is_file() {
            fs::create_dir_all(dir.join("chapter_titles"))?;
            fs::copy(
                &chapter,
                dir.join("chapter_titles").join(format!("{cid}.pb")),
            )?;
        }
        let proto = self.summaries_proto_path();
        if proto.is_file() {
            if let Some(fname) = proto.file_name() {
                fs::copy(&proto, dir.join(fname))?;
            }
        }
        let title = self
            .titles()
            .get(cid)
            .filter(|s| !s.trim().is_empty())
            .cloned()
            .unwrap_or_default();
        atomic(
            &dir.join("backup.meta.json"),
            &serde_json::to_vec_pretty(
                &json!({"conversation_id":cid,"title":title,"created":Local::now().to_rfc3339(),"original_db":self.db(cid),"appdata":self.paths.root}),
            )?,
        )?;
        Ok(dir)
    }
    fn validate_backup(&self, dir: &Path) -> Result<PathBuf> {
        let root = self
            .paths
            .backup_root
            .canonicalize()
            .context("Папка резервных копий не найдена")?;
        let p = dir.canonicalize()?;
        ensure!(
            p.is_dir() && p.starts_with(&root) && p != root && p.parent() != Some(root.as_path()),
            "Недопустимый путь резервной копии {}.",
            self.paths.name
        );
        Ok(p)
    }
    fn restore(&self, dir: &Path) -> Result<()> {
        let p = self.validate_backup(dir)?;
        let meta = read_value(&p.join("backup.meta.json"));
        let cid = required(&meta, "conversation_id")?;
        safe_id(cid)?;
        ensure!(
            p.join(format!("{cid}.db")).is_file(),
            "В копии отсутствует база диалога"
        );
        let (_presence, _) = self.presence_guard_for_write(cid)?;
        db_probe_with_timeout(&self.db(cid), Duration::from_millis(800))?;
        db_probe_with_timeout(&self.summaries(), Duration::from_millis(800))?;
        restore_db_safe(&p.join(format!("{cid}.db")), &self.db(cid))?;
        let source = p.join("brain").join(cid).join(".system_generated");
        if source.exists() {
            sync_tree_safe(&source, &self.brain(cid))?;
        }
        if p.join("conversation_summaries.db").is_file() {
            restore_db_safe(&p.join("conversation_summaries.db"), &self.summaries())?;
        }
        let ann = p.join("annotations").join(format!("{cid}.pbtxt"));
        if ann.is_file() && !self.annotation(cid).exists() {
            fs::create_dir_all(self.paths.root.join("annotations"))?;
            fs::copy(ann, self.annotation(cid))?;
        }
        let chapter = p.join("chapter_titles").join(format!("{cid}.pb"));
        if chapter.is_file() {
            let dst = self.chapter_title_path(cid);
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent)?;
            }
            atomic(&dst, &fs::read(&chapter)?)?;
        }
        let proto_dst = self.summaries_proto_path();
        if let Some(fname) = proto_dst.file_name() {
            let proto_src = p.join(fname);
            if proto_src.is_file() {
                atomic(&proto_dst, &fs::read(&proto_src)?)?;
            }
        }
        self.invalidate(None);
        Ok(())
    }
    fn apply_edit(&self, cid: &str, idx: i64, text: &str, ctx: &OpContext) -> Result<Value> {
        ensure!(
            !text.trim().is_empty(),
            "Пустой текст, сохранение не выполнено."
        );
        let (guard, mut warns) = self.write_gate(cid)?;
        let (stype, _) = self.step(cid, idx)?;
        let text = if stype == 14 || stype == 15 {
            text.trim()
        } else {
            text
        };
        let backup = if ctx.auto_backup {
            ctx.phase("backup");
            Some(self.full_backup(cid, "webedit")?)
        } else {
            None
        };
        ctx.phase("edit");
        let result = self.edit_text(cid, idx, text);
        drop(guard);
        let mut rep = match result {
            Ok(r) => r,
            Err(error) => {
                if let Some(b) = &backup {
                    self.restore(b).with_context(|| {
                        format!(
                            "Ошибка правки: {error}; восстановление не удалось. Копия: {}",
                            b.display()
                        )
                    })?;
                }
                return Err(error);
            }
        };
        let (hub_restarted, hub_pids) = self.maybe_auto_restart_hub(Some(cid), ctx, &mut warns);
        rep["backup"] = json!(backup);
        rep["warns"] = json!(warns);
        rep["hub_restarted"] = json!(hub_restarted);
        rep["hub_pids"] = json!(hub_pids);
        self.invalidate(Some(cid));
        ctx.phase("done");
        Ok(rep)
    }
    fn edit_text(&self, cid: &str, idx: i64, text: &str) -> Result<Value> {
        let (stype, payload) = self.step(cid, idx)?;
        let old_entry = self.find_history_step(cid, idx).unwrap_or(Value::Null);
        let old_content = txt(&old_entry, "content").to_owned();
        let planner_tool_edit = stype == 15
            && old_content.trim().is_empty()
            && old_entry["tool_calls"]
                .as_array()
                .is_some_and(|a| !a.is_empty());
        let planner_thinking_edit =
            stype == 15 && old_content.trim().is_empty() && !planner_tool_edit;
        let mut parsed_calls: Option<Vec<Value>> = None;
        let mut parsed_thinking: Option<String> = None;
        let mut old_pb = None;
        let mut request = text.to_owned();
        let side;
        let new_payload = match stype {
            14 => {
                side = "user";
                ensure!(
                    text.contains("<USER_REQUEST>") && text.contains("</USER_REQUEST>"),
                    "В тексте должен остаться блок <USER_REQUEST>…</USER_REQUEST>"
                );
                request = extract_request(text);
                patch_user_payload(&payload, &request, &extract_request(&old_content))?
            }
            15 if planner_tool_edit => {
                side = "tool";
                let parsed: Value =
                    serde_json::from_str(text).context("Некорректный JSON для tool_calls")?;
                let calls = if let Some(arr) = parsed.as_array() {
                    arr.clone()
                } else if let Some(arr) = parsed["tool_calls"].as_array() {
                    arr.clone()
                } else {
                    bail!("Ожидался JSON-объект с полем tool_calls или массив вызовов");
                };
                let th = parsed["thinking"].as_str().map(str::to_owned);
                let patched = patch_planner_tool_calls(&payload, &calls, th.as_deref())?;
                parsed_calls = Some(calls);
                parsed_thinking = th;
                patched
            }
            15 if planner_thinking_edit => {
                side = "thinking";
                pbwire::replace_nested(&payload, &[20, 3], text.as_bytes(), true, true)?
            }
            15 => {
                side = "agent";
                let p = pbwire::replace_nested(&payload, &[20, 1], text.as_bytes(), true, true)?;
                pbwire::replace_nested(&p, &[20, 8], text.as_bytes(), true, false)?
            }
            _ => {
                side = step_name(stype);
                let (path, old) = service_text(stype, &payload).ok_or_else(|| {
                    anyhow!("В этом служебном шаге не найдено текстовое поле для замены")
                })?;
                old_pb = Some(old);
                pbwire::replace_nested(&payload, &path, text.as_bytes(), false, true)?
            }
        };
        let mut con = rw(&self.db(cid))?;
        let tx = con.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let current: Vec<u8> =
            tx.query_row("SELECT step_payload FROM steps WHERE idx=?", [idx], |r| {
                r.get(0)
            })?;
        ensure!(
            current == payload,
            "Диалог изменился во время редактирования. Откройте сообщение заново."
        );
        tx.execute(
            "UPDATE steps SET step_payload=? WHERE idx=?",
            params![new_payload, idx],
        )?;
        let integrity: String = tx.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
        ensure!(integrity == "ok", "integrity_check fail: {integrity}");
        tx.commit()?;
        wal_checkpoint_passive(&con);
        let mut rep =
            json!({"cid":cid,"step_index":idx,"side":side.to_lowercase(),"integrity_check":"ok"});
        let mut updated = false;
        for name in ["transcript_full.jsonl", "transcript.jsonl"] {
            let path = self.brain(cid).join("logs").join(name);
            if !path.exists() {
                continue;
            }
            let chunks = self
                .brain(cid)
                .join("logs/chunks")
                .join(name.trim_end_matches(".jsonl"));
            let mut matched_once = false;
            let changed = rewrite_transcript_streaming(&path, &chunks, false, |raw| {
                if matched_once || !line_has_step_index(raw, idx) {
                    return Ok((Some(raw.to_vec()), false));
                }
                let Ok(mut obj) = serde_json::from_slice::<Value>(raw) else {
                    return Ok((Some(raw.to_vec()), false));
                };
                if num(&obj["step_index"]) == idx
                    && (txt(&obj, "type") == step_name(stype) || service_spec(stype).is_some())
                {
                    if planner_tool_edit {
                        if let Some(new_calls) = &parsed_calls {
                            let existing =
                                obj["tool_calls"].as_array().cloned().unwrap_or_default();
                            let merged: Vec<Value> = new_calls
                                .iter()
                                .enumerate()
                                .map(|(i, c)| {
                                    let mut item =
                                        existing.get(i).cloned().unwrap_or_else(|| json!({}));
                                    if let Some(n) = c["name"].as_str().filter(|s| !s.is_empty()) {
                                        item["name"] = json!(n);
                                    }
                                    if let Some(a) = c.get("args") {
                                        item["args"] = a.clone();
                                    }
                                    item
                                })
                                .collect();
                            obj["tool_calls"] = Value::Array(merged);
                        }
                        if let Some(th) = &parsed_thinking {
                            obj["thinking"] = json!(th);
                        }
                    } else if planner_thinking_edit {
                        obj["thinking"] = json!(text);
                    } else {
                        let content = if stype == 14 || stype == 15 {
                            text.to_owned()
                        } else {
                            let cur = txt(&obj, "content");
                            old_pb
                                .as_deref()
                                .filter(|p| !p.is_empty() && cur.contains(p))
                                .map(|p| cur.replacen(p, text, 1))
                                .unwrap_or_else(|| text.to_owned())
                        };
                        obj["content"] = json!(content);
                    }
                    matched_once = true;
                    return Ok((Some(serde_json::to_vec(&obj)?), true));
                }
                Ok((Some(raw.to_vec()), false))
            })?;
            if changed {
                updated = true;
            }
        }
        rep["transcripts_updated"] = json!(updated);
        if stype == 132 {
            let out = self
                .brain(cid)
                .join("steps")
                .join(idx.to_string())
                .join("output.txt");
            if out.is_file() {
                let old = String::from_utf8_lossy(&fs::read(&out)?).into_owned();
                let new = old_pb
                    .as_deref()
                    .filter(|p| !p.is_empty() && old.contains(p))
                    .map(|p| old.replacen(p, text, 1))
                    .unwrap_or_else(|| text.to_owned());
                atomic(&out, new.as_bytes())?;
                rep["step_output_updated"] = json!(true);
            }
        }
        if stype == 14 || (stype == 15 && !planner_tool_edit && !planner_thinking_edit) {
            let new = if stype == 14 {
                format!("{request}\n")
            } else {
                text.to_owned()
            };
            let report = self.fts_replace(cid, idx, side, new.as_bytes())?;
            if let Some(m) = report.as_object() {
                rep.as_object_mut().unwrap().extend(m.clone());
            }
        }
        Ok(rep)
    }
}

fn patch_planner_tool_calls(
    payload: &[u8],
    calls: &[Value],
    thinking: Option<&str>,
) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(payload.len());
    let mut patched_outer = false;
    for field in pbwire::try_parse_fields(payload)? {
        if field.number == 20 && field.wire_type == 2 {
            let inner = field.bytes().unwrap_or_default();
            let mut inner_out = Vec::with_capacity(inner.len());
            let mut call_idx = 0usize;
            let mut patched_thinking = false;
            for sub in pbwire::try_parse_fields(inner)? {
                if sub.number == 7 && sub.wire_type == 2 {
                    if let Some(c) = calls.get(call_idx) {
                        let mut cbytes = sub.bytes().unwrap_or_default().to_vec();
                        if let Some(name) = c["name"].as_str().filter(|s| !s.is_empty()) {
                            cbytes = pbwire::replace_nested(
                                &cbytes,
                                &[2],
                                name.as_bytes(),
                                true,
                                false,
                            )?;
                        }
                        if let Some(args_val) = c.get("args") {
                            let args_str = if let Some(s) = args_val.as_str() {
                                s.to_owned()
                            } else {
                                serde_json::to_string(args_val)?
                            };
                            cbytes = pbwire::replace_nested(
                                &cbytes,
                                &[3],
                                args_str.as_bytes(),
                                true,
                                false,
                            )?;
                        }
                        inner_out.extend(encode_field(7, 2, &cbytes));
                    } else {
                        inner_out.extend(sub.raw);
                    }
                    call_idx += 1;
                } else if sub.number == 3 && sub.wire_type == 2 {
                    if let Some(th) = thinking {
                        inner_out.extend(encode_field(3, 2, th.as_bytes()));
                        patched_thinking = true;
                    } else {
                        inner_out.extend(sub.raw);
                    }
                } else {
                    inner_out.extend(sub.raw);
                }
            }
            if let Some(th) = thinking {
                if !patched_thinking && !th.is_empty() {
                    inner_out.extend(encode_field(3, 2, th.as_bytes()));
                }
            }
            out.extend(encode_field(20, 2, &inner_out));
            patched_outer = true;
        } else {
            out.extend(field.raw);
        }
    }
    ensure!(
        patched_outer,
        "В шаге не найден блок PLANNER_RESPONSE (field 20)"
    );
    Ok(out)
}

fn patch_user_payload(payload: &[u8], new_text: &str, old_request: &str) -> Result<Vec<u8>> {
    let mut changed = false;
    let mut result = Vec::new();
    let mut consumed = 0;
    for field in parse_fields(payload) {
        consumed += field.raw.len();
        if field.number == 19 && field.wire_type == 2 {
            let bytes = field.bytes().unwrap();
            let mut inner = Vec::new();
            let mut used = 0;
            for f in parse_fields(bytes) {
                used += f.raw.len();
                if f.number == 2 && f.wire_type == 2 {
                    inner.extend(encode_field(2, 2, new_text.as_bytes()));
                    changed = true;
                } else if f.number == 3 && f.wire_type == 2 {
                    let b = f.bytes().unwrap();
                    let mut part = Vec::new();
                    let mut part_used = 0;
                    for p in parse_fields(b) {
                        part_used += p.raw.len();
                        if p.number == 1
                            && p.wire_type == 2
                            && String::from_utf8_lossy(p.bytes().unwrap()).trim()
                                == old_request.trim()
                        {
                            part.extend(encode_field(1, 2, new_text.as_bytes()));
                            changed = true;
                        } else {
                            part.extend(p.raw);
                        }
                    }
                    part.extend_from_slice(&b[part_used..]);
                    inner.extend(encode_field(3, 2, &part));
                } else {
                    inner.extend(f.raw);
                }
            }
            inner.extend_from_slice(&bytes[used..]);
            result.extend(encode_field(19, 2, &inner));
        } else {
            result.extend(field.raw);
        }
    }
    result.extend_from_slice(&payload[consumed..]);
    ensure!(
        changed,
        "В этом сообщении не найден текст запроса для замены (возможно, только вложение)"
    );
    Ok(result)
}

impl AntigravityProvider {
    fn fts_replace(&self, cid: &str, idx: i64, side: &str, new_bytes: &[u8]) -> Result<Value> {
        if !self.summaries().is_file() {
            return Ok(json!({"fts_updated":false,"fts_reason":"no summaries db"}));
        }
        ensure!(matches!(side, "user" | "agent"), "Invalid FTS side");
        let mut con = rw(&self.summaries())?;
        if !table_exists(&con, "conversations_fts") {
            return Ok(json!({"fts_updated":false,"fts_reason":"no fts table"}));
        }
        let tx = con.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let sql=format!("SELECT rowid,chunk_first_step,chunk_last_step,{side}_step_byte_offsets,{side}_body FROM conversations_fts WHERE conversation_id=?");
        let rows = {
            let mut stmt = tx.prepare(&sql)?;
            let rows = stmt
                .query_map([cid], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, SqlValue>(1)?,
                        r.get::<_, SqlValue>(2)?,
                        r.get::<_, SqlValue>(3)?,
                        r.get::<_, SqlValue>(4)?,
                    ))
                })?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            rows
        };
        let mut done = None;
        for (rowid, first, last, offsets, body) in rows {
            let Ok(offs) = serde_json::from_slice::<Vec<Vec<Value>>>(&sql_bytes(&offsets)) else {
                continue;
            };
            let Some(mine_pos) = offs.iter().position(|o| o.len() >= 2 && num(&o[0]) == idx) else {
                continue;
            };
            let body_bytes = sql_bytes(&body);
            let start = num(&offs[mine_pos][1]).max(0) as usize;
            ensure!(start <= body_bytes.len(), "Повреждены смещения FTS");
            let mut order: Vec<(usize, i64)> = offs
                .iter()
                .enumerate()
                .filter(|(_, o)| o.len() >= 2)
                .map(|(pos, o)| (pos, num(&o[1]).max(0)))
                .collect();
            order.sort_by_key(|&(pos, off)| (off, pos));
            let mine_sorted_idx = order.iter().position(|&(pos, _)| pos == mine_pos).unwrap();
            let end = order
                .get(mine_sorted_idx + 1)
                .map(|&(_, off)| (off as usize).min(body_bytes.len()))
                .unwrap_or(body_bytes.len())
                .max(start);
            let old_len = end - start;
            let delta = new_bytes.len() as i64 - old_len as i64;
            let mut new_body = body_bytes[..start].to_vec();
            new_body.extend_from_slice(new_bytes);
            new_body.extend_from_slice(&body_bytes[end..]);
            let shift_set: BTreeSet<usize> = order
                .iter()
                .skip(mine_sorted_idx + 1)
                .map(|&(pos, _)| pos)
                .collect();
            let mut remapped = 0;
            let new_offsets: Vec<_> = offs
                .into_iter()
                .enumerate()
                .map(|(pos, o)| {
                    if o.len() < 2 {
                        return o;
                    }
                    let off = num(&o[1]);
                    let new = if pos == mine_pos {
                        start as i64
                    } else if shift_set.contains(&pos) {
                        remapped += 1;
                        off + delta
                    } else {
                        off
                    };
                    vec![o[0].clone(), json!(new)]
                })
                .collect();
            tx.execute(&format!("UPDATE conversations_fts SET {side}_step_byte_offsets=?,{side}_body=? WHERE rowid=?"),params![serde_json::to_string(&new_offsets)?,body_like(&body,new_body),rowid])?;
            done = Some(
                json!({"fts_updated":true,"fts_rowid":rowid,"chunk_range":[sql_num(&first),sql_num(&last)],"old_seg_len":old_len,"new_seg_len":new_bytes.len(),"offsets_remapped":remapped,"chunk_first_step":sql_num(&first),"chunk_last_step":sql_num(&last)}),
            );
            break;
        }
        tx.commit()?;
        wal_checkpoint_passive(&con);
        Ok(done.unwrap_or_else(||json!({"fts_updated":false,"fts_reason":format!("step {idx} not found in FTS {side} body")})))
    }
    fn cut_summaries_with_last_user(
        &self,
        cid: &str,
        keep: i64,
        mode: &str,
        last_user: i64,
        db_count: i64,
    ) -> Result<()> {
        let last_user = last_user.max(0);
        if self.summaries().exists() {
            let mut con = rw(&self.summaries())?;
            let tx = con.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            let rows = {
                let mut s = tx.prepare(
                    "SELECT rowid,raw_summary FROM conversation_summaries WHERE conversation_id=?",
                )?;
                let v = s
                    .query_map([cid], |r| {
                        Ok((
                            r.get::<_, i64>(0)?,
                            r.get::<_, Option<Vec<u8>>>(1)?.unwrap_or_default(),
                        ))
                    })?
                    .collect::<std::result::Result<Vec<_>, _>>()?;
                v
            };
            for (rowid, raw) in rows {
                let mut changes = BTreeMap::from([(2, db_count.max(0) as u64)]);
                if mode == "tail" {
                    changes.insert(16, last_user as u64);
                    tx.execute("UPDATE conversation_summaries SET step_count=?,last_user_input_step_index=? WHERE rowid=?",params![db_count,last_user,rowid])?;
                } else {
                    tx.execute(
                        "UPDATE conversation_summaries SET step_count=? WHERE rowid=?",
                        params![db_count, rowid],
                    )?;
                }
                tx.execute(
                    "UPDATE conversation_summaries SET raw_summary=? WHERE rowid=?",
                    params![pbwire::patch_varints(&raw, &changes), rowid],
                )?;
            }
            if table_exists(&tx, "conversations_fts") {
                let rows = {
                    let mut s=tx.prepare("SELECT rowid,chunk_first_step,chunk_last_step,user_step_byte_offsets,agent_step_byte_offsets,user_body,agent_body FROM conversations_fts WHERE conversation_id=?")?;
                    let v = s
                        .query_map([cid], |r| {
                            Ok((
                                r.get::<_, i64>(0)?,
                                r.get::<_, SqlValue>(1)?,
                                r.get::<_, SqlValue>(2)?,
                                r.get::<_, SqlValue>(3)?,
                                r.get::<_, SqlValue>(4)?,
                                r.get::<_, SqlValue>(5)?,
                                r.get::<_, SqlValue>(6)?,
                            ))
                        })?
                        .collect::<std::result::Result<Vec<_>, _>>()?;
                    v
                };
                for (rowid, first, last, uoff, aoff, ubody, abody) in rows {
                    let first = sql_num(&first);
                    let last = sql_num(&last);
                    if (mode == "tail" && first > keep) || (mode == "head" && last < keep) {
                        tx.execute("DELETE FROM conversations_fts WHERE rowid=?", [rowid])?;
                        continue;
                    }
                    if (mode == "tail" && last <= keep) || (mode == "head" && first >= keep) {
                        continue;
                    }
                    let (uoff, ubody) = cut_fts_body(&uoff, &ubody, keep, mode)?;
                    let (aoff, abody) = cut_fts_body(&aoff, &abody, keep, mode)?;
                    if mode == "tail" {
                        tx.execute("UPDATE conversations_fts SET chunk_last_step=?,user_step_byte_offsets=?,agent_step_byte_offsets=?,user_body=?,agent_body=? WHERE rowid=?",params![keep,uoff,aoff,ubody,abody,rowid])?;
                    } else {
                        tx.execute("UPDATE conversations_fts SET chunk_first_step=?,user_step_byte_offsets=?,agent_step_byte_offsets=?,user_body=?,agent_body=? WHERE rowid=?",params![first.max(keep),uoff,aoff,ubody,abody,rowid])?;
                    }
                }
            }
            tx.commit()?;
            wal_checkpoint_passive(&con);
        }
        update_summaries_proto_counts(
            &self.summaries_proto_path(),
            cid,
            db_count.max(0) as u64,
            last_user as u64,
        )?;
        Ok(())
    }
    fn remove_counts(&self, cid: &str, keep: i64, mode: &str) -> (usize, usize, usize) {
        let b = self.brain(cid);
        let messages = file_list(&b.join("messages"))
            .iter()
            .filter(|p| {
                p.extension().and_then(|e| e.to_str()) == Some("json")
                    && p.file_name().and_then(|n| n.to_str()) != Some("read.json")
            })
            .filter(|p| msg_step(&read_value(p)).is_some_and(|i| is_removed(i, keep, mode)))
            .count();
        let steps = file_list(&b.join("steps"))
            .iter()
            .filter(|p| p.is_dir())
            .filter_map(|p| {
                p.file_name()
                    .and_then(|s| s.to_str())
                    .and_then(|s| s.parse::<i64>().ok())
            })
            .filter(|i| is_removed(*i, keep, mode))
            .count();
        let tasks = file_list(&b.join("tasks"))
            .iter()
            .filter_map(|p| task_idx(p))
            .filter(|i| is_removed(*i, keep, mode))
            .count();
        (messages, steps, tasks)
    }
    fn rollback_inner(
        &self,
        cid: &str,
        keep: i64,
        mode: &str,
        preview: bool,
        collect_leaks: bool,
        precomputed_preview: Option<(usize, usize)>,
    ) -> Result<(Value, BTreeSet<String>)> {
        ensure!(
            matches!(mode, "head" | "tail"),
            "Недопустимый режим обрезки."
        );
        let compare = if mode == "tail" { ">" } else { "<" };
        if preview {
            let (total_lines, removed_count) = match precomputed_preview {
                Some(counts) => counts,
                None => {
                    let mut total_lines = 0usize;
                    let mut removed_count = 0usize;
                    visit_jsonl_values(&self.history_path(cid), |e| {
                        total_lines += 1;
                        if is_removed(num(&e["step_index"]), keep, mode) {
                            removed_count += 1;
                        }
                        true
                    });
                    (total_lines, removed_count)
                }
            };
            let kept_count = total_lines.saturating_sub(removed_count);
            let con = ro_meta(&self.db(cid))?;
            let total: i64 = con.query_row("SELECT count(*) FROM steps", [], |r| r.get(0))?;
            let to_delete: i64 = con.query_row(
                &format!("SELECT count(*) FROM steps WHERE idx {compare} ?"),
                [keep],
                |r| r.get(0),
            )?;
            drop(con);
            let (m, s, t) = self.remove_counts(cid, keep, mode);
            let rep = json!({
                "cid": cid,
                "keep_step": keep,
                "mode": mode,
                "preview_only": true,
                "transcript_lines_before": total_lines,
                "transcript_lines_removed": removed_count,
                "transcript_lines_kept": kept_count,
                "db_rows_before": total,
                "will_delete": {"db_rows": to_delete, "transcript_lines": removed_count, "messages_files": m, "steps_output_dirs": s, "task_logs": t}
            });
            return Ok((rep, BTreeSet::new()));
        }
        let con_ro = ro_meta(&self.db(cid))?;
        let total: i64 = con_ro.query_row("SELECT count(*) FROM steps", [], |r| r.get(0))?;
        drop(con_ro);
        let mut con = rw(&self.db(cid))?;
        let tx = con.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        tx.execute(&format!("DELETE FROM steps WHERE idx {compare} ?"), [keep])?;
        let mut gen_deleted = 0;
        if table_exists(&tx, "gen_metadata") {
            let rows = {
                let mut s = tx.prepare("SELECT idx,data FROM gen_metadata")?;
                let r = s
                    .query_map([], |r| {
                        Ok((
                            r.get::<_, i64>(0)?,
                            r.get::<_, Option<Vec<u8>>>(1)?.unwrap_or_default(),
                        ))
                    })?
                    .collect::<std::result::Result<Vec<_>, _>>()?;
                r
            };
            let mut del_gen = tx.prepare_cached("DELETE FROM gen_metadata WHERE idx=?")?;
            for (idx, data) in rows {
                let attrs = gen_attrs(&data);
                let last = attrs
                    .get("last_step_index")
                    .and_then(|s| s.parse::<i64>().ok())
                    .unwrap_or(-1);
                if is_removed(last, keep, mode) {
                    gen_deleted += del_gen.execute([idx])?;
                }
            }
        }
        let integrity: String = tx.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
        ensure!(integrity == "ok", "integrity_check fail: {integrity}");
        let (count, max_idx): (i64, Option<i64>) =
            tx.query_row("SELECT count(*),max(idx) FROM steps", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?;
        let db_last_user: i64 = tx
            .query_row(
                "SELECT COALESCE(MAX(idx), -1) FROM steps WHERE step_type = 14",
                [],
                |r| r.get(0),
            )
            .unwrap_or(-1);
        tx.commit()?;
        wal_checkpoint_passive(&con);
        drop(con);

        let primary_path = self.history_path(cid);
        let mut total_lines = 0usize;
        let mut removed_count = 0usize;
        let mut last_user = db_last_user;
        let mut protected = BTreeSet::new();
        let mut leak_candidates = BTreeSet::new();
        let mut captured_primary = false;
        for name in ["transcript_full.jsonl", "transcript.jsonl"] {
            let p = self.brain(cid).join("logs").join(name);
            if !p.exists() {
                continue;
            }
            let capture = !captured_primary && (p == primary_path || !primary_path.exists());
            let chunks = self
                .brain(cid)
                .join("logs/chunks")
                .join(name.trim_end_matches(".jsonl"));
            rewrite_transcript_streaming(&p, &chunks, true, |raw| {
                let needs_refs = capture
                    && (crate::jsonl::contains_bytes(raw, b"steps/")
                        || crate::jsonl::contains_bytes(raw, b"steps\\/")
                        || crate::jsonl::contains_bytes(raw, b"task-"));
                let fast = if !needs_refs && (!capture || !crate::jsonl::contains_backslash_u(raw))
                {
                    raw_step_info(raw)
                } else {
                    None
                };
                if let Some((sidx, is_user)) = fast {
                    let removed = is_removed(sidx, keep, mode);
                    let need_leak =
                        capture && removed && collect_leaks && leak_candidates.len() < 15;
                    if !need_leak {
                        if capture {
                            total_lines += 1;
                            if removed {
                                removed_count += 1;
                            } else if is_user && sidx > last_user {
                                last_user = sidx;
                            }
                        }
                        return if removed {
                            Ok((None, true))
                        } else {
                            Ok((Some(raw.to_vec()), false))
                        };
                    }
                }
                let parsed = serde_json::from_slice::<Value>(raw).ok();
                let sidx = parsed
                    .as_ref()
                    .map(|v| num(&v["step_index"]))
                    .unwrap_or(-1_000_000_000);
                let removed = is_removed(sidx, keep, mode);
                if capture {
                    total_lines += 1;
                    if removed {
                        removed_count += 1;
                        if collect_leaks && leak_candidates.len() < 15 {
                            if let Some(v) = parsed.as_ref() {
                                if let Some(frag) = leak_fragment(txt(v, "content")) {
                                    leak_candidates.insert(frag);
                                }
                            }
                        }
                    } else if let Some(v) = parsed.as_ref() {
                        if kind(&v["type"]) == "user" && sidx > last_user {
                            last_user = sidx;
                        }
                        collect_protected_refs_from_value(v, &mut protected);
                    }
                }
                if removed {
                    Ok((None, true))
                } else {
                    Ok((Some(raw.to_vec()), false))
                }
            })?;
            if capture {
                captured_primary = true;
            }
        }
        let kept_count = total_lines.saturating_sub(removed_count);
        let mut rep = json!({
            "cid": cid,
            "keep_step": keep,
            "mode": mode,
            "preview_only": false,
            "transcript_lines_before": total_lines,
            "transcript_lines_removed": removed_count,
            "transcript_lines_kept": kept_count,
            "db_rows_before": total,
            "gen_metadata_removed": gen_deleted,
            "integrity_check": ["ok"],
            "db_rows_after": count,
            "db_max_idx_after": max_idx
        });
        let mdir = self.brain(cid).join("messages");
        let mut removed_msgs = Vec::new();
        let mut kept_msgs = Vec::new();
        for path in file_list(&mdir) {
            if path.extension().and_then(|e| e.to_str()) != Some("json")
                || path.file_name().and_then(|e| e.to_str()) == Some("read.json")
            {
                continue;
            }
            let Ok(bytes) = fs::read(&path) else {
                continue;
            };
            let Ok(msg) = serde_json::from_slice::<Value>(&bytes) else {
                continue;
            };
            if msg_step(&msg).is_some_and(|i| is_removed(i, keep, mode)) {
                remove_file_retry(&path)?;
                removed_msgs.push(msg);
            } else {
                kept_msgs.push(msg);
            }
        }
        let read_path = mdir.join("read.json");
        if read_path.is_file() {
            let mut obj = read_value(&read_path);
            if let Some(map) = obj.as_object_mut() {
                for m in &removed_msgs {
                    if let Some(id) = m["id"].as_str() {
                        map.remove(id);
                    }
                }
                atomic(&read_path, &serde_json::to_vec(&obj)?)?;
            }
        }
        rep["messages_removed"] = json!(removed_msgs.len());
        protected.extend(protected_refs(&[], &kept_msgs));
        let mut outs = 0;
        let mut tasks = 0;
        for path in file_list(&self.brain(cid).join("steps")) {
            if !path.is_dir() {
                continue;
            }
            let Some(idx) = path
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(|s| s.parse::<i64>().ok())
            else {
                continue;
            };
            if is_removed(idx, keep, mode) && !protected.contains(&idx) {
                remove_dir_all_retry(&path)?;
                outs += 1;
            }
        }
        for path in file_list(&self.brain(cid).join("tasks")) {
            if let Some(idx) = task_idx(&path) {
                if is_removed(idx, keep, mode) && !protected.contains(&idx) {
                    remove_file_retry(&path)?;
                    tasks += 1;
                }
            }
        }
        rep["steps_outputs_removed"] = json!(outs);
        rep["task_logs_removed"] = json!(tasks);
        match self.cut_summaries_with_last_user(cid, keep, mode, last_user, count) {
            Ok(()) => rep["summaries_updated"] = json!(true),
            Err(e) => {
                rep["summaries_updated"] = json!(false);
                rep["summaries_error"] = json!(e.to_string());
            }
        }
        Ok((rep, leak_candidates))
    }
    fn preview_cut(&self, cid: &str, idx: i64, mode: &str) -> Result<Value> {
        let keep = if mode == "tail" { idx - 1 } else { idx };
        let (data, _) = self.cached_entries(cid);
        let (precomputed, removed_count, sample_items) = match &data {
            CachedEntries::Indexed { path, rows, types } => {
                let mut count = 0usize;
                let mut sample = Vec::with_capacity(25);
                for row in rows.iter() {
                    if is_removed(row.step_index, keep, mode) {
                        count += 1;
                        if sample.len() < 25 {
                            sample.push(row);
                        }
                    }
                }
                (
                    Some((rows.len(), count)),
                    count,
                    self.read_indexed_rows(path, &sample, types),
                )
            }
            CachedEntries::Materialized { items } => {
                let mut count = 0usize;
                let mut sample = Vec::with_capacity(25);
                for item in items.iter() {
                    if is_removed(num(&item["step_index"]), keep, mode) {
                        count += 1;
                        if sample.len() < 25 {
                            sample.push(item.clone());
                        }
                    }
                }
                (None, count, sample)
            }
        };
        let (raw, _) = self.rollback_inner(cid, keep, mode, true, false, precomputed)?;
        let list:Vec<_>=sample_items.iter().map(|e|json!({"key":format!("#{}",num(&e["step_index"])),"label":e["label"],"text":txt(e,"text").replace('\n'," ").chars().take(140).collect::<String>()})).collect();
        Ok(
            json!({"report":{"provider":self.paths.id,"mode":mode,"steps_count":removed_count,"raw_count":raw["will_delete"]["db_rows"],"raw_label":"шагов в БД","bytes":null,"extra_label":format!("транскрипт: -{} / -0",raw["will_delete"]["transcript_lines"]),"steps_preview":list,"raw":raw},"revision":format!("{mode}:{keep}"),"writable":true,"hint":"Будут очищены SQLite-база steps, транскрипты, чанки, очередь сообщений, выводы инструментов и FTS5-индекс. Создаётся полная резервная копия."}),
        )
    }
    fn apply_cut(&self, cid: &str, idx: i64, mode: &str, ctx: &OpContext) -> Result<Value> {
        let keep = if mode == "tail" { idx - 1 } else { idx };
        let (guard, mut warns) = self.write_gate(cid)?;
        let backup = if ctx.auto_backup {
            ctx.phase("backup");
            Some(self.full_backup(cid, "web")?)
        } else {
            None
        };
        ctx.phase("cut");
        let result = self.rollback_inner(cid, keep, mode, false, backup.is_some(), None);
        drop(guard);
        let (mut rep, leak_samples) = match result {
            Ok(r) => r,
            Err(error) => {
                if let Some(b) = &backup {
                    self.restore(b).with_context(|| {
                        format!(
                            "Ошибка обрезки: {error}; восстановление не удалось. Копия: {}",
                            b.display()
                        )
                    })?;
                }
                return Err(error);
            }
        };
        rep["backup"] = json!(backup);
        rep["leaks"] = if backup.is_some() {
            ctx.phase("leak");
            json!(self.check_leak_samples(cid, leak_samples))
        } else {
            json!([])
        };
        let (hub_restarted, hub_pids) = self.maybe_auto_restart_hub(Some(cid), ctx, &mut warns);
        rep["warns"] = json!(warns);
        rep["hub_restarted"] = json!(hub_restarted);
        rep["hub_pids"] = json!(hub_pids);
        self.invalidate(Some(cid));
        ctx.phase("done");
        Ok(rep)
    }
    fn check_leak_samples(&self, cid: &str, samples: BTreeSet<String>) -> Vec<Value> {
        if samples.is_empty() {
            return Vec::new();
        }
        let mut targets = vec![
            self.brain(cid).join("logs/transcript.jsonl"),
            self.brain(cid).join("logs/transcript_full.jsonl"),
        ];
        targets.extend(
            file_list(&self.brain(cid).join("messages"))
                .into_iter()
                .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json")),
        );
        let mut leaks = Vec::new();
        for path in targets {
            let Ok(file) = File::open(&path) else {
                continue;
            };
            let mut reader = BufReader::with_capacity(256 * 1024, file);
            let mut found = BTreeSet::new();
            let mut buf = Vec::new();
            loop {
                buf.clear();
                let Ok(n) = reader.read_until(b'\n', &mut buf) else {
                    break;
                };
                if n == 0 {
                    break;
                }
                let line = String::from_utf8_lossy(&buf);
                for s in &samples {
                    if !found.contains(s.as_str()) && line.contains(s.as_str()) {
                        found.insert(s.clone());
                        leaks.push(json!([&path, s]));
                    }
                }
                if found.len() == samples.len() {
                    break;
                }
            }
        }
        if let Ok(con) = ro(&self.summaries()) {
            if table_exists(&con, "conversations_fts") {
                static TOKEN_RE: OnceLock<Regex> = OnceLock::new();
                let token_re = TOKEN_RE.get_or_init(|| Regex::new(r"[A-Za-zА-Яа-я0-9]+").unwrap());
                for sample in samples {
                    let words: Vec<_> = token_re
                        .find_iter(&sample)
                        .map(|m| m.as_str())
                        .filter(|s| s.chars().count() > 3)
                        .take(10)
                        .collect();
                    if words.len() < 3 {
                        continue;
                    }
                    let phrase = format!("\"{}\"", words.join(" "));
                    match con.query_row("SELECT count(*) FROM conversations_fts WHERE conversations_fts MATCH ? AND conversation_id=?",params![phrase,cid],|r|r.get::<_,i64>(0)){Ok(n)if n>0=>leaks.push(json!([format!("{} (FTS MATCH)",self.summaries().display()),sample.chars().take(60).collect::<String>()])),Err(e)=>{leaks.push(json!([format!("{} (проверка FTS не удалась)",self.summaries().display()),e.to_string()]));break;},_=>{}}
                }
            }
        }
        leaks
    }
    fn delete_steps(
        &self,
        cid: &str,
        targets: &BTreeSet<i64>,
        ctx: &OpContext,
        tag: &str,
    ) -> Result<Value> {
        ensure!(!targets.is_empty(), "Не выбраны шаги для удаления.");
        let (guard, mut warns) = self.write_gate(cid)?;
        let backup = if ctx.auto_backup {
            ctx.phase("backup");
            Some(self.full_backup(cid, tag)?)
        } else {
            None
        };
        ctx.phase("cut");
        let work = (|| -> Result<(usize, i64, Vec<String>)> {
            let mut con = rw(&self.db(cid))?;
            let tx = con.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            let mut db_deleted = 0usize;
            {
                let mut del_step = tx.prepare_cached("DELETE FROM steps WHERE idx=?")?;
                for &idx in targets {
                    db_deleted += del_step.execute([idx])?;
                }
            }
            if table_exists(&tx, "gen_metadata") {
                let rows = {
                    let mut s = tx.prepare("SELECT idx,data FROM gen_metadata")?;
                    let r = s
                        .query_map([], |r| {
                            Ok((
                                r.get::<_, i64>(0)?,
                                r.get::<_, Option<Vec<u8>>>(1)?.unwrap_or_default(),
                            ))
                        })?
                        .collect::<std::result::Result<Vec<_>, _>>()?;
                    r
                };
                let mut del_gen = tx.prepare_cached("DELETE FROM gen_metadata WHERE idx=?")?;
                for (gidx, data) in rows {
                    let attrs = gen_attrs(&data);
                    let last = attrs
                        .get("last_step_index")
                        .and_then(|s| s.parse::<i64>().ok())
                        .unwrap_or(-1);
                    if targets.contains(&last) {
                        del_gen.execute([gidx])?;
                    }
                }
            }
            let integrity: String = tx.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
            ensure!(integrity == "ok", "integrity_check fail: {integrity}");
            let db_count: i64 = tx.query_row("SELECT count(*) FROM steps", [], |r| r.get(0))?;
            let db_last_user: i64 = tx
                .query_row(
                    "SELECT COALESCE(MAX(idx), -1) FROM steps WHERE step_type = 14",
                    [],
                    |r| r.get(0),
                )
                .unwrap_or(-1);
            tx.commit()?;
            wal_checkpoint_passive(&con);
            drop(con);

            let mut last_user = db_last_user;
            let mut protected = BTreeSet::new();
            let mut transcript_captured = false;
            for name in ["transcript_full.jsonl", "transcript.jsonl"] {
                let p = self.brain(cid).join("logs").join(name);
                if !p.exists() {
                    continue;
                }
                let capture = !transcript_captured;
                let chunks = self
                    .brain(cid)
                    .join("logs/chunks")
                    .join(name.trim_end_matches(".jsonl"));
                rewrite_transcript_streaming(&p, &chunks, true, |raw| {
                    let needs_refs = capture
                        && (crate::jsonl::contains_bytes(raw, b"steps/")
                            || crate::jsonl::contains_bytes(raw, b"steps\\/")
                            || crate::jsonl::contains_bytes(raw, b"task-"));
                    let fast =
                        if !needs_refs && (!capture || !crate::jsonl::contains_backslash_u(raw)) {
                            raw_step_info(raw)
                        } else {
                            None
                        };
                    if let Some((sidx, is_user)) = fast {
                        if targets.contains(&sidx) {
                            return Ok((None, true));
                        }
                        if capture && is_user && sidx > last_user {
                            last_user = sidx;
                        }
                        return Ok((Some(raw.to_vec()), false));
                    }
                    if let Ok(v) = serde_json::from_slice::<Value>(raw) {
                        let sidx = num(&v["step_index"]);
                        if targets.contains(&sidx) {
                            return Ok((None, true));
                        }
                        if capture {
                            if kind(&v["type"]) == "user" && sidx > last_user {
                                last_user = sidx;
                            }
                            collect_protected_refs_from_value(&v, &mut protected);
                        }
                    }
                    Ok((Some(raw.to_vec()), false))
                })?;
                if capture {
                    transcript_captured = true;
                }
            }

            let mdir = self.brain(cid).join("messages");
            let mut removed_msgs = Vec::new();
            let mut kept_msgs = Vec::new();
            for path in file_list(&mdir) {
                if path.extension().and_then(|e| e.to_str()) != Some("json")
                    || path.file_name().and_then(|e| e.to_str()) == Some("read.json")
                {
                    continue;
                }
                let Ok(bytes) = fs::read(&path) else {
                    continue;
                };
                let Ok(msg) = serde_json::from_slice::<Value>(&bytes) else {
                    continue;
                };
                if msg_step(&msg).is_some_and(|i| targets.contains(&i)) {
                    remove_file_retry(&path)?;
                    removed_msgs.push(msg);
                } else {
                    kept_msgs.push(msg);
                }
            }
            let read_path = mdir.join("read.json");
            if read_path.is_file() && !removed_msgs.is_empty() {
                let mut obj = read_value(&read_path);
                if let Some(map) = obj.as_object_mut() {
                    for m in &removed_msgs {
                        if let Some(id) = m["id"].as_str() {
                            map.remove(id);
                        }
                    }
                    atomic(&read_path, &serde_json::to_vec(&obj)?)?;
                }
            }

            protected.extend(protected_refs(&[], &kept_msgs));
            for path in file_list(&self.brain(cid).join("steps")) {
                if !path.is_dir() {
                    continue;
                }
                let Some(idx) = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .and_then(|s| s.parse::<i64>().ok())
                else {
                    continue;
                };
                if targets.contains(&idx) && !protected.contains(&idx) {
                    remove_dir_all_retry(&path)?;
                }
            }
            for path in file_list(&self.brain(cid).join("tasks")) {
                if let Some(idx) = task_idx(&path) {
                    if targets.contains(&idx) && !protected.contains(&idx) {
                        remove_file_retry(&path)?;
                    }
                }
            }

            let last_user = last_user.max(0);
            if self.summaries().exists() {
                let mut scon = rw(&self.summaries())?;
                let stx =
                    scon.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                let rows = {
                    let mut s = stx.prepare(
                        "SELECT rowid,raw_summary FROM conversation_summaries WHERE conversation_id=?",
                    )?;
                    let v = s
                        .query_map([cid], |r| {
                            Ok((
                                r.get::<_, i64>(0)?,
                                r.get::<_, Option<Vec<u8>>>(1)?.unwrap_or_default(),
                            ))
                        })?
                        .collect::<std::result::Result<Vec<_>, _>>()?;
                    v
                };
                {
                    let mut upd_sum = stx.prepare_cached(
                        "UPDATE conversation_summaries SET step_count=?,last_user_input_step_index=?,raw_summary=? WHERE rowid=?",
                    )?;
                    for (rowid, raw) in rows {
                        let mut changes = BTreeMap::from([(2, db_count.max(0) as u64)]);
                        changes.insert(16, last_user as u64);
                        upd_sum.execute(params![
                            db_count,
                            last_user,
                            pbwire::patch_varints(&raw, &changes),
                            rowid
                        ])?;
                    }
                }
                if table_exists(&stx, "conversations_fts") {
                    let frows = {
                        let mut s = stx.prepare("SELECT rowid,user_step_byte_offsets,agent_step_byte_offsets,user_body,agent_body FROM conversations_fts WHERE conversation_id=?")?;
                        let v = s
                            .query_map([cid], |r| {
                                Ok((
                                    r.get::<_, i64>(0)?,
                                    r.get::<_, SqlValue>(1)?,
                                    r.get::<_, SqlValue>(2)?,
                                    r.get::<_, SqlValue>(3)?,
                                    r.get::<_, SqlValue>(4)?,
                                ))
                            })?
                            .collect::<std::result::Result<Vec<_>, _>>()?;
                        v
                    };
                    let mut del_fts =
                        stx.prepare_cached("DELETE FROM conversations_fts WHERE rowid=?")?;
                    let mut upd_fts = stx.prepare_cached(
                        "UPDATE conversations_fts SET user_step_byte_offsets=?,agent_step_byte_offsets=?,user_body=?,agent_body=? WHERE rowid=?",
                    )?;
                    for (rowid, uoff, aoff, ubody, abody) in frows {
                        let (nuoff, nubody, u_changed, u_empty) =
                            prune_fts_body(&uoff, &ubody, targets)?;
                        let (naoff, nabody, a_changed, a_empty) =
                            prune_fts_body(&aoff, &abody, targets)?;
                        if u_changed || a_changed {
                            if u_empty && a_empty {
                                del_fts.execute([rowid])?;
                            } else {
                                upd_fts.execute(params![nuoff, naoff, nubody, nabody, rowid])?;
                            }
                        }
                    }
                }
                stx.commit()?;
                wal_checkpoint_passive(&scon);
            }
            update_summaries_proto_counts(
                &self.summaries_proto_path(),
                cid,
                db_count.max(0) as u64,
                last_user as u64,
            )?;
            let deleted_keys: Vec<String> = targets.iter().map(|i| i.to_string()).collect();
            Ok((db_deleted, db_count, deleted_keys))
        })();
        drop(guard);
        let (db_deleted, db_count, deleted_keys) = match work {
            Ok(v) => v,
            Err(error) => {
                if let Some(b) = &backup {
                    self.restore(b).with_context(|| {
                        format!(
                            "Ошибка удаления: {error}; восстановление не удалось. Копия: {}",
                            b.display()
                        )
                    })?;
                }
                return Err(error);
            }
        };
        let (hub_restarted, hub_pids) = self.maybe_auto_restart_hub(Some(cid), ctx, &mut warns);
        self.invalidate(Some(cid));
        ctx.phase("done");
        Ok(json!({
            "cid": cid,
            "provider": self.paths.id,
            "deleted_count": deleted_keys.len(),
            "deleted_keys": deleted_keys,
            "db_rows_removed": db_deleted,
            "db_rows_after": db_count,
            "backup": backup,
            "warns": warns,
            "hub_restarted": hub_restarted,
            "hub_pids": hub_pids
        }))
    }
    fn delete_conv(&self, cid: &str, ctx: &OpContext) -> Result<Value> {
        let (guard, mut warns) = self.write_gate(cid)?;
        let mut guard = Some(guard);
        let (mut hub_restarted, mut hub_pids) = (false, Vec::new());
        let mut pre_restarted = false;
        guard.take();
        let force_hub = cfg!(windows) && self.is_effective_live_unlocked(cid);
        if ctx.auto_restart_hub || force_hub {
            let (restarted, pre_pids) = self.restart_hub_with_flag(Some(cid), true, &mut warns);
            pre_restarted = restarted;
            hub_restarted = restarted;
            hub_pids = pre_pids;
        }
        let (backup, db_moved) = if ctx.auto_backup {
            ctx.phase("backup");
            let (bdir, moved_db, _) = self.move_backup_for_delete(cid)?;
            (Some(bdir), moved_db)
        } else {
            (None, false)
        };
        ctx.phase("cut");
        let result = (|| -> Result<()> {
            for suffix in ["", "-wal", "-shm"] {
                if suffix.is_empty() && db_moved {
                    continue;
                }
                let p = PathBuf::from(format!("{}{suffix}", self.db(cid).display()));
                remove_file_retry(&p)?;
            }
            let brain = self.paths.root.join("brain").join(cid);
            remove_dir_all_retry(&brain)?;
            remove_file_retry(&self.annotation(cid))?;
            remove_file_retry(&self.chapter_title_path(cid))?;
            if self.summaries().is_file() {
                let mut con = rw(&self.summaries())?;
                let tx = con.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                tx.execute(
                    "DELETE FROM conversation_summaries WHERE conversation_id=?",
                    [cid],
                )?;
                if table_exists(&tx, "conversations_fts") {
                    tx.execute(
                        "DELETE FROM conversations_fts WHERE conversation_id=?",
                        [cid],
                    )?;
                }
                if table_exists(&tx, "conversation_parents") {
                    tx.execute(
                        "DELETE FROM conversation_parents WHERE conversation_id=? OR parent_id=?",
                        params![cid, cid],
                    )?;
                }
                tx.commit()?;
            }
            remove_from_summaries_proto(&self.summaries_proto_path(), cid)?;
            wal_checkpoint_truncate(&self.summaries());
            Ok(())
        })();
        if let Err(error) = result {
            if let Some(b) = &backup {
                self.restore(b).with_context(|| {
                    format!(
                        "Ошибка удаления: {error}; восстановление не удалось. Копия: {}",
                        b.display()
                    )
                })?;
            }
            #[cfg(windows)]
            if is_win_sharing_or_access_error(&error) {
                return Err(error).with_context(|| {
                    format!(
                        "Файлы диалога {} удерживаются процессом language_server.exe. Перезапустите Hub или включите «Авто-рестарт Antigravity Hub».",
                        self.paths.name
                    )
                });
            }
            return Err(error);
        }
        let presence = self.paths.root.join("presence").join(format!("{cid}.lock"));
        if presence.exists() {
            let _ = remove_file_retry(&presence);
        }
        self.live_unlocked
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(cid);
        self.invalidate(Some(cid));
        if pre_restarted {
            wal_checkpoint_truncate(&self.summaries());
        } else if ctx.auto_restart_hub {
            let (post_restarted, post_pids) =
                self.maybe_auto_restart_hub(Some(cid), ctx, &mut warns);
            hub_restarted = hub_restarted || post_restarted;
            for pid in post_pids {
                if !hub_pids.contains(&pid) {
                    hub_pids.push(pid);
                }
            }
        } else {
            wal_checkpoint_truncate(&self.summaries());
        }
        self.invalidate(Some(cid));
        ctx.phase("done");
        Ok(
            json!({"deleted":cid,"provider":self.paths.id,"backup":backup,"warns":warns,"hub_restarted":hub_restarted,"hub_pids":hub_pids}),
        )
    }
}

fn table_exists(con: &Connection, name: &str) -> bool {
    con.query_row(
        "SELECT 1 FROM sqlite_master WHERE type='table' AND name=?",
        [name],
        |_| Ok(()),
    )
    .optional()
    .ok()
    .flatten()
    .is_some()
}
fn gen_attrs(data: &[u8]) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for f in parse_fields(data) {
        if f.number != 1 || f.wire_type != 2 {
            continue;
        }
        for attr in parse_fields(f.bytes().unwrap()) {
            if attr.number != 20 || attr.wire_type != 2 {
                continue;
            }
            let pair = parse_fields(attr.bytes().unwrap());
            if pair.len() >= 2 {
                if let (Some(k), Some(v)) = (pair[0].bytes(), pair[1].bytes()) {
                    map.insert(
                        String::from_utf8_lossy(k).into_owned(),
                        String::from_utf8_lossy(v).into_owned(),
                    );
                }
            }
        }
    }
    map
}
fn is_removed(idx: i64, keep: i64, mode: &str) -> bool {
    if mode == "tail" {
        idx > keep
    } else {
        idx < keep
    }
}
fn msg_step(v: &Value) -> Option<i64> {
    let n = &v["sourceMetadata"]["tool"]["stepIndex"];
    if n.is_null() {
        None
    } else {
        Some(num(n))
    }
}
fn task_idx(p: &Path) -> Option<i64> {
    p.file_name()?
        .to_str()?
        .strip_prefix("task-")?
        .strip_suffix(".log")?
        .parse()
        .ok()
}
fn protected_refs(kept: &[Value], messages: &[Value]) -> BTreeSet<i64> {
    static STEP_RE: OnceLock<Regex> = OnceLock::new();
    static TASK_RE: OnceLock<Regex> = OnceLock::new();
    let step = STEP_RE.get_or_init(|| Regex::new(r"steps/(\d+)/output\.txt").unwrap());
    let task = TASK_RE.get_or_init(|| Regex::new(r"task-(\d+)\.log").unwrap());
    let mut out = BTreeSet::new();
    for e in kept.iter().chain(messages) {
        let text = format!(
            "{}\n{}",
            txt(e, "content"),
            e.get("tool_calls")
                .map(Value::to_string)
                .unwrap_or_default()
        );
        for re in [step, task] {
            for c in re.captures_iter(&text) {
                if let Ok(n) = c[1].parse() {
                    out.insert(n);
                }
            }
        }
    }
    out
}
fn prune_fts_body(
    offsets: &SqlValue,
    body: &SqlValue,
    removed: &BTreeSet<i64>,
) -> Result<(SqlValue, SqlValue, bool, bool)> {
    let Ok(offs) = serde_json::from_slice::<Vec<Vec<Value>>>(&sql_bytes(offsets)) else {
        return Ok((offsets.clone(), body.clone(), false, false));
    };
    let mut parsed: Vec<(i64, usize, Value)> = offs
        .into_iter()
        .filter(|o| o.len() >= 2)
        .map(|o| (num(&o[0]), num(&o[1]).max(0) as usize, o[0].clone()))
        .collect();
    if !parsed.iter().any(|(step, _, _)| removed.contains(step)) {
        return Ok((offsets.clone(), body.clone(), false, parsed.is_empty()));
    }
    parsed.sort_by_key(|&(_, off, _)| off);
    let bytes = sql_bytes(body);
    let mut new_body = Vec::with_capacity(bytes.len());
    let mut new_offsets: Vec<Vec<Value>> = Vec::with_capacity(parsed.len());
    if let Some(&(_, first_off, _)) = parsed.first() {
        let prefix_end = first_off.min(bytes.len());
        new_body.extend_from_slice(&bytes[..prefix_end]);
    }
    for i in 0..parsed.len() {
        let (step, start, ref step_val) = parsed[i];
        let seg_start = start.min(bytes.len());
        let seg_end = parsed
            .get(i + 1)
            .map(|&(_, next, _)| next.min(bytes.len()))
            .unwrap_or(bytes.len())
            .max(seg_start);
        if removed.contains(&step) {
            continue;
        }
        new_offsets.push(vec![step_val.clone(), json!(new_body.len() as i64)]);
        new_body.extend_from_slice(&bytes[seg_start..seg_end]);
    }
    let is_empty = new_offsets.is_empty();
    Ok((
        SqlValue::Text(serde_json::to_string(&new_offsets)?),
        body_like(body, new_body),
        true,
        is_empty,
    ))
}
fn cut_fts_body(
    offsets: &SqlValue,
    body: &SqlValue,
    keep: i64,
    mode: &str,
) -> Result<(SqlValue, SqlValue)> {
    let Ok(offs) = serde_json::from_slice::<Vec<Vec<Value>>>(&sql_bytes(offsets)) else {
        return Ok((offsets.clone(), body.clone()));
    };
    let bytes = sql_bytes(body);
    let retained: Vec<_> = offs
        .iter()
        .filter(|o| o.len() >= 2 && !is_removed(num(&o[0]), keep, mode))
        .cloned()
        .collect();
    if retained.len() == offs.len() {
        return Ok((offsets.clone(), body.clone()));
    }
    let (new_offsets, new_body) = if mode == "tail" {
        let end = offs
            .iter()
            .filter(|o| o.len() >= 2 && is_removed(num(&o[0]), keep, mode))
            .map(|o| num(&o[1]).max(0) as usize)
            .min()
            .unwrap_or(bytes.len())
            .min(bytes.len());
        (
            retained
                .into_iter()
                .filter(|o| num(&o[1]) < end as i64)
                .collect::<Vec<_>>(),
            bytes[..end].to_vec(),
        )
    } else {
        let start = retained
            .iter()
            .map(|o| num(&o[1]).max(0) as usize)
            .min()
            .unwrap_or(bytes.len())
            .min(bytes.len());
        (
            retained
                .into_iter()
                .map(|o| vec![o[0].clone(), json!(num(&o[1]) - start as i64)])
                .collect(),
            bytes[start..].to_vec(),
        )
    };
    Ok((
        SqlValue::Text(serde_json::to_string(&new_offsets)?),
        body_like(body, new_body),
    ))
}

impl AntigravityProvider {
    fn backup_title(&self, dir: &Path, cid: &str, live: &BTreeMap<String, String>) -> String {
        if let Some(title) = live.get(cid).filter(|s| !s.trim().is_empty()) {
            return title.clone();
        }
        ro_meta(&dir.join("conversation_summaries.db"))
            .ok()
            .and_then(|con| {
                con.query_row(
                    "SELECT title FROM conversation_summaries WHERE conversation_id=?",
                    [cid],
                    |r| r.get::<_, SqlValue>(0),
                )
                .ok()
            })
            .map(|v| sql_text(&v).trim().to_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| cid.to_owned())
    }
    fn backup_transcript(dir: &Path, cid: &str) -> Option<PathBuf> {
        let logs = dir.join("brain").join(cid).join(".system_generated/logs");
        ["transcript_full.jsonl", "transcript.jsonl"]
            .iter()
            .map(|s| logs.join(s))
            .find(|p| p.is_file())
    }
    fn backups(&self, cid: Option<&str>) -> Result<Value> {
        let titles = self.titles();
        let dirs = if let Some(id) = cid {
            safe_id(id)?;
            vec![self.paths.backup_root.join(id)]
        } else {
            let mut d = file_list(&self.paths.backup_root);
            d.reverse();
            d
        };
        let work = |cdir: &PathBuf| -> Option<(Value, usize, u64)> {
            if !cdir.is_dir() {
                return None;
            }
            let id = cdir.file_name()?.to_str()?;
            let mut rows = Vec::new();
            let mut title = titles.get(id).cloned().unwrap_or_default();
            let mut snapshots = file_list(cdir);
            snapshots.reverse();
            let mut gcount = 0usize;
            let mut gbytes = 0u64;
            for dir in snapshots {
                if !dir.is_dir() {
                    continue;
                }
                let bytes = crate::storage::cached_backup_size(&dir);
                gcount += 1;
                gbytes += bytes;
                let meta = read_value(&dir.join("backup.meta.json"));
                if title.is_empty() {
                    if let Some(mt) = meta["title"].as_str().filter(|s| !s.trim().is_empty()) {
                        title = mt.to_owned();
                    } else {
                        let t = self.backup_title(&dir, id, &BTreeMap::new());
                        if t != id {
                            title = t;
                        }
                    }
                }
                let restorable = dir.join(format!("{id}.db")).is_file()
                    && dir.join("backup.meta.json").is_file();
                rows.push(json!({"provider":self.paths.id,"cid":id,"dir":dir,"name":dir.file_name().and_then(|n|n.to_str()).unwrap_or_default(),"size":bytes,"meta":meta,"restorable":restorable,"inspectable":Self::backup_transcript(&dir,id).is_some()||dir.join(format!("{id}.db")).is_file(),"reason":""}));
            }
            if rows.is_empty() {
                return None;
            }
            Some((
                json!({"provider":self.paths.id,"cid":id,"title":if title.is_empty(){id.to_owned()}else{title},"backups":rows}),
                gcount,
                gbytes,
            ))
        };
        let results: Vec<_> = if dirs.len() >= 4 {
            crate::jsonl::parallel_for_each(&dirs, work)
        } else {
            dirs.iter().map(work).collect()
        };
        let mut groups = Vec::new();
        let mut total_count = 0usize;
        let mut total_bytes = 0u64;
        for (group, gcount, gbytes) in results.into_iter().flatten() {
            groups.push(group);
            total_count += gcount;
            total_bytes += gbytes;
        }
        Ok(
            json!({"groups":groups,"root":self.paths.backup_root,"total_count":total_count,"total_bytes":total_bytes}),
        )
    }
    fn backup_entries(&self, dir: &Path, d: &Value) -> Result<Value> {
        let p = self.validate_backup(dir)?;
        let meta = read_value(&p.join("backup.meta.json"));
        let cid = meta["conversation_id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .or_else(|| {
                p.parent()
                    .and_then(Path::file_name)
                    .and_then(|n| n.to_str())
            })
            .ok_or_else(|| anyhow!("В копии не найден ID диалога"))?;
        safe_id(cid)?;
        let mut flat = Vec::new();
        if let Some(path) = Self::backup_transcript(&p, cid) {
            let empty_types = HashMap::new();
            visit_jsonl_values(&path, |e| {
                let mut item = self.entry(&e, &empty_types, true);
                truncate_preview_item(&mut item);
                flat.push(item);
                true
            });
        } else if p.join(format!("{cid}.db")).is_file() {
            let con = ro(&p.join(format!("{cid}.db")))?;
            let mut stmt =
                con.prepare("SELECT idx,step_type,step_payload FROM steps ORDER BY idx")?;
            for row in stmt.query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, Option<Vec<u8>>>(2)?.unwrap_or_default(),
                ))
            })? {
                let (idx, stype, payload) = row?;
                let k = kind_num(stype);
                let summary = payload_summary(stype, &payload);
                let tool = txt(&summary, "tool");
                let mut item = json!({"key":idx.to_string(),"step_index":idx,"kind":k,"subtype":k,"label":self.label(k),"text":if txt(&summary,"text").is_empty(){txt(&summary,"args")}else{txt(&summary,"text")},"ts":"","tool":if tool.is_empty(){Value::Null}else{json!(tool)},"status":null,"in_db":true,"actions":[]});
                truncate_preview_item(&mut item);
                flat.push(item);
            }
        }
        let (window, msgs, total, start, has_newer) = self.page(&flat, d);
        let mut resp = json!({"provider":self.paths.id,"cid":cid,"backup_dir":p,"backup_name":p.file_name().and_then(|n|n.to_str()),"title":self.backup_title(&p,cid,&self.titles()),"readonly":true,"turns":if window.is_empty(){json!([])}else{json!([{ "items":window }])},"page_msgs":msgs,"total_label":format!("записей: {total}"),"cursor":if start>0{json!(start.to_string())}else{Value::Null},"has_more":start>0,"writable":false});
        if has_newer {
            resp["has_newer"] = json!(true);
        }
        Ok(resp)
    }
    fn db_history_fallback(&self, cid: &str) -> Vec<Value> {
        let Ok(con) = ro(&self.db(cid)) else {
            return Vec::new();
        };
        let Ok(mut stmt) =
            con.prepare("SELECT idx,step_type,metadata,step_payload FROM steps ORDER BY idx")
        else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, Option<Vec<u8>>>(2)?.unwrap_or_default(),
                r.get::<_, Option<Vec<u8>>>(3)?.unwrap_or_default(),
            ))
        }) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (idx, stype, metadata, payload) in rows.flatten() {
            let seconds = bytes_at(&metadata, &[1])
                .and_then(|b| {
                    parse_fields(&b)
                        .iter()
                        .find(|f| f.number == 1 && f.wire_type == 0)
                        .and_then(|f| f.varint())
                })
                .unwrap_or(0);
            let iso = if seconds > 946_684_800 {
                DateTime::from_timestamp(seconds as i64, 0)
                    .map(|d| d.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true))
                    .unwrap_or_default()
            } else {
                String::new()
            };
            if stype == 14 {
                if let Some(text) = string_at(&payload, &[19, 2]).filter(|s| !s.trim().is_empty()) {
                    out.push(json!({"step_index":idx,"type":"USER_INPUT","content":text,"created_at":iso,"status":"DONE"}));
                }
            } else if stype == 15 {
                let text = string_at(&payload, &[20, 8])
                    .filter(|s| !s.is_empty())
                    .or_else(|| string_at(&payload, &[20, 1]))
                    .unwrap_or_default();
                let think = string_at(&payload, &[20, 3]).unwrap_or_default();
                if !text.trim().is_empty() || !think.trim().is_empty() {
                    out.push(json!({"step_index":idx,"type":"PLANNER_RESPONSE","content":text,"thinking":think,"created_at":iso,"status":"DONE"}));
                }
            }
        }
        out
    }
    fn export_chat(&self, cid: &str, include_tools: bool) -> Result<Value> {
        let mut title = String::new();
        let mut directory = String::new();
        let mut raw_size = size(&self.db(cid));
        let source = self.history_path(cid);
        if source.is_file() {
            raw_size += size(&source);
        }
        if let Ok(con) = ro(&self.summaries()) {
            if let Ok((t, w)) = con.query_row(
                "SELECT title,workspace_uris FROM conversation_summaries WHERE conversation_id=?",
                [cid],
                |r| Ok((r.get::<_, SqlValue>(0)?, r.get::<_, SqlValue>(1)?)),
            ) {
                title = sql_text(&t).trim().to_owned();
                if let Ok(uris) = serde_json::from_str::<Vec<String>>(&sql_text(&w)) {
                    if let Some(first) = uris.first() {
                        let uri = percent_decode(first);
                        if uri.starts_with("file:///") {
                            directory = if uri.as_bytes().get(9) == Some(&b':') {
                                uri[8..].to_owned()
                            } else {
                                uri[7..].to_owned()
                            };
                        }
                    }
                }
            }
        }
        let mut history = self.read_history(cid);
        if history.is_empty() && self.db(cid).is_file() {
            history = self.db_history_fallback(cid);
        }
        let mut entries = Vec::new();
        for e in history {
            let k = kind(&e["type"]);
            let mut text = txt(&e, "content").to_owned();
            if k == "user" {
                text = clean_user(&text);
            }
            let thinking = txt(&e, "thinking").trim();
            if k == "assistant" && !thinking.is_empty() && include_tools {
                entries.push(json!({"kind":"tool","subtype":"thinking","label":"thinking","text":thinking,"ts":txt(&e,"created_at"),"tool":"thinking","status":"ok","code":""}));
            }
            let tools = tool_names(&e);
            if k == "assistant" && !tools.is_empty() {
                if !text.trim().is_empty() {
                    entries.push(json!({"kind":"assistant","subtype":"planner_response","label":"assistant","text":text,"ts":txt(&e,"created_at"),"tool":Value::Null,"status":e["status"],"code":""}));
                }
                if include_tools {
                    if let Some(calls) = e["tool_calls"].as_array() {
                        for call in calls {
                            let cname = txt(call, "name");
                            if cname.is_empty() {
                                continue;
                            }
                            let args = call
                                .get("args")
                                .filter(|v| !v.is_null())
                                .or_else(|| call.get("arguments").filter(|v| !v.is_null()))
                                .cloned()
                                .unwrap_or_else(|| json!({}));
                            let args_text = if let Some(s) = args.as_str() {
                                s.to_owned()
                            } else {
                                serde_json::to_string(&args).unwrap_or_else(|_| "{}".into())
                            };
                            entries.push(json!({"kind":"tool","subtype":"tool_use","label":cname,"text":args_text,"ts":txt(&e,"created_at"),"tool":cname,"status":e["status"],"code":""}));
                        }
                    }
                }
                continue;
            }
            if k == "tool" && tools.is_empty() {
                if !text.trim().is_empty() {
                    let st = if e["error"].is_null() {
                        e["status"].clone()
                    } else {
                        json!("error")
                    };
                    entries.push(json!({"kind":"tool","subtype":"tool_result","label":"tool_result","text":text,"ts":txt(&e,"created_at"),"tool":"tool_result","status":st,"code":""}));
                }
                continue;
            }
            if text.trim().is_empty() && tools.is_empty() {
                continue;
            }
            entries.push(json!({"kind":k,"subtype":e["type"].as_str().filter(|s|!s.is_empty()).unwrap_or(k).to_lowercase(),"label":if tools.is_empty(){k.to_owned()}else{tools.iter().take(3).cloned().collect::<Vec<_>>().join(", ")},"text":text,"ts":txt(&e,"created_at"),"tool":if tools.is_empty(){Value::Null}else{json!(tools.join(", "))},"status":e["status"],"code":""}));
        }
        entries.retain(|e| {
            if include_tools {
                !txt(e, "text").trim().is_empty() || !e["tool"].is_null()
            } else {
                matches!(txt(e, "kind"), "user" | "assistant" | "compact")
                    && !txt(e, "text").trim().is_empty()
            }
        });
        let title = if !title.trim().is_empty() {
            title.trim().chars().take(140).collect::<String>()
        } else {
            entries
                .iter()
                .find(|e| txt(e, "kind") == "user" && !txt(e, "text").trim().is_empty())
                .map(|e| {
                    txt(e, "text")
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ")
                        .chars()
                        .take(90)
                        .collect()
                })
                .unwrap_or_else(|| "Imported chat".to_owned())
        };
        let timestamps: Vec<_> = entries
            .iter()
            .map(|e| txt(e, "ts"))
            .filter(|s| !s.is_empty())
            .collect();
        let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true);
        let created = timestamps.first().copied().unwrap_or(&now).to_owned();
        let updated = timestamps.last().copied().unwrap_or(&now).to_owned();
        Ok(
            json!({"meta":{"source_provider":self.paths.id,"source_id":cid,"title":title,"directory":directory,"created_at":created,"updated_at":updated,"raw_size":raw_size},"entries":entries}),
        )
    }
}

const AG_FIXED_LABELS: [&str; 12] = [
    "Вы",
    "Инструмент",
    "Инструмент: ",
    "Компакция",
    "Система",
    "Ошибка",
    "Прочее",
    "Размышления",
    "Вывод инструмента",
    "Вывод инструмента: ",
    "[thinking]",
    "Antigravity CLI",
];

impl Provider for AntigravityProvider {
    fn paths(&self) -> &ProviderPaths {
        &self.paths
    }
    fn visit_entries_hinted(
        &self,
        cid: &str,
        hint: &SearchHint<'_>,
        f: &mut dyn FnMut(EntryRef<'_>) -> bool,
    ) -> Result<()> {
        let active = !AG_FIXED_LABELS.iter().any(|t| (hint.text_may_match)(t))
            && !(hint.text_may_match)(&self.paths.name)
            && !hint.shares_char(":(+)")
            && hint.token.first() != Some(&' ')
            && hint.token.last() != Some(&' ');
        if !active {
            return self.visit_entries(cid, f);
        }
        safe_id(cid)?;
        let history_path = self.history_path(cid);
        if history_path.is_file() {
            let mut has_lines = false;
            visit_jsonl_values_filtered(
                &history_path,
                |raw| {
                    has_lines = true;
                    (hint.raw_may_match)(raw)
                },
                |e| {
                    let (idx, _, k, subtype, label, text, _) = self.entry_fields(&e);
                    let key_s = idx.to_string();
                    let entry = EntryRef {
                        key: &key_s,
                        kind: k,
                        subtype: &subtype,
                        label: &label,
                        ts: txt(&e, "created_at"),
                        text: &text,
                    };
                    f(entry)
                },
            );
            if has_lines {
                return Ok(());
            }
        }
        self.visit_entries(cid, f)
    }
    fn visit_entries(&self, cid: &str, f: &mut dyn FnMut(EntryRef<'_>) -> bool) -> Result<()> {
        safe_id(cid)?;
        let history_path = self.history_path(cid);
        let mut visited_any = false;
        let mut stopped = false;
        if history_path.is_file() {
            visit_jsonl_values(&history_path, |e| {
                visited_any = true;
                let (idx, _, k, subtype, label, text, _) = self.entry_fields(&e);
                let key_s = idx.to_string();
                let entry = EntryRef {
                    key: &key_s,
                    kind: k,
                    subtype: &subtype,
                    label: &label,
                    ts: txt(&e, "created_at"),
                    text: &text,
                };
                if !f(entry) {
                    stopped = true;
                    return false;
                }
                true
            });
        }
        if !visited_any && !stopped && self.db(cid).is_file() {
            if let Ok(con) = ro(&self.db(cid)) {
                if let Ok(mut stmt) = con
                    .prepare("SELECT idx,step_type,metadata,step_payload FROM steps ORDER BY idx")
                {
                    if let Ok(mut rows) = stmt.query([]) {
                        while let Ok(Some(r)) = rows.next() {
                            let Ok(idx) = r.get::<_, i64>(0) else {
                                continue;
                            };
                            let Ok(stype) = r.get::<_, i64>(1) else {
                                continue;
                            };
                            let metadata = r
                                .get::<_, Option<Vec<u8>>>(2)
                                .ok()
                                .flatten()
                                .unwrap_or_default();
                            let payload = r
                                .get::<_, Option<Vec<u8>>>(3)
                                .ok()
                                .flatten()
                                .unwrap_or_default();
                            let seconds = bytes_at(&metadata, &[1])
                                .and_then(|b| {
                                    parse_fields(&b)
                                        .iter()
                                        .find(|f| f.number == 1 && f.wire_type == 0)
                                        .and_then(|f| f.varint())
                                })
                                .unwrap_or(0);
                            let iso = if seconds > 946_684_800 {
                                DateTime::from_timestamp(seconds as i64, 0)
                                    .map(|d| d.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true))
                                    .unwrap_or_default()
                            } else {
                                String::new()
                            };
                            let synth = if stype == 14 {
                                string_at(&payload, &[19, 2])
                                    .filter(|s| !s.trim().is_empty())
                                    .map(|text| {
                                        json!({"step_index":idx,"type":"USER_INPUT","content":text,"created_at":iso,"status":"DONE"})
                                    })
                            } else if stype == 15 {
                                let text = string_at(&payload, &[20, 8])
                                    .filter(|s| !s.is_empty())
                                    .or_else(|| string_at(&payload, &[20, 1]))
                                    .unwrap_or_default();
                                let think = string_at(&payload, &[20, 3]).unwrap_or_default();
                                (!text.trim().is_empty() || !think.trim().is_empty()).then(|| {
                                    json!({"step_index":idx,"type":"PLANNER_RESPONSE","content":text,"thinking":think,"created_at":iso,"status":"DONE"})
                                })
                            } else {
                                let text = service_text(stype, &payload)
                                    .map(|(_, s)| s)
                                    .unwrap_or_else(|| {
                                        let summary = payload_summary(stype, &payload);
                                        if txt(&summary, "text").is_empty() {
                                            txt(&summary, "args").to_owned()
                                        } else {
                                            txt(&summary, "text").to_owned()
                                        }
                                    });
                                (!text.trim().is_empty()).then(|| {
                                    json!({"step_index":idx,"type":step_name(stype),"content":text,"created_at":iso,"status":"DONE"})
                                })
                            };
                            if let Some(v) = synth {
                                let (eidx, _, k, subtype, label, text, _) = self.entry_fields(&v);
                                let key_s = eidx.to_string();
                                let entry = EntryRef {
                                    key: &key_s,
                                    kind: k,
                                    subtype: &subtype,
                                    label: &label,
                                    ts: txt(&v, "created_at"),
                                    text: &text,
                                };
                                if !f(entry) {
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }
    fn visit_entry_sizes(&self, cid: &str, f: &mut dyn FnMut(EntrySize<'_>) -> bool) -> Result<()> {
        safe_id(cid)?;
        let history_path = self.history_path(cid);
        let mut visited_any = false;
        let mut stopped = false;
        if let Ok(file) = File::open(&history_path) {
            let cap = file
                .metadata()
                .map(|m| (m.len() as usize).clamp(8192, 512 * 1024))
                .unwrap_or(64 * 1024);
            let mut reader = BufReader::with_capacity(cap, file);
            let mut buf = Vec::new();
            loop {
                buf.clear();
                let Ok(n) = reader.read_until(b'\n', &mut buf) else {
                    break;
                };
                if n == 0 {
                    break;
                }
                let mut slice = buf.as_slice();
                while slice.first().is_some_and(u8::is_ascii_whitespace) {
                    slice = &slice[1..];
                }
                while slice.last().is_some_and(u8::is_ascii_whitespace) {
                    slice = &slice[..slice.len() - 1];
                }
                if slice.is_empty() {
                    continue;
                }
                let keep = match serde_json::from_slice::<AgSizeProbe<'_>>(slice) {
                    Ok(probe) if !probe.tool_calls.as_ref().is_some_and(|t| t.0) => {
                        visited_any = true;
                        let idx = probe.step_index.map(|s| s.0).unwrap_or(-1_000_000_000);
                        let (orig_kind, raw_type) = probe
                            .step_type
                            .map(|t| (t.0, t.1))
                            .unwrap_or(("other", None));
                        let (content_len, content_nonempty) =
                            probe.content.map(|c| (c.0, c.1)).unwrap_or((0, false));
                        let thinking_len = probe.thinking.map(|t| t.0).unwrap_or(0);
                        let thinking_only =
                            orig_kind == "assistant" && !content_nonempty && thinking_len > 0;
                        let key_s = idx.to_string();
                        if thinking_only {
                            f(EntrySize {
                                key: &key_s,
                                kind: "tool",
                                subtype: "thinking",
                                label: "Размышления",
                                bytes: thinking_len,
                                text: None,
                            })
                        } else if orig_kind == "tool" {
                            f(EntrySize {
                                key: &key_s,
                                kind: "tool",
                                subtype: "tool_result",
                                label: "Вывод инструмента",
                                bytes: content_len,
                                text: None,
                            })
                        } else {
                            let subtype: Cow<'_, str> = match raw_type.as_deref() {
                                Some("USER_INPUT") => Cow::Borrowed("user_input"),
                                Some("PLANNER_RESPONSE") => Cow::Borrowed("planner_response"),
                                Some("CHECKPOINT") => Cow::Borrowed("checkpoint"),
                                Some("SYSTEM_MESSAGE") => Cow::Borrowed("system_message"),
                                Some("ERROR") => Cow::Borrowed("error"),
                                Some("ERROR_MESSAGE") => Cow::Borrowed("error_message"),
                                Some(s) => Cow::Owned(s.to_lowercase()),
                                None => Cow::Borrowed(orig_kind),
                            };
                            let label = match orig_kind {
                                "user" => "Вы",
                                "assistant" => self.paths.name.as_str(),
                                "tool" => "Инструмент",
                                "compact" => "Компакция",
                                "system" => "Система",
                                "error" => "Ошибка",
                                _ => "Прочее",
                            };
                            f(EntrySize {
                                key: &key_s,
                                kind: orig_kind,
                                subtype: &subtype,
                                label,
                                bytes: content_len,
                                text: None,
                            })
                        }
                    }
                    _ => {
                        let Ok(e) = serde_json::from_slice::<Value>(slice) else {
                            continue;
                        };
                        visited_any = true;
                        let (idx, k, subtype, label, bytes) = self.entry_size_fields(&e);
                        let key_s = idx.to_string();
                        f(EntrySize {
                            key: &key_s,
                            kind: k,
                            subtype: &subtype,
                            label: &label,
                            bytes,
                            text: None,
                        })
                    }
                };
                if !keep {
                    stopped = true;
                    break;
                }
            }
        }
        if !visited_any && !stopped && self.db(cid).is_file() {
            return self.visit_entries(cid, &mut |e| {
                f(EntrySize {
                    key: e.key,
                    kind: e.kind,
                    subtype: e.subtype,
                    label: e.label,
                    bytes: e.text.len(),
                    text: Some(e.text),
                })
            });
        }
        Ok(())
    }
    fn read_entry_text(&self, cid: &str, key: &str) -> Result<Option<String>> {
        safe_id(cid)?;
        let Ok(idx) = key.parse::<i64>() else {
            return Ok(None);
        };
        if let Some(e) = self.find_history_step(cid, idx) {
            let (_, _, _, _, _, text, _) = self.entry_fields(&e);
            return Ok(Some(text));
        }
        if let Ok((stype, payload)) = self.step(cid, idx) {
            return Ok(step_payload_text(stype, &payload));
        }
        Ok(None)
    }
    fn read_entry_texts(&self, cid: &str, keys: &[&str]) -> Result<HashMap<String, String>> {
        safe_id(cid)?;
        if keys.is_empty() {
            return Ok(HashMap::new());
        }
        let mut remaining: HashMap<i64, Vec<&str>> = HashMap::with_capacity(keys.len());
        for &key in keys {
            if let Ok(idx) = key.parse::<i64>() {
                remaining.entry(idx).or_default().push(key);
            }
        }
        if remaining.is_empty() {
            return Ok(HashMap::new());
        }
        let mut out = HashMap::with_capacity(keys.len());
        let history_path = self.history_path(cid);
        let db_path = self.db(cid);
        let sig = vec![
            stat_signature(&history_path),
            stat_signature(&db_path),
            stat_signature(&PathBuf::from(format!("{}-wal", db_path.display()))),
        ];
        let cached_idx = {
            let mut cache = self.turns_cache.lock().unwrap_or_else(|e| e.into_inner());
            cache.get_mut(cid).filter(|c| c.sig == sig).and_then(|c| {
                c.last_used = self.cache_tick.fetch_add(1, Ordering::Relaxed) + 1;
                match &c.data {
                    CachedEntries::Indexed { path, rows, .. } => {
                        Some((path.clone(), Arc::clone(rows)))
                    }
                    CachedEntries::Materialized { .. } => None,
                }
            })
        };
        if let Some((path, rows)) = cached_idx {
            if let Ok(mut file) = File::open(&path) {
                let mut targets: Vec<(i64, u64, u32)> = Vec::new();
                for &idx in remaining.keys() {
                    if let Some(row) = rows.iter().find(|r| r.step_index == idx) {
                        targets.push((idx, row.offset, row.len));
                    }
                }
                targets.sort_unstable_by_key(|&(_, offset, _)| offset);
                let mut buf = Vec::new();
                for (idx, offset, len) in targets {
                    buf.resize(len as usize, 0);
                    if file.seek(SeekFrom::Start(offset)).is_err()
                        || file.read_exact(&mut buf).is_err()
                    {
                        continue;
                    }
                    if let Ok(e) = serde_json::from_slice::<Value>(&buf) {
                        if num(&e["step_index"]) == idx {
                            let (_, _, _, _, _, text, _) = self.entry_fields(&e);
                            if let Some(orig_keys) = remaining.remove(&idx) {
                                for orig_key in orig_keys {
                                    out.insert(orig_key.to_owned(), text.clone());
                                }
                            }
                        }
                    }
                }
            }
        } else if let Ok(file) = File::open(&history_path) {
            let cap = file
                .metadata()
                .map(|m| (m.len() as usize).clamp(8192, 512 * 1024))
                .unwrap_or(64 * 1024);
            let mut reader = BufReader::with_capacity(cap, file);
            let mut buf = Vec::new();
            while !remaining.is_empty() {
                buf.clear();
                let Ok(n) = reader.read_until(b'\n', &mut buf) else {
                    break;
                };
                if n == 0 {
                    break;
                }
                if !line_has_step_index_pred(&buf, |cand| remaining.contains_key(&cand)) {
                    continue;
                }
                let mut slice = buf.as_slice();
                while slice.first().is_some_and(u8::is_ascii_whitespace) {
                    slice = &slice[1..];
                }
                while slice.last().is_some_and(u8::is_ascii_whitespace) {
                    slice = &slice[..slice.len() - 1];
                }
                if slice.is_empty() {
                    continue;
                }
                if let Ok(e) = serde_json::from_slice::<Value>(slice) {
                    let sidx = num(&e["step_index"]);
                    if let Some(orig_keys) = remaining.remove(&sidx) {
                        let (_, _, _, _, _, text, _) = self.entry_fields(&e);
                        for orig_key in orig_keys {
                            out.insert(orig_key.to_owned(), text.clone());
                        }
                    }
                }
            }
        }
        if !remaining.is_empty() && db_path.is_file() {
            if let Ok(con) = ro(&db_path) {
                if let Ok(mut stmt) =
                    con.prepare("SELECT step_type,step_payload FROM steps WHERE idx=?")
                {
                    for (idx, orig_keys) in remaining {
                        if let Ok(Some((stype, payload))) = stmt
                            .query_row([idx], |r| {
                                Ok((
                                    r.get::<_, i64>(0)?,
                                    r.get::<_, Option<Vec<u8>>>(1)?.unwrap_or_default(),
                                ))
                            })
                            .optional()
                        {
                            if let Some(text) = step_payload_text(stype, &payload) {
                                for orig_key in orig_keys {
                                    out.insert(orig_key.to_owned(), text.clone());
                                }
                            }
                        }
                    }
                }
            }
        }
        Ok(out)
    }
    fn probe_lock(&self, cid: Option<&str>) -> Result<Option<String>> {
        if let Some(cid) = cid {
            safe_id(cid)?;
            if !self.is_effective_live_unlocked(cid) {
                if let Err(error) = self.presence_guard(cid) {
                    return Ok(Some(format!(
                        "Файл диалога {} занят ({error}). Закройте {} и повторите.",
                        self.paths.name, self.paths.name
                    )));
                }
            }
            if let Err(error) = db_probe(&self.db(cid)) {
                return Ok(Some(format!(
                    "Файл диалога {} занят ({error}). Закройте {} и повторите.",
                    self.paths.name, self.paths.name
                )));
            }
        }
        if let Err(error) = db_probe(&self.summaries()) {
            return Ok(Some(format!(
                "База {} занята ({error}). Закройте {} и повторите.",
                self.paths.name, self.paths.name
            )));
        }
        Ok(None)
    }
    fn lock_status(&self, cid: Option<&str>) -> Result<Value> {
        let live_unlocked = cid.is_some_and(|c| self.is_effective_live_unlocked(c));
        let mut presence_locked = false;
        let mut reason: Option<String> = None;
        if let Some(cid) = cid {
            safe_id(cid)?;
            if let Err(error) = self.presence_guard(cid) {
                presence_locked = true;
                if !live_unlocked {
                    reason = Some(format!(
                        "Файл диалога {} занят ({error}). Закройте {} и повторите.",
                        self.paths.name, self.paths.name
                    ));
                }
            }
            if reason.is_none() {
                if let Err(error) = db_probe(&self.db(cid)) {
                    reason = Some(format!(
                        "Файл диалога {} занят ({error}). Закройте {} и повторите.",
                        self.paths.name, self.paths.name
                    ));
                }
            }
        }
        if reason.is_none() {
            if let Err(error) = db_probe(&self.summaries()) {
                reason = Some(format!(
                    "База {} занята ({error}). Закройте {} и повторите.",
                    self.paths.name, self.paths.name
                ));
            }
        }
        Ok(json!({
            "locked": reason.is_some(),
            "reason": reason.unwrap_or_default(),
            "live_unlocked": live_unlocked,
            "presence_locked": presence_locked,
            "auto_restart_hub": self.is_auto_restart_hub(),
            "can_unlock_db": true,
            "can_restart_hub": true,
        }))
    }
    fn set_auto_restart_hub(&self, enabled: bool) {
        self.auto_restart_hub.store(enabled, Ordering::Relaxed);
    }
    fn content_signature(&self, cid: &str) -> Option<String> {
        safe_id(cid).ok()?;
        let db = self.db(cid);
        let meta = fs::metadata(&db).ok()?;
        let db_len = meta.len();
        let db_mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let wal = PathBuf::from(format!("{}-wal", db.display()));
        let (wal_mtime, wal_len) = stat_signature(&wal);
        let history = self.history_path(cid);
        let hist_name = history
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let (hist_mtime, hist_len) = stat_signature(&history);
        Some(format!(
            "{db_len}:{db_mtime}:{wal_len}:{wal_mtime}:{hist_name}:{hist_len}:{hist_mtime}"
        ))
    }
    fn after_external_import(&self, cid: &str, ctx: &OpContext) -> Result<()> {
        safe_id(cid)?;
        if ctx.auto_restart_hub {
            let _ = self.maybe_auto_restart_hub(Some(cid), ctx, &mut Vec::new());
        }
        self.invalidate(Some(cid));
        Ok(())
    }
    fn call(&self, op: &str, d: &Value, ctx: &OpContext) -> Result<Value> {
        match op {
            "state" => Ok(self.state()),
            "convs" => self.convs(),
            "backups" => self.backups(d["cid"].as_str().filter(|s| !s.is_empty())),
            "backup_entries" => self.backup_entries(Path::new(required(d, "backup_dir")?), d),
            "restore" => {
                let path = Path::new(required(d, "backup_dir")?);
                ctx.phase("restore");
                self.restore(path)?;
                let mut warns = Vec::new();
                let meta = read_value(&path.join("backup.meta.json"));
                let cid = meta["conversation_id"].as_str();
                let (hub_restarted, hub_pids) = self.maybe_auto_restart_hub(cid, ctx, &mut warns);
                ctx.phase("done");
                Ok(
                    json!({"restored":path,"provider":self.paths.id,"warns":warns,"hub_restarted":hub_restarted,"hub_pids":hub_pids}),
                )
            }
            "restart_hub" => {
                let cid = d["cid"].as_str().filter(|s| !s.is_empty());
                self.restart_hub(cid)
            }
            "entries" | "edit_preview" | "apply_edit" | "preview_cut" | "apply_cut"
            | "delete_single" | "delete_batch" | "delete_conv" | "export_chat" | "unlock_db"
            | "relock_db" => {
                let cid = required(d, "cid")?;
                safe_id(cid)?;
                match op {
                    "entries" => self.entries(cid, d),
                    "edit_preview" => self.edit_preview(cid, key_idx(d)?),
                    "apply_edit" => self.apply_edit(cid, key_idx(d)?, txt(d, "text"), ctx),
                    "preview_cut" => {
                        self.preview_cut(cid, key_idx(d)?, d["mode"].as_str().unwrap_or("tail"))
                    }
                    "apply_cut" => {
                        self.apply_cut(cid, key_idx(d)?, d["mode"].as_str().unwrap_or("tail"), ctx)
                    }
                    "delete_single" => {
                        let targets = parse_step_keys(d, false)?;
                        self.delete_steps(cid, &targets, ctx, "del_single")
                    }
                    "delete_batch" => {
                        let targets = parse_step_keys(d, true)?;
                        self.delete_steps(cid, &targets, ctx, "del_batch")
                    }
                    "delete_conv" => self.delete_conv(cid, ctx),
                    "export_chat" => {
                        self.export_chat(cid, d["include_tools"].as_bool().unwrap_or(true))
                    }
                    "unlock_db" => self.unlock_db(cid),
                    "relock_db" => self.relock_db(cid),
                    _ => unreachable!(),
                }
            }
            _ => bail!("Неизвестная операция {op} для {}", self.paths.name),
        }
    }
}

fn step_payload_text(stype: i64, payload: &[u8]) -> Option<String> {
    match stype {
        14 => string_at(payload, &[19, 2]),
        15 => string_at(payload, &[20, 8])
            .filter(|s| !s.is_empty())
            .or_else(|| string_at(payload, &[20, 1]))
            .or_else(|| string_at(payload, &[20, 3])),
        _ => service_text(stype, payload).map(|(_, s)| s).or_else(|| {
            let summary = payload_summary(stype, payload);
            let t = if txt(&summary, "text").is_empty() {
                txt(&summary, "args")
            } else {
                txt(&summary, "text")
            };
            (!t.is_empty()).then(|| t.to_owned())
        }),
    }
}

pub fn payload_summary(stype: i64, payload: &[u8]) -> Value {
    let mut text = String::new();
    let mut tool = String::new();
    let mut args = String::new();
    match stype {
        14 => {
            if let Some(part) = bytes_at(payload, &[19, 3]) {
                let texts: Vec<_> = parse_fields(&part)
                    .iter()
                    .filter(|f| f.wire_type == 2)
                    .filter_map(|f| f.bytes())
                    .filter_map(|v| string_at(v, &[1]))
                    .filter(|s| !s.is_empty() && !s.starts_with('\n'))
                    .collect();
                text = texts.join("\n");
            }
        }
        15 => text = string_at(payload, &[20, 1]).unwrap_or_default(),
        132 => {
            tool = string_at(payload, &[5, 4, 2]).unwrap_or_default();
            args = string_at(payload, &[5, 4, 3]).unwrap_or_default();
        }
        _ => {}
    }
    json!({"text":text,"tool":tool,"args":args})
}
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    fn hex(c: u8) -> Option<u8> {
        match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'a'..=b'f' => Some(c - b'a' + 10),
            b'A'..=b'F' => Some(c - b'A' + 10),
            _ => None,
        }
    }
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(a), Some(c)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push(a * 16 + c);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pbwire::encode_varint;
    const CID: &str = "12345678-abcd-4567-8123-123456789abc";
    fn nested(path: &[u32], leaf: &[u8]) -> Vec<u8> {
        path.iter()
            .rev()
            .fold(leaf.to_vec(), |b, n| encode_field(*n, 2, &b))
    }
    fn fixture() -> (tempfile::TempDir, AntigravityProvider) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("antigravity sandbox");
        fs::create_dir_all(root.join("conversations")).unwrap();
        let p = AntigravityProvider::new(ProviderPaths {
            id: "antigravity".into(),
            name: "Antigravity".into(),
            short: "AG".into(),
            root: root.clone(),
            backup_root: tmp.path().join("backups"),
        });
        let con = Connection::open(p.db(CID)).unwrap();
        con.execute_batch("CREATE TABLE steps(idx INTEGER PRIMARY KEY,step_type INTEGER,metadata BLOB,step_payload BLOB); CREATE TABLE gen_metadata(idx INTEGER PRIMARY KEY,data BLOB); CREATE TABLE opaque_extension(idx INTEGER PRIMARY KEY,data BLOB); INSERT INTO opaque_extension VALUES(7,x'ff00deadbeef');").unwrap();
        let mut hist = Vec::new();
        for (idx, text) in ["first", "one", "second", "two"].iter().enumerate() {
            let user = idx % 2 == 0;
            let stype = if user { 14 } else { 15 };
            let mut payload = if user {
                let mut inner = encode_field(2, 2, text.as_bytes());
                inner.extend(nested(&[3, 1], text.as_bytes()));
                encode_field(19, 2, &inner)
            } else {
                let mut inner = encode_field(1, 2, text.as_bytes());
                inner.extend(encode_field(8, 2, text.as_bytes()));
                inner.extend(encode_field(3, 2, b"reasoning"));
                encode_field(20, 2, &inner)
            };
            payload.extend(encode_field(777, 0, &encode_varint(12345)));
            let meta = encode_field(
                1,
                2,
                &encode_field(1, 0, &encode_varint(1_785_000_000 + idx as u64)),
            );
            con.execute(
                "INSERT INTO steps VALUES(?,?,?,?)",
                params![idx as i64, stype, meta, payload],
            )
            .unwrap();
            hist.push(json!({"step_index":idx,"type":step_name(stype),"content":if user{format!("<ADDITIONAL_METADATA>keep me</ADDITIONAL_METADATA>\n<USER_REQUEST>\n{text}\n</USER_REQUEST>")}else{text.to_string()},"created_at":format!("2026-07-25T12:00:0{idx}Z"),"status":"DONE","custom":{"preserve":true},"thinking":if user{""}else{"reasoning"}}));
        }
        for (idx, last) in [(0, "1"), (1, "3")] {
            let mut pair = encode_field(1, 2, b"last_step_index");
            pair.extend(encode_field(2, 2, last.as_bytes()));
            con.execute(
                "INSERT INTO gen_metadata VALUES(?,?)",
                params![idx, nested(&[1, 20], &pair)],
            )
            .unwrap();
        }
        drop(con);
        let sum = Connection::open(p.summaries()).unwrap();
        sum.execute_batch("CREATE TABLE conversation_summaries(conversation_id TEXT PRIMARY KEY,title TEXT,step_count INTEGER,last_user_input_step_index INTEGER,raw_summary BLOB,workspace_uris TEXT);CREATE TABLE conversation_parents(conversation_id TEXT PRIMARY KEY,parent_id TEXT);CREATE VIRTUAL TABLE conversations_fts USING fts5(conversation_id UNINDEXED,chunk_index UNINDEXED,chunk_first_step UNINDEXED,chunk_last_step UNINDEXED,user_step_byte_offsets UNINDEXED,agent_step_byte_offsets UNINDEXED,user_body,agent_body);").unwrap();
        let mut raw = encode_field(2, 0, &encode_varint(4));
        raw.extend(encode_field(16, 0, &encode_varint(2)));
        raw.extend(encode_field(999, 2, b"unknown summary"));
        sum.execute(
            "INSERT INTO conversation_summaries VALUES(?,?,4,2,?,?)",
            params![
                CID,
                "Проверка миграции",
                raw,
                "[\"file:///tmp/Project%20Folder\"]"
            ],
        )
        .unwrap();
        sum.execute(
            "INSERT INTO conversations_fts VALUES(?,0,0,3,?, ?, ?, ?)",
            params![
                CID,
                "[[0,0],[2,6]]",
                "[[1,0],[3,3]]",
                b"first\nsecond\n".to_vec(),
                b"onetwo".to_vec()
            ],
        )
        .unwrap();
        drop(sum);
        for name in ["transcript_full.jsonl", "transcript.jsonl"] {
            p.write_transcript(
                CID,
                name,
                &hist.iter().map(Value::to_string).collect::<Vec<_>>(),
            )
            .unwrap();
        }
        let b = p.brain(CID);
        fs::create_dir_all(b.join("messages")).unwrap();
        for idx in 0..4 {
            atomic(&b.join("messages").join(format!("m{idx}.json")),&serde_json::to_vec(&json!({"id":format!("m{idx}"),"sourceMetadata":{"tool":{"stepIndex":idx}},"content":format!("message {idx}")})).unwrap()).unwrap();
            atomic(
                &b.join("steps").join(idx.to_string()).join("output.txt"),
                b"output",
            )
            .unwrap();
            atomic(&b.join("tasks").join(format!("task-{idx}.log")), b"log").unwrap();
        }
        atomic(
            &b.join("messages/read.json"),
            b"{\"m0\":true,\"m1\":true,\"m2\":true,\"m3\":true}",
        )
        .unwrap();
        atomic(&p.annotation(CID), b"title: \"test\"\n").unwrap();
        (tmp, p)
    }
    #[test]
    fn edit_updates_both_protobuf_fields_transcripts_chunks_and_fts_without_touching_unknowns() {
        let (_tmp, p) = fixture();
        let old = p.step(CID, 1).unwrap().1;
        let rep = p
            .call(
                "apply_edit",
                &json!({"cid":CID,"key":"1","text":"Новый ответ 🐈","confirm":true}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(rep["integrity_check"], "ok");
        assert_eq!(rep["fts_updated"], true);
        let new = p.step(CID, 1).unwrap().1;
        assert_eq!(string_at(&new, &[20, 1]).unwrap(), "Новый ответ 🐈");
        assert_eq!(string_at(&new, &[20, 8]).unwrap(), "Новый ответ 🐈");
        assert_eq!(string_at(&new, &[20, 3]), string_at(&old, &[20, 3]));
        assert_eq!(
            parse_fields(&new).last().unwrap().raw,
            parse_fields(&old).last().unwrap().raw
        );
        for name in ["transcript_full.jsonl", "transcript.jsonl"] {
            let path = p.brain(CID).join("logs").join(name);
            let vals = read_values(&path);
            assert_eq!(vals[1]["content"], "Новый ответ 🐈");
            assert_eq!(vals[1]["custom"]["preserve"], true);
            let bytes = fs::read(path).unwrap();
            let chunks = p
                .brain(CID)
                .join("logs/chunks")
                .join(name.trim_end_matches(".jsonl"));
            let joined: Vec<u8> = file_list(&chunks)
                .into_iter()
                .flat_map(|p| fs::read(p).unwrap())
                .collect();
            assert_eq!(bytes, joined);
        }
        let con = ro(&p.summaries()).unwrap();
        let (body, offs): (Vec<u8>, String) = con
            .query_row(
                "SELECT agent_body,agent_step_byte_offsets FROM conversations_fts",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(body, "Новый ответ 🐈two".as_bytes());
        assert_eq!(
            serde_json::from_str::<Value>(&offs).unwrap()[1][1],
            json!("Новый ответ 🐈".len())
        );
        drop(con);
        let backup = Path::new(rep["backup"].as_str().unwrap());
        p.call(
            "restore",
            &json!({"backup_dir":backup}),
            &OpContext::default(),
        )
        .unwrap();
        assert_eq!(p.step(CID, 1).unwrap().1, old);
    }
    #[test]
    fn full_user_edit_preserves_transcript_metadata_and_fts_newlines() {
        let (_tmp, p) = fixture();
        let text="<ADDITIONAL_METADATA>new metadata</ADDITIONAL_METADATA>\n<USER_REQUEST>\nновый запрос\n</USER_REQUEST>";
        p.call(
            "apply_edit",
            &json!({"cid":CID,"key":"0","text":text}),
            &OpContext::default(),
        )
        .unwrap();
        let payload = p.step(CID, 0).unwrap().1;
        assert_eq!(
            string_at(&payload, &[19, 2]).as_deref(),
            Some("новый запрос")
        );
        assert_eq!(
            string_at(&payload, &[19, 3, 1]).as_deref(),
            Some("новый запрос")
        );
        assert_eq!(p.read_history(CID)[0]["content"], text);
        let con = ro(&p.summaries()).unwrap();
        let body: Vec<u8> = con
            .query_row("SELECT user_body FROM conversations_fts", [], |r| r.get(0))
            .unwrap();
        assert_eq!(body, "новый запрос\nsecond\n".as_bytes());
        assert!(p
            .call(
                "apply_edit",
                &json!({"cid":CID,"key":"0","text":"lost wrapper"}),
                &OpContext::default()
            )
            .is_err());
    }
    #[test]
    fn cuts_remove_all_related_state_but_keep_referenced_output_and_restore() {
        let (_tmp, p) = fixture();
        let mut history = p.read_history(CID);
        history[0]["content"] = json!(format!(
            "{} see steps/3/output.txt and task-3.log",
            txt(&history[0], "content")
        ));
        for name in ["transcript_full.jsonl", "transcript.jsonl"] {
            p.write_transcript(
                CID,
                name,
                &history.iter().map(Value::to_string).collect::<Vec<_>>(),
            )
            .unwrap();
        }
        let preview = p
            .call(
                "preview_cut",
                &json!({"cid":CID,"key":"2","mode":"tail"}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(preview["report"]["raw_count"], 2);
        let rep = p
            .call(
                "apply_cut",
                &json!({"cid":CID,"key":"2","mode":"tail"}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(rep["db_rows_after"], 2);
        assert_eq!(rep["gen_metadata_removed"], 1);
        assert_eq!(rep["messages_removed"], 2);
        assert_eq!(rep["steps_outputs_removed"], 1);
        assert!(p.brain(CID).join("steps/3/output.txt").is_file());
        assert!(p.brain(CID).join("tasks/task-3.log").is_file());
        assert!(!p.brain(CID).join("steps/2").exists());
        assert!(read_value(&p.brain(CID).join("messages/read.json"))
            .get("m2")
            .is_none());
        let con = ro(&p.summaries()).unwrap();
        let body: Vec<u8> = con
            .query_row("SELECT user_body FROM conversations_fts", [], |r| r.get(0))
            .unwrap();
        assert_eq!(body, b"first\n");
        drop(con);
        p.call(
            "restore",
            &json!({"backup_dir":rep["backup"]}),
            &OpContext::default(),
        )
        .unwrap();
        assert_eq!(p.read_history(CID).len(), 4);
        assert!(p.brain(CID).join("steps/2/output.txt").is_file());
        assert_eq!(p.db_types(CID).len(), 4);
    }
    #[test]
    fn head_cut_keeps_original_indices_and_utf8_fts_offsets() {
        let (_tmp, p) = fixture();
        let rep = p
            .call(
                "apply_cut",
                &json!({"cid":CID,"key":"2","mode":"head"}),
                &OpContext {
                    auto_backup: false,
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(rep["db_rows_after"], 2);
        assert_eq!(rep["backup"], Value::Null);
        assert_eq!(
            p.db_types(CID).keys().copied().collect::<Vec<_>>(),
            vec![2, 3]
        );
        let con = ro(&p.summaries()).unwrap();
        let (body, offs): (Vec<u8>, String) = con
            .query_row(
                "SELECT user_body,user_step_byte_offsets FROM conversations_fts",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(body, b"second\n");
        assert_eq!(
            serde_json::from_str::<Value>(&offs).unwrap(),
            json!([[2, 0]])
        );
    }
    #[test]
    fn backups_are_inspectable_after_delete_and_paths_cannot_escape() {
        let (_tmp, p) = fixture();
        let rep = p
            .call("delete_conv", &json!({"cid":CID}), &OpContext::default())
            .unwrap();
        assert!(!p.db(CID).exists());
        let list = p
            .call("backups", &json!({}), &OpContext::default())
            .unwrap();
        assert_eq!(list["total_count"], 1);
        let view = p
            .call(
                "backup_entries",
                &json!({"backup_dir":rep["backup"],"limit":2}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(view["readonly"], true);
        assert_eq!(view["page_msgs"], 2);
        assert_eq!(view["has_more"], true);
        assert_eq!(view["turns"][0]["items"][0]["actions"], json!([]));
        assert!(p
            .call(
                "backup_entries",
                &json!({"backup_dir":p.paths.root}),
                &OpContext::default()
            )
            .is_err());
        assert!(p
            .call(
                "entries",
                &json!({"cid":"../outside"}),
                &OpContext::default()
            )
            .is_err());
        p.call(
            "restore",
            &json!({"backup_dir":rep["backup"]}),
            &OpContext::default(),
        )
        .unwrap();
        assert_eq!(p.db_types(CID).len(), 4);
    }
    #[test]
    fn export_matches_normalized_contract_and_db_fallback() {
        let (_tmp, p) = fixture();
        let doc = p
            .call(
                "export_chat",
                &json!({"cid":CID,"include_tools":true}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(doc["meta"]["title"], "Проверка миграции");
        assert_eq!(doc["meta"]["directory"], "/tmp/Project Folder");
        assert_eq!(doc["entries"][0]["text"], "first");
        assert_eq!(doc["entries"].as_array().unwrap().len(), 6);
        assert_eq!(doc["entries"][1]["subtype"], "thinking");
        let simple = p
            .call(
                "export_chat",
                &json!({"cid":CID,"include_tools":false}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(simple["entries"].as_array().unwrap().len(), 4);
        fs::remove_dir_all(p.brain(CID).join("logs")).unwrap();
        let fallback = p
            .call(
                "export_chat",
                &json!({"cid":CID,"include_tools":true}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(fallback["entries"].as_array().unwrap().len(), 6);
        assert_eq!(fallback["entries"][0]["text"], "first");
    }
    #[test]
    fn sqlite_lock_is_reported_without_creating_missing_databases() {
        let (_tmp, p) = fixture();
        assert!(p.probe_lock(Some("missing")).unwrap().is_none());
        assert!(!p.db("missing").exists());
        let con = rw(&p.db(CID)).unwrap();
        con.execute_batch("BEGIN IMMEDIATE").unwrap();
        assert!(p.probe_lock(Some(CID)).unwrap().is_some());
        assert!(p
            .call(
                "apply_edit",
                &json!({"cid":CID,"key":"1","text":"blocked"}),
                &OpContext::default()
            )
            .is_err());
        con.execute_batch("ROLLBACK").unwrap();
    }
    #[test]
    fn tool_call_planner_steps_render_as_tools_without_empty_cards() {
        let (_tmp, p) = fixture();
        let mut hist = p.read_history(CID);
        hist.push(json!({
            "step_index": 4,
            "type": "PLANNER_RESPONSE",
            "status": "DONE",
            "created_at": "2026-07-25T12:00:04Z",
            "thinking": "Need to inspect directory",
            "tool_calls": [{
                "name": "run_command",
                "args": {
                    "CommandLine": "Get-ChildItem",
                    "toolSummary": "List files"
                }
            }]
        }));
        hist.push(json!({
            "step_index": 5,
            "type": "GENERIC",
            "status": "DONE",
            "created_at": "2026-07-25T12:00:05Z",
            "content": "file1.txt\nfile2.txt"
        }));
        hist.push(json!({
            "step_index": 6,
            "type": "PLANNER_RESPONSE",
            "status": "DONE",
            "created_at": "2026-07-25T12:00:06Z",
            "thinking": "Only thinking step"
        }));
        for name in ["transcript_full.jsonl", "transcript.jsonl"] {
            p.write_transcript(
                CID,
                name,
                &hist.iter().map(Value::to_string).collect::<Vec<_>>(),
            )
            .unwrap();
        }
        p.invalidate(Some(CID));

        let clean = p
            .call(
                "entries",
                &json!({"cid": CID, "include_tools": false}),
                &OpContext::default(),
            )
            .unwrap();
        let clean_items = clean["turns"][0]["items"].as_array().unwrap();
        assert_eq!(clean_items.len(), 4);
        assert!(clean_items
            .iter()
            .all(|it| !txt(it, "text").trim().is_empty()));

        let full = p
            .call(
                "entries",
                &json!({"cid": CID, "include_tools": true}),
                &OpContext::default(),
            )
            .unwrap();
        let full_items = full["turns"][0]["items"].as_array().unwrap();
        assert_eq!(full_items.len(), 7);
        let call_it = &full_items[4];
        assert_eq!(call_it["kind"], "tool");
        assert_eq!(call_it["subtype"], "tool_use");
        assert_eq!(call_it["label"], "Инструмент: run_command");
        assert_eq!(call_it["tool"], "run_command");
        assert!(txt(call_it, "text").contains("List files"));
        assert!(txt(call_it, "text").contains("Get-ChildItem"));
        assert!(txt(call_it, "text").contains("Need to inspect directory"));
        assert!(!call_it["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a == "edit"));

        let res_it = &full_items[5];
        assert_eq!(res_it["kind"], "tool");
        assert_eq!(res_it["subtype"], "tool_result");
        assert_eq!(res_it["label"], "Вывод инструмента");
        assert_eq!(res_it["text"], "file1.txt\nfile2.txt");

        let think_it = &full_items[6];
        assert_eq!(think_it["kind"], "tool");
        assert_eq!(think_it["subtype"], "thinking");
        assert_eq!(think_it["label"], "Размышления");
        assert_eq!(think_it["text"], "Only thinking step");
    }

    #[test]
    fn live_unlock_allows_edit_and_wal_safe_restore_while_db_is_open() {
        let (_tmp, p) = fixture();
        // Switch DBs to WAL mode and keep concurrent open reader handles like language_server does.
        let db_con = rw(&p.db(CID)).unwrap();
        db_con.execute_batch("PRAGMA journal_mode=WAL;").unwrap();
        let sum_con = rw(&p.summaries()).unwrap();
        sum_con.execute_batch("PRAGMA journal_mode=WAL;").unwrap();

        let live_reader = ro(&p.db(CID)).unwrap();
        let live_sum_reader = ro(&p.summaries()).unwrap();
        let initial_rows: i64 = live_reader
            .query_row("SELECT count(*) FROM steps", [], |r| r.get(0))
            .unwrap();
        assert_eq!(initial_rows, 4);

        let pdir = p.paths.root.join("presence");
        fs::create_dir_all(&pdir).unwrap();
        let lock_path = pdir.join(format!("{CID}.lock"));
        let _presence_holder = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock_path)
            .unwrap();
        _presence_holder.lock().unwrap();

        #[cfg(unix)]
        let (db_ino_before, sum_ino_before) = {
            use std::os::unix::fs::MetadataExt;
            (
                fs::metadata(p.db(CID)).unwrap().ino(),
                fs::metadata(p.summaries()).unwrap().ino(),
            )
        };

        assert!(p.probe_lock(Some(CID)).unwrap().is_some());
        assert!(p
            .apply_edit(CID, 1, "should fail while locked", &OpContext::default())
            .is_err());

        let unlock_res = p.unlock_db(CID).unwrap();
        assert_eq!(unlock_res["live_unlocked"], true);
        assert_eq!(unlock_res["locked"], false);
        assert!(p.probe_lock(Some(CID)).unwrap().is_none());

        let rep = p
            .apply_edit(CID, 1, "edited live in WAL", &OpContext::default())
            .unwrap();
        let backup_dir = rep["backup"].as_str().unwrap().to_owned();
        assert!(rep["warns"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w.as_str().unwrap_or("").contains("Live Unlock")));

        // Existing open reader immediately sees the WAL edit without corruption.
        let edited_payload: Vec<u8> = live_reader
            .query_row("SELECT step_payload FROM steps WHERE idx=1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(
            string_at(&edited_payload, &[20, 1]).as_deref(),
            Some("edited live in WAL")
        );

        // Restore in-place while reader handles and presence lock remain active.
        p.restore(Path::new(&backup_dir)).unwrap();
        let restored_payload: Vec<u8> = live_reader
            .query_row("SELECT step_payload FROM steps WHERE idx=1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(
            string_at(&restored_payload, &[20, 1]).as_deref(),
            Some("one")
        );
        let sum_check: String = live_sum_reader
            .query_row("PRAGMA quick_check", [], |r| r.get(0))
            .unwrap();
        assert_eq!(sum_check, "ok");

        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            assert_eq!(fs::metadata(p.db(CID)).unwrap().ino(), db_ino_before);
            assert_eq!(fs::metadata(p.summaries()).unwrap().ino(), sum_ino_before);
        }

        let relock = p.relock_db(CID).unwrap();
        assert_eq!(relock["live_unlocked"], false);
        assert_eq!(relock["locked"], true);
        assert!(p.probe_lock(Some(CID)).unwrap().is_some());
    }

    #[test]
    fn delete_batch_removes_steps_updates_transcript_and_fts_and_restores_exact_state() {
        let (_tmp, p) = fixture();
        let before_entries = p
            .call(
                "entries",
                &json!({"cid":CID,"limit":80,"include_tools":true}),
                &OpContext::default(),
            )
            .unwrap();
        let items = before_entries["turns"][0]["items"].as_array().unwrap();
        assert!(items.iter().all(|it| it["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a == "del_single")));

        let rep = p
            .call(
                "delete_batch",
                &json!({"cid":CID,"keys":["1","3"]}),
                &OpContext::default(),
            )
            .unwrap();
        assert_eq!(rep["deleted_count"], 2);
        assert_eq!(rep["deleted_keys"], json!(["1", "3"]));
        let bdir = PathBuf::from(rep["backup"].as_str().unwrap());

        let db = ro(&p.db(CID)).unwrap();
        let remaining_idxs: Vec<i64> = db
            .prepare("SELECT idx FROM steps ORDER BY idx")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(remaining_idxs, vec![0, 2]);
        let after_history = p.read_history(CID);
        assert_eq!(after_history.len(), 2);
        assert_eq!(num(&after_history[0]["step_index"]), 0);
        assert_eq!(num(&after_history[1]["step_index"]), 2);

        let sum_db = ro(&p.summaries()).unwrap();
        let step_count: i64 = sum_db
            .query_row(
                "SELECT step_count FROM conversation_summaries WHERE conversation_id=?",
                [CID],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(step_count, 2);

        p.call(
            "restore",
            &json!({"backup_dir":bdir}),
            &OpContext::default(),
        )
        .unwrap();
        let db_after = ro(&p.db(CID)).unwrap();
        let restored_idxs: Vec<i64> = db_after
            .prepare("SELECT idx FROM steps ORDER BY idx")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(restored_idxs, vec![0, 1, 2, 3]);
        assert_eq!(p.read_history(CID).len(), 4);
    }

    #[test]
    fn flat_entries_falls_back_to_sqlite_when_transcript_missing() {
        let (_tmp, p) = fixture();
        let logs = p.brain(CID).join("logs");
        remove_dir_all_retry(&logs).unwrap();
        let (entries, turns) = p.flat_entries(CID);
        assert!(!entries.is_empty());
        assert!(turns >= 1);
        assert!(entries.iter().any(|e| e["kind"] == "user"));
        assert!(entries.iter().any(|e| e["kind"] == "assistant"));
    }

    #[test]
    fn indexed_entries_match_materialized_pagination() {
        let (_tmp, p) = fixture();
        let raw_lines = vec![
            json!({"step_index":0,"type":"USER_INPUT","content":"<ADDITIONAL_METADATA>meta</ADDITIONAL_METADATA>\n<USER_REQUEST>\nhello zero\n</USER_REQUEST>","created_at":"2026-07-25T12:00:00Z","status":"DONE"}),
            json!({"step_index":1,"type":"PLANNER_RESPONSE","content":"","thinking":"private thought","tool_calls":[],"created_at":"2026-07-25T12:00:01Z","status":"DONE"}),
            json!({"step_index":2,"type":"PLANNER_RESPONSE","content":"   ","tool_calls":[{"name":"run_command","args":{"CommandLine":"echo hi"}}],"created_at":"2026-07-25T12:00:02Z","status":"DONE"}),
            json!({"step_index":3,"type":"GENERIC","content":"hi","tool_calls":[{"name":"run_command"}],"created_at":"2026-07-25T12:00:03Z","status":"DONE"}),
            json!({"step_index":4,"type":"PLANNER_RESPONSE","content":"","thinking":"","tool_calls":[],"created_at":"2026-07-25T12:00:04Z","status":"DONE"}),
            json!({"step_index":5,"type":"PLANNER_RESPONSE","content":"","thinking":"","tool_calls":[{"name":""}],"created_at":"2026-07-25T12:00:05Z","status":"DONE"}),
            json!({"step_index":6,"type":"PLANNER_RESPONSE","content":"answer six","tool_calls":[{"name":"read_file","args":{"Path":"a.rs"}}],"created_at":"2026-07-25T12:00:06Z","status":"DONE"}),
            json!({"step_index":7,"type":14,"content":"user seven","created_at":"2026-07-25T12:00:07Z","status":"DONE"}),
            json!({"step_index":8,"type":15,"content":"answer eight","created_at":"2026-07-25T12:00:08Z","status":"DONE"}),
            json!({"step_index":9,"type":"SYSTEM_MESSAGE","content":"sys notice","created_at":"2026-07-25T12:00:09Z","status":"DONE"}),
            json!({"step_index":10,"type":"USER_INPUT","content":"user ten","created_at":"2026-07-25T12:00:10Z","status":"DONE"}),
            json!({"step_index":11,"type":"PLANNER_RESPONSE","content":"answer eleven","created_at":"2026-07-25T12:00:11Z","status":"DONE"}),
        ];
        let mut body = String::new();
        for (i, line) in raw_lines.iter().enumerate() {
            if i == 3 {
                body.push_str("  ");
            }
            body.push_str(&line.to_string());
            if i % 2 == 0 {
                body.push_str("\r\n");
            } else {
                body.push('\n');
            }
        }
        let log_path = p.history_path(CID);
        fs::create_dir_all(log_path.parent().unwrap()).unwrap();
        fs::write(&log_path, body.as_bytes()).unwrap();
        p.invalidate(Some(CID));

        let (cached, turns) = p.cached_entries(CID);
        assert!(matches!(cached, CachedEntries::Indexed { .. }));
        let (mat, mat_turns) = p.flat_entries(CID);
        assert_eq!(turns, mat_turns);

        let check = |params: Value| {
            let resp = p.entries(CID, &params).unwrap();
            let (window, msgs, total, start, has_newer) = p.page(&mat, &params);
            let expected_turns = if window.is_empty() {
                json!([])
            } else {
                json!([{ "items": window }])
            };
            let expected_cursor = if start > 0 {
                json!(start.to_string())
            } else {
                Value::Null
            };
            assert_eq!(resp["turns"], expected_turns, "turns mismatch for {params}");
            assert_eq!(resp["page_msgs"], json!(msgs), "msgs mismatch for {params}");
            assert_eq!(
                resp["total_label"],
                json!(format!("ходов: {turns} · записей: {total}")),
                "total mismatch for {params}"
            );
            assert_eq!(
                resp["cursor"], expected_cursor,
                "cursor mismatch for {params}"
            );
            assert_eq!(
                resp["has_more"],
                json!(start > 0),
                "has_more mismatch for {params}"
            );
            assert_eq!(
                resp.get("has_newer")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                has_newer,
                "has_newer mismatch for {params}"
            );
            resp
        };

        for include_tools in [false, true] {
            for limit in [1, 2, 3, 5, 150] {
                let mut before = Value::Null;
                loop {
                    let resp = check(json!({
                        "limit": limit,
                        "before": before,
                        "include_tools": include_tools,
                    }));
                    if resp["cursor"].is_null() {
                        break;
                    }
                    before = resp["cursor"].clone();
                }
            }
            for target in ["0", "1", "2", "3", "4", "5", "6", "7", "11", "01", "999"] {
                check(json!({
                    "limit": 3,
                    "around_key": target,
                    "include_tools": include_tools,
                }));
            }
        }
    }

    #[test]
    fn fts_replace_handles_zero_byte_step_without_overwriting_neighbor() {
        let (_tmp, p) = fixture();
        let con = rw(&p.summaries()).unwrap();
        con.execute(
            "UPDATE conversations_fts SET user_step_byte_offsets=?, user_body=? WHERE conversation_id=?",
            params![json!([[0, 0], [2, 0], [4, 6]]).to_string(), "hello\nworld\n", CID],
        )
        .unwrap();
        drop(con);
        let rep = p.fts_replace(CID, 0, "user", b"abc\n").unwrap();
        assert_eq!(rep["fts_updated"], true);
        let con = ro(&p.summaries()).unwrap();
        let (offs_s, body): (String, String) = con
            .query_row(
                "SELECT user_step_byte_offsets, user_body FROM conversations_fts WHERE conversation_id=?",
                [CID],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(body, "abc\nhello\nworld\n");
        let offs: Vec<Vec<i64>> = serde_json::from_str(&offs_s).unwrap();
        assert_eq!(offs, vec![vec![0, 0], vec![2, 4], vec![4, 10]]);
    }

    #[test]
    fn line_has_step_index_handles_spaced_colons_and_string_indices() {
        assert!(line_has_step_index(
            br#"{"step_index":5,"type":"USER_INPUT"}"#,
            5
        ));
        assert!(line_has_step_index(
            br#"{"step_index" : 5, "type": "USER_INPUT"}"#,
            5
        ));
        assert!(line_has_step_index(
            br#"{"step_index" : "5", "type": "USER_INPUT"}"#,
            5
        ));
        assert!(line_has_step_index(br#"{"step_index":"5"}"#, 5));
        assert!(line_has_step_index(br#"{"step_index": -2}"#, -2));
        assert!(line_has_step_index(br#"{"step_index": "-2"}"#, -2));
        assert!(!line_has_step_index(br#"{"step_index": 50}"#, 5));
        assert!(!line_has_step_index(br#"{"step_index": "50"}"#, 5));
        assert!(line_has_step_index(
            br#"{"content":"\"step_index\" not here","step_index" : "7"}"#,
            7
        ));
    }

    #[test]
    fn content_signature_updates_when_transcript_changes_and_sizes_match_entries() {
        let (_tmp, p) = fixture();
        let sig_before = p.content_signature(CID).unwrap();
        let hist = p.history_path(CID);
        let mut content = fs::read_to_string(&hist).unwrap();
        content.push_str(
            &json!({"step_index":9,"type":"PLANNER_RESPONSE","content":"","thinking":"deep thought","created_at":"2026-07-25T12:00:09Z"}).to_string(),
        );
        content.push('\n');
        fs::write(&hist, &content).unwrap();
        let sig_after = p.content_signature(CID).unwrap();
        assert_ne!(sig_before, sig_after);

        let mut from_entries: Vec<(String, String, String, String, usize)> = Vec::new();
        p.visit_entries(CID, &mut |e| {
            from_entries.push((
                e.key.to_owned(),
                e.kind.to_owned(),
                e.subtype.to_owned(),
                e.label.to_owned(),
                e.text.len(),
            ));
            true
        })
        .unwrap();
        let mut from_sizes: Vec<(String, String, String, String, usize)> = Vec::new();
        p.visit_entry_sizes(CID, &mut |e| {
            from_sizes.push((
                e.key.to_owned(),
                e.kind.to_owned(),
                e.subtype.to_owned(),
                e.label.to_owned(),
                e.bytes,
            ));
            true
        })
        .unwrap();
        assert_eq!(from_sizes, from_entries);

        let texts = p.read_entry_texts(CID, &["0", "9", "999"]).unwrap();
        assert!(texts.get("0").is_some_and(|s| !s.is_empty()));
        assert_eq!(texts.get("9").map(String::as_str), Some("deep thought"));
        assert!(!texts.contains_key("999"));
    }
}
