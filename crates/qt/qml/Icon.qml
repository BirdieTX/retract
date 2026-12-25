// One small icon.

import QtQuick
import QtQuick.Controls

Image {
    // The name of an icon in `build.rs`, for example "mail".
    property string name
    property int size: 16

    source: name === "" || !ApplicationWindow.window
            ? "" : ApplicationWindow.window.iconFolder + name + ".svg"
    sourceSize: Qt.size(size, size)
    // The text next to the icon says the same, so a screen reader ignores it.
    Accessible.ignored: true
}
