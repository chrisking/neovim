" msgpack_rpc/server: the server list, v:servername bumping, duplicates,
" generated names, and --listen / $NVIM_LISTEN_ADDRESS failures at startup.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
function! Try(expr) abort
  try
    return eval(a:expr)
  catch
    return substitute(v:exception, '^Vim[^:]*:', '', '')
  endtry
endfunction
function! Norm(s) abort
  " generated names carry the runtime dir, the pid and a counter
  return substitute(substitute(a:s, '/run/user/\d\+\|/tmp/[^ ]*nvim[^/]*', '<run>', 'g'), '\.\d\+\.\(\d\+\)', '.<pid>.\1', 'g')
endfunction
call Rec('Norm(v:servername)')
let g:first = v:servername
call Rec('Norm(serverstart(''./Xs1''))')
call Rec('Norm(serverstart(''./Xs2''))')
call Rec('Norm(serverstart(''Xname''))')
call Rec('Try("serverstart(''./Xs1'')")')
call Rec('map(serverlist(), ''Norm(v:val)'')')
" stopping the primary server bumps v:servername to the next one
call Rec('serverstop(g:first)')
call Rec('Norm(v:servername)')
call Rec('map(serverlist(), ''Norm(v:val)'')')
call Rec('serverstop(''./Xs2'')')
call Rec('serverstop(''./Xs2'')')
call Rec('map(serverlist(), ''Norm(v:val)'')')
call Rec('Try("serverstart('''')")')
call Rec('Try("serverstop('''')")')
" startup failures land in IObuff and are printed
let g:nv = shellescape(v:progpath) .. ' --clean --headless -i NONE '
call Rec('system(g:nv .. ''--listen 127.0.0.1:99999 -c qa! 2>&1'') .. " rc=" .. v:shell_error')
call Rec('system(g:nv .. ''--listen ./Xmissing/dir/s -c qa! 2>&1'') .. " rc=" .. v:shell_error')
call Rec('system(''NVIM_LISTEN_ADDRESS=./Xmissing/dir/s '' .. g:nv .. ''-c qa! 2>&1'') .. " rc=" .. v:shell_error')
call Rec('system(''NVIM_LISTEN_ADDRESS=./Xenv.sock '' .. g:nv .. ''-c "echo v:servername .. \"|\" .. exists(\"$NVIM_LISTEN_ADDRESS\")" -c qa! 2>&1'') .. " rc=" .. v:shell_error')
call Rec('Norm(system(''XDG_RUNTIME_DIR=/nonexistent/x '' .. g:nv .. ''-c "echo v:servername" -c qa! 2>&1'')) .. " rc=" .. v:shell_error')
call Rec('Norm(system(''NVIM_APPNAME=my/app '' .. g:nv .. ''-c "echo v:servername" -c qa! 2>&1''))')
