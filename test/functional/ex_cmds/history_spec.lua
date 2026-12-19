local t = require('test.testutil')
local n = require('test.functional.testnvim')()

local describe, it, before_each = t.describe, t.it, t.before_each
local eq = t.eq
local clear = n.clear
local command = n.command
local exec_capture = n.exec_capture
local fn = n.fn

describe('command-line history', function()
  before_each(clear)

  it('index 0 is not a valid entry after the history wraps around', function()
    command('set history=3')
    for _, cmd in ipairs({ 'a', 'b', 'c', 'd' }) do
      fn.histadd(':', cmd)
    end
    eq('', fn.histget(':', 0))
    eq('b', fn.histget(':', -3))
    eq(0, fn.histdel(':', 0))
    eq('b', fn.histget(':', -3))
  end)

  it(':history truncates a long entry in the middle to fit the screen', function()
    eq(80, n.api.nvim_get_option_value('columns', {}))
    local nums = {}
    for i = 0, 39 do
      nums[#nums + 1] = ('%02d'):format(i)
    end
    fn.histadd(':', "echo '" .. table.concat(nums) .. "'")
    local lines = vim.split(exec_capture('history :'), '\n')
    eq(
      ">     1  echo '000102030405060708091011121...324252627282930313233343536373839'",
      lines[#lines]
    )
  end)
end)
