# Qu Studio: AI assistant (optional, off by default)

Qu Studio can ask a language model to explain an error, fix a script, write or
rewrite code, and suggest a completion. All of that is **off until you switch it
on**. While it is off, Studio shows no AI controls (no mascot, no "Fix with AI",
no "AI Assist" button, no AI entries in the command palette, nothing on
Ctrl+Alt+Space), and the backend refuses every AI request before it builds one,
reads a key, loads a model or opens a connection.

## The switch

Open the command palette (Ctrl+Shift+P) and run **AI: Turn on**. It opens the AI
settings, which show one switch: **Enable AI assistant (off by default)**. Turn
it on, then pick a provider (Local, OpenAI or Anthropic) and, for the two hosted
ones, save an API key. The setting is stored in the AI settings file (the same one that holds the provider choice)
and survives restarts; a settings file written before this switch existed loads
as off.

When it is on, the status bar shows a chip such as `AI: Anthropic -> api.anthropic.com`
or `AI: Local`, so you can always see where requests would go.

## Turning it off

Click the chip, or run **AI: Turn off** from the command palette. It takes
effect at once: the AI controls disappear, any open AI panel closes, and a
reply that was still on its way is discarded and never applied. Later requests
are refused with `AI is off - turn it on in Settings`.

## What leaves your machine

Nothing, unless you turned the assistant on **and** chose a hosted provider.

| Provider | Where requests go | What is sent |
|---|---|---|
| Local (TinyLlama) | nowhere; runs on this machine | nothing leaves the machine. Needs a Studio build with the `llm` feature, otherwise it reports that it is unavailable |
| OpenAI | `api.openai.com` | see below |
| Anthropic | `api.anthropic.com` | see below |

For a hosted provider, each feature sends a short fixed instruction about Qu's
syntax plus:

- **Mascot chat**: your question, and the last 2000 characters of the current
  file followed by the last run's error (the error is at the end, so it is kept
  first when the text is long).
- **Fix with AI**: the last 2000 characters of the current file and the last
  600 characters of the error.
- **AI Assist (generate or transform)**: your instruction, the last 2000
  characters of the current file, and the selected text (also capped at 2000
  characters) if there is a selection.
- **Inline completion (Ctrl+Alt+Space only)**: the last 2000 characters before
  the cursor.
- **Test connection / Refresh models** in the settings: your API key goes to the
  provider in the request header, with no file content.

If a hosted request fails, Studio falls back to the local model if it is
available, and tells you that it did. Every suggestion that changes code is
shown as a diff and applied only when you click.

Your API key is saved in a plain JSON file in Studio's per-user configuration
directory (outside any project). It is never sent back to the interface and
never appears in an error message, but it is **not encrypted**.

## Not yet delivered

These are planned and are **not** in this version:

- a preview of the exact payload before it is sent;
- a per-project allow-list of files that may be sent;
- an offline mode;
- custom `base_url` profiles (Ollama, LM Studio, other compatible servers);
- keys from the operating-system keychain or an environment variable;
- a parse and unknown-name check of a suggestion before it is shown.

The `llm_load` builtin of the language itself (a local model loaded from a
script) is separate from all of this and is refused under `qu run --sandbox`.
