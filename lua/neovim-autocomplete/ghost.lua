local M = {}

local ns = vim.api.nvim_create_namespace("neovim_autocomplete_ghost")

---@type { buf: integer, text: string, mark: integer, replace_line: boolean|nil, row: integer|nil, col: integer|nil, end_row: integer|nil }|nil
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

---Virtual text draws a raw tab as `^I`, so expand tabs to their screen width.
local function expand_tabs(buf, line, start)
  local tabstop = vim.bo[buf].tabstop
  local out, width = {}, start
  for i, part in ipairs(vim.split(line, "\t", { plain = true })) do
    if i > 1 then
      local pad = tabstop - width % tabstop
      out[#out + 1] = string.rep(" ", pad)
      width = width + pad
    end
    out[#out + 1] = part
    width = width + vim.fn.strdisplaywidth(part)
  end
  return table.concat(out)
end

---@param buf integer
---@param text string
---@param anchor { row: integer, col: integer|nil, replace_len: integer|nil, replace_line: boolean|nil, end_row: integer|nil }|nil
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
    col = anchor.col or 0
  else
    row, col = unpack(vim.api.nvim_win_get_cursor(0))
    row = row - 1
  end

  local lines = vim.split(text, "\n", { plain = true })
  local virt_lines = {}
  local virt_text = nil
  local virt_pos = nil
  if anchor and anchor.replace_line then
    for i = 1, #lines do
      virt_lines[#virt_lines + 1] = { { lines[i], "AutocompleteGhost" } }
    end
  else
    local line = vim.api.nvim_buf_get_lines(buf, row, row + 1, false)[1] or ""
    local start = vim.fn.strdisplaywidth(line:sub(1, col))
    local first = expand_tabs(buf, lines[1], start)
    local old = line:sub(col + 1)
    local tail = old:sub((anchor and anchor.replace_len or 0) + 1)
    virt_pos = "inline"
    for i = 2, #lines do
      virt_lines[#virt_lines + 1] = { { expand_tabs(buf, lines[i], 0), "AutocompleteGhost" } }
    end
    virt_text = { { first, "AutocompleteGhost" } }
    -- Accept removes the retyped closers and moves what is left after the last
    -- line. Show that: cover the old text and draw what survives where it lands.
    if old ~= "" and (tail ~= old or #lines > 1) then
      virt_pos = "overlay"
      local width = vim.fn.strdisplaywidth(first)
      if #lines > 1 then
        local last = virt_lines[#virt_lines]
        last[#last + 1] = { expand_tabs(buf, tail, vim.fn.strdisplaywidth(last[1][1])), "Normal" }
      else
        virt_text[2] = { tail, "Normal" }
        width = width + vim.fn.strdisplaywidth(tail)
      end
      local pad = vim.fn.strdisplaywidth(old, start) - width
      virt_text[#virt_text + 1] = { string.rep(" ", math.max(0, pad)), "Normal" }
    end
  end

  local opts = {
    id = state and state.buf == buf and state.mark or nil,
    hl_mode = "combine",
    priority = 100,
    virt_lines = #virt_lines > 0 and virt_lines or nil,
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
    row = row,
    col = col,
    replace_len = anchor and anchor.replace_len or 0,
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
  local anchor_col = state.col
  local replace_len = state.replace_len or 0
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

  local row, col = anchor_row, anchor_col
  local lines = vim.split(text, "\n", { plain = true })
  vim.api.nvim_buf_set_text(buf, row, col, row, col + replace_len, lines)

  local last = lines[#lines] or ""
  local new_row = row + (#lines - 1)
  local new_col = (#lines == 1) and (col + vim.fn.strlen(last)) or vim.fn.strlen(last)
  vim.api.nvim_win_set_cursor(0, { new_row + 1, new_col })
  return true
end

return M
