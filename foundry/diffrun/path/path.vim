" path: fnamemodify(), simplify(), pathshorten(), glob()/globpath() (wildcards,
" "**", dot files, backslashes, 'wildignore', 'suffixes', 'fileignorecase',
" 'wildignorecase', backticks, $ENV and ~), getcompletion() for file, dir,
" file_in_path and dir_in_path ('path' and 'cdpath' items, "**N" limiters,
" uniquefy_paths), findfile()/finddir(), :cd and bufname() shortening, :args,
" isabsolutepath(), and the MAXPATHL - 2 directory boundary of ":p".
" Everything is created under the session's cwd; the cwd and $HOME (which
" differ between the two runs) are replaced by <CWD> and <HOME>.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
let g:cwd = getcwd()
function! Norm(v) abort
  if type(a:v) == v:t_list
    return map(copy(a:v), 'Norm(v:val)')
  endif
  let s = type(a:v) == v:t_string ? a:v : string(a:v)
  let s = substitute(s, '\V' .. escape(g:cwd, '\'), '<CWD>', 'g')
  return substitute(s, '\V' .. escape($HOME, '\'), '<HOME>', 'g')
endfunction
function! R(expr) abort
  try
    let l:s = string(Norm(eval(a:expr)))
  catch
    let l:s = 'ERROR ' .. Norm(v:exception)
  endtry
  call writefile([a:expr .. ' => ' .. l:s], $DIFFRUN_OUT, 'a')
endfunction

" A small tree.
for d in ['Xp/a/b/c', 'Xp/a/x', 'Xp/B/c', 'Xp/.hid', 'Xp/sp ace', 'Xp/u1/s', 'Xp/u2/s', 'Xp/q[1]']
  call mkdir(d, 'p')
endfor
for f in ['Xp/a/f.txt', 'Xp/a/b/f.txt', 'Xp/a/b/c/f.txt', 'Xp/a/b/c/g.c', 'Xp/B/F.TXT',
      \ 'Xp/.dot', 'Xp/.hid/in', 'Xp/sp ace/f.txt', 'Xp/star*', 'Xp/u1/s/same.vim',
      \ 'Xp/u2/s/same.vim', 'Xp/u1/one.vim', 'Xp/x.o', 'Xp/x.c', 'Xp/x.h', 'Xp/x.bak',
      \ 'Xp/noext', 'Xp/q[1]/in', 'Xp/éte.txt', 'Xp/b,c']
  call writefile(['x'], f)
endfor
call system('ln -s a/b Xp/lnk; ln -s nowhere Xp/dangling; chmod +x Xp/x.c')

" simplify()
for s in ['foo/./', '/foo/./', 'foo/.//', 'foo/.', '/foo/.', './foo', './', '.', '..', '../',
      \ './../x', '././x', '//path', '///path', '////a//b', '/../x', '/..', '/.', 'a/..',
      \ 'a/../', 'a/../..', 'a/b/../../c', 'Xp/a/b/../f.txt', 'Xp/a/b/c/../../x/..',
      \ 'Xp/lnk/../f.txt', 'Xp/a/f.txt/../b', 'Xp/nonexist/../a', 'x/./y/../z/.',
      \ 'a//b///c', '.../x', 'a/.../..', 'Xp/a/b/../../a/./b/c/..', '']
  call R('simplify(' .. string(s) .. ')')
endfor

" fnamemodify()
for [f, m] in [['Xp/a/f.txt', ':p'], ['Xp/a', ':p'], ['Xp/a/', ':p'], ['Xp/a/f.txt', ':h'],
      \ ['Xp/a/f.txt', ':t'], ['Xp/a/f.txt', ':r'], ['Xp/a/f.txt', ':e'], ['Xp/a/f.txt.gz', ':e:e'],
      \ ['Xp/a/f.txt', ':p:h:h'], ['Xp/a/f.txt', ':p:.'], ['Xp/a/f.txt', ':p:~'], ['nonexist/x/y', ':p'],
      \ ['nonexist/..', ':p'], ['Xp/a/..', ':p'], ['.', ':p'], ['Xp/a/b/..', ':p:h'], ['/', ':p'], ['/', ':h'],
      \ ['//', ':p'], ['/x//y/', ':t'], ['/x//y/', ':h'], ['dir/', ':h'], ['dir///', ':h'], ['f', ':h'],
      \ ['~/x', ':p'], ['~', ':p'], ['$HOME/x', ':p'], ['http://x/y', ':p'], ['file:///x', ':p'],
      \ ['C:/x', ':p'], ['a-b://x', ':p'], ['a.://x', ':p'], ['Xp/lnk', ':p'], ['Xp/lnk/', ':p'],
      \ ['Xp/sp ace/f.txt', ':p:S'], ['Xp/a/f.txt', ':s?a?A?'], ['Xp/a/f.txt', ':gs?/?\\?'],
      \ ['Xp/a/./b/../f.txt', ':p'], ['Xp/a/b/c/g.c', ':p:r:t'], [repeat('a', 5000), ':p'],
      \ ['Xp/éte.txt', ':p:t'], ['Xp/a/f.txt', ':~:.'], ['', ':p']]
  call R('fnamemodify(' .. string(f) .. ', ' .. string(m) .. ')')
endfor

" The add_pathsep() boundary: an existing directory of 4094 bytes gets its
" "/" from :p (MAXPATHL - sizeof("/")); 4095 bytes does not fit.
let g:long = g:cwd .. '/Xlong'
while len(g:long) < 4094
  let g:long ..= '/' .. repeat('d', min([200, 4094 - len(g:long) - 1]))
endwhile
call mkdir(g:long, 'p')
call R('[len(g:long), len(fnamemodify(g:long, ":p")), fnamemodify(g:long, ":p")[-1:]]')
let g:long5 = g:long[:-2]
call mkdir(g:long5, 'p')
call R('[len(g:long5), fnamemodify(g:long5, ":p")[-1:]]')
call R('len(fnamemodify(g:long .. "/x", ":p"))')
call R('len(fnamemodify(g:long .. "/xy", ":p"))')

" pathshorten()
for s in ['~/foo/../.bar/fname', '/a/bb/ccc/dddd', 'aaa/bbb/', '~a/.b/éé/ff/x', 'a//b', '', '/']
  call R('pathshorten(' .. string(s) .. ')')
  call R('pathshorten(' .. string(s) .. ', 2)')
endfor
call R('pathshorten("/αβγ/δεζ/x", 1)')
call R('pathshorten("/αβγ/δεζ/x", 0)')

" glob() and globpath()
for p in ['Xp/*', 'Xp/.*', 'Xp/*.c', 'Xp/x.?', 'Xp/x.[ch]', 'Xp/[a-b]', 'Xp/**/f.txt',
      \ 'Xp/**', 'Xp/a/**/*.c', 'Xp/**/c', 'Xp/*/*/f.txt', 'Xp/star\*', 'Xp/star*', 'Xp/q\[1\]/*',
      \ 'Xp/sp ace/*', 'Xp/sp\ ace/*', 'Xp/nonexist*', 'Xp/x.{c,h}', 'Xp/{a,B}', 'Xp/*.TXT',
      \ 'Xp/B/*.txt', 'Xp/**/F.TXT', 'Xp/dangling', 'Xp/lnk/*', 'Xp/b,c', 'Xp/é*', 'Xp/**/in',
      \ 'Xp/.hid/*', 'Xp/?', 'Xp/u*/s/*.vim', 'Xp/a/../a/f.txt', './Xp/a/*.txt', 'Xp//a//*.txt']
  call R('glob(' .. string(p) .. ', 0, 1)')
  call R('glob(' .. string(p) .. ', 1, 1)')
  call R('glob(' .. string(p) .. ', 1, 1, 1)')
endfor
call R('glob("Xp/x.*")')
call R('glob("Xp/x.*", 1)')
set suffixes=.c,.bak
call R('glob("Xp/x.*", 0, 1)')
call R('glob("Xp/x.*", 1, 1)')
set suffixes=,
call R('glob("Xp/*", 0, 1)')
set suffixes&
set wildignore=*.o,*/b/*
call R('glob("Xp/**/*", 0, 1)')
call R('glob("Xp/**/*", 1, 1)')
call R('globpath("Xp", "**/*.c", 0, 1)')
set wildignore&
set wildignorecase
call R('glob("Xp/b/*.txt", 0, 1)')
call R('glob("Xp/X.C", 0, 1)')
set nowildignorecase
set fileignorecase
call R('glob("Xp/*", 0, 1)')
call R('glob("Xp/b/*", 0, 1)')
call R('glob("Xp/X.?", 0, 1)')
set nofileignorecase
call R('glob("`echo Xp/a/f.txt Xp/nonexist`", 0, 1)')
call R('glob("`echo Xp/a/f.txt Xp/nonexist`", 1, 1, 1)')
call R('glob("`=[\"Xp/x.c\", \"none\"]`", 0, 1)')
call R('glob("`=\"Xp/x.h\"`", 0, 1)')
call R('glob("`false`", 0, 1)')
let $XPDIR = 'Xp/a'
call R('glob("$XPDIR/*.txt", 0, 1)')
call R('glob("$XPNOPE/*.txt", 0, 1)')
call R('glob("~/Xp/*", 0, 1)')
call R('glob("~", 0, 1)')
call R('glob("Xp/a/f.txt\nXp/x.c", 0, 1)')
call R('globpath("Xp/a,Xp/B,Xp/nonexist", "*", 0, 1)')
call R('globpath("Xp/a,Xp/B", "*.txt", 0, 1, 1)')
call R('globpath("Xp/**", "same.vim", 0, 1)')
call R('globpath("Xp/a/b\\,c,Xp", "b\\,c", 0, 1)')
call R('globpath(".", "Xp/x.c")')

" A "**" deeper than 100 levels: do_path_expand stops at stardepth 100.
let g:deep = 'Xdeep' .. repeat('/d', 103)
call mkdir(g:deep, 'p')
call writefile(['x'], g:deep .. '/leaf')
for n in [90, 98, 99, 100, 101, 102]
  call writefile(['x'], 'Xdeep' .. repeat('/d', n) .. '/at' .. n)
endfor
call R('map(glob("Xdeep/**/at*", 0, 1), "len(v:val)")')
call R('len(glob("Xdeep/**/leaf", 0, 1))')
call R('len(glob("Xdeep/**", 0, 1))')

" isabsolutepath()
for s in ['/x', '~/x', '~', 'x', './x', 'file:///x', 'C:/x', '']
  call R('isabsolutepath(' .. string(s) .. ')')
endfor

" Completion: file, dir, file_in_path, dir_in_path.
call R('getcompletion("Xp/", "file")')
call R('getcompletion("Xp/", "dir")')
call R('getcompletion("Xp/.", "file")')
call R('getcompletion("Xp/a/b/c/", "file")')
call R('getcompletion("Xp/sp", "file")')
call R('getcompletion("Xp/X", "file")')
set wildignorecase
call R('getcompletion("Xp/X", "file")')
set nowildignorecase
let &path = 'Xp/u1,Xp/u2,Xp/a/**'
call R('getcompletion("same", "file_in_path")')
call R('getcompletion("s/", "file_in_path")')
call R('getcompletion("f.", "file_in_path")')
call R('getcompletion("**/f", "file_in_path")')
call R('getcompletion("one", "file_in_path")')
call R('getcompletion("c", "file_in_path")')
set path=.,,
edit Xp/a/b/f.txt
call R('getcompletion("f", "file_in_path")')
call R('getcompletion("c/", "file_in_path")')
call R('getcompletion("Xp/a/f", "file_in_path")')
call R('getcompletion("./X", "file_in_path")')
bwipe!
set path=./a/**,Xp/u1,`echo`,http://x/y,/nonexist_abs
call R('getcompletion("s", "file_in_path")')
" "**N" limiters in 'path': N levels, 0, >= 255, and the 100 path limit.
for p in ['Xp/**0/f.txt', 'Xp/**1', 'Xp/**2', 'Xp/**3/c', 'Xp/**9/**9', 'Xp/**9/**10',
      \ 'Xp/**255', 'Xp/**254/b', 'Xp/**x', 'Xp/a**2', 'Xp/**2/**0', 'Xp/**1/**1/**1/**1']
  let &path = p
  call R('[&path, getcompletion("f", "file_in_path")]')
  call R('[&path, getcompletion("", "dir_in_path")]')
endfor
set path&
let &cdpath = 'Xp,Xp/a'
call R('getcompletion("", "dir_in_path")')
call R('getcompletion("b", "dir_in_path")')
call R('getcompletion("u", "dir_in_path")')
set cdpath&

" findfile() / finddir()
let &path = 'Xp/**'
call R('findfile("f.txt", "", -1)')
call R('findfile("same.vim", "", -1)')
call R('finddir("c", "", -1)')
call R('findfile("f.txt", "Xp/**2", -1)')
call R('finddir("s", "Xp/**", -1)')
call R('findfile("g.c", "Xp/a/b/c;", -1)')
set path&

" :cd, bufname(), :args, expand()
edit Xp/a/b/c/g.c
call R('bufname()')
cd Xp/a
call R('bufname()')
call R('expand("%")')
call R('expand("%:p")')
cd ../..
call R('bufname()')
bwipe!
edit /Xnodir/Xfile
cd /
call R('bufname()')
call R('expand("%:~:.")')
execute 'cd' fnameescape(g:cwd)
call R('bufname()')
bwipe!
call R('getcompletion("%", "file")')
args Xp/x.*
call R('argv()')
args Xp/*.[ch] Xp/nonexist
call R('argv()')
args `echo Xp/a/f.txt`
call R('argv()')
%argdelete
call R('expand("Xp/x*", 0, 1)')
call R('expand("Xp/nonexist*", 0, 1)')
call R('expand("Xp/a/*.txt")')
call R('expand("~/Xnope")')
call R('expand("$HOME/Xnope")')
call R('expand("Xp/lnk/c/*")')
call RecCmd('write Xnodir/sub/file')
call RecCmd('find same.vim')
let &path = 'Xp/u1/s'
call RecCmd('find same.vim')
call R('bufname()')
bwipe!
set path&

call delete('Xp', 'rf')
call delete('Xdeep', 'rf')
call delete('Xlong', 'rf')
