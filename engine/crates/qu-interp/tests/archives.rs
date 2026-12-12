//! v0.4.25: archives and compressed files.
//!
//! Hand-built malicious archives are made from raw bytes in this file (a
//! zip with a `../` name, a tar with a FIFO, a stored member with a wrong
//! CRC, ...), not with a library that would refuse to write them.

use qu_interp::{Interp, Value};
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------- helpers

fn run(src: &str) -> Interp {
    let mut it = Interp::new();
    it.run(src).unwrap_or_else(|e| panic!("run failed: {}\nsrc:\n{src}", e.msg));
    it
}

fn run_err(src: &str) -> String {
    let mut it = Interp::new();
    match it.run(src) {
        Ok(()) => panic!("expected an error, but the script ran:\n{src}"),
        Err(e) => e.msg,
    }
}

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("qu_archives_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn q(p: &Path) -> String {
    p.display().to_string().replace('\\', "/")
}

fn num(it: &Interp, n: &str) -> f64 {
    match it.get(n) {
        Some(Value::Num(x)) => *x,
        other => panic!("{n} should be a number, got {other:?}"),
    }
}

fn text(it: &Interp, n: &str) -> String {
    match it.get(n) {
        Some(Value::Str(s)) => s.to_string(),
        other => panic!("{n} should be a string, got {other:?}"),
    }
}

fn truth(it: &Interp, n: &str) -> bool {
    match it.get(n) {
        Some(Value::Bool(b)) => *b,
        other => panic!("{n} should be a bool, got {other:?}"),
    }
}

fn col(it: &Interp, table: &str, c: &str) -> Vec<String> {
    match it.get(table) {
        Some(Value::Table(t)) => t.col_as_strings(c).unwrap_or_else(|e| panic!("column {c}: {e}")),
        other => panic!("{table} should be a table, got {other:?}"),
    }
}

fn numcol(it: &Interp, table: &str, c: &str) -> Vec<f64> {
    match it.get(table) {
        Some(Value::Table(t)) => t.col_num(c).unwrap().to_vec(),
        other => panic!("{table} should be a table, got {other:?}"),
    }
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

struct ZEnt<'a> {
    name: &'a [u8],
    data: &'a [u8],
    method: u16,
    crc: u32,
    usize_: u32,
}

fn zent<'a>(name: &'a [u8], data: &'a [u8]) -> ZEnt<'a> {
    ZEnt { name, data, method: 0, crc: crc32(data), usize_: data.len() as u32 }
}

