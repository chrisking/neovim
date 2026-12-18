-- When the shell used to expand a wildcard fails, os/shell.c prints E79 on
-- the last line and keeps it there (hit-enter prompt).
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local Screen = require('test.functional.ui.screen')
local describe, it, before_each = t.describe, t.it, t.before_each

describe('wildcard expansion with a failing shell', function()
  before_each(function()
    t.skip(t.is_os('win'), 'POSIX shell')
    n.clear()
  end)

  it('shows E79 above the hit-enter prompt', function()
    local screen = Screen.new(40, 8)
    n.command('set shell=false')
    n.feed(':args Xd/f$NOSUCH*<CR>')
    screen:expect([[
                                              |
      {1:~                                       }|*2
      {3:                                        }|
      :args Xd/f$NOSUCH*                      |
      E79: Cannot expand wildcards            |
                                              |
      {6:Press ENTER or type command to continue}^ |
    ]])
  end)
end)
