use anyhow::{bail, Context, Result};
use chrono::{DateTime, Local, Utc};
#[cfg(unix)]
use fs2::FileExt;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
    time::UNIX_EPOCH,
};
use walkdir::WalkDir;

pub fn text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        _ => serde_json::to_string_pretty(v).unwrap_or_default(),
    }
}
pub fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}
pub fn required<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .with_context(|| format!("Требуется {key}."))
}
pub fn valid_id(id: &str) -> Result<()> {
    if id.is_empty() || id == "." || id == ".." || id.contains(['/', '\\', '\0', ':']) {
        bail!("Недопустимый идентификатор сессии.")
    }
    Ok(())
}
pub fn truncate(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}
pub fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub fn hash_file(path: &Path) -> Result<String> {
    let mut f = File::open(path)?;
    let mut h = Sha256::new();
    let mut b = vec![0u8; 256 * 1024];
    loop {
        let n = f.read(&mut b)?;
        if n == 0 {
            break;
        }
        h.update(&b[..n]);
    }
    Ok(format!("{:x}", h.finalize()))
}
pub fn fast_revision(path: &Path) -> Result<String> {
    let meta = fs::metadata(path)?;
    let len = meta.len();
    if len <= 2 * 1024 * 1024 {
        return hash_file(path);
    }
    let nanos = meta
        .modified()?
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let mut f = File::open(path)?;
    let mut h = Sha256::new();
    h.update(len.to_le_bytes());
    h.update(nanos.to_le_bytes());
    let mut head = [0u8; 4096];
    let mut head_len = 0usize;
    while head_len < head.len() {
        let n = f.read(&mut head[head_len..])?;
        if n == 0 {
            break;
        }
        head_len += n;
    }
    h.update(&head[..head_len]);
    let tail_start = len.saturating_sub(4096);
    f.seek(SeekFrom::Start(tail_start))?;
    let mut tail = [0u8; 4096];
    let mut tail_len = 0usize;
    while tail_len < tail.len() {
        let n = f.read(&mut tail[tail_len..])?;
        if n == 0 {
            break;
        }
        tail_len += n;
    }
    h.update(&tail[..tail_len]);
    Ok(format!("{:x}", h.finalize()))
}
pub fn content_signature(path: &Path) -> Option<String> {
    let meta = fs::metadata(path).ok()?;
    let len = meta.len();
    let nanos = meta
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_nanos();
    Some(format!("{len}:{nanos}"))
}
pub fn load_json(path: &Path) -> Result<Value> {
    serde_json::from_reader(File::open(path)?)
        .with_context(|| format!("Некорректный JSON: {}", path.display()))
}
pub fn save_json(path: &Path, value: &Value) -> Result<()> {
    atomic_write(path, &serde_json::to_vec_pretty(value)?)
}
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    crate::storage::atomic_write(path, bytes)
}
pub fn paths(root: &Path, extension: &str) -> Vec<PathBuf> {
    let mut p: Vec<_> = WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.file_type().is_file()
                && e.path().extension().and_then(|e| e.to_str()) == Some(extension)
        })
        .map(|e| e.into_path())
        .collect();
    p.sort();
    p
}
pub fn dirs(root: &Path) -> Vec<PathBuf> {
    let mut p: Vec<_> = fs::read_dir(root)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.file_type()
                .map(|t| t.is_dir() && !t.is_symlink())
                .unwrap_or(false)
        })
        .map(|e| e.path())
        .collect();
    p.sort_by(|a, b| b.cmp(a));
    p
}
pub fn size(root: &Path) -> u64 {
    WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}
