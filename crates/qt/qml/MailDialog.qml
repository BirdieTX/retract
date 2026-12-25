// The "Email account" dialog.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import io.github.birdietx.Retract

Dialog {
    id: dialog
    required property Controller controller
    readonly property var mail: JSON.parse(controller.mail)

    // The controller calls this when `mail` has the data.
    function show() {
        password.text = ""
        problem.text = ""
        open()
    }

    // The controller calls this after `connectMail`.
    function finish(error) {
        problem.text = error
        if (error === "") {
            password.text = ""
            close()
        }
    }

    title: "Email account"
    anchors.centerIn: parent
    width: 460
    modal: true

    ColumnLayout {
        width: dialog.availableWidth
        spacing: 8

        Label {
            Layout.fillWidth: true
            text: dialog.mail.email ?? ""
            textFormat: Text.PlainText
            font.bold: true
            elide: Text.ElideRight
        }
        Label {
            Layout.fillWidth: true
            text: dialog.mail.connected
                  ? "This account is connected. The password is in the password manager of your system."
                  : (dialog.mail.help ?? "")
            wrapMode: Text.Wrap
        }

        ColumnLayout {
            Layout.fillWidth: true
            visible: (dialog.mail.possible ?? false) && !dialog.mail.connected
            spacing: 8

            Label { text: "IMAP server"; visible: imap.visible }
            TextField {
                id: imap
                Layout.fillWidth: true
                visible: dialog.mail.needsServers ?? false
                placeholderText: "imap.example.com"
                Accessible.name: "IMAP server"
            }
            Label { text: "SMTP server"; visible: smtp.visible }
            TextField {
                id: smtp
                Layout.fillWidth: true
                visible: dialog.mail.needsServers ?? false
                placeholderText: "smtp.example.com"
                Accessible.name: "SMTP server"
            }
            Label { text: "Password" }
            TextField {
                id: password
                Layout.fillWidth: true
                echoMode: TextInput.Password
                Accessible.name: "Password"
            }
            Label {
                Layout.fillWidth: true
                text: "Retract keeps the password in the password manager of your system, "
                      + "and gives it only to your mail server."
                wrapMode: Text.Wrap
                opacity: 0.7
            }
        }
        Label {
            id: problem
            Layout.fillWidth: true
            visible: text !== ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.bold: true
        }

        RowLayout {
            Layout.alignment: Qt.AlignRight
            BusyIndicator {
                Layout.preferredHeight: 28
                Layout.preferredWidth: 28
                visible: running
                running: dialog.controller.busy
            }
            Button {
                text: "Connect"
                visible: (dialog.mail.possible ?? false) && !dialog.mail.connected
                highlighted: true
                enabled: password.text !== "" && !dialog.controller.busy
                onClicked: {
                    problem.text = ""
                    dialog.controller.connectMail(password.text, smtp.text, imap.text)
                }
            }
            Button {
                text: "Remove the password"
                visible: dialog.mail.connected ?? false
                enabled: !dialog.controller.busy
                onClicked: {
                    dialog.controller.disconnectMail()
                    dialog.close()
                }
            }
            Button {
                text: "Close"
                onClicked: dialog.close()
            }
        }
    }
}
