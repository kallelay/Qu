//! Paths that begin in a folder of the user (v0.4.54): `~/x`, `temp:/x`.

use qu_interp::{Interp, Value};

/// Whose `settings:/` a path means belongs to the process, which runs one
/// program. Here are several, so they run one after another.
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn run(src: &str) -> Interp {
    let mut it = Interp::new();
    it.run(src).unwrap_or_else(|e| panic!("{e}\n{src}"));
    it
}

fn said(it: &Interp, name: &str) -> String {
    match it.get(name) {
        Some(Value::Str(s)) => s.to_string(),
        Some(v) => qu_interp::display_value(v),
        None => panic!("{name} is not set"),
    }
}

#[test]
fn every_file_function_understands_the_short_paths() {
    let _one = ONE.lock().unwrap_or_else(|p| p.into_inner());
    let name = format!("qu_short_{}", std::process::id());
    let it = run(&format!(
        r#"
d = "temp:/{name}"
mkdir(d)
write_text(d + "/a.txt", "one")
a = read_text("TEMP:/{name}/a.txt")
b = read_text(path_join(user_folder("temp"), "{name}", "a.txt"))
c = file_exists("temp:\\{name}\\a.txt")
write_csv(table(x=[1, 2], y=[3, 4]), d + "/t.csv")
n = sum(read_csv(d + "/t.csv").y)
plot([1, 2, 3])
savefig(d + "/p.svg")
g = length(glob(d + "/*"))
copy_file(d + "/a.txt", d + "/b.txt")
f = fopen(d + "/b.txt", "r")
l = read_line(f)
close(f)
w = trim(exec(WHERE, cwd=d).stdout)
remove_dir(d, recursive=true, permanent=true)
gone = dir_exists(d)
"#
    )
    .replace("WHERE", if cfg!(windows) { "\"cmd\", [\"/c\", \"cd\"]" } else { "\"pwd\", []" }));
    for (var, want) in [("a", "one"), ("b", "one"), ("c", "true"), ("n", "7"), ("g", "3"), ("l", "one"), ("gone", "false")] {
        assert_eq!(said(&it, var), want, "{var}");
    }
    assert!(said(&it, "w").ends_with(&name), "cwd= too: {}", said(&it, "w"));
}

#[test]
fn reading_and_sandbox_leave_no_folder_behind() {
    let _one = ONE.lock().unwrap_or_else(|p| p.into_inner());
    let name = format!("qu_reads_{}", std::process::id());
    let mut it = Interp::new();
    it.set_sandboxed(true);
    it.set_script_path(std::path::Path::new(&format!("{name}.qu")));
    it.run("a = file_exists(\"settings:/x.txt\")\nb = path_absolute(\"settings:/\")").unwrap();
    assert_eq!(said(&it, "a"), "false");
    assert!(said(&it, "b").contains(&name));
    assert!(!std::path::Path::new(&said(&it, "b")).exists());
}

#[test]
fn a_spawned_function_has_the_folders_of_its_program() {
    let _one = ONE.lock().unwrap_or_else(|p| p.into_inner());
    let name = format!("qu_spawns_{}", std::process::id());
    let mut it = Interp::new();
    it.set_script_path(std::path::Path::new(&format!("{name}.qu")));
    it.run("function f()\n    return user_folder(\"settings\")\nend\na = join(spawn(\"f\"))\nb = path_absolute(\"settings:/\")").unwrap();
    let (a, b) = (said(&it, "a"), said(&it, "b"));
    assert_eq!(a.replace('\\', "/"), b);
    assert!(a.contains(&name), "{a}");
    // empty, so nothing else can go with it
    std::fs::remove_dir(a).unwrap();
}

