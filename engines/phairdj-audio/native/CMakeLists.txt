cmake_minimum_required(VERSION 3.27)
project(phairdj_audio VERSION 0.0.1 LANGUAGES CXX)

# Use C++20 everywhere.
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

# ---------------------------------------------------------------------------
# Strict warnings — keep the codebase clean from the start.
# ---------------------------------------------------------------------------
macro(apply_strict_warnings target)
  if(MSVC)
    target_compile_options(${target} PRIVATE /W4 /WX)
  else()
    target_compile_options(${target} PRIVATE -Wall -Wextra -Wpedantic -Werror)
  endif()
endmacro()

# ---------------------------------------------------------------------------
# Find external libraries via pkg-config
# ---------------------------------------------------------------------------
find_package(PkgConfig REQUIRED)
pkg_check_modules(PORTAUDIO REQUIRED IMPORTED_TARGET portaudio-2.0)
pkg_check_modules(SNDFILE   REQUIRED IMPORTED_TARGET sndfile)

# Threads (pthreads on Linux/macOS).
set(CMAKE_THREAD_PREFER_PTHREAD ON)
set(THREADS_PREFER_PTHREAD_FLAG ON)
find_package(Threads REQUIRED)

# ---------------------------------------------------------------------------
# phairdj_audio shared library
# ---------------------------------------------------------------------------
# Compiled as a shared library that phairdj-engine-bridge links against via FFI.

add_library(phairdj_audio SHARED
    src/engine.cpp
    src/engine_dsp.cpp
    src/engine_platter.cpp
    src/engine_analysis.cpp
    src/decoder.cpp
    src/deck.cpp
    src/deck_platter.cpp
    src/deck_slip.cpp
    src/deck_chain.cpp
    src/deck_prefetch.cpp
    src/deck_transport.cpp
    src/dsp.cpp
    src/fx.cpp
    src/fx_modulation.cpp
    src/limiter.cpp
    src/mixer.cpp
    src/preview.cpp
    src/sampler.cpp
    src/portaudio_backend.cpp
    src/portaudio_runtime.cpp
    src/recorder.cpp
    src/time_stretch.cpp
    src/bpm.cpp
    src/key_detect.cpp
    src/loudness.cpp
)

target_include_directories(phairdj_audio
    PUBLIC  ${CMAKE_CURRENT_SOURCE_DIR}/include
    PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/src
)
apply_strict_warnings(phairdj_audio)

target_link_libraries(phairdj_audio
    PRIVATE PkgConfig::PORTAUDIO
    PRIVATE PkgConfig::SNDFILE
    PRIVATE Threads::Threads
)

# Position-independent code so the shared lib can be relocated.
set_property(TARGET phairdj_audio PROPERTY POSITION_INDEPENDENT_CODE ON)

# ---------------------------------------------------------------------------
# GoogleTest for C++ unit tests
# ---------------------------------------------------------------------------
include(FetchContent)

# Allow disabling internet fetch — handy in CI environments without network.
option(PHAIRDJ_FETCH_GTEST "Download GoogleTest at configure time" ON)

if(PHAIRDJ_FETCH_GTEST)
  FetchContent_Declare(
    googletest
    URL https://github.com/google/googletest/archive/refs/tags/v1.15.2.zip
    DOWNLOAD_EXTRACT_TIMESTAMP TRUE
  )
  set(gtest_force_shared_crt ON CACHE BOOL "" FORCE)
  # Disable -Werror for GTest as it has character conversion issues with newer Clang.
  set(CMAKE_COMPILE_WARNING_AS_ERROR OFF)
  FetchContent_MakeAvailable(googletest)
  set(CMAKE_COMPILE_WARNING_AS_ERROR ON)

  enable_testing()
  include(GoogleTest)

  add_executable(phairdj_audio_tests
      tests/engine_stub_test.cpp
      tests/ringbuffer_test.cpp
      tests/bpm_test.cpp
      tests/key_detect_test.cpp
      tests/mixer_dsp_test.cpp
      tests/mixer_fx_test.cpp
      tests/mixer_state_test.cpp
      tests/xfader_curve_test.cpp
      tests/cue_bus_test.cpp
      tests/trim_test.cpp
      tests/limiter_test.cpp
      tests/fx_test.cpp
      tests/fx_modulation_test.cpp
      tests/deck_concurrency_test.cpp
      tests/portaudio_lifecycle_test.cpp
      tests/output_device_test.cpp
      tests/cue_output_test.cpp
      tests/key_lock_test.cpp
      tests/platter_test.cpp
      tests/loudness_test.cpp
      tests/slip_test.cpp
      tests/waveform_file_test.cpp
      tests/sampler_test.cpp
      tests/preview_test.cpp
      tests/recorder_test.cpp
      tests/loop_region_test.cpp
  )

  target_include_directories(phairdj_audio_tests PRIVATE
      ${CMAKE_CURRENT_SOURCE_DIR}/src
  )

  target_link_libraries(phairdj_audio_tests
      PRIVATE phairdj_audio
      PRIVATE GTest::gtest_main
      PRIVATE Threads::Threads
      PRIVATE PkgConfig::PORTAUDIO
      PRIVATE PkgConfig::SNDFILE
  )
  apply_strict_warnings(phairdj_audio_tests)

  gtest_discover_tests(phairdj_audio_tests)
endif()
