# Interactive simulations (`sim`)

*Added in v0.4.18.*

`import sim` is a module written in Qu and shipped inside the binary. You
supply a model, a few named controls and a description of what to draw. You
get recorded runs, one self-contained animated HTML page, a `.qusim` file that
reopens the simulation, and, if you ask, a live page driven by your running
Qu process. Five worked examples use nothing else:
`catalog/qu_cart_pendulum.qu` (a cart with four inverted pendulums, an LQR
controller and a force limit), `catalog/qu_mass_spring.qu` (a mass, a spring
and a switchable damper), `catalog/qu_rlc_switch.qu` (a series RLC circuit with
a switch and a live damping ratio), `catalog/qu_quarter_car.qu` (a quarter-car
suspension over a bump and a pothole) and `catalog/qu_bicycle.qu` (a kinematic
bicycle model you steer and throttle). Studio's Loop tab ships its own
ready-made environments (`qu-studio-tauri/src/loopEnvironments.ts`); they are
a different object (fixed linear state-space plants in the Loop tab's
step-function contract, for a controller to drive) and share no definitions
with these.

## What it does

- **Records runs.** `sim_record` integrates your right-hand side with `ode45`
  at a fixed output step and stores every signal and every scene coordinate of
  every sample. Same script, same bytes.
- **Writes an animated page.** `sim_export_html` writes one `.html` file: a
  canvas with an optional mechanism drawing and one time-series panel per
  `sim_panel`, play/pause, speed, scrub, a run selector, keyboard control,
  light and dark themes, `prefers-reduced-motion`. The page contains numbers
  your Qu code computed (integers in fixed units, so it is small) and a
  player. **It contains no model: no equations and no integrator.** The page
  has to be opened in a browser; Qu does not run in one.
- **Saves the simulation.** `sim_save` writes a `.qusim` (a versioned JSON, the
  counterpart of `.qufig`) and `sim_load` reads it back. The file holds title,
  text, parameters, controls, signal names, panel layout, scene shapes, the
  initial state and all recorded runs. Unknown versions, unknown or missing
  fields and inconsistent files are errors that name the problem; `NaN` and
  infinities survive; a save, load, save cycle gives the same bytes, and a
  loaded simulation exports the same page as the original.
- **Serves a live page.** `sim_serve(s, port, max_requests)` turns your script
  into a small HTTP server for the page. The Live tab asks it for the next
  samples; **your process** applies the control values, integrates with the
  same `ode45` and the same right-hand side, and answers. The page only draws.
  Toggles, sliders, impulses and start values reach your model through
  `sim_u(name)`.

## What it does not do

- **A saved file holds no functions.** A Qu function value has no text form
  the engine can restore. `sim_load` returns the data; to re-run, bind your
  functions to it with `sim_attach(s, rhs, sigfn, scenefn, startfn)` and call
  `sim_record` again (the test suite checks this reproduces the same file
  byte for byte, given the same functions). The file does not remember which
  script it came from; there is no "open this file and re-run it by itself".
- **The exported `.html` has no Live tab.** Live needs the Qu process; without
  it the page can only replay the recorded runs.
- **`sim_serve` is not a production server.** It handles one request at a
  time, keeps one shared model state (two browser tabs fight over it), and
  `tcp_listen` binds every network interface, so the page and `/step` are
  reachable from your network while it runs. `qu run --sandbox` refuses it.
- **Impulses are live-only.** In a recorded run an impulse control is 0 unless
  you override it, and an override is held for the whole run.
- **One time step for everything.** All runs share `dt`. There is no event
  handling, no stiff solver choice, no stochastic model, no 3-D scene and no
  user-written JavaScript.
