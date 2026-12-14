## Windows
- Switching away from the last tab of a window in full screen no longer leaves a still picture over the Space; the window closes only once the new front tab is selected.
- The settings window follows the interface text size, and the accounts item in the toolbar shows as a person.

## Terminals and agents
- While agents stream and terminals print, your typing goes first: updates of terminals out of focus and of agent tabs wait for your input and keep moving.
- Under memory pressure Tapa frees agent timelines, editor layouts and browser pages of tabs that have been out of view for a while, besides the windows of workspaces off screen; history, scrollback, selections and unsaved text stay.
- Closed terminals and agent tabs free their memory at once, and terminal copy mode no longer keeps a second copy of the history.
- The account's key is read off the main thread, and recordings of agent traffic are deleted after 7 days.

## iPhone
- The iPhone switches between your agent accounts and shows the usage of each login.
- Permission requests of Claude sessions can be answered from the iPhone with every option the card offers, such as allowing a command for the whole session.

## Reliability
- Output of Git and of the command suggestions that is cut short or larger than its limit counts as an error instead of a partial result.
- A changed setting takes effect once it is saved; if saving fails, the previous value stays, and Tapa waits at quit until the settings are written.
- Diagnostics are written to app.log.
