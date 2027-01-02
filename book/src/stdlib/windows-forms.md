# Windows & Forms

A Qu program can have a window of its own. There are two ways to fill it:

| You want | Use |
|---|---|
| sliders, buttons, fields and plots, without writing HTML | a form: `Frame(...)` |
| a surface of your own design, drawn with HTML, SVG or a canvas | a page: `open_app(...)` |

Both work with plain `qu program.qu` and in a program made with `qu build`.
On Windows the window is the web view that is part of the system (WebView2), so
no browser is started and there is nothing to install. On macOS and Linux an
installed browser of the Chromium family (Edge, Chrome, Chromium or Brave)
shows it, without tabs and address bar and with a profile of its own; a Windows
PC without WebView2 does the same.

## Forms: `Frame`

*Forms open their own window since v0.4.52. Before, only Qu Studio showed them.*

```qu,no-run
t = linspace(0, 10, 400)
u = sin(t) + 0.25 * randn(400)

f = Frame("Smoothing")
n = f.add("slider", text="Points", min=1, max=61, step=2, value=15)
p = f.add("plot", x=t, y=u, xlabel="Time (s)", ylabel="$U$ (V)")

n.on("change", e => p.set(y=rolling_mean(u, n.value)))
f.show()
```

`Frame` makes a window, `add` puts a widget into it, `on` says what happens, and
`show` marks it as visible. The window opens when the script has reached its
last line, and `qu` ends when the last window is closed. A line after
`f.show()` therefore runs before the user has done anything; what is to happen
at the end belongs into a function given to `f.on("close", ...)`.

| Function | Signature | Description |
|---|---|---|
| `Frame` | `Frame(title, [layout="column"], [width=], [height=])` | Makes a window with the given title and returns it; it is not visible before `show()`. `layout=` is `"column"`, `"row"` or `"grid"` and arranges what is added to it. `width=` and `height=` give its size in pixels; without them it takes the size of its content. *Its own window outside Qu Studio: added in v0.4.52* |

A window or widget `w` has these methods:

| Method | What it does |
|---|---|
| `w.add(kind, name=value, ...)` | puts a widget into a frame or panel and returns it |
| `w.on(event, function)` | calls the function when something happens: a named function, or a short one as in `e => p.set(...)`. It may take the event (`e.value`, `e.type`, `e.target`) or nothing |
| `w.set(name=value, ...)` | changes one or more properties at once |
| `w.text = value`, `w.value += 1` | changes one property |
| `w.value`, `w.text`, ... | reads a property: what the user has typed or chosen, or what was set |
| `p.draw()` | on a `"plot"`: shows what the plot commands have drawn, see below |
| `w.remove()` | takes a widget, a panel with its content or a shape out of the window |
| `c.clear()` | takes out everything that is in a canvas or a panel |
| `f.show()` | shows a frame; `f.visible = false` closes it again |

These are the widgets:

| `kind` | Properties | Event |
|---|---|---|
| `"label"` | `text` | |
| `"button"` | `text` | `"click"` |
| `"slider"`, `"number"` | `text`, `value` (`min`), `min` (0), `max` (100), `step` | `"change"` |
| `"text"` | `text` (what stands above it), `value` | `"change"` |
| `"checkbox"` | `text`, `value` (true or false) | `"change"` |
| `"select"` | `text`, `options` (a list of text), `value` (the first option) | `"change"` |
| `"plot"` | `x`, `y` (NaN makes a gap), `title`, `xlabel`, `ylabel`, `equal_aspect`; or any figure, with `draw()` | `"click"` |
| `"canvas"` | `width` (600), `height` (400), `background` ("white"); shapes are drawn on it, see below | the mouse, the wheel and keys |
| `"panel"` | `title`, `layout`; groups other widgets | |
| the frame | `title`, `layout`, `width`, `height` | `"close"` |

Every widget also has `visible` and `disabled`; a property that a widget does
not have is an error. A number goes into a `text` as `"{x}"` or `"{x:.2f}"`. A
value outside `min` and `max` or not among the `options` is an error; `x` and
`y` of a plot have the same length, so change both in one `set(x=..., y=...)`
when the length changes.

A slider without `step` moves in steps of 1 when `min`, `max` and `value` are
whole numbers and `max` is at least 10 above `min`; otherwise it takes any value
between them. For a small whole number write `min=1, max=5, step=1`.

