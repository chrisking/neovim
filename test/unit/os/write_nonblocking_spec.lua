-- os_write() in non-blocking mode still reports errors other than EAGAIN
-- (os/fs.c). No product caller writes non-blocking; the function is exported.
local t = require('test.unit.testutil')
local describe = t.describe
local itp = t.gen_itp(t.it)
local eq, ffi, to_cstr = t.eq, t.ffi, t.to_cstr

local fs = t.cimport('./src/nvim/os/os.h')
t.cppimport('sys/stat.h')
t.cppimport('fcntl.h')
t.cimport('uv.h')

describe('os_write non-blocking', function()
  itp('returns the error for a read-only descriptor', function()
    local fd = fs.os_open(to_cstr('test/unit/os/write_nonblocking_spec.lua'), ffi.C.kO_RDONLY, 0)
    assert(fd >= 0)
    eq(ffi.C.UV_EBADF, tonumber(fs.os_write(fd, 'abc', 3, true)))
    eq(ffi.C.UV_EBADF, tonumber(fs.os_write(fd, 'abc', 3, false)))
    fs.os_close(fd)
  end)
end)
