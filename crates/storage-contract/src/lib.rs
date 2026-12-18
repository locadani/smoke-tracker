//! The storage contract: behaviour every backend must share, written once against the
//! `smoke-domain` traits. A backend crate runs all of it with
//!
//! ```ignore
//! smoke_storage_contract::contract_tests!(fixture);
//! ```
//!
//! where `fixture` is an `async fn() -> Option<Fixture<MyStore>>` that gives each test a fresh,
//! migrated database, or `None` to skip.

pub mod audit;
pub mod corrections;
pub mod deleting;
pub mod entries;
pub mod events;
pub mod fixture;
pub mod invites;
pub mod lists;
pub mod logbook;
pub mod migrations;
pub mod people;
pub mod sessions;
pub mod sweep;
pub mod transactions;
pub mod users;

pub use fixture::Fixture;

/// Generates one `#[tokio::test]` per contract test, each with its own fixture.
#[macro_export]
macro_rules! contract_tests {
    ($fixture:path) => {
        $crate::contract_tests!(@each $fixture;
            transactions::an_empty_transaction_commits,
            transactions::the_audit_log_starts_empty,
            users::creates_and_finds_a_user,
            users::usernames_are_unique_ignoring_case,
            users::creating_a_user_is_audited_without_the_password_hash,
            users::a_password_change_is_always_audited,
            users::a_locale_change_is_audited_but_a_no_op_is_not,
            users::a_rename_is_audited_and_frees_the_old_name,
            users::a_rename_to_a_taken_name_is_a_conflict,
            users::guests_can_be_expired_and_reactivated,
            users::residents_cannot_expire,
            users::a_dropped_transaction_leaves_no_trace,
            users::instants_are_kept_to_the_microsecond,
            users::writing_an_unknown_user_is_not_found,
            lists::seeding_adds_the_starter_lists_once,
            lists::a_custom_room_has_no_translation_key,
            lists::hiding_a_room_is_audited_once,
            lists::symptoms_can_be_created_and_hidden,
            lists::hiding_an_unknown_symptom_is_not_found,
            lists::only_residents_edit_the_lists,
            events::a_new_event_can_be_the_open_event,
            events::only_one_event_can_be_open,
            events::closing_and_reopening_are_audited,
            events::closing_an_event_before_it_opened_breaks_a_data_rule,
            events::reopening_is_refused_while_another_event_is_open,
            events::an_emptied_open_event_does_not_block_a_new_one,
            events::reopening_ignores_an_emptied_open_event,
            events::the_end_of_a_closed_event_can_move,
            events::moving_an_event_end_is_audited_and_checked,
            events::moving_an_event_start_changes_owner_and_is_audited,
            events::the_auto_close_notice_is_marked_seen_once,
            events::events_between_returns_overlapping_events,
            events::unseen_auto_closed_events_are_listed_until_seen,
            events::event_at_finds_the_event_whose_span_contains_the_time,
            events::an_event_without_live_entries_is_not_an_event,
            events::an_event_whose_entries_are_all_deleted_disappears,
            entries::a_report_keeps_its_rooms_and_symptoms,
            entries::entry_with_report_and_reading_round_trips,
            entries::an_entry_keeps_its_photo,
            entries::an_entry_cannot_be_created_without_a_child,
            entries::creating_a_combined_log_writes_one_log_entry_audit_row,
            entries::correcting_an_entry_records_before_and_after,
            entries::correcting_a_reading_entry_changes_its_time_and_note,
            entries::moving_an_entry_moves_both_children,
            entries::deleting_an_entry_is_soft,
            entries::entries_for_event_in_a_transaction_sees_its_own_writes,
            entries::delete_entry_hides_both_children,
            entries::latest_report_time_ignores_deleted_reports_and_readings,
            entries::an_unknown_room_rolls_back_the_entry,
            entries::correcting_a_report_can_remove_rooms_and_symptoms,
            entries::an_unknown_room_on_correction_keeps_the_original_links,
            entries::moving_an_entry_to_an_unknown_event_is_rejected,
            entries::an_unknown_symptom_rolls_back_the_entry,
            entries::entries_between_returns_live_entries_with_their_children,
            entries::the_first_measurement_is_the_earliest_live_entry,
            entries::a_reading_can_stand_alone_or_join_an_event,
            entries::correcting_and_deleting_a_reading_entry_are_audited,
            entries::a_reading_for_an_unknown_event_is_rejected,
            entries::pm25_values_round_trip_exactly,
            entries::one_write_transaction_uses_one_instant,
            transactions::job_runs_are_remembered_but_not_audited,
            audit::every_write_extends_one_unbroken_chain,
            audit::the_history_of_a_record_lists_its_entries,
            audit::a_direct_record_edit_is_detected,
            audit::a_directly_inserted_record_is_detected,
            audit::a_directly_deleted_record_is_detected,
            audit::soft_deletes_still_verify,
            audit::a_direct_link_table_edit_is_detected,
            audit::a_direct_observed_time_edit_is_detected,
            audit::a_direct_event_edit_is_detected,
            audit::a_direct_reading_value_edit_is_detected,
            audit::relinking_a_reading_to_another_entry_is_detected,
            audit::deleting_only_the_reading_of_a_combined_entry_is_detected,
            audit::a_changed_photo_fingerprint_is_detected,
            audit::a_relinked_photo_is_detected,
            audit::a_deleted_photo_row_is_detected,
            audit::the_audit_log_refuses_updates_and_deletes,
            audit::an_edited_audit_entry_breaks_the_chain,
            audit::a_directly_edited_username_is_corrupt_not_normalised,
            audit::a_directly_edited_list_name_is_corrupt_not_normalised,
            audit::a_directly_edited_note_is_corrupt_not_normalised,
            audit::concurrent_writers_never_fork_the_chain,
            sessions::a_session_round_trips_until_it_expires,
            sessions::creating_a_session_twice_is_a_duplicate,
            sessions::a_session_for_an_unknown_user_is_refused,
            sessions::saving_a_session_updates_it_but_never_recreates_it,
            sessions::deleting_a_session_removes_only_that_one,
            sessions::expired_sessions_are_swept,
            sessions::a_password_change_ends_the_users_sessions,
            sessions::a_renewal_racing_a_password_change_cannot_revive_the_session,
            sessions::expiring_a_user_ends_their_sessions,
            sessions::a_rolled_back_password_change_keeps_the_sessions,
            sessions::sessions_are_not_audited,
            invites::an_invite_is_found_by_its_token_hash_only,
            invites::an_invite_is_used_once_and_that_is_audited,
            invites::a_new_invite_replaces_the_users_unused_ones,
            invites::an_invite_for_an_unknown_user_is_refused,
            invites::expired_invites_are_removed_without_an_audit_entry,
            people::an_invited_guest_sets_up_the_account_once,
            people::a_link_stops_working_after_five_minutes,
            people::a_reset_link_replaces_the_password_and_ends_every_session,
            people::a_new_link_for_someone_who_never_set_up_is_a_setup_link,
            people::only_residents_manage_people,
            people::a_taken_username_is_refused_and_nothing_is_written,
            people::expiry_and_reactivation_follow_the_role_rules,
            people::a_password_change_needs_an_account_that_can_sign_in,
            logbook::logging_now_with_nothing_open_starts_an_open_event,
            logbook::same_smell_joins_the_open_event,
            logbook::a_new_event_closes_the_open_one_at_its_last_report,
            logbook::a_stale_answer_is_refused_and_changes_nothing,
            logbook::a_new_event_answer_about_an_event_that_is_no_longer_open_is_stale,
            logbook::a_backdated_new_event_is_open_only_if_nothing_is_and_no_four_am_passed,
            logbook::a_backdated_report_after_the_end_moves_the_end,
            logbook::a_backdated_report_cannot_join_an_event_that_had_not_started,
            logbook::continuing_an_auto_closed_event_reopens_it,
            logbook::a_guest_cannot_continue_someone_elses_event,
            logbook::a_reading_with_a_report_joins_the_reports_event,
            logbook::a_reading_alone_joins_the_event_containing_its_time,
            logbook::a_reading_only_entry_keeps_its_note,
            logbook::log_reading_without_note_stores_none,
            logbook::a_reading_does_not_close_or_extend_an_event_timeline_gap,
            logbook::a_failed_report_rolls_back_the_new_event_close,
            logbook::only_people_who_may_log_can_log,
            logbook::a_time_in_the_future_is_refused,
            logbook::a_no_smell_report_with_nothing_open_is_a_check_outside_any_event,
            logbook::a_no_smell_report_joins_the_open_event_without_closing_it,
            logbook::a_backdated_no_smell_report_joins_the_event_picked_or_none,
            logbook::a_no_smell_report_answered_continue_now_is_a_check_and_reopens_nothing,
            logbook::a_backdated_no_smell_report_cannot_continue_an_event,
            logbook::a_backdated_no_smell_report_after_the_end_moves_the_end,
            corrections::a_manual_close_needs_a_time_between_the_last_report_and_now,
            corrections::only_residents_and_owning_guests_can_close_or_reopen,
            corrections::reopening_waits_until_no_other_event_is_open,
            corrections::correcting_after_the_end_moves_the_end_and_before_the_start_is_refused,
            corrections::guests_can_correct_and_move_only_their_own_reports,
            corrections::moving_to_a_new_event_creates_it_for_the_reports_author,
            corrections::moving_after_the_end_of_the_target_moves_its_end,
            corrections::a_report_cannot_move_into_another_days_event,
            corrections::a_deleted_report_or_a_missing_target_event_is_not_found,
            corrections::a_check_can_be_corrected_but_never_to_a_smell,
            corrections::a_check_can_move_into_an_event_but_never_opens_one,
            corrections::moving_a_report_moves_its_reading,
            corrections::correcting_a_report_time_retimes_its_reading,
            corrections::correcting_only_rooms_shows_only_room_changes_in_history,
            deleting::deleting_the_only_entry_removes_the_event,
            deleting::deleting_a_later_entry_leaves_the_event_alone,
            deleting::deleting_the_earliest_entry_moves_the_start_and_owner,
            deleting::the_start_never_passes_the_end,
            deleting::a_check_with_no_event_is_deleted,
            deleting::deleting_twice_is_not_found,
            deleting::a_resident_deletes_a_guests_entry_but_not_another_residents,
            deleting::a_guest_cannot_see_others_entries_and_a_viewer_cannot_delete_them,
            deleting::deleting_an_event_deletes_every_entry_in_one_transaction,
            deleting::deleting_an_event_with_another_residents_entry_is_refused,
            deleting::deleting_an_event_none_of_mine_is_forbidden,
            deleting::deleting_an_emptied_event_is_not_found,
            deleting::moving_the_earliest_entry_out_moves_the_start,
            deleting::moving_the_only_entry_out_keeps_its_open_event,
            deleting::moving_the_only_entry_out_re_centres_its_closed_event,
            deleting::moving_an_entry_while_another_event_is_open_creates_a_closed_event,
            deleting::verify_audit_is_clean_after_deletions,
            deleting::deleting_the_last_report_detaches_the_readings,
            deleting::moving_the_last_report_to_another_event_detaches_the_readings,
            deleting::moving_the_last_report_to_a_new_event_detaches_the_readings,
            deleting::an_earlier_reading_sets_the_start_and_the_next_report_the_owner,
            deleting::detaching_an_entry_is_audited_once,
            sweep::the_first_sweep_runs_and_is_remembered,
            sweep::a_sweep_at_four_closes_the_event_at_its_last_report,
            sweep::a_catch_up_at_eight_closes_exactly_like_a_sweep_at_four,
            sweep::an_event_opened_after_the_boundary_stays_open,
            sweep::an_event_without_reports_closes_where_it_opened,
            sweep::on_dst_days_the_sweep_still_runs_at_four_local,
            sweep::the_sweep_ignores_an_emptied_open_event,
        );
    };
    (@each $fixture:path; $($module:ident::$test:ident),+ $(,)?) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
            async fn $test() {
                if let Some(fixture) = $fixture().await {
                    $crate::$module::$test(&fixture).await;
                }
            }
        )+
    };
}
