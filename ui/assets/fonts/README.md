# Material Icons

`MaterialIcons-Regular.ttf` is Google's Material Icons font, bundled in the
application so icons work offline and do not depend on installed system fonts.

- Source: https://github.com/google/material-design-icons/tree/master/font
- License: Apache-2.0; the full license is in `LICENSE.txt`.
- Used codepoints: `fiber_manual_record` (U+E061), `stop` (U+E047).

The font is registered as a separate egui family in `ui/src/icons.rs`, preserving
the application's default text fonts. Use explicit codepoints rather than ligature
names to select icons.
