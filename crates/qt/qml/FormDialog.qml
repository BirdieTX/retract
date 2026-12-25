// The dialog for one website form.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import io.github.birdietx.Retract

Dialog {
    id: dialog
    required property Controller controller
    property var form: ({ details: [] })
    // The label of the text that the user copied last.
    property string copied: ""

    function show(newForm) {
        form = newForm
        copied = ""
        openButton.text = "Open the form"
        open()
        scroll.contentItem.contentY = 0
    }

    function copy(label, value) {
        clipboard.text = value
        clipboard.selectAll()
        clipboard.copy()
        copied = label
    }

    title: form.title ?? ""
    anchors.centerIn: parent
    width: Math.min(640, parent.width - 40)
    height: parent.height - 40
    modal: true
    standardButtons: Dialog.Close

    // Qt Quick has no direct access to the clipboard. A text field does, so we
    // use one that nobody sees.
    TextEdit {
        id: clipboard
        visible: false
        textFormat: TextEdit.PlainText
    }

    // This text has a title on the left and a button on the right.
    component ActionRow: RowLayout {
        property alias title: titleLabel.text
        property alias subtitle: subtitleLabel.text
        Layout.fillWidth: true
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2
            Label { id: titleLabel; Layout.fillWidth: true; wrapMode: Text.Wrap }
            Label {
                id: subtitleLabel
                Layout.fillWidth: true
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                opacity: 0.7
            }
        }
    }

    ScrollView {
        id: scroll
        anchors.fill: parent
        contentWidth: availableWidth

        ColumnLayout {
            width: scroll.availableWidth
            spacing: 12

            GroupBox {
                Layout.fillWidth: true
                title: "1. Open the form"
                ColumnLayout {
                    anchors.fill: parent
                    Label {
                        Layout.fillWidth: true
                        text: "Make sure that the page is for privacy requests. Do not use a form to "
                              + "sign up or to start a trial."
                        wrapMode: Text.Wrap
                    }
                    Label {
                        Layout.fillWidth: true
                        visible: text !== ""
                        text: dialog.form.instructions ?? ""
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        font.bold: true
                    }
                    RowLayout {
                        Label {
                            Layout.fillWidth: true
                            text: dialog.form.url ?? ""
                            textFormat: Text.PlainText
                            wrapMode: Text.WrapAnywhere
                        }
                        Button {
                            id: openButton
                            highlighted: true
                            onClicked: {
                                if (!Qt.openUrlExternally(dialog.form.url))
                                    text = "No browser opened"
                            }
                        }
                    }
                }
            }

            GroupBox {
                Layout.fillWidth: true
                title: "2. Fill it in"
                ColumnLayout {
                    anchors.fill: parent
                    Label {
                        Layout.fillWidth: true
                        text: "Copy only what the form asks for. If you can choose, select “delete” "
                              + "and “do not sell or share”."
                        wrapMode: Text.Wrap
                    }
                    Repeater {
                        model: dialog.form.details
                        delegate: ActionRow {
                            id: detail
                            required property var modelData
                            title: modelData.label
                            subtitle: modelData.value
                            Button {
                                text: dialog.copied === detail.title ? "Copied" : "Copy"
                                Accessible.name: "Copy: " + detail.title
                                onClicked: dialog.copy(detail.title, detail.subtitle)
                            }
                        }
                    }
                    RowLayout {
                        Label { Layout.fillWidth: true; text: "Request text" }
                        Button {
                            text: dialog.copied === "text" ? "Copied" : "Copy"
                            Accessible.name: "Copy: Request text"
                            onClicked: dialog.copy("text", dialog.form.text)
                        }
                    }
                    TextArea {
                        Layout.fillWidth: true
                        readOnly: true
                        selectByMouse: true
                        textFormat: TextEdit.PlainText
                        wrapMode: TextEdit.Wrap
                        text: dialog.form.text ?? ""
                    }
                }
            }

            GroupBox {
                Layout.fillWidth: true
                title: "3. Tell Retract the result"
                ColumnLayout {
                    anchors.fill: parent
                    ActionRow {
                        title: "I submitted the form"
                        subtitle: "Moves the request to the Sent page. The broker must answer in time."
                        Button {
                            text: "Submitted"
                            highlighted: true
                            enabled: !dialog.controller.busy
                            onClicked: {
                                dialog.controller.markSubmitted(dialog.form.reference)
                                dialog.close()
                            }
                        }
                    }
                    ActionRow {
                        title: "The form wants a photo of your ID"
                        subtitle: "Close the form and do not send the photo. Retract tells you how to continue."
                        Button {
                            text: "Refuse"
                            enabled: !dialog.controller.busy
                            onClicked: {
                                dialog.controller.refuseId(dialog.form.reference)
                                dialog.close()
                            }
                        }
                    }
                    ActionRow {
                        title: "I do not want to use this form"
                        subtitle: "Skips this broker. You can end this on the Brokers page."
                        Button {
                            text: "Skip"
                            enabled: !dialog.controller.busy
                            onClicked: {
                                dialog.controller.skipBroker(dialog.form.title)
                                dialog.close()
                            }
                        }
                    }
                }
            }
        }
    }
}
