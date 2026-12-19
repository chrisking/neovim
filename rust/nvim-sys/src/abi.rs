//! Prototype table for functions cbindgen can't see (foundry/bin/abi-check).
//!
//! cbindgen does not expand `macro_rules!`, so functions a macro defines never
//! reach a `.rs.h` header. A crate that defines them records each C prototype
//! with [`c_abi_entry!`](crate::c_abi_entry). The entry is a NUL-terminated
//! string `<reference header>|<prototype>` in the object file's `.nvim_abi`
//! section. That section has the SHF_EXCLUDE flag, so it stays in
//! libnvim_rs.a (where abi-check reads it with readelf) but the linker leaves
//! it out of nvim. abi-check compiles every entry against the reference header
//! and checks that the entries name exactly the functions the header declares.

/// Records one C prototype for abi-check: `c_abi_entry!("nvim/x.h", "int f(int a)")`.
/// Both arguments must expand to string literals (`concat!`/`stringify!` are fine)
/// without `"` or `\`.
#[macro_export]
macro_rules! c_abi_entry {
    ($hdr:expr, $proto:expr) => {
        ::core::arch::global_asm!(concat!(
            ".pushsection .nvim_abi,\"e\",@progbits\n.asciz \"",
            $hdr,
            "|",
            $proto,
            "\"\n.popsection"
        ));
    };
}
