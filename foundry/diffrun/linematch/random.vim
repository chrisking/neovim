" linematch: the mutant-hunt generators (foundry/hunt/) as differential sessions:
" 2-way vim.text.diff() with linematch and iwhite, and 3-buffer diff mode with and
" without iwhite. Their output goes to $DIFFRUN_OUT.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
let g:hunt = expand('<sfile>:p:h:h:h') .. '/hunt/'
lua << LUA
  local f = assert(io.open(vim.env.DIFFRUN_OUT, 'a'))
  local write = io.write
  io.write = function(...) f:write(...) end
  for _, gen in ipairs({ 'linematch.lua', 'linematch3.lua' }) do
    _G.arg = { '400' }
    f:write('== ', gen, '\n')
    dofile(vim.g.hunt .. gen)
  end
  io.write = write
  -- Last lines without '\n': the iwhite comparison reads the string's NUL.
  for _, case in ipairs({ { 'a b', 'ab' }, { 'x\ny z', 'x\nyz' }, { 'p q\nr', 'pq\nr s' } }) do
    for _, iw in ipairs({ false, true }) do
      f:write(vim.inspect(case), ' iwhite=', tostring(iw), ' ',
        vim.inspect(vim.text.diff(case[1], case[2], { result_type = 'indices', linematch = 10,
          ignore_whitespace = iw }), { newline = '' }), '\n')
    end
  end
  f:close()
LUA