- **Measured speed is for the engine, not for the page.** The live step costs
  about 3 ms per request on the development machine; the page's frame rate
  was not measured (see the example's notes).

## The API

All names start `sim_`; a Qu module's names are not namespaced. The model `s`
is an ordinary dict returned by each call; use the functions, not `set`.

```
s = sim_new(title, rhs, y0, dt, t_end)       rhs(t, y) -> dy ; dt = output step
s = sim_about(s, text)                       the paragraph under the title
s = sim_param(s, name, value)                a number saved in the file
s = sim_bind(s, control_name, bindings)      input devices, see below
s = sim_control(s, kind, name, label, value, lo, hi, step)
s = sim_signals(s, fn, names, labels)        fn(t, y) -> vector, one per name
s = sim_panel(s, title, names, limits, dec)  limits: ((y, "label"), ...) dashed lines
s = sim_scene(s, fn, view, follow)           fn(y) -> list of shapes; see below
s = sim_start(s, fn)                         fn() -> initial state, may read "start" controls
s = sim_tolerance(s, rtol, atol, max_step)   defaults 1e-8, 1e-10, dt/2
s = sim_record(s, run_name, overrides, t_end)   overrides: (("ctl", 0), ...)
    sim_export_html(s, path)
    sim_save(s, path)        s = sim_load(path)       s = sim_attach(...)
    sim_serve(s, port, max_requests)             max_requests 0 = until Ctrl+C
    sim_u(name)                                  current value of a control
```

**Controls.** `kind` is one of

| kind | what the page shows | what `sim_u(name)` returns |
|---|---|---|
| `"toggle"` | a checkbox (`value` 1 = on) | 1 or 0 |
| `"slider"` | a slider between `lo` and `hi`; live, changes apply at once | its value |
| `"impulse"` | two buttons (left, right) and a size slider | during the 0.05 s after a click: `±` size; otherwise 0 |
| `"start"` | a slider read when the model is reset; moving it resets | its value (use it in the function given to `sim_start`) |

**Shapes** are tuples `("kind", colour, numbers...)`, colour a whole number
0 to 5, and the list must hold the same shapes in the same order on every
call. `("line", c, x1, y1, x2, y2)`, `("poly", c, x1, y1, x2, y2, ...)`,
`("chain", c, x0, y0, x1, y1, ...)` (segments in successive colours, with
joints), `("circle", c, x, y, radius)`, `("rect", c, x, y, w, h)` (x, y the
lower left corner), `("trace", c, x, y)` (a fading trail of where that point
has been). Units are yours; `view` is `[xmin, xmax, ymin, ymax]` of the
window. `follow` names a signal whose value pans the window horizontally
(`""` for a fixed window).

## Input devices (Live tab)

`sim_bind(s, control_name, ("device:input[:modifier]", ...))` maps devices to
a control. The page has one input layer for all models; there is no per-model
event code. Bindings are saved in the `.qusim` file and checked by `sim_bind`'s
grammar again in `save_sim`.

| device | binding | toggle | impulse | slider |
|---|---|---|---|---|
| keyboard | `key:<Key>[:+1\|-1][:spring]` (`<Key>` is a `KeyboardEvent.key`: `ArrowLeft`, `a`, `Space`) | press flips | `:+1`/`:-1` = right/left push | held key ramps the value at half its range per second in that direction; `:spring` returns it to its default when released |
| pointer: mouse, touch, pen | `pointer:tap` / `pointer:tap-side` / `pointer:drag-x` / `pointer:drag-y` / `pointer:wheel`, with `:inv`, `:spring` | tap flips | tap pushes left or right by the half tapped | drag sets the value from the position on the canvas; each pointer claims the first free drag binding (two thumbs, two controls); `:spring` returns it on release; the wheel adjusts by `deltaY * range / 800` (a touchpad's two-finger scroll arrives as wheel events) |
| gamepad (Gamepad API, polled once per frame) | `pad:button<N>` / `pad:axis<N>[:inv]` | rising edge flips | rising edge pushes (`:+1`/`:-1`) | the axis maps `-1..1` to the range after a 0.15 dead zone |

`start` controls cannot be bound (moving one resets the model). Losing focus
(window blur, hidden tab) releases every held key, a cancelled pointer is
released like a lifted one, and a gamepad that is unplugged mid-run is ignored.
A bound key takes the place of the page's built-in use of it.

**What was tested, and how.** The binding layer is tested with *synthetic*
events and synthetic gamepad snapshots fed to the page's own handlers (a Node
harness with a stubbed DOM; 'passed' counts are in the report of the release
that added it). No real keyboard layout, touchscreen, touchpad or gamepad was
used, so nothing here is hardware-verified; browser differences in gamepad
button numbering (the standard mapping puts the d-pad on buttons 12 to 15) are
not covered.

## Files

`save_sim(path, data)` and `load_sim(path)` are the builtins under the
module's `sim_save` and `sim_load`; their rows are in the
[file I/O chapter](file-io.md). The format is
`{"qusim":1,"sim":{title, about, dt, t_end, y0, params, controls, signals,
panels, scene, runs, source}}`; every object rejects unknown keys.

## A model of your own

```qu
import sim

function rhs(t, y)                         # a damped oscillator
    return [y[1], -sim_u("k") * y[0] - 0.4 * y[1]]
end function
function sigs(t, y)
    return [y[0], y[1]]
end function
function scene(y)
    return (("circle", 0, y[0], 0.0, 0.1),)
end function

s = sim_new("Oscillator", rhs, [1, 0], 1 / 60, 10)
s = sim_control(s, "slider", "k", "Stiffness", 9, 1, 30, 1)
s = sim_signals(s, sigs, ("x", "v"), ("x", "v"))
s = sim_panel(s, "State", ("x", "v"), (), 2)
s = sim_scene(s, scene, [-1.5, 1.5, -0.5, 0.5], "")
s = sim_record(s, "free", (), 10)
sim_export_html(s, "oscillator.html")
sim_save(s, "oscillator.qusim")
```
