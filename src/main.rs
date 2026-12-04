use std::borrow::Cow;
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process;

const SITE_FILES: &[&str] = &[
    "index.html",
    "portal.html",
    "kuroshio-office.html",
    "kuroshio-os.html",
    "verify-node.html",
    "verify-node.js",
    "checkout.html",
    "styles.css",
    "underwater-fortress.webp",
    "robots.txt",
    "manifest.webmanifest",
    "_headers",
];

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        print_usage();
        process::exit(1);
    }

    let result = match args[1].as_str() {
        "build" => {
            if args.len() < 3 {
                Err("Missing <dist_dir> argument for `build`.".to_string())
            } else {
                let dist_dir = PathBuf::from(&args[2]);
                let staging_dir = args.get(3).map(PathBuf::from);
                cmd_build(&dist_dir, staging_dir.as_deref())
            }
        }
        "verify" => {
            if args.len() < 3 {
                Err("Missing <dist_dir> argument for `verify`.".to_string())
            } else {
                cmd_verify(&PathBuf::from(&args[2]))
            }
        }
        "stage-dir" => {
            if args.len() < 4 {
                Err("Missing <input_dir> <staging_dir> arguments for `stage-dir`.".to_string())
            } else {
                cmd_stage_dir(&PathBuf::from(&args[2]), &PathBuf::from(&args[3]))
            }
        }
        "serve" => {
            if args.len() < 3 {
                Err("Missing <dist_dir> argument for `serve`.".to_string())
            } else {
                let addr = args
                    .get(3)
                    .map(String::as_str)
                    .unwrap_or("127.0.0.1:8088");
                cmd_serve(&PathBuf::from(&args[2]), addr)
            }
        }
        other => Err(format!("Unknown subcommand `{other}`.")),
    };

    if let Err(err) = result {
        eprintln!("tr7n7t7_site error: {err}");
        process::exit(1);
    }
}

fn print_usage() {
    eprintln!(
        "Usage:\n  tr7n7t7_site build <dist_dir> [staging_dir]\n  tr7n7t7_site verify <dist_dir>\n  tr7n7t7_site stage-dir <input_dir> <staging_dir>\n  tr7n7t7_site serve <dist_dir> [bind_addr]"
    );
}

#[derive(Clone, Copy)]
enum ActiveNav {
    Home,
    Office,
    Os,
}

struct GeneratedAsset {
    rel_path: &'static str,
    mime_type: &'static str,
    ext_no_dot: &'static str,
    include_in_pages_assets: bool,
    contents: Cow<'static, [u8]>,
}

fn generate_all_assets() -> Vec<GeneratedAsset> {
    vec![
        GeneratedAsset {
            rel_path: "index.html",
            mime_type: "text/html; charset=utf-8",
            ext_no_dot: "html",
            include_in_pages_assets: true,
            contents: render_home_page().into_bytes().into(),
        },
        GeneratedAsset {
            rel_path: "portal.html",
            mime_type: "text/html; charset=utf-8",
            ext_no_dot: "html",
            include_in_pages_assets: true,
            contents: Cow::Borrowed(include_bytes!("../assets/portal.html")),
        },
        GeneratedAsset {
            rel_path: "kuroshio-office.html",
            mime_type: "text/html; charset=utf-8",
            ext_no_dot: "html",
            include_in_pages_assets: true,
            contents: render_office_page().into_bytes().into(),
        },
        GeneratedAsset {
            rel_path: "kuroshio-os.html",
            mime_type: "text/html; charset=utf-8",
            ext_no_dot: "html",
            include_in_pages_assets: true,
            contents: render_os_page().into_bytes().into(),
        },
        GeneratedAsset {
            rel_path: "verify-node.html",
            mime_type: "text/html; charset=utf-8",
            ext_no_dot: "html",
            include_in_pages_assets: true,
            contents: Cow::Borrowed(include_bytes!("../assets/verify-node.html")),
        },
        GeneratedAsset {
            rel_path: "checkout.html",
            mime_type: "text/html; charset=utf-8",
            ext_no_dot: "html",
            include_in_pages_assets: true,
            contents: Cow::Borrowed(include_bytes!("../assets/checkout.html")),
        },
        GeneratedAsset {
            rel_path: "verify-node.js",
            mime_type: "application/javascript; charset=utf-8",
            ext_no_dot: "js",
            include_in_pages_assets: true,
            contents: Cow::Borrowed(include_bytes!("../assets/verify-node.js")),
        },
        GeneratedAsset {
            rel_path: "styles.css",
            mime_type: "text/css; charset=utf-8",
            ext_no_dot: "css",
            include_in_pages_assets: true,
            contents: render_styles().into_bytes().into(),
        },
        GeneratedAsset {
            rel_path: "underwater-fortress.webp",
            mime_type: "image/webp",
            ext_no_dot: "webp",
            include_in_pages_assets: true,
            contents: Cow::Borrowed(include_bytes!("../assets/underwater-fortress.webp")),
        },
        GeneratedAsset {
            rel_path: "robots.txt",
            mime_type: "text/plain; charset=utf-8",
            ext_no_dot: "txt",
            include_in_pages_assets: true,
            contents: render_robots().into_bytes().into(),
        },
        GeneratedAsset {
            rel_path: "manifest.webmanifest",
            mime_type: "application/manifest+json; charset=utf-8",
            ext_no_dot: "webmanifest",
            include_in_pages_assets: true,
            contents: render_manifest().into_bytes().into(),
        },
        GeneratedAsset {
            rel_path: "_headers",
            mime_type: "text/plain; charset=utf-8",
            ext_no_dot: "",
            include_in_pages_assets: false,
            contents: render_headers().into_bytes().into(),
        },
    ]
}

fn pages_asset_key(b64: &str, ext_no_dot: &str) -> String {
    let mut key_input = String::with_capacity(b64.len() + ext_no_dot.len());
    key_input.push_str(b64);
    key_input.push_str(ext_no_dot);
    sha256_hex(key_input.as_bytes())[..32].to_string()
}

