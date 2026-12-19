" keycodes: <> key notation both ways. "\<...>" string escapes and the
" Char-/t_xx/xKey/modifier forms (find_special_key, simplify_key,
" extract_modifiers, get_special_key_code), keytrans() and :map listings
" (get_special_key, unsimplify_key, find_special_key_in_table, the
" MAX_KEY_NAME_LEN cut), nvim_replace_termcodes() and mappings
" (replace_termcodes: <Leader>/<LocalLeader>, <SID>, <lt>, CTRL-V and
" backslash with 'cpo' B, K_SPECIAL bytes, the 128-byte mapset() limit),
" vim._core.keyparse (mod_mask_table from C), registers and feedkeys
" (vim_strsave_escape_ks/vim_unescape_ks), and mouse codes.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'

" Bytes of a string, as hex (K_SPECIAL sequences are not valid UTF-8).
function! Hex(s) abort
  return join(map(range(len(a:s)), {_, i -> printf('%02x', char2nr(a:s[i], 1) % 256)}), ' ')
endfunction
function! RecHex(expr) abort
  try
    let l:s = Hex(eval(a:expr))
  catch
    let l:s = 'ERROR ' .. v:exception
  endtry
  call writefile([a:expr .. ' => ' .. l:s], $DIFFRUN_OUT, 'a')
endfunction

" --- "\<...>" escapes (FSK_IN_STRING | FSK_SIMPLIFY)
for s:k in ['CR', 'cr', 'Esc', 'lt', 'Bar', 'Bslash', 'Space', 'Tab', 'NL', 'LF', 'Nul',
      \ 'BS', 'Del', 'kDel', 'Insert', 'Home', 'xHome', 'zHome', 'End', 'xEnd', 'zEnd',
      \ 'Up', 'xUp', 'Down', 'xDown', 'Left', 'xLeft', 'Right', 'xRight', 'F1', 'xF1', 'F12',
      \ 'F37', 'F38', 'k0', 'k9', 'kPlus', 'kEnter', 'kPoint', 'PageUp', 'Help', 'Undo',
      \ 'LeftMouse', 'LeftMouseNM', 'LeftDrag', 'LeftRelease', 'MiddleMouse', 'RightDrag',
      \ 'X1Mouse', 'X2Release', 'MouseMove', 'ScrollWheelUp', 'ScrollWheelRight', 'Ignore',
      \ 'Nop', 'Plug', 'SNR', 'Cmd', 'Paste', 'PasteStart', 'FocusGained', 'Drop',
      \ 'S-Up', 'S-Down', 'S-Left', 'C-Left', 'C-Right', 'C-Home', 'C-End', 'S-Home',
      \ 'S-End', 'S-F1', 'S-xF1', 'S-F10', 'S-F37', 'S-Tab', 'C-Tab', 'S-Insert', 'S-Del',
      \ 'S-Help', 'S-Undo', 'C-S-Up', 'M-Up', 'D-Up', 'T-Up', 'A-Up', 'M-C-S-T-D-Up',
      \ 'a', 'S-a', 'S-A', 'C-a', 'C-A', 'c-a', 'C-S-a', 'A-S-a', 'M-a', 'M-S-a', 'M-C-a',
      \ 'C-@', 'C-[', 'C-]', 'C-^', 'C-_', 'C-?', 'C-H', 'C-h', 'C-i', 'C-m', 'C-1',
      \ 'C-é', 'M-é', 'S-é', 'C-€', 'C--', 'C->', 'C-<', 'M-"', 'C-\"', 'M-\"', 'C-\',
      \ '*C-H', '*C-a', '*Esc', '*S-Up', 'Char-65', 'Char-0x41', 'Char-0101', 'Char-0b1000001',
      \ 'Char-0o101', 'Char-233', 'Char-0x20ac', 'char-65', 'CHAR-65', 'C-Char-65',
      \ 'M-Char-0x80', 'Char-x', 'Char-', 'Char-0', 'Char-4294967361', 'C-char-z',
      \ 'char-z', 'C-char-0', 't_k1', 't_kb', 't_xy', 't_--', 't_>>', 't_k', 'C-t_k1',
      \ '2-LeftMouse', '3-LeftMouse', '4-LeftMouse', 'M-C-S-T-D-4-ScrollWheelRight',
      \ 'M-C-S-T-D-A-4-ScrollWheelRight', 'Q-a', 'C-Q-a', 'C-', 'C-a-', '-', 'C', 'Foo',
      \ 'Leader', 'LocalLeader', 'SID', '', 'C-ab', 'C-é>', 'C-xx']
  call RecHex('"\<' .. s:k .. '>"')
