-- A job whose process fails to start leaves no channel behind (channel.c).
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local describe, it, before_each, finally = t.describe, t.it, t.before_each, t.finally

local eq, matches, pcall_err = t.eq, t.matches, t.pcall_err
local clear, command, api, fn = n.clear, n.command, n.api, n.fn
local mkdir, rmdir = t.mkdir, n.rmdir

describe('jobstart() that fails to spawn', function()
  before_each(clear)

  it('does not leave a channel behind', function()
    t.skip(t.is_os('win'), 'N/A for Windows')
    local dir = 'Xtest_spawn_fail_dir'
    mkdir(dir)
    finally(function()
      rmdir(dir)
    end)
    fn.setfperm(dir, 'rw-------') -- not searchable: chdir() in the child fails

    local before = #api.nvim_list_chans()
    for _ = 1, 3 do
      matches(
        '^Vim%(call%):E903: Process failed to start: permission denied: .*',
        pcall_err(command, ("call jobstart(['pwd'], {'cwd': '%s'})"):format(dir))
      )
    end
    eq(before, #api.nvim_list_chans())
  end)
end)
