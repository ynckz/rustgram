//! freshGram-specific settings persisted in a reserved `_prefs` entry.
//!
//! Reference: `Snowy-Fluffy/freshGram` (`Telegram/SourceFiles/ayu/ayu_settings.h`,
//! `GhostModeAccountSettings`, `MessageShotSettings`, streamer-mode settings).
//!
//! These options live outside tdesktop's `Core::Settings` wire layout so a `tdata` written by
//! Rustgram still round-trips through upstream Telegram Desktop; the whole block is stored in a
//! single reserved preference (`__tgfork_freshgram`) and removed from the public `prefs` map.

use tg_storage::qdatastream::{QDataStreamReader, QDataStreamWriter};

/// Serialized layout version of [`FreshGramSettings`].
const FRESHGRAM_SETTINGS_VERSION: u32 = 1;

/// Ghost-mode master switch and per-action overrides (`GhostModeAccountSettings`).
///
/// When [`Self::ghost_mode`] is `false` every `send_*` helper reports `true` (normal Telegram
/// behavior). When it is `true`, the individual switches decide which packets still go out while
/// local state keeps updating.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GhostModeSettings {
    /// Global ghost-mode toggle.
    pub enabled: bool,
    /// Send `messages.readHistory` / `channels.readHistory` when a chat is read.
    pub send_read_messages: bool,
    /// Send `stories.readStories` when a story is viewed.
    pub send_read_stories: bool,
    /// Send `account.updateStatus` online/offline presence.
    pub send_online_packets: bool,
    /// Send `messages.setTyping` typing/upload progress actions.
    pub send_typing: bool,
    /// Report upload progress packets while uploading media.
    pub send_upload_progress: bool,
    /// Send the trailing offline packet after an online one.
    pub send_offline_after_online: bool,
    /// Mark messages as read after replying/reacting while ghost mode is on.
    pub mark_read_after_action: bool,
    /// Use scheduled messages instead of instant ones while ghost mode is on.
    pub use_scheduled_messages: bool,
}

impl Default for GhostModeSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            // Ghost mode is privacy-first: enabling it stops read receipts, online presence and
            // typing by default, while upload progress stays untouched (freshGram default).
            send_read_messages: false,
            send_read_stories: false,
            send_online_packets: false,
            send_typing: false,
            send_upload_progress: true,
            send_offline_after_online: false,
            mark_read_after_action: true,
            use_scheduled_messages: false,
        }
    }
}

impl GhostModeSettings {
    /// Whether read receipts should be sent to the server.
    #[must_use]
    pub const fn sends_read_messages(&self) -> bool {
        !self.enabled || self.send_read_messages
    }

    /// Whether story read receipts should be sent to the server.
    #[must_use]
    pub const fn sends_read_stories(&self) -> bool {
        !self.enabled || self.send_read_stories
    }

    /// Whether online/offline presence packets should be sent to the server.
    #[must_use]
    pub const fn sends_online_packets(&self) -> bool {
        !self.enabled || self.send_online_packets
    }

    /// Whether typing actions (and other `messages.setTyping` progress) should be sent.
    #[must_use]
    pub const fn sends_typing(&self) -> bool {
        !self.enabled || self.send_typing
    }

    /// Whether upload progress actions should be sent.
    #[must_use]
    pub const fn sends_upload_progress(&self) -> bool {
        !self.enabled || self.send_upload_progress
    }

    /// Whether a trailing offline packet may be sent after an online one.
    #[must_use]
    pub const fn sends_offline_after_online(&self) -> bool {
        !self.enabled || self.send_offline_after_online
    }
}

/// Streamer-mode switches (`ayu/features/streamer_mode`): hide identifying details while
/// streaming or sharing the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamerSettings {
    /// Global streamer-mode toggle.
    pub enabled: bool,
    /// Replace peer/user photos with an empty userpic.
    pub hide_photos: bool,
    /// Replace names and message author names with a placeholder.
    pub hide_names: bool,
    /// Hide `@usernames`.
    pub hide_usernames: bool,
    /// Hide phone numbers.
    pub hide_phones: bool,
    /// Hide numeric peer IDs.
    pub hide_ids: bool,
    /// Ask Windows to exclude the window from capture (`SetWindowDisplayAffinity`).
    pub hide_from_capture: bool,
}

impl Default for StreamerSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            hide_photos: true,
            hide_names: true,
            hide_usernames: true,
            hide_phones: true,
            hide_ids: true,
            hide_from_capture: true,
        }
    }
}

impl StreamerSettings {
    /// Whether photos should be replaced by placeholders right now.
    #[must_use]
    pub const fn hides_photos(&self) -> bool {
        self.enabled && self.hide_photos
    }

