// The "Forms" page: the website forms that the user did not submit yet.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import io.github.birdietx.Retract

Item {
    id: page
    required property Controller controller
    readonly property var forms: JSON.parse(controller.forms)
    signal opened(var form)

    Hint {
        anchors.centerIn: parent
        visible: !page.controller.isSetUp
        icon: "person"
        title: "Enter your details first"
        text: "A form needs your name, your email address, and the place where you live."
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
            title: "Website forms"

            ColumnLayout {
                anchors.fill: parent
                Label {
                    Layout.fillWidth: true
                    text: "Some brokers take requests only on their website. Retract finds these brokers "
                          + "and writes the text for you. You open each form and submit it yourself."
                    wrapMode: Text.Wrap
                }
                Button {
                    text: "Find forms"
                    highlighted: true
                    enabled: !page.controller.busy
                    onClicked: page.controller.findForms()
                }
            }
        }

        Label {
            text: page.forms.length === 0 ? "There are no forms to submit"
                  : "Not submitted yet: " + page.forms.length
            font.bold: true
        }
        ScrollView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            ListView {
                clip: true
                model: page.forms
                delegate: ListRow {
                    required property var modelData
                    width: ListView.view.width
                    title: modelData.title
                    subtitle: modelData.website
                    onClicked: page.opened(modelData)
                    Icon { name: "next" }
                }
            }
        }
    }
}
