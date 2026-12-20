# Install script for directory: /home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/manifold-src

# Set the install prefix
if(NOT DEFINED CMAKE_INSTALL_PREFIX)
  set(CMAKE_INSTALL_PREFIX "/usr/local")
endif()
string(REGEX REPLACE "/$" "" CMAKE_INSTALL_PREFIX "${CMAKE_INSTALL_PREFIX}")

# Set the install configuration name.
if(NOT DEFINED CMAKE_INSTALL_CONFIG_NAME)
  if(BUILD_TYPE)
    string(REGEX REPLACE "^[^A-Za-z0-9_]+" ""
           CMAKE_INSTALL_CONFIG_NAME "${BUILD_TYPE}")
  else()
    set(CMAKE_INSTALL_CONFIG_NAME "Release")
  endif()
  message(STATUS "Install configuration: \"${CMAKE_INSTALL_CONFIG_NAME}\"")
endif()

# Set the component getting installed.
if(NOT CMAKE_INSTALL_COMPONENT)
  if(COMPONENT)
    message(STATUS "Install component: \"${COMPONENT}\"")
    set(CMAKE_INSTALL_COMPONENT "${COMPONENT}")
  else()
    set(CMAKE_INSTALL_COMPONENT)
  endif()
endif()

# Install shared libraries without execute permission?
if(NOT DEFINED CMAKE_INSTALL_SO_NO_EXE)
  set(CMAKE_INSTALL_SO_NO_EXE "1")
endif()

# Is this installation the result of a crosscompile?
if(NOT DEFINED CMAKE_CROSSCOMPILING)
  set(CMAKE_CROSSCOMPILING "FALSE")
endif()

# Set default install directory permissions.
if(NOT DEFINED CMAKE_OBJDUMP)
  set(CMAKE_OBJDUMP "/usr/bin/objdump")
endif()

if(NOT CMAKE_INSTALL_LOCAL_ONLY)
  # Include the install script for the subdirectory.
  include("/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/_deps/tbb-build/cmake_install.cmake")
endif()

if(NOT CMAKE_INSTALL_LOCAL_ONLY)
  # Include the install script for the subdirectory.
  include("/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/src/cmake_install.cmake")
endif()

if(NOT CMAKE_INSTALL_LOCAL_ONLY)
  # Include the install script for the subdirectory.
  include("/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/bindings/cmake_install.cmake")
endif()

if(CMAKE_INSTALL_COMPONENT STREQUAL "Unspecified" OR NOT CMAKE_INSTALL_COMPONENT)
  if(EXISTS "$ENV{DESTDIR}${CMAKE_INSTALL_PREFIX}/lib/cmake/manifold/manifoldTargets.cmake")
    file(DIFFERENT _cmake_export_file_changed FILES
         "$ENV{DESTDIR}${CMAKE_INSTALL_PREFIX}/lib/cmake/manifold/manifoldTargets.cmake"
         "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/CMakeFiles/Export/785856d22a39591bc7de0edcd69334a4/manifoldTargets.cmake")
    if(_cmake_export_file_changed)
      file(GLOB _cmake_old_config_files "$ENV{DESTDIR}${CMAKE_INSTALL_PREFIX}/lib/cmake/manifold/manifoldTargets-*.cmake")
      if(_cmake_old_config_files)
        string(REPLACE ";" ", " _cmake_old_config_files_text "${_cmake_old_config_files}")
        message(STATUS "Old export file \"$ENV{DESTDIR}${CMAKE_INSTALL_PREFIX}/lib/cmake/manifold/manifoldTargets.cmake\" will be replaced.  Removing files [${_cmake_old_config_files_text}].")
        unset(_cmake_old_config_files_text)
        file(REMOVE ${_cmake_old_config_files})
      endif()
      unset(_cmake_old_config_files)
    endif()
    unset(_cmake_export_file_changed)
  endif()
  file(INSTALL DESTINATION "${CMAKE_INSTALL_PREFIX}/lib/cmake/manifold" TYPE FILE FILES "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/CMakeFiles/Export/785856d22a39591bc7de0edcd69334a4/manifoldTargets.cmake")
  if(CMAKE_INSTALL_CONFIG_NAME MATCHES "^([Rr][Ee][Ll][Ee][Aa][Ss][Ee])$")
    file(INSTALL DESTINATION "${CMAKE_INSTALL_PREFIX}/lib/cmake/manifold" TYPE FILE FILES "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/CMakeFiles/Export/785856d22a39591bc7de0edcd69334a4/manifoldTargets-release.cmake")
  endif()
endif()

if(CMAKE_INSTALL_COMPONENT STREQUAL "Unspecified" OR NOT CMAKE_INSTALL_COMPONENT)
  file(INSTALL DESTINATION "${CMAKE_INSTALL_PREFIX}/lib/cmake/manifold" TYPE FILE FILES
    "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/cmake/manifoldConfigVersion.cmake"
    "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/manifoldConfig.cmake"
    )
endif()

if(CMAKE_INSTALL_COMPONENT STREQUAL "Unspecified" OR NOT CMAKE_INSTALL_COMPONENT)
  file(INSTALL DESTINATION "${CMAKE_INSTALL_PREFIX}/include/manifold" TYPE FILE FILES
    "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/manifold-src/include/manifold/common.h"
    "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/manifold-src/include/manifold/math.h"
    "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/manifold-src/include/manifold/mesh.h"
    "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/manifold-src/include/manifold/linalg.h"
    "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/manifold-src/include/manifold/manifold.h"
    "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/manifold-src/include/manifold/optional_assert.h"
    "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/manifold-src/include/manifold/polygon.h"
    "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/manifold-src/include/manifold/vec_view.h"
    "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/manifold-src/include/manifold/cross_section.h"
    "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/include/manifold/version.h"
    )
endif()

if(CMAKE_INSTALL_COMPONENT STREQUAL "Unspecified" OR NOT CMAKE_INSTALL_COMPONENT)
  file(INSTALL DESTINATION "${CMAKE_INSTALL_PREFIX}/lib/pkgconfig" TYPE FILE FILES "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/manifold.pc")
endif()

if(CMAKE_INSTALL_COMPONENT)
  set(CMAKE_INSTALL_MANIFEST "install_manifest_${CMAKE_INSTALL_COMPONENT}.txt")
else()
  set(CMAKE_INSTALL_MANIFEST "install_manifest.txt")
endif()

string(REPLACE ";" "\n" CMAKE_INSTALL_MANIFEST_CONTENT
       "${CMAKE_INSTALL_MANIFEST_FILES}")
file(WRITE "/home/user/gridfinity-util/crates/gridfinity-core/target/debug/build/manifold3d-sys-661d9dd85f397264/out/build/${CMAKE_INSTALL_MANIFEST}"
     "${CMAKE_INSTALL_MANIFEST_CONTENT}")
