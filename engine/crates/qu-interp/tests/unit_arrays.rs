//! v0.4.31: arrays with units are ordinary values, and signal generators
//! do not invent missing arguments.

use qu_interp::{display_value, Interp};

fn show(src: &str, name: &str) -> String {
    let mut it = Interp::new();
    if let Err(err) = it.run(src) {
        panic!("{src}\n-> {}", err.msg);
    }
    display_value(it.get(name).unwrap_or_else(|| panic!("no `{name}` after {src}")))
}

#[track_caller]
fn is(src: &str, name: &str, want: &str) {
    assert_eq!(show(src, name), want, "{src}");
}

#[track_caller]
fn fails(src: &str, part: &str) {
    let mut it = Interp::new();
    match it.run(src) {
        Ok(_) => panic!("should fail: {src}"),
        Err(err) => assert!(err.msg.contains(part), "{src}\n-> {}", err.msg),
    }
}

const X: &str = "x = [1 V, 2 V, 3 V]\n";

#[test]
fn str_and_interpolation_show_the_unit() {
    is(&format!("{X}s = str(x)"), "s", "[1, 2, 3] V");
    is(&format!("{X}s = \"{{x}}\""), "s", "[1, 2, 3] V");
    is(&format!("{X}s = \"x: \" + x"), "s", "x: [1, 2, 3] V");
}

#[test]
fn indexing_keeps_the_unit() {
    is(&format!("{X}y = x[1]"), "y", "2 V");
    is(&format!("{X}y = x[end]"), "y", "3 V");
    is(&format!("{X}y = x[0:1]"), "y", "[1, 2] V");
    is(&format!("{X}y = x[x > 1.5 V]"), "y", "[2, 3] V");
    let m = "A = [1 V, 2 V; 3 V, 4 V]\n";
    is(&format!("{m}y = A[1, 0]"), "y", "3 V");
    is(&format!("{m}y = A[0, :]"), "y", "[1, 2] V");
    is(&format!("{m}y = A[:, :]"), "y", "[1, 2; 3, 4] V");
}

#[test]
fn element_assignment_converts_or_refuses() {
    is(&format!("{X}x[0] = 500 mV"), "x", "[0.5, 2, 3] V");
    is(&format!("{X}x[end] += 1 V"), "x", "[1, 2, 4] V");
    is(&format!("{X}x[0:1] *= 2"), "x", "[2, 4, 3] V");
    is(&format!("{X}x[x > 1 V] = 0 V"), "x", "[1, 0, 0] V");
    is("A = [1 V, 2 V; 3 V, 4 V]\nA[1, :] = [7 V, 8 V]", "A", "[1, 2; 7, 8] V");
    fails(&format!("{X}x[0] = 5 A"), "different quantities");
    fails(&format!("{X}x[0] = 5"), "has no unit");
    fails(&format!("{X}x[0] *= 2 V"), "plain number");
    fails("x = [1, 2]\nx[0] = 5 V", "has no unit");
    fails("x = [1, 2; 3, 4]\nx[0, 0] = 5 V", "has no unit");
    // the way to make an empty unit array to fill
    is("x = zeros(2) * 1 V\nx[0] = 5 V", "x", "[5, 0] V");
}

#[test]
fn loops_and_lengths() {
    is(&format!("{X}s = 0 V\nfor v = x\n  s = s + v\nend for"), "s", "6 V");
    is(&format!("{X}n = length(x)"), "n", "3");
    is("A = [1 V, 2 V; 3 V, 4 V]\ns = shape(A)", "s", "[2, 2]");
}

#[test]
fn joining() {
    is(&format!("{X}y = [x, 4 V]"), "y", "[1, 2, 3, 4] V");
    is("y = [[1 V], [2 mV]]", "y", "[1, 0.002] V");
    is(&format!("{X}y = append(x, 4 V)"), "y", "[1, 2, 3, 4] V");
    is("y = append([], 4 V)", "y", "[4] V");
    is(&format!("{X}y = where(x > 1 V, x, 0 V)"), "y", "[0, 2, 3] V");
    is(&format!("{X}y = cat(2, x, [4 V])"), "y", "[1, 2, 3, 4] V");
    fails(&format!("{X}y = [x, 4 A]"), "mixes V and A");
    fails(&format!("{X}y = [x, [4, 5]]"), "without one");
    fails(&format!("{X}y = append(x, 4)"), "no unit");
    fails(&format!("{X}y = append(x, 4 A)"), "cannot mix");
    fails("y = append([1, 2], 4 V)", "no unit");
}

