" charset: the 'iskeyword'/'isident'/'isfname' chartabs (parse_isopt, \k \i
" \f, <cword>, 'lisp'), printable translation (strtrans, :ascii, ga, 'display'
" uhex, 'fileformat' mac, illegal UTF-8, composing and unprintable characters,
" option error messages through trans_characters), case folding of syntax
" keywords (str_foldcase), vim_str2nr through str2nr(), number literals and
" CTRL-A, getdigits* through ranges, :command -count, 'comments' offsets,
" diff and debug line numbers, the skip* scanners, and backslash halving.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
set nomore

" One character per byte value 1..255: 1 if it matches pattern a:pat.
function! Bits(pat) abort
  let l:s = ''
  for l:i in range(1, 255)
    let l:s ..= nr2char(l:i) =~# a:pat ? '1' : '0'
  endfor
  return l:s
endfunction

" ---- 'iskeyword' (buffer chartab) ----
for s:v in ['@,48-57,_,192-255', '@', '@-@', '^a-z', 'a-z,^m', '48-57,^50', '-', '256', '0',
      \ 'a-', '-a', ',', 'a,', 'a,,b', '^', '^,', '1-300', '200-100', 'é', '128-255', '33-47',
      \ 'x-y-z', '1-255', '^1-255', '@,^@', '65', '65-65', ' a', 'a ,b', '48-57,,', '2147483648',
      \ '4294967361', '-1', '^-', '--', '-,-', ',-', 'a-é', '9-0', '00065', '127-129', '255', '"']
  try
    let &l:iskeyword = s:v
    call writefile(['isk ' .. s:v .. ' => ' .. &l:iskeyword .. ' ' .. Bits('\k')], $DIFFRUN_OUT, 'a')
  catch
    call writefile(['isk ' .. s:v .. ' => ERROR ' .. v:exception .. ' ' .. Bits('\k')], $DIFFRUN_OUT, 'a')
  endtry
endfor
setlocal iskeyword&
" 'lisp' adds '-'
setlocal lisp
call Rec('Bits(''\k'')')
setlocal iskeyword=a-c
call Rec('Bits(''\k'')')
setlocal nolisp iskeyword&
call Rec('Bits(''\k'')')
" Multi-byte words use the builtin classes.
for s:w in ['abc', 'é', 'ä', '日本語', 'Ω', '😀', '·', '、', 'ﬁ', '١٢٣', "\u00a0", "\u3000", 'ß']
  call Rec(string(s:w) .. ' =~ ''^\k\+$''')
endfor
call setline(1, ['foo-bar baz_qux é日本 x😀y ab.cd 12ab'])
for s:col in range(1, 30)
  call cursor(1, s:col)
  call Rec('[' .. s:col .. ', expand(''<cword>''), expand(''<cWORD>'')]')
endfor
setlocal iskeyword+=-,.
call Rec('expand(''<cword>'')')
call cursor(1, 2)
call Rec('expand(''<cword>'')')
normal! 0
let s:pos = []
for s:i in range(12)
  normal! w
  call add(s:pos, col('.'))
endfor
call Rec(string(s:pos))
setlocal iskeyword&
" Two buffers keep their own chartab.
new
setlocal iskeyword=a
call Rec('Bits(''\k'')[90:130]')
wincmd p
call Rec('Bits(''\k'')[90:130]')
wincmd p
bwipe!

" ---- 'isident' and 'isfname' (global chartabs) ----
for s:v in ['@,48-57,_,192-255', '@', '^a-z', 'a-', '300', '', 'a,', '33-126', '^1-255']
  try
    let &isident = s:v
    call writefile(['isi ' .. s:v .. ' => ' .. &isident .. ' ' .. Bits('\i')], $DIFFRUN_OUT, 'a')
  catch
    call writefile(['isi ' .. s:v .. ' => ERROR ' .. v:exception .. ' ' .. Bits('\i')], $DIFFRUN_OUT, 'a')
  endtry
endfor
set isident&
call Rec('Bits(''\i'')')
call Rec('"日本" =~ ''\i''')
for s:v in ['@,48-57,/,.,-,_,+,,,#,$,%,~,=', '@', '^a-z', 'a-', '300', '', 'a,', '1-255', '^1-255']
  try
    let &isfname = s:v
    call writefile(['isf ' .. s:v .. ' => ' .. &isfname .. ' ' .. Bits('\f')], $DIFFRUN_OUT, 'a')
  catch
    call writefile(['isf ' .. s:v .. ' => ERROR ' .. v:exception .. ' ' .. Bits('\f')], $DIFFRUN_OUT, 'a')
  endtry
