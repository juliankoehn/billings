mod backup;
mod commands;
mod contacts;
#[cfg(target_os = "macos")]
mod contacts_mac;
mod crm;
mod custom_fields;
mod environment;
mod integrations;
mod mail;
mod mail_clients;
mod recurring;
mod secrets;

use billings_core::Core;
use std::sync::Arc;
use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let core = Core::open(&data_dir)?;
            if let Err(e) = backup::daily(&core, chrono::Local::now().date_naive(), 14) {
                eprintln!("Backup fehlgeschlagen: {e}");
            }
            // Aktive Kontaktquelle ohne Netz- und ohne Schlüsselbund-Zugriff bauen.
            let secrets: Arc<dyn secrets::SecretStore> = Arc::new(secrets::KeyringStore);
            let registry = contacts::ContactRegistry::new();
            match contacts::init_active_source(&core, contacts::DEFAULT_SOURCE) {
                Ok(Some(id)) => {
                    if let Some((source, can_open)) =
                        contacts::build_source(&core, &id, secrets.clone(), app.handle())
                    {
                        registry.set_active(Some(source), can_open);
                    }
                }
                Ok(None) => {}
                Err(e) => eprintln!("Kontaktquelle nicht geladen: {e}"),
            }
            app.manage(registry);
            app.manage(contacts::Secrets(secrets));
            app.manage(core);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            custom_fields::custom_fields_list,
            custom_fields::custom_system_fields,
            custom_fields::custom_field_create,
            custom_fields::custom_field_update,
            custom_fields::custom_fields_reorder,
            custom_fields::custom_field_archive,
            custom_fields::custom_field_restore,
            custom_fields::custom_field_usage,
            custom_fields::custom_field_delete,
            custom_fields::custom_field_type_preview,
            custom_fields::custom_field_change_type,
            custom_fields::custom_revisions,
            custom_fields::custom_revision_undo,
            custom_fields::custom_values,
            custom_fields::custom_values_all,
            custom_fields::custom_filter,
            custom_fields::list_view_get,
            custom_fields::list_view_save,
            crm::crm_statuses_list,
            crm::crm_status_create,
            crm::crm_status_update,
            crm::crm_statuses_reorder,
            crm::crm_status_archive,
            crm::crm_status_unarchive,
            crm::crm_status_delete,
            crm::crm_status_after_first_invoice,
            crm::crm_status_set_after_first_invoice,
            crm::tags_list,
            crm::tag_create,
            crm::tag_update,
            crm::tag_archive,
            crm::tag_unarchive,
            crm::customers_set_tags,
            crm::customers_set_status,
            crm::customers_changes,
            crm::activities_list,
            crm::activities_get,
            crm::activities_create,
            crm::activities_update,
            crm::activities_set_done,
            crm::activities_reschedule,
            crm::activities_delete,
            crm::activities_counts,
            crm::activities_due_reminders,
            crm::activities_mark_reminded,
            crm::activities_focus,
            crm::activity_types_list,
            crm::activity_type_create,
            crm::activity_type_update,
            crm::activity_types_reorder,
            crm::activity_type_archive,
            crm::activity_type_restore,
            crm::activity_type_delete,
            crm::notification_show,
            crm::customers_update_field,
            crm::customers_summary,
            crm::timeline_for_customer,
            crm::saved_views_list,
            crm::saved_view_save,
            crm::saved_view_rename,
            crm::saved_view_delete,
            crm::custom_list_filter,
            commands::app_version,
            commands::app_update_allowed,
            commands::app_open_data_dir,
            commands::payment_check_iban,
            commands::settings_get,
            commands::settings_save,
            commands::settings_set_logo,
            commands::settings_clear_logo,
            commands::design_preview,
            commands::design_set_letterhead,
            commands::design_clear_letterhead,
            commands::sequence_get,
            commands::sequence_set_next,
            commands::customers_list,
            commands::customers_list_filtered,
            commands::customers_contacts_of,
            commands::customers_add_company,
            commands::customers_update_company_link,
            commands::customers_remove_company,
            commands::customers_get,
            commands::customers_create,
            commands::customers_update,
            commands::customers_delete,
            contacts::contacts_sources,
            contacts::contacts_request_access,
            contacts::contacts_search,
            contacts::contacts_get,
            contacts::contacts_create_customer,
            contacts::contacts_link,
            contacts::contacts_unlink,
            contacts::contacts_link_of,
            contacts::contacts_count_links,
            contacts::contacts_check,
            contacts::contacts_resolve,
            contacts::contacts_open,
            contacts::contacts_matches,
            contacts::contacts_suggest_company,
            contacts::contacts_link_keeping,
            contacts::contacts_switch_source,
            integrations::integrations_contacts_get,
            integrations::integrations_carddav_test,
            integrations::integrations_carddav_save,
            integrations::integrations_carddav_remove,
            integrations::integrations_open_apple_account,
            mail::mail_clients,
            mail::mail_accounts,
            mail::mail_settings_get,
            mail::mail_settings_save,
            mail::invoices_compose_mail,
            mail::offers_compose_mail,
            recurring::recurring_list,
            recurring::recurring_get,
            recurring::recurring_create,
            recurring::recurring_update,
            recurring::recurring_delete,
            recurring::recurring_from_invoice,
            recurring::recurring_generate,
            commands::invoices_list,
            commands::invoices_get,
            commands::invoices_create_draft,
            commands::invoices_update_draft,
            commands::invoices_delete_draft,
            commands::invoices_duplicate,
            commands::invoices_preview,
            commands::invoices_issue_check,
            commands::invoices_issue,
            commands::invoices_mark_paid,
            commands::invoices_mark_unpaid,
            commands::invoices_cancel,
            commands::invoices_open_pdf,
            commands::invoices_reveal_xml,
            commands::invoices_pdf_file_name,
            commands::invoices_export_pdf,
            commands::articles_list,
            commands::articles_create,
            commands::articles_update,
            commands::articles_delete,
            commands::projects_list,
            commands::projects_get,
            commands::projects_create,
            commands::projects_update,
            commands::projects_delete,
            commands::projects_stats,
            commands::projects_overview,
            commands::invoices_set_project,
            commands::time_list,
            commands::time_create,
            commands::time_update,
            commands::time_delete,
            commands::time_start,
            commands::time_stop,
            commands::time_running,
            commands::time_bill,
            commands::offers_list,
            commands::offers_get,
            commands::offers_create_draft,
            commands::offers_update_draft,
            commands::offers_delete_draft,
            commands::offers_finalize,
            commands::offers_accept,
            commands::offers_reject,
            commands::offers_reopen,
            commands::offers_duplicate,
            commands::offers_preview,
            commands::offers_pdf_file_name,
            commands::offers_export_pdf,
            commands::offers_confirm,
            commands::offers_confirmations,
            commands::confirmations_open_pdf,
            commands::offers_create_invoice,
            commands::offers_bill_positions,
            commands::reports_run,
            commands::reports_file_name,
            commands::reports_export,
            commands::offers_create_installment,
            commands::offers_create_final_invoice,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
