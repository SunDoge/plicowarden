use super::{AppNotification, NotificationKind, now_seconds};
use std::collections::VecDeque;

#[derive(Default)]
pub struct NotificationCenter {
    pub open: bool,
    pub entries: VecDeque<AppNotification>,
    sequence: u64,
}

impl NotificationCenter {
    pub fn push(
        &mut self,
        kind: NotificationKind,
        title: impl Into<String>,
        detail: impl Into<String>,
        approval_id: Option<u64>,
    ) {
        let title = title.into();
        let detail = detail.into();
        let now = now_seconds();
        if let Some(existing) = self.entries.iter_mut().find(|notification| {
            notification.kind == kind
                && notification.title == title
                && notification.detail == detail
        }) {
            existing.at = now;
            existing.read = false;
            return;
        }
        self.sequence += 1;
        self.entries.push_front(AppNotification {
            id: self.sequence,
            kind,
            title,
            detail,
            at: now,
            read: false,
            approval_id,
        });
        self.entries.truncate(30);
    }
    pub fn unread(&self) -> usize {
        self.entries
            .iter()
            .filter(|notification| !notification.read)
            .count()
    }
    pub fn toggle(&mut self) {
        if self.open {
            self.open = false;
        } else {
            self.open = true;
            for notification in &mut self.entries {
                if notification.kind != NotificationKind::LoginRequest {
                    notification.read = true;
                }
            }
        }
    }
    pub fn clear_read(&mut self) {
        self.entries.retain(|notification| {
            notification.kind == NotificationKind::LoginRequest || !notification.read
        });
    }
}

impl NotificationCenter {
    pub(super) fn on_lock(&mut self) {
        self.open = false;
        self.entries
            .retain(|notification| notification.kind != NotificationKind::LoginRequest);
    }
}