pub fn mtime(path: &Path) -> f64 {
    fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|t| t.as_secs_f64())
        .unwrap_or(0.)
}
pub fn display_time(sec: f64) -> String {
    DateTime::from_timestamp(sec as i64, 0)
        .unwrap_or(DateTime::<Utc>::UNIX_EPOCH)
        .with_timezone(&Local)
        .format("%d.%m.%Y %H:%M")
        .to_string()
}
pub fn stamp() -> String {
    Local::now().format("%Y%m%d-%H%M%S-%6f").to_string()
}
pub fn now() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Micros, true)
}
pub fn safe_backup(root: &Path, path: &Path) -> Result<PathBuf> {
    let r = root.canonicalize()?;
    let p = path.canonicalize()?;
    if !p.starts_with(&r) || p == r || p.parent() == Some(r.as_path()) || !p.is_dir() {
        bail!("Недопустимый путь резервной копии.")
    }
    Ok(p)
}
pub fn safe_join(root: &Path, rel: &str) -> Result<PathBuf> {
    let normalized = rel.replace('\\', "/");
    let p = Path::new(&normalized);
    if p.as_os_str().is_empty()
        || p.is_absolute()
        || p.components()
            .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
    {
        bail!("Недопустимый путь назначения.")
    };
    let dest = root.join(p);
    let mut ancestor = dest.as_path();
    while !ancestor.exists() {
        ancestor = ancestor.parent().context("Нет каталога назначения")?;
    }
    if root.exists() && !ancestor.canonicalize()?.starts_with(root.canonicalize()?) {
        bail!("Путь назначения выходит за каталог данных.")
    }
    Ok(dest)
}
pub fn copy_checked_with_stats(src: &Path, dst: &Path) -> Result<(String, usize, u64)> {
    if let Some(p) = dst.parent() {
        fs::create_dir_all(p)?;
    }
    let mut reader = File::open(src)?;
    let out = File::create(dst)?;
    let mut writer = BufWriter::with_capacity(256 * 1024, out);
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    let mut lines = 0usize;
    let mut total_bytes = 0u64;
    let mut last_byte = None;
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        let chunk = &buf[..n];
        h.update(chunk);
        lines += chunk.iter().filter(|&&b| b == b'\n').count();
        total_bytes += n as u64;
        last_byte = Some(chunk[n - 1]);
        writer.write_all(chunk)?;
    }
    if total_bytes > 0 && last_byte != Some(b'\n') {
        lines += 1;
    }
    writer.flush()?;
    writer
        .into_inner()
        .map_err(|e| e.into_error())?
        .sync_all()?;
    Ok((format!("{:x}", h.finalize()), lines, total_bytes))
}
pub fn copy_checked(src: &Path, dst: &Path) -> Result<String> {
    Ok(copy_checked_with_stats(src, dst)?.0)
}

