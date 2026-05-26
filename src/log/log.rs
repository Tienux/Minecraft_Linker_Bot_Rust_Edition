use std::collections::{HashMap, HashSet};
use std::fs::read_to_string;
use std::path::Path;
use std::sync::Arc;
use serenity::http::Http;
use tokio::fs::File;
use tokio::io::{AsyncBufReadExt, AsyncSeekExt, BufReader};
use tokio::sync::Mutex;
use tokio::time::{sleep, Duration};
use crate::model::config::Config;

pub async fn watch_log(
    config: Arc<Config>,
    http: Arc<Http>,
    channel_id: u64,
    online_players: Arc<Mutex<HashSet<String>>>,
) {
    let log_path = Path::new(&config.mc_server_path).join("logs").join("latest.log");
    let channel = serenity::model::prelude::ChannelId::new(channel_id);
    let mapping = load_mapping(&config.path_to_mapping_file);

    loop {
        if log_path.exists() { break; }
        sleep(Duration::from_secs(2)).await;
    }

    let file = match File::open(&log_path).await {
        Ok(f) => f,
        Err(e) => { eprintln!("Impossible d'ouvrir le log : {}", e); return; }
    };

    let mut file = file;
    let _ = file.seek(std::io::SeekFrom::End(0)).await;
    let mut reader = BufReader::new(file).lines();

    println!("👁️ Écoute du log démarrée.");

    loop {
        match reader.next_line().await {
            // Ok(Some(line)) => handle_log_line(&line, &http, &channel, &mapping, &online_players).await,
            Ok(None) => sleep(Duration::from_millis(500)).await,
            Err(e) => { eprintln!("Erreur lecture log : {}", e); sleep(Duration::from_secs(2)).await; }
            _ => {}
        }
    }
}

fn load_mapping(mapping_path: &str) -> HashMap<String, String> {
    let path = Path::new(mapping_path);
    let mut map = HashMap::new();
    if let Ok(content) = read_to_string(path) {
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
            if let Some(obj) = json.as_object() {
                for (mc_name, discord_id) in obj {
                    if let Some(id) = discord_id.as_str() {
                        map.insert(mc_name.clone(), id.to_string());
                    }
                }
            }
        }
    }
    map
}