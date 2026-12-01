# term-ui-panes

Written anew after Dango's `src/window/panes`, which is woven into its windows and documents, so no copy (E2, B8). A tab's panes on screen (E12): one session per pane, split side by side or one above the other as deep as the user splits, mirrored from `term_panes::PaneTree` into nested split views whenever its shape changes. Dividers write their shares back into the tree; zoom shows the active pane alone; panes without the focus are dimmed.
