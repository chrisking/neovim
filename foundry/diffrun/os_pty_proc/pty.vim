" os/pty_proc_unix: pty jobs. The default termios (stty -a), the initial and
" resized window size, the tty name, a non-blocking CLOEXEC master, exit codes
" and signals reaped by the SIGCHLD handler, and a missing executable.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
function! Pty(cmd, opts) abort
  let o = extend({'pty': 1, 'stdout_buffered': 1}, a:opts)
  try
    let j = jobstart(a:cmd, o)
  catch
    return substitute(v:exception, '^Vim[^:]*:', '', '')
  endtry
  let code = jobwait([j], 5000)[0]
  return [code, map(copy(get(o, 'stdout', [])), 'substitute(v:val, "\r$", "", "")')]
endfunction
call Rec('Pty(["stty", "-a"], {})')
call Rec('Pty(["stty", "size"], {})')
call Rec('Pty(["stty", "size"], {"width": 123, "height": 45})')
call Rec('Pty(["sh", "-c", "tty | sed \"s/[0-9]*$/N/\""], {})')
call Rec('Pty(["sh", "-c", "[ $(ps -o sid= -p $$) -eq $$ ] && echo leader; [ -t 0 ] && [ -t 1 ] && [ -t 2 ] && echo tty"], {})')
call Rec('Pty(["sh", "-c", "ls /proc/$$/fd | wc -l"], {})')
call Rec('Pty(["sh", "-c", "exit 42"], {})')
call Rec('Pty(["sh", "-c", "kill -TERM $$"], {})')
call Rec('Pty(["sh", "-c", "kill -KILL $$"], {})')
call Rec('Pty(["./Xno_such_exe"], {})')
call Rec('Pty(["sh", "-c", "echo $FOO"], {"env": {"FOO": "bar"}})')
call mkdir('Xptycwd', 'p')
call Rec('Pty(["sh", "-c", "basename \"$PWD\""], {"cwd": "Xptycwd"})')
call delete('Xptycwd', 'd')
" Resize a running job, then let it report its size.
let g:out = []
let g:j = jobstart(['sh', '-c', 'read x; stty size; read x; stty size'], {'pty': 1, 'on_stdout': {_, d, __ -> extend(g:out, d)}})
call Rec('nvim_get_chan_info(g:j).pty =~# "^/dev/pts/[0-9]\\+$"')
call jobresize(g:j, 100, 30)
call chansend(g:j, "\n")
sleep 300m
call jobresize(g:j, 7, 3)
call chansend(g:j, "\n")
call Rec('jobwait([g:j], 5000)')
call Rec('filter(map(g:out, "substitute(v:val, \"\\r$\", \"\", \"\")"), "v:val =~ \"^[0-9]\"")')
" Several pty jobs at once, all reaped.
let g:js = map(range(5), {i -> jobstart(['sh', '-c', 'sleep 0.' .. i .. '; exit ' .. i], {'pty': 1})})
call Rec('jobwait(g:js, 5000)')
" jobstop of a pty job (SIGTERM, then SIGKILL).
let g:j = jobstart(['sh', '-c', 'trap "" TERM; sleep 10'], {'pty': 1})
sleep 200m
call jobstop(g:j)
call Rec('jobwait([g:j], 5000)')
" A terminal buffer.
terminal sh -c 'stty size; exit 3'
let g:tj = b:terminal_job_id
call Rec('jobwait([g:tj], 5000)')
