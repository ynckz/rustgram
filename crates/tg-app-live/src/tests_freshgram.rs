//! freshGram ghost-mode privacy checks: local state keeps updating while network side effects
//! (read receipts, typing, read metrics, presence) stay silent.

use std::sync::Arc;

use tg_app_core::core_types::read_metrics::FinalizedReadMetric;
use tg_app_core::history::backend::{HistoryBackend, TypingAction};
use tg_app_core::stand_in::types::{MsgId, PeerId};
use tg_core::{FreshGramSettings, GhostModeSettings};
use tg_data::{PeerId as DataPeerId, UserId as DataUserId};
use tg_tl::types as tl_types;
use tg_tl::{Identifiable, Serializable, enums as tl_enums, functions as tl_fns};

use super::tests_reply_targets::{PEER_ID, build_live, tl_message, tl_user_peer};
use crate::LiveSession;

fn peer() -> PeerId {
    PeerId(DataPeerId::from_user(DataUserId(PEER_ID as u64)).0)
}

fn group() -> PeerId {
    PeerId(DataPeerId::from_channel(tg_data::ChannelId(700)).0)
}

fn ghost_settings() -> FreshGramSettings {
    let mut settings = FreshGramSettings::default();
    settings.ghost = GhostModeSettings {
        enabled: true,
        send_read_messages: false,
        send_read_stories: false,
        send_online_packets: false,
        send_typing: false,
        send_upload_progress: false,
        send_offline_after_online: false,
        mark_read_after_action: true,
        use_scheduled_messages: false,
    };
    settings
}

fn open_chat() -> (super::tests_reply_targets::FakeRpcClient, LiveSession) {
    let (rpc, live) = build_live(
        DataPeerId(peer().0),
        vec![tl_message(
            10,
            tl_user_peer(PEER_ID),
            PEER_ID,
            "hello",
            None,
        )],
    );
    let _ = live.load_slice_around(peer(), MsgId::SHOW_AT_END, 50, 0);
    (rpc, live)
}

#[test]
fn ghost_mode_keeps_local_read_state_without_sending_read_receipts() {
    let (rpc, mut live) = open_chat();
    rpc.set_handler(|ctor, _| {
        if ctor == tl_fns::messages::ReadHistory::CONSTRUCTOR_ID {
            return Some(
                tl_enums::messages::AffectedMessages::AffectedMessages(
                    tl_types::messages::AffectedMessages {
                        pts: 2,
                        pts_count: 1,
                    },
                )
                .to_bytes(),
            );
        }
        None
    });
    live.set_freshgram_settings_live(ghost_settings());

    let data_peer = DataPeerId(peer().0);
    let runtime = Arc::clone(live.runtime());
    let tokio = runtime.tokio_handle();
    tokio.block_on(async {
        let session = Arc::clone(runtime.session());
        let mut s = session.write().await;
        s.set_history_unread_count(data_peer, 2);
    });

    live.mark_history_read(peer(), MsgId(10));
    live.send_typing(group(), TypingAction::Typing);
    live.send_typing(group(), TypingAction::UploadingMedia);
    live.report_read_metrics(
        peer(),
        vec![FinalizedReadMetric {
            msg_id: MsgId(10),
            view_id: 7,
            time_in_view_ms: 500,
            active_time_in_view_ms: 400,
            height_to_viewport_ratio_permille: 500,
            seen_range_ratio_permille: 1000,
        }],
    );
    assert_eq!(live.flush_read_metrics(true), 0);
    assert!(live.flush_background_rpcs(std::time::Duration::from_secs(2)));

    assert_eq!(
        rpc.calls::<tl_fns::messages::ReadHistory>().len(),
        0,
        "read receipt must not go out in ghost mode"
    );
    assert_eq!(
        rpc.calls::<tl_fns::messages::SetTyping>().len(),
        0,
        "typing/upload progress must not go out in ghost mode"
    );
    assert_eq!(
        rpc.calls::<tl_fns::messages::ReportReadMetrics>().len(),
        0,
        "read metrics must not go out in ghost mode"
    );

    let unread_after = tokio.block_on(async {
        let session = runtime.session();
        let s = session.read().await;
        s.history(data_peer).and_then(|h| h.unread_count)
    });
    assert_eq!(unread_after, Some(0), "local unread state still updated");
    assert!(runtime.presence_suppressed());
}

#[test]
fn enabling_presence_packets_clears_runtime_suppression() {
    let (_rpc, live) = open_chat();
    let mut settings = ghost_settings();
    live.set_freshgram_settings_live(settings.clone());
    assert!(live.runtime().presence_suppressed());

    settings.ghost.send_online_packets = true;
    live.set_freshgram_settings_live(settings);
    assert!(!live.runtime().presence_suppressed());

    let outcome = live
        .runtime()
        .tokio_handle()
        .block_on(live.runtime().update_presence(true, 0))
        .expect("presence update");
    assert!(outcome.sent || !outcome.online);
}
