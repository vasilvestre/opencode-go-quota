# opencode-quota-core

Core of the OpenCode Go quota app, without any user interface. It has two modules: the usage API client and the local credential lookup.

## `api`

`api::fetch(key)` calls `GET https://opencode.ai/inference/go/v1/usage` with a 20 second timeout and returns a `Usage` value with three `Meter`s: `rolling`, `weekly` and `monthly`.

```rust
use opencode_quota_core::api::{self, FetchError};

match api::fetch(key) {
    Ok(usage) => println!("5 h: {} %", usage.rolling.used()),
    Err(FetchError::Refused) => println!("API key refused (401)"),
    Err(other) => println!("request failed: {other:?}"),
}
```

- `Meter::used()` returns the used share, capped at 0 to 100. `Meter::remaining()` returns the rest.
- `Meter::rate_limited()` is true when the status is `rate-limited`.
- `Meter::resets_at()` parses the RFC 3339 reset time, or returns `None`.

`api::fetch` returns a `FetchError` instead of a message string, so each caller formats the text in its own language:

- `Network(String)`: the request failed.
- `Body(String)`: reading the response body failed.
- `Refused`: HTTP 401.
- `NoSubscription`: HTTP 403.
- `UnexpectedStatus(u16)`: any other HTTP status.
- `BadJson(String)`: the response body is not the expected JSON.

## `creds`

`creds::find_key()` looks for the OpenCode Go key in the local OpenCode data files. It returns a `FoundKey { key, source }`, or `None` when nothing is found.

- It reads the `credential` table of `opencode.db`, then `auth.json`, in `%USERPROFILE%`, `$HOME`, `$XDG_DATA_HOME` and the WSL distributions mounted under `\\wsl.localhost`.
- The newest readable database wins, so a recent login in either environment is picked up.
- Files are opened read only.

Next:

```bash
cd quota-core
cargo test
```
