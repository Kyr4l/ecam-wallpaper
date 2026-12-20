cmake_minimum_required(VERSION 3.22)
project(ecam VERSION 0.2.0 LANGUAGES CXX)

if(NOT CMAKE_BUILD_TYPE)
    set(CMAKE_BUILD_TYPE Release)
endif()
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

include(GNUInstallDirs)
find_package(Qt6 6.7 REQUIRED COMPONENTS Quick DBus)
qt_policy(SET QTP0001 NEW)

# The Rust core. Cargo decides by itself whether anything needs rebuilding.
set(ecam_rust_lib ${CMAKE_BINARY_DIR}/cargo/release/libecam_linux.a)
add_custom_target(ecam_rust
    COMMAND cargo build --release --locked -p ecam-linux --target-dir ${CMAKE_BINARY_DIR}/cargo
    WORKING_DIRECTORY ${CMAKE_SOURCE_DIR}
    BYPRODUCTS ${ecam_rust_lib}
    USES_TERMINAL VERBATIM)

qt_add_qml_module(ecamplugin
    URI io.github.kyr4l.ecam
    VERSION 1.0
    PLUGIN_TARGET ecamplugin
    OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/qml/io/github/kyr4l/ecam
    SOURCES
        plasma/plugin/ecam.h
        plasma/plugin/ecamdisplay.cpp plasma/plugin/ecamdisplay.h
        plasma/plugin/ecamsource.cpp plasma/plugin/ecamsource.h
        plasma/plugin/ecamtext.cpp plasma/plugin/ecamtext.h)
set_source_files_properties(plasma/package/contents/fonts/B612Mono-Regular.ttf PROPERTIES QT_RESOURCE_ALIAS B612Mono-Regular.ttf)
qt_add_resources(ecamplugin ecam_font PREFIX /ecam FILES plasma/package/contents/fonts/B612Mono-Regular.ttf)
target_include_directories(ecamplugin PRIVATE plasma/plugin)
add_dependencies(ecamplugin ecam_rust)
target_link_libraries(ecamplugin PRIVATE Qt6::Quick Qt6::DBus ${ecam_rust_lib})
# Export only the plugin entry points, and drop what is unused.
target_link_options(ecamplugin PRIVATE -Wl,--gc-sections -Wl,--exclude-libs,ALL)

# The complete wallpaper, with the plugin inside. Plasma loads it from the
# user's home folder, so installing needs no root.
set(ecam_package ${CMAKE_BINARY_DIR}/package)
add_custom_target(package_dir ALL
    COMMAND ${CMAKE_COMMAND} -E copy_directory ${CMAKE_SOURCE_DIR}/plasma/package ${ecam_package}
    COMMAND ${CMAKE_COMMAND} -E make_directory ${ecam_package}/contents/ui/ecam
    COMMAND ${CMAKE_COMMAND} -E copy $<TARGET_FILE:ecamplugin> ${CMAKE_BINARY_DIR}/qml/io/github/kyr4l/ecam/qmldir ${ecam_package}/contents/ui/ecam
    COMMAND ${CMAKE_STRIP} $<$<CONFIG:Release>:--strip-unneeded> ${ecam_package}/contents/ui/ecam/$<TARGET_FILE_NAME:ecamplugin>
    DEPENDS ecamplugin VERBATIM)

# For the current user. kpackagetool replaces files instead of overwriting
# them, which matters because a running plasmashell has the plugin mapped.
add_custom_target(install-user
    COMMAND sh -c "kpackagetool6 -t Plasma/Wallpaper -u '${ecam_package}' || kpackagetool6 -t Plasma/Wallpaper -i '${ecam_package}'"
    DEPENDS package_dir VERBATIM)

# The lock screen, which is optional: `install-lockscreen` and `remove-lockscreen`.
set(ecam_lockscreen ${CMAKE_BINARY_DIR}/lockscreen)
add_custom_target(lockscreen_dir ALL
    COMMAND ${CMAKE_COMMAND} -E make_directory ${ecam_lockscreen}
    COMMAND ${CMAKE_COMMAND} -E copy ${CMAKE_SOURCE_DIR}/plasma/lockscreen/metadata.json ${ecam_lockscreen}
    COMMAND ${CMAKE_COMMAND} -E copy_directory ${CMAKE_SOURCE_DIR}/plasma/lockscreen/contents ${ecam_lockscreen}/contents
    COMMAND ${CMAKE_COMMAND} -E copy_directory ${CMAKE_SOURCE_DIR}/plasma/package/contents/fonts ${ecam_lockscreen}/contents/fonts
    VERBATIM)
add_custom_target(install-lockscreen
    COMMAND ${CMAKE_SOURCE_DIR}/plasma/lockscreen/setup.sh install ${ecam_lockscreen}
    DEPENDS lockscreen_dir VERBATIM)
add_dependencies(install-lockscreen install-user)
add_custom_target(remove-lockscreen
    COMMAND ${CMAKE_SOURCE_DIR}/plasma/lockscreen/setup.sh remove VERBATIM)

