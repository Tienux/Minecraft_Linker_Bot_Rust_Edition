mod embed;
mod model;
mod stats;
mod log;

use crate::model::config::Config;
use serenity::all::ChannelId;
use serenity::builder::CreateMessage;
use serenity::http::Http;
use std::env;
use std::path::Path;
use std::sync::Arc;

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

    // Create an instance of the HTTP client
    let http = Arc::new(Http::new(&token));

    // Create channel and send message in it
    let channel_id = config
        .channel_id
        .parse::<u64>()
        .expect("Invalid channel ID");
    let channel = ChannelId::from(channel_id);

    let embed = embed::start_embed(&config);
    stats::save_snapshot(&config.mc_server_path);
    let _ = channel
        .send_message(&*http, CreateMessage::default().embed(embed))
        .await;

    // Stop message On Ctrl+c
    tokio::signal::ctrl_c()
        .await
        .expect("Failed to listen for ctrl_c");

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
