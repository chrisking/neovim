local t = require('test.testutil')
local n = require('test.functional.testnvim')()

local describe, it, before_each = t.describe, t.it, t.before_each
local clear = n.clear
local command = n.command
local eq = t.eq
local fn = n.fn
local is_os = t.is_os
local skip = t.skip

describe('simplify()', function()
  before_each(clear)

  it('keeps the separator before a trailing "./"', function()
    eq('foo/', fn.simplify('foo/./'))
    eq('foo/', fn.simplify('foo/.//'))
    eq('/foo/', fn.simplify('/foo/./'))
    eq('foo', fn.simplify('foo/.'))
  end)
end)

describe('bufname()', function()
  before_each(clear)

  it('is relative to the root directory after :cd /', function()
    skip(is_os('win'), 'path head is a drive on Windows')
    command('edit /Xnodir/Xfile')
    command('cd /')
    eq('Xnodir/Xfile', fn.bufname())
  end)
end)
