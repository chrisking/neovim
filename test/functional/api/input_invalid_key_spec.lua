-- nvim_input() skips an unknown <...> key name (os/input.c input_enqueue).
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local describe, it, before_each = t.describe, t.it, t.before_each
local eq, clear, api = t.eq, n.clear, n.api

describe('nvim_input()', function()
  before_each(clear)

  it('consumes an unknown <...> key name and goes on', function()
    eq(6, api.nvim_input('<Foo>x'))
    eq(5, api.nvim_input('<Foo>'))
  end)
end)
