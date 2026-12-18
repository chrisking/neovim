-- os/mem.c: total physical memory, in KiB.
local t = require('test.unit.testutil')
local describe = t.describe
local itp = t.gen_itp(t.it)
local eq = t.eq

local cimp = t.cimport('./src/nvim/os/os.h')

describe('os_get_total_mem_kib', function()
  itp('is MemTotal from /proc/meminfo on Linux', function()
    local f = io.open('/proc/meminfo')
    if not f then
      return -- not Linux: nothing to compare against
    end
    local meminfo = f:read('*a')
    f:close()
    local kib = assert(tonumber(meminfo:match('MemTotal:%s+(%d+) kB')))
    -- uv_get_total_memory() returns MemTotal * 1024 bytes; nvim divides by 1024.
    eq(kib, tonumber(cimp.os_get_total_mem_kib()))
  end)
end)
