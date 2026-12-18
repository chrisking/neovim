" event/proc: jobwait timeouts and already-reaped jobs, jobstop (SIGTERM,
" then SIGKILL after the kill timeout), exit status of stopped jobs, the
" interrupt option, teardown at exit with live and detached children, output
" drained after exit, and self-exit when the primary RPC channel closes.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
let g:nvim = v:progpath
let g:j = jobstart(['sleep', '10'])
call Rec('jobwait([g:j], 0)')
call Rec('jobwait([g:j], 100)')
call jobstop(g:j)
call Rec('jobwait([g:j], 5000)')
call Rec('jobwait([g:j], 0)')
call Rec('jobstop(g:j)')
" SIGTERM ignored: SIGKILL follows after the timeout.
let g:t = reltime()
let g:j = jobstart(['sh', '-c', 'trap "" TERM; echo ready; sleep 10'], {'stdout_buffered': 1})
sleep 200m
call jobstop(g:j)
call Rec('jobwait([g:j], 5000)')
call Rec('reltimefloat(reltime(g:t)) > 1.5')
" interrupt: SIGINT first.
let g:j = jobstart(['sh', '-c', 'trap "echo int; exit 7" INT; while :; do sleep 0.05; done'], {'interrupt': 1, 'stdout_buffered': 1})
sleep 200m
call jobstop(g:j)
call Rec('jobwait([g:j], 5000)')
" on_exit and the order of exit vs stdout.
let g:ev = []
let g:j = jobstart(['sh', '-c', 'printf "%05000d" 0; exit 3'], {'on_stdout': {_, d, __ -> add(g:ev, 'out ' .. len(join(d, '')))}, 'on_exit': {_, c, __ -> add(g:ev, 'exit ' .. c)}})
call Rec('jobwait([g:j], 5000)')
call Rec('g:ev[-1]')
call Rec('eval(join(map(filter(copy(g:ev), "v:val =~ \"^out\""), "str2nr(v:val[4:])"), "+"))')
" Output written after the process exits (a grandchild keeps the pipe).
let g:j = jobstart(['sh', '-c', '(sleep 0.3; echo late) & echo early'], {'stdout_buffered': 1})
call Rec('jobwait([g:j], 5000)')
" Teardown: a child nvim exits with jobs running; detached jobs survive.
call delete('Xproc_detached')
let g:script = [
      \ 'call jobstart(["sleep", "30"])',
      \ 'call jobstart(["sh", "-c", "trap \"\" TERM; sleep 30"])',
      \ 'call jobstart(["sh", "-c", "sleep 0.5; echo survived > Xproc_detached"], {"detach": 1})',
      \ 'call jobstart(["sleep", "30"], {"pty": 1})',
      \ 'qall!']
call writefile(g:script, 'Xproc_script.vim')
let g:t = reltime()
call Rec('system([g:nvim, "--clean", "--headless", "-S", "Xproc_script.vim"])')
call Rec('v:shell_error')
call Rec('reltimefloat(reltime(g:t)) < 10')
sleep 1500m
call Rec('readfile("Xproc_detached")')
" A UI-less embedded nvim exits when its stdio channel closes.
let g:j = jobstart([g:nvim, '--clean', '--embed', '--headless'], {'rpc': 1})
call Rec('rpcrequest(g:j, "nvim_eval", "1+1")')
call Rec('chanclose(g:j)')
call Rec('jobwait([g:j], 5000)')
call delete('Xproc_script.vim')
call delete('Xproc_detached')
