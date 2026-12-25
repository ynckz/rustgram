//! freshGram-specific Settings section: ghost mode, streamer mode, outgoing-media metadata
//! sanitization, and local passcode wipe protection.
//!
//! Feature reference: `Snowy-Fluffy/freshGram` (`Telegram/SourceFiles/ayu/ayusettings.h`,
//! `ayu/ui/settings/settings_*.cpp`). All toggles persist inside
//! [`tg_core::CoreSettings::freshgram`] (reserved `__tgfork_freshgram` preference).

use egui::{Align2, CornerRadius, CursorIcon, FontId, Pos2, Rect, Sense, Ui, Vec2};
use tg_core::CoreSettings;
use tg_ui::fonts::{family_regular, family_semibold};
use tg_ui::stand_in::{Colors, ToggleStyle};
use tg_ui::tg_style::st;
use tg_ui::widgets::checkbox::{Toggle, paint_toggle_view};

use super::widgets::{settings_divider, settings_row_pad_x, subsection_title};

/// Maximum selectable number of failed passcode attempts before local data is wiped.
pub const MAX_WIPE_AFTER_FAILED_ATTEMPTS: u32 = 20;

/// UI state for the freshGram Settings section.
#[derive(Debug, Clone, Default)]
pub struct FreshGramSettingsState {
    /// Set when the last rendered frame changed a setting (used by tests / host sync).
    pub last_changed: bool,
}

impl FreshGramSettingsState {
    /// Returns whether the previous [`render_freshgram_section`] call changed a setting.
    #[must_use]
    pub const fn take_changed(&mut self) -> bool {
        std::mem::replace(&mut self.last_changed, false)
    }
}

/// Renders the freshGram Settings section and persists toggles into `core.freshgram`.
///
/// Returns an optional toast message when the section performs a non-toggle action.
pub fn render_freshgram_section(
    ui: &mut Ui,
    state: &mut FreshGramSettingsState,
    core: &mut CoreSettings,
    colors: &dyn Colors,
) -> Option<String> {
    let pad_x = settings_row_pad_x();
    let mut changed = false;

    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.add_space(pad_x);
        let max_w = (ui.available_width() - pad_x).max(200.0);
        ui.vertical(|ui| {
            ui.set_max_width(max_w);
            ui.label(
                egui::RichText::new(
                    "freshGram extras. Ghost mode hides your activity while local state keeps updating; \
                     streamer mode masks identifying details; media privacy cleans files before upload.",
                )
                .font(FontId::new(12.5, family_regular()))
                .color(colors.color("windowSubTextFg")),
            );
        });
    });

    subsection_title(ui, "Ghost Mode", colors);
    changed |= render_toggle_row(
        ui,
        "Ghost mode",
        "Hide read receipts, typing actions and online presence. Messages are still marked as read locally.",
        &mut core.freshgram.ghost.enabled,
        false,
        colors,
    );
    let ghost_on = core.freshgram.ghost.enabled;
    let ghost = &mut core.freshgram.ghost;
    changed |= render_toggle_row(
        ui,
        "Send read receipts for messages",
        "Still report read messages while ghost mode is active.",
        &mut ghost.send_read_messages,
        !ghost_on,
        colors,
    );
    changed |= render_toggle_row(
        ui,
        "Send read receipts for stories",
        "Still report viewed stories while ghost mode is active.",
        &mut ghost.send_read_stories,
        !ghost_on,
        colors,
    );
    changed |= render_toggle_row(
        ui,
        "Send online and offline presence",
        "Still send account.updateStatus packets while ghost mode is active.",
        &mut ghost.send_online_packets,
        !ghost_on,
        colors,
    );
    changed |= render_toggle_row(
        ui,
        "Send typing actions",
        "Still send messages.setTyping typing actions while ghost mode is active.",
        &mut ghost.send_typing,
        !ghost_on,
        colors,
    );
    changed |= render_toggle_row(
        ui,
        "Send upload progress",
        "Allow upload progress actions (media upload status) while ghost mode is active.",
        &mut ghost.send_upload_progress,
        !ghost_on,
        colors,
    );
    changed |= render_toggle_row(
        ui,
        "Send offline packet after online",
        "Allow the trailing offline status packet after an online one.",
        &mut ghost.send_offline_after_online,
        !ghost_on,
        colors,
    );
    changed |= render_toggle_row(
        ui,
        "Mark read after action",
        "Mark chats as read after replying or reacting while ghost mode is active.",
        &mut ghost.mark_read_after_action,
        !ghost_on,
        colors,
    );
    changed |= render_toggle_row(
        ui,
        "Use scheduled messages",
        "Send messages as scheduled while ghost mode is active.",
        &mut ghost.use_scheduled_messages,
        !ghost_on,
        colors,
    );
    settings_divider(ui, None, colors);

    subsection_title(ui, "Streamer Mode", colors);
    changed |= render_toggle_row(
        ui,
        "Streamer mode",
        "Hide personal details on screen while streaming or sharing the app window.",
        &mut core.freshgram.streamer.enabled,
        false,
        colors,
    );
    let streamer_on = core.freshgram.streamer.enabled;
    let streamer = &mut core.freshgram.streamer;
    changed |= render_toggle_row(
        ui,
        "Hide profile photos",
        "Replace user and chat photos with placeholders.",
        &mut streamer.hide_photos,
        !streamer_on,
        colors,
    );
    changed |= render_toggle_row(
        ui,
        "Hide names",
        "Replace display names with a placeholder.",
        &mut streamer.hide_names,
        !streamer_on,
        colors,
    );
    changed |= render_toggle_row(
        ui,
        "Hide usernames",
        "Mask @usernames in titles and descriptions.",
        &mut streamer.hide_usernames,
        !streamer_on,
        colors,
    );
    changed |= render_toggle_row(
        ui,
        "Hide phone numbers",
        "Mask phone numbers in profiles and settings.",
        &mut streamer.hide_phones,
        !streamer_on,
        colors,
    );
    changed |= render_toggle_row(
        ui,
        "Hide numeric IDs",
        "Mask numeric user, chat and channel identifiers.",
        &mut streamer.hide_ids,
        !streamer_on,
        colors,
    );
    changed |= render_toggle_row(
        ui,
        "Exclude window from capture",
        "On Windows, ask the compositor to hide the Rustgram window from screen capture.",
        &mut streamer.hide_from_capture,
        !streamer_on,
        colors,
    );
    settings_divider(ui, None, colors);

    subsection_title(ui, "Media Privacy", colors);
    let metadata = &mut core.freshgram.metadata;
    changed |= render_toggle_row(
        ui,
        "Strip metadata before upload",
        "Remove EXIF, GPS and other container metadata from outgoing photos, videos and files.",
        &mut metadata.strip_metadata,
        false,
        colors,
    );
    changed |= render_toggle_row(
        ui,
        "Randomize file names before upload",
        "Replace the original file name with a random identifier when sending documents.",
        &mut metadata.randomize_filenames,
        false,
        colors,
    );
    settings_divider(ui, None, colors);

    subsection_title(ui, "Local Protection", colors);
    changed |= render_wipe_attempts_row(ui, &mut core.freshgram.wipe_after_failed_attempts, colors);
    settings_divider(ui, None, colors);

    ui.add_space(12.0);
    state.last_changed |= changed;
    None
}

