//! `qu build` with files (v0.4.53): the page of `open_app`, the files of
//! `program_file`, `--with`, the icon. Every program is started from a folder
//! that contains nothing else, or the test would also pass with the files left
//! where they were.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct Project {
    base: PathBuf,
}

impl Project {
    fn new(name: &str) -> Project {
        let base = std::env::temp_dir().join(format!("qu_build_files_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("alone")).unwrap();
        Project { base }
    }

    fn put(&self, name: &str, bytes: impl AsRef<[u8]>) -> &Project {
        let path = self.base.join("src").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
        self
    }

    /// Build `src/tool.qu` into the empty folder; what `qu build` said.
    fn build(&self, options: &[&str]) -> Result<String, String> {
        let out = Command::new(env!("CARGO_BIN_EXE_qu"))
            .current_dir(self.base.join("src"))
            .args(["build", "tool.qu", "-o"])
            .arg(self.program())
            .args(options)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned();
        if out.status.success() { Ok(said) } else { Err(said) }
    }

    fn program(&self) -> PathBuf {
        self.base.join("alone").join(if cfg!(windows) { "tool.exe" } else { "tool" })
    }

    /// The program, with the folders of the user inside the test's folder.
    fn command(&self) -> Command {
        self.command_of(&self.program())
    }

    fn command_of(&self, program: &Path) -> Command {
        let mut c = Command::new(program);
        c.current_dir(&self.base).stdin(Stdio::null());
        for k in ["LOCALAPPDATA", "HOME", "XDG_DATA_HOME"] {
            c.env(k, self.base.join("home"));
        }
        c
    }

    fn run(&self) -> String {
        let out = self.command().output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n").trim().to_string()
    }

    /// The folders that programs unpacked their files to.
    fn unpacked(&self) -> Vec<PathBuf> {
        fn find(dir: &Path, out: &mut Vec<PathBuf>) {
            for p in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.is_dir()) {
                if p.join(".program").is_file() {
                    out.push(p);
                } else {
                    find(&p, out);
                }
            }
        }
        let mut out = Vec::new();
        find(&self.base.join("home"), &mut out);
        out
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

fn ask(port: u16, request: &str) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(std::time::Duration::from_secs(30))).unwrap();
    s.write_all(request.as_bytes()).unwrap();
    let mut all = Vec::new();
    s.read_to_end(&mut all).unwrap();
    String::from_utf8_lossy(&all).into_owned()
}

const PAGE: &str = r#"
function answer(req)
    if req.name == "end"
        stop_server()
    end
    return read_text(program_file("data/t.csv"))
end
open_app("app", api=answer, browser="none")
print("closed")
"#;

/// Start the program, open its page the way the window does, end it. Page,
/// answer of the script, and the port.
fn visit(p: &Project) -> (String, String, u16) {
    visit_program(p, &p.program())
}

fn visit_program(p: &Project, program: &Path) -> (String, String, u16) {
    let mut child = p.command_of(program).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    while !line.contains("http://127.0.0.1:") {
        line.clear();
        if out.read_line(&mut line).unwrap() == 0 {
            let mut why = String::new();
            child.stderr.take().unwrap().read_to_string(&mut why).unwrap();
            panic!("no address: {why}");
        }
    }
    let url = line.split("http://127.0.0.1:").nth(1).unwrap().trim();
    let (port, path) = url.split_once('/').unwrap();
    let port: u16 = port.parse().unwrap();
    let head = format!("Host: 127.0.0.1:{port}\r\n");
    let first = ask(port, &format!("GET /{path} HTTP/1.1\r\n{head}\r\n"));
    let cookie = first.lines().find_map(|l| l.strip_prefix("Set-Cookie: ")).expect(&first).split(';').next().unwrap().to_string();
    let head = format!("{head}Cookie: {cookie}\r\n");
    let page = ask(port, &format!("GET /style.css HTTP/1.1\r\n{head}\r\n"));
    let answer = ask(port, &format!("POST /api/end HTTP/1.1\r\n{head}Content-Type: application/json\r\nContent-Length: 1\r\n\r\n1"));
    let mut rest = String::new();
    out.read_to_string(&mut rest).unwrap();
    assert!(child.wait().unwrap().success());
    assert!(rest.contains("closed"), "{rest}");
    (page, answer, port)
}

#[test]
fn a_program_carries_its_page_and_its_data() {
    let p = Project::new("page");
    p.put("tool.qu", PAGE).put("app/index.html", "<h1>hi</h1>").put("app/style.css", "h1 { color: red }").put("data/t.csv", "a,b\n1,2\n");
    let said = p.build(&[]).unwrap();
    assert!(said.contains("inside: app (2 files)") && said.contains("inside: data/t.csv") && !said.contains("note:"), "{said}");
    let (page, answer, port) = visit(&p);
    assert!(page.contains("color: red") && answer.contains("1,2"), "{page}\n{answer}");
    assert_eq!(p.unpacked().len(), 1);

    // The next version: its own page, not the old one, and the same port, or
    // the page would lose what it saved.
    p.put("app/style.css", "h1 { color: green }");
    p.build(&[]).unwrap();
    let (page, _, again) = visit(&p);
    assert!(page.contains("color: green"), "{page}");
    assert_eq!(port, again);
    assert_eq!(p.unpacked().len(), 1, "the files of the old version are gone");

    // a folder that lies beside the program by chance is not its page
    std::fs::create_dir_all(p.base.join("alone/app")).unwrap();
    std::fs::write(p.base.join("alone/app/index.html"), "other").unwrap();
    std::fs::write(p.base.join("alone/app/style.css"), "other").unwrap();
    assert!(visit(&p).0.contains("color: green"));
}

/// A folder of downloads may contain anything. A page that the program names
/// but does not carry is an error, not the one that lies there.
#[test]
fn a_page_beside_the_program_is_not_its_page() {
    let p = Project::new("planted");
    p.put("tool.qu", "p = \"tool.html\"\nopen_app(page=p, browser=\"none\")\n").put("tool.html", "mine");
    let said = p.build(&[]).unwrap();
    assert!(said.contains("calculated page") && said.contains("--with"), "{said}");
    std::fs::write(p.base.join("alone/tool.html"), "planted").unwrap();
    let out = p.command().output().unwrap();
    let why = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success() && why.contains("there is no `tool.html` in this program"), "{why}");
    assert!(!p.build(&["--with", "tool.html"]).unwrap().contains("not there"));
}

