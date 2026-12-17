-- Mutant-hunting generator for linematch.c (via vim.text.diff with linematch).
-- Deterministic: prints "<case>\t<a>\t<b>\t<results>" per case; diff two runs to compare.
local N = tonumber(_G.arg[1]) or 3000
math.randomseed(1)
local words = { 'a', 'b', 'ab', 'abc', 'foo', 'bar', 'x', 'xy', '' }
local function line()
  local n = math.random(0, 3)
  local t = {}
  for i = 1, n do
    t[i] = words[math.random(#words)]
  end
  local sep = ({ ' ', '  ', '\t', '' })[math.random(4)]
  local s = table.concat(t, sep)
  if math.random(5) == 1 then s = ' ' .. s end
  if math.random(5) == 1 then s = s .. ' ' end
  return s
end
local function text(base)
  local out = {}
  for i, l in ipairs(base) do
    local r = math.random(10)
    if r <= 5 then out[#out + 1] = l                       -- keep
    elseif r <= 7 then out[#out + 1] = l .. (math.random(2) == 1 and 'z' or ' ') -- tweak
    elseif r == 8 then out[#out + 1] = line()              -- replace
    elseif r == 9 then out[#out + 1] = l; out[#out + 1] = line() -- insert
    end                                                    -- r == 10: delete
  end
  return table.concat(out, '\n') .. '\n'
end
for c = 1, N do
  local base = {}
  for i = 1, math.random(1, 7) do base[i] = line() end
  local a, b = text(base), text(base)
  local res = {}
  for _, lm in ipairs({ 5, 40 }) do
    for _, iw in ipairs({ false, true }) do
      local ok, r = pcall(vim.text.diff, a, b, {
        result_type = 'indices', linematch = lm, ignore_whitespace = iw,
      })
      res[#res + 1] = ok and vim.inspect(r, { newline = '', indent = '' }) or ('ERR ' .. tostring(r))
    end
  end
  io.write(c, '\t', vim.inspect(a), '\t', vim.inspect(b), '\t', table.concat(res, ' | '), '\n')
end
