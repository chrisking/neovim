" api/private/validate: every message shape of api_err_invalid/exp/required/conflict
" and check_string_array, reached through real API calls.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
" check_string_array: non-String item, newline in item, empty and valid arrays.
call Rec('nvim_buf_set_lines(0, 0, -1, v:false, ["a", 1])')
call Rec('nvim_buf_set_lines(0, 0, -1, v:false, ["a", "b\nc"])')
call Rec('nvim_buf_set_lines(0, 0, -1, v:false, [])')
call Rec('nvim_buf_set_lines(0, 0, -1, v:false, ["x", "", "y"])')
call Rec('nvim_buf_get_lines(0, 0, -1, v:false)')
call Rec('nvim_buf_set_text(0, 0, 0, 0, 0, ["p\nq"])')
call Rec('nvim_create_autocmd("BufEnter", #{pattern: ["a", "b\nc"], command: "echo"})')
call Rec('nvim_create_autocmd(["BufEnter", 3], #{command: "echo"})')
" api_err_invalid: number value, string value (quoted/unquoted), no value.
call Rec('nvim_buf_get_lines(0, 5, 2, v:true)')
call Rec('nvim_win_set_cursor(0, [100, 0])')
call Rec('nvim_set_hl(0, "Foo", #{fg: "nosuchcolor"})')
call Rec('nvim_create_autocmd("NoSuchEvent", #{command: "echo"})')
call Rec('nvim_set_option_value("nosuchoption", 1, {})')
call Rec('nvim_set_option_value("tabstop", 1, #{scope: "nope"})')
call Rec('nvim_buf_set_extmark(0, -1, 0, 0, {})')
call Rec('nvim_buf_set_extmark(0, 1, 0, 0, #{hl_mode: "bogus"})')
call Rec('nvim_open_win(0, v:false, #{relative: "nope", row: 0, col: 0, width: 1, height: 1})')
call Rec('nvim_open_win(0, v:false, #{relative: "editor", row: 0, col: 0, width: -1, height: 1})')
" api_err_exp: with and without "got".
call Rec('nvim_set_hl(0, "Foo", #{fg: []})')
call Rec('nvim_buf_set_extmark(0, 1, 0, 0, #{end_row: "x"})')
call Rec('nvim_create_user_command("Foo", 1, {})')
call Rec('nvim_exec_autocmds("BufEnter", #{group: []})')
call Rec('nvim_get_autocmds(#{event: 1})')
" api_err_required.
call Rec('nvim_open_win(0, v:false, #{relative: "editor", width: 1, height: 1})')
call Rec('nvim_create_autocmd("BufEnter", {})')
call Rec('nvim_set_keymap("n", "x", "y", #{callback: 1})')
" api_err_conflict.
call Rec('nvim_create_autocmd("BufEnter", #{command: "echo", callback: "x"})')
call Rec('nvim_create_autocmd("BufEnter", #{command: "echo", pattern: "*", buffer: 0})')
call Rec('nvim_get_autocmds(#{pattern: "*", buffer: 0})')
call Rec('nvim_open_win(0, v:false, #{relative: "editor", row: 0, col: 0, width: 1, height: 1, split: "left"})')
