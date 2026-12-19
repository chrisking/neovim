" charset: getdigits(strict) calls abort() when strtoimax() overflows. A
" ':sign place' id past INTMAX_MAX gets there, so this session ends in SIGABRT
" in both builds (before the int range assert of getdigits_int).
" ('cinoptions' was the first route here; #34 made it reject such numbers.)
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
sign define x text=>
sign place 5 line=1 name=x buffer=1
call Rec('sign_getplaced(1)[0].signs[0].id')
sign place 99999999999999999999 line=1 name=x buffer=1
call Rec('"not reached"')
