-- libcall()/libcallnr() error reporting (os/dl.c).
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local describe, it, before_each = t.describe, t.it, t.before_each
local eq, matches, pcall_err = t.eq, t.matches, t.pcall_err
local clear, command = n.clear, n.command

describe('libcall()', function()
  before_each(function()
    clear()
  end)

  it('fails for a NULL library name (unset environment variable)', function()
    t.skip(not t.is_os('linux'), 'glibc')
    eq(
      'Vim(call):E364: Library call failed for "getenv()"',
      pcall_err(command, "call libcall($FOUNDRY_UNSET_VAR, 'getenv', 'HOME')")
    )
  end)

  it('reports dlerror() first when the function is missing', function()
    t.skip(not t.is_os('linux'), 'glibc')
    matches(
      '^Vim%(call%):dlerror = ".*Xdoesnotexist_',
      pcall_err(command, "call libcallnr('libc.so.6', 'Xdoesnotexist_', '')")
    )
  end)
end)
