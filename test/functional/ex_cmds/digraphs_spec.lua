local n = require('test.functional.testnvim')()
local t = require('test.testutil')
local Screen = require('test.functional.ui.screen')

local describe, it, before_each = t.describe, t.it, t.before_each
local clear = n.clear
local command = n.command
local feed = n.feed
local eval = n.eval
local eq = t.eq
local api = n.api

describe(':digraphs', function()
  local screen
  before_each(function()
    clear()
    screen = Screen.new(65, 8)
  end)

  it('displays digraphs', function()
    command('set more')
    feed(':digraphs<CR>')
    screen:expect([[
      :digraphs                                                        |
      NU {18:^@}  10    SH {18:^A}   1    SX {18:^B}   2    EX {18:^C}   3    ET {18:^D}   4    |
      EQ {18:^E}   5    AK {18:^F}   6    BL {18:^G}   7    BS {18:^H}   8    HT {18:^I}   9    |
      LF {18:^@}  10    VT {18:^K}  11    FF {18:^L}  12    CR {18:^M}  13    SO {18:^N}  14    |
      SI {18:^O}  15    DL {18:^P}  16    D1 {18:^Q}  17    D2 {18:^R}  18    D3 {18:^S}  19    |
      D4 {18:^T}  20    NK {18:^U}  21    SY {18:^V}  22    EB {18:^W}  23    CN {18:^X}  24    |
      EM {18:^Y}  25    SB {18:^Z}  26    EC {18:^[}  27    FS {18:^\}  28    GS {18:^]}  29    |
      {6:-- More --}^                                                       |
    ]])
  end)
end)

describe(':digraphs output', function()
  before_each(clear)

  it('prints the Custom header at column 0 without an extra newline', function()
    -- Make every default digraph print nothing (result == char2), so that the
    -- "Custom" header is the first thing printed.
    command('for [c, r] in digraph_getlist(1) | call digraph_set(c, c[1]) | endfor')
    t.matches('^\nCustom\nNU U   85', eval([[execute('digraphs!')]]))
  end)

  it('prints no headers without !', function()
    command('digraph lt 60')
    local out = eval([[execute('digraphs')]])
    eq(nil, out:find('Custom'))
    t.matches('lt <   60', out)
    t.matches('\nCustom\nlt <   60', eval([[execute('digraphs!')]]))
  end)
end)

describe('digraph_set()', function()
  before_each(clear)

  it('does not define a digraph when the chars are too long', function()
    eq('y', eval([[digraph_get('xy')]]))
    t.matches('E1214:', t.pcall_err(command, [[call digraph_set('xyz', 'X')]]))
    eq('y', eval([[digraph_get('xy')]]))
    command([[silent! let g:r = digraph_set('xyz', 'X')]])
    eq(false, eval('g:r'))
    eq('y', eval([[digraph_get('xy')]]))
  end)
end)

describe('CTRL-K', function()
  before_each(clear)

  it("in Normal mode shows the first digraph char in 'showcmd'", function()
    command('set showcmd showcmdloc=statusline')
    api.nvim_set_current_line('x')
    feed('r<C-k>a')
    -- Typeahead is processed asynchronously; wait until CTRL-K is pending.
    t.retry(nil, nil, function()
      eq('r^Ka', api.nvim_eval_statusline('%S', {}).str)
    end)
    feed('e')
    eq('æ', api.nvim_get_current_line())
  end)
end)
