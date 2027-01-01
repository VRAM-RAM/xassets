use clap::builder::styling::{AnsiColor, Effects, RgbColor, Styles};

/// Dark graphite & silver theme for CLI output.
pub(super) fn silver_black_styles() -> Styles {
    // Metallic silver palette
    const SILVER: RgbColor = RgbColor(192, 192, 192);
    const LIGHT_SILVER: RgbColor = RgbColor(220, 220, 220);
    const DARK_SILVER: RgbColor = RgbColor(145, 145, 145);
    const MUTED_SILVER: RgbColor = RgbColor(110, 110, 110);

    Styles::styled()
        // Section headers — bright metallic silver
        .header(LIGHT_SILVER.on_default() | Effects::BOLD | Effects::UNDERLINE)
        // Usage — elegant silver emphasis
        .usage(SILVER.on_default() | Effects::BOLD)
        // Commands & flags — crisp white
        .literal(AnsiColor::BrightWhite.on_default() | Effects::BOLD)
        // Arguments & placeholders — subtle silver
        .placeholder(DARK_SILVER.on_default() | Effects::ITALIC)
        // Error messages — high contrast
        .error(AnsiColor::Black.on(LIGHT_SILVER) | Effects::BOLD)
        // Valid values — clean silver
        .valid(LIGHT_SILVER.on_default() | Effects::BOLD)
        // Invalid values — muted, understated
        .invalid(MUTED_SILVER.on_default() | Effects::STRIKETHROUGH)
}
