<div align="center">

<img src="assets/icon.png" alt="Pigeon Logo" width="110" />

# Pigeon

**A fast, offline-first native API client built in Rust.**
No cloud. No forced accounts. No Electron bloat — just deliver the payload.

![Rust](https://img.shields.io/badge/Rust-2024-000000?style=for-the-badge&logo=rust&logoColor=white)
![GUI](https://img.shields.io/badge/GUI-egui%20%2F%20eframe-5E6AD2?style=for-the-badge)
![RAM](https://img.shields.io/badge/RAM-~40%20MB-22C55E?style=for-the-badge)
![License](https://img.shields.io/badge/License-MIT-1E1E26?style=for-the-badge)

<!-- Add assets/screenshot.png here:
<img src="assets/screenshot.png" alt="Pigeon Screenshot" width="100%" />
-->

</div>

---

## Why Pigeon?

Modern API clients have grown into heavy, cloud-locked Electron applications that consume hundreds of megabytes of memory and require an account just to send a local `GET` request. **Pigeon** is a lightweight, native desktop alternative built with Rust, `eframe`/`egui` (`glow` backend), and `tokio` — designed to open instantly, stay out of your way, and store your workspace as plain local JSON files.

| | Pigeon | Typical Electron Clients |
| :--- | :--- | :--- |
| **Memory Usage** | ~40 MB | ~600 MB – 1.5 GB |
| **Startup Time** | Near-instant | Typically 3 – 8 s |
| **Account Required** | No (offline-first) | Usually required |
| **Data Storage** | Local Git-friendly JSON | Cloud sync / proprietary |

---

## Features

- **Native & Non-Blocking:** Immediate-mode native GUI powered by `eframe` / `egui` (`0.38`, lightweight `glow` renderer) paired with a 2-worker-thread `tokio` runtime and `std::sync::mpsc` channels so HTTP calls never freeze the UI.
- **Rustls TLS Out of the Box:** Uses `reqwest` with `rustls-tls` (no OpenSSL setup required on Windows, Linux, or macOS).
- **Offline-First JSON Persistence:** Collections, environments, and workspace state auto-save to human-readable `.json` files under `data/`.
- **Full Request Builder:** Supports `GET`, `POST`, `PUT`, `PATCH`, and `DELETE` with editable **Params**, **Headers** (plus quick `JSON Content-Type` and `Bearer Token` presets), **Auth**, and **Body** (with one-click **Format JSON** validation).
- **Authentication Tab:** Built-in support for **No Auth**, **Bearer Token**, **Basic Auth**, and **API Key** (header or query parameter), complete with secret masking/reveal and `{{VARIABLE}}` substitution.
- **Environment Variables:** Define multiple environments in a dedicated modal and interpolate `{{VARIABLE}}` placeholders across URLs, query params, headers, auth credentials, and JSON bodies (with a live resolved URL preview).
- **cURL Import & Export (Zero Extra Dependencies):**
  - **Import cURL Modal:** Paste single-line or multiline cURL commands (Unix `\` and Windows `^` continuations, Chrome/Firefox DevTools output).
  - **Smart URL Bar Paste:** Pasting a `curl ...` command directly into the URL bar automatically populates method, URL, params, headers, auth, and body.
  - **Copy as cURL:** Generate and copy a clean multiline `curl` command with active environment variables applied.
- **Rich Response Inspector:** Color-coded status badges, round-trip latency (`ms`), payload size (`B` / `KB` / `MB`), Pretty/Raw toggle, one-click **Copy**, and a striped, resizable **Headers** table.
- **Zero-Overhead JSON Syntax Highlighting:** Custom single-pass `egui::text::LayoutJob` highlighter (no heavy `syntect` dependency) for crisp, low-RAM JSON viewing.
- **Polished Dark Theme & Typography:** Custom obsidian-and-indigo dark palette, embedded **Roboto** + **JetBrains Mono** fonts, monochrome **Phosphor** vector icons, and Top/Bottom or Left/Right split-view toggle.

---

## Interface Overview

- **Left Sidebar:** Pigeon icon and title, `+ New Request` and **New Collection** buttons, `Import cURL` modal trigger, `Environments` selector/editor, `Filter requests...` search bar, and collapsible collections with inline rename, duplicate, and delete controls.
- **Top Request Bar:** Color-coded HTTP method dropdown, monospace URL input (supports `Enter` to send and smart `curl` paste), primary **Send** button (with loading spinner), and a split-layout toggle (Top/Bottom vs. Left/Right).
- **Request Pane:** Editable request name, live resolved URL preview when `{{VARIABLE}}` placeholders are present, `cURL` copy button, and `Params`, `Headers`, `Auth`, and `Body` tabs. Changes auto-save locally to `data/`.
- **Response Pane:** Color-coded HTTP status badge, response time (`ms`), payload size (`B` / `KB` / `MB`), Pretty/Raw toggle, `Copy` button, and `Body` / `Headers` tabs.

---

## How to Use

### 1. Creating & Sending Requests
- Click **`+ New Request`** in the left sidebar (or **`+`** on any collection header) to create a request.
- Select an HTTP method (`GET`, `POST`, `PUT`, `PATCH`, `DELETE`), enter a target URL, and click **Send**.
- **Shortcuts:** Press **`Enter`** while focused in the URL bar, or **`Ctrl+Enter`** (`Cmd+Enter` on macOS) from anywhere in the app to send the active request.

### 2. Query Params, Headers & JSON Body
- Use the **`Params`** and **`Headers`** tabs to add key-value rows. Toggle individual rows on or off with the checkbox without deleting them.
- In **`Headers`**, use the **`+ JSON Content-Type`** or **`+ Bearer Token`** preset chips for common headers.
- In **`Body`**, edit raw JSON in the monospace editor and click **`Format JSON`** to validate and pretty-print your payload. If valid JSON is sent without an explicit `Content-Type` header, Pigeon automatically adds `Content-Type: application/json`.

### 3. Authentication
- Open the **`Auth`** tab and choose between:
  - **No Auth**
  - **Bearer Token** — sends `Authorization: Bearer <token>`
  - **Basic Auth** — encodes `username:password` into an `Authorization: Basic` header
  - **API Key** — sends your key/value as either an HTTP **Header** or a **Query Param**
- Click the **eye icon** next to the auth selector to toggle secret masking on or off. All auth fields support `{{VARIABLE}}` placeholders.

### 4. Environment Variables (`{{VARIABLE}}`)
- Click **`Environments`** in the sidebar to open the Environments modal.
- Create or edit environments and add variables — for example:
  - `BASE_URL` = `https://jsonplaceholder.typicode.com`
  - `API_TOKEN` = `your-secret-token`
- Mark an environment as **Active**, then reference variables anywhere using `{{BASE_URL}}/posts` or `{{API_TOKEN}}`. When a URL contains placeholders, Pigeon displays the resolved URL preview right in the Request Pane header.

### 5. cURL Import & Export
- **Import via Modal:** Click **`Import cURL`** in the sidebar, paste any `curl` command (including Chrome/Firefox DevTools *Copy as cURL* in Bash or Windows CMD format), and click **Import** to add it as a new request.
- **Smart URL Bar Paste:** Paste text starting with `curl ` directly into the top URL field to instantly parse and fill the active request.
- **Copy as cURL:** Click the **`cURL`** button in the top-right of the Request Pane to copy a formatted multiline `curl` command (with active environment variables resolved) to your clipboard.

### 6. Collections, Filtering & Local Storage
- Organize requests into collapsible collections and filter them instantly using **`Filter requests...`**.
- All edits auto-save to human-readable JSON files in the local `data/` directory (`data/collections/`, `data/environments/`, and `data/workspace.json`).
- > **Security Note:** `/data` is listed in `.gitignore` by default. Keep `/data` ignored if your collections or environments contain real API keys, bearer tokens, or passwords.

### 7. Inspecting Responses
- Status badges are color-coded by HTTP class: **`2xx` Green**, **`3xx` Sky Blue**, **`4xx` Amber**, **`5xx` Red**.
- Valid JSON responses are automatically pretty-printed and syntax-highlighted. Use **`Pretty` / `Raw`** to switch views, **`Copy`** to copy the body, or switch to the **`Headers`** tab to inspect and select response headers.

---

## Quick Test

Try Pigeon right away against [JSONPlaceholder](https://jsonplaceholder.typicode.com):

1. **Fetch a post (`GET`)**
   - URL: `https://jsonplaceholder.typicode.com/posts/1`
   - Click **Send** → expects a `200 OK` syntax-highlighted JSON response.

2. **Create a post (`POST`)**
   - Method: `POST`
   - URL: `https://jsonplaceholder.typicode.com/posts`
   - Body (`Body` tab):
     ```json
     {
       "title": "hello pigeon",
       "body": "testing from rust",
       "userId": 1
     }
     ```
   - Click **Send** → expects a `201 Created` response with a generated `id`.

---

## Getting Started

### Prerequisites
- [Rust stable toolchain](https://rustup.rs/) (supports Rust 2024 edition)

### Run from Source
```bash
git clone https://github.com/fierysins1/pigeon.git
cd pigeon
cargo run --release
```

### Build a Standalone Release Binary
```bash
cargo build --release
```
The optimized, stripped binary is written to:
- **Windows:** `target/release/pigeon.exe`
- **Linux / macOS:** `target/release/pigeon`

---

## Project Structure

```text
pigeon/
├── assets/
│   ├── icon.png                         # Embedded app icon (viewport + sidebar logo)
│   └── fonts/
│       ├── Roboto-Regular.ttf           # Embedded UI proportional font
│       └── JetBrainsMono-Regular.ttf    # Embedded monospace font for URLs & JSON
├── src/
│   ├── main.rs                          # App entry point, eframe/glow setup, Tokio + mpsc loop
│   ├── models.rs                        # Core structs (HttpMethod, AuthConfig, ApiRequest, Collection, Environment)
│   ├── http_client.rs                   # Async reqwest execution, auth handling, {{VARIABLE}} substitution
│   ├── curl.rs                          # Pure-Rust cURL tokenizer/parser and multiline cURL generator
│   ├── storage.rs                       # Offline-first Git-friendly JSON persistence under data/
│   ├── theme.rs                         # Pigeon dark palette, typography, and Phosphor font registration
│   └── ui/
│       ├── mod.rs                       # Shared widgets (badges, tabs, icon buttons, key-value editor)
│       ├── sidebar.rs                   # Collections tree, search filter, Environments & Import cURL modals
│       ├── request_pane.rs              # Request editor (Params, Headers, Auth, Body, Copy as cURL)
│       └── response_pane.rs             # Response viewer, headers table, zero-overhead JSON highlighter
└── Cargo.toml                           # Dependencies and size-optimized release profile
```

---

## Tech Stack

- **[eframe](https://crates.io/crates/eframe) / [egui](https://crates.io/crates/egui) / [egui_extras](https://crates.io/crates/egui_extras)** (`0.38`) — Native immediate-mode GUI with the lightweight `glow` OpenGL backend
- **[egui-phosphor](https://crates.io/crates/egui-phosphor)** (`0.15`) — Monochrome vector icon set
- **[reqwest](https://crates.io/crates/reqwest)** (`0.12`, `rustls-tls` + `json`) — Async HTTP client without OpenSSL dependencies
- **[tokio](https://crates.io/crates/tokio)** (`1`, `rt-multi-thread` with 2 worker threads) — Async runtime for non-blocking HTTP execution
- **[serde](https://crates.io/crates/serde) & [serde_json](https://crates.io/crates/serde_json)** (`1`) — Collection/environment persistence and JSON formatting
- **[image](https://crates.io/crates/image)** (`0.25`, `png`) — Embedded icon decoding and in-memory downscaling

---

## Roadmap

- [ ] Request History log (persisted recent calls with one-click replay)
- [ ] Additional keyboard shortcuts (`Ctrl+L` focus URL, `Ctrl+N` new request, `Ctrl+F` filter sidebar)
- [ ] WebSocket testing support (`tokio-tungstenite`)
- [ ] Multipart form-data & file uploads
- [ ] OpenAPI / Postman collection import & export
- [ ] Headless CLI runner for automated collection testing in CI

---

## License

No license file is included in this repository yet.
