# Composing Plico views in Plicowarden

Start with a function. Give it a state owner only when something must survive
between calls. Let the nearest owner handle each interaction. A child that can
finish an edit itself does not need to emit an event for it.

## Choose the smallest interface

| Requirement | Interface | Example |
| --- | --- | --- |
| Draw a value | A function taking `ui` and borrowed data | [Device approval phrase](../src/ui/login.rs) |
| Report one click | Return `bool` | [Search and notification triggers](../src/ui/toolbar.rs) |
| Project several read-only values | Short-lived borrowed props with a `show` method | [List header](../src/ui/list/header.rs) |
| Edit fields | Borrow the draft directly, or implement `show(&mut self, ui, …)` on the state | [Editor](../src/ui/editor.rs), [Send](../src/ui/sends.rs) |
| Coordinate an operation with a parent | Return a module-local `Option<Action>` | [Folder dialogs](../src/ui/modals/folders.rs), [PIN controls](../src/security/controls.rs) |
| Remember a visual transition | Use `ui.local` within the mounted component | [Pane transitions](../src/ui/panes.rs) |

The list header illustrates the split. The host lends it the search string for
editing. A change in sort order also affects selection visibility, so the
header reports that click to the list. The empty state uses the same handler
for clearing a filter or query.

```rust
if let Some(action) = controls.show(ui, &mut self.session.search.query) {
    self.apply_list_action(ui, action);
}
```

See the [caller and handler](../src/ui/list.rs). The borrow ends at the call.
No callback needs to capture the application. Use a single optional result
when at most one action should win. If independent edits can happen in the
same frame, retain them in the draft or return a result carrying all of them.

## Choose the lifetime before the storage

* A props value is valid for this declaration. Borrow slices and labels. Avoid
  cloning a collection to work around a borrow of the whole app.
* Put drafts, selections and progress on their feature state. Switching a
  [transfer tab](../src/transfer.rs) updates the form directly. Starting an
  import goes through the host, which checks eligibility and opens the picker.
* Keep sensitive output scoped to the vault session. The [generator](../src/ui/generator.rs)
  borrows both settings and output. Locking drops the output and history and
  clears custom rules. A copy action refers to the current result or a history
  index, consumed immediately. Use a stable ID for deferred work.
* Keep SDK requests, cancellation, platform services and approval policy in
  the host. For example, the [browser dialog](../src/security/extension.rs)
  returns a decision. [The host](../src/security.rs) associates it with the
  pending request and dispatches a denial even when busy.

## Preserve identity and layout

Mark UI declarations with `#[component]`. Use business keys for dynamic siblings,
including rows and tabs. A helper used in a loop still has one call site.
Extract a function at a layout boundary without adding a container just to
hold state. Keep the parent's sizing, clipping and scroll keys intact.

The [root](../src/ui/mod.rs) orders snapshot preparation, page composition and
overlays. The [pane stack](../src/ui/panes.rs) resolves the displayed item
after list input, then derives the heading, motion and scroll key from that
same identity. Keep that ordering when moving code.

Use `#[rustfmt::skip]` directly above `#[component]` on compact layouts and
format them with `plico fmt`. Leave data manipulation to rustfmt.

## Verify the boundary

Mount the smallest component in a `TreeTester` harness with synthetic data.
Supply its theme or layout via `ui.provide` if needed. Assert both the local
change and what the host received. See the tests in the list header, transfer
form and PIN controls above. These run without a Warden, vault or worker.

```sh
cargo test --locked -p plicowarden --lib
cargo test --locked --test vault_ui
python3 scripts/run-recipes.py --semantic --output reports/warden-components
```

Keep full-app coverage for focus, routing, lock cleanup and overlay ordering.
Semantic recipes check behavior and accessible content. Use screenshots for
visual changes and a separate benchmark for performance claims.

## Translating component labels

Keep untranslated application labels in props. Resolve them during declaration
in the current language scope. The translator is a function pointer so holding
it does not keep a borrow of the UI.

```rust
let tr = ui.translator();
button(tr("Settings")).show(ui);
```

Use stable business keys for identity. Keep vault data, secrets, names and
paths out of translation lookup. For counts, choose the singular or plural
template before substituting the number. Use named fields for values that
may appear in a different order in translation.

```rust
let tr = ui.translator();
let label = interpolate(tr("{count} items"), &[("count", &count)]);
```

A translation must keep the same fields as its source. Values are inserted
once, so braces in a field value stay literal. Desktop notifications and tray
menus use `let tr = language.translator()` outside the UI tree.

[The Chinese catalog](../assets/locales/zh-CN.json) is parsed on first use.
Debug builds try the source file first. Restart the debug binary to pick up
edits. Release builds parse the bundled JSON. Missing or blank entries fall
back to the English source. The UI and desktop labels share this catalog.
