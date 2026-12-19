" cmdhist: the five history rings (add, move-to-front, delete, resize, wrap),
" the hist*() functions, :history listing and truncation, completion of its
" argument, the search separator byte, mappings that overwrite searches, and a
" ShaDa round trip through hist_iter()/hist_get_array().
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
function! Dump(name) abort
  let l:out = []
  for l:i in range(1, max([0, histnr(a:name)]))
    let l:e = histget(a:name, l:i)
    if l:e != ''
      call add(l:out, l:i .. ':' .. l:e)
    endif
  endfor
  call writefile([a:name .. ' => ' .. histnr(a:name) .. ' ' .. string(l:out)], $DIFFRUN_OUT, 'a')
endfunction

" Names: full, prefixes, case, the one-character forms, and invalid ones.
for s:n in ['cmd', 'c', 'CMD', 'search', 's', 'Sea', 'expr', 'e', 'input', 'i', 'debug', 'd',
      \ ':', '/', '?', '=', '@', '>', 'x', 'cmdx', '::', 'all', '']
  call Rec('histadd(' .. string(s:n) .. ', "item " .. ' .. string(s:n) .. ')')
  call Rec('histnr(' .. string(s:n) .. ')')
  call Rec('histget(' .. string(s:n) .. ')')
endfor
call Rec('histadd([], "x")')
call Rec('histadd(":", "")')
call Rec('histadd(":", 42)')
call Rec('histnr([])')
call Rec('histget([])')
call Rec('histdel([])')
call Rec('histget(":", "x")')
call Rec('histget(":", [])')
call RecCmd('history all')

" Clearing, then numbering from 1 again.
call Rec('histdel(":")')
call Rec('histdel(":")')
call Rec('histdel("nope")')
call Rec('histnr(":")')
for s:i in range(1, 12)
  call histadd(':', 'cmd' .. s:i)
endfor
call Dump(':')
" Re-adding moves to the front with a new number.
call Rec('histadd(":", "cmd3")')
call Rec('histadd(":", "cmd12")')
call Dump(':')
" Absolute and relative indexes, 0, out of range, INT_MAX, a 64-bit number.
for s:k in [0, 1, 2, 3, 4, 13, 14, 15, -1, -2, -11, -12, -13, 100, -100,
      \ 2147483647, -2147483647, 4294967297]
  " (-2147483648 is left out: C negates INT_MIN and reads far outside the table.)
  call Rec('histget(":", ' .. s:k .. ')')
endfor
" histdel by index (absolute, relative, 0, missing) and by pattern.
call Rec('histdel(":", 0)')
call Rec('histdel(":", 5)')
call Rec('histdel(":", 5)')
call Rec('histdel(":", -1)')
call Rec('histdel(":", -100)')
call Dump(':')
call Rec('histdel(":", "cmd1")')
call Dump(':')
call Rec('histdel(":", "^cmd[0-9]$")')
call Dump(':')
call Rec('histdel(":", "\\(")')
call Rec('histdel(":", "")')
call Rec('histdel(":", "zzz")')
call Rec('histdel(":", "CMD")')
call Rec('histdel(":", ".")')
call Dump(':')
call Rec('histdel(":", "x")')

" A small ring: wrap-around, num == 0 after wrapping, relative indexes.
set history=3
for s:w in ['a', 'b', 'c', 'd']
  call histadd(':', s:w)
endfor
call Dump(':')
for s:k in [0, -1, -2, -3, -4, 1, 2, 3, 4, 5]
  call Rec('histget(":", ' .. s:k .. ')')
endfor
call Rec('histdel(":", 0)')
call Rec('histdel(":", -3)')
call Dump(':')
call Rec('histadd(":", "e")')
call Rec('histadd(":", "c")')
call Dump(':')
call RecCmd('history :')
call RecCmd('history : -1,')
call RecCmd('history : ,-2')
call RecCmd('history : -5,-1')
call Rec('histdel(":", "[ce]")')
call Dump(':')

" Resizing keeps the newest entries, reordered; shrink to 0 and back.
set history=8
for s:i in range(1, 11)
  call histadd('/', 'pat' .. s:i)
  call histadd('=', 'expr' .. s:i)
endfor
call Dump('/')
set history=5
call Dump('/')
call Dump('=')
call RecCmd('history /')
set history=12
call Dump('/')
call Rec('histadd("/", "pat99")')
call Dump('/')
set history=1
call Dump('/')
call Dump('=')
call Dump(':')
set history=0
call Rec('histadd(":", "zero")')
call Rec('histnr(":")')
call Rec('histget(":", -1)')
call Rec('histdel(":")')
call Rec('histdel(":", 1)')
call RecCmd('history')
call RecCmd('history all')
set history=4
call Dump('/')
call Rec('histadd("/", "after")')
call Dump('/')

" :history arguments and errors.
set history=50
for s:i in range(1, 6)
  call histadd(':', 'c' .. s:i)
  call histadd('@', 'in' .. s:i)
  call histadd('>', 'dbg' .. s:i)
