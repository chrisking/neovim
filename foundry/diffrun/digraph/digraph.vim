" digraph: the default table and its order, user digraphs (:digraphs,
" digraph_set/setlist/get/getlist), :digraphs listings with and without
" headers at several widths, CTRL-K in Normal, Insert and Cmdline mode, the
" 'digraph' option (char BS char), :ascii (get_digraph_for_char), and
" 'keymap'/:loadkeymap (long keys, limits, errors, unloading, %k).
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
function! RecHash(cmd) abort
  let l:s = execute(a:cmd)
  call writefile([a:cmd .. ' => len ' .. strlen(l:s) .. ' sha ' .. sha256(l:s)], $DIFFRUN_OUT, 'a')
endfunction
function! RecLines(cmd, from, to) abort
  let l:l = split(execute(a:cmd), "\n", 1)
  call writefile([a:cmd .. ' lines ' .. len(l:l)] + l:l[a:from : a:to], $DIFFRUN_OUT, 'a')
endfunction

" The default table: order, size and a few entries.
let g:all = digraph_getlist(1)
call Rec('len(digraph_getlist(1))')
call Rec('sha256(string(digraph_getlist(1)))')
call Rec('digraph_getlist(1)[:5]')
call Rec('digraph_getlist(1)[-5:]')
call Rec('digraph_getlist()')
call Rec('digraph_getlist(0)')
call Rec('digraph_getlist(v:true)')
call Rec('digraph_getlist("x")')
call Rec('digraph_getlist([])')
call Rec('digraph_getlist(2)')
" Every default digraph resolves through digraph_get(), both ways round.
let g:bad = []
for [s:c, s:r] in g:all
  if digraph_get(s:c) !=# s:r
    call add(g:bad, s:c)
  endif