endfor
set isfname&
call Rec('Bits(''\f'')')
call Rec('"日本" =~ ''^\f\+$''')
call setline(1, ['see foo/bar.txt, x@y:z [a] ~/q $HOME/r name\ with\ spaces é/ü'])
for s:col in [1, 5, 9, 18, 20, 22, 24, 27, 31, 35, 45, 58]
  call cursor(1, s:col)
  call Rec('[' .. s:col .. ', expand(''<cfile>'')]')
endfor
set isfname-=,
call cursor(1, 18)
call Rec('expand(''<cfile>'')')
set isfname&

" ---- strtrans() and friends ----
let s:all = []
for s:i in range(1, 255)
  call add(s:all, strtrans(eval('"\x' .. printf('%02x', s:i) .. '"')))
endfor
call Rec('join(s:all, " ")')
for s:s in ["a\tb", "\x80\xff", "\xc3", "\xc3\xa9", "\xe2\x82", "\xf0\x9f\x98", "e\u0301\u0302",
      \ "\u200b", "\ufeff", "\ue000", "\U10ffff", "\u0085", "\u00ad", "\u2028", "\U000e0001",
      \ "\u0301", "x\u0301\u200d", "\x7f\x01\x1f", "\r\n", "\xc0\x80", "\xed\xa0\x80", "\U1f600",
      \ "\u0300\u0301\u0302\u0303", "a\x80\u200bb", "\xf4\x90\x80\x80", "\xfe\xff"]
  call Rec('strtrans(' .. string(s:s) .. ')')
  call Rec('strwidth(strtrans(' .. string(s:s) .. '))')
  call Rec('strdisplaywidth(' .. string(s:s) .. ')')
endfor
set display=uhex
call Rec('strtrans("\x01\x7f\x80 \t\u200b x")')
call Rec('strdisplaywidth("\x01\x7f\x80")')
set display&
call Rec('strtrans("a\rb")')
setlocal fileformat=mac
call Rec('strtrans("a\rb\nc")')
setlocal fileformat=unix
" Long strings (transstr length computation versus the copy).
call Rec('len(strtrans(repeat("\x01\x80\u200b\u00e9", 500)))')
call Rec('strtrans(repeat("\x01", 40))')

" transchar: :ascii and ga over control, high, wide, composing and special.
for s:s in ['a', "\x01", "\x7f", "\t", "\x80", "\xff", 'é', '日', "e\u0301", "\u200b", "\U10ffff", ' ', "\x00"]
  call setline(1, s:s)
  call cursor(1, 1)
  call RecCmd('ascii')
  call RecCmd('normal! ga')
endfor
set display=uhex
call setline(1, "\x01")
call RecCmd('ascii')
set display&
setlocal fileformat=mac
call setline(1, "\r")
call RecCmd('ascii')
setlocal fileformat=unix

" :echo / messages print unprintable bytes through transchar_byte_buf.
call RecCmd('echo "x\x01\x80\x9by"')
call RecCmd('echon "\x1b[1m"')
call RecCmd('echomsg "a\x02b\u200bc"')
" keytrans()/special keys
for s:k in ["\<C-a>", "\<F1>", "\<S-Up>", "\<C-S-x>", "\<M-a>", "\x80"]
  call Rec('strtrans(' .. string(s:k) .. ')')
  call Rec('keytrans(' .. string(s:k) .. ')')
endfor

" trans_characters on an option error in IObuff (1024/210/390 in C).
exe "silent! set ts=" .. repeat("\x01", 600)
call Rec('[strlen(v:errmsg), count(v:errmsg, "\x01"), count(v:errmsg, "^A")]')
exe "silent! set ts=" .. repeat("\x01", 10) .. repeat('é', 300) .. repeat("\x02", 300)
call Rec('[strlen(v:errmsg), count(v:errmsg, "\x02"), count(v:errmsg, "^B")]')
exe "silent! set ts=" .. repeat("\x80", 400)
call Rec('[strlen(v:errmsg), count(v:errmsg, "<80>")]')
exe "silent! set sw=x\x01y"
call Rec('v:errmsg')
" :file shows the name through trans_characters.
new
exe "file Xch\x01ar\x80set"
call RecCmd('file')
call Rec('bufname()')
setlocal statusline=%f
call Rec('nvim_eval_statusline("%f", {}).str')
bwipe!

" ---- str_foldcase via :syn case ignore keywords ----
syntax on
syn case ignore
exe 'syn keyword XLong ' .. repeat('a', 100)
exe 'syn keyword XKel x' .. nr2char(0x212a) .. 'y'
exe 'syn keyword XSz ' .. nr2char(0x1e9e) .. 'x'
exe 'syn keyword XUp ÉTÉ ΣΑΣ İi'
call setline(1, [repeat('a', 80), 'xky', 'XKY', 'x' .. nr2char(0x212a) .. 'y', 'ßx', 'été', 'σασ', 'ii', repeat('a', 81)])
for s:l in range(1, 9)
  call Rec('[' .. s:l .. ', synIDattr(synID(' .. s:l .. ', 1, 1), "name")]')