#[test]
fn reductions() {
    let x = "x = [1 V, -2 V, 4 V]\n";
    is(&format!("{x}y = sum(x)"), "y", "3 V");
    is(&format!("{x}y = mean(x)"), "y", "1 V");
    is(&format!("{x}y = min(x)"), "y", "-2 V");
    is(&format!("{x}y = max(x)"), "y", "4 V");
    is(&format!("{x}y = abs(x)"), "y", "[1, 2, 4] V");
    is(&format!("{x}y = diff(x)"), "y", "[-3, 6] V");
    is(&format!("{x}y = abs(x[1])"), "y", "2 V");
    is(&format!("{x}y = max(x[0], x[2])"), "y", "4 V");
    is(&format!("{x}y = max(x, 0 V)"), "y", "[1, 0, 4] V");
    is(&format!("{x}y = argmax(x)"), "y", "2");
    is("y = var([1 V, 3 V]) / (1 V * 1 V)", "y", "2");
    fails(&format!("{x}y = max(x, 0)"), "no unit");
    fails(&format!("{x}y = sin(x)"), "sin needs a dimensionless or angle value");
    fails(&format!("{x}y = sqrt(x)"), "x / (1 V)");
    fails(&format!("{x}y = fft(x)"), "could not keep the unit");
}

#[test]
fn axis_reductions_on_a_unit_matrix() {
    let a = "A = [1 V, 2 V; 3 V, 4 V]
";
    is(&format!("{a}y = sum(A, axis=0)"), "y", "[4, 6] V");
    is(&format!("{a}y = mean(A, axis=1)"), "y", "[1.5, 3.5] V");
    is(&format!("{a}y = max(A, axis=0)"), "y", "[3, 4] V");
    is(&format!("{a}y = argmax(A, axis=0)"), "y", "[1, 1]");
    fails(&format!("{a}y = prod(A, axis=0)"), "could not keep the unit");
}

#[test]
fn arithmetic_and_comparison() {
    is(&format!("{X}y = x + 1 V"), "y", "[2, 3, 4] V");
    is(&format!("{X}y = x + x"), "y", "[2, 4, 6] V");
    is(&format!("{X}y = x - 500 mV"), "y", "[0.5, 1.5, 2.5] V");
    is(&format!("{X}y = 2 * x"), "y", "[2, 4, 6] V");
    is(&format!("{X}y = x / 2"), "y", "[0.5, 1, 1.5] V");
    is(&format!("{X}y = -x"), "y", "[-1, -2, -3] V");
    is(&format!("{X}y = x * (2 A)"), "y", "[2, 4, 6] W");
    is(&format!("{X}y = x ./ (2 A)"), "y", "[0.5, 1, 1.5] Ohm");
    is(&format!("{X}y = x / (1 V)"), "y", "[1, 2, 3]");
    is(&format!("{X}y = x / x"), "y", "[1, 1, 1]");
    is("y = [1, 2] * 1 V", "y", "[1, 2] V");
    is("y = 5 V * [1, 2]", "y", "[5, 10] V");
    is(&format!("{X}y = x > 2 V"), "y", "[F, F, T]");
    is(&format!("{X}y = x == x"), "y", "[T, T, T]");
    fails(&format!("{X}y = x + 1"), "plain number");
    fails(&format!("{X}y = x > 1"), "plain number");
    fails(&format!("{X}y = x + 1 A"), "dimensions");
    fails(&format!("{X}y = x + [1, 2, 3]"), "plain number");
}