endfor
call RecHex('"\<C-\">x"')
call RecHex('"\<M-\""')
call RecHex('"<C-a>"')

" --- keytrans(): codes back to names (get_special_key)
call Rec('keytrans("\<C-S-F1>\<M-x>\<lt>x\<C-a>\<ScrollWheelUp>\<t_xy>é\<Char-0x80>")')
for s:i in range(0, 300) + [0x7ff, 0x800, 0xfeff, 0x10ffff, 0x1f600]
  call Rec('keytrans(nr2char(' .. s:i .. '))')
endfor
for s:k in ['Up', 'S-Up', 'C-Left', 'C-S-Right', 'S-Tab', 'C-Tab', 'M-Tab', 'S-F1',
      \ 'S-xF1', 'xF1', 'xHome', 'zEnd', 'S-F37', 'C-End', 'C-S-End', 'kDel', 'Del', 'BS',
      \ 'Nul', 'Space', 'C-Space', 'M-Space', 'Bslash', 'Bar', 'lt', 'C-lt', 'M-lt', 'CR',
      \ 'C-CR', 'S-CR', 'NL', 'Esc', 'M-Esc', 'C-@', 'M-a', 'M-A', 'M-S-a', 'C-S-a', 'D-a',
      \ 'T-a', 'A-a', 'D-é', 'M-€', 'M-😀', 'C-é', '2-LeftMouse', '3-RightDrag',
      \ '4-MiddleRelease', 'M-C-S-T-D-4-ScrollWheelRight', 'M-C-S-T-D-4-LeftMouse',
      \ 'M-C-S-T-D-4-x', 'M-C-S-T-D-4-t_xy', 'M-C-S-T-D-4-é', 'M-C-S-T-D-4-PageDown',
      \ 'M-C-S-T-D-4-ScrollWheelLeft', 'M-C-S-T-D-ScrollWheelRight', 't_k1', 't_@7', 't_kb',
      \ 'Plug', 'SNR', 'Cmd', 'Ignore', 'MouseMove', 'Paste', 'k0', 'kPlus', 'F38',
      \ 'Char-0x80', 'Char-0xfe', 'C-Char-0x80', 'M-Char-1', 'M-Char-127', 'M-Char-31']
  call Rec('keytrans("\<' .. s:k .. '>")')
endfor
call Rec('keytrans("\x80\xfd\x80")')
call Rec('keytrans("\x80\xfc\x04a")')
call Rec('keytrans("\x80\xf2a")')
call Rec('keytrans("\x80\xf2\x80")')
call Rec('keytrans("\x80")')
call Rec('keytrans("\x80\xfe")')
call Rec('keytrans("\xc0\x80")')
call Rec('keytrans("\xff\xfe")')

" --- vim._core.keyparse (reads mod_mask_table from C, and keychord data)
for s:k in ['<C-S-a>', '<M-x>', '<lt>', '<C-A>', '<S-Up>', '<C-@>', 'é', '<M-é>', '<t_xy>',
      \ '<2-LeftMouse>', '<D-T-M-C-S-F1>', 'abc', '<C-x><C-o>', '<Char-1>', '<Tab>', '<S-Tab>']
  call Rec('luaeval("vim.inspect(vim._core.keyparse(vim.keycode(_A)))", "' .. s:k .. '")')
endfor

" --- nvim_replace_termcodes(str, from_part, do_lt, special)
function! RT(s, ...) abort
  let l:a = a:0 ? a:1 : [v:true, v:true, v:true]
  return Hex(nvim_replace_termcodes(a:s, l:a[0], l:a[1], l:a[2]))
