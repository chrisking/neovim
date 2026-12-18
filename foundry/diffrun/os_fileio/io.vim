" os/fileio: buffered read/write/skip through writefile/readfile, blobs, shada
" and undo files, at sizes around the 4 KiB buffer.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
let s:d = 'Xio'
call mkdir(s:d, 'p')
for s:n in [0, 1, 4095, 4096, 4097, 8191, 8192, 65537, 300000]
  let s:f = s:d .. '/f' .. s:n
  call writefile(0z00 + repeat(0z5A, 0), s:f, 'b')
  call writefile(list2blob(map(range(s:n), {i -> i % 251})), s:f, 'b')
  call Rec('getfsize(' .. string(s:f) .. ')')
  call Rec('sha256(string(readblob(' .. string(s:f) .. ')))')
  call Rec('sha256(string(readblob(' .. string(s:f) .. ', 4000, 200)))')
  call Rec('len(readfile(' .. string(s:f) .. ', "b"))')
endfor
let s:lines = map(range(20000), {i -> repeat("x", i % 97) .. i})
call writefile(s:lines, s:d .. '/lines')
call writefile(['appended'], s:d .. '/lines', 'a')
call Rec('sha256(join(readfile(' .. string(s:d .. '/lines') .. '), "\n"))')
call Rec('readfile(' .. string(s:d .. '/lines') .. ', "", -2)')
call Rec('writefile(["x"], ' .. string(s:d .. '/no/such/dir/f') .. ')')
call writefile(["y"], s:d .. '/new/dir/f', 'p')
call Rec('readfile(' .. string(s:d .. '/new/dir/f') .. ')')
" shada round trip (FileDescriptor reads with skips over unknown entries)
let g:FOUNDRY_VAR = map(range(300), {i -> [i, repeat("s", i)]})
execute 'wshada! ' .. s:d .. '/sh'
unlet g:FOUNDRY_VAR
set shada+=!
execute 'rshada! ' .. s:d .. '/sh'
call Rec('getfsize(' .. string(s:d .. '/sh') .. ') > 0')
" undo file write and read
enew
call setline(1, map(range(3000), 'string(v:val)'))
for s:i in range(20)
  call setline(1, 'change ' .. s:i)
endfor
execute 'wundo ' .. s:d .. '/undo'
enew!
call setline(1, map(range(3000), 'string(v:val)'))
call setline(1, 'change 19')
execute 'silent! rundo ' .. s:d .. '/undo'
call Rec('undotree().seq_last')
call delete(s:d, 'rf')