fn mime_type_for_ext(ext_no_dot: &str) -> &'static str {
    match ext_no_dot {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" | "cjs" => "application/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "webmanifest" => "application/manifest+json; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "txt" => "text/plain; charset=utf-8",
        "webp" => "image/webp",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

fn write_pages_staging_bundle(
    stage: &Path,
    upload_entries: &[(String, String, &str)],
    hashes: &[String],
    manifest_entries: &BTreeMap<String, String>,
) -> Result<(), String> {
    fs::create_dir_all(stage)
        .map_err(|e| format!("Failed creating staging dir {}: {e}", stage.display()))?;

    let mut payload_json = String::from("[\n");
    for (idx, (key, b64, ctype)) in upload_entries.iter().enumerate() {
        if idx > 0 {
            payload_json.push_str(",\n");
        }
        payload_json.push_str(&format!(
            "  {{\"base64\":true,\"key\":\"{}\",\"metadata\":{{\"contentType\":\"{}\"}},\"value\":\"{}\"}}",
            json_escape(key),
            json_escape(ctype),
            json_escape(b64)
        ));
    }
    payload_json.push_str("\n]\n");
    fs::write(stage.join("pages_upload_payload.json"), payload_json)
        .map_err(|e| format!("Failed writing pages_upload_payload.json: {e}"))?;

    let mut hashes_json = String::from("{\"hashes\":[");
    for (idx, key) in hashes.iter().enumerate() {
        if idx > 0 {
            hashes_json.push(',');
        }
        hashes_json.push_str(&format!("\"{}\"", json_escape(key)));
    }
    hashes_json.push_str("]}\n");
    fs::write(stage.join("pages_upsert_hashes.json"), hashes_json)
        .map_err(|e| format!("Failed writing pages_upsert_hashes.json: {e}"))?;

    let mut manifest_json = String::from("{");
    for (idx, (path_key, hash_val)) in manifest_entries.iter().enumerate() {
        if idx > 0 {
            manifest_json.push(',');
        }
        manifest_json.push_str(&format!(
            "\"{}\":\"{}\"",
            json_escape(path_key),
            json_escape(hash_val)
        ));
    }
    manifest_json.push_str("}\n");
    fs::write(stage.join("pages_manifest.json"), manifest_json)
        .map_err(|e| format!("Failed writing pages_manifest.json: {e}"))?;

    Ok(())
}

fn collect_dir_files(
    base: &Path,
    dir: &Path,
    out: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), String> {
    let entries = fs::read_dir(dir)
        .map_err(|e| format!("Failed reading directory {}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("Directory entry error in {}: {e}", dir.display()))?;
        let path = entry.path();
        let file_name = entry.file_name();
        let name = file_name.to_string_lossy();
        if name.starts_with('.') || name == "_headers" || name == "DIST_SHA256SUMS" {
            continue;
        }
        if path.is_dir() {
            collect_dir_files(base, &path, out)?;
        } else if path.is_file() {
            let rel = path
                .strip_prefix(base)
                .map_err(|e| format!("Failed stripping prefix {}: {e}", base.display()))?;
            let rel_unix = rel.to_string_lossy().replace('\\', "/");
            let bytes = fs::read(&path)
                .map_err(|e| format!("Failed reading {}: {e}", path.display()))?;
            out.insert(rel_unix, bytes);
        }
    }
    Ok(())
}

fn cmd_stage_dir(input_dir: &Path, stage: &Path) -> Result<(), String> {
    let mut files = BTreeMap::new();
    collect_dir_files(input_dir, input_dir, &mut files)?;
    if files.is_empty() {
        return Err(format!("No uploadable assets found in {}", input_dir.display()));
    }

    let mut upload_entries = Vec::with_capacity(files.len());
    let mut hashes = Vec::with_capacity(files.len());
    let mut manifest_entries = BTreeMap::new();

    for (rel_unix, raw) in &files {
        let ext_no_dot = Path::new(rel_unix)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        let ctype = mime_type_for_ext(ext_no_dot);
        let b64 = base64_encode(raw);
        let page_key = pages_asset_key(&b64, ext_no_dot);
        hashes.push(page_key.clone());
        manifest_entries.insert(format!("/{rel_unix}"), page_key.clone());
        upload_entries.push((page_key, b64, ctype));
    }

    write_pages_staging_bundle(stage, &upload_entries, &hashes, &manifest_entries)?;
    println!(
        "Staged {} assets from {} into {}",
        files.len(),
        input_dir.display(),
        stage.display()
    );
    Ok(())
}

fn cmd_build(dist_dir: &Path, staging_dir: Option<&Path>) -> Result<(), String> {
    fs::create_dir_all(dist_dir)
        .map_err(|e| format!("Failed creating {}: {e}", dist_dir.display()))?;

    let assets = generate_all_assets();
    let mut sha_lines = Vec::new();
    let mut upload_entries = Vec::new();
    let mut hashes = Vec::new();
    let mut manifest_entries = BTreeMap::new();

    for asset in &assets {
        let out_path = dist_dir.join(asset.rel_path);
        fs::write(&out_path, asset.contents.as_ref())
            .map_err(|e| format!("Failed writing {}: {e}", out_path.display()))?;

        let raw = asset.contents.as_ref();
        let file_sha = sha256_hex(raw);
        sha_lines.push(format!("{file_sha}  {}", asset.rel_path));

        if asset.include_in_pages_assets {
            let b64 = base64_encode(raw);
            let page_key = pages_asset_key(&b64, asset.ext_no_dot);

            hashes.push(page_key.clone());
            manifest_entries.insert(format!("/{}", asset.rel_path), page_key.clone());
            upload_entries.push((page_key, b64, asset.mime_type));
        }
    }

    if let Some(stage) = staging_dir {
        write_pages_staging_bundle(stage, &upload_entries, &hashes, &manifest_entries)?;

        fs::write(stage.join("DIST_SHA256SUMS"), sha_lines.join("\n") + "\n")
            .map_err(|e| format!("Failed writing DIST_SHA256SUMS: {e}"))?;
    }

    println!(
        "Built {} files into {}{}",
        assets.len(),
        dist_dir.display(),
        staging_dir
            .map(|s| format!(" (Pages Direct Upload JSON in {})", s.display()))
            .unwrap_or_default()
    );
    Ok(())
}

fn cmd_verify(dist_dir: &Path) -> Result<(), String> {
    for file in SITE_FILES {
        let p = dist_dir.join(file);
        let meta = fs::metadata(&p)
            .map_err(|e| format!("Missing expected file {}: {e}", p.display()))?;
        if meta.len() == 0 {
            return Err(format!("Generated file {} is empty", p.display()));
        }
    }

    let styles = fs::read_to_string(dist_dir.join("styles.css"))
        .map_err(|e| format!("Cannot read styles.css: {e}"))?;
    for token in ["#0b1015", "#0e171b", "#e2f4fb", "#5beaf2", "#ff82dc"] {
        if !styles.contains(token) {
            return Err(format!("styles.css missing Fortress theme token `{token}`"));
        }
    }

    for html_name in ["index.html", "kuroshio-office.html", "kuroshio-os.html"] {
        let html = fs::read_to_string(dist_dir.join(html_name))
            .map_err(|e| format!("Cannot read {html_name}: {e}"))?;
        let lower = html.to_ascii_lowercase();
        if lower.contains("<script") {
            return Err(format!(
                "Policy violation: `{html_name}` contains `<script` (Zero-JS rule violated)"
            ));
        }
        if !html.contains("Kuroshio Office") || !html.contains("Kuroshio OS") {
            return Err(format!(
                "`{html_name}` missing required focus on Kuroshio Office and Kuroshio OS"
            ));
        }
    }

    let headers = fs::read_to_string(dist_dir.join("_headers"))
        .map_err(|e| format!("Cannot read _headers: {e}"))?;
    if !headers.contains("script-src 'none'") {
        return Err("_headers missing `script-src 'none'` CSP directive".to_string());
    }

    println!(
        "Verified all {} artifacts in {} (Zero-JS CSP clean, Fortress tokens present, Office & OS focus verified).",
        SITE_FILES.len(),
        dist_dir.display()
    );
    Ok(())
}

fn cmd_serve(dist_dir: &Path, bind_addr: &str) -> Result<(), String> {
    let listener = TcpListener::bind(bind_addr)
        .map_err(|e| format!("Failed binding {bind_addr}: {e}"))?;
    println!("Serving {} on http://{bind_addr}", dist_dir.display());

    for stream in listener.incoming() {
        let mut stream = match stream {
            Ok(s) => s,
            Err(_) => continue,
        };
        let mut buf = [0u8; 4096];
        let n = match stream.read(&mut buf) {
            Ok(n) if n > 0 => n,
            _ => continue,
        };
        let req_line = String::from_utf8_lossy(&buf[..n])
            .lines()
            .next()
            .unwrap_or("")
            .to_string();
        let raw_path = req_line.split_whitespace().nth(1).unwrap_or("/");
        let clean_path = raw_path.split('?').next().unwrap_or("/");

        let mapped = match clean_path {
            "/" | "/index" | "/index.html" => "index.html",
            "/portal" | "/portal/" | "/portal.html" => "portal.html",
            "/kuroshio-office" | "/kuroshio-office/" | "/kuroshio-office.html" => {
                "kuroshio-office.html"
            }
            "/kuroshio-os" | "/kuroshio-os/" | "/kuroshio-os.html" => "kuroshio-os.html",
            "/verify-node" | "/verify-node/" | "/verify-node.html" => "verify-node.html",
            "/verify-node.js" => "verify-node.js",
            "/styles.css" => "styles.css",
            "/underwater-fortress.webp" => "underwater-fortress.webp",
            "/robots.txt" => "robots.txt",
            "/manifest.webmanifest" => "manifest.webmanifest",
            _ => "",
        };

        if mapped.is_empty() {
            let body = b"<h1>404 Not Found</h1>";
            let hdr = format!(
                "HTTP/1.1 404 Not Found\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(hdr.as_bytes());
            let _ = stream.write_all(body);
            continue;
        }

        let content_type = if mapped.ends_with(".html") {
            "text/html; charset=utf-8"
        } else if mapped.ends_with(".js") {
            "application/javascript; charset=utf-8"
        } else if mapped.ends_with(".css") {
            "text/css; charset=utf-8"
        } else if mapped.ends_with(".webp") {
            "image/webp"
        } else if mapped.ends_with(".webmanifest") {
            "application/manifest+json; charset=utf-8"
        } else {
            "text/plain; charset=utf-8"
        };

        if let Ok(bytes) = fs::read(dist_dir.join(mapped)) {
            let csp = if mapped == "verify-node.html" {
                "default-src 'none'; script-src 'self' https://accounts.google.com/gsi/; style-src 'self' 'unsafe-inline' https://accounts.google.com/gsi/; connect-src https://auth.tr7n7t7.com https://accounts.google.com/gsi/; frame-src https://accounts.google.com/gsi/; img-src 'self' data: https://accounts.google.com https://*.googleusercontent.com; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
            } else {
                "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; media-src 'self' https://radio.tr7n7t7.com; script-src 'none'; base-uri 'self'; frame-ancestors 'self'"
            };
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Security-Policy: {csp}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                bytes.len()
            );
            let _ = stream.write_all(hdr.as_bytes());
            let _ = stream.write_all(&bytes);
        }
    }
    Ok(())
}

fn render_layout(
    title: &str,
    description: &str,
    canonical_path: &str,
    active: ActiveNav,
    body_html: &str,
) -> String {
    let nav_cls = |target: ActiveNav, current: ActiveNav| -> &'static str {
        if matches!(
            (target, current),
            (ActiveNav::Home, ActiveNav::Home)
                | (ActiveNav::Office, ActiveNav::Office)
                | (ActiveNav::Os, ActiveNav::Os)
        ) {
            "nav-link is-active"
        } else {
            "nav-link"
        }
    };

    format!(
        r##"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{title}</title>
  <meta name="description" content="{description}">
  <meta name="theme-color" content="#0b1015">
  <link rel="canonical" href="https://tr7n7t7.com{canonical_path}">
  <link rel="manifest" href="/manifest.webmanifest">
  <link rel="stylesheet" href="/styles.css">
</head>
<body>
  <input type="checkbox" id="hc-toggle" class="hc-input" aria-label="Switch between Fortress and High Contrast theme">
  <div class="page">
    <a class="skip-link" href="#main-content">Skip to main content</a>
    <header class="topbar">
      <div class="container topbar-inner">
        <a class="brand" href="/">
          <svg class="brand-mark" viewBox="0 0 36 36" width="32" height="32" aria-hidden="true">
            <rect x="2" y="2" width="32" height="32" rx="8" fill="#0e171b" stroke="#5beaf2" stroke-width="2"/>
            <path d="M9 18c4.5-6.5 13.5-6.5 18 0-4.5 6.5-13.5 6.5-18 0z" fill="none" stroke="#5beaf2" stroke-width="2"/>
            <circle cx="18" cy="18" r="3.4" fill="#ff82dc"/>
          </svg>
          <span>
            <strong class="brand-name">tr7n7t7</strong>
            <small class="brand-sub">Kuroshio Gyre</small>
          </span>
        </a>
        <nav class="nav-links" aria-label="Primary navigation">
          <a class="{}" href="/">Overview</a>
          <a class="{}" href="/kuroshio-office">Kuroshio Office</a>
          <a class="{}" href="/kuroshio-os">Kuroshio OS</a>
          <a class="nav-link" href="/#architecture">Architecture</a>
          <a class="nav-link" href="/#install">Install</a>
          <a class="nav-link" href="/checkout">Checkout</a>
          <a class="nav-link" href="/verify-node">Club Invite</a>
          <a class="nav-link" href="https://discord.gg/xEbHMdB3mD" target="_blank" rel="noopener noreferrer">Alpha Discord</a>
        </nav>
        <div class="topbar-actions">
          <label for="hc-toggle" class="hc-label" title="Toggle Fortress High Contrast palette">High Contrast</label>
          <a class="pill-link pill-pink" href="/checkout">Checkout</a>
          <a class="pill-link" href="/verify-node">Club Invite</a>
          <a class="pill-link" href="https://discord.gg/xEbHMdB3mD" target="_blank" rel="noopener noreferrer">Alpha Discord</a>
          <a class="pill-link" href="https://play.tr7n7t7.com" target="_blank" rel="noopener noreferrer">Play</a>
          <a class="pill-link" href="https://lite.tr7n7t7.com" target="_blank" rel="noopener noreferrer">Lite HUD</a>
          <a class="pill-link pill-pink" href="https://radio.tr7n7t7.com/live.mp3" target="_blank" rel="noopener noreferrer">Siren Radio</a>
        </div>
      </div>
    </header>

    <main id="main-content">
      {body_html}
    </main>

    <footer class="site-footer">
      <div class="container footer-grid">
        <div>
          <strong class="brand-name">tr7n7t7 &middot; Kuroshio Gyre</strong>
          <p class="muted">Pure-Rust &amp; Goose sovereign planetary operating system, Kuroshio Office mobile/tablet companion, and Reincarnated in a Different World 3D digital twin.</p>
          <p><a class="btn btn-secondary" href="https://discord.gg/xEbHMdB3mD" target="_blank" rel="noopener noreferrer">Join Alpha Discord</a></p>
        </div>
        <div class="footer-col">
          <h3>Flagship Products</h3>
          <ul>
            <li><a href="/kuroshio-office">Kuroshio Office App (Samsung Mobile/Tablet &amp; Herdr 3D)</a></li>
            <li><a href="/kuroshio-os">Kuroshio OS (Edge-RPi, Touch Shell &amp; Continuity Layer)</a></li>
            <li><a href="/#architecture">Nautilus Disk Partition &amp; Live 1:1 Weather Clouds</a></li>
            <li><a href="/#install">Field Install &amp; OTA Auto-Update Guide</a></li>
          </ul>
        </div>
        <div class="footer-col">
          <h3>Network &amp; Community</h3>
          <ul>
            <li><a href="https://discord.gg/xEbHMdB3mD" target="_blank" rel="noopener noreferrer">discord.gg/49neTkhnA2 &middot; tr7n7t7 Alpha Discord</a></li>
            <li><a href="https://play.tr7n7t7.com" target="_blank" rel="noopener noreferrer">play.tr7n7t7.com &middot; Reincarnated in a Different World 3D &amp; WebXR</a></li>
            <li><a href="https://lite.tr7n7t7.com" target="_blank" rel="noopener noreferrer">lite.tr7n7t7.com &middot; Touch-Friendly Lite HUD</a></li>
            <li><a href="https://radio.tr7n7t7.com/live.mp3" target="_blank" rel="noopener noreferrer">radio.tr7n7t7.com &middot; Siren 24/7 Radio</a></li>
            <li><a href="https://github.com/Neptune537" target="_blank" rel="noopener noreferrer">github.com/Neptune537 &middot; Source Repos</a></li>
          </ul>
        </div>
      </div>
    </footer>
  </div>
</body>
</html>
"##,
        nav_cls(ActiveNav::Home, active),
        nav_cls(ActiveNav::Office, active),
        nav_cls(ActiveNav::Os, active),
    )
}

fn render_home_page() -> String {
    let body = r##"
      <section class="hero hero-ocean dive-hero" aria-labelledby="dive-title">
        <div class="container dive-hero-inner">
          <div class="hero-copy dive-content">
            <p class="eyebrow">Kuroshio Office &middot; Kuroshio OS &middot; Nautilus Earth Twin</p>
            <h1 id="dive-title">Sovereign Field Kit.</h1>
            <p class="lead">Run <strong>Kuroshio Office</strong> on your Samsung phone or tablet as a Gigpet Butler &amp; 3D Splat Sensor Anchor, paired untethered in the field with a touch-friendly <strong>Kuroshio OS</strong> Raspberry Pi node and a local Nautilus globe partition.</p>
            <div class="hero-cta">
              <a class="btn btn-primary" href="/kuroshio-office">Kuroshio Office App</a>
              <a class="btn btn-secondary" href="/checkout">Storefront &amp; Checkout</a>
              <a class="btn btn-ghost" href="/verify-node">Club Invite</a>
              <a class="btn btn-ghost" href="https://discord.gg/xEbHMdB3mD" target="_blank" rel="noopener noreferrer">Join Alpha Discord</a>
            </div>
          </div>
          <div class="dive-hero-art ocean-art" aria-hidden="true"></div>
        </div>
      </section>

      <section class="section section-alt" id="release-status" aria-labelledby="release-status-title">
        <div class="container">
          <div class="section-head">
            <span class="badge badge-cyan">RELEASE STATUS &middot; DECEMBER 2026</span>
            <h2 id="release-status-title">Field testing is open; production rollout is pending</h2>
            <p class="muted">The portal and current services are available for alpha testing. The full production release remains on hold while the team verifies encrypted identity recovery, a measured standby restore, controlled failover and rollback, access boundaries, and the final release artifacts.</p>
          </div>
          <p class="muted">Availability of a service does not mean that its production recovery path has passed acceptance. Join the Alpha Discord for testing updates.</p>
        </div>
      </section>

      <section class="section" id="siren-radio" aria-labelledby="siren-radio-title">
        <div class="container">
          <article class="card spotlight-card">
            <div class="card-header">
              <span class="badge badge-pink">24/7 SEVEN DAUGHTERS RANDOM SIREN RADIO</span>
              <span class="mono-meta">Pure Rust &middot; 432&ndash;963 Hz &middot; Shuffle: ON</span>
            </div>
            <h2 id="siren-radio-title">Live Random-Shuffle Radio Stream</h2>
            <p class="muted">Streaming 421+ tracks on continuous Fisher-Yates random rotation with zero JavaScript required.</p>
            <audio controls preload="none" src="https://radio.tr7n7t7.com/live.mp3" style="width:100%;max-width:480px;margin-top:0.75rem;" aria-label="Seven Daughters 24/7 Random Siren Radio"></audio>
            <div class="card-actions" style="margin-top:0.9rem;">
              <a class="btn btn-primary" href="https://radio.tr7n7t7.com/" target="_blank" rel="noopener noreferrer">Open Radio Console &amp; Random Track Skip</a>
              <a class="text-link" href="/portal">Open Command Hub Matrix &rarr;</a>
            </div>
          </article>
        </div>
      </section>

      <section class="section" id="ecosystem" aria-labelledby="products-title">
        <div class="container">
          <div class="section-head">
            <span class="badge badge-cyan">FLAGSHIP PRODUCTS</span>
            <h2 id="products-title">Untethered edge computing, mobile sensor embodiment, and 1:1 Earth simulation</h2>
            <p class="muted">Zero workstation required in the field. Carry a touch-enabled Screen Pi and a Samsung Galaxy phone or tablet over mobile hotspot or public Wi-Fi.</p>
          </div>
          <div class="grid-2">
            <article class="card spotlight-card product-card product-card-console">
              <div class="card-header">
                <span class="badge badge-pink">MOBILE &amp; TABLET APP + 3D BOARDROOM</span>
                <span class="mono-meta">Android ARM64 &middot; PWA &middot; DeX</span>
              </div>
              <h3>Kuroshio Office</h3>
              <p>Turns any Samsung Galaxy phone or tablet into a mobile <strong>Gigpet Butler, Sensor Anchor, and Herdr Command Deck</strong> paired privately to your Club Home Node.</p>
              <ul class="feature-list">
                <li><strong>3D Gaussian Splat Capture:</strong> Scan storefronts, rooms, and field sites into camera-relative 3D splats anchored to 64-bit WGS84 ECEF coordinates.</li>
                <li><strong>Private Vault Sync (<code>:8081</code>):</strong> Streams sensor feeds into a ChaCha20-Poly1305 vault governed by <code>LocationDisclosurePolicy</code> (never leaks raw GPS publicly).</li>
                <li><strong>Touch-First Herdr Boardroom:</strong> Direct Team 7 agents, inspect node health, and control 24/7 Siren Radio from portrait, tablet, or Samsung DeX.</li>
              </ul>
              <div class="card-actions">
                <a class="btn btn-primary" href="/kuroshio-office">Office App &amp; Pairing Guide</a>
                <a class="text-link" href="https://lite.tr7n7t7.com/" target="_blank" rel="noopener noreferrer">Launch Touch Lite HUD &rarr;</a>
              </div>
            </article>

            <article class="card spotlight-card product-card product-card-game">
              <div class="card-header">
                <span class="badge badge-cyan">TOUCH EDGE APPLIANCE &amp; DISTRO</span>
                <span class="mono-meta">Pure Rust + Goose &middot; ARM64 / x86_64</span>
              </div>
              <h3>Kuroshio OS &amp; Reincarnated in a Different World</h3>
              <p>An immutable, touch-friendly pure-Rust &amp; Goose operating system for Raspberry Pi 4/5 and desktop Vulkan workstations, hosting the local Nautilus Earth twin and automated OTA pulls.</p>
              <ul class="feature-list">
                <li><strong>Standalone Field Operation:</strong> Screen Pi runs <code>home_node</code>, <code>siren_radio</code>, touch Chromium/Vulkan kiosk, and <code>squeekboard</code> on-screen keyboard with zero workstation dependency.</li>
                <li><strong>Offline Nautilus Partition + Live Weather:</strong> Pre-stage Earth DEM &amp; base tiles on a dedicated disk partition so only live 1:1 weather clouds and telemetry stream dynamically.</li>
                <li><strong>Signed Automatic Updates:</strong> Systemd OTA timer pulls SHA-256 verified ARM64 bundles and WebAssembly updates automatically whenever Wi-Fi or hotspot connects.</li>
              </ul>
              <div class="card-actions">
                <a class="btn btn-secondary" href="/kuroshio-os">OS Architecture &amp; Disk Sizing</a>
                <a class="text-link" href="https://play.tr7n7t7.com/" target="_blank" rel="noopener noreferrer">Launch Reincarnated in a Different World &rarr;</a>
              </div>
            </article>
          </div>
        </div>
      </section>

      <section class="section section-alt" id="architecture" aria-labelledby="arch-title">
        <div class="container">
          <div class="section-head">
            <span class="badge badge-cyan">HOW THE SYSTEM WORKS</span>
            <h2 id="arch-title">Four-layer sovereign field architecture</h2>
            <p class="muted">Every component is written in Rust or zero-GC Goose micro-daemons, linked by 64-bit WGS84 ECEF coordinates.</p>
          </div>
          <div class="grid-2">
            <article class="card">
              <h3>1. Samsung Tablet / Phone (Kuroshio Office App)</h3>
              <p>Acts as your untethered controller, mobile hotspot, and physical sensor pod. Captures camera-relative 3D Gaussian Splats and IMU/GPS telemetry, converts anchors to <code>Wgs84GeoCoord</code> / <code>f64</code> ECEF, and syncs over LAN or Cloudflare Tunnel to your node without exposing raw personal coordinates on the public Gyre.</p>
            </article>
            <article class="card">
              <h3>2. Touch Screen Pi Node (Kuroshio OS Edge Appliance)</h3>
              <p>Boots into a Wayland (<code>labwc</code>) touch kiosk with capacitive multi-touch (<code>ft5x06</code>), <code>squeekboard</code> virtual keyboard, local <code>home_node</code> (<code>:8081</code>), <code>auth_api</code>, and 24/7 Seven Daughters Siren Radio (<code>:8082</code>). Operates completely standalone without the workstation or RF Pi.</p>
            </article>
            <article class="card">
              <h3>3. Local Nautilus Globe Partition + Live 1:1 Weather</h3>
              <p>Static planetary geometry (<code>NAUTDEM1</code> elevation grids, <code>NAUTMESH1</code> regional meshes, and Earth textures) resides on a dedicated local ext4 partition (<code>/mnt/nautilus-globe</code>). At runtime, the GPU streams static ground at zero bandwidth while rendering live 1:1 volumetric cloud decks and storm cells from the compact weather stream (~50&ndash;250 KB/min).</p>
            </article>
            <article class="card">
              <h3>4. Automatic OTA Pulls &amp; 3-Tier R2 Cache</h3>
              <p><code>kuroshio-ota-pull.timer</code> checks for signed ARM64 binary, Goose daemon, and WASM manifest updates every 15 minutes, verifying SHA-256 digests before atomic restart. Missing 3D tiles fall through L1 disk &rarr; L2 Cloudflare R2 (<code>renders.tr7n7t7.com</code>) &rarr; L3 Vault Maps proxy.</p>
            </article>
          </div>

          <div class="card table-wrap" style="margin-top: 1.6rem;">
            <table>
              <thead>
                <tr>
                  <th>Nautilus Partition Tier</th>
                  <th>Partition Size</th>
                  <th>Stored Offline on Disk</th>
                  <th>Streamed Live Over Hotspot</th>
                </tr>
              </thead>
              <tbody>
                <tr>
                  <td><strong>Tier 1 &middot; Field Core</strong></td>
                  <td><code>4 GB &ndash; 8 GB</code></td>
                  <td>Global macro sphere + 2K/4K PBR Earth maps, coarse global DEM (LOD 0&ndash;6), full 64 km Atlantis high-res region, Fortress <code>.nautpak</code></td>
                  <td>1:1 real-time weather cloud layer, Sonar/ADS-B tracks, Siren Radio</td>
                </tr>
                <tr>
                  <td><strong>Tier 2 &middot; Regional Pro (Recommended)</strong></td>
                  <td><code>32 GB &ndash; 64 GB</code></td>
                  <td>Global <code>NAUTDEM1</code> terrain up to ~90 m (LOD 0&ndash;9) + 30 m DEM &amp; <code>NAUTMESH1</code> city/corridor caches for active operating states</td>
                  <td>1:1 volumetric weather cloud stream (~50&ndash;250 KB/min) + live agent/player poses</td>
                </tr>
                <tr>
                  <td><strong>Tier 3 &middot; Continental / Whole-Earth</strong></td>
                  <td><code>128 GB</code> (fits on 238 GB SD) &ndash; <code>512 GB NVMe</code></td>
                  <td>Continental/global Copernicus GLO-30 30 m DEM (~95&ndash;140 GB zstd/quantized) + massive local 3D Tiles &amp; Gaussian Splat packs</td>
                  <td>Only dynamic 1:1 weather clouds, live telemetry frames, and Coral Escrow tips</td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>
      </section>

      <section class="section" id="install" aria-labelledby="install-title">
        <div class="container">
          <div class="section-head">
            <span class="badge badge-pink">QUICK INSTALL &amp; FIELD DEPLOYMENT</span>
            <h2 id="install-title">Deploy in the field in three steps</h2>
            <p class="muted">Designed for a Screen Pi + Samsung tablet/phone kit running on mobile hotspot or public Wi-Fi.</p>
          </div>
          <div class="grid-3">
            <article class="card">
              <h3>Step 1 &middot; Samsung Office App</h3>
              <p>On your Samsung phone or tablet, open Chrome or Samsung Internet:</p>
              <ol class="feature-list">
                <li>Visit <a href="https://lite.tr7n7t7.com" target="_blank" rel="noopener noreferrer">lite.tr7n7t7.com</a> (Touch Office/HUD) or <a href="https://play.tr7n7t7.com" target="_blank" rel="noopener noreferrer">play.tr7n7t7.com</a> (3D World / WebXR).</li>
                <li>Tap <strong>Menu &rarr; Add to Home screen</strong> to install the standalone fullscreen PWA.</li>
                <li>Sign in via <code>auth.tr7n7t7.com</code> to bind your Ed25519 DID and pair with your Screen Pi Home Node vault.</li>
              </ol>
            </article>
            <article class="card">
              <h3>Step 2 &middot; Screen Pi Touch Node</h3>
              <p>Flash a 64 GB+ SD card (or use your pre-provisioned 238 GB Screen Pi card) and run the turnkey installer:</p>
              <p><code>curl -fsSL https://renders.tr7n7t7.com/install_field_pi.sh | bash</code></p>
              <p class="muted">Or from a staged card: <code>bash ~/kuroshio_sealed_node/install_club_in_a_box.sh</code>. Enables touch-friendly Chromium kiosk, <code>squeekboard</code> touch keyboard, and automatic 15-minute signed OTA updates.</p>
            </article>
            <article class="card">
              <h3>Step 3 &middot; Join the Alpha Discord</h3>
              <p>Coordinate field tests, receive automated Team 7 release digests in <code>#daily-updates</code>, and get granted the <code>@Alpha Tester</code> role for <code>#alpha-internal</code>.</p>
              <p style="margin-top: 1.1rem;">
                <a class="btn btn-primary" href="https://discord.gg/xEbHMdB3mD" target="_blank" rel="noopener noreferrer">Join tr7n7t7 Alpha Discord</a>
              </p>
            </article>
          </div>
        </div>
      </section>

      <section class="section section-alt" id="sovereign" aria-labelledby="security-title">
        <div class="container">
          <div class="section-head">
            <h2 id="security-title">Security, privacy fog, and zero-JS/Python guarantees</h2>
            <p class="muted">Built to NIST SP 800-171 Rev 2 &amp; CMMC Level 2 controls for untethered DDIL field operations.</p>
          </div>
          <div class="grid-3 security-grid">
            <article class="card">
              <h3>LocationDisclosurePolicy</h3>
              <p>Raw GPS fixes and home addresses stay encrypted inside your Home Node’s ChaCha20-Poly1305 vault. Public peers only see sector geohashes or ZK-Geo proximity proofs.</p>
            </article>
            <article class="card">
              <h3>Touch-First &amp; Offline Resilient</h3>
              <p>48 px minimum touch targets, pinch-to-zoom globe navigation, on-screen Wayland keyboard, and DTN store-and-forward spooling when cellular coverage drops.</p>
            </article>
            <article class="card">
              <h3>Verified OTA &amp; Recovery</h3>
              <p>Every binary, Goose micro-daemon, and <code>.nautpak</code> scene bundle is verified against SHA-256 manifests before activation, backed up across Olympus R2.</p>
            </article>
          </div>
        </div>
      </section>
    "##;

    render_layout(
        "tr7n7t7 · Kuroshio Office, Kuroshio OS & Reincarnated in a Different World",
        "Deploy Kuroshio Office on Samsung tablets and phones alongside a touch-friendly Kuroshio OS Raspberry Pi node with an offline Nautilus globe partition and live 1:1 weather clouds.",
        "/",
        ActiveNav::Home,
        body,
    )
}

fn render_office_page() -> String {
    let body = r##"
      <section class="hero hero-subpage">
        <div class="container hero-grid">
          <div class="hero-copy">
            <p class="eyebrow">Mobile Embodiment &middot; Sensor Anchor &middot; 3D Herdr Command</p>
            <h1>Kuroshio Office App</h1>
            <p class="lead">Run <strong>Kuroshio Office</strong> on your Samsung Galaxy phone or tablet (and in Samsung DeX) as a mobile <strong>Gigpet Butler, 3D Gaussian Splat Sensor Anchor, and Team 7 Boardroom controller</strong> paired directly to your Screen Pi.</p>
            <div class="hero-cta">
              <a class="btn btn-primary" href="https://lite.tr7n7t7.com/" target="_blank" rel="noopener noreferrer">Launch Touch Office HUD</a>
              <a class="btn btn-secondary" href="https://play.tr7n7t7.com/" target="_blank" rel="noopener noreferrer">Open 3D Fortress &amp; WebXR</a>
              <a class="btn btn-ghost" href="https://discord.gg/xEbHMdB3mD" target="_blank" rel="noopener noreferrer">Alpha Discord</a>
            </div>
          </div>
          <aside class="card">
            <h2>Samsung + Screen Pi Field Role</h2>
            <dl class="spec-kv">
              <div><dt>Gigpet Butler</dt><dd>R2-D2 diagnostics &amp; C-3PO protocol assistant on phone/tablet</dd></div>
              <div><dt>3D Splat Anchor</dt><dd>Camera-relative Gaussian Splats pinned to <code>f64</code> WGS84 ECEF</dd></div>
              <div><dt>Private Vault Sync</dt><dd>ChaCha20-Poly1305 sync to Home Node (<code>:8081</code>) via <code>LocationDisclosurePolicy</code></dd></div>
              <div><dt>Form Factors</dt><dd>CompactPortrait phone, StandardTablet touch, Samsung DeX widescreen</dd></div>
            </dl>
          </aside>
        </div>
      </section>

      <section class="section" id="how-office-works">
        <div class="container">
          <div class="section-head">
            <span class="badge badge-pink">HARDWARE EMBODIMENT &amp; EDGE NODE PAIRING</span>
            <h2>How Kuroshio Office works on Samsung phones &amp; tablets</h2>
          </div>
          <div class="grid-2">
            <article class="card">
              <h3>1. Mobile Gigpet Butler &amp; Sensor Anchor</h3>
              <p>Your Samsung device acts as a roving field sensor and companion butler. It captures camera feeds, IMU orientation, and multi-view storefront/terrain scans, synthesizing Rapier3D convex-hull colliders and camera-relative 3D Gaussian Splats.</p>
            </article>
            <article class="card">
              <h3>2. 64-Bit WGS84 ECEF Geodetic Grounding</h3>
              <p>Every scan, note, and waypoint is anchored directly to planet Earth in Nautilus using 64-bit <code>Wgs84GeoCoord</code> and <code>ECEF (f64)</code> coordinates via a zero-drift <code>LocalTangentFrame</code>&mdash;never trapped in a disconnected virtual silo.</p>
            </article>
            <article class="card">
              <h3>3. Private Vault Sync &amp; Network Fog</h3>
              <p>Raw high-precision GPS coordinates and private sensor streams sync exclusively into your Screen Pi Home Node’s encrypted vault (<code>:8081</code>). External peers only receive obfuscated sector geohashes or ZK-Geo proofs permitted by your <code>LocationDisclosurePolicy</code>.</p>
            </article>
            <article class="card">
              <h3>4. Touch-Friendly 6-Tab Matrix &amp; DeX Continuity</h3>
              <p>Scales automatically across touch screens (Radio, Guild Marketplace, 3D Storefront, Vehicle/Field Telemetry, Pearl DID Identity, and Nautilus Map), or expands into a full multi-window desktop over USB-C/HDMI with Samsung DeX and <code>kuroshio-continuityd</code>.</p>
            </article>
          </div>
        </div>
      </section>

      <section class="section section-alt" id="office-install">
        <div class="container">
          <div class="section-head">
            <span class="badge badge-cyan">SAMSUNG INSTALL &amp; FIELD PAIRING</span>
            <h2>Install Kuroshio Office before heading into the field</h2>
          </div>
          <div class="grid-3">
            <article class="card">
              <h3>Option A &middot; Instant Touch PWA (Recommended)</h3>
              <ol class="feature-list">
                <li>Enable Wi-Fi Hotspot on your Samsung phone/tablet and connect your Screen Pi to that hotspot.</li>
                <li>Open <strong>Samsung Internet</strong> or <strong>Chrome</strong> to <a href="https://lite.tr7n7t7.com" target="_blank" rel="noopener noreferrer">lite.tr7n7t7.com</a> and <a href="https://play.tr7n7t7.com" target="_blank" rel="noopener noreferrer">play.tr7n7t7.com</a>.</li>
                <li>Tap <strong>Add page to &rarr; Home screen</strong>. Local OPFS caches WASM &amp; <code>NAUTMESH1</code> tiles for spotty signal zones.</li>
              </ol>
            </article>
            <article class="card">
              <h3>Option B &middot; Samsung DeX + Continuity Mesh</h3>
              <ol class="feature-list">
                <li>Connect your Galaxy phone or Tab to a portable touch monitor via USB-C for Samsung DeX.</li>
                <li>Pair over mDNS LAN discovery (<code>kuroshio-continuityd</code>) using X25519 + ChaCha20-Poly1305 mutual authentication.</li>
                <li>Drag files and splat captures directly into the Screen Pi vault.</li>
              </ol>
            </article>
            <article class="card">
              <h3>Option C &middot; Native Android ARM64 Build</h3>
              <p>For low-level NDK sensor &amp; OpenXR access on ARM64 Galaxy devices:</p>
              <p><code>rustup target add aarch64-linux-android &amp;&amp; cargo ndk -t arm64-v8a build --release -p lemuria_engine</code></p>
              <p class="muted">Join <a href="https://discord.gg/xEbHMdB3mD" target="_blank" rel="noopener noreferrer">#beta-testflight on Alpha Discord</a> for signed APK test builds.</p>
            </article>
          </div>
        </div>
      </section>
    "##;

    render_layout(
        "Kuroshio Office App • Samsung Mobile/Tablet Butler & Herdr Console",
        "Install Kuroshio Office on Samsung Galaxy phones and tablets as a touch-friendly Gigpet Butler, 3D Gaussian Splat Sensor Anchor, and Herdr 3D command console.",
        "/kuroshio-office",
        ActiveNav::Office,
        body,
    )
}

fn render_os_page() -> String {
    let body = r##"
      <section class="hero hero-subpage">
        <div class="container hero-grid">
          <div class="hero-copy">
            <p class="eyebrow">Edge-RPi Appliance &middot; Offline Nautilus Partition &middot; Auto-OTA</p>
            <h1>Kuroshio OS</h1>
            <p class="lead">Pure-Rust &amp; Goose operating system and Continuity Layer built for untethered field deployment on a touch-screen Raspberry Pi&mdash;no workstation or RF Pi required.</p>
            <div class="hero-cta">
              <a class="btn btn-primary" href="#pi-install">Screen Pi Install Guide</a>
              <a class="btn btn-secondary" href="#globe-partition">Nautilus Partition Sizing</a>
              <a class="btn btn-ghost" href="https://discord.gg/xEbHMdB3mD" target="_blank" rel="noopener noreferrer">Join Alpha Discord</a>
            </div>
          </div>
          <aside class="card">
            <h2>Screen Pi Standalone Spec</h2>
            <dl class="spec-kv">
              <div><dt>Runtime</dt><dd>100% Pure Rust + Goose micro-daemons (<code>aarch64</code>)</dd></div>
              <div><dt>Touch UI</dt><dd>Wayland <code>labwc</code> + multi-touch kiosk + <code>squeekboard</code> OSK</dd></div>
              <div><dt>Continuity Layer</dt><dd>mDNS + X25519/ChaCha20-Poly1305 P2P hydration</dd></div>
              <div><dt>Auto-Updates</dt><dd>15-min systemd OTA timer with SHA-256 attestation</dd></div>
            </dl>
          </aside>
        </div>
      </section>

      <section class="section" id="globe-partition">
        <div class="container">
          <div class="section-head">
            <span class="badge badge-cyan">OFFLINE NAUTILUS GLOBE PARTITION + LIVE 1:1 WEATHER</span>
            <h2>Store planet Earth locally; stream only live 1:1 clouds</h2>
            <p class="muted">By mounting a dedicated read-mostly <code>nautilus_globe</code> partition (or directory cache on your existing 238 GB SD card, which currently has <strong>178 GB free</strong>), the Pi never wastes cellular data re-downloading static terrain.</p>
          </div>
          <div class="grid-2">
            <article class="card">
              <h3>What lives on the local disk partition</h3>
              <ul class="feature-list">
                <li><strong><code>NAUTDEM1</code> Elevation Grids:</strong> Checksummed FNV-1a-64 binary heightmaps driving ground elevation and local 500 m Rapier3D physics colliders.</li>
                <li><strong><code>NAUTMESH1</code> &amp; <code>.nautpak</code> Bundles:</strong> Pre-baked micro-polygon meshlets (&le;64 verts) and ChaCha20-Poly1305 encrypted 3D Gaussian Splat venues.</li>
                <li><strong>Base Planetary Albedo/Night/Specular Maps:</strong> Day, city-lights, bathymetry, and regional USGS/Copernicus orthoimagery.</li>
              </ul>
            </article>
            <article class="card">
              <h3>What renders dynamically from the live stream</h3>
              <ul class="feature-list">
                <li><strong>1:1 Real-Time Weather Clouds:</strong> Compact synoptic cloud-cover, wind-vector, and precipitation tiles (~50&ndash;250 KB/min) drive GPU volumetric cloud shaders in real time above the cached terrain.</li>
                <li><strong>Live Telemetry &amp; Siren 432 Hz Audio:</strong> Sonar/ADS-B/AIS tracks, player/agent ECEF poses, and Seven Daughters radio frames.</li>
                <li><strong>Graceful Offline Hold:</strong> If hotspot signal drops completely, the last weather frame holds steady while full globe flight and local physics continue uninterrupted.</li>
              </ul>
            </article>
          </div>

          <div class="card" style="margin-top: 1.35rem;">
            <h3>Recommended Partition Sizes</h3>
            <ul class="feature-list">
              <li><strong>8 GB Partition (Minimal Field Pack):</strong> Macro Earth globe + global coarse DEM (LOD 0&ndash;6) + full 64 km Atlantis high-detail sector + Fortress <code>.nautpak</code>.</li>
              <li><strong>32 GB &ndash; 64 GB Partition (Recommended Field Test Size):</strong> Global 90 m DEM (LOD 0&ndash;9) + multi-state 30 m DEM &amp; cached 3D city corridors + room for thousands of field-captured Gaussian Splats.</li>
              <li><strong>128 GB Partition (Fits right now on your Screen Pi’s 178 GB free space):</strong> Near-complete continental/global Copernicus GLO-30 30 m terrain + deep L1 <code>world_browser</code> render cache, leaving ~50 GB headroom for OS updates and vault snapshots.</li>
            </ul>
          </div>
        </div>
      </section>

      <section class="section section-alt" id="pi-install">
        <div class="container">
          <div class="section-head">
            <span class="badge badge-pink">SCREEN PI INSTALL, TOUCH MODE &amp; AUTO-UPDATE</span>
            <h2>Preparing Screen Pi for an untethered field test</h2>
          </div>
          <div class="grid-2">
            <article class="card">
              <h3>1. Install or Verify Sealed ARM64 Node</h3>
              <p>On your Screen Pi (<code>aarch64</code> Debian Trixie), verify and activate the staged pure-Rust services:</p>
              <p><code>bash ~/kuroshio_sealed_node/install_club_in_a_box.sh</code></p>
              <p class="muted">Starts <code>home_node</code> (<code>:8081</code>), <code>auth_api</code> (<code>:8088</code>), <code>siren_radio_broadcaster</code> (<code>:8082</code>), <code>kuroshio-sysmon</code>, and <code>cloudflared</code> ingress.</p>
            </article>
            <article class="card">
              <h3>2. Create / Bind the Nautilus Globe Cache</h3>
              <p>Allocate a dedicated partition (e.g. <code>/dev/mmcblk0p3</code> or USB NVMe) labeled <code>NAUTILUS</code>, or bind a 64&ndash;128 GB directory on rootfs:</p>
              <p><code>mkdir -p ~/nautilus_globe/dem ~/nautilus_globe/mesh ~/nautilus_globe/weather</code></p>
              <p class="muted">Point <code>KUROSHIO_GLOBE_CACHE_DIR=~/nautilus_globe</code> so <code>home_node</code> and <code>kuroshio_world_browser</code> serve all terrain locally and fetch only live weather deltas.</p>
            </article>
            <article class="card">
              <h3>3. Touch-Friendly Kiosk &amp; On-Screen Keyboard</h3>
              <p>Screen Pi runs Wayland <code>labwc</code> with hardware capacitive touch (<code>ft5x06</code>) and <code>squeekboard</code>:</p>
              <ul class="feature-list">
                <li>Chromium launches with <code>--touch-events=enabled --enable-features=TouchpadOverscrollHistoryNavigation --kiosk</code>.</li>
                <li>Large 48 px+ touch buttons on the desktop launcher switch between <strong>Kuroshio Office</strong>, <strong>Lite HUD</strong>, and <strong>Siren Radio</strong> without needing a physical keyboard or mouse.</li>
              </ul>
            </article>
            <article class="card">
              <h3>4. Automatic Field Updates (Pull-Based OTA)</h3>
              <p>Because the workstation stays home, Screen Pi runs <code>kuroshio-field-ota.timer</code> on boot and every 15 minutes:</p>
              <ul class="feature-list">
                <li>Polls Cloudflare Pages / R2 &amp; GitHub releases over your Samsung phone hotspot.</li>
                <li>Verifies <code>SHA256SUMS</code> before swapping updated WASM/HUD assets or ARM64 binaries, automatically rolling back on checksum mismatch.</li>
              </ul>
            </article>
          </div>
        </div>
      </section>
    "##;

    render_layout(
        "Kuroshio OS • Touch Edge-RPi, Offline Nautilus Partition & Auto-OTA",
        "Run Kuroshio OS on a touch-screen Raspberry Pi with an offline Nautilus Earth partition, live 1:1 weather cloud streaming, Continuity Layer pairing, and automatic signed OTA updates.",
        "/kuroshio-os",
        ActiveNav::Os,
        body,
    )
}

fn render_styles() -> String {
    r##"/* Kuroshio Fortress & High-Contrast Design System (derived from theme/boardroom_theme.rs) */
*,
*::before,
*::after {
  box-sizing: border-box;
}

html {
  scroll-behavior: smooth;
  color-scheme: dark;
}

body {
  margin: 0;
  font-family: system-ui, -apple-system, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif;
  line-height: 1.6;
  background: #0b1015;
  color: #e2f4fb;
}

.hc-input {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
  white-space: nowrap;
}

.page {
  --k-background: #0b1015;
  --k-panel: #0e171b;
  --k-panel-alt: #122027;
  --k-text: #e2f4fb;
  --k-muted: #9eb8c7;
  --k-accent: #5beaf2;
  --k-highlight: #ff82dc;
  --k-border: #223846;
  --k-border-strong: #375a6f;
  --k-grid: rgba(91, 234, 242, 0.06);
  min-height: 100vh;
  background-color: var(--k-background);
  background-image:
    radial-gradient(ellipse at 75% 3%, #05606c62, transparent 38rem),
    radial-gradient(ellipse at 12% 60%, #19295090, transparent 36rem),
    linear-gradient(180deg, #071e26, #08131c 55%, #050b13);
  color: var(--k-text);
}

.hc-input:checked ~ .page {
  --k-background: #05080c;
  --k-panel: #0a101a;
  --k-panel-alt: #101929;
  --k-text: #fafcff;
  --k-muted: #d4e4f2;
  --k-accent: #9cf8ff;
  --k-highlight: #ffadeb;
  --k-border: #4a6f8a;
  --k-border-strong: #9cf8ff;
  --k-grid: rgba(156, 248, 255, 0.09);
  background-image: none;
}

.skip-link {
  position: absolute;
  left: -9999px;
  top: 0;
  background: var(--k-accent);
  color: #05080c;
  padding: 0.6rem 1rem;
  font-weight: 700;
  z-index: 100;
}

.skip-link:focus {
  left: 1rem;
  top: 1rem;
}

.container {
  width: min(1160px, 92vw);
  margin: 0 auto;
}

a {
  color: var(--k-accent);
  text-decoration: none;
}

a:hover {
  text-decoration: underline;
}

:where(a, button, summary):focus-visible {
  outline: 2px solid var(--k-accent);
  outline-offset: 4px;
}

code {
  font-family: ui-monospace, "Cascadia Code", "JetBrains Mono", Menlo, Consolas, monospace;
  font-size: 0.9em;
  background: rgba(91, 234, 242, 0.1);
  border: 1px solid rgba(91, 234, 242, 0.22);
  padding: 0.1rem 0.38rem;
  border-radius: 5px;
  color: var(--k-accent);
}

/* Topbar */
.topbar {
  position: sticky;
  top: 0;
  z-index: 40;
  background: rgba(11, 16, 21, 0.9);
  backdrop-filter: blur(12px);
  border-bottom: 1px solid var(--k-border);
}

.hc-input:checked ~ .page .topbar {
  background: rgba(5, 8, 12, 0.96);
}

.topbar-inner {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.9rem;
  padding: 0.78rem 0;
}

.brand {
  display: inline-flex;
  align-items: center;
  gap: 0.65rem;
  text-decoration: none;
}

.brand:hover {
  text-decoration: none;
}

.brand-name {
  display: block;
  font-size: 1.05rem;
  font-weight: 800;
  letter-spacing: 0.04em;
  color: var(--k-text);
}

.brand-sub {
  display: block;
  font-size: 0.72rem;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  color: var(--k-accent);
}

.nav-links {
  display: flex;
  flex-wrap: wrap;
  gap: 0.35rem;
  align-items: center;
}

.nav-link {
  display: inline-flex;
  align-items: center;
  min-height: 44px;
  padding: 0.45rem 0.85rem;
  border-radius: 8px;
  font-size: 0.92rem;
  font-weight: 600;
  color: var(--k-muted);
  border: 1px solid transparent;
  touch-action: manipulation;
}

.nav-link:hover,
.nav-link.is-active {
  color: var(--k-text);
  background: var(--k-panel);
  border-color: var(--k-border);
  text-decoration: none;
}

.nav-link.is-active {
  border-color: var(--k-accent);
  color: var(--k-accent);
}

.topbar-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.45rem;
}

.hc-label,
.pill-link {
  display: inline-flex;
  align-items: center;
  min-height: 44px;
  padding: 0.45rem 0.85rem;
  border-radius: 999px;
  font-size: 0.84rem;
  font-weight: 700;
  border: 1px solid var(--k-border-strong);
  background: var(--k-panel);
  color: var(--k-text);
  cursor: pointer;
  touch-action: manipulation;
}

.hc-label:hover,
.pill-link:hover {
  border-color: var(--k-accent);
  color: var(--k-accent);
  text-decoration: none;
}

.hc-input:focus-visible ~ .page .hc-label {
  outline: 2px solid var(--k-accent);
  outline-offset: 2px;
}

.hc-input:checked ~ .page .hc-label {
  border-color: var(--k-highlight);
  color: var(--k-highlight);
}

.pill-pink {
  border-color: rgba(255, 130, 220, 0.5);
  color: var(--k-highlight);
}

/* Hero */
.hero {
  padding: clamp(2.4rem, 5vw, 4.4rem) 0 clamp(2rem, 4vw, 3.2rem);
}

.hero-grid {
  display: grid;
  grid-template-columns: minmax(0, 1.25fr) minmax(0, 0.95fr);
  gap: 2rem;
  align-items: center;
}

.dive-hero {
  position: relative;
  isolation: isolate;
  display: grid;
  min-height: clamp(34rem, 70vh, 48rem);
  padding: clamp(4rem, 10vw, 9rem) 0;
  align-items: center;
  overflow: clip;
  border-bottom: 1px solid #366972;
  background: #061922;
}

.dive-hero-art {
  position: absolute;
  z-index: -1;
  inset: 0;
  background:
    radial-gradient(ellipse at 78% -12%, #6bffff72, transparent 46%),
    conic-gradient(from 134deg at 77% -9%, transparent 0deg, #6bffff30 14deg, transparent 25deg, #6bffff18 33deg, transparent 56deg, #92faff35 65deg, transparent 76deg),
    radial-gradient(ellipse at 92% 65%, #9c218549, transparent 26%),
    url("underwater-fortress.webp") 65% 48% / cover no-repeat,
    linear-gradient(170deg, #0b4c5a, #072734 53%, #07131d 84%);
}

.dive-hero-art::after {
  position: absolute;
  inset: 0;
  content: "";
  background:
    linear-gradient(90deg, #020d18 4%, #041420ed 28%, #0414202b 74%),
    linear-gradient(0deg, #04131d, transparent 47%);
}

.dive-hero-inner {
  position: relative;
}

.dive-content {
  max-width: min(100%, 42rem);
}

.dive-content h1 {
  max-width: 13ch;
  font-size: clamp(2.75rem, 6.5vw, 6.4rem);
  line-height: .99;
  letter-spacing: -.055em;
  text-wrap: balance;
}

.dive-content .lead {
  max-width: 43ch;
  color: #c1dce9;
}

.dive-content .hero-cta {
  margin: 1.7rem 0 0;
}

.dive-hero .eyebrow {
  letter-spacing: .15em;
}

.hc-input:checked ~ .page .dive-hero-art {
  opacity: .25;
}

.eyebrow {
  display: inline-block;
  font-size: 0.78rem;
  font-weight: 700;
  letter-spacing: 0.1em;
  text-transform: uppercase;
  color: var(--k-accent);
  margin-bottom: 0.7rem;
}

h1 {
  margin: 0 0 1rem;
  font-size: clamp(2rem, 4.2vw, 3.3rem);
  line-height: 1.1;
  letter-spacing: -0.025em;
}

h2 {
  margin: 0 0 0.75rem;
  font-size: clamp(1.45rem, 2.5vw, 2.05rem);
  line-height: 1.2;
}

h3 {
  margin: 0.6rem 0 0.65rem;
  font-size: 1.22rem;
}

.lead {
  font-size: 1.08rem;
  color: var(--k-muted);
  margin: 0 0 1.5rem;
  max-width: 62ch;
}

.lead strong {
  color: var(--k-text);
}

.hero-cta {
  display: flex;
  flex-wrap: wrap;
  gap: 0.75rem;
  margin-bottom: 1.8rem;
}

.btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-height: 48px;
  padding: 0.78rem 1.25rem;
  border-radius: 10px;
  font-weight: 700;
  font-size: 0.96rem;
  border: 1px solid var(--k-border-strong);
  touch-action: manipulation;
  transition: transform 0.15s ease, border-color 0.15s ease;
}

.btn:hover {
  text-decoration: none;
  transform: translateY(-1px);
}

.btn-primary {
  background: var(--k-accent);
  color: #05080c;
  border-color: var(--k-accent);
}

.btn-secondary {
  background: rgba(255, 130, 220, 0.15);
  color: var(--k-highlight);
  border-color: var(--k-highlight);
}

.btn-ghost {
  background: var(--k-panel);
  color: var(--k-text);
}

.btn-ghost:hover {
  border-color: var(--k-accent);
  color: var(--k-accent);
}

.hero-metrics {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(175px, 1fr));
  gap: 0.85rem;
  margin: 0;
}

.hero-metrics > div {
  background: rgba(14, 23, 27, 0.85);
  border: 1px solid var(--k-border);
  border-radius: 10px;
  padding: 0.75rem 0.9rem;
}

.hero-metrics dt {
  font-size: 0.74rem;
  text-transform: uppercase;
  letter-spacing: 0.08em;
  color: var(--k-accent);
  font-weight: 700;
}

.hero-metrics dd {
  margin: 0.2rem 0 0;
  font-size: 0.9rem;
  font-weight: 600;
}

/* Sections & Cards */
.section {
  padding: clamp(2.4rem, 4.5vw, 4rem) 0;
}

.section-alt {
  background: rgba(14, 23, 27, 0.55);
  border-top: 1px solid var(--k-border);
  border-bottom: 1px solid var(--k-border);
}

.section-head {
  margin-bottom: 1.8rem;
  max-width: 72ch;
}

.grid-2 {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 440px), 1fr));
  gap: 1.35rem;
}

.grid-3 {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 300px), 1fr));
  gap: 1.15rem;
}

.split-panel {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 360px), 1fr));
  gap: 1.6rem;
  align-items: start;
}

