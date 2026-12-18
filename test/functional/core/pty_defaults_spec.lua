-- Defaults of a pty job (os/pty_proc_unix.c).
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local describe, it, before_each = t.describe, t.it, t.before_each
local eq, clear, exec_lua = t.eq, n.clear, n.exec_lua

local function pty_output(cmd)
  return exec_lua(function(argv)
    local out = {}
    local id = vim.fn.jobstart(argv, {
      pty = true,
      stdout_buffered = true,
      on_stdout = function(_, data)
        out = data
      end,
    })
    vim.fn.jobwait({ id }, 10000)
    return table.concat(out, '\n')
  end, cmd)
end

describe('pty job', function()
  before_each(function()
    t.skip(t.is_os('win'), 'Unix pty')
    clear()
  end)

  it('is 24x80 when no size is given', function()
    t.matches('^24 80', pty_output({ 'stty', 'size' }))
  end)

  it('does not inherit file descriptors nvim opened without CLOEXEC', function()
    t.skip(not t.is_os('linux'), '/proc')
    exec_lua(function()
      _G.leak = io.open('Xpty_leak_probe', 'w')
    end)
    t.finally(function()
      exec_lua('_G.leak:close()')
      os.remove('Xpty_leak_probe')
    end)
    local out = pty_output({ 'sh', '-c', 'ls -l /proc/$$/fd' })
    t.matches('/dev/', out) -- sanity: the listing ran
    eq(nil, out:find('Xpty_leak_probe', 1, true))
  end)
end)
