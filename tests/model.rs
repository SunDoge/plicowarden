use plicowarden::Warden;
use plicowarden::model::{Editor, HostCommand, Page};
use plicowarden_sdk::{
    Event, Reply, Request,
    service::{EditData, LoginOutcome, TotpCode, VaultSnapshot},
};
use std::collections::BTreeMap;
use zeroize::Zeroizing;

#[test]
fn edit_patches_preserve_untouched_and_missing_fields_and_revisions() {
    let mut fields = BTreeMap::new();
    fields.insert("name".into(), "Synthetic login".into());
    fields.insert("username".into(), "demo-user".into());
    let mut editor = Editor::from_edit(EditData {
        id: "fixture-id".into(),
        kind: "login",
        revision: "revision-1".into(),
        fields,
        favorite: true,
        reprompt: false,
        folder_id: None,
        custom_fields: Vec::new(),
    });
    // Merely declaring an absent field must not clear server data.
    editor.buffer("totp", true, false);
    assert!(editor.patch().fields.is_empty());
    editor
        .buffer("username", false, false)
        .set(Zeroizing::new("updated-demo-user".into()));
    let patch = editor.patch();
    assert_eq!(patch.fields.len(), 1);
    assert!(patch.fields.contains_key("username"));
    assert_eq!(patch.expected_revision.as_deref(), Some("revision-1"));
}

#[test]
fn expiring_totp_is_replaced_without_waiting_for_the_user() {
    let mut app = Warden::default();
    app.session.authenticated = true;
    app.session.selected = app.session.items[0].id.clone();
    app.session.items[0].has_totp = true;
    app.session.totp.code = Some(TotpCode {
        code: "123456".into(),
        period: 30,
        expires_at: 300,
        valid_for: 12,
    });
    app.session.totp.code_received_at = Some(std::time::Duration::from_secs(4));

    app.apply(Event {
        ticket: 0,
        result: Ok(Reply::TotpExpired(300)),
    });

    assert!(app.session.totp.code.is_none() && app.session.totp.code_received_at.is_none());
    assert!(matches!(
        app.commands.last(),
        Some(HostCommand::Account { request, .. })
            if matches!(request.as_ref(), Request::Totp(id) if id == &app.session.selected)
    ));
}
#[test]
fn lock_erases_editor_buffers_and_stale_replies_cannot_reveal_values() {
    let mut app = Warden::default();
    app.login.email = "fixture@example.invalid".into();
    app.session.palette.modal_open = true;
    app.session.search.query = "confidential query".into();
    let export = app.session.transfer.export_password.clone();
    export.set(Zeroizing::new("synthetic-export".into()));
    app.session.revealed.reveal_card_number = true;
    app.session.revealed.shown_card_number = Some(Zeroizing::new("synthetic-card".into()));
    app.session.editor = Some(Editor::new());
    let editor = app.session.editor.as_mut().unwrap();
    let binding = editor.buffer("password", true, false);
    binding.set(Zeroizing::new("synthetic-editor-value".into()));
    app.pending = Some(7);
    app.busy = true;
    app.lock();
    assert!(binding.is_empty());
    assert!(export.is_empty());
    assert!(app.session.search.query.is_empty());
    assert!(!app.session.palette.modal_open);
    assert_eq!(app.login.email, "fixture@example.invalid");
    assert!(!app.session.revealed.reveal_card_number);
    assert!(app.session.revealed.shown_card_number.is_none());
    assert!(app.pending.is_none());
    assert!(!app.busy);
    assert!(app.session.items.is_empty());
    assert!(matches!(app.commands.as_slice(), [HostCommand::Disconnect]));
    app.apply(Event {
        ticket: 7,
        result: Ok(Reply::Revealed(Zeroizing::new(
            "synthetic-delayed-reply".into(),
        ))),
    });
    assert!(app.session.revealed.shown_password.is_none());
    assert!(!app.session.revealed.reveal);
}

