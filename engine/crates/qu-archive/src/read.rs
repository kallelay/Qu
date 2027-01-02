//! Opening archives and walking their members, one place for every format.

use crate::{codec, detect, Codec, Kind, Res};
use std::collections::HashSet;
use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EntryKind {
    File,
    Dir,
    Link,
    Hardlink,
    /// A device node, FIFO, socket, ... never materialised.
    Special,
}

impl EntryKind {
    pub fn label(&self) -> &'static str {
        match self {
            EntryKind::File => "file",
            EntryKind::Dir => "dir",
            EntryKind::Link => "link",
            EntryKind::Hardlink => "hardlink",
            EntryKind::Special => "special",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Entry {
    /// Position in the archive; stable between two walks of the same file.
    pub index: usize,
    pub name: String,
    pub raw_name: Vec<u8>,
    pub kind: EntryKind,
    /// Uncompressed size in bytes (`None` when the format does not say).
    pub size: Option<u64>,
    pub csize: Option<u64>,
    /// Unix seconds, naive (zip/7z store local time without a zone).
    pub mtime: Option<f64>,
    pub crc: Option<u32>,
    pub mode: Option<u32>,
    pub link: Option<String>,
    pub encrypted: bool,
    pub method: String,
}

#[derive(Clone, Debug)]
pub struct ReadOpts {
    pub format: Option<String>,
    pub password: Option<Vec<u8>>,
    pub encoding: Option<String>,
    pub max_bytes: u64,
    pub max_members: usize,
}

impl Default for ReadOpts {
    fn default() -> Self {
        ReadOpts {
            format: None,
            password: None,
            encoding: None,
            max_bytes: 1 << 30,
            max_members: 10_000,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Names, sizes and times only; no member data is decoded (tar and
    /// single files are still read through so truncation is caught).
    Meta,
    /// The callback may read each member's bytes.
    Data,
}

pub struct Archive {
    pub path: PathBuf,
    pub kind: Kind,
    pub opts: ReadOpts,
    pub warnings: Vec<String>,
    /// The path as the script typed it, for messages.
    pub shown: String,
    tripped: Arc<AtomicBool>,
}

/// Reads through to the end of a decoded stream and refuses to go past a
/// byte budget, so a bomb is stopped mid-stream rather than after the fact.
struct LimitRead<R> {
    inner: R,
    limit: u64,
    seen: u64,
    tripped: Arc<AtomicBool>,
}

impl<R: Read> Read for LimitRead<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.seen += n as u64;
        if self.seen > self.limit {
            self.tripped.store(true, Ordering::SeqCst);
            return Err(io::Error::other("decompressed size limit reached"));
        }
        Ok(n)
    }
}

struct Counting<'a> {
    inner: &'a mut dyn Read,
    n: u64,
}
impl Read for Counting<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let k = self.inner.read(buf)?;
        self.n += k as u64;
        Ok(k)
    }
}

fn drain(r: &mut dyn Read) -> io::Result<u64> {
    io::copy(r, &mut io::sink())
}

impl Archive {
    /// Open by sniffing, then extension, then `format=`.
    pub fn open(path: &Path, shown: &str, opts: ReadOpts) -> Res<Archive> {
        let (kind, warnings) = detect(path, opts.format.as_deref()).map_err(|m| m.replace(&path.display().to_string(), shown))?;
        if !path.is_file() {
            return Err(format!("`{shown}` is not a file (or does not exist)"));
        }
        Ok(Archive {
            path: path.to_path_buf(),
            kind,
            opts,
            warnings,
            shown: shown.to_string(),
            tripped: Arc::new(AtomicBool::new(false)),
        })
    }

