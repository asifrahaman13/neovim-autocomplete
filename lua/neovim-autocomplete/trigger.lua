---When a completion is requested. TextChangedI only arms one timer.

local context = require("neovim-autocomplete.context")
local ghost = require("neovim-autocomplete.ghost")
local sidecar = require("neovim-autocomplete.sidecar")
local state = require("neovim-autocomplete.state")

local M = {}

local function filetype_allowed()
  local allow = state.config.filetypes
  if not allow then
    return true
  end
  local ft = vim.bo.filetype
  for _, name in ipairs(allow) do
    if name == ft then
      return true
    end
  end
  return false
end

function M.stop_debounce()
  if state.debounce_timer then
    state.debounce_timer:stop()
  end
end

---Drop the ghost, the pending timer and the request in flight.
function M.invalidate()
  M.stop_debounce()
  state.edit_gen = state.edit_gen + 1
  state.anchor = nil
  sidecar.cancel_inflight()
  ghost.clear()
end

---@param opts { manual?: boolean, gen: integer }
function M.request_completion(opts)
  if not state.config.enabled then
    return
  end
  if not opts.manual and vim.fn.mode() ~= "i" then
    return
  end
  if not filetype_allowed() or vim.bo.buftype ~= "" then
    return
  end
  if opts.gen ~= state.edit_gen then
    return
  end

  sidecar.cancel_inflight()
  ghost.clear()
  if not sidecar.start() then
    return
  end

  local ctx = context.capture(state.config.max_prefix, state.config.max_suffix)
  if ctx.prefix == "" then
    return
  end

  local buf = vim.api.nvim_get_current_buf()
  local gen = opts.gen
  local anchor = {
    row = ctx.row,
    col = ctx.col,
    cursor = vim.api.nvim_win_get_cursor(0),
    tick = vim.api.nvim_buf_get_changedtick(buf),
  }
  state.anchor = anchor
  local id = sidecar.request("complete", {
    prefix = ctx.prefix,
    suffix = ctx.suffix,
    filetype = ctx.filetype,
    filepath = ctx.filepath,
    header = ctx.header,
    indent = ctx.indent,
    diagnostics = ctx.diagnostics,
    max_tokens = state.config.max_tokens,
  }, function(resp)
    if not state.config.enabled or gen ~= state.edit_gen then
      return
    end
    if not resp.ok then
      if resp.error and resp.error ~= "cancelled" then
        vim.notify("neovim-autocomplete: " .. tostring(resp.error), vim.log.levels.WARN)
      end
      return
    end
    if vim.api.nvim_get_current_buf() ~= buf then
      return
    end
    if not opts.manual and vim.fn.mode() ~= "i" then
      return
    end
    -- The buffer or cursor can change without an autocmd having run yet.
    if vim.api.nvim_buf_get_changedtick(buf) ~= anchor.tick then
      return
    end
    if not vim.deep_equal(vim.api.nvim_win_get_cursor(0), anchor.cursor) then
      return
    end
    anchor.replace_len = resp.result and resp.result.replace or 0
    -- An empty final result clears a streamed preview.
    ghost.show(buf, resp.result and resp.result.text or "", anchor)
  end, gen)

  state.inflight_id = id
end

---Clear the ghost and arm the one-shot debounce. No IPC and no buffer capture.
function M.on_text_changed()
  if not state.config.enabled then
    return
  end
  state.edit_gen = state.edit_gen + 1
  state.anchor = nil
  sidecar.drop_inflight_ui()
  ghost.clear()

  if not state.config.auto_trigger or not filetype_allowed() or vim.bo.buftype ~= "" then
    return
  end

  if not state.debounce_timer then
    state.debounce_timer = assert(vim.uv.new_timer())
  end
  state.debounce_timer:stop()
  local gen = state.edit_gen
  state.debounce_timer:start(state.config.debounce_ms, 0, function()
    vim.schedule(function()
      if gen ~= state.edit_gen or not state.config.enabled then
        return
      end
      M.request_completion({ manual = false, gen = gen })
    end)
  end)
end

---A completion belongs to the cursor position it was requested at. Moving in
---insert mode asks again for the new position.
function M.on_cursor_moved(event)
  local anchor = state.anchor
  if anchor then
    local row, col = unpack(vim.api.nvim_win_get_cursor(0))
    if row == anchor.cursor[1] and col == anchor.cursor[2] then
      return
    end
    M.invalidate()
  end
  if event.event == "CursorMovedI" then
    M.on_text_changed()
  end
end

function M.complete_now()
  if not state.config.enabled then
    vim.notify("neovim-autocomplete: off", vim.log.levels.WARN)
    return
  end
  state.edit_gen = state.edit_gen + 1
  M.request_completion({ manual = true, gen = state.edit_gen })
end

return M
