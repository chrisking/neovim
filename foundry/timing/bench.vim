" Usage: nvim -u NONE -i NONE -n --cmd 'let g:case="..."' -S bench.vim
set nomore shortmess+=I lazyredraw& noswapfile
let s:dir = expand('<sfile>:p:h')
let s:out = $BENCH_OUT
func! s:Done(t) abort
  call writefile([printf('%.3f', reltimefloat(a:t) * 1000)], s:out)
  qa!
endfunc
let c = g:case
if c ==# 'startup'
  call s:Done(reltime(reltime()))
endif
if c =~# '^redraw'
  exe 'edit' s:dir .. '/utf8.txt'
  if c ==# 'redraw_wrap' | set wrap | else | set nowrap | endif
  redraw!
  let t = reltime()
  for i in range(200) | exe "normal! \<C-f>" | redraw! | endfor
  call s:Done(reltime(t))
endif
if c ==# 'subst_all'
  exe 'edit' s:dir .. '/utf8.txt'
  let t = reltime() | silent %s/./&/g | call s:Done(reltime(t))
endif
if c ==# 'subst_ic'
  exe 'edit' s:dir .. '/utf8.txt'
  let t = reltime() | silent! %s/ä/X/gi | call s:Done(reltime(t))
endif
if c ==# 'matchfuzzy'
  let l = readfile(s:dir .. '/ascii.txt')
  let t = reltime()
  for p in ['fbr', 'rtn', 'vlx', 'idxv'] | call matchfuzzy(l, p) | endfor
  call s:Done(reltime(t))
endif
if c ==# 'wmotion'
  exe 'edit' s:dir .. '/utf8.txt'
  let t = reltime() | exe 'normal! gg300000w' | exe 'normal! gg300000W' | call s:Done(reltime(t))
endif
if c ==# 'cword'
  exe 'edit' s:dir .. '/utf8.txt'
  let t = reltime()
  for i in range(1, 30000) | call cursor(i, 5) | let w = expand('<cword>') . expand('<cWORD>') | endfor
  call s:Done(reltime(t))
endif
if c ==# 'caseconv'
  let l = readfile(s:dir .. '/utf8.txt')[:20000]
  let t = reltime()
  for s in l | let u = toupper(s) | let w = tolower(s) | endfor
  call s:Done(reltime(t))
endif
if c ==# 'gU'
  exe 'edit' s:dir .. '/utf8.txt'
  let t = reltime() | exe 'normal! ggVGgU' | call s:Done(reltime(t))
endif
if c ==# 'strfuncs'
  let l = readfile(s:dir .. '/utf8.txt')[:20000]
  let t = reltime()
  for s in l
    let a = strwidth(s) + strdisplaywidth(s) + strchars(s) + charidx(s, 10)
    let b = strcharpart(s, 3, 7) .. escape(s, ' \') .. strtrans(s) .. trim(s) .. tr(s, 'ab', 'xy')
    let p = printf('%5d %-10s %x %s %.2f', a, b[:5], a, s, 1.5)
  endfor
  call s:Done(reltime(t))
endif
if c ==# 'sort'
  let l = readfile(s:dir .. '/utf8.txt')
  let t = reltime() | call sort(copy(l)) | call sort(copy(l), 'i') | call s:Done(reltime(t))
endif
if c ==# 'maps'
  let t = reltime()
  for i in range(5000) | exe 'nnoremap <leader>m' .. i .. ' :echo ' .. i .. '<CR>' | endfor
  for i in range(5000) | let x = maparg('<leader>m' .. i, 'n') | endfor
  for i in range(5000) | exe 'hi BenchGrp' .. i .. ' guifg=#' .. printf('%06x', i * 97) | let y = hlID('BenchGrp' .. i) | endfor
  call s:Done(reltime(t))
endif
if c ==# 'api_arena'
  exe 'edit' s:dir .. '/utf8.txt'
  let t = reltime()
  for i in range(300) | call nvim_buf_get_lines(0, i * 100, i * 100 + 300, v:false) | call nvim_get_mode() | call nvim_list_bufs() | endfor
  for i in range(2000) | let d = {'a': range(50), 'b': {'c': repeat('x', 100)}} | let j = json_encode(d) | let k = json_decode(j) | endfor
  call s:Done(reltime(t))
endif
if c ==# 'messages'
  let t = reltime()
  for i in range(20000) | silent echomsg 'message ' .. i .. ' ä 日本' | endfor
  let m = execute('messages')
  call s:Done(reltime(t))
endif
if c ==# 'api_only'
  exe 'edit' s:dir .. '/utf8.txt'
  let t = reltime()
  for i in range(1500) | call nvim_buf_get_lines(0, (i % 300) * 100, (i % 300) * 100 + 300, v:false) | call nvim_get_mode() | call nvim_list_bufs() | endfor
  call s:Done(reltime(t))
endif
if c ==# 'json_only'
  let t = reltime()
  for i in range(4000) | let d = {'a': range(50), 'b': {'c': repeat('x', 100)}} | let j = json_encode(d) | let k = json_decode(j) | endfor
  call s:Done(reltime(t))
endif
if c ==# 'alloc_only'
  let t = reltime()
  for i in range(200) | let l = map(range(2000), 'string(v:val)') | let d = {} | for x in l | let d[x] = [x] | endfor | endfor
  call s:Done(reltime(t))
endif
if c ==# 'json_enc'
  let d = {'a': range(50), 'b': {'c': repeat('x', 100)}}
  let t = reltime()
  for i in range(8000) | let j = json_encode(d) | endfor
  call s:Done(reltime(t))
endif
if c ==# 'json_dec'
  let j = json_encode({'a': range(50), 'b': {'c': repeat('x', 100)}})
  let t = reltime()
  for i in range(8000) | let k = json_decode(j) | endfor
  call s:Done(reltime(t))
endif
if c ==# 'snprintf_num'
  let t = reltime()
  for i in range(200000) | let s = string(i) | endfor
  call s:Done(reltime(t))
endif
echoerr 'unknown case ' .. c
qa!
