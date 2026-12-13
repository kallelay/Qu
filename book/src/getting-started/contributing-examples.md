# Contributing examples

Every code block in the course must be known to run. A test checks it.
This page says how the test reads your blocks, so you can write blocks it
understands.

## Run the check

From the repository root, after building the engine:

```
bash tools/check_course_blocks.sh
```

It checks the chapters in `book/src/getting-started/` and
`book/src/course-dsp/`. Pass part of a chapter name to check only that
chapter, for example `bash tools/check_course_blocks.sh start-here`. It
prints, for each chapter, how many blocks it ran, how many passed and
failed, and how many were skipped. For each failure it prints the chapter,
the line in the Markdown file, and the first line of the error. The exit
code is 0 only when every block did what its tag says.

## How blocks run

The blocks of one chapter run in order, as **one script**, in an empty
temporary folder. A later block can use a variable, a function or a file
an earlier block made. That is how a reader meets them too.

## Tags

The tag goes after the language name on the opening fence line, separated
by a space.

| Opening fence | Meaning |
|---|---|
| `` ```qu `` | Runs. Must finish without an error. |
| `` ```qu no-run `` | Shown, never run. For text that cannot run on the test machine: a file the reader must supply, a serial port, a Studio-only helper. Say why in the sentence next to it. |
| `` ```qu fails `` | Must stop with an error. For blocks that teach an error message. |
| `` ```error `` | Put it straight after a `fails` block. The first line of its text must appear in the real error. |
| `` ```bash ``, `` ```text ``, or no language | Not Qu, so never run. Use these for shell commands and for the output a block prints. |

The older spellings `qu,ignore` and `qu no_run` still mean the same as
`no-run`.

## Rules of thumb

- Prefer a block that runs over a tagged one. Make the data on the spot,
  as [From Zero](from-zero.md) does, rather than reading a file.
- A `no-run` block hides its code from the test. Use it only when you must.
- Output shown under a block is not compared with what the block prints.
  If you quote an output, run the block yourself and copy what it printed.
