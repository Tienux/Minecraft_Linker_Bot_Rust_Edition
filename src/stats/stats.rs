
use std::fs;
use std::collections::HashMap;
use serde_json::{Value, json};
pub fn save_snapshot(server_path: &str) {
    let stats_dir = std::path::Path::new(server_path).join("world").join("stats");
    let usercache = load_usercache(server_path);
    let mut players = serde_json::Map::new();

    if let Ok(entries) = fs::read_dir(&stats_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let uuid = path.file_stem().unwrap().to_str().unwrap().to_string();
            let name = usercache.get(&uuid).cloned().unwrap_or(uuid.clone());

            if let Ok(content) = fs::read_to_string(&path) {
                if let Ok(json) = serde_json::from_str::<Value>(&content) {
                    let custom = &json["stats"][CUSTOM];
                    let mined  = &json["stats"][MINED];
                    let used   = &json["stats"][USED];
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

    let snapshot_path = std::path::Path::new(server_path).join("session_snapshot.json");
    let _ = fs::write(&snapshot_path, serde_json::to_string_pretty(&snapshot).unwrap());
    println!("✅ Snapshot sauvegardé.");
}