/// A zip written byte by byte: whatever the entries say is what is stored.
fn zip_raw(ents: &[ZEnt]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for e in ents {
        let off = out.len() as u32;
        out.extend_from_slice(&[0x50, 0x4B, 3, 4, 20, 0, 0, 0]);
        out.extend_from_slice(&e.method.to_le_bytes());
        out.extend_from_slice(&[0, 0, 0x21, 0]); // time, date 1980-01-01
        out.extend_from_slice(&e.crc.to_le_bytes());
        out.extend_from_slice(&(e.data.len() as u32).to_le_bytes());
        out.extend_from_slice(&e.usize_.to_le_bytes());
        out.extend_from_slice(&(e.name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(e.name);
        out.extend_from_slice(e.data);
        central.extend_from_slice(&[0x50, 0x4B, 1, 2, 20, 0, 20, 0, 0, 0]);
        central.extend_from_slice(&e.method.to_le_bytes());
        central.extend_from_slice(&[0, 0, 0x21, 0]);
        central.extend_from_slice(&e.crc.to_le_bytes());
        central.extend_from_slice(&(e.data.len() as u32).to_le_bytes());
        central.extend_from_slice(&e.usize_.to_le_bytes());
        central.extend_from_slice(&(e.name.len() as u16).to_le_bytes());
        central.extend_from_slice(&[0; 8]);
        central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        central.extend_from_slice(&off.to_le_bytes());
        central.extend_from_slice(e.name);
    }
    let cd_off = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&[0x50, 0x4B, 5, 6, 0, 0, 0, 0]);
    out.extend_from_slice(&(ents.len() as u16).to_le_bytes());
    out.extend_from_slice(&(ents.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&cd_off.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// A tar written byte by byte. `kind` is the typeflag byte.
fn tar_raw(ents: &[(&[u8], u8, &[u8], &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, kind, data, link) in ents {
        let mut h = [0u8; 512];
        h[..name.len()].copy_from_slice(name);
        h[100..108].copy_from_slice(b"0000644\0");
        h[108..116].copy_from_slice(b"0000000\0");
        h[116..124].copy_from_slice(b"0000000\0");
        h[124..136].copy_from_slice(format!("{:011o}\0", data.len()).as_bytes());
        h[136..148].copy_from_slice(b"00000000000\0");
        h[148..156].copy_from_slice(b"        ");
        h[156] = *kind;
        h[157..157 + link.len()].copy_from_slice(link);
        h[257..263].copy_from_slice(b"ustar\0");
        h[263..265].copy_from_slice(b"00");
        let sum: u32 = h.iter().map(|&b| b as u32).sum();
        h[148..156].copy_from_slice(format!("{:06o}\0 ", sum).as_bytes());
        out.extend_from_slice(&h);
        out.extend_from_slice(data);
        out.extend(std::iter::repeat(0u8).take((512 - data.len() % 512) % 512));
    }
    out.extend(std::iter::repeat(0u8).take(1024));
    out
}


/// One stored member encrypted with legacy ZipCrypto (the zip crate cannot write it).
fn zipcrypto_zip(name: &[u8], data: &[u8], pw: &[u8]) -> Vec<u8> {
    let mut k = [0x1234_5678u32, 0x2345_6789, 0x3456_7890];
    fn crc_b(c: u32, b: u8) -> u32 {
        let mut c = c ^ b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
        }
        c
    }
    fn upd(k: &mut [u32; 3], b: u8) {
        k[0] = crc_b(k[0], b);
        k[1] = k[1].wrapping_add(k[0] & 0xFF).wrapping_mul(134_775_813).wrapping_add(1);
        k[2] = crc_b(k[2], (k[1] >> 24) as u8);
    }
    for &b in pw {
        upd(&mut k, b);
    }
    let crc = crc32(data);
    let mut plain = vec![0x5Au8; 11];
    plain.push((crc >> 24) as u8);
    plain.extend_from_slice(data);
    let enc: Vec<u8> = plain
        .iter()
        .map(|&p| {
            let t = (k[2] | 2) as u16;
            let ks = ((t.wrapping_mul(t ^ 1)) >> 8) as u8;
            upd(&mut k, p);
            p ^ ks
        })
        .collect();
    let mut e = zent(name, &enc);
    e.crc = crc;
    e.usize_ = data.len() as u32;
    let mut z = zip_raw(&[e]);
    z[6] |= 1;
    let c = z.windows(4).position(|w| w == [0x50, 0x4B, 1, 2]).unwrap();
    z[c + 8] |= 1;
    z
}

fn put(dir: &Path, name: &str, bytes: &[u8]) -> String {
    let p = dir.join(name);
    std::fs::write(&p, bytes).unwrap();
    q(&p)
}

fn slip_zip(dir: &Path, name: &[u8]) -> String {
    put(dir, "slip.zip", &zip_raw(&[zent(b"ok.txt", b"fine"), zent(name, b"evil")]))
}


fn dict_src(pairs: &[(&str, &str)]) -> String {
    let mut s = String::from("dict([], [])");
    for (k, v) in pairs {
        s = format!("set({s}, \"{k}\", {v})");
    }
    s
}

// ---------------------------------------------------------------- round trips

fn roundtrip(ext: &str) {
    let d = scratch(&format!("rt_{}", ext.replace('.', "_")));
    let src = d.join("in");
    std::fs::create_dir_all(src.join("sub")).unwrap();
    std::fs::write(src.join("a.txt"), "alpha\n").unwrap();
    std::fs::write(src.join("sub").join("b.bin"), (0u8..=255).collect::<Vec<u8>>()).unwrap();
    let arc = q(&d.join(format!("out.{ext}")));
    let out = q(&d.join("unpacked"));
    let s = q(&src);
    let it = run(&format!(
        "t = archive(\"{arc}\", \"{s}\")\nr = extract(\"{arc}\", \"{out}\")\nn = len(r.member)\nprob = read_all_text(\"{out}/in/a.txt\")"
    ));
    assert_eq!(text(&it, "prob"), "alpha\n");
    let bin = std::fs::read(d.join("unpacked/in/sub/b.bin")).unwrap();
    assert_eq!(bin, (0u8..=255).collect::<Vec<u8>>());
    assert!(num(&it, "n") >= 2.0);
    let st = col(&it, "r", "status");
    assert!(st.iter().all(|s| s == "extracted"), "{st:?} {:?}", col(&it, "r", "reason"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn round_trip_zip() {
    roundtrip("zip");
}
#[test]
fn round_trip_tar() {
    roundtrip("tar");
}
#[test]
fn round_trip_tar_gz() {
    roundtrip("tar.gz");
}
#[test]
fn round_trip_tar_bz2() {
    roundtrip("tar.bz2");
}
#[test]
fn round_trip_tar_xz() {
    roundtrip("tar.xz");
}
#[test]
fn round_trip_tar_zst() {
    roundtrip("tar.zst");
}
#[test]
fn round_trip_7z() {
    roundtrip("7z");
}

#[test]
fn single_file_codecs_round_trip_all_five() {
    let it = run(
        "x = \"the quick brown fox \" * 500\n\
         ok = true\n\
         for fmt in [\"gzip\", \"bzip2\", \"xz\", \"zstd\", \"brotli\"]\n\
           c = compress_bytes(x, fmt)\n\
           back = decompress_bytes(c, fmt, as=\"text\")\n\
           if back != x\n\
             ok = false\n\
           end if\n\
         end for\n\
         same = gunzip(gzip(x), as=\"text\") == x\n\
         small = len(gzip(x)) < len(x) / 10",
    );
    assert!(truth(&it, "ok"));
    assert!(truth(&it, "same"));
    assert!(truth(&it, "small"));
}

#[test]
fn gzip_of_a_file_names_its_output_and_gunzip_restores_it() {
    let d = scratch("gzfile");
    let p = put(&d, "notes.txt", b"hello gzip\n");
    let it = run(&format!(
        "o = gzip(file=\"{p}\")\nback = gunzip(file=o, out=\"{p}.restored\")\ntxt = read_all_text(\"{p}.restored\")"
    ));
    assert!(text(&it, "o").ends_with("notes.txt.gz"));
    assert_eq!(text(&it, "txt"), "hello gzip\n");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn decompress_bytes_sniffs_the_format_but_brotli_must_be_named() {
    let it = run("x = \"abc\" * 100\nz = decompress_bytes(compress_bytes(x, \"zstd\"), as=\"text\")\nok = z == x");
    assert!(truth(&it, "ok"));
    let m = run_err("x = compress_bytes(\"abc\" * 10, \"brotli\")\ny = decompress_bytes(x)");
    assert!(m.contains("brotli") && m.contains("Name it"), "{m}");
}

#[test]
fn gunzip_of_non_gzip_data_says_so() {
    let m = run_err("x = gunzip(compress_bytes(\"hello hello hello\", \"zstd\"))");
    assert!(m.contains("Zstandard") && m.contains("not gzip"), "{m}");
    let m = run_err("x = gunzip(\"plain text\")");
    assert!(m.contains("does not start like a gzip"), "{m}");
}

#[test]
fn level_outside_the_range_is_an_error_naming_the_range() {
    let m = run_err("x = gzip(\"abc\", level=12)");
    assert!(m.contains("level=12") && m.contains("0..9"), "{m}");
    let m = run_err("x = compress_bytes(\"abc\", \"zstd\", level=9)");
    assert!(m.contains("one speed"), "{m}");
}

// ---------------------------------------------------------------- listing and reading

#[test]
fn list_archive_has_the_documented_columns() {
    let d = scratch("list");
    let arc = q(&d.join("l.zip"));
    let data = dict_src(&[("a.txt", "\"hello\""), ("d/b.txt", "\"world!!\"")]);
    let it = run(&format!("archive(\"{arc}\", data={data})\nt = list_archive(\"{arc}\")"));
    for c in ["name", "kind", "size", "csize", "mtime", "crc", "attrs", "raw_name"] {
        assert!(col(&it, "t", c).len() == 2, "column {c}");
    }
    assert_eq!(col(&it, "t", "name"), vec!["a.txt", "d/b.txt"]);
    assert_eq!(numcol(&it, "t", "size"), vec![5.0, 7.0]);
    assert_eq!(col(&it, "t", "kind"), vec!["file", "file"]);
    assert_eq!(col(&it, "t", "crc")[0], format!("{:08x}", crc32(b"hello")));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn read_entry_reads_one_member_in_every_shape() {
    let d = scratch("entry");
    let arc = q(&d.join("e.tar.gz"));
    let data = dict_src(&[("a.txt", "\"hello\""), ("n.bin", "[0, 0, 128, 63, 0, 0, 0, 64]")]);
    let it = run(&format!(
        "archive(\"{arc}\", data={data})\n\
         t = read_entry(\"{arc}\", \"a.txt\", as=\"text\")\n\
         b = read_entry(\"{arc}\", \"a.txt\")\n\
         f = read_entry(\"{arc}\", \"n.bin\", as=\"float32\")\n\
         nb = len(b)"
    ));
    assert_eq!(text(&it, "t"), "hello");
    assert_eq!(num(&it, "nb"), 5.0);
    match it.get("f") {
        Some(Value::Vec(v)) => assert_eq!(v.as_slice(), &[1.0, 2.0]),
        o => panic!("{o:?}"),
    }
    let m = run_err(&format!("x = read_entry(\"{arc}\", \"nope.txt\")"));
    assert!(m.contains("no member named \"nope.txt\"") && m.contains("list_archive"), "{m}");
    let m = run_err(&format!("x = read_entry(\"{arc}\")"));
    assert!(m.contains("say which one"), "{m}");
    let m = run_err(&format!("x = read_entry(\"{arc}\", \"a.txt\", as=\"float32\")"));
    assert!(m.contains("not a whole number of float32"), "{m}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn read_entry_on_a_single_file_wrapper_needs_no_member() {
    let d = scratch("wrap");
    let p = put(&d, "w.txt", b"wrapped");
    let it = run(&format!("gzip(file=\"{p}\")\ns = read_entry(\"{p}.gz\", as=\"text\")"));
    assert_eq!(text(&it, "s"), "wrapped");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_member_named_twice_is_ambiguous_for_read_entry() {
    let d = scratch("ambig");
    let t = put(&d, "x.tar", &tar_raw(&[(b"a", b'0', b"one", b""), (b"a", b'0', b"two", b"")]));
    let m = run_err(&format!("x = read_entry(\"{t}\", \"a\")"));
    assert!(m.contains("appears 2 times"), "{m}");
    let _ = std::fs::remove_dir_all(&d);
}

// ---------------------------------------------------------------- transparent reading

#[test]
fn readers_take_compressed_files_with_one_suffix_stripped() {
    let d = scratch("transparent");
    let csv = "a,b\n1,2\n3,4\n";
    let base = put(&d, "data.csv", csv.as_bytes());
    let it = run(&format!(
        "gzip(file=\"{base}\")\n\
         txt = read_all_text(\"{base}.gz\")\n\
         t = read_csv(\"{base}.gz\")\n\
         n = len(t.a)\n\
         compress_bytes(file=\"{base}\", format=\"bzip2\", out=\"{base}.bz2\")\n\
         compress_bytes(file=\"{base}\", format=\"xz\", out=\"{base}.xz\")\n\
         compress_bytes(file=\"{base}\", format=\"zstd\", out=\"{base}.zst\")\n\
         compress_bytes(file=\"{base}\", format=\"brotli\", out=\"{base}.br\")\n\
         t1 = read_all_text(\"{base}.bz2\")\n\
         t2 = read_all_text(\"{base}.xz\")\n\
         t3 = read_all_text(\"{base}.zst\")\n\
         t4 = read_all_text(\"{base}.br\")\n\
         c = read_csv(\"{base}.zst\")\n\
         m = len(c.b)"
    ));
    assert_eq!(text(&it, "txt"), csv);
    assert_eq!(num(&it, "n"), 2.0);
    for n in ["t1", "t2", "t3", "t4"] {
        assert_eq!(text(&it, n), csv, "{n}");
    }
    assert_eq!(num(&it, "m"), 2.0);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_lying_compression_suffix_reads_by_its_bytes() {
    let d = scratch("lying");
    let base = put(&d, "d.txt", b"zstd inside\n");
    let it = run(&format!(
        "compress_bytes(file=\"{base}\", format=\"zstd\", out=\"{base}.gz\")\ns = read_all_text(\"{base}.gz\")"
    ));
    assert_eq!(text(&it, "s"), "zstd inside\n");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_gz_name_on_plain_text_is_an_error_not_garbage() {
    let d = scratch("plaingz");
    let p = put(&d, "plain.csv.gz", b"a,b\n1,2\n");
    let m = run_err(&format!("x = read_all_text(\"{p}\")"));
    assert!(m.contains("not a compressed stream"), "{m}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn tar_gz_is_an_archive_and_the_text_readers_say_so() {
    let d = scratch("targz_read");
    let arc = q(&d.join("a.tar.gz"));
    let m = run_err(&format!("archive(\"{arc}\", data={})\nx = read_all_text(\"{arc}\")", dict_src(&[("a.txt", "\"hi\"")])));
    assert!(m.contains("ARCHIVE") && m.contains("read_entry"), "{m}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn zip_member_paths_read_like_files() {
    let d = scratch("zippath");
    let arc = q(&d.join("z.zip"));
    let data = dict_src(&[("in/data.csv", "\"a,b\\n5,6\\n\""), ("readme.txt", "\"hi\"")]);
    let it = run(&format!(
        "archive(\"{arc}\", data={data})\nt = read_csv(\"zip://{arc}!/in/data.csv\")\nv = t.a[0]\ns = read_all_text(\"zip://{arc}!/readme.txt\")"
    ));
    assert_eq!(num(&it, "v"), 5.0);
    assert_eq!(text(&it, "s"), "hi");
    let m = run_err(&format!("x = read_all_text(\"zip://{arc}\")"));
    assert!(m.contains("!/"), "{m}");
    let m = run_err(&format!("x = read_all_text(\"zip://{arc}!/missing.txt\")"));
    assert!(m.contains("no member named"), "{m}");
    let _ = std::fs::remove_dir_all(&d);
}

#[cfg(windows)]
#[test]
fn git_bash_style_paths_work_for_every_verb() {
    let d = scratch("gitbash");
    let norm = q(&d); // C:/Users/...
    let drive = norm.chars().next().unwrap().to_ascii_lowercase();
    let gb = format!("/{drive}{}", &norm[2..]);
    let it = run(&format!(
        "archive(\"{gb}/g.zip\", data={})\nt = list_archive(\"{gb}/g.zip\")\nextract(\"{gb}/g.zip\", \"{gb}/out\")\ns = read_all_text(\"{gb}/out/a.txt\")\nz = read_entry(\"{gb}/g.zip\", \"a.txt\", as=\"text\")\nc = read_all_text(\"zip://{gb}/g.zip!/a.txt\")",
        dict_src(&[("a.txt", "\"gitbash\"")])
    ));
    assert_eq!(text(&it, "s"), "gitbash");
    assert_eq!(text(&it, "z"), "gitbash");
    assert_eq!(text(&it, "c"), "gitbash");
    assert!(d.join("out").join("a.txt").exists());
    let _ = std::fs::remove_dir_all(&d);
}

// ---------------------------------------------------------------- zip-slip

fn assert_refused(archive: &str, why: &str) {
    let d = std::path::Path::new(archive).parent().unwrap().to_path_buf();
    let out = q(&d.join("dest"));
    let m = run_err(&format!("extract(\"{archive}\", \"{out}\")"));
    assert!(m.contains(why), "expected `{why}` in: {m}");
    assert!(m.contains("no option to override"), "{m}");
    assert!(m.contains("Nothing was extracted"), "{m}");
    assert!(!d.join("dest").join("ok.txt").exists(), "an earlier good member must not be unpacked from a hostile archive");
    assert!(!d.join("evil.txt").exists());
}

#[test]
fn zip_slip_dotdot_is_refused() {
    let d = scratch("slip1");
    let z = slip_zip(&d, b"../evil.txt");
    assert_refused(&z, "`..`");
    let z2 = put(&d, "deep.zip", &zip_raw(&[zent(b"a/b/../../../evil.txt", b"x")]));
    assert_refused(&z2, "`..`");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn zip_slip_absolute_path_is_refused() {
    let d = scratch("slip2");
    let z = slip_zip(&d, b"/etc/evil.txt");
    assert_refused(&z, "absolute path");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn zip_slip_drive_letter_is_refused() {
    let d = scratch("slip3");
    let z = slip_zip(&d, b"C:/Windows/evil.txt");
    assert_refused(&z, "drive letter");
    let z = put(&d, "d2.zip", &zip_raw(&[zent(b"C:evil.txt", b"x")]));
    assert_refused(&z, "drive letter");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn zip_slip_unc_path_is_refused() {
    let d = scratch("slip4");
    let z = slip_zip(&d, b"//server/share/evil.txt");
    assert_refused(&z, "UNC");
    let z = put(&d, "u2.zip", &zip_raw(&[zent(b"\\\\server\\share\\evil.txt", b"x")]));
    assert_refused(&z, "UNC");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn zip_slip_backslash_variants_are_refused() {
    let d = scratch("slip5");
    let z = slip_zip(&d, b"..\\evil.txt");
    assert_refused(&z, "`..`");
    let z = put(&d, "b2.zip", &zip_raw(&[zent(b"sub\\..\\..\\evil.txt", b"x")]));
    assert_refused(&z, "`..`");
    let z = put(&d, "b3.zip", &zip_raw(&[zent(b"\\evil.txt", b"x")]));
    assert_refused(&z, "absolute path");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn zip_slip_in_a_tar_is_refused_too() {
    let d = scratch("slip6");
    let t = put(&d, "s.tar", &tar_raw(&[(b"ok.txt", b'0', b"fine", b""), (b"../evil.txt", b'0', b"evil", b"")]));
    assert_refused(&t, "`..`");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_filter_cannot_rescue_a_hostile_archive() {
    let d = scratch("slip7");
    let z = slip_zip(&d, b"../evil.txt");
    let out = q(&d.join("dest"));
    let m = run_err(&format!("extract(\"{z}\", \"{out}\", filter=\"ok.txt\")"));
    assert!(m.contains("`..`"), "{m}");
    let _ = std::fs::remove_dir_all(&d);
}

// ---------------------------------------------------------------- bombs

fn deflate_zeros(n: usize) -> Vec<u8> {
    use std::io::Write;
    let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
    let chunk = vec![0u8; 1 << 16];
    let mut left = n;
    while left > 0 {
        let k = left.min(chunk.len());
        e.write_all(&chunk[..k]).unwrap();
        left -= k;
    }
    e.finish().unwrap()
}

#[test]
fn a_ratio_bomb_is_aborted_mid_stream_and_the_partial_file_removed() {
    let d = scratch("ratio");
    let n = 8 << 20;
    let packed = deflate_zeros(n);
    let crc = crc32(&vec![0u8; n]);
    let mut ent = zent(b"big.bin", &packed);
    ent.method = 8;
    ent.crc = crc;
    ent.usize_ = n as u32;
    let z = put(&d, "bomb.zip", &zip_raw(&[ent]));
    let out = q(&d.join("dest"));
    let m = run_err(&format!("extract(\"{z}\", \"{out}\", max_ratio=100)"));
    assert!(m.contains("big.bin") && m.contains("max_ratio = 100") && m.contains("mid-stream"), "{m}");
    assert!(!d.join("dest").join("big.bin").exists(), "partial output must be removed");
    // The same archive unpacks when the guard is not asked for.
    let it = run(&format!("r = extract(\"{z}\", \"{out}\")\ns = r.size[0]"));
    assert_eq!(num(&it, "s"), n as f64);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn declared_total_over_the_limit_is_refused_before_anything_is_written() {
    let d = scratch("declared");
    let a = vec![7u8; 400_000];
    let z = put(&d, "d.zip", &zip_raw(&[zent(b"a.bin", &a), zent(b"b.bin", &a), zent(b"c.bin", &a)]));
    let out = q(&d.join("dest"));
    let m = run_err(&format!("extract(\"{z}\", \"{out}\", max_uncompressed_bytes=1000000)"));
    assert!(m.contains("1,200,000") && m.contains("1,000,000") && m.contains("max_uncompressed_bytes="), "{m}");
    assert!(!d.join("dest").join("a.bin").exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_gzip_bomb_stops_mid_stream_by_cumulative_count() {
    let d = scratch("gzbomb");
    use std::io::Write;
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    let chunk = vec![0u8; 1 << 16];
    for _ in 0..400 {
        e.write_all(&chunk).unwrap();
    }
    let gz = put(&d, "bomb.gz", &e.finish().unwrap());
    let m = run_err(&format!("x = gunzip(file=\"{gz}\", out=\"{}/o.bin\", max_uncompressed_bytes=1000000)", q(&d)));
    assert!(m.contains("max_uncompressed_bytes") && m.contains("mid-stream"), "{m}");
    assert!(!d.join("o.bin").exists());
    // and through a tar.gz extraction (limit trips while the stream is read)
    let tar = tar_raw(&[(b"zeros.bin", b'0', &vec![0u8; 3_000_000], b"")]);
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    e.write_all(&tar).unwrap();
    let tgz = put(&d, "b.tar.gz", &e.finish().unwrap());
    let out = q(&d.join("dest"));
    let m = run_err(&format!("extract(\"{tgz}\", \"{out}\", max_uncompressed_bytes=1000000)"));
    assert!(m.contains("max_uncompressed_bytes") && m.contains("mid-stream"), "{m}");
    assert!(!d.join("dest").join("zeros.bin").exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn too_many_members_is_refused_with_the_count() {
    let d = scratch("members");
    let z = put(&d, "m.zip", &zip_raw(&[zent(b"a", b"1"), zent(b"b", b"2"), zent(b"c", b"3")]));
    let m = run_err(&format!("t = list_archive(\"{z}\", max_members=2)"));
    assert!(m.contains("holds 3 members") && m.contains("max_members = 2"), "{m}");
    let _ = std::fs::remove_dir_all(&d);
}

// ---------------------------------------------------------------- bad archives

#[test]
fn duplicate_paths_are_a_hard_error() {
    let d = scratch("dups");
    let t = put(&d, "d.tar", &tar_raw(&[(b"README.md", b'0', b"one", b""), (b"./README.md", b'0', b"two", b"")]));
    let out = q(&d.join("dest"));
    let m = run_err(&format!("extract(\"{t}\", \"{out}\")"));
    assert!(m.contains("both unpack to \"README.md\"") && m.contains("Nothing was extracted"), "{m}");
    let z = put(&d, "d.zip", &zip_raw(&[zent(b"a", b"1"), zent(b"./a", b"2")]));
    let m = run_err(&format!("extract(\"{z}\", \"{out}\")"));
    assert!(m.contains("both unpack to \"a\""), "{m}");
    assert!(!d.join("dest").join("a").exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_crc_mismatch_is_an_error_naming_the_member_and_nothing_is_kept() {
    let d = scratch("crc");
    let mut e = zent(b"bad.txt", b"hello");
    e.crc ^= 0xDEAD_BEEF;
    let z = put(&d, "c.zip", &zip_raw(&[e]));
    let out = q(&d.join("dest"));
    let m = run_err(&format!("extract(\"{z}\", \"{out}\")"));
    assert!(m.contains("bad.txt") && m.contains("checksum mismatch"), "{m}");
    assert!(!d.join("dest").join("bad.txt").exists(), "a member that fails its CRC must not stay on disk");
    let m = run_err(&format!("x = read_entry(\"{z}\", \"bad.txt\")"));
    assert!(m.contains("checksum mismatch"), "{m}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_truncated_zip_is_caught_at_open() {
    let d = scratch("trunc_zip");
    let full = zip_raw(&[zent(b"a.txt", &vec![1u8; 5000]), zent(b"b.txt", b"two")]);
    let z = put(&d, "t.zip", &full[..full.len() - 40]);
    let m = run_err(&format!("t = list_archive(\"{z}\")"));
    assert!(m.contains("truncated or damaged") && m.contains("END of the file"), "{m}");
    let m = run_err(&format!("extract(\"{z}\", \"{}/dest\")", q(&d)));
    assert!(m.contains("truncated or damaged"), "{m}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_truncated_tar_gz_and_tar_are_errors_before_anything_is_written() {
    let d = scratch("trunc_tar");
    let tar = tar_raw(&[(b"a.bin", b'0', &vec![9u8; 100_000], b""), (b"b.txt", b'0', b"tail", b"")]);
    // plain tar cut in the middle of the first member's data
    let t = put(&d, "t.tar", &tar[..30_000]);
    let out = q(&d.join("dest"));
    let m = run_err(&format!("extract(\"{t}\", \"{out}\")"));
    assert!(m.contains("truncated"), "{m}");
    assert!(!d.join("dest").join("a.bin").exists());
    // gzip cut short
    use std::io::Write;
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    let noise: Vec<u8> = (0..200_000u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
    let big = tar_raw(&[(b"n.bin", b'0', &noise, b"")]);
    e.write_all(&big).unwrap();
    let gz = e.finish().unwrap();
    let g = put(&d, "t.tar.gz", &gz[..gz.len() / 2]);
    let m = run_err(&format!("extract(\"{g}\", \"{out}\")"));
    assert!(m.contains("truncated"), "{m}");
    assert!(!d.join("dest").join("n.bin").exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_truncated_7z_is_caught_at_open() {
    let d = scratch("trunc_7z");
    let arc = q(&d.join("t.7z"));
    run(&format!("archive(\"{arc}\", data={})", dict_src(&[("a.txt", "\"hello hello hello\" * 1000")])));
    let full = std::fs::read(d.join("t.7z")).unwrap();
    let cut = put(&d, "cut.7z", &full[..full.len() - 20]);
    let m = run_err(&format!("t = list_archive(\"{cut}\")"));
    assert!(m.contains("truncated"), "{m}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn an_empty_file_is_not_an_archive() {
    let d = scratch("empty");
    let p = put(&d, "e.zip", b"");
    let m = run_err(&format!("t = list_archive(\"{p}\")"));
    assert!(m.contains("empty (0 bytes)"), "{m}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn encrypted_without_a_password_and_with_a_wrong_one_are_different_errors() {
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    let d = scratch("crypt");
    std::fs::write(d.join("zc.zip"), zipcrypto_zip(b"s.txt", b"top secret text, repeated repeated repeated", b"secret")).unwrap();
    {
        let f = std::fs::File::create(d.join("aes.zip")).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let opts = SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .with_aes_encryption(zip::AesMode::Aes256, "secret");
        z.start_file("s.txt", opts).unwrap();
        z.write_all(b"top secret text, repeated repeated repeated").unwrap();
        z.finish().unwrap();
    }
    for name in ["zc.zip", "aes.zip"] {
        let p = q(&d.join(name));
        let out = q(&d.join(format!("dest_{name}")));
        let m = run_err(&format!("extract(\"{p}\", \"{out}\")"));
        assert!(m.contains("s.txt") && m.contains("encrypted and no password was given"), "{name}: {m}");
        let m = run_err(&format!("extract(\"{p}\", \"{out}\", password=\"wrong\")"));
        assert!(m.contains("password is wrong") || m.contains("did not verify"), "{name}: {m}");
        assert!(!m.contains("no password was given"), "{name}: {m}");
        let it = run(&format!("s = read_entry(\"{p}\", \"s.txt\", as=\"text\", password=\"secret\")"));
        assert!(text(&it, "s").starts_with("top secret"), "{name}");
        // the listing never needs the password and says what is encrypted
        let it = run(&format!("t = list_archive(\"{p}\")"));
        assert_eq!(numcol(&it, "t", "encrypted"), vec![1.0], "{name}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn an_unsupported_zip_method_lists_the_supported_ones_and_never_passes_data_through() {
    let d = scratch("method");
    let mut e = zent(b"b.txt", b"BZh9-not-really-bzip2");
    e.method = 12; // bzip2 inside zip: not in this build
    let z = put(&d, "m.zip", &zip_raw(&[e]));
    let out = q(&d.join("dest"));
    let m = run_err(&format!("extract(\"{z}\", \"{out}\")"));
    assert!(m.contains("b.txt") && m.contains("supported: stored, deflate"), "{m}");
    assert!(!d.join("dest").join("b.txt").exists(), "raw bytes must not be written out as if decoded");
    let it = run(&format!("t = list_archive(\"{z}\")"));
    assert_eq!(col(&it, "t", "name"), vec!["b.txt"]);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn tar_devices_and_fifos_are_never_materialized() {
    let d = scratch("special");
    let t = put(
        &d,
        "s.tar",
        &tar_raw(&[
            (b"ok.txt", b'0', b"fine", b""),
            (b"dev/null", b'3', b"", b""),
            (b"dev/sda", b'4', b"", b""),
            (b"pipe", b'6', b"", b""),
        ]),
    );
    let out = q(&d.join("dest"));
    let it = run(&format!("r = extract(\"{t}\", \"{out}\")"));
    let st = col(&it, "r", "status");
    let mem = col(&it, "r", "member");
    for (m, s) in mem.iter().zip(st.iter()) {
        if m == "ok.txt" {
            assert_eq!(s, "extracted");
        } else {
            assert_eq!(s, "skipped", "{m}");
        }
    }
    assert!(d.join("dest").join("ok.txt").exists());
    assert!(!d.join("dest").join("dev").join("null").exists());
    assert!(!d.join("dest").join("pipe").exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn symlinks_are_skipped_by_default_and_escapes_are_skipped_with_a_warning() {
    let d = scratch("links");
    let t = put(
        &d,
        "l.tar",
        &tar_raw(&[
            (b"real.txt", b'0', b"data", b""),
            (b"inside", b'2', b"", b"real.txt"),
            (b"escape", b'2', b"", b"../../etc/passwd"),
        ]),
    );
    let out = q(&d.join("dest"));
    let it = run(&format!("r = extract(\"{t}\", \"{out}\")"));
    let mem = col(&it, "r", "member");
    let st = col(&it, "r", "status");
    for (m, s) in mem.iter().zip(st.iter()) {
        if m != "real.txt" {
            assert_eq!(s, "skipped", "{m}");
        }
    }
    assert!(!d.join("dest").join("escape").exists());
    let out2 = q(&d.join("dest2"));
    let it = run(&format!("r = extract(\"{t}\", \"{out2}\", allow_symlinks=true)"));
    let mem = col(&it, "r", "member");
    let st = col(&it, "r", "status");
    let escape = mem.iter().position(|m| m == "escape").unwrap();
    assert_eq!(st[escape], "skipped");
    assert!(it.out.contains("points outside the destination"), "warning expected, got: {}", it.out);
    assert!(std::fs::symlink_metadata(d.join("dest2").join("escape")).is_err());
    let _ = std::fs::remove_dir_all(&d);
}

// ---------------------------------------------------------------- overwrite, filters, dry run

#[test]
fn nothing_is_overwritten_silently() {
    let d = scratch("overwrite");
    let arc = q(&d.join("o.zip"));
    let out = q(&d.join("dest"));
    let data = dict_src(&[("a.txt", "\"new\"")]);
    run(&format!("archive(\"{arc}\", data={data})"));
    std::fs::create_dir_all(d.join("dest")).unwrap();
    std::fs::write(d.join("dest").join("a.txt"), "mine").unwrap();
    let it = run(&format!("r = extract(\"{arc}\", \"{out}\")"));
    assert_eq!(col(&it, "r", "status"), vec!["skipped"]);
    assert!(col(&it, "r", "reason")[0].contains("overwrite=false"));
    assert_eq!(std::fs::read_to_string(d.join("dest").join("a.txt")).unwrap(), "mine");
    let it = run(&format!("r = extract(\"{arc}\", \"{out}\", overwrite=true)"));
    assert_eq!(col(&it, "r", "status"), vec!["extracted"]);
    assert_eq!(std::fs::read_to_string(d.join("dest").join("a.txt")).unwrap(), "new");
    // creating over an existing archive is refused too
    let m = run_err(&format!("archive(\"{arc}\", data={data})"));
    assert!(m.contains("already exists") && m.contains("overwrite=true"), "{m}");
    run(&format!("archive(\"{arc}\", data={data}, overwrite=true)"));
    let _ = std::fs::remove_dir_all(&d);
}

fn three_file_zip(d: &Path) -> String {
    let arc = q(&d.join("f.zip"));
    let data = dict_src(&[("a.csv", "\"1\""), ("b.txt", "\"2\""), ("sub/c.csv", "\"3\"")]);
    run(&format!("archive(\"{arc}\", data={data})"));
    arc
}

#[test]
fn filter_by_name_pattern_list_and_only() {
    let d = scratch("filter");
    let arc = three_file_zip(&d);
    let o1 = q(&d.join("o1"));
    let it = run(&format!("r = extract(\"{arc}\", \"{o1}\", filter=\"*.csv\")"));
    assert_eq!(col(&it, "r", "member"), vec!["a.csv", "sub/c.csv"]);
    let o2 = q(&d.join("o2"));
    let it = run(&format!("r = extract(\"{arc}\", \"{o2}\", only=[\"b.txt\", \"sub/*\"])"));
    assert_eq!(col(&it, "r", "member"), vec!["b.txt", "sub/c.csv"]);
    let o3 = q(&d.join("o3"));
    let it = run(&format!("r = extract(\"{arc}\", \"{o3}\", filter=\"*.csv\", only=\"sub/c.csv\")"));
    assert_eq!(col(&it, "r", "member"), vec!["sub/c.csv"]);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn filter_as_a_function_value() {
    let d = scratch("filterfn");
    let arc = three_file_zip(&d);
    let o = q(&d.join("o"));
    let it = run(&format!(
        "keep = (name) := ends_with(name, \".txt\") or starts_with(name, \"sub/\")\nr = extract(\"{arc}\", \"{o}\", filter=keep)"
    ));
    assert_eq!(col(&it, "r", "member"), vec!["b.txt", "sub/c.csv"]);
    let m = run_err(&format!("r = extract(\"{arc}\", \"{o}x\", filter=(name) := 1)"));
    assert!(m.contains("must return true or false"), "{m}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn progress_callback_sees_every_member() {
    let d = scratch("progress");
    let arc = three_file_zip(&d);
    let o = q(&d.join("o"));
    let it = run(&format!(
        "log = (done, total, member, status) := print(\"{{done}}/{{total}} {{member}} {{status}}\")\nr = extract(\"{arc}\", \"{o}\", progress=log)"
    ));
    assert!(it.out.contains("1/3 a.csv extracted") && it.out.contains("3/3 sub/c.csv extracted"), "{}", it.out);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn dry_run_writes_nothing_and_reports_the_plan() {
    let d = scratch("dry");
    let arc = three_file_zip(&d);
    let o = q(&d.join("o"));
    let it = run(&format!("r = extract(\"{arc}\", \"{o}\", dry_run=true)"));
    assert_eq!(col(&it, "r", "status"), vec!["would extract"; 3]);
    assert!(!d.join("o").exists(), "dry_run must not even create the destination");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn extract_needs_a_destination() {
    let d = scratch("nodest");
    let arc = three_file_zip(&d);
    let m = run_err(&format!("extract(\"{arc}\")"));
    assert!(m.contains("say where to unpack") && m.contains("never unpacks into the current folder"), "{m}");
    let _ = std::fs::remove_dir_all(&d);
}

// ---------------------------------------------------------------- creating

#[test]
fn in_memory_members_text_and_bytes() {
    let d = scratch("mem");
    let arc = q(&d.join("m.tar"));
    let data = dict_src(&[("a.txt", "\"hi\""), ("d/b.bin", "[1, 2, 3, 255]")]);
    let it = run(&format!(
        "t = archive(\"{arc}\", data={data})\nb = read_entry(\"{arc}\", \"d/b.bin\")\nn = len(b)\nlast = b[3]"
    ));
    assert_eq!(num(&it, "n"), 4.0);
    assert_eq!(num(&it, "last"), 255.0);
    assert_eq!(col(&it, "t", "status"), vec!["added", "added"]);
    let m = run_err(&format!("archive(\"{}/x.tar\", data={})", q(&d), dict_src(&[("../up.txt", "\"x\"")])));
    assert!(m.contains("not allowed") && m.contains("`..`"), "{m}");
    let m = run_err(&format!("archive(\"{}/y.tar\", data={})", q(&d), dict_src(&[("a", "[1, 300]")])));
    assert!(m.contains("0-255") || m.contains("0..255"), "{m}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn creating_picks_the_format_from_the_name_or_format_option() {
    let d = scratch("pick");
    let data = dict_src(&[("a.txt", "\"x\"")]);
    let m = run_err(&format!("archive(\"{}/noext\", data={data})", q(&d)));
    assert!(m.contains("cannot tell what to create"), "{m}");
    let it = run(&format!("archive(\"{}/noext\", data={data}, format=\"zip\")\nt = list_archive(\"{}/noext\")", q(&d), q(&d)));
    assert_eq!(col(&it, "t", "name"), vec!["a.txt"]);
    let m = run_err(&format!("archive(\"{}/q.zip\", data={data}, format=\"rar\")", q(&d)));
    assert!(m.contains("not one I know") && m.contains("7z"), "{m}");
    let m = run_err(&format!("archive(\"{}/w.gz\", data={})", q(&d), dict_src(&[("a", "\"1\""), ("b", "\"2\"")])));
    assert!(m.contains("exactly one file"), "{m}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn append_entry_to_zip_and_compressed_tar_skips_duplicates() {
    let d = scratch("append");
    for ext in ["zip", "tar.gz"] {
        let arc = q(&d.join(format!("a.{ext}")));
        let it = run(&format!(
            "archive(\"{arc}\", data={})\nr = append_entry(\"{arc}\", data={})\nt = list_archive(\"{arc}\")",
            dict_src(&[("one.txt", "\"1\"")]),
            dict_src(&[("two.txt", "\"2\""), ("one.txt", "\"SHADOW\"")])
        ));
        let mem = col(&it, "r", "member");
        let st = col(&it, "r", "status");
        let one = mem.iter().position(|m| m == "one.txt").unwrap();
        assert_eq!(st[one], "skipped", "{ext}");
        let two = mem.iter().position(|m| m == "two.txt").unwrap();
        assert_eq!(st[two], "added", "{ext}");
        assert_eq!(col(&it, "t", "name"), vec!["one.txt", "two.txt"], "{ext}");
        let it = run(&format!("s = read_entry(\"{arc}\", \"one.txt\", as=\"text\")"));
        assert_eq!(text(&it, "s"), "1", "{ext}: the existing member must not be replaced silently");
        let it = run(&format!(
            "r = append_entry(\"{arc}\", data={}, overwrite=true)\ns = read_entry(\"{arc}\", \"one.txt\", as=\"text\")\nn = len(list_archive(\"{arc}\").name)",
            dict_src(&[("one.txt", "\"REPLACED\"")])
        ));
        assert_eq!(text(&it, "s"), "REPLACED", "{ext}");
        assert_eq!(num(&it, "n"), 2.0, "{ext}");
    }
    let arc7 = q(&d.join("a.7z"));
    let m = run_err(&format!(
        "archive(\"{arc7}\", data={})\nappend_entry(\"{arc7}\", data={})",
        dict_src(&[("one.txt", "\"1\"")]),
        dict_src(&[("two.txt", "\"2\"")])
    ));
    assert!(m.contains("7z cannot be appended"), "{m}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn archive_stores_folders_with_base_and_never_includes_the_archive_itself() {
    let d = scratch("base");
    let src = d.join("proj");
    std::fs::create_dir_all(src.join("data")).unwrap();
    std::fs::write(src.join("data").join("x.txt"), "x").unwrap();
    std::fs::write(src.join("top.txt"), "t").unwrap();
    let s = q(&src);
    let arc = q(&src.join("self.zip")); // inside the folder being archived
    let it = run(&format!("archive(\"{arc}\", \"{s}\", base=\"{s}\")\nt = list_archive(\"{arc}\")"));
    let names = col(&it, "t", "name");
    assert!(names.contains(&"data/x.txt".to_string()) && names.contains(&"top.txt".to_string()), "{names:?}");
    assert!(!names.iter().any(|n| n.contains("self.zip")), "{names:?}");
    let _ = std::fs::remove_dir_all(&d);
}

// ---------------------------------------------------------------- verify, defaults, options

#[test]
fn verify_archive_reports_each_member() {
    let d = scratch("verify");
    let good = put(&d, "g.zip", &zip_raw(&[zent(b"a", b"alpha"), zent(b"b", b"beta")]));
    let it = run(&format!("v = verify_archive(\"{good}\")"));
    assert_eq!(col(&it, "v", "status"), vec!["ok", "ok"]);
    let mut bad = zent(b"b", b"beta");
    bad.crc = 1;
    let z = put(&d, "b.zip", &zip_raw(&[zent(b"a", b"alpha"), bad]));
    let it = run(&format!("v = verify_archive(\"{z}\")"));
    assert_eq!(col(&it, "v", "status"), vec!["ok", "failed"]);
    assert!(col(&it, "v", "detail")[1].contains("checksum mismatch"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn archive_defaults_change_one_default_and_reset_clears_it() {
    let d = scratch("defaults");
    let arc = q(&d.join("a.zip"));
    let out = q(&d.join("o"));
    let data = dict_src(&[("a.txt", "\"x\"")]);
    // default: overwrite=false skips
    let it = run(&format!(
        "archive(\"{arc}\", data={data})\nextract(\"{arc}\", \"{out}\")\nr1 = extract(\"{arc}\", \"{out}\")\n\
         archive_defaults(overwrite=true)\nr2 = extract(\"{arc}\", \"{out}\")\n\
         d = archive_defaults(reset=true)\nr3 = extract(\"{arc}\", \"{out}\")"
    ));
    assert_eq!(col(&it, "r1", "status"), vec!["skipped"]);
    assert_eq!(col(&it, "r2", "status"), vec!["extracted"]);
    assert_eq!(col(&it, "r3", "status"), vec!["skipped"]);
    // another script is not affected by the first one
    let it = run("d = archive_defaults()\nl = d.max_uncompressed_bytes");
    assert_eq!(num(&it, "l"), (1u64 << 30) as f64);
    let m = run_err("archive_defaults(1)");
    assert!(m.contains("named options only"), "{m}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn unknown_options_are_errors_not_ignored() {
    let d = scratch("kwargs");
    let arc = three_file_zip(&d);
    let m = run_err(&format!("t = list_archive(\"{arc}\", colour=\"red\")"));
    assert!(m.contains("colour"), "{m}");
    let m = run_err(&format!("extract(\"{arc}\", \"{}/o\", overwrite=\"yes\")", q(&d)));
    assert!(m.contains("overwrite= expects true or false"), "{m}");
    let m = run_err(&format!("extract(\"{arc}\", \"{}/o\", verify_checksum=false)", q(&d)));
    assert!(m.contains("always verified"), "{m}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn preserve_times_sets_the_modified_time_from_the_archive() {
    let d = scratch("times");
    // 2001-09-09 01:46:40 UTC in the tar header
    let mut tar = tar_raw(&[(b"t.txt", b'0', b"x", b"")]);
    let mtime = format!("{:011o}\0", 1_000_000_000u64);
    tar[136..148].copy_from_slice(mtime.as_bytes());
    tar[148..156].copy_from_slice(b"        ");
    let sum: u32 = tar[..512].iter().map(|&b| b as u32).sum();
    tar[148..156].copy_from_slice(format!("{:06o}\0 ", sum).as_bytes());
    let t = put(&d, "t.tar", &tar);
    let out = q(&d.join("o"));
    run(&format!("extract(\"{t}\", \"{out}\", preserve_times=true)"));
    let m = std::fs::metadata(d.join("o").join("t.txt")).unwrap().modified().unwrap();
    let secs = m.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    assert_eq!(secs, 1_000_000_000);
    let out2 = q(&d.join("o2"));
    run(&format!("extract(\"{t}\", \"{out2}\")"));
    let m2 = std::fs::metadata(d.join("o2").join("t.txt")).unwrap().modified().unwrap();
    assert!(m2.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() > 1_600_000_000, "default: the time of extraction");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn non_utf8_member_names_are_decoded_loudly_and_keep_their_raw_bytes() {
    let d = scratch("names");
    let z = put(&d, "n.zip", &zip_raw(&[zent(b"caf\x82.txt", b"x")])); // CP437 e-acute
    let it = run(&format!("t = list_archive(\"{z}\")"));
    assert!(it.out.contains("not UTF-8") && it.out.contains("CP437"), "{}", it.out);
    assert_eq!(col(&it, "t", "name"), vec!["caf\u{e9}.txt"]);
    assert_eq!(col(&it, "t", "raw_name"), vec!["636166822e747874"]);
    let m = run_err(&format!("t = list_archive(\"{z}\", encoding=\"utf-8\")"));
    assert!(m.contains("not valid UTF-8"), "{m}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_lying_extension_is_read_by_its_bytes_and_warned_about() {
    let d = scratch("lie_ext");
    let arc = q(&d.join("real.zip"));
    let it = run(&format!(
        "archive(\"{arc}\", data={})\ncopy_file(\"{arc}\", \"{}/fake.tar\")\nt = list_archive(\"{}/fake.tar\")",
        dict_src(&[("a.txt", "\"x\"")]),
        q(&d),
        q(&d)
    ));
    assert_eq!(col(&it, "t", "name"), vec!["a.txt"]);
    assert!(it.out.contains("named like tar") && it.out.contains("bytes are zip"), "{}", it.out);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_sandbox_refuses_writers_but_not_readers() {
    let d = scratch("sandbox");
    let arc = three_file_zip(&d);
    let mut it = Interp::new();
    it.set_sandboxed(true);
    let e = it.run(&format!("extract(\"{arc}\", \"{}/o\")", q(&d))).unwrap_err();
    assert!(e.msg.contains("sandbox"), "{}", e.msg);
    let e = it.run(&format!("archive(\"{}/n.zip\", data={})", q(&d), dict_src(&[("a", "\"1\"")]))).unwrap_err();
    assert!(e.msg.contains("sandbox"), "{}", e.msg);
    let e = it.run("x = gzip(file=\"nofile\", out=\"nofile.gz\")").unwrap_err();
    assert!(e.msg.contains("sandbox") || e.msg.contains("could not read"), "{}", e.msg);
    it.run(&format!("t = list_archive(\"{arc}\")\ns = read_entry(\"{arc}\", \"a.csv\", as=\"text\")")).unwrap();
    let _ = std::fs::remove_dir_all(&d);
}

// ---------------------------------------------------------------- interop with real tools

fn tool(name: &str) -> Option<PathBuf> {
    match std::process::Command::new(name).arg("--version").output() {
        Ok(_) => Some(PathBuf::from(name)),
        Err(_) => None,
    }
}

fn is_bsdtar(t: &std::path::Path) -> bool {
    std::process::Command::new(t)
        .arg("--version")
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("bsdtar"))
}

fn sevenz() -> Option<PathBuf> {
    for c in ["C:/Program Files/7-Zip/7z.exe", "/usr/bin/7z", "/usr/bin/7za", "7z"] {
        if std::process::Command::new(c).arg("i").output().is_ok() {
            return Some(PathBuf::from(c));
        }
    }
    None
}

#[test]
fn archives_written_by_qu_are_readable_by_tar_and_7z() {
    let d = scratch("interop_out");
    let src = d.join("in");
    std::fs::create_dir_all(src.join("sub")).unwrap();
    std::fs::write(src.join("a.txt"), "alpha").unwrap();
    std::fs::write(src.join("sub").join("b.txt"), "beta").unwrap();
    let s = q(&src);
    let mut checked = Vec::new();
    for ext in ["zip", "tar", "tar.gz", "tar.bz2", "tar.xz"] {
        let arc = d.join(format!("o.{ext}"));
        run(&format!("archive(\"{}\", \"{s}\")", q(&arc)));
        // Only bsdtar (Windows, macOS) reads zip; GNU tar does not.
        if let Some(t) = tool("tar").filter(|t| ext != "zip" || is_bsdtar(t)) {
            let out = std::process::Command::new(&t).arg("-tf").arg(&arc).output().unwrap();
            let listing = String::from_utf8_lossy(&out.stdout).replace('\\', "/");
            assert!(out.status.success(), "tar -tf o.{ext} failed: {}", String::from_utf8_lossy(&out.stderr));
            assert!(listing.contains("in/a.txt") && listing.contains("in/sub/b.txt"), "o.{ext}: {listing}");
            checked.push(format!("tar -tf o.{ext}"));
        }
    }
    if let Some(z) = sevenz() {
        for ext in ["7z", "zip", "tar.gz"] {
            let arc = d.join(format!("s.{ext}"));
            run(&format!("archive(\"{}\", \"{s}\")", q(&arc)));
            let out = std::process::Command::new(&z).arg("t").arg(&arc).output().unwrap();
            let text = String::from_utf8_lossy(&out.stdout);
            assert!(out.status.success() && text.contains("Everything is Ok"), "7z t s.{ext}: {text}");
            checked.push(format!("7z t s.{ext}"));
        }
    }
    eprintln!("interop (written by Qu, read by a real tool): {checked:?}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn files_written_by_real_tools_are_readable_by_qu() {
    let d = scratch("interop_in");
    let src = d.join("in");
    std::fs::create_dir_all(src.join("sub")).unwrap();
    std::fs::write(src.join("a.txt"), "alpha text\n".repeat(50)).unwrap();
    std::fs::write(src.join("sub").join("b.txt"), "beta").unwrap();
    let mut checked = Vec::new();
    if let Some(t) = tool("tar") {
        for (ext, flag) in [("tar", "-cf"), ("tar.gz", "-czf"), ("tar.bz2", "-cjf"), ("tar.xz", "-cJf")] {
            let arc = d.join(format!("t.{ext}"));
            let st = std::process::Command::new(&t).current_dir(&d).arg(flag).arg(&arc).arg("in").status().unwrap();
            if !st.success() {
                continue;
            }
            let it = run(&format!("t = list_archive(\"{}\")\nb = read_entry(\"{}\", \"in/sub/b.txt\", as=\"text\")", q(&arc), q(&arc)));
            assert!(col(&it, "t", "name").iter().any(|n| n.trim_end_matches('/') == "in/a.txt"), "{ext}: {:?}", col(&it, "t", "name"));
            assert_eq!(text(&it, "b"), "beta", "{ext}");
            checked.push(format!("tar {ext}"));
        }
    }
    if let Some(z) = sevenz() {
        for ext in ["7z", "zip"] {
            let arc = d.join(format!("z.{ext}"));
            let st = std::process::Command::new(&z).current_dir(&d).arg("a").arg(&arc).arg("in").output().unwrap();
            assert!(st.status.success());
            let out = q(&d.join(format!("x_{ext}")));
            let it = run(&format!(
                "t = list_archive(\"{}\")\nr = extract(\"{}\", \"{out}\")\nb = read_entry(\"{}\", \"in/sub/b.txt\", as=\"text\")\ntxt = read_all_text(\"{out}/in/a.txt\")",
                q(&arc),
                q(&arc),
                q(&arc)
            ));
            assert_eq!(text(&it, "b"), "beta", "{ext}");
            assert!(text(&it, "txt").starts_with("alpha text"), "{ext}");
            checked.push(format!("7-Zip {ext}"));
        }
    }
    let plain = d.join("plain.txt");
    std::fs::write(&plain, "single file text\n".repeat(100)).unwrap();
    for (name, suffix) in [("gzip", "gz"), ("bzip2", "bz2"), ("xz", "xz"), ("brotli", "br")] {
        if tool(name).is_none() {
            continue;
        }
        let ok = std::process::Command::new(name).args(["-k", "-f"]).arg(&plain).status().map(|s| s.success()).unwrap_or(false);
        if !ok {
            continue;
        }
        let f = q(&d.join(format!("plain.txt.{suffix}")));
        let it = run(&format!("s = read_all_text(\"{f}\")\ng = read_entry(\"{f}\", as=\"text\")"));
        assert!(text(&it, "s").starts_with("single file text"), "{name}");
        assert_eq!(text(&it, "s"), text(&it, "g"), "{name}");
        checked.push(name.to_string());
    }
    eprintln!("interop (written by a real tool, read by Qu): {checked:?}");
    assert!(!checked.is_empty(), "no real archiving tool was available, so nothing was verified");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn qu_compressed_single_files_are_readable_by_real_tools() {
    let d = scratch("interop_single");
    let p = put(&d, "s.txt", "qu wrote this\n".repeat(200).as_bytes());
    let mut checked = Vec::new();
    for (name, fmt, suffix) in [("gzip", "gzip", "gz"), ("bzip2", "bzip2", "bz2"), ("xz", "xz", "xz"), ("brotli", "brotli", "br")] {
        if tool(name).is_none() {
            continue;
        }
        let out = format!("{p}.{suffix}");
        run(&format!("compress_bytes(file=\"{p}\", format=\"{fmt}\", out=\"{out}\")"));
        let r = std::process::Command::new(name).arg("-dc").arg(&out).output().unwrap();
        assert!(r.status.success(), "{name} -dc: {}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(String::from_utf8_lossy(&r.stdout), "qu wrote this\n".repeat(200), "{name}");
        checked.push(name);
    }
    eprintln!("interop (single files written by Qu, decoded by): {checked:?}");
    let _ = std::fs::remove_dir_all(&d);
}
