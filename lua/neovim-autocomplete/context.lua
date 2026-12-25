local M = {}

local HEADER_LINES = 40
local HEADER_BYTES = 1500
local DIAGNOSTIC_RADIUS = 5
local DIAGNOSTIC_LIMIT = 5

---Byte column where an insertion goes. Normal mode sits on a character, so the
---insertion point is after it, as with `a`.
local function insert_col(line, col)
  if vim.fn.mode():sub(1, 1) ~= "n" or line == "" then
    return col
  end
  return col + 1 + vim.str_utf_end(line, col + 1)
end

---Keep the last `max` bytes, starting on a whole line.
local function keep_tail(text, max)
  if #text <= max then
    return text
  end
  local from = #text - max + 1
  local nl = text:find("\n", from - 1, true)
  if nl and nl < #text then
    return text:sub(nl + 1)
  end
  -- One line longer than the budget: do not start inside a UTF-8 character.
  while from <= #text and text:byte(from) >= 0x80 and text:byte(from) < 0xC0 do
    from = from + 1
  end
  return text:sub(from)
end

---Keep the first `max` bytes, ending on a whole line.
local function keep_head(text, max)
  if #text <= max then
    return text
  end
  local cut = text:sub(1, max)
  local whole = cut:match("^(.*)\n")
  if whole then
    return whole
  end
  local to = max
  while to > 0 and text:byte(to + 1) >= 0x80 and text:byte(to + 1) < 0xC0 do
    to = to - 1
  end
  return text:sub(1, to)
end

local function indent_unit(buf)
  if not vim.bo[buf].expandtab then
    return "tabs"
  end
  return vim.fn.shiftwidth() .. " spaces"
end

local function nearby_diagnostics(buf, row)
  local found = {}
  for _, item in ipairs(vim.diagnostic.get(buf)) do
    if math.abs(item.lnum - row) <= DIAGNOSTIC_RADIUS then
      found[#found + 1] = item
    end
  end
  table.sort(found, function(a, b)
    return math.abs(a.lnum - row) < math.abs(b.lnum - row)
  end)
  local out = {}
  for i = 1, math.min(#found, DIAGNOSTIC_LIMIT) do
    local message = found[i].message:gsub("%s+", " ")
    local where = found[i].lnum == row and "cursor line" or string.format("%+d lines", found[i].lnum - row)
    out[#out + 1] = where .. ": " .. message:sub(1, 200)
  end
  return table.concat(out, "\n")
end

---Collect the text around the cursor for FIM-style completion.
---Reads a bounded window of the current buffer to keep insert mode snappy.
---`row` and `col` are the 0-based insertion point.
---@param max_prefix integer
---@param max_suffix integer
function M.capture(max_prefix, max_suffix)
  local buf = vim.api.nvim_get_current_buf()
  local row, col = unpack(vim.api.nvim_win_get_cursor(0))
  row = row - 1

  -- Generous line counts, so the byte budgets are what limit the window.
  local start_row = math.max(0, row - math.ceil(max_prefix / 20))
  local end_row = row + 1 + math.ceil(max_suffix / 20)
  local lines = vim.api.nvim_buf_get_lines(buf, start_row, end_row, false)
  local cursor_idx = row - start_row + 1
  local cur = lines[cursor_idx] or ""
  col = insert_col(cur, col)

  local before = vim.list_slice(lines, 1, cursor_idx - 1)
  before[#before + 1] = cur:sub(1, col)
  local after = vim.list_slice(lines, cursor_idx + 1)
  table.insert(after, 1, cur:sub(col + 1))

  local prefix = keep_tail(table.concat(before, "\n"), max_prefix)
  local suffix = keep_head(table.concat(after, "\n"), max_suffix)

  -- Imports and declarations, when the prefix no longer reaches the file start.
  local header = ""
  local _, newlines = prefix:gsub("\n", "")
  local first_row = row - newlines
  if first_row > 0 then
    local head = vim.api.nvim_buf_get_lines(buf, 0, math.min(first_row, HEADER_LINES), false)
    header = keep_head(table.concat(head, "\n"), HEADER_BYTES)
  end

  local name = vim.api.nvim_buf_get_name(buf)
  return {
    prefix = prefix,
    suffix = suffix,
    header = header,
    indent = indent_unit(buf),
    diagnostics = nearby_diagnostics(buf, row),
    filetype = vim.bo[buf].filetype or "",
    filepath = name ~= "" and vim.fn.fnamemodify(name, ":~:.") or "",
    row = row,
    col = col,
  }
end

return M
