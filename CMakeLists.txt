cmake_minimum_required(VERSION 3.20)

include(pico_sdk_import.cmake)

project(pico-slint-ui CXX C ASM)
set(CMAKE_CXX_STANDARD 17)

pico_sdk_init()

add_subdirectory(slint/api/cpp/cmake EXCLUDE_FROM_ALL)

add_executable(pico-slint-ui
    src/main.cpp
)

slint_target_sources(pico-slint-ui src/ui.slint)

target_link_libraries(pico-slint-ui
    pico_stdlib
    Slint::Slint
)

pico_add_extra_outputs(pico-slint-ui)