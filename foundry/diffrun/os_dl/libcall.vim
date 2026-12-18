" os/dl: libcall()/libcallnr() into libc, all four signatures, and the error paths.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
let $FOUNDRY_DL = 'diffrun-value'
call Rec('libcall("libc.so.6", "getenv", "FOUNDRY_DL")')
call Rec('libcallnr("libc.so.6", "abs", -42)')
call Rec('libcallnr("libc.so.6", "atoi", "1234")')
call Rec('libcallnr("libc.so.6", "toupper", 97)')
call Rec('libcall("libc.so.6", "getenv", "FOUNDRY_NO_SUCH_VAR")')
call Rec('libcallnr("libc.so.6", "strlen", repeat("x", 300))')
for s:i in range(200)
  call libcallnr("libc.so.6", "abs", s:i)
endfor
call Rec('"looped"')
call Rec('string(map(["no_such_function_xyz"], {_, f -> execute("silent! call libcall(\"libc.so.6\", f, 1)")}))')
silent! call libcall('/no/such/lib.so', 'f', 1)
call Rec('v:errmsg =~# "^dlerror = "')
silent! call libcallnr('libc.so.6', 'no_such_function_xyz', 1)
call Rec('v:errmsg =~# "^dlerror = .*no_such_function_xyz"')