#[test]
fn two_points_lead_out_of_a_short_folder() {
    let _one = ONE.lock().unwrap_or_else(|p| p.into_inner());
    let it = run(
        r#"
t = replace(user_folder("temp"), "\\", "/")
a = path_normalize("temp:/a/../x.txt")
b = path_normalize("temp:/../x.txt") == path_join(path_parent(t), "x.txt")
c = path_normalize("~/a/b/../../../x") == path_join(path_parent(replace(user_folder(), "\\", "/")), "x")
"#,
    );
    for (var, want) in [("a", "temp:/x.txt"), ("b", "true"), ("c", "true")] {
        assert_eq!(said(&it, var), want, "{var}");
    }
}

#[test]
fn a_folder_that_does_not_exist_by_that_name_is_told() {
    let _one = ONE.lock().unwrap_or_else(|p| p.into_inner());
    for call in ["read_text(\"document:/x.txt\")", "write_text(\"document:/x.txt\", \"x\")", "read_csv(\"dokumente:/x.csv\")"] {
        let err = Interp::new().run(call).unwrap_err().to_string();
        assert!(err.contains("the folders that a path can begin with are ~/, documents:/, desktop:/"), "{call}: {err}");
    }
    for call in ["read_text(\"documents:/there_is_no_such_file.txt\")", "read_text(\"no_such_file.txt\")"] {
        let err = Interp::new().run(call).unwrap_err().to_string();
        assert!(!err.contains("can begin with"), "{call}: {err}");
    }
}

#[test]
fn a_short_path_is_absolute_and_can_be_written_out() {
    let _one = ONE.lock().unwrap_or_else(|p| p.into_inner());
    let it = run(
        r#"
home = replace(user_folder("home"), "\\", "/")
a = path_absolute("~/x/../b.csv") == home + "/b.csv"
b = path_absolute("~") == home
c = path_join("C:/work", "temp:/", "y.txt")
d = path_join("~", "y.txt")
e1 = [path_is_absolute("~/b"), path_is_absolute("music:/x"), path_is_absolute("ab:/x"), path_is_absolute("a~/x"), path_is_absolute("~x/y")]
f = path_join("here", "~x")
g = file_exists("./~/x")
"#,
    );
    for (var, want) in [("a", "true"), ("b", "true"), ("c", "temp:/y.txt"), ("d", "~/y.txt"), ("e1", "[T, T, F, F, F]"), ("f", "here/~x"), ("g", "false")] {
        assert_eq!(said(&it, var), want, "{var}");
    }
}

#[test]
fn what_is_kept_belongs_to_the_script() {
    let _one = ONE.lock().unwrap_or_else(|p| p.into_inner());
    let name = format!("qu_keeps_{}", std::process::id());
    let mut it = Interp::new();
    it.set_script_path(std::path::Path::new(&format!("{name}.qu")));
    it.run(r#"s = user_folder("settings")
c = user_folder("cache")
write_text("settings:/last.txt", "s")
write_text("cache:/fast.txt", "c")
a = read_text(path_join(s, "last.txt")) + read_text(path_join(c, "fast.txt"))"#)
        .unwrap();
    assert_eq!(said(&it, "a"), "sc");
    for var in ["s", "c"] {
        let dir = said(&it, var);
        assert!(dir.contains(&name), "{dir}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
    assert_ne!(said(&it, "s"), said(&it, "c"));
    if cfg!(windows) {
        let _ = std::fs::remove_dir(std::path::Path::new(&said(&it, "c")).parent().unwrap());
    }
}

#[test]
fn a_name_from_elsewhere_says_how_it_is_done_here() {
    let _one = ONE.lock().unwrap_or_else(|p| p.into_inner());
    for (call, says) in [("tempdir()", "temp:/"), ("homedir()", "~/"), ("expanduser(\"~/x\")", "path_absolute"), ("my_documents()", "documents:/")] {
        let err = Interp::new().run(call).unwrap_err().to_string();
        assert!(err.contains(says), "{call}: {err}");
    }
    let err = Interp::new().run("user_folder(\"fotos\")").unwrap_err().to_string();
    assert!(err.contains("there is no folder \"fotos\"") && err.contains("\"cache\""), "{err}");
}
