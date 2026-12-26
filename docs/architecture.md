# Architecture

neovim-autocomplete.nvim is two programs. Neovim loads the Lua plugin. The plugin starts `neovim-autocomplete-sidecar` and speaks newline-delimited JSON on the child's stdin and stdout. The sidecar is the only component that opens a network connection.

```
insert mode
    |
    |  one uv timer (insert only)
    v
Lua plugin  -- JSON lines -->  neovim-autocomplete-sidecar  -- HTTPS -->  configured provider
    ^                              |
    |         JSON lines           |  SSE stream
    +------------------------------+
    |
    v
extmark ghost text
```

## Why a sidecar

Neovim executes Lua, autocmds, and job callbacks on the UI thread. A chat completion is hundreds of milliseconds to several seconds. Doing that HTTP work in Lua, or in-process through FFI, either blocks the editor or still delivers every socket chunk onto the same thread.

A separate process gives three properties:

- The TLS and HTTP stack cannot stall redraw except when Lua chooses to read a line.
- A crash or a hung request dies with the process. `:AutocompleteToggle` stops that process.
- The API key lives in the child environment, not in the buffer.

An in-process Rust library would still need Lua for extmarks and maps, and a fault in the HTTP stack would take the editor down. The sidecar is the smaller risk.

There is no public Cursor tab-completion API. `provider.rs` turns one prompt into the HTTP request for the configured backend. Grok, Azure, Bedrock API keys, and custom endpoints use OpenAI chat-completions SSE. Anthropic uses the Messages API. Vertex and Gemini use `streamGenerateContent`. The sidecar has one HTTP loop.

## What Lua is allowed to do

`InsertEnter`, `TextChangedI`, `TextChangedP` (popup menu open), and `CursorMovedI` only increment a generation, drops in-flight UI callbacks, clears the ghost, and restarts one libuv timer. It does not read the buffer and it does not talk to the sidecar.

When that timer fires after `debounce_ms` (default 200) and the generation is still current, Lua captures prefix and suffix and sends one `complete` request.

A request is tied to the cursor position and `changedtick` it was made at. Moving the cursor drops it, and in insert mode asks again for the new position.

`InsertLeave`, `BufLeave`, and `TextChanged` stop the timer, invalidate the generation, cancel the in-flight id, and clear the ghost.

Disable (`<leader>tg` or `:AutocompleteToggle`) stops the timer, clears autocmds, deletes the ghost, and `jobstop`s the sidecar. A flag alone is not enough: stdout callbacks would keep arriving on the UI thread.

The sidecar is not started at `setup()`. It starts on the first `ping` or `complete`.

## Context

`lua/neovim-autocomplete/context.lua` reads a window of the current buffer around the cursor. It returns:

| Field | Meaning | Cap |
|---|---|---|
| `prefix` | Text before the insertion point, starting on a whole line | `max_prefix` (8000 bytes) |
| `suffix` | Text after it, ending on a whole line | `max_suffix` (2500 bytes) |
| `header` | Start of the file (imports), when `prefix` does not reach it | 40 lines, 1500 bytes |
| `indent` | `tabs` or `N spaces` | |
| `diagnostics` | Diagnostics within 5 lines of the cursor | 5 entries, 200 bytes each |
| `filetype` | Current buffer filetype | |
| `filepath` | Buffer name, relative to the working directory or `~` | |
| `max_tokens` | Output budget | `max_tokens` (1024 by default; sidecar clamps to 32–1024) |

In normal mode the insertion point is after the character under the cursor. All of these fields are sent to the provider. Other files, LSP symbols, and treesitter scopes are not included.

## Ghost text

`lua/neovim-autocomplete/ghost.lua` stores one extmark in the `neovim_autocomplete_ghost` namespace. The first line is `virt_text` with `virt_text_pos = "inline"`, so the suggestion is drawn after the cursor rather than painted over the cell being edited. Extra lines use `virt_lines`. For a multi-line suggestion with text after the cursor, that text is covered on the first line and drawn after the last one, which is where accept puts it.

The highlight is `AutocompleteGhost` (light foreground, italic, no background). A background color on this mark reads as a dark flash when the mark is created and deleted.

Accept (`Alt-l` by default) inserts the stored text at the position it was requested for and moves the cursor to the end. Dismiss (`Ctrl-]`) drops the mark and invalidates the generation.

Streaming updates call `show` again with the same extmark id so the mark is replaced in place. Updates are applied only when the response generation still matches the current edit generation and the plugin is enabled. Stale lines are discarded in the stdout callback before `vim.schedule`.

