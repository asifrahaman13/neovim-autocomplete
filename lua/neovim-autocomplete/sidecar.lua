---Sidecar process: spawn, JSON-lines RPC, stdout dispatch.

local state = require("neovim-autocomplete.state")

local M = {}

local function plugin_root()
  local src = debug.getinfo(1, "S").source:sub(2)
  return vim.fn.fnamemodify(src, ":p:h:h:h")
end

local function default_sidecar_path()
  local root = plugin_root()
  for _, path in ipairs({
    root .. "/target/release/neovim-autocomplete-sidecar",
    root .. "/target/debug/neovim-autocomplete-sidecar",
  }) do
    if vim.fn.executable(path) == 1 then
      return path
    end
  end
  return root .. "/target/release/neovim-autocomplete-sidecar"
end

local ENV_NAMES = {
  "XAI_API_KEY",
  "NVIM_AUTOCOMPLETE_API_KEY",
  "NVIM_AUTOCOMPLETE_PROVIDER",
  "NVIM_AUTOCOMPLETE_MODEL",
  "NVIM_AUTOCOMPLETE_API_BASE",
  "NVIM_AUTOCOMPLETE_AUTH",
  "ANTHROPIC_API_KEY",
  "AZURE_OPENAI_API_KEY",
  "AZURE_OPENAI_ENDPOINT",
  "AZURE_OPENAI_DEPLOYMENT",
  "AZURE_OPENAI_API_VERSION",
  "VERTEX_API_KEY",
  "GOOGLE_API_KEY",
  "GEMINI_API_KEY",
  "VERTEX_PROJECT",
  "VERTEX_LOCATION",
  "AWS_BEARER_TOKEN_BEDROCK",
  "BEDROCK_API_KEY",
  "AWS_REGION",
  "AWS_DEFAULT_REGION",
  "GROKPLETE_API_KEY",
  "GROKPLETE_PROVIDER",
  "GROKPLETE_MODEL",
  "GROKPLETE_API_BASE",
  "GROKPLETE_AUTH",
}

local KEY_ANY_OF = {
  grok = { "NVIM_AUTOCOMPLETE_API_KEY", "XAI_API_KEY" },
  anthropic = { "NVIM_AUTOCOMPLETE_API_KEY", "ANTHROPIC_API_KEY" },
  azure = { "NVIM_AUTOCOMPLETE_API_KEY", "AZURE_OPENAI_API_KEY" },
  vertex = { "NVIM_AUTOCOMPLETE_API_KEY", "VERTEX_API_KEY", "GOOGLE_API_KEY", "GEMINI_API_KEY" },
  bedrock = { "NVIM_AUTOCOMPLETE_API_KEY", "AWS_BEARER_TOKEN_BEDROCK", "BEDROCK_API_KEY" },
  custom = { "NVIM_AUTOCOMPLETE_API_KEY" },
}

local function unquote(value)
  local double = value:match('^"(.*)"$')
  if double then
    return double
  end
  local single = value:match("^'(.*)'$")
  if single then
    return single
  end
  return value:match("^([^%s]+)")
end

local function import_shell_env()
  local path = vim.fn.expand("~/.shell_env")
  if vim.fn.filereadable(path) ~= 1 then
    return
  end
  local wanted = {}
  for _, name in ipairs(ENV_NAMES) do
    if vim.env[name] == nil or vim.env[name] == "" then
      wanted[name] = true
    end
  end
  if next(wanted) == nil then
    return
  end
  for _, line in ipairs(vim.fn.readfile(path)) do
    local name, raw = line:match("^%s*export%s+([A-Z0-9_]+)=(.+)$")
    if name and wanted[name] and raw then
      local value = unquote(raw)
      if value and value ~= "" then
        vim.env[name] = value
      end
    end
  end
end

local function put(env, key, value)
  if type(value) == "string" and value ~= "" then
    env[key] = value
  end
end

local function child_env()
  import_shell_env()
  local env = {
    PATH = vim.env.PATH,
    HOME = vim.env.HOME,
    LANG = vim.env.LANG,
    SSL_CERT_FILE = vim.env.SSL_CERT_FILE,
    SSL_CERT_DIR = vim.env.SSL_CERT_DIR,
    CURL_CA_BUNDLE = vim.env.CURL_CA_BUNDLE,
  }
  for _, name in ipairs(ENV_NAMES) do
    put(env, name, vim.env[name])
  end
  local cfg = state.config
  put(env, "NVIM_AUTOCOMPLETE_PROVIDER", cfg.provider)
  put(env, "NVIM_AUTOCOMPLETE_MODEL", cfg.model)
  put(env, "NVIM_AUTOCOMPLETE_API_BASE", cfg.api_base)
  put(env, "NVIM_AUTOCOMPLETE_API_KEY", cfg.api_key)
  put(env, "NVIM_AUTOCOMPLETE_AUTH", cfg.auth)
  put(env, "AZURE_OPENAI_ENDPOINT", cfg.azure_endpoint)
  put(env, "AZURE_OPENAI_DEPLOYMENT", cfg.azure_deployment)
  put(env, "AZURE_OPENAI_API_VERSION", cfg.azure_api_version)
  put(env, "VERTEX_PROJECT", cfg.vertex_project)
  put(env, "VERTEX_LOCATION", cfg.vertex_location)
  put(env, "AWS_REGION", cfg.aws_region)
  return env
