# Distributed under the OSI-approved BSD 3-Clause License.  See accompanying
# file Copyright.txt or https://cmake.org/licensing for details.

cmake_minimum_required(VERSION 3.5)

file(MAKE_DIRECTORY
  "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/_deps/tbb-src"
  "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/_deps/tbb-build"
  "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/_deps/tbb-subbuild/tbb-populate-prefix"
  "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/_deps/tbb-subbuild/tbb-populate-prefix/tmp"
  "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/_deps/tbb-subbuild/tbb-populate-prefix/src/tbb-populate-stamp"
  "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/_deps/tbb-subbuild/tbb-populate-prefix/src"
  "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/_deps/tbb-subbuild/tbb-populate-prefix/src/tbb-populate-stamp"
)

set(configSubDirs )
foreach(subDir IN LISTS configSubDirs)
    file(MAKE_DIRECTORY "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/_deps/tbb-subbuild/tbb-populate-prefix/src/tbb-populate-stamp/${subDir}")
endforeach()
if(cfgdir)
  file(MAKE_DIRECTORY "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/_deps/tbb-subbuild/tbb-populate-prefix/src/tbb-populate-stamp${cfgdir}") # cfgdir has leading slash
endif()
