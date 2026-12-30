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
    let mut b = vec![0u8; 1024 * 1024];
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
    let bytes =
        fs::read(path).with_context(|| format!("Не удалось прочитать JSON: {}", path.display()))?;
    serde_json::from_slice(&bytes).with_context(|| format!("Некорректный JSON: {}", path.display()))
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
    let mut writer = BufWriter::with_capacity(1024 * 1024, out);
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1024 * 1024];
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
        lines += count_newlines(chunk);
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
pub const MOVE_BACKUP_MIN_BYTES: u64 = 4 * 1024 * 1024;
pub const PARTIAL_TAIL_MIN_FILE: u64 = 8 * 1024 * 1024;
pub const PARTIAL_TAIL_MAX_BYTES: u64 = 32 * 1024 * 1024;

pub fn prefix_edge_hash(file: &mut File, tail_offset: u64) -> Result<String> {
    let edge_start = tail_offset.saturating_sub(4096);
    let edge_len = (tail_offset - edge_start) as usize;
    file.seek(SeekFrom::Start(edge_start))?;
    let mut buf = vec![0u8; edge_len];
    file.read_exact(&mut buf)?;
    Ok(sha(&buf))
}

pub fn copy_atomic(src: &Path, dst: &Path) -> Result<()> {
    let parent = dst
        .parent()
        .with_context(|| format!("Нет родительской папки для {}", dst.display()))?;
    let parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    fs::create_dir_all(parent)?;
    #[cfg(windows)]
    let parent = parent.canonicalize()?;
    #[cfg(windows)]
    let destination = parent.join(dst.file_name().context("Нет имени файла назначения")?);
    #[cfg(not(windows))]
    let destination = dst;
    let mut tmp = tempfile::NamedTempFile::new_in(&parent)?;
    let mut reader = File::open(src)?;
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        tmp.write_all(&buf[..n])?;
    }
    tmp.as_file().sync_all()?;
    tmp.persist(&destination).map_err(|e| e.error)?;
    Ok(())
}

