" os/env: getenv/setenv/unsetenv and environ(), env var names in expansion
" ($VAR, ${VAR}, unicode names, unterminated ${), ~ and ~user expansion,
" escaping, option values with several names, $VIM/$VIMRUNTIME fallbacks,
" home_replace through fnamemodify(':~'), $HOME changes, completion of env
" names, hostname() and getpid().
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
let g:cwd = getcwd()
let g:prefix = fnamemodify(v:progpath, ':h:h')
let g:src = fnamemodify(&helpfile, ':h:h:h')
function! Norm(s) abort
  let s = substitute(a:s, '\V' .. escape(g:prefix, '\'), '<PREFIX>', 'g')
  let s = substitute(s, '\V' .. escape(g:src, '\'), '<SRC>', 'g')
  return substitute(s, '\V' .. escape(g:cwd, '\'), '<CWD>', 'g')
endfunction
call mkdir('Xenv/home/sub', 'p')
let $HOME = g:cwd .. '/Xenv/home'
let $DIFF_A = 'alpha'
let $DIFF_EMPTY = ''
let $DIFF_SP = 'a b,c'
call setenv('DIFF_ÄÖ', 'umlaut')
call Rec('[getenv("DIFF_A"), getenv("DIFF_EMPTY"), getenv("DIFF_NONE"), exists("$DIFF_A"), exists("$DIFF_EMPTY"), exists("$DIFF_NONE")]')
call Rec('[has_key(environ(), "DIFF_A"), has_key(environ(), "DIFF_EMPTY"), environ()["DIFF_SP"]]')
call Rec('setenv("DIFF_B", "beta")')
call Rec('[$DIFF_B, getenv("DIFF_B")]')
call Rec('setenv("DIFF_B", v:null)')
call Rec('[$DIFF_B, getenv("DIFF_B"), exists("$DIFF_B")]')
unlet $DIFF_A
call Rec('[$DIFF_A, exists("$DIFF_A")]')
let $DIFF_A = 'alpha'
call Rec('Norm(expand("$DIFF_A/x"))')
call Rec('Norm(expand("${DIFF_A}x"))')
call Rec('Norm(expand("${DIFF_A"))')
call Rec('Norm(expand("$DIFF_A-b"))')
call Rec('Norm(expand("$DIFF_ÄÖ/x"))')
call Rec('Norm(expand("$DIFF_NONE/x"))')
call Rec('Norm(expand("$DIFF_EMPTY/x"))')
call Rec('Norm(expand("\\$DIFF_A"))')
call Rec('Norm(expand("~"))')
call Rec('Norm(expand("~/sub"))')
call Rec('Norm(expand("~root"))')
call Rec('Norm(expand("~root/x"))')
call Rec('Norm(expand("~nosuchuser_diff/x"))')
call Rec('Norm(expand("a~"))')
call Rec('Norm(expandcmd("e ~/sub $DIFF_SP"))')
call Rec('Norm(fnameescape(expand("$DIFF_SP")))')
set backupdir=~/a,~/b,$DIFF_A/c,x\ ~/d
call Rec('Norm(&backupdir)')
set path=$DIFF_SP,~
call Rec('Norm(&path)')
call Rec('Norm(fnamemodify(g:cwd .. "/Xenv/home/sub/f.txt", ":~"))')
call Rec('Norm(fnamemodify(g:cwd .. "/Xenv/home", ":~"))')
call Rec('Norm(fnamemodify(g:cwd .. "/Xenv/homeother/f", ":~"))')
call Rec('Norm(fnamemodify("/etc/passwd", ":~"))')
" A $HOME given as ~something goes through modify_fname(':p').
let $HOME = '~'
call Rec('Norm(fnamemodify(g:cwd .. "/~/x", ":~"))')
let $HOME = g:cwd .. '/Xenv/home/'
call Rec('Norm(expand("~/sub"))')
call Rec('Norm(fnamemodify(g:cwd .. "/Xenv/home/sub", ":~"))')
let $HOME = g:cwd .. '/Xenv/home'
" $VIM and $VIMRUNTIME derived again when unset.
unlet $VIMRUNTIME
unlet $VIM
call Rec('[Norm($VIMRUNTIME), Norm($VIM)]')
call Rec('[Norm(expand("$VIMRUNTIME/doc")), Norm(expand("$VIM"))]')
let $VIM = g:cwd .. '/Xenv'
unlet $VIMRUNTIME
call Rec('Norm($VIMRUNTIME)')
call mkdir('Xenv/runtime', 'p')
unlet $VIMRUNTIME
call Rec('Norm($VIMRUNTIME)')
" With a 'helpfile' that contains '$': the path next to the binary, then the
" compiled-in default.
let g:hf = &helpfile
set helpfile=$NOSUCH/doc/help.txt
unlet $VIM
unlet $VIMRUNTIME
call Rec('[Norm($VIMRUNTIME), Norm($VIM)]')
let &helpfile = g:hf
call Rec('getcompletion("DIFF_", "environment")')
call Rec('[hostname() == trim(system("uname -n")), getpid() > 0]')
call Rec('count(split($PATH, ":"), fnamemodify(v:progpath, ":h")) > 0')
call delete('Xenv', 'rf')
