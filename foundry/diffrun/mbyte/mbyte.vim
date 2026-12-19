" mbyte: UTF-8 decoding and cell widths (utf_ptr2char, utf_ptr2len,
" utfc_ptr2len[_len], utf_ptr2CharInfo_impl, utf_ClusterInfo_impl, utf_char2cells,
" utf_head_off, utf_cp_bounds), invalid and overlong bytes, composing characters
" and grapheme clusters, 'ambiwidth', 'emoji', setcellwidths()/getcellwidths(),
" charclass()/utf_class, case mapping with 'casemap' (mb_toupper/mb_tolower,
" utf_fold, utf_strnicmp), iconv() and 'fileencoding' names (enc_canonize,
" enc_canon_props, convert_setup, string_convert, iconv_string), 'fileencodings'
" detection and BOMs, g8/8g8 (show_utf8, utf_find_illegal), cursor adjustment
" (mb_check_adjust_col, mb_adjust_cursor), line breaking (utf_allow_break),
" multibyte mappings (mb_unescape), the encoding completion (get_encoding_name),
" and the Lua UTF index functions (mb_utflen, mb_utf_index_to_bytes).
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'

" Bytes of a string, as hex.
function! Hex(s) abort
  return join(map(range(len(a:s)), {_, i -> printf('%02x', char2nr(a:s[i], 1) % 256)}), ' ')
endfunction
" Record a string that is already computed.
function! Out(s) abort
  call writefile([a:s], $DIFFRUN_OUT, 'a')
endfunction
" Rec() with a label in front of the expression.
function! RecT(tag, expr) abort
  try
    let l:v = eval(a:expr)
    let l:s = type(l:v) == v:t_string ? l:v : string(l:v)
  catch
    let l:s = 'ERROR ' .. v:exception
  endtry
  call writefile([a:tag .. ' ' .. a:expr .. ' => ' .. l:s], $DIFFRUN_OUT, 'a')
endfunction
function! RecHex(expr) abort
  try
    let l:s = Hex(eval(a:expr))
  catch
    let l:s = 'ERROR ' .. v:exception
  endtry
  call writefile([a:expr .. ' => ' .. l:s], $DIFFRUN_OUT, 'a')
endfunction

" Strings with every kind of sequence: ASCII, 2-6 byte forms, overlong, truncated,
" stray trail bytes, 0xfe/0xff, composing characters, ZWJ emoji, flags, spacing
" marks, halfwidth katakana voiced marks, Hangul jamo, Arabic, VS-16, controls.
let s:strs = [
      \ '', 'abc', "\t", "\x01", "\x7f", 'é', "e\u0301", "a\u0301\u0302\u0303",
      \ 'あいう', "\u3000", "\uff21", "\u00a0", "\u2028", "\u200b", "\ufeff", "\u070f",
      \ "\u180b", "\u202a", "\u2060", "\ufff9", "\ufffe", "\u0080", "\u009f", "\u00ad",
      \ "\U0001f600", "\U0001f468\u200d\U0001f469\u200d\U0001f467", "\U0001f1fa\U0001f1f8",
      \ "\u2764\ufe0f", "\u2764", "\u263a\ufe0f", "x\ufe0f", "\U0001f44d\U0001f3fd",
      \ "\u0915\u094d\u0937", "\u0915\u093f", "\u0d15\u0d4d\u0d15", "\u0e01\u0e33",
      \ "\uff76\uff9e", "\uff8a\uff9f", "\u1100\u1161\u11a8", "\uac00",
      \ "\u0644\u0627", "\u0628\u0644\u0627", "\u05d0\u05b8",
      \ "\xc0\x80", "x\xc0\x80", "\u00e9\xc0\x80", "\xe0\x80\x80", "\xf0\x80\x80\x80",
      \ "\xc3", "\xc3x", "\xe3\x81", "\xe3\x81x", "\xf0\x9f\x98", "\x80", "\x80\x80abc",
      \ "a\x80b", "\xbf", "\xfe", "\xff", "\xfe\xff", "\xf8\x88\x80\x80\x80",
      \ "\xfc\x84\x80\x80\x80\x80", "\xf4\x90\x80\x80", "\xed\xa0\x80", "\xef\xbf\xbe",
      \ "\xc3\x83", "\xc3\x83\xc3", "a\u0301\xff\u0302", "\u0301", "\u0301\u0301x",
      \ " \u0301", "\u200d", "\u200d\u200d", "\U0001f3f4\U000e0067\U000e0062\U000e007f",
      \ "\U00020000", "\U0010ffff", "\U0001d400", "\u2070\u2080", "\u2800",
      \ "x\u0915\u093f", "\u1f00\u0345", repeat("\u0301", 40), 'a' .. repeat("\u0308", 30),
      \ ]

