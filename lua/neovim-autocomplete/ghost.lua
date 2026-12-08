local M = {}

local ns = vim.api.nvim_create_namespace("neovim_autocomplete_ghost")

---@type { buf: integer, text: string, mark: integer, replace_line: boolean|nil, row: integer|nil, end_row: integer|nil }|nil
local state = nil
local hl_ready = false

local function ensure_hl()
  if hl_ready then
    return
  end
  vim.api.nvim_set_hl(0, "AutocompleteGhost", {
    fg = "#cdd6f4",
    ctermfg = "White",
    italic = true,
    default = false,
  })
  hl_ready = true
end

function M.clear()
  if not state then
    return
  end
  local buf = state.buf
  local marks = state.marks or { state.mark }
  state = nil
  if not vim.api.nvim_buf_is_valid(buf) then
    return
  end
  for _, mark in ipairs(marks) do
    if mark then
      pcall(vim.api.nvim_buf_del_extmark, buf, ns, mark)
    end
  end
end

---@return string|nil
function M.text()
  return state and state.text or nil
end

---Preview verified hunks. Accept replaces only those spans.
---@param buf integer
---@param hunks { start_line: integer, end_line: integer, old: string, new_lines: string[] }[]
function M.show_edits(buf, hunks)
  M.clear()
  if not hunks or #hunks == 0 or not vim.api.nvim_buf_is_valid(buf) then
    return
  end
  ensure_hl()
  local marks = {}
  for _, hunk in ipairs(hunks) do
    local virt_lines = {}
    for _, line in ipairs(hunk.new_lines) do
      virt_lines[#virt_lines + 1] = { { line, "AutocompleteGhost" } }
    end
    local mark = vim.api.nvim_buf_set_extmark(buf, ns, hunk.start_line - 1, 0, {
      virt_lines = virt_lines,
      virt_lines_above = false,
      hl_mode = "combine",
      priority = 100,
    })
    marks[#marks + 1] = mark
  end
  state = { buf = buf, text = "edits", marks = marks, hunks = hunks }
end

---@param buf integer
---@param text string
---@param anchor { row: integer, replace_line: boolean }|nil
function M.show(buf, text, anchor)
  if not text or text == "" then
    M.clear()
    return
  end
  if not vim.api.nvim_buf_is_valid(buf) then
    return
  end

  ensure_hl()
  local row, col
  if anchor then
    row = anchor.row
    col = 0
  else
    row, col = unpack(vim.api.nvim_win_get_cursor(0))
    row = row - 1
  end

  local lines = vim.split(text, "\n", { plain = true })
  local first = lines[1] or ""
  local virt_lines = nil
  local virt_text = { { first, "AutocompleteGhost" } }
  local virt_pos = "inline"
  if anchor and anchor.replace_line then
    virt_text = nil
    virt_pos = nil
    virt_lines = {}
    for i = 1, #lines do
      virt_lines[#virt_lines + 1] = { { lines[i], "AutocompleteGhost" } }
    end
  elseif #lines > 1 then
    virt_lines = {}
    for i = 2, #lines do
      virt_lines[#virt_lines + 1] = { { lines[i], "AutocompleteGhost" } }
    end
  end

  local opts = {
    id = state and state.buf == buf and state.mark or nil,
    hl_mode = "combine",
    priority = 100,
    virt_lines = virt_lines,
    virt_lines_above = false,
  }
  if virt_text then
    opts.virt_text = virt_text
    opts.virt_text_pos = virt_pos
  end

  local ok, mark = pcall(vim.api.nvim_buf_set_extmark, buf, ns, row, col, opts)
  if not ok then
    opts.id = nil
    mark = vim.api.nvim_buf_set_extmark(buf, ns, row, col, opts)
  end
  state = {
    buf = buf,
    text = text,
    mark = mark,
    replace_line = anchor and anchor.replace_line or false,
    row = anchor and anchor.row or nil,
    end_row = anchor and anchor.end_row or nil,
  }
end

---@return boolean
function M.accept()
  if not state or state.text == "" then
    return false
  end
  local buf = state.buf
  local text = state.text
  local hunks = state.hunks
  local replace_line = state.replace_line
  local anchor_row = state.row
  local end_row = state.end_row
  M.clear()
  if not vim.api.nvim_buf_is_valid(buf) then
    return false
  end

  if hunks then
    table.sort(hunks, function(a, b)
      if a.start_row ~= b.start_row then
        return a.start_row > b.start_row
      end
      return a.start_col > b.start_col
    end)
    local applied = 0
    for _, hunk in ipairs(hunks) do
      local got = table.concat(
        vim.api.nvim_buf_get_text(buf, hunk.start_row, hunk.start_col, hunk.end_row, hunk.end_col, {}),
        "\n"
      )
      if got == hunk.old then
        vim.api.nvim_buf_set_text(buf, hunk.start_row, hunk.start_col, hunk.end_row, hunk.end_col, hunk.new_lines)
        applied = applied + 1
      end
    end
    return applied > 0
  end

  if replace_line and anchor_row ~= nil then
    local lines = vim.split(text, "\n", { plain = true })
    local replace_until = end_row or (anchor_row + 1)
    vim.api.nvim_buf_set_lines(buf, anchor_row, replace_until, false, lines)
    local last = lines[#lines] or ""
    vim.api.nvim_win_set_cursor(0, { anchor_row + #lines, vim.fn.strlen(last) })
    return true
  end

  local row, col = unpack(vim.api.nvim_win_get_cursor(0))
  row = row - 1
  local lines = vim.split(text, "\n", { plain = true })
  vim.api.nvim_buf_set_text(buf, row, col, row, col, lines)

  local last = lines[#lines] or ""
  local new_row = row + (#lines - 1)
  local new_col = (#lines == 1) and (col + vim.fn.strlen(last)) or vim.fn.strlen(last)
  vim.api.nvim_win_set_cursor(0, { new_row + 1, new_col })
  return true
end

return M
