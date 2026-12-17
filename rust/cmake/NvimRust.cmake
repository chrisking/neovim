# Build rust/ with cargo and link libnvim_rs.a into nvim_bin (foundry/RULES.md 5).
# Included from src/nvim/CMakeLists.txt before the generated-header lists are used.
#
#   1. cbindgen: every rust/mods/<m> crate -> ${GENERATED_INCLUDES_DIR}/<c_module>.rs.h,
#      added to NVIM_GENERATED_FOR_HEADERS so they exist before any C file compiles.
#   2. cargo: builds the nvim-rs staticlib after generated-sources (bindgen reads them).
#   3. link: libnvim_rs.a plus a response file of -Wl,--undefined=<fn> for every
#      exported Rust function, so functions with no C caller (reached only by unit
#      tests through ffi.C) are not dropped by the linker.

find_program(CARGO_EXE cargo HINTS "$ENV{HOME}/.cargo/bin" REQUIRED)
find_program(CBINDGEN_EXE cbindgen HINTS "$ENV{HOME}/.cargo/bin" REQUIRED)

set(NVIM_RS_DIR "${PROJECT_SOURCE_DIR}/rust")
set(NVIM_RS_TARGET_DIR "${CMAKE_BINARY_DIR}/rust")
if(CMAKE_BUILD_TYPE STREQUAL "Debug")
  set(NVIM_RS_PROFILE_FLAG "")
  set(NVIM_RS_PROFILE_DIR debug)
else()
  set(NVIM_RS_PROFILE_FLAG "--release")
  set(NVIM_RS_PROFILE_DIR release)
endif()
set(NVIM_RS_LIB "${NVIM_RS_TARGET_DIR}/${NVIM_RS_PROFILE_DIR}/libnvim_rs.a")
set(NVIM_RS_KEEP "${NVIM_RS_TARGET_DIR}/keep.rsp")

file(GLOB_RECURSE NVIM_RS_SOURCES CONFIGURE_DEPENDS
  "${NVIM_RS_DIR}/*.rs" "${NVIM_RS_DIR}/*.toml" "${NVIM_RS_DIR}/*.h"
  "${NVIM_RS_DIR}/*.txt" "${NVIM_RS_DIR}/Cargo.lock")

# 1. One cbindgen header per module crate. The C module path comes from
#    [package.metadata.nvim] c_module = "eval/typval" in the crate's Cargo.toml.
set(NVIM_RS_HEADERS)
file(GLOB NVIM_RS_MOD_MANIFESTS CONFIGURE_DEPENDS "${NVIM_RS_DIR}/mods/*/Cargo.toml")
foreach(manifest ${NVIM_RS_MOD_MANIFESTS})
  get_filename_component(crate_dir "${manifest}" DIRECTORY)
  file(STRINGS "${manifest}" cmod_line REGEX "^c_module *= *\"[^\"]+\"")
  if(NOT cmod_line)
    message(FATAL_ERROR "${manifest}: missing [package.metadata.nvim] c_module")
  endif()
  string(REGEX REPLACE "^c_module *= *\"([^\"]+)\".*" "\\1" cmod "${cmod_line}")
  set(hdr "${GENERATED_INCLUDES_DIR}/${cmod}.rs.h")
  file(GLOB_RECURSE crate_sources CONFIGURE_DEPENDS "${crate_dir}/*.rs")
  add_custom_command(
    OUTPUT "${hdr}"
    COMMAND ${CMAKE_COMMAND} -E env CARGO=${CARGO_EXE} CARGO_TARGET_DIR=${NVIM_RS_TARGET_DIR}/cbindgen
            ${CBINDGEN_EXE} --quiet --config "${NVIM_RS_DIR}/cbindgen.toml"
            --output "${hdr}" "${crate_dir}"
    DEPENDS "${manifest}" "${NVIM_RS_DIR}/cbindgen.toml" ${crate_sources}
    COMMENT "cbindgen ${cmod}.rs.h"
    VERBATIM)
  list(APPEND NVIM_RS_HEADERS "${hdr}")
endforeach()
list(APPEND NVIM_GENERATED_FOR_HEADERS ${NVIM_RS_HEADERS})

# 2. cargo build. Cargo is incremental, so depending on every rust/ file is cheap.
add_custom_command(
  OUTPUT "${NVIM_RS_LIB}" "${NVIM_RS_KEEP}"
  COMMAND ${CMAKE_COMMAND} -E env
          NVIM_BUILD_DIR=${CMAKE_BINARY_DIR}
          CARGO_TARGET_DIR=${NVIM_RS_TARGET_DIR}
          ${CARGO_EXE} build --quiet --locked ${NVIM_RS_PROFILE_FLAG}
          --manifest-path "${NVIM_RS_DIR}/Cargo.toml" -p nvim-rs
  COMMAND ${CMAKE_COMMAND} -DOUT=${NVIM_RS_KEEP} "-DHEADERS=${NVIM_RS_HEADERS}"
          -P "${NVIM_RS_DIR}/cmake/WriteKeepList.cmake"
  DEPENDS ${NVIM_RS_SOURCES} ${NVIM_RS_HEADERS} generated-sources
  COMMENT "cargo build nvim-rs"
  VERBATIM)
add_custom_target(nvim_rs DEPENDS "${NVIM_RS_LIB}" "${NVIM_RS_KEEP}")

# 3. Link. Rust std needs these system libs (cargo --print native-static-libs).
add_dependencies(nvim_bin nvim_rs)
target_link_libraries(nvim_bin PRIVATE "${NVIM_RS_LIB}" gcc_s util rt pthread m dl c)
target_link_options(nvim_bin PRIVATE "@${NVIM_RS_KEEP}")
set_property(TARGET nvim_bin APPEND PROPERTY LINK_DEPENDS "${NVIM_RS_KEEP}")