" --- widths, lengths, indexes
function! s:Widths(tag) abort
  for s:s in s:strs
    let s:e = string(s:s)
    call RecT(a:tag, 'strwidth(' .. s:e .. ')')
    call RecT(a:tag, 'strdisplaywidth(' .. s:e .. ')')
    call RecT(a:tag, 'strchars(' .. s:e .. ')')
    call RecT(a:tag, 'strchars(' .. s:e .. ', 1)')
    call RecT(a:tag, 'strtrans(' .. s:e .. ')')
    call RecT(a:tag, 'nvim_strwidth(' .. s:e .. ')')
    call RecT(a:tag, 'strcharpart(' .. s:e .. ', 1, 2)')
    call RecT(a:tag, 'strcharpart(' .. s:e .. ', 0, 1, 1)')
    call RecT(a:tag, 'split(' .. s:e .. ', ''\zs'')')
    call RecT(a:tag, 'map(range(len(' .. s:e .. ')+1), {_, i -> byteidx(' .. s:e .. ', i)})')
    call RecT(a:tag, 'map(range(len(' .. s:e .. ')+1), {_, i -> byteidxcomp(' .. s:e .. ', i)})')
    call RecT(a:tag, 'map(range(len(' .. s:e .. ')+1), {_, i -> charidx(' .. s:e .. ', i)})')
    call RecT(a:tag, 'map(range(len(' .. s:e .. ')+1), {_, i -> utf16idx(' .. s:e .. ', i)})')
    call RecT(a:tag, 'str2list(' .. s:e .. ')')
    call RecT(a:tag, 'char2nr(' .. s:e .. ')')
    call RecT(a:tag, 'charclass(' .. s:e .. ')')
    call RecT(a:tag, 'toupper(' .. s:e .. ') .. tolower(' .. s:e .. ')')
    call RecT(a:tag, 'luaeval(''{pcall(vim.str_utfindex, _A, "utf-16")}'', ' .. s:e .. ')')
    call RecT(a:tag, 'luaeval(''{pcall(vim.str_utfindex, _A, "utf-32")}'', ' .. s:e .. ')')
    call RecT(a:tag, 'luaeval(''{pcall(vim.str_byteindex, _A, "utf-16", 1, false)}'', ' .. s:e .. ')')
    call RecT(a:tag, 'luaeval(''{pcall(vim.str_byteindex, _A, "utf-32", 2, false)}'', ' .. s:e .. ')')
  endfor
endfunction

call s:Widths('default')
set ambiwidth=double
call s:Widths('ambw=double')
set ambiwidth=single noemoji
call s:Widths('noemoji')
set emoji

