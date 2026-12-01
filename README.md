# tr7n7t7 · Sovereign Command Portal & Production Cluster Guide

Pure-Rust static portal, verification tool, and production release package for **tr7n7t7.com** across **Kuroshio Gyre**, **Atlantis**, **Lemuria**, and **Nautilus**.

- **Zero JavaScript / Zero Python Policy:** Core site generation, verification, and local preview (`src/main.rs`) are 100% Rust. Published pages under `dist/` enforce strict Content Security Policy headers (`dist/_headers`), with `script-src 'none'` on all main pages and isolated Google Identity Services (`GSI`) scoping restricted strictly to `/verify-node*` (`dist/verify-node.html`).
- **Geodesy & Privacy:** Spatial node and planetary anchors use 64-bit WGS84 / `f64` ECEF coordinates filtered through `LocationDisclosurePolicy` (`ObfuscatedSector` / `PrivateVaultOnly`).

---

## 1. Sovereign Portal Matrix (`tr7n7t7.com/portal`)

- **Production URL:** [`https://tr7n7t7.com/portal`](https://tr7n7t7.com/portal) (served from [`dist/portal.html`](dist/portal.html), HTTP `200`, CSP `script-src 'none'`)
- **Companion Site Pages (`dist/`):**
  - `/` (`dist/index.html`) — Sovereign Field Kit overview (Kuroshio Office, Kuroshio OS, Nautilus partition tiers)
  - `/kuroshio-office` (`dist/kuroshio-office.html`) — Samsung mobile/tablet Gigpet Butler, 3D Splat anchor, and Continuity pairing
  - `/kuroshio-os` (`dist/kuroshio-os.html`) — Edge-RPi appliance, offline Nautilus globe partition, and pull-based OTA
  - `/checkout` (`dist/checkout.html`) — HeavenlyBound 3D storefront, Stripe, and Solana Pay (CYAN/USDC) Coral Escrow
  - `/verify-node` (`dist/verify-node.html`) — Account verification and registered node listing via `auth.tr7n7t7.com`

### Hub Matrix: 6 Command & Control Tiles

Defined in [`dist/portal.html`](dist/portal.html):

| # | Tile | Target URL / Route | Capability |
| :--- | :--- | :--- | :--- |
| 1 | **Remote Compute** | `http://10.0.0.60:8901` | Browser-native WebRTC / remote desktop stream control with pure-Rust Linux `/dev/uinput` injection (see [Section 3](#3-launching-remote-compute--webrtc-signaling) for Continuity Shell & `:8901` link status). |
| 2 | **HeavenlyBound 3D** | `https://play.tr7n7t7.com` | Flagship 3D tactical world model and vehicle simulator powered by pure-Rust WASM (`lemuria_leptos_client.wasm`), Rapier3D CCD, and Nautilus ECEF terrain. |
| 3 | **3D Spatial Office** | `http://10.0.0.60:8899/office` *(workstation / tunnel: `https://office.tr7n7t7.com`)* | Collaborative executive office with Team 7 agents (`triton`, `sebastian`, `ursula`), Tokio M:N runtime, blackboard WAL, and 2-of-3 quorum governance. |
| 4 | **Theater & Siren Radio** | `https://radio.tr7n7t7.com/live.mp3` | 24/7 Seven Daughters Siren Frequency Radio (`432 Hz` base, `:8082`) synced with automated RSS news bulletins (`data/siren_news_feed.json`) and Cinema Media (`:8085`). |
| 5 | **Nautilus Earth Twin** | `https://lite.tr7n7t7.com` | 64-bit WGS84 ECEF planetary digital twin with live ADS-B, maritime AIS, satellite orbits, and `LocationDisclosurePolicy` privacy fog. |
| 6 | **Cluster Key Vault** | `http://10.0.0.60:8081/api/vault/keys` | ChaCha20-Poly1305 encrypted credential vault for Solana seeds, Google FedCM tokens, and AI Revolver keys under 2-of-3 quorum. |

---

## 2. Required Ports & Systemd User Service Setup

All edge and workstation daemons are pure-Rust binaries managed as user units under `~/.config/systemd/user/` (with `nftables` isolation restricting cluster services to `127.0.0.1` and `10.0.0.0/24`).

### Core Production Port Matrix

| Port | Bind Scope | Systemd Unit | Binary | Role & Key Endpoints |
| :--- | :--- | :--- | :--- | :--- |
| **8081** | `0.0.0.0:8081` *(LAN/Loopback)* | `atlantis-home-node.service` | `home_node --headless` | Double-Entry Tide Ledger, ChaCha20-Poly1305 Vault (`GET /api/vault/keys`, `/api/vault/export`), SBIR Audit (`GET /api/audit/sbir`), Maps Proxy, `GET /health`. Also binds `:9001` for OpenRaft consensus. |
| **8082** | `0.0.0.0:8082` | `siren-radio.service` | `siren_radio_broadcaster` | 24/7 Seven Daughters MP3 broadcaster (`GET /live.mp3`, `/stream`, `/api/status`, `/api/playlist`, `/health`). Consumes `data/siren_news_feed.json`. |
| **8084** | `0.0.0.0:8084` | `ai-revolver.service` | `ai_revolver_gateway` | Multi-chamber AI Revolver (`GET /health`, `GET /v1/models`, `POST /v1/chat/completions`), pulling vault keys from `:8081` and local inference from `:11434` / `:1235`. |
| **8087** | `127.0.0.1:8087` *(Workstation)* | `ash-compute.service` | `ash_compute_daemon` | Ash Vulkan headless compute & DRM/KMS daemon (`GET /health`, `VulkanAsh` discrete GPU). *(Note: on Pi nodes, `auth_api` may bind `127.0.0.1:8087` while workstation `auth_api` binds `127.0.0.1:8088`.)* |
| **8088** | `127.0.0.1:8088` *(Workstation)* | `atlantis-auth-api.service` | `auth_api` | Isolated public Auth API (Google FedCM `/api/auth/oidc`, `/api/auth/nodes`, `/api/auth/node-browser/capability`, `/api/auth/node-browser/sessions`). Exposed publicly via `auth.tr7n7t7.com` with strict non-wildcard `ATLANTIS_AUTH_ORIGINS`. |
| **8089** | `0.0.0.0:8089` *(Screen Pi `10.0.0.60`)* | *(from `atlantis-node`)* | `kuroshio_messenger` | Pure-Rust quick messenger, agent command acks, and WebSocket push bridge (`/api/messenger/messages`, `/api/messenger/ws`). |
| **8899** | `0.0.0.0:8899` *(Workstation)* | `herdr-rust-office.service` | `herdr_rust_office` | 3D Spatial Office (`/office`), Kuroshio Studio, Grand Warden (`/warden`, `/api/warden/proposals`), Boardroom Failover (`/api/boardroom/failover`, `/api/boardroom/a2ui/failover`), `/api/cluster/health`, `/api/team7/resources`. |
| **8900** | `127.0.0.1:8900` | `kuroshio-actuator.service` | `kuroshio-actuator` | Quorum-protected typed OS/firewall actuator (`POST /api/actuator/dispatch` requiring 2-of-3 Ed25519 signatures from `triton`, `sebastian`, `ursula`). |

#### Supporting Cluster Ports

- **8901 / 8902** (`kuroshio-pi-link.service`, `kuroshio_pi_link`): Dual-bearer Wi-Fi/LAN & Bluetooth RFCOMM P2P link and DTN tethering gateway (`/health`, `/api/link/status`, `/api/link/send`, `/api/link/inbox`, `/api/link/tether/status`).
- **8085** (`cinema-media.service`, `cinema_media_service`): Sovereign Cinema & Media VOD/schedule server.
- **8086** (`atlantis-sonar.service`, `atlantis_sonar`): Signed Sonar telemetry WebSocket/HTTP service.
- **5050** (`codex-studio.service`, `codex_studio`): Codex Studio multimodal harness.
- **8787** (`charter-cyan.service`, `charter_cyan`): Charter Cyan quantitative engine.
- **8765** (`lemuria-server.service`, `lemuria_server`): Local HeavenlyBound static + WebSocket server.
- **1235** (`kuroshio-model-runtime.service`, `mistralrs`) & **11434** (`ollama.service`): Loopback local LLM inference runtimes.

### Systemd User Service Setup

1. **Enable lingering so user services survive logout:**
   ```bash
   loginctl enable-linger "$USER"
   ```

2. **Install / activate sealed node services (or reload existing `~/.config/systemd/user/*.service`):**
   ```bash
   # Sealed bundle verification & unit installation (installs into ~/.config/systemd/user when non-root):
   bash "/home/zero/projects/Kuroshio Gyre/dist_sealed_node/install_club_in_a_box.sh"

   # Or reload & start the full user-unit roster directly:
   systemctl --user daemon-reload
   systemctl --user enable --now \
     atlantis-home-node.service \
     atlantis-auth-api.service \
     siren-radio.service \
     ai-revolver.service \
     ash-compute.service \
     cinema-media.service \
     codex-studio.service \
     herdr-rust-office.service \
     kuroshio-actuator.service \
     kuroshio-pi-link.service \
     kuroshio-sysmon.service \
     atlantis-sonar.service \
     charter-cyan.service \
     lemuria-server.service \
     kuroshio-model-runtime.service \
     kuroshio-resource-sync.timer \
     cloudflared-radio.service
   ```

3. **Verify active units and listening sockets:**
   ```bash
   systemctl --user list-units --type=service --state=running
   ss -tlnp | grep -E ':(8081|8082|8084|8087|8088|8089|8899|8900|8901)\b'
   ```

> **Note on Cloudflare Tunnel (`cloudflared-radio.service`):** `/home/zero/.cloudflared/cloudflared-radio.ingress.yml` routes `office.tr7n7t7.com -> 127.0.0.1:8899`, `auth.tr7n7t7.com -> 127.0.0.1:8088`, and `radio.tr7n7t7.com` paths (`^/ws/.* -> :8086`, `^/media/.* -> :8081`, `^/(live\.mp3|status|api/status|health|...) -> :8082`, fallback `-> :8765`). Ensure `cloudflared-radio.service` is running on the active tunnel connector host so `office.`, `auth.`, and `radio.tr7n7t7.com` do not return Cloudflare `530`.

---

## 3. Launching Remote Compute & WebRTC Signaling

Remote screen control and peer-to-peer WebRTC state/display streaming span two pure-Rust subsystems:

### A. Continuity Layer Remote Desktop & `/dev/uinput` (`kuroshio-sdk`)

Implemented in `kuroshio-continuityd`, `kuroshio-continuity-os` (`LinuxUinputBridge` opening `/dev/uinput`, with X11 `XTest` / `VirtualInputSink` fallback), and `kuroshio-continuity-shell`.

1. **Ensure `/dev/uinput` write access** (or udev rule for the operator user) on the target Linux host.
2. **Start `kuroshio-continuity-shell` on loopback** (`ContinuityShellServer::start` enforces a loopback bind address for unauthenticated local UI control; expose externally only behind an authenticated tunnel/proxy):
   ```bash
   cd /home/zero/projects/kuroshio-sdk

   # Demo mode (Ocean Workstation <-> Field Laptop differential tile stream):
   cargo run -p kuroshio-continuity-shell -- --demo --bind 127.0.0.1:8765

   # Live host mode with X25519 + ChaCha20-Poly1305 P2P mesh on :9443 and remote input grant:
   KUROSHIO_BIND_ADDR=0.0.0.0:9443 \
   KUROSHIO_DEVICE_ID=screen-pi-60 \
   KUROSHIO_MOUNT_DIR=/mnt/kuroshio \
   cargo run -p kuroshio-continuity-shell -- \
     --bind 127.0.0.1:8765 \
     --allow-control-from <PEER_DEVICE_ID>
   ```
3. **Shell control & frame endpoints:**
   - `GET /api/state` — Continuity mesh & active workspace state
   - `GET /api/compositor/frame` / `GET /api/compositor/pixels` — Dirty-tile metadata & scaled RGBA preview frames
   - `POST /api/workspace/switch` — Attach remote desktop stream
   - `POST /api/workspace/input` — Dispatch `ContinuityInputEvent` over encrypted P2P datagrams to `/dev/uinput`
   - `POST /api/workspace/escape` — Immediately revoke remote control and return focus locally

### B. WebRTC Signaling & Owner-Scoped Node Browser Sessions (`auth_api` + `atlantis_protocol`)

Implemented in `Atlantis/crates/home_node/src/bin/auth_api.rs` (`:8088`) and `Atlantis/crates/atlantis_protocol/src/webrtc_sync.rs`.

1. **Configure `atlantis-auth-api.service` environment** with a public `wss://` or `https://` signaling URL (LAN/loopback signaling URLs are rejected by `SessionStore`):
   ```ini
   Environment=ATLANTIS_AUTH_BIND=127.0.0.1:8088
   Environment=ATLANTIS_NODE_BROWSER_OWNER_DID=did:atlantis:<owner_did>
   Environment=ATLANTIS_NODE_BROWSER_SIGNALING_URL=wss://stream.tr7n7t7.com/rtc
   ```
   Restart `atlantis-auth-api.service` and confirm `cloudflared-radio.service` exposes `https://auth.tr7n7t7.com`.

2. **Authenticate and register a node screen:**
   ```bash
   # 1) Exchange Google FedCM/OIDC ID token for an Atlantis Bearer session:
   curl -fsS -X POST https://auth.tr7n7t7.com/api/auth/oidc \
     -H "Content-Type: application/json" \
     -d '{"id_token":"<GOOGLE_ID_TOKEN>"}'

   # 2) Register node with 64-bit ECEF anchor and public wss:// signaling URL:
   curl -fsS -X POST https://auth.tr7n7t7.com/api/auth/nodes \
     -H "Authorization: Bearer <SESSION_TOKEN>" \
     -H "Content-Type: application/json" \
     -d '{
       "node_id": "screen_pi_60",
       "label": "Screen Pi (Sebastian)",
       "office_id": "kuroshio_hq",
       "role": "display",
       "stream_signaling_url": "wss://stream.tr7n7t7.com/rtc",
       "ecef_anchor": [-1153000.0, -5462000.0, 3070000.0],
       "screens": [{"screen_id":"display-0","display_label":"Primary HDMI","width_px":1920,"height_px":1080,"refresh_hz":60,"is_primary":true,"stream_available":true}]
     }'
   ```

3. **Probe capability & mint a WebRTC signaling session ticket:**
   ```bash
   # Check node-browser readiness:
   curl -fsS https://auth.tr7n7t7.com/api/auth/node-browser/capability \
     -H "Authorization: Bearer <SESSION_TOKEN>"

   # Create owner-scoped signaling session (returns session_id + signaling_endpoint):
   curl -fsS -X POST https://auth.tr7n7t7.com/api/auth/node-browser/sessions \
     -H "Authorization: Bearer <SESSION_TOKEN>" \
     -H "Content-Type: application/json" \
     -d '{"office_id":"kuroshio_hq","node_id":"screen_pi_60","screen_id":"display-0"}'
   ```
   Peers exchange `SignalingEnvelope` messages (`Offer`, `Answer`, `IceCandidate`, `PeerJoined`, `PeerLeft`) over the returned `signaling_endpoint` using STUN (`stun:stun.l.google.com:19302`, `stun:relay.atlantis.mesh:3478`) to negotiate `kuroshio-sync` (60 Hz `SnapshotFrame`) and `kuroshio-reliable` DataChannels.

---

## 4. Pure-Rust Messenger (`kuroshio_messenger` on `:8089`) API Usage

Source: `/home/zero/projects/atlantis-node/crates/kuroshio_messenger/src/main.rs` (Axum HTTP + WebSocket server bound to `0.0.0.0:${PORT:-8089}`).

### Build & Launch

```bash
cd /home/zero/projects/atlantis-node
PORT=8089 cargo run --release -p kuroshio_messenger
```

### API Endpoints & Examples

1. **Dispatch a message / compute command (`POST /api/messenger/messages`):**
   Accepts `SendMessageRequest` (`to`, `text`, optional `voice_raw_pcm_b64`). Supported agent responders include `triton`, `sebastian`, `ursula`, and the default Team 7 Astromech handler:
   ```bash
   curl -fsS -X POST http://10.0.0.60:8089/api/messenger/messages \
     -H "Content-Type: application/json" \
     -d '{"to":"triton","text":"Report readiness of sovereign cluster nodes"}'
   ```
   Example response:
   ```json
   {"id":"msg_1795908100711","from":"operator","to":"triton","text":"Report readiness of sovereign cluster nodes","audio_transcript":null,"timestamp_ms":1795908100711}
   ```

2. **Read message history (`GET /api/messenger/messages`):**
   Returns up to the latest 100 `ChatMessage` entries including agent acknowledgments:
   ```bash
   curl -fsS http://10.0.0.60:8089/api/messenger/messages
   ```

3. **Subscribe to real-time WebSocket chat (`GET /api/messenger/ws`):**
   Connect any WebSocket client to `ws://10.0.0.60:8089/api/messenger/ws` (or `ws://127.0.0.1:8089/api/messenger/ws` when running locally) to receive live JSON `ChatMessage` broadcast frames as messages and agent replies arrive.

---

## 5. Building, Verifying & Serving This Site (`tr7n7t7_site`)

```bash
cd "/home/zero/projects/Kuroshio Gyre/tr7n7t7_site"

# Run unit tests (Zero-JS verification, SHA-256, Base64):
cargo test --release

# Regenerate core site artifacts into dist/:
cargo run --release -- build dist

# Verify CSP, Fortress palette tokens, and Zero-JS invariants:
cargo run --release -- verify dist

# Serve local preview (default 127.0.0.1:8088; use an alternate port if auth_api occupies 8088):
cargo run --release -- serve dist 127.0.0.1:8098
```

> **Note:** `dist/portal.html` is served directly on Cloudflare Pages at `https://tr7n7t7.com/portal`, while `src/main.rs` (`SITE_FILES` / `cmd_serve`) currently manages the 11 core artifacts (`index.html`, `kuroshio-office.html`, `kuroshio-os.html`, `verify-node.html`, `verify-node.js`, `checkout.html`, `styles.css`, `underwater-fortress.webp`, `robots.txt`, `manifest.webmanifest`, `_headers`) and maps `/`, `/kuroshio-office`, `/kuroshio-os`, and `/verify-node` in `serve`.