end

local function has_key(provider)
  if state.config.api_key and state.config.api_key ~= "" then
    return true
  end
  if vim.env.GROKPLETE_API_KEY and vim.env.GROKPLETE_API_KEY ~= "" then
    return true
  end
  local names = KEY_ANY_OF[provider]
  if not names then
    return false
  end
  for _, name in ipairs(names) do
    if vim.env[name] and vim.env[name] ~= "" then
      return true
    end
  end
  return false
end

local function send(payload)
  if not state.job_id then
    return false
  end
  local n = vim.fn.chansend(state.job_id, vim.json.encode(payload) .. "\n")
  return type(n) == "number" and n > 0
end

function M.drop_inflight_ui()
  if state.inflight_id then
    state.pending[state.inflight_id] = nil
    state.inflight_id = nil
  end
end

function M.cancel_inflight()
  if not state.inflight_id then
    return
  end
  local id = state.inflight_id
  state.inflight_id = nil
  state.pending[id] = nil
  if state.job_id then
    send({ id = id, method = "cancel" })
  end
end

function M.stop_job()
  state.pending = {}
  state.inflight_id = nil
  state.stdout_buf = ""
  if not state.job_id then
    return
  end
  local id = state.job_id
  state.job_id = nil
  pcall(vim.fn.jobstop, id)
end

local function handle_response_line(line)
  if next(state.pending) == nil then
    return
  end
  local ok, resp = pcall(vim.json.decode, line)
  if not ok or type(resp) ~= "table" or not resp.id then
    return
  end
  local entry = state.pending[resp.id]
  if not entry then
    return
  end

  local done = not (resp.ok and resp.result and resp.result.done == false)

  if entry.gen ~= state.edit_gen then
    if done then
      state.pending[resp.id] = nil
      if state.inflight_id == resp.id then
        state.inflight_id = nil
      end
    end
    return
  end

  if done then
    state.pending[resp.id] = nil
    if state.inflight_id == resp.id then
      state.inflight_id = nil
    end
  end

  local cb, gen = entry.cb, entry.gen
  vim.schedule(function()
    if gen ~= state.edit_gen or not state.config.enabled then
      return
    end
    cb(resp)
  end)
end

local function on_stdout(_job, data, _event)
  if not state.config.enabled or next(state.pending) == nil then
    state.stdout_buf = ""
    return
  end
  for _, chunk in ipairs(data) do
    if chunk == "" then
      if state.stdout_buf ~= "" then
        handle_response_line(state.stdout_buf)
        state.stdout_buf = ""
      end
    else
      state.stdout_buf = state.stdout_buf .. chunk
      while true do
        local nl = state.stdout_buf:find("\n", 1, true)
        if not nl then
          break
        end
        local line = state.stdout_buf:sub(1, nl - 1)
        state.stdout_buf = state.stdout_buf:sub(nl + 1)
        if line:sub(-1) == "\r" then
          line = line:sub(1, -2)
        end
        if line ~= "" then
          handle_response_line(line)
        end
      end
    end
  end
end

function M.start()
  if state.job_id then
    return state.job_id
  end
  import_shell_env()
  local provider = state.config.provider or "grok"
  if not KEY_ANY_OF[provider] then
    vim.notify("neovim-autocomplete: unknown provider " .. provider, vim.log.levels.ERROR)
    return nil
  end
  if not has_key(provider) then
    vim.notify("neovim-autocomplete: set " .. table.concat(KEY_ANY_OF[provider], " or "), vim.log.levels.ERROR)
    return nil
  end
  local path = state.config.sidecar_path or default_sidecar_path()
  if vim.fn.executable(path) ~= 1 then
    vim.notify("neovim-autocomplete: sidecar missing — cargo build -p neovim-autocomplete-sidecar --release", vim.log.levels.ERROR)
    return nil
  end

  state.job_id = vim.fn.jobstart({ path }, {
    rpc = false,
    stdout_buffered = false,
    env = child_env(),
    on_stdout = on_stdout,
    on_stderr = function(_, data)
      if not state.config.enabled then
        return
      end
      for _, line in ipairs(data) do
        if line ~= "" then
          vim.schedule(function()
            if state.config.enabled then
              vim.notify("neovim-autocomplete: " .. line, vim.log.levels.WARN)
            end
          end)
        end
      end
    end,
    on_exit = function()
      state.job_id = nil
      state.pending = {}
      state.inflight_id = nil
      state.stdout_buf = ""
    end,
  })

  if not state.job_id or state.job_id <= 0 then
    state.job_id = nil
    return nil
  end
  return state.job_id
end

---@param method string
---@param params table|nil
---@param cb fun(resp: table)
---@param gen integer
function M.request(method, params, cb, gen)
  if not state.job_id and not M.start() then
    return nil
  end
  local id = tostring(vim.uv.hrtime())
  state.pending[id] = { cb = cb, gen = gen }
  local payload = { id = id, method = method }
  if params then
    payload.params = params
  end
  if not send(payload) then
    state.pending[id] = nil
    return nil
  end
  return id
end

return M
