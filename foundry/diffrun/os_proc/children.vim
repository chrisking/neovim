" os/proc: child listing (/proc/<pid>/task/<pid>/children), process-group
" kill on jobstop, liveness checks.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
let g:j = jobstart(['sh', '-c', 'sleep 30 & sleep 30 & sleep 30 & wait'])
let g:pid = jobpid(g:j)
call Rec('wait(5000, {-> len(nvim_get_proc_children(g:pid)) == 3})')
call Rec('len(nvim_get_proc_children(g:pid))')
call Rec('nvim_get_proc_children(getpid())->len()')
call Rec('nvim_get_proc_children(999999999)')
function! PcallChildren(p) abort
  try
    return nvim_get_proc_children(a:p)
  catch
    return v:exception
  endtry
endfunction
call Rec('PcallChildren(-1)')
let g:kids = nvim_get_proc_children(g:pid)
call jobstop(g:j)
call Rec('jobwait([g:j], 5000)')
call Rec('wait(5000, {-> empty(filter(copy(g:kids), "isdirectory(\"/proc/\" .. v:val)"))})')
" a job that ignores SIGTERM: jobstop escalates to SIGKILL of the group
let g:t = jobstart(['sh', '-c', 'trap "" TERM; sleep 30 & wait'])
call Rec('wait(5000, {-> len(nvim_get_proc_children(jobpid(g:t))) == 1})')
call jobstop(g:t)
call Rec('jobwait([g:t], 10000)')
