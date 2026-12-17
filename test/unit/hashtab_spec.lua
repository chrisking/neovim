local t = require('test.unit.testutil')
local describe = t.describe
local itp = t.gen_itp(t.it)

local cimport = t.cimport
local eq = t.eq
local ffi = t.ffi

local h = cimport('./src/nvim/hashtab.h')

local OK = 1

--- Returns a C string for `s`; keep it referenced as long as the table holds it.
local function key(s)
  return ffi.new('char[?]', #s + 1, s)
end

local function new_ht()
  local ht = ffi.new('hashtab_T[1]')
  h.hash_init(ht)
  return ht
end

--- Adds 'k1' .. 'k<n>' to `ht` and returns the C keys plus the mask after each add.
local function add_keys(ht, n)
  local keys, masks = {}, {}
  for i = 1, n do
    keys[i] = key('k' .. i)
    eq(OK, h.hash_add(ht, keys[i]))
    masks[i] = tonumber(ht[0].ht_mask)
  end
  return keys, masks
end

--- Returns the keys in array order, which is the order Vimscript dicts iterate in.
local function array_order(ht)
  local removed = h._hash_key_removed()
  local order = {}
  for i = 0, tonumber(ht[0].ht_mask) do
    local k = ht[0].ht_array[i].hi_key
    if k ~= nil and k ~= removed then
      order[#order + 1] = ffi.string(k)
    end
  end
  return order
end

local function rep(v, n)
  local r = {}
  for i = 1, n do
    r[i] = v
  end
  return r
end

describe('hash_hash', function()
  itp('hashes with hash * 101 + byte, wrapping at 64 bits', function()
    eq(0ULL, h.hash_hash(''))
    eq(97ULL, h.hash_hash('a'))
    eq(9895ULL, h.hash_hash('ab'))
    eq(999494ULL, h.hash_hash('abc'))
    eq(15158221009488680268ULL, h.hash_hash('hello world'))
    eq(8882820102108498160ULL, h.hash_hash(string.rep('z', 40)))
  end)

  itp('hash_hash_len hashes only the first len bytes', function()
    eq(0ULL, h.hash_hash_len('abc', 0))
    eq(9895ULL, h.hash_hash_len('abc', 2))
    eq(h.hash_hash('hello world'), h.hash_hash_len('hello world!!', 11))
  end)
end)

describe('hashtab', function()
  itp('starts empty in its small array', function()
    local ht = new_ht()
    eq(15, tonumber(ht[0].ht_mask))
    eq(0, tonumber(ht[0].ht_used))
    eq(0, tonumber(ht[0].ht_filled))
    eq(true, ht[0].ht_array == ht[0].ht_smallarray)
  end)

  itp('finds added keys and not missing ones', function()
    local ht = new_ht()
    local keys = add_keys(ht, 3)
    for i = 1, 3 do
      local hi = h.hash_find(ht, 'k' .. i)
      eq(true, hi.hi_key == keys[i])
      eq(h.hash_hash('k' .. i), hi.hi_hash)
    end
    eq(true, h.hash_find(ht, 'k4').hi_key == nil)
    eq(true, h.hash_find_len(ht, 'k2x', 2).hi_key == keys[2])
    eq(3, tonumber(ht[0].ht_used))
  end)

  itp('grows at 2/3 full: to 64 slots at 15 keys, to 256 at 43', function()
    local ht = new_ht()
    local _, masks = add_keys(ht, 50)
    local expected = rep(15, 14)
    vim.list_extend(expected, rep(63, 28))
    vim.list_extend(expected, rep(255, 8))
    eq(expected, masks)
    h.hash_clear(ht)
  end)

  itp('places keys by hash and probe sequence', function()
    local ht = new_ht()
    add_keys(ht, 50)
    -- stylua: ignore
    eq({
      'k30', 'k31', 'k32', 'k33', 'k34', 'k35', 'k36', 'k37', 'k38', 'k39',
      'k10', 'k11', 'k12', 'k13', 'k14', 'k15', 'k16', 'k17', 'k18', 'k19',
      'k49', 'k40', 'k1', 'k2', 'k43', 'k4', 'k5', 'k6', 'k7', 'k8', 'k9',
      'k41', 'k42', 'k3', 'k44', 'k45', 'k46', 'k47', 'k48', 'k20', 'k21',
      'k22', 'k23', 'k24', 'k25', 'k26', 'k27', 'k28', 'k29', 'k50',
    }, array_order(ht))
    h.hash_clear(ht)
  end)

  itp('marks a removed slot with HI_KEY_REMOVED and reuses it', function()
    local ht = new_ht()
    local keys = add_keys(ht, 3)
    local hi = h.hash_find(ht, 'k2')
    h.hash_remove(ht, hi)
    eq(true, hi.hi_key == h._hash_key_removed())
    eq(2, tonumber(ht[0].ht_used))
    eq(3, tonumber(ht[0].ht_filled))
    eq(true, h.hash_find(ht, 'k2').hi_key ~= keys[2])
    eq(OK, h.hash_add(ht, keys[2]))
    eq(3, tonumber(ht[0].ht_used))
    eq(3, tonumber(ht[0].ht_filled))
  end)

  itp('shrinks when under 1/5 full, back to the small array', function()
    local ht = new_ht()
    local keys = add_keys(ht, 50)
    local shape = {}
    for i = 1, 50 do
      h.hash_remove(ht, h.hash_find(ht, keys[i]))
      shape[i] = tonumber(ht[0].ht_mask) .. '/' .. tonumber(ht[0].ht_filled)
    end
    local expected = rep('255/50', 17)
    vim.list_extend(expected, rep('127/32', 16))
    vim.list_extend(expected, rep('63/16', 8))
    vim.list_extend(expected, rep('31/8', 4))
    vim.list_extend(expected, rep('15/4', 5))
    eq(expected, shape)
    eq(true, ht[0].ht_array == ht[0].ht_smallarray)
  end)

  itp('does not resize while locked, and resizes on unlock', function()
    local ht = new_ht()
    local keys = add_keys(ht, 50)
    h.hash_lock(ht)
    for i = 1, 45 do
      h.hash_remove(ht, h.hash_find(ht, keys[i]))
    end
    eq(255, tonumber(ht[0].ht_mask))
    eq(5, tonumber(ht[0].ht_used))
    h.hash_unlock(ht)
    eq(31, tonumber(ht[0].ht_mask))
    eq(5, tonumber(ht[0].ht_filled))
    eq({ 'k46', 'k47', 'k48', 'k49', 'k50' }, (function()
      local o = array_order(ht)
      table.sort(o)
      return o
    end)())
    h.hash_clear(ht)
  end)
end)
