//! The `qu` of another system, for `qu build --target`.
//!
//! A program made with `qu build` is a `qu` with a script behind it, so a
//! program for Linux needs nothing but the `qu` for Linux. Every release has
//! one for each system: it is loaded once from there, compared with the check
//! sum of the release, and kept in a folder of this user. `--qu` names one
//! that is there already.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

const RELEASES: &str = "https://github.com/kallelay/Qu/releases/download";
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// A system and its processor, as the head of a program says it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum System {
    /// The number of the processor in an ELF file.
    Linux(u16),
    /// The number of the processor in a PE file.
    Windows(u16),
}

struct Target {
    /// The first one is what the messages say.
    names: &'static [&'static str],
    /// The end of the archive's name in a release.
    archive: &'static str,
    system: System,
}

const TARGETS: &[Target] = &[
    Target { names: &["linux", "linux-x86_64", "linux-x64"], archive: "linux-x86_64.tar.gz", system: System::Linux(62) },
    Target { names: &["linux-arm64", "linux-aarch64"], archive: "linux-arm64.tar.gz", system: System::Linux(183) },
    Target { names: &["linux-static", "linux-x86_64-static"], archive: "linux-x86_64-static.tar.gz", system: System::Linux(62) },
    Target { names: &["windows", "windows-x86_64", "windows-x64"], archive: "windows-x86_64.zip", system: System::Windows(0x8664) },
    Target { names: &["windows-arm64", "windows-aarch64"], archive: "windows-arm64.zip", system: System::Windows(0xaa64) },
];

impl System {
    /// The system that `qu build` itself runs on.
    pub fn here() -> Option<System> {
        let arm = cfg!(target_arch = "aarch64");
        if !arm && !cfg!(target_arch = "x86_64") {
            None
        } else if cfg!(windows) {
            Some(System::Windows(if arm { 0xaa64 } else { 0x8664 }))
        } else if cfg!(target_os = "linux") {
            Some(System::Linux(if arm { 183 } else { 62 }))
        } else {
            None
        }
    }

    /// What the program `b` is made for.
    pub fn of(b: &[u8]) -> Option<System> {
        let word = |at: usize| Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?));
        if b.starts_with(b"\x7fELF\x02\x01") {
            return Some(System::Linux(word(18)?));
        }
        let sign = u32::from_le_bytes(b.get(0x3c..0x40)?.try_into().ok()?) as usize;
        (b.starts_with(b"MZ") && b.get(sign..sign.checked_add(4)?)? == b"PE\0\0").then(|| word(sign + 4).map(System::Windows))?
    }

    pub fn is_windows(self) -> bool {
        matches!(self, System::Windows(_))
    }
}

fn target(name: &str) -> Result<&'static Target, String> {
    let name = name.to_lowercase();
    if let Some(t) = TARGETS.iter().find(|t| t.names.contains(&name.as_str())) {
        return Ok(t);
    }
    if name.starts_with("mac") || name.contains("darwin") {
        return Err("--target: a program for macOS has to be made on a Mac, which signs it".into());
    }
    let known: Vec<&str> = TARGETS.iter().map(|t| t.names[0]).collect();
    Err(format!("--target: there is no system `{name}` -- it knows {}", known.join(", ")))
}

/// The `qu` that a program for `--target` begins with: from the file `--qu`
/// when there is one, else this one when it fits, else the one of the release.
pub fn qu_for(name: Option<&str>, file: Option<&str>) -> Result<Vec<u8>, String> {
    let wanted = name.map(target).transpose()?;
    if let Some(file) = file {
        let bytes = qu_in(Path::new(file)).map_err(|e| format!("--qu {file}: {e}"))?;
        return match (System::of(&bytes), wanted) {
            (None, _) => Err(format!("--qu {file}: this is no program for Windows or Linux")),
            (Some(is), Some(t)) if is != t.system => Err(format!("--qu {file}: this one is not for {}", t.names[0])),
            _ => Ok(bytes),
        };
    }
    // the static one is another program, also on a Linux of the same kind
    let own = wanted.is_none_or(|t| Some(t.system) == System::here() && !t.archive.contains("static"));
    if own {
        let exe = std::env::current_exe().map_err(|e| format!("cannot locate the running qu executable: {e}"))?;
        return std::fs::read(&exe).map_err(|e| format!("cannot read {}: {e}", exe.display()));
    }
    released(wanted.expect("no target means this system"))
}

/// The program itself, or the one in an archive of a release.
fn qu_in(file: &Path) -> Result<Vec<u8>, String> {
    let bytes = std::fs::read(file).map_err(|e| e.to_string())?;
    if System::of(&bytes).is_some() {
        return Ok(bytes);
    }
    let shown = file.display().to_string();
    let no_qu = |_| "this is neither a `qu` program nor the archive of a release with one in it (.zip or .tar.gz)".to_string();
    let mut archive = qu_archive::read::Archive::open(file, &shown, Default::default()).map_err(no_qu)?;
    let names: Vec<String> = archive.entries()?.into_iter().map(|e| e.name).collect();
    let qu = names.iter().find(|n| matches!(n.rsplit(['/', '\\']).next(), Some("qu" | "qu.exe")));
    let qu = qu.ok_or("there is no `qu` in it")?;
    archive.read_member(Some(qu)).map(|(_, bytes)| bytes)
}

