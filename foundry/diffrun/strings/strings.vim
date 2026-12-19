" strings: the string helpers and eval functions of strings.c through
" Vimscript: escape() and fnameescape() (vim_strsave_escaped*), shellescape()
" and :S with sh/csh/fish 'shell' (count and copy loops), system() argument
" unquoting (vim_strnsave_unquoted), toupper()/tolower() (strcase_save),
" case-insensitive comparisons, :syn case ignore (vim_strsave_up), sort order
" of file names (sort_strings), reverse() of a String and ?pattern with
" 'rightleft' (reverse_text), :make with $* in 'makeprg' (strrep), trailing
" spaces of Ex arguments (del_trailing_spaces), the character-class table of
" regexp (cmp_keyvalue_value_n via bsearch), and the 23 f_* functions with
" their edge cases (UTF-16, composing characters, illegal bytes, negative and
" huge indexes, bad bools, E474/E1023/E475).
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
set nomore

let s:words = ['', 'a', 'abc', 'é', 'a̐b', 'e᷄u', '😀x😀', '界界x', "a\tb", "\x80\xff", "ab\xc0\x80c",
      \ 'ǅǆǄ', 'ßẞ', 'İıIi', 'KELVIN:K', 'Ⅻⅻ', 'ﬀ', 'ΣσςΣ', "x\u0301\u0302\u0303y", 'a😀̐b']

" ---- escape(), fnameescape() ----
for s:w in s:words + ['a\b', 'a"b', "a'b", 'a b', 'x%y#z', '\\\\']
  call Rec('escape(' .. string(s:w) .. ', "\\\\ab\"é")')
  call Rec('escape(' .. string(s:w) .. ', "Ã€😀")')
  call Rec('fnameescape(' .. string(s:w) .. ')')
endfor
call Rec("escape('é', 'Ã')")
call Rec("escape('', '')")
call Rec("escape('abc', '')")

" ---- shellescape() and :S with several shells ----
let s:sh_inputs = ["a'b", "a\nb", 'a!b', 'a\b', '%', '#', '<cfile>', '<cword>x', '<sfile>',
      \ '<SID>', '<abuf>', 'x%y#z!', "it's\n%!", 'é😀', '', "\n\n", '!!!', '<', '<<cfile>',
      \ '\\\\', "a\x80b", '#<1', '%:p']
for s:shell in ['sh', '/bin/csh', 'tcsh', 'fish', '/usr/bin/fish', 'bash']
  let &shell = s:shell
  for s:w in s:sh_inputs
    call Rec('[&shell, shellescape(' .. string(s:w) .. '), shellescape(' .. string(s:w) .. ', 1)]')
    call Rec('fnamemodify(' .. string(s:w) .. ', ":S")')
  endfor
endfor
set shell&

" ---- system() argument unquoting (vim_strnsave_unquoted in shell_build_argv) ----
for s:sh in ['sh', '"sh"', '"/bin/sh"', '"s"h', '"/bin/"sh', 'sh "-e"', '"sh" "-e"']
  let &shell = s:sh
  call Rec('[&shell, system("echo ok"), v:shell_error]')
endfor
set shell&

" ---- toupper(), tolower() ----
for s:w in s:words
  call Rec('[toupper(' .. string(s:w) .. '), tolower(' .. string(s:w) .. ')]')
endfor
call Rec('toupper(repeat("ɐ", 50))')
call Rec('tolower(repeat("Ⱥ", 50))')
call Rec('toupper("ı" .. repeat("a", 3))')
call Rec('tolower("ẞ" .. repeat("K", 3))')

" ---- case-insensitive comparison, :syn case ignore ----
call Rec('"ABC" ==? "abc"')
call Rec('"ÄBC" ==? "äbc"')
call Rec('"abc" <? "ABD"')
new
call setline(1, ['Foo foo FOO fOo bar', 'éCLAIR éclair'])
syn case ignore
syn keyword Foo foo éclair
call Rec('map(range(1, 20), "synIDattr(synID(1, v:val, 1), \"name\")")')
call Rec('map(range(1, 16), "synIDattr(synID(2, v:val, 1), \"name\")")')
syn clear
bwipe!

" ---- sort_strings (file name expansion) ----
for s:f in ['b', 'B', 'a', 'A', '_', 'é', 'Z', 'a1', 'a10', 'a2', '.x']
  call writefile([], 'sortdir_' .. s:f)
