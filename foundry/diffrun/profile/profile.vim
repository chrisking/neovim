" profile: :profile and its report, completion, --startuptime, and the
" proftime_T arithmetic behind reltime*(). Timings are never recorded: every
" "s.uuuuuu" / "mmm.uuu" number is replaced by a same-width placeholder, so
" the report layout (columns, blank time fields, counts, which lines and
" functions appear) is compared, not the values.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
let s:cwd = getcwd()

" Report text with timings and the run directory masked.
function! Norm(lines) abort
  let l:out = []
  for l:l in a:lines
    let l:l = substitute(l:l, '\V' .. escape(s:cwd, '\'), '<CWD>', 'g')
    let l:l = substitute(l:l, '\d\.\d\{6}', 'T.TTTTTT', 'g')
    let l:l = substitute(l:l, '\d\{3}\.\d\{3}', 'TTT.TTT', 'g')
    call add(l:out, l:l)
  endfor
  return l:out
endfunction

" Record a profile log. The two sorted tables order rows by time, so their rows
" are recorded sorted by name (the set of rows and their layout still count).
function! RecLog(tag, fname) abort
  if !filereadable(a:fname)
    call writefile([a:tag .. ': no file'], $DIFFRUN_OUT, 'a')
    return
  endif
  let l:lines = Norm(readfile(a:fname))
  let l:out = []
  let l:i = 0
  while l:i < len(l:lines)
    let l:l = l:lines[l:i]
    call add(l:out, l:l)
    if l:l =~# '^FUNCTIONS SORTED ON'
      call add(l:out, l:lines[l:i + 1])
      let l:j = l:i + 2
      let l:rows = []
      while l:j < len(l:lines) && l:lines[l:j] !=# ''
        call add(l:rows, l:lines[l:j])
        let l:j += 1
      endwhile
      call extend(l:out, sort(l:rows, {a, b -> a[28:] ==# b[28:] ? 0 : a[28:] ># b[28:] ? 1 : -1}))
      let l:i = l:j
      continue
    endif
    let l:i += 1
  endwhile
  call writefile([a:tag .. ' {'] + l:out + ['}'], $DIFFRUN_OUT, 'a')
endfunction

" --- not started yet: E750, v:profiling
call Rec('v:profiling')
call RecCmd('profile pause')
call RecCmd('profile continue')
call RecCmd('profile dump')
call RecCmd('profile stop')
call RecCmd('profile start')
call RecCmd('profile start   ')
call RecCmd('profile starts x')
call Rec('v:profiling')

" --- completion (set_context_in_profile_cmd / get_profile_name)
call writefile([], 'pfile_a.txt')
call writefile([], 'pfile_b.txt')
function! ProfCompA() abort
endfunction
function! ProfCompB() abort
endfunction
for s:c in ['profile ', 'profile s', 'profile st', 'profile c', 'profile d',
      \ 'profile f', 'profile p', 'profile x', 'profile start pfile_',
      \ 'profile start  pfile_a', 'profile file pfile_', 'profile func ProfComp',
      \ 'profile func  ProfCompB', 'profile dump ', 'profile stop x',
      \ 'profile pause ', 'profile starts ', 'profile files ', 'profile funcs ',
      \ 'profile! file pfile_', 'profdel ', 'profile', 'profile   s']
  call Rec('getcompletion(' .. string(s:c) .. ', "cmdline")')
endfor

" --- a script with continuation lines, unexecuted lines, a loop, a call
" (children: total != self), and a line longer than IOSIZE that ends inside a
" multibyte character (truncated with NL).
let s:long = '" ' .. repeat('é', 700)
let s:long2 = '" ' .. repeat('x', 1022) .. 'é tail'
call writefile([
      \ 'let g:n = 0',
      \ 'for i in range(3)',
      \ '  let g:n += i',
      \ 'endfor',
      \ 'if 0',
      \ '  let g:never = 1',
      \ 'endif',
      \ 'let g:l = [1,',
      \ '      \ 2,',
      \ '      \ 3]',
      \ 'function! s:Local(x) abort',
      \ '  let y = a:x',
      \ '  return y + 1',
      \ 'endfunction',
      \ 'function! ProfGlobal(n) abort',
      \ '  let r = 0',
      \ '  for k in range(a:n)',
      \ '    let r += s:Local(k)',
      \ '  endfor',
      \ '  if a:n < 0',
      \ '    let r = -1',
      \ '  endif',
      \ '  let r += [1,',
      \ '        \ 2][0]',
      \ '  return r',
      \ 'endfunction',
      \ 'function! ProfOnce() abort',
      \ '  return 1',
      \ 'endfunction',
      \ 'function! ProfNever() abort',
      \ '  return 0',
      \ 'endfunction',
      \ 'call ProfGlobal(4)',
      \ 'call ProfOnce()',
      \ s:long,
      \ s:long2,
      \ '" last line',
      \ ], 'pscript.vim')

call RecCmd('profile start plog1.txt')
call Rec('v:profiling')
call RecCmd('profile file pscript.vim')
call RecCmd('profile func ProfGlobal')
call RecCmd('profile func ProfOnce')
call RecCmd('profile func ProfNever')
call RecCmd('profile func <SNR>*')
source pscript.vim
source pscript.vim
call ProfGlobal(2)
call RecCmd('profile pause')
call Rec('v:profiling')
call ProfGlobal(1)
call RecCmd('profile continue')
call RecCmd('profile continue')
call RecCmd('profile dump')
call RecLog('dump1', 'plog1.txt')
call RecCmd('profile stop')
call Rec('v:profiling')
call RecLog('stop1', 'plog1.txt')

" --- after stop everything is reset; start again with another file,
" profile! file forces functions defined in it (prof_def_func)
call writefile([
      \ 'function! ForcedA() abort',
      \ '  return 2',
      \ 'endfunction',
      \ 'function! ForcedB() abort',
      \ '  return ForcedA()',
      \ 'endfunction',
      \ 'call ForcedB()',
      \ ], 'pforce.vim')
call RecCmd('profile start plog2.txt')
call RecCmd('profile start plog3.txt')
call RecCmd('profile! file pforce.vim')
source pforce.vim
call ForcedB()
call ProfGlobal(1)
call RecCmd('profile stop')
call RecLog('plog2', 'plog2.txt')
call RecLog('plog3', 'plog3.txt')

" --- profiling a function with no lines, a lambda and a dict function
call RecCmd('profile start plog4.txt')
function! ProfEmpty() abort
endfunction
call RecCmd('profile func *')
call ProfEmpty()
let s:d = {}
function! s:d.meth() abort
  return 3
endfunction
call s:d.meth()
let s:L = {-> 5}
call s:L()
call RecCmd('profile pause')
call RecCmd('profile pause')
call RecCmd('profile dump')
call RecLog('plog4', 'plog4.txt')
call RecCmd('profile stop')

" --- an unwritable profile file
call RecCmd('profile start nosuchdir/sub/plog.txt')
call RecCmd('profile dump')
call RecCmd('profile stop')
call Rec('v:profiling')
" the file name is expanded ($VAR, ~)
let $PROFDIR = s:cwd
call RecCmd('profile start $PROFDIR/plog5.txt')
call RecCmd('profile stop')
call Rec('filereadable("plog5.txt")')
" breakadd-like errors
call RecCmd('profile start plog6.txt')
call RecCmd('profile nosuch')
call RecCmd('profile func')
call RecCmd('profile file')
call RecCmd('profile here')
call RecCmd('profile stop')

" --- reltime*(): profile_sub, profile_signed, profile_msg (%10.6lf)
for s:r in [[0, 0], [0, 1], [0, 1000], [0, 999999999], [0, 1000000000],
      \ [1, 0], [0, -1], [-1, -1], [2147483647, -1], [-2147483648, 0],
      \ [-1, -1000000000], [0, 123456789], [5, 5]]
  call Rec('reltimestr(' .. string(s:r) .. ')')
  call Rec('reltimefloat(' .. string(s:r) .. ')')
endfor
call Rec('reltimestr(reltime([0, 5], [0, 3]))')
call Rec('reltimestr(reltime([0, 3], [0, 5]))')
call Rec('reltime([0, 3], [0, 5])')
call Rec('reltime([0, 5], [0, 3])')
call Rec('reltime([1, 0], [0, 1])')
call Rec('reltime([-2147483648, 0], [2147483647, -1])')
call Rec('reltimefloat(reltime([0, 5], [0, 3]))')
call Rec('reltimestr([1])')
call Rec('reltimestr("x")')
" profile_setlimit / profile_passed_limit through timeouts
call setline(1, ['abc', 'def'])
call Rec('search("def", "n", 0, 1000)')
call Rec('searchpair("a", "", "c", "n", "", 0, 1000)')
call Rec('search("zzz", "n", 0, 0)')
call Rec('matchfuzzy(["abc"], "ac")')

" --- --startuptime: header, column layout, the final line; timings masked
let s:st = s:cwd .. '/startup.log'
call system([v:progpath, '--headless', '-u', 'NONE', '-i', 'NONE', '-n',
      \ '--startuptime', s:st, '+qa!'])
call system([v:progpath, '--headless', '-u', 'NONE', '-i', 'NONE', '-n',
      \ '--startuptime', s:st, '+qa!'])
let s:sl = Norm(readfile(s:st))
call writefile(['startuptime lines: ' .. len(s:sl)], $DIFFRUN_OUT, 'a')
call writefile(['startuptime {'] + s:sl + ['}'], $DIFFRUN_OUT, 'a')
call system([v:progpath, '--headless', '-u', 'NONE', '-i', 'NONE', '-n',
      \ '--startuptime', s:cwd .. '/nosuchdir/x.log', '+qa!'])
call Rec('v:shell_error')
call Rec('system([v:progpath, "--headless", "-u", "NONE", "-i", "NONE", "-n", "--startuptime", "nosuchdir/x.log", "+qa!"])')
