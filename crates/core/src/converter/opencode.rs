use super::*;
use rusqlite::{params, types::Value as SqlValue};
use sha1::{Digest, Sha1};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Schema {
    V1,
    V2,
}

fn id(prefix: &str, ts_ms: i64, counter: i64, descending: bool) -> String {
    let mut val = ((ts_ms as u64).wrapping_mul(4096) + (counter as u64 & 4095)) & 0xffffffffffff;
    if descending {
        val = 0xffffffffffff - val;
    }
    let random = Uuid::new_v4();
    let alphabet = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    let tail: String = random
        .as_bytes()
        .iter()
        .take(14)
        .map(|b| alphabet[(*b % 62) as usize] as char)
        .collect();
    format!("{prefix}_{val:012x}{tail}")
}

fn table_set(c: &Connection) -> Result<HashSet<String>> {
    let mut q = c.prepare("SELECT name FROM sqlite_master WHERE type='table'")?;
    let rows = q
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<HashSet<_>>>()?;
    Ok(rows)
}

fn table_cols(c: &Connection, table: &str) -> Result<HashSet<String>> {
    let mut q = c.prepare(&format!("PRAGMA table_info(\"{table}\")"))?;
    let rows = q
        .query_map([], |r| r.get::<_, String>(1))?
        .collect::<rusqlite::Result<HashSet<_>>>()?;
    Ok(rows)
}

fn col_i64(r: &rusqlite::Row<'_>, idx: usize) -> Option<i64> {
    use rusqlite::types::ValueRef;
    match r.get_ref(idx).ok()? {
        ValueRef::Null | ValueRef::Blob(_) => None,
        ValueRef::Integer(n) => Some(n),
        ValueRef::Real(n) => n.is_finite().then_some(n as i64),
        ValueRef::Text(bytes) => {
            let s = std::str::from_utf8(bytes).ok()?.trim();
            if s.is_empty() {
                return None;
            }
            s.parse::<i64>()
                .ok()
                .or_else(|| {
                    s.parse::<f64>()
                        .ok()
                        .filter(|n| n.is_finite())
                        .map(|n| n as i64)
                })
                .or_else(|| {
                    chrono::DateTime::parse_from_rfc3339(s)
                        .ok()
                        .map(|d| d.timestamp_millis())
                })
        }
    }
}

fn detect_schema(c: &Connection) -> Result<Schema> {
    let tables = table_set(c)?;
    let has_v1 =
        tables.contains("session") && tables.contains("message") && tables.contains("part");
    if !has_v1 {
        return Ok(Schema::V2);
    }
    let has_v2 = tables.contains("session_v2") && tables.contains("session_message");
    if !has_v2 {
        return Ok(Schema::V1);
    }
    let v2_cols = table_cols(c, "session_v2")?;
    if !v2_cols.contains("project_id") || !v2_cols.contains("time_updated") {
        return Ok(Schema::V1);
    }
    let (v2_count, v2_max): (i64, i64) = c.query_row(
        "SELECT COUNT(*), MAX(CASE WHEN typeof(time_updated) IN ('integer','real') THEN time_updated END), MAX(CASE WHEN typeof(time_updated)='text' THEN time_updated END) FROM session_v2",
        [],
        |r| {
            let cnt = col_i64(r, 0).unwrap_or(0);
            let max_num = col_i64(r, 1).unwrap_or(0);
            let max_txt = col_i64(r, 2).unwrap_or(0);
            Ok((cnt, max_num.max(max_txt)))
        },
    )?;
    if v2_count == 0 {
        return Ok(Schema::V1);
    }
    let (v1_count, v1_max): (i64, i64) = c.query_row(
        "SELECT COUNT(*), MAX(CASE WHEN typeof(time_updated) IN ('integer','real') THEN time_updated END), MAX(CASE WHEN typeof(time_updated)='text' THEN time_updated END) FROM session",
        [],
        |r| {
            let cnt = col_i64(r, 0).unwrap_or(0);
            let max_num = col_i64(r, 1).unwrap_or(0);
            let max_txt = col_i64(r, 2).unwrap_or(0);
            Ok((cnt, max_num.max(max_txt)))
        },
    )?;
    if v1_count == 0 || v2_max >= v1_max {
        Ok(Schema::V2)
    } else {
        Ok(Schema::V1)
    }
}

