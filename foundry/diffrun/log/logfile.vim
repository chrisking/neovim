" log: choosing the log file. $NVIM_LOG_FILE (valid, a directory, unwritable,
" empty, unset), the $XDG_STATE_HOME/nvim/logs fallback (created 0700, or
" failing), the ./nvim.log fallback, $__NVIM_LOG_FILE_WANT, and the log line
" format (timestamps and pids normalized).
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
let g:nvim = v:progpath
let g:cwd = getcwd()
function! Norm(s) abort
  let s = substitute(a:s, '\V' .. escape(g:cwd, '\'), '<CWD>', 'g')
  let s = substitute(s, '\d\{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d\{3}', '<TIME>', 'g')
  let s = substitute(s, '?\.\d\+\s*', '?.<PID> ', 'g')
  " Server names carry the pid; func:line is not part of the oracle (Q2).
  let s = substitute(s, 'nvim\.\d\+\.\d\+\s*', 'nvim.<PID>.<N> ', 'g')
  return substitute(s, '\(\a\+\):\d\+:', '\1:<LINE>:', 'g')
endfunction
" Runs a child nvim with env `env`; it logs one warning and reports both vars.
function! Child(env) abort
  let cmd = [g:nvim, '--clean', '--noplugin', '--headless', '-c',
        \ 'lua vim.api.nvim__id("x") io.stdout:write((vim.env.NVIM_LOG_FILE or "nil") .. "|" .. (vim.env.__NVIM_LOG_FILE_WANT or "nil"))',
        \ '-c', 'call nvim__screenshot("")', '+qall!']
  let out = system(cmd, '')
  return Norm(out)
endfunction
function! Run(env) abort
  let saved = {}
  for [k, v] in items(a:env)
    let saved[k] = getenv(k)
    call setenv(k, v)
  endfor
  try
    return Child(a:env)
  finally
    for [k, v] in items(saved)
      call setenv(k, v)
    endfor
  endtry
endfunction
call mkdir('Xlog/state', 'p')
call mkdir('Xlog/adir', 'p')
call mkdir('Xlog/ro', 'p')
call setfperm('Xlog/ro', 'r-xr-xr-x')
call setenv('__NVIM_LOG_FILE_WANT', v:null)
call Rec('Run({"NVIM_LOG_FILE": g:cwd .. "/Xlog/my.log", "XDG_STATE_HOME": g:cwd .. "/Xlog/state"})')
call Rec('filereadable("Xlog/my.log")')
call Rec('Run({"NVIM_LOG_FILE": g:cwd .. "/Xlog/adir", "XDG_STATE_HOME": g:cwd .. "/Xlog/state"})')
call Rec('isdirectory("Xlog/state/nvim/logs") .. " " .. getfperm("Xlog/state/nvim/logs")')
call Rec('Run({"NVIM_LOG_FILE": g:cwd .. "/Xlog/ro/x.log", "XDG_STATE_HOME": g:cwd .. "/Xlog/state"})')
call Rec('Run({"NVIM_LOG_FILE": "", "XDG_STATE_HOME": g:cwd .. "/Xlog/state"})')
call Rec('Run({"NVIM_LOG_FILE": v:null, "XDG_STATE_HOME": g:cwd .. "/Xlog/state"})')
call Rec('Run({"NVIM_LOG_FILE": v:null, "XDG_STATE_HOME": g:cwd .. "/Xlog/ro"})')
call Rec('Run({"NVIM_LOG_FILE": "$HOME/../nonexistent_dir_x/a.log", "XDG_STATE_HOME": g:cwd .. "/Xlog/ro"})')
call Rec('filereadable("nvim.log")')
" A warning written through logmsg: the line format.
call Rec('Run({"NVIM_LOG_FILE": g:cwd .. "/Xlog/w.log", "XDG_STATE_HOME": g:cwd .. "/Xlog/state", "NVIM": "", "__NVIM_TEST_LOG": "1"})')
let g:lines = filereadable('Xlog/w.log') ? readfile('Xlog/w.log') : []
call Rec('map(copy(g:lines), "Norm(v:val)")')
" A child of a named server: the "c/<name>" instance name.
call Rec('Run({"NVIM_LOG_FILE": g:cwd .. "/Xlog/c.log", "NVIM": "/tmp/some/parent.sock", "__NVIM_TEST_LOG": "1"})')
call Rec('map(filereadable("Xlog/c.log") ? readfile("Xlog/c.log") : [], "Norm(v:val)")')
call setfperm('Xlog/ro', 'rwxr-xr-x')
call delete('Xlog', 'rf')
call delete('nvim.log')
