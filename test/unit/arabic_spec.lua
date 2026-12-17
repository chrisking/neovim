local t = require('test.unit.testutil')
local describe = t.describe
local itp = t.gen_itp(t.it)

local cimport = t.cimport
local eq = t.eq
local ffi = t.ffi

local m = cimport('./src/nvim/arabic.h')

local HAMZA, ALEF, BEH, LAM = 0x0621, 0x0627, 0x0628, 0x0644
local ALEF_MADDA = 0x0622
local FATHA, SHADDA = 0x064e, 0x0651
local FYEH = 0x06cc

--- Shapes `c` (with composing char `c1`) between logical neighbours `prev` and `next`.
--- Returns the shaped char and what is left of the composing char.
local function shape(c, c1, prev, prev1, next)
  local c1p = ffi.new('int[1]', c1)
  local r = m.arabic_shape(c, c1p, prev, prev1, next)
  return { r, c1p[0] }
end

describe('arabic_shape', function()
  itp('passes non-Arabic characters through', function()
    eq({ 0x61, 0 }, shape(0x61, 0, BEH, 0, BEH))
    eq({ 0x20, FATHA }, shape(0x20, FATHA, BEH, 0, BEH))
  end)

  itp('gives the four forms of a joining letter', function()
    eq({ 0xfe8f, 0 }, shape(BEH, 0, 0, 0, 0)) -- isolated
    eq({ 0xfe91, 0 }, shape(BEH, 0, 0, 0, BEH)) -- initial
    eq({ 0xfe92, 0 }, shape(BEH, 0, BEH, 0, BEH)) -- medial
    eq({ 0xfe90, 0 }, shape(BEH, 0, BEH, 0, 0)) -- final
  end)

  itp('keeps the composing character of a shaped letter', function()
    eq({ 0xfe92, FATHA }, shape(BEH, FATHA, BEH, 0, BEH))
  end)

  itp('finds the first and last letters of the table', function()
    eq({ 0xfe80, 0 }, shape(HAMZA, 0, BEH, 0, BEH)) -- HAMZA never joins
    eq({ 0xfbfc, 0 }, shape(FYEH, 0, 0, 0, 0))
    eq({ 0xfbff, 0 }, shape(FYEH, 0, BEH, 0, BEH))
  end)

  itp('does not join after a letter with no initial or medial form', function()
    -- ALEF has only isolated and final forms: the next letter starts a new word.
    eq({ 0xfe91, 0 }, shape(BEH, 0, ALEF, 0, BEH))
    eq({ 0xfe8f, 0 }, shape(BEH, 0, HAMZA, 0, 0))
  end)

  itp('joins after a harakah that has a medial but no initial form', function()
    -- FATHA and SHADDA have medial forms but no initial form; either is enough.
    eq({ 0xfe90, 0 }, shape(BEH, 0, FATHA, 0, 0))
    eq({ 0xfe92, 0 }, shape(BEH, 0, SHADDA, 0, BEH))
  end)

  itp('combines LAM with ALEF into one ligature', function()
    eq({ 0xfefb, 0 }, shape(LAM, ALEF, 0, 0, 0)) -- isolated
    eq({ 0xfefc, 0 }, shape(LAM, ALEF, BEH, 0, 0)) -- final
    eq({ 0xfef5, 0 }, shape(LAM, ALEF_MADDA, 0, 0, 0))
    -- No joining after a LAM-ALEF that precedes it.
    eq({ 0xfefb, 0 }, shape(LAM, ALEF, LAM, ALEF, 0))
    eq({ 0xfe8f, 0 }, shape(BEH, 0, LAM, ALEF, 0))
  end)
end)
