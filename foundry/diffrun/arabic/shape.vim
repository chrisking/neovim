" arabic: shaping as drawn on screen (screenstring after :redraw) for every
" letter of the table between letters, LAM-ALEF ligatures, harakat, and the
" 'arabicshape' / 'termbidi' / 'rightleft' switches.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
set columns=80 lines=10 nowrap
let letters = range(0x0621, 0x063a) + range(0x0640, 0x0655) + [0x067e, 0x0686, 0x0698, 0x06a9, 0x06af, 0x06cc]
function! Screen() abort
  redraw!
  let cells = []
  for c in range(1, 30)
    call add(cells, join(map(str2list(screenstring(1, c)), 'printf("%x", v:val)'), '+'))
  endfor
  return join(cells, ' ')
endfunction
for opts in ['arabicshape notermbidi norightleft', 'arabicshape notermbidi rightleft',
      \ 'noarabicshape', 'arabicshape termbidi']
  execute 'set ' .. opts
  for l in letters
    " the letter alone, after BEH, before BEH, between BEH and between LAM
    let w = [[l], [0x628, l], [l, 0x628], [0x628, l, 0x628], [0x644, l, 0x644], [0x627, l]]
    call writefile([opts .. ' ' .. printf('%x', l) .. ': ' .. join(map(copy(w),
          \ {_, s -> execute('call setline(1, list2str(s))') .. Screen()}), ' | ')], $DIFFRUN_OUT, 'a')
  endfor
  for s in ["\u0644\u0627", "\u0628\u0644\u0627", "\u0644\u0622\u0628", "\u0644\u0623", "\u0644\u0625\u0644\u0627",
        \ "\u0628\u064e\u0628\u0651\u0628", "\u0633\u0644\u0627\u0645", "\u0645\u0631\u062d\u0628\u0627 \u0628\u0643\u0645",
        \ "\ufeff\u0628\u0628", "\u0644\u0627\u0644\u0627\u0644\u0627"]
    call setline(1, s)
    call writefile([opts .. ' ' .. string(s) .. ': ' .. Screen()], $DIFFRUN_OUT, 'a')
  endfor
endfor
