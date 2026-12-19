-- Differential fuzz of the printf engine (strings.c vim_vsnprintf_typval):
-- random and hand-picked format strings, valid and invalid (positional %1$,
-- *, *N$, .*N$, huge widths and precisions, length modifiers, unknown
-- conversions, NULL %s), through both entry points:
--   * a C va_list: vim_snprintf() called through LuaJIT's FFI;
--   * typval_T arguments: Vimscript printf().
-- Sourced by printf_fuzz.vim; foundry/bin/diffrun compares the reference and
-- the current build. Deterministic: a fixed-seed LCG, and every pointer the
-- engine can see sits at a fixed address (two pages mapped with
-- MAP_FIXED_NOREPLACE), so %d of a pointer, %p and %s give the same text in
-- both builds. On x86-64 the first 3 integer arguments after the format and
-- 8 doubles go in registers, the rest of the integer arguments on the stack;
-- (28 of them: LuaJIT passes at most 32 stack slots). Every slot is a valid string pointer (or NULL), so any sequence of va_arg
-- types reads defined data, identically in both builds.
local ffi = require('ffi')
ffi.cdef([[
void *mmap(void *addr, size_t length, int prot, int flags, int fd, long offset);
int vim_snprintf(char *str, size_t str_m, const char *fmt, ...);
]])

local out = assert(io.open(os.getenv('DIFFRUN_OUT'), 'a'))
local function rec(s)
  out:write(s, '\n')
end

local N_VA = tonumber(vim.g.printf_fuzz_n_va or 6000)
local N_TV = tonumber(vim.g.printf_fuzz_n_tv or 6000)

-- LCG (glibc constants), deterministic in both builds.
local seed = tonumber(vim.g.printf_fuzz_seed or 20261219)
local function rnd(n) -- 0 .. n-1
  seed = (seed * 1103515245 + 12345) % 2147483648
  return math.floor(seed / 65536) % n
