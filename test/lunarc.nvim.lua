-- Run via LUNARC_NVIM=nvim node --test test/lunarc.editor.test.js
local function check()
  vim.cmd.source(".nvim.lua")
  vim.cmd.source(".nvim.lua")
  assert(vim.fn.exists(":Lunarc") == 2)
  local maps = vim.fn.getcompletion("Lunarc map ", "cmdline")
  table.sort(maps)
  assert(vim.deep_equal(maps, { "game", "lobby" }), vim.inspect(maps))
  local function clients() return vim.lsp.get_clients({ bufnr = 0 }) end
  assert(vim.wait(10000, function() return #clients() > 0 end))
  assert(#clients() == 1, "duplicate LSP client")
  local client = clients()[1]
  local params = vim.lsp.util.make_position_params(0, client.offset_encoding)
  params.position = { line = 1, character = vim.fn.getline(2):find("%.mode") }

  local function definition()
    local response = client:request_sync("textDocument/definition", params, 10000, 0)
    local first = response and response.result and response.result[1]
    return first and first.uri or ""
  end

  local before = definition()
  assert(before:match("/src/lobby/shared/mode.luau$"), before)
  assert(#vim.diagnostic.get(0, { severity = vim.diagnostic.severity.ERROR }) == 0)
  local buf = vim.api.nvim_get_current_buf()
  vim.cmd("Lunarc map game")
  assert(vim.bo.buftype == "terminal")
  assert(vim.fn.jobwait({ vim.b.terminal_job_id }, 10000)[1] == 0)
  vim.cmd.close()
  assert(buf == vim.api.nvim_get_current_buf())
  local next_try = 0
  assert(vim.wait(10000, function()
    if vim.uv.now() < next_try then return false end
    next_try = vim.uv.now() + 150
    return definition():match("/src/game/shared/mode.luau$") ~= nil
  end), "old map after :Lunarc map game")
  assert(#clients() == 1 and clients()[1].id == client.id, "client restarted")

  vim.cmd("Lunarc trace ServerScriptService.Game.main:5")
  assert(vim.wait(5000, function() return #vim.fn.getqflist() > 0 end))
  local hit = vim.fn.getqflist()[1]
  assert(hit.lnum == 5)
  assert(vim.api.nvim_buf_get_name(hit.bufnr):match("/src/game/server/main.server.luau$"))
  vim.cmd.cclose()
  vim.cmd.edit("../outside.luau")
  assert(vim.fn.exists(":Lunarc") == 0)
  assert(#clients() == 0, "unrelated buffer acquired the project's LSP")
end

local ok, err = xpcall(check, debug.traceback)
if not ok then
  print(err)
  vim.cmd("cquit")
end
vim.cmd("qa!")
