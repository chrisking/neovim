" charset: getdigits_int(strict) still asserts on a number outside int range
" (plan Q6, #28). ':sign place {id}' reads its id that way, so this session ends
" in SIGABRT in both builds after recording the in-range boundary.
" ('cinoptions' was the first route here; #34 made it reject such numbers.)
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
sign define x text=>
sign place 2147483647 line=1 name=x buffer=1
call Rec('sign_getplaced(1)[0].signs[0].id')
sign place 2147483648 line=1 name=x buffer=1
call Rec('"not reached"')
