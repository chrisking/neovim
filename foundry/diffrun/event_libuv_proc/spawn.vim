" event/libuv_proc: uv_spawn options: env and clear_env, cwd, missing
" executables, exit codes and signals, stdio kinds (pipes, not sockets),
" closed stdin and stderr, and setsid().
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
function! Job(cmd, opts) abort
  let o = extend({'stdout_buffered': 1, 'stderr_buffered': 1}, a:opts)
  try
    let j = jobstart(a:cmd, o)
  catch
    return substitute(v:exception, '^Vim[^:]*:', '', '')
  endtry
  let code = jobwait([j], 5000)[0]
  return [code, get(o, 'stdout', []), get(o, 'stderr', [])]
endfunction
call Rec('Job(["sh", "-c", "echo $FOO; echo ${HOME:+home}"], {"env": {"FOO": "bar"}})')
call Rec('Job(["sh", "-c", "echo ${FOO:-unset}; echo ${HOME:-nohome}"], {"env": {"FOO": "x"}, "clear_env": 1})')
call Rec('Job(["sh", "-c", "echo ${HOME:-nohome}"], {"clear_env": 1})')
call mkdir('Xcwd', 'p')
call Rec('Job(["sh", "-c", "basename \"$PWD\""], {"cwd": "Xcwd"})')
call Rec('Job(["./Xno_such_exe"], {})')
call Rec('Job(["sh", "-c", "exit 42"], {})')
call Rec('Job(["sh", "-c", "kill -TERM $$"], {})')
call Rec('Job(["sh", "-c", "kill -KILL $$"], {})')
call Rec('Job(["sh", "-c", "for f in 0 1 2; do readlink /proc/$$/fd/$f | sed \"s/:.*//\"; done"], {})')
call Rec('Job(["sh", "-c", "readlink /proc/$$/fd/0 | sed \"s/:.*//\"; echo err >&2"], {"stdin": "null"})')
call Rec('Job(["sh", "-c", "[ $(ps -o sid= -p $$) -eq $$ ] && echo leader"], {})')
call Rec('Job(["sh", "-c", "cat"], {"stdin": "pipe"})')
let g:j = jobstart(['cat'], {'stdout_buffered': 1})
call chansend(g:j, "hello\n") | call chanclose(g:j, 'stdin')
call Rec('jobwait([g:j], 5000)')
call Rec('system(["sh", "-c", "echo $0"])')
call Rec('systemlist(["printf", "a\\nb"])')
call delete('Xcwd', 'd')
