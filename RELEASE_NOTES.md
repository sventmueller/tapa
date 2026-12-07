## Agents

- In a Claude tab, /mcp opens the MCP overlay and a bare /config opens the settings, now that Claude Code lists both itself; long names in the agent overlays wrap instead of being cut short.
- A resumed Claude session keeps each entry’s own time, a renamed Claude session comes back after a restart, and a failed Claude start shows its error once.
- A rewound Codex or OpenCode tab comes back after a restart with its own agent, and the list of sessions to resume shows each conversation once.
- An OpenCode error shows once and no longer offers to sign in to Claude.

## Editor

- Shift-Tab outdents the lines it touches by one level in a single undo step, so Shift-Tab undoes Tab; Enter indents after the words that open a block, and the words that close one go back to the depth of its start.
- Typing at several cursors undoes as typing at one does, and a double space in code no longer turns into a full stop.
- A file opens with the cursor at its start; a file that cannot be read as it is, such as a Latin-1 file, says why it opens read-only, and the bar for a file changed or deleted outside Tapa keeps its buttons at the right edge.
- Closing with unsaved changes in a single file names that file and offers “Save”.

## Files

- The Files panel says “Folder Not Found” when its folder is renamed or deleted and lists it again once it is back; a folder without read access says so.
- Files that Git tracks no longer show as ignored when an ignore rule covers them.
- A double-click keeps a file in its own tab, and in right-to-left languages the folders’ arrows point the right way.

## Terminal, tabs and Git

- A click on the line of a folded command block’s hidden lines unfolds it, and the bar of a command block no longer covers the command.
- After a restart with restored workspaces, clicks on the tab bar reach the tab under the pointer.
- After a refused branch switch, the Git panel shows the current branch again.

## Remote workspaces

- The connection dialog says that Git and the project’s other programs run on the server once you allow it.

## Security

- JSON is read with serde_json 1.0.157, which fixes two published vulnerabilities in parsing untrusted input (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