/// `open_app(program_file("app"))` names the folder the files were unpacked
/// to, which is another one in every version.
#[test]
fn what_a_page_saved_belongs_to_the_program() {
    let p = Project::new("saved");
    let src = PAGE.replace("open_app(\"app\"", "open_app(program_file(\"app\")");
    p.put("tool.qu", &src).put("app/index.html", "<h1>hi</h1>").put("app/style.css", "h1 { color: red }").put("data/t.csv", "1\n");
    p.build(&[]).unwrap();
    let first = visit(&p).2;
    p.put("app/style.css", "h1 { color: green }");
    p.build(&[]).unwrap();
    let (page, _, second) = visit(&p);
    assert!(page.contains("green"));
    assert_eq!(first, second);
    // another program in the same folder has its own
    let other = p.base.join("alone").join(if cfg!(windows) { "other.exe" } else { "other" });
    let out = Command::new(env!("CARGO_BIN_EXE_qu")).current_dir(p.base.join("src")).args(["build", "tool.qu", "--name", "Other", "-o"]).arg(&other).output().unwrap();
    assert!(out.status.success());
    assert_ne!(visit_program(&p, &other).2, first);
}

#[test]
fn a_new_version_leaves_the_files_of_running_programs() {
    let p = Project::new("copies");
    let src = "print(\"started\")\nread_input()\nprint(read_text(program_file(\"d.txt\")))\n";
    p.put("tool.qu", src).put("d.txt", "one");
    p.build(&[]).unwrap();
    std::fs::create_dir_all(p.base.join("second")).unwrap();
    let copy = p.base.join("second").join(p.program().file_name().unwrap());
    std::fs::copy(p.program(), &copy).unwrap();
    let start = |program: &Path| {
        let mut child = p.command_of(program).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        out.read_line(&mut line).unwrap();
        assert!(line.contains("started"));
        (child, out)
    };
    let mut running = vec![start(&copy), start(&p.program())];
    // Windows lets a running program be renamed, not overwritten
    std::fs::rename(p.program(), p.base.join("alone/old")).unwrap();
    p.put("d.txt", "two");
    p.build(&[]).unwrap();
    running.push(start(&p.program()));
    let mut said = Vec::new();
    for (mut child, mut out) in running {
        child.stdin.take().unwrap().write_all(b"\n").unwrap();
        let mut rest = String::new();
        out.read_to_string(&mut rest).unwrap();
        child.wait().unwrap();
        said.push(rest.trim().to_string());
    }
    assert_eq!(said, ["one", "one", "two"]);
}

