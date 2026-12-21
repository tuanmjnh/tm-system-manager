# Design System

Visual direction: **Linear Flat + Bento-inspired dashboard**.

## Rules

- Flat solid surfaces first. Floating layers (dialog, slideover, popover, toast) use elevated surface colors, a strong border, a soft shadow and/or a translucent scrim; no blur or gradients.
- Neutral slate base palette, one indigo accent, semantic success/warning/danger colors.
- Subtle 1px borders; avoid excessive shadows, gradients and glow.
- Dark, Light and System themes are supported; System follows platform window appearance changes.
- Use native GPUI primitives and typed Rust components; no CSS or WebView dependency.
- Use the system default GPUI font (no bundled font assets); sizes come from the small scale below.

## Tokens (`src/components/theme.rs`)

GPUI `Hsla` components are 0..=1, so `hsl(h, s, l)` in `theme.rs` takes degrees and percentages.

| Token | Dark | Light |
|---|---|---|
| `bg` | hsl(222 18% 9%) | hsl(220 24% 97%) |
| `panel` | hsl(222 16% 12%) | hsl(220 20% 94%) |
| `surface` | hsl(222 14% 16%) | white |
| `surface_hover` | hsl(222 14% 21%) | hsl(220 20% 93%) |
| `border` / `border_strong` | hsl(222 12% 22%) / 32% | hsl(220 16% 87%) / 74% |
| `text` / `muted` | hsl(220 20% 94%) / 64% | hsl(222 28% 14%) / 42% |
| `accent` / `accent_hover` | hsl(239 84% 67%) / 74% | hsl(239 76% 57%) / 50% |
| `on_accent` | white | white |
| `success` / `warning` / `danger` | 152 60% 52% / 38 92% 60% / 0 78% 64% | 152 66% 34% / 32 92% 40% / 0 72% 50% |
| `scrim` | black 60% | deep slate 45% |
| `input_bg` | hsl(222 16% 11%) | white |

Derived badge backgrounds: `success_bg`, `warning_bg`, `danger_bg`, `accent_bg` (low-alpha tints of the semantic colors).

`Theme::for_mode(ThemeMode::System, system_dark)` uses the OS appearance; explicit Light/Dark ignore it (unit-tested).

## Scales

- Spacing: 2, 4, 6, 8, 12, 14, 16, 20 px.
- Radius: 6 (tooltip), 8 (buttons, rows), 10 (progress rows), 12 (cards, popover), 14 (dialog), 999 (badges, switches, progress bar).
- Typography: 10px badge/caption, 11px detail/caption, 12px body/buttons, 16px slideover title, 22px metric value; weights MEDIUM/SEMIBOLD; no custom font loading.
- Layout: window default 1280x820, minimum 980x640; sidebar 224px; slideover 420px; dialog 440px; popover 300px.

## Implemented inventory

- Shell: sidebar, header, status bar, scrollable content, custom titlebar on all platforms (Windows hides native titlebar via `appears_transparent: true`).
- Controls: primary/secondary/ghost/danger buttons, badge, card, metric card, status row, info panel, progress bar/row, switch, segmented buttons, text input.
- Overlays: dialog overlay, right slideover, anchored popover, hover tooltip, toast stack.
- Demos: theme switcher, component showcase screen, storage slideover, cleanup confirm dialog, demo slideover.

Not included: DataTable, VirtualList, Select, Checkbox, Radio, Accordion, Pagination, Skeleton, Spinner, EmptyState/ErrorState components (screens use simple text/cards instead).

## Accessibility status

- Buttons/toggles use `role(Role::Button)` / `Role::CheckBox`; segmented tabs set `aria_selected`; dialog and slideover set roles/labels.
- There are no drag animations or transitions in this starter, so reduced-motion handling is not needed yet; add it when introducing animation.
- Focus is not trapped inside modal overlays (GPUI 0.3.0 has no focus-trap API) and focus rings/contrast are not independently audited. Treat accessibility as incomplete until audited with a screen reader and keyboard-only pass.
