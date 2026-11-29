## Images

Tapa now shows images from command-line programs: the kitty graphics protocol with animations and Unicode placeholders, Sixel, and iTerm2 inline images. Tools such as `kitten icat`, `timg`, `chafa` and `img2sixel` work without setup. Image files are decoded in Tapa's sandboxed decoder.

## Glyphs, 3D objects and 3D view

Programs can register their own icons through the Glyph Protocol and place 3D models (OBJ, STL, glTF) in the terminal through the Ratty Graphics Protocol. The new “Cycle 3D View” command shows the terminal in orthographic or perspective 3D or on a Möbius band.

## Notifications and status

Programs can post macOS notifications with buttons and report their progress in the sidebar.

## Performance

Output with many colors is much faster, long scrollback keeps all of its colors, and new windows open with the configured number of rows.
