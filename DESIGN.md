# Deskmate for Edifier: design

Status: approved by the owner on 2026-12-22 (#16).
Prototype: https://claude.ai/artifact/13o3sHMjRVutLnd5WZu1MS

Spotify-like look (owner's request), kept minimal: dark first, one accent, pills, no cards. No Spotify logo, green or artwork is copied.

## Colour tokens

| Token | Dark | Light | Use |
|---|---|---|---|
| bg | #000000 | #e6e8ec | window and bottom bar |
| panel | #121212 | #ffffff | sidebar and main panels |
| card | #1c1c1c | #f4f5f7 | EQ, Smart Light, tiles |
| card-2 | #262626 | #e9ebee | inputs, unselected pills, selected tile |
| line-2 | #3e3e3e | #cfd2d8 | tracks, outlined buttons |
| text | #ffffff | #121212 | also the selected pill fill |
| sub / muted | #d4d4d4 / #a7a7a7 | #333333 / #5c5f66 | secondary text, hints |
| accent | #1ee6a0 | #0a7a55 | primary button, curve, selected name |
| on-accent | #000000 | #ffffff | |
| warn / warn-soft | #ffc14d / #3a2b08 | #8a5200 / #fdf0d8 | unverified, not found |
| bad / bad-soft | #ff8a80 / #3d1715 | #b42d09 / #fde8e2 | failed change |

## Type, spacing, shape

- Font: Plus Jakarta Sans, bundled (the app has no network), then "Segoe UI Variable Text", system-ui.
  The prototype shows Figtree, which has no Vietnamese letters.
- Sizes: model name 16/700, empty-state title 24/800, body 14, pill 13/700, labels 11.
- Spacing: window padding 20 x 24, gap between blocks 16.
- Radius: pills fully round, banner and inputs 8. No cards, borders only on chips and outlined buttons.
- Motion (Motion library): faders follow a Saved Curve in 220 ms. Off under reduced motion.

## Window

420 x 560, one column, minimal (owner: the sidebar layout was too busy).
Top to bottom: link dot, model and state, settings button; Preset pills; Custom EQ; Saved Curve
chips with "+ Save" and "Reset"; volume; Input Source pills.

## Components and states

- **Preset and Input Source**: pills; the selected one is filled with the text colour.
- **Custom EQ**: thin curve, round thumbs, gain above, frequency below. A transparent native range
  handles pointer and keyboard.
- **Saved Curves**: chips; click applies. Rename and delete appear under the selected chip.
- **Banner** (one line): failed (dismissable), demo. "Waiting for the Speaker" replaces the header's
  state line instead, so the faders never move under the pointer.
- **Not linked**: drawing, title, one line of help, one button (searching, not found, reconnecting,
  released).
- **M90**: "Unverified" in the header; 9 Bands.
- **Unknown Speaker**: read values and "Copy report".
- **Settings**: Smart Light, language, theme, start with the system, Hotkeys, Release, firmware.
  It scrolls.
- **Tray menu**: link state, Preset list, Input Source list, Release / Take back, Open, Quit.

## Accessibility

Native buttons, ranges and inputs; icon buttons have labels; 2 px focus ring. Pills (32 px) and
header icons (36 px) are smaller than 44 px, fine for mouse use. Check contrast in the built app.

## App icon

Accent circle with three sound bars. Tray: plain when linked, amber dot when searching, grey with a
slash when released.
