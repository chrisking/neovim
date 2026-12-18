-- $VIMRUNTIME derived from 'helpfile' (os/env.c vim_getenv, remove_tail and
-- vim_unsetenv_ext).
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local describe, it, before_each, finally = t.describe, t.it, t.before_each, t.finally
local eq, clear, command, eval, fn = t.eq, n.clear, n.command, n.eval, n.fn

describe('$VIMRUNTIME from helpfile', function()
  before_each(clear)

  it('is the directory above doc/, and follows a new helpfile', function()
    n.mkdir_p('Xvrt_a/doc')
    n.mkdir_p('Xvrt_b/doc')
    finally(function()
      n.rmdir('Xvrt_a')
      n.rmdir('Xvrt_b')
    end)
    local a = fn.fnamemodify('Xvrt_a', ':p'):gsub('/$', '')
    local b = fn.fnamemodify('Xvrt_b', ':p'):gsub('/$', '')
    command('unlet $VIM')
    command('unlet $VIMRUNTIME')
    command("exe 'set helpfile=' .. fnameescape(fnamemodify('Xvrt_a/doc/help.txt', ':p'))")
    eq(a, eval('$VIMRUNTIME'))
    -- Unsetting some other variable must not affect how $VIMRUNTIME was set.
    command('unlet $FOUNDRY_X')
    command("exe 'set helpfile=' .. fnameescape(fnamemodify('Xvrt_b/doc/help.txt', ':p'))")
    eq(b, eval('$VIMRUNTIME'))
  end)
end)
