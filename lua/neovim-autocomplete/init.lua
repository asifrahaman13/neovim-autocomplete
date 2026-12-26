local config = require("neovim-autocomplete.config")
local ghost = require("neovim-autocomplete.ghost")
local sidecar = require("neovim-autocomplete.sidecar")
local state = require("neovim-autocomplete.state")
local trigger = require("neovim-autocomplete.trigger")

local M = {}

---@type AutocompleteConfig
M.config = state.config

local function accept()
  if ghost.text() then
    ghost.accept()
  end
end

local function dismiss()
  if ghost.text() then
    trigger.invalidate()
  end
end

local function attach_autocmds()
  if not state.augroup then
    state.augroup = vim.api.nvim_create_augroup("Autocomplete", { clear = true })
  else
    vim.api.nvim_clear_autocmds({ group = state.augroup })
  end
  if not state.config.enabled then
    return
  end

  -- TextChangedP is TextChangedI while the popup menu is open.
  vim.api.nvim_create_autocmd({ "InsertEnter", "TextChangedI", "TextChangedP" }, {
    group = state.augroup,
    callback = trigger.on_text_changed,
  })

  -- TextChanged covers normal-mode edits under a manually requested ghost.
  vim.api.nvim_create_autocmd({ "InsertLeave", "BufLeave", "TextChanged" }, {
    group = state.augroup,
    callback = trigger.invalidate,
  })

  vim.api.nvim_create_autocmd({ "CursorMoved", "CursorMovedI" }, {
    group = state.augroup,
    callback = trigger.on_cursor_moved,
  })
end

local function detach_autocmds()
  trigger.stop_debounce()
  if state.augroup then
    vim.api.nvim_clear_autocmds({ group = state.augroup })
  end
end

function M.start()
  return sidecar.start()
end

function M.request(method, params, cb, gen)
  return sidecar.request(method, params, cb, gen or state.edit_gen)
end

function M.complete_now()
  trigger.complete_now()
end

function M.stop()
  state.edit_gen = state.edit_gen + 1
  trigger.stop_debounce()
  ghost.clear()
  sidecar.stop_job()
  detach_autocmds()
end

---@param opts AutocompleteConfig|nil
function M.setup(opts)
  state.config = vim.tbl_deep_extend("force", config.defaults, opts or {})
  M.config = state.config

  if state.augroup then
    pcall(vim.api.nvim_del_augroup_by_id, state.augroup)
    state.augroup = nil
  end
  state.augroup = vim.api.nvim_create_augroup("Autocomplete", { clear = true })

  vim.keymap.set({ "n", "i" }, state.config.accept_keymap, accept, { silent = true, desc = "Accept neovim-autocomplete" })
  vim.keymap.set({ "n", "i" }, state.config.dismiss_keymap, dismiss, { silent = true, desc = "Dismiss neovim-autocomplete" })
  vim.keymap.set("n", "<leader>aa", function()
    M.complete_now()
  end, { silent = true, desc = "Autocomplete complete" })
  vim.keymap.set("n", "<leader>tg", "<Cmd>AutocompleteToggle<CR>", { silent = true, desc = "Toggle neovim-autocomplete" })
  vim.keymap.set("n", "<leader>ar", function()
    M.reload()
  end, { silent = true, desc = "Reload neovim-autocomplete" })

  pcall(function()
    require("which-key").add({
      { "<leader>a", group = "[A]I" },
      { "<leader>aa", desc = "Autocomplete complete", mode = { "n" } },
      { "<leader>ar", desc = "Reload neovim-autocomplete", mode = { "n" } },
      { "<leader>tg", desc = "Toggle neovim-autocomplete", mode = { "n" } },
    })
  end)

  vim.api.nvim_create_user_command("AutocompleteToggle", function()
    M.toggle()
  end, {})
  vim.api.nvim_create_user_command("AutocompleteComplete", function()
    M.complete_now()
  end, {})
  vim.api.nvim_create_user_command("AutocompleteStatus", function()
    vim.notify(
      string.format(
        "neovim-autocomplete: enabled=%s job=%s provider=%s model=%s ghost=%s",
        tostring(state.config.enabled),
        tostring(state.job_id),
        state.config.provider or "grok",
        state.config.model or "provider-default",
        ghost.text() and "yes" or "no"
      ),
      vim.log.levels.INFO
    )
  end, {})
  vim.api.nvim_create_user_command("AutocompleteReload", function()
    M.reload()
  end, {})
  vim.api.nvim_create_user_command("AutocompletePing", function()
    M.request("ping", nil, function(resp)
      vim.notify(resp.ok and "neovim-autocomplete: pong" or tostring(resp.error), vim.log.levels.INFO)
    end, state.edit_gen)
  end, {})

  if state.config.enabled then
    attach_autocmds()
  end
end

function M.enable()
  state.config.enabled = true
  attach_autocmds()
  vim.notify("neovim-autocomplete: on", vim.log.levels.INFO)
end

function M.disable()
  state.config.enabled = false
  state.edit_gen = state.edit_gen + 1
  trigger.stop_debounce()
  ghost.clear()
  detach_autocmds()
  sidecar.stop_job()
  vim.notify("neovim-autocomplete: off", vim.log.levels.INFO)
end

function M.toggle()
  if state.config.enabled then
    M.disable()
  else
    M.enable()
  end
end

function M.reload()
  local opts = vim.deepcopy(state.config)
  M.stop()
  for key in pairs(package.loaded) do
    if key == "neovim-autocomplete" or key:find("^neovim-autocomplete%.") then
      package.loaded[key] = nil
    end
  end
  require("neovim-autocomplete").setup(opts)
  vim.notify("neovim-autocomplete: reloaded", vim.log.levels.INFO)
end

return M
