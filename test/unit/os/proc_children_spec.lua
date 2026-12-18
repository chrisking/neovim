-- os_proc_children() argument check (os/proc.c).
local t = require('test.unit.testutil')
local describe = t.describe
local itp = t.gen_itp(t.it)
local eq, ffi = t.eq, t.ffi

local cimp = t.cimport('./src/nvim/os/proc.h')

describe('os_proc_children', function()
  itp('returns 2 for a negative pid', function()
    local list = ffi.new('int*[1]')
    local count = ffi.new('size_t[1]')
    eq(2, cimp.os_proc_children(-1, list, count))
  end)
end)
