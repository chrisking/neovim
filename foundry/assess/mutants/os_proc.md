# Mutation smoke test: `os/proc`

Base `843ae1e85a`, seed 1, 14 mutants in tested functions: **5 killed, 1 survived**, 8 equivalent by identical object (not counted).

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | equivalent (identical object) | `os_proc_children` | src/nvim/os/proc.c:140 [delete] `CloseHandle(h);` -> `;  // [mutant: statement deleted]` |
| 2 | killed-by-functionaltest | `os_proc_running` | src/nvim/os/proc.c:286 [ret] `return true;` -> `return false;` |
| 3 | survived | `os_proc_children` | src/nvim/os/proc.c:121 [const] `return 2;` -> `return 3;` |
| 4 | equivalent (identical object) | `os_proc_tree_kill` | src/nvim/os/proc.c:94 [ret] `return false;` -> `return true;` |
| 5 | equivalent (identical object) | `os_proc_tree_kill` | src/nvim/os/proc.c:86 [eq] `assert(sig == SIGTERM \|\| sig == SIGKILL);` -> `assert(sig != SIGTERM \|\| sig == SIGKILL);` |
| 6 | equivalent (identical object) | `os_proc_tree_kill` | src/nvim/os/proc.c:86 [delete] `assert(sig == SIGTERM \|\| sig == SIGKILL);` -> `;  // [mutant: statement deleted]` |
| 7 | equivalent (identical object) | `os_proc_children` | src/nvim/os/proc.c:195 [logic] `exists = exists \|\| KP_PID(p_list[i]) == ppid;` -> `exists = exists && KP_PID(p_list[i]) == ppid;` |
| 8 | killed-by-functionaltest | `os_proc_children` | src/nvim/os/proc.c:211 [delete] `snprintf(proc_p, sizeof(proc_p), "/proc/%d/task/%d/children", ppid, ppid);` -> `;  // [mutant: statement deleted]` |
| 9 | equivalent (identical object) | `os_proc_children` | src/nvim/os/proc.c:133 [eq] `if (h == INVALID_HANDLE_VALUE) {` -> `if (h != INVALID_HANDLE_VALUE) {` |
| 10 | equivalent (identical object) | `os_proc_children` | src/nvim/os/proc.c:196 [eq] `if (KP_PPID(p_list[i]) == ppid) {` -> `if (KP_PPID(p_list[i]) != ppid) {` |
| 11 | killed-by-functionaltest | `os_proc_running` | src/nvim/os/proc.c:278 [ret] `return true;` -> `return false;` |
| 12 | killed-by-functionaltest | `os_proc_running` | src/nvim/os/proc.c:282 [ret] `return false;` -> `return true;` |
| 13 | equivalent (identical object) | `os_proc_tree_kill` | src/nvim/os/proc.c:106 [eq] `sig == SIGINT ? "SIGINT" : sig == SIGTERM ? "SIGTERM" : "SIGKILL", -pid);` -> `sig != SIGINT ? "SIGINT" : sig == SIGTERM ? "SIGTERM" : "SIGKILL", -pid);` |
| 14 | killed-by-functionaltest | `os_proc_tree_kill` | src/nvim/os/proc.c:100 [eq] `assert(sig == SIGINT \|\| sig == SIGTERM \|\| sig == SIGKILL);` -> `assert(sig != SIGINT \|\| sig == SIGTERM \|\| sig == SIGKILL);` |
