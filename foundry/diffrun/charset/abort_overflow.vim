" charset: getdigits(strict) calls abort() when strtoimax() overflows. A
" 'cinoptions' number past INTMAX_MAX gets there, so this session ends in
" SIGABRT in both builds (before the int range assert of getdigits_int).
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
let &l:cinoptions = '>5'
call Rec('&l:cinoptions')
let &l:cinoptions = '>99999999999999999999'
call Rec('"not reached"')