    /// Whether names should be replaced by placeholders right now.
    #[must_use]
    pub const fn hides_names(&self) -> bool {
        self.enabled && self.hide_names
    }

    /// Whether usernames should be hidden right now.
    #[must_use]
    pub const fn hides_usernames(&self) -> bool {
        self.enabled && self.hide_usernames
    }

    /// Whether phone numbers should be hidden right now.
    #[must_use]
    pub const fn hides_phones(&self) -> bool {
        self.enabled && self.hide_phones
    }

    /// Whether numeric peer IDs should be hidden right now.
    #[must_use]
    pub const fn hides_ids(&self) -> bool {
        self.enabled && self.hide_ids
    }
}

/// Metadata sanitation applied to outgoing media (`ayu/utils/strip_metadata`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MetadataSettings {
    /// Strip EXIF/GPS and other container metadata before uploading.
    pub strip_metadata: bool,
    /// Replace the original file name with a random one before uploading.
    pub randomize_filenames: bool,
}

impl Default for MetadataSettings {
    fn default() -> Self {
        Self {
            strip_metadata: false,
            randomize_filenames: false,
        }
    }
}

/// All freshGram-specific settings for one account workspace.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FreshGramSettings {
    /// Ghost-mode switches.
    pub ghost: GhostModeSettings,
    /// Streamer-mode switches.
    pub streamer: StreamerSettings,
    /// Outgoing-media metadata switches.
    pub metadata: MetadataSettings,
    /// Wipe local app data after this many failed passcode attempts (`0` = disabled).
    pub wipe_after_failed_attempts: u32,
    /// Locally pinned chat peer IDs without the server pin limit.
    pub local_pins: Vec<i64>,
}

impl FreshGramSettings {
    /// Returns `true` when no option differs from defaults.
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Serializes this block for the reserved `_prefs` entry.
    #[must_use]
    pub fn serialize(&self) -> Vec<u8> {
        let mut w = QDataStreamWriter::new();
        w.write_u32(FRESHGRAM_SETTINGS_VERSION);
        w.write_u32(self.ghost_flags());
        w.write_u32(self.streamer_flags());
        w.write_u32(self.metadata_flags());
        w.write_u32(self.wipe_after_failed_attempts);
        w.write_u32(self.local_pins.len().min(u32::MAX as usize) as u32);
        for &peer_id in &self.local_pins {
            w.write_i64(peer_id);
        }
        w.into_bytes()
    }

    /// Deserializes a reserved `_prefs` entry. Returns `None` for malformed or unsupported data.
    #[must_use]
    pub fn deserialize(bytes: &[u8]) -> Option<Self> {
        let mut r = QDataStreamReader::new(bytes);
        let version = r.read_u32().ok()?;
        if version != FRESHGRAM_SETTINGS_VERSION {
            return None;
        }
        let ghost_flags = r.read_u32().ok()?;
        let streamer_flags = r.read_u32().ok()?;
        let metadata_flags = r.read_u32().ok()?;
        let wipe_after_failed_attempts = r.read_u32().ok()?;
        let pin_count = r.read_u32().ok()?.min(1_000_000);
        let mut local_pins = Vec::with_capacity(pin_count as usize);
        for _ in 0..pin_count {
            local_pins.push(r.read_i64().ok()?);
        }
        Some(Self {
            ghost: GhostModeSettings::from_flags(ghost_flags),
            streamer: StreamerSettings::from_flags(streamer_flags),
            metadata: MetadataSettings::from_flags(metadata_flags),
            wipe_after_failed_attempts,
            local_pins,
        })
    }

    fn ghost_flags(&self) -> u32 {
        let g = &self.ghost;
        u32::from(g.enabled)
            | (u32::from(g.send_read_messages) << 1)
            | (u32::from(g.send_read_stories) << 2)
            | (u32::from(g.send_online_packets) << 3)
            | (u32::from(g.send_typing) << 4)
            | (u32::from(g.send_upload_progress) << 5)
            | (u32::from(g.send_offline_after_online) << 6)
            | (u32::from(g.mark_read_after_action) << 7)
            | (u32::from(g.use_scheduled_messages) << 8)
    }

    fn streamer_flags(&self) -> u32 {
        let s = &self.streamer;
        u32::from(s.enabled)
            | (u32::from(s.hide_photos) << 1)
            | (u32::from(s.hide_names) << 2)
            | (u32::from(s.hide_usernames) << 3)
            | (u32::from(s.hide_phones) << 4)
            | (u32::from(s.hide_ids) << 5)
            | (u32::from(s.hide_from_capture) << 6)
    }

    fn metadata_flags(&self) -> u32 {
        u32::from(self.metadata.strip_metadata)
            | (u32::from(self.metadata.randomize_filenames) << 1)
    }
}

