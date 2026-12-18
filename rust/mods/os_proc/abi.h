// Frozen copy of build/include/os/proc.h.generated.h from before the port
// (base 1fa6437583). foundry/bin/abi-check compiles it against
// the cbindgen prototypes: any ABI difference is a compile error. Never edit.
// IWYU pragma: private, include "nvim/os/proc.h"
#define DEFINE_FUNC_ATTRIBUTES
#include "nvim/func_attr.h"
#undef DEFINE_FUNC_ATTRIBUTES
#ifndef DLLEXPORT
#  ifdef MSWIN
#    define DLLEXPORT __declspec(dllexport)
#  else
#    define DLLEXPORT
#  endif
#endif
DLLEXPORT bool os_proc_tree_kill(int pid, int sig);
DLLEXPORT bool os_proc_tree_kill(int pid, int sig);
DLLEXPORT int os_proc_children(int ppid, int **proc_list, size_t *proc_count) FUNC_ATTR_NONNULL_ALL;
DLLEXPORT Dict os_proc_info(int pid, Arena *arena);
DLLEXPORT bool os_proc_running(int pid);
#include "nvim/func_attr.h"