endfor
call Rec('glob("sortdir_*", 0, 1)')
call Rec('getcompletion("sortdir_", "file")')
call Rec('expand("sortdir_*")')

" ---- reverse() of a String, ?pattern with 'rightleft' ----
for s:w in s:words
  call Rec('reverse(' .. string(s:w) .. ')')
endfor
new
call setline(1, ['abc éé😀 abc', 'xyz'])
setlocal rightleft
normal! G$
call Rec('[search("cb", "bW"), col(".")]')
setlocal norightleft
bwipe!

" ---- :make with $* (strrep), trailing spaces of Ex arguments ----
let &makeprg = 'echo [$*] [$*] $'
try
  silent make foo   bar
  call Rec('map(getqflist(), "v:val.text")')
catch
  call Rec('v:exception')
endtry
let &makeprg = 'echo none'
try
  silent make xyz
  call Rec('map(getqflist(), "v:val.text")')
catch
  call Rec('v:exception')
endtry
set makeprg&
call Rec('execute("echo \"x\"   ")')
call Rec('execute("let g:tr = 1   ")')
command! -nargs=* Args let g:args = <q-args>
Args a b\   
call Rec('g:args')
execute "Args c\<C-V>  "
call Rec('g:args')
Args   d   
call Rec('g:args')

" ---- regexp character classes (bsearch over keyvalue_T) ----
for s:c in ['alnum', 'alpha', 'blank', 'cntrl', 'digit', 'graph', 'lower', 'print', 'punct',
      \ 'space', 'upper', 'xdigit', 'return', 'tab', 'escape', 'backspace', 'ident', 'keyword',
      \ 'fname', 'alnu', 'alphaa', 'ALPHA', 'foo']
  call Rec('match("a1 Bx\t?", "[[:' .. s:c .. ':]]")')
endfor

" ---- byteidx(), byteidxcomp(), charidx(), utf16idx() ----
let s:idxwords = ['', 'abc', 'a̐b', '😀x😀', 'é', "\x80\xff", 'e᷄u😀', 'a😀̐b😀']
for s:w in s:idxwords
  for s:i in [-1, 0, 1, 2, 3, 4, 5, 6, 7, 9, 100]
    call Rec(printf('[byteidx(%s, %d), byteidx(%s, %d, 1), byteidxcomp(%s, %d), byteidxcomp(%s, %d, v:true)]',
          \ string(s:w), s:i, string(s:w), s:i, string(s:w), s:i, string(s:w), s:i))
    call Rec(printf('[charidx(%s, %d), charidx(%s, %d, 1), charidx(%s, %d, 0, 1), charidx(%s, %d, 1, 1)]',
          \ string(s:w), s:i, string(s:w), s:i, string(s:w), s:i, string(s:w), s:i))
    call Rec(printf('[utf16idx(%s, %d), utf16idx(%s, %d, 1), utf16idx(%s, %d, 0, 1), utf16idx(%s, %d, 1, 1)]',
          \ string(s:w), s:i, string(s:w), s:i, string(s:w), s:i, string(s:w), s:i))
  endfor
endfor
for s:e in ['byteidx("abc", 1, 2)', 'byteidx("abc", 1, -1)', 'byteidx("abc", 1, [])',
      \ 'byteidx([], 1)', 'byteidx("abc", [])', 'byteidxcomp("abc", 1, "x")',
      \ 'charidx(1, 1)', 'charidx("a", "b")', 'charidx("a", 0, 2)', 'charidx("a", 0, 0, 2)',
      \ 'charidx(v:null, 0)', 'utf16idx(1, 0)', 'utf16idx("a", [])', 'utf16idx("a", 0, 3)',
      \ 'utf16idx("a", 0, 0, -1)', 'charidx("abc", 1, v:true, v:false)',
      \ 'byteidx("abc", 9223372036854775807)', 'charidx("abc", 9223372036854775807)',
      \ 'utf16idx("abc", 9223372036854775807)', 'utf16idx("😀", 9223372036854775807, 0, 1)']
  call Rec(s:e)
endfor

