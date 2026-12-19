-- Tests for character-set helpers (charset.c) and string functions
-- (strings.c) reached through Vimscript.

local t = require('test.testutil')
local n = require('test.functional.testnvim')()

local describe, it, before_each = t.describe, t.it, t.before_each
local clear = n.clear
local eq = t.eq
local eval = n.eval
local command = n.command
local exec = n.exec
local pcall_err = t.pcall_err
local assert_alive = n.assert_alive

describe('escape()', function()
  before_each(clear)

  it('does not split a multibyte character into bytes', function()
    -- The lead byte of 'é' (0xC3) must not match U+00C3 in the escape set.
    eq('é', eval([[escape('é', 'Ã')]]))
  end)
end)

describe('str2nr()', function()
  before_each(clear)

  it('gives E474 for an invalid base', function()
    eq('Vim(call):E474: Invalid argument', pcall_err(command, 'call str2nr("123", 3)'))
  end)

  it('accepts 0o with a single octal digit', function()
    eq(7, eval([[str2nr('0o7', 8)]]))
    eq(5, eval([[str2nr('0O5', 8)]]))
    eq(7, eval('0o7'))
  end)
end)

describe(':syntax keyword with "syn case ignore"', function()
  before_each(clear)

  it('truncates a folded keyword longer than 80 bytes', function()
    exec([[
      syn case ignore
      exe 'syn keyword XLong ' .. repeat('a', 100)
      call setline(1, repeat('a', 80))
    ]])
    eq('XLong', eval('synIDattr(synID(1, 1, 1), "name")'))
    t.matches(' ' .. ('a'):rep(80) .. '$', eval('trim(execute("syn list XLong"))'))
  end)

  it('folds a character whose lowercase has a different byte length', function()
    exec([[
      syn case ignore
      exe 'syn keyword XKel x' .. nr2char(0x212a) .. 'y'
      call setline(1, ['xky', 'XKY'])
    ]])
    eq('XKel', eval('synIDattr(synID(1, 1, 1), "name")'))
    eq('XKel', eval('synIDattr(synID(2, 1, 1), "name")'))
  end)
end)

describe("'comments' with cindent", function()
  before_each(clear)

  it('accepts the smallest int offset', function()
    exec([[
      setl cindent comments=s-2147483648:/*,mb:*,ex:*/
      call setline(1, ['/*', '* x', '*/'])
      normal! gg=G
    ]])
    eq({ 0, 1 }, eval('[indent(2), indent(3)]'))
    assert_alive()
  end)

  -- Offsets are read with getdigits_int(): an offset outside int range used to
  -- abort on its assert, and a lone '-' made the parser loop forever.
  it('rejects an offset that is not a number in int range', function()
    local before = eval('&l:comments')
    for _, c in ipairs({
      's-2147483649:/*,mb:*,ex:*/',
      's1:/*,mb:*,ex99999999999:*/',
      's-:/*,mb:*,ex:*/',
      'b-x:#',
    }) do
      eq(
        'Vim(setlocal):E474: Invalid argument: comments=' .. c,
        pcall_err(command, 'setlocal comments=' .. c)
      )
    end
    eq(before, eval('&l:comments'))
    assert_alive()
  end)
end)

describe(':command', function()
  before_each(clear)

  it('rejects a -count or -range default outside int range', function()
    for _, a in ipairs({
      '-count=2147483648',
      '-count=-2147483649',
      '-range=2147483648',
      '-range=99999999999999999999',
    }) do
      eq(
        'Vim(command):E178: Invalid default value for count',
        pcall_err(command, 'command ' .. a .. ' Foo echo 1')
      )
    end
    command('command -count=2147483647 Foo echo 1')
    eq('2147483647', n.api.nvim_get_commands({}).Foo.count)
    assert_alive()
  end)
end)

describe('error messages for :set', function()
  before_each(clear)

  it('stop translating control characters when the buffer is full', function()
    command([[exe "silent! set ts=" .. repeat("\x01", 600)]])
    eq(
      { 1024, 210, 390 },
      eval([[ [strlen(v:errmsg), count(v:errmsg, "\x01"), count(v:errmsg, '^A')] ]])
    )
  end)
end)
