" memory: the allocator and string helpers of memory.c, reached through
" Vimscript and the API. Strings, lists and dicts of many sizes (xmalloc,
" xrealloc, xstrdup, xstrndup, xmemdupz), registers with NULs and newlines
" (memcnt, memchrsub), system() output with NULs (memchrsub), printf('%.Ns')
" (xmemscan), msgpack and JSON (xmemscan, memchrsub), '@a.b.c' highlight
" groups and g:/s: function names (xmemrchr), API calls from Vimscript whose
" results live in arenas (small, block-sized and larger-than-half-block
" allocations, arena_alloc/arena_try_alloc/alloc_block/free_block), and fuzzy
" insert completion, which sorts its matches with mergesort_list (stable).
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'

" Strings of many sizes, around the 4096-byte arena block.
for n in [0, 1, 7, 8, 9, 15, 16, 2023, 2024, 2025, 2047, 2048, 2049, 4080, 4088, 4095,
      \ 4096, 4097, 8192, 100000]
  let s = repeat('x', n)
  call Rec('strlen(repeat("x", ' .. n .. '))')
  call Rec('strlen(nvim_exec2("echo repeat(\"y\", ' .. n .. ')", {"output": v:true}).output)')
  call Rec('nvim_eval("strlen(repeat(\"z\", ' .. n .. '))")')
  call Rec('strlen(join(nvim_call_function("split", [repeat("ab ", ' .. n .. ')]), ""))')
  call Rec('len(nvim_call_function("range", [' .. n .. ']))')
endfor

" A buffer with lines of many lengths, read back through the API (arena).
new
for n in [0, 1, 100, 2000, 2050, 4096, 5000, 70000]
  call append('$', repeat('L', n))
endfor
call Rec('map(nvim_buf_get_lines(0, 0, -1, v:true), "strlen(v:val)")')
call Rec('map(nvim_buf_get_text(0, 0, 0, -1, 0, {}), "strlen(v:val)")')
call nvim_buf_set_lines(0, 0, -1, v:true, ["a\nb", "c\nd\ne", repeat("q", 9000)])
call Rec('getline(1, "$")->map("strlen(v:val) .. \":\" .. strtrans(v:val[:4])")')
call Rec('nvim_buf_get_lines(0, 0, 2, v:true)')
bwipe!

" Registers: NULs and newlines.
call setreg('a', "one\ntwo\nthree\n")
call Rec('getreg("a", 1, 1)')
call setreg('b', ["x\ny", "z"], 'b')
call Rec('[getreg("b"), getregtype("b")]')
call setreg('c', "a\<NL>\<NL>b\<NL>")
call Rec('getreg("c", 1, 1)')
call Rec('getreginfo("a").regcontents')
new
call setline(1, ['line1', 'line2'])
normal! "ayy"Ayj"ap
call Rec('getline(1, "$")')
bwipe!

" system() output with NULs and newlines.
call Rec('system("printf ''a\\000b\\nc''")')
call Rec('systemlist("printf ''a\\000b\\nc\\n\\000''")')

" printf with precision on strings (xmemscan for the NUL).
for p in [0, 1, 3, 5, 10]
  call Rec('printf("%.' .. p .. 's|", "hello")')
  call Rec('printf("%-8.' .. p .. 'S|", "héllo")')
endfor

" msgpack and JSON: strings with newlines and NULs.
let g:mp = msgpackdump([{'a': "x\ny", 'b': [1, 2.5, 'z']}, "\n", 'abc'])
call Rec('g:mp')
call Rec('msgpackparse(g:mp)')
call Rec('json_encode({"k": "a\nb", "n": [1, "\u00e9"]})')
call Rec('json_decode("{\"k\": \"a\\u0000b\\nc\"}")')
call Rec('string(msgpackparse(msgpackdump([repeat("m", 70000)]))[0])[:20]')
call Rec('readblob("/dev/null")')

" Highlight group names with dots (fallback to the shorter name).
highlight @memtest guifg=#112233
call Rec('hlID("@memtest.foo.bar") == hlID("@memtest.foo")')
call Rec('synIDattr(synIDtrans(hlID("@memtest.x.y.z")), "fg#")')
call Rec('nvim_get_hl(0, {"name": "@memtest"})')
call Rec('len(nvim_get_hl(0, {})) > 100')

" Function names with g: and s: and dicts.
function g:MemFn(x) abort
  return a:x .. '!'
endfunction
let g:d = {}
function g:d.f() dict abort
  return 'dict'