A function that changes a variable of the script says so with `global name`;
without it, the variable is a new one that ends with the function.

Several widgets can share a function, which asks `e.target` for the one that was
used. A loop variable does not tell it: when the user clicks, the loop is over
and `color` has its last value.

```qu,no-run
f = Frame("Colours", layout="row")
for color in ["crimson", "gold", "navy"]
    b = f.add("button", text=color)
    b.on("click", e => print(e.target.text))
end for
f.show()
```

A program can have several windows. One for settings is made once, shown by a
button and hidden by its own:

```qu,no-run
f = Frame("Main")
b = f.add("button", text="Settings")
l = f.add("label", text="level 3")

d = Frame("Settings")
s = d.add("slider", text="Level", value=3, max=10)
ok = d.add("button", text="OK")

function accept()
    l.text = "level {s.value}"
    d.visible = false
end function

b.on("click", e => d.show())
ok.on("click", accept)
f.show()
```

An error in a function given to `on` is printed and shown at the bottom of the
window, and the program goes on. An error in a timer ends the program, as in any
script. `exit()` ends it, too. A function runs to its end, also when the window
is closed meanwhile; until then, the window does not answer. `every` and `after`
timers run while the window is open, so a value can be measured and shown again
and again:

```qu,no-run
# monitor.qu: the last 200 values of a sensor
values = zeros(200)
f = Frame("Monitor")
p = f.add("plot", x=1 to 200, y=values, ylabel="Temperature")
now_label = f.add("label")

every 0.5 do
    v = 20 + randn()
    values = [values[1:], v]
    p.set(y=values)
    now_label.text = "{v:.2f}"
end

f.show()
```

`engine/examples/window/smoothing.qu` is a complete program with a form.

### Any figure in a form

The `"plot"` widget draws one line from `x` and `y`. For everything else, draw
as in any script and hand the figure over with `p.draw()`:

```qu,no-run
f = Frame("Low pass")
p = f.add("plot")
corner = f.add("slider", text="Corner frequency", min=2, max=500, value=50)
w = logspace(0, 3, 200)

function draw()
    semilogx(w, 1 / sqrt(1 + (w / corner.value)^2), lw=2)
    vline(corner.value)
    xlabel("Frequency (Hz)")
    ylabel("Gain")
    p.draw()
end

corner.on("change", e => draw())
p.on("click", e => corner.set(value=clamp(e.x, 2, 500)))
draw()
f.show()
```

A click on a plot gives `e.x` and `e.y` in the units of its axes, also on a
logarithmic one, and `e.panel`, the number of the panel from 0. A click outside
the axes is ignored. With `yyaxis`, `e.y` belongs to the left axis. A heatmap
and an image have no axes: there `e.x` is the column and `e.y` the row of the
cell or pixel, both from 0. *Added in v0.4.52*

### Drawing and the mouse: `"canvas"`

A canvas is a surface for shapes. `add` puts one on it and returns it, and a
shape is read and changed like a widget:

```qu,no-run
f = Frame("Drag the box")
c = f.add("canvas", width=500, height=300)
box = c.add("rect", x=40, y=40, width=120, height=70, fill="gold", radius=8)
box.on("drag", e => box.set(x=box.x + e.dx, y=box.y + e.dy))
c.on("double", e => c.add("circle", x=e.x, y=e.y, r=6, fill="crimson"))
f.show()
```

`x` goes to the right and `y` down, in pixels, from the top left corner.

| Shape | Properties |
|---|---|
| `"line"` | `x` and `y` (lists of the same length), `closed` (false) |
| `"rect"` | `x`, `y` (top left corner), `width`, `height`, `radius` (round corners), `angle` |
| `"circle"` | `x`, `y` (middle), `r` (5) |
| `"text"` | `x`, `y`, `text` (`\n` starts a new line), `size` (14), `bold`, `font`, `align` ("left", "center", "right"), `valign` ("top", "middle", "baseline", "bottom"), `angle` |
| `"image"` | `x`, `y`, `src` (the path of a PNG, JPG, SVG or GIF; a relative one starts in the current folder), `width`, `height` (without them, its own size), `angle` |
| `"path"` | `d`, an outline in the notation of SVG, as in `d="M 0 0 C 20 40 60 40 80 0"` |

