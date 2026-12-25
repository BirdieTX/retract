// The dialog that shows one request that is sent or removed.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import io.github.birdietx.Retract

Dialog {
    id: dialog
    required property Controller controller
    property var request: ({ history: [] })
    property bool isRemoved: false

    function show(newRequest, removed) {
        request = newRequest
        isRemoved = removed
        reply.text = ""
        showEmail.checked = false
        open()
        scroll.contentItem.contentY = 0
    }

    function date(seconds) {
        return new Date(seconds * 1000).toLocaleDateString(Qt.locale(), Locale.ShortFormat)
    }

    title: request.title ?? ""
    anchors.centerIn: parent
    width: Math.min(640, parent.width - 40)
    height: parent.height - 40
    modal: true
    standardButtons: Dialog.Close

    // This text has a title on the left and an action on the right.
    component ActionRow: RowLayout {
        property alias title: titleLabel.text
        property alias subtitle: subtitleLabel.text
        Layout.fillWidth: true
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2
            Label { id: titleLabel; Layout.fillWidth: true; wrapMode: Text.Wrap }
            Label { id: subtitleLabel; Layout.fillWidth: true; wrapMode: Text.Wrap; opacity: 0.7 }
        }
    }

    ScrollView {
        id: scroll
        anchors.fill: parent
        contentWidth: availableWidth

        ColumnLayout {
            width: scroll.availableWidth
            spacing: 12

            GridLayout {
                columns: 2
                columnSpacing: 12
                Label { text: "Status"; opacity: 0.7 }
                Label { Layout.fillWidth: true; text: dialog.request.status ?? ""; wrapMode: Text.Wrap }
                Label { text: "Sent"; opacity: 0.7; visible: sentDate.visible }
                Label { id: sentDate; visible: (dialog.request.sentAt ?? 0) !== 0; text: dialog.date(dialog.request.sentAt) }
                Label { text: "Answer due"; opacity: 0.7; visible: dueDate.visible }
                Label { id: dueDate; visible: (dialog.request.dueAt ?? 0) !== 0; text: dialog.date(dialog.request.dueAt) }
                Label { text: "Their reference"; opacity: 0.7; visible: theirs.visible }
                Label { id: theirs; visible: text !== ""; text: dialog.request.theirReference ?? ""; textFormat: Text.PlainText }
            }

            GroupBox {
                Layout.fillWidth: true
                visible: !dialog.isRemoved
                title: "Reply from the broker"
                ColumnLayout {
                    anchors.fill: parent
                    Label {
                        Layout.fillWidth: true
                        text: "Paste the text of the email. Retract reads it on this computer only."
                        wrapMode: Text.Wrap
                        opacity: 0.7
                    }
                    ScrollView {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 100
                        TextArea {
                            id: reply
                            textFormat: TextEdit.PlainText
                            wrapMode: TextEdit.Wrap
                            selectByMouse: true
                            placeholderText: "Paste the reply here"
                            Accessible.name: "Reply from the broker"
                            // Some styles draw no frame around this box.
                            background: Rectangle {
                                color: palette.base
                                border.color: palette.mid
                            }
                        }
                    }
                    Button {
                        Layout.alignment: Qt.AlignHCenter
                        text: "Read reply"
                        highlighted: true
                        enabled: reply.text.trim() !== "" && !dialog.controller.busy
                        onClicked: dialog.controller.readReply(dialog.request.reference, reply.text)
                    }
                }
            }

            GroupBox {
                Layout.fillWidth: true
                visible: !dialog.isRemoved
                title: "Correct the record"
                ColumnLayout {
                    anchors.fill: parent
                    ActionRow {
                        title: dialog.request.isForm ? "I did not submit this form"
                                                     : "I did not send this email"
                        subtitle: dialog.request.canUndo
                                  ? (dialog.request.isForm ? "Moves the form back to the Forms page"
                                                           : "Moves the email back to the Emails page")
                                  : "Not possible: Retract sent it, or there is a reply or a later email"
                        Button {
                            text: "Undo"
                            enabled: (dialog.request.canUndo ?? false) && !dialog.controller.busy
                            onClicked: {
                                dialog.controller.undoSent(dialog.request.reference, dialog.request.isForm)
                                dialog.close()
                            }
                        }
                    }
                    ActionRow {
                        title: "Remove this request"
                        subtitle: "Moves it to the removed requests. You can restore it."
                        Button {
                            text: "Remove"
                            enabled: !dialog.controller.busy
                            onClicked: {
                                dialog.controller.removeRequest(dialog.request.reference)
                                dialog.close()
                            }
                        }
                    }
                }
            }

            GroupBox {
                Layout.fillWidth: true
                visible: dialog.isRemoved
                title: "This request is removed"
                ColumnLayout {
                    anchors.fill: parent
                    ActionRow {
                        title: "Restore this request"
                        subtitle: "Do this if the broker writes to you again. Then you can paste the reply."
                        Button {
                            text: "Restore"
                            highlighted: true
                            enabled: !dialog.controller.busy
                            onClicked: {
                                dialog.controller.restoreRequest(dialog.request.reference)
                                dialog.close()
                            }
                        }
                    }
                    ActionRow {
                        title: "Delete permanently"
                        subtitle: "Retract can then write to this broker again"
                        Button {
                            text: "Delete…"
                            enabled: !dialog.controller.busy
                            onClicked: confirmDelete.open()
                        }
                    }
                }
            }

            GroupBox {
                Layout.fillWidth: true
                title: "History"
                ColumnLayout {
                    anchors.fill: parent
                    Repeater {
                        model: dialog.request.history
                        delegate: Label {
                            required property var modelData
                            Layout.fillWidth: true
                            text: modelData.date + "  " + modelData.text
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                        }
                    }
                    CheckBox {
                        id: showEmail
                        text: dialog.request.isForm ? "Show the text" : "Show the email"
                    }
                    TextArea {
                        Layout.fillWidth: true
                        visible: showEmail.checked
                        readOnly: true
                        textFormat: TextEdit.PlainText
                        wrapMode: TextEdit.Wrap
                        selectByMouse: true
                        text: dialog.request.subject + "\n\n" + dialog.request.body
                    }
                }
            }
        }
    }

    Dialog {
        id: confirmDelete
        anchors.centerIn: parent
        width: 400
        modal: true
        title: "Delete permanently?"
        // The standard buttons have no "Delete", so make our own.
        footer: DialogButtonBox {
            Button {
                text: "Cancel"
                DialogButtonBox.buttonRole: DialogButtonBox.RejectRole
            }
            Button {
                text: "Delete"
                DialogButtonBox.buttonRole: DialogButtonBox.AcceptRole
            }
        }
        onAccepted: {
            dialog.controller.deleteRemoved(dialog.request.reference)
            dialog.close()
        }
        Label {
            // Not "anchors.fill": the height of the dialog comes from this text.
            width: confirmDelete.availableWidth
            text: "Retract deletes the request and its history, and you cannot restore them. "
                  + "Retract can then write a new email to this broker."
            wrapMode: Text.Wrap
        }
    }
}
