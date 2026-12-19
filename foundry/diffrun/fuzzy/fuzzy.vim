" fuzzy: matchfuzzy()/matchfuzzypos() (scores, positions, sort order, options,
" errors), the fzy edge cases from the mutation report, and the C callers:
" fuzzy cmdline completion (commands, functions with <SNR> last, options,
" buffers, mappings), :vimgrep /pat/f, and insert-mode fuzzy completion
" (completeopt=fuzzy, collect from the buffer and from a dictionary).
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'

" Scores are recorded raw: they come from double arithmetic and must match
" bit for bit after the ceil/floor rounding.
call Rec('matchfuzzy(["clay", "crow"], "cay")')
call Rec('matchfuzzypos(["clay", "lacy"], "la")')
call Rec('matchfuzzypos(["one two", "two one"], "two")')
call Rec('matchfuzzypos(["foo/bar_baz.qux", "FooBarBaz", "foo-bar", "foobar", "f.o.o"], "fb")')
call Rec('matchfuzzypos(["camelCase", "camelcase", "CamelCase"], "cc")')
call Rec('matchfuzzypos(["src/nvim/fuzzy.c", "src/nvim/fuzzy.h", "runtime/doc/fuzzy.txt"], "fzy")')
call Rec('matchfuzzypos(["abc", "ABC", "aBc"], "abc")')
call Rec('matchfuzzypos(["abc", "ABC", "aBc"], "ABC")')
call Rec('matchfuzzypos(["a", "aa", "aaa", "aaaa"], "a")')
call Rec('matchfuzzypos(["xaxbxc", "abc", "axbxc", "xxabc"], "abc")')
" exact-substring preference among equal scores, then the original order
call Rec('matchfuzzypos(["ab_c", "a_bc", "abc_", "_abc", "abc"], "abc")')
call Rec('matchfuzzypos(["foo bar", "bar foo", "foobar", "fobar"], "foo")')
call Rec('matchfuzzy(["zzz", "z", "zz"], "z")')
" multi-word patterns, and matchseq
call Rec('matchfuzzypos(["hello world", "world hello", "help word"], "wor hel")')
call Rec('matchfuzzypos(["hello world", "world hello", "help word"], "wor hel", {"matchseq": 1})')
call Rec('matchfuzzypos(["a b c"], "  a   b  ")')
call Rec('matchfuzzypos(["foo"], "   ")')
call Rec('matchfuzzypos(["foo"], "")')
call Rec('matchfuzzypos(["foo", ""], "f")')
call Rec('matchfuzzypos(["tab\there"], "tab\th")')
call Rec('matchfuzzypos(["tab\there"], "tab\th", {"matchseq": 1})')
" multibyte, case folding, composing characters
call Rec('matchfuzzypos(["ÀÉÎõü", "àéîõü", "aeiou"], "àéî")')
call Rec('matchfuzzypos(["你好世界", "世界你好", "你们好"], "你好")')
call Rec('matchfuzzypos(["e\u0301te\u0301", "ete"], "e\u0301t")')
call Rec('matchfuzzypos(["ΣΊΣΥΦΟΣ", "σίσυφος"], "σίσ")')
call Rec('matchfuzzypos(["Straße", "STRASSE"], "ß")')
call Rec('matchfuzzypos(["x\u00a0y", "x y"], "xy")')
" 'iskeyword' changes the word bonus (vim_iswordc)
call Rec('matchfuzzypos(["a#b", "a#B", "a-b"], "ab")')
setlocal iskeyword+=#
call Rec('matchfuzzypos(["a#b", "a#B", "a-b"], "ab")')
setlocal iskeyword&
" long candidates and patterns (MATCH_MAX_LEN 1024, positions cap)
call Rec('matchfuzzypos([repeat("a", 1023) .. "b", repeat("a", 1024) .. "b", repeat("a", 2000)], "ab")')
call Rec('matchfuzzypos([repeat("x", 1500)], repeat("x", 1500))[1][0]->len()')
call Rec('matchfuzzypos([repeat("x", 1500)], repeat("x", 1500))[2]')
call Rec('matchfuzzypos([repeat("x", 1024)], repeat("x", 1024))[2]')
call Rec('matchfuzzypos([repeat("xy", 600)], repeat("x", 1025))[2]')
call Rec('matchfuzzypos([repeat("ab", 700)], repeat("ab", 520))[2]')
call Rec('matchfuzzypos([repeat("é", 1100)], repeat("é", 1030))[2]')
call Rec('matchfuzzypos([repeat("a ", 600)], repeat("a ", 600))[2]')
call Rec('matchfuzzypos([repeat("ab ", 400)], repeat("a b ", 300))[1][0]->len()')
call Rec('matchfuzzypos([repeat("ab ", 400)], repeat("a b ", 300))[2]')
call Rec('matchfuzzy([repeat("ab ", 400)], repeat("a b ", 600))')
call Rec('matchfuzzypos(["a" .. repeat("-", 1100) .. "b"], "ab")')
call Rec('matchfuzzypos([repeat("-", 1100) .. "ab"], "ab")')
" overlong and odd UTF-8 (not validated)
call Rec('matchfuzzypos(["x\xC0\x80y", "xy"], "xy")')
call Rec('matchfuzzypos(["\x80\x80abc", "abc\xff"], "abc")')
" dict items: key, text_cb, limit
let g:fz_d = [{'n': 'alpha', 'v': 1}, {'n': 'beta', 'v': 2}, {'n': 'alphabet', 'v': 3}, {'v': 4}, 'gamma', {'n': 42}]
call Rec('matchfuzzy(g:fz_d, "al", {"key": "n"})')
call Rec('matchfuzzypos(g:fz_d, "a", {"key": "n"})')
call Rec('matchfuzzy(g:fz_d, "al", {"text_cb": {v -> v.n}})')
call Rec('matchfuzzy(g:fz_d, "al", {"text_cb": {v -> get(v, "n", "")}})')
call Rec('matchfuzzy(g:fz_d, "a", {"text_cb": {v -> 1}})')
call Rec('matchfuzzypos(g:fz_d, "a", {"text_cb": {v -> get(v, "n", "") .. "x"}})')
call Rec('matchfuzzy(g:fz_d, "a")')
function! FzName(d) abort
  return toupper(get(a:d, 'n', ''))