endfunction
for s:s in ['<CR>', 'x<Esc>', '<lt>', '<lt>x', 'a<lt>', '<Leader>x', '<LocalLeader>y',
      \ '<leader>', '<LEADER>x', '<Leader', '<LocalLeader', '<LocalLeader>', 'x<Leader>',
      \ '<SID>', '<SID>F', '<sid>F', 'a\', 'a\b', "a\<C-v>", "a\<C-v>b", "\<C-v>\<C-v>",
      \ "a\x80b", "\x80", "\x80\xfd\x80", 'é€😀', "e\u0301", '<C-H>', '<C-S-H>', '<*C-H>',
      \ '<BS><Del><kDel>', '<Char-65>', '<Char-x>', '<C-char-z>', '<t_k1>', '<Cmd>', '<Plug>x',
      \ '<', '<>', '<<>', '<C-', 'abc', '', '<Nul>', '<C-@>', '<M-a>', '<A-S-a>',
      \ '<C-Q-a>', '<S-é>', '<Space><Bar><Bslash>', '\<CR>', "\<C-v><CR>"]
  for s:a in [[v:true, v:true, v:true], [v:false, v:true, v:true], [v:true, v:false, v:true],
        \ [v:true, v:true, v:false], [v:false, v:false, v:false]]
    call Rec('RT(' .. string(s:s) .. ', ' .. string(s:a) .. ')')
  endfor
endfor
let g:mapleader = ','
let g:maplocalleader = 'ab'
call Rec('RT("<Leader>x<LocalLeader>y")')
let g:mapleader = ''
let g:maplocalleader = repeat('x', 48)
call Rec('RT("<Leader>x<LocalLeader>y")')
let g:maplocalleader = repeat('x', 49)
call Rec('RT("<LocalLeader>y")')
let g:mapleader = "\<C-v>é\x80"
call Rec('RT("<Leader>")')
let g:mapleader = 42
call Rec('RT("<Leader>")')
let g:mapleader = [1]
call Rec('RT("<Leader>")')
unlet g:mapleader g:maplocalleader
set cpo+=B
call Rec('RT("a\\b\\<CR>")')
call Rec('RT("a\\")')
set cpo-=B
call Rec('RT("a\\b\\<CR>")')

