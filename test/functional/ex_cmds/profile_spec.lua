local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local describe, it, before_each, after_each = t.describe, t.it, t.before_each, t.after_each
local uv = vim.uv
require('os')

local eval = n.eval
local command = n.command
local eq, neq = t.eq, t.neq
local tempfile = t.tmpname(false)
local source = n.source
local matches = t.matches
local read_file = t.read_file

local function assert_file_exists(filepath)
  neq(nil, uv.fs_stat(filepath).uid)
end

local function assert_file_exists_not(filepath)
  eq(nil, uv.fs_stat(filepath))
end

describe(':profile', function()
  before_each(n.clear)

  after_each(function()
    n.expect_exit(command, 'qall!')
    if uv.fs_stat(tempfile).uid ~= nil then
      -- Delete the tempfile. We just need the name, ignoring any race conditions.
      os.remove(tempfile)
    end
  end)

  describe('dump', function()
    it('works', function()
      eq(0, eval('v:profiling'))
      command('profile start ' .. tempfile)
      eq(1, eval('v:profiling'))
      assert_file_exists_not(tempfile)
      command('profile dump')
      assert_file_exists(tempfile)
    end)

    it('not resetting the profile', function()
      source([[
        function! Test()
        endfunction
      ]])
      command('profile start ' .. tempfile)
      assert_file_exists_not(tempfile)
      command('profile func Test')
      command('call Test()')
      command('profile dump')
      assert_file_exists(tempfile)
      local profile = read_file(tempfile)
      matches('Called 1 time', profile)
      command('call Test()')
      command('profile dump')
      assert_file_exists(tempfile)
      profile = read_file(tempfile)
      matches('Called 2 time', profile)
      command('profile stop')
    end)
  end)

  describe('report', function()
    local script = 'Xtest-profile-report.vim'

    after_each(function()
      os.remove(script)
    end)

    local function dump_lines()
      command('profile dump')
      assert_file_exists(tempfile)
      return vim.split(read_file(tempfile), '\n')
    end

    local function find_line(lines, pat)
      for _, line in ipairs(lines) do
        if line:find(pat) then
          return line
        end
      end
    end

    it('leaves the total or self column blank when both times are equal', function()
      t.write_file(
        script,
        table.concat({
          'func Foo2()',
          '  let x = 1',
          'endfunc',
        }, '\n')
      )
      command('source ' .. script)
      command('profile start ' .. tempfile)
      command('profile func Foo2')
      command('call Foo2()')
      local lines = dump_lines()
      -- Function line without calls: total == self, only self is printed.
      local row = find_line(lines, 'let x = 1$')
      matches('^    1' .. (' '):rep(14) .. '%d%.%d%d%d%d%d%d   let x = 1$', row)
      -- In the list sorted on total time only the total column is printed.
      local function_rows = vim.tbl_filter(function(line)
        return line:find('^%s*%d+ .*Foo2%(%)$') ~= nil
      end, lines)
      local total_row = '^    1   %d%.%d%d%d%d%d%d' .. (' '):rep(13) .. 'Foo2%(%)$'
      local self_row = '^    1' .. (' '):rep(14) .. '%d%.%d%d%d%d%d%d  Foo2%(%)$'
      eq(2, #function_rows)
      t.ok(find_line(function_rows, total_row) ~= nil, total_row, vim.inspect(function_rows))
      t.ok(find_line(function_rows, self_row) ~= nil, self_row, vim.inspect(function_rows))
    end)

    it('counts script self time after repeated function calls', function()
      t.write_file(
        script,
        table.concat({
          'func Foo()',
          'endfunc',
          'call Foo()',
          'call Foo()',
          'for i in range(50000) | endfor',
        }, '\n')
      )
      command('profile start ' .. tempfile)
      command('profile file ' .. script)
      command('source ' .. script)
      local lines = dump_lines()
      local total = tonumber(find_line(lines, '^Total time:'):match('[%d.]+$'))
      local self_time = tonumber(find_line(lines, '^ Self time:'):match('[%d.]+$'))
      -- The loop dominates both, so self time is close to the total.
      t.ok(total > 0, 'total > 0', total)
      t.ok(self_time > total / 2, 'self > total / 2', ('self %f total %f'):format(self_time, total))
    end)
  end)

  describe('stop', function()
    it('works', function()
      command('profile start ' .. tempfile)
      assert_file_exists_not(tempfile)
      command('profile stop')
      assert_file_exists(tempfile)
      eq(0, eval('v:profiling'))
    end)

    it('resetting the profile', function()
      source([[
        function! Test()
        endfunction
      ]])
      command('profile start ' .. tempfile)
      assert_file_exists_not(tempfile)
      command('profile func Test')
      command('call Test()')
      command('profile stop')
      assert_file_exists(tempfile)
      local profile = read_file(tempfile)
      matches('Called 1 time', profile)
      command('profile start ' .. tempfile)
      command('profile func Test')
      command('call Test()')
      command('profile stop')
      assert_file_exists(tempfile)
      profile = read_file(tempfile)
      matches('Called 1 time', profile)
    end)
  end)
end)