#[test]
fn a_program_that_was_copied_only_in_part_says_so() {
    let p = Project::new("part");
    p.put("tool.qu", "print(\"ok\")\n");
    p.build(&[]).unwrap();
    let bytes = std::fs::read(p.program()).unwrap();
    std::fs::write(p.program(), &bytes[..bytes.len() - 7]).unwrap();
    if !cfg!(target_os = "macos") {
        let out = p.command().output().unwrap();
        assert!(!out.status.success() && String::from_utf8_lossy(&out.stderr).contains("damaged"));
    }
    // a `qu` that begins a program must be a plain one
    std::fs::write(p.program(), &bytes).unwrap();
    let built = p.base.join("src/built");
    std::fs::copy(p.program(), &built).unwrap();
    if !cfg!(target_os = "macos") {
        assert!(p.build(&["--qu", "built"]).unwrap_err().contains("plain `qu`"));
    }
}

/// An icon that was only found is no reason to fail.
#[test]
fn a_damaged_favicon_is_left_out() {
    let p = Project::new("favicon");
    let mut bad = vec![0, 0, 1, 0, 9, 0];
    bad.extend_from_slice(b"not an icon at all");
    p.put("tool.qu", "h = r => 1\nopen_app(\"app\", api=h, browser=\"none\")\n").put("app/index.html", "x").put("app/favicon.ico", &bad);
    let said = p.build(&[]).unwrap();
    assert!(said.contains("favicon.ico is not the icon"), "{said}");
    p.put("tool.ico", &bad);
    assert!(p.build(&["--icon", "tool.ico"]).unwrap_err().contains("tool.ico"));
}

#[test]
fn a_file_is_found_the_same_way_as_a_script_and_as_a_program() {
    let p = Project::new("file");
    let src = "import \"lib/table.qu\"\nprint(numbers())\nprint(path_name(program_folder()))\ntry\n    program_file(\"gone.csv\")\ncatch why\n    print(why)\nend\n";
    p.put("tool.qu", src).put("lib/table.qu", "function numbers()\n    return trim(read_text(program_file(\"data/t.csv\")))\nend\n").put("data/t.csv", "7,8\n");
    let out = Command::new(env!("CARGO_BIN_EXE_qu")).current_dir(&p.base).arg("run").arg(p.base.join("src/tool.qu")).output().unwrap();
    let as_script = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
    assert!(as_script.starts_with("7,8\nsrc\n") && as_script.contains("there is no `gone.csv`"), "{as_script}");
    let said = p.build(&[]).unwrap();
    assert!(said.contains("1 imported module") && said.contains("gone.csv"), "{said}");
    let as_program = p.run();
    assert!(as_program.starts_with("7,8\nalone\n") && as_program.contains("--with"), "{as_program}");
}

#[test]
fn more_files_go_in_with_an_option() {
    let p = Project::new("with");
    p.put("tool.qu", "for name in argv()\n    print(program_file(name) != \"\")\nend\nn = \"notes.txt\"\nprint(read_text(program_file(n)))\n");
    p.put("notes.txt", "hello").put("lib/a.bin", [0u8, 255, 10]).put("lib/sub/b.bin", b"");
    let elsewhere = p.base.join("elsewhere.dll");
    std::fs::write(&elsewhere, "x").unwrap();
    let said = p.build(&["--with", "notes.txt", "--with", "lib", "--with", elsewhere.to_str().unwrap()]).unwrap();
    assert!(said.contains("inside: lib (2 files)"), "{said}");
    let out = p.command().args(["lib/a.bin", "lib/sub/b.bin", "elsewhere.dll"]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n").trim(), "true\ntrue\ntrue\nhello", "{}", String::from_utf8_lossy(&out.stderr));
    let kept = &p.unpacked()[0];
    assert_eq!(std::fs::read(kept.join("lib/a.bin")).unwrap(), [0u8, 255, 10]);

    assert!(p.build(&["--with", "nothing.txt"]).unwrap_err().contains("nothing.txt"));
    assert!(p.build(&["--version", "new"]).unwrap_err().contains("1.2.3"));
}

/// Another `qu` can be the first part. The one of another system cannot run
/// here; that it is chosen and refused rightly can be tested.
#[test]
fn a_file_read_by_its_plain_name_is_told_twice() {
    let p = Project::new("plain");
    p.put("tool.qu", "print(read_text(\"data.txt\"))\n").put("data.txt", "inside");
    let said = p.build(&["--with", "data.txt"]).unwrap();
    assert!(said.contains("read_text(program_file(\"data.txt\")) takes the file along"), "{said}");
    let out = p.command().output().unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success() && said.contains("it is inside this program, where program_file(\"data.txt\") finds it"), "{said}");
}

