import QtQuick
import org.kde.plasma.private.battery

// The battery, for where no gauges show it.
Label {
    color: Look.green
    visible: battery.hasInternalBatteries
    text: "BAT " + battery.percent + " %" + (battery.pluggedIn ? "  EXT PWR" : "")

    BatteryControlModel {
        id: battery
    }
}
