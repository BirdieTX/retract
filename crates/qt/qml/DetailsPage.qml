// The "Your details" page.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import io.github.birdietx.Retract

ScrollView {
    id: page
    required property Controller controller
    readonly property var places: JSON.parse(controller.places)
    readonly property var mail: JSON.parse(controller.mail)
    contentWidth: availableWidth

    // Fill in the form when the controller has the saved details.
    function load() {
        const saved = JSON.parse(controller.details)
        nameField.text = saved.name ?? ""
        emailField.text = saved.email ?? ""
        cityField.text = saved.city ?? ""
        regionField.text = saved.region ?? ""
        countryField.text = saved.country ?? ""
        // -1 means that no place is selected.
        placeBox.currentIndex = places.findIndex(place => place.code === saved.place)
        placeBox.editText = placeBox.currentText
    }
    Component.onCompleted: load()
    Connections {
        target: page.controller
        function onDetailsChanged() { page.load() }
    }

    ColumnLayout {
        width: page.availableWidth
        spacing: 12

        GroupBox {
            Layout.fillWidth: true
            Layout.margins: 12
            title: "About you"

            ColumnLayout {
                anchors.fill: parent
                Label {
                    Layout.fillWidth: true
                    text: "Each email contains these details, so that a broker can find you."
                    wrapMode: Text.Wrap
                    opacity: 0.7
                }
                Label { text: "Full legal name" }
                TextField { id: nameField; Layout.fillWidth: true; Accessible.name: "Full legal name" }
                Label { text: "Email address" }
                TextField { id: emailField; Layout.fillWidth: true; Accessible.name: "Email address" }
                Label { text: "Where you live" }
                ComboBox {
                    id: placeBox
                    Layout.fillWidth: true
                    model: page.places
                    textRole: "name"
                    currentIndex: -1
                    // The list is long, so let the user type the name too.
                    editable: true
                    selectTextByMouse: true
                    Accessible.name: "Where you live"

                    // The place whose name is in the box, or -1. Do not use
                    // `currentIndex`: it can be an older selection while the
                    // user types, and a wrong place gives the wrong law.
                    readonly property int typedIndex:
                        page.places.findIndex(place =>
                            place.name.toLowerCase() === editText.trim().toLowerCase())
                }
                Label {
                    Layout.fillWidth: true
                    text: placeBox.typedIndex < 0 && placeBox.editText !== ""
                          ? "Select a place from the list."
                          : "Type or select a place. This selects the law that your emails use."
                    wrapMode: Text.Wrap
                    opacity: 0.7
                }
            }
        }

        GroupBox {
            Layout.fillWidth: true
            Layout.leftMargin: 12
            Layout.rightMargin: 12
            title: "Location (optional)"

            ColumnLayout {
                anchors.fill: parent
                Label {
                    Layout.fillWidth: true
                    text: "If you enter these, each email contains them too."
                    wrapMode: Text.Wrap
                    opacity: 0.7
                }
                Label { text: "City or town" }
                TextField { id: cityField; Layout.fillWidth: true; Accessible.name: "City or town" }
                Label { text: "State, province or county" }
                TextField { id: regionField; Layout.fillWidth: true; Accessible.name: "State, province or county" }
                Label { text: "Country" }
                TextField { id: countryField; Layout.fillWidth: true; Accessible.name: "Country" }
            }
        }

        Button {
            Layout.alignment: Qt.AlignHCenter
            Layout.bottomMargin: 12
            text: "Save"
            highlighted: true
            enabled: !page.controller.busy && nameField.text.trim() !== ""
                     && emailField.text.trim() !== "" && placeBox.typedIndex >= 0
            onClicked: page.controller.saveDetails(
                nameField.text, emailField.text, page.places[placeBox.typedIndex].code,
                cityField.text, regionField.text, countryField.text)
        }

        // The account needs the saved email address, so it comes after "Save",
        // and it is visible only when there is one.
        GroupBox {
            Layout.fillWidth: true
            Layout.leftMargin: 12
            Layout.rightMargin: 12
            Layout.bottomMargin: 12
            visible: page.controller.isSetUp
            title: "Sending and replies"

            ColumnLayout {
                anchors.fill: parent
                Label {
                    Layout.fillWidth: true
                    text: "Retract can send the emails and read the replies through your own mailbox."
                    wrapMode: Text.Wrap
                    opacity: 0.7
                }
                RowLayout {
                    Label {
                        Layout.fillWidth: true
                        text: (page.mail.email ?? "")
                              + (page.mail.connected ? "\nConnected" : "\nNot connected")
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                    }
                    Button {
                        text: page.mail.connected ? "Change…" : "Set up…"
                        enabled: !page.controller.busy
                        onClicked: page.controller.loadMail()
                    }
                }
            }
        }
    }
}
