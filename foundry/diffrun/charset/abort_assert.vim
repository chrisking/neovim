" charset: getdigits_int(strict) still asserts on a number outside int range
" (plan Q6, #28). 'cinoptions' parses its numbers that way, so this session
" ends in SIGABRT in both builds after recording the in-range boundary.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
for s:v in ['>2147483647', '>-2147483647', 'n-2147483647']
  let &l:cinoptions = s:v
  call Rec('&l:cinoptions')
endfor
" The sign is applied after the digits are read, so -2147483648 is out of range.
let &l:cinoptions = '>-2147483648'
call Rec('"not reached"')
