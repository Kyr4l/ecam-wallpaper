pragma Singleton
import QtQuick

// What has been typed so far. Every screen has a lock screen of its own, and
// the pointer may move on to another one while typing.
QtObject {
    property string password
}
