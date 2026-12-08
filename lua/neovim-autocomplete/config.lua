local M = {}

---@class AutocompleteConfig
---@field enabled boolean
---@field auto_trigger boolean
---@field sidecar_path string|nil
---@field debounce_ms integer
---@field max_tokens integer
---@field max_prefix integer
---@field max_suffix integer
---@field provider "grok"|"anthropic"|"azure"|"vertex"|"bedrock"|"custom"
---@field api_key string|nil
---@field api_base string|nil
---@field model string|nil
---@field auth "bearer"|"api-key"|"x-api-key"|nil
---@field azure_endpoint string|nil
---@field azure_deployment string|nil
---@field azure_api_version string|nil
---@field vertex_project string|nil
---@field vertex_location string|nil
---@field aws_region string|nil
---@field accept_keymap string
---@field dismiss_keymap string
---@field filetypes string[]|nil

---@type AutocompleteConfig
M.defaults = {
  enabled = true,
  auto_trigger = true,
  sidecar_path = nil,
  debounce_ms = 200,
  max_tokens = 1024,
  max_prefix = 8000,
  max_suffix = 2500,
  provider = "grok",
  api_key = nil,
  api_base = nil,
  model = nil,
  auth = nil,
  azure_endpoint = nil,
  azure_deployment = nil,
  azure_api_version = nil,
  vertex_project = nil,
  vertex_location = nil,
  aws_region = nil,
  accept_keymap = "<M-l>",
  dismiss_keymap = "<C-]>",
  filetypes = nil,
}

return M
