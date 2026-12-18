-- Every TCP socket gets TCP_NODELAY (event/socket.c). On Linux an accepted
-- socket inherits the option from the listener, so the accept-side call
-- (socket.c:239) is only observable on other platforms.
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local describe, it, before_each = t.describe, t.it, t.before_each
local eq, clear, exec_lua, fn = t.eq, n.clear, n.exec_lua, n.fn

describe('TCP server', function()
  before_each(clear)

  it('sets TCP_NODELAY on every TCP socket, accepted ones included', function()
    t.skip(not t.is_os('linux'), '/proc/self/fd')
    local addr = fn.serverstart('127.0.0.1:0')
    fn.sockconnect('tcp', addr, { rpc = true })
    local flags = exec_lua(function()
      vim.wait(200)
      local ffi = require('ffi')
      pcall(ffi.cdef, 'int getsockopt(int, int, int, void *, unsigned int *);')
      local v = ffi.new('int[1]')
      local len = ffi.new('unsigned int[1]')
      local res = {}
      for name in vim.fs.dir('/proc/self/fd') do
        len[0] = ffi.sizeof('int')
        -- IPPROTO_TCP = 6, TCP_NODELAY = 1; fails (and is skipped) for non-TCP fds
        if ffi.C.getsockopt(tonumber(name), 6, 1, v, len) == 0 then
          table.insert(res, v[0] ~= 0)
        end
      end
      return res
    end)
    eq({ true, true, true }, flags) -- listener, connecting side, accepted side
  end)
end)
