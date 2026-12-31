# Changelog

## 1.0.2

### Fixed

- Finish queued text, checklist and formatting commands before closing a note, hiding all notes or quitting the app. Apply a simultaneous image drop before closing.
- Keep the note and its undo history open when saving on close fails. Ctrl+S in the list can retry a failed save.
- Keep completed items checked when extending checklists. Toggling a task in the preview now accounts for mixed Windows and Unix line endings.
- Preserve shared formatting when replacing selected text. Undoing a paste leaves the preceding typing intact. Rejected edits at the text limit preserve the redo history.
- Keep the search field visible in short windows. Prevent new notes and screenshots from exceeding the existing 100,000-note limit.
- Handle image paste when Ctrl is released before V. Avoid color fringes when shrinking transparent images and reject incomplete PNG end markers.
- Check screenshot dimensions before copying pixels. Restore same-position clicks after cancelling a capture.
- Allow saving in long local profile paths and reopening a valid profile when an obsolete temporary file is locked.
- Accept UTF-8 backups with a byte order mark. Validate backups before writing them and reject alternate data streams as export destinations.

### Changed

- Confirmation dialogs support Escape and default to cancellation.
- The list sorts matching notes once per frame and creates controls only for visible cards.
