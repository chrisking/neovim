" math: vim_append_digit_int (z{height}), trim_to_int (shift counts), xpopcount (nvim__redraw).
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
" z{height}<CR>: count digits are accumulated with overflow detection.
for keys in ['z5', 'z2147483647', 'z2147483648', 'z99999999999']
  tabnew
  call setline(1, range(1, 50))
  try
    execute 'normal! ' .. keys .. "\<CR>"
    let r = 'ok'
  catch
    let r = 'ERROR ' .. v:exception
  endtry
  call writefile([keys .. ' => ' .. r .. ' winheight=' .. winheight(0)], $DIFFRUN_OUT, 'a')
  bwipe!
endfor
" Shifts go through get_new_sw_indent()/shift_line(), which use trim_to_int.
" Amounts stay moderate: clamping at INT_MAX would mean a 2 GB indent. The unit
" oracle (math_spec.lua) pins the clamp itself.
for sw in [0, 1, 3, 8]
  for sr in [0, 1]
    for amount in [1, 3, 1000]
      for dir in ['>', '<']
        tabnew
        let &l:shiftwidth = sw
        let &l:tabstop = 4
        let &l:shiftround = sr
        call setline(1, ['  abc', "\tdef", '     ghi'])
        execute 'normal! ggVG' .. amount .. dir
        call writefile([printf('sw=%d sr=%d amount=%d %s => %s', sw, sr, amount, dir,
              \ string([indent(1), indent(2), indent(3)]))], $DIFFRUN_OUT, 'a')
        bwipe!
      endfor
    endfor
  endfor
endfor
" 'cinoptions' values are parsed into int64 and passed through trim_to_int.
for cino in ['>4', '>2s', '>-1s', '>0.5s', '>999s', 'n-2', '{1s']
  tabnew
  setlocal cindent shiftwidth=4
  let &l:cinoptions = cino
  call setline(1, ['int f(void)', '{', 'if (x)', '{', 'y();', '}', '}'])
  normal! gg=G
  call writefile(['cino=' .. cino .. ' => ' .. string(map(range(1, 7), 'indent(v:val)'))], $DIFFRUN_OUT, 'a')
  bwipe!
endfor
" nvim__redraw validates its opts with xpopcount.
call Rec('nvim__redraw({})')
call Rec('nvim__redraw({"flush": v:true})')
call Rec('nvim__redraw({"valid": v:true})')