## Sidecar

`crates/neovim-autocomplete-sidecar` is a Tokio binary.

| Module | Responsibility |
|---|---|
| `models` | Request and response types for the stdio protocol |
| `stdio` | Read stdin, write stdout, track cancel channels |
| `config` | Timeouts, and the resolved provider settings |
| `provider` | Key selection, URL, auth header, body, SSE line parser |
| `complete::prompt` | System prompt and prefix/suffix truncation |
| `complete::client` | Pooled `reqwest` client, stream read, cancel via `tokio::select!` |
| `complete::clamp` | Strip fences and prefix overlap, cap length |

`Config::from_env` does not fail the process when the key is missing. `ping` still works. `complete` returns an error string that names the missing key.

The HTTP client uses a connection pool, TCP nodelay, a 5 s connect timeout, and a 45 s request timeout. Temperature is 0.2. `reasoning_effort` is sent only to Grok: `none` when the model name contains `4.3` or `non-reasoning`, otherwise `low`. `grok-4.7` rejects `none` and defaults to high reasoning, which is too slow for inline completion. Bedrock is called with a bearer API key on the OpenAI-compatible chat completions URL. IAM SigV4 credentials are not accepted. A Vertex API key with `VERTEX_PROJECT` calls the regional publisher endpoint; without a project the same key calls the Gemini API.

A new `complete` cancels every in-flight completion. The Lua side also only keeps the latest generation, so a late final line cannot paint over a newer edit.

### Prompt

The system message tells the model that its reply replaces one `<CURSOR>` marker byte for byte, including newlines and indentation, and must not repeat surrounding code.

The user message carries the file type and path, indent unit, file header, and diagnostics, then the code with the marker at the insertion point:

```text
<CODE>
…text before cursor…<CURSOR>…text after cursor…
</CODE>
```

The sidecar truncates the prefix to its tail and the suffix to its head so the cursor neighborhood survives the cap.

### Clamp

Leading newlines and indentation are kept. Markdown fences and an echoed `<CURSOR>` are removed. Text repeated from before the cursor is stripped when it starts on a token boundary and is at least three characters or the whole current line. When only closers and punctuation follow the cursor on its line (auto-pairs), the model is not shown them. If its insertion closes those brackets or quotes itself, the response's `replace` field says how many bytes after the cursor accept removes. Lines repeated from below the cursor are dropped. A body returned without its line break after `:` or `{` gets one, and a `;` before a closing bracket is removed. The result is capped at 8000 characters.

### Partial events

While tokens arrive, the sidecar emits the same response id with `done: false` and the text so far. The final line sets `done: true`. Lua keeps the callback registered until `done` is not false, and ignores the line when its generation is stale.

## Stdio protocol

One JSON object per line, both directions. Lua must `chansend` a string ending in `\n`. Passing a list makes Neovim add a second terminator and the sidecar rejects the line.

Requests:

```json
{"id":"1","method":"ping"}
{"id":"2","method":"complete","params":{"prefix":"fn add(a: i32, b: i32) -> i32 {\n    ","suffix":"\n}\n","filetype":"rust","filepath":"lib.rs","max_tokens":1024}}
{"id":"2","method":"cancel"}
{"id":"3","method":"shutdown"}
```

`cancel` uses the id of the `complete` to abort, not a new id.

Responses:

```json
{"id":"1","ok":true,"result":{"pong":true}}
{"id":"2","ok":true,"result":{"text":"a + b","provider":"grok","done":false}}
{"id":"2","ok":true,"result":{"text":"a + b","provider":"grok","done":true}}
{"id":"2","ok":false,"error":"cancelled"}
```

Stdout is the protocol. Logs go to stderr. The Lua stderr handler notifies only while the plugin is enabled.

## Defaults that matter

| Setting | Default | Why |
|---|---|---|
| `provider` | `grok` | Which credential and wire format to use. The response `provider` field is this id |
| `model` | provider default (`grok-4.3` for Grok) | Grok's `grok-4.3` accepts `reasoning_effort = none`, so the first token is not stuck behind a long reasoning pass |
| `debounce_ms` | 200 | One request after a pause, not one request per character |
| `max_tokens` | 1024 | Upper bound for a completion. The sidecar clamps it to 32–1024 |

## Out of scope

Chat panels, agents, local weights, multi-file edit prediction, and an nvim-cmp source are not part of this design. Context is the current buffer window only.
