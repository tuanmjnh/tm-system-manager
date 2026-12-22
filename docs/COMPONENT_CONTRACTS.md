# Component Contracts

GPUI components are Rust functions/types, not HTML/CSS. Keep APIs typed, small and explicit. Styled primitives come from **gpui-kit** (`gpui_kit::component::*`); the app keeps thin adapters in `src/components/` where it needs domain-specific wrappers.

## gpui-kit components used

| Kit component | Where | Notes |
|---|---|---|
| `Root` | `gpui_kit::open_window` | Owns notifications and kit layers. |
| `Notification` + `WindowExt::push_notification` | `AppView::render` | All user notifications; app toast stack removed. |
| `Button` / `ButtonVariants` | `widgets.rs`, `form.rs` | Primary, secondary, ghost, danger, icon-only with tooltip; segmented control (`form::segment_button`) uses small primary/outline buttons. |
| `Switch`, `Checkbox`, `Radio` | `widgets.rs`, `radio.rs`, `grid_list.rs` | Controlled; `on_click` receives `&bool`. |
| `Alert` | `alert.rs` | Inline info/success/warning/error banners. |
| `Tag` | `widgets.rs` | Pill badges via `Tag::custom(bg, fg, border)`. |
| `Progress` | `widgets.rs` | Linear progress bars (`widgets::progress_bar(id, fraction, color, ...)`). |
| `Spinner`, `Skeleton` | `spinner.rs`, `skeleton.rs` | Loading spinner and shimmer placeholders (`skeleton::line`, `skeleton::block`). |
| `Tooltip` | `tooltip.rs`, `titlebar.rs` | Hover tooltips via GPUI `.tooltip()` or `.tooltip()` on kit buttons. |
| `Kbd` | `kbd.rs` | Shortcut keycaps. |
| `Icon` / `IconName` + kit assets | `icons.rs` | Lucide icons from `gpui-kit-assets`. |
| `Theme` (`sync_kit`) | `theme.rs` | App palette mirrored into kit theme. |

## App components

| Component | Module | Contract |
|---|---|---|
| Theme | `theme.rs` | `Theme::for_mode(ThemeMode, system_dark)` + `with_style`/`with_accent`/`with_radius`/`with_opacity`; `sync_kit(&Theme, &mut App)` mirrors tokens into the gpui-kit global theme (colors, radius, shadow). |
| Buttons | `widgets.rs` | `button(id, label, &Theme)`, `*_with_icon(id, Icon, label, &Theme)` return gpui-kit `Button`; `icon_button(id, Icon, label, &Theme)` is ghost icon-only with tooltip + accessibility label. Caller adds `.on_click(...)`. |
| Formatters | `widgets.rs` | `format_bytes(u64)` (B/KB/MB/GB), `truncate(&str, max_chars)` (character budget, never splits UTF-8); unit-tested. |
| Badge / Card / Progress | `widgets.rs` | `badge(label, fg, bg, &Theme)` → kit `Tag`; `card(&Theme)`; `progress_bar(id, fraction, color, track, &Theme)` → kit `Progress` (clamps, handles NaN). |
| Switch / Checkbox / Radio | `widgets.rs`, `radio.rs` | `switch(id, checked, &Theme)` → `Switch`; `checkbox(id, checked, indeterminate, aria_label, &Theme)` → `Checkbox`; `radio(id, label, checked, aria_label)` → `Radio`. |
| Spinner / Skeleton | `spinner.rs`, `skeleton.rs` | `spinner(color)` → kit `Spinner`; `skeleton::line(fraction, height, &Theme)` and `skeleton::block(width, height, &Theme)` → kit `Skeleton`. |
| Form rows / segmented control | `form.rs` | `setting_switch_row`, `setting_slider_row`; `segment_button(id, label, active, &Theme)` → kit `Button` (small primary when active, outline otherwise). |
| TextInput | `input.rs` | `TextInput::new(placeholder, theme, cx)` entity with `content()`, `set_content()`, `clear()`, `set_theme()`. Implements `EntityInputHandler` with cursor/selection/mouse drag/clipboard/IME; actions live in the same module and are bound in `main.rs`. Key context `"TextInput"`. |
| Dialog | `dialog.rs` | `DialogSpec { title, body, confirm_label, cancel_label, destructive }`; `overlay(theme, lang, spec, busy, error, on_close, on_backdrop, on_confirm)` renders a full-window scrim + centered card (`max_w(relative(0.92))`) in a `deferred` layer (`Role::Dialog`). Not focus-trapped. |
| Slideover | `slideover.rs` | `panel(theme, lang, title, subtitle, on_close, on_backdrop, body, footer, scroll_handle)` renders a right-hand 420px panel capped at `relative(0.94)` over a scrim (`Role::Complementary`) starting below the 42px titlebar. Header and optional footer are fixed; body scrolls. Not focus-trapped. |
| Modal (docs) | `modal.rs` | Full-window document viewer for Terms/Security markdown with fullscreen toggle; card max width 760px capped to parent. |
| Popover | `popover.rs` | `panel(&Theme)` returns the floating container only; caller wraps it in `deferred(anchored()...)` inside the trigger and closes via `.on_mouse_down_out(...)`. |
| Alerts | `alert.rs` | `banner(kind, title, message, &Theme)` wraps gpui-kit `Alert` with a stable content-derived id. |
| Tooltip | `tooltip.rs` | `attach(stateful_div, text)` wires GPUI `.tooltip(...)` to gpui-kit `Tooltip::new(text).build(window, cx)`. |
| Keyboard hints | `kbd.rs` | `badge(label, &Theme)` wraps gpui-kit `Kbd::label`. |
| Icons | `icons.rs` | `enum Icon` (~50 semantic names) mapped to gpui-kit `IconName`; `icon(icon, size, color)` paints `Icon::new(name).text_color(color).size(px(size))`. |
| Page header | `page_header.rs` | `render(title, subtitle, &Theme, actions)` with truncating title/subtitle and wrapping action bar. |
| Titlebar | `titlebar.rs` | `render(app, &Theme, lang, maximized, notification_count, page_title, sidebar_mode, close_hovered)` draws a 42px theme-aware bar: brand + page drag region, Search / Notifications (badge) / Settings / Account buttons with tooltips, minimize / maximize-or-restore / close controls, right-click menu. |
| Sidebar | `layout/sidebar.rs`, `components/sidebar_menu.rs` | Expanded (224px) / Rail (64px) / Hidden; effective mode collapses to Rail below 1120px; labels truncate; footer Terms/Security with tooltips; rail groups open anchored popovers. |
| Overlay helpers | `overlay.rs` | Shared sticky header / scroll body / sticky footer spacing from `theme::OVERLAY`; body shows the custom scrollbar overlay. |

## Ownership rules

- Overlay open/close state is owned by `AppView`, not by the dialog/slideover component.
- Feature state (download queue, batch queue, update manager, resource monitor, settings) is owned by service types in `src/services/`, not global statics.
- Callback closures are `Fn` and cloneable/shared (`Rc`) where two buttons need the same handler.
- Responsive state (`viewport_width`) lives in `AppView`; components take sizes/limits as props or use relative caps.
- Not included (add only when a real screen needs it): Select/Combobox, Command palette via kit, DataTable/VirtualList, Tabs, Accordion, Pagination, Skeleton/Spinner, Resizable, Charts.