fn released(t: &Target) -> Result<Vec<u8>, String> {
    let own = qu_interp::app_window::own_data_folder().ok_or("--target: the system names no folder of this user (LOCALAPPDATA or HOME) to keep the `qu` of the other system in")?;
    let folder: PathBuf = own.join("systems").join(VERSION);
    let kept = folder.join(format!("qu-{}", t.names[0]));
    if let Ok(bytes) = std::fs::read(&kept) {
        if System::of(&bytes) == Some(t.system) {
            return Ok(bytes);
        }
    }
    let name = format!("qu-{VERSION}-{}", t.archive);
    eprintln!("  getting {name} from github.com/kallelay/Qu, once for this version");
    let sums = load(&format!("{RELEASES}/v{VERSION}/SHA256SUMS")).map_err(|e| without_release(t, &e))?;
    let sums = String::from_utf8_lossy(&sums);
    let sum = sum_of(&sums, &name).ok_or_else(|| without_release(t, &format!("the release has no {name}")))?;
    let packed = load(&format!("{RELEASES}/v{VERSION}/{name}")).map_err(|e| without_release(t, &e))?;
    let is: String = qu_interp::bytes_ops::sha256_bytes(&packed).iter().map(|b| format!("{b:02x}")).collect();
    if !is.eq_ignore_ascii_case(sum) {
        return Err(format!("{name} came damaged: its check sum is not the one of the release. Try again"));
    }
    let failed = |e: std::io::Error| format!("cannot write to {}: {e}", folder.display());
    std::fs::create_dir_all(&folder).map_err(failed)?;
    let archive = folder.join(format!("{}-{name}", std::process::id()));
    std::fs::write(&archive, &packed).map_err(failed)?;
    let bytes = qu_in(&archive);
    let _ = std::fs::remove_file(&archive);
    let bytes = bytes?;
    if System::of(&bytes) != Some(t.system) {
        return Err(format!("the `qu` in {name} is not for {}", t.names[0]));
    }
    // kept for the next time; without it that one loads it again
    let half = folder.join(format!("{}.half", std::process::id()));
    let _ = std::fs::write(&half, &bytes).and_then(|_| std::fs::rename(&half, &kept));
    Ok(bytes)
}

fn without_release(t: &Target, why: &str) -> String {
    format!("cannot get qu {VERSION} for {}: {why}. One that is on this computer is used with `--qu <file>`", t.names[0])
}

/// The line of `name` in a list of `sha256sum`.
fn sum_of<'a>(list: &'a str, name: &str) -> Option<&'a str> {
    list.lines().find_map(|l| {
        let (sum, file) = l.split_once(char::is_whitespace)?;
        (file.trim_start().trim_start_matches('*') == name && sum.len() == 64).then_some(sum)
    })
}

fn load(url: &str) -> Result<Vec<u8>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_recv_response(Some(Duration::from_secs(60)))
        .http_status_as_error(false)
        .build()
        .into();
    let answer = agent.get(url).call().map_err(|e| format!("{url}: {e}"))?;
    if !answer.status().is_success() {
        return Err(format!("{url} answered {}", answer.status()));
    }
    let mut body = Vec::new();
    answer.into_body().into_reader().take(500_000_000).read_to_end(&mut body).map_err(|e| format!("{url}: {e}"))?;
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_says_which_system_it_is_for() {
        let own = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        assert_eq!(System::of(&own), System::here());
        let mut elf = b"\x7fELF\x02\x01\x01".to_vec();
        elf.resize(18, 0);
        elf.extend_from_slice(&[183, 0]);
        assert_eq!(System::of(&elf), Some(System::Linux(183)));
        for b in [&b""[..], b"MZ", b"\x7fELF\x01\x01", b"#!/bin/sh"] {
            assert_eq!(System::of(b), None);
        }
    }

    #[test]
    fn names_of_systems() {
        assert_eq!(target("Linux").unwrap().archive, "linux-x86_64.tar.gz");
        assert_eq!(target("windows-x64").unwrap().names[0], "windows");
        assert!(target("macos").err().unwrap().contains("on a Mac"));
        assert!(target("amiga").err().unwrap().contains("linux-static"));
    }

    #[test]
    fn the_sum_belongs_to_the_whole_name() {
        let a = "a".repeat(64);
        let b = "b".repeat(64);
        let list = format!("{a}  qu-1-linux.tar.gz.sig\n{b} *qu-1-linux.tar.gz\nshort  x\n");
        assert_eq!(sum_of(&list, "qu-1-linux.tar.gz"), Some(b.as_str()));
        assert_eq!(sum_of(&list, "linux.tar.gz"), None);
        assert_eq!(sum_of(&list, "x"), None);
    }
}