endfor
call Rec('execute("syn list XLong")->split("\n")[-1]->trim()')
call Rec('execute("syn list XKel")->split("\n")[-1]->trim()')
call Rec('execute("syn list XUp")->split("\n")[-1]->trim()')
syn clear
syn case match
syntax off
" Insert-mode completion with 'ignorecase' folds the pattern too.
call setline(1, ['KELVIN kelvin Kelvin', ''])
set ignorecase noinfercase
call cursor(2, 1)
exe "normal! Ake\<C-N>\<Esc>"
call Rec('getline(2)')
set noignorecase

" ---- vim_str2nr ----
for s:s in ['0', '7', '-7', '010', '0o7', '0O5', '0o', '0o8', '0x', '0xg', '0x1F', '0X1f', '-0x10',
      \ '0b', '0b2', '0b101', '0B11', '-0b1', '089', '0779', '0777', '00', '08', '1e3', '', '-', '--1',
      \ '9223372036854775807', '9223372036854775808', '-9223372036854775808',
      \ '-9223372036854775809', '18446744073709551615', '18446744073709551616',
      \ '99999999999999999999', '0xffffffffffffffff', '0x10000000000000000',
      \ '0b' .. repeat('1', 64), '0b1' .. repeat('0', 64), '0o1777777777777777777777',
      \ '0o2000000000000000000000', "1'000", "0x'ff", "0xf'f", "1''2", "1'", "'1", "0b1'0",
      \ "0o7'7", "07'7", "-1'2", '12abc', ' 12', '+12', '0x7fffffffffffffff', '-0x8000000000000000']
  for s:b in [0, 2, 8, 10, 16]
    let s:e = s:b == 0 ? string(s:s) : string(s:s) .. ', ' .. s:b
    call Rec('str2nr(' .. s:e .. ')')
    call Rec('str2nr(' .. s:e .. (s:b == 0 ? ', 10' : '') .. ', 1)')
  endfor
  call Rec('str2float(' .. string(s:s) .. ')')
  call Rec(string(s:s) .. ' + 0')
endfor
call Rec('str2nr("12", 3)')
call Rec('str2nr("12", 10, 2)')
for s:lit in ['0o7', '0O5', '0o17', '017', '019', '0x1g', '0b12', '0o8', "1'000", "0x'ff",
      \ '0xFFFFFFFFFFFFFFFF', '9223372036854775808', '0b' .. repeat('1', 70), '0z', '1.5e3', '0x1.0']
  call Rec(s:lit)
endfor
" CTRL-A / CTRL-X use vim_str2nr with a length limit.
for s:nf in ['bin,octal,hex', 'bin,hex', 'octal', 'alpha', 'unsigned', 'blank', '']
  let &nrformats = s:nf
  for s:t in ['0x0f', '0b101', '007', '0o17', '-5', '9223372036854775807', '-9223372036854775808',
        \ 'x0x10', '1-2', '0xFFFFFFFFFFFFFFFF', '0b' .. repeat('1', 64), 'a9', '08', '0O7', "1'2"]
    call setline(1, s:t)
    normal! 0
    exe "normal! 3\<C-A>"
    let s:a = getline(1)
    call setline(1, s:t)
    normal! $
    exe "normal! \<C-X>"
    call writefile(['nf=' .. s:nf .. ' ' .. s:t .. ' => ' .. s:a .. ' | ' .. getline(1)], $DIFFRUN_OUT, 'a')
  endfor
endfor
set nrformats&
call setline(1, ['1', '2', '3', '4', '5'])
exe "normal! ggVG2g\<C-A>"
call Rec('getline(1, "$")')

" ---- getdigits* through ranges, counts, :command and 'comments' ----
call setline(1, map(range(1, 10), 'string(v:val)'))
for s:r in ['3', '2,4', '2147483647', '2147483648', '99999999999999999999', '-2147483648', '+3', '.+2', '$-1', '3;+2']
  call RecCmd('silent! ' .. s:r .. 'print')
  call Rec('[' .. string(s:r) .. ', v:errmsg]')
  let v:errmsg = ''
endfor
for s:c in ['0', '1', '2147483647', '2147483648', '-1', '-2147483648', '-2147483649', '99999999999999999999', 'x', '']
  call RecCmd('command! -count=' .. s:c .. ' XCnt echo <count>')
  call RecCmd('command! -range=' .. s:c .. ' XRng echo <line1> <line2>')
