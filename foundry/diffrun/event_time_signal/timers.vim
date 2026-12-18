" event/time + event/signal: timer firing order, repeat counts, pause/stop,
" closing from inside a callback, and SIGUSR1 delivered to the Signal autocmd.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
let g:log = []
for s:t in [30, 10, 20, 0, 10]
  call timer_start(s:t, {t -> {id -> add(g:log, 'once ' .. t)}}(s:t))
endfor
let g:n = 0
let s:rep = timer_start(5, {id -> execute('let g:n += 1')}, {'repeat': 4})
let s:p = timer_start(10, {id -> add(g:log, 'paused fired')})
call timer_pause(s:p, 1)
let s:stopped = timer_start(10, {id -> add(g:log, 'stopped fired')})
call timer_stop(s:stopped)
let s:self = timer_start(5, {id -> [add(g:log, 'self-stop'), timer_stop(id)]}, {'repeat': -1})
sleep 200m
call Rec('g:log')
call Rec('g:n')
call timer_pause(s:p, 0)
sleep 50m
call Rec('g:log[-1]')
call Rec('len(timer_info())')
let g:sig = []
autocmd Signal SIGUSR1 call add(g:sig, 'usr1')
call jobwait([jobstart(['kill', '-USR1', string(getpid())])], 5000)
sleep 100m
call Rec('g:sig')
call timer_stopall()
call Rec('timer_info()')
