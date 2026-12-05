## Editor

- With several carets, an accent typed with a dead key or chosen from the menu of a held key goes in at every caret, and a caret added above or below lands where the arrow key would, also beside emoji and on wrapped lines.
- Files of 20 MB and more, and files with a line longer than 10,000 characters such as minified bundles, open read-only without colours, with a notice above the text.

## Changes from outside

- A git checkout or an agent that changes many files at once no longer holds up Tapa.
- An editor without unsaved changes keeps its caret, the line at the top of the screen and its undo when an agent rewrites its file.

## Toolbar

- The branch button has a fixed width, so switching branches no longer makes the toolbar stutter; long branch names are cut short.
