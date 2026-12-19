" strings: differential fuzz of the printf engine, through a C va_list
" (vim_snprintf via FFI) and through printf(). See printf_fuzz.lua.
set nomore
execute 'luafile' expand('<sfile>:p:h') .. '/printf_fuzz.lua'
