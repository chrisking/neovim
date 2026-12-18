" os/signal: 'autowriteall' on deadly signals and SIGTSTP.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
function! Run(sig, extra) abort
  call delete('Xsig.out')
  let cmd = [v:progpath, '--clean', '--headless', '-i', 'NONE', '-n',
        \ '--cmd', 'autocmd Signal * call writefile([expand("<amatch>")], "Xsig.out", "a")',
        \ '--cmd', 'autocmd VimLeavePre * call writefile(["dying=" .. v:dying], "Xsig.out", "a")']
        \ + a:extra
  let g:out = []
  let j = jobstart(cmd, {'pty': v:false, 'stderr_buffered': 1, 'on_stderr': {c, d, e -> extend(g:out, d)}})
  call wait(1000, {-> 0})
  call system('kill -' .. a:sig .. ' ' .. jobpid(j))
  let code = jobwait([j], 1500)[0]
  if code == -1
    call system('kill -' .. a:sig .. ' ' .. jobpid(j))
    let code2 = jobwait([j], 1500)[0]
    if code2 == -1
      call jobstop(j)
      let code = 'alive'
    else
      let code = 'second:' .. code2
    endif
  endif
  call jobwait([j], 1500)
  return {'code': code, 'stderr': filter(copy(g:out), 'v:val !=# ""'),
        \ 'out': filereadable('Xsig.out') ? readfile('Xsig.out') : []}
endfunction
" 'autowriteall' writes a modified buffer on SIGHUP and SIGTSTP, not on SIGTERM
call writefile(['old'], 'Xaw.txt')
let g:aw = ['-c', 'set autowriteall', '-c', 'edit Xaw.txt', '-c', 'call setline(1, "new")']
call Rec('[Run("HUP", g:aw).code, readfile("Xaw.txt")]')
call writefile(['old'], 'Xaw.txt')
call Rec('[Run("TERM", g:aw).code, readfile("Xaw.txt")]')
call writefile(['old'], 'Xaw.txt')
call Rec('[Run("TSTP", g:aw).code, readfile("Xaw.txt")]')
call delete('Xaw.txt') | call delete('Xsig.out')
