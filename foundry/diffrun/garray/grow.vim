" garray: code that builds strings and lists through growing arrays.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
call Rec('join(range(1, 5000), ",")->strlen()')
call Rec('join(map(range(300), "repeat(v:val, v:val % 7)"), "|")->sha256()')
call Rec('string(map(range(200), "{v:val: [v:val, string(v:val)]}"))->sha256()')
call Rec('execute("echo range(1000)")->strlen()')
call Rec('split(repeat("ab,", 4000), ",")->len()')
call Rec('json_encode(map(range(500), "#{k: v:val, s: repeat(\"x\", v:val % 50)}"))->sha256()')
call Rec('printf("%s", repeat("é", 10000))->strchars()')
" Duplicate file names from a glob are sorted and removed (ga_remove_duplicate_strings).
let g:dir = tempname()
call mkdir(g:dir .. '/a', 'p')
for f in ['x.txt', 'y.txt', 'a/x.txt']
  call writefile([], g:dir .. '/' .. f)
endfor
call Rec('map(globpath(g:dir .. "," .. g:dir, "*.txt", 0, 1), "fnamemodify(v:val, \":t\")")')
execute 'cd ' .. g:dir
call Rec('getcompletion("", "file")')
call Rec('getcompletion("x", "file")')
cd -
call delete(g:dir, "rf")
for i in range(30)
  execute 'badd buf' .. i
endfor
call RecCmd('ls')
