// The "Emails" page: write emails and list the ones that are not sent.
//
// The user sees "email", but the code says "letter", because the Python tool
// uses that word.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import io.github.birdietx.Retract

Item {
    id: page
    required property Controller controller
    readonly property var letters: JSON.parse(controller.letters)
    signal opened(var letter)

    Hint {
        anchors.centerIn: parent
        visible: !page.controller.isSetUp
        icon: "person"
        title: "Enter your details first"
        text: "An email needs your name, your email address, and the place where you live."
    }
    Hint {
        anchors.centerIn: parent
        visible: page.controller.isSetUp && !page.controller.hasBrokers
        icon: "search"
        title: "Download the broker list first"
        text: "You can do this on the Brokers page."
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 12
        visible: page.controller.isSetUp && page.controller.hasBrokers
        spacing: 12

        GroupBox {
            Layout.fillWidth: true
            title: "New emails"

            ColumnLayout {
                anchors.fill: parent
                Label {
                    Layout.fillWidth: true
                    text: "Retract writes to the next brokers on the list. It does not send them yet. "
                          + "Some companies possibly do not have your data yet, and an email gives them "
                          + "your name and email address."
                    wrapMode: Text.Wrap
                }
                RowLayout {
                    Label { text: "Number of emails" }
                    SpinBox {
                        id: limit
                        from: 1
                        to: 100
                        value: 20
                        editable: true
                        Accessible.name: "Number of emails"
                    }
                    Button {
                        text: "Write emails"
                        highlighted: true
                        enabled: !page.controller.busy
                        onClicked: page.controller.writeLetters(limit.value)
                    }
                }
            }
        }

        Label {
            text: page.letters.length === 0 ? "There are no emails to send"
                  : "Not sent yet: " + page.letters.length
            font.bold: true
        }
        ScrollView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            ListView {
                clip: true
                model: page.letters
                delegate: ListRow {
                    required property var modelData
                    width: ListView.view.width
                    title: modelData.title
                    subtitle: modelData.subtitle
                    onClicked: page.opened(modelData)
                    Icon { name: "next" }
                }
            }
        }
    }
}