#[test]
fn lock_discards_late_unlock_and_background_reauthentication() {
    let mut app = Warden::default();
    app.pending = Some(7);
    app.lock();

    let snapshot = VaultSnapshot {
        email: "synthetic@example.invalid".into(),
        items: Vec::new(),
        folders: Vec::new(),
        decrypt_failures: 0,
        offline: false,
        account_id: Some("synthetic-account".into()),
        cache_warning: None,
    };
    app.apply(Event {
        ticket: 7,
        result: Ok(Reply::Login(LoginOutcome::Authenticated {
            snapshot: snapshot.clone(),
        })),
    });
    app.apply(Event {
        ticket: 0,
        result: Ok(Reply::BackgroundLogin(LoginOutcome::Authenticated {
            snapshot,
        })),
    });
    app.apply(Event {
        ticket: 0,
        result: Ok(Reply::BackgroundLogin(LoginOutcome::TwoFactorRequired {
            providers: Vec::new(),
        })),
    });

    assert!(!app.session.authenticated);
    assert!(app.login.lock_screen);
    assert!(app.login.factors.is_empty());
    assert_eq!(app.notice, "Vault locked.");
}

#[test]
fn card_number_is_revealed_on_demand_and_cleared_when_selection_changes() {
    let mut app = Warden::default();
    app.session.authenticated = true;
    app.session.selected = "amex".into();
    app.request(Request::RevealCardNumber("amex".into()));
    let ticket = app.pending.unwrap();
    assert!(matches!(
        app.commands.last(),
        Some(HostCommand::Account { request, .. })
            if matches!(request.as_ref(), Request::RevealCardNumber(id) if id == "amex")
    ));

    app.apply(Event {
        ticket,
        result: Ok(Reply::CardNumberRevealed {
            id: "amex".into(),
            number: Zeroizing::new("3782 822463 10005".into()),
        }),
    });
    assert!(app.session.revealed.reveal_card_number);
    assert_eq!(
        app.session
            .revealed
            .shown_card_number
            .as_deref()
            .map(String::as_str),
        Some("3782 822463 10005")
    );

    app.select("github");
    assert!(!app.session.revealed.reveal_card_number);
    assert!(app.session.revealed.shown_card_number.is_none());
}
#[test]
fn generator_uses_each_requested_character_group_and_length() {
    for symbols in [true, false] {
        for length in [8, 24, 128] {
            let value = plicowarden::generator::generate(length, symbols).unwrap();
            assert_eq!(value.len(), length);
            assert!(value.bytes().any(|b| b.is_ascii_uppercase()));
            assert!(value.bytes().any(|b| b.is_ascii_lowercase()));
            assert!(value.bytes().any(|b| b.is_ascii_digit()));
            assert_eq!(value.bytes().any(|b| !b.is_ascii_alphanumeric()), symbols);
        }
    }
}
#[test]
fn appearance_is_the_only_persisted_projection_and_roundtrips() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("appearance.json");
    let value = plicowarden::appearance::Appearance {
        theme: plicowarden::appearance::ThemeMode::Dark,
        site_icons: false,
        language: plicowarden::i18n::Language::Chinese,
        global_shortcuts: true,
        ui_scale: 0.85,
        custom_titlebar: true,
    };
    value.save(&path).unwrap();
    let restored = plicowarden::appearance::Appearance::load(&path).unwrap();
    assert_eq!(restored.ui_scale, 0.85);
    assert!(!restored.site_icons);
    assert!(restored.global_shortcuts);
    assert_eq!(restored.language, plicowarden::i18n::Language::Chinese);
    assert!(restored.theme.is_dark(false));
    assert!(restored.custom_titlebar);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("password"));
    assert!(!text.contains("items"));
}

