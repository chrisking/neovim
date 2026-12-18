-- A UI option bigger than the UI send buffer reaches the UI intact, and the
-- reply to the same channel is not spliced into it (msgpack_rpc/channel.c
-- flushes pending UI data before sending a response).
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local Screen = require('test.functional.ui.screen')
local describe, it, before_each = t.describe, t.it, t.before_each
local eq, clear, api = t.eq, n.clear, n.api

describe('UI option larger than the UI buffer', function()
  before_each(clear)

  it('arrives intact', function()
    local screen = Screen.new(40, 8)
    local big = string.rep('x', 5000)
    api.nvim_set_option_value('guifont', big, {})
    screen:expect({
      condition = function()
        eq(big, screen.options.guifont)
      end,
    })
    n.assert_alive()
  end)
end)
