-- Timer stop/close behaviour (event/time.c).
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local describe, it, before_each = t.describe, t.it, t.before_each
local eq, ok, clear, exec, exec_lua, eval = t.eq, t.ok, n.clear, n.exec, n.exec_lua, n.eval

describe('timer', function()
  before_each(clear)

  it('frees its Lua callback once it has fired and closed', function()
    eq(
      true,
      exec_lua(function()
        local wk = setmetatable({}, { __mode = 'k' })
        do
          local f = function() end
          wk[f] = true
          vim.fn.timer_start(0, f)
        end
        vim.wait(100)
        collectgarbage()
        collectgarbage()
        return next(wk) == nil
      end)
    )
  end)

  it('paused and resumed does not fire at once for an event queued while paused', function()
    exec([[
      let g:t = timer_start(150, {-> execute('let g:fired = reltime()')})
      call timer_pause(g:t, 1)
      let s = reltime()
      while reltimefloat(reltime(s)) < 0.4
      endwhile
      let g:unpaused = reltime()
      call timer_pause(g:t, 0)
    ]])
    t.retry(nil, 2000, function()
      eq(1, eval('exists("g:fired")'))
    end)
    local delay = eval('reltimefloat(reltime(g:unpaused, g:fired))')
    ok(delay >= 0.1, '>= 0.1 s after resuming', delay)
  end)
end)
