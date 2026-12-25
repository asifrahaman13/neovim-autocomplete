# neovim-autocomplete





<img width="1000" height="415" alt="Screenshot From 2026-12-09 15-04-05" src="https://github.com/user-attachments/assets/55a96e5a-4157-47bd-99f1-c0625eb11865" />




Ghost-text autocomplete for Neovim. A Lua plugin draws the suggestion. A Rust sidecar calls the provider you choose and streams the completion back over stdio.

Typing stays on Neovim's main thread. The model call does not.

Grok, Anthropic, Azure OpenAI, Google Vertex, AWS Bedrock, and any OpenAI-compatible endpoint are supported. Grok is the default provider.

## Requirements

- Neovim 0.10 or newer
- Rust stable (`cargo`)
- An API key for the one provider you turn on

## Install

Repository: [github.com/asifrahaman13/neovim-autocomplete](https://github.com/asifrahaman13/neovim-autocomplete)

With [lazy.nvim](https://github.com/folke/lazy.nvim):

```lua
{
  "asifrahaman13/neovim-autocomplete",
  build = "cargo build --release -p neovim-autocomplete-sidecar",
  lazy = false,
  config = function()
    require("neovim-autocomplete").setup({
      provider = "grok",
    })
  end,
}
```

`build` produces `target/release/neovim-autocomplete-sidecar`. The plugin looks there first, then `target/debug/`.

To build from a checkout instead:

```bash
git clone https://github.com/asifrahaman13/neovim-autocomplete.git
cd neovim-autocomplete
cargo build --release -p neovim-autocomplete-sidecar
```

Restart Neovim after the first install. After later changes to `setup()` or to the key file, run `:AutocompleteReload`.

## Where to put settings

Two places. Do not put an API key in the Lua file.

| What | Where |
|---|---|
| API keys and cloud endpoints you already keep for other tools | `~/.shell_env`, or the environment that starts Neovim |
| Which provider is active, the model, and plugin options | `require("neovim-autocomplete").setup({ ... })` in your plugin spec |

`~/.shell_env` is read when Neovim itself did not inherit the variable. Only `export NAME=value` lines for known names are imported. A value already set in Neovim wins over the file.

`setup()` wins over the environment for `provider`, `model`, `api_base`, `api_key`, `auth`, `azure_endpoint`, `azure_deployment`, `azure_api_version`, `vertex_project`, `vertex_location`, and `aws_region`. Leave a field nil to keep the environment value or the provider default.

`NVIM_AUTOCOMPLETE_API_KEY`, or `api_key` inside `setup()`, overrides the provider-specific key. Leave it unset when you want `XAI_API_KEY`, `ANTHROPIC_API_KEY`, and the others to apply.

Older `GROKPLETE_*` variables are still read if the `NVIM_AUTOCOMPLETE_*` variable is unset.

## Use

Enter insert mode and pause. After the debounce (200 ms by default) a suggestion is drawn after the cursor.

| Action | Default |
|---|---|
| Accept | `Alt-l` |
| Dismiss | `Ctrl-]` |
| Toggle | `<leader>tg` |
| Complete now | `<leader>aa` |
| Reload | `<leader>ar` |

`<leader>` is `mapleader` (often Space). Toggle, complete-now, and reload are normal-mode maps.

| Command | Effect |
|---|---|
| `:AutocompleteToggle` | Enable or disable completions and stop the sidecar when disabling |
| `:AutocompleteComplete` | Request a completion at the cursor |
| `:AutocompleteStatus` | Print enabled state, job id, provider, model, and whether ghost text is visible |
| `:AutocompletePing` | Round-trip the sidecar |
| `:AutocompleteReload` | Restart Lua and the sidecar with the current `setup()` options |

Check the wiring before you type:

```vim
:AutocompletePing
:AutocompleteStatus
```

Ping should report `pong`. Status should show the provider you configured. A missing key is reported by name. The key itself is not printed.

## Providers

Pick one `provider` value. Export only the variables that provider needs. Then reload.

Shared options, all optional:

```lua
require("neovim-autocomplete").setup({
  enabled = true,
  auto_trigger = true,
  debounce_ms = 200,
  max_tokens = 1024,
  max_prefix = 8000,
  max_suffix = 2500,
  provider = "grok",
  model = nil,
  api_base = nil,
  api_key = nil,
  auth = nil,
  accept_keymap = "<M-l>",
  dismiss_keymap = "<C-]>",
  -- filetypes = { "lua", "rust", "python" }, -- nil means every filetype
  -- sidecar_path = "/path/to/neovim-autocomplete-sidecar",
})
```

`max_tokens` is clamped to 32–1024. `model = nil` uses the provider default listed below.

### Grok

`~/.shell_env`:

```bash
export XAI_API_KEY="your-xai-key"
```

Plugin spec:

```lua
require("neovim-autocomplete").setup({
  provider = "grok",
  -- model = "grok-4.3", -- default
})
```

Default model is `grok-4.3` because it accepts `reasoning_effort = none`. For `grok-4.7` set `model = "grok-4.7"`. That model rejects `none`, so the sidecar sends `low`. Other providers never receive `reasoning_effort`.

Optional override of the API origin: `api_base = "https://api.x.ai/v1"`.

### Anthropic

`~/.shell_env`:

```bash
export ANTHROPIC_API_KEY="your-anthropic-key"
```

Plugin spec:

```lua
require("neovim-autocomplete").setup({
  provider = "anthropic",
  model = "claude-sonnet-4-5",
})
```

The default model is `claude-sonnet-4-5` when `model` is nil. The sidecar calls `POST https://api.anthropic.com/v1/messages` with the `x-api-key` header and `anthropic-version: 2023-06-01`.

### Azure OpenAI

`~/.shell_env`:

```bash
export AZURE_OPENAI_API_KEY="your-azure-key"
export AZURE_OPENAI_ENDPOINT="https://YOUR_RESOURCE.openai.azure.com"
export AZURE_OPENAI_DEPLOYMENT="your-deployment-name"
# export AZURE_OPENAI_API_VERSION="2024-10-21"
```

Plugin spec. Fields set here override the environment:

```lua
require("neovim-autocomplete").setup({
  provider = "azure",
  azure_endpoint = "https://YOUR_RESOURCE.openai.azure.com",
  azure_deployment = "your-deployment-name",
  -- azure_api_version = "2024-10-21",
})
```

The deployment name is the model. The request URL is `{endpoint}/openai/deployments/{deployment}/chat/completions?api-version=2024-10-21`. The header is `api-key`, not `Authorization: Bearer`.

You can put the endpoint and deployment only in `~/.shell_env` and set `provider = "azure"` in Lua. Both the endpoint and the deployment are required.

### Google Vertex and the Gemini API

The same provider name covers both. The key is a Google API key (`VERTEX_API_KEY`, `GOOGLE_API_KEY`, or `GEMINI_API_KEY`). The header is `x-goog-api-key`.

Gemini API, no Google Cloud project:

```bash
export GEMINI_API_KEY="your-gemini-key"
```

```lua
require("neovim-autocomplete").setup({
  provider = "vertex",
  -- model = "gemini-2.5-flash", -- default
})
```

That calls `https://generativelanguage.googleapis.com/v1beta/models/{model}:streamGenerateContent`.

Vertex AI, with a project:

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

That calls `https://{location}-aiplatform.googleapis.com/.../models/{model}:streamGenerateContent`. This is an API key, not a service-account JSON file and not `gcloud` application-default credentials.

### AWS Bedrock

Use a Bedrock API key (bearer token). IAM access keys and SigV4 are not accepted.

```bash
export AWS_BEARER_TOKEN_BEDROCK="your-bedrock-api-key"
export AWS_REGION="us-east-1"
```

`BEDROCK_API_KEY` is an alias for the same key. `AWS_DEFAULT_REGION` is used when `AWS_REGION` is unset. The default region is `us-east-1`.

```lua
require("neovim-autocomplete").setup({
  provider = "bedrock",
  aws_region = "us-east-1",
  -- model = "amazon.nova-lite-v1:0", -- default
})
```

The sidecar calls `https://bedrock-runtime.{region}.amazonaws.com/openai/v1/chat/completions` with `Authorization: Bearer`.

### Custom OpenAI-compatible endpoint

Use this for Ollama, LM Studio, vLLM, OpenRouter, or any server that implements `POST {origin}/chat/completions` server-sent events.

```bash
export NVIM_AUTOCOMPLETE_API_KEY="your-key"
export NVIM_AUTOCOMPLETE_API_BASE="http://127.0.0.1:11434/v1"
export NVIM_AUTOCOMPLETE_MODEL="qwen2.5-coder"
# export NVIM_AUTOCOMPLETE_AUTH="bearer"   # or api-key, or x-api-key
```

```lua
require("neovim-autocomplete").setup({
  provider = "custom",
  api_base = "http://127.0.0.1:11434/v1",
  model = "qwen2.5-coder",
  auth = "bearer",
})
```

`api_base` is the origin. The sidecar appends `/chat/completions` unless the value already ends with that path. `model` is required. `auth` defaults to `bearer`. Servers that expect a raw `api-key` or `x-api-key` header need `auth = "api-key"` or `auth = "x-api-key"`.

A local server with no key still needs `NVIM_AUTOCOMPLETE_API_KEY` or `api_key` set to some non-empty string, because the sidecar refuses to send a completion with an empty credential.

## How a request is chosen

`TextChangedI` only restarts one debounce timer. The buffer is read and the sidecar is contacted after `debounce_ms` of stillness. The HTTP stream runs in the Rust process. Stale chunks are dropped before they are scheduled onto the UI.

See [docs/architecture.md](docs/architecture.md) for the process split and the stdio protocol.

## Development

```bash
cargo test
cargo build --release -p neovim-autocomplete-sidecar
```

Contribution guidelines, including how to point a local checkout at each provider, are in [CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT.