# The login screen for SDDM, which is optional, too. It looks like the lock screen,
# and takes the files for that from there.
set(ecam_sddm ${CMAKE_BINARY_DIR}/sddm)
set(ecam_shared_qml Clock.qml Key.qml Label.qml Look.qml Opening.qml Part.qml)
list(TRANSFORM ecam_shared_qml PREPEND ${CMAKE_SOURCE_DIR}/plasma/lockscreen/contents/lockscreen/)
set(ecam_sddm_top metadata.desktop theme.conf preview.png)
list(TRANSFORM ecam_sddm_top PREPEND ${CMAKE_SOURCE_DIR}/plasma/sddm/)
# Someone's own settings, if there are any.
file(GLOB ecam_sddm_user CONFIGURE_DEPENDS ${CMAKE_SOURCE_DIR}/plasma/sddm/theme.conf.user)
add_custom_target(sddm_dir ALL
    COMMAND ${CMAKE_COMMAND} -E copy_directory ${CMAKE_SOURCE_DIR}/plasma/sddm/ui ${ecam_sddm}/ui
    COMMAND ${CMAKE_COMMAND} -E copy ${ecam_shared_qml} ${CMAKE_SOURCE_DIR}/plasma/package/contents/ui/Backdrop.qml ${ecam_sddm}/ui
    COMMAND ${CMAKE_COMMAND} -E copy ${ecam_sddm_top} ${ecam_sddm_user} ${ecam_sddm}
    COMMAND ${CMAKE_COMMAND} -E copy_directory ${CMAKE_SOURCE_DIR}/plasma/package/contents/fonts ${ecam_sddm}/fonts
    COMMAND ${CMAKE_COMMAND} -E copy_directory ${ecam_package}/contents/ui/ecam ${ecam_sddm}/ui/ecam
    VERBATIM)
add_dependencies(sddm_dir package_dir)

# The same as an archive, which System Settings can install. SDDM needs its themes
# in a system folder, and the settings page has the means to put them there.
add_custom_target(sddm-theme
    COMMAND tar -C ${CMAKE_BINARY_DIR} --transform=s,^sddm,ecam, --sort=name --owner=0 --group=0 --numeric-owner
        --mode=u=rwX,go=rX -czf ${CMAKE_BINARY_DIR}/ecam-sddm.tar.gz sddm
    COMMAND ${CMAKE_COMMAND} -E echo "Install this in System Settings: ${CMAKE_BINARY_DIR}/ecam-sddm.tar.gz"
    DEPENDS sddm_dir VERBATIM)

# The splash screens between login and desktop, optional as well: `install-splash`.
# Each style is one of its own, as System Settings chooses among them.
set(ecam_splash ${CMAKE_BINARY_DIR}/splash)
set(ecam_splash_shared Label.qml Look.qml)
list(TRANSFORM ecam_splash_shared PREPEND ${CMAKE_SOURCE_DIR}/plasma/lockscreen/contents/lockscreen/)
set(ecam_splash_styles status memo plain)
set(ecam_splash_make)
set(ecam_splash_install)
foreach(style IN LISTS ecam_splash_styles)
    set(from ${CMAKE_SOURCE_DIR}/plasma/splash/${style})
    set(to ${ecam_splash}/${style})
    # The usual one is called ECAM, and has the shortest id.
    set(id io.github.kyr4l.ecam.splash.${style})
    if(style STREQUAL "status")
        set(id io.github.kyr4l.ecam.splash)
    endif()
    list(APPEND ecam_splash_make
        COMMAND ${CMAKE_COMMAND} -E copy_directory ${CMAKE_SOURCE_DIR}/plasma/splash/contents ${to}/contents
        COMMAND ${CMAKE_COMMAND} -E copy ${from}/metadata.json ${to}
        COMMAND ${CMAKE_COMMAND} -E copy ${from}/Splash.qml ${ecam_splash_shared} ${to}/contents/splash
        COMMAND ${CMAKE_COMMAND} -E make_directory ${to}/contents/previews
        COMMAND ${CMAKE_COMMAND} -E copy ${from}/splash.png ${to}/contents/previews
        COMMAND ${CMAKE_COMMAND} -E copy_directory ${CMAKE_SOURCE_DIR}/plasma/package/contents/fonts ${to}/contents/fonts)
    list(APPEND ecam_splash_install
        COMMAND sh -c "kpackagetool6 -t Plasma/LookAndFeel -u '${to}' || kpackagetool6 -t Plasma/LookAndFeel -i '${to}'")
    install(DIRECTORY ${to}/ DESTINATION ${CMAKE_INSTALL_DATADIR}/plasma/look-and-feel/${id})
endforeach()
add_custom_target(splash_dir ALL ${ecam_splash_make} VERBATIM)
add_custom_target(install-splash ${ecam_splash_install}
    COMMAND ${CMAKE_COMMAND} -E echo "Now choose one in System Settings, Colors & Themes, Splash Screen."
    DEPENDS splash_dir VERBATIM)

# The Plasma look that goes with it, optional as well: `install-theme`.
add_custom_target(install-theme
    COMMAND ${CMAKE_SOURCE_DIR}/plasma/theme/install.sh VERBATIM)

# For distribution packages.
install(DIRECTORY ${ecam_package}/ DESTINATION ${CMAKE_INSTALL_DATADIR}/plasma/wallpapers/io.github.kyr4l.ecam)
install(DIRECTORY ${ecam_sddm}/ DESTINATION ${CMAKE_INSTALL_DATADIR}/sddm/themes/ecam)
