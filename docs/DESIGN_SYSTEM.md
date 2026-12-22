# Design System

Visual direction: **Linear Flat + Bento-inspired dashboard**, built on **gpui-kit** components.

## Rules

- Flat solid surfaces first. Floating layers (dialog, slideover, popover, notification) use elevated surface colors, a strong border, a soft shadow and a translucent scrim; no blur or gradients.
- Neutral slate base palette, one indigo accent, semantic success/warning/danger colors.
- Subtle 1px borders; avoid excessive shadows and glow.
- Dark, Light and System themes are supported; System follows platform window appearance changes.
- Use gpui-kit components (`Button`, `Switch`, `Checkbox`, `Alert`, `Tooltip`, `Kbd`, `Notification`, `Icon`, ...) instead of hand-rolled equivalents. The app theme is mirrored into the gpui-kit global theme by `theme::sync_kit`, so kit controls match the palette, radius and shadow setting.
- Icons: a semantic `Icon` enum maps to gpui-kit `IconName` (Lucide catalog from the kit asset bundle). Icon-only actions always carry an accessible label and a tooltip.
- No CSS or WebView dependency; use native GPUI primitives and typed Rust components.

## Tokens (`src/components/theme.rs`)

GPUI `Hsla` components are 0..=1, so `hsl(h, s, l)` in `theme.rs` takes degrees and percentages.

| Token | Dark | Light |
|---|---|---|
| `bg` | hsl(240 10% 5%) | hsl(240 20% 96.5%) |
| `panel` | hsl(240 9% 8%) | white |
| `surface` | hsl(240 8% 11%) | white |
| `surface_hover` | hsl(240 8% 17%) | hsl(240 16% 95%) |
| `border` / `border_strong` | white 12% / 24% | slate 16% / 30% |
| `text` / `muted` | hsl(230 14% 95%) / 65% | hsl(240 14% 10%) / 44% |
| `accent` / `accent_hover` | hsl(235 56% 62%) / 68% | hsl(235 54% 54%) / 48% |
| `on_accent` | white | white |
| `success` / `warning` / `danger` | 152 55% 55% / 38 92% 62% / 0 74% 65% | 152 60% 32% / 32 92% 38% / 0 72% 48% |
| `scrim` | deep slate 62% | deep slate 28% |
| `input_bg` | hsl(240 10% 7%) | white |

Accent color presets (settings) override `accent`/`accent_hover` via `Theme::with_accent`. `AppStyle` presets (`Minimal`, `Glass`, `Metro`, `Elevated`, `Soft`, `Contrast`) adjust radius, borders and shadow state. `border_radius` and `ui_opacity` from Settings apply last.

`Theme::for_mode(ThemeMode::System, system_dark)` uses the OS appearance; explicit Light/Dark ignore it (unit-tested).

## Scales

- Spacing: 4, 8, 12, 16, 20, 24 px.
- Radius: 4 (keycap, small controls), 6 (brand mark), 8 (buttons, rows, inputs), 10 (popovers, progress rows), 12 (cards, floating panels), 14 (dialog, doc modal); `999` (badges, pills). User `border_radius` can flatten or round all of them.
- Typography: 10px badge/status, 11px detail/caption, 12px body/buttons, 13px section titles, 16px overlay title, 20px page title; weights MEDIUM/SEMIBOLD/BOLD; system default GPUI font.

## Layout and responsive rules

| Width | Sidebar | Content padding | Overlays |
|---|---|---|---|
| `>= 1120px` | User setting (Expanded 224px / Rail 64px / Hidden) | 24px | Dialog 440px, slideover 420px, doc modal 760px |
| `900..1120px` | Expanded falls back to Rail 64px | 18px | Same, capped at 92–94% of window width |
| `< 900px` (min 980px) | Expanded falls back to Rail 64px | 14px | Same, capped at 92–94% of window width |

- Window default 1280x820, minimum 980x640.
- Page header titles/subtitles truncate; action bars wrap instead of overlapping.
- Titlebar page title, sidebar labels and status bar text truncate with ellipsis.
- Bento rows use `flex_wrap` with reduced minimum tile widths (280px) so they stack on compact windows.
- Popovers use anchored elements with `snap_to_window_with_margin` so they stay inside the window.

## Component usage

- Buttons: `widgets::{button, secondary_button, ghost_button, danger_button}` and `*_with_icon` variants wrap gpui-kit `Button` variants. `widgets::icon_button` adds tooltip + accessible label automatically. `form::segment_button` uses small primary/outline kit buttons.
- Switch/Checkbox/Radio: `widgets::switch`, `widgets::checkbox` and `radio::radio` wrap gpui-kit `Switch`/`Checkbox`/`Radio` (controlled; handlers receive `&bool`).
- Alerts: `alert::banner` wraps gpui-kit `Alert` (`AlertKind` → info/success/warning/error).
- Badges/Progress: `widgets::badge` wraps gpui-kit `Tag`; `widgets::progress_bar` wraps gpui-kit `Progress`.
- Loading states: `spinner::spinner` wraps gpui-kit `Spinner`; `skeleton::line` / `skeleton::block` wrap gpui-kit `Skeleton`.
- Keyboard hints: `kbd::badge` wraps gpui-kit `Kbd`.
- Tooltips: `tooltip::attach` uses GPUI `.tooltip()` with gpui-kit `Tooltip` content; gpui-kit buttons can also use `.tooltip(text)`.
- Notifications: gpui-kit `Notification` via `window.push_notification` (owned by the kit `Root`).
- Icons: `icons::{icon, Icon}` paints gpui-kit `Icon` from `IconName`.

## Feedback (notifications) rules

- Notify only for outcomes the user cannot see directly: save/load errors, async update/cleanup/account results.
- Changing a setting (theme, accent, style, radius, opacity, sidebar mode, channel, provider, switch toggles) saves silently and shows no notification.
- Saving the Settings slideover closes the panel without a toast; the visible changes are the feedback.

## Accessibility status

- gpui-kit controls provide roles, focus rings and keyboard activation. App custom controls use `role(Role::Button)` / `Role::CheckBox` and `aria_label`; segmented tabs set `aria_selected`.
- Icon-only buttons always have an accessible label and tooltip (titlebar, sidebar footer, row actions).
- App-rendered dialog/slideover layers do not trap focus (GPUI 0.3.0 has no focus-trap API for custom layers) and focus rings/contrast are not independently audited. Treat accessibility as incomplete until audited with a screen reader and keyboard-only pass.
