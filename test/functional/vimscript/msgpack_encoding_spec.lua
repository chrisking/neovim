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

  -- ext8 carries a one-byte length after 0xc7 (#23: the C code used to omit it,
  -- so nvim could not parse its own output).
  it('ext values at the fixext/ext8/ext16 boundaries', function()
    local function ext(len)
      return dump(('{"_TYPE": v:msgpack_types.ext, "_VAL": [5, [repeat("a", %d)]]}'):format(len))
    end
    eq('0zC70005', ext(0))
    eq('0zD40561', ext(1))
    eq('0zD5056161', ext(2))
    eq('0zC7030561.6161', ext(3))
    eq('0zC7FF0561', ext(255):sub(1, 10))
    eq('0zC8010005', ext(256):sub(1, 10))
    for _, len in ipairs({ 0, 1, 2, 3, 4, 8, 16, 254, 255, 256, 300 }) do
      n.command(
        ('let g:v = {"_TYPE": v:msgpack_types.ext, "_VAL": [5, [repeat("a", %d)]]}'):format(len)
      )
      eq(
        { len, 5 },
        eval(
          '[strlen(join(msgpackparse(msgpackdump([g:v]))[0]._VAL[1], "\n")), msgpackparse(msgpackdump([g:v]))[0]._VAL[0]]'
        )
      )
    end
  end)
end)
