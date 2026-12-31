# StickyCraft

[Deutsch](README.md) · **English** · [Installation](#installation) · [Keyboard shortcuts](#keyboard-shortcuts) · [Backups and privacy](#backups-and-privacy) · [MIT License](LICENSE)

**Color-coded sticky notes for Windows 10 and 11 (x64).** Keep a checklist on top of other windows, pin a reminder, or capture part of your screen in a new note. StickyCraft runs offline, and all features are free. You can use it without Microsoft Office or an online account.

The interface is in German. This guide uses the labels you will see on screen.

![StickyCraft showing four color-coded sample notes with a shopping list, a team meeting, a cycling route with a map, and a birthday checklist](docs/StickyCraft-Notes.png)

## What's new in 1.0.2

- **Saving and closing.** StickyCraft finishes pending edits before closing a note. If saving fails, the note stays open. Once you have resolved the problem, press **Ctrl+S** in the note or the list to retry.
- **Checklists and formatting.** Extending a checklist keeps completed items checked. The list preview handles Windows line breaks. Undo separates pasted text from what you typed just before it.
- **Images and backups.** You can release Ctrl before V when pasting an image. Import accepts UTF-8 files with or without a byte order mark. See the [changelog](CHANGELOG.md) for details.
- **Confirmations.** Warning dialogs default to Cancel. Press **Esc** to cancel or choose **OK** to proceed.

## Getting started

On first launch, the [note list is empty](docs/StickyCraft.png). Click **Neue Notiz** (New note), click the pencil icon, or press **Ctrl+N** to write your first note.

- When you upgrade from 1.0.0 or import an older backup, StickyCraft removes only the original, unchanged notes marked as samples. It keeps notes you created and any samples you edited.
- If a deletion cannot be saved, the note stays visible so you can try again.
- When you close a note immediately after typing, the editor processes your final keystroke before saving.

Each Windows account has its own data folder at `%LOCALAPPDATA%\StickyCraft`. Open **Einstellungen** (Settings), click **Speicherort kopieren** (Copy location), and paste the path into File Explorer. The application itself is installed separately under Program Files by default.

## Installation

**Upgrading from 1.0.1.** Quit StickyCraft using **Meine Notizen → … → StickyCraft beenden**. Run the new installer over your existing installation. Your notes stay in the same profile. Importing them again would create duplicates.

1. Download `StickyCraft-Setup-1.0.2-x64.exe`. The installer is unsigned. You can compare its SHA-256 checksum with the entry in `SHA256SUMS.txt` before running it.
2. Run the installer and approve the Windows administrator prompt. Accept the suggested installation folder and choose whether to create a desktop shortcut.
3. Open StickyCraft from the Start menu. The application runs with standard user privileges.

The installer includes the application, privacy information, and license texts. The C runtime is linked statically. Windows needs a working OpenGL graphics driver.

## Working with notes

- **Move and resize.** Click **Neue Notiz** to open a note. Drag the top bar to move it or drag an edge to resize it.
- **Find a note.** Click a card in the list to edit it. The first line is the preview title. Search covers the entire note. Use the filter next to the search box to narrow the list by color.
- **Organize your notes.** Open **…** to choose one of seven colors, copy the text, or delete a note. Click the pin to keep the note above other windows and near the top of the list.
- **Format text and make checklists.** Select text to format it. The last buttons on the bottom toolbar add bullets, tasks, and images. Check off tasks in the note or directly in the list. Press **Enter** to continue a list. Press **Enter** on an empty item to finish it.
- **Take a screenshot.** Click **Screenshot**, then drag to select a region. StickyCraft puts the selected area into a new note as an image. Press **Esc** to cancel.
- **Close a window or quit.** Clicking **×** on a note closes its window and keeps the note. If any notes are open, clicking **×** on the list minimizes it. To quit, choose **Meine Notizen → … → StickyCraft beenden** (My notes → … → Quit StickyCraft).
- **Customize the app.** Click the gear icon to change the theme, font size, default note color, or whether previously open windows are restored.

## Keyboard shortcuts

On a German keyboard, **Strg** means **Ctrl** and **Umschalt** means **Shift**.

| Shortcut | Action |
| --- | --- |
| **Ctrl+N** | Create a note |
| **Ctrl+F** | Search the note list |
| **Ctrl+H** | Return to the list from a note |
| **Ctrl+W** | Close the note window |
| **Ctrl+D** | Delete a note |
| **Ctrl+S** | Save immediately or retry after a save error |
| **Ctrl+V**, **Shift+Insert** | Paste text or an image from the clipboard |
| **Ctrl+B**, **Ctrl+I**, **Ctrl+U**, **Ctrl+T** | Bold, italic, underline, or strikethrough |
| **Ctrl+Shift+F**, **Ctrl+Shift+K**, **Ctrl+Shift+U** | Alternative shortcuts for bold, italic, or underline |
| **Ctrl+Shift+L** | Toggle a bulleted list |
| **Ctrl+Z**, **Ctrl+Y** | Undo or redo |

## Backups and privacy

StickyCraft automatically saves notes in your Windows profile. Windows encrypts the local data for your user account.

**Exported JSON files are unencrypted.** They include your notes, images, and settings. Store them in a protected folder.

1. To back up your notes or move them to another computer, open **Einstellungen → Exportieren** (Settings → Export). Choose a new filename.
2. On the destination computer, open **Einstellungen → Importieren** (Settings → Import) and select the JSON file. StickyCraft adds the notes with new IDs and keeps the destination computer's settings. Importing the same backup again creates more copies.

Uninstalling StickyCraft leaves your notes in place. If you also want to erase the local data, choose **Einstellungen → Alle Daten löschen** (Settings → Delete all data) before uninstalling. This also resets your settings. Manage exported backups separately. See the [privacy guide (German)](DATENSCHUTZ.md).

### Limits

| Item | Limit |
| --- | --- |
| Notes in a profile | 100,000 |
| Note windows open at once | 32 |
| Text per note | 160,000 characters |
| Embedded PNG data across all notes | 60 MiB |
| Imported PNG, JPEG, or WebP image | 20 MiB, 8,192 pixels per side, and 24 megapixels. Decoded image data is limited to 128 MiB per image. |
| Stored image size | Larger images are scaled down to 2,048 pixels on the longest side |
| Local data file or JSON backup | 256 MiB per file |

When docked, the note list uses the work area of the primary display.

## Building from source

Install a current Rust toolchain for `x86_64-pc-windows-msvc`, the Visual Studio C++ Build Tools, and the Windows SDK. The first build downloads the dependencies pinned in `Cargo.lock`. Open PowerShell in the project root.

```powershell
cargo build --locked
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
.\target\debug\StickyCraft.exe --screenshot shots\now.png
```

The screenshot test starts with an empty list, leaves your profile data untouched, and exits after about 120 frames.

### Building the installer

You also need Inno Setup 7, Python 3.11 or later, and the Rust `rust-docs` component.

```powershell
python scripts/notices.py
python installer/build.py --test
python scripts/package.py
```

The first command generates third-party notices from the local Cargo sources and Rust documentation. The second builds the release with local paths replaced by generic paths and tests the installer payload. The last command writes the source archive and SHA-256 checksums to `dist/`.

See the [installer guide](installer/README.md) and [test report](TESTBERICHT.md) for details. Both are in German.

## License

StickyCraft's own code is available under the [MIT License](LICENSE). The [third-party notices](THIRD_PARTY_NOTICES.txt) list the licenses for libraries and bundled fonts. See [credits and tools (German)](CREDITS.md) for more information.
