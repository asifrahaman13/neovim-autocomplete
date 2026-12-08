local M = {}

---Collect prefix/suffix around the cursor for FIM-style completion.
---Only reads a window of lines (not the whole buffer) to keep insert mode snappy.
---@param max_prefix integer
---@param max_suffix integer
---@return { prefix: string, suffix: string, filetype: string, filepath: string }
function M.capture(max_prefix, max_suffix)
  local buf = vim.api.nvim_get_current_buf()
  local row, col = unpack(vim.api.nvim_win_get_cursor(0))
  row = row - 1

  local line_count = vim.api.nvim_buf_line_count(buf)
  local pre_lines = math.max(40, math.ceil(max_prefix / 60))
  local post_lines = math.max(20, math.ceil(max_suffix / 60))
  local start_row = math.max(0, row - pre_lines + 1)
  local end_row = math.min(line_count, row + post_lines + 1)

  local lines = vim.api.nvim_buf_get_lines(buf, start_row, end_row, false)
  local cursor_idx = row - start_row + 1

  local before = {}
  for i = 1, cursor_idx - 1 do
    before[#before + 1] = lines[i] or ""
  end
  local cur = lines[cursor_idx] or ""
  before[#before + 1] = string.sub(cur, 1, col)

  local after = { string.sub(cur, col + 1) }
  for i = cursor_idx + 1, #lines do
    after[#after + 1] = lines[i] or ""
  end

  local prefix = table.concat(before, "\n")
  local suffix = table.concat(after, "\n")

  if #prefix > max_prefix then
    prefix = string.sub(prefix, #prefix - max_prefix + 1)
  end
  if #suffix > max_suffix then
    suffix = string.sub(suffix, 1, max_suffix)
  end

  return {
    prefix = prefix,
    suffix = suffix,
    filetype = vim.bo[buf].filetype or "",
    filepath = vim.api.nvim_buf_get_name(buf),
  }
end

return M
