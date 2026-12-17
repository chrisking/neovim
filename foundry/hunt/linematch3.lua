-- Mutant-hunting generator for linematch with 3 buffers (real diff mode, headless).
-- Prints "<case>\t<texts>\t<diff result per window/line>" so two runs can be diffed.
local N = tonumber(_G.arg[1]) or 600
math.randomseed(7)
local words = { 'a', 'b', 'ab', 'abc', 'foo', 'bar', 'x', 'xy' }
local function line()
  local t = {}
  for i = 1, math.random(1, 3) do t[i] = words[math.random(#words)] end
  return table.concat(t, ({ ' ', '  ' })[math.random(2)])
end
local function variant(base)
  local out = {}
  for _, l in ipairs(base) do
    local r = math.random(10)
    if r <= 5 then out[#out + 1] = l
    elseif r <= 7 then out[#out + 1] = l .. 'z'
    elseif r == 8 then out[#out + 1] = line()
    elseif r == 9 then out[#out + 1] = l; out[#out + 1] = line() end
  end
  if #out == 0 then out[1] = line() end
  return out
end
vim.o.lines, vim.o.columns = 60, 240
local bufs = {}
for i = 1, 3 do bufs[i] = vim.api.nvim_create_buf(false, true) end
vim.api.nvim_set_current_buf(bufs[1])
vim.cmd('vsplit | vsplit')
local wins = vim.api.nvim_tabpage_list_wins(0)
for i = 1, 3 do vim.api.nvim_win_set_buf(wins[i], bufs[i]) end
for i = 1, 3 do vim.api.nvim_win_call(wins[i], function() vim.cmd('diffthis') end) end
for c = 1, N do
  local base = {}
  for i = 1, math.random(2, 6) do base[i] = line() end
  local texts = {}
  for i = 1, 3 do
    texts[i] = variant(base)
    vim.api.nvim_buf_set_lines(bufs[i], 0, -1, false, texts[i])
  end
  local res = {}
  for _, opt in ipairs({ 'internal,filler,linematch:40', 'internal,filler,linematch:40,iwhite' }) do
    vim.o.diffopt = opt
    vim.cmd('diffupdate')
    for i = 1, 3 do
      res[#res + 1] = vim.api.nvim_win_call(wins[i], function()
        local t = {}
        for l = 1, vim.api.nvim_buf_line_count(bufs[i]) + 1 do
          t[#t + 1] = vim.fn.diff_filler(l) .. ':' .. vim.fn.diff_hlID(l, 1)
        end
        return table.concat(t, ',')
      end)
    end
  end
  io.write(c, '\t', vim.inspect(texts, { newline = '', indent = '' }), '\t', table.concat(res, ' | '), '\n')
end
