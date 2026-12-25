// The window. It shows one of three views: "starting", "error" or the pages.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import io.github.birdietx.Retract

ApplicationWindow {
    id: window
    title: "Retract"
    width: 760
    height: 700
    minimumWidth: 480
    minimumHeight: 420
    visible: true

    // Each icon is there for a dark and a light background. See `build.rs`.
    readonly property string iconFolder: palette.window.hslLightness < 0.5 ? "qrc:/icons/light/"
                                                                          : "qrc:/icons/dark/"

    // The object from src/controller.rs. Each page gets it as `controller`.
    Controller {
        id: app
        onMessage: (text, removed) => messageBar.show(text, removed)
        onLetterOpened: (info) => emailDialog.show(JSON.parse(info))
        onLetterSent: (error) => emailDialog.finish(error)
        onAccountOffered: accountDialog.open()
        onMailLoaded: mailDialog.show()
        onMailConnected: (error) => mailDialog.finish(error)
        onReplyRead: (ok, text) => {
            if (ok)
                requestDialog.close()
            replyDialog.title = ok ? "What the reply means" : "Cannot read the reply"
            replyDialog.message = text
            replyDialog.open()
        }
        onIdRefused: (text) => {
            replyDialog.title = "Do not send your ID"
            replyDialog.message = text
            replyDialog.open()
        }
        onPhaseChanged: {
            // A dialog must not stay on top of the error view.
            if (phase !== "ready") {
                emailDialog.close()
                formDialog.close()
                mailDialog.close()
                requestDialog.close()
            }
            if (phase === "ready")
                noticeDialog.show(JSON.parse(app.notice()))
        }
    }

    component PageButton: TabButton {
        // The name of an icon in `build.rs`.
        required property string name
        icon.source: window.iconFolder + name + ".svg"
        icon.width: 16
        icon.height: 16
        icon.color: "transparent" // Keeps the color of the file.
    }

    Component.onCompleted: app.start()

    BusyIndicator {
        anchors.centerIn: parent
        running: app.phase === "starting"
    }

    Hint {
        anchors.centerIn: parent
        visible: app.phase === "error"
        icon: "error"
        title: "Retract cannot continue"
        text: app.errorText
        buttonText: "Try again"
        onClicked: app.start()
    }

    ColumnLayout {
        anchors.fill: parent
        visible: app.phase === "ready"
        spacing: 0

        RowLayout {
            spacing: 0
            TabBar {
                id: tabs
                Layout.fillWidth: true
                PageButton { text: "Your details"; name: "person" }
                PageButton { text: "Brokers"; name: "search" }
                PageButton { text: "Emails"; name: "mail" }
                PageButton { text: "Forms"; name: "form" }
                PageButton { text: "Sent"; name: "send" }
            }
            ToolButton {
                text: "About"
                icon.source: window.iconFolder + "about.svg"
                icon.width: 16
                icon.height: 16
                icon.color: "transparent"
                onClicked: aboutDialog.open()
            }
        }
        StackLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            currentIndex: tabs.currentIndex

            DetailsPage { controller: app }
            BrokersPage { controller: app }
            EmailsPage {
                controller: app
                onOpened: (letter) => app.openLetter(letter.mark)
            }
            FormsPage {
                controller: app
                onOpened: (form) => formDialog.show(form)
            }
            SentPage {
                controller: app
                onOpened: (request, isRemoved) => requestDialog.show(request, isRemoved)
            }
        }
    }

    // A message at the bottom of the window. It closes by itself.
    footer: ToolBar {
        id: messageBar
        visible: false
        property string removed: ""

        function show(text, removedReference) {
            messageText.text = text
            removed = removedReference
            visible = true
            // Give the user more time if there is an "Undo" button.
            messageTimer.interval = removed === "" ? 5000 : 10000
            messageTimer.restart()
        }

        Timer {
            id: messageTimer
            onTriggered: messageBar.visible = false
        }
        RowLayout {
            anchors.fill: parent
            Label {
                id: messageText
                Layout.fillWidth: true
                Layout.margins: 8
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
            }
            Button {
                text: "Undo"
                visible: messageBar.removed !== ""
                onClicked: {
                    messageBar.visible = false
                    app.restoreRequest(messageBar.removed)
                }
            }
            ToolButton {
                text: "Close"
                onClicked: messageBar.visible = false
            }
        }
    }

    EmailDialog {
        id: emailDialog
        controller: app
    }
    FormDialog {
        id: formDialog
        controller: app
    }
    RequestDialog {
        id: requestDialog
        controller: app
    }
    MailDialog {
        id: mailDialog
        controller: app
    }
    AboutDialog {
        id: aboutDialog
        controller: app
    }
    // Tells the user that this is an early test version.
    Dialog {
        id: noticeDialog
        function show(notice) {
            if (notice === null)
                return
            title = notice.title
            noticeText.text = notice.text
            open()
        }
        anchors.centerIn: parent
        width: 460
        modal: true
        Label {
            id: noticeText
            width: noticeDialog.availableWidth
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
        }
        footer: DialogButtonBox {
            Button { text: "Continue"; DialogButtonBox.buttonRole: DialogButtonBox.AcceptRole }
            Button {
                text: "Report a problem"
                DialogButtonBox.buttonRole: DialogButtonBox.HelpRole
            }
            onHelpRequested: {
                Qt.openUrlExternally(app.issues)
                noticeDialog.close()
            }
        }
        onClosed: app.noticeClosed()
    }
    // The user sees this after "Save", not before: the account needs the saved
    // email address.
    Dialog {
        id: accountDialog
        title: "Connect your email account?"
        anchors.centerIn: parent
        width: 460
        modal: true
        Label {
            width: accountDialog.availableWidth
            text: "Your details are saved. Retract can send your emails and read the replies "
                  + "through " + (JSON.parse(app.mail).email ?? "") + ". You can also do this later, "
                  + "at the bottom of this page."
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
        }
        footer: DialogButtonBox {
            Button { text: "Set up…"; DialogButtonBox.buttonRole: DialogButtonBox.AcceptRole }
            Button { text: "Not now"; DialogButtonBox.buttonRole: DialogButtonBox.RejectRole }
        }
        onAccepted: app.loadMail()
    }
    Dialog {
        id: replyDialog
        property alias message: replyText.text
        anchors.centerIn: parent
        width: 440
        modal: true
        standardButtons: Dialog.Close
        Label {
            id: replyText
            // Not "anchors.fill": the height of the dialog comes from this text.
            width: replyDialog.availableWidth
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
        }
    }
}
