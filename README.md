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

- **Native & Non-Blocking:** Immediate-mode native GUI powered by `eframe` / `egui` (`0.38`, lightweight `glow` renderer, `multisampling: 0`) paired with a single-threaded `tokio` background worker and a shared `reqwest::Client` so HTTP calls never freeze the UI.
- **Rustls TLS Out of the Box:** Uses `reqwest` with `rustls-tls` (no OpenSSL setup required on Windows, Linux, or macOS).
- **Standalone Windows Binary:** Embeds fonts, app icon, and static CRT (`+crt-static`) with `#![windows_subsystem = "windows"]` so the release `.exe` (~6.4 MB) runs out of the box with no console window or external DLLs.
- **Offline-First JSON Persistence:** Collections, environments, request history, and workspace state auto-save to human-readable `.json` files under `data/`.
- **Full Request Builder:** Supports `GET`, `POST`, `PUT`, `PATCH`, and `DELETE` with editable **Params**, **Headers** (plus quick `JSON Content-Type` and `Bearer Token` presets), **Auth**, and **Body** (**JSON** with one-click **Format JSON** validation, or **Multipart Form-Data** with text/file fields, native file picker, and drag-and-drop).
- **Request History Log:** Automatically persists the 50 most recent calls (FIFO with truncated 4 KB previews) to `data/history.json` with one-click load and instant **Replay**.
- **Keyboard Shortcuts:** `Enter` / `Ctrl+Enter` to send, `Ctrl+L` to focus and select the URL bar, `Ctrl+N` to create a new request, and `Ctrl+F` to focus the sidebar filter.
- **Authentication Tab:** Built-in support for **No Auth**, **Bearer Token**, **Basic Auth**, and **API Key** (header or query parameter), complete with secret masking/reveal and `{{VARIABLE}}` substitution.
- **Environment Variables:** Define multiple environments in a dedicated modal and interpolate `{{VARIABLE}}` placeholders across URLs, query params, headers, auth credentials, form fields, and JSON bodies (with a live resolved URL preview).
- **cURL & Postman Collection v2.1 Interop (Zero Heavy Dependencies):**
  - **Import cURL Modal & Smart URL Paste:** Paste single-line or multiline cURL commands (Unix `\` and Windows `^` continuations, Chrome/Firefox DevTools output) into the modal or directly into the URL bar.
  - **Copy as cURL:** Generate and copy a clean multiline `curl` command with active environment variables applied.
  - **Postman Collection v2.1 Import & Export:** Import Postman v2.1 `.json` collections (folders, URLs, params, headers, raw JSON, `formdata`, auth) and export any Pigeon collection to Postman v2.1 JSON.
- **Rich Response Inspector:** Color-coded status badges, round-trip latency (`ms`), payload size (`B` / `KB` / `MB`), Pretty/Raw toggle, one-click **Copy**, and a striped, resizable **Headers** table.
- **Zero-Overhead JSON Syntax Highlighting:** Custom single-pass `egui::text::LayoutJob` highlighter (no heavy `syntect` dependency) for crisp, low-RAM JSON viewing.
- **Polished Dark Theme & Typography:** Custom obsidian-and-indigo dark palette, embedded **Roboto** + **JetBrains Mono** fonts, monochrome **Phosphor** vector icons, and Top/Bottom or Left/Right split-view toggle.

---

## Interface Overview

- **Left Sidebar:** Pigeon icon and title, `+ New Request` (`Ctrl+N`) and **New Collection** buttons, `cURL` & `Postman` import buttons, `Environments` selector/editor, **`Collections` / `History`** tab switcher, `Filter requests...` (`Ctrl+F`) search bar, collapsible collections (with rename, Postman export, duplicate, and delete), and a 50-item **History** log with one-click **Replay**.
- **Top Request Bar:** Color-coded HTTP method dropdown, monospace URL input (`Ctrl+L` to focus/select, `Enter` to send, smart `curl` paste), primary **Send** button (with loading spinner), and a split-layout toggle (Top/Bottom vs. Left/Right).
- **Request Pane:** Editable request name, live resolved URL preview when `{{VARIABLE}}` placeholders are present, `cURL` copy button, and `Params`, `Headers`, `Auth`, and `Body` (`JSON` / `Form-Data`) tabs. Changes auto-save locally to `data/`.
- **Response Pane:** Color-coded HTTP status badge, response time (`ms`), payload size (`B` / `KB` / `MB`), Pretty/Raw toggle, `Copy` button, and `Body` / `Headers` tabs.

---

## How to Use

### 1. Creating, Sending & Shortcuts
- Click **`+ New Request`** in the left sidebar (or press **`Ctrl+N`**) to create a request.
- Select an HTTP method (`GET`, `POST`, `PUT`, `PATCH`, `DELETE`), enter a target URL, and click **Send**.
- **Keyboard Shortcuts:**
  - **`Enter`** (in URL bar) or **`Ctrl+Enter`** (global): Send the active request
  - **`Ctrl+L`**: Focus and select all text in the URL bar
  - **`Ctrl+N`**: Create and select a new request in the active collection
  - **`Ctrl+F`**: Switch to `Collections` and focus the sidebar filter input

### 2. Query Params, Headers, JSON & Multipart Form-Data
- Use the **`Params`** and **`Headers`** tabs to add key-value rows. Toggle individual rows on or off with the checkbox without deleting them.
- In **`Headers`**, use the **`+ JSON Content-Type`** or **`+ Bearer Token`** preset chips for common headers.
- In **`Body`**, toggle between **`JSON`** and **`Form-Data`**:
  - **JSON:** Edit raw JSON in the monospace editor and click **`Format JSON`** to validate and pretty-print your payload. If valid JSON is sent without an explicit `Content-Type` header, Pigeon automatically adds `Content-Type: application/json`.
  - **Form-Data:** Add `Text` or `File` fields, click **`Browse`** to choose a local file (or drag-and-drop files onto the window), and send — `reqwest` automatically sets the multipart boundary header.

### 3. Request History & Replay
- Switch the sidebar to **`History`** to view up to the 50 most recent requests with HTTP status, latency, and timestamp (persisted in `data/history.json`).
- Click any history entry to load it into the editor, or click the **Play** button on an entry to load and replay it immediately. Use the trash icon to clear history.

### 4. Authentication
- Open the **`Auth`** tab and choose between:
  - **No Auth**
  - **Bearer Token** — sends `Authorization: Bearer <token>`
  - **Basic Auth** — encodes `username:password` into an `Authorization: Basic` header
  - **API Key** — sends your key/value as either an HTTP **Header** or a **Query Param**
- Click the **eye icon** next to the auth selector to toggle secret masking on or off. All auth fields support `{{VARIABLE}}` placeholders.

### 5. Environment Variables (`{{VARIABLE}}`)
- Click **`Environments`** in the sidebar to open the Environments modal.
- Create or edit environments and add variables — for example:
  - `BASE_URL` = `https://jsonplaceholder.typicode.com`
  - `API_TOKEN` = `your-secret-token`
- Mark an environment as **Active**, then reference variables anywhere using `{{BASE_URL}}/posts` or `{{API_TOKEN}}`. When a URL contains placeholders, Pigeon displays the resolved URL preview right in the Request Pane header.

### 6. cURL & Postman Collection v2.1 Import / Export
- **Import cURL:** Click **`cURL`** in the sidebar (or paste text starting with `curl ` directly into the top URL bar) to parse Chrome/Firefox DevTools or terminal cURL commands.
- **Copy as cURL:** Click the **`cURL`** button in the top-right of the Request Pane to copy a formatted multiline `curl` command (with active environment variables resolved) to your clipboard.
- **Import Postman v2.1:** Click **`Postman`** in the sidebar, choose a `.json` file via **`Browse File...`** or paste the JSON directly, and import all requests (including nested folders, query params, headers, auth, raw JSON, and `formdata`).
- **Export Postman v2.1:** Click the **Export** icon on any collection header in the sidebar to save a valid Postman Collection v2.1 `.json` file.

### 7. Collections, Filtering & Local Storage
- Organize requests into collapsible collections and filter them instantly using **`Filter requests...`** (`Ctrl+F`).
- All edits auto-save to human-readable JSON files in the local `data/` directory (`data/collections/`, `data/environments/`, `data/history.json`, and `data/workspace.json`).
- > **Security Note:** `/data` is listed in `.gitignore` by default. Keep `/data` ignored if your collections or environments contain real API keys, bearer tokens, or passwords.

### 8. Inspecting Responses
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
├── .cargo/config.toml                   # Static CRT linking (+crt-static) on Windows MSVC
├── assets/
│   ├── icon.png                         # Embedded app icon (viewport + sidebar logo)
│   ├── icon.ico                         # Multi-resolution Windows executable icon
│   └── fonts/
│       ├── Roboto-Regular.ttf           # Embedded UI proportional font
│       └── JetBrainsMono-Regular.ttf    # Embedded monospace font for URLs & JSON
├── build.rs                             # Embeds icon.ico and Windows executable metadata via winres
├── src/
│   ├── main.rs                          # App entry point, glow setup, single-thread Tokio worker, shortcuts
│   ├── models.rs                        # Core structs (HttpMethod, AuthConfig, BodyMode, HistoryEntry, Collection)
│   ├── http_client.rs                   # Shared reqwest client, multipart uploads, auth, {{VARIABLE}} substitution
│   ├── curl.rs                          # Pure-Rust cURL tokenizer/parser and multiline cURL generator
│   ├── interop.rs                       # Pure-serde_json Postman Collection v2.1 import & export
│   ├── storage.rs                       # Offline-first Git-friendly JSON persistence under data/
│   ├── theme.rs                         # Pigeon dark palette, custom fonts, and Phosphor icon registration
│   └── ui/
│       ├── mod.rs                       # Shared widgets (badges, tabs, icon buttons, key-value editor)
│       ├── sidebar.rs                   # Collections/History tabs, filter, Environments/cURL/Postman modals
│       ├── request_pane.rs              # Request editor (Params, Headers, Auth, JSON/Form-Data Body, Copy cURL)
│       └── response_pane.rs             # Response viewer, headers table, zero-overhead JSON highlighter
└── Cargo.toml                           # Trimmed dependencies and size-optimized release profile
```

---

## Tech Stack

- **[eframe](https://crates.io/crates/eframe) / [egui](https://crates.io/crates/egui) / [egui_extras](https://crates.io/crates/egui_extras)** (`0.38`) — Native immediate-mode GUI with the lightweight `glow` OpenGL backend (without `wgpu`, `persistence`, `accesskit`, or `default_fonts`)
- **[egui-phosphor](https://crates.io/crates/egui-phosphor)** (`0.15`) — Monochrome vector icon set
- **[reqwest](https://crates.io/crates/reqwest)** (`0.12`, `rustls-tls` + `json` + `multipart`) — Async HTTP client without OpenSSL dependencies
- **[tokio](https://crates.io/crates/tokio)** (`1`, single-threaded `rt` + `macros` + `time` + `sync`) — Lightweight single-thread async worker for non-blocking HTTP execution
- **[serde](https://crates.io/crates/serde) & [serde_json](https://crates.io/crates/serde_json)** (`1`) — Local JSON persistence, JSON formatting, and Postman v2.1 interop
- **[rfd](https://crates.io/crates/rfd)** (`0.16`) — Native OS file open/save dialogs for multipart file uploads and Postman import/export
- **[image](https://crates.io/crates/image)** (`0.25`, `png`) & **[winres](https://crates.io/crates/winres)** (`0.1`) — Downscaled embedded icons and native Windows `.exe` icon resources

---

## Roadmap

- [ ] WebSocket testing support (`tokio-tungstenite`)
- [ ] OpenAPI / Swagger spec import
- [ ] Headless CLI runner for automated collection testing in CI
- [ ] GraphQL query & schema explorer mode

---

## License

No license file is included in this repository yet.