#[test]
fn generated_usernames_can_omit_the_numeric_suffix() {
    let mut options = plicowarden::generator::Options::default();
    let value = options.username().unwrap();
    let (_, digits) = value.rsplit_once('-').unwrap();
    assert_eq!(digits.len(), 4);
    assert!(digits.bytes().all(|b| b.is_ascii_digit()));
    options.username_number = false;
    options.username_capitalize = true;
    let value = options.username().unwrap();
    assert!(value.as_bytes()[0].is_ascii_uppercase());
    assert!(!value.bytes().any(|b| b.is_ascii_digit()));
}

#[test]
fn history_reply_is_scoped_to_selection_and_erased_on_filter_and_lock() {
    let mut app = Warden::default();
    app.pending = Some(42);
    app.session.revealed.history.ticket = Some(42);
    app.apply(Event {
        ticket: 42,
        result: Ok(Reply::PasswordHistory {
            id: "github".into(),
            entries: vec![(123, Zeroizing::new("synthetic-old-password".into()))],
        }),
    });
    assert!(app.session.revealed.history.visible);
    assert_eq!(app.session.revealed.history.entries.len(), 1);
    app.set_filter("Favorites");
    assert!(!app.session.revealed.history.visible);
    assert!(app.session.revealed.history.entries.is_empty());
    app.pending = Some(43);
    app.apply(Event {
        ticket: 43,
        result: Ok(Reply::PasswordHistory {
            id: "another-item".into(),
            entries: vec![(123, Zeroizing::new("synthetic-unrelated".into()))],
        }),
    });
    assert!(app.session.revealed.history.entries.is_empty());
    app.pending = Some(44);
    app.session.revealed.history.ticket = Some(44);
    app.set_filter("All Items");
    app.apply(Event {
        ticket: 44,
        result: Ok(Reply::PasswordHistory {
            id: "github".into(),
            entries: vec![(123, Zeroizing::new("synthetic-delayed-history".into()))],
        }),
    });
    assert!(
        !app.session.revealed.history.visible && app.session.revealed.history.entries.is_empty()
    );
    app.generator.mode = plicowarden::generator::Mode::Passphrase;
    app.generate();
    assert_eq!(app.session.generator.history.len(), 1);
    app.lock();
    assert!(
        app.session.generator.generated.is_empty()
            && app.session.generator.history.is_empty()
            && app.session.revealed.history.entries.is_empty()
    );
}

#[test]
fn verification_guards_and_back_navigation_drop_pending_secrets() {
    use plicowarden_sdk::service::{TwoFactorOption, TwoFactorProviderId};
    let mut app = Warden::default();
    app.open_login();
    app.login.password_step = true;
    app.login.email = "synthetic@example.invalid".into();
    app.login.factors = vec![TwoFactorOption {
        id: TwoFactorProviderId::Authenticator,
        label: "Authenticator",
        hint: None,
        supported: true,
    }];
    app.login.factor = "webauthn".into();
    app.login.otp.set(Zeroizing::new("123456".into()));
    app.submit_verification();
    assert!(!app.busy);
    app.login.factor = "authenticator".into();
    app.submit_verification();
    assert!(app.busy);
    assert!(app.login.otp.is_empty());
    let ticket = app.pending.unwrap();
    app.apply(Event {
        ticket,
        result: Err("Synthetic invalid verification code".into()),
    });
    assert!(app.login.focus);
    app.login.otp.set(Zeroizing::new("654321".into()));
    app.back_to_email();
    assert!(app.login.factors.is_empty());
    assert!(app.login.otp.is_empty());
    assert!(!app.login.password_step);
    assert_eq!(app.login.email, "synthetic@example.invalid");
    assert!(matches!(app.commands.last(), Some(HostCommand::Disconnect)));
}

