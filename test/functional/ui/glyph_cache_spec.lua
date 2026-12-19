local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local Screen = require('test.functional.ui.screen')

local describe, it, before_each = t.describe, t.it, t.before_each
local clear = n.clear
local api = n.api
local eq = t.eq

describe('glyph cache', function()
  before_each(clear)

  it('keeps glyph ids stable when the cache grows', function()
    local screen = Screen.new(40, 5)
    -- 20 distinct glyphs of 5 bytes each (letter + U+0301 + U+0308) are interned in
    -- the glyph cache, which grows (rehashes) after the 12th one. A full redraw must
    -- find every glyph under its old id, so no cell is sent again.
    local line = ''
    for c = ('a'):byte(), ('t'):byte() do
      line = line .. string.char(c) .. '\204\129\204\136'
    end
    api.nvim_buf_set_lines(0, 0, -1, true, { line })
    screen:expect({ any = vim.pesc(line) })

    local cells = 0
    local handle_grid_line = screen._handle_grid_line
    screen._handle_grid_line = function(self, grid, row, col, items, wrap)
      for _, item in ipairs(items) do
        cells = cells + (item[3] or 1)
      end
      return handle_grid_line(self, grid, row, col, items, wrap)
    end
    api.nvim__redraw({ valid = false, flush = true })
    screen:expect_unchanged()
    eq(0, cells)
  end)
end)
