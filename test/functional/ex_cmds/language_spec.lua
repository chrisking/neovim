-- :language (os/lang.c ex_language).
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local describe, it, before_each = t.describe, t.it, t.before_each
local eq, matches = t.eq, t.matches
local clear, command, fn, eval = n.clear, n.command, n.fn, n.eval

describe(':language', function()
  before_each(function()
    t.skip(t.is_os('win'), 'POSIX locales')
    clear()
  end)

  it('accepts the three-letter abbreviations', function()
    matches('^Current time language: ', n.exec_capture('language tim'))
    matches('^Current messages language: ', n.exec_capture('language mes'))
    matches('^Current ctype language: ', n.exec_capture('language cty'))
  end)

  it('messages C sets $LC_MESSAGES and v:lang', function()
    command('let $LC_MESSAGES = "xx"')
    command('language messages C')
    eq('C', fn.getenv('LC_MESSAGES'))
    eq('C', eval('v:lang'))
  end)
end)
