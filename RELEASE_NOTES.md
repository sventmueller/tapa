## Tabs and windows

- Show Next Tab and Show Previous Tab (⇧⌘] and ⇧⌘[) now also work while the settings window is in front.
- A menu command chosen while Tapa is behind another app no longer goes to a window that is not on screen.

## Settings

- The Agents pane keeps its registry line and its agents up to date when the settings window is opened a second time.
- A misspelled setting is reported with its full name, such as `window.sidbar`, and a wrong value resets only that setting instead of its whole section.
- Numbers outside their range, such as zero columns or a negative font size, are brought into range with a warning.
- A failed write can no longer leave the settings file empty.

## Restored windows

- A damaged key in the keychain no longer keeps windows from being restored for good; Tapa makes a new key, and only the state saved under the damaged one is lost.

## Notifications

- Buttons and replies of desktop notifications that programs send are no longer lost once more than 256 have been shown.