endfunction
call Rec('matchfuzzy(g:fz_d, "AL", {"text_cb": function("FzName")})')
call Rec('matchfuzzy(g:fz_d, "al", {"text_cb": "FzName"})')
let g:fz_many = map(range(30), {i, _ -> 'item' .. i})
call Rec('matchfuzzy(g:fz_many, "i1", {"limit": 3})')
call Rec('matchfuzzypos(g:fz_many, "i1", {"limit": 3})')
call Rec('matchfuzzy(g:fz_many, "i1", {"limit": 0})')
call Rec('matchfuzzy(g:fz_many, "i1", {"limit": -1})')
call Rec('matchfuzzy(g:fz_many, "i1", {"limit": 4294967298})')
call Rec('matchfuzzy(g:fz_many, "i2", {"limit": 4294967296})')
call Rec('matchfuzzy(g:fz_many, "m2", {"limit": 2, "matchseq": 0})')
call Rec('matchfuzzy(["foo bar", "bar foo"], "foo bar", {"matchseq": v:false})')
" the list is locked during text_cb
call Rec('matchfuzzy(g:fz_d, "a", {"text_cb": {v -> add(g:fz_d, {}) }})')
call Rec('islocked("g:fz_d")')
let g:fz_lk = ['abc', 'abd']
lockvar g:fz_lk
call Rec('matchfuzzy(g:fz_lk, "ab")')
call Rec('islocked("g:fz_lk")')
" errors
call Rec('matchfuzzy("abc", "a")')
call Rec('matchfuzzypos({}, "a")')
call Rec('matchfuzzy(v:_null_list, "a")')
call Rec('matchfuzzy(["a"], 1)')
call Rec('matchfuzzy(["a"], ["x"])')
call Rec('matchfuzzy(["a"], v:_null_string)')
call Rec('matchfuzzy(["a"], "a", 1)')
call Rec('matchfuzzy(["a"], "a", v:_null_dict)')
call Rec('matchfuzzy(["a"], "a", {"key": ""})')
call Rec('matchfuzzy(["a"], "a", {"key": 1})')
call Rec('matchfuzzy(["a"], "a", {"key": v:_null_string})')
call Rec('matchfuzzy(["a"], "a", {"text_cb": 1})')
call Rec('matchfuzzy(["a"], "a", {"text_cb": "NoSuchFunc"})')
call Rec('matchfuzzy(["a"], "a", {"limit": "2"})')
call Rec('matchfuzzy(["a"], "a", {"limit": 1.0})')
call Rec('matchfuzzypos(["a"], "a", {"key": "x", "text_cb": {v -> v}})')
call Rec('matchfuzzy([], "a")')
call Rec('matchfuzzypos([], "a")')
call Rec('matchfuzzypos(["abc"], "xyz")')
call Rec('matchfuzzy([1, 2.0, ["a"], {"a": "a"}, v:null, "a"], "a")')
call Rec('["foo", "bar"]->matchfuzzy("fo")')

