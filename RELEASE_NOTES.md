## Editor
- Git conflicts are resolved in the editor: the diff of a file with conflicts offers "Resolve Conflicts", a bar at each conflict offers ours, theirs, both or showing the base, every choice can be undone, and "Mark as Resolved" saves the file and marks it for the next commit.
- A local history keeps earlier versions of every file you save, encrypted on your Mac like the copies of unsaved text; "Local History…" in the Shell menu shows them with their diff and restores one in a single undo step.
- A file that is neither UTF-8 nor UTF-16 can be opened in Windows-1252, ISO-8859, MacRoman, Shift-JIS, GBK, Big5, EUC-KR, KOI8-R and more, and is saved in the same encoding; the choice stays with the file.
- Brackets take their colour by depth, and a bracket without a partner turns red; Settings › Editor turns it off.
- Copy a link to the current line or to a commit for GitHub, GitLab, Bitbucket, Gitea, Forgejo, Codeberg, Azure DevOps and sourcehut.

## Git
- Push, pull and fetch ask for a password or passphrase in a sheet when Git needs one, and can keep an HTTPS password in the keychain.
- After a file changes, Git reads the status of only the changed files, which keeps large repositories responsive.

## Terminals
- When a command fails because a port is in use, Tapa suggests the fitting command and names the program that holds the port; the suggestion only lands in the input and never runs by itself.

## Workspaces
- In the sidebar, a remote workspace shows its address as `ssh://account:folder` in place of the globe, orange while disconnected and red when the connection failed; Reconnect, Disconnect and Edit Connection are in its context menu, and VoiceOver reads the state.

## Reliability
- After a double-click in the file list opens a file, the next click is no longer lost: tabs close again with the first click on their close button.
- Typing in a full-screen window no longer works out the window's full-screen sizes on every key.
