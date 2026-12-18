" os/lang: :language (query, set, abbreviations, errors), v:lang and
" friends, $LANG/$LC_MESSAGES side effects, and locale completion.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
function! Try(cmd) abort
  try
    return execute(a:cmd)
  catch
    return v:exception
  endtry
endfunction
call Rec('[v:lang, v:ctype, v:lc_time, v:collate]')
for g:c in ['language', 'language messages', 'language ctype', 'language time',
      \ 'language collate', 'lang mes', 'lang col', 'lang me', 'lang ct']
  call Rec('Try(g:c)')
endfor
call Rec('Try("language C")')
call Rec('[v:lang, v:ctype, v:lc_time, v:collate, $LANG, $LC_MESSAGES, $LC_ALL, $LANGUAGE]')
call Rec('Try("language time C.UTF-8")')
call Rec('Try("language messages C.UTF-8")')
call Rec('[v:lang, v:lc_time, $LC_MESSAGES, &helplang]')
call Rec('Try("language ctype C")')
call Rec('Try("language collate C")')
call Rec('Try("language xx_NOPE.UTF-8")')
call Rec('Try("language messages xx_NOPE")')
call Rec('Try("language ctype xx_NOPE")')
call Rec('Try("language")')
call Rec('getcompletion(''language '', ''cmdline'')[:3]')
call Rec('getcompletion(''language '', ''cmdline'')[4:] == getcompletion('''', ''locale'')')
call Rec('index(getcompletion('''', ''locale''), ''C'') >= 0 || index(getcompletion('''', ''locale''), ''C.utf8'') >= 0')
call Rec('getcompletion(''language co'', ''cmdline'')')
