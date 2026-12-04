//! Hire Tree local demo.
//!
//! `cargo run --release -p hire-tree-demo` prints the job in the terminal,
//! serves one page on http://127.0.0.1:8090 and opens it. No NEAR node, no
//! keys, no network, fake money; works on Windows, macOS and Linux.
//!
//! `hire-tree-demo check SPEC.txt DELIVERY.csv` re-runs the rules on any
//! files (the same code the rules-checker contract runs on-chain).
//! `hire-tree-demo spec A|B|B1` prints a part's spec text.

use hire_tree_demo::story;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};

use story::Behavior;

const PAGE: &str = include_str!("page.html");
const LOGO: &[u8] = include_bytes!("../../web/brand/sprout-256.png");

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("check") => cli_check(&args[1..]),
        Some("spec") => {
            let key = args.get(1).map(String::as_str).unwrap_or("A");
            match story::part(key) {
                Some(p) => print!("{}", story::spec_text(p)),
                None => die("parts are A, B and B1"),
            }
        }
        Some("story") => print_story(),
        Some("-h") | Some("--help") | Some("help") => help(),
        _ => {
            print_story();
            serve(!args.iter().any(|a| a == "--no-open"));
        }
    }
}

fn help() {
    println!(
        "hire-tree-demo            print the job, serve the page, open the browser\n\
         hire-tree-demo --no-open  same, without opening the browser\n\
         hire-tree-demo story      print the job only\n\
         hire-tree-demo spec A     print part A's spec (A, B or B1)\n\
         hire-tree-demo check SPEC DELIVERY   re-run the rules on any files\n\
         PORT=9000 to change the port (default 8090)"
    );
}

fn die(msg: &str) -> ! {
    eprintln!("{msg}");
    std::process::exit(2)
}

fn cli_check(args: &[String]) {
    let (Some(s), Some(d)) = (args.first(), args.get(1)) else {
        die("usage: hire-tree-demo check SPEC.txt DELIVERY.csv")
    };
    let spec = std::fs::read_to_string(s).unwrap_or_else(|e| die(&format!("{s}: {e}")));
    let del = std::fs::read_to_string(d).unwrap_or_else(|e| die(&format!("{d}: {e}")));
    let r = ht_core::rules::check_text(&spec, &del);
    println!("spec_hash {}", ht_core::rules::spec_hash(&spec));
    for x in &r.results {
        println!(
            "{} {:<14} {}",
            if x.pass { "PASS" } else { "FAIL" },
            x.rule,
            x.detail
        );
    }
    println!(
        "{} (score {})",
        if r.pass() { "PAID" } else { "NOT PAID" },
        r.score()
    );
    std::process::exit(if r.pass() { 0 } else { 1 });
}

fn usd(c: i64) -> String {
    ht_core::rules::fmt_cents(c)
}

fn print_story() {
    use Behavior::*;
    println!("Hire Tree local demo: one job, every part checked by fixed rules (fake money)\n");
    println!("Job: 12 supplier invoices to one CSV row each. Budget 12.00 fUSD (10.00 work + 2.00 lead fee cap).");
    println!("The lead splits it in two parts; parser-b hires a helper for 3 of its rows out of its own pay.\n");
    for (label, h) in [
        ("Helper is honest", Honest),
        ("Helper cheats (made-up totals that still add up)", Cheat),
    ] {
        let s = story::run(Honest, Honest, h);
        println!("{label}:");
        for p in s["parts"].as_array().unwrap() {
            let fails: Vec<String> = p["report"]["rules"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|r| r["pass"] == false)
                .map(|r| {
                    format!(
                        "{}: {}",
                        r["rule"].as_str().unwrap(),
                        r["detail"].as_str().unwrap()
                    )
                })
                .collect();
            println!(
                "  {:<34} {:<9} {}{}",
                p["title"].as_str().unwrap(),
                p["worker"].as_str().unwrap(),
                if p["report"]["pass"] == true {
                    "PASS -> paid"
                } else {
                    "FAIL -> not paid"
                },
                if fails.is_empty() {
                    String::new()
                } else {
                    format!("  ({})", fails.join("; "))
                }
            );
        }
        let m = &s["money"];
        println!(
            "  money: parser-a {}  parser-b {}  helper {}  lead {}  back to client {}  (sum {})\n",
            usd(m["parser-a"].as_i64().unwrap()),
            usd(m["parser-b"].as_i64().unwrap()),
            usd(m["helper"].as_i64().unwrap()),
            usd(m["lead"].as_i64().unwrap()),
            usd(m["client_back"].as_i64().unwrap()),
            usd(m["total"].as_i64().unwrap()),
        );
    }
}

fn serve(open: bool) {
    let want: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8090);
    let (listener, port) = (want..want + 20)
        .find_map(|p| TcpListener::bind(("127.0.0.1", p)).ok().map(|l| (l, p)))
        .unwrap_or_else(|| die("no free port near 8090; set PORT"));
    let url = format!("http://127.0.0.1:{port}/");
    println!("Demo page: {url}   (Ctrl+C to stop)");
    if open {
        open_browser(&url);
    }
    for stream in listener.incoming().flatten() {
        if let Err(e) = handle(stream) {
            eprintln!("request error: {e}");
        }
    }
}

fn open_browser(url: &str) {
    let r = if cfg!(target_os = "windows") {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(url).spawn()
    } else {
        std::process::Command::new("xdg-open").arg(url).spawn()
    };
    if r.is_err() {
        println!("Open {url} in your browser.");
    }
}

fn query(path: &str, key: &str) -> Option<String> {
    let q = path.split_once('?')?.1;
    q.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        (k == key).then(|| v.to_string())
    })
}

fn handle(mut stream: TcpStream) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut first = String::new();
    reader.read_line(&mut first)?;
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("/").to_string();
    let mut len = 0usize;
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h)? == 0 || h == "\r\n" || h == "\n" {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().unwrap_or(0);
            }
        }
    }
    if len > 64 * 1024 {
        return respond(
            &mut stream,
            "413 Payload Too Large",
            "text/plain",
            b"too large",
        );
    }
    let mut body = vec![0u8; len];
    reader.read_exact(&mut body)?;
    let route = path.split('?').next().unwrap_or("/");

    match (method.as_str(), route) {
        ("GET", "/") => respond(
            &mut stream,
            "200 OK",
            "text/html; charset=utf-8",
            PAGE.as_bytes(),
        ),
        ("GET", "/logo.png") => respond(&mut stream, "200 OK", "image/png", LOGO),
        ("GET", "/api/story") => {
            let b = |k| Behavior::parse(&query(&path, k).unwrap_or_default());
            let s = story::run(b("a"), b("b"), b("h"));
            respond(
                &mut stream,
                "200 OK",
                "application/json",
                s.to_string().as_bytes(),
            )
        }
        ("POST", "/api/check") => {
            let Some(p) = query(&path, "part").and_then(|k| story::part(&k)) else {
                return respond(
                    &mut stream,
                    "400 Bad Request",
                    "text/plain",
                    b"part is A, B or B1",
                );
            };
            let csv = String::from_utf8_lossy(&body);
            let r = story::check(p, &csv);
            respond(
                &mut stream,
                "200 OK",
                "application/json",
                story::report_json(&r).to_string().as_bytes(),
            )
        }
        _ => respond(&mut stream, "404 Not Found", "text/plain", b"not found"),
    }
}

fn respond(s: &mut TcpStream, status: &str, ctype: &str, body: &[u8]) -> std::io::Result<()> {
    write!(
        s,
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    s.write_all(body)?;
    s.flush()
}
