# Distributed under the OSI-approved BSD 3-Clause License.  See accompanying
# file Copyright.txt or https://cmake.org/licensing for details.

cmake_minimum_required(VERSION 3.5)

if(EXISTS "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/_deps/tbb-subbuild/tbb-populate-prefix/src/tbb-populate-stamp/tbb-populate-gitclone-lastrun.txt" AND EXISTS "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/_deps/tbb-subbuild/tbb-populate-prefix/src/tbb-populate-stamp/tbb-populate-gitinfo.txt" AND
  "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/_deps/tbb-subbuild/tbb-populate-prefix/src/tbb-populate-stamp/tbb-populate-gitclone-lastrun.txt" IS_NEWER_THAN "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/_deps/tbb-subbuild/tbb-populate-prefix/src/tbb-populate-stamp/tbb-populate-gitinfo.txt")
  message(STATUS
    "Avoiding repeated git clone, stamp file is up to date: "
    "'/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/_deps/tbb-subbuild/tbb-populate-prefix/src/tbb-populate-stamp/tbb-populate-gitclone-lastrun.txt'"
  )
  return()
endif()

execute_process(
  COMMAND ${CMAKE_COMMAND} -E rm -rf "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/_deps/tbb-src"
  RESULT_VARIABLE error_code
)
if(error_code)
  message(FATAL_ERROR "Failed to remove directory: '/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/_deps/tbb-src'")
endif()

# try the clone 3 times in case there is an odd git clone issue
set(error_code 1)
set(number_of_tries 0)
while(error_code AND number_of_tries LESS 3)
  execute_process(
    COMMAND "/usr/bin/git"
            clone --no-checkout --progress --config "advice.detachedHead=false" "https://github.com/oneapi-src/oneTBB.git" "tbb-src"
    WORKING_DIRECTORY "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/_deps"
    RESULT_VARIABLE error_code
  )
  math(EXPR number_of_tries "${number_of_tries} + 1")
endwhile()
if(number_of_tries GREATER 1)
  message(STATUS "Had to git clone more than once: ${number_of_tries} times.")
endif()
if(error_code)
  message(FATAL_ERROR "Failed to clone repository: 'https://github.com/oneapi-src/oneTBB.git'")
endif()

execute_process(
  COMMAND "/usr/bin/git"
          checkout "v2022.3.0" --
  WORKING_DIRECTORY "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/_deps/tbb-src"
  RESULT_VARIABLE error_code
)
if(error_code)
  message(FATAL_ERROR "Failed to checkout tag: 'v2022.3.0'")
endif()

set(init_submodules TRUE)
if(init_submodules)
  execute_process(
    COMMAND "/usr/bin/git" 
            submodule update --recursive --init 
    WORKING_DIRECTORY "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/_deps/tbb-src"
    RESULT_VARIABLE error_code
  )
endif()
if(error_code)
  message(FATAL_ERROR "Failed to update submodules in: '/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/_deps/tbb-src'")
endif()

# Complete success, update the script-last-run stamp file:
#
execute_process(
  COMMAND ${CMAKE_COMMAND} -E copy "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/_deps/tbb-subbuild/tbb-populate-prefix/src/tbb-populate-stamp/tbb-populate-gitinfo.txt" "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/_deps/tbb-subbuild/tbb-populate-prefix/src/tbb-populate-stamp/tbb-populate-gitclone-lastrun.txt"
  RESULT_VARIABLE error_code
)
if(error_code)
  message(FATAL_ERROR "Failed to copy script-last-run stamp file: '/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/_deps/tbb-subbuild/tbb-populate-prefix/src/tbb-populate-stamp/tbb-populate-gitclone-lastrun.txt'")
endif()