Lines and outlines have `color`, `lw` (1.5), `fill` ("none") and `dash` (as in
`dash=[6, 4]`); text has `color`. All shapes have `opacity` (0 to 1), `z`
(a higher one lies on top; otherwise the later one does), `visible` and
`disabled` (the mouse goes through it). `angle` is in degrees, against the clock,
around the middle of the shape; a text turns around its `x`, `y`. When a program
writes a new picture into the same file, `img.src = file` shows it.

Many shapes fit into a list, where `set` changes them:

```qu,no-run
f = Frame("Dots")
c = f.add("canvas", width=500, height=100)
dots = [c.add("circle", x=60 * k, y=50) for k in 1 to 7]
dots[2].set(r=12, fill="gold")
for d in dots
    d.y += 10
end for
f.show()
```

| Event | When |
|---|---|
| `"down"`, `"up"` | a button is pressed, let go |
| `"drag"` | the mouse moves with a button held, also outside the canvas |
| `"move"` | the mouse moves, with a button or without |
| `"double"` | a double click |
| `"wheel"` | `e.delta` is 1 for a step away from you and -1 for one towards you |
| `"key"` | a key, on the canvas only: `e.key` is `"a"`, `"Delete"`, `"ArrowLeft"` |

The event has `e.x`, `e.y`, the way since the last one `e.dx` and `e.dy`,
`e.button` ("left", "middle", "right" or ""), `e.shift`, `e.ctrl`, `e.alt` and
`e.item`: the shape under the mouse, or `none`. While a button is held,
`e.item` stays the shape where it was pressed. A shape's own function is called
first; the canvas's is called where there is no shape or the shape has none for
this event. When the mouse is faster than the program, moves are put together:
no way is lost, and the program does not run behind.

For a picture that is drawn new each time, call `c.clear()` and add the shapes
again. It holds up to 20000 of them. *Added in v0.4.52*

`engine/examples/window/drag_fit.qu` is a complete program with a canvas: points
that are dragged, and a curve that follows.

## Pages: `open_app`

*Added in v0.4.52.* A folder with an `index.html` is the surface, a Qu function
does the work:

```qu,no-run
open_app("app", api=handler)
```

A window opens and shows `app/index.html`. When it is closed, `open_app`
returns and the script goes on. There is nothing else to set up: no port to
choose, no server to stop, no library to load in the page.

| Function | Signature | Description |
|---|---|---|
| `open_app` <br> *Changed in v0.4.54* | `open_app(folder, [api=handler], [page="index.html"], [width=1200], [height=800], [hidden=false], [single=false], [browser="auto"], [prefix="/api"], [max_body=n], [max_requests=n])` | Shows a folder's page in a window of its own and answers it with `api=`, until the window is closed; returns `none`. `folder` (string) is looked for beside the script (or the built program), then in the current folder; it may also name one page: `open_app("tool.html")`. `api=`, `prefix=` and `max_requests=` are those of `serve`; the function may stand second without a name, `open_app("app", handler)` (v0.4.54); `max_body=` (bytes) is 64 MB here. The title and the icon are the page's own (`<title>`, `<link rel="icon">`). `page=` starts with another page or a query, as in `page="index.html?export=a"`. `width=` and `height=` are the size at the first start; later the window comes back as it was left, until the program names another size. `hidden=true` shows no window, for a page that only computes or exports; it ends with `stop_server()`. On Windows the window is the web view that is part of the system (WebView2), and no browser is started. On macOS and Linux, and on a Windows PC without WebView2, it is Edge, Chrome, Chromium or Brave, whichever is found first; without one of them the page opens in the default browser and the program ends 3 seconds after the page is closed. A PC that has no browser at all is an error (v0.4.54). The window has a profile of its own, so tabs, history and sign-ins of the normal browser are not touched. On Windows a link to another site opens in the normal browser. `browser=` is `"auto"`, `"default"` (the normal browser), `"none"` (only prints the address) or the path of a browser program. Only this window can use the program: the address needs a key that is made at every start, and a request from another page or program is answered 403. What the page saves in `localStorage` is there at the next start. A second start of the same program gets a second window with its own storage; with `single=true` it brings the open window to the front instead and returns at once (on Windows; elsewhere it opens a second one). Another `page=`, also one with another query, is another window. `--sandbox` refuses `open_app`. *Added in v0.4.52* |

