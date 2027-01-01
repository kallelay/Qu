# Quickstart: A Guided Tour

This chapter is the on-ramp: install Qu, run your first script, then one
short, runnable example per domain — syntax, matrices, plotting, signal
processing, data, machine learning, concurrency. Every snippet below has
been run against the reference interpreter and its printed output is the
actual output, not a mockup. For real depth on any one of these topics,
this chapter hands off to **[Book 1](book1-fundamentals.md)**,
**[Book 2](book2-numerics-dsp.md)**, and **[Book 3](book3-specialized.md)**,
plus the [Standard Library Reference](../stdlib/overview.md) and the
[language specification](../language-reference/spec.md) — this walkthrough
deliberately stays shallow so it stays fast.

## 1. Install and run

Each [release](https://github.com/kallelay/Qu/releases/latest) carries a
prebuilt `qu` command-line binary per platform (`.zip`, `.tar.gz`, and
`.deb` on Linux) plus Qu Studio installers. Whether `qu` then works from an
ordinary terminal depends on which package you installed:

| Package | `qu` on your `PATH` afterwards? |
|---|---|
| Qu Studio Windows setup (`Qu Studio_<version>_x64-setup.exe`) | **Yes, from 0.4.6** (earlier setups claimed to but did not) — adds its install folder (which holds the bundled `qu.exe`) to *your user's* `PATH`; the uninstaller removes exactly that entry. Open a new terminal afterwards. |
| Qu Studio `.msi`, macOS `.dmg`, Linux `.AppImage` / `.deb` / `.rpm` | **No** — `qu` is bundled for Studio's own use only. Install the command-line build too, or add the folder yourself. |
| Command-line Windows setup (`qu-<version>-windows-<arch>-setup.exe`) | **Yes** — see below; adds `qu` to your user `PATH`, no admin needed. |
| Command-line `.zip` / `.tar.gz` | No — unpack it and put the folder on `PATH` yourself. |
| Command-line `.deb` | Yes — installs `qu` into `/usr/bin`. |

Both Windows setups (from 0.4.6) have a **Components** page:

| Component | Default | What it does |
|---|---|---|
| Add qu to the PATH | on | adds just the install folder to your user `PATH` (the rest of it is left exactly as it was); untick it to run `qu` by its full path or from the Start menu instead |
| Jupyter kernel | on | installs `qu-jupyter.exe` and registers the "Qu" kernel, so it appears in JupyterLab, Notebook and VS Code's Jupyter extension (Jupyter itself: `pip install jupyterlab`); the uninstaller unregisters it |
| Offline documentation | off | the whole reference and guides (~25 MB) in `docs\` beside `qu.exe`; `help(name)` then names the local page |
| Editor plugins | per editor | VS Code, Sublime Text and Notepad++ syntax and run commands -- each ticked only if that editor is installed |
| Start menu shortcuts | on | a **Qu** folder (Qu Studio's own folder for the Studio setup) with **Qu CLI (REPL)**, **Start Jupyter (Qu)** and **Qu Documentation** |
| Desktop shortcuts | off | Qu CLI (REPL) and Start Jupyter (Qu) on the desktop (Studio: alongside its own desktop shortcut) |

For a silent install the same choices are switches: `/NOPATH`, `/WITHDOCS`,
`/NOJUPYTER`, `/NOPLUGINS`, `/NOSHORTCUTS`, `/DESKTOP` (the last two are the
command-line setup's; Studio follows its own shortcut options). The `.zip`
and `.tar.gz` archives carry the same pieces -- `qu-jupyter`, `docs/`,
`editors/` -- for a manual setup: `qu-jupyter install` registers the kernel
(`--system` for every user, `qu-jupyter uninstall` to remove it).

**On Windows, from a release** (releases after 0.4.4): download
`qu-<version>-windows-x86_64-setup.exe` (or `-arm64-setup.exe` for
Windows on ARM) and run it. It installs `qu.exe` for your user only — no
administrator prompt — into `%LOCALAPPDATA%\Programs\Qu` and adds that
folder to your user `PATH`, leaving the rest of the `PATH` exactly as it
was. Open a **new** terminal and `qu --version` works. Switches:

```text
qu-<version>-windows-x86_64-setup.exe /S                  silent, per-user
qu-<version>-windows-x86_64-setup.exe /S /D=C:\Tools\Qu   silent, chosen folder (/D= must be last)
qu-<version>-windows-x86_64-setup.exe /ALLUSERS           machine-wide (Program Files, system PATH; asks for admin)
qu-<version>-windows-x86_64-setup.exe /S /WITHDOCS /DESKTOP   silent, with offline docs and desktop shortcuts
```

To uninstall, use *Settings → Apps* ("Qu … (command line)"), or run
`uninstall.exe /S` from the install folder. It removes the files it
installed and its own `PATH` entry, and nothing else. The plain `.zip` is
still there if you would rather put `qu.exe` somewhere yourself.

**From source**, on any platform: you need a working Rust toolchain
([rustup.rs](https://rustup.rs)) and a clone of this repository:

```bash
git clone <this repository>
cd Qu
cargo build --manifest-path engine/Cargo.toml -p qu-cli
```

That builds a `qu` binary (`engine/target/debug/qu`, or use
`cargo run` as shown below to build-and-run in one step). Two ways to use
it:

**Run a script.** Save this as `hello.qu`:

```qu
print("Hello, Qu!")
```

```bash
cargo run --manifest-path engine/Cargo.toml -p qu-cli -- run hello.qu
```
```
Hello, Qu!
```

**Or start the REPL** for interactive, line-at-a-time exploration:

```bash
cargo run --manifest-path engine/Cargo.toml -p qu-cli -- repl
```
```
qu> print(1 + 1)
2
qu>
```

A line that doesn't end in `;` echoes its result automatically
(`ans = ...` for a bare expression). `:vars` lists everything currently
bound, `:clear` resets the session, `:quit`/`:exit` (or Ctrl+D) leaves —
type `:help` inside the REPL for the full list. The rest of this chapter
uses `qu run <file>` for every example; every one of them works pasted into
the REPL too.

**Or run a script, then keep going.** Give `repl` a file and it runs the
file first, then leaves you at the prompt with everything the script
defined still in place (like `python -i`). With `hello.qu` extended to
also set `msg = "hi"`:

```bash
qu repl hello.qu
```
```
Hello, Qu!
qu> print(msg)
hi
qu>
```

Top-level variables and function definitions carry over. If the script
fails (a runtime error, or a file that cannot be read), `qu repl` prints
the error and exits with status 1 rather than giving you a prompt. This
is the quickest way to load your data and setup once, then try things
against it.

### `qu test` -- run your tests (*new in v0.4.7*)

```bash
qu test                       # ./tests/**/*.qu plus test_*.qu / *_test.qu here
qu test path/to/dir file.qu   # explicit files; directories are searched recursively
qu test --filter sum          # only test functions whose name contains "sum"
qu test --fail-fast           # stop at the first failure
qu test --json                # one JSON document on stdout, for CI tooling
qu test --timeout 10          # kill a test running longer than 10 s (default 60; 0 = no limit)
```

A **test** is a top-level function with no parameters whose name starts
with `test_`. It passes if it returns and fails if it raises an error.
The `assert` statement raises one for you (*new in v0.4.46*), and
`assert_close` / `assert_equal` compare values and say what differed:

```qu
function test_sum()
  assert sum([1, 2, 3]) == 6, "sum of 1..3"
  assert_close(0.1 + 0.2, 0.3)
end function
```

`error("...")` also fails a test, when a plain message is all you need:

```qu
function test_sum_error_style()
  if sum([1, 2, 3]) != 6
    error("sum([1,2,3]) was not 6")
  end if
end function
```

Each test runs in its own child `qu` process with a **fresh interpreter**
(the file's top-level code is re-run for each test), so nothing leaks from one
test or file into the next, and a test that hangs is killed alone and reported
`FAILED (timeout)` while the run continues. With `--timeout 0` the tests of a
file share one in-process interpreter instead: top-level code runs once
(fixtures, helpers), then each `test_` function in source order. A file that defines no `test_` function is run as a **script** and
passes if it finishes without an error.

Every test prints `PASS`/`FAIL` with `file:line` and its name and time; a
failure also shows the error, where it happened (`at file:LINE in
test_x()` and the call chain) and whatever the test printed. The last line
is `test result: N passed, M failed`. The exit status is **0** if
everything passed, **1** if anything failed and **2** if no tests were
found.

### `qu fmt` -- tidy source files (*new in v0.4.7*)

```bash
qu fmt                  # reformat every .qu under the current directory, in place
qu fmt src/ tool.qu     # specific files or directories
qu fmt --check          # change nothing; list files that would change; exit 1 if any
qu fmt --stdin          # read source on stdin, write the formatted text to stdout
```

The formatter is deliberately conservative. It works from the token
stream, so comments, strings, raw strings and `{...}` interpolations are
copied byte for byte, and it only changes whitespace:

- indentation by block, four spaces per level (`else`/`elseif`/`catch`
  sit at their block's level; `case` is indented one level inside
  `select case`); a line continued inside brackets or after an operator
  moves together with its statement;
- trailing whitespace removed, exactly one final newline, trailing blank
  lines dropped;
- one space after each comma, and one space around `== != <= >= := += -=
  *= /= ^= |>` and around a statement-level `=`. Nothing else is
  respaced: `f(x=1)`, `a-b`, `x'` stay as written.

Line endings are kept per line (a `\r\n` file stays `\r\n`). Lines inside
a multi-line string literal are never touched. `qu fmt` is idempotent and
checks its own output (same tokens, only whitespace changed) before it
writes a file, refusing with exit status 2 if that ever fails.

### `qu check` -- find mistakes without running (*new in v0.4.52*)

```bash
qu check analysis.qu        # one or more files; exit 1 if something was found
qu check analysis.qu --json # the same as one JSON document, for other programs
```

```text
analysis.qu:7:5: unknown function `foo` -- `apropos("word")` searches the builtin names, `builtins()` lists them all
analysis.qu:8:19: `plot` has no option `colr=`
analysis.qu:9:7: `zz` is not defined
```

It names functions, options and variables that do not exist, and the first
syntax error. It stays silent where it cannot be sure: a variable counts as
defined when the script sets it anywhere, and when an imported file cannot be
read, names are not judged. It does not look at values, units or sizes. The
language server and Qu Studio's editor show the same findings while you type.

### `qu compare` -- same results, and which is faster? (*new in v0.4.52*)

```bash
qu compare old.qu new.qu             # runs both in turn, three times each
qu compare old.qu new.qu --dry-run   # neither of them writes a file
```

```text
same results: 4 variables, 1 line of output, 0 figures
  only in old.qu: i
  only in new.qu: c
old.qu    31.5 ms
new.qu   0.676 ms   47 times faster
```

It compares the printed text, the figures, the data that goes into files and
the variables that both scripts have at the end. Each run has a fresh start.
Numbers may differ by rounding: `--rtol` (default `1e-9`) is the allowed
difference of a number, relative to its size. Beside a much larger number of the
same array or matrix column, a ten-thousandth of that applies to the larger one.
Whole numbers have to be the same, unless you allow more than the default. A
printed number has only its printed digits: with six or more of them the last
may differ by one, with fewer it has to be the same, because Qu prints 0.5 only
for a number that is 0.5.

What changes from one run of the old script to the next, such as a time or the
clock, says nothing about the new one; it is left out and named, and the rest of
the same record, list or output is still compared. A function whose code has
changed is named too: only what the script does with it is compared.
A different result is shown with both values, and the exit code is then 1:

```text
different results
  m: 1.832537, was 1.831621
```

"Faster" is said only when the slowest run of one script beats the fastest of
the other; otherwise it is "about as fast". `--runs 5` runs each more often,
`--ignore a,b` leaves variables out, `--max-time` and `--max-memory` work as
for `qu run`, `--folder` says where imports are looked for, and `--json` gives
the result to another program. With `--sandbox` the new script may moreover read
only the files that the old one reads. Without `--dry-run` both scripts really
write their files, and a file that is written line by line with `fopen` is not
compared.

### Editor plugins -- `qu editors` (*new in v0.4.9*)

Highlighting, "run this file" and live syntax errors for Qu are available for
VS Code, VSCodium, Cursor, Windsurf, Notepad++, Sublime Text, Vim and Neovim,
and the Qu kernel for Jupyter. The `qu` binary carries the plugin files and
installs them itself; nothing else is needed.

```bash
qu editors detect                 # which editors qu finds, how, and where each plugin goes
qu editors install                # install into every detected editor
qu editors install --editor vscode,nvim --dry-run   # only these; print, change nothing
qu editors status                 # installed? version? is qu itself on PATH?
qu editors check                  # validate the plugin files; exit 0 only if healthy
qu editors uninstall              # remove exactly what install wrote
```

`detect` looks in the Windows registry, `PATH` and the usual folders (and
finds portable copies by their `data/`, `Data/` or `doLocalConf.xml` folder),
and `qu editors detect vscode` exits 0 if VS Code is found and 1 if not, so a
script can branch on it. `install --editor all` writes to every default
location even for editors that are not installed. Files you edited are saved
as `.bak` before they are replaced, and `--dry-run` prints what would happen.
Restart the editor afterwards.

The editor extension runs `qu`, so it must find it: the VS Code setting
`qu.executablePath` (default `qu`) is a bare name looked up on `PATH` or a full
path. `qu editors status` says whether `qu` is on `PATH` and prints the path to
use when it is not. In VS Code, **Qu: Run File** (Ctrl+Alt+R) runs the file and
turns the `at file.qu:LINE in f()` lines of a runtime error into entries in the
Problems panel. Notebooks in VS Code also need Microsoft's Jupyter extension;
`status` prints the command (`code --install-extension ms-toolsai.jupyter`)
but never runs it. `qu editors install --editor jupyter` registers the Qu
kernelspec using the `qu-jupyter` binary that ships next to `qu`, and `check`
verifies that kernel can start. JetBrains, Zed, Helix and Emacs have no
plugin yet (see `editors/README.md`); those with an LSP client can still use
the language server described next.

### Language server -- `qu lsp` (*new in v0.4.12*)

`qu lsp` is a Language Server Protocol server. An editor starts it, sends it
the text you are editing, and gets back what it needs to show:

- syntax errors as you type, from the same parser `qu run` uses, and as warnings
  what `qu check` finds (since v0.4.52);
- on hover, a builtin's signature and one-line summary (`butter(order, kind,
  cutoff, fs)`), or the header line of a function you wrote;
- completion of builtins, of the functions and variables in the file, and of
  keywords; after `xlsx.`, that module's members; inside a call, the options of
  that function (since v0.4.52);
- the parameter list while you type a call, with the current parameter marked;
- an outline of the file: functions, `#%%` cells and `# --- title` sections;
- go to definition, for a function or variable defined in the same file.

