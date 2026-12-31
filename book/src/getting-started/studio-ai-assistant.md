# Qu Studio: AI assistant (optional, off by default)

Qu Studio can ask a language model to answer questions about Qu and your code,
explain code, fix an error, look through a script for mistakes, write new code, change selected code, add comments,
write tests, and suggest how a line goes on. All of it is **off until you switch it on**. While it is off, Studio shows
no AI button, and nothing is sent anywhere.

*This page describes 0.4.52.*

## Switching it on

Open the command palette (Ctrl+Shift+P) and run **AI: Turn on**. The AI settings
open with one switch: **Use AI in Qu Studio**. Then add a service:

| Service | What it is | Key |
|---|---|---|
| Ollama | models that run on this PC, or on another computer | none |
| Anthropic | Claude models | an API key from Anthropic, who bills you |
| OpenAI | models of OpenAI | an API key from OpenAI, who bills you |
| Other server | any server with an OpenAI-style address: LM Studio, llama.cpp, vLLM, a server of your institute | if the server asks for one |

Ollama and LM Studio are found on their own when they run on this PC: press
**Add**, then **Save**. **Check and list models** tests the address and the key
and shows which models there are; it does not use any tokens.

Each service has two models: one for questions and code, and a small, quick one
for suggestions. If several services are in the list, the marked one is used.
Studio does not change to another service by itself; only when you remove the
marked one, the first of the others is marked.

Ollama also offers *cloud models* (`gpt-oss:120b-cloud`). They do not run on this
PC: Ollama sends the text on to ollama.com. Studio treats such a model like any
other service that is not on this PC.

The status bar shows where requests go, for example `AI: Ollama (this PC)` or
`AI: Anthropic (api.anthropic.com)`.

## Using it

- **Qu-bot** (the button at the lower right) answers questions. The open file,
  the selection, the last error, and the names and sizes of your variables go
  along, so "why did this fail?" works. Code in an answer can be copied or
  inserted at the cursor. **New conversation** starts afresh.
- **Fix with AI** appears next to the error of a run, while the script that
  failed is open.
- **AI Assist** (Ctrl+I) writes new code at the cursor from your description. With
  text selected it changes only the selection. **Explain** and **Add comments**
  beside it work on the selection, or on the file when nothing is selected. Add
  comments refuses an answer that changes the code itself. **Write tests** writes
  functions for the functions of the file; `qu test` runs them. The last two are
  for Qu scripts only.
- **Review** (in the AI Assist bar, or **AI: Review this file** in the palette)
  lists possible mistakes of a Qu script below the editor: the line, what goes
  wrong and when. The line number leads to the place, and **Show change** shows
  the correction, if there is one, as *before and after*. What Qu finds itself,
  such as a function that does not exist, is in the list too and marked
  *found by Qu*. A finding is left out when it quotes lines that are not in the
  file, says that a function does not exist although Qu or the file has it, or takes
  itself back; the end of the list says how many were left out.
- **Make faster** (in the AI Assist bar, or **AI: Make this file faster** in the
  palette) looks for a quicker way to the same results. Qu runs the script and
  measures each line, the model rewrites what costs the time, and Qu runs both
  versions in turn and compares the printed text, the figures, the data for files
  and the variables. Only a version with the same results that takes at least a
  tenth less time is shown, as *before and after*, with both times above it, and
  with what could not be compared. When the results differ, the model is told
  which ones and tries again, up to twice. For these runs the script starts by
  itself: without the variables of earlier runs, without network and other
  programs, and without writing files. The new version may read only the files
  that yours reads, and is stopped when it needs four times its memory (at least
  2 GB). A script that needs the network, another program or a file it writes
  cannot be measured, and Studio says so. The same goes for a script that runs
  longer than two minutes. One that takes less than 0.1 s is left as it is, and
  nothing is sent.
- **Suggestions while typing** appear in grey behind the cursor when you pause.
  Tab accepts all of it, Ctrl+Down a line, Ctrl+Right a word; Escape, or typing
  something else, dismisses it. While the list of names is open, Tab takes the
  name from the list, and Tab again the rest of the suggestion.
  **Ctrl+Alt+Space** asks for one at any place. Before a suggestion
  is shown, Qu checks it: one with a function or option that does not exist is
  dropped. With a service on this PC this is on; for a service elsewhere it
  is off until you tick **Suggest while typing** in its settings, because each
  pause sends a request. They start there when you have agreed to the first
  request of the session, for example with Ctrl+Alt+Space.

A fix, new code and a changed selection are shown as *before and after*. Nothing
changes until you press **Apply**, and Ctrl+Z takes it back. If you have edited
the file in the meantime, the suggestion is refused, because it no longer fits.

Qu checks new, changed and corrected code before you see it. If a function, an
option or a variable in it does not exist, the model is told and writes it
again, up to twice. What is still wrong after that stands above the suggestion.
In an answer of Qu-bot, unknown functions are named below it.

The answer appears while it is written, and **Stop** ends it. The first answer
of a large model on your own PC can take a minute or more, because the model has
to be loaded first.

The check finds what does not exist, not what is calculated wrongly. Run the
code and look at the result before you rely on it.

## What is sent

Only what a request needs, and only to the service you have chosen:

| Request | Content |
|---|---|
| Question, Explain | your question, the conversation so far, the open file, the selection, the last error, and names, types and sizes of the variables (never their values) |
| Fix with AI | the whole open file and the error |
| Review | the whole open file and what Qu found in it |
| Make faster | the whole open file and the time of each line and function; for another try the names of the results that differed, not their values, or the error of the new version. Quoted text in it that is not in the script is taken out; it can still name a column or a number of your data |
| New code, Write tests | your description and the open file |
| Change the selection, Add comments | your instruction, the selection and the open file |
| Correction | the request again, the answer, and what Qu found wrong with it |
| Suggestion | up to 6000 characters before the cursor, up to 2000 after it, and how the functions near the cursor are called |

A short description of Qu and the call forms of functions that fit the request
go with each of them. Of a very long file (above 60,000 characters) lines far
from the cursor are left out where they are only background, and Studio tells
you so. A file to fix is always sent whole. If it is too long for a model of
Ollama, Studio says so and sends nothing. Another service refuses it itself, and
Studio shows what it says; when a server read far less than was sent, a note
beside the answer says so.

Before the first request of a session to a service that is **not on this PC**,
Studio shows the exact text and the address. None of your text leaves before you
press **Send**. After that, further requests to the same address go out without
a question. The AI settings list them under **What was sent**, with their full
text and the tokens they used: the last 50 of the session, and the last 10
suggestions.

For services that are not on this PC you can set a **daily limit** in tokens in
the AI settings. The next request after the limit is refused.

## Keys

A key is kept in the key store of the system: the Windows Credential Manager, the
macOS Keychain, or the Secret Service of a Linux desktop. (Only Windows has been
tested.) Studio also reads `OPENAI_API_KEY` and `ANTHROPIC_API_KEY`, or a variable
you name under **More options**. A key is sent only to the address it was entered
for, and only over https or to this PC. When you change the address of a service,
enter its key again.

Up to 0.4.51 keys were in a plain file. The first start of 0.4.52 moves them to
the key store and deletes that file.

## Switching it off

Click `AI: ...` in the status bar, or run **AI: Turn off**. It counts at once:
the AI controls disappear and a running answer is stopped.

The `llm_load` function of the language itself (a local model in a script) has
nothing to do with these settings.
