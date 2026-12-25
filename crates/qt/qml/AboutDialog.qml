// The "About" dialog.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import io.github.birdietx.Retract

Dialog {
    id: dialog
    required property Controller controller

    title: "About Retract"
    anchors.centerIn: parent
    width: Math.min(560, parent.width - 40)
    height: Math.min(560, parent.height - 40)
    modal: true
    standardButtons: Dialog.Close

    ColumnLayout {
        anchors.fill: parent
        spacing: 12

        Image {
            Layout.alignment: Qt.AlignHCenter
            source: "qrc:/icons/retract.svg"
            sourceSize: Qt.size(96, 96)
        }
        Label {
            Layout.alignment: Qt.AlignHCenter
            text: "Retract " + Qt.application.version
            font.bold: true
            font.pointSize: Qt.application.font.pointSize * 1.4
        }
        Label {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            text: "Take your personal data back from data brokers.\nBy Birdie. Apache License 2.0."
            wrapMode: Text.Wrap
        }
        Button {
            Layout.alignment: Qt.AlignHCenter
            text: "Report a problem"
            onClicked: Qt.openUrlExternally(dialog.controller.issues)
        }
        // The authors of the back end require that we show their license.
        Label {
            Layout.fillWidth: true
            text: "Retract contains f*ck_data_brokers " + dialog.controller.backendVersion + ":"
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
        }
        ScrollView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            TextArea {
                readOnly: true
                textFormat: TextEdit.PlainText
                wrapMode: TextEdit.Wrap
                selectByMouse: true
                text: dialog.controller.backendLicense
            }
        }
    }
}
