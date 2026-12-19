local t = require('test.testutil')
local n = require('test.functional.testnvim')()

local describe, it, before_each, after_each = t.describe, t.it, t.before_each, t.after_each
local clear, command, eval, eq = n.clear, n.command, n.eval, t.eq

describe('multibyte', function()
  before_each(clear)

  it('8g8 stops at a lone continuation byte 0x80', function()
    command([[call setline(1, "___\x80___")]])
    command('norm! 1G08g8')
    eq({ 0, 1, 4, 0, 4 }, eval('getcurpos()'))
  end)

  it('g8 truncates the output for a very long grapheme cluster', function()
    command([[call setline(1, 'a' .. repeat("\u0301", 200))]])
    command([[let g:a = execute(':norm! 1G0g8')]])
    eq(1009, eval('strlen(g:a)'))
    eq('+ cc ', eval('g:a[-5:]'))
  end)

  it('strwidth() treats an overlong NUL as one character', function()
    eq(2, eval([[strwidth("x\xC0\x80")]]))
    eq(2, eval([[strwidth("\u00e9\xC0\x80")]]))
  end)

  it("strips an '8bit-' or '2byte-' prefix from encoding names", function()
    command('set fenc=8bit-latin1')
    eq('latin1', eval('&fenc'))
    command('set fenc=2byte-cp936')
    eq('cp936', eval('&fenc'))
  end)
end)

describe("'fileencodings' default entry", function()
  local fname = 'Xtest_mbyte_fenc_default'

  after_each(function()
    os.remove(fname)
  end)

  it('uses the encoding of a UTF-8 locale', function()
    clear({ env = { LC_ALL = t.is_os('mac') and 'en_US.UTF-8' or 'C.UTF-8' } })
    t.skip(not eval('v:ctype'):lower():match('utf%-?8'), 'needs a UTF-8 locale')
    t.write_file(fname, 'abc\n')
    command('set fencs=default')
    command('edit ' .. fname)
    eq('utf-8', eval('&fenc'))
  end)
end)
