" os/stdpaths: XDG variables (set, empty, unset, duplicate dirs), NVIM_APPNAME
" (relative paths, invalid names) and the defaults built from the state dir.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
let g:q = 'echo json_encode([stdpath("config"), stdpath("data"), stdpath("cache"), stdpath("state"), stdpath("config_dirs"), stdpath("data_dirs"), &undodir, &directory, &backupdir, &viewdir, &shadafile, v:progname])'
function! Child(envs) abort
  let cmd = 'env -u XDG_CONFIG_HOME -u XDG_DATA_HOME -u XDG_CACHE_HOME -u XDG_STATE_HOME'
        \ .. ' -u XDG_CONFIG_DIRS -u XDG_DATA_DIRS -u NVIM_APPNAME HOME=/nonexistent/h '
        \ .. a:envs .. ' ' .. shellescape(v:progpath)
        \ .. ' --headless -i NONE -u NONE --cmd ' .. shellescape(g:q) .. ' --cmd "qa!" 2>&1'
  return system(cmd) .. ' rc=' .. v:shell_error
endfunction
let g:cases = [
      \ '',
      \ 'XDG_CONFIG_HOME=/x/c XDG_DATA_HOME=/x/d XDG_CACHE_HOME=/x/k XDG_STATE_HOME=/x/s',
      \ 'XDG_CONFIG_HOME= XDG_STATE_HOME=',
      \ 'XDG_CONFIG_DIRS=/a:/b:/a:/c/:/c:/b XDG_DATA_DIRS=/d::/d:/e',
      \ 'XDG_CONFIG_DIRS=: XDG_DATA_DIRS=:::',
      \ 'XDG_CONFIG_DIRS= XDG_DATA_DIRS=',
      \ 'XDG_STATE_HOME=/s,with,commas',
      \ 'XDG_STATE_HOME=,',
      \ 'NVIM_APPNAME=myapp',
      \ 'NVIM_APPNAME=sub/dir/app',
      \ 'NVIM_APPNAME=../evil',
      \ 'NVIM_APPNAME=/abs',
      \ 'NVIM_APPNAME=.',
      \ 'NVIM_APPNAME=a\\b',
      \ 'NVIM_APPNAME=',
      \ ]
for g:c in g:cases
  call Rec('Child(g:c)')
endfor
