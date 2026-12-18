-- os_readv() (os/fs.c). The os_readv block in fs_spec.lua skips itself when the
-- function is not visible through the FFI import, which is the case when
-- struct iovec is unknown; this spec imports sys/uio.h first so it always runs.
local t = require('test.unit.testutil')
local describe = t.describe
local itp = t.gen_itp(t.it)
local eq, ok, ffi, to_cstr = t.eq, t.ok, t.ffi, t.to_cstr

t.cimport('sys/uio.h')
local fs = t.cimport('./src/nvim/os/os.h')
t.cppimport('fcntl.h')

local file = 'Xtest-unit-os-readv.dat'

local function readv(fd, sizes)
  local bufs = {}
  for i, size in ipairs(sizes) do
    bufs[i] = { iov_base = ffi.new('char[?]', size + 1), iov_len = size }
  end
  local iov = ffi.new('struct iovec[?]', #sizes, bufs)
  local eof = ffi.new('bool[1]', true)
  local r = tonumber(fs.os_readv(fd, eof, iov, #sizes, false))
  local out = {}
  for i = 1, #sizes do
    out[i] = ffi.string(bufs[i].iov_base, bufs[i].iov_len)
  end
  return eof[0], r, out
end

describe('os_readv', function()
  local function with_file(f)
    local h = assert(io.open(file, 'wb'))
    h:write('\000\001\002\003\004\005\006')
    h:close()
    local fd = fs.os_open(to_cstr(file), ffi.C.kO_RDONLY, 0)
    ok(fd >= 0)
    f(fd)
    fs.os_close(fd)
    os.remove(file)
  end

  itp('reads zero bytes without reporting EOF', function()
    with_file(function(fd)
      eq({ false, 0, {} }, { readv(fd, {}) })
      eq({ false, 0, { '', '', '' } }, { readv(fd, { 0, 0, 0 }) })
    end)
  end)

  itp('fills the buffers in order and reports EOF at the end', function()
    with_file(function(fd)
      eq({ false, 5, { '\000\001', '\002\003\004' } }, { readv(fd, { 2, 3 }) })
      eq({ true, 2, { '\005\006', '\000\000\000' } }, { readv(fd, { 2, 3 }) })
    end)
  end)
end)
