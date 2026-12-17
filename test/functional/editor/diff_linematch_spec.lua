-- linematch with three buffers, checked through diff_filler() and diff_hlID() so the
-- expectations do not depend on screen layout. Expected values are what the C
-- implementation produces.
local t = require('test.testutil')
local n = require('test.functional.testnvim')()

local describe, it, before_each = t.describe, t.it, t.before_each
local clear = n.clear
local eq = t.eq
local exec_lua = n.exec_lua

--- Shows `texts` in one diff window each, sets 'diffopt', and returns per window
--- "filler:highlight" for every line plus the line after the last one.
local function diff3(texts, diffopt)
  return exec_lua(function()
    local wins = {}
    vim.cmd('vsplit | vsplit')
    for i, win in ipairs(vim.api.nvim_tabpage_list_wins(0)) do
      local buf = vim.api.nvim_create_buf(false, true)
      vim.api.nvim_buf_set_lines(buf, 0, -1, false, texts[i])
      vim.api.nvim_win_set_buf(win, buf)
      vim.api.nvim_win_call(win, function()
        vim.cmd('diffthis')
      end)
      wins[i] = win
    end
    vim.o.diffopt = diffopt
    vim.cmd('diffupdate')
    local res = {}
    for i, win in ipairs(wins) do
      res[i] = vim.api.nvim_win_call(win, function()
        local r = {}
        for l = 1, #texts[i] + 1 do
          local id = vim.fn.diff_hlID(l, 1)
          r[l] = vim.fn.diff_filler(l) .. ':' .. (id == 0 and '-' or vim.fn.synIDattr(id, 'name'))
        end
        return table.concat(r, ',')
      end)
    end
    return res
  end)
end

describe('linematch with three buffers', function()
  before_each(function()
    clear()
    n.command('set lines=40 columns=200')
  end)

  -- Character-match scores must be counted exactly: scoring one extra point per
  -- matched character changes which lines are paired up.
  local texts = { { 'x  foo', 'b bar', 'bar  xy  abcz' }, { 'x  foo' }, { 'a a x', 'foo  b' } }
  local expected = {
    '0:DiffAdd,0:DiffText,0:DiffText,0:-',
    '0:DiffAdd,2:-',
    '1:DiffText,0:DiffText,0:-',
  }

  it('aligns lines by matching characters', function()
    eq(expected, diff3(texts, 'internal,filler,linematch:40'))
  end)

  it('aligns lines by matching characters with iwhite', function()
    eq(expected, diff3(texts, 'internal,filler,linematch:40,iwhite'))
  end)
end)
