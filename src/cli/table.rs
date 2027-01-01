//! Colored, indexed tables for `list` and `fetch`.

use crate::diagnostic::theme::{Color, Style, should_colorize};
use crate::registry::list::AssetRow;

/// Print local or remote asset rows as a colored, indexed table.
pub fn print_table(rows: &[AssetRow]) {
    let colorize = should_colorize(&std::io::stdout());
    let headers = ["#", "TYPE", "NAME", "LOCAL", "INDEXED", "CHECKSUM"];
    let widths = [
        rows.len().to_string().len().max(1),
        headers[1].len(),
        rows.iter()
            .map(|row| row.asset.name.as_str().len())
            .max()
            .unwrap_or(0)
            .max(headers[2].len()),
        headers[3].len().max(3),
        headers[4].len().max(3),
        headers[5].len().max(12),
    ];

    let header_style = Style::new().fg(Color::BrightCyan).bold();
    let border_style = Style::new().dim();
    let index_style = Style::new().dim();
    let type_style = Style::new().fg(Color::Cyan);
    let name_style = Style::new().bold();
    let yes_style = Style::new().fg(Color::BrightGreen).bold();
    let no_style = Style::new().fg(Color::Yellow);
    let checksum_style = Style::new().fg(Color::Magenta);

    let header = headers
        .iter()
        .enumerate()
        .map(|(index, header)| {
            let cell = format!("{header:<width$}", width = widths[index]);
            header_style.paint(&cell, colorize)
        })
        .collect::<Vec<_>>()
        .join("  ");

    println!("{header}");

    let rule: String = widths
        .iter()
        .map(|width| "─".repeat(*width))
        .collect::<Vec<_>>()
        .join("──");
    println!("{}", border_style.paint(&rule, colorize));

    for (row_index, row) in rows.iter().enumerate() {
        let local = if row.local { "yes" } else { "no" };
        let indexed = if row.indexed { "yes" } else { "no" };
        let checksum = row.short_checksum();
        let cells = [
            (
                format!("{:>width$}", row_index + 1, width = widths[0]),
                index_style,
            ),
            (
                format!(
                    "{:<width$}",
                    row.asset.asset_type.url_ref(),
                    width = widths[1]
                ),
                type_style,
            ),
            (
                format!("{:<width$}", row.asset.name.as_str(), width = widths[2]),
                name_style,
            ),
            (
                format!("{local:<width$}", width = widths[3]),
                if row.local { yes_style } else { no_style },
            ),
            (
                format!("{indexed:<width$}", width = widths[4]),
                if row.indexed { yes_style } else { no_style },
            ),
            (
                format!("{checksum:<width$}", width = widths[5]),
                checksum_style,
            ),
        ];
        let line = cells
            .iter()
            .map(|(cell, style)| style.paint(cell, colorize))
            .collect::<Vec<_>>()
            .join("  ");
        println!("{line}");
    }
    println!();
    println!("{} row(s)", rows.len());
}
