" event/socket: server addresses (pipe, TCP with and without a port, bad
" ports, missing directories, stale sockets) and client connect errors.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
function! Try(expr) abort
  try
    return eval(a:expr)
  catch
    return substitute(v:exception, '^Vim[^:]*:', '', '')
  endtry
endfunction
" TCP: the assigned port is random, so record its shape only.
let g:t = serverstart('127.0.0.1:0')
call Rec('g:t =~# ''^127\.0\.0\.1:\d\+$''')
call Rec('index(serverlist(), g:t) >= 0')
call Rec('Try("sockconnect(''tcp'', g:t, {''rpc'': v:true}) > 0")')
call Rec('serverstop(g:t)')
let g:t2 = serverstart('localhost:')
call Rec('g:t2 =~# ''^localhost:\d\+$''')
call serverstop(g:t2)
call Rec('Try("serverstart(''127.0.0.1:99999'')")')
call Rec('Try("serverstart(''127.0.0.1:-1'')")')
call Rec('Try("serverstart(''127.0.0.1:12ab'')")')
call Rec('Try("serverstart(''no.such.host.invalid:1234'')")')
" pipes
call Rec('Try("serverstart(''Xsock/missing/dir/s'')")')
let g:p = serverstart('./Xsock1')
call Rec('g:p')
call Rec('Try("serverstart(''./Xsock1'')")')
call Rec('Try("sockconnect(''pipe'', ''./Xsock1'', {''rpc'': v:true}) > 0")')
call serverstop(g:p)
" stale socket: a server killed with SIGKILL leaves its file behind
let g:j = jobstart([v:progpath, '--clean', '--headless', '--listen', './Xsock2'])
call Rec('wait(5000, {-> filereadable(''./Xsock2'') || getftype(''./Xsock2'') ==# ''socket''})')
call jobstop(g:j) | call jobwait([g:j], 2000)
call system('true')
let g:j2 = jobstart(['sh', '-c', 'exec ' .. shellescape(v:progpath) .. ' --clean --headless --listen ./Xsock3'])
call wait(5000, {-> getftype('./Xsock3') ==# 'socket'})
call system('kill -9 ' .. jobpid(g:j2))
call jobwait([g:j2], 2000)
call Rec('getftype(''./Xsock3'')')
call Rec('Try("serverstart(''./Xsock3'')")')
call Rec('Try("serverstop(''./Xsock3'')")')
" clients
call Rec('Try("sockconnect(''tcp'', ''nocolon'')")')
call Rec('Try("sockconnect(''tcp'', ''127.0.0.1:1'')")')
call Rec('Try("sockconnect(''tcp'', ''no.such.host.invalid:1'')")')
call Rec('Try("sockconnect(''pipe'', ''./Xnope'')")')
call delete('./Xsock2') | call delete('./Xsock3')
