" os/input: nvim_input (key notation, K_SPECIAL escaping, invalid and
" incomplete <...> forms, a full buffer), mouse input with <col,row> and
" nvim_input_mouse (clamping, multiclick, drag without moving), and reading
" the keys back with getcharstr(0).
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
set mousetime=10000
function! Drain() abort
  let out = []
  while 1
    let c = getcharstr(0)
    if c == ''
      break
    endif
    call add(out, keytrans(c))
  endwhile
  return join(out, ' ')
endfunction
function! In(keys) abort
  let n = nvim_input(a:keys)
  return n .. ': ' .. Drain()
endfunction
call Rec('In("abc")')
call Rec('In("<CR><Esc><Tab><C-A><M-x><S-F3><lt>")')
call Rec('In("€ä日")')
call Rec('In("<NoSuchKey>z")')
call Rec('In("ab<Esc")')
call Rec('In("<")')
call Rec('In("<<>>")')
call Rec('In("<LeftMouse><3,4>")')
call Rec('[v:mouse_col, v:mouse_lnum, getmousepos().screencol, getmousepos().screenrow]')
call Rec('In("<LeftMouse><3,4><LeftRelease><3,4><LeftMouse><3,4>")')
call Rec('In("<LeftMouse><3,4><LeftMouse><3,4><LeftMouse><3,4><LeftMouse><3,4><LeftMouse><3,4>")')
call Rec('In("<LeftMouse><9999,9999>")')
call Rec('[getmousepos().screencol, getmousepos().screenrow]')
call Rec('In("<LeftMouse><-1,2>")')
call Rec('In("<LeftMouse><1,2")')
call Rec('In("<LeftDrag><5,5><LeftDrag><5,5><LeftDrag><6,5>")')
call Rec('In("<ScrollWheelDown><2,2><ScrollWheelDown><2,2>")')
call Rec('In("<C-LeftMouse><7,7><C-LeftMouse><7,7>")')
call Rec('In("<MouseMove><8,8>")')
call nvim_input_mouse('left', 'press', '', 0, 1, 1)
call nvim_input_mouse('left', 'release', '', 0, 1, 1)
call nvim_input_mouse('left', 'press', '', 0, 1, 1)
call Rec('Drain()')
call nvim_input_mouse('right', 'press', 'S', 0, 2, 3)
call Rec('Drain()')
call nvim_input_mouse('wheel', 'up', '', 0, 2, 3)
call nvim_input_mouse('wheel', 'up', '', 0, 2, 3)
call Rec('Drain()')
call nvim_input_mouse('left', 'drag', '', 0, 2, 3)
call nvim_input_mouse('left', 'drag', '', 0, 2, 3)
call nvim_input_mouse('left', 'drag', '', 0, 4, 3)
call Rec('Drain()')
" A full buffer: nvim_input reports how much it took.
call Rec('nvim_input(repeat("x", 20000))')
call Rec('strlen(substitute(Drain(), " ", "", "g"))')
call Rec('nvim_input(repeat("<Esc>", 5000))')
call Rec('len(split(Drain()))')
" CTRL-C while not waiting for input: an interrupt, not a key.
call Rec('In("ab<C-c>cd")')
call Rec('In("<C-C>")')
" Input written while the buffer is drained part way.
call nvim_input('12345')
call Rec('getcharstr(0) .. getcharstr(0)')
call Rec('In("678")')
call Rec('[getchar(0), getchar(1)]')