/// Renders one toggle row with title/subtitle and a right-aligned material toggle.
/// Returns `true` when the value was flipped.
fn render_toggle_row(
    ui: &mut Ui,
    title: &str,
    subtitle: &str,
    value: &mut bool,
    dimmed: bool,
    colors: &dyn Colors,
) -> bool {
    let pad_left = st::settings_experimental_title_padding
        .left
        .scaled()
        .max(18) as f32;
    let pad_right = st::settings_experimental_title_padding
        .right
        .scaled()
        .max(64) as f32;
    let avail_w = ui.available_width().max(200.0);
    let text_w = (avail_w - pad_left - pad_right).max(100.0);

    let title_font = FontId::new(14.0, family_semibold());
    let about_font = FontId::new(12.5, family_regular());
    let title_color = if dimmed {
        colors.color("windowSubTextFg")
    } else {
        colors.color("windowBoldFg")
    };
    let about_color = colors.color("windowSubTextFg");

    let title_galley = ui
        .painter()
        .layout(title.to_owned(), title_font, title_color, text_w);
    let about_galley = ui
        .painter()
        .layout(subtitle.to_owned(), about_font, about_color, text_w);
    let title_h = title_galley.size().y;
    let row_h = (9.0 + title_h + 3.0 + about_galley.size().y + 9.0).max(52.0);

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(avail_w, row_h), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *value, title));
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, colors.color("windowBgOver"));
    }

    let title_pos = Pos2::new(rect.left() + pad_left, rect.top() + 9.0);
    let about_pos = Pos2::new(rect.left() + pad_left, title_pos.y + title_h + 3.0);
    ui.painter().galley(title_pos, title_galley, title_color);
    ui.painter().galley(about_pos, about_galley, about_color);

    let toggle_st = ToggleStyle::default_toggle(colors);
    let tsize = Toggle::toggle_size(&toggle_st);
    let toggle_center = Pos2::new(rect.right() - 22.0 - tsize.x * 0.5, rect.center().y);
    let toggle_rect = Rect::from_center_size(toggle_center, tsize);
    paint_toggle_view(
        ui.painter(),
        toggle_rect,
        &toggle_st,
        if *value { 1.0 } else { 0.0 },
        if dimmed { 0.45 } else { 1.0 },
    );

    if resp.clicked() {
        *value = !*value;
        true
    } else {
        false
    }
}