fn ensure_schema_v2(c: &Connection) -> Result<()> {
    c.execute_batch("CREATE TABLE IF NOT EXISTS project (
        id TEXT PRIMARY KEY,worktree TEXT NOT NULL,vcs TEXT,name TEXT,icon_url TEXT,icon_url_override TEXT,icon_color TEXT,
        time_created INTEGER NOT NULL,time_updated INTEGER NOT NULL,time_initialized INTEGER,time_active INTEGER NOT NULL DEFAULT 0,
        time_archived INTEGER,sandboxes TEXT NOT NULL DEFAULT '[]',commands TEXT);
        CREATE TABLE IF NOT EXISTS session_v2 (
        id TEXT PRIMARY KEY,project_id TEXT NOT NULL,workspace_id TEXT,parent_id TEXT,fork_session_id TEXT,fork_boundary TEXT,
        slug TEXT NOT NULL,directory TEXT NOT NULL,path TEXT,title TEXT,version TEXT NOT NULL,share_url TEXT,
        summary_additions INTEGER,summary_deletions INTEGER,summary_files INTEGER,summary_diffs TEXT,metadata TEXT,
        cost REAL NOT NULL DEFAULT 0,tokens_input INTEGER NOT NULL DEFAULT 0,tokens_output INTEGER NOT NULL DEFAULT 0,
        tokens_reasoning INTEGER NOT NULL DEFAULT 0,tokens_cache_read INTEGER NOT NULL DEFAULT 0,tokens_cache_write INTEGER NOT NULL DEFAULT 0,
        revert TEXT,permission TEXT,agent TEXT,model TEXT,time_created INTEGER NOT NULL,time_updated INTEGER NOT NULL,
        time_busy INTEGER,time_idle INTEGER,time_viewed INTEGER,idle_outcome TEXT,time_compacting INTEGER,time_archived INTEGER,
        time_suspended INTEGER,resume_attempts INTEGER NOT NULL DEFAULT 0);
        CREATE TABLE IF NOT EXISTS session_message (id TEXT PRIMARY KEY,session_id TEXT NOT NULL,type TEXT NOT NULL,
        seq INTEGER NOT NULL,time_created INTEGER NOT NULL,time_updated INTEGER NOT NULL,data TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS event_sequence (aggregate_id TEXT PRIMARY KEY,seq INTEGER NOT NULL,owner_id TEXT);")?;
    Ok(())
}

fn norm_worktree(p: &str) -> String {
    let s = strip_long(p).replace('\\', "/");
    let trimmed = s.trim_end_matches('/');
    if trimmed.is_empty() && !s.is_empty() {
        "/".into()
    } else {
        trimmed.to_lowercase()
    }
}

fn insert_cols(
    c: &Connection,
    table: &str,
    existing: &HashSet<String>,
    fields: Vec<(&str, SqlValue)>,
) -> Result<()> {
    let mut names = Vec::new();
    let mut vals = Vec::new();
    for (name, val) in fields {
        if existing.contains(name) {
            names.push(format!("\"{name}\""));
            vals.push(val);
        }
    }
    let placeholders = vec!["?"; names.len()].join(",");
    let sql = format!(
        "INSERT INTO \"{table}\"({}) VALUES ({placeholders})",
        names.join(",")
    );
    c.execute(&sql, rusqlite::params_from_iter(vals))?;
    Ok(())
}

fn is_temp_project(path: &str) -> bool {
    if ephemeral(path) {
        return true;
    }
    let p = strip_long(path).replace('\\', "/").to_lowercase();
    p.contains("/appdata/local/temp/")
        || p.contains("/temp/opencode")
        || p.contains("/.gemini/antigravity/brain/")
        || p.starts_with("/tmp/")
        || p == "/tmp"
        || p.starts_with("/private/tmp/")
        || p.starts_with("/var/folders/")
}

fn is_drive_root(norm: &str) -> bool {
    norm == "/"
        || (norm.len() == 2
            && norm.as_bytes()[0].is_ascii_alphabetic()
            && norm.as_bytes()[1] == b':')
}

fn select_or_create_project(
    tx: &Connection,
    meta_dir: &str,
    now_ms: i64,
    is_v1: bool,
    prefer_native_sep: bool,
) -> Result<(String, String, String)> {
    let pcols = table_cols(tx, "project")?;
    let active_expr = if pcols.contains("time_active") {
        "COALESCE(time_active, 0)"
    } else {
        "0"
    };
    let archived_expr = if pcols.contains("time_archived") {
        "time_archived"
    } else {
        "NULL"
    };
    let order_expr = if pcols.contains("time_active") {
        "COALESCE(CAST(time_active AS INTEGER), 0) DESC, COALESCE(CAST(time_updated AS INTEGER), 0) DESC"
    } else {
        "COALESCE(CAST(time_updated AS INTEGER), 0) DESC"
    };
    let sql = format!(
        "SELECT id, worktree, {archived_expr}, {active_expr}, COALESCE(CAST(time_updated AS INTEGER), 0) FROM project ORDER BY {order_expr}"
    );
    let mut q = tx.prepare(&sql)?;
    let rows = q
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                col_i64(r, 2),
                col_i64(r, 3).unwrap_or(0),
                col_i64(r, 4).unwrap_or(0),
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(q);

    let meta_norm = if meta_dir.is_empty() {
        String::new()
    } else {
        norm_worktree(meta_dir)
    };
    let home_norm = norm_worktree(&home_dir().to_string_lossy());

    let sess_table = if is_v1 { "session" } else { "session_v2" };
    let mut proj_stats: HashMap<String, (i64, i64)> = HashMap::new();
    let mut latest_dir_by_proj: HashMap<String, String> = HashMap::new();
    let mut dir_match: Option<(String, String, String)> = None;

    if let Ok(scols) = table_cols(tx, sess_table) {
        if scols.contains("project_id")
            && scols.contains("directory")
            && scols.contains("time_updated")
        {
            let not_arch = if scols.contains("time_archived") {
                "WHERE time_archived IS NULL"
            } else {
                ""
            };
            let active_projects: HashMap<&str, &str> = rows
                .iter()
                .filter(|(_, _, arch, _, _)| arch.is_none())
                .map(|(id, wt, _, _, _)| (id.as_str(), wt.as_str()))
                .collect();
            if let Ok(mut sq) = tx.prepare(&format!(
                "SELECT project_id, directory, COALESCE(CAST(time_updated AS INTEGER), 0) FROM \"{sess_table}\" {not_arch} ORDER BY CAST(time_updated AS INTEGER) DESC"
            )) {
                if let Ok(srows) = sq.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        col_i64(r, 2).unwrap_or(0),
                    ))
                }) {
                    for (pid, sdir, supd) in srows.flatten() {
                        let entry = proj_stats.entry(pid.clone()).or_insert((0, 0));
                        entry.0 += 1;
                        if supd > entry.1 {
                            entry.1 = supd;
                        }
                        if !sdir.trim().is_empty() && !latest_dir_by_proj.contains_key(&pid) {
                            latest_dir_by_proj.insert(pid.clone(), sdir.clone());
                        }
                        if dir_match.is_none() && !meta_norm.is_empty() {
                            if let Some(&wt) = active_projects.get(pid.as_str()) {
                                if norm_worktree(&sdir) == meta_norm {
                                    dir_match = Some((pid, sdir, wt.to_owned()));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let raw_fallback = if meta_dir.is_empty() {
        home_dir().to_string_lossy().to_string()
    } else {
        meta_dir.to_string()
    };
    let fallback = if prefer_native_sep && cfg!(windows) {
        raw_fallback.replace('/', "\\")
    } else {
        raw_fallback.replace('\\', "/")
    };

    let mut picked_dir_override: Option<String> = None;
    let mut picked: Option<(String, String, bool)> = None;

    if let Some((pid, sdir, wt)) = dir_match {
        picked_dir_override = Some(sdir);
        picked = Some((pid, wt, false));
    }
    if picked.is_none() && !meta_norm.is_empty() {
        picked = rows
            .iter()
            .find(|(_, wt, arch, _, _)| arch.is_none() && norm_worktree(wt) == meta_norm)
            .map(|(id, wt, _, _, _)| (id.clone(), wt.clone(), false));
    }
    if picked.is_none() && !meta_norm.is_empty() {
        picked = rows
            .iter()
            .filter(|(id, wt, arch, _, _)| {
                if arch.is_some() || id == "global" {
                    return false;
                }
                let wt_norm = norm_worktree(wt);
                !is_drive_root(&wt_norm)
                    && wt_norm != home_norm
                    && meta_norm.starts_with(&format!("{wt_norm}/"))
            })
            .max_by_key(|(_, wt, _, _, _)| norm_worktree(wt).len())
            .map(|(id, wt, _, _, _)| (id.clone(), wt.clone(), false));
    }
    let rank = |id: &str, active: i64, updated: i64| -> (i64, i64, i64, i64) {
        let (cnt, max_upd) = proj_stats.get(id).copied().unwrap_or((0, 0));
        (max_upd, cnt, active, updated)
    };
    if picked.is_none() {
        picked = rows
            .iter()
            .filter(|(id, wt, arch, _, _)| {
                arch.is_none()
                    && id != "global"
                    && wt != "/"
                    && !is_temp_project(wt)
                    && proj_stats.get(id).is_some_and(|(cnt, _)| *cnt > 0)
            })
            .max_by_key(|(id, _, _, active, updated)| rank(id, *active, *updated))
            .map(|(id, wt, _, _, _)| (id.clone(), wt.clone(), false));
    }
    if picked.is_none() {
        picked = rows
            .iter()
            .find(|(id, _, arch, _, _)| {
                arch.is_none()
                    && id == "global"
                    && proj_stats.get(id).is_some_and(|(cnt, _)| *cnt > 0)
            })
            .map(|(id, wt, _, _, _)| (id.clone(), wt.clone(), false));
    }
    if picked.is_none() {
        picked = rows
            .iter()
            .filter(|(id, wt, arch, _, _)| {
                arch.is_none() && id != "global" && wt != "/" && !is_temp_project(wt)
            })
            .max_by_key(|(_, _, _, active, updated)| (*active, *updated))
            .map(|(id, wt, _, _, _)| (id.clone(), wt.clone(), false));
    }
    if picked.is_none() {
        picked = rows
            .iter()
            .filter(|(id, wt, arch, _, _)| arch.is_none() && id != "global" && wt != "/")
            .max_by_key(|(id, _, _, active, updated)| rank(id, *active, *updated))
            .map(|(id, wt, _, _, _)| (id.clone(), wt.clone(), false));
    }
    if picked.is_none() {
        picked = rows
            .iter()
            .find(|(_, _, arch, _, _)| arch.is_none())
            .map(|(id, wt, _, _, _)| (id.clone(), wt.clone(), false));
    }
    if picked.is_none() {
        picked = rows
            .first()
            .map(|(id, wt, arch, _, _)| (id.clone(), wt.clone(), arch.is_some()));
    }

    if let Some((pid, worktree, was_archived)) = picked {
        let dir = if let Some(override_dir) = picked_dir_override {
            override_dir
        } else if worktree.is_empty() || worktree == "/" {
            if meta_dir.is_empty() {
                latest_dir_by_proj
                    .get(&pid)
                    .cloned()
                    .unwrap_or_else(|| fallback.clone())
            } else {
                fallback.clone()
            }
        } else {
            worktree.clone()
        };
        let unarchive = if was_archived && pcols.contains("time_archived") {
            ", time_archived = NULL"
        } else {
            ""
        };
        if pcols.contains("time_active") {
            let _ = tx.execute(
                &format!(
                    "UPDATE project SET time_updated = MAX(COALESCE(time_updated, 0), ?), time_active = MAX(COALESCE(time_active, 0), ?){unarchive} WHERE id = ?"
                ),
                params![now_ms, now_ms, pid],
            );
        } else if pcols.contains("time_updated") {
            let _ = tx.execute(
                &format!(
                    "UPDATE project SET time_updated = MAX(COALESCE(time_updated, 0), ?){unarchive} WHERE id = ?"
                ),
                params![now_ms, pid],
            );
        }
        let root = if worktree.is_empty() {
            dir.clone()
        } else {
            worktree
        };
        Ok((pid, dir, root))
    } else {
        let pid = hex::encode(Sha1::digest(fallback.as_bytes()));
        insert_cols(
            tx,
            "project",
            &pcols,
            vec![
                ("id", SqlValue::Text(pid.clone())),
                ("worktree", SqlValue::Text(fallback.clone())),
                ("time_created", SqlValue::Integer(now_ms)),
                ("time_updated", SqlValue::Integer(now_ms)),
                ("time_active", SqlValue::Integer(now_ms)),
                ("sandboxes", SqlValue::Text("[]".into())),
            ],
        )?;
        Ok((pid, fallback.clone(), fallback))
    }
}

fn template_v2(c: &Connection) -> Value {
    let mut tpl = json!({"version":"2.2.5","agent":"build","model_id":"nemotron-3.5-super-vl-free","provider_id":"opencode","variant":"default"});
    let scols = table_cols(c, "session_v2").unwrap_or_default();
    let mut recent_sid: Option<String> = None;
    if scols.contains("agent") && scols.contains("model") {
        if let Ok((sid, version, agent, model)) = c.query_row(
            "SELECT id,version,agent,model FROM session_v2 WHERE agent IS NOT NULL AND model IS NOT NULL AND slug NOT LIKE 'imported-%' ORDER BY CAST(time_updated AS INTEGER) DESC LIMIT 1",
            [],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)),
        ) {
            recent_sid = Some(sid);
            if !version.is_empty() {
                tpl["version"] = json!(version);
            }
            if !agent.is_empty() {
                tpl["agent"] = json!(agent);
            }
            if let Ok(m) = serde_json::from_str::<Value>(&model) {
                if !s(&m, "id").is_empty() {
                    tpl["model_id"] = m["id"].clone();
                }
                if !s(&m, "providerID").is_empty() {
                    tpl["provider_id"] = m["providerID"].clone();
                }
            }
        }
    } else if let Ok((sid, version)) = c.query_row(
        "SELECT id,version FROM session_v2 WHERE slug NOT LIKE 'imported-%' ORDER BY CAST(time_updated AS INTEGER) DESC LIMIT 1",
        [],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
    ) {
        recent_sid = Some(sid);
        if !version.is_empty() {
            tpl["version"] = json!(version);
        }
    }
    let mut found_variant = false;
    if let Some(sid) = recent_sid.as_deref() {
        if let Ok(mut q) = c.prepare(
            "SELECT data FROM session_message WHERE session_id=? AND type='assistant' ORDER BY seq DESC LIMIT 20",
        ) {
            if let Ok(rows) = q.query_map([sid], |r| r.get::<_, String>(0)) {
                for raw in rows.flatten() {
                    if let Ok(data) = serde_json::from_str::<Value>(&raw) {
                        if !s(&data["model"], "variant").is_empty() {
                            tpl["variant"] = data["model"]["variant"].clone();
                            found_variant = true;
                            break;
                        }
                    }
                }
            }
        }
    }
    if !found_variant {
        if let Ok(data) = c.query_row(
            "SELECT data FROM (SELECT data FROM session_message WHERE type='assistant' ORDER BY time_created DESC LIMIT 100) WHERE data LIKE '%\"variant\"%' LIMIT 1",
            [],
            |r| r.get::<_, String>(0),
        ) {
            if let Ok(data) = serde_json::from_str::<Value>(&data) {
                if !s(&data["model"], "variant").is_empty() {
                    tpl["variant"] = data["model"]["variant"].clone();
                }
            }
        }
    }
    tpl
}

fn template_v1(c: &Connection) -> Value {
    let mut tpl = json!({"version":"1.4.0","agent":"build","model_id":"claude-sonnet-4-5","provider_id":"opencode"});
    if let Ok(version) = c.query_row(
        "SELECT version FROM session WHERE slug NOT LIKE 'imported-%' ORDER BY time_updated DESC LIMIT 1",
        [],
        |r| r.get::<_, String>(0),
    ) {
        if !version.is_empty() {
            tpl["version"] = json!(version);
        }
    }
    if let Ok(mut q) = c.prepare("SELECT data FROM message ORDER BY time_created DESC LIMIT 40") {
        if let Ok(rows) = q.query_map([], |r| r.get::<_, String>(0)) {
            for raw in rows.flatten() {
                let Ok(v) = serde_json::from_str::<Value>(&raw) else {
                    continue;
                };
                if !s(&v, "agent").is_empty() {
                    tpl["agent"] = v["agent"].clone();
                }
                let mid =
                    nonempty(s(&v, "modelID")).or_else(|| nonempty(s(&v["model"], "modelID")));
                let pid = nonempty(s(&v, "providerID"))
                    .or_else(|| nonempty(s(&v["model"], "providerID")));
                if let (Some(m), Some(p)) = (mid, pid) {
                    tpl["model_id"] = json!(m);
                    tpl["provider_id"] = json!(p);
                    break;
                }
            }
        }
    }
    tpl
}

struct WriterV2<'a> {
    c: &'a Connection,
    sid: &'a str,
    agent: &'a str,
    model: Value,
    tokens: Value,
    seq: i64,
    counter: i64,
    prev: Option<String>,
    parts: Vec<Value>,
    start: Option<i64>,
    end: Option<i64>,
    first: i64,
}

impl WriterV2<'_> {
    fn insert(&mut self, mid: &str, kind: &str, start: i64, end: i64, data: &Value) -> Result<()> {
        let mut stmt = self.c.prepare_cached(
            "INSERT INTO session_message(id,session_id,type,seq,time_created,time_updated,data) VALUES (?,?,?,?,?,?,?)",
        )?;
        stmt.execute(params![
            mid,
            self.sid,
            kind,
            self.seq,
            start,
            end,
            serde_json::to_string(data)?
        ])?;
        self.seq += 1;
        self.prev = Some(mid.to_string());
        Ok(())
    }
    fn next_id(&mut self, ms: i64) -> String {
        let out = id("msg", ms, self.counter, false);
        self.counter += 1;
        out
    }
    fn part(&mut self, part: Value, ms: i64) {
        if self.start.is_none() {
            self.start = Some(ms);
        }
        self.end = Some(ms);
        self.parts.push(part);
    }
    fn has_tool(&self) -> bool {
        self.parts.iter().any(|p| p["type"] == "tool")
    }
    fn flush(&mut self) -> Result<()> {
        if self.parts.is_empty() {
            return Ok(());
        }
        let start = self.start.unwrap_or(self.first);
        let end = self.end.unwrap_or(start);
        let tool = self.has_tool();
        let mid = self.next_id(start);
        let data = json!({"time":{"created":start,"streamed":end,"completed":end},"agent":self.agent,"model":self.model,
            "content":self.parts,"finish":if tool{"tool-calls"}else{"stop"},"rawFinish":if tool{"tool_calls"}else{"stop"},
            "cost":0,"tokens":self.tokens});
        self.insert(&mid, "assistant", start, end, &data)?;
        self.parts.clear();
        self.start = None;
        self.end = None;
        Ok(())
    }
}

struct WriterV1<'a> {
    c: &'a Connection,
    sid: &'a str,
    agent: &'a str,
    model_id: &'a str,
    provider_id: &'a str,
    directory: &'a str,
    worktree: &'a str,
    user_model: Value,
    tokens: Value,
    msg_counter: i64,
    part_counter: i64,
    last_user_id: String,
    parts: Vec<(i64, i64, Value)>,
    start: Option<i64>,
    end: Option<i64>,
    first: i64,
}

