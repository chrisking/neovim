" os/users: user-name completion, ~user expansion, the current user.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
call Rec('getcompletion("~r", "file")')
call Rec('getcompletion("~", "file")->len() > 0')
call Rec('getcompletion("e ~r", "cmdline")')
call Rec('getcompletion("e ~", "cmdline")->len() > 2')
call Rec('getcompletion("e ~ro", "cmdline")')
call Rec('getcompletion("e ~nosuchuserxyz", "cmdline")')
call Rec('getcompletion("~nosuchuserxyz", "file")')
call Rec('expand("~root")')
call Rec('expand("~nosuchuserxyz/x")')
call Rec('expand("~" .. $USER) ==# expand("~")')
let $USER = 'nosuchuserxyz'
call Rec('getcompletion("e ~nosuch", "cmdline")')
call Rec('fnamemodify("~root/a", ":p")')
call Rec('"~ro"->getcompletion("file")')
