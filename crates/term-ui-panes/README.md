# term-ui-panes

Tapa's own view of the panes; their model, `ide_layout::panes`, is shared with Dango, whose view of them is woven into its windows and documents. A tab's panes on screen (E12): one session per pane, split side by side or one above the other as deep as the user splits, mirrored from `ide_layout::panes::PaneTree` into nested split views whenever its shape changes. Dividers write their shares back into the tree; zoom shows the active pane alone; panes without the focus are dimmed.
