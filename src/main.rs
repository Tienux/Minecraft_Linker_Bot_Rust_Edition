mod commands;
mod embed;
mod log;
mod model;
mod stats;

use crate::commands::minecraft_commands::Bot;
use crate::log::minecraft_log::watch_log;
use crate::model::config::Config;
use serenity::all::ChannelId;
use serenity::builder::CreateMessage;
use serenity::http::Http;
use serenity::prelude::{Client, GatewayIntents};
use std::collections::HashSet;
use std::env;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::{mpsc, Mutex};

const CONFIG_JSON_FILE: &str = "config.json";

#[tokio::main]
async fn main() {
    // Load .env
    dotenv::dotenv().ok();
    let token = env::var("DISCORD_TOKEN").expect("Expected a token in the environment");

    // Load config.json
    let config_str = std::fs::read_to_string(CONFIG_JSON_FILE).expect("config.json not found");
    let config: Config = serde_json::from_str(&config_str).expect("Failed to parse config.json");
    let config = Arc::new(config);

    // Verify server path before doing anything
    let log_path = Path::new(&config.mc_server_path)
        .join("logs")
        .join("latest.log");
    if !log_path.exists() {
        eprintln!("❌ Log file not found: {log_path:?}");
        eprintln!("❌ Check mc_server_path in config.json");
        return;
    }

    // Create HTTP client and Discord channel
    let http = Arc::new(Http::new(&token));
    let channel_id_u64 = config
        .channel_id
        .parse::<u64>()
        .expect("Invalid channel ID");
    let channel = ChannelId::new(channel_id_u64);

    // Save snapshot and send start announcement
    stats::save_snapshot(&config.mc_server_path);
    let embed = embed::start_embed(&config);
    let _ = channel
        .send_message(&*http, CreateMessage::new().embed(embed))
        .await;

    // Shared state between log watcher and commands
    let online_players: Arc<Mutex<HashSet<String>>> = Arc::new(Mutex::new(HashSet::new()));
    let (shutdown_tx, mut shutdown_rx) = mpsc::channel::<()>(1);

    // Spawn log watcher
    let config_log = config.clone();
    let http_log = http.clone();
    let online_players_log = online_players.clone();
    tokio::spawn(async move {
        watch_log(
            config_log,
            http_log,
            channel,
            online_players_log,
            shutdown_tx,
        )
        .await;
    });

    // Spawn Discord gateway client for slash commands
    let bot = Bot::new(config.clone(), online_players.clone());
    let intents = GatewayIntents::empty();
    let mut client = Client::builder(&token, intents)
        .event_handler(bot)
        .await
        .expect("Failed to create Discord client");

    tokio::spawn(async move {
        if let Err(e) = client.start().await {
            eprintln!("Discord client error: {e}");
        }
    });

    // Wait for shutdown signal
    tokio::select! {
        _ = tokio::signal::ctrl_c() => println!("🛑 CTRL+C received."),
        _ = shutdown_rx.recv() => println!("🛑 Server stop detected."),
    }

    // Send stop embed with session stats
    let players = stats::read_stats(&config.mc_server_path);
    let snapshot_path = Path::new(&config.mc_server_path).join("session_snapshot.json");
    let snapshot = stats::load_snapshot(&snapshot_path.to_string_lossy());
    let embed = stats::build_stop_embed(&players, snapshot.as_ref(), &config);
    let _ = channel
        .send_message(&*http, CreateMessage::new().embed(embed))
        .await;

    // Cleanup snapshot
    if snapshot_path.exists() {
        let _ = std::fs::remove_file(&snapshot_path);
    }
}