" --- mappings (replace_termcodes with a 128-byte buffer, <SID>, listing)
let g:mapleader = '_'
nnoremap <Leader>a <Cmd>let g:x = 1<CR>
nnoremap <SID>b <SID>c
nnoremap <C-S-F1><M-é><t_xy> <Nop>
nnoremap <Char-0x80>x \x
inoremap <expr> <S-Tab> "\<C-p>"
nnoremap <M-C-S-T-D-4-ScrollWheelRight> <LeftMouse>
call RecCmd('nmap')
call RecCmd('imap')
call Rec('maparg("_a", "n")')
call Rec('maparg("<C-S-F1><M-é><t_xy>", "n")')
call Rec('maparg("<Char-0x80>x", "n", 0, 1).lhsraw')
call Rec('Hex(maparg("<Char-0x80>x", "n", 0, 1).lhsraw)')
call Rec('Hex(maparg("<Char-0x80>x", "n", 0, 1).lhsrawalt)')
call Rec('mapcheck("<C-S-F1>", "n")')
unlet g:mapleader
" mapset() unmaps the old lhs through a 128-byte buffer (dlen + 64 > 128
" fails, and the old mapping stays next to the new one).
function! MapsetTry(lhs) abort
  try
    execute 'nnoremap' a:lhs 'old'
    let l:d = maparg(a:lhs, 'n', 0, 1)
    let l:d.rhs = 'new'
    call mapset(l:d)
    let l:r = maparg(a:lhs, 'n') .. ' | ' .. len(maplist()->filter({_, m -> m.lhsraw ==# l:d.lhsraw}))
  catch
    let l:r = 'ERROR ' .. v:exception
  endtry
  execute 'silent! nunmap' a:lhs
  execute 'silent! nunmap' a:lhs
  return l:r
endfunction
for s:n in [10, 11, 12, 13, 14, 20]
  call writefile(['mapset ' .. s:n .. ' x <F1> => ' .. MapsetTry(repeat('<F1>', s:n))], $DIFFRUN_OUT, 'a')
endfor
for s:n in [20, 21, 22, 23, 30]
  call writefile(['mapset ' .. s:n .. ' x é => ' .. MapsetTry(repeat('é', s:n))], $DIFFRUN_OUT, 'a')
endfor
" A "lhs" longer than the mapping: the unmap translation hits the limit.
function! MapsetLongLhs(lhs) abort
  try
    nnoremap q old
    let l:d = maparg('q', 'n', 0, 1)
    let l:d.lhs = a:lhs
    let l:d.rhs = 'new'
    call mapset(l:d)
    let l:r = maparg('q', 'n') .. ' | ' .. len(maplist()->filter({_, m -> m.lhsraw ==# 'q'}))
  catch
    let l:r = 'ERROR ' .. v:exception
  endtry
  silent! nunmap q
  silent! nunmap q
  return l:r
endfunction
" From 66 bytes on, replace_termcodes() returns NULL and f_mapset() goes on
" with an unset lhs: both the C reference and the port segfault (a mapping.c
" bug), so the session stops at the last length that works.
for s:n in [1, 50, 63, 64, 65]
  call writefile(['mapset long lhs ' .. s:n .. ' => ' .. MapsetLongLhs('q' .. repeat('z', s:n - 1))], $DIFFRUN_OUT, 'a')
endfor
for s:n in [15, 20]
  call writefile(['mapset long lhs ' .. s:n .. ' x <F1> => ' .. MapsetLongLhs('q' .. repeat('<F1>', s:n))], $DIFFRUN_OUT, 'a')
endfor
call RecCmd('map <C-char-z> x')
call RecCmd('map <Char-'' x')
call RecCmd('nnoremap <special> <lt>F2> y')
call RecCmd('nmap <lt>F2>')
mapclear

" --- feedkeys, registers, :normal (vim_strsave_escape_ks / vim_unescape_ks)
new
call setline(1, 'abc')
call feedkeys("qaA\x80\<C-v>\x80é\<Esc>q", 'xt')
call Rec('Hex(getreg("a"))')
call Rec('Hex(getline(1))')
call feedkeys('@a', 'xt')
call Rec('Hex(getline(1))')
call setreg('b', "A\x80\xfd\x80Z\<Esc>")
call Rec('Hex(getreg("b"))')
call feedkeys('@b', 'xt')
call Rec('Hex(getline(1))')
execute "normal! A\x80!\<Esc>"
call Rec('Hex(getline(1))')
call nvim_feedkeys("A\x80\xfe\x58\<Esc>", 'xt', v:false)
call Rec('Hex(getline(1))')
call nvim_feedkeys(nvim_replace_termcodes("A<Char-0x80><lt><Esc>", v:true, v:true, v:true), 'xt', v:false)
call Rec('Hex(getline(1))')
inoremap <expr> ;; "\x80\<C-r>=1+1\<CR>"
call feedkeys("A;;\<Esc>", 'xt')
call Rec('Hex(getline(1))')
iunmap ;;
call Rec('Hex(keytrans(getreg("a")))')
bwipe!

" --- mouse codes (get_mouse_button) without a UI
new
call setline(1, ['one', 'two', 'three'])
set mouse=a
for s:k in ['LeftMouse', 'LeftDrag', 'LeftRelease', 'MiddleMouse', 'RightMouse',
      \ 'RightRelease', 'X1Mouse', 'X2Drag', 'MouseMove', '2-LeftMouse']
  try
    call feedkeys("\<" .. s:k .. ">", 'xt')
    let s:r = string(getcurpos())
  catch
    let s:r = 'ERROR ' .. v:exception
  endtry
  call writefile(['mouse ' .. s:k .. ' => ' .. s:r .. ' ' .. mode()], $DIFFRUN_OUT, 'a')
endfor
set mouse&
bwipe!