#[test]
fn compound_assignment_and_transpose() {
    is(&format!("{X}x += 1 V
x *= 2"), "x", "[4, 6, 8] V");
    is(&format!("{X}x -= x"), "x", "[0, 0, 0] V");
    // a failed update leaves the variable alone
    is(&format!("{X}try
  x += 1
catch err
end try"), "x", "[1, 2, 3] V");
    is("A = [1 V, 2 V; 3 V, 4 V]
y = A'", "y", "[1, 3; 2, 4] V");
    is("A = [1 V, 2 V; 3 V, 4 V]
y = transpose(A)", "y", "[1, 3; 2, 4] V");
}

#[test]
fn conversion_with_in() {
    is(&format!("{X}y = x in mV"), "y", "[1000, 2000, 3000] mV");
    is(&format!("{X}y = (x in mV) + 1 V"), "y", "[2, 3, 4] V");
    is(&format!("{X}y = (x in mV)[0]"), "y", "1000 mV");
    is(&format!("{X}x = x in mV\nx[0] = 2 V"), "x", "[2000, 2000, 3000] mV");
    // scalars too: this gave 5001 before
    is("y = (5 V in mV) + 1 V", "y", "6 V");
    is("y = (5 V in mV) > 100 V", "y", "false");
}

#[test]
fn temperatures() {
    let t = "t = [20 degC, 30 degC]\n";
    is(&format!("{t}y = t[1]"), "y", "30 degC");
    is(&format!("{t}y = t + 5"), "y", "[25, 35] degC");
    is(&format!("{t}y = t - 20 degC"), "y", "[0, 10]");
    is(&format!("{t}y = mean(t)"), "y", "25 degC");
    is(&format!("{t}t[0] = 32 degF"), "t", "[0, 30] degC");
    fails(&format!("{t}y = t * 2"), "temperature");
    fails(&format!("{t}y = sum(t)"), "temperatures");
}

#[test]
fn signal_keeps_the_sample_unit() {
    is(&format!("{X}s = signal(x, 10 Hz)\nu = s.unit"), "u", "V");
}

#[test]
fn save_and_data_files_keep_the_unit() {
    let dir = std::env::temp_dir().join(format!("qu_unit_arrays_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let d = dir.to_string_lossy().replace('\\', "/");
    is(&format!("{X}save(\"{d}/w.quw\", x)\nx = 0\nload(\"{d}/w.quw\")"), "x", "[1, 2, 3] V");
    for ext in ["json", "csv", "bin"] {
        is(&format!("{X}write_data(\"{d}/a.{ext}\", x)\ny = read_data(\"{d}/a.{ext}\")"), "y", "[1, 2, 3] V");
    }
    fails(&format!("{X}write_data(\"{d}/a.npy\", x)"), "unit");
    fails(&format!("{X}write_csv(\"{d}/b.csv\", x)"), "unit");
    let _ = std::fs::remove_dir_all(dir);
}

// ---- signal generators ----

#[test]
fn generators_need_their_arguments() {
    fails("y = sine(5, 100)", "missing the length");
    fails("y = sine(5)", "missing `fs`");
    fails("y = sine()", "missing `freq`");
    fails("y = square(5, 100)", "missing the length");
    fails("y = square()", "missing `freq`");
    fails("y = sawtooth(5, 100)", "missing the length");
    fails("y = triangle(5, 100)", "missing the length");
    fails("y = chirp(1, 10, 100)", "missing the length");
    fails("y = sweep(1, 10)", "missing `fs`");
    fails("y = multisine([5], [1], 100)", "missing the length");
    fails("y = multisine([5], [1])", "missing `fs`");
    fails("y = impulse()", "missing `n`");
    fails("y = pwm([0.5, 0.5])", "missing `carrier_freq`");
    fails("y = pwm([0.5, 0.5], 10)", "missing `fs`");
}

#[test]
fn duration_gives_the_length() {
    is("n = length(sine(50 Hz, 1 kHz, duration=20 ms))", "n", "20");
    is("n = length(sine(50, 1000, duration=0.02))", "n", "20");
    is("n = length(square(5, 100, duration=1 s))", "n", "100");
    is("n = length(sawtooth(5, 100, duration=1 s))", "n", "100");
    is("n = length(triangle(5, 100, duration=1 s))", "n", "100");
    is("n = length(chirp(1, 10, 100, duration=1 s))", "n", "100");
    is("n = length(multisine([5 Hz, 10 Hz], [1, 1], 100 Hz, duration=1 s))", "n", "100");
    is("n = length(pwm(sine(1, 100, 100), 10))", "n", "100");
    fails("y = sine(50, 1000, 20, duration=20 ms)", "not both");
    fails("y = sine(50, 1000, n=20, duration=20 ms)", "not both");
    fails("y = sine(50, 1000, 20 ms)", "duration=");
    fails("y = sine(50, 1000, duration=20 V)", "is a time");
    fails("y = sine(50, 1 ms, 10)", "is a frequency");
    fails("y = sine(50, 1000, -5)", "0 or more");
}

#[test]
fn units_that_cancel_leave_plain_numbers() {
    let mut it = qu_interp::Interp::new();
    it.run(
        "a = 10 Hz * 2 s\nt = (0 to 3) / (4 Hz)\nc = cos(2*pi*1 Hz*t)\n\
         d = t * 2 Hz\nn = length(c)",
    )
    .unwrap();
    let show = |name: &str| qu_interp::display_value(it.get(name).unwrap());
    assert_eq!(show("a"), "20");
    assert_eq!(show("d"), "[0, 0.5, 1, 1.5]");
    assert_eq!(show("n"), "4");
}