The VS Code extension (`qu editors install`) starts it for you. In any other
editor with an LSP client, tell the client to run this command for `*.qu` files:

```bash
qu lsp          # speaks LSP on stdin/stdout; not meant to be run by hand
```

For Neovim that is, in `init.lua`:

```lua
vim.api.nvim_create_autocmd('FileType', {
  pattern = 'qu',
  callback = function(args)
    vim.lsp.start({
      name = 'qu-lsp',
      cmd = { 'qu', 'lsp' },
      root_dir = vim.fs.dirname(vim.api.nvim_buf_get_name(args.buf)),
    })
  end,
})
```

`editors/README.md` has the same for Helix, Sublime Text (LSP package), Kate
and JetBrains IDEs (LSP4IJ), and says which were tested: the server and the VS
Code extension are, but the configurations for the other editors, including
the Neovim one above, have not been run inside the editor yet. The server works on one file at a time
(nothing is resolved across `import`s), reports the parser's first error
rather than all of them, and does not rename, find references or format
(`qu fmt` formats).

### `qu run` flags for running untrusted or unattended scripts

`qu run <file.qu>` takes a few flags for running a script you don't fully
trust or don't want to babysit — useful for a script from someone else, a
CI job, or anything you want a hard ceiling on:

- **`--max-time <seconds>`** and **`--max-memory <MB>`** — hard resource
  caps. Exceeding either one kills the process outright (not a graceful
  stop — the script's own output up to that point is discarded, same as
  any other hard timeout/OOM kill) with a message naming which limit was
  hit and the actual measured value:
  ```
  qu: killed: exceeded --max-time 30s (ran 30.4s)
  qu: killed: exceeded --max-memory 512MB (used ~520MB)
  ```
  Enforcement is a background thread polling wall-clock time and process
  memory every 25ms, not a hard allocator-level ceiling or a cooperative
  check inside the interpreter's own loop — chosen specifically because it
  also catches a single slow *native* operation (a huge matrix op, say),
  not just a runaway Qu-level loop. That polling interval is the real
  precision bound: a run can overshoot either limit by up to ~25ms (and,
  for memory, by however much one single large allocation adds between two
  polls) before getting killed.
