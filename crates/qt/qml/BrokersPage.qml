// The "Brokers" page: download the list, search it, and select brokers.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import io.github.birdietx.Retract

Item {
    id: page
    required property Controller controller
    readonly property var found: JSON.parse(controller.brokers)
    // A new model moves the list to its start, so go back to the old position.
    onFoundChanged: {
        const position = list.contentY
        list.model = found.rows
        list.forceLayout()
        list.contentY = Math.max(0, Math.min(position, list.contentHeight - list.height))
    }

    Hint {
        anchors.centerIn: parent
        visible: !page.controller.hasBrokers && !page.controller.downloading
        icon: "download"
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
                onTextChanged: {
                    list.contentY = 0
                    searchTimer.restart()
                }
            }
            Timer {
                id: searchTimer
                interval: 150
                onTriggered: page.controller.findBrokers(search.text)
            }
            Button {
                text: "Update the list"
                icon.source: (ApplicationWindow.window?.iconFolder ?? "qrc:/icons/dark/") + "refresh.svg"
                icon.width: 16
                icon.height: 16
                icon.color: "transparent" // Keeps the color of the file.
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
                id: list
                clip: true
                delegate: ListRow {
                    id: row
                    required property var modelData
                    width: ListView.view.width
                    // Leave space for the scroll bar.
                    rightPadding: 20
                    title: modelData.title
                    subtitle: modelData.subtitle
                    // A click on the text does nothing. The buttons do.
                    hoverEnabled: false
                    down: false
                    Button {
                        text: "Write email"
                        visible: row.modelData.canWrite
                        enabled: !page.controller.busy
                        onClicked: page.controller.writeLetter(row.modelData.title)
                    }
                    Button {
                        text: "Prepare form"
                        visible: row.modelData.canWriteForm
                        enabled: !page.controller.busy
                        onClicked: page.controller.writeForm(row.modelData.title)
                    }
                    Button {
                        text: "Skip"
                        visible: row.modelData.canSkip
                        enabled: !page.controller.busy
                        onClicked: page.controller.skipBroker(row.modelData.title)
                    }
                    Button {
                        text: "Stop skipping"
                        visible: row.modelData.canStopSkipping
                        enabled: !page.controller.busy
                        onClicked: page.controller.stopSkipping(row.modelData.title)
                    }
                }
            }
        }
    }
}