pub struct LockedFile {
    pub file: File,
    _writer: Option<File>,
}
impl LockedFile {
    pub fn open(path: &Path, codex: bool) -> Result<Self> {
        #[cfg(unix)]
        let mut writer = None;
        #[cfg(not(unix))]
        let writer = None;
        #[cfg(unix)]
        if codex {
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if stem.len() >= 36 {
                let tid = stem.get(stem.len() - 36..).unwrap_or("");
                if uuid::Uuid::parse_str(tid).is_ok() {
                    for par in path.ancestors() {
                        if par.file_name().and_then(|p| p.to_str()) == Some("sessions") {
                            let p = par
                                .parent()
                                .unwrap_or(par)
                                .join("thread-writer-locks")
                                .join(format!("{tid}.lock"));
                            if p.is_file() {
                                let f = OpenOptions::new()
                                    .read(true)
                                    .write(true)
                                    .open(&p)
                                    .or_else(|_| File::open(&p))?;
                                f.try_lock_exclusive()
                                    .context("Файл занят Codex. Закройте активный тред.")?;
                                writer = Some(f);
                            }
                            break;
                        }
                    }
                }
            }
        }
        #[cfg(not(unix))]
        let _ = codex;
        let mut options = OpenOptions::new();
        options.read(true).write(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options.share_mode(1);
        }
        let f = options
            .open(path)
            .with_context(|| format!("Файл занят или недоступен: {}", path.display()))?;
        #[cfg(unix)]
        f.try_lock_exclusive()
            .context("Файл занят другим процессом.")?;
        Ok(Self {
            file: f,
            _writer: writer,
        })
    }
    pub fn replace_from(&mut self, src: &Path) -> Result<()> {
        let mut f = File::open(src)?;
        self.file.seek(SeekFrom::Start(0))?;
        let mut buf = vec![0u8; 256 * 1024];
        let mut len = 0u64;
        loop {
            let n = f.read(&mut buf)?;
            if n == 0 {
                break;
            }
            self.file.write_all(&buf[..n])?;
            len += n as u64;
        }
        self.file.flush()?;
        self.file.set_len(len)?;
        self.file.sync_all()?;
        Ok(())
    }
    pub fn replace_bytes(&mut self, bytes: &[u8]) -> Result<()> {
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(bytes)?;
        self.file.set_len(bytes.len() as u64)?;
        self.file.sync_all()?;
        Ok(())
    }
    pub fn replace_tail(
        &mut self,
        offset: u64,
        replacement_line: &[u8],
        old_line_len: usize,
    ) -> Result<()> {
        if replacement_line.len() == old_line_len {
            self.file.seek(SeekFrom::Start(offset))?;
            self.file.write_all(replacement_line)?;
            self.file.flush()?;
            self.file.sync_all()?;
            return Ok(());
        }
        let tail_start = offset + old_line_len as u64;
        let file_len = self.file.metadata()?.len();
        if tail_start >= file_len {
            self.file.seek(SeekFrom::Start(offset))?;
            self.file.write_all(replacement_line)?;
            self.file.flush()?;
            self.file.set_len(offset + replacement_line.len() as u64)?;
            self.file.sync_all()?;
            return Ok(());
        }
        let mut tmp = tempfile::tempfile()?;
        let mut buf = vec![0u8; 256 * 1024];
        self.file.seek(SeekFrom::Start(tail_start))?;
        let mut tail_len = 0u64;
        loop {
            let n = self.file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            tmp.write_all(&buf[..n])?;
            tail_len += n as u64;
        }
        tmp.flush()?;
        tmp.seek(SeekFrom::Start(0))?;
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.write_all(replacement_line)?;
        loop {
            let n = tmp.read(&mut buf)?;
            if n == 0 {
                break;
            }
            self.file.write_all(&buf[..n])?;
        }
        self.file.flush()?;
        self.file
            .set_len(offset + replacement_line.len() as u64 + tail_len)?;
        self.file.sync_all()?;
        Ok(())
    }
    pub fn truncate_at(&mut self, offset: u64) -> Result<()> {
        self.file.flush()?;
        self.file.set_len(offset)?;
        self.file.sync_all()?;
        Ok(())
    }
}
impl Drop for LockedFile {
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            let _ = FileExt::unlock(&self.file);
            if let Some(f) = &self._writer {
                let _ = FileExt::unlock(f);
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Line {
    pub offset: u64,
    pub raw: Vec<u8>,
}
impl Line {
    pub fn obj(&self) -> Result<Value> {
        Ok(serde_json::from_slice(&self.raw)?)
    }
    pub fn set(&mut self, v: &Value) -> Result<()> {
        let e = ending(&self.raw);
        let mut raw = serde_json::to_vec(v)?;
        raw.extend_from_slice(e);
        self.raw = raw;
        Ok(())
    }
}
pub fn ending(raw: &[u8]) -> &[u8] {
    if raw.ends_with(b"\r\n") {
        b"\r\n"
    } else if raw.ends_with(b"\n") {
        b"\n"
    } else {
        b""
    }
}
pub fn read_lines(path: &Path) -> Result<Vec<Line>> {
    let mut f = BufReader::with_capacity(256 * 1024, File::open(path)?);
    let mut offset = 0;
    let mut out = Vec::new();
    loop {
        let mut raw = Vec::new();
        let n = f.read_until(b'\n', &mut raw)?;
        if n == 0 {
            break;
        }
        out.push(Line { offset, raw });
        offset += n as u64;
    }
    Ok(out)
}
pub fn write_lines(lines: &[Line]) -> Vec<u8> {
    let total_len: usize = lines.iter().map(|l| l.raw.len()).sum();
    let mut out = Vec::with_capacity(total_len);
    for l in lines {
        out.extend_from_slice(&l.raw);
    }
    out
}
struct CountWriter(usize);
impl Write for CountWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0 += buf.len();
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
pub fn json_serialized_len(v: &Value) -> usize {
    let mut counter = CountWriter(0);
    let _ = serde_json::to_writer(&mut counter, v);
    counter.0
}
pub fn read_at(path: &Path, offset: u64) -> Result<Line> {
    let mut f = File::open(path)?;
    let size = f.metadata()?.len();
    if offset >= size {
        bail!("Запись по смещению b{offset} не найдена.")
    }
    if offset > 0 {
        f.seek(SeekFrom::Start(offset - 1))?;
        let mut c = [0];
        f.read_exact(&mut c)?;
        if c[0] != b'\n' {
            bail!("Ключ b{offset} устарел (не граница строки).")
        }
    } else {
        f.seek(SeekFrom::Start(0))?;
    }
    let mut raw = Vec::new();
    BufReader::new(f).read_until(b'\n', &mut raw)?;
    Ok(Line { offset, raw })
}
pub fn reverse_lines(
    f: File,
    end: Option<u64>,
    callback: impl FnMut(u64, &[u8]) -> Result<bool>,
) -> Result<()> {
    reverse_lines_filtered(f, end, |_| false, callback)
}

pub(crate) fn memrchr_newline(hay: &[u8]) -> Option<usize> {
    const LO: u64 = 0x0101_0101_0101_0101;
    const HI: u64 = 0x8080_8080_8080_8080;
    const NL: u64 = LO * b'\n' as u64;
    let mut end = hay.len();
    while end >= 16 {
        let a = u64::from_le_bytes(hay[end - 8..end].try_into().unwrap_or([0; 8])) ^ NL;
        let b = u64::from_le_bytes(hay[end - 16..end - 8].try_into().unwrap_or([0; 8])) ^ NL;
        let za = a.wrapping_sub(LO) & !a & HI;
        let zb = b.wrapping_sub(LO) & !b & HI;
        if za | zb != 0 {
            return hay[end - 16..end]
                .iter()
                .rposition(|&c| c == b'\n')
                .map(|p| end - 16 + p);
        }
        end -= 16;
    }
    hay[..end].iter().rposition(|&c| c == b'\n')
}

const REVERSE_HEAD_SIZE: usize = 16 * 1024;

fn prepend_head(head: &mut Vec<u8>, front: &[u8], scratch: &mut Vec<u8>) {
    let take = front.len().min(REVERSE_HEAD_SIZE);
    scratch.clear();
    scratch.extend_from_slice(&front[..take]);
    let rest = REVERSE_HEAD_SIZE - take;
    scratch.extend_from_slice(&head[..head.len().min(rest)]);
    std::mem::swap(head, scratch);
}

pub fn reverse_lines_filtered(
    mut f: File,
    end: Option<u64>,
    mut skip: impl FnMut(&[u8]) -> bool,
    mut callback: impl FnMut(u64, &[u8]) -> Result<bool>,
) -> Result<()> {
    let size = f.metadata()?.len();
    let mut pos = end.unwrap_or(size);
    if pos > size {
        bail!("Некорректный курсор истории.")
    };
    const CHUNK_SIZE: usize = 256 * 1024;
    let mut buf = vec![0u8; CHUNK_SIZE];
    let mut scratch = Vec::<u8>::new();
    let mut head = Vec::<u8>::new();
    let mut head_tmp = Vec::<u8>::new();
    let mut pending_end: Option<u64> = None;
    while pos > 0 {
        let n = pos.min(CHUNK_SIZE as u64) as usize;
        pos -= n as u64;
        f.seek(SeekFrom::Start(pos))?;
        f.read_exact(&mut buf[..n])?;
        let mut e = n;
        loop {
            let chunk = &buf[..n];
            if let Some(nl) = memrchr_newline(&chunk[..e]) {
                let start = pos + nl as u64 + 1;
                if let Some(line_end) = pending_end.take() {
                    let tail_len = e - (nl + 1);
                    prepend_head(&mut head, &chunk[nl + 1..e], &mut head_tmp);
                    let total = line_end - start;
                    let mut probe: &[u8] = &head;
                    if total as usize == probe.len() && probe.last() == Some(&b'\r') {
                        probe = &probe[..probe.len() - 1];
                    }
                    if !skip(probe) {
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
                        if !callback(start, &scratch)? {
                            return Ok(());
                        }
                    }
                    head.clear();
                } else {
                    let mut slice = &chunk[nl + 1..e];
                    if !slice.is_empty() {
                        if slice.last() == Some(&b'\r') {
                            slice = &slice[..slice.len() - 1];
                        }
                        if !skip(slice) && !callback(start, slice)? {
                            return Ok(());
                        }
                    }
                }
                e = nl;
            } else {
                if e > 0 {
                    if pending_end.is_none() {
                        pending_end = Some(pos + e as u64);
                        head.clear();
                    }
                    prepend_head(&mut head, &chunk[..e], &mut head_tmp);
                }
                break;
            }
        }
    }
    if let Some(line_end) = pending_end {
        let total = line_end as usize;
        let mut probe: &[u8] = &head;
        if total == probe.len() && probe.last() == Some(&b'\r') {
            probe = &probe[..probe.len() - 1];
        }
        if !skip(probe) {
            scratch.clear();
            scratch.resize(total, 0);
            f.seek(SeekFrom::Start(0))?;
            f.read_exact(&mut scratch)?;
            if scratch.last() == Some(&b'\r') {
                scratch.pop();
            }
            let _ = callback(0, &scratch)?;
        }
    }
    Ok(())
}

pub(crate) enum RawLen {
    Str(usize),
    Null,
    Other,
}

impl<'de> serde::Deserialize<'de> for RawLen {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = RawLen;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("any value")
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> std::result::Result<RawLen, E> {
                Ok(RawLen::Str(v.len()))
            }
            fn visit_unit<E: serde::de::Error>(self) -> std::result::Result<RawLen, E> {
                Ok(RawLen::Null)
            }
            fn visit_none<E: serde::de::Error>(self) -> std::result::Result<RawLen, E> {
                Ok(RawLen::Null)
            }
            fn visit_bool<E: serde::de::Error>(self, _: bool) -> std::result::Result<RawLen, E> {
                Ok(RawLen::Other)
            }
            fn visit_i64<E: serde::de::Error>(self, _: i64) -> std::result::Result<RawLen, E> {
                Ok(RawLen::Other)
            }
            fn visit_u64<E: serde::de::Error>(self, _: u64) -> std::result::Result<RawLen, E> {
                Ok(RawLen::Other)
            }
            fn visit_f64<E: serde::de::Error>(self, _: f64) -> std::result::Result<RawLen, E> {
                Ok(RawLen::Other)
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> std::result::Result<RawLen, A::Error> {
                while seq.next_element::<Value>()?.is_some() {}
                Ok(RawLen::Other)
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<RawLen, A::Error> {
                while map.next_entry::<String, Value>()?.is_some() {}
                Ok(RawLen::Other)
            }
        }
        d.deserialize_any(V)
    }
}

pub(crate) fn raw_ws(raw: &[u8], mut i: usize) -> usize {
    while i < raw.len() && matches!(raw[i], b' ' | b'\t' | b'\n' | b'\r') {
        i += 1;
    }
    i
}

pub(crate) fn raw_string_end(raw: &[u8], i: usize) -> Option<(usize, bool)> {
    if raw.get(i) != Some(&b'"') {
        return None;
    }
    let mut j = i + 1;
    let mut escaped = false;
    loop {
        let rel = raw
            .get(j..)?
            .iter()
            .position(|&b| b == b'"' || b == b'\\')?;
        j += rel;
        if raw[j] == b'"' {
            return Some((j + 1, escaped));
        }
        escaped = true;
        j += 2;
    }
}

pub(crate) fn raw_skip_value(raw: &[u8], i: usize) -> Option<usize> {
    match *raw.get(i)? {
        b'"' => raw_string_end(raw, i).map(|(e, _)| e),
        b'{' | b'[' => {
            let mut depth = 0usize;
            let mut j = i;
            loop {
                let rel = raw
                    .get(j..)?
                    .iter()
                    .position(|&b| matches!(b, b'"' | b'{' | b'}' | b'[' | b']'))?;
                j += rel;
                match raw[j] {
                    b'"' => {
                        j = raw_string_end(raw, j)?.0;
                        continue;
                    }
                    b'{' | b'[' => depth += 1,
                    _ => {
                        depth = depth.checked_sub(1)?;
                        if depth == 0 {
                            return Some(j + 1);
                        }
                    }
                }
                j += 1;
            }
        }
        _ => {
            let rel = raw.get(i..)?.iter().position(|&b| {
                matches!(b, b',' | b'}' | b']' | b' ' | b'\t' | b'\n' | b'\r' | b'"')
            })?;
            (rel > 0).then_some(i + rel)
        }
    }
}

pub(crate) fn raw_plain_str(raw: &[u8], v: usize) -> Option<&[u8]> {
    let (end, escaped) = raw_string_end(raw, v)?;
    (!escaped).then(|| &raw[v + 1..end - 1])
}

pub(crate) struct RawObject<'a> {
    raw: &'a [u8],
    pos: usize,
    started: bool,
}

impl<'a> RawObject<'a> {
    pub(crate) fn at(raw: &'a [u8], i: usize) -> Option<Self> {
        let i = raw_ws(raw, i);
        (raw.get(i) == Some(&b'{')).then_some(Self {
            raw,
            pos: i + 1,
            started: false,
        })
    }