- **`--sandbox`** — denies a fixed list of capability-bearing builtins at
  call time instead of running them: `http_get`, the `tcp_*` family,
  `listen_pool`, `serial_open`, `python_exec`, and file-*write* operations specifically
  (`write_csv`, `touch`, `fopen`/`StreamFile` opened in a write mode).
  File *reads* stay allowed — a sandboxed script can still load input data
  with `read_csv`/`fopen(path, "r")`/etc., it just can't reach the
  network, spawn external processes, or write to disk. A denied call fails
  with a clear error (`qu: ... sandbox: 'http_get' is disabled in
  sandboxed execution`) rather than silently doing nothing.
  **This is a capability restriction, not a full security sandbox** — it
  does nothing about CPU/memory exhaustion on its own. Pair it with
  `--max-time`/`--max-memory` for that: `--sandbox --max-time 10
  --max-memory 256` together is the realistic "run this untrusted script"
  recipe; neither flag alone is a complete answer. The script cannot switch
  it off, and its workers (`spawn`, `pmap`, `parallel for`) are covered too
  (*since v0.4.52*), and it cannot open a serial port (*since v0.4.52*).
  *Since v0.4.52* every connection is also refused where it is made, so
  `StreamURL`, which was missing in the list, is closed too, and on Windows a
  path that begins with two slashes, which can lead to another computer, is not
  opened. A sandboxed script can still use `getenv` and `serial_ports`.
