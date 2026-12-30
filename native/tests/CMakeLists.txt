add_executable(phonecam-native-tests
    frame_shm_tests.cpp
    ${CMAKE_CURRENT_SOURCE_DIR}/../shared/src/frame_shm.cpp
)

target_include_directories(phonecam-native-tests PRIVATE
    ${CMAKE_CURRENT_SOURCE_DIR}/../shared/include
)

target_link_libraries(phonecam-native-tests PRIVATE
    advapi32.lib
)

add_test(NAME PhoneCamNativeTests COMMAND phonecam-native-tests)

add_executable(phonecam-dshow-format-tests dshow_format_tests.cpp)
target_link_libraries(phonecam-dshow-format-tests PRIVATE ole32 strmiids uuid)
add_test(NAME PhoneCamDirectShowFormatTests
    COMMAND phonecam-dshow-format-tests $<TARGET_FILE:PhoneCamDirectShowCam>)
