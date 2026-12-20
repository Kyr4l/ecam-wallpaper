import QtQuick
import "ecam"

// The gauges and messages. A file of its own, as it needs ECAM's plugin: should
// that not load, the login works without it.
EcamDisplay {
    running: visible
}
