-- Each log message opens and closes $NVIM_LOG_FILE (log.c): logging must not
-- leak file descriptors.
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local describe, it = t.describe, t.it
local eq, clear, exec_lua = t.eq, n.clear, n.exec_lua

describe('logging', function()
  it('closes the log file after each message', function()
    t.skip(not t.is_os('linux'), 'counts /proc/self/fd')
    local testlog = 'Xtest_log_fclose'
    t.finally(function()
      os.remove(testlog)
    end)
    clear({ env = { NVIM_LOG_FILE = testlog } })
    local before, after, logged = unpack(exec_lua(function()
      local function nfds()
        return #vim.fn.readdir('/proc/self/fd')
      end
      local b = nfds()
      for _ = 1, 50 do
        pcall(vim.fn.serverstart, '127.0.0.1:99999') -- logs "Invalid port"
      end
      local a = nfds()
      local f = assert(io.open(vim.env.NVIM_LOG_FILE))
      local text = f:read('*a')
      f:close()
      local _, count = text:gsub('Invalid port', '')
      return { b, a, count }
    end))
    eq(50, logged)
    eq(before, after)
  end)
end)