" cmdline fuzzy completion: fuzzy_match_str + fuzzymatches_to_strmatches
set wildoptions=fuzzy
call Rec('getcompletion("vsp", "command")')
call Rec('getcompletion("bwp", "command")[:5]')
call Rec('getcompletion("ft", "option")[:8]')
call Rec('getcompletion("set ft", "cmdline")[:8]')
function! g:FuzzTestOne() abort
endfunction
function! g:FuzzTestTwo() abort
endfunction
function! s:FuzzTestLocal() abort
endfunction
function! g:TestFuzz() abort
endfunction
call Rec('map(getcompletion("FuzzTest", "function"), {_, v -> substitute(v, "<SNR>\\d\\+_", "<SNR>N_", "")})')
call Rec('map(getcompletion("ftst", "function"), {_, v -> substitute(v, "<SNR>\\d\\+_", "<SNR>N_", "")})')
call Rec('getcompletion("call FzTO", "cmdline")')
call Rec('getcompletion("strpart", "function")')
call Rec('getcompletion("mfz", "function")')
nnoremap <Plug>(fuzzy-alpha) <Nop>
nnoremap <Plug>(fuzzy-beta) <Nop>
nnoremap <Plug>(other-fuzz) <Nop>
call Rec('getcompletion("nunmap <Plug>(fzb", "cmdline")')
call Rec('getcompletion("nunmap fuzz", "cmdline")')
call Rec('getcompletion("let g:Fzz", "cmdline")')
call Rec('getcompletion("hi Cmnt", "cmdline")')
call Rec('getcompletion("set wrp", "cmdline")')
call Rec('getcompletion("set compltopt=", "cmdline")')
edit foo_bar.txt
edit fizzbuzz.c
edit src_fuzzy.rs
edit other.md
call Rec('getcompletion("b fz", "cmdline")')
call Rec('getcompletion("b fb", "cmdline")')
call Rec('getcompletion("b .rs", "cmdline")')
call Rec('getcompletion("b zzzz", "cmdline")')
set wildoptions&
enew
%bwipe!

