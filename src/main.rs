mod embed;
mod log;
mod model;
mod stats;

use crate::log::minecraft_log::watch_log;
use crate::model::config::Config;
use serenity::all::ChannelId;
use serenity::builder::CreateMessage;
use serenity::http::Http;
use std::collections::HashSet;
use std::env;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::oneshot::channel;
use tokio::sync::Mutex;

const CONFIG_JSON_FILE: &str = "config.json";
#[tokio::main]
async fn main() {
    // Load .env
    dotenv::dotenv().ok();
    let token = env::var("DISCORD_TOKEN").expect("Expected a token in the environment");

    //Load config.json
    let config: Config = serde_json::from_str(
        &std::fs::read_to_string(CONFIG_JSON_FILE).expect("config.json not found"),
    )
    .expect("Failed to parse config.json");
    let config = Arc::new(config);
    // Create an instance of the HTTP client
    let http = Arc::new(Http::new(&token));
    let (shutdown_tx, shutdown_rx) = channel::<()>();

    // Create channel and send message in it
    let channel_id = config
        .channel_id
        .parse::<u64>()
        .expect("Invalid channel ID");
    let channel = ChannelId::from(channel_id);

    let embed = embed::start_embed(&config);
    stats::save_snapshot(&config.mc_server_path);

    let log_path = Path::new(&config.mc_server_path)
        .join("logs")
        .join("latest.log");
    if !log_path.exists() {
        eprintln!("❌ Log file not found: {log_path:?}");
        eprintln!("❌ Check mc_server_path in config.json");
        return;
    }

    let _ = channel
        .send_message(&*http, CreateMessage::default().embed(embed))
        .await;

    let config_log = Arc::clone(&config);
    let http_log = Arc::clone(&http);
    let online_players: Arc<Mutex<HashSet<String>>> = Arc::new(Mutex::new(HashSet::new()));

    tokio::spawn(async move {
        watch_log(
            config_log,
            http_log,
            channel_id,
            online_players,
            shutdown_tx,
        )
        .await;
    });

    // Stop message On Ctrl+c
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {
            println!("🛑 CTRL+C received.");
        },
        _ = shutdown_rx => {
            println!("🛑 Server stop detected.");
        }
    }

    let players = stats::read_stats(&config.mc_server_path);
    let snapshot_path = Path::new(&config.mc_server_path).join("session_snapshot.json");
    let snapshot = stats::load_snapshot(&snapshot_path.to_string_lossy());
    let embed = stats::build_stop_embed(&players, snapshot.as_ref(), &config);
    let _ = channel
        .send_message(&*http, CreateMessage::default().embed(embed))
        .await;
    if snapshot_path.exists() {
        let _ = std::fs::remove_file(&snapshot_path);
    }
}
