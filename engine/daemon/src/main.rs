use orchestra_daemon::{
    DEFAULT_HTTP_ADDR, DEFAULT_UDP_ADDR, DaemonServer, config, load_default_soundpack,
    load_soundpack_by_id,
};
use orchestra_protocol::{Scope, SoundpackManifest};
use std::env;
use std::fs;
use std::thread;
use std::time::Duration;

fn main() {
    let mut http_addr = env::var("ORCHESTRA_ADDR").unwrap_or_else(|_| DEFAULT_HTTP_ADDR.to_string());
    let mut udp_addr =
        env::var("ORCHESTRA_UDP_ADDR").unwrap_or_else(|_| DEFAULT_UDP_ADDR.to_string());
    let mut soundpack_path: Option<String> = None;
    let mut headless = false;

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--addr" => {
                if let Some(v) = args.next() {
                    http_addr = v.clone();
                    udp_addr = v;
                }
            }
            "--soundpack" => {
                soundpack_path = args.next();
            }
            "--headless" => {
                headless = true;
            }
            "--version" | "-V" => {
                println!("orchestra-daemon {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--help" | "-h" => {
                println!(
                    "orchestra-daemon [--addr 127.0.0.1:19420] [--soundpack path/to/soundpack.toml] [--headless] [--version]"
                );
                return;
            }
            _ => {}
        }
    }

    let cfg = config::load_config();
    let soundpack: SoundpackManifest = match soundpack_path {
        Some(path) => {
            let raw = fs::read_to_string(&path).expect("failed to read soundpack TOML");
            toml::from_str(&raw).expect("failed to parse soundpack TOML")
        }
        None => load_soundpack_by_id(&cfg.soundpack_id).unwrap_or_else(|_| load_default_soundpack()),
    };

    let server = DaemonServer::start_with_config(
        &http_addr,
        &udp_addr,
        soundpack,
        Scope::Swarm,
        headless,
        cfg.levels,
        cfg.root_midi,
        cfg.mist_enabled,
        true,
    )
    .expect("failed to start orchestra-daemon");

    println!(
        "orchestra-daemon listening on HTTP {} / UDP {} [audio: {}]",
        server.http_addr(),
        server.udp_addr(),
        server.audio_description()
    );

    loop {
        thread::sleep(Duration::from_secs(60));
    }
}