" ---- strchars(), strcharlen(), strutf16len(), strwidth(), strdisplaywidth(), strlen() ----
for s:w in s:words + ["\t\tx", "a\tb\tc"]
  call Rec(printf('[strchars(%s), strchars(%s, 1), strcharlen(%s), strutf16len(%s), strutf16len(%s, 1), strwidth(%s), strdisplaywidth(%s), strdisplaywidth(%s, 3), strlen(%s)]',
        \ string(s:w), string(s:w), string(s:w), string(s:w), string(s:w), string(s:w), string(s:w), string(s:w), string(s:w)))
endfor
for s:e in ['strchars("a", 2)', 'strchars("a", -1)', 'strchars("a", [])', 'strchars([])',
      \ 'strutf16len(1)', 'strutf16len("a", 2)', 'strwidth(123)', 'strlen(12345)', 'strlen(1.5)',
      \ 'strdisplaywidth("\tx", 2147483647)', 'strdisplaywidth("\tx", -5)', 'strcharlen(v:null)',
      \ 'strlen([])', 'strdisplaywidth("x", "y")']
  call Rec(s:e)
endfor
set ambiwidth=double
call Rec('[strwidth("¡ü™"), strdisplaywidth("¡ü™")]')
set ambiwidth&
call setcellwidths([[0x2103, 0x2103, 2]])
call Rec('[strwidth("℃x"), strdisplaywidth("℃x")]')
call setcellwidths([])

" ---- strpart(), strcharpart(), strgetchar() ----
let s:partwords = ['abcdef', 'a̐b😀cé', '😀😀', '', "\x80\xffab"]
for s:w in s:partwords
  for [s:a, s:b] in [[0, 2], [1, 3], [-1, 3], [-3, 2], [2, -1], [5, 9], [100, 1], [-100, 200],
        \ [9223372036854775807, 1], [-9223372036854775807, 9223372036854775807], [2, 0]]
    call Rec(printf('[strpart(%s, %d), strpart(%s, %d, %d), strpart(%s, %d, %d, 1)]',
          \ string(s:w), s:a, string(s:w), s:a, s:b, string(s:w), s:a, s:b))
    call Rec(printf('[strcharpart(%s, %d), strcharpart(%s, %d, %d), strcharpart(%s, %d, %d, 1)]',
          \ string(s:w), s:a, string(s:w), s:a, s:b, string(s:w), s:a, s:b))
    call Rec(printf('strgetchar(%s, %d)', string(s:w), s:a))
  endfor
endfor
for s:e in ['strpart("abc", [])', 'strpart("abc", 1, [])', 'strcharpart("abc", [])',
      \ 'strcharpart("abc", 1, 1, 2)', 'strcharpart("abc", 1, 1, -1)', 'strcharpart("abc", 1, 1, [])',
      \ 'strgetchar([], 0)', 'strgetchar("a", [])', 'strcharpart("abc", 2147483648, 1)',
      \ 'strcharpart("abc", -2147483649, 2147483650)', 'strcharpart("abc", 1, 4294967297)']
  call Rec(s:e)
endfor

" ---- stridx(), strridx() ----
for [s:h, s:n] in [['abcabc', 'bc'], ['abcabc', ''], ['', ''], ['', 'a'], ['aaaa', 'aa'],
      \ ['é😀é😀', '😀'], [12345, 34], ['abc', 'd']]
  for s:i in [-1, 0, 1, 3, 4, 6, 100, 9223372036854775807]
    call Rec(printf('[stridx(%s, %s), stridx(%s, %s, %d), strridx(%s, %s), strridx(%s, %s, %d)]',
          \ string(s:h), string(s:n), string(s:h), string(s:n), s:i, string(s:h), string(s:n),
          \ string(s:h), string(s:n), s:i))
  endfor
endfor
for s:e in ['stridx([], "a")', 'stridx("a", [])', 'stridx("a", "a", [])', 'strridx([], "a")',
      \ 'strridx("a", {})', 'strridx("abc", "c", [])']
  call Rec(s:e)
endfor

" ---- str2list(), str2nr(), string(), strtrans() ----
for s:w in s:words
  call Rec('str2list(' .. string(s:w) .. ')')
  call Rec('strtrans(' .. string(s:w) .. ')')
