-- The TUI puts its stdin back in blocking mode when it stops (tui.c ->
-- event/stream.c stream_set_blocking), so the shell that started nvim does
-- not inherit a non-blocking terminal (#2598).
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local describe, it, before_each = t.describe, t.it, t.before_each
local eq, clear, fn, api = t.eq, n.clear, n.fn, n.api

describe('TUI', function()
  before_each(function()
    t.skip(not t.is_os('linux'), '/proc/<pid>/fdinfo')
    clear()
  end)

  it('leaves its stdin blocking after it exits', function()
    local script = ([[%s --clean -u NONE -i NONE +qa!; grep '^flags' /proc/$$/fdinfo/0; sleep 10]]):format(
      fn.shellescape(n.nvim_prog)
    )
    fn.jobstart(
      { 'sh', '-c', script },
      { term = true, env = { VIMRUNTIME = os.getenv('VIMRUNTIME') } }
    )
    local flags
    t.retry(nil, 10000, function()
      for _, line in ipairs(api.nvim_buf_get_lines(0, 0, -1, true)) do
        flags = flags or line:match('^flags:%s*(%d+)')
      end
      assert(flags, 'no flags line yet')
    end)
    local O_NONBLOCK = tonumber('4000', 8)
    eq(0, bit.band(tonumber(flags, 8), O_NONBLOCK))
  end)
end)
