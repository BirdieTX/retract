// One row of a list: a title, a smaller text below it, and optional buttons.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

ItemDelegate {
    id: row
    property string title
    property string subtitle
    // The items inside a ListRow go to its right side.
    default property alias actions: buttons.data

    Layout.fillWidth: true
    // For programs that read the screen to the user.
    Accessible.name: title + ", " + subtitle

    contentItem: RowLayout {
        spacing: 6
        ColumnLayout {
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
        RowLayout { id: buttons; spacing: 6 }
    }
}