endfor
for s:a in ['', ':', 'cmd', 'c', 'input', '@', 'debug', '>', 'search', 'expr', '=', '/', '?',
      \ 'all', 'a', 'AL', ': 2', ': 2,4', ': -2,', ': ,3', ': -3,-2', '3', '-1', ',2', '@ 2,1',
      \ 'all -1', 'foo', 'cmdline', ': x', ': 1,x', ': 99999999999', ': 1,99999999999',
      \ ': -99999999999', ':=', '2 3', '\\']
  call RecCmd('history ' .. s:a)
endfor
call RecCmd('filter /c[24]/ history :')
call RecCmd('filter! /c[24]/ history :')

" Long entries are truncated to Columns - 10 cells, also with multibyte text.
call histadd(':', "echo '" .. join(map(range(40), 'printf("%02d", v:val)'), '') .. "'")
call histadd(':', repeat('é', 60) .. 'END')
call histadd(':', repeat('日本', 40) .. 'tail')
call histadd(':', 'a' .. repeat("\u0301", 30) .. repeat('x', 100))
call histadd(':', repeat('y', 70))
call histadd(':', repeat('z', 71))
call RecCmd('history : -6,')
set columns=40
call RecCmd('history : -6,')
set columns=12
call RecCmd('history : -3,')
set columns=80

" Completion of the :history argument (get_history_arg).
call Rec('getcompletion("", "history")')
call Rec('getcompletion("history ", "cmdline")')
call Rec('getcompletion("history s", "cmdline")')

" Searches: separators are stored after the NUL, so /foo and ?foo differ.
new
call setline(1, ['foo', 'bar', 'foo bar', 'baz'])
call histdel('/')
exe "normal! gg/bar\<CR>"
exe "normal! gg?foo\<CR>"
exe "normal! gg/foo\<CR>"
exe "normal! gg?foo\<CR>"
exe "normal! gg/bar\<CR>"
call Dump('/')
keeppatterns exe "normal! gg/baz\<CR>"
call Dump('/')
call Rec('histadd("/", "bar")')
call Dump('/')
" Searches from one mapping overwrite each other (maptick).
nnoremap <F2> /foo<CR>/baz<CR>/bar<CR>
call feedkeys("\<F2>", 'xt')
call Dump('/')
call feedkeys("\<F2>", 'xt')
call Dump('/')
nnoremap <F3> /zzzq<CR>
call feedkeys("\<F3>", 'xt')
call Dump('/')
call Rec('histdel("/", -1)')
call feedkeys("\<F2>", 'xt')
call Dump('/')
bwipe!

" Typed command lines, input() and the expression register.
call histdel(':')
call feedkeys(":let g:x1 = 1\<CR>:let g:x2 = 2\<CR>:let g:x1 = 1\<CR>", 'xt')
call Dump(':')
call feedkeys(":keeppatterns let g:x3 = 3\<CR>", 'xt')
call Dump(':')
call histdel('@')
call feedkeys("one\<CR>", 't')
let g:in = input('? ')
call feedkeys("two\<CR>", 't')
let g:in = input('? ')
call feedkeys("one\<CR>", 't')
let g:in = input('? ')
call Dump('@')
call histdel('=')
new
call feedkeys("i\<C-R>=6*7\<CR>\<C-R>=1+1\<CR>\<C-R>=6*7\<CR>\<Esc>", 'xt')
call Rec('getline(1)')
bwipe!
call Dump('=')
" Up-arrow recall walks the ring.
call feedkeys(":\<Up>\<Up>\<C-R>=''\<CR>\<C-U>let g:recalled = getcmdline()\<CR>", 'xt')
call feedkeys(":let g:r = 1\<CR>:\<Up>\<Up>\<Home>let g:recall2 = '\<End>'\<CR>", 'xt')
call Rec('get(g:, "recall2", "none")')
call Dump(':')

" ShaDa round trip: hist_iter() writes, hist_get_array() merges on read.
set history=20
for s:t in [':', '/', '=', '@', '>']
  call histdel(s:t)
  for s:i in range(1, 7)
    call histadd(s:t, s:t .. 'sh' .. s:i)
  endfor
endfor
set shada='100,:10,/3,@20
wshada! Xhist.shada
for s:t in [':', '/', '=', '@', '>']
  call histdel(s:t)
endfor
call histadd(':', 'local1')
rshada! Xhist.shada
for s:t in [':', '/', '=', '@', '>']
  call Dump(s:t)
endfor
set history=3
" Resize first (histadd() runs init_history()). Letting hist_get_array() do the
" resize inside :rshada leaves freed strings in the search history, in C too.
call histadd('=', 'resize')
rshada Xhist.shada
for s:t in [':', '/', '=', '@', '>']
  call Dump(s:t)
endfor
call RecCmd('history all')
call delete('Xhist.shada')
