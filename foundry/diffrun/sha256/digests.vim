" sha256: sha256() on strings of every length 0..200 (all block-boundary cases),
" on blobs with NULs, and the undofile hash (sha256_start/update/finish from
" bufwrite.c and fileio.c), which must match for the undo file to load.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
let s = ''
for n in range(0, 200)
  call writefile([n .. ' ' .. sha256(s)], $DIFFRUN_OUT, 'a')
  let s ..= nr2char(33 + (n * 7) % 90)
endfor
call Rec('sha256(0z00)')
call Rec('sha256(0z00FF00FF7F80)')
call Rec('sha256(repeat("a", 1000000))')
call Rec('sha256("é€😀")')
" Undo file: write with undofile, reload, check undo history survived.
let dir = tempname()
call mkdir(dir, 'p')
execute 'set undofile undodir=' .. dir
execute 'edit ' .. dir .. '/f.txt'
call setline(1, map(range(1, 300), 'repeat(v:val, v:val % 13)'))
write
call setline(5, 'changed')
write
bwipe!
execute 'edit ' .. dir .. '/f.txt'
call Rec('undotree().seq_last')
undo
call Rec('getline(5)')
bwipe!
call delete(dir, 'rf')