" :vimgrep with the fuzzy flag (quickfix fuzzy_match loop over one line)
call writefile(['the quick brown fox', 'jumps over the lazy dog', 'foxtrot oscar', 'f o x f o x'], 'Xfz.txt')
vimgrep /fox/fg Xfz.txt
call Rec('map(getqflist(), {_, e -> [e.lnum, e.col, e.text]})')
vimgrep /fox/f Xfz.txt
call Rec('map(getqflist(), {_, e -> [e.lnum, e.col, e.text]})')
vimgrep /tqb/fj Xfz.txt
call Rec('map(getqflist(), {_, e -> [e.lnum, e.col, e.text]})')
call Rec('execute("vimgrep /zzzq/f Xfz.txt")')
%bwipe!

" insert-mode fuzzy completion: search_for_fuzzy_match, fuzzy_match_str_in_line
new
" Without a redraw, headless C nvim dereferences NULL in the completion menu
" code (test_ins_complete.vim does the same).
redraw
set completeopt=menuone,fuzzy
call setline(1, ['hello help hero h'])
call feedkeys("A\<C-X>\<C-N>\<Esc>0", 'tx!')
call Rec('getline(1)')
call setline(1, ['xyz  yxz  x'])
call feedkeys("A\<C-X>\<C-N>\<C-N>\<Esc>0", 'tx!')
call Rec('getline(1)')
call setline(1, ['你的 我的 的'])
call feedkeys("A\<C-X>\<C-N>\<C-N>\<Esc>0", 'tx!')
call Rec('getline(1)')
%delete
call setline(1, ['fuzzy', 'fuzzycollect', 'completefuzzycollect', 'zfuzzy', 'fzy', ''])
call cursor(6, 1)
call feedkeys("Sfzy\<C-N>\<C-N>\<C-N>\<Esc>0", 'tx!')
call Rec('getline(6)')
call feedkeys("Sfzc\<C-P>\<Esc>0", 'tx!')
call Rec('getline(6)')
call feedkeys("Sfzc\<C-X>\<C-L>\<Esc>0", 'tx!')
call Rec('getline(6)')
call feedkeys("Szfz\<C-X>\<C-L>\<C-N>\<Esc>0", 'tx!')
call Rec('getline(6)')
let g:fz_items = []
inoremap <expr> <F2> execute('let g:fz_items = map(complete_info(["items"]).items, "v:val.word")')
call feedkeys("Sfz\<C-N>\<F2>\<Esc>0", 'tx!')
call Rec('g:fz_items')
call feedkeys("Scol\<C-N>\<F2>\<Esc>0", 'tx!')
call Rec('g:fz_items')
set nowrapscan
call cursor(1, 1)
call feedkeys("Ofzy\<C-N>\<F2>\<Esc>0", 'tx!')
call Rec('g:fz_items')
set wrapscan&
%delete
call setline(1, ['alpha beta', 'gamma alphabet', 'delta', 'albatross gamma', ''])
call cursor(5, 1)
call feedkeys("Salb\<C-N>\<F2>\<Esc>0", 'tx!')
call Rec('g:fz_items')
call cursor(1, 1)
call feedkeys("Oalb\<C-P>\<F2>\<Esc>0", 'tx!')
call Rec('g:fz_items')
" another buffer is searched too (circly_end = its last line)
call writefile(['fuzzymatch other buffer', 'otherfuzzy'], 'Xfzother.txt')
badd Xfzother.txt
call feedkeys("Sozy\<C-N>\<F2>\<Esc>0", 'tx!')
call Rec('g:fz_items')
" dictionary completion goes through fuzzy_match_str_in_line
call writefile(['apricot banana', 'cherry blueberry', 'cranberry'], 'Xfzdict')
set dictionary=Xfzdict
call feedkeys("Sbry\<C-X>\<C-K>\<F2>\<Esc>0", 'tx!')
call Rec('g:fz_items')
set completeopt+=longest
call feedkeys("Sbry\<C-X>\<C-K>\<F2>\<Esc>0", 'tx!')
call Rec('g:fz_items')
set completeopt& dictionary&
" popup menu highlighting of the matched characters (fuzzy_match_str_with_pos)
call Rec('complete_info()')
bwipe!