The handler is the one of `serve`: see [`serve`, `http_reply`, `http_file`,
`page_send` and `stop_server`](concurrency.md).

The page has an object `qu`:

```html
<!-- app/index.html -->
<title>Counter</title>
<button id="add">Add</button> <span id="n">0</span> <span id="time"></span>
<script>
  add.onclick = async () => { n.textContent = await qu.call("add", { by: 2 }); };
  qu.on("time", value => { time.textContent = value; });
</script>
```

```qu,no-run
# counter.qu
total = 0
seconds = 0

function handler(req)
    global total
    if req.name == "add"
        total = total + req.body.by
        return total
    end if
    return http_reply("no such function", status=404)
end function

every 1 do
    seconds = seconds + 1
    page_send("time", "{seconds} s")
end

open_app("app", api=handler, width=420, height=200)
print("total: {total}")
```

`await qu.call(name, data)` calls the handler with `req.name` and `req.body` and
gives back what it returns; an error in the handler is thrown in the page with
its message. `qu.on(event, function)` receives what `page_send` sends. When the
program ends, its windows close. A page of `serve` gets the same object with
`<script src="/_qu/app.js"></script>`.

**A figure in the page.** The handler draws and returns the figure as SVG, which
the page puts into an element. `figure()` begins a new one; without it, each
call would draw over the figure of the last one:

```qu,no-run
# waves.qu
function handler(req)
    if req.name == "figure"
        t = linspace(0, 1, 400)
        figure()
        plot(t, sin(2 * pi * req.body.f * t))
        xlabel("Time (s)")
        return figure_data(svg=true).svg
    end if
end function

open_app("waves", api=handler)
```

```html
<!-- waves/index.html -->
<title>Waves</title>
<input id="freq" type="range" min="1" max="10" value="2">
<div id="fig"></div>
<script>
  async function draw() { fig.innerHTML = await qu.call("figure", { f: Number(freq.value) }); }
  freq.oninput = draw;
  draw();
</script>
```

**A file from the page.** `qu.call(name, file)` sends a file, and `req.body` is
the vector of its bytes. Its name goes into the address and arrives in
`req.query`; the text of a file is sent as `await file.text()`:

```qu,no-run
# upload.qu
function handler(req)
    if req.name == "upload"
        bytes_write("copy of {req.query.name}", req.body)
        return "{length(req.body)} bytes saved"
    elseif req.name == "text"
        return "{length(lines(req.body))} lines"
    end if
end function

open_app("upload", api=handler)
```

```html
<!-- upload/index.html -->
<title>Upload</title>
<input id="pick" type="file"> <p id="out"></p>
<script>
  pick.onchange = async () => {
    const file = pick.files[0];
    out.textContent = await qu.call("upload?name=" + encodeURIComponent(file.name), file)
      + ", " + await qu.call("text", await file.text());
  };
</script>
```

