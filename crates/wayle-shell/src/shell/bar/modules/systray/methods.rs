use std::sync::Arc;

use wayle_systray::{core::item::TrayItem, types::item::Status};

use super::{
    SystrayModule,
    helpers::{is_blacklisted, priority_rank},
    item::SystrayItemInit,
};

impl SystrayModule {
    pub(super) fn update_items(&mut self, items: Vec<Arc<TrayItem>>) {
        let config = &self.config.config().modules.systray;
        let priority = config.priority.get();

        let mut items: Vec<_> = items
            .into_iter()
            .filter(|item| item.status.get() != Status::Passive && !is_blacklisted(item, config))
            .collect();
        // Stable sort: items with the same rank keep the order they appeared in.
        items
            .sort_by_cached_key(|item| priority_rank(&item.id.get(), &item.title.get(), &priority));
        if config.reverse_order.get() {
            items.reverse();
        }

        let mut guard = self.items.guard();
        guard.clear();

        for item in items {
            guard.push_back(SystrayItemInit {
                item,
                config: self.config.clone(),
            });
        }

        self.visible.set(!guard.is_empty());
    }
}