impl WriterV1<'_> {
    fn next_msg_id(&mut self, ms: i64) -> String {
        let out = id("msg", ms, self.msg_counter, false);
        self.msg_counter += 1;
        out
    }
    fn next_part_id(&mut self, ms: i64) -> String {
        let out = id("prt", ms, self.part_counter, false);
        self.part_counter += 1;
        out
    }
    fn insert_msg(&self, mid: &str, start: i64, end: i64, data: &Value) -> Result<()> {
        let mut stmt = self.c.prepare_cached(
            "INSERT INTO message(id,session_id,time_created,time_updated,data) VALUES (?,?,?,?,?)",
        )?;
        stmt.execute(params![
            mid,
            self.sid,
            start,
            end,
            serde_json::to_string(data)?
        ])?;
        Ok(())
    }
    fn insert_part(&mut self, mid: &str, start: i64, end: i64, data: &Value) -> Result<()> {
        let pid = self.next_part_id(start);
        let mut stmt = self.c.prepare_cached(
            "INSERT INTO part(id,message_id,session_id,time_created,time_updated,data) VALUES (?,?,?,?,?,?)",
        )?;
        stmt.execute(params![
            pid,
            mid,
            self.sid,
            start,
            end,
            serde_json::to_string(data)?
        ])?;
        Ok(())
    }
    fn ensure_parent_user(&mut self, ms: i64) -> Result<()> {
        if !self.last_user_id.is_empty() {
            return Ok(());
        }
        let user_ts = ms.saturating_sub(1);
        let mid = self.next_msg_id(user_ts);
        let msg = json!({
            "role": "user",
            "time": { "created": user_ts },
            "agent": self.agent,
            "model": self.user_model
        });
        self.insert_msg(&mid, user_ts, user_ts, &msg)?;
        self.insert_part(
            &mid,
            user_ts,
            user_ts,
            &json!({"type":"text","text":"Imported dialogue","synthetic":true}),
        )?;
        self.last_user_id = mid;
        Ok(())
    }
    fn push_part(&mut self, part: Value, start: i64, end: i64) {
        if self.start.is_none() {
            self.start = Some(start);
        }
        self.end = Some(self.end.map_or(end, |prev| prev.max(end)));
        self.parts.push((start, end, part));
    }
    fn has_tool(&self) -> bool {
        self.parts.iter().any(|(_, _, p)| p["type"] == "tool")
    }
    fn flush(&mut self) -> Result<()> {
        if self.parts.is_empty() {
            return Ok(());
        }
        let start = self.start.unwrap_or(self.first);
        let end = self.end.unwrap_or(start);
        self.ensure_parent_user(start)?;
        let tool = self.has_tool();
        let mid = self.next_msg_id(start);
        let msg_data = json!({
            "role": "assistant",
            "time": { "created": start, "completed": end },
            "parentID": self.last_user_id,
            "modelID": self.model_id,
            "providerID": self.provider_id,
            "mode": self.agent,
            "agent": self.agent,
            "path": { "cwd": self.directory, "root": self.worktree },
            "cost": 0,
            "tokens": self.tokens,
            "finish": if tool { "tool-calls" } else { "stop" }
        });
        self.insert_msg(&mid, start, end, &msg_data)?;
        let pending = std::mem::take(&mut self.parts);
        for (ps, pe, pdata) in pending {
            self.insert_part(&mid, ps, pe, &pdata)?;
        }
        self.start = None;
        self.end = None;
        Ok(())
    }
}