.card {
  background: var(--k-panel);
  border: 1px solid var(--k-border);
  border-radius: 14px;
  padding: 1.35rem;
  box-shadow: 0 14px 30px rgba(0, 0, 0, 0.24);
}

.spotlight-card {
  display: flex;
  flex-direction: column;
  border-color: var(--k-border-strong);
}

.product-card {
  position: relative;
  isolation: isolate;
  min-width: 0;
  padding: clamp(1.3rem, 3vw, 2.4rem);
  overflow: hidden;
  background: linear-gradient(155deg, #10333d, var(--k-panel) 75%);
  border-color: #38626d;
}

.product-card-console {
  background: linear-gradient(155deg, #29233f, var(--k-panel) 75%);
  border-color: #654b71;
}

.product-card h3 {
  font-size: clamp(1.55rem, 4vw, 2.35rem);
  line-height: 1.15;
  letter-spacing: -.025em;
}

.product-card .feature-list {
  margin-bottom: 1.6rem;
}

.security-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 17rem), 1fr));
  gap: 1rem;
}

.security-grid .card {
  background: linear-gradient(155deg, #122834, var(--k-panel) 80%);
  border-top-color: #477e87;
}

.hc-input:checked ~ .page :is(.product-card, .security-grid .card) {
  background: var(--k-panel);
  border-color: var(--k-border-strong);
}

.card-header {
  display: flex;
  flex-wrap: wrap;
  justify-content: space-between;
  align-items: center;
  gap: 0.5rem;
  margin-bottom: 0.65rem;
}

.badge {
  display: inline-block;
  font-size: 0.72rem;
  font-weight: 800;
  letter-spacing: 0.08em;
  padding: 0.24rem 0.55rem;
  border-radius: 6px;
}

.badge-cyan {
  background: rgba(91, 234, 242, 0.14);
  color: var(--k-accent);
  border: 1px solid rgba(91, 234, 242, 0.35);
}

.badge-pink {
  background: rgba(255, 130, 220, 0.14);
  color: var(--k-highlight);
  border: 1px solid rgba(255, 130, 220, 0.38);
}

.muted {
  color: var(--k-muted);
}

.mono-meta {
  font-family: ui-monospace, Menlo, Consolas, monospace;
  font-size: 0.78rem;
  color: var(--k-muted);
}

.feature-list {
  margin: 0.9rem 0 1.2rem;
  padding-left: 1.2rem;
  color: var(--k-muted);
}

.feature-list li + li {
  margin-top: 0.5rem;
}

.feature-list strong {
  color: var(--k-text);
}

.card-actions {
  margin-top: auto;
  padding-top: 0.6rem;
}

.text-link {
  display: inline-block;
  margin-top: 0.65rem;
  font-weight: 700;
}

/* Tables */
.table-wrap {
  padding: 0;
  overflow-x: auto;
}

table {
  width: 100%;
  border-collapse: collapse;
  min-width: 680px;
}

th,
td {
  text-align: left;
  padding: 0.9rem 1rem;
  border-bottom: 1px solid var(--k-border);
  vertical-align: top;
}

th {
  font-size: 0.8rem;
  text-transform: uppercase;
  letter-spacing: 0.07em;
  color: var(--k-accent);
  background: rgba(91, 234, 242, 0.05);
}

tbody tr:last-child td {
  border-bottom: 0;
}

/* Spec Key-Value & Details */
.spec-kv {
  margin: 0.5rem 0 0;
}

.spec-kv > div {
  padding: 0.62rem 0;
  border-bottom: 1px solid var(--k-border);
}

.spec-kv > div:last-child {
  border-bottom: 0;
}

.spec-kv dt {
  font-size: 0.78rem;
  text-transform: uppercase;
  letter-spacing: 0.07em;
  color: var(--k-accent);
  font-weight: 700;
}

.spec-kv dd {
  margin: 0.15rem 0 0;
  color: var(--k-text);
}

details {
  border: 1px solid var(--k-border);
  border-radius: 10px;
  padding: 0.85rem 1rem;
  background: rgba(11, 16, 21, 0.6);
  margin-top: 0.75rem;
}

summary {
  cursor: pointer;
  font-weight: 700;
  color: var(--k-text);
}

details p {
  margin: 0.6rem 0 0;
  color: var(--k-muted);
}

/* Footer */
.site-footer {
  border-top: 1px solid var(--k-border);
  padding: 2.5rem 0 3rem;
  background: #070b0f;
}

.footer-grid {
  display: grid;
  grid-template-columns: minmax(0, 1.5fr) repeat(2, minmax(0, 1fr));
  gap: 1.5rem;
}

.footer-col h3 {
  margin-top: 0;
  font-size: 0.92rem;
  text-transform: uppercase;
  letter-spacing: 0.08em;
  color: var(--k-accent);
}

.footer-col ul {
  list-style: none;
  padding: 0;
  margin: 0;
}

.footer-col li + li {
  margin-top: 0.45rem;
}

@media (max-width: 860px) {
  .hero-grid,
  .footer-grid {
    grid-template-columns: 1fr;
  }
}

@media (max-width: 600px) {
  .dive-hero {
    min-height: 0;
    padding: 4rem 0 3.1rem;
  }

  .dive-hero-art::after {
    background: linear-gradient(90deg, #041420ed, #0414208c), linear-gradient(0deg, #04131d, transparent 65%);
  }

  .dive-content h1 {
    max-width: 15ch;
  }
}

@media (prefers-reduced-motion: reduce) {
  html { scroll-behavior: auto; }
  .btn { transition: none; }
  .btn:hover { transform: none; }
}
"##
    .to_string()
}

fn render_robots() -> String {
    "User-agent: *\nAllow: /\nSitemap: https://tr7n7t7.com/\n".to_string()
}

fn render_manifest() -> String {
    r##"{
  "name": "tr7n7t7 • Reincarnated in a Different World & Kuroshio Console",
  "short_name": "tr7n7t7",
  "start_url": "/",
  "display": "standalone",
  "background_color": "#0b1015",
  "theme_color": "#5beaf2",
  "description": "Play Reincarnated in a Different World and explore the Kuroshio Console."
}
"##
    .to_string()
}