- **`--profile`** (optionally with `--profile-output <path>`) — reports,
  to stderr by default or to the given file, the lines and the functions of
  the script that took most time, slowest first, plus the run's peak
  resident memory. The time of a line includes what it calls, that of a
  loop its body. The lines are *new in v0.4.52*, and so is JSON for another
  program, which a path that ends in `.json` gives:
  ```
  qu profile
    wall-clock time : 0.842s
    peak RSS        : 61 MB

    line      times   total time   time %
    12            1      0.812s    96.4%  for epoch in 1 to 50
    13           50      0.701s    83.3%  loss = train_epoch(data)

    function                       calls   total time   time %
    train_epoch                       50      0.701s     83.3%
    forward                          500      0.098s     11.6%
    load_batch                        50      0.015s      1.8%
  ```

### Sandbox/profiling as part of the program, not just CLI flags

`--sandbox`/`--profile` above apply to the whole process, set once before
the script starts. `sandbox_mode(on)`, `profiling_mode(on)`, and
`profile_stats()` are the same two underlying controls exposed as
builtins, so a script can turn either on for just the section it cares
about instead of all-or-nothing for the whole run:

```qu
function load_and_process(path)
    profiling_mode(true)
    data = read_csv(path, headers=true)
    result = data.sort_by("value")
    profiling_mode(false)
    print(profile_stats())     # a real Table: function / calls / seconds

    sandbox_mode(true)
    try
        touch("audit.log")     # denied -- sandboxed for this section only
    catch err
        print("blocked: {err.message}")
    end
    sandbox_mode(false)

    return result
end function
```

`profile_stats()` returns a `Table` the script decides what to do with —
print it, filter it, save it — rather than the CLI's external report
string. `--max-time`/`--max-memory` have no in-script equivalent yet:
they're enforced by an external OS-level watchdog thread in `qu-cli`
started before the interpreter runs at all, so an in-script
`max_time(...)`/`max_memory(...)` would need the watchdog to poll a value
the interpreter can update mid-run rather than a fixed constant set at
startup — a real design question, not yet built (see `BACKLOG.md`).

## 2. Core syntax in one script

```qu
x = 5
y = 2.5
print("x + y = {x + y}")

for k = 1 to 5
    print("k = {k}")
end for

n = 0
total = 0
while n < 5
    total = total + n
    n = n + 1
end while
print("total = {total}")

if total > 5 then
    print("total is big")
else
    print("total is small")
end if

square(v) := v ^ 2
print("square(6) = {square(6)}")

function greet(who)
    return "hello, " + who
end function
print(greet("Qu"))

r = 0 to 10 step 2
print("r = {r}")
```
```
x + y = 7.5
k = 1
k = 2
k = 3
k = 4
k = 5
total = 10
total is big
square(6) = 36
hello, Qu
r = [0, 2, 4, 6, 8, 10]
```

