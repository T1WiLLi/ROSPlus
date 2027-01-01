# ROSPlus UI kit

Build views from `core::ui` and implement `UiApplication`. Desktop windows own the focus, title bar, clipboard, snapping and dialog routing. Use the rectangle passed to draw, including its origin. Coordinates are terminal cells.

## Layout and events

Keep a `Controls<Action>` in the view and give each clickable element a typed action. Clear the hit map before any early return from draw. For example, a view with an `Action::Refresh` variant can draw a toolbar and flexible body this way.

```rust
use crate::core::ui;
use ratatui::prelude::Constraint;

self.controls.clear();
let [toolbar, body] = ui::column(
    area, [Constraint::Length(1), Constraint::Fill(1)], 0
);
let [field, refresh] = ui::flex(
    toolbar, [Constraint::Fill(1), Constraint::Length(14)], 1
);
ui::text_input(f, field, &self.query, tr("common.filter"), self.editing);
self.controls.register(field, Action::Search);
self.controls.button(f, refresh, Action::Refresh, tr("panel.refresh"), false);
self.draw_content(f, body);
```

Route `controls.click(event)` and keyboard shortcuts to one handler. The last registered overlapping rectangle wins. Use `at` for hover only. Keep the editing flag set while a field or dropdown has focus. Use the shared confirmation dialog before changing system state. Never display raw secrets in text inputs or tooltips.

| Component | Example |
| --- | --- |
| Sidebar, tabs, toggles and dropdown | Settings categories and taskbar choices |
| ContextMenu | Files right-click actions and Settings dropdowns |
| SplitPane | Manager sidebar with a draggable grip and compact fallback |
| Sortable table | ListState::draw_rows and Controls::sort_header in Files and Monitor |
| Inline accordion | Report::inline in managers and command menus |
| Chart | Network throughput and Monitor history |
| Wizard | Manager field, repeat-secret and confirmation stages |
| Tooltip | ui::hot displays a hint on the active window border |
| Skeleton | ui::skeleton while waiting for a worker |

Prefer existing model and command views when the app fits one of those patterns. The manager handles filtering, actions, form entry, confirmations and worker results. Attach a switch to a card only when the state is known. Use the ID of the action that would change it. Re-read state after completion.

## Checks

Run `cargo test --locked`. Run `cargo test --locked --bin rsp launcher_switches_view -- --nocapture` to compare in-memory keyboard and render timings on the same build profile and machine. These measurements exclude SSH and terminal display time. Test pointer targets after resizing and in both languages. Check focus, cancellation, stale hit regions and the reduced-motion setting.
