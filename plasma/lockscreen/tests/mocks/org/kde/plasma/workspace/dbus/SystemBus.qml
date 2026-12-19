pragma Singleton
import QtQuick

// Writes down what it is asked for, and does none of it.
QtObject {
    function asyncCall(message, resolve, reject) {
        Bus.calls.push(message.member + " " + message.arguments);
        (Bus.refuses ? reject : resolve)();
    }
}