#[test]
fn login_error_and_timeout_keep_secret_for_retry_but_explicit_lock_erases_it() {
    let mut app = Warden::default();
    app.open_login();
    app.login.password_step = true;
    app.login.email = "test@example.invalid".into();
    app.login
        .password
        .set(Zeroizing::new("synthetic-retry-password".into()));
    app.login();
    let ticket = app.pending.unwrap();
    app.apply(Event {
        ticket,
        result: Err("Synthetic timeout".into()),
    });
    assert!(!app.login.password.is_empty());
    app.apply(Event {
        ticket: 0,
        result: Ok(Reply::Locked),
    });
    assert!(app.login.password_step);
    app.login
        .password
        .with_value(|value| assert_eq!(value, "synthetic-retry-password"));
    app.login();
    assert!(app.busy);
    app.lock();
    assert!(app.login.password.is_empty());
}

fn remembered_account(server: &str) -> plicowarden_sdk::cache::SavedAccount {
    let config = plicowarden_sdk::service::LoginRequest {
        email: "same@example.invalid".into(),
        region: "self-hosted".into(),
        server_url: Some(server.into()),
        server_config: None,
    };
    plicowarden_sdk::cache::SavedAccount {
        id: plicowarden_sdk::cache::account_id(&config).unwrap(),
        config,
        cached_at: 123,
        biometric_unlock: false,
    }
}
#[test]
fn switching_accounts_clears_decrypted_state_and_restores_the_selected_server() {
    let first = remembered_account("https://one.example.invalid");
    let second = remembered_account("https://two.example.invalid");
    let mut app = Warden::default();
    app.saved_accounts = vec![first.clone(), second.clone()];
    app.session.authenticated = true;
    app.session.offline = true;
    app.session.active_account_id = Some(first.id);
    app.login
        .password
        .set(Zeroizing::new("synthetic-previous-account-password".into()));
    app.session.revealed.shown_password = Some(Zeroizing::new("synthetic-item-secret".into()));
    app.session.search.matches = Some(["private-result".into()].into_iter().collect());
    app.choose_account(&second);
    assert!(!app.session.authenticated);
    assert!(app.session.active_account_id.is_none());
    assert!(
        app.session.items.is_empty()
            && app.session.details.is_none()
            && app.session.revealed.shown_password.is_none()
    );
    assert!(app.session.search.matches.is_none());
    assert!(app.login.password.is_empty());
    assert_eq!(app.login.server, "https://two.example.invalid");
    assert!(app.has_cached_account() && app.login.password_step);
    assert_eq!(app.saved_accounts.len(), 2);
    app.add_account();
    assert!(app.login.email.is_empty() && app.login.adding_account && !app.login.password_step);
}
#[test]
fn stale_search_and_foreign_account_background_sync_cannot_replace_active_state() {
    use plicowarden_sdk::service::VaultSnapshot;
    let mut app = Warden::default();
    app.session.authenticated = true;
    app.session.account_email = "same@example.invalid".into();
    app.session.active_account_id = Some("account-one".into());
    let id = app.session.items[0].id.clone();
    app.session.search.query = "notes-only-marker".into();
    app.update_local_search();
    let search_ticket = app.session.search.ticket.unwrap();
    app.select("alarm");
    let detail_ticket = app.pending;
    app.apply(Event {
        ticket: search_ticket,
        result: Ok(Reply::SearchResults {
            query: "notes-only-marker".into(),
            ids: vec![id.clone()],
        }),
    });
    assert_eq!(app.pending, detail_ticket);
    assert!(!app.busy);
    assert_eq!(
        app.visible()
            .iter()
            .map(|item| &item.id)
            .collect::<Vec<_>>(),
        vec![&id]
    );
    app.apply(Event {
        ticket: 0,
        result: Ok(Reply::BackgroundSnapshot(VaultSnapshot {
            email: app.session.account_email.clone(),
            items: Vec::new(),
            folders: Vec::new(),
            decrypt_failures: 0,
            offline: false,
            account_id: Some("account-two".into()),
            cache_warning: None,
        })),
    });
    assert!(!app.session.items.is_empty());
    app.apply(Event {
        ticket: 0,
        result: Ok(Reply::BackgroundSyncFailed(
            "synthetic transport timeout".into(),
        )),
    });
    assert!(app.session.authenticated);
    assert_eq!(app.pending, detail_ticket);
    assert!(app.error.is_empty());
    assert!(app.notifications.entries.iter().any(|notification| {
        notification.kind == plicowarden::model::NotificationKind::Error
            && notification.detail.contains("synthetic transport timeout")
    }));

    app.lock();
    assert!(app.session.search.matches.is_none() && app.session.search.ticket.is_none());
}

