# term-restore

Tapa's own, not copied from Dango. What the restore keeps of the windows (F71) and reads back at start: their frames, workspaces (E20), tabs and panes, the windows dragged out of a workspace's tab group and the sidebar, each session's folder, title and last lines, and the agent, browser and editor tabs (E21, E22). The app seals it on disk with `term-seal` (E17); this crate is the layout of what is sealed and how an older layout is read.
