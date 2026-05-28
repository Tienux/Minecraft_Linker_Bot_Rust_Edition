use crate::model::config::Config;
use crate::model::player::PlayerStats;
use crate::stats::constants_stats::{
    CUSTOM, DAMAGE_DEALT, DAMAGE_TAKEN, DEATHS, KILLED, MINED, PLAY_TIME, USED,
};
use serde_json::{json, Value};
use serenity::all::Colour;
use serenity::builder::CreateEmbed;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

const USERCACHE_JSON: &str = "usercache.json";
const SNAPSHOTS_JSON: &str = "session_snapshot.json";

fn load_usercache(server_path: &str) -> HashMap<String, String> {
    let path = Path::new(server_path).join(USERCACHE_JSON);
    let mut map = HashMap::new();
    if let Ok(content) = fs::read_to_string(&path) {
        if let Ok(json) = serde_json::from_str::<Value>(&content) {
            if let Some(arr) = json.as_array() {
                for entry in arr {
                    if let (Some(uuid), Some(name)) =
                        (entry["uuid"].as_str(), entry["name"].as_str())
                    {
                        map.insert(uuid.to_string(), name.to_string());
                    }
                }
            }
        }
    }
    map
}

pub fn load_snapshot(snapshot_path: &str) -> Option<Value> {
    fs::read_to_string(snapshot_path)
        .ok()
        .and_then(|c| serde_json::from_str(&c).ok())
}
pub fn save_snapshot(server_path: &str) {
    let stats_dir = Path::new(server_path).join("world").join("stats");
    let usercache = load_usercache(server_path);
    let mut players = serde_json::Map::new();

    if let Ok(entries) = fs::read_dir(&stats_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }

            let Some(file_stem) = path.file_stem() else {
                continue;
            };
            let Some(uuid_str) = file_stem.to_str() else {
                continue;
            };

            let uuid = uuid_str.to_string();
            let name = usercache.get(&uuid).cloned().unwrap_or(uuid.clone());

            if let Ok(content) = fs::read_to_string(&path) {
                if let Ok(json) = serde_json::from_str::<Value>(&content) {
                    let custom = &json["stats"][CUSTOM];
                    let mined = &json["stats"][MINED];
                    let used = &json["stats"][USED];
                    let killed = &json["stats"][KILLED];

                    players.insert(name, json!({
                        "deaths":      custom[DEATHS].as_u64().unwrap_or(0),
                        "totalMined":  mined.as_object().map(|m| m.values().filter_map(|v| v.as_u64()).sum()).unwrap_or(0u64),
                        "totalPlaced": used.as_object().map(|m| m.values().filter_map(|v| v.as_u64()).sum()).unwrap_or(0u64),
                        "playTime":    custom[PLAY_TIME].as_u64().unwrap_or(0),
                        "mobsKilled":  killed.as_object().map(|m| m.values().filter_map(|v| v.as_u64()).sum()).unwrap_or(0u64),
                        "damageDealt": custom[DAMAGE_DEALT].as_u64().unwrap_or(0),
                        "damageTaken": custom[DAMAGE_TAKEN].as_u64().unwrap_or(0),
                    }));
                }
            }
        }
    }

    let snapshot = json!({
        "startTime": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64,
        "players": players
    });

    let snapshot_path = Path::new(server_path).join(SNAPSHOTS_JSON);
    let _ = fs::write(
        &snapshot_path,
        serde_json::to_string_pretty(&snapshot).unwrap(),
    );
    println!("Snapshot sauvegardé.");
}

pub fn read_stats(server_path: &str) -> Vec<PlayerStats> {
    let stats_dir = Path::new(server_path).join("world").join("stats");
    let usercache = load_usercache(server_path);
    let mut players = vec![];

    if let Ok(entries) = fs::read_dir(&stats_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }

            let Some(file_stem) = path.file_stem() else {
                continue;
            };
            let Some(uuid_str) = file_stem.to_str() else {
                continue;
            };

            let uuid = uuid_str.to_string();
            let name = usercache.get(&uuid).cloned().unwrap_or(uuid.clone());

            if let Ok(content) = fs::read_to_string(&path) {
                if let Ok(json) = serde_json::from_str::<Value>(&content) {
                    let custom = &json["stats"][CUSTOM];
                    let mined = &json["stats"][MINED];
                    let used = &json["stats"][USED];
                    let killed = &json["stats"][KILLED];

                    players.push(PlayerStats {
                        name,
                        deaths: custom[DEATHS].as_u64().unwrap_or(0),
                        play_time: custom[PLAY_TIME].as_u64().unwrap_or(0),
                        damage_dealt: custom[DAMAGE_DEALT].as_u64().unwrap_or(0),
                        damage_taken: custom[DAMAGE_TAKEN].as_u64().unwrap_or(0),
                        total_mined: mined
                            .as_object()
                            .map(|m| m.values().filter_map(|v| v.as_u64()).sum())
                            .unwrap_or(0),
                        total_placed: used
                            .as_object()
                            .map(|m| m.values().filter_map(|v| v.as_u64()).sum())
                            .unwrap_or(0),
                        mobs_killed: killed
                            .as_object()
                            .map(|m| m.values().filter_map(|v| v.as_u64()).sum())
                            .unwrap_or(0),
                    });
                }
            }
        }
    }
    players
}

