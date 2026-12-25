// The dialog that shows one email that is not sent.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import io.github.birdietx.Retract

Dialog {
    id: dialog
    required property Controller controller
    property var letter: ({})

    // The controller calls this with the data from `view::letter`.
    function show(newLetter) {
        letter = newLetter
        note.text = letter.note
        note.failed = false
        mainButton.text = letter.direct ? "Send…" : "Copy and open email app"
        open()
        // Start at the top of the text.
        scroll.contentItem.contentY = 0
    }

    // The controller calls this after `sendLetter`.
    function finish(error) {
        mainButton.text = "Send…"
        note.text = error
        note.failed = true
        if (error === "")
            close()
    }

    title: letter.title ?? ""
    anchors.centerIn: parent
    width: Math.min(640, parent.width - 40)
    height: parent.height - 40
    modal: true

    // Qt Quick has no direct access to the clipboard. A text field does, so we
    // use one that nobody sees.
    TextEdit {
        id: clipboard
        visible: false
        textFormat: TextEdit.PlainText
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 12

        ScrollView {
            id: scroll
            Layout.fillWidth: true
            Layout.fillHeight: true
            TextArea {
                readOnly: true
                textFormat: TextEdit.PlainText
                wrapMode: TextEdit.Wrap
                selectByMouse: true
                text: dialog.letter.header + "\n\n" + dialog.letter.body
            }
        }
        Label {
            id: note
            // True when the text is an error.
            property bool failed: false
            Layout.fillWidth: true
            visible: text !== ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.bold: failed
        }
        RowLayout {
            Button {
                id: mainButton
                Layout.fillWidth: true
                highlighted: true
                enabled: !dialog.controller.busy
                onClicked: {
                    if (dialog.letter.direct) {
                        question.open()
                        return
                    }
                    // The email app needs the text, so copy it first.
                    clipboard.text = dialog.letter.body
                    clipboard.selectAll()
                    clipboard.copy()
                    text = Qt.openUrlExternally(dialog.letter.link)
                        ? "Copied: paste it in the email" : "Copied, but no email app opened"
                }
            }
            Button {
                Layout.fillWidth: true
                text: "Mark as sent"
                enabled: !dialog.controller.busy
                onClicked: {
                    dialog.controller.markSent(dialog.letter.mark)
                    dialog.close()
                }
            }
            Button {
                text: "Close"
                onClicked: dialog.close()
            }
        }
    }

    Dialog {
        id: question
        parent: Overlay.overlay
        title: "Send this email to " + dialog.letter.title + "?"
        anchors.centerIn: parent
        width: 460
        modal: true
        Label {
            width: question.availableWidth
            text: dialog.letter.question ?? ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
        }
        footer: DialogButtonBox {
            Button { text: "Send"; DialogButtonBox.buttonRole: DialogButtonBox.AcceptRole }
            Button { text: "Cancel"; DialogButtonBox.buttonRole: DialogButtonBox.RejectRole }
        }
        onAccepted: {
            note.text = ""
            mainButton.text = "Sending…"
            dialog.controller.sendLetter(dialog.letter.mark)
        }
    }
}
