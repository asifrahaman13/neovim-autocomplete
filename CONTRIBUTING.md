# Contributing

Thanks for looking at [neovim-autocomplete](https://github.com/asifrahaman13/neovim-autocomplete). Changes should keep the editor responsive. Network work stays in the Rust sidecar. The Lua side must not do meaningful work on every keystroke.

```bash
git clone https://github.com/asifrahaman13/neovim-autocomplete.git
cd neovim-autocomplete
```

Pull requests go to that repository, on `main`.

## Before you start

- Neovim 0.10 or newer
- A current stable Rust toolchain (`rustc`, `cargo`)
- An API key for one supported provider if you need to exercise a live completion

Do not commit API keys, tokens, or local environment files. `.env` and `.env.*` are gitignored. Keys come from the shell (`~/.shell_env` or the environment that starts Neovim), not from a file in this repository. Do not log a key, an `Authorization` header, an `x-api-key` header, an `api-key` header, or a URL that might contain one.

## Set up a provider

Keys live in the environment. The active provider lives in Lua. A contributor's checkout uses the same split as a user install.

1. Build the sidecar from the repository root:

   ```bash
   cargo build --release -p neovim-autocomplete-sidecar
   ```

2. Load your checkout in Neovim while you work, so lazy does not use a different copy. With lazy.nvim:

   ```lua
   {
     dir = "/absolute/path/to/your/neovim-autocomplete",
     name = "neovim-autocomplete",
     lazy = false,
     config = function()
       require("neovim-autocomplete").setup({
         provider = "grok",
       })
     end,
   }
   ```

3. Put the key in `~/.shell_env` (or export it in the shell that starts Neovim). Do not paste it into `setup()`.

4. Set `provider` in `setup()` to one of `grok`, `anthropic`, `azure`, `vertex`, `bedrock`, `custom`.

5. Restart Neovim, or run `:AutocompleteReload` if the plugin was already loaded.

6. Confirm the process and the provider before typing:

   ```vim
   :AutocompletePing
   :AutocompleteStatus
   ```

   `:AutocompletePing` prints `pong` when the sidecar is up. `:AutocompleteStatus` prints the provider and model. A missing key is named in the error. The value is not.

`setup()` overrides the environment for `provider`, `model`, `api_base`, `api_key`, `auth`, and the Azure, Vertex, and region fields. `NVIM_AUTOCOMPLETE_API_KEY` overrides the provider-specific key. Leave it unset to use the key named below. If `NVIM_AUTOCOMPLETE_*` is unset, the sidecar still accepts the older `GROKPLETE_*` name.

### Grok

```bash
export XAI_API_KEY="your-xai-key"
```

```lua
require("neovim-autocomplete").setup({ provider = "grok" })
```

Default model: `grok-4.3`. Set `model = "grok-4.7"` to use that model. `grok-4.3` is sent `reasoning_effort = none`. `grok-4.7` is sent `low` because it rejects `none`. No other provider is sent `reasoning_effort`.

### Anthropic

```bash
export ANTHROPIC_API_KEY="your-anthropic-key"
```

```lua
require("neovim-autocomplete").setup({
  provider = "anthropic",
  model = "claude-sonnet-4-5",
})
```

Default model when `model` is nil: `claude-sonnet-4-5`. The call is `POST https://api.anthropic.com/v1/messages` with header `x-api-key` and `anthropic-version: 2023-06-01`.

### Azure OpenAI

```bash
export AZURE_OPENAI_API_KEY="your-azure-key"
export AZURE_OPENAI_ENDPOINT="https://YOUR_RESOURCE.openai.azure.com"
export AZURE_OPENAI_DEPLOYMENT="your-deployment-name"
```

```lua
require("neovim-autocomplete").setup({
  provider = "azure",
  azure_endpoint = "https://YOUR_RESOURCE.openai.azure.com",
  azure_deployment = "your-deployment-name",
  -- azure_api_version = "2024-10-21",
})
```

The endpoint and the deployment are both required. The deployment name is the model. Auth is the `api-key` header. Default API version is `2024-10-21`.

### Google Vertex and Gemini

Gemini API (no project):

```bash
export GEMINI_API_KEY="your-gemini-key"
```

```lua
require("neovim-autocomplete").setup({ provider = "vertex" })
```

Vertex AI:

```bash
export VERTEX_API_KEY="your-vertex-key"
export VERTEX_PROJECT="your-project-id"
export VERTEX_LOCATION="us-central1"
```

```lua
require("neovim-autocomplete").setup({
  provider = "vertex",
  vertex_project = "your-project-id",
  vertex_location = "us-central1",
  model = "gemini-2.5-flash",
})
```

`GOOGLE_API_KEY` is also accepted. The header is `x-goog-api-key`. Without `vertex_project` the call goes to the Gemini API. With a project it goes to `{location}-aiplatform.googleapis.com`. Default model: `gemini-2.5-flash`. A service-account file is not read.

### AWS Bedrock

```bash
export AWS_BEARER_TOKEN_BEDROCK="your-bedrock-api-key"
export AWS_REGION="us-east-1"
```

```lua
require("neovim-autocomplete").setup({
  provider = "bedrock",
  aws_region = "us-east-1",
})
```

`BEDROCK_API_KEY` is the same credential. Default model: `amazon.nova-lite-v1:0`. Default region: `us-east-1`, then `AWS_DEFAULT_REGION`. The call is the OpenAI-compatible Bedrock URL with `Authorization: Bearer`. Do not add SigV4 signing for IAM keys in this provider. A bearer API key is the supported credential.

### Custom OpenAI-compatible server

```bash
export NVIM_AUTOCOMPLETE_API_KEY="your-key"
export NVIM_AUTOCOMPLETE_API_BASE="http://127.0.0.1:11434/v1"
export NVIM_AUTOCOMPLETE_MODEL="qwen2.5-coder"
```

```lua
require("neovim-autocomplete").setup({
  provider = "custom",
  api_base = "http://127.0.0.1:11434/v1",
  model = "qwen2.5-coder",
  auth = "bearer", -- or "api-key" or "x-api-key"
})
```

`api_base` and `model` are required. The sidecar appends `/chat/completions` unless `api_base` already ends with that path. `auth` defaults to `bearer`.

Switching provider is a `setup()` edit plus `:AutocompleteReload`. The running sidecar does not notice a Lua change until that reload, because the provider is passed in the child environment at process start.

## Layout

| Path | Role |
|---|---|
| `lua/neovim-autocomplete/init.lua` | `setup`, commands, keymaps |
| `lua/neovim-autocomplete/config.lua` | Default options |
| `lua/neovim-autocomplete/state.lua` | Shared session table |
| `lua/neovim-autocomplete/sidecar.lua` | Process lifecycle and JSON-lines RPC |
| `lua/neovim-autocomplete/trigger.lua` | Debounce and completion requests |
| `lua/neovim-autocomplete/context.lua` | Prefix and suffix capture |
| `lua/neovim-autocomplete/ghost.lua` | Extmark rendering |
| `plugin/neovim-autocomplete.lua` | Load guard |
| `crates/neovim-autocomplete-sidecar/src/lib.rs` | Library root used by the binary and the tests |
| `crates/neovim-autocomplete-sidecar/src/main.rs` | Process entry |
| `crates/neovim-autocomplete-sidecar/src/models/` | Stdio request and response types |
| `crates/neovim-autocomplete-sidecar/src/stdio/` | Process IO loop |
| `crates/neovim-autocomplete-sidecar/src/provider.rs` | Provider id, auth, wire format, request body, SSE parse |
| `crates/neovim-autocomplete-sidecar/src/complete/` | Prompt, the one HTTP stream, output clamp |
| `crates/neovim-autocomplete-sidecar/tests/` | Every test. Grouped as `complete/`, `provider/`, `models.rs`, and `protocol.rs` |
| `docs/` | Design notes that should stay accurate |

Lua owns extmarks, keymaps, and when a request is allowed. Rust owns HTTP, SSE parsing, cancellation, and clamping model output.

## Build and test

From the repository root:

```bash
cargo test
cargo build --release -p neovim-autocomplete-sidecar
```

`cargo test` covers protocol decoding, completion clamping, and provider request construction. It does not call the network.

A provider is a `ProviderId` arm: where the key comes from, the URL, the auth header, the JSON body, and which stream parser reads a line. The HTTP loop stays in `complete::client`. Do not copy that loop per vendor.

To try the plugin, point lazy.nvim at your checkout with `dir`, as in the setup above. A normal install uses `asifrahaman13/neovim-autocomplete` and does not see uncommitted edits. Export the key for `provider` (the default is `XAI_API_KEY`), then:

```vim
:AutocompletePing
:AutocompleteStatus
```

## What to protect

Insert mode is the constraint. Neovim runs all Lua and `jobstart` callbacks on the UI thread.

Do not:

- Read the buffer or call the sidecar inside `TextChangedI`
- Queue a new `vim.defer_fn` on every change
- Parse sidecar stdout when no request is in flight
- Leave the sidecar running after disable

Do:

- On `TextChangedI`, only bump the generation, clear the ghost, and restart one timer
- Send at most one completion after `debounce_ms` of stillness
- Tag each request with a generation and drop stale output before `vim.schedule`
- Stop the timer and the process on toggle-off

If a change makes typing feel heavier, it is a bug even when the suggestion is correct.

## Protocol changes

Lua and the sidecar speak one JSON object per line on stdio. If you add or rename a method, update both sides and `docs/architecture.md` in the same change. Add a decode test when the request shape changes.

## Pull requests

Open them against [asifrahaman13/neovim-autocomplete](https://github.com/asifrahaman13/neovim-autocomplete) `main`.

- One behavior change per pull request when you can
- Describe the user-visible effect, not a file list
- Run `cargo test` and say so
- If you touch the trigger path, say how you checked that insert mode stays idle until the debounce fires
- Do not include machine-specific paths, editor screenshots of private code, or credentials

## Style

Rust: keep types explicit, errors typed with `thiserror` where the sidecar already does, and tests next to the behavior they lock. Prefer a small function over a new abstraction.

Lua: annotate public config fields. Keep `setup` the only entry a user must call. Match existing command names (`Autocomplete…`) if you add commands.