Notes on what just happened:

- Variables are implicitly typed — no declarations. `for`/`while`/`if` all
  close with an explicit `end` (or `end for`/`end while`/`end if`).
- `:=` defines a one-line, non-recursive, *elemental* function (call it on a
  vector and it maps automatically); `function ... end function` is the
  multi-statement form with explicit `return`.
- **A named function does not see the variables of a function around it.** It
  can read top-level (global) variables, and anything else it needs must be
  passed as an argument. A short function (`x => x * k`) made in a function
  keeps the values that its variables had then; made at the top level, it reads
  the variables as they are when it is called. A function definition nested
  inside another function is not private to it: running the outer function
  defines the inner one in the **global** function namespace, where it can
  clash with (and replace) a function of the same name.
- `start to stop [step delta]` is a range, **inclusive at both ends** —
  unlike Python's `range`.
- `"{expr}"` interpolates directly in a double-quoted string, with an
  optional `:spec` (`.4f`, `.2e`, `d`, ...) for formatting.

Book 1 goes much deeper here: `type explicit` mode, unit literals
(`5 kHz`), complex numbers, logical/mask indexing, and `save`/`load`.

## 3. Vectors and matrices

```qu
a = [1, 2, 3]
b = [10, 20, 30]
print("a + b = {a + b}")
print("a .* b = {a .* b}")

# zero-based indexing -- a MATLAB user's #1 surprise
print("a[0] = {a[0]}")

M = [1, 2; 3, 4]
print("M = {M}")
print("M[0,1] = {M[0,1]}")
print("M*M = {M*M}")

# solve A*x = b for x, using left division
A = [4, 7; 2, 6]
rhs = [1; 1]
x = A \ rhs
print("x = {x}")
print("A*x = {A * x}")
```
```
a + b = [11, 22, 33]
a .* b = [10, 40, 90]
a[0] = 1
M = [1, 2; 3, 4]
M[0,1] = 2
M*M = [7, 10; 15, 22]
x = [-0.1; 0.2]
A*x = [1; 1]
```

**The one fact worth memorizing before anything else**: `A[0,1]` reads row
0, column 1 — zero-based, like Python/NumPy, **not** one-based like MATLAB.
The other MATLAB-familiar convention that *does* carry over: bare `*` is
matrix multiplication at a 2-D boundary (not elementwise — use `.*` for
that), and `A \ b` solves `A*x = b` exactly like MATLAB's own backslash.
Book 1 §6–7 covers orientation, transpose spellings, and logical indexing;
Book 2 §2 covers the rest of the linear-algebra floor (`inv`, `det`, `svd`,
`qr`, `lu`, `eig`, `chol`).

## 4. Plotting

```qu
x = 0 to 10 step 0.1
y = sin(x)
plot(x, y)
xlabel("x")
ylabel("sin(x)")
title("First plot")
grid on
savefig("quickstart_plot.svg")
print("saved quickstart_plot.svg")
```
```
saved quickstart_plot.svg
```

`savefig` picks the output format from the file extension. `.svg` and
`.pdf` are both real, implemented vector backends today (`.html` embeds the
same SVG in a minimal page, `.tikz`/`.tex` emits LaTeX source) — they share
one draw-command list, so they never visually disagree with each other.
Full-figure `.png` is the one format **not** implemented yet (it needs a
real rasterizer); raster `.png` export for actual image data
(`save_image`) is a separate, already-working feature. See
[Plotting](../stdlib/plotting.md) for the full chart-type list
(`stem`/`scatter`/`bar`/`hist`/`heatmap`/`spectrogram`/... ) and subplot
layout.

## 5. Signal processing: filtering a noisy signal

```qu
fs = 1000
n = 0 to 999
t = n / fs
clean = sin(2 * pi * 5 * t)
noisy = clean + sin(2 * pi * 120 * t)

lp = butter(4, "low", 30, fs)
filtered = filtfilt(lp, noisy)

err_noisy = rms(noisy - clean)
err_filtered = rms(filtered - clean)
print("rms error before filtering = {err_noisy:.4f}")
print("rms error after filtering  = {err_filtered:.4f}")
```
```
rms error before filtering = 0.7071
rms error after filtering  = 0.0266
```

`butter(order, kind, cutoff, fs)` designs a digital Butterworth filter as a
cascade of second-order sections; `filtfilt` runs it forward then backward
for zero phase distortion (the right choice for offline analysis).
`sosfilt` is the single-pass, causal alternative, and `filter_init`/
`filter_next` thread filter state one sample at a time for streaming use.
See Book 2 §1 for FFT, spectrograms, EMD/VMD, and the rest of the DSP
toolbox.

## 6. Working with data

Save this as `sensors.csv`:

```csv
temp,humidity,pressure,label
21.5,45.2,1012.1,ok
22.1,46.0,1011.8,ok
35.0,20.1,1009.5,warn
21.8,45.5,1012.0,ok
36.2,19.5,1008.9,warn
22.0,45.8,1012.3,ok
34.5,21.0,1009.8,warn
21.6,45.1,1012.2,ok
35.8,20.4,1009.1,warn
22.3,46.2,1011.9,ok
```