/// Renders the failed-passcode-attempts wipe threshold row with `-` / `+` controls (`0` = off).
fn render_wipe_attempts_row(ui: &mut Ui, attempts: &mut u32, colors: &dyn Colors) -> bool {
    let pad_left = st::settings_experimental_title_padding
        .left
        .scaled()
        .max(18) as f32;
    let pad_right = 132.0_f32.max(st::settings_experimental_title_padding.right.scaled() as f32);
    let avail_w = ui.available_width().max(200.0);
    let text_w = (avail_w - pad_left - pad_right).max(100.0);

    let title = "Wipe local data after failed passcode attempts";
    let subtitle =
        "0 disables wiping. When the limit is reached, local data and sessions are cleared.";
    let title_font = FontId::new(14.0, family_semibold());
    let about_font = FontId::new(12.5, family_regular());
    let title_color = colors.color("windowBoldFg");
    let about_color = colors.color("windowSubTextFg");

    let title_galley = ui
        .painter()
        .layout(title.to_owned(), title_font, title_color, text_w);
    let about_galley = ui
        .painter()
        .layout(subtitle.to_owned(), about_font, about_color, text_w);
    let title_h = title_galley.size().y;
    let row_h = (9.0 + title_h + 3.0 + about_galley.size().y + 9.0).max(52.0);

    let (_id, rect) = ui.allocate_space(Vec2::new(avail_w, row_h));
    ui.painter().galley(
        Pos2::new(rect.left() + pad_left, rect.top() + 9.0),
        title_galley,
        title_color,
    );
    ui.painter().galley(
        Pos2::new(rect.left() + pad_left, rect.top() + 9.0 + title_h + 3.0),
        about_galley,
        about_color,
    );

    let btn_size = 22.0;
    let gap = 8.0;
    let value_w = 28.0;
    let group_w = btn_size * 2.0 + value_w + gap * 2.0;
    let group_left = rect.right() - 22.0 - group_w;
    let center_y = rect.center().y;
    let minus_rect = Rect::from_center_size(
        Pos2::new(group_left + btn_size * 0.5, center_y),
        Vec2::splat(btn_size),
    );
    let value_rect = Rect::from_center_size(
        Pos2::new(group_left + btn_size + gap + value_w * 0.5, center_y),
        Vec2::new(value_w, btn_size),
    );
    let plus_rect = Rect::from_center_size(
        Pos2::new(
            group_left + btn_size * 2.0 + gap * 2.0 + value_w + btn_size * 0.5,
            center_y,
        ),
        Vec2::splat(btn_size),
    );

    let minus = ui.interact(
        minus_rect,
        ui.make_persistent_id("freshgram_wipe_minus"),
        Sense::click(),
    );
    let plus = ui.interact(
        plus_rect,
        ui.make_persistent_id("freshgram_wipe_plus"),
        Sense::click(),
    );

    for (r, hud, enabled) in [
        (minus_rect, minus.hovered() && *attempts > 0, *attempts > 0),
        (
            plus_rect,
            plus.hovered() && *attempts < MAX_WIPE_AFTER_FAILED_ATTEMPTS,
            *attempts < MAX_WIPE_AFTER_FAILED_ATTEMPTS,
        ),
    ] {
        ui.painter().rect_filled(
            r,
            CornerRadius::same((btn_size * 0.5) as u8),
            if hud {
                colors.color("windowBgActive")
            } else {
                colors.color("windowBgOver")
            },
        );
        let text = if r == minus_rect { "-" } else { "+" };
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::new(16.0, family_semibold()),
            if enabled {
                colors.color("windowBoldFg")
            } else {
                colors.color("windowSubTextFg")
            },
        );
    }
    ui.painter().text(
        value_rect.center(),
        Align2::CENTER_CENTER,
        attempts.to_string(),
        FontId::new(14.0, family_semibold()),
        colors.color("windowBoldFg"),
    );

    let mut changed = false;
    if minus.clicked() && *attempts > 0 {
        *attempts -= 1;
        changed = true;
    }
    if plus.clicked() && *attempts < MAX_WIPE_AFTER_FAILED_ATTEMPTS {
        *attempts += 1;
        changed = true;
    }
    if minus.hovered() || plus.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_take_changed_resets_flag() {
        let mut state = FreshGramSettingsState { last_changed: true };
        assert!(state.take_changed());
        assert!(!state.take_changed());
    }

    #[test]
    fn max_wipe_attempts_is_sane() {
        const { assert!(MAX_WIPE_AFTER_FAILED_ATTEMPTS >= 5) };
        const { assert!(MAX_WIPE_AFTER_FAILED_ATTEMPTS <= 100) };
    }
}
