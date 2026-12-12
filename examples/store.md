# Store

`Store<T>` holds app state that more than handlers change: worker threads,
timers, a network client. `store.update(|m| ..)` changes it from any thread
and rebuilds every view made with `store.view(|m| ..)`. In handlers,
`store.with` and `store.set` work like `Handle::with` and `Handle::set`.

Use `stateful` for state only handlers touch, such as a form's fields;
use a `Store` once anything else writes it. Here the buttons stand in for
the worker that would call `update`.