" Every code point class around the edges of utf_printable and the class table.
for s:c in [0x7e, 0x7f, 0x80, 0x9f, 0xa0, 0xa1, 0xff, 0x100, 0x37e, 0x387, 0x55a, 0x5be,
      \ 0x700, 0x70d, 0x70e, 0x70f, 0x710, 0x1680, 0x17d4, 0x1800, 0x180a, 0x180b,
      \ 0x180e, 0x180f, 0x2000, 0x200b, 0x200c, 0x200f, 0x2010, 0x2027, 0x2028, 0x2029,
      \ 0x202a, 0x202e, 0x202f, 0x2030, 0x205e, 0x205f, 0x2060, 0x206f, 0x2070, 0x207f,
      \ 0x2080, 0x2094, 0x2095, 0x20a0, 0x27ff, 0x2800, 0x28ff, 0x2900, 0x2998, 0x2999,
      \ 0x29d8, 0x29fc, 0x2e00, 0x2e7f, 0x3000, 0x3001, 0x3020, 0x3021, 0x3030, 0x303d,
      \ 0x3040, 0x309f, 0x30a0, 0x30ff, 0x3300, 0x4e00, 0x9fff, 0xac00, 0xd7a3, 0xd7ff,
      \ 0xd800, 0xdfff, 0xe000, 0xf900, 0xfaff, 0xfd3e, 0xfe30, 0xfe6b, 0xfeff, 0xff00,
      \ 0xff0f, 0xff1a, 0xff20, 0xff3b, 0xff40, 0xff5b, 0xff65, 0xff9e, 0xff9f, 0xfff8,
      \ 0xfff9, 0xfffb, 0xfffc, 0xfffd, 0xfffe, 0xffff, 0x10000, 0x1d000, 0x1d24f,
      \ 0x1d400, 0x1d7ff, 0x1f000, 0x1f004, 0x1f1e6, 0x1f2ff, 0x1f300, 0x1f600, 0x1f9ff,
      \ 0x1fa70, 0x20000, 0x2a6df, 0x2a700, 0x2b81f, 0x2f800, 0x2fa1f, 0x30000, 0xe0001,
      \ 0x10ffff, 0x110000, 0x7fffffff]
  let s:ch = nr2char(s:c)
  call Out(printf('U+%X w=%d dw=%d cls=%d up=%d lo=%d tr=%s', s:c, strwidth(s:ch),
        \ strdisplaywidth(s:ch), charclass(s:ch), char2nr(toupper(s:ch)),
        \ char2nr(tolower(s:ch)), strtrans(s:ch)))
  call RecHex('nr2char(' .. s:c .. ')')
endfor

" --- setcellwidths()/getcellwidths() and their errors
for s:arg in ['1', '[1]', '[[]]', '[[0x7f, 0x80, 1]]', '[[0x80, 0x7f, 1]]',
      \ '[[0x100, 0x100, 0]]', '[[0x100, 0x100, 3]]', '[[0x100, 0x100]]',
      \ '[[0x100, 0x100, 1, 1]]', '[[0x100, "x", 1]]', '[[0x100, 0x110, 2], [0x105, 0x120, 1]]',
      \ '[[0x100, 0x110, 2], [0x80, 0x100, 1]]', '[v:null]', 'v:_null_list', '[v:_null_list]',
      \ '[[0x2500, 0x257f, 2], [0x2190, 0x2193, 2], [0x80, 0x80, 2], [0x1f600, 0x1f64f, 1]]']
  call Rec('setcellwidths(' .. s:arg .. ')')
  call Rec('getcellwidths()')
endfor
for s:c in [0x80, 0x81, 0x2190, 0x2193, 0x2194, 0x2500, 0x257f, 0x2580, 0x1f600, 0x1f64f,
      \ 0x1f650, 0xa0, 0x3042]
  call Out(printf('cw U+%X %d %d', s:c, strwidth(nr2char(s:c)), strdisplaywidth(nr2char(s:c))))
endfor
" A table that conflicts with 'listchars'/'fillchars' is refused (E834/E835).
execute "set listchars=tab:\u2500\u2500,trail:x fillchars=vert:\u2502"
call Rec('setcellwidths([[0x2500, 0x2502, 2]])')
call Rec('getcellwidths()')
set listchars& fillchars&
call Rec('setcellwidths([])')
call Rec('getcellwidths()')

" --- charclass() with 'iskeyword'
for s:isk in ['@,48-57,_,192-255', '@,48-57,_', '@,48-57,_,128-167,224-235', '@-@']
  let &iskeyword = s:isk
  call Rec('[&isk] + map(["a", "_", "-", "é", "\u00ff", " ", "\t", "\u00a0", "\x80", "\xc0\x80", ""], {_, c -> charclass(c)})')
endfor
set iskeyword&

