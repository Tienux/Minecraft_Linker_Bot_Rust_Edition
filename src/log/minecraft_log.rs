use serenity::all::ChannelId;
use serenity::builder::CreateMessage;
use std::collections::{HashMap, HashSet};
use std::fs::read_to_string;
use std::io::SeekFrom;
use std::path::Path;
use std::sync::Arc;

use crate::log::constants_log::{DEATH_KEYWORDS, SERVER_STOPPING_KEYWORD};
use crate::model::config::Config;
use serenity::http::Http;
use tokio::fs::File;
use tokio::io::{AsyncBufReadExt, AsyncSeekExt, BufReader};
use tokio::sync::oneshot::Sender;
use tokio::sync::Mutex;
use tokio::time::{sleep, Duration};

pub async fn watch_log(
    config: Arc<Config>,
    http: Arc<Http>,
    channel_id: u64,
    online_players: Arc<Mutex<HashSet<String>>>,
    shutdown_tx: Sender<()>,
) {
    let log_path = Path::new(&config.mc_server_path)
        .join("logs")
        .join("latest.log");
    let channel = ChannelId::new(channel_id);
    let mapping = load_mapping(&config.path_to_mapping_file);

    if !log_path.exists() {
        eprintln!("❌ Log file not found: {log_path:?}");
        eprintln!("❌ Check mc_server_path in config.json");
        let _ = shutdown_tx.send(());
        return;
    }

    let file = match File::open(&log_path).await {
        Ok(f) => f,
        Err(e) => {
            eprintln!("Cannot open log file: {e}");
            return;
        }
    };

    let mut file = file;
    let _ = file.seek(SeekFrom::End(0)).await;
    println!("✅ Seeked to end of log file.");
    let mut reader = BufReader::new(file).lines();

    println!("👁️ Log listener started.");

    loop {
        match reader.next_line().await {
            Ok(Some(line)) => {
                let should_shutdown =
                    handle_log_line(&line, &http, &channel, &mapping, &online_players, &config)
                        .await;

                if should_shutdown {
                    println!("🛑 Server stop detected from log.");
                    let _ = shutdown_tx.send(());
                    return;
                }
            }
            Ok(None) => sleep(Duration::from_millis(500)).await,
            Err(e) => {
                eprintln!("Log read error: {e}");
                sleep(Duration::from_secs(2)).await;
            }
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

fn parse_death(
    content: &str,
    mapping: &HashMap<String, String>,
    config: &Arc<Config>,
) -> Option<String> {
    let words: Vec<&str> = content.split_whitespace().collect();
    let victim = words.first().copied()?;

    // Ignore non-player entities
    if !mapping.contains_key(victim) {
        return None;
    }

    // Detect renamed weapon: "using [Weapon Name]"
    let weapon: Option<String> = words
        .iter()
        .position(|w| *w == "using")
        .and_then(|pos| words.get(pos + 1..))
        .map(|w| w.join(" "))
        .filter(|w| w.starts_with('[') && w.ends_with(']'))
        .map(|w| w.trim_matches(|c| c == '[' || c == ']').to_string());

    // Killer is the word before "using" if present, otherwise the last word
    let killer = if let Some(using_pos) = words.iter().position(|w| *w == "using") {
        words
            .get(using_pos.saturating_sub(1))
            .copied()
            .unwrap_or("")
    } else {
        words.last().copied().unwrap_or("")
    };

    let is_pvp = killer != victim && mapping.contains_key(killer);

    if is_pvp && config.events.pvp_deaths {
        let victim_mention = mapping
            .get(victim)
            .map(|id| format!("<@{id}>"))
            .unwrap_or_else(|| victim.to_string());
        let killer_mention = mapping
            .get(killer)
            .map(|id| format!("<@{id}>"))
            .unwrap_or_else(|| killer.to_string());
        let weapon_str = weapon.map(|w| format!(" with **{w}**")).unwrap_or_default();

        Some(
            config
                .event_messages
                .death_pvp
                .replace("{victim}", &victim_mention)
                .replace("{killer}", &killer_mention)
                .replace("{weapon}", &weapon_str),
        )
    } else if !is_pvp && config.events.deaths {
        let victim_mention = mapping
            .get(victim)
            .map(|id| format!("<@{id}>"))
            .unwrap_or_else(|| victim.to_string());

        Some(
            config
                .event_messages
                .death_pve
                .replace("{player}", &victim_mention)
                .replace("{message}", content),
        )
    } else {
        None
    }
}

// Returns true if the server stop line was detected
async fn handle_log_line(
    line: &str,
    http: &Arc<Http>,
    channel: &ChannelId,
    mapping: &HashMap<String, String>,
    online_players: &Arc<Mutex<HashSet<String>>>,
    config: &Arc<Config>,
) -> bool {
    let content = if let Some(pos) = line.find("]: ") {
        &line[pos + 3..]
    } else {
        return false;
    };

    // Server stop detection
    if config.events.server_stop && content.contains(SERVER_STOPPING_KEYWORD) {
        return true;
    }

    // Join / leave
    if content.ends_with(" joined the game") {
        let player = content.trim_end_matches(" joined the game").to_string();
        online_players.lock().await.insert(player.clone());
        if config.events.join_leave {
            let msg = config
                .event_messages
                .player_join
                .replace("{player}", &player);
            let _ = channel
                .send_message(http, CreateMessage::default().content(msg))
                .await;
        }
        return false;
    }

    if content.ends_with(" left the game") {
        let player = content.trim_end_matches(" left the game").to_string();
        online_players.lock().await.remove(&player);
        if config.events.join_leave {
            let msg = config
                .event_messages
                .player_leave
                .replace("{player}", &player);
            let _ = channel
                .send_message(http, CreateMessage::default().content(msg))
                .await;
        }
        return false;
    }

    // Deaths
    if DEATH_KEYWORDS.iter().any(|kw| content.contains(kw)) {
        if let Some(msg) = parse_death(content, mapping, config) {
            let _ = channel
                .send_message(http, CreateMessage::default().content(msg))
                .await;
        }
    }
    false
}
