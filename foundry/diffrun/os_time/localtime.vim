" os/time: local time through TZ changes (tz_cache + tzset), strptime, ctime-style
" strings. Only fixed timestamps are recorded, so both builds must agree.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
for s:tz in ['UTC', 'America/New_York', 'Asia/Kolkata', '', 'Europe/London', 'UTC', 'Pacific/Chatham', repeat('X', 70)]
  let $TZ = s:tz
  call Rec('strftime("%Y-%m-%d %H:%M:%S %Z", 1700000000)')
  call Rec('strftime("%c", 0)')
  call Rec('strftime("%a %b %d %H:%M:%S %Y", 2000000000)')
endfor
unlet $TZ
call Rec('strftime("%H", 86400 * 180)')
let $TZ = 'UTC'
call Rec('strptime("%Y-%m-%d %H:%M:%S", "2024-02-29 12:34:56")')
call Rec('strptime("%Y-%m-%d", "not a date")')
call Rec('strptime("%d/%m/%Y", "31/12/1999")')
call Rec('strftime(repeat("%Y", 200), 0)->len()')
call Rec('type(localtime()) == v:t_number')
call Rec('reltimefloat(reltime()) >= 0')
let s:t0 = reltime()
sleep 30m
call Rec('reltimefloat(reltime(s:t0)) >= 0.029')
