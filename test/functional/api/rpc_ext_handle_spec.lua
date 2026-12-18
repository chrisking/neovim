-- The RPC unpacker accepts an object handle in any valid msgpack integer
-- encoding inside the ext, up to a type byte plus a 64-bit integer
-- (msgpack_rpc/unpacker.c, MAX_EXT_LEN).
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local describe, it, before_each = t.describe, t.it, t.before_each
local eq, clear, exec_lua = t.eq, n.clear, n.exec_lua

describe('RPC ext handle', function()
  before_each(clear)

  --- Sends the notification [2, "nvim_buf_set_var", [<buffer ext>, "x", 1]] over a
  --- raw socket connection and returns b:x of buffer 1 (or nil).
  local function set_var_with_handle(ext)
    return exec_lua(function(ext_bytes)
      local msg = '\147\2\176nvim_buf_set_var\147' .. ext_bytes .. '\161x\1'
      local ch = vim.fn.sockconnect('pipe', vim.v.servername)
      vim.api.nvim_chan_send(ch, msg)
      vim.wait(2000, function()
        return vim.b[1].x ~= nil
      end)
      vim.fn.chanclose(ch)
      return vim.b[1].x
    end, ext)
  end

  it('as a fixint (fixext1)', function()
    eq(1, set_var_with_handle('\212\0\1'))
  end)

  it('as a uint64 (ext8 with 9 bytes)', function()
    eq(1, set_var_with_handle('\199\9\0\207\0\0\0\0\0\0\0\1'))
  end)
end)
