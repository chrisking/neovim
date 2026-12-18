-- A backslash in $NVIM_APPNAME becomes '-' in name-like uses such as the server
-- socket name (os/stdpaths.c get_appname).
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local describe, it, finally = t.describe, t.it, t.finally
local clear, api = n.clear, n.api

describe('$NVIM_APPNAME', function()
  it('with a backslash gives a name-like server name', function()
    t.skip(t.is_os('win'), 'backslash is a separator on Windows')
    local xdg_run = 'Xtest-appname-bs-run' -- short: the socket name must fit sun_path
    t.mkdir(xdg_run)
    finally(function()
      n.rmdir(xdg_run)
    end)
    clear({
      args_rm = { '--listen' },
      env = { NVIM_APPNAME = 'rel\\app', XDG_RUNTIME_DIR = xdg_run },
    })
    t.matches([[/rel%-app%.%d+]], api.nvim_get_vvar('servername'))
  end)
end)
