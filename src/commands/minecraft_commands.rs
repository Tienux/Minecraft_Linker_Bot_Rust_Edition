use crate::model::config::Config;
use crate::stats;
use serenity::async_trait;
use serenity::builder::{
    CreateCommand, CreateEmbed, CreateInteractionResponse, CreateInteractionResponseMessage,
};
use serenity::model::application::{Command, Interaction};
use serenity::model::gateway::Ready;
use serenity::model::Colour;
use serenity::prelude::*;
use std::collections::{HashMap, HashSet};
use std::fs::read_to_string;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::Mutex;

pub type OnlinePlayers = Arc<Mutex<HashSet<String>>>;

pub struct Bot {
    pub config: Arc<Config>,
    pub discord_to_mc: HashMap<String, String>,
    pub online_players: OnlinePlayers,
}

impl Bot {
    pub fn new(config: Arc<Config>, online_players: OnlinePlayers) -> Self {
        let discord_to_mc = load_discord_to_mc(&config.path_to_mapping_file);
        Self {
            config,
            discord_to_mc,
            online_players,
        }
    }
}

fn load_discord_to_mc(mapping_path: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if let Ok(content) = read_to_string(Path::new(mapping_path)) {
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
            if let Some(obj) = json.as_object() {
                for (mc_name, discord_id) in obj {
                    if let Some(id) = discord_id.as_str() {
                        // Invert the mapping: discord_id -> mc_name
                        map.insert(id.to_string(), mc_name.clone());
                    }
                }
            }
        }
    }
    map
}

#[async_trait]
impl EventHandler for Bot {
    async fn ready(&self, ctx: Context, ready: Ready) {
        println!("{} connected!", ready.user.name);

        Command::set_global_commands(
            &ctx.http,
            vec![
                CreateCommand::new("online")
                    .description("Show players currently connected to the server"),
                CreateCommand::new("stats").description("Show your stats for the current session"),
            ],
        )
        .await
        .expect("Failed to register slash commands");

        println!("✅ Slash commands registered.");
    }

    async fn interaction_create(&self, ctx: Context, interaction: Interaction) {
        let Interaction::Command(cmd) = interaction else {
            return;
        };

        let response = match cmd.data.name.as_str() {
            "online" => self.handle_online().await,
            "stats" => self.handle_stats(&cmd.user.id.to_string()).await,
            _ => return,
        };

        let _ = cmd
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .embed(response)
                        .ephemeral(false),
                ),
            )
            .await;
    }
}

impl Bot {
    async fn handle_online(&self) -> CreateEmbed {
        let online = self.online_players.lock().await;

        let desc = if online.is_empty() {
            "*No players online at the moment.*".to_string()
        } else {
            online
                .iter()
                .map(|name| format!("▸ **{name}**"))
                .collect::<Vec<_>>()
                .join("\n")
        };

        CreateEmbed::default()
            .title("🟢 Players online")
            .description(desc)
            .colour(Colour::from_rgb(0, 255, 0))
    }

    async fn handle_stats(&self, discord_id: &str) -> CreateEmbed {
        let mc_name = match self.discord_to_mc.get(discord_id) {
            Some(name) => name.clone(),
            None => {
                return CreateEmbed::default()
                    .title("❌ Not registered")
                    .description("Your Discord account is not linked to a player on this server.")
                    .colour(Colour::from_rgb(255, 0, 0))
            }
        };

        let players = stats::read_stats(&self.config.mc_server_path);
        let snapshot_path = Path::new(&self.config.mc_server_path)
            .join("session_snapshot.json")
            .to_string_lossy()
            .to_string();
        let snapshot = stats::load_snapshot(&snapshot_path);

        let player = match players.iter().find(|p| p.name == mc_name) {
            Some(p) => p,
            None => {
                return CreateEmbed::default()
                    .title("❌ No stats found")
                    .description(format!(
                        "No stats found for **{mc_name}**. Have you played this session?"
                    ))
                    .colour(Colour::from_rgb(255, 0, 0))
            }
        };

        let delta = |current: u64, key: &str| -> u64 {
            if let Some(snap) = &snapshot {
                current.saturating_sub(snap["players"][&mc_name][key].as_u64().unwrap_or(0))
            } else {
                current
            }
        };

        let deaths = delta(player.deaths, "deaths");
        let mined = delta(player.total_mined, "totalMined");
        let placed = delta(player.total_placed, "totalPlaced");
        let mobs_killed = delta(player.mobs_killed, "mobsKilled");
        let damage_dealt = delta(player.damage_dealt, "damageDealt") as f64 / 10.0;
        let damage_taken = delta(player.damage_taken, "damageTaken") as f64 / 10.0;
        let hours = {
            let ticks = delta(player.play_time, "playTime");
            (ticks as f64 / 72000.0 * 10.0).round() / 10.0
        };

        let session_label = if snapshot.is_some() {
            "session"
        } else {
            "all-time"
        };

        let mut embed = CreateEmbed::default()
            .title(format!("📊 Stats for {mc_name} ({session_label})"))
            .colour(Colour::from_rgb(88, 101, 242));

        if self.config.stats.deaths {
            embed = embed.field("💀 Deaths", format!("{deaths}"), true);
        }
        if self.config.stats.playtime {
            embed = embed.field("⏱️ Playtime", format!("{hours}h"), true);
        }
        if self.config.stats.blocks_mined {
            embed = embed.field("⛏️ Blocks mined", format!("{mined}"), true);
        }
        if self.config.stats.blocks_placed {
            embed = embed.field("🧱 Blocks placed", format!("{placed}"), true);
        }
        if self.config.stats.mobs_killed {
            embed = embed.field("🗡️ Mobs killed", format!("{mobs_killed}"), true);
        }
        if self.config.stats.damage_dealt {
            embed = embed.field("⚔️ Damage dealt", format!("{damage_dealt:.1} HP"), true);
        }
        if self.config.stats.damage_taken {
            embed = embed.field("🛡️ Damage taken", format!("{damage_taken:.1} HP"), true);
        }
        embed
    }
}
