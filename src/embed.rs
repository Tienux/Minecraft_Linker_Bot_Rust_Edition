use crate::Config;
use serenity::all::{Colour, CreateEmbed};

pub fn start_embed(config: &Config) -> CreateEmbed {
    CreateEmbed::default()
        .title("🎉 Server is online!")
        .description(&config.startup_message)
        .colour(Colour::from_rgb(0, 255, 0))
}
