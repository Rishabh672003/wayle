use glob::Pattern;
use wayle_config::schemas::modules::{SystrayConfig, TrayItemOverride};
use wayle_systray::core::item::TrayItem;

pub(crate) fn is_blacklisted(item: &TrayItem, config: &SystrayConfig) -> bool {
    let blacklist = config.blacklist.get();
    let id = item.id.get();
    let title = item.title.get();

    blacklist.iter().any(|pattern| {
        let Ok(glob) = Pattern::new(pattern) else {
            return false;
        };
        glob.matches(&id) || glob.matches(&title)
    })
}

/// Index of the first `priority` pattern that matches the item ID or title.
/// Items that match no pattern get `priority.len()`, so they come last.
pub(crate) fn priority_rank(id: &str, title: &str, priority: &[String]) -> usize {
    priority
        .iter()
        .position(|pattern| {
            Pattern::new(pattern).is_ok_and(|glob| glob.matches(id) || glob.matches(title))
        })
        .unwrap_or(priority.len())
}

pub(crate) fn find_override<'a>(
    item: &TrayItem,
    overrides: &'a [TrayItemOverride],
) -> Option<&'a TrayItemOverride> {
    let id = item.id.get();
    let title = item.title.get();

    overrides.iter().find(|o| {
        let Ok(glob) = Pattern::new(&o.name) else {
            return false;
        };
        glob.matches(&id) || glob.matches(&title)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pattern_matches_exact() {
        let pattern = Pattern::new("discord").unwrap();
        assert!(pattern.matches("discord"));
        assert!(!pattern.matches("Discord"));
    }

    #[test]
    fn pattern_matches_wildcard() {
        let pattern = Pattern::new("*discord*").unwrap();
        assert!(pattern.matches("discord"));
        assert!(pattern.matches("com.discord.Discord"));
        assert!(pattern.matches("discord-canary"));
    }

    #[test]
    fn priority_rank_follows_pattern_order() {
        let priority = vec![
            String::from("qBittorrent"),
            String::from("kcd-indicator"),
            String::from("*discord*"),
        ];

        assert_eq!(priority_rank("qBittorrent", "", &priority), 0);
        assert_eq!(priority_rank("kcd-indicator", "KDE Connect", &priority), 1);
        assert_eq!(priority_rank("discord_status_icon_1", "", &priority), 2);
        assert_eq!(priority_rank("limusic", "Limusic", &priority), 3);
        assert_eq!(priority_rank("x", "discord", &priority), 2);
    }

    #[test]
    fn pattern_case_sensitive() {
        let pattern = Pattern::new("*Discord*").unwrap();
        assert!(pattern.matches("Discord"));
        assert!(!pattern.matches("discord"));
    }
}