endfunction
call Rec('g:MemFn("a")')
call Rec('call("g:MemFn", ["b"])')
call Rec('g:d.f()')
call Rec('exists("*g:MemFn")')

" API calls that use arenas.
call Rec('nvim_parse_cmd("s/a/b/g", {}).cmd')
call Rec('nvim_parse_cmd("echo " .. repeat("w", 3000), {}).args[0]->strlen()')
call Rec('nvim_eval_statusline("%f %l " .. repeat("s", 2500), {"maxwidth": 4000}).width')
call Rec('nvim_eval_statusline("%{repeat(\"r\", 5000)}", {"maxwidth": 6000}).str->strlen()')
nnoremap <Leader>m1 :echo 1<CR>
execute 'nnoremap <Leader>m2 :echo ' .. repeat('k', 3000) .. '<CR>'
call Rec('map(filter(nvim_get_keymap("n"), "v:val.lhs =~# \"m[12]$\""), "strlen(v:val.rhs)")')
call Rec('len(api_info().functions) > 100')
call Rec('nvim_get_option_info2("tabstop", {}).default')
call Rec('len(nvim_list_bufs())')
call Rec('nvim_exec2("let x = 1\necho x\necho 2", {"output": v:true})')
call Rec('nvim_cmd({"cmd": "echo", "args": [string(repeat("c", 3000))]}, {"output": v:true})->strlen()')
call Rec('luaeval("#vim.api.nvim_buf_get_name(0)")')
call Rec('luaeval("vim.inspect(vim.api.nvim_get_mode())")')
call Rec('luaeval("#table.concat(vim.split(string.rep(\"ab,\", 3000), \",\"))")')

" Many small and large API results in a loop (reuse list).
let g:total = 0
for i in range(200)
  let g:total += len(nvim_buf_get_lines(0, 0, -1, v:false))
  let g:total += strlen(nvim_eval_statusline(repeat('%%', i * 20), {'maxwidth': 9000}).str)
endfor
call Rec('g:total')

" :substitute over many lines.
new
call setline(1, map(range(3000), '"foo bar " .. v:val'))
%s/o/0/g
%s/\d\+$/\=submatch(0) * 2/
call Rec('[getline(1), getline(1500), getline("$"), line("$")]')
bwipe!

" Fuzzy insert completion: matches sorted by score with mergesort_list.
function! Items() abort
  call writefile(['complete: ' .. string(map(complete_info(['items']).items, 'v:val.word'))],
        \ $DIFFRUN_OUT, 'a')
  return ''
endfunction
for opt in ['menuone,fuzzy', 'menuone,fuzzy,nosort', 'menuone']
  new
  call setline(1, ['abc', 'axbxc', 'abcd', 'zabc', 'acb', 'ab_c', 'xyz', 'aabbcc', 'abc_long_name',
        \ 'babc', 'cab', 'a', 'ab', 'abcabc', 'Abc', 'ABC', 'abC', 'bac', 'abc1', 'abc2', 'abc3'])
  execute 'set completeopt=' .. opt
  call feedkeys("Goabc\<C-n>\<C-r>=Items()\<CR>\<Esc>", 'xt')
  call feedkeys("Goab\<C-p>\<C-r>=Items()\<CR>\<Esc>", 'xt')
  call feedkeys("Goa\<C-n>\<C-r>=Items()\<CR>\<Esc>", 'xt')
  call Rec('getline(line("$") - 2, "$")')
  bwipe!
endfor
set completeopt&

" Many list and dict operations (xrealloc growth, frees).
let g:l = []
for i in range(5000)
  call add(g:l, repeat(nr2char(97 + i % 26), i % 50))
endfor
call Rec('len(g:l) .. " " .. strlen(join(g:l, ""))')
call Rec('sort(copy(g:l))[100:103]')
call Rec('uniq(sort(copy(g:l)))->len()')
let g:dd = {}
for i in range(3000)
  let g:dd['k' .. i] = i
endfor
call Rec('len(g:dd) .. " " .. g:dd.k2999')
call Rec('string(map(range(5), "repeat(\"é\", v:val)"))')
call Rec('tr(repeat("abc", 1000), "abc", "xyz")[:8]')
call Rec('substitute(repeat("a", 5000), "a", "bb", "g")->strlen()')
call Rec('escape(repeat("a.b", 100), ".")->strlen()')
call Rec('fnamemodify(repeat("d/", 500) .. "f.txt", ":t:r")')