pub fn move_into_backup(src: &Path, dst: &Path) -> Result<(String, usize, u64, bool)> {
    if let Some(p) = dst.parent() {
        fs::create_dir_all(p)?;
    }
    let size = fs::metadata(src)?.len();
    if size >= MOVE_BACKUP_MIN_BYTES && fs::rename(src, dst).is_ok() {
        return Ok((String::new(), 0, size, true));
    }
    let (sha, lines, total) = copy_checked_with_stats(src, dst)?;
    Ok((sha, lines, total, false))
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
        #[cfg(any(unix, windows))]
        let mut writer = None;
        #[cfg(not(any(unix, windows)))]
        let writer = None;
        #[cfg(any(unix, windows))]
        if codex {
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            let stem = stem.strip_suffix(".jsonl").unwrap_or(stem);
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
                                #[cfg(unix)]
                                {
                                    let f = OpenOptions::new()
                                        .read(true)
                                        .write(true)
                                        .open(&p)
                                        .or_else(|_| File::open(&p))?;
                                    f.try_lock_exclusive()
                                        .context("Файл занят Codex. Закройте активный тред.")?;
                                    writer = Some(f);
                                }
                                #[cfg(windows)]
                                {
                                    use std::os::windows::fs::OpenOptionsExt;
                                    let f = OpenOptions::new()
                                        .read(true)
                                        .write(true)
                                        .share_mode(0)
                                        .open(&p)
                                        .context("Файл занят Codex. Закройте активный тред.")?;
                                    writer = Some(f);
                                }
                            }
                            break;
                        }
                    }
                }
            }
        }
        #[cfg(not(any(unix, windows)))]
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
        let mut buf = vec![0u8; 1024 * 1024];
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
    pub fn replace_tail_bytes(&mut self, offset: u64, bytes: &[u8]) -> Result<()> {
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.write_all(bytes)?;
        self.file.flush()?;
        self.file.set_len(offset + bytes.len() as u64)?;
        self.file.sync_all()?;
        Ok(())
    }
    pub fn replace_tail_from_file(&mut self, offset: u64, src: &mut File) -> Result<u64> {
        src.seek(SeekFrom::Start(0))?;
        self.file.seek(SeekFrom::Start(offset))?;
        let mut buf = vec![0u8; 1024 * 1024];
        let mut written = 0u64;
        loop {
            let n = src.read(&mut buf)?;
            if n == 0 {
                break;
            }
            self.file.write_all(&buf[..n])?;
            written += n as u64;
        }
        self.file.flush()?;
        self.file.set_len(offset + written)?;
        self.file.sync_all()?;
        Ok(written)
    }
    pub fn append_bytes(&mut self, bytes: &[u8]) -> Result<()> {
        self.file.seek(SeekFrom::End(0))?;
        self.file.write_all(bytes)?;
        self.file.flush()?;
        self.file.sync_all()?;
        Ok(())
    }
    pub fn write_tail_bytes(&mut self, offset: u64, bytes: &[u8]) -> Result<()> {
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.write_all(bytes)?;
        self.file.flush()?;
        self.file.set_len(offset + bytes.len() as u64)?;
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
        let mut buf = vec![0u8; 1024 * 1024];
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
    const INIT_CHUNK: usize = 128 * 1024;
    const MAX_CHUNK: usize = 1024 * 1024;
    let mut chunk_cap = INIT_CHUNK;
    let mut buf = vec![0u8; chunk_cap];
    let mut scratch = Vec::<u8>::new();
    let mut head = Vec::<u8>::new();
    let mut head_tmp = Vec::<u8>::new();
    let mut pending_end: Option<u64> = None;
    let mut chunks_read = 0usize;
    while pos > 0 {
        let n = pos.min(chunk_cap as u64) as usize;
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
        chunks_read += 1;
        if chunks_read == 2 && chunk_cap < MAX_CHUNK && pos > 0 {
            chunk_cap = 512 * 1024;
            buf.resize(chunk_cap, 0);
        } else if chunks_read == 4 && chunk_cap < MAX_CHUNK && pos > 0 {
            chunk_cap = MAX_CHUNK;
            buf.resize(chunk_cap, 0);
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
                while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
                Ok(RawLen::Other)
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<RawLen, A::Error> {
                while map
                    .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
                    .is_some()
                {}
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
        let rel = memchr2_byte(raw.get(j..)?, b'"', b'\\')?;
        j += rel;
        if raw[j] == b'"' {
            return Some((j + 1, escaped));
        }
        escaped = true;
        j += 2;
    }
}

fn parse_hex4(bytes: &[u8]) -> Option<u32> {
    if bytes.len() != 4 {
        return None;
    }
    let mut val = 0u32;
    for &b in bytes {
        let d = match b {
            b'0'..=b'9' => (b - b'0') as u32,
            b'a'..=b'f' => (b - b'a' + 10) as u32,
            b'A'..=b'F' => (b - b'A' + 10) as u32,
            _ => return None,
        };
        val = (val << 4) | d;
    }
    Some(val)
}

pub(crate) fn raw_json_str_len(raw: &[u8], i: usize) -> Option<(usize, usize)> {
    if raw.get(i) != Some(&b'"') {
        return None;
    }
    let mut j = i + 1;
    let mut decoded = 0usize;
    loop {
        let rel = memchr2_byte(raw.get(j..)?, b'"', b'\\')?;
        decoded += rel;
        j += rel;
        if raw[j] == b'"' {
            return Some((j + 1, decoded));
        }
        let esc = *raw.get(j + 1)?;
        match esc {
            b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => {
                decoded += 1;
                j += 2;
            }
            b'u' => {
                let code = parse_hex4(raw.get(j + 2..j + 6)?)?;
                j += 6;
                if (0xD800..=0xDBFF).contains(&code) {
                    if raw.get(j..j + 2) != Some(b"\\u") {
                        return None;
                    }
                    let low = parse_hex4(raw.get(j + 2..j + 6)?)?;
                    if !(0xDC00..=0xDFFF).contains(&low) {
                        return None;
                    }
                    j += 6;
                    decoded += 4;
                } else if (0xDC00..=0xDFFF).contains(&code) {
                    return None;
                } else if code < 0x80 {
                    decoded += 1;
                } else if code < 0x800 {
                    decoded += 2;
                } else {
                    decoded += 3;
                }
            }
            _ => return None,
        }
    }
}

pub(crate) fn raw_u64(raw: &[u8], i: usize) -> Option<(usize, u64)> {
    let b = *raw.get(i)?;
    if !b.is_ascii_digit() {
        return None;
    }
    let mut j = i;
    let mut val = 0u64;
    if b == b'0' {
        j += 1;
        if raw.get(j).is_some_and(u8::is_ascii_digit) {
            return None;
        }
    } else {
        while let Some(&d) = raw.get(j) {
            if !d.is_ascii_digit() {
                break;
            }
            val = val.checked_mul(10)?.checked_add((d - b'0') as u64)?;
            j += 1;
        }
    }
    if let Some(&next) = raw.get(j) {
        if !matches!(next, b',' | b'}' | b']' | b' ' | b'\t' | b'\n' | b'\r') {
            return None;
        }
    }
    Some((j, val))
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

pub(crate) fn raw_plain_str_with_end(raw: &[u8], v: usize) -> Option<(usize, &[u8])> {
    let (end, escaped) = raw_string_end(raw, v)?;
    (!escaped).then(|| (end, &raw[v + 1..end - 1]))
}

pub(crate) fn raw_plain_str(raw: &[u8], v: usize) -> Option<&[u8]> {
    raw_plain_str_with_end(raw, v).map(|(_, s)| s)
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
                b'}' => {
                    self.pos = i + 1;
                    return Some(None);
                }
                _ => return None,
            }
        } else if *self.raw.get(i)? == b'}' {
            self.pos = i + 1;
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

    pub(crate) fn set_pos(&mut self, pos: usize) {
        self.pos = pos;
    }

    pub(crate) fn end_pos(&self) -> usize {
        self.pos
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
pub(crate) fn memchr_byte(hay: &[u8], needle: u8) -> Option<usize> {
    const LO: u64 = 0x0101_0101_0101_0101;
    const HI: u64 = 0x8080_8080_8080_8080;
    let mask = LO * needle as u64;
    let mut i = 0usize;
    let len = hay.len();
    while i + 16 <= len {
        let a = u64::from_le_bytes(hay[i..i + 8].try_into().unwrap_or([0; 8])) ^ mask;
        let b = u64::from_le_bytes(hay[i + 8..i + 16].try_into().unwrap_or([0; 8])) ^ mask;
        let za = a.wrapping_sub(LO) & !a & HI;
        let zb = b.wrapping_sub(LO) & !b & HI;
        if za != 0 {
            return Some(i + (za.trailing_zeros() as usize / 8));
        }
        if zb != 0 {
            return Some(i + 8 + (zb.trailing_zeros() as usize / 8));
        }
        i += 16;
    }
    hay[i..].iter().position(|&b| b == needle).map(|p| i + p)
}

pub(crate) fn memchr2_byte(hay: &[u8], b1: u8, b2: u8) -> Option<usize> {
    const LO: u64 = 0x0101_0101_0101_0101;
    const HI: u64 = 0x8080_8080_8080_8080;
    let m1 = LO * b1 as u64;
    let m2 = LO * b2 as u64;
    let mut i = 0usize;
    let len = hay.len();
    while i + 16 <= len {
        let w0 = u64::from_le_bytes(hay[i..i + 8].try_into().unwrap_or([0; 8]));
        let a0 = w0 ^ m1;
        let b0 = w0 ^ m2;
        let z0 = (a0.wrapping_sub(LO) & !a0 & HI) | (b0.wrapping_sub(LO) & !b0 & HI);
        if z0 != 0 {
            return Some(i + (z0.trailing_zeros() as usize / 8));
        }
        let w1 = u64::from_le_bytes(hay[i + 8..i + 16].try_into().unwrap_or([0; 8]));
        let a1 = w1 ^ m1;
        let b1 = w1 ^ m2;
        let z1 = (a1.wrapping_sub(LO) & !a1 & HI) | (b1.wrapping_sub(LO) & !b1 & HI);
        if z1 != 0 {
            return Some(i + 8 + (z1.trailing_zeros() as usize / 8));
        }
        i += 16;
    }
    hay[i..]
        .iter()
        .position(|&b| b == b1 || b == b2)
        .map(|p| i + p)
}

pub(crate) fn count_newlines(hay: &[u8]) -> usize {
    const LO: u64 = 0x0101_0101_0101_0101;
    const HI: u64 = 0x8080_8080_8080_8080;
    const MASK7F: u64 = 0x7F7F_7F7F_7F7F_7F7F;
    const NL: u64 = LO * b'\n' as u64;
    let mut count = 0usize;
    let mut i = 0usize;
    let len = hay.len();
    while i + 16 <= len {
        let a = u64::from_le_bytes(hay[i..i + 8].try_into().unwrap_or([0; 8])) ^ NL;
        let b = u64::from_le_bytes(hay[i + 8..i + 16].try_into().unwrap_or([0; 8])) ^ NL;
        let za = !(((a & MASK7F) + MASK7F) | a) & HI;
        let zb = !(((b & MASK7F) + MASK7F) | b) & HI;
        count += (za.count_ones() + zb.count_ones()) as usize;
        i += 16;
    }
    for &b in &hay[i..] {
        if b == b'\n' {
            count += 1;
        }
    }
    count
}

pub(crate) fn contains_backslash_u(hay: &[u8]) -> bool {
    const LO: u64 = 0x0101_0101_0101_0101;
    const HI: u64 = 0x8080_8080_8080_8080;
    const MASK7F: u64 = 0x7F7F_7F7F_7F7F_7F7F;
    const BS: u64 = LO * b'\\' as u64;
    const U: u64 = LO * b'u' as u64;
    if hay.len() < 2 {
        return false;
    }
    let limit = hay.len() - 1;
    let mut i = 0usize;
    while i + 8 <= limit {
        let w0 = u64::from_le_bytes(hay[i..i + 8].try_into().unwrap_or([0; 8]));
        let w1 = u64::from_le_bytes(hay[i + 1..i + 9].try_into().unwrap_or([0; 8]));
        let m = (w0 ^ BS) | (w1 ^ U);
        let z = !(((m & MASK7F) + MASK7F) | m) & HI;
        if z != 0 {
            return true;
        }
        i += 8;
    }
    while i < limit {
        if hay[i] == b'\\' && hay[i + 1] == b'u' {
            return true;
        }
        i += 1;
    }
    false
}

pub(crate) fn find_ascii_ci(
    hay: &[u8],
    needle_lower: &[u8],
    from: usize,
) -> Option<(usize, usize)> {
    const LO: u64 = 0x0101_0101_0101_0101;
    const HI: u64 = 0x8080_8080_8080_8080;
    const MASK7F: u64 = 0x7F7F_7F7F_7F7F_7F7F;
    const CASE_MASK: u64 = 0x2020_2020_2020_2020;
    let nlen = needle_lower.len();
    if nlen == 0 || from + nlen > hay.len() {
        return None;
    }
    let n0 = needle_lower[0];
    let cm0 = if n0.is_ascii_lowercase() {
        CASE_MASK
    } else {
        0
    };
    let m0 = LO * n0 as u64;
    let limit = hay.len() - nlen + 1;
    if nlen == 1 {
        let mut i = from;
        while i + 16 <= limit {
            let w0 = u64::from_le_bytes(hay[i..i + 8].try_into().unwrap_or([0; 8]));
            let a0 = (w0 | cm0) ^ m0;
            let z0 = !(((a0 & MASK7F) + MASK7F) | a0) & HI;
            if z0 != 0 {
                let start = i + (z0.trailing_zeros() as usize / 8);
                return Some((start, start + 1));
            }
            let w1 = u64::from_le_bytes(hay[i + 8..i + 16].try_into().unwrap_or([0; 8]));
            let a1 = (w1 | cm0) ^ m0;
            let z1 = !(((a1 & MASK7F) + MASK7F) | a1) & HI;
            if z1 != 0 {
                let start = i + 8 + (z1.trailing_zeros() as usize / 8);
                return Some((start, start + 1));
            }
            i += 16;
        }
        let hi0 = n0.to_ascii_uppercase();
        while i < limit {
            let b = hay[i];
            if b == n0 || b == hi0 {
                return Some((i, i + 1));
            }
            i += 1;
        }
        return None;
    }
    let nl = needle_lower[nlen - 1];
    let cml = if nl.is_ascii_lowercase() {
        CASE_MASK
    } else {
        0
    };
    let ml = LO * nl as u64;
    let mid = &needle_lower[1..nlen - 1];
    let mut i = from;
    while i + 8 <= limit {
        let w0 = u64::from_le_bytes(hay[i..i + 8].try_into().unwrap_or([0; 8]));
        let w1 = u64::from_le_bytes(hay[i + nlen - 1..i + nlen + 7].try_into().unwrap_or([0; 8]));
        let m = ((w0 | cm0) ^ m0) | ((w1 | cml) ^ ml);
        let mut z = !(((m & MASK7F) + MASK7F) | m) & HI;
        while z != 0 {
            let off = z.trailing_zeros() as usize / 8;
            z &= z - 1;
            let start = i + off;
            if mid.is_empty() || hay[start + 1..start + nlen - 1].eq_ignore_ascii_case(mid) {
                return Some((start, start + nlen));
            }
        }
        i += 8;
    }
    let hi0 = n0.to_ascii_uppercase();
    while i < limit {
        let b = hay[i];
        if (b == n0 || b == hi0) && hay[i + 1..i + nlen].eq_ignore_ascii_case(&needle_lower[1..]) {
            return Some((i, i + nlen));
        }
        i += 1;
    }
    None
}

pub fn contains_bytes(hay: &[u8], needle: &[u8]) -> bool {
    const LO: u64 = 0x0101_0101_0101_0101;
    const HI: u64 = 0x8080_8080_8080_8080;
    const MASK7F: u64 = 0x7F7F_7F7F_7F7F_7F7F;
    let nlen = needle.len();
    if nlen == 0 || nlen > hay.len() {
        return false;
    }
    if nlen == 1 {
        return memchr_byte(hay, needle[0]).is_some();
    }
    let first = needle[0];
    let last = needle[nlen - 1];
    let mf = LO * first as u64;
    let ml = LO * last as u64;
    let mid = &needle[1..nlen - 1];
    let limit = hay.len() - nlen + 1;
    let mut i = 0usize;
    while i + 8 <= limit {
        let w0 = u64::from_le_bytes(hay[i..i + 8].try_into().unwrap_or([0; 8]));
        let w1 = u64::from_le_bytes(hay[i + nlen - 1..i + nlen + 7].try_into().unwrap_or([0; 8]));
        let m = (w0 ^ mf) | (w1 ^ ml);
        let mut z = !(((m & MASK7F) + MASK7F) | m) & HI;
        while z != 0 {
            let off = z.trailing_zeros() as usize / 8;
            z &= z - 1;
            let start = i + off;
            if mid.is_empty() || &hay[start + 1..start + nlen - 1] == mid {
                return true;
            }
        }
        i += 8;
    }
    let rest = &needle[1..];
    while i < limit {
        if let Some(pos) = memchr_byte(&hay[i..limit], first) {
            let start = i + pos;
            if &hay[start + 1..start + nlen] == rest {
                return true;
            }
            i = start + 1;
        } else {
            break;
        }
    }
    false
}

pub(crate) fn parallel_for_each<T: Sync, R: Send>(
    items: &[T],
    f: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let len = items.len();
    if len <= 1 {
        return items.iter().map(&f).collect();
    }
    let workers = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(1, 8)
        .min(len);
    if workers <= 1 {
        return items.iter().map(&f).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let f_ref = &f;
    let next_ref = &next;
    let chunks: Vec<Vec<(usize, R)>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(move || {
                    let mut local = Vec::new();
                    loop {
                        let idx = next_ref.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if idx >= len {
                            break;
                        }
                        local.push((idx, f_ref(&items[idx])));
                    }
                    local
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    });
    let mut slots: Vec<Option<R>> = (0..len).map(|_| None).collect();
    for chunk in chunks {
        for (idx, val) in chunk {
            slots[idx] = Some(val);
        }
    }
    slots.into_iter().map(Option::unwrap).collect()
}
pub fn leak_check(targets: &[PathBuf], texts: &[String]) -> Value {
    let pairs: Vec<(&Path, u64)> = targets.iter().map(|p| (p.as_path(), 0)).collect();
    leak_check_from(&pairs, texts)
}
pub fn leak_check_from(targets: &[(&Path, u64)], texts: &[String]) -> Value {
    let mut frags: Vec<String> = Vec::new();
    for t in texts {
        let mut per_text = 0usize;
        for line in t.lines() {
            let f = line.replace(['\r', '\n', '\t'], " ");
            let f = f.trim();
            if f.chars().count() >= 40 {
                let frag = truncate(f, 80);
                if !frags.contains(&frag) {
                    frags.push(frag);
                }
                per_text += 1;
                if per_text >= 15 || frags.len() >= 25 {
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
    let chunk_size = 1024 * 1024;
    let mut buf = vec![0u8; max_frag_bytes + chunk_size];
    let mut leaks = Vec::new();
    for &(p, start_off) in targets {
        let Ok(mut f) = File::open(p) else {
            continue;
        };
        if start_off > 0 && f.seek(SeekFrom::Start(start_off)).is_err() {
            continue;
        }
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
    #[test]
    fn swar_helpers_and_raw_json_str_len_exact() {
        assert_eq!(count_newlines(b""), 0);
        assert_eq!(count_newlines(b"\n\x0b\n\n\x0b\x0b\n\n"), 5);
        let big = format!("{}\n\x0b{}", "a".repeat(33), "b".repeat(19));
        assert_eq!(count_newlines(big.as_bytes()), 1);

        assert!(contains_bytes(b"0123456789abcdefNEEDLExyz", b"NEEDLE"));
        assert!(!contains_bytes(b"0123456789abcdefNEEDLx", b"NEEDLE"));
        assert!(contains_bytes(b"ab", b"ab"));
        assert!(contains_bytes(b"a", b"a"));

        assert!(!contains_backslash_u(b"plain text \\n \\t \\\" no uni"));
        assert!(contains_backslash_u(b"01234567\\u0041rest"));
        assert!(contains_backslash_u(b"0123456\\u0041rest"));

        assert_eq!(
            find_ascii_ci(b"0123456789abcdefTool_Tail_999!", b"tool_tail_999", 0),
            Some((16, 29))
        );
        assert_eq!(find_ascii_ci(b"hello WORLD", b"world", 0), Some((6, 11)));
        assert_eq!(find_ascii_ci(b"hello WORLD", b"x", 0), None);
        assert_eq!(find_ascii_ci(b"0123456789abcdefZ", b"z", 0), Some((16, 17)));

        let cases = [
            "simple ascii string",
            "line1\nline2\t\"quoted\"\\slash",
            "Привет мир \u{1F408}\u{1F680}",
            "escaped \\u0041 and emoji",
        ];
        for s in cases {
            let encoded = serde_json::to_vec(s).unwrap();
            let (end, len) = raw_json_str_len(&encoded, 0).unwrap();
            assert_eq!(end, encoded.len());
            assert_eq!(len, s.len());
        }
        let surr = br#""a\uD83D\uDE00b\u0416\u0020""#;
        let parsed: String = serde_json::from_slice(surr).unwrap();
        let (end, len) = raw_json_str_len(surr, 0).unwrap();
        assert_eq!(end, surr.len());
        assert_eq!(len, parsed.len());

        assert_eq!(raw_u64(b"0,1", 0), Some((1, 0)));
        assert_eq!(raw_u64(b"12345}", 0), Some((5, 12345)));
        assert_eq!(raw_u64(b"01,", 0), None);
        assert_eq!(raw_u64(b"12.3,", 0), None);
    }

    #[cfg(windows)]
    #[test]
    fn windows_codex_locked_file_honors_thread_writer_lock() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = tempfile::tempdir().unwrap();
        let sessions = d.path().join("sessions");
        let locks = d.path().join("thread-writer-locks");
        fs::create_dir_all(&sessions).unwrap();
        fs::create_dir_all(&locks).unwrap();
        let tid = "12345678-1234-1234-1234-123456789abc";
        let rollout = sessions.join(format!("rollout-{tid}.jsonl"));
        fs::write(&rollout, b"{\"type\":\"session_meta\"}\n").unwrap();
        let lock_file = locks.join(format!("{tid}.lock"));
        fs::write(&lock_file, b"").unwrap();
        let held = OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(0)
            .open(&lock_file)
            .unwrap();
        assert!(LockedFile::open(&rollout, true).is_err());
        drop(held);
        let guard = LockedFile::open(&rollout, true).unwrap();
        assert!(OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(0)
            .open(&lock_file)
            .is_err());
        drop(guard);
    }
}