fn map_tool_fields(inv: &tools::ToolInvocation, v1: bool) -> (String, Value, Value) {
    match &inv.canonical {
        tools::CanonicalTool::Shell { command, .. } => (
            if v1 { "bash".into() } else { "shell".into() },
            json!({"command": command}),
            json!({"status":"completed","truncated":false,"exit":if inv.is_error{1}else{0}}),
        ),
        tools::CanonicalTool::Read {
            path,
            start_line,
            end_line,
        } => {
            let mut inp = if v1 {
                json!({"filePath": path})
            } else {
                json!({"path": path})
            };
            if let Some(s) = *start_line {
                inp["offset"] = json!(s);
                if let Some(end) = end_line.filter(|end| *end >= s) {
                    inp["limit"] = json!(end - s + 1);
                }
            }
            ("read".into(), inp, json!({"truncated":false}))
        }
        tools::CanonicalTool::Write { path, content } => (
            "write".into(),
            if v1 {
                json!({"filePath": path, "content": content})
            } else {
                json!({"path": path, "content": content})
            },
            json!({"truncated":false}),
        ),
        tools::CanonicalTool::Edit {
            path,
            old_string,
            new_string,
            diff,
            content,
        } => {
            if !old_string.is_empty() {
                let udiff = diff
                    .clone()
                    .unwrap_or_else(|| tools::build_unified_diff(old_string, new_string));
                let (adds, dels) = tools::count_diff_stats(&udiff);
                (
                    "edit".into(),
                    if v1 {
                        json!({"filePath": path, "oldString": old_string, "newString": new_string})
                    } else {
                        json!({"path": path, "oldString": old_string, "newString": new_string})
                    },
                    json!({"files":[{"file":path,"patch":udiff,"status":"modified","additions":adds,"deletions":dels}],"truncated":false}),
                )
            } else {
                let body = content.clone().unwrap_or_else(|| new_string.clone());
                (
                    "write".into(),
                    if v1 {
                        json!({"filePath": path, "content": body})
                    } else {
                        json!({"path": path, "content": body})
                    },
                    json!({"truncated":false}),
                )
            }
        }
        tools::CanonicalTool::Delete { path } => (
            if v1 { "bash".into() } else { "shell".into() },
            json!({"command": format!("rm -f {}", tools::shell_quote(path))}),
            json!({"status":"completed","truncated":false,"exit":if inv.is_error{1}else{0}}),
        ),
        tools::CanonicalTool::ListDir { path, pattern } => (
            "glob".into(),
            json!({"pattern": pattern.clone().unwrap_or_else(|| "*".into()), "path": path}),
            json!({"truncated":false}),
        ),
        tools::CanonicalTool::Grep { pattern, path } => {
            let mut inp = json!({"pattern": pattern});
            if let Some(p) = path.as_deref().filter(|s| !s.is_empty()) {
                inp["path"] = json!(p);
            }
            let matches = inv
                .result_text
                .lines()
                .filter(|l| !l.trim().is_empty())
                .count();
            (
                "grep".into(),
                inp,
                json!({"matches":matches,"truncated":false}),
            )
        }
        tools::CanonicalTool::WebSearch { query } => (
            "websearch".into(),
            json!({"query": query}),
            json!({"truncated":false}),
        ),
        tools::CanonicalTool::Generic { name, args } => (
            tools::api_tool_name(name).to_ascii_lowercase(),
            if args.is_object() {
                args.clone()
            } else {
                json!({})
            },
            json!({"status":"completed","truncated":false}),
        ),
    }
}

