# Course Map

Qu has a lot of pages. This one tells you which to read first, and in
what order. It is a ladder with five steps. You start on the step that
fits you and climb only as far as you need.

## Where do I start?

Answer three questions, in this order. Stop at the first "yes".

1. **Have you never written a program, even a small one?** Start at
   **Level 1**. Today that means [Start Here](start-here.md).
2. **Have you written programs before, but never used Qu, and you want to
   measure, plot or filter data?** Start at **Level 2**, with the
   [Quickstart](quickstart.md).
3. **Do you program for a living and want the shortest path from `cargo
   build` to a working fit and figure?** Start at **Level 4**, with
   [From Zero](from-zero.md).

If none of these fit, begin at Level 2. It is the middle of the ladder,
and every other step is a short walk from it.

## The ladder

| Level | Who it is for | After it you can | Pages that exist today |
|---|---|---|---|
| **1. Absolute Beginners** | People who have never programmed and may never have used a terminal. | Use Qu as a calculator that remembers, and draw your first graph. | *Planned: a book for Absolute Beginners, not written yet.* Until it exists, [Start Here](start-here.md) is the closest page. It assumes no programming, but it does use a terminal. |
| **2. Foundations** | People who can follow a recipe in code and want the whole language, in small pieces. | Write scripts with variables, vectors, loops, functions and plots, and read an error message. | [Quickstart](quickstart.md), [Book 1: Fundamentals](book1-fundamentals.md) |
| **3. Working Scientist** | People with measurements to clean, filter, fit and plot. | Transform and filter a signal, work with matrices, fit curves, estimate and optimize, and run machine-learning and control experiments. | [Book 2: Numerics, DSP & Linear Algebra](book2-numerics-dsp.md), [Book 3: Specialized Domains](book3-specialized.md), [Studio: the Fit tab](studio-fit-tab.md), [Studio: the Loop tab](studio-loop-tab.md), [Studio: the Machine Learning lab](ml-lab.md), the [DSP course](../course-dsp/00-overview.md) (24 lessons) |
| **4. Developer** | People who already program. This is the fast track: it skips the hand-holding. | Build the engine, run a script, and go from a generated signal to a fitted model and a publishable figure in one session. | [From Zero](from-zero.md) |
| **5. Expert** | People who know Qu and want to push it: speed, units, modules, extending it, packaging. | *Planned: an Expert track, not written yet.* | None yet. For now, read the reference pages below. |

Levels 2 and 3 overlap on purpose. Book 1 teaches the language, and Books 2
and 3 use it on real problems. You can read Book 2 as soon as Book 1 feels
comfortable.

## Reference pages

These are not steps. You look things up in them, at any level.

- [Standard library overview](../stdlib/overview.md): every built-in
  function, grouped by topic.
- [Language specification](../language-reference/spec.md): the exact rules
  of the language.
- [Performance and optimization](../performance.md): measured timings and
  what makes a script fast.

## Check that you have Qu

Whatever level you start on, you need Qu installed. This one line, typed
into `qu repl` or saved in a file and run with `qu run`, tells you that it
works:

```qu
print("Qu works: 2 + 3 = {2 + 3}")
```

It prints `Qu works: 2 + 3 = 5`.

## For people who write these pages

Every code block in the course is run by a test before a release. If you
add a block, read [Contributing examples](contributing-examples.md).
