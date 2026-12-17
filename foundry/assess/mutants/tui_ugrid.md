# Mutation smoke test: `tui/ugrid`

Base `4662f47c14`, seed 1, 8 mutants in tested functions: **5 killed, 3 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `ugrid_clear` | src/nvim/tui/ugrid.c:34 [arith] `clear_region(grid, 0, grid->height - 1, 0, grid->width - 1, 0);` -> `clear_region(grid, 0, grid->height + 1, 0, grid->width - 1, 0);` |
| 2 | killed-by-functionaltest | `ugrid_scroll` | src/nvim/tui/ugrid.c:59 [const] `step = -1;` -> `step = -2;` |
| 3 | survived | `ugrid_scroll` | src/nvim/tui/ugrid.c:52 [rel] `if (count > 0) {` -> `if (count >= 0) {` |
| 4 | survived | `ugrid_scroll` | src/nvim/tui/ugrid.c:66 [logic] `assert(right >= left && left >= 0);` -> `assert(right >= left \|\| left >= 0);` |
| 5 | killed-by-functionaltest | `destroy_cells` | src/nvim/tui/ugrid.c:86 [delete] `xfree(grid->cells[i]);` -> `;  // [mutant: statement deleted]` |
| 6 | killed-by-functionaltest | `destroy_cells` | src/nvim/tui/ugrid.c:85 [rel] `for (int i = 0; i < grid->height; i++) {` -> `for (int i = 0; i <= grid->height; i++) {` |
| 7 | killed-by-functionaltest | `ugrid_clear_chunk` | src/nvim/tui/ugrid.c:39 [arith] `clear_region(grid, row, row, col, endcol - 1, attr);` -> `clear_region(grid, row, row, col, endcol + 1, attr);` |
| 8 | survived | `ugrid_scroll` | src/nvim/tui/ugrid.c:66 [rel] `assert(right >= left && left >= 0);` -> `assert(right > left && left >= 0);` |
