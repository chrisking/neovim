-- :write keeps extended attributes when it writes through a backup (os/fs.c
-- os_copy_xattr), including attributes with an empty value.
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local describe, it, before_each, after_each = t.describe, t.it, t.before_each, t.after_each
local eq, clear, command = t.eq, n.clear, n.command

local ffi = require('ffi')
pcall(
  ffi.cdef,
  [[
  int setxattr(const char *path, const char *name, const void *value, size_t size, int flags);
  ssize_t getxattr(const char *path, const char *name, void *value, size_t size);
]]
)

describe(':write with xattrs', function()
  local fname = 'Xtest_write_xattr'
  before_each(function()
    t.skip(not t.is_os('linux'), 'Linux xattrs')
    clear()
    t.write_file(fname, 'old\n')
  end)
  after_each(function()
    os.remove(fname)
  end)

  local function try_set(name, value)
    if ffi.C.setxattr(fname, name, value, #value, 0) ~= 0 then
      t.skip(true, 'filesystem has no user xattrs')
    end
  end

  it('copies an attribute with an empty value', function()
    try_set('user.foundry_empty', '')
    command('set backupcopy=no writebackup nobackup')
    command('edit ' .. fname)
    command('call setline(1, "new")')
    command('write')
    n.assert_alive()
    eq('new\n', t.read_file(fname))
    eq(0, tonumber(ffi.C.getxattr(fname, 'user.foundry_empty', nil, 0)))
  end)

  it('copies attributes with values', function()
    try_set('user.foundry_a', 'xyz')
    command('set backupcopy=no writebackup nobackup')
    command('edit ' .. fname)
    command('call setline(1, "new")')
    command('write')
    local buf = ffi.new('char[16]')
    local len = tonumber(ffi.C.getxattr(fname, 'user.foundry_a', buf, 16))
    eq('xyz', ffi.string(buf, len))
  end)
end)
