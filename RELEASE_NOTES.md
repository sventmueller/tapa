## Smaller updates

Updates now download only what changed instead of the whole disk image, and the disk image itself is about a quarter smaller.

## Faster

Typing at the prompt no longer waits for the disk: completions, the command history and command colors are prepared in the background. Keys reach a program even while it floods the terminal with output, and plain text output is as fast again as before 1.0.10. Switching tabs does less work, and agent tabs no longer rebuild a conversation on every word of a long answer or every line of a running command.

## Less memory

All terminals share one glyph cache at a quarter of its former size. Hidden and covered windows give their graphics memory back, the Git panel is built only when it is opened, and the windows of a workspace that has not been shown for 15 minutes are released. Agent conversations keep fewer finished views.

## More reliable

Programs can no longer freeze or crash Tapa with images, registered glyphs or 3D models: files and pictures load in the background with a time limit, and animations, glyphs and models stay within memory limits. Workspaces are saved 30 seconds after a change, not only when Tapa quits, and a saved state that cannot be read is set aside instead of being overwritten. Damaged settings files of agents are no longer reset, and a second Tapa instance no longer takes over the first one's SSH password prompts. When a part of Tapa fails in the background, the affected tab ends cleanly and the error is written to the log.