The block below writes that same file before reading it, so the page you
are looking at really did run this. Without it the example opens a file
the build does not have, fails, and is dropped from the page — leaving a
quickstart whose output a newcomer cannot see.

```qu
write_csv(table(
    temp     = [21.5, 22.1, 35.0, 21.8, 36.2, 22.0, 34.5, 21.6, 35.8, 22.3],
    humidity = [45.2, 46.0, 20.1, 45.5, 19.5, 45.8, 21.0, 45.1, 20.4, 46.2],
    pressure = [1012.1, 1011.8, 1009.5, 1012.0, 1008.9, 1012.3, 1009.8, 1012.2, 1009.1, 1011.9],
    label    = ["ok", "ok", "warn", "ok", "warn", "ok", "warn", "ok", "warn", "ok"]
), "sensors.csv")

df = read_csv("sensors.csv")
print("rows = {nrow(df)}, cols = {ncol(df)}")
print(head(df, 3))

numeric = drop(df, "label")
c = corrmat(numeric)
print(c.matrix)
c.plot()
savefig("quickstart_corrmat.svg")

scaled_temp = standardize(df.temp)
print("standardized temp[0] = {scaled_temp[0]:.4f}")
print("mean(standardized) = {mean(scaled_temp):.4f}, std(standardized) = {std(scaled_temp):.4f}")
```
```
rows = 10, cols = 4
table(3 rows x 4 cols: temp, humidity, pressure, label)
[1, -0.997357, -0.991317; -0.997357, 1, 0.983511; -0.991317, 0.983511, 1]
standardized temp[0] = -0.8275
mean(standardized) = -0.0000, std(standardized) = 1.0000
```

A `Table` prints as a compact one-line summary rather than a full grid —
use `print(select(df, "temp", "humidity"))` for a subset, or
`print(describe(df))` for pandas-style summary statistics, when you want
to actually see values. `drop(df, "col", ...)` returns a new table with
those columns removed (Qu tables are immutable, like everything else);
`corrmat(df)` returns a `model(...)` with a `.matrix` field, and doubles as
a plottable heatmap via `.plot()`. `standardize`/`normalize`/
`robust_scale`/`quantile_normalize` are one-shot scalers; `fit_scaler(X,
method=...)` plus `.transform`/`.inverse_transform` is the fit-once/
reuse-on-new-data version for a real train/test split. See
[Collections, Strings & Data Frames](../stdlib/collections-strings.md) and
[File I/O](../stdlib/file-io.md) for the rest of the `Table` API.

## 7. Machine learning: train, predict, check accuracy

```qu
n_per_class = 60
c0x = normal(0, 0.6, n_per_class, seed=1)
c0y = normal(0, 0.6, n_per_class, seed=2)
c1x = normal(4, 0.6, n_per_class, seed=3)
c1y = normal(4, 0.6, n_per_class, seed=4)

Xc0 = hstack(reshape(c0x, n_per_class, 1), reshape(c0y, n_per_class, 1))
Xc1 = hstack(reshape(c1x, n_per_class, 1), reshape(c1y, n_per_class, 1))
Xc = vstack(Xc0, Xc1)             # (120, 2)

n = 2 * n_per_class
idx = 0 to n - 1
y = floor(idx / n_per_class)      # 0 for the first 60 rows, 1 for the last 60

function one_hot(labels, rows, k)
    m = zeros(rows, k)
    for i = 0 to rows - 1
        m[i, labels[i]] = 1
    end for
    return m
end function

Y = one_hot(y, n, 2)

net = mlp_classifier(2, [8], 2, seed=42)
trained = net.fit(Xc, Y, epochs=200, lr=0.1, loss="cross_entropy")

function accuracy(model, X, Ytrue, rows)
    logits = model.predict(X)
    correct = 0
    for i = 0 to rows - 1
        if argmax(logits[i, :]) == argmax(Ytrue[i, :]) then
            correct = correct + 1
        end if
    end for
    return correct / rows
end function

acc = accuracy(trained, Xc, Y, n)
print("training accuracy = {acc:.4f}")
```
```
training accuracy = 1.0000
```

`mlp_classifier(in_dim, hidden_dims, n_classes, [seed=])` builds a
dense+ReLU stack ending in raw ("softmax-ready") logits; `.fit(X, Y,
epochs=, lr=, loss="cross_entropy")` trains it with one-hot `Y`, and
`.predict(X)` runs inference (dropout off, untracked). Two classes drawn
from well-separated Gaussian blobs is an easy problem — 100% training
accuracy just confirms the whole pipeline actually works end to end, not
that the model is magic. For classical (non-neural) ML with the same
`fit`/`predict`/`score` protocol, see `kmeans_model`, `ols_model`,
`tree_model`, `knn_model`, and the rest of
[Statistics & Machine Learning](../stdlib/statistics-ml.md); Book 3 §2
covers the model-zoo and pipeline story in more depth.

## 8. Concurrency: spawn and join

```qu
heavy(n) := n * n

w = spawn("heavy", 7)
result = join(w)
print("result = {result}")
```
```
result = 49
```

