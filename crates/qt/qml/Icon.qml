// One small icon in the text color of the desktop.
//
// A standard Image cannot change the color of its file, and then a dark icon is
// invisible on a dark background. The icon of a button can, so this is a button
// that the user cannot click.

import QtQuick
import QtQuick.Controls

ToolButton {
    // The name of a file in `icons.qrc`, for example "mail".
    property string name
    property int size: 16

    enabled: false
    background: null
    padding: 0
    display: AbstractButton.IconOnly
    icon.source: name === "" ? "" : "qrc:/icons/" + name + ".svg"
    icon.width: size
    icon.height: size
    icon.color: palette.active.windowText
    // The text next to the icon says the same, so a screen reader ignores it.
    Accessible.ignored: true
}
