" message: message output and capture (msg, msg_keep, msg_attr_keep, msg_multiline,
" msg_outtrans*, msg_puts*, msg_putchar), errors (emsg, emsg_multiline, semsg,
" iemsg path not reachable, get_emsg_source/get_emsg_lnum, emsg_silent, :try),
" execute() and :redir capture (redir_write, redirecting, verbose_open with
" 'verbosefile'), the message history (msg_hist_add, :messages with count and
" clear, 'msghistory', 'messagesopt' validation), :filter (message_filtered),
" str2special/str2special_save via keytrans() and :map listings, msg_prt_line via
" :list with 'listchars', msg_make (":make coffee"), trunc_string via msg_strtrunc
" ("shortmess" T with :echomsg is not reachable headless; unit tests cover it),
" and the verbose messages (verbose_enter/leave, smsg in :verbose).
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'

function! Out(s) abort
  call writefile([a:s], $DIFFRUN_OUT, 'a')
endfunction
" Record an execute() capture with newlines shown as \n and the temp dir hidden.
function! Cap(cmd) abort
  try
    let l:s = execute(a:cmd)
  catch
    let l:s = 'ERROR ' .. v:exception
  endtry
  let l:s = substitute(a:cmd .. ' => ' .. l:s, '\V' .. escape(s:dir, '\'), 'DIR', 'g')
  call Out(strtrans(substitute(l:s, '\n', '\\n', 'g')))
endfunction

" Like Cap(), but outside :try, so errors are shown (and captured) as messages
" with their "Error detected while processing" and "line N:" context.
function! CapE(cmd)
  let l:s = execute(a:cmd)
  let l:s = substitute(a:cmd .. ' => ' .. l:s, '\V' .. escape(s:dir, '\'), 'DIR', 'g')
  call Out(strtrans(substitute(l:s, '\n', '\\n', 'g')))
endfunction

let s:dir = fnamemodify(tempname(), ':h')

" --- :echo, :echon, :echomsg, :echoerr through execute()
call Cap('echo "plain"')
call Cap('echo "a" "b" 1 [1, 2] {"k": "v"}')
call Cap('echon "x" "y"')
call Cap('echo "ctrl\x01\x1f\x7f bytes \x80\xff end"')
call Cap('echo "multi\nline\nstring"')
call Cap('echo "tab\there"')
call Cap('echo "wide 日本語 é ̀ combining a' .. nr2char(0x301) .. '"')
call Cap('echomsg "kept" 42')
call Cap('echomsg "ctrl\x02 msg"')
call Cap('echoerr "an error"')
call Cap('echohl ErrorMsg | echo "hl" | echohl None')
call Cap('echo repeat("long ", 60)')
call Cap('echomsg repeat("x", 300)')

" --- errors: emsg and friends
call Cap('call nosuchfunc()')
call Cap('let x = [1,2][5]')
call Cap('throw "user"')
call Cap('silent! call nosuchfunc()')
call Rec('v:errmsg')
try
  call nosuchfunc2()
catch
  call Out('caught ' .. v:exception)
endtry
try
  echoerr "inside try"
catch
  call Out('caught ' .. v:exception)
endtry
call Rec('assert_fails("call nosuchfunc3()", "E117")')
call Rec('v:errors')
let v:errors = []
call Cap('lua error("lua\nmultiline\nerror")')
call Cap('lua vim.api.nvim_err_writeln("errwriteln")')
call Cap('lua vim.notify("notify msg")')
call Cap('lua vim.notify("warn msg", vim.log.levels.WARN)')
call Cap('lua print("lua", "print", 1, nil)')
call Cap('lua print("lua\nprint\nlines")')

" --- errors from a sourced script: "Error detected while processing" + "line N:"
let s:script = s:dir .. '/Xmsg_src.vim'
call writefile(['let a = 1', 'call nosuchfunc4()', 'let b = 2', 'echo undefinedvar'], s:script)
call CapE('source ' .. s:script)
call CapE('source ' .. s:script)
call writefile(map(range(1, 10009), '"\"pad"') + ['call nosuchfunc5()'], s:script)
call CapE('source ' .. s:script)
call CapE('call nosuchfunc()')
call CapE('echoerr "shown"')
call CapE('lua error("lua\nmultiline")')
function! s:Failing() abort
  call nosuchfunc6()
endfunction
call CapE('call s:Failing()')
function! s:Nested() abort
  call s:Failing()
endfunction
call CapE('call s:Nested()')

" --- :messages and the history
call Cap('messages clear')
for i in range(1, 6)
  echomsg 'hist' i
endfor
call Cap('messages')
call Cap('2messages')
call Cap('0messages')
call Cap('messages xyz')
call Cap('3messages clear')
call Cap('messages')
call Cap('messages clear')
call Cap('messages')
set messagesopt=hit-enter,history:2
for i in range(1, 5)
  echomsg 'small' i
endfor
call Cap('messages')
set messagesopt=hit-enter,history:1
call Cap('messages')
set messagesopt&
call Cap('set messagesopt=wait:10,history:20')
call Cap('set messagesopt=hit-enter,history:5')
call Cap('set messagesopt=history:5')
call Cap('set messagesopt=wait:-1,history:5')
call Cap('set messagesopt=hit-enter')
call Cap('set messagesopt=hit-enter,history:x')
call Cap('set messagesopt=bogus,history:1')
call Cap('set messagesopt=wait:5,history:10001')
call Cap('set messagesopt?')
set messagesopt&
for i in range(1, 3)
  echomsg 'after' i
endfor
call Cap('messages')

" --- :filter
call Cap('filter /hist/ messages')
call Cap('filter! /after/ messages')
let g:filter_one = 1
let g:filter_two = 2
call Cap('filter /filter_one/ let g:')
call Cap('filter /^xyz/ set all')

" --- :redir into a variable, a register and a file
redir => g:red
echo "to var"
echomsg "msg to var"
echon " echon"
silent echo "silent echo"
redir END
call Rec('g:red')
redir @a
echo "to reg"
redir END
call Rec('getreg("a")')
redir @A
echo "append reg"
redir END
call Rec('getreg("a")')
let g:rf = s:dir .. '/Xmsg_redir'
execute 'redir! >' g:rf
echo "to file" "x\x01y"
echomsg "msg to file"
redir END
call Rec('readfile(g:rf)')
execute 'redir >>' g:rf
echo "appended"
redir END
call Rec('readfile(g:rf)')
redir => g:red2
call nosuchfunc7()
redir END
call Rec('g:red2')
call Rec('execute(["echo 1", "echo 2"])')
call Rec('execute("echo 3", "silent!")')
call Rec('execute("echo 4", "")')
call Rec('execute(["redir => g:inner", "echo 5", "redir END"]) .. "|" .. g:inner')

" --- 'verbosefile' and :verbose
let g:vf = s:dir .. '/Xmsg_verbose'
execute 'set verbosefile=' .. g:vf
set verbose=1
echomsg "into verbosefile"
call nosuchfunc8()
set verbose=0
set verbosefile=
call Rec('readfile(g:vf)')
call Cap('15verbose echo "v15"')
call Cap('verbose set tabstop?')
call Cap('2verbose call nosuchfunc9()')
set verbose=0

" --- str2special: keytrans(), :map listings
for s:k in ["\<F1>", "\<S-Up>", "\<C-A>", "\<M-x>", "\<Space>", "<", "\<lt>x", "a b", "\x80\xfd\x60",
      \ "\<C-Space>", "\<k1>", "\<LeftMouse>", "\<Cmd>", "\<D-a>", "é", "\x01\x7f", "\<A-Esc>", "\<Nul>"]
  call Rec('keytrans(' .. string(s:k) .. ')')
endfor
nnoremap <F2> <Cmd>echo "f2"<CR>
nnoremap <buffer> <S-Tab> a<Space>b<lt>c<Bar>
nnoremap <C-x><C-y> \x01
noremap! <M-a> <Esc>
call Cap('nmap <F2>')
call Cap('nmap <S-Tab>')
call Cap('nmap <C-x><C-y>')
call Cap('map! <M-a>')
call Cap('verbose nmap <F2>')
call Rec('maparg("<F2>", "n")')
call Rec('maparg("<S-Tab>", "n", 0, 1).rhs')
call Rec('maparg("<C-x><C-y>", "n")')
call Rec('mapcheck("<F", "n")')
call Rec('nvim_replace_termcodes("<C-a><F3>", v:true, v:true, v:true)->keytrans()')
call Rec('"\<C-a>\<F3>"->strtrans()')
call Cap('let g:spec = "\<F5>" | echo g:spec')

" --- msg_prt_line: :list and :print with 'listchars'
new
call setline(1, ["\tlead  tab\tmiddle  trail  ", "   x  y   ", "nb\u00a0sp", "", "  \t mixed", "é\u0301wide日本\x01"])
call Cap('%list')
call Cap('%print')
call Cap('%number')
setlocal listchars=tab:>-,trail:~,lead:.,space:_,nbsp:+,eol:$
call Cap('%list')
setlocal listchars=tab:<->,multispace:ab,leadmultispace:12,eol:¶
call Cap('%list')
setlocal listchars=tab:>\ ,leadtab:\|.,trail:-
call Cap('%list')
setlocal listchars=eol:$
call Cap('%list')
setlocal listchars=tab:^I,lead:·
call Cap('%list')
setlocal listchars&
setlocal vartabstop=2,6 tabstop=4
setlocal listchars=tab:>.,eol:$
call Cap('%list')
setlocal vartabstop= tabstop=8
call Cap('%#')
bwipe!

" --- msg_make: ":make coffee" prints the easter egg after the shell command
set makeprg=true
call Cap('make eeffoc')
call Cap('make coffee')
call Cap('make coffe')
set makeprg&

" --- :echo truncation and long messages, msg_outtrans_long via cmdline listing
set columns=40
call Cap('echo repeat("abc ", 30)')
call Cap('echomsg repeat("é", 50)')
set columns&
call Cap('set tabstop? shiftwidth? listchars?')
call Cap('let g:')

" --- printf-style messages from C (smsg/semsg) through common commands
call Cap('undo 999')
call Cap('normal! u')
call Cap('s/nomatch/x/')
call Cap('buffer 9999')
call Cap('call search("nomatch")')
call Cap('/nomatch')
call Cap('w')
call Cap('2,1print')
call Cap('echo strtrans(nr2char(0x80)) strtrans("\u200b")')

" --- v:statusmsg / v:warningmsg / v:errmsg
call Rec('v:warningmsg')
let v:errmsg = ''
silent! echoerr "silent echoerr"
call Rec('v:errmsg')
call Rec('v:statusmsg')

call Out('done')