`spawn("fn_name", args...)` runs a user-defined function on its own OS
thread (only a function you defined can be spawned, never a builtin);
`join(w)` blocks for its result. `parallel for` and `pmap` are the
shared-nothing loop/pipeline-stage equivalents for "apply this to every
element"; `mutex`/`semaphore` opt in to real shared state when you need it.
See Book 3 §4 and §5 for timers (`every`/`after`), `parallel for`, and
real serial-port I/O.

## Opening .qu files

A `.qu` file is a "Qu script". The installers register the type so that the
usual desktop gestures work:

- **Windows.** The Qu Studio installer registers the type for your user
  account only (no administrator needed): double-click opens the file in
  Qu Studio, and right-click offers *Edit with Qu Studio* and *Open with*.
  Skip it with `/NOASSOC`, or untick *Open .qu files with Qu Studio* on the
  Components page. The command-line installer registers the type too, but
  its double-click opens the file in a text editor, and *Run with Qu* is a
  separate right-click entry. Uninstalling removes exactly what was added.
- **macOS.** Qu Studio declares the type, so Finder offers *Open With >
  Qu Studio*. To make it the default: select a `.qu` file, *Get Info >
  Open with*, choose Qu Studio, *Change All*.
- **Linux.** The `.deb` and `.rpm` install a MIME definition
  (`application/x-qu-script`, `*.qu`) and a desktop entry that accepts
  files, so file managers list Qu Studio for `.qu` files; set it as the
  default from the file's *Properties > Open With*. An AppImage does not
  install anything by itself; tools such as AppImageLauncher integrate it.

**Making Qu Studio the default.** The installers never take over a `.qu`
association another program already holds. Windows protects that choice
(it is signed per user, and no installer may overwrite it), so if `.qu`
already opens elsewhere, do it once yourself: right-click a `.qu` file,
*Open with > Choose another app > Qu Studio > Always*. If nothing handled
`.qu` before, the Studio installer makes itself the default.

**Double-click never runs a script.** A script can do whatever you can,
so opening a file only opens it. To run one, use *Run with Qu* from the
right-click menu (Windows command-line install), Qu Studio's run
command, or `qu run file.qu`.

## Qu Studio: opening files

Qu Studio opens files three ways, and every way adds a tab (or focuses the
tab that already holds the file) -- opening never replaces what you are
editing.

- **From the command line or a file association.** Pass a path as the
  first argument: `"Qu Studio.exe" "C:\work\my script.qu"` on Windows,
  `qu-studio ~/work/script.qu` on Linux and macOS. Paths with spaces and
  non-ASCII characters are fine. A path that does not exist, or is a
  folder, shows a message instead of opening. Each launch opens its own
  window; there is no single-instance hand-off yet. macOS "Open With" and
  dock drops are not supported in this release (they need a newer Tauri).
- **Drag and drop.** Drop one or more files onto the window; a dashed
  "Drop to open" target appears while you hover. `.qu` files (and plain
  text such as `.txt`, `.md`, `.csv`) open in the editor, `.svg` and
  `.pdf` open in a viewer. Anything else is ignored with a message naming
  the file.
- **The Open button (Ctrl+O)** and the file tree route by extension the same
  way.

The **SVG viewer** draws the file with scripts, `foreignObject` and event
handlers removed (an SVG can never run code in Studio). Scroll to zoom,
drag to pan, **Fit** (key `0`) fits the window, **100%** (key `1`) shows
actual size, and **View source** opens the SVG as text in the editor.

The **PDF viewer** uses the web view's built-in PDF support (Windows and
macOS). On Linux the web view has none, so the pane shows a notice with
an **Open in system viewer** button instead. Files over 200 MB (viewers)
or 50 MB (text) are refused with a message.

## PDF page rendering needs PDFium

Everything in `import pdf` that reads or edits a document's structure, text,
pages, bookmarks, annotations and attachments is built in. `pdf.render`, which
turns a page into an image, is the one exception: it uses Google's PDFium,
which Qu loads when you first call it rather than shipping it.

1. Download the build for your platform from
   github.com/bblanchon/pdfium-binaries (`pdfium-win-x64.tgz`,
   `pdfium-linux-x64.tgz`, `pdfium-mac-arm64.tgz`, ... -- the plain ones, not
   the `v8` ones).
2. Unpack it and copy `bin/pdfium.dll` (Windows), `lib/libpdfium.so` (Linux)
   or `lib/libpdfium.dylib` (macOS) **next to the `qu` program** -- for the
   Windows installers that is the install folder, beside `qu.exe`. Or set the
   `QU_PDFIUM` environment variable to the file or its folder.
3. `import pdf` and `img = pdf.render("report.pdf", page=1, dpi=120)`.

Without the library the call stops with an error that says exactly this.
Nothing else in `import pdf` needs it.

Annotations are editable from Qu itself: `pdf.add_annotation` takes `type=`
(`"Text"` for a note, `"Square"`, `"Highlight"`, `"Underline"`, `"StrikeOut"`,
`"Squiggly"`, ...), `rect=`, `text=` and an optional `color=[r, g, b]`;
`pdf.annotations` lists them and `pdf.remove_annotation` removes one. They
return the new file as bytes, so save with `bytes_write(path, ...)`. Pages are
counted from 1.

## Where to go from here