end
local function pick(t)
  return t[rnd(#t) + 1]
end

-- Fixed-address argument pages: low (int value 65536 + k) and high (int
-- value negative as an int, 0xffff0000 + k as a long).
local MAP = 0x02 + 0x20 + 0x100000 -- MAP_PRIVATE|MAP_ANONYMOUS|MAP_FIXED_NOREPLACE
local lo = ffi.C.mmap(ffi.cast('void *', 0x10000), 4096, 3, MAP, -1, 0)
local hi = ffi.C.mmap(ffi.cast('void *', 0xffff0000), 4096, 3, MAP, -1, 0)
assert(ffi.cast('uintptr_t', lo) == 0x10000 and ffi.cast('uintptr_t', hi) == 0xffff0000, 'mmap')
local strs = { 'abc', '', '界界x', 'a\tb', 'é', 'hello world', '%d%s', 'x' }
local slots = {}
for i, s in ipairs(strs) do
  local p = ffi.cast('char *', 0x10000 + 64 * i)
  ffi.copy(p, s)
  slots[#slots + 1] = p
  local q = ffi.cast('char *', 0xffff0000 + 64 * i + 7)
  ffi.copy(q, s:upper())
  slots[#slots + 1] = q
end
local doubles = { 1.5, -0.0, 1e308, 1e-300, 0.1, 123456789.125, 1e7, 0.001,
  0.0009999, -2.5e-7, 1 / 0, -1 / 0, 0 / 0, 100, 9.999999e6, 1e15 }

local function esc(s)
  return (s:gsub('[%z\1-\31\127-\255]', function(c)
    return ('\\x%02x'):format(c:byte())
  end))
end
local function summary(s) -- long results: length, a checksum and the ends
  if #s <= 160 then
    return esc(s)
  end
  local h = 0
  for i = 1, #s do
    h = (h * 31 + s:byte(i)) % 4294967296
  end
  return ('<%d bytes, hash %d> %s ... %s'):format(#s, h, esc(s:sub(1, 80)), esc(s:sub(-40)))
end

-- Format generator.
local plain = { 'a', 'xy', ' ', '\t', 'é', '界', '%%', '-', '1', '$', '*', '.' }
local posd = { '1', '2', '3', '1', '2', '0', '00', '01', '10', '1048576', '1048577', '99999999999', '' }
local widths = { '1', '5', '20', '0', '07', '1048576', '1048577', '4294967296', '99999999999', '300' }
local precs = { '', '0', '1', '3', '10', '340', '400', '1048576', '1048577', '99999999999' }
local lens = { '', '', '', '', 'h', 'l', 'll', 'z', 'hh', 'L', 'j', 'lll' }
local convs = { 'd', 'i', 'u', 'o', 'x', 'X', 'b', 'B', 'c', 's', 'S', 'p', 'f', 'F', 'e',
  'E', 'g', 'G', '%', 'D', 'U', 'O', 'n', 'y', 'z', '*', '$', '', 'd', 's', 'f', 'x' }
local flagc = { '0', '-', '+', ' ', '#', "'" }

local function gen_spec(no_p)
  local t = { '%' }
  if rnd(4) == 0 then
    t[#t + 1] = pick(posd) .. (rnd(8) == 0 and '' or '$')
  end
  for _ = 1, rnd(4) do
    t[#t + 1] = pick(flagc)
  end
  local w = rnd(6)
  if w == 1 then
    t[#t + 1] = pick(widths)
  elseif w == 2 then
    t[#t + 1] = '*'
  elseif w == 3 then
    t[#t + 1] = '*' .. pick(posd) .. (rnd(6) == 0 and '' or '$')
  end
  local pr = rnd(6)
  if pr == 1 then
    t[#t + 1] = '.' .. pick(precs)
  elseif pr == 2 then
    t[#t + 1] = '.*'
  elseif pr == 3 then
    t[#t + 1] = '.*' .. pick(posd) .. (rnd(6) == 0 and '' or '$')
  end
  t[#t + 1] = pick(lens)
  local c = pick(convs)
  if no_p and c == 'p' then
    c = 'x'
  end
  t[#t + 1] = c
  return table.concat(t)
end

-- A positional format that parse_fmt_types accepts (most random ones don't).
local ptypes = { 'd', 'ld', 'lld', 'zd', 'u', 'x', 'lu', 'c', 's', 'S', 'f', 'e', 'g', 'b', 'i', 'X' }
local function gen_positional(no_p)
  local n = rnd(5) + 1
  local ty = {}
  for k = 1, n do
    ty[k] = pick(ptypes)
  end
  local ints = {}
  for k = 1, n do
    if ty[k] == 'd' or ty[k] == 'i' then
      ints[#ints + 1] = k
    end
  end
  local used, t = {}, {}
  local order = {}
  for k = 1, n do
    order[k] = k
  end
  for k = n, 2, -1 do
    local j = rnd(k) + 1
    order[k], order[j] = order[j], order[k]
  end
  for _ = 1, rnd(3) do
    order[#order + 1] = rnd(n) + 1
  end
  for _, k in ipairs(order) do
    local s = { '%', tostring(k), '$' }
    for _ = 1, rnd(3) do
      s[#s + 1] = pick(flagc)
    end
    if #ints > 0 and rnd(3) == 0 then
      local m = pick(ints)
      used[m] = true
      s[#s + 1] = '*' .. m .. '$'
    elseif rnd(3) == 0 then
      s[#s + 1] = pick(widths):sub(1, 2)
    end
    if #ints > 0 and rnd(4) == 0 then
      local m = pick(ints)
      used[m] = true
      s[#s + 1] = '.*' .. m .. '$'
    elseif rnd(3) == 0 then
      s[#s + 1] = '.' .. pick(precs):sub(1, 2)
    end
    s[#s + 1] = ty[k]
    used[k] = true
    t[#t + 1] = table.concat(s)
    t[#t + 1] = pick(plain)
  end
  local f = table.concat(t)
  if no_p then
    f = f:gsub('p', 'x')
  end
  return f
end

local function gen_fmt(no_p)
  if rnd(4) == 0 then
    return gen_positional(no_p)
  end
  local t = {}
  for _ = 1, rnd(5) + 1 do
    if rnd(3) == 0 then
      t[#t + 1] = pick(plain)
    else
      t[#t + 1] = gen_spec(no_p)
    end
  end
  return table.concat(t)
end

local hand = {
  '', 'plain', '%', '%%', '%5%', '%-5%x', '%s', '%5s', '%.3s', '%-8.2s|', '%S', '%5S', '%.1S',
  '%.2S', '%d', '%5d', '%-5d|', '%05d', '%+d', '% d', '%+ d', '%.0d', '%.0x', '%#o', '%#.0o',
  '%#x', '%#X', '%#b', '%#B', '%b', '%B', '%c', '%5c|', '%-3c|', '%p', '%20p', '%.0p', '%hd',
  '%hu', '%hhd', '%ld', '%lld', '%zd', '%zu', '%lu', '%llu', '%D', '%U', '%O', '%lD', '%llD',
  '%f', '%.0f', '%.340f', '%.400f', '%.1048576f', '%e', '%.0e', '%.400e', '%E', '%g', '%G',
  '%.3g', '%#g', '%010.3f', '%-010.3f|', '%+f', '% f', '%010f', '%F', '%010e', '%*d', '%-*d|',
  '%.*d', '%*.*f', '%*s', '%.*s', '%1$s', '%1$d %1$d', '%2$s %1$s', '%1$d%1$ld', '%1$d%1$i',
  '%1$*1$d', '%1$*2$d', '%2$*1$d', '%1$*1$c', '%1$*1$ld', '%*1$d %d', '%*1$d', '%.*1$d',
  '%1$.*2$f', '%3$*1$.*2$f', '%0$d', '%01$d', '%1$', '%$d', '%1$h*', '%**', '%1$%', '%1$y',
  '%1$d %y', '%2$d', '%1$d %3$d', '%1048576$d', '%1048577$d', '%99999999999$d', '%*0$d',
  '%.*0$d', '%*99999999999$d', '%1$*d', '%1$.*d', '%*5', '%.*5', '%*5x', '%1$-*2$s|',
  '%1048576d', '%1048577d', '%99999999999d', '%.1048577d', '%.99999999999s', '%4294967296d',
  'a%', 'a%5', 'a%-', 'a%.', 'a%*', 'a%l', 'a%ll', 'a%h', 'a%z', '%n', '%y', '%5y', '%-5y|',
  '%05y', '%hy', '%1$s%2$s%3$s%4$s%5$s%6$s%7$s%8$s%9$s%10$s%11$s%12$s',
  '%s%s%s%s%s%s%s%s%s%s%s%s%s%s%s%s', '%f%f%f%f%f%f%f%f%f%f%f%f',
  '%d%f%s%e%c%g%x%f%u%f%o%f%b%f%d%f%s%f', '%*.*s%*.*d', '%-+ #0\'5.3d',
}

-- C va_list path ------------------------------------------------------------
local buf = ffi.new('char[2100]')
local sizes = { 0, 1, 2, 7, 64, 2000 }
local function va_case(i, fmt, nslots)
  local str_m = sizes[rnd(#sizes) + 1]
  ffi.fill(buf, 2100, 0x5a)
  -- NULL among the integer slots now and then
  local args = {}
  for k = 1, nslots do
    args[k] = (rnd(25) == 0) and ffi.cast('char *', nil) or pick(slots)
  end
  for k = 1, 8 do
    table.insert(args, rnd(#args + 1) + 1, pick(doubles))
  end
  vim.v.errmsg = ''
  local r = ffi.C.vim_snprintf(str_m == 0 and nil or buf, str_m, fmt, unpack(args))
  local got = ffi.string(buf, math.min(str_m + 4, 2100))
  rec(('va %d [%s] m=%d -> %d %s | %s'):format(i, esc(fmt), str_m, r, summary(got), vim.v.errmsg))
end

for i, fmt in ipairs(hand) do
  va_case(i, fmt, 28)
end
for i = 1, N_VA do
  va_case(1000 + i, gen_fmt(false), 28)
end

-- typval_T path (printf()) --------------------------------------------------
-- No INT_MIN: as a `*` width it makes min_field_width (size_t)-INT_MIN and the
-- second such field trips the `pn <= SIZE_MAX - str_l` assert in both builds
-- (abort_width.vim).
local pool = { 0, 1, -1, 42, 65, 0x263a, -2147483647, 2147483647, 2147483648, -9007199254740992,
  1.5, -0.0, 1e308, 1e-300, 0.1, 123456789.125, 1e7, 0.001, 1 / 0, -1 / 0, 0 / 0, 2000000,
  -2000000, 1048576, 1048577, '', 'abc', '界界x', 'a\tb', 'é', '12', '-7', vim.NIL, true,
  false, { 1, 'two' }, { a = 1 }, {} }
local numpool = { 0, 1, -1, 42, 65, -2147483647, 2147483647, 2147483648, 1.5, -0.0, 1e308,
  0.1, 1 / 0, 0 / 0, 2000000, 1048576, vim.NIL, true, false }
local function tv_case(i, fmt)
  local no_p = fmt:find('p', 1, true) ~= nil
  local args = {}
  for _ = 1, rnd(7) do
    args[#args + 1] = pick(no_p and numpool or pool)
  end
  vim.v.errmsg = ''
  local ok, r = pcall(vim.fn.printf, fmt, unpack(args))
  local res = ok and summary(r) or ('ERROR ' .. tostring(r))
  rec(('tv %d [%s] #%d -> %s | %s'):format(i, esc(fmt), #args, res, vim.v.errmsg))
end

for i, fmt in ipairs(hand) do
  tv_case(i, fmt)
end
-- Hand-picked argument lists.
local tv_hand = {
  { '%d|%x|%o|%b|%u', -2147483648, -2147483648, -2147483648, -2147483648, -2147483648 },
  { '%ld|%lld|%hd|%hu|%zd|%zu', -9007199254740992, -1, 32768, 65537, -5, -5 },
  { '%*d9', 2000000, 1 }, { '%.*f', 2000000, 1.5 }, { '%*d', 1048577, 1 }, { '%*d|', -5, 1 },
  { '%*d', 1048576, 1 }, { '%.*s|', -1, 'abc' }, { '%s', vim.NIL }, { '%5s|', true },
  { '%s', { 1, { 2 } } }, { '%s', { a = { b = 1 } } }, { '%d', '12abc' }, { '%d', { 1 } },
  { '%f', 'x' }, { '%f', 3 }, { '%c', 256 + 65 }, { '%c', 0 }, { '%S', 'a界b' },
  { '%3$s %1$s %2$s', 'a', 'b', 'c' }, { '%1$s %1$s', 'a' }, { '%2$s', 'a' },
  { '%1$s', 'a', 'b' }, { '%1$*2$d|', 5, 8 }, { '%1$*2$d|', 5, -8 }, { '%1$.*2$f', 3.14159, 2 },
  { '%e|%E|%g|%G', 1e300, 1e-300, 1e-5, 123456789 }, { '%.400e', 1 }, { '%.340f', 1e300 },
  { '%.341f', 1e10 }, { '%f', 1e307 }, { '%f', 1.0000001e307 }, { '%f|%F', 1 / 0, -1 / 0 },
  { '%+f|% F|%+e', 1 / 0, 1 / 0, 0 / 0 }, { '%010.2f|%-10.2f|%+010.2f', -1.5, -1.5, 1.5 },
  { '%g|%g|%g|%g', 0.001, 0.0009999, 9999999.0, 10000000.0 }, { '%.0g|%#g', 0.5, 2 },
}
for i, c in ipairs(tv_hand) do
  vim.v.errmsg = ''
  local ok, r = pcall(vim.fn.printf, unpack(c))
  local res = ok and summary(r) or ('ERROR ' .. tostring(r))
  rec(('tvh %d [%s] -> %s | %s'):format(i, esc(c[1]), res, vim.v.errmsg))
end
for i = 1, N_TV do
  tv_case(1000 + i, gen_fmt(false))
end

out:close()
