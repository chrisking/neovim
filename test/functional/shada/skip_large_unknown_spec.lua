-- Reading a ShaDa file skips an unknown entry that is larger than the read
-- buffer and goes on with the next entry (os/fileio.c file_skip).
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local t_shada = require('test.functional.shada.testutil')

local describe, it, before_each, after_each = t.describe, t.it, t.before_each, t.after_each
local eq, fn = t.eq, n.fn
local reset, clear, get_shada_rw = t_shada.reset, t_shada.clear, t_shada.get_shada_rw

local wshada, sdrcmd, _, clean = get_shada_rw('Xtest-functional-shada-skip-large.shada')

--- A history entry (type 4) for an Ex command.
local function hist(cmd)
  local data = '\146\000' .. string.char(0xa0 + #cmd) .. cmd -- [0, cmd]
  return '\004\000' .. string.char(#data) .. data
end

describe('ShaDa reader', function()
  before_each(reset)
  after_each(function()
    clear()
    clean()
  end)

  it('skips an unknown entry larger than its buffer', function()
    -- type 100, timestamp 0, length 5000 (uint16), then 5000 bytes
    local unknown = '\100\000\205\019\136' .. ('\000'):rep(5000)
    wshada(hist('echo 1') .. unknown .. hist('echo 2'))
    n.command(sdrcmd(true))
    eq('echo 2', fn.histget(':', -1))
    eq('echo 1', fn.histget(':', -2))
  end)
end)
