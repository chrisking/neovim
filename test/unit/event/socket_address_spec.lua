-- socket_address_tcp_host_end(): which addresses are TCP "host:port" and where
-- the host ends (event/socket.c).
local t = require('test.unit.testutil')
local describe = t.describe
local itp = t.gen_itp(t.it)
local eq, ffi, to_cstr, NULL = t.eq, t.ffi, t.to_cstr, t.NULL

local cimp = t.cimport('./src/nvim/event/socket.h')

--- Index of the end of the host part, or nil for "not TCP".
local function host_end(addr)
  local s = to_cstr(addr)
  local p = cimp.socket_address_tcp_host_end(s)
  if p == NULL then
    return nil
  end
  return tonumber(ffi.cast('char *', p) - ffi.cast('char *', s))
end

describe('socket_address_tcp_host_end', function()
  itp('finds the last colon of host:port', function()
    eq(9, host_end('127.0.0.1:6666'))
    eq(1, host_end('c:1234'))
    eq(4, host_end('../x:1'))
    eq(4, host_end('[::]:1'))
  end)

  itp('says "not TCP" for paths and colon-less names', function()
    eq(nil, host_end('C:/x')) -- a drive letter path
    eq(nil, host_end(':1234')) -- the only colon is first
    eq(nil, host_end('/tmp/nvim.sock'))
  end)
end)