    pub fn file_len(&self) -> u64 {
        std::fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0)
    }

    /// Turn an I/O failure into a sentence naming the archive and member.
    pub fn explain(&self, member: &str, e: &io::Error) -> String {
        let who = if member.is_empty() {
            format!("`{}`", self.shown)
        } else {
            format!("member \"{member}\" of `{}`", self.shown)
        };
        if self.tripped.load(Ordering::SeqCst) {
            return format!(
                "{who}: unpacking passed max_uncompressed_bytes = {} and was stopped mid-stream (decompression bomb guard, \
                 counted across the whole stream). If the archive is trusted, raise it: max_uncompressed_bytes={}",
                crate::thousands(self.opts.max_bytes),
                self.opts.max_bytes.saturating_mul(8)
            );
        }
        let text = e.to_string();
        let low = text.to_ascii_lowercase();
        if low.contains("checksum") || low.contains("crc") {
            format!(
                "{who}: checksum mismatch ({text}): the stored data does not match the checksum recorded for it, so the \
                 archive is corrupt or was altered. Nothing from this member was kept; re-download or re-create the archive"
            )
        } else if e.kind() == io::ErrorKind::UnexpectedEof || low.contains("unexpected end") || low.contains("eof") || low.contains("truncated") {
            format!(
                "{who}: the archive is truncated (data ends early: {text}); it was probably cut short while being \
                 downloaded or copied. Re-fetch it"
            )
        } else {
            format!("{who}: the data is damaged or not what the name says ({text})")
        }
    }

    fn zip_problem(&self, member: &str, e: zip::result::ZipError) -> String {
        use zip::result::ZipError as Z;
        let who = if member.is_empty() { format!("`{}`", self.shown) } else { format!("member \"{member}\" of `{}`", self.shown) };
        match e {
            Z::InvalidPassword => format!("{who}: the password is wrong (no data was extracted); pass the right one as password=\"...\""),
            Z::UnsupportedArchive(m) if m == Z::PASSWORD_REQUIRED => {
                format!("{who}: it is encrypted and no password was given; pass password=\"...\"")
            }
            Z::UnsupportedArchive(m) => format!("{who}: unsupported zip feature ({m}); supported: stored and deflate members, ZipCrypto and AES encryption"),
            Z::CompressionMethodNotSupported(id) => format!(
                "{who}: compression method {id} is not supported by this build (supported: stored, deflate). \
                 Nothing was passed through undecoded; re-create the zip with deflate, or unpack it with the tool that made it"
            ),
            Z::InvalidArchive(m) => format!(
                "{who}: not a readable zip ({m}); it is truncated or damaged -- zip keeps its index at the END of the file, \
                 so a download that stopped early looks exactly like this"
            ),
            Z::Io(e) => self.explain(member, &e),
            other => format!("{who}: {other}"),
        }
    }

    /// Callbacks hand raw I/O failures out as `"text\u{1}member"`; this
    /// turns one into the sentence `explain` would have written.
    pub fn finish_err(&self, m: String) -> String {
        match m.split_once('\u{1}') {
            Some((raw, mem)) => self.explain(mem, &io::Error::other(raw.to_string())),
            None => m,
        }
    }

    fn check_members(&self, n: usize) -> Res<()> {
        if n > self.opts.max_members {
            return Err(format!(
                "`{}` holds {} members, past max_members = {}; this guards against archives built to exhaust a disk or \
                 a directory. If it is trusted, raise it: max_members={}",
                self.shown,
                crate::thousands(n as u64),
                crate::thousands(self.opts.max_members as u64),
                n
            ));
        }
        Ok(())
    }

    fn decoded_stream(&self, codec: Codec) -> Res<Box<dyn Read>> {
        let f = File::open(&self.path).map_err(|e| format!("could not open `{}`: {e}", self.shown))?;
        let d = codec::decoder(codec, Box::new(BufReader::new(f)))
            .map_err(|e| format!("`{}` is not a valid {} stream: {e}", self.shown, codec.name()))?;
        Ok(Box::new(LimitRead {
            inner: d,
            limit: self.opts.max_bytes,
            seen: 0,
            tripped: self.tripped.clone(),
        }))
    }

    pub fn entries(&mut self) -> Res<Vec<Entry>> {
        let mut v = Vec::new();
        self.walk(Mode::Meta, None, &mut |e, _| {
            v.push(e.clone());
            Ok(())
        })?;
        Ok(v)
    }

    /// Visit members in archive order. `select` limits which indices reach
    /// the callback (others are skipped without being decoded where the
    /// format allows).
    pub fn walk(
        &mut self,
        mode: Mode,
        select: Option<&HashSet<usize>>,
        f: &mut dyn FnMut(&Entry, &mut dyn Read) -> Res<()>,
    ) -> Res<()> {
        self.tripped.store(false, Ordering::SeqCst);
        match self.kind {
            Kind::Zip => self.walk_zip(mode, select, f),
            Kind::Tar(c) => self.walk_tar(c, mode, select, f),
            Kind::SevenZ => self.walk_7z(mode, select, f),
            Kind::Single(c) => self.walk_single(c, mode, select, f),
        }
    }

    fn decode_name(&mut self, raw: &[u8], flagged_utf8: bool, what: &str) -> Res<String> {
        let _ = flagged_utf8;
        match std::str::from_utf8(raw) {
            Ok(s) => Ok(s.to_string()),
            Err(_) => match self.opts.encoding.as_deref().map(|s| s.to_ascii_lowercase().replace('_', "-")) {
                Some(e) if e == "utf-8" || e == "utf8" => Err(format!(
                    "{what} in `{}` has a name that is not valid UTF-8 (bytes {}); drop encoding=\"utf-8\" to let me guess, or use encoding=\"latin-1\"",
                    self.shown,
                    raw.iter().take(24).map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ")
                )),
                _ => {
                    let note = format!(
                        "some member names in {} are not valid UTF-8 and were decoded as Latin-1 (raw bytes are in the raw_name column); \
                         pass encoding=... if they look wrong",
                        self.shown
                    );
                    if !self.warnings.contains(&note) {
                        self.warnings.push(note);
                    }
                    Ok(raw.iter().map(|&b| b as char).collect())
                }
            },
        }
    }

    // ------------------------------------------------------------ zip

    fn walk_zip(&mut self, mode: Mode, select: Option<&HashSet<usize>>, f: &mut dyn FnMut(&Entry, &mut dyn Read) -> Res<()>) -> Res<()> {
        let file = File::open(&self.path).map_err(|e| format!("could not open `{}`: {e}", self.shown))?;
        let mut z = zip::ZipArchive::new(BufReader::new(file)).map_err(|e| self.zip_problem("", e))?;
        self.check_members(z.len())?;
        for i in 0..z.len() {
            let entry = {
                let zf = z.by_index_raw(i).map_err(|e| self.zip_problem("", e))?;
                let raw = zf.name_raw().to_vec();
                let name = match std::str::from_utf8(&raw) {
                    Ok(s) => s.to_string(),
                    Err(_) => {
                        if matches!(self.opts.encoding.as_deref().map(|s| s.to_ascii_lowercase()), Some(ref e) if e == "latin-1" || e == "latin1") {
                            raw.iter().map(|&b| b as char).collect()
                        } else if matches!(self.opts.encoding.as_deref().map(|s| s.to_ascii_lowercase()), Some(ref e) if e == "utf-8" || e == "utf8") {
                            return Err(format!(
                                "member #{i} of `{}` has a name that is not valid UTF-8 (bytes {}); use encoding=\"latin-1\" or drop encoding=",
                                self.shown,
                                raw.iter().take(24).map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ")
                            ));
                        } else {
                            let note = format!(
                                "member names in {} are not UTF-8; decoded as CP437 (the zip default); the raw bytes are in raw_name, \
                                 pass encoding=\"latin-1\" or \"utf-8\" if they look wrong",
                                self.shown
                            );
                            if !self.warnings.contains(&note) {
                                self.warnings.push(note);
                            }
                            zf.name().map(|c| c.into_owned()).unwrap_or_else(|_| raw.iter().map(|&b| b as char).collect())
                        }
                    }
                };
                let is_dir = zf.is_dir() || name.ends_with('/');
                let mode_bits = zf.unix_mode();
                let kind = if is_dir {
                    EntryKind::Dir
                } else if zf.is_symlink() {
                    EntryKind::Link
                } else {
                    EntryKind::File
                };
                let mtime = zf.last_modified().map(|d| {
                    crate::unix_from_civil(d.year() as i64, d.month() as u32, d.day() as u32, d.hour() as u32, d.minute() as u32, d.second() as u32)
                });
                let method = match zf.compression() {
                    zip::CompressionMethod::Stored => "stored".to_string(),
                    zip::CompressionMethod::Deflated => "deflate".to_string(),
                    other => format!("{other:?}").to_lowercase(),
                };
                Entry {
                    index: i,
                    name,
                    raw_name: raw,
                    kind,
                    size: Some(zf.size()),
                    csize: Some(zf.compressed_size()),
                    mtime,
                    crc: Some(zf.crc32()),
                    mode: mode_bits,
                    link: None,
                    encrypted: zf.encrypted(),
                    method,
                }
            };
            if let Some(s) = select {
                if !s.contains(&i) {
                    continue;
                }
            }
            if mode == Mode::Meta || entry.kind == EntryKind::Dir {
                f(&entry, &mut io::empty())?;
                continue;
            }
            if !matches!(entry.method.as_str(), "stored" | "deflate") {
                return Err(self.zip_problem(&entry.name, zip::result::ZipError::CompressionMethodNotSupported(0)).replace("method 0", &format!("method \"{}\"", entry.method)));
            }
            let pw = self.opts.password.clone();
            let mut zf = if entry.encrypted {
                match pw {
                    None => return Err(self.zip_problem(&entry.name, zip::result::ZipError::UnsupportedArchive(zip::result::ZipError::PASSWORD_REQUIRED))),
                    Some(p) => z.by_index_decrypt(i, &p).map_err(|e| self.zip_problem(&entry.name, e))?,
                }
            } else {
                z.by_index(i).map_err(|e| self.zip_problem(&entry.name, e))?
            };
            let mut c = Counting { inner: &mut zf, n: 0 };
            f(&entry, &mut c)?;
            let seen = c.n;
            // Reading to the end is what makes the zip crate check the CRC.
            drain(&mut c).map_err(|e| self.explain_zip_crypto(&entry.name, entry.encrypted, &e))?;
            let _ = seen;
        }
        Ok(())
    }

    fn explain_zip_crypto(&self, member: &str, encrypted: bool, e: &io::Error) -> String {
        let t = e.to_string().to_ascii_lowercase();
        if encrypted && (t.contains("checksum") || t.contains("crc")) {
            return format!(
                "member \"{member}\" of `{}`: the data did not verify after decryption -- the password is wrong (ZipCrypto cannot always tell up front) or the archive is corrupt",
                self.shown
            );
        }
        self.explain(member, e)
    }

    // ------------------------------------------------------------ tar

    fn walk_tar(
        &mut self,
        codec: Option<Codec>,
        mode: Mode,
        select: Option<&HashSet<usize>>,
        f: &mut dyn FnMut(&Entry, &mut dyn Read) -> Res<()>,
    ) -> Res<()> {
        let stream: Box<dyn Read> = match codec {
            Some(c) => self.decoded_stream(c)?,
            None => Box::new(BufReader::new(
                File::open(&self.path).map_err(|e| format!("could not open `{}`: {e}", self.shown))?,
            )),
        };
        let mut ar = tar::Archive::new(stream);
        let shown = self.shown.clone();
        let it = ar.entries().map_err(|e| self.explain("", &e))?;
        let mut index = 0usize;
        for ent in it {
            let mut ent = ent.map_err(|e| self.explain("", &e))?;
            let et = ent.header().entry_type();
            use tar::EntryType as T;
            let kind = match et {
                T::XGlobalHeader | T::XHeader | T::GNULongName | T::GNULongLink => continue,
                T::Regular | T::Continuous => EntryKind::File,
                T::Directory => EntryKind::Dir,
                T::Symlink => EntryKind::Link,
                T::Link => EntryKind::Hardlink,
                _ => EntryKind::Special,
            };
            let raw = ent.path_bytes().into_owned();
            let name = self.decode_name(&raw, true, &format!("member #{index}"))?;
            let link = ent.link_name_bytes().map(|b| String::from_utf8_lossy(&b).into_owned());
            let hdr = ent.header();
            let entry = Entry {
                index,
                name: name.clone(),
                raw_name: raw,
                kind,
                size: Some(ent.size()),
                csize: None,
                mtime: hdr.mtime().ok().map(|t| t as f64),
                crc: None,
                mode: hdr.mode().ok(),
                link,
                encrypted: false,
                method: "tar".into(),
            };
            index += 1;
            self.check_members(index)?;
            let declared = ent.size();
            let wanted = select.map_or(true, |s| s.contains(&entry.index));
            let mut c = Counting { inner: &mut ent, n: 0 };
            if wanted && mode == Mode::Data && matches!(kind, EntryKind::File | EntryKind::Link) {
                f(&entry, &mut c)?;
            } else if wanted {
                f(&entry, &mut io::empty())?;
            }
            let before = c.n;
            let rest = drain(&mut c).map_err(|e| self.explain(&name, &e))?;
            let total = before + rest;
            if matches!(kind, EntryKind::File) && total < declared {
                return Err(format!(
                    "member \"{name}\" of `{shown}` is truncated: its header says {} bytes but only {} are present; the archive was cut short, re-fetch it",
                    crate::thousands(declared),
                    crate::thousands(total)
                ));
            }
        }
        if let Some(_) = codec {
            // A compressed tar must also decode to the very end (checksum/footer).
            let mut rest = ar.into_inner();
            drain(&mut rest).map_err(|e| self.explain("", &e))?;
        } else if mode == Mode::Meta || select.is_none() {
            // plain tar: if the file ends mid-block the entries loop already complained
        }
        Ok(())
    }

    // ------------------------------------------------------------ 7z

    fn walk_7z(&mut self, mode: Mode, select: Option<&HashSet<usize>>, f: &mut dyn FnMut(&Entry, &mut dyn Read) -> Res<()>) -> Res<()> {
        use sevenz_rust2::{ArchiveReader, Password};
        let pw = match &self.opts.password {
            // the key is made from the letters as UTF-16
            Some(p) => Password::new(&String::from_utf8_lossy(p)),
            None => Password::empty(),
        };
        let shown = self.shown.clone();
        let problem = |member: &str, e: &sevenz_rust2::Error, has_pw: bool| -> String {
            use sevenz_rust2::Error as E;
            let who = if member.is_empty() { format!("`{shown}`") } else { format!("member \"{member}\" of `{shown}`") };
            match e {
                E::PasswordRequired => format!("{who}: it is encrypted and no password was given; pass password=\"...\""),
                E::MaybeBadPassword(_) => format!("{who}: the password is wrong (or the data is corrupt); pass the right one as password=\"...\""),
                E::ChecksumVerificationFailed | E::NextHeaderCrcMismatch => format!(
                    "{who}: checksum mismatch: the stored data does not match its CRC, so the archive is corrupt, truncated or altered; re-fetch it"
                ),
                E::UnsupportedCompressionMethod(m) => format!(
                    "{who}: compression method {m} is not supported by this build (supported: copy, LZMA, LZMA2, BZip2, Deflate, Brotli, BCJ/Delta filters, AES-256). \
                     Nothing was passed through undecoded; re-create the archive with LZMA2 or unpack it with 7-Zip"
                ),
                E::BadSignature(_) => format!("{who}: not a 7z archive (bad signature)"),
                E::Io(io, _) if io.kind() == io::ErrorKind::UnexpectedEof => format!(
                    "{who}: the archive is truncated (data ends early); it was probably cut short while downloading. Re-fetch it"
                ),
                other => {
                    if has_pw && format!("{other}").to_ascii_lowercase().contains("password") {
                        format!("{who}: the password is wrong or missing ({other})")
                    } else {
                        format!("{who}: {other}")
                    }
                }
            }
        };
        let has_pw = self.opts.password.is_some();
        // Truncation is caught at open: the 7z header says where the index is.
        if let Ok(meta) = std::fs::metadata(&self.path) {
            let mut fh = File::open(&self.path).map_err(|e| format!("could not open `{shown}`: {e}"))?;
            let mut sig = [0u8; 32];
            if fh.read_exact(&mut sig).is_ok() {
                let off = u64::from_le_bytes(sig[12..20].try_into().unwrap());
                let len = u64::from_le_bytes(sig[20..28].try_into().unwrap());
                if 32 + off + len > meta.len() {
                    return Err(format!(
                        "`{shown}` is truncated: its header expects at least {} bytes but the file is {}; it was probably cut short while downloading. Re-fetch it",
                        crate::thousands(32 + off + len),
                        crate::thousands(meta.len())
                    ));
                }
            }
            let _ = fh.seek(SeekFrom::Start(0));
        }
        let mut rd = ArchiveReader::open(&self.path, pw).map_err(|e| problem("", &e, has_pw))?;
        let files: Vec<sevenz_rust2::ArchiveEntry> = rd.archive().files.clone();
        self.check_members(files.len())?;
        let mut metas = Vec::with_capacity(files.len());
        for (i, e) in files.iter().enumerate() {
            let raw = e.name().as_bytes().to_vec();
            let attrs = if e.has_windows_attributes { Some(e.windows_attributes()) } else { None };
            let unix_mode = attrs.filter(|a| a & 0x8000 != 0).map(|a| a >> 16);
            let kind = if e.is_directory() {
                EntryKind::Dir
            } else if matches!(unix_mode, Some(m) if m & 0o170000 == 0o120000) {
                EntryKind::Link
            } else {
                EntryKind::File
            };
            let mtime = if e.has_last_modified_date {
                let ft: u64 = e.last_modified_date().into();
                Some(ft as f64 / 1e7 - 11_644_473_600.0)
            } else {
                None
            };
            metas.push(Entry {
                index: i,
                name: e.name().to_string(),
                raw_name: raw,
                kind,
                size: Some(e.size()),
                csize: if e.compressed_size > 0 { Some(e.compressed_size) } else { None },
                mtime,
                crc: if e.has_crc { Some(e.crc as u32) } else { None },
                mode: unix_mode.or(attrs),
                link: None,
                encrypted: rd.archive().is_file_encrypted(i),
                method: "7z".into(),
            });
        }
        if mode == Mode::Meta {
            for m in &metas {
                if select.map_or(true, |s| s.contains(&m.index)) {
                    f(m, &mut io::empty())?;
                }
            }
            return Ok(());
        }
        let mut cb_err: Option<String> = None;
        let mut idx = 0usize;
        let mut seen = vec![false; metas.len()];
        let res = rd.for_each_entries(|ent, r| {
            // The reader may skip entries that carry no stream, so align by name, not by count.
            let found = (0..metas.len()).find(|&k| !seen[k] && metas[k].name == ent.name());
            let i = match found {
                Some(k) => k,
                None => return Ok(true),
            };
            seen[i] = true;
            idx += 1;
            let m = &metas[i];
            if !select.map_or(true, |s| s.contains(&i)) {
                return Ok(true);
            }
            let mut c = Counting { inner: r, n: 0 };
            let out = if matches!(m.kind, EntryKind::File | EntryKind::Link) { f(m, &mut c) } else { f(m, &mut io::empty()) };
            match out {
                Ok(()) => Ok(true),
                Err(msg) => {
                    cb_err = Some(msg);
                    Err(sevenz_rust2::Error::Other("callback failed".into()))
                }
            }
        });
        if let Some(m) = cb_err {
            return Err(m);
        }
        res.map_err(|e| problem("", &e, has_pw))
    }

    // ------------------------------------------------------------ single

    fn single_name(&self) -> String {
        let fname = self.path.file_name().and_then(|s| s.to_str()).unwrap_or("data");
        match crate::strip_one_suffix(fname) {
            Some((n, _)) => n,
            None => format!("{fname}.out"),
        }
    }

    fn walk_single(&mut self, c: Codec, mode: Mode, select: Option<&HashSet<usize>>, f: &mut dyn FnMut(&Entry, &mut dyn Read) -> Res<()>) -> Res<()> {
        let name = self.single_name();
        let mut entry = Entry {
            index: 0,
            name: name.clone(),
            raw_name: name.as_bytes().to_vec(),
            kind: EntryKind::File,
            size: None,
            csize: Some(self.file_len()),
            mtime: std::fs::metadata(&self.path)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs_f64()),
            crc: None,
            mode: None,
            link: None,
            encrypted: false,
            method: c.name().into(),
        };
        if !select.map_or(true, |s| s.contains(&0)) {
            return Ok(());
        }
        if mode == Mode::Meta {
            let mut s = self.decoded_stream(c)?;
            let n = drain(&mut s).map_err(|e| self.explain("", &e))?;
            entry.size = Some(n);
            return f(&entry, &mut io::empty());
        }
        let mut s = self.decoded_stream(c)?;
        let mut cnt = Counting { inner: &mut *s, n: 0 };
        f(&entry, &mut cnt)?;
        drain(&mut cnt).map_err(|e| self.explain("", &e))?;
        Ok(())
    }

    /// Read one member fully (limited by `max_bytes`, CRC-checked by the
    /// formats that carry one). `name` matches exactly, then ignoring a
    /// leading `./` and a trailing `/`.
    pub fn read_member(&mut self, name: Option<&str>) -> Res<(Entry, Vec<u8>)> {
        let entries = self.entries()?;
        let idx = match name {
            None => {
                if let Kind::Single(_) = self.kind {
                    0
                } else {
                    return Err(format!(
                        "`{}` holds {} members; say which one: read_entry(\"{}\", \"member/name\"). list_archive(\"{}\") shows the names",
                        self.shown,
                        entries.len(),
                        self.shown,
                        self.shown
                    ));
                }
            }
            Some(n) => {
                let norm = |s: &str| s.replace('\\', "/").trim_start_matches("./").trim_end_matches('/').to_string();
                let want = norm(n);
                let hits: Vec<&Entry> = entries.iter().filter(|e| norm(&e.name) == want).collect();
                match hits.len() {
                    1 => hits[0].index,
                    0 => {
                        let mut near: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
                        near.truncate(12);
                        return Err(format!(
                            "no member named \"{n}\" in `{}` ({} members; first ones: {}). Names are matched exactly, with `/` separators; \
                             list_archive(\"{}\") shows all of them",
                            self.shown,
                            entries.len(),
                            near.join(", "),
                            self.shown
                        ));
                    }
                    k => {
                        return Err(format!(
                            "member \"{n}\" appears {k} times in `{}`; which copy is meant is ambiguous, so none was read. \
                             Archives with duplicate names are unsafe to unpack; inspect them with list_archive",
                            self.shown
                        ))
                    }
                }
            }
        };
        let ent = entries.iter().find(|e| e.index == idx).cloned().ok_or("internal: member vanished")?;
        if ent.kind == EntryKind::Dir {
            return Err(format!("\"{}\" in `{}` is a directory, not a file; list_archive shows its contents as separate rows", ent.name, self.shown));
        }
        if let Some(sz) = ent.size {
            if sz > self.opts.max_bytes {
                return Err(format!(
                    "member \"{}\" of `{}` declares {} bytes, past max_uncompressed_bytes = {}; if it is trusted, raise it: max_uncompressed_bytes={}",
                    ent.name,
                    self.shown,
                    crate::thousands(sz),
                    crate::thousands(self.opts.max_bytes),
                    sz
                ));
            }
        }
        let mut sel = HashSet::new();
        sel.insert(idx);
        let mut out = Vec::new();
        let max = self.opts.max_bytes;
        let shown = self.shown.clone();
        let mut hit = false;
        self.walk(Mode::Data, Some(&sel), &mut |e, r| {
            hit = true;
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                let n = r.read(&mut buf).map_err(|er| format!("{er}\u{1}{}", e.name))?;
                if n == 0 {
                    break;
                }
                if out.len() as u64 + n as u64 > max {
                    return Err(crate::safe::bomb_error("read_entry", &shown, &e.name, out.len() as u64 + n as u64, max));
                }
                out.extend_from_slice(&buf[..n]);
            }
            Ok(())
        })
        .map_err(|m| self.finish_err(m))?;
        if !hit {
            return Err(format!("member \"{}\" of `{}` could not be read", ent.name, self.shown));
        }
        Ok((ent, out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_7z_password_is_the_text_and_not_its_bytes() {
        use sevenz_rust2::{encoder_options::AesEncoderOptions, ArchiveEntry, ArchiveWriter, EncoderMethod, Password};
        let p = std::env::temp_dir().join(format!("qu_7z_{}.7z", std::process::id()));
        for pw in ["open sesame", "Grüße ✓"] {
            let mut w = ArchiveWriter::create(&p).unwrap();
            w.set_content_methods(vec![AesEncoderOptions::new(Password::new(pw)).into(), EncoderMethod::LZMA2.into()]);
            w.push_archive_entry(ArchiveEntry::new_file("a.txt"), Some(&b"hidden"[..])).unwrap();
            w.finish().unwrap();
            let read = |given: &str| {
                let opts = ReadOpts { password: Some(given.as_bytes().to_vec()), ..Default::default() };
                Archive::open(&p, "x.7z", opts).and_then(|mut a| a.read_member(Some("a.txt"))).map(|(_, data)| data)
            };
            assert_eq!(read(pw).unwrap(), b"hidden", "{pw}");
            assert!(read("wrong").is_err());
        }
        std::fs::remove_file(&p).unwrap();
    }
}