" --- case mapping and case-insensitive comparison with 'casemap'
for s:cm in ['internal,keepascii', 'internal', 'keepascii', '']
  let &casemap = s:cm
  call Rec('[&casemap, toupper("abcéßİıǆǅΣςſﬀi"), tolower("ABCÉẞİIǄǅΣΩK")]')
  call Rec('map(["a", "é", "ǅ", "ß", "\u0130", "Ω", "1", "\x80", "\xc3"], {_, c -> [c =~# "\\u", c =~# "\\l"]})')
  for s:pair in [['abc', 'ABC'], ['é', 'É'], ['éa', 'Éb'], ['ß', 'ss'], ['ǆ', 'Ǆ'],
        \ ["a\x80", "A\x80"], ["a\x80", "A\x81"], ["\xc3", 'Ã'], ["\xc3\x83", 'ã'],
        \ ["é\xff", "É"], ['K', "\u212a"], ['k', "\u212a"], ['', 'a'], ['a', ''],
        \ ["a\xe3\x81", "A\xe3\x81"], ["\xe3\x81", "\xe3\x82"], ['Σ', 'ς'], ['σ', 'ς']]
    call Out(printf('%s ==? %s => %d %d %d', string(s:pair[0]), string(s:pair[1]),
          \ s:pair[0] ==? s:pair[1], s:pair[0] <? s:pair[1], s:pair[0] >? s:pair[1]))
  endfor
  call Rec('sort(["b", "Ä", "a", "é", "É", "z", "\xff", "ä", "\u212a", "k"], "i")')
endfor
set casemap&

" --- iconv() and encoding names
let s:texts = ['abc', 'é€ŠšŽžŒœŸ', "\u00a4\u00a6\u00a8\u00b4\u00b8\u00bc\u00bd\u00be",
      \ 'あいう', "e\u0301", "\U0001f600", "a\xffb", "\xc3", "x\xe3\x81", '', "\xc0\x80",
      \ "\u0100", 'ÿ', "\t\n"]
let s:encs = ['utf-8', 'latin1', 'iso-8859-15', 'latin9', 'cp1252', 'utf-16', 'utf-16le',
      \ 'ucs-2', 'ucs-2le', 'ucs-4', 'utf-32le', 'euc-jp', 'sjis', 'cp932', 'koi8-r',
      \ 'cp437', 'ascii', '8bit-latin1', '2byte-euc-jp', 'UTF8', 'ISO_8859-1', 'iso88591',
      \ 'iso-88592', 'latin-1', 'microsoft-cp1252', 'unicode', 'nonexisting', '']
for s:t in s:texts
  for s:enc in s:encs
    call RecHex('iconv(' .. string(s:t) .. ', "utf-8", ' .. string(s:enc) .. ')')
  endfor
endfor
for s:enc in s:encs
  call RecHex('iconv("\xe9\xa4\xa6\xbe\x80\xff", ' .. string(s:enc) .. ', "utf-8")')
  call RecHex('iconv("\xa4\xbe", ' .. string(s:enc) .. ', "latin1")')
endfor
call RecHex('iconv("\xff\xfea\x00\xe9\x00", "utf-16", "utf-8")')
call RecHex('iconv("\x82\xa0\x82\xa2", "cp932", "utf-8")')
call RecHex('iconv("あ", "utf-8", "cp932")')
call RecHex('iconv(1234, "latin1", "utf-8")')
call RecHex('iconv(repeat("あ", 3000), "utf-8", "euc-jp")[: 20]')
call Rec('len(iconv(repeat("é€あ", 3000), "utf-8", "latin1"))')
call Rec('len(iconv(repeat("é€", 5000), "utf-8", "utf-16"))')

" 'fileencoding' values go through enc_canonize.
for s:enc in ['latin1', 'LATIN1', 'Latin_1', 'latin-1', '8bit-latin1', '2byte-cp936',
      \ '8bit-iso-8859-2', 'iso8859-2', 'iso88592', 'iso-88592', 'iso-8859-2', 'ISO8859_15',
      \ 'microsoft-cp1252', 'microsoft-cp1250', 'UTF8', 'utf_8', 'utf-16BE', 'ucs4le',
      \ 'unicode', 'ansi', 'gbk', '950', 'cp950', 'mac', 'japan', 'korea', 'prc',
      \ 'shift-jis', 'euc_kr', 'foo_bar-Baz', 'x', '8bit-', '2byte-', 'iso-8859',
      \ 'latin-', 'utf-32', 'utf32le', 'hp-roman8', 'koi8-u', 'big5']
  try
    let &fileencoding = s:enc
    call Out(string([s:enc, &fenc]))
  catch
    call Out(string([s:enc, v:exception]))
  endtry
endfor
set fileencoding=

" Encoding name completion (get_encoding_name).
call Rec('getcompletion("set fenc=", "cmdline")')
call Rec('getcompletion("set fencs=u", "cmdline")')
call Rec('getcompletion("e ++enc=cp", "cmdline")')

