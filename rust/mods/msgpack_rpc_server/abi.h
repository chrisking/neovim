// Frozen copy of build/include/msgpack_rpc/server.h.generated.h from before the port
// (base e7696b8abd). foundry/bin/abi-check compiles it against
// the cbindgen prototypes: any ABI difference is a compile error. Never edit.
// IWYU pragma: private, include "nvim/msgpack_rpc/server.h"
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
DLLEXPORT bool server_init(const char *listen_addr);
DLLEXPORT void server_teardown(void);
DLLEXPORT char *server_address_new(const char *name) FUNC_ATTR_WARN_UNUSED_RESULT FUNC_ATTR_NONNULL_RET;
DLLEXPORT bool server_owns_pipe_address(const char *address);
DLLEXPORT int server_start(const char *addr);
DLLEXPORT bool server_stop(const char *endpoint, bool keep_vservername);
DLLEXPORT char **server_address_list(size_t *size) FUNC_ATTR_NONNULL_ALL;
#include "nvim/func_attr.h"
