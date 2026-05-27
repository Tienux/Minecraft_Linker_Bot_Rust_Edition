#[derive(serde::Deserialize)]
pub struct StatsConfig {
    pub deaths: bool,
    pub blocks_mined: bool,
    pub blocks_placed: bool,
    pub playtime: bool,
    pub mobs_killed: bool,
    pub damage_dealt: bool,
    pub damage_taken: bool,
}


#[derive(serde::Deserialize)]
pub struct EventsConfig {
    pub deaths: bool,
    pub pvp_deaths: bool,
    pub join_leave: bool,
    pub server_stop: bool,
}

#[derive(serde::Deserialize)]
pub struct EventMessagesConfig {
    pub death_pve: String,
    pub death_pvp: String,
    pub player_join: String,
    pub player_leave: String,
}


#[derive(serde::Deserialize)]
pub struct Config {
    pub channel_id: String,
    pub mc_server_path: String,
    pub path_to_mapping_file: String,
    pub startup_message: String,
    pub shutdown_message: String,
    pub stats: StatsConfig,
    pub events: EventsConfig,
    pub event_messages: EventMessagesConfig,
}
