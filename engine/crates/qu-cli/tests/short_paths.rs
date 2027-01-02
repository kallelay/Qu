//! Paths like `temp:/x` in the functions that open files on their own: Excel,
//! PDF, other scripts, pictures of a canvas. Run with the real program, which
//! has all modules in it.

use std::process::Command;

#[test]
fn excel_scripts_pages_and_pictures_understand_short_paths() {
    let name = format!("qu_shorter_{}", std::process::id());
    let dir = std::env::temp_dir().join(&name);
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("main.qu");
    let source = r#"
import xlsx
import pdf
d = "temp:/NAME"
xlsx.write(d + "/t.xlsx", table(x=[1, 2]))
print("sum", sum(xlsx.read(d + "/t.xlsx").x), xlsx.sheets(d + "/t.xlsx"))
save_image(d + "/p.png", image_new(8, 8, r=255))
w = Frame("t")
c = w.add("canvas")
p = c.add("image", src=d + "/p.png")
print("full path", path_is_absolute(p.src))
write_text(d + "/t.qu", "print(6 * 7)")
print("script", run_script(d + "/t.qu", cwd=d).output)
for call in [() => pdf.from_html(d + "/none.html"), () => pdf.from_html("<p>x</p>", browser=d + "/none.exe"), () => run_script(d + "/none.qu"), () => run_script(d + "/t.qu", cwd=d + "/none")]
    try
        call()
    catch err
        print(err.message)
    end
end
"#;
    std::fs::write(&script, source.replace("NAME", &name)).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_qu")).arg("run").arg(&script).output().unwrap();
    let text = String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned();
    for part in ["sum 3", "Sheet1", "script 42", "full path true", "there is no file `temp:/", "none.exe`", "none.qu`", "none` is not a folder"] {
        assert!(text.contains(part), "{part}: {text}");
    }
    assert!(dir.join("t.xlsx").is_file() && dir.join("p.png").is_file());
    std::fs::remove_dir_all(dir).unwrap();
}