#[test]
fn type_sort_groups_vault_kinds_in_sidebar_order() {
    let mut app = Warden::default();
    app.sort_by_type = true;
    let rank = |kind: &str| match kind {
        "login" => 0,
        "card" => 1,
        "identity" => 2,
        "note" => 3,
        "ssh-key" => 4,
        _ => 5,
    };
    let kinds: Vec<_> = app.visible().iter().map(|item| item.kind.clone()).collect();
    assert!(kinds.len() > 1);
    assert!(
        kinds
            .windows(2)
            .all(|pair| rank(&pair[0]) <= rank(&pair[1]))
    );
    assert!(kinds.iter().any(|kind| kind == "card"));
    assert!(kinds.iter().any(|kind| kind == "ssh-key"));
    app.sort_by_type = false;
    assert!(
        app.visible()
            .windows(2)
            .all(|pair| { pair[0].name.to_lowercase() <= pair[1].name.to_lowercase() })
    );
}

#[test]
fn online_snapshots_record_the_last_sync_time() {
    let snapshot = |offline| VaultSnapshot {
        email: "sync@example.invalid".into(),
        items: Vec::new(),
        folders: Vec::new(),
        decrypt_failures: 0,
        offline,
        account_id: Some("account".into()),
        cache_warning: None,
    };
    let mut app = Warden::default();
    app.snapshot(snapshot(true));
    assert!(app.session.last_sync_at.is_none());
    app.snapshot(snapshot(false));
    assert!(app.session.last_sync_at.is_some());
    app.lock();
    assert!(app.session.last_sync_at.is_none());
}

#[test]
fn unauthorized_background_sync_returns_to_sign_in() {
    let mut app = Warden::default();
    app.session.authenticated = true;
    app.session.account_email = "user@example.invalid".into();
    app.login.email = "user@example.invalid".into();
    app.apply(Event {
        ticket: 0,
        result: Ok(Reply::BackgroundSyncFailed(
            "Background sync failed: error in response: status code 401 Unauthorized".into(),
        )),
    });
    assert!(app.session.authenticated);
    assert!(app.notice.contains("Session expired"));
    assert!(app.error.is_empty());
    assert_eq!(app.notifications.unread(), 1);
    assert!(app.notifications.entries.iter().any(|notification| {
        notification.kind == plicowarden::model::NotificationKind::SessionExpired
    }));
    app.expire_session();
    assert!(!app.session.authenticated);
    assert!(app.router.show(Page::Login));
    assert!(!app.login.password_step);
    assert_eq!(app.login.email, "user@example.invalid");
    assert!(app.notice.contains("Session expired"));
}

#[test]
fn login_returns_to_the_page_that_opened_it() {
    let mut app = Warden::default();
    app.open_generator();
    app.open_login();
    assert!(app.router.show(Page::Login));
    app.close_login();
    assert!(app.router.show(Page::Generator));
    app.set_filter("Favorites");
    assert!(app.router.show(Page::Vault));
    assert_eq!(app.session.filter, "Favorites");
}

#[test]
fn notifications_stay_unread_until_the_panel_opens() {
    let mut app = Warden::default();
    app.notifications.push(
        plicowarden::model::NotificationKind::Error,
        "Error",
        "Background sync failed",
        None,
    );
    app.notifications.push(
        plicowarden::model::NotificationKind::LoginRequest,
        "Device signing request",
        "Studio workstation",
        None,
    );
    assert_eq!(app.notifications.unread(), 2);
    app.notifications.toggle();
    assert!(app.notifications.open);
    assert_eq!(app.notifications.unread(), 1);
    app.notifications.clear_read();
    assert_eq!(app.notifications.entries.len(), 1);
    assert_eq!(
        app.notifications
            .entries
            .front()
            .map(|notification| notification.kind),
        Some(plicowarden::model::NotificationKind::LoginRequest)
    );
    app.notifications.toggle();
    assert!(!app.notifications.open);
}

