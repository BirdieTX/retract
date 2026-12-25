// The "Brokers" page: download the list and search it.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import io.github.birdietx.Retract

Item {
    id: page
    required property Controller controller
    readonly property var found: JSON.parse(controller.brokers)

    Hint {
        anchors.centerIn: parent
        visible: !page.controller.hasBrokers && !page.controller.downloading
        title: "No broker list"
        text: "The list comes from public registries. Retract sends none of your details."
        buttonText: "Download the list"
        onClicked: page.controller.downloadBrokers()
    }

    ColumnLayout {
        anchors.centerIn: parent
        visible: page.controller.downloading
        BusyIndicator {
            Layout.alignment: Qt.AlignHCenter
            running: page.controller.downloading
        }
        Label { text: "Downloading the list. This can take a minute." }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 12
        visible: page.controller.hasBrokers && !page.controller.downloading
        spacing: 12

        RowLayout {
            TextField {
                id: search
                Layout.fillWidth: true
                placeholderText: "Search by name"
                // Wait until the user stops typing for a moment.
                onTextChanged: searchTimer.restart()
            }
            Timer {
                id: searchTimer
                interval: 150
                onTriggered: page.controller.findBrokers(search.text)
            }
            Button {
                text: "Update the list"
                onClicked: page.controller.downloadBrokers()
            }
        }
        Label {
            Layout.fillWidth: true
            text: page.found.count
            wrapMode: Text.Wrap
        }
        ScrollView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            ListView {
                clip: true
                model: page.found.rows
                delegate: ListRow {
                    required property var modelData
                    width: ListView.view.width
                    title: modelData.title
                    subtitle: modelData.subtitle
                    // These rows only show data, so a click does nothing.
                    hoverEnabled: false
                    down: false
                }
            }
        }
    }
}
