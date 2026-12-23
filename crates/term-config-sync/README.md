# term-config-sync

The settings file between the user's Macs (E220): a folder in iCloud Drive with a file per Mac that only that Mac writes, merged by the shared `ide-settings-sync`. A round first reads and decides, then the app applies what other Macs changed, and only then this Mac's file is written, so a round that is given up, or a change that could not be applied, never makes an older value win. The app hands in where the settings file is and how it is changed through `install`.
