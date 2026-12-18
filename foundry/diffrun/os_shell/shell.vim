" os/shell: system()/systemlist() with input, NUL bytes and exit codes, :!
" output and "shell returned", :r !cmd (CR, CRLF, NUL, missing EOL, 'binary'),
" filters, :w !cmd, large :! output (throttle and the final chunk), a 'shell'
" that is empty or missing, 'shellxquote'/'shellxescape', 'verbose' command
" echo (shell_argv_to_str, with the 256-byte cut), and shell wildcard
" expansion for each style: sh (vimglob), bash (globstar), backticks, and
" fake zsh (print -N, with and without NULs), csh (glob, -f, nonomatch) and
" fish shells that log their arguments. Temp names are masked.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
let g:tdir = fnamemodify(tempname(), ':h')
function! Mask(s) abort
  return substitute(a:s, '\V' .. escape(g:tdir, '\') .. '\S\*', '<tmp>', 'g')
endfunction
function! Try(expr) abort
  try
    return Mask(string(eval(a:expr)))
  catch
    return substitute(v:exception, '^Vim[^:]*:', '', '')
  endtry
endfunction
function! Ex(cmd) abort
  try
    return Mask(execute(a:cmd))
  catch
    return 'ERR ' .. Mask(substitute(v:exception, '^Vim[^:]*:', '', ''))
  endtry
endfunction
set shell=/bin/sh

" system() and systemlist()
call Rec('system("echo hi")')
call Rec('[system("exit 3"), v:shell_error]')
call Rec('system("cat", "in\nput")')
call Rec('system("cat", ["l1", "l2\nx", ""])')
call Rec('system(["printf", "a\\0b\\nc"])')
call Rec('systemlist("printf ''x\\ny\\r\\nz''")')
call Rec('systemlist(["printf", "a\\0b\\nc\\n"])')
call Rec('system("echo err >&2; echo out")')
call Rec('Try("system(''nonexistent_cmd_x'')") .. v:shell_error')
call Rec('Try("system([''nonexistent_cmd_x''])")')
call Rec('system("printf ''%s'' $((1+2))")')
call Rec('len(system("seq 1 50000"))')

" :! output and errors
call Rec('Ex("!echo bang")')
call Rec('Ex("!exit 4") .. v:shell_error')
call Rec('Ex("silent !exit 5") .. v:shell_error')
call Rec('Ex("!printf ''a\\0b\\n''; echo e >&2")')
let g:big = Ex('!seq 1 30000')
call Rec('[g:big =~ "30000", v:shell_error]')

" :r !cmd and filters
enew!
call setline(1, ['top'])
call Rec('Ex("r !printf ''a\\r\\nb\\rc\\0d\\ne''")')
call Rec('getline(1, "$")')
setlocal binary
call Rec('Ex("$r !printf ''x\\r\\ny\\rz''")')
call Rec('getline(1, "$")')
setlocal nobinary
%d
call setline(1, ['c', 'a', 'b', 'd'])
call Rec('Ex("2,3!sort -r")')
call Rec('getline(1, "$")')
call Rec('Ex("%!tr a-z A-Z")')
call Rec('getline(1, "$")')
call Rec('Ex("w !cat")')
call Rec('Ex("%!exit 2")')
call Rec('getline(1, "$")')

" 'shellxquote' and 'shellxescape'
set shellxquote=( shellxescape=;
call Rec('system("echo a;echo b")')
set shellxquote=\"( shellxescape=
call Rec('system("echo q") .. v:shell_error')
set shellxquote=\" shellxescape=
call Rec('system("echo dq") .. v:shell_error')
set shellxquote= shellxescape=
call Rec('system("echo none")')

" 'shell' with arguments, empty, and missing
set shell=/bin/sh\ -e shellcmdflag=-c
call Rec('system("false; echo after") .. v:shell_error')
set shell=\"/bin/sh\"\ \"-e\"
call Rec('system("echo quoted")')
set shell=/bin/sh
set shell=
call Rec('Ex("!echo x")')
call Rec('v:shell_error')
set shell=/nonexistent/shell_x
call Rec('Ex("!echo x")')
call Rec('Try("system(''echo x'')")')
set shell=/bin/sh

" 'verbose' echo of the command and of an argv
call Rec('Ex("4verbose !echo v")')
call Rec('Ex("4verbose call system([''echo'', ''one'', ''two''])")')
call Rec('Ex("4verbose call system([''echo''] + map(range(40), {_, v -> ''arg'' .. v}))")')

" Wildcard expansion through the shell.
call mkdir('Xw/dir', 'p')
for f in ['Xw/a1', 'Xw/a2', 'Xw/b 1', 'Xw/c$x']
  call writefile([], f)
endfor
call writefile(['#!/bin/sh', 'echo ok'], 'Xw/exe')
call setfperm('Xw/exe', 'rwxr-xr-x')
function! G(pat, ...) abort
  return Try('sort(glob(' .. string(a:pat) .. ', 0, 1))')
endfunction
call Rec('G("Xw/{a,b}*")')
call Rec('G("Xw/''b 1''")')
call Rec('G("`echo Xw/a1 Xw/dir Xw/nope`")')
call Rec('G("`printf ''Xw/a1\\n  Xw/a2\\n''`")')
call Rec('G("`exit 1`")')
call Rec('G("Xw/[ab]*`true`")')
call Rec('G("Xw/[d]*`true`")')
call Rec('Try("sort(getcompletion(''Xw/[ae]*`true`'', ''shellcmd''))")')
call Rec('Try("sort(expand(''Xw/[ab]*`true`'', 0, 1))")')
call Rec('G("` echo Xw/a1 & `")')
call Rec('Try("sort(expand(''Xw/{a,z}*'', 0, 1))")')
call Rec('Try("sort(expand(''Xw/{x,y}'', 0, 1))")')
call Rec('Try("sort(expand(''`echo Xw/none`'', 0, 1))")')
call Rec('Try("sort(getcompletion(''Xw/{a,d}*'', ''file''))")')
call Rec('Try("sort(getcompletion(''Xw/{a,e}*'', ''shellcmd''))")')
call Rec('Try("expand(''$NO_SUCH_VAR_X/Xw/a*'', 0, 1)")')
call Rec('Try("sort(glob(''Xw/c\\$x'', 0, 1))")')
call Rec('Try("execute(''sandbox echo glob(\"`echo x`\")'')")')
call Rec('Try("execute(''echo getcompletion(\"\", \"locale\")->len() > 0'')")')

" Fake shells that log their arguments.
let g:log = getcwd() .. '/Xshell.log'
function! FakeShell(name, body) abort
  call mkdir('Xsh', 'p')
  let p = getcwd() .. '/Xsh/' .. a:name
  call writefile(['#!/bin/sh', 'printf "%s|" "$@" >> ' .. g:log, 'echo >> ' .. g:log,
        \ 'while [ "$1" != "-c" ]; do shift; done', 'shift'] + a:body + ['eval "$1"'], p)
  call setfperm(p, 'rwxr-xr-x')
  return p
endfunction
let g:zsh_nul = FakeShell('zsh', ['print() { [ "$1" = -N ] && shift; for a; do printf "%s\0" "$a"; done; }'])
call mkdir('Xsh2', 'p')
let g:zsh_sp = getcwd() .. '/Xsh2/zsh'
call writefile(['#!/bin/sh', 'printf "%s|" "$@" >> ' .. g:log, 'echo >> ' .. g:log,
      \ 'while [ "$1" != "-c" ]; do shift; done', 'shift',
      \ 'print() { [ "$1" = -N ] && shift; printf "%s" "$*"; }', 'eval "$1"'], g:zsh_sp)
call setfperm(g:zsh_sp, 'rwxr-xr-x')
let g:csh = FakeShell('csh', ['glob() { for a; do printf "%s\0" "$a"; done; }', 'set() { :; }', 'unset() { :; }'])
let g:fish = FakeShell('fish', ['begin() { :; }', 'end() { :; }'])
let g:bash = FakeShell('bash', [])

for [g:name, g:sh] in [['zsh-spaces', g:zsh_sp], ['zsh-nul', g:zsh_nul], ['zsh-spaces-again', g:zsh_sp],
      \ ['csh', g:csh], ['fish', g:fish], ['bash', g:bash]]
  call writefile([], g:log)
  let &shell = g:sh
  call Rec('[g:name, G("Xw/{a,b}*"), G("`echo Xw/a1`"), G("Xw/''b 1''"), Try("sort(expand(''Xw/{a,q}*'', 0, 1))")]')
  call Rec('[g:name, G("Xw/[ab]*`true`"), G("Xw/d*`true`")]')
  call Rec('[g:name, G("Xw/c\\$x"), Try("expand(''$NO_SUCH_VAR_X/Xw/a*'', 0, 1)")]')
  call Rec('[g:name, Ex("4verbose call glob(''Xw/{a,b}*'')")]')
  call Rec('[g:name, map(readfile(g:log), {_, l -> Mask(l)})]')
endfor
set shell=/bin/sh