" --- files: 'fileencodings' detection, conversion, BOMs, 'bomb'
call writefile(["caf\xe9 \xa4"], 'Xlatin1', 'b')
call writefile(["caf\xc3\xa9"], 'Xutf8', 'b')
call writefile(["\xef\xbb\xbfbom\xc3\xa9"], 'Xbom8', 'b')
call writefile(["\xff\xfeh\x00\xe9\x00\n\x00"], 'Xbom16', 'b')
call writefile(["a\xc3\xa9\xff\xc0\x80\x80z", "ok", "\xe3\x81", "x\xf0\x9f\x98\x80y"], 'Xbad', 'b')
for s:fencs in ['ucs-bom,utf-8,default,latin1', 'utf-8', 'latin1', 'ucs-bom,latin9',
      \ 'cp1252,utf-8', 'utf-16le,utf-8', 'euc-jp,latin1', '']
  let &fileencodings = s:fencs
  for s:f in ['Xlatin1', 'Xutf8', 'Xbom8', 'Xbom16', 'Xbad']
    execute 'silent edit! ' .. s:f
    call Out(printf('[%s, %s] => %s %s bomb=%d %s', string(s:fencs), s:f,
          \ string(&fenc), string(getline(1, '$')), &bomb, string(wordcount())))
    bwipe!
  endfor
endfor
set fileencodings&
silent edit ++enc=latin1 Xlatin1
call Rec('[&fenc, getline(1)]')
set fenc=latin9
silent write! Xout9
set fenc=utf-8 bomb
silent write! Xout8
set fenc=utf-16le
silent write! Xout16
set fenc=ucs-4 nobomb
silent write! Xout32
bwipe!
for s:f in ['Xout9', 'Xout8', 'Xout16', 'Xout32']
  call RecHex('join(readfile(' .. string(s:f) .. ', "b"), "|")')
endfor
" Characters latin1 can't hold.
enew!
call setline(1, ['é€あ', "\U0001f600"])
set fenc=latin1
try
  silent write! Xbadconv
catch
  call Out('write: ' .. v:exception)
endtry
call RecHex('join(readfile("Xbadconv", "b"), "|")')
bwipe!

" quickfix lines with a BOM (remove_bom).
call writefile(["\xef\xbb\xbfXa.txt:1:\xef\xbb\xbfone", "Xa.txt:2:two\xef\xbb\xbf\xef\xbb", "\xef\xbbX"], 'Xerr', 'b')
set errorformat=%f:%l:%m
silent cgetfile Xerr
call Rec('map(getqflist(), {_, e -> [e.lnum, e.text, e.valid]})')
set errorformat&

" --- g8 and 8g8
enew!
call setline(1, ['abc', "e\u0301\u0302x", "\u3042\u3044", "\U0001f468\u200d\U0001f469",
      \ "\x80x", "___\x80___", "a\xc0\x80b", "\xe3\x81!", "\xff", '', 'a' .. repeat("\u0301", 200),
      \ "\xf8\x88\x80\x80\x80", "e\u0301\xcc", "\t"])
for s:l in range(1, line('$'))
  for s:col in [1, 2, 3, 4]
    call cursor(s:l, s:col)
    call Out(printf('g8 %d,%d => %s', s:l, s:col, execute('normal! g8')))
  endfor
endfor
let g:g8 = execute('normal! 11G0g8')
call Rec('[strlen(g:g8), g:g8[-5:]]')
for s:start in [[1, 1], [2, 1], [5, 2], [6, 1], [7, 1], [12, 1], [14, 1]]
  call cursor(s:start[0], s:start[1])
  normal! 8g8
  call Out('8g8 from ' .. string(s:start) .. ' => ' .. string(getcurpos()))
endfor
" 8g8 with an 8-bit 'fileencoding' converts each line first.
call setline(1, ["caf\u00e9", "x\u20acy", "\u00ff\u0100z"])
3,$delete
for s:fenc in ['latin1', 'koi8-r', 'cp1252']
  let &fenc = s:fenc
  call cursor(1, 1)
  normal! 8g8
  call Out('8g8 fenc=' .. s:fenc .. ' => ' .. string(getcurpos()))
endfor
set fenc=
bwipe!

