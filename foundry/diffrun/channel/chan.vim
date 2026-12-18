" channel.c: jobstart with streaming and buffered callbacks (stdout, stderr,
" exit), stdout_buffered into self and the stream-key error, chansend and
" chanclose on each part and their errors, raw sockets, channel info and the
" channel list, ChanOpen/ChanInfo autocmds, pty jobs and :terminal, detach +
" pty, spawn failures, jobwait/jobstop, and stdioopen outside --headless.
" Ids, pids and pty names vary between runs; record only what is stable.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
function! Try(expr) abort
  try
    return eval(a:expr)
  catch
    return substitute(v:exception, '^Vim[^:]*:', '', '')
  endtry
endfunction
function! Stable(info) abort
  let i = copy(a:info)
  for k in ['id', 'pty', 'buffer', 'argv']
    if has_key(i, k)
      let i[k] = '<' .. k .. '>'
    endif
  endfor
  return i
endfunction
let g:events = []
augroup chantest
  autocmd!
  autocmd ChanOpen * call add(g:events, ['open', Stable(v:event.info)])
  autocmd ChanInfo * call add(g:events, ['info', Stable(v:event.info)])
augroup END

" Streaming callbacks: readfile-style chunks merged in order.
let g:out = {'stdout': [''], 'stderr': [''], 'exit': []}
function! OnAny(id, data, ev) abort
  if a:ev ==# 'exit'
    call add(g:out.exit, a:data)
  else
    let g:out[a:ev][-1] ..= a:data[0]
    let g:out[a:ev] += a:data[1:]
  endif
endfunction
let j = jobstart(['sh', '-c', 'printf "a\nb\0c\n"; printf "err1\nerr2" >&2; exit 3'],
      \ {'on_stdout': 'OnAny', 'on_stderr': 'OnAny', 'on_exit': 'OnAny'})
call Rec('jobwait([' .. j .. '], 5000)')
call wait(2000, {-> !empty(g:out.exit)})
call Rec('g:out')

" Buffered output, as callback args and as self keys.
let g:buf = {}
function! OnBuf(id, data, ev) abort dict
  let g:buf[a:ev] = a:data
endfunction
let j = jobstart(['sh', '-c', 'printf "x\ny\n"; printf "e" >&2'],
      \ {'stdout_buffered': 1, 'stderr_buffered': 1, 'on_stdout': function('OnBuf'),
      \  'on_stderr': function('OnBuf')})
call jobwait([j], 5000)
call wait(2000, {-> len(g:buf) == 2})
call Rec('g:buf')
let g:opts = {'stdout_buffered': 1, 'stderr_buffered': 1}
let j = jobstart(['sh', '-c', 'printf "1\n2"; printf "E" >&2'], g:opts)
call jobwait([j], 5000)
call Rec('[g:opts.stdout, g:opts.stderr]')
let g:opts2 = {'stdout_buffered': 1, 'stdout': 'taken'}
call Rec('Try("jobstart([''true''], g:opts2)")')

" chansend / chanclose and their errors.
let g:cat = {'stdout': ['']}
function! OnCat(id, data, ev) abort
  let g:cat.stdout[-1] ..= a:data[0]
  let g:cat.stdout += a:data[1:]
endfunction
let c = jobstart(['cat'], {'on_stdout': 'OnCat'})
call Rec('chansend(' .. c .. ', "hello\n")')
call Rec('chansend(' .. c .. ', ["l1", "l2\nx", ""])')
call Rec('chanclose(' .. c .. ', "stdin")')
call Rec('Try("chansend(' .. c .. ', ''late'')")')
call Rec('jobwait([' .. c .. '], 5000)')
call wait(2000, {-> len(g:cat.stdout) >= 4})
call Rec('g:cat.stdout')
call Rec('Try("chanclose(' .. c .. ', ''stdin'')")')
let c = jobstart(['cat'])
call Rec('Try("chanclose(' .. c .. ', ''bogus'')")')
call Rec('Try("chanclose(' .. c .. ', ''rpc'')")')
call Rec('chanclose(' .. c .. ', "stdout")')
call Rec('chanclose(' .. c .. ', "stderr")')
call Rec('chanclose(' .. c .. ')')
call Rec('jobwait([' .. c .. '], 5000)')
call Rec('Try("chanclose(999999)")')
call Rec('Try("chansend(999999, ''x'')")')
let c = jobstart(['cat'], {'stdin': 'null'})
call Rec('Try("chansend(' .. c .. ', ''x'')")')
call Rec('jobwait([' .. c .. '], 5000)')

