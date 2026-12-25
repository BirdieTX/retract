// The "Sent" page: the sent requests, the late ones, and the removed ones.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import io.github.birdietx.Retract

Item {
    id: page
    required property Controller controller
    readonly property var sent: JSON.parse(controller.sent)
    readonly property var removed: JSON.parse(controller.removed)
    readonly property var complaints: JSON.parse(controller.complaints)
    signal opened(var request, bool isRemoved)

    function subtitle(request) {
        if (request.dueAt === 0)
            return request.status
        const date = new Date(request.dueAt * 1000).toLocaleDateString(Qt.locale(), Locale.ShortFormat)
        return request.status + "\n" + (request.late ? "Late since " : "Answer due ") + date
    }

    Hint {
        anchors.centerIn: parent
        visible: page.sent.length === 0 && page.removed.length === 0
        title: "No sent requests"
        text: "When you mark an email as sent, it moves to this page."
    }

    ScrollView {
        id: scroll
        anchors.fill: parent
        visible: page.sent.length > 0 || page.removed.length > 0
        contentWidth: availableWidth

        ColumnLayout {
            width: scroll.availableWidth
            spacing: 12

            RowLayout {
                Layout.margins: 12
                Label {
                    Layout.fillWidth: true
                    text: "Write a reminder to each broker that did not answer in time"
                    wrapMode: Text.Wrap
                }
                Button {
                    text: "Check for late answers"
                    enabled: !page.controller.busy
                    onClicked: page.controller.checkLate()
                }
            }

            GroupBox {
                Layout.fillWidth: true
                Layout.leftMargin: 12
                Layout.rightMargin: 12
                visible: page.complaints.length > 0
                title: "You can complain about these brokers"
                ColumnLayout {
                    anchors.fill: parent
                    Repeater {
                        model: page.complaints
                        // Not a ListRow: the user must be able to copy the
                        // web address from this text.
                        delegate: TextEdit {
                            required property var modelData
                            Layout.fillWidth: true
                            Layout.bottomMargin: 8
                            text: modelData.title + "\n" + modelData.subtitle
                            textFormat: TextEdit.PlainText
                            color: palette.windowText
                            readOnly: true
                            selectByMouse: true
                            wrapMode: TextEdit.Wrap
                        }
                    }
                }
            }

            GroupBox {
                Layout.fillWidth: true
                Layout.leftMargin: 12
                Layout.rightMargin: 12
                visible: page.sent.length > 0
                title: "Sent requests: " + page.sent.length
                ColumnLayout {
                    anchors.fill: parent
                    spacing: 0
                    Repeater {
                        model: page.sent
                        delegate: ListRow {
                            required property var modelData
                            title: modelData.title
                            subtitle: page.subtitle(modelData)
                            onClicked: page.opened(modelData, false)
                        }
                    }
                }
            }

            GroupBox {
                Layout.fillWidth: true
                Layout.leftMargin: 12
                Layout.rightMargin: 12
                Layout.bottomMargin: 12
                visible: page.removed.length > 0
                title: "Removed requests: " + page.removed.length
                ColumnLayout {
                    anchors.fill: parent
                    spacing: 0
                    Label {
                        Layout.fillWidth: true
                        text: "Retract does not write to these brokers. You can restore a request."
                        wrapMode: Text.Wrap
                        opacity: 0.7
                    }
                    Repeater {
                        model: page.removed
                        delegate: ListRow {
                            required property var modelData
                            title: modelData.title
                            // A removed request has no deadline.
                            subtitle: modelData.status
                            onClicked: page.opened(modelData, true)
                            // If anyone actually ends up reading this, enjoy my fun
                            // little staircase of closing brackets.
                            //
                            // PS; this is Bjarne Stroustrup's fault for making C++.
                        }
                    }
                }
            }
        }
    }
}