- **[Book 1 — Fundamentals](book1-fundamentals.md)**, **[Book 2 —
  Numerics, DSP & Linear Algebra](book2-numerics-dsp.md)**, and **[Book 3 —
  Specialized Domains](book3-specialized.md)** go deep on everything this
  chapter only sampled, in that order.
- The **[Standard Library Reference](../stdlib/overview.md)** is the
  function-by-function index, organized by domain, generated straight from
  the interpreter's own builtin dispatch table.
- **[The Specification](../language-reference/spec.md)** is the source of
  truth for anything this book and the spec ever disagree on.

## Text with braces, quotes and backslashes

An ordinary string treats `{...}` as interpolation, so JSON, CSS and JavaScript
need one of these spellings:

| You want | Write | Result |
|---|---|---|
| a literal `{` or `}` | `"config={{a:1}}"` | `config={a:1}` |
| a backslash with no escape processing | `r"C:\temp\new"` | `C:\temp\new` |
| text with braces AND double quotes (JSON, CSS) | `r"""[{"a":1},{"a":2}]"""` | the text exactly as written |
| a double quote inside an ordinary string | `"say \"hi\""` | `say "hi"` |

`r"..."` ends at the first `"`; `r"""..."""` (new in v0.4.8) ends at the next
three quotes, so it can hold quotes, braces and backslashes. So
`parse_json(r"""[{"a":1}]""")` works without escaping anything. (`r'...'` is not
a raw string: after a variable `r`, `'` is the transpose.) In a run of four or
more quotes the closing three are the last three, as in Python, so
`r"""say "hi""""` ends in a literal `"`. A string that is never closed (either
form) is an error at the line and column where it opened, not a silent swallow
of the rest of the file.

## Where did my script fail?

A runtime error from `qu run` names the file and line, the function it was in
and every call up to the top level:

```
qu: runtime error: cannot apply a numeric operation to string
  at nested.qu:2 in inner()
  called from nested.qu:6 in outer()
  called from nested.qu:8 (top level)
```

Inside `catch e`, `e.message` stays the bare message; `e.file` is the script,
`e.line` the failing line, `e.stack` the function chain and `e.trace` the
multi-line text above.

`qu run --watch script.qu` runs the script again every time you save it (a run
still going is stopped first; only the script file itself is watched, not the
files it imports). `qu run --dry-run script.qu` runs it but skips every call
that writes or deletes files (`write_text`, `write_csv`, `remove_file`, ...) and
prints `dry-run: skipped write_text(path)` on stderr for each, so a script that
publishes to a share can be rehearsed first. `--dry-run` does not stop
processes or network calls; use `--sandbox` for those.

## Lists

`xs[i] = value` replaces one element of a list, `xs[i] += 1` changes it, and
`xs[i].name = value` writes a field of a record in it (*since v0.4.53*).
`append(list, other)` adds
`other` as ONE element (nesting); `extend(list, other)` adds its elements
(concatenation). `for row in table` walks a table's rows as records.

A **list comprehension** builds a new collection from a loop in one line
(*added in v0.4.44*):

```qu
xs = [1, -2, 3, 4]
print([x * 2 for x in xs])          # [2, -4, 6, 8]
print([x * x for x in xs if x > 0]) # [1, 9, 16]
print([i^2 for i in 0 to 10 step 5])# [0, 25, 100]
print(["a" + str(i) for i in 1 to 2])  # ("a1", "a2")
```

`for x in <collection>` inside the brackets walks exactly what a `for` loop
walks (ranges, vectors, lists, a table's rows as records; a string is
refused, as in a loop), and the optional `if` filter must give `true` or
`false`. Unlike a loop, the variable does not outlive the brackets: a `x`
you had before is still what it was afterwards, and a name you never set
stays unset. The result follows the `[a, b, c]` literal: all numbers give a
vector, all booleans a mask (so it can select), and `[]` when the filter
keeps nothing. Anything else (strings, records, vectors, units) gives a
list that holds each result as it is -- a comprehension never joins its
results end to end the way `[v1, v2]` joins two vectors. There is one `for`
clause; for two loops nest them, `[[f(x, y) for y in ys] for x in xs]`. The
brackets may span lines. An error inside is reported on the line of the
statement that holds the comprehension.

## Scientific notation and formatted numbers

| You want | Write | Result |
|---|---|---|
| typeset, for titles and labels | `sci(1.2345e-45)` or `"{x:.2sci}"` | `1.23 × 10⁻⁴⁵` |
| the same for LaTeX / MathJax | `sci(x, 3, style="tex")` or `"{x:.2tex}"` | `1.23 \times 10^{-45}` |
| C's `%e` | `"{x:.3e}"` or `sprintf("%.3e", x)` | `1.235e+05` |
| C's `%g` (significant digits) | `"{x:.3g}"` or `sprintf("%.3g", x)` | `1.23e-05` |
| padded, aligned columns | `sprintf("%-10s %8.3f", name, v)` | `alpha        3.142` |

`sprintf(fmt, ...)` returns the string and `printf(fmt, ...)` prints it with no
newline added (write `\n` yourself), the way C does. Conversions: `%d %i %u %f
%e %E %g %G %s %c %x %X %o %%` with the flags `- + space 0 #`, a width and a
`.precision`. `sci(x)` counts *significant* digits (3 gives `1.23`), while
`{x:.2sci}` counts digits after the point, like `{x:.2e}`.
