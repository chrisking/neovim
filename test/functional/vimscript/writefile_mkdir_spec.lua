-- writefile(..., "p") with a name that ends in a separator (os/fs.c os_file_mkdir).
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local describe, it, before_each = t.describe, t.it, t.before_each
local eq, clear, command, api = t.eq, n.clear, n.command, n.api

describe('writefile() with "p"', function()
  before_each(clear)

  it('reports EPERM for a directory name with a trailing separator', function()
    t.skip(t.is_os('win'), 'POSIX error text')
    command('silent! call writefile([], "Xnodir.d/", "p")')
    eq(
      "E482: Can't open file Xnodir.d/ for writing: operation not permitted",
      api.nvim_get_vvar('errmsg')
    )
  end)
end)