fn render_headers() -> String {
    r##"/*
  Content-Security-Policy: default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; media-src 'self' https://radio.tr7n7t7.com; script-src 'none'; base-uri 'self'; frame-ancestors 'self'
  X-Content-Type-Options: nosniff
  Referrer-Policy: strict-origin-when-cross-origin
  X-Frame-Options: SAMEORIGIN
  Permissions-Policy: geolocation=(), camera=(), microphone=()

/verify-node*
  ! Content-Security-Policy
  Content-Security-Policy: default-src 'none'; script-src 'self' https://accounts.google.com/gsi/; style-src 'self' 'unsafe-inline' https://accounts.google.com/gsi/; connect-src https://auth.tr7n7t7.com https://accounts.google.com/gsi/; frame-src https://accounts.google.com/gsi/; img-src 'self' data: https://accounts.google.com https://*.googleusercontent.com; base-uri 'none'; form-action 'none'; frame-ancestors 'none'
"##
    .to_string()
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 { u32::from(chunk[1]) } else { 0 };
        let b2 = if chunk.len() > 2 { u32::from(chunk[2]) } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for block in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, word) in block.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut hex = String::with_capacity(64);
    for word in h {
        hex.push_str(&format!("{word:08x}"));
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_nist_vectors() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn base64_matches_rfc4648_vector() {
        assert_eq!(base64_encode(b"Hello, World!"), "SGVsbG8sIFdvcmxkIQ==");
        assert_eq!(base64_encode(b"a"), "YQ==");
        assert_eq!(base64_encode(b"ab"), "YWI=");
    }

    #[test]
    fn generated_site_has_zero_js_and_focuses_on_office_and_os() {
        let assets = generate_all_assets();
        let styles = std::str::from_utf8(&assets
            .iter()
            .find(|a| a.rel_path == "styles.css")
            .unwrap()
            .contents).unwrap();
        assert!(styles.contains("#0b1015"));
        assert!(styles.contains("#5beaf2"));
        assert!(styles.contains("#9cf8ff"));

        for html_path in ["index.html", "kuroshio-office.html", "kuroshio-os.html"] {
            let html = std::str::from_utf8(&assets
                .iter()
                .find(|a| a.rel_path == html_path)
                .unwrap()
                .contents).unwrap();
            assert!(
                !html.to_ascii_lowercase().contains("<script"),
                "Found forbidden <script in {html_path}"
            );
            assert!(html.contains("Kuroshio Office"));
            assert!(html.contains("Kuroshio OS"));
        }

        let office_html = std::str::from_utf8(&assets
            .iter()
            .find(|a| a.rel_path == "kuroshio-office.html")
            .unwrap()
            .contents).unwrap();
        assert!(office_html.contains("Herdr"));
        assert!(office_html.contains("Gigpet Butler"));
        assert!(office_html.contains("LocationDisclosurePolicy"));
        assert!(office_html.contains("https://discord.gg/xEbHMdB3mD"));

        let os_html = std::str::from_utf8(&assets
            .iter()
            .find(|a| a.rel_path == "kuroshio-os.html")
            .unwrap()
            .contents).unwrap();
        assert!(os_html.contains("Continuity Layer"));
        assert!(os_html.contains("NAUTDEM1"));
        assert!(os_html.contains("https://discord.gg/xEbHMdB3mD"));
    }

    #[test]
    fn stage_dir_packages_nested_assets_and_skips_headers_and_dotfiles() {
        let base = env::temp_dir().join(format!("tr7n7t7_stage_test_{}", process::id()));
        let in_dir = base.join("dist");
        let stage_dir = base.join("stage");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(in_dir.join("app-icons")).unwrap();
        fs::write(in_dir.join("_headers"), "/*\n  Cache-Control: no-cache\n").unwrap();
        fs::write(in_dir.join(".hidden"), "skip").unwrap();
        fs::write(in_dir.join("DIST_SHA256SUMS"), "skip").unwrap();
        fs::write(in_dir.join("station-radio.js"), "console.log('ok');").unwrap();
        fs::write(in_dir.join("app-icons/icon-192.png"), [0x89, 0x50, 0x4e, 0x47]).unwrap();

        cmd_stage_dir(&in_dir, &stage_dir).unwrap();

        let manifest = fs::read_to_string(stage_dir.join("pages_manifest.json")).unwrap();
        assert!(manifest.contains("\"/station-radio.js\""));
        assert!(manifest.contains("\"/app-icons/icon-192.png\""));
        assert!(!manifest.contains("_headers"));
        assert!(!manifest.contains(".hidden"));
        assert!(!manifest.contains("DIST_SHA256SUMS"));

        let payload = fs::read_to_string(stage_dir.join("pages_upload_payload.json")).unwrap();
        assert!(payload.contains("application/javascript; charset=utf-8"));
        assert!(payload.contains("image/png"));

        let _ = fs::remove_dir_all(&base);
    }
}
