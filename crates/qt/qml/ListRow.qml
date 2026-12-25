// One row of a list: a title and a smaller text below it.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

ItemDelegate {
    id: row
    property string title
    property string subtitle

    Layout.fillWidth: true
    // For programs that read the screen to the user.
    Accessible.name: title + ", " + subtitle

    contentItem: ColumnLayout {
        spacing: 2
        Label {
            Layout.fillWidth: true
            text: row.title
            // Names such as "Dun & Bradstreet" are not HTML.
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
        }
        Label {
            Layout.fillWidth: true
            text: row.subtitle
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            opacity: 0.7
        }
    }
}
