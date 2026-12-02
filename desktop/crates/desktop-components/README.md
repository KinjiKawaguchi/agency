# Desktop components

Reusable GPUI compositions, licensed MIT OR Apache-2.0. Publication is disabled; this workspace does not publish a package or create a separate repository.

`ReadMessage` lays out a caller-owned leading element, title, description and action, in that order. Only the title is required. The title receives the semibold style; colors inherit from the caller. Optional elements are absent when not supplied. Actions are ordinary GPUI elements and retain their own handlers and focus behavior.

`FilterBar` puts search and its filter trigger on one row, with the search taking the remaining width. Optional choices, applied conditions and a result summary follow in that order. The caller supplies the controls, keeps the input entity and decides when each slot appears; the composition owns no filter policy or result count.

`skeleton_bar` renders a placeholder of a caller-supplied width and color. It represents a value still being read, never a measured value.

The library depends only on the workspace's pinned GPUI. It knows no account, Client API, inbox model, language catalog or retry policy. The caller chooses whether to show loading, empty, failure, retained data or content, and owns the effect of an action. The inbox prototype consumes these compositions as a rendering harness; production shell integration is separate.

Tests run in the desktop workspace's hosted Linux and Windows jobs. The prototype's captures cover the composition with English/Japanese wording and light/dark themes.