" --- cursor adjustment on trail bytes and double-width characters
enew!
call setline(1, ["\u3042\u3044\u3046x", "e\u0301\u0302y", "\U0001f600z", "\tx", "abc", ''])
for s:l in range(1, 6)
  for s:col in range(0, 12)
    call cursor(s:l, s:col)
    call Out(printf('cursor(%d,%d) => %s %d %d %d', s:l, s:col, string(getcurpos()),
          \ col('.'), virtcol('.'), charcol('.')))
  endfor
endfor
set virtualedit=all
for s:l in [1, 3, 4]
  for s:off in [0, 1, 2]
    call cursor([s:l, 4, s:off])
    call Out(printf('ve cursor(%d,4,%d) => %s', s:l, s:off, string(getcurpos())))
    call setpos('.', [0, s:l, 4, s:off])
    call Out(printf('ve setpos(%d,4,%d) => %s', s:l, s:off, string(getcurpos())))
  endfor
endfor
set virtualedit&
" Motions that back up over multibyte characters (utf_head_off, mb_prevptr).
call setline(1, "a\u0301b\u3042\U0001f468\u200d\U0001f469c\xe3\x81d\x80e")
normal! $
let s:pos = []
for s:i in range(12)
  call add(s:pos, col('.'))
  normal! h
endfor
call Out('h motions => ' .. string(s:pos))
normal! 0
let s:pos = []
for s:i in range(12)
  call add(s:pos, col('.'))
  normal! l
endfor
call Out('l motions => ' .. string(s:pos))
call Rec('map(range(1, col("$")), {_, c -> [virtcol([1, c]), charidx(getline(1), c - 1)]})')
call Rec('matchstr(getline(1), ".\\{3}$")')
call Rec('substitute(getline(1), ".", "<&>", "g")')
call Rec('split(getline(1), "\\zs")')
bwipe!

" --- line breaking of CJK text ('formatoptions' m/M, utf_allow_break)
enew!
setlocal textwidth=12 formatoptions+=mM
call setline(1, ['これは日本語の文章です。「括弧」、句読点！テスト（です）', 'abc def ghi あいう えお か', 'x……y——z‘a’“b”〈c〉'])
normal! gggqG
call Rec('getline(1, "$")')
setlocal formatoptions-=M formatoptions+=B
call setline(1, ['日本語の文章を連結する', 'テキスト'])
3,$delete
normal! ggJ
call Rec('getline(1, "$")')
bwipe!

" --- multibyte mappings and key notation (mb_unescape)
nnoremap é <Cmd>let g:x = 1<CR>
nnoremap <M-é> <Cmd>let g:x = 2<CR>
inoremap あ い
execute "nnoremap \u0080 x"
call RecCmd('nmap é')
call RecCmd('imap')
call Rec('maparg("é", "n")')
call Rec('maparg("あ", "i")')
call Rec('keytrans("é\u0080\U0001f600\x80\xc3")')
call Rec('keytrans("\<M-é>")')
call Rec('string(feedkeys("é", "xt")) .. g:x')
call RecCmd('nmap <M-é>')
nunmap é
nunmap <M-é>
iunmap あ

" --- misc: strftime/strptime go through enc_locale, 'arabicshape', 'tbidi'
call Rec('strftime("%Y-%m-%d", 0)')
call Rec('strptime("%Y-%m-%d", "1970-01-02")')
set arabicshape
call Rec('map(["\u0644\u0627", "\u0628\u0644\u0627", "\u0644\u0623", "\u0627\u0644"], {_, s -> [strwidth(s), strchars(s, 1), split(s, "\\zs")]})')
set noarabicshape
call Rec('map(["\u0644\u0627", "\u0628\u0644\u0627"], {_, s -> [strwidth(s), split(s, "\\zs")]})')
set arabicshape&
" Search with 'ignorecase' over multibyte text.
enew!
call setline(1, ['ÄBC äbc ǄǅǆΣσς', "\u212a k K", "a\x80b A\x80B"])
set ignorecase
for s:pat in ['äbc', 'ǆ', 'σ', 'k', "a\x80b", 'ΣΣ']
  call cursor(1, 1)
  call Out(printf('search(%s) => %s %s', string(s:pat), searchpos(s:pat, 'W'), searchcount({'pattern': s:pat})))
endfor
set ignorecase&
bwipe!