pub fn build_stop_embed(
    players: &[PlayerStats],
    snapshot: Option<&Value>,
    config: &Config,
) -> CreateEmbed {
    struct Delta {
        name: String,
        deaths: u64,
        mined: u64,
        placed: u64,
        hours: f64,
        mobs_killed: u64,
        damage_dealt: f64,
        damage_taken: f64,
    }

    fn delta_u64(current: u64, snapshot: Option<&Value>, name: &str, key: &str) -> u64 {
        if let Some(snap) = snapshot {
            current.saturating_sub(snap["players"][name][key].as_u64().unwrap_or(0))
        } else {
            current
        }
    }

    let mut deltas: Vec<Delta> = players
        .iter()
        .map(|p| Delta {
            name: p.name.clone(),
            deaths: delta_u64(p.deaths, snapshot, &p.name, "deaths"),
            mined: delta_u64(p.total_mined, snapshot, &p.name, "totalMined"),
            placed: delta_u64(p.total_placed, snapshot, &p.name, "totalPlaced"),
            mobs_killed: delta_u64(p.mobs_killed, snapshot, &p.name, "mobsKilled"),
            damage_dealt: delta_u64(p.damage_dealt, snapshot, &p.name, "damageDealt") as f64 / 10.0,
            damage_taken: delta_u64(p.damage_taken, snapshot, &p.name, "damageTaken") as f64 / 10.0,
            hours: {
                let ticks = delta_u64(p.play_time, snapshot, &p.name, "playTime");
                (ticks as f64 / 72000.0 * 10.0).round() / 10.0
            },
        })
        .filter(|d| d.deaths > 0 || d.mined > 0 || d.hours > 0.0 || d.mobs_killed > 0)
        .collect();

    deltas.sort_by(|a, b| {
        b.hours
            .partial_cmp(&a.hours)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let fmt = |lines: Vec<String>| -> String {
        if lines.is_empty() {
            "*No active players this session*".to_string()
        } else {
            lines.join("\n")
        }
    };

    let mut embed = CreateEmbed::default()
        .title(&config.shutdown_message)
        .colour(Colour::from_rgb(255, 0, 0));

    if config.stats.deaths {
        embed = embed.field(
            "💀 Deaths",
            fmt(deltas
                .iter()
                .map(|d| format!("▸ **{}** — {}", d.name, d.deaths))
                .collect()),
            false,
        );
    }

    if config.stats.blocks_mined {
        embed = embed.field(
            "⛏️ Blocks mined",
            fmt(deltas
                .iter()
                .map(|d| format!("▸ **{}** — {}", d.name, d.mined))
                .collect()),
            false,
        );
    }

    if config.stats.blocks_placed {
        embed = embed.field(
            "🧱 Blocks placed",
            fmt(deltas
                .iter()
                .map(|d| format!("▸ **{}** — {}", d.name, d.placed))
                .collect()),
            false,
        );
    }

    if config.stats.playtime {
        embed = embed.field(
            "⏱️ Playtime",
            fmt(deltas
                .iter()
                .map(|d| format!("▸ **{}** — {}h", d.name, d.hours))
                .collect()),
            false,
        );
    }

    if config.stats.mobs_killed {
        embed = embed.field(
            "🗡️ Mobs killed",
            fmt(deltas
                .iter()
                .map(|d| format!("▸ **{}** — {}", d.name, d.mobs_killed))
                .collect()),
            false,
        );
    }

    if config.stats.damage_dealt {
        embed = embed.field(
            "⚔️ Damage dealt",
            fmt(deltas
                .iter()
                .map(|d| format!("▸ **{}** — {:.1} HP", d.name, d.damage_dealt))
                .collect()),
            false,
        );
    }

    if config.stats.damage_taken {
        embed = embed.field(
            "🛡️ Damage taken",
            fmt(deltas
                .iter()
                .map(|d| format!("▸ **{}** — {:.1} HP", d.name, d.damage_taken))
                .collect()),
            false,
        );
    }

    embed
}
