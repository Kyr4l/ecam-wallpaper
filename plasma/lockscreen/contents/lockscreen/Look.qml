pragma Singleton
import QtQuick

// The colours and the font of the displays; see `crates/ecam-core/src/palette.rs`.
QtObject {
    /// The settings of the ECAM wallpaper, if that is the one in use.
    property var configuration: null
    readonly property int theme: configuration?.Theme ?? 0
    readonly property var colors: theme === 4
        ? [configuration.ColorText, configuration.ColorLines, configuration.ColorNormal, configuration.ColorUnits]
        : [["#f1f4f5", "#c9d1d6", "#2fe35b", "#3fd8f5"], ["#dfe3da", "#aeb5a8", "#6fd36a", "#6cc3d6"],
           ["#f1f4f5", "#8fa3b0", "#d5ecff", "#7fb6ff"], ["#b98a80", "#7d5a53", "#d0705f", "#a8786e"]][theme] ?? ["white", "white", "white", "white"]

    readonly property color white: colors[0]
    readonly property color line: colors[1]
    readonly property color green: colors[2]
    readonly property color cyan: colors[3]
    readonly property color amber: theme === 4 ? configuration.ColorCaution : "#ff9d26"
    readonly property color grey: "#9aa6ad"
    readonly property color dim: "#59656c"
    readonly property color track: "#29343a"
    readonly property string font: loader.status === FontLoader.Ready ? loader.name : "monospace"

    readonly property FontLoader loader: FontLoader {
        source: "../fonts/B612Mono-Regular.ttf"
    }
}
