## Security

In a workspace you have not trusted, Git no longer runs a program named in the settings of a submodule that `.gitmodules` does not list, and the settings of a repository can no longer make Tapa read gigabytes. Tapa now reads a repository's `.git` files exactly as Git does.

## Fixes

Resizing a window while scrolled back in the history no longer crashes Tapa. A program that sends more than 64 KB to the clipboard no longer leaves a cut-off part of it there; Tapa ignores the whole request. Signing in to Codex, or to an MCP server through Codex, now says whether it worked, and an open list of MCP servers shows the new state. When something goes wrong while Tapa asks about unsaved files, the window stays open instead of closing without the question. A rare case in which the terminal briefly showed an older screen after scrolling or resizing is fixed.

## More reliable

An error while Tapa handles a message of an agent no longer ends a Codex or OpenCode session. Errors in the background now go to the system log, where Console.app shows them, instead of being lost. A change in the settings window is applied once instead of twice.
