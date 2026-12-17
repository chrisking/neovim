local t = require('test.unit.testutil')
local describe = t.describe
local itp = t.gen_itp(t.it)

local cimport = t.cimport
local eq = t.eq
local ffi = t.ffi

local ugrid = cimport('./src/nvim/tui/ugrid.h')

-- schar_from_ascii(' '): the bytes of " " in a uint32_t.
local BLANK = ffi.abi('le') and 0x20 or 0x20000000

--- Returns a grid of `width` x `height` whose cell (row, col) holds data 1000 + 100*row + col
--- and attr row + 1, so every cell is distinct and none is blank.
local function filled(width, height)
  local grid = ffi.new('UGrid[1]')
  ugrid.ugrid_init(grid)
  ugrid.ugrid_resize(grid, width, height)
  for row = 0, height - 1 do
    for col = 0, width - 1 do
      grid[0].cells[row][col].data = 1000 + 100 * row + col
      grid[0].cells[row][col].attr = row + 1
    end
  end
  return grid
end

--- Returns the data of each cell, row by row.
local function data(grid)
  local rows = {}
  for row = 0, grid[0].height - 1 do
    local r = {}
    for col = 0, grid[0].width - 1 do
      r[col + 1] = tonumber(grid[0].cells[row][col].data)
    end
    rows[row + 1] = r
  end
  return rows
end

--- Returns the attr of each cell, row by row.
local function attrs(grid)
  local rows = {}
  for row = 0, grid[0].height - 1 do
    local r = {}
    for col = 0, grid[0].width - 1 do
      r[col + 1] = tonumber(grid[0].cells[row][col].attr)
    end
    rows[row + 1] = r
  end
  return rows
end

describe('ugrid', function()
  itp('starts without cells and can be freed before any resize', function()
    local grid = ffi.new('UGrid[1]')
    grid[0].cells = ffi.cast('UCell **', 1)
    ugrid.ugrid_init(grid)
    eq(true, grid[0].cells == nil)
    ugrid.ugrid_free(grid)
    eq(true, grid[0].cells == nil)
  end)

  itp('resizes to zeroed cells', function()
    local grid = filled(3, 2)
    ugrid.ugrid_resize(grid, 4, 3)
    eq(4, grid[0].width)
    eq(3, grid[0].height)
    eq({ { 0, 0, 0, 0 }, { 0, 0, 0, 0 }, { 0, 0, 0, 0 } }, data(grid))
    eq({ { 0, 0, 0, 0 }, { 0, 0, 0, 0 }, { 0, 0, 0, 0 } }, attrs(grid))
    ugrid.ugrid_free(grid)
    eq(true, grid[0].cells == nil)
  end)

  itp('clears every cell to a blank with attr 0', function()
    local grid = filled(3, 2)
    ugrid.ugrid_clear(grid)
    eq({ { BLANK, BLANK, BLANK }, { BLANK, BLANK, BLANK } }, data(grid))
    eq({ { 0, 0, 0 }, { 0, 0, 0 } }, attrs(grid))
    ugrid.ugrid_free(grid)
  end)

  itp('clears a chunk of one row, up to but not including endcol', function()
    local grid = filled(5, 2)
    ugrid.ugrid_clear_chunk(grid, 1, 1, 4, 7)
    eq({ { 1000, 1001, 1002, 1003, 1004 }, { 1100, BLANK, BLANK, BLANK, 1104 } }, data(grid))
    eq({ { 1, 1, 1, 1, 1 }, { 2, 7, 7, 7, 2 } }, attrs(grid))
    ugrid.ugrid_free(grid)
  end)

  itp('moves the cursor', function()
    local grid = filled(5, 2)
    ugrid.ugrid_goto(grid, 1, 3)
    eq({ 1, 3 }, { grid[0].row, grid[0].col })
    ugrid.ugrid_free(grid)
  end)

  itp('scrolls a region up, leaving the vacated rows as they were', function()
    local grid = filled(4, 4)
    ugrid.ugrid_scroll(grid, 0, 3, 1, 2, 1)
    eq({
      { 1000, 1101, 1102, 1003 },
      { 1100, 1201, 1202, 1103 },
      { 1200, 1301, 1302, 1203 },
      { 1300, 1301, 1302, 1303 },
    }, data(grid))
    eq({ { 1, 2, 2, 1 }, { 2, 3, 3, 2 }, { 3, 4, 4, 3 }, { 4, 4, 4, 4 } }, attrs(grid))
    ugrid.ugrid_free(grid)
  end)

  itp('scrolls a region down by more than one row', function()
    local grid = filled(3, 5)
    ugrid.ugrid_scroll(grid, 1, 4, 0, 2, -2)
    eq({
      { 1000, 1001, 1002 },
      { 1100, 1101, 1102 },
      { 1200, 1201, 1202 },
      { 1100, 1101, 1102 },
      { 1200, 1201, 1202 },
    }, data(grid))
    ugrid.ugrid_free(grid)
  end)

  itp('scrolls a region one column wide', function()
    local grid = filled(3, 3)
    ugrid.ugrid_scroll(grid, 0, 2, 1, 1, 1)
    eq({ { 1000, 1101, 1002 }, { 1100, 1201, 1102 }, { 1200, 1201, 1202 } }, data(grid))
    ugrid.ugrid_scroll(grid, 0, 2, 2, 2, -1)
    eq({ { 1000, 1101, 1002 }, { 1100, 1201, 1002 }, { 1200, 1201, 1102 } }, data(grid))
    ugrid.ugrid_free(grid)
  end)
end)
