-- Running 'shell' (os/shell.c do_os_system / call_shell).
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local describe, it, before_each = t.describe, t.it, t.before_each
local eq, matches = t.eq, t.matches
local clear, command, fn = n.clear, n.command, n.fn

describe('shell', function()
  before_each(function()
    t.skip(t.is_os('win'), 'POSIX shell')
    clear()
  end)

  it('that fails to start is named in the message', function()
    command('set shell=Xnosuchshell')
    matches(
      'shell failed to start: no such file or directory: Xnosuchshell\n',
      n.exec_capture('!true')
    )
  end)

  it('system() with empty input gives the command no stdin pipe', function()
    eq('nopipe\n', fn.system('test -p /dev/stdin && echo pipe || echo nopipe', ''))
    eq('pipe\n', fn.system('test -p /dev/stdin && echo pipe || echo nopipe', 'x'))
  end)
end)