" Channel info while running and after exit.
let c = jobstart(['sleep', '10'])
call Rec('Stable(nvim_get_chan_info(' .. c .. '))')
call Rec('nvim_get_chan_info(' .. c .. ').argv')
call Rec('map(nvim_list_chans(), {_, v -> Stable(v)})')
call Rec('jobpid(' .. c .. ') > 0')
call Rec('jobstop(' .. c .. ')')
call Rec('jobwait([' .. c .. '], 5000)')
call Rec('jobstop(' .. c .. ')')
call Rec('Try("jobpid(' .. c .. ')")')
call Rec('nvim_get_chan_info(' .. c .. ')')
call Rec('nvim_get_chan_info(0)')
call Rec('jobwait([' .. jobstart(['sleep', '10']) .. '], 100)')

" Spawn failures and argument errors.
call Rec('Try("jobstart([''/nonexistent/prog_x''])")')
call Rec('Try("jobstart(''/nonexistent/prog_x'')")')
call Rec('Try("jobstart([])")')
call Rec('Try("jobstart([''true''], {''pty'': 1, ''detach'': 1})")')
call Rec('Try("jobstart([''true''], {''rpc'': 1, ''on_stdout'': ''OnAny''})")')
call Rec('Try("jobstart([''true''], {''cwd'': ''/nonexistent_dir_x''})")')
call Rec('jobwait([jobstart([''sh'', ''-c'', ''test "$FOO" = bar && exit 7''], {''env'': {''FOO'': ''bar''}})], 5000)')
call Rec('jobwait([jobstart([''/bin/sh'', ''-c'', ''test -z "$HOME" && test "$FOO" = bar''], {''env'': {''FOO'': ''bar''}, ''clear_env'': 1})], 5000)')

" pty job: output arrives through the terminal line discipline.
let g:pty = ['']
function! OnPty(id, data, ev) abort
  let g:pty[-1] ..= a:data[0]
  let g:pty += a:data[1:]
endfunction
let p = jobstart(['sh', '-c', 'stty -echo; read x; echo "got:$x"; printf "w=%s" "$(tput cols 2>/dev/null || echo ?)"'],
      \ {'pty': 1, 'width': 50, 'height': 10, 'on_stdout': 'OnPty'})
call Rec('Stable(nvim_get_chan_info(' .. p .. '))')
sleep 300m
call chansend(p, "abc\n")
call Rec('jobwait([' .. p .. '], 5000)')
call wait(2000, {-> join(g:pty) =~ 'w='})
call Rec('join(g:pty, "|")')
call Rec('Try("jobstart([''true''], {''pty'': 1, ''stderr_buffered'': 1})")')

" :terminal buffer channels.
enew
let t = termopen(['sh', '-c', 'echo term-out; sleep 10'])
call wait(3000, {-> getline(1) =~ 'term-out'})
call Rec('getline(1)')
call Rec('Stable(nvim_get_chan_info(' .. t .. '))')
call Rec('&buftype')
call Rec('jobstop(' .. t .. ')')
call Rec('jobwait([' .. t .. '], 5000)')
let t2 = nvim_open_term(bufnr('%') == 1 ? nvim_create_buf(0, 1) : nvim_create_buf(0, 1), {})
call Rec('Stable(nvim_get_chan_info(' .. t2 .. '))')
call Rec('chansend(' .. t2 .. ', "abc")')
call Rec('chanclose(' .. t2 .. ')')

" Raw socket channel to a server we start.
let g:addr = serverstart(getcwd() .. '/Xchan.sock')
let g:sock = ['']
function! OnSock(id, data, ev) abort
  let g:sock[-1] ..= a:data[0]
  let g:sock += a:data[1:]
endfunction
let s = sockconnect('pipe', g:addr, {'on_data': 'OnSock'})
call Rec('Stable(nvim_get_chan_info(' .. s .. '))')
call chansend(s, msgpackdump([[0, 5, 'nvim_eval', ['6*7']]], 'B'))
call wait(3000, {-> g:sock != ['']})
call Rec('msgpackparse(g:sock)')
call Rec('chanclose(' .. s .. ')')
call Rec('Try("sockconnect(''pipe'', ''/nonexistent/sock_x'')")')
call Rec('Try("sockconnect(''bogus'', g:addr)")')
let r = sockconnect('pipe', g:addr, {'rpc': 1})
call Rec('rpcrequest(' .. r .. ', "nvim_eval", "2+2")')
call Rec('chanclose(' .. r .. ')')
call serverstop(g:addr)

" stdioopen outside an embedder.
call Rec('Try("stdioopen({})")')

call Rec('g:events')
augroup chantest
  autocmd!
augroup END