endfor
call Rec('string(g:bad)')
call Rec('sha256(join(map(copy(g:all), {_, v -> digraph_get(v[0][1] .. v[0][0])}), ""))')
for s:p in ['a:', ':a', 'e''', '''e', 'aa', 'zz', 'NU', 'UN', 'Eu', 'eE', '  ', ' a', 'a ',
      \ '12', '21', 'OK', 'KO', "\t\t", 'é', 'éé', 'a', 'abc', '', "a\x80"]
  call Rec('digraph_get(' .. string(s:p) .. ')')
endfor
call Rec('digraph_get([])')
call Rec('digraph_get(12)')

" :digraphs and :digraphs! at several widths.
for s:w in [80, 13, 25, 26, 27, 40, 200]
  let &columns = s:w
  call RecHash('digraphs')
  call RecHash('digraphs!')
endfor
set columns=80
call RecLines('digraphs!', 0, 12)
call RecLines('digraphs', 0, 5)

" User digraphs: :digraphs command forms and errors.
call RecCmd('digraphs ab 88')
call RecCmd('digraphs ab 89 cd 100   ef  0x41')
call RecCmd('digraphs gh')
call RecCmd('digraphs g')
call RecCmd('digraphs gh x')
call RecCmd("digraphs \<Esc>a 65")
call RecCmd("digraphs a\<Esc> 65")
call RecCmd('digraphs ij 12345 kl')
call RecCmd('digraphs mn 0')
call RecCmd('digraphs a: 66')
call RecCmd('digraphs ' .. "\u00e9" .. 'x 67')
call RecCmd('digraphs  ')
call Rec('digraph_getlist()')
call Rec('digraph_get("ab")')
call Rec('digraph_get("ba")')
call Rec('digraph_get("cd")')
call Rec('digraph_get("ef")')
call Rec('digraph_get("mn")')
call Rec('digraph_get("a:")')
call Rec('digraph_get(":a")')
call RecLines('digraphs', -4, -1)
call RecLines('digraphs!', -8, -1)

" digraph_set() and digraph_setlist().
for s:a in [['xy', 'X'], ['xy', 'Y'], ['xyz', 'X'], ['x', 'X'], ['', 'X'], ['xy', ''],
      \ ['xy', 'XY'], ['あい', 'う'], ['xy', "e\u0301"], ['xy', "\u0301"], [[], 'X'],
      \ ['xy', []], [12, 3], ["\<Esc>x", 'X'], ['x' .. "\<Esc>", 'X'], ['ñn', 'ñ'],
      \ ["\u00e9e", "\U1F600"]]
  call Rec('digraph_set(' .. string(s:a[0]) .. ', ' .. string(s:a[1]) .. ')')
endfor
silent! let g:r = digraph_set('xyz', 'Q')
call Rec('g:r')
call Rec('digraph_get("xy")')
call Rec('digraph_get("12")')
call Rec('digraph_get("あい")')
for s:a in [[], [['pq', 'P']], [['pq', 'P'], ['rs', 'R']], 'x', ['x'], [['pq']],
      \ [['pq', 'P', 'Q']], [['tu', 'T'], 'x'], [['vw', 'V'], ['vwx', 'W']], [[]],
      \ v:_null_list, [v:_null_list], {}]
  call Rec('digraph_setlist(' .. string(s:a) .. ')')
endfor
call Rec('digraph_get("tu")')
call Rec('digraph_get("vw")')
call Rec('digraph_getlist()')
call Rec('digraph_getlist(1)[-12:]')
call Rec('len(digraph_getlist(1))')
call RecLines('digraphs!', -10, -1)
" Composing results get a leading space in the listing; wide ones none.
call digraph_set('c1', "\u0301")
call digraph_set('w1', "\u3042")
call RecLines('digraphs', -3, -1)

" :ascii shows the digraph for a character (user digraphs first).
for s:ch in ['a', 'ä', 'é', 'X', 'Y', 'う', '€', "\u3042", "\u0301", 'P', "\u00ad", "\U1F600"]
  call setline(1, s:ch)
  call RecCmd('normal! 0ga')
endfor

" CTRL-K in Normal mode (r), Insert mode and on the command line.
enew!
call setline(1, 'xxxxxxxx')
for s:k in ["a:", "e'", ":a", " a", "ab", "xy", "zz", "\<Esc>", "a\<Esc>", "あい"]
  call setline(1, 'xxxxxxxx')
  call feedkeys('0r' .. "\<C-k>" .. s:k, 'xt')
  call Rec('getline(1)')
endfor
for s:k in ["a:", "e'", " e", "ab", "\<Esc>", "a\<Esc>", "zq", "\<F2>"]
  call setline(1, '')
  call feedkeys('i' .. "\<C-k>" .. s:k .. "\<Esc>", 'xt')
  call Rec('getline(1)')
endfor
for s:k in ["a:", "o:", " o", "ab", "\<Esc>", "zq"]
  let g:cl = ''
  call feedkeys(":let g:cl = '" .. "\<C-k>" .. s:k .. "'\<CR>", 'xt')
  call Rec('g:cl')
endfor
" The 'digraph' option: {char1} <BS> {char2}.
set digraph
for s:k in ["a\<BS>:", "e\<BS>'", "a\<C-h>:", "\<BS>a", "ab\<BS>:", "x\<BS>y", "1\<BS>2"]
  call setline(1, '')
  call feedkeys('i' .. s:k .. "\<Esc>", 'xt')
  call Rec('getline(1)')
endfor
set nodigraph
call setline(1, '')
call feedkeys("ia\<BS>:\<Esc>", 'xt')
call Rec('getline(1)')

" 'keymap' and :loadkeymap.
call mkdir('keymap', 'p')
call writefile(['" test keymap', 'let b:keymap_name = "tk"', 'loadkeymap', '" comment',
      \ '', '  a  A', 'bb B  comment', 'c', 'dd  ',
      \ repeat('l', 21) .. ' L21', repeat('m', 20) .. ' M20', repeat('n', 30) .. ' N30',
      \ repeat('o', 150) .. ' ' .. repeat('O', 49), repeat('p', 150) .. ' ' .. repeat('P', 50),
      \ repeat('q', 199) .. ' Q', repeat('r', 199) .. ' RR', 'q Z',
      \ "\u00e9 \u00c9", 's <Esc>'], 'keymap/tk.vim')
call writefile(['loadkeymap', 'x X'], 'keymap/tk2_utf-8.vim')
call writefile(['loadkeymap', 'y Y'], 'keymap/tk2.vim')
call writefile(['if 0', 'loadkeymap', 'z Z', 'endif'], 'keymap/tk3.vim')
call writefile(['loadkeymap'], 'keymap/tk4.vim')
let &runtimepath = getcwd() .. ',' .. &runtimepath
function! Lmaps() abort
  let l:out = []
  for l:m in maplist()
    if l:m.mode ==# 'l'
      call add(l:out, l:m.lhs .. '=' .. l:m.rhs .. (l:m.buffer ? ' b' : ''))
    endif
  endfor
  return sort(l:out)
endfunction
enew!
call RecCmd('set keymap=tk')
call Rec('Lmaps()')
call Rec('get(b:, "keymap_name", "none")')
call Rec('&iminsert')
call Rec('nvim_eval_statusline("%k", {}).str')
call Rec('nvim_eval_statusline("[%k]", {"maxwidth": 3}).str')
call RecCmd('lmap')
call setline(1, '')
call feedkeys("ia bb q \u00e9" .. repeat('l', 21) .. "\<Esc>", 'xt')
call Rec('getline(1)')
call RecCmd('set keymap=')
call Rec('Lmaps()')
call Rec('get(b:, "keymap_name", "none")')
call Rec('nvim_eval_statusline("%k", {}).str')
call RecCmd('set keymap=tk2')
call Rec('Lmaps()')
call Rec('nvim_eval_statusline("%k", {}).str')
" Reloading replaces the previous keymap.
call RecCmd('set keymap=tk')
call RecCmd('set keymap=tk3')
call Rec('Lmaps()')
call Rec('&keymap')
call RecCmd('set keymap=tk4')
call Rec('Lmaps()')
call Rec('nvim_eval_statusline("%k", {}).str')
call RecCmd('set keymap=nosuchmap')
call Rec('&keymap')
call RecCmd('loadkeymap')
call RecCmd('set keymap=tk')
" Another buffer keeps its own keymap; switching back reloads nothing.
new
call Rec('Lmaps()')
call RecCmd('set keymap=tk2')
call Rec('Lmaps()')
wincmd p
call Rec('Lmaps()')
call RecCmd('set iminsert=0')
call Rec('nvim_eval_statusline("%k", {}).str')
call RecCmd('set iminsert=1')
call Rec('nvim_eval_statusline("%k", {}).str')
let b:keymap_name = ''
call Rec('nvim_eval_statusline("%k", {}).str')
unlet b:keymap_name
call Rec('nvim_eval_statusline("%k", {}).str')
call RecCmd('set keymap=')
call Rec('nvim_eval_statusline("%k", {}).str')
call RecCmd('setlocal keymap=tk')
call RecCmd('bwipe!')
only
call Rec('Lmaps()')
" The bundled keymaps load as in C.
for s:km in ['czech', 'greek', 'russian-jcukenwin', 'hebrew', 'esperanto']
  execute 'set keymap=' .. s:km
  call Rec(string(s:km) .. ' .. " " .. len(Lmaps()) .. " " .. sha256(string(Lmaps()))')
endfor
set keymap=

" Every default redefined to its own second char: no default is listed, so
" the Custom header comes right after the first newline.
for [s:c, s:r] in digraph_getlist(1)
  call digraph_set(s:c, s:c[1])
endfor
call RecLines('digraphs!', 0, 4)
call RecLines('digraphs', 0, 3)
call Rec('len(digraph_getlist(1))')
call Rec('digraph_getlist(1) == digraph_getlist()')
call Rec('digraph_get("a:")')
call RecHash('digraphs!')

" Messages from the sourced keymap files name their (tree-specific) path:
" record them with the directory replaced, then clear them.
call writefile(['-- messages, cwd replaced --'] +
      \ split(substitute(execute('messages'), '\V' .. escape(getcwd(), '\'), '<cwd>', 'g'), "\n"),
      \ $DIFFRUN_OUT, 'a')
messages clear