One request is answered at a time, so long work belongs in the background:
`process_spawn` for another program, `spawn` for a Qu function, and a timer
that looks whether it is done and tells the page. A program that runs scripts
written by its user calls [`run_script`](file-io.md#running-another-qu-script)
in such a function.

`engine/examples/window/signal_pad.qu` is a complete program with a page.

## As a program of its own

```text
qu build smoothing.qu
```

makes `smoothing.exe`, one file that runs on a PC without Qu. What the program needs
goes in with it: the scripts it imports, the folder or the page of
`open_app("app")`, and every file named by `program_file("data/table.csv")`. A script or a module
with a mistake in it is reported, and no program is made.
*Files since v0.4.53; before, the page's folder had to lie beside the program.*

| Option | Meaning |
|---|---|
| `-o tool.exe` | another name or place for the program. Only a program is replaced; a file of another kind with that name is an error |
| `--with file`, `--with folder` | one more file or folder, as often as needed. It keeps the name it has as seen from the script; one from somewhere else keeps its own name |
| `--icon tool.ico` | the icon, an `.ico` file or a `.png` of at most 256 x 256. Without it: `<script>.ico` beside the script, else the `favicon.ico` of the page |
| `--name "Smoothing"`, `--version 1.2.0` | what Windows shows in the file's properties and in the Task Manager. The settings of the program and what its page saved are kept under this name; without it, that of the script |
| `--target linux` | a program for another system: `linux`, `linux-arm64`, `linux-static` (needs no libraries of the system), `windows` or `windows-arm64`. The `qu` of that system is loaded once from the release of the same version and kept |
| `--qu file` | begin with this `qu`, or the one in this archive of a release, instead of loading it |
| `--console`, `--no-console` | with or without a console window, see below |

`qu build` prints what is inside, and a note for everything it could not take in:

- a name that is calculated, like `program_file("day_{n}.csv")` or
  `open_app(page=p)`. Add these files with `--with`.
- a name that leads to nothing, or out of the script's folder.
- a file that is read by its plain name, like `read_csv("table.csv")`: the program
  would look for it where it is started. `read_csv(program_file("table.csv"))`
  takes it along. *(v0.4.54)*
- a picture, style or script that a page names in `src`, `href` or `url(...)` and
  that is not there.

Hidden files are left out. A single page (`open_app("tool.html")`, or
`program_file` of an `.html` file) brings the files it names and its
`favicon.ico`, not the whole folder it lies in. Two files
that would have the same name in the program are an error.

The program uses only what it carries: a page or a file of the same name that
lies beside it is not taken. To use one from there, write
`path_join(program_folder(), "table.csv")`.

At the first start the program writes its files into a folder of the user
(`Qu\programs` in the local application data of Windows). A new version gets a
folder of its own, and the old one is removed once no program uses it. What the
page saved in `localStorage` stays, as long as the program keeps its name and its
folder. A file in that folder that somebody changed is put right at the next start,
so write into `user_folder("settings")` instead. A program that was copied only in
part says so when it starts.

Who gives a program away also gives away what is inside it: put the file
`THIRD-PARTY.txt` beside it, which has the licences of the libraries in Qu. It lies
in the folder of Qu and in every release. *(v0.4.54)*

`exit(3)` ends the program with the code 3.

| Function | Signature | Description |
|---|---|---|
| `program_file` | `program_file(name)` | The full path of a file or folder that belongs to the program: inside the built program, else beside the script. `name` is as seen from the script, like `"data/table.csv"`. An error when there is none. The file is for reading: the next version of the program has its own again. *Added in v0.4.53* |
| `program_folder` | `program_folder()` | The folder in which the script or the built program lies; at the prompt the current folder. *Added in v0.4.53* |
| `user_folder` <br> *Changed in v0.4.54* | `user_folder([name="home"])` | A folder of the user, asked from the system: `"home"`, `"documents"`, `"desktop"`, `"downloads"`, `"pictures"`, `"music"`, `"videos"`, `"temp"`; or a folder that this program has for itself and that is made when it is missing: `"settings"`, and `"cache"` for files that can be made again (v0.4.54). In a path the name is enough: `"documents:/table.csv"`, see [Folders of the user](file-io.md#folders-of-the-user-documentstablecsv). *Added in v0.4.53* |

```qu,no-run
table = read_csv(program_file("data/table.csv"))
write_text(path_join(user_folder("settings"), "last.txt"), "table.csv")
```

On Windows, a program with `open_app` or `Frame` has no console window beside its
own one. `--console` keeps it, for a program that prints progress or that a batch
file has to wait for, and a script with `read_input` always keeps it. `--no-console`
takes it away from any other program. If such a program ends with an error, a
message window shows it. Started from a terminal, it prints there as usual.
*Since v0.4.52.*

## Asking for a file

| Function | Signature | Description |
|---|---|---|
| `pick_file` | `pick_file([title=], [types=], [folder=], [name=], [save=false], [many=false])` | Asks for a file with the dialog of the system and returns its path, or `none` when it was cancelled. `types="csv"` or `types=["csv", "txt"]` shows only these. `save=true` asks where to write: it warns before an existing file is chosen and adds the ending when none was typed; `name=` suggests a name. `many=true` returns a list. Called while a window of `open_app` is open, the dialog belongs to that window. Windows has the dialog built in and macOS uses its own; Linux needs `zenity` or `kdialog`. Tested on Windows only so far. *Added in v0.4.52* |
| `pick_folder` | `pick_folder([title=], [folder=])` | The same for a folder. *Added in v0.4.52* |

```qu,no-run
file = pick_file(types=["csv", "txt"], title="Measurement")
if file != none
    T = read_csv(file)
end
```

A page can ask for a path the same way: its button calls the handler, and the
handler calls `pick_file()`.
