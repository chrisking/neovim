" Shared helpers for diffrun sessions. Source with:
"   execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
" Rec({expr-string}): evaluate and record "expr => value" (or the error).
function! Rec(expr) abort
  try
    let l:v = eval(a:expr)
    let l:s = type(l:v) == v:t_string ? l:v : string(l:v)
  catch
    let l:s = 'ERROR ' .. v:exception
  endtry
  call writefile([a:expr .. ' => ' .. l:s], $DIFFRUN_OUT, 'a')
endfunction
" RecCmd({cmd}): run an Ex command and record its output (or the error).
function! RecCmd(cmd) abort
  try
    let l:s = execute(a:cmd)
  catch
    let l:s = 'ERROR ' .. v:exception
  endtry
  call writefile([a:cmd .. ' => ' .. substitute(l:s, '\n', '\\n', 'g')], $DIFFRUN_OUT, 'a')
endfunction
