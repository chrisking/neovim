-- When $NVIM_LOG_FILE cannot be opened, log.c reports that on stderr with the
-- reason and the path, then writes the message itself to stderr.
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local describe, it, before_each, after_each = t.describe, t.it, t.before_each, t.after_each
local eq, matches, clear, fn = t.eq, t.matches, n.clear, n.fn

describe('log file', function()
  local dir = 'Xlogopenfail'
  before_each(function()
    t.skip(t.is_os('win'), 'POSIX paths')
    clear()
    n.mkdir_p(dir)
  end)
  after_each(function()
    n.rmdir(dir)
  end)

  it('that cannot be opened is reported on stderr with the reason and path', function()
    n.command(('let $NVIM_LOG_FILE = "%s/log"'):format(dir))
    local out = fn.system({
      n.nvim_prog,
      '--clean',
      '--headless',
      '-c',
      ("call delete('%s', 'rf') | silent! call serverstart('127.0.0.1:99999') | qa!"):format(dir),
    })
    eq(0, n.eval('v:shell_error'))
    matches(
      'open_log_file:%d+: failed to open %$NVIM_LOG_FILE %(No such file or directory%): '
        .. dir
        .. '/log\n',
      out
    )
    matches('Invalid port: 99999', out)
  end)
end)
