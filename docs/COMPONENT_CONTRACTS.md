# Component Contracts

GPUI components are Rust functions/types, not HTML/CSS. Keep APIs typed, small and explicit. The implemented kit lives in `src/components/`:

| Component | Module | Contract |
|---|---|---|
| Theme | `theme.rs` | `Theme::for_mode(ThemeMode, system_dark)` resolves System/Light/Dark into a fixed token set; helper backgrounds `success_bg`, `warning_bg`, `danger_bg`, `accent_bg`. |
| Buttons | `widgets.rs` | `button`, `secondary_button`, `ghost_button`, `danger_button` take `(id, label, &Theme)` and return a stateful `Div` with `Role::Button` and hover styling; caller adds `.on_click`. |
| Badge / Card / Progress / Switch | `widgets.rs` | `badge(label, fg, bg)`, `card(&Theme)`, `progress_bar(fraction, color, track)` (clamps and handles NaN), `switch(id, checked, &Theme)` (`Role::CheckBox`; caller flips state on click). |
| Formatters | `widgets.rs` | `format_bytes(u64)` (B/KB/MB/GB), `truncate(&str, max_chars)` (character budget, never splits UTF-8); both unit-tested. |
| TextInput | `input.rs` | `TextInput::new(placeholder, theme, cx)` entity with `content()`, `set_content()`, `clear()`, `set_theme()`. Implements `EntityInputHandler` with cursor/selection/mouse drag/clipboard/IME; actions live in the same module and must be bound in `main.rs`. Key context `"TextInput"`. |
| Dialog | `dialog.rs` | `DialogSpec { title, body, confirm_label, cancel_label, destructive }`; `overlay(theme, spec, busy, error, on_close, on_backdrop, on_confirm)` renders a full-window scrim + centered card in a `deferred` layer (`Role::Dialog`). Not focus-trapped. |
| Slideover | `slideover.rs` | `panel(theme, lang, title, subtitle, on_close, on_backdrop, body, footer)` renders a right-hand 420px panel over a scrim (`Role::Complementary`) starting below the 42px titlebar, so the titlebar stays visible. Header and optional footer are fixed; the body (`#slideover-body`) scrolls. Not focus-trapped. |
| Popover | `popover.rs` | `panel(&Theme)` returns the floating container only; caller wraps it in `deferred(anchored()...)` inside the trigger and closes via `.on_mouse_down_out(...)`. |
| Tooltip | `tooltip.rs` | `attach(stateful_div, text)` wires GPUI's `.tooltip(...)` to a lazily created `TooltipView` entity. |
| Toast | `toast.rs` | `Toast { id, kind, message, born }`, `ToastKind::{Info, Success, Warning, Danger}`, `TOAST_LIFETIME = 8s`, `expired(now)`; `stack(theme, toasts, on_dismiss)` renders up to 4 newest, bottom-right, in a `deferred` layer. Expiry is pruned by the app tick. |
| Progress row | `batch.rs` | `progress_row(title, detail, fraction, color, &Theme)` shared by batch jobs, downloads and update progress. |
| Metric / Status / Info panels | `card.rs` | `metric(title, value, detail, &Theme)`, `status_row(name, status, &Theme)`, `info_panel(...)` for overview and detail blocks. |
| Icons | `icons.rs` | `enum Icon` (44 Lucide icons embedded as SVG markup from `dioxus-icons`), `icon(icon, size, color)` renders through `gpui::svg().data(...)`; the color is the theme color passed by the caller, so icons follow light/dark mode and the accent color. Widget helpers with icons: `button_with_icon`, `secondary_button_with_icon`, `ghost_button_with_icon`, `danger_button_with_icon`, `icon_button`. |
| Titlebar | `titlebar.rs` | `render(app, theme, lang, maximized, notification_count)` draws a 42px theme-aware bar on every platform: brand mark + title/version drag region, Search / Notifications (badge) / Settings / Account actions, then minimize / maximize-or-restore / close window controls. Right-click on the drag region opens the titlebar menu (Minimize / Maximize or Restore / Close) owned by `AppView.title_menu`. Windows hides the native titlebar via `appears_transparent: true` and uses `WindowControlArea::Drag`; macOS keeps native traffic lights; Linux/macOS drag with `Window::start_window_move()`. |

## Ownership rules

- Overlay open/close state is owned by `AppView`, not by the dialog/slideover component.
- Feature state (download queue, batch queue, update manager, resource monitor, settings) is owned by service types in `src/services/`, not global statics.
- Callback closures are `Fn` and cloneable/shared (`Rc`) where two buttons need the same handler.
- Not included (add only when a real screen needs them): DataTable/VirtualList, Select/Checkbox/Radio, Accordion, Pagination, Skeleton/Spinner, SearchInput.
