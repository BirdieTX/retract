# Retract

A desktop application to take your personal data back from data brokers.

Data brokers are companies that collect and sell personal data. In many places,
the law lets you tell them to delete yours. Retract writes these requests, sends
them from your own email account, and helps you to follow the answers.

It is a graphical front end for
[f*ck_data_brokers.py](https://github.com/gary23w/f-ck_data_brokers), which writes
the deletion requests and reads the replies. This project is not affiliated
with f*ck_data_brokers.py.

> [!WARNING]
> **This is an early test version.** It is not fully tested yet. The emails are
> real and go to real companies, so read each one before you send it.

## Support f*ck_data_brokers.py!
I cannot emphasize enough that this application would not exist without all of the contributors to [f*ck_data_brokers.py](https://github.com/gary23w/f-ck_data_brokers) first and foremost. If you leave a star on this repository, be sure to leave one there as well and show them support for all of the work they have done, they did all the hard work for me.

<table>
  <tr>
    <td><img src="docs/screenshots/brokers-qt.png" alt="Brokers page with Qt framework for Windows and Linux (KDE Plasma)" width="400"></td>
    <td><img src="docs/screenshots/emails-qt.png" alt="Emails page with Qt framework for Windows and Linux (KDE Plasma)" width="400"></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/brokers.png" alt="Brokers page with GTK framework (Linux)" width="400"></td>
    <td><img src="docs/screenshots/emails.png" alt="Emails page with GTK framework (Linux)" width="400"></td>
  </tr>
</table>

## Features

- Downloads a list of data brokers from public registries.
- Writes an email for each broker that you select, referencing laws from the place where you live.
- Shows you each email, and sends it only when you click **Send**.
- Helps you with brokers that accept requests only on their website.
- Reads the replies from your mailbox, and shows which brokers are late.
- Works without access to your mailbox too: you copy the emails and paste the replies.

## Installation

### Windows 11
1. Download the zip file from the latest [release](https://github.com/BirdieTX/retract/releases/latest).
2. Extract the zip archive.
3. Launch `retract-qt.exe`.
4. Windows will show a warning that this application is from an unverified publisher. Click "More info" and "Run anyway".

### Linux (AppImage)
1. Download the AppImage file from the latest [release](https://github.com/BirdieTX/retract/releases/latest).
2. Right click the Retract AppImage file in your file manager and click Properties > Executable as program or Properties > Permissions > Allow executing file as a program. The exact steps might be different depending on  your distribution and desktop environment.
3. Alternativley, open a terminal and run this command in the directory the AppImage file is stored in: `chmod +x *.AppImage` (note that this makes all AppImages in the directory executable).
4. You can now run Retract by double-clicking the AppImage file in your file manager.

## Other installation options
### Fedora (COPR)
Retract is available in a COPR repository on Fedora Linux. In a terminal run:

```
sudo dnf copr enable birdietx/retract
```
Two versions of Retract are available on Fedora, one that uses the GTK framework and one that uses Qt. If you are using KDE Plasma or Budgie as your desktop environment, install `retract-qt` otherwise install `retract`.
```
sudo dnf in retract
```
or
```
sudo dnf in retract-qt
```
Install one or the other, installing both is redundant. Bother applications run the same tools on the backend.

## How to start

1. **Your details:** Enter your name, your email address and the place where you
   live, then save them.
2. **Email account (optional):** Connect it, so that Retract can send the emails
   and read the replies. Gmail, Yahoo and iCloud need an **app password**, not
   your usual password. Outlook.com, Hotmail and Live do not work here, but you
   can copy the emails.
3. **Brokers:** Download the list and select brokers.
4. **Emails:** Open an email, read it, and send it.
5. **Sent:** Check for replies here. A broker can take weeks to answer.

Each email gives your name and email address to that company. Some of them
possibly do not have your data yet.

## Your data

- Your details and your records stay on your computer. Retract has no server and
  no account.
- They are in `~/.local/share/retract` on Linux, and in
  `%LOCALAPPDATA%\retract` on Windows. These files are not encrypted.
- The password of your email account is only in the password manager of your
  system: GNOME Keyring, KWallet, or the Windows Credential Manager.
- The brokers get only the emails that you send, and what you type into their
  website forms.

## Report a problem

Please [open an issue](https://github.com/BirdieTX/retract/issues). Tell us your
system, the version of Retract, and what you did before the problem.

**Everyone can read an issue.** Remove your name, your email address and other
personal data from texts and screenshots first.

## To do:

- AppImage does not support dark theming in GNOME (KDE Plasma works fine).
- Clean up instructions for setting an app password for GMail.
- Add the ability to mass send out emails with a single button press to all brokers (or at least a lot of them).
- Add templates to the issue tracker.
- Add SimpleLogin support.

## AI assistance

Parts of this project were written with the help of Claude, an AI assistant
from Anthropic. This includes code, packaging files, and documentation.

**I review all AI-assisted changes before I merge them.** I also test the
changes before each release, and I am responsible for this project. If you
find a problem, please open an issue.

## License

[f*ck_data_brokers.py](https://github.com/gary23w/f-ck_data_brokers) uses an MIT license while Retract falls under [Apache License 2.0](LICENSE).
