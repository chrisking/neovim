" msgpack_rpc/channel: rpcrequest/rpcnotify to an embedded child (results,
" error strings, [type, message] errors, nested requests back to the parent,
" broadcasts), client info and client types, and raw msgpack bytes on a socket:
" request and response framing, method errors, notification errors coming back
" as nvim_error_event, non-array arguments and unknown response ids (both close
" the channel).
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
function! Try(expr) abort
  try
    return eval(a:expr)
  catch
    return substitute(v:exception, '^Vim[^:]*:', '', '')
  endtry
endfunction
let g:nv = [v:progpath, '--clean', '--embed', '--headless', '-i', 'NONE', '-n']
let g:ch = jobstart(g:nv, {'rpc': v:true})
call Rec('g:ch > 0')
call Rec('rpcrequest(g:ch, "nvim_eval", "1 + 2")')
call Rec('rpcrequest(g:ch, "nvim_eval", "[1, ''two'', {''k'': v:null}, 1.5, v:true]")')
call Rec('Try("rpcrequest(g:ch, ''nvim_eval'', ''nosuchvar_x'')")')
call Rec('Try("rpcrequest(g:ch, ''nvim_bogus_method'')")')
call Rec('Try("rpcrequest(g:ch, ''nvim_buf_get_lines'', 0, ''x'', 1, 0)")')
call Rec('Try("rpcrequest(g:ch, ''nvim_exec_lua'', ''error({1, 2})'', [])")')
call Rec('rpcrequest(g:ch, "nvim_exec_lua", "return string.rep(''x'', 70000)", [])->len()')
call Rec('rpcrequest(g:ch, "nvim_eval", "range(20)")')
" The child calls back into us while we wait (nested call frames).
function! Double(x) abort
  return a:x * 2
endfunction
call Rec('rpcrequest(g:ch, "nvim_eval", "rpcrequest(1, ''nvim_call_function'', ''Double'', [21])")')
call Rec('Try("rpcrequest(g:ch, ''nvim_eval'', ''rpcrequest(1, \"nvim_bogus_x\")'')")')
" Notifications, to one channel and broadcast.
call rpcnotify(g:ch, 'nvim_set_var', 'from_parent', 42)
call Rec('rpcrequest(g:ch, "nvim_get_var", "from_parent")')
call rpcnotify(0, 'nvim_set_var', 'broadcast', 'b')
call Rec('rpcrequest(g:ch, "nvim_get_var", "broadcast")')
call rpcnotify(g:ch, 'nvim_bogus_notification', 1)
call Rec('rpcrequest(g:ch, "nvim_eval", "v:errmsg")')
" Client info and types, as the child sees our channel (id 1).
for t in ['remote', 'msgpack-rpc', 'ui', 'embedder', 'host', 'plugin', 'weird']
  call rpcrequest(g:ch, 'nvim_set_client_info', 'cl', {'major': 1}, t, {}, {'a': 'b'})
  call Rec('[' .. string(t) .. ', rpcrequest(g:ch, "nvim_get_chan_info", 1).client]')
endfor
call Rec('rpcrequest(g:ch, "nvim_exec_lua", "local c = {} for _, x in ipairs(vim.api.nvim_list_chans()) do c[#c+1] = x.client and x.client.type or vim.NIL end return c", [])')
" Raw msgpack on a socket to the child's server.
let g:addr = rpcrequest(g:ch, 'nvim_eval', 'serverstart("' .. getcwd() .. '/Xrpc.sock")')
let g:got = ['']
" on_data chunks are readfile-style lists (NUL kept as NL inside an item):
" merge them, joining each chunk's first item to the previous last one.
function! OnData(id, data, ev) abort
  let g:got[-1] ..= a:data[0]
  let g:got += a:data[1:]
endfunction
function! Exchange(msgs) abort
  let g:got = ['']
  let s = sockconnect('pipe', g:addr, {'on_data': 'OnData'})
  call chansend(s, msgpackdump(a:msgs, 'B'))
  call wait(3000, {-> g:got != ['']})
  sleep 200m
  call chanclose(s)
  return g:got == [''] ? 'closed' : msgpackparse(g:got)
endfunction
call Rec('Exchange([[0, 1, "nvim_eval", ["1+2"]]])')
call Rec('Exchange([[0, 300, "nvim_eval", ["[1,2]"]], [0, 70000, "nvim_eval", ["''x''"]]])')
call Rec('Exchange([[0, 2, "nvim_bogus", []]])')
call Rec('Exchange([[2, "nvim_bogus", []]])')
call Rec('Exchange([[0, 3, "nvim_eval", "notalist"]])')
call Rec('Exchange([[1, 99, v:null, 1]])')
call Rec('Exchange([[0, 4, "nvim_get_mode", []]])')
call Rec('rpcrequest(g:ch, "nvim_eval", "1")')
call jobstop(g:ch)
call Rec('jobwait([g:ch], 3000)')
call Rec('Try("rpcrequest(g:ch, ''nvim_eval'', ''1'')")')
call delete('Xrpc.sock')
