// A large text in the center of a page, with an icon and an optional button.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

ColumnLayout {
    id: hint
    property alias icon: iconItem.name
    property alias title: titleLabel.text
    property alias text: textLabel.text
    property alias buttonText: button.text
    signal clicked()

    width: Math.min(460, parent ? parent.width - 40 : 460)
    spacing: 12

    Icon {
        id: iconItem
        Layout.alignment: Qt.AlignHCenter
        size: 64
        opacity: 0.6
    }
    Label {
        id: titleLabel
        Layout.fillWidth: true
        horizontalAlignment: Text.AlignHCenter
        font.pointSize: Qt.application.font.pointSize * 1.6
        font.bold: true
        wrapMode: Text.Wrap
    }
    Label {
        id: textLabel
        Layout.fillWidth: true
        horizontalAlignment: Text.AlignHCenter
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
    }
    Button {
        id: button
        Layout.alignment: Qt.AlignHCenter
        visible: text !== ""
        highlighted: true
        onClicked: hint.clicked()
    }
}