    pub(crate) fn next_field(&mut self) -> Option<Option<(&'a [u8], usize)>> {
        let mut i = raw_ws(self.raw, self.pos);
        if self.started {
            match *self.raw.get(i)? {
                b',' => i = raw_ws(self.raw, i + 1),
                b'}' => return Some(None),
                _ => return None,
            }
        } else if *self.raw.get(i)? == b'}' {
            return Some(None);
        }
        self.started = true;
        let (kend, escaped) = raw_string_end(self.raw, i)?;
        if escaped {
            return None;
        }
        let key = &self.raw[i + 1..kend - 1];
        let colon = raw_ws(self.raw, kend);
        if *self.raw.get(colon)? != b':' {
            return None;
        }
        let v = raw_ws(self.raw, colon + 1);
        self.raw.get(v)?;
        self.pos = v;
        Some(Some((key, v)))
    }

    pub(crate) fn skip(&mut self, v: usize) -> Option<()> {
        self.pos = raw_skip_value(self.raw, v)?;
        Some(())
    }
}
pub fn turns(items: Vec<Value>) -> Vec<Value> {
    let mut out = Vec::<Value>::new();
    for item in items {
        if s(&item, "kind") == "user" || out.is_empty() {
            out.push(json!({"items":[]}))
        }
        out.last_mut().unwrap()["items"]
            .as_array_mut()
            .unwrap()
            .push(item);
    }
    out
}
pub fn label(kind: &str, assistant: &str) -> String {
    match kind {
        "user" => "Вы",
        "assistant" => assistant,
        "tool" => "Инструмент",
        "compact" => "Компакция",
        "system" => "Система",
        "error" => "Ошибка",
        _ => "Прочее",
    }
    .into()
}
pub fn normalized_doc(
    id: &str,
    cid: &str,
    title: &str,
    directory: &str,
    raw_size: u64,
    entries: Vec<Value>,
    include_tools: bool,
) -> Value {
    let entries: Vec<_> = entries
        .into_iter()
        .filter(|e| {
            if include_tools {
                !s(e, "text").trim().is_empty() || !s(e, "tool").is_empty()
            } else {
                matches!(s(e, "kind"), "user" | "assistant" | "compact")
                    && !s(e, "text").trim().is_empty()
            }
        })
        .collect();
    let title = if !title.trim().is_empty() {
        truncate(title.trim(), 140)
    } else {
        entries
            .iter()
            .find(|e| s(e, "kind") == "user" && !s(e, "text").trim().is_empty())
            .map(|e| {
                truncate(
                    &s(e, "text")
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" "),
                    90,
                )
            })
            .unwrap_or_else(|| "Imported chat".into())
    };
    let times: Vec<_> = entries
        .iter()
        .filter_map(|e| e["ts"].as_str())
        .filter(|t| !t.is_empty())
        .collect();
    let created = times.first().map(|s| s.to_string()).unwrap_or_else(now);
    let updated = times.last().map(|s| s.to_string()).unwrap_or_else(now);
    json!({"meta":{"source_provider":id,"source_id":cid,"title":title,"directory":directory,"created_at":created,"updated_at":updated,"raw_size":raw_size},"entries":entries})
}
pub fn strip_long_prefix(path: &str) -> String {
    if let Some(p) = path.strip_prefix("\\\\?\\UNC\\") {
        format!("\\\\{p}")
    } else {
        path.strip_prefix("\\\\?\\").unwrap_or(path).to_string()
    }
}
fn contains_bytes(hay: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || needle.len() > hay.len() {
        return false;
    }
    let first = needle[0];
    let rest = &needle[1..];
    let limit = hay.len() - rest.len();
    let mut i = 0usize;
    while i < limit {
        if let Some(pos) = hay[i..limit].iter().position(|&b| b == first) {
            let start = i + pos;
            if &hay[start + 1..start + needle.len()] == rest {
                return true;
            }
            i = start + 1;
        } else {
            break;
        }
    }
    false
}
pub fn leak_check(targets: &[PathBuf], texts: &[String]) -> Value {
    let mut frags = Vec::new();
    for t in texts {
        for line in t.lines() {
            let f = line.replace(['\r', '\n', '\t'], " ");
            let f = f.trim();
            if f.chars().count() >= 40 {
                frags.push(truncate(f, 80));
                if frags.len() >= 15 {
                    break;
                }
            }
        }
        if frags.len() >= 25 {
            break;
        }
    }
    if frags.is_empty() {
        return Value::Array(Vec::new());
    }
    let max_frag_bytes = frags.iter().map(|s| s.len()).max().unwrap_or(0);
    let chunk_size = 256 * 1024;
    let mut buf = vec![0u8; max_frag_bytes + chunk_size];
    let mut leaks = Vec::new();
    for p in targets {
        let Ok(mut f) = File::open(p) else {
            continue;
        };
        let mut found = vec![false; frags.len()];
        let mut carry = 0usize;
        loop {
            let Ok(n) = f.read(&mut buf[carry..carry + chunk_size]) else {
                break;
            };
            if n == 0 {
                break;
            }
            let total = carry + n;
            let valid = &buf[..total];
            for (idx, frag) in frags.iter().enumerate() {
                if !found[idx] && contains_bytes(valid, frag.as_bytes()) {
                    found[idx] = true;
                }
            }
            if found.iter().all(|&x| x) {
                break;
            }
            let next_carry = total.min(max_frag_bytes.saturating_sub(1));
            buf.copy_within(total - next_carry..total, 0);
            carry = next_carry;
        }
        for (idx, frag) in frags.iter().enumerate() {
            if found[idx] {
                leaks.push(json!([
                    p.file_name().unwrap_or_default().to_string_lossy(),
                    frag
                ]));
            }
        }
    }
    Value::Array(leaks)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reverse_large_utf8_and_crlf() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x");
        let big = "ж".repeat(70000);
        let data = format!("first\r\n{big}\nlast");
        fs::write(&p, data.as_bytes()).unwrap();
        let mut rows = Vec::new();
        reverse_lines(File::open(&p).unwrap(), None, |off, b| {
            rows.push((off, String::from_utf8_lossy(b).into_owned()));
            Ok(true)
        })
        .unwrap();
        assert_eq!(rows[0], ((7 + big.len() + 1) as u64, "last".into()));
        assert_eq!(rows[1], (7, big));
        assert_eq!(rows[2], (0, "first".into()));
    }
    #[test]
    fn rejects_path_escape() {
        let d = tempfile::tempdir().unwrap();
        assert!(safe_join(d.path(), "../outside").is_err());
        assert!(safe_join(d.path(), "a/../../outside").is_err());
        assert!(safe_join(d.path(), "a/file.jsonl").is_ok());
    }
}
