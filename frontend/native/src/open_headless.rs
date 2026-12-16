//! gpui 0.3.0 `App::open_window` returns a Task, not a Result.
//! `open_window_sync` is `pub(crate)`, so headless paint waits the Task then quits.

use gpui::{App, WindowHandle};

/// Await `App::open_window` on the foreground executor, then quit.
/// Call this from `headless().run` and return; do not `.expect` the Task.
pub(crate) fn await_open_then_quit<V: 'static>(
    cx: &mut App,
    opened: gpui::Task<anyhow::Result<WindowHandle<V>>>,
    expect: &'static str,
) {
    cx.spawn(async move |cx| {
        opened.await.expect(expect);
        let _ = cx.update(|app| app.quit());
    })
    .detach();
}
