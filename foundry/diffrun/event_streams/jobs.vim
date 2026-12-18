" event/stream (+ rstream/wstream once ported): job pipes, chansend, closing
" stdin, stdin from a regular file (idle-handle path) and from a pipe.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
let g:out = []
let g:err = []
let g:j = jobstart(['sh', '-c', 'cat; echo done >&2'], {
      \ 'on_stdout': {j, d, e -> extend(g:out, d)},
      \ 'on_stderr': {j, d, e -> extend(g:err, d)}})
for s:i in range(200)
  call chansend(g:j, repeat('x', s:i) .. "\n")
endfor
call chansend(g:j, repeat('y', 100000) .. "\n")
call chanclose(g:j, 'stdin')
call Rec('jobwait([g:j], 10000)')
call Rec('sha256(join(g:out, "\n"))')
call Rec('g:err')
call Rec('systemlist(["sh", "-c", "seq 1 5000"])->len()')
call Rec('system(["cat"], repeat("z", 70000))->len()')
call writefile(map(range(3000), 'string(v:val)'), 'Xstdin')
let g:cmd = shellescape(v:progpath) .. ' --clean --headless -i NONE -c "echo line(\"$\")" -c "qa!" - < Xstdin 2>&1'
call Rec('system(g:cmd)')
call Rec('system([v:progpath, "--clean", "--headless", "-i", "NONE", "-c", "echo getline(2)", "-c", "qa!", "-"], "a\nb\nc")')
let g:b = jobstart(['sh', '-c', 'exit 3'])
call Rec('jobwait([g:b], 5000)')
call Rec('len(nvim_list_chans())')
call delete('Xstdin')
" wstream on a regular file: stderr redirected to a file (synchronous write path)
let g:cmd2 = shellescape(v:progpath) .. ' --clean --headless -i NONE -c "call chansend(v:stderr, [\"one\", \"two\"])" -c "call chansend(v:stderr, repeat(\"w\", 20000))" -c "qa!" 2> Xerr'
call system(g:cmd2)
call Rec('readfile("Xerr", "b")->map("len(v:val)")')
call delete('Xerr')
call Rec('v:shell_error')