#[test]
fn many_files_are_there_after_the_first_start_and_after_every_other() {
    let p = Project::new("many");
    for i in 0..60 {
        p.put(&format!("data/{}/{i}.txt", i % 7), format!("{i}").repeat(i * 50));
    }
    p.put("tool.qu", "n = 0\nfor i in 0:59\n    n = n + length(read_text(program_file(\"data/{i mod 7}/{i}.txt\")))\nend\nprint(n)\n");
    p.build(&["--with", "data"]).unwrap();
    let all: usize = (0..60).map(|i| format!("{i}").repeat(i * 50).len()).sum();
    // two first starts at the same moment write the same files
    let both: Vec<_> = (0..2).map(|_| p.command().stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap()).collect();
    for start in both {
        let out = start.wait_with_output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), all.to_string(), "{}", String::from_utf8_lossy(&out.stderr));
    }
    assert_eq!(p.run().trim(), all.to_string());
    assert_eq!(p.unpacked().len(), 1);
}

#[test]
fn a_program_can_begin_with_another_qu() {
    let p = Project::new("target");
    p.put("tool.qu", "print(\"ok\")\n");
    let own = env!("CARGO_BIN_EXE_qu");
    assert!(!p.build(&["--qu", own]).unwrap().contains("interpreter:"));
    assert_eq!(p.run(), "ok");
    // a program for Linux that is no `qu`, and one that is for the wrong system
    let mut elf = b"\x7fELF\x02\x01\x01".to_vec();
    elf.resize(18, 0);
    elf.extend_from_slice(&[62, 0]);
    p.put("old", &elf);
    assert!(p.build(&["--qu", "old"]).unwrap_err().contains("older than 0.4.53"));
    assert!(p.build(&["--qu", "old", "--target", "windows-arm64"]).unwrap_err().contains("not for windows-arm64"));
    assert!(p.build(&["--qu", "tool.qu"]).unwrap_err().contains("no program") || p.build(&["--qu", "tool.qu"]).is_err());
    elf.extend_from_slice(b"[qu build layout 1: plain]");
    p.put("new", &elf);
    let said = p.build(&["--qu", "new", "--target", "linux"]).unwrap();
    assert!(said.contains("for Linux"), "{said}");
    assert!(p.build(&["--target", "macos"]).unwrap_err().contains("on a Mac"));
}

#[test]
fn a_program_without_files_leaves_nothing_behind() {
    let p = Project::new("none");
    p.put("tool.qu", "print(1 + 1)\n");
    p.build(&[]).unwrap();
    assert_eq!(p.run(), "2");
    assert!(!p.base.join("home").exists());
}

/// The script, its data, a module or the icon after `-o`: nothing is lost.
#[test]
fn only_a_program_is_replaced() {
    let p = Project::new("replace");
    p.put("tool.qu", "import \"m.qu\"\nprint(read_text(program_file(\"d.txt\")))\n").put("m.qu", "x = 1\n").put("d.txt", "precious").put("i.ico", "icon");
    let build = |to: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_qu")).current_dir(p.base.join("src")).args(["build", "tool.qu", "-o", to]).output().unwrap();
        (out.status.success(), String::from_utf8_lossy(&out.stderr).into_owned())
    };
    for file in ["tool.qu", "m.qu", "d.txt", "i.ico"] {
        let before = std::fs::read(p.base.join("src").join(file)).unwrap();
        let (done, why) = build(file);
        assert!(!done && why.contains("is no program"), "{file}: {why}");
        assert_eq!(std::fs::read(p.base.join("src").join(file)).unwrap(), before);
    }
    assert!(build("a.exe").0 && build("a.exe").0, "the program before is replaced");
}

