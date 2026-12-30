cmake_minimum_required(VERSION 3.16)
project(ZACStudioQt VERSION 1.0.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)

find_package(Qt6 REQUIRED COMPONENTS Core Gui Qml Quick QuickControls2 Test)

# --- Rust bridge staticlib (libzac009_qtbridge.a) ---------------------------
# Built from crates/zac009-qtbridge (staticlib crate-type already configured).
# Override with -DZAC_Q0_BRIDGE_LIB=/path/to/libzac009_qtbridge.a, or build via
# scripts/build.sh which builds the Rust crate and passes the path.
set(ZAC_Q0_BRIDGE_LIB "" CACHE FILEPATH "Path to libzac009_qtbridge.a")
if(NOT ZAC_Q0_BRIDGE_LIB)
  # Repo-local cargo target (relative to apps/studio-qt/), then documented
  # out-of-tree target dir used during development.
  get_filename_component(ZAC_REPO_ROOT "${CMAKE_CURRENT_SOURCE_DIR}/../.." ABSOLUTE)
  find_library(ZAC_Q0_BRIDGE_LIB NAMES zac009_qtbridge
    PATHS
      "${ZAC_REPO_ROOT}/target/debug"
      "$ENV{CARGO_TARGET_DIR}/debug"
      "/tmp/q0-cargo/debug"
    NO_DEFAULT_PATH)
endif()
if(NOT ZAC_Q0_BRIDGE_LIB)
  message(FATAL_ERROR
    "libzac009_qtbridge.a not found. Run scripts/build.sh (builds the Rust "
    "bridge) or pass -DZAC_Q0_BRIDGE_LIB=<path>.")
endif()
message(STATUS "Using ZAC Q0 bridge library: ${ZAC_Q0_BRIDGE_LIB}")

add_library(zac009_qtbridge STATIC IMPORTED GLOBAL)
set_target_properties(zac009_qtbridge PROPERTIES IMPORTED_LOCATION "${ZAC_Q0_BRIDGE_LIB}")
target_link_libraries(zac009_qtbridge INTERFACE pthread dl m)

set(ZAC_BRIDGE_INCLUDE_DIR "${CMAKE_CURRENT_SOURCE_DIR}/../../crates/zac009-qtbridge")

# --- Application -------------------------------------------------------------
qt_add_executable(ZAC-Studio-Qt
  src/main.cpp
  src/backend.cpp
  src/backend.h
  qml/resources.qrc
)
target_include_directories(ZAC-Studio-Qt PRIVATE src "${ZAC_BRIDGE_INCLUDE_DIR}")
target_link_libraries(ZAC-Studio-Qt PRIVATE
  Qt6::Core Qt6::Gui Qt6::Qml Qt6::Quick Qt6::QuickControls2 zac009_qtbridge)
set_target_properties(ZAC-Studio-Qt PROPERTIES OUTPUT_NAME "ZAC-Studio-Qt")

# --- Tests -------------------------------------------------------------------
enable_testing()
qt_add_executable(zac009-qt-tests
  tests/test_backend.cpp
  src/backend.cpp
  src/backend.h
)
target_include_directories(zac009-qt-tests PRIVATE src "${ZAC_BRIDGE_INCLUDE_DIR}")
target_compile_definitions(zac009-qt-tests PRIVATE
  ZAC_QT_QML_DIR="${CMAKE_CURRENT_SOURCE_DIR}/qml"
  ZAC_QT_RESOURCES_QRC="${CMAKE_CURRENT_SOURCE_DIR}/qml/resources.qrc")
target_link_libraries(zac009-qt-tests PRIVATE
  Qt6::Core Qt6::Gui Qt6::Qml Qt6::Quick Qt6::QuickControls2 Qt6::Test zac009_qtbridge)
add_test(NAME zac009-qt-tests COMMAND zac009-qt-tests)
set_tests_properties(zac009-qt-tests PROPERTIES
  ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software")
# Q1-11 (R3-1): the fresh-launch slot self-isolates by spawning a child
# process (its own Rust generation-0 bridge) from within the suite, so the
# single CTest entry above already exercises the true gen-0 path. This
# standalone entry additionally runs ONLY that slot in a fresh process for
# direct `ctest -R zac009-qt-fresh-launch` invocation (duplicate coverage
# is intentional; the child invocation inherits this test's environment).
add_test(NAME zac009-qt-fresh-launch
  COMMAND zac009-qt-tests q1FreshLaunchOfflineFlowsAtGenerationZero)
set_tests_properties(zac009-qt-fresh-launch PROPERTIES
  ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software")
