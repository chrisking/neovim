-- Exact bytes msgpackdump() writes at the integer and string size boundaries
-- (msgpack_rpc/packer.c). Some choices are valid but not minimal (a 255-byte
-- string is bin16); the bytes are pinned as the C code writes them.
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local describe, it, before_each = t.describe, t.it, t.before_each
local eq, clear, eval = t.eq, n.clear, n.eval

local function dump(expr)
  return eval(('string(msgpackdump([%s], "B"))'):format(expr))
end

describe('msgpackdump() bytes', function()
  before_each(clear)

  it('integers at the fixint/int8/int16 boundaries', function()
    eq('0zE0', dump('-32'))
    eq('0zD0DF', dump('-33'))
    eq('0zD080', dump('-128'))
    eq('0zD1FF7F', dump('-129'))
    eq('0z7F', dump('127'))
    eq('0zCC80', dump('128'))
  end)

  it('strings at the bin8/bin16 boundary', function()
    eq('0zC4FE', dump('repeat("a", 254)'):sub(1, 6))
    eq('0zC500FF', dump('repeat("a", 255)'):sub(1, 8))
    eq('0zC50100', dump('repeat("a", 256)'):sub(1, 8))
  end)
end)
