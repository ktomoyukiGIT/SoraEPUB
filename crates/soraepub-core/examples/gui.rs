//! ローカルGUI: cargo run -p soraepub-core --example gui
use soraepub_core::*;
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    time::Duration,
};

fn reply(stream: &mut TcpStream, status: &str, mime: &str, body: &[u8]) -> std::io::Result<()> {
    write!(stream, "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\nCache-Control: no-store\r\n\r\n", body.len())?;
    stream.write_all(body)
}
fn serve(stream: &mut TcpStream, origin: &str) -> Result<(), Box<dyn std::error::Error>> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    let mut data = Vec::new();
    let header_end = loop {
        let mut buf = [0; 4096];
        let n = stream.read(&mut buf)?;
        if n == 0 {
            return Err("リクエストが途中で終了しました".into());
        }
        data.extend_from_slice(&buf[..n]);
        if let Some(pos) = data.windows(4).position(|x| x == b"\r\n\r\n") {
            break pos + 4;
        }
        if data.len() > 16384 {
            return Err("ヘッダーが長すぎます".into());
        }
    };
    let header = std::str::from_utf8(&data[..header_end])?;
    let first = header.lines().next().ok_or("リクエストがありません")?;
    let mut words = first.split_whitespace();
    let method = words.next().unwrap_or("");
    let path = words.next().unwrap_or("");
    if method == "GET" {
        if path == "/" {
            let html = include_str!("../../../ui/index.html")
                .replace("__SORAEPUB_VERSION__", env!("CARGO_PKG_VERSION"));
            return Ok(reply(
                stream,
                "200 OK",
                "text/html; charset=utf-8",
                html.as_bytes(),
            )?);
        }
        if path == "/book.css" {
            // Old open screens can show the serving version after Preview refresh.
            // This rule is GUI-only; exported books retain the core stylesheet.
            let css = format!(
                r#"{BOOK_CSS}
html:not([data-version-in-header])::before{{content:"配信中 SoraEPUB {}";position:fixed;top:6px;right:8px;z-index:10;pointer-events:none;writing-mode:horizontal-tb;font:12px/1.5 sans-serif;letter-spacing:0;text-indent:0;color:#267c83;background:#fff;border:1px solid #cbd7dd;border-radius:4px;padding:2px 7px;}}
"#,
                env!("CARGO_PKG_VERSION")
            );
            return Ok(reply(
                stream,
                "200 OK",
                "text/css; charset=utf-8",
                css.as_bytes(),
            )?);
        }
        let (mime, body): (&str, &[u8]) = match path {
            "/api/version" => (
                "application/json; charset=utf-8",
                concat!("{\"version\":\"", env!("CARGO_PKG_VERSION"), "\"}").as_bytes(),
            ),
            "/app.js" => (
                "text/javascript; charset=utf-8",
                include_bytes!("../../../ui/app.js"),
            ),
            "/style.css" => (
                "text/css; charset=utf-8",
                include_bytes!("../../../ui/style.css"),
            ),
            "/platform.mjs" => (
                "text/javascript; charset=utf-8",
                include_bytes!("../../../ui/platform.mjs"),
            ),
            "/transport.mjs" => (
                "text/javascript; charset=utf-8",
                include_bytes!("../../../ui/transport.mjs"),
            ),
            "/accessibility.mjs" => (
                "text/javascript",
                include_bytes!("../../../ui/accessibility.mjs"),
            ),
            "/helpers.mjs" => (
                "text/javascript; charset=utf-8",
                include_bytes!("../../../ui/helpers.mjs"),
            ),
            "/preview.mjs" => (
                "text/javascript; charset=utf-8",
                include_bytes!("../../../ui/preview.mjs"),
            ),
            "/history.mjs" => (
                "text/javascript; charset=utf-8",
                include_bytes!("../../../ui/history.mjs"),
            ),
            "/search.mjs" => (
                "text/javascript; charset=utf-8",
                include_bytes!("../../../ui/search.mjs"),
            ),
            _ => return Ok(reply(stream, "404 Not Found", "text/plain", b"Not found")?),
        };
        return Ok(reply(stream, "200 OK", mime, body)?);
    }
    if method != "POST" || !matches!(path, "/api/preview" | "/api/export" | "/api/colophon") {
        return Ok(reply(stream, "404 Not Found", "text/plain", b"Not found")?);
    }
    let mut length = None;
    let mut json = false;
    let mut allowed_origin = true;
    for line in header.lines().skip(1) {
        if let Some((key, value)) = line.split_once(':') {
            let value = value.trim();
            if key.eq_ignore_ascii_case("content-length") {
                length = Some(value.parse::<usize>()?);
            }
            if key.eq_ignore_ascii_case("content-type") {
                json = value == "application/json";
            }
            if key.eq_ignore_ascii_case("origin") && value != origin {
                allowed_origin = false;
            }
        }
    }
    if !json {
        return Err("JSON形式で送信してください".into());
    }
    let length = length.ok_or("本文サイズがありません")?;
    if length > 32 * 1024 * 1024 {
        return Err("送信サイズの上限は32MBです".into());
    }
    let path = path.to_owned();
    while data.len() - header_end < length {
        let mut buf = [0; 8192];
        let n = stream.read(&mut buf)?;
        if n == 0 {
            return Err("本文が途中で終了しました".into());
        }
        data.extend_from_slice(&buf[..n]);
    }
    if !allowed_origin {
        return Err("外部サイトからの要求は受け付けません".into());
    }
    let input: app::ManuscriptInput =
        serde_json::from_slice(&data[header_end..header_end + length])?;
    if path == "/api/colophon" {
        reply(
            stream,
            "200 OK",
            "application/json; charset=utf-8",
            &serde_json::to_vec(&app::colophon_preview(&input)?)?,
        )?;
    } else if path == "/api/export" {
        let bytes = app::export(&input)?;
        reply(stream, "200 OK", "application/epub+zip", &bytes)?;
    } else {
        let mut result = app::preview(&input)?;
        result.xhtml = result.xhtml.replace("../styles/book.css", "/book.css");
        reply(
            stream,
            "200 OK",
            "application/json; charset=utf-8",
            &serde_json::to_vec(&result)?,
        )?;
    }
    Ok(())
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut port = 4317;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--version" | "-V" => {
                println!("SoraEPUB {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "--port" => {
                port = args
                    .next()
                    .ok_or("--portの番号がありません")?
                    .parse::<u16>()?
            }
            _ => return Err(format!("不明な引数: {arg}").into()),
        }
    }
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let origin = format!("http://127.0.0.1:{}", listener.local_addr()?.port());
    println!(
        "SoraEPUB {} GUI: {origin} （終了は Ctrl+C）",
        env!("CARGO_PKG_VERSION")
    );
    for stream in listener.incoming() {
        let mut stream = stream?;
        if let Err(error) = serve(&mut stream, &origin) {
            let _ = reply(
                &mut stream,
                "400 Bad Request",
                "text/plain; charset=utf-8",
                error.to_string().as_bytes(),
            );
        }
    }
    Ok(())
}