impl GhostModeSettings {
    fn from_flags(flags: u32) -> Self {
        Self {
            enabled: flags & 1 != 0,
            send_read_messages: flags & (1 << 1) != 0,
            send_read_stories: flags & (1 << 2) != 0,
            send_online_packets: flags & (1 << 3) != 0,
            send_typing: flags & (1 << 4) != 0,
            send_upload_progress: flags & (1 << 5) != 0,
            send_offline_after_online: flags & (1 << 6) != 0,
            mark_read_after_action: flags & (1 << 7) != 0,
            use_scheduled_messages: flags & (1 << 8) != 0,
        }
    }
}

impl StreamerSettings {
    fn from_flags(flags: u32) -> Self {
        Self {
            enabled: flags & 1 != 0,
            hide_photos: flags & (1 << 1) != 0,
            hide_names: flags & (1 << 2) != 0,
            hide_usernames: flags & (1 << 3) != 0,
            hide_phones: flags & (1 << 4) != 0,
            hide_ids: flags & (1 << 5) != 0,
            hide_from_capture: flags & (1 << 6) != 0,
        }
    }
}

impl MetadataSettings {
    fn from_flags(flags: u32) -> Self {
        Self {
            strip_metadata: flags & 1 != 0,
            randomize_filenames: flags & (1 << 1) != 0,
        }
    }
}

/// Placeholder shown instead of a hidden peer/user name in streamer mode.
pub const STREAMER_NAME_PLACEHOLDER: &str = "Hidden User";
/// Placeholder shown instead of a hidden username in streamer mode.
pub const STREAMER_USERNAME_PLACEHOLDER: &str = "@hidden";
/// Placeholder shown instead of a hidden phone number in streamer mode.
pub const STREAMER_PHONE_PLACEHOLDER: &str = "Hidden";
/// Placeholder shown instead of a hidden numeric ID in streamer mode.
pub const STREAMER_ID_PLACEHOLDER: &str = "Hidden";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_do_not_suppress_normal_traffic() {
        let s = FreshGramSettings::default();
        assert!(!s.ghost.enabled);
        assert!(s.ghost.sends_read_messages());
        assert!(s.ghost.sends_read_stories());
        assert!(s.ghost.sends_online_packets());
        assert!(s.ghost.sends_typing());
        assert!(s.ghost.sends_upload_progress());
        assert!(!s.streamer.hides_names());
        assert!(s.is_default());
    }

    #[test]
    fn ghost_mode_suppresses_by_default_and_allows_overrides() {
        let mut g = GhostModeSettings {
            enabled: true,
            ..GhostModeSettings::default()
        };
        assert!(!g.sends_read_messages());
        assert!(!g.sends_online_packets());
        assert!(!g.sends_typing());
        assert!(g.sends_upload_progress());
        g.send_read_messages = true;
        g.send_typing = true;
        assert!(g.sends_read_messages());
        assert!(g.sends_typing());
        assert!(!g.sends_online_packets());
    }

    #[test]
    fn serialization_round_trips_all_fields() {
        let mut s = FreshGramSettings::default();
        s.ghost.enabled = true;
        s.ghost.send_read_messages = true;
        s.ghost.send_read_stories = true;
        s.ghost.send_online_packets = true;
        s.ghost.send_typing = true;
        s.ghost.send_offline_after_online = true;
        s.ghost.mark_read_after_action = false;
        s.ghost.use_scheduled_messages = true;
        s.streamer.enabled = true;
        s.streamer.hide_photos = false;
        s.streamer.hide_ids = false;
        s.metadata.strip_metadata = true;
        s.metadata.randomize_filenames = true;
        s.wipe_after_failed_attempts = 10;
        s.local_pins = vec![-1001234567890, 42, 777];
        let bytes = s.serialize();
        let decoded = FreshGramSettings::deserialize(&bytes).expect("decode");
        assert_eq!(decoded, s);
    }

    #[test]
    fn malformed_or_unknown_payload_is_ignored() {
        assert_eq!(FreshGramSettings::deserialize(&[]), None);
        assert_eq!(FreshGramSettings::deserialize(&[0, 0, 0, 99]), None);
        let mut bytes = FreshGramSettings::default().serialize();
        bytes.truncate(8);
        assert_eq!(FreshGramSettings::deserialize(&bytes), None);
    }

    #[test]
    fn streamer_helpers_require_master_toggle() {
        let mut s = StreamerSettings::default();
        assert!(!s.hides_photos());
        assert!(!s.hides_names());
        s.enabled = true;
        assert!(s.hides_photos());
        assert!(s.hides_names());
        s.hide_names = false;
        assert!(s.hides_photos());
        assert!(!s.hides_names());
    }
}
