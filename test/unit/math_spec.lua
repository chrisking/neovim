local t = require('test.unit.testutil')
local describe = t.describe
local itp = t.gen_itp(t.it)

local cimport = t.cimport
local cppimport = t.cppimport
local eq = t.eq
local ffi = t.ffi

local m = cimport('./src/nvim/math.h')
cppimport('math.h')

local OK, FAIL = 1, 0
local INT_MAX, INT_MIN = 2147483647, -2147483648

--- Builds a double from its IEEE 754 bit pattern.
local function from_bits(u)
  local b = ffi.new('union { double d; uint64_t u; }')
  b.u = u
  return b.d
end

local inf = from_bits(0x7ff0000000000000ULL)
local qnan = from_bits(0x7ff8000000000000ULL)
local snan = from_bits(0x7ff0000000000001ULL)
local neg_nan = from_bits(0xfff8000000000000ULL)
local min_sub = from_bits(1ULL) -- smallest subnormal
local max_sub = from_bits(0x000fffffffffffffULL) -- largest subnormal
local min_norm = from_bits(0x0010000000000000ULL) -- DBL_MIN
local max_norm = from_bits(0x7fefffffffffffffULL) -- DBL_MAX

describe('xfpclassify', function()
  itp('classifies zeros', function()
    eq(ffi.C.kFP_ZERO, m.xfpclassify(0.0))
    eq(ffi.C.kFP_ZERO, m.xfpclassify(from_bits(0x8000000000000000ULL)))
  end)

  itp('classifies subnormals', function()
    eq(ffi.C.kFP_SUBNORMAL, m.xfpclassify(min_sub))
    eq(ffi.C.kFP_SUBNORMAL, m.xfpclassify(max_sub))
    eq(ffi.C.kFP_SUBNORMAL, m.xfpclassify(-min_sub))
  end)

  itp('classifies normals', function()
    for _, d in ipairs({ 1.0, -1.5, 0.1, min_norm, max_norm, -max_norm }) do
      eq(ffi.C.kFP_NORMAL, m.xfpclassify(d))
    end
  end)

  itp('classifies infinities', function()
    eq(ffi.C.kFP_INFINITE, m.xfpclassify(inf))
    eq(ffi.C.kFP_INFINITE, m.xfpclassify(-inf))
  end)

  itp('classifies quiet, signaling and negative NaN', function()
    eq(ffi.C.kFP_NAN, m.xfpclassify(qnan))
    eq(ffi.C.kFP_NAN, m.xfpclassify(snan))
    eq(ffi.C.kFP_NAN, m.xfpclassify(neg_nan))
  end)
end)

describe('xisinf and xisnan', function()
  itp('return exactly 1 or 0', function()
    eq(1, m.xisinf(inf))
    eq(1, m.xisinf(-inf))
    eq(0, m.xisinf(qnan))
    eq(0, m.xisinf(max_norm))
    eq(0, m.xisinf(0.0))
    eq(1, m.xisnan(qnan))
    eq(1, m.xisnan(snan))
    eq(1, m.xisnan(neg_nan))
    eq(0, m.xisnan(inf))
    eq(0, m.xisnan(min_sub))
  end)
end)

describe('xctz', function()
  itp('returns 64 for zero', function()
    eq(64, m.xctz(0))
  end)

  itp('counts trailing zero bits', function()
    eq(0, m.xctz(1))
    eq(1, m.xctz(2))
    eq(4, m.xctz(0xf0))
    eq(0, m.xctz(0xffffffffffffffffULL))
    eq(32, m.xctz(0x100000000ULL))
    eq(63, m.xctz(0x8000000000000000ULL))
  end)
end)

describe('xpopcount', function()
  itp('counts set bits', function()
    eq(0, m.xpopcount(0))
    eq(1, m.xpopcount(1))
    eq(1, m.xpopcount(0x8000000000000000ULL))
    eq(8, m.xpopcount(0xff))
    eq(32, m.xpopcount(0x5555555555555555ULL))
    eq(64, m.xpopcount(0xffffffffffffffffULL))
  end)
end)

describe('vim_append_digit_int', function()
  local function append(value, digit)
    local v = ffi.new('int[1]', value)
    local ret = m.vim_append_digit_int(v, digit)
    return ret, v[0]
  end

  itp('appends a digit', function()
    eq({ OK, 123 }, { append(12, 3) })
    eq({ OK, 9 }, { append(0, 9) })
    eq({ OK, 0 }, { append(0, 0) })
  end)

  itp('accepts the largest value that fits', function()
    eq({ OK, INT_MAX }, { append(214748364, 7) })
  end)

  itp('fails on overflow and leaves the value unchanged', function()
    eq({ FAIL, 214748364 }, { append(214748364, 8) })
    eq({ FAIL, 214748365 }, { append(214748365, 0) })
    eq({ FAIL, INT_MAX }, { append(INT_MAX, 1) })
  end)
end)

describe('trim_to_int', function()
  itp('keeps values in range', function()
    eq(0, m.trim_to_int(0))
    eq(-5, m.trim_to_int(-5))
    eq(INT_MAX, m.trim_to_int(INT_MAX))
    eq(INT_MIN, m.trim_to_int(INT_MIN))
  end)

  itp('clamps values out of range', function()
    eq(INT_MAX, m.trim_to_int(2147483648LL))
    eq(INT_MIN, m.trim_to_int(-2147483649LL))
    eq(INT_MAX, m.trim_to_int(0x7fffffffffffffffLL))
    eq(INT_MIN, m.trim_to_int(-0x7fffffffffffffffLL - 1))
  end)
end)
