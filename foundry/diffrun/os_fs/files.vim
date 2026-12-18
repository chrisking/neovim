" os/fs: stat-based checks (isdirectory, filereadable, filewritable, getftype,
" getfperm/setfperm, getfsize), mkdir with parents and failures, delete,
" rename, readdir, resolve, chdir/getcwd, executable/exepath through $PATH,
" writefile/readfile, file times, tempname's directory, and :write with
" backups (which copies permissions and xattrs).
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
let g:cwd = getcwd()
function! Norm(s) abort
  return substitute(a:s, '\V' .. escape(g:cwd, '\'), '<CWD>', 'g')
endfunction
call delete('Xfs', 'rf')
call Rec('mkdir("Xfs/a/b/c", "p")')
call Rec('isdirectory("Xfs/a/b/c")')
call Rec('mkdir("Xfs/a/b/c", "p")')
call Rec('mkdir("Xfs/a")')
call Rec('mkdir("Xfs/a/b/c//", "p")')
call Rec('mkdir("Xfs/x////", "p")')
call Rec('isdirectory("Xfs/x")')
call writefile(['one', 'two'], 'Xfs/f.txt')
call Rec('[filereadable("Xfs/f.txt"), filewritable("Xfs/f.txt"), filewritable("Xfs"), filewritable("Xfs/none")]')
call Rec('[getftype("Xfs/f.txt"), getftype("Xfs"), getftype("/dev/null"), getftype("Xfs/none")]')
call Rec('getfsize("Xfs/f.txt")')
call Rec('setfperm("Xfs/f.txt", "rw-------")')
call Rec('getfperm("Xfs/f.txt")')
call Rec('setfperm("Xfs/f.txt", "r--r--r--")')
call Rec('[getfperm("Xfs/f.txt"), filewritable("Xfs/f.txt")]')
call setfperm('Xfs/f.txt', 'rw-r--r--')
call Rec('mkdir("Xfs/f.txt/sub", "p")')
call Rec('rename("Xfs/f.txt", "Xfs/g.txt")')
call Rec('rename("Xfs/none", "Xfs/h.txt")')
call Rec('readdir("Xfs")')
call Rec('readdir("Xfs/none")')
call Rec('readdir("Xfs/a/b/c")')
call system('ln -s g.txt Xfs/link; ln -s a Xfs/dirlink')
call Rec('[getftype("Xfs/link"), Norm(resolve("Xfs/link")), isdirectory("Xfs/dirlink"), getftype("Xfs/dirlink")]')
call Rec('Norm(fnamemodify(resolve("Xfs/dirlink"), ":p"))')
call Rec('delete("Xfs/link")')
call Rec('delete("Xfs/none")')
call Rec('delete("Xfs/a")')
call Rec('delete("Xfs/x", "d")')
" Executables, in $PATH and by path.
call writefile(['#!/bin/sh', 'echo hi'], 'Xfs/myexe')
call setfperm('Xfs/myexe', 'rwxr-xr-x')
call writefile(['x'], 'Xfs/notexe')
let g:oldpath = $PATH
let $PATH = g:cwd .. '/Xfs:' .. $PATH
call Rec('[executable("myexe"), executable("notexe"), executable("Xfs/myexe"), executable("./Xfs/myexe"), executable("nosuchexe_x")]')
call Rec('Norm(exepath("myexe"))')
call Rec('executable("Xfs")')
let $PATH = '::' .. g:cwd .. '/Xfs'
call Rec('[executable("myexe"), Norm(exepath("myexe"))]')
let $PATH = g:oldpath
call Rec('executable("sh")')
" chdir
call Rec('Norm(chdir("Xfs/a"))')
call Rec('Norm(getcwd())')
call Rec('Norm(chdir("../nonexist"))')
call chdir(g:cwd)
" writefile/readfile, append, binary, and file times.
call Rec('writefile(["a", "b"], "Xfs/w.txt", "b")')
call Rec('writefile(["c"], "Xfs/w.txt", "a")')
call Rec('readfile("Xfs/w.txt", "b")')
call Rec('writefile(["x"], "Xfs/nodir/w.txt")')
call system('touch -d "2020-01-02 03:04:05" Xfs/w.txt')
call Rec('strftime("%Y-%m-%d %H:%M:%S", getftime("Xfs/w.txt"))')
" :write with a backup copy keeps permissions.
call setfperm('Xfs/g.txt', 'rw-r-----')
silent edit Xfs/g.txt
setlocal backupcopy=yes backup backupdir=Xfs
call setline(1, 'changed')
silent write
call Rec('[getfperm("Xfs/g.txt"), readfile("Xfs/g.txt"), filereadable("Xfs/g.txt~")]')
setlocal backupcopy=no
call setline(1, 'again')
silent write
call Rec('[getfperm("Xfs/g.txt"), readfile("Xfs/g.txt")]')
bwipe!
" tempname() lives in a fresh private directory.
call Rec('getfperm(fnamemodify(tempname(), ":h"))')
" Swap files and :recover use os_fileinfo / os_fileid.
call Rec('fnamemodify(swapname(""), ":t")')
call delete('Xfs', 'rf')
call Rec('isdirectory("Xfs")')
