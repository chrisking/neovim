-- A rejected argument must leave no trace: the call fails before it changes anything.
local t = require('test.testutil')
local n = require('test.functional.testnvim')()

local describe, it, before_each = t.describe, t.it, t.before_each
local clear = n.clear
local eq = t.eq
local api = n.api
local pcall_err = t.pcall_err

describe('API validation of string arrays', function()
  before_each(clear)

  it('nvim_buf_set_lines with a newline in an item leaves the buffer unchanged', function()
    api.nvim_buf_set_lines(0, 0, -1, true, { 'one', 'two', 'three' })
    local tick = api.nvim_buf_get_changedtick(0)
    eq(
      [['lines' item contains newlines]],
      pcall_err(api.nvim_buf_set_lines, 0, 1, 2, false, { 'ok', 'b\na' })
    )
    eq({ 'one', 'two', 'three' }, api.nvim_buf_get_lines(0, 0, -1, true))
    eq(tick, api.nvim_buf_get_changedtick(0))
  end)

  it('nvim_buf_set_text with a newline in an item leaves the buffer unchanged', function()
    api.nvim_buf_set_lines(0, 0, -1, true, { 'one', 'two' })
    eq(
      [['text' item contains newlines]],
      pcall_err(api.nvim_buf_set_text, 0, 0, 1, 0, 2, { 'x\ny' })
    )
    eq({ 'one', 'two' }, api.nvim_buf_get_lines(0, 0, -1, true))
  end)

  it('nvim_buf_set_lines with a non-String item leaves the buffer unchanged', function()
    api.nvim_buf_set_lines(0, 0, -1, true, { 'one' })
    eq(
      "Invalid 'lines' item: expected String, got Integer",
      pcall_err(api.nvim_buf_set_lines, 0, 0, -1, false, { 'a', 1 })
    )
    eq({ 'one' }, api.nvim_buf_get_lines(0, 0, -1, true))
  end)

  it('nvim_create_autocmd with a newline in a pattern creates no autocommand', function()
    local group = api.nvim_create_augroup('validate_spec', {})
    eq(
      [['pattern' item contains newlines]],
      pcall_err(
        api.nvim_create_autocmd,
        'BufEnter',
        { group = group, pattern = { '*.c', 'a\nb' }, command = 'echo 1' }
      )
    )
    eq({}, api.nvim_get_autocmds({ group = group }))
  end)

  it('nvim_create_autocmd with a newline in an event creates no autocommand', function()
    local group = api.nvim_create_augroup('validate_spec', {})
    eq(
      [['event' item contains newlines]],
      pcall_err(
        api.nvim_create_autocmd,
        { 'BufEnter', 'Buf\nLeave' },
        { group = group, command = 'echo 1' }
      )
    )
    eq({}, api.nvim_get_autocmds({ group = group }))
  end)
end)