#[test]
fn exit_ends_a_program_with_its_code() {
    let p = Project::new("exit");
    p.put("tool.qu", "import \"m.qu\"\nprint(\"a\")\nleave(3)\nprint(\"b\")\n").put("m.qu", "function leave(n)\n    exit(n)\nend\n");
    p.build(&[]).unwrap();
    let out = p.command().output().unwrap();
    assert_eq!(out.status.code(), Some(3));
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "a");
    assert!(out.stderr.is_empty(), "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn a_script_with_a_mistake_leaves_the_old_program() {
    let p = Project::new("mistake");
    p.put("tool.qu", "import \"m.qu\"\nprint(\"good\")\n").put("m.qu", "x = 1\n").build(&[]).unwrap();
    p.put("m.qu", "x = 1\ny = (2\n");
    let why = p.build(&[]).unwrap_err();
    assert!(why.contains("parse error at m.qu:"), "{why}");
    p.put("m.qu", "x = 1\n").put("tool.qu", "print(\"new\"\n");
    let why = p.build(&[]).unwrap_err();
    assert!(why.contains("parse error at tool.qu:"), "{why}");
    assert_eq!(p.run(), "good");
}

/// Where "M.qu" and "m.qu" are one file, the module runs once, as in `qu run`.
#[cfg(windows)]
#[test]
fn a_module_with_two_spellings_runs_once() {
    let p = Project::new("spelling");
    p.put("lib/m.qu", "print(\"m runs\")\nfunction f()\n    return 7\nend\n").put("lib/o.qu", "import \"M.qu\"\n");
    p.put("tool.qu", "import \"lib/m.qu\"\nimport \"LIB/o.qu\"\nprint(f())\n").build(&[]).unwrap();
    assert_eq!(p.run(), "m runs\n7");
}

/// `program_file` of a page brings what the page shows, also when the script
/// opens it later by way of a variable; names count as the script means them.
#[test]
fn a_page_named_by_program_file_is_complete() {
    let p = Project::new("page_file");
    p.put("tool.qu", "p = program_file(\"pg/tool.html\")\nprint(file_exists(path_join(program_folder(), \"pg\")))\nprint(read_text(program_file(\"data\\\\a{{1}}.txt\")))\n");
    p.put("pg/tool.html", "<link href=\"s.css\"><img src=\"pic.png\">").put("pg/s.css", "x").put("pg/pic.png", "x").put("data/a{1}.txt", "5");
    let said = p.build(&[]).unwrap();
    assert!(said.contains("inside: pg/tool.html (3 files)") && !said.contains("note:"), "{said}");
    assert_eq!(p.run(), "false\n5");
}

/// A file of the same length that is not the one the program carries.
#[test]
fn a_changed_file_is_put_right_at_the_next_start() {
    let p = Project::new("changed");
    p.put("tool.qu", "print(read_text(program_file(\"a.txt\")))\n").put("a.txt", "hash").build(&[]).unwrap();
    assert_eq!(p.run(), "hash");
    let file = p.unpacked()[0].join("a.txt");
    let time = std::fs::metadata(&file).unwrap().modified().unwrap();
    assert_eq!(p.run(), "hash");
    assert_eq!(std::fs::metadata(&file).unwrap().modified().unwrap(), time);
    std::fs::write(&file, "XXXX").unwrap();
    assert_eq!(p.run(), "hash");
}

#[test]
fn a_program_with_an_icon_and_a_name_still_runs() {
    let p = Project::new("icon");
    let icon = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../qu-studio-tauri/src-tauri/icons/icon.ico")).unwrap();
    p.put("tool.qu", "print(\"ok\")\n").put("tool.ico", &icon).put("bad.ico", "no icon");
    let said = p.build(&["--name", "Größe 1", "--version", "2.5"]).unwrap();
    assert_eq!(p.run(), "ok");
    let bytes = std::fs::read(p.program()).unwrap();
    let name: Vec<u8> = "Größe 1".encode_utf16().flat_map(u16::to_le_bytes).collect();
    if cfg!(windows) {
        assert!(said.contains("icon: tool.ico"), "{said}");
        assert!(bytes.windows(name.len()).any(|w| w == name));
    } else {
        assert!(said.contains("only a Windows program"), "{said}");
    }
    assert!(p.build(&["--icon", "bad.ico"]).unwrap_err().contains(".ico"));
}
