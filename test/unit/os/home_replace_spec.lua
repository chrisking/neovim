-- home_replace() with a nearly full destination (os/env.c).
local t = require('test.unit.testutil')
local describe = t.describe
local itp = t.gen_itp(t.it)
local eq, ffi, to_cstr, NULL = t.eq, t.ffi, t.to_cstr, t.NULL

local cimp = t.cimport('./src/nvim/os/os.h')

describe('home_replace', function()
  itp('writes nothing when only the NUL fits', function()
    cimp.os_setenv(to_cstr('HOME'), to_cstr('/tmp/Xfoundry_home'), 1)
    local dst = ffi.new('char[8]', 'zzzzzzz')
    local r = cimp.home_replace(NULL, to_cstr('/tmp/Xfoundry_home/x'), dst, 1, true)
    eq(0, tonumber(r))
    eq('', ffi.string(dst))
  end)

  itp('replaces $HOME with ~ when there is room', function()
    cimp.os_setenv(to_cstr('HOME'), to_cstr('/tmp/Xfoundry_home'), 1)
    local dst = ffi.new('char[16]')
    local r = cimp.home_replace(NULL, to_cstr('/tmp/Xfoundry_home/x'), dst, 16, true)
    eq('~/x', ffi.string(dst))
    eq(3, tonumber(r))
  end)
end)
