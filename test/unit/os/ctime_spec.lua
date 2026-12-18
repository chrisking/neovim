-- os_ctime_r() formatting and its "(Invalid)" fallbacks (os/time.c).
local t = require('test.unit.testutil')
local describe = t.describe
local itp = t.gen_itp(t.it)
local eq, ffi = t.eq, t.ffi

local cimp = t.cimport('./src/nvim/os/time.h')

local function ctime(clock, len)
  local c = ffi.new('time_t[1]', clock)
  local buf = ffi.new('char[64]')
  ffi.fill(buf, 63, string.byte('X'))
  cimp.os_ctime_r(c, buf, len, false)
  return ffi.string(buf)
end

describe('os_ctime_r', function()
  itp('formats a valid time like ctime()', function()
    eq(os.date('%a %b %d %H:%M:%S %Y', 0), ctime(0, 64))
  end)

  itp('gives "(Invalid)" when the formatted time does not fit', function()
    -- The date is 24 characters; strftime() gets result_len - 1 = 24 bytes,
    -- which leaves no room for the NUL.
    eq('(Invalid)', ctime(0, 25))
  end)

  itp('gives "(Invalid)", truncated to result_len - 1, for an unrepresentable time', function()
    local huge = 0x7fffffffffffffffLL
    eq('(Invalid)', ctime(huge, 64))
    eq('(Inval', ctime(huge, 8))
  end)
end)