#[test]
fn totp_page_tracks_concurrent_codes_refreshes_on_expiry_and_clears_on_lock() {
    let mut app = Warden::default();
    app.session.authenticated = true;
    // Add extra TOTP items so the batch exceeds the 8-slot worker channel capacity.
    for extra in 0..10 {
        let mut item = app.session.items[0].clone();
        item.id = format!("extra-totp-{extra}");
        item.name = format!("Extra TOTP {extra}");
        item.has_totp = true;
        item.deleted = false;
        item.archived = false;
        app.session.items.push(item);
    }
    app.open_totp();
    assert!(app.router.show(Page::Totp));
    let expected_ids: Vec<String> = app
        .session
        .items
        .iter()
        .filter(|item| item.has_totp && !item.deleted && !item.archived)
        .map(|item| item.id.clone())
        .collect();
    assert!(expected_ids.len() > 10);
    let batch_ticket = app.session.totp.batch_ticket.expect("batch TOTP ticket");
    // Only a single batched command is sent instead of overflowing the worker channel.
    assert_eq!(app.commands.len(), 1);

    let batch: Vec<(String, TotpCode)> = expected_ids
        .iter()
        .enumerate()
        .map(|(idx, id)| {
            (
                id.clone(),
                TotpCode {
                    code: format!("{:06}", 100_000 + idx),
                    period: 30,
                    valid_for: 18,
                    expires_at: 999,
                },
            )
        })
        .collect();
    app.apply(Event {
        ticket: batch_ticket,
        result: Ok(Reply::TotpBatch(batch)),
    });
    assert!(app.session.totp.batch_ticket.is_none());
    assert_eq!(app.session.totp.codes.len(), expected_ids.len());

    // Expiring codes are dropped and immediately re-requested as a batch while on Page::Totp.
    app.apply(Event {
        ticket: 0,
        result: Ok(Reply::TotpExpired(999)),
    });
    assert!(app.session.totp.codes.is_empty());
    assert!(app.session.totp.batch_ticket.is_some());

    // Locking the vault wipes all TOTP codes, pending tickets, and filter text.
    app.session.totp.query = "github".into();
    app.lock();
    assert!(app.session.totp.codes.is_empty());
    assert!(app.session.totp.tickets.is_empty());
    assert!(app.session.totp.batch_ticket.is_none());
    assert!(app.session.totp.query.is_empty());
}

#[test]
fn background_sync_waits_for_editor_and_invalidates_revealed_fields() {
    let mut app = Warden::default();
    app.session.authenticated = true;
    app.session.editor = Some(Editor::new());
    app.session.revealed.reveal = true;
    app.session.revealed.shown_password = Some(Zeroizing::new("synthetic".into()));
    app.apply(Event {
        ticket: 0,
        result: Ok(Reply::BackgroundSnapshot(VaultSnapshot {
            email: app.session.account_email.clone(),
            account_id: app.session.active_account_id.clone(),
            items: Vec::new(),
            folders: Vec::new(),
            decrypt_failures: 0,
            offline: false,
            cache_warning: None,
        })),
    });
    app.apply_deferred_snapshot();
    assert!(app.session.editor.is_some() && app.session.deferred_snapshot.is_some());
    assert!(!app.session.items.is_empty());
    app.session.editor = None;
    app.apply_deferred_snapshot();
    assert!(app.session.items.is_empty() && app.session.deferred_snapshot.is_none());
    assert!(!app.session.revealed.reveal && app.session.revealed.shown_password.is_none());
}
