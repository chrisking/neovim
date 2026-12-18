-- glob() patterns that only the shell can expand (os/shell.c os_expand_wildcards):
-- an unset $VAR keeps the pattern from being expanded internally, so nvim asks
-- 'shell' to expand it. The command depends on the shell's name.
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local describe, it, before_each, after_each = t.describe, t.it, t.before_each, t.after_each
local eq, matches = t.eq, t.matches
local clear, command, fn = n.clear, n.command, n.fn

describe('glob() expanded by the shell', function()
  before_each(function()
    t.skip(t.is_os('win'), 'POSIX shell')
    clear()
    command('unlet $NOSUCH')
    n.mkdir_p('Xd/subdir')
    for _, f in ipairs({ 'Xd/f1', 'Xd/f2', 'Xd/a b1' }) do
      t.write_file(f, '')
    end
    -- A fake zsh: logs the command it was given, then runs it with a POSIX sh
    -- that knows `print -N` (NUL-separated output).
    n.mkdir_p('Xbin')
    t.write_file(
      'Xbin/zsh',
      [[#!/bin/sh
for last; do :; done
printf '%s\n' "$last" > "$0.log"
exec /bin/sh -c "print() { shift; printf '%s\0' \"\$@\"; }; $last"
]]
    )
    fn.setfperm('Xbin/zsh', 'rwx------')
  end)

  after_each(function()
    n.rmdir('Xd')
    n.rmdir('Xbin')
  end)

  it('with a sh shell (vimglob)', function()
    command('set shell=sh')
    eq({ 'Xd/f1', 'Xd/f2' }, fn.glob('Xd/f$NOSUCH*', 0, 1))
  end)

  it('with a sh shell marks directories with a trailing slash', function()
    command('set shell=sh')
    eq({ 'Xd/subdir/' }, fn.glob('Xd/sub$NOSUCH*', 0, 1))
  end)

  it('with a sh shell escapes spaces in the pattern', function()
    command('set shell=sh')
    eq({ 'Xd/a b1' }, fn.glob('Xd/a b$NOSUCH*', 0, 1))
  end)

  it('with zsh uses print -N and splits on NUL', function()
    command('let &shell = fnamemodify("Xbin/zsh", ":p")')
    eq({ 'Xd/f1', 'Xd/f2' }, fn.glob('Xd/f$NOSUCH*', 0, 1))
    matches('^print %-N >', t.read_file('Xbin/zsh.log'))
  end)

  it('with a three-letter shell name "zsh" found in $PATH', function()
    command('let $PATH = fnamemodify("Xbin", ":p") .. ":" .. $PATH')
    command('set shell=zsh')
    eq({ 'Xd/f1', 'Xd/f2' }, fn.glob('Xd/f$NOSUCH*', 0, 1))
    matches('^print %-N >', t.read_file('Xbin/zsh.log'))
  end)
end)