pub(super) fn import(
    doc: &Value,
    db: &Path,
    title: Option<&str>,
    include_tools: bool,
) -> Result<Value> {
    let entries = filtered(doc, include_tools)?;
    let title = title_for(doc, &entries, title);
    let mut meta_dir = strip_long(&s(&doc["meta"], "directory")).replace('\\', "/");
    if ephemeral(&meta_dir) {
        meta_dir.clear();
    }
    let now = now_sec();
    let now_ms = (now * 1000.0) as i64;
    let times = timestamps(&entries, now);
    let first = (times[0] * 1000.0) as i64;
    let last = first.max((times[times.len() - 1] * 1000.0) as i64);
    let sid = id("ses", now_ms, 1, true);
    let slug = format!("imported-{}", &uuid_hex()[..8]);
    let mut c = connection(db)?;
    let _ = c.execute_batch("PRAGMA foreign_keys = ON;");
    let schema = detect_schema(&c)?;
    let out = match schema {
        Schema::V1 => import_v1(
            &mut c, &entries, &times, &title, &meta_dir, &sid, &slug, first, last, now_ms,
        )?,
        Schema::V2 => import_v2(
            &mut c, &entries, &times, &title, &meta_dir, &sid, &slug, first, last, now_ms,
        )?,
    };
    if c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").is_err() {
        let _ = c.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn import_v2(
    c: &mut Connection,
    entries: &[Value],
    times: &[f64],
    title: &str,
    meta_dir: &str,
    sid: &str,
    slug: &str,
    first: i64,
    mut last: i64,
    now_ms: i64,
) -> Result<Value> {
    ensure_schema_v2(c)?;
    let tables = table_set(c)?;
    let scols = table_cols(c, "session_v2")?;
    let tpl = template_v2(c);
    let agent = s(&tpl, "agent").to_string();
    let model_id = s(&tpl, "model_id").to_string();
    let provider = s(&tpl, "provider_id").to_string();
    let model = json!({"id":model_id,"providerID":provider,"variant":tpl["variant"]});
    let user_model = json!({"modelID":model_id,"providerID":provider});
    let session_model = serde_json::to_string(&json!({"id":model_id,"providerID":provider}))?;
    let tokens = json!({"input":0,"output":0,"reasoning":0,"cache":{"read":0,"write":0}});
    let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let (project_id, directory, _) = select_or_create_project(&tx, meta_dir, now_ms, false, false)?;
    insert_cols(
        &tx,
        "session_v2",
        &scols,
        vec![
            ("id", SqlValue::Text(sid.into())),
            ("project_id", SqlValue::Text(project_id)),
            ("slug", SqlValue::Text(slug.into())),
            ("directory", SqlValue::Text(directory)),
            ("path", SqlValue::Text(String::new())),
            ("title", SqlValue::Text(title.into())),
            ("version", SqlValue::Text(s(&tpl, "version").into())),
            ("cost", SqlValue::Real(0.0)),
            ("tokens_input", SqlValue::Integer(0)),
            ("tokens_output", SqlValue::Integer(0)),
            ("tokens_reasoning", SqlValue::Integer(0)),
            ("tokens_cache_read", SqlValue::Integer(0)),
            ("tokens_cache_write", SqlValue::Integer(0)),
            ("permission", SqlValue::Text("[]".into())),
            ("agent", SqlValue::Text(agent.clone())),
            ("model", SqlValue::Text(session_model)),
            ("time_created", SqlValue::Integer(first)),
            ("time_updated", SqlValue::Integer(last.max(now_ms))),
            ("time_busy", SqlValue::Integer(first)),
            ("time_idle", SqlValue::Integer(last)),
            ("time_viewed", SqlValue::Integer(last)),
            ("idle_outcome", SqlValue::Text("succeeded".into())),
            ("resume_attempts", SqlValue::Integer(0)),
        ],
    )?;
    let mut w = WriterV2 {
        c: &tx,
        sid,
        agent: &agent,
        model: model.clone(),
        tokens: tokens.clone(),
        seq: 1,
        counter: 1,
        prev: None,
        parts: Vec::new(),
        start: None,
        end: None,
        first,
    };
    let mut i = 0usize;
    while i < entries.len() {
        let e = &entries[i];
        let time = times[i];
        let ms = (time * 1000.0) as i64;
        last = last.max(ms);
        let kind = nonempty(s(e, "kind")).unwrap_or_else(|| "assistant".into());
        let text = s(e, "text");
        if kind == "assistant" {
            i += 1;
            if w.has_tool() {
                w.flush()?;
            }
            w.part(json!({"type":"text","text":text}), ms);
            continue;
        }
        if kind == "tool" && e["subtype"] == "thinking" {
            i += 1;
            if !text.trim().is_empty() {
                if w.has_tool() {
                    w.flush()?;
                }
                w.part(
                    json!({"type":"reasoning","text":text,"time":{"created":ms,"completed":ms}}),
                    ms,
                );
            }
            continue;
        }
        if kind == "tool" {
            let inv = tools::consume_tool_pair(entries, times, &mut i);
            let call_ms = (inv.ts_call * 1000.0) as i64;
            let res_ms = ((inv.ts_result * 1000.0) as i64).max(call_ms);
            last = last.max(res_ms);
            let (name, input, meta) = map_tool_fields(&inv, false);
            let state = if inv.is_error {
                json!({"status":"error","input":input,"error":{"type":"aborted","message":if inv.result_text.is_empty(){"Tool error"}else{&inv.result_text}}})
            } else {
                json!({"status":"completed","input":input,"content":[{"type":"text","text":inv.result_text}],"metadata":meta})
            };
            w.part(
                json!({"type":"tool","id":format!("chatcmpl-tool-{}", &uuid_hex()[..16]),"name":name,"executed":false,"state":state,"time":{"created":call_ms,"ran":call_ms,"completed":res_ms}}),
                call_ms,
            );
            continue;
        }
        i += 1;
        w.flush()?;
        let mid = w.next_id(ms);
        let (typ, data) = match kind.as_str() {
            "user" => (
                "user",
                json!({"metadata":{"displayText":text,"comments":[],"attachments":[],"agent":agent,"model":user_model},"time":{"created":ms},"text":text,"files":[],"agents":[]}),
            ),
            "compact" => (
                "compaction",
                json!({"metadata":{"keepID":w.prev.as_deref().unwrap_or(&mid)},"time":{"created":ms},"status":"completed","reason":"auto","model":model,"summary":text}),
            ),
            "error" => (
                "assistant",
                json!({"time":{"created":ms,"completed":ms},"agent":agent,"model":model,"content":[],"finish":"error","error":{"type":"aborted","message":if text.is_empty(){"Error"}else{&text}},"cost":0,"tokens":tokens}),
            ),
            _ => (
                "system",
                json!({"metadata":{"notice":"instructions","instructionSources":[]},"time":{"created":ms},"text":text,"description":nonempty(s(e,"label")).unwrap_or_else(||"Imported context".into())}),
            ),
        };
        w.insert(&mid, typ, ms, ms, &data)?;
    }
    w.flush()?;
    let idle = w.next_id(last);
    w.insert(
        &idle,
        "idle",
        last,
        last,
        &json!({"time":{"created":last},"outcome":"succeeded"}),
    )?;
    let sequence = w.seq;
    drop(w);
    if tables.contains("event_sequence") {
        let es_cols = table_cols(&tx, "event_sequence")?;
        if es_cols.contains("owner_id") {
            tx.execute(
                "INSERT OR REPLACE INTO event_sequence(aggregate_id,seq,owner_id) VALUES (?,?,NULL)",
                params![sid, sequence],
            )?;
        } else {
            tx.execute(
                "INSERT OR REPLACE INTO event_sequence(aggregate_id,seq) VALUES (?,?)",
                params![sid, sequence],
            )?;
        }
    }
    let mut updates = vec![("time_updated", last.max(now_ms))];
    if scols.contains("time_idle") {
        updates.push(("time_idle", last));
    }
    if scols.contains("time_viewed") {
        updates.push(("time_viewed", last));
    }
    let set_clause = updates
        .iter()
        .map(|(k, _)| format!("\"{k}\"=?"))
        .collect::<Vec<_>>()
        .join(",");
    let mut vals: Vec<SqlValue> = updates.iter().map(|(_, v)| SqlValue::Integer(*v)).collect();
    vals.push(SqlValue::Text(sid.into()));
    tx.execute(
        &format!("UPDATE session_v2 SET {set_clause} WHERE id=?"),
        rusqlite::params_from_iter(vals),
    )?;
    tx.commit()?;
    Ok(json!({"provider":"opencode","cid":sid,"title":title,"entries":entries.len()}))
}

#[allow(clippy::too_many_arguments)]
fn import_v1(
    c: &mut Connection,
    entries: &[Value],
    times: &[f64],
    title: &str,
    meta_dir: &str,
    sid: &str,
    slug: &str,
    first: i64,
    mut last: i64,
    now_ms: i64,
) -> Result<Value> {
    let scols = table_cols(c, "session")?;
    let tpl = template_v1(c);
    let agent = s(&tpl, "agent").to_string();
    let model_id = s(&tpl, "model_id").to_string();
    let provider_id = s(&tpl, "provider_id").to_string();
    let user_model = json!({"providerID": provider_id, "modelID": model_id});
    let session_model = serde_json::to_string(&json!({"id": model_id, "providerID": provider_id}))?;
    let tokens = json!({"input":0,"output":0,"reasoning":0,"cache":{"read":0,"write":0}});
    let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let (project_id, directory, worktree) =
        select_or_create_project(&tx, meta_dir, now_ms, true, true)?;
    insert_cols(
        &tx,
        "session",
        &scols,
        vec![
            ("id", SqlValue::Text(sid.into())),
            ("project_id", SqlValue::Text(project_id)),
            ("slug", SqlValue::Text(slug.into())),
            ("directory", SqlValue::Text(directory.clone())),
            ("path", SqlValue::Text(String::new())),
            ("title", SqlValue::Text(title.into())),
            ("version", SqlValue::Text(s(&tpl, "version").into())),
            ("cost", SqlValue::Real(0.0)),
            ("tokens_input", SqlValue::Integer(0)),
            ("tokens_output", SqlValue::Integer(0)),
            ("tokens_reasoning", SqlValue::Integer(0)),
            ("tokens_cache_read", SqlValue::Integer(0)),
            ("tokens_cache_write", SqlValue::Integer(0)),
            ("permission", SqlValue::Text("[]".into())),
            ("agent", SqlValue::Text(agent.clone())),
            ("model", SqlValue::Text(session_model)),
            ("time_created", SqlValue::Integer(first)),
            ("time_updated", SqlValue::Integer(last.max(now_ms))),
        ],
    )?;
    let mut w = WriterV1 {
        c: &tx,
        sid,
        agent: &agent,
        model_id: &model_id,
        provider_id: &provider_id,
        directory: &directory,
        worktree: &worktree,
        user_model: user_model.clone(),
        tokens: tokens.clone(),
        msg_counter: 1,
        part_counter: 1,
        last_user_id: String::new(),
        parts: Vec::new(),
        start: None,
        end: None,
        first,
    };
    let mut i = 0usize;
    while i < entries.len() {
        let e = &entries[i];
        let time = times[i];
        let ms = (time * 1000.0) as i64;
        last = last.max(ms);
        let kind = nonempty(s(e, "kind")).unwrap_or_else(|| "assistant".into());
        let text = s(e, "text");
        if kind == "assistant" {
            i += 1;
            if w.has_tool() {
                w.flush()?;
            }
            w.push_part(
                json!({"type":"text","text":text,"time":{"start":ms,"end":ms}}),
                ms,
                ms,
            );
            continue;
        }
        if kind == "tool" && e["subtype"] == "thinking" {
            i += 1;
            if !text.trim().is_empty() {
                if w.has_tool() {
                    w.flush()?;
                }
                w.push_part(
                    json!({"type":"reasoning","text":text,"time":{"start":ms,"end":ms}}),
                    ms,
                    ms,
                );
            }
            continue;
        }
        if kind == "tool" {
            let inv = tools::consume_tool_pair(entries, times, &mut i);
            let call_ms = (inv.ts_call * 1000.0) as i64;
            let res_ms = ((inv.ts_result * 1000.0) as i64).max(call_ms);
            last = last.max(res_ms);
            let (name, input, meta) = map_tool_fields(&inv, true);
            let state = if inv.is_error {
                json!({
                    "status": "error",
                    "input": input,
                    "error": if inv.result_text.is_empty() { "Tool error" } else { &inv.result_text },
                    "metadata": meta,
                    "time": { "start": call_ms, "end": res_ms }
                })
            } else {
                json!({
                    "status": "completed",
                    "input": input,
                    "output": inv.result_text,
                    "title": name,
                    "metadata": meta,
                    "time": { "start": call_ms, "end": res_ms }
                })
            };
            w.push_part(
                json!({
                    "type": "tool",
                    "callID": format!("call_{}", &uuid_hex()[..16]),
                    "tool": name,
                    "state": state
                }),
                call_ms,
                res_ms,
            );
            continue;
        }
        i += 1;
        w.flush()?;
        match kind.as_str() {
            "user" => {
                let mid = w.next_msg_id(ms);
                let msg = json!({
                    "role": "user",
                    "time": { "created": ms },
                    "agent": agent,
                    "model": user_model
                });
                w.insert_msg(&mid, ms, ms, &msg)?;
                w.insert_part(&mid, ms, ms, &json!({"type":"text","text":text}))?;
                w.last_user_id = mid;
            }
            "compact" => {
                let mid = w.next_msg_id(ms);
                let msg = json!({
                    "role": "user",
                    "time": { "created": ms },
                    "agent": agent,
                    "model": user_model
                });
                w.insert_msg(&mid, ms, ms, &msg)?;
                w.insert_part(&mid, ms, ms, &json!({"type":"compaction","auto":true}))?;
                if !text.is_empty() {
                    w.insert_part(
                        &mid,
                        ms,
                        ms,
                        &json!({"type":"text","text":text,"synthetic":true}),
                    )?;
                }
                w.last_user_id = mid;
            }
            "error" => {
                w.ensure_parent_user(ms)?;
                let mid = w.next_msg_id(ms);
                let msg = json!({
                    "role": "assistant",
                    "time": { "created": ms, "completed": ms },
                    "parentID": w.last_user_id,
                    "modelID": model_id,
                    "providerID": provider_id,
                    "mode": agent,
                    "agent": agent,
                    "path": { "cwd": directory, "root": worktree },
                    "cost": 0,
                    "tokens": tokens,
                    "finish": "error",
                    "error": { "name": "UnknownError", "data": { "message": if text.is_empty() { "Error" } else { &text } } }
                });
                w.insert_msg(&mid, ms, ms, &msg)?;
            }
            _ => {
                let mid = w.next_msg_id(ms);
                let msg = json!({
                    "role": "user",
                    "time": { "created": ms },
                    "agent": agent,
                    "model": user_model
                });
                w.insert_msg(&mid, ms, ms, &msg)?;
                w.insert_part(
                    &mid,
                    ms,
                    ms,
                    &json!({"type":"text","text":text,"synthetic":true}),
                )?;
                w.last_user_id = mid;
            }
        }
    }
    w.flush()?;
    drop(w);
    tx.execute(
        "UPDATE session SET time_updated=? WHERE id=?",
        params![last.max(now_ms), sid],
    )?;
    tx.commit()?;
    Ok(json!({"provider":"opencode","cid":sid,"title":title,"entries":entries.len()}))
}
