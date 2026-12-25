// The dialog that shows one email that is not sent.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import io.github.birdietx.Retract

Dialog {
    id: dialog
    required property Controller controller
    property var letter: ({})

    function show(newLetter) {
        letter = newLetter
        openButton.text = "Copy and open email app"
        open()
        // Start at the top of the text.
        scroll.contentItem.contentY = 0
    }

    // The controller calls this when it has the link for `openMail`.
    function openLink(link) {
        openButton.text = Qt.openUrlExternally(link)
            ? "Copied: paste it in the email" : "Copied, but no email app opened"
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
                text: "To: " + dialog.letter.to + "\nSubject: " + dialog.letter.subject
                      + "\n\n" + dialog.letter.body
            }
        }
        RowLayout {
            Button {
                id: openButton
                Layout.fillWidth: true
                highlighted: true
                onClicked: {
                    // The email app needs the text, so copy it first.
                    clipboard.text = dialog.letter.body
                    clipboard.selectAll()
                    clipboard.copy()
                    dialog.controller.openMail(dialog.letter.mark)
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
}