endfor
call RecCmd('command XCnt')
call RecCmd('XCnt')
call RecCmd('3XCnt')
delcommand XCnt
silent! delcommand XRng
setlocal cindent
for s:o in ['s-2147483648:/*,mb:*,ex:*/', 's-2147483649:/*,mb:*,ex:*/', 's2147483648:/*,mb:*,ex:*/',
      \ 's1:/*,mb:*,ex:*/', 's20:/*,mb:*,ex:*/', 's-:/*,mb:*,ex:*/', 'b-x:#', 's99999999999999999999:/*,mb:*,ex:*/']
  try
    let &l:comments = s:o
    call setline(1, ['/*', '* x', '*/'])
    silent normal! gg=G
    call writefile(['comments ' .. s:o .. ' => ' .. string([indent(2), indent(3)])], $DIFFRUN_OUT, 'a')
  catch
    call writefile(['comments ' .. s:o .. ' => ERROR ' .. v:exception], $DIFFRUN_OUT, 'a')
  endtry
endfor
setlocal nocindent comments&
silent! %delete _
" 'cinoptions' numbers, 'tabstop' and friends use getdigits.
" (Out of range values abort C: see abort_assert.vim and abort_overflow.vim.)
for s:v in ['>2s', '>-1s', '>2147483647', '>-2147483647', 'e-3', '(0,W4']
  try
    let &l:cinoptions = s:v
    call Rec('&l:cinoptions')
  catch
    call Rec('"' .. s:v .. ' " .. v:exception')
  endtry
endfor
setlocal cinoptions&
" 'statusline' item widths, 'fillchars'/'listchars' \x \u escapes (hexhex2nr).
for s:v in ['eob:\x41', 'eob:\x4g', 'eob:\u00e9', 'eob:\u3042', 'eob:\U0001F600', 'eob:\U00000041', 'eob:\x', 'eob:\xzz']
  try
    let &fillchars = s:v
    call Rec('&fillchars')
  catch
    call Rec('"' .. s:v .. ' " .. v:exception')
  endtry
endfor
set fillchars&
for s:v in ['tab:\x3e\x2d', 'trail:\u00b7', 'space:\U0000005f', 'nbsp:\xGG', 'lead:\u']
  try
    let &listchars = s:v
    call Rec('&listchars')
  catch
    call Rec('"' .. s:v .. ' " .. v:exception')
  endtry
endfor
set listchars&
call Rec('nvim_eval_statusline("%5.3(abcdef%)|%-8l|%2147483647l|%099l", {}).str')
" :breakadd line numbers (getdigits_int32, strict), :diffupdate is not used.
call RecCmd('breakadd func 2147483647 Foo')
call RecCmd('breakadd func 3 Bar')
call RecCmd('breaklist')
breakdel *
" file:line in gF-style names (getdigits_int32 / getdigits_long).
call setline(1, ['Xnofile:42 Xother(99999999999) Xthird @ 2147483648'])
for s:col in [1, 12, 30]
  call cursor(1, s:col)
  call Rec('[expand(''<cfile>''), findfile(expand(''<cfile>''))]')
endfor

" ---- skipwhite/skiptowhite/skiptowhite_esc and backslashes ----
call RecCmd('set path=a\ b,c\\d,e\,f')
call Rec('&path')
set path&
call Rec('fnameescape("a b\\c")')
call writefile([], 'X b1.txt')
call writefile([], 'X\b2.txt')
call writefile([], 'X[b3].txt')
call writefile([], 'Xb4.txt')
call Rec('getcompletion("X\\ ", "file")')
call Rec('getcompletion("X\\\\", "file")')
call Rec('getcompletion("X[", "file")')
call Rec('sort(getcompletion("X", "file"))')
call Rec('sort(glob("X\\ b*", 0, 1))')
call Rec('sort(glob("X\\\\b*", 0, 1))')
call Rec('expand("X\\ b1.txt")')
call Rec('expand("X\\\\\\\\b2.txt")')
exe 'edit X\ b1.txt'
call Rec('bufname()')
exe 'edit X\\b2.txt'
call Rec('bufname()')
bwipe! X\ b1.txt
silent! bwipe!
call RecCmd("sign define XS text=>> texthl=Search linehl=x\\ y")
call RecCmd('sign list XS')
sign undefine XS
call Rec('matchstr("   \t  abc def", ''\S.*'')')
call Rec('trim("\t a \t")')
call Rec('split("  a  b\tc ")')
call Rec('"\t  x" =~ ''^\s*x''')
call RecCmd('runtime! Xnonexistent\ file.vim Xother.vim')
call Rec('fnamemodify("a\\ b", ":p:t")')

" vim_isblankline (:retab?, join and gq use it; :g//j over blank lines).
call setline(1, ['a', "  \t", '', "\t\r", 'b'])
silent! %join
call Rec('getline(1, "$")')

" rl_mirror_ascii: 'rightleft' number column is only drawn; record that the
" option round-trips without errors.
setlocal rightleft number
call Rec('[&rl, &nu]')
setlocal norightleft nonumber