endfor
for s:w in ['123', ' -12', '- 12', '+ 7', '0x1F', '0X1f', '0b101', '0B12', '017', '0o17', '0O8',
      \ '1''000''000', "1'2", '9223372036854775808', '-9223372036854775808', '-9223372036854775809',
      \ '', '-', 'abc', '0x', '0b', '1e3', '  42xyz', "\t\n 5"]
  for s:b in [2, 8, 10, 16]
    call Rec(printf('[str2nr(%s), str2nr(%s, %d), str2nr(%s, %d, 1)]', string(s:w), string(s:w), s:b,
          \ string(s:w), s:b))
  endfor
endfor
for s:e in ['str2nr("123", 3)', 'str2nr("123", 0)', 'str2nr("123", -16)', 'str2nr("1", 16, [])',
      \ 'str2nr([])', 'str2nr("1", [])', 'str2nr(1.5)', 'str2nr("12", 4294967306)']
  call Rec(s:e)
endfor
for s:e in ['string(1)', 'string(-1.5)', 'string("a''b")', 'string([1, [2, "x"]])',
      \ 'string({"a": 1, "b": [2]})', 'string(v:null)', 'string(v:true)', 'string(function("tr"))',
      \ 'string(0z0102)', 'string(1.0e300)', 'string(1/0.0)', 'string(-1/0.0)', 'string(0/0.0)',
      \ 'string("\x80é")']
  call Rec(s:e)
endfor
let s:l = [1]
call add(s:l, s:l)
call Rec('string(s:l)')

" ---- tr() ----
for [s:a, s:b, s:c] in [['hello', 'el', 'ip'], ['hello', 'lo', 'LO'], ['héllo😀', 'é😀', 'e!'],
      \ ['abc', 'abc', 'ab'], ['abc', 'ab', 'abc'], ['abc', 'xy', 'z'], ['abc', '', ''],
      \ ['', 'a', 'b'], ['a̐ba̐', 'a̐', 'x'], ['aaa', 'aa', 'xy'], ['xyz', 'abc', 'ABC'],
      \ ['xaz', 'abc', 'AB'], ['axz', 'abc', 'AB'], [12321, 12, 'ab']]
  call Rec(printf('tr(%s, %s, %s)', string(s:a), string(s:b), string(s:c)))
endfor
for s:e in ['tr("a", [], "b")', 'tr("a", "a", [])', 'tr([], "a", "b")']
  call Rec(s:e)
endfor

" ---- trim() ----
for s:w in ["  abc  ", "\t\n x \u00a0", "\u00a0\u00a0", '', '   ', "xx😀abc😀xx", "\x01a\x01",
      \ "é é", 'abcba', "a̐ba̐"]
  call Rec('trim(' .. string(s:w) .. ')')
  for s:m in ['', 'a', 'ab', 'x😀', ' ', "a̐", 'é']
    for s:d in [0, 1, 2]
      call Rec(printf('trim(%s, %s, %d)', string(s:w), string(s:m), s:d))
    endfor
  endfor
endfor
for s:e in ['trim("x", "y", 3)', 'trim("x", "y", -1)', 'trim("x", "y", [])', 'trim("x", 1)',
      \ 'trim("x", [])', 'trim([])', 'trim("x ", v:null)', 'trim(" x ", "", 1)', 'trim(12, 1)',
      \ 'trim(" x ", " ", "2")']
  call Rec(s:e)
endfor

" ---- printf() errors and quirks from the triage (the fuzz has the rest) ----
for s:e in ["printf('%1$.*2000000$d', 1, 2)", "printf('%1$*2$d', 1, 2000000)",
      \ "printf('%*d9', 2000000, 1)", "strlen(printf('%.100e', 1.0e300))",
      \ "strlen(printf('%.100f', 1.0e300))", "printf('%.340f', 0.5)", "printf('%5.2S|', 'é😀x')",
      \ "printf('%s', v:_null_string)", "printf('%d %s', 1)", "printf('%d', 1, 2)",
      \ "printf('%1$d %2$d', 1)", "printf('%2$d %1$s', 1, 2)", "printf('%1$d', 1, 2)",
      \ "printf('%p', 0)", "printf('%p', 4096)", "printf('%5p|%-5p|', 0, 0)",
      \ "printf('%c', 'x')", "printf('%d', 1.5)", "printf('%f', [])", "printf('%s', function('tr'))",
      \ "printf('%5S|%-5S|', '界', '界')", "printf('%.0S|', '界')"]
  call Rec(s:e)
endfor
