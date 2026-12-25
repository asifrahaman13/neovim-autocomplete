local config = require("neovim-autocomplete.config")

---Session owned by the plugin. Modules share this table; do not copy it.
return {
  ---@type AutocompleteConfig
  config = vim.deepcopy(config.defaults),
  ---@type integer|nil
  job_id = nil,
  ---@type table<string, { cb: fun(resp: table), gen: integer }>
  pending = {},
  ---@type string|nil
  inflight_id = nil,
  ---@type integer|nil
  augroup = nil,
  edit_gen = 0,
  ---Where the current request or ghost applies.
  ---@type { row: integer, col: integer, cursor: integer[], tick: integer }|nil
  anchor = nil,
  ---@type uv.uv_timer_t|nil
  debounce_timer = nil,
  stdout_buf = "",
}
