import QtQuick

QtObject {
    property int busType
    property string watchedService
    readonly property bool registered: Bus.closing
}
