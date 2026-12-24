mod archive;
mod qlogin;
mod qzone;

use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::Manager;

#[tauri::command]
fn exit_app(app: tauri::AppHandle) {
    app.exit(0);
}

fn spawn_auto_archive(handle: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut no_progress_retries = 0_u32;
        let mut waiting_for_credentials = false;
        let mut resume_interactions_only = archive::archive_activity_snapshot(&handle)
            .ok()
            .is_some_and(|snapshot| {
                snapshot.can_resume_interactions_only() && snapshot.has_checkpoint()
            });
        loop {
            let before = archive::archive_activity_snapshot(&handle).ok();
            let result = if resume_interactions_only {
                archive::resume_feed_archive(
                    handle.clone(),
                    handle.state::<qlogin::QLoginState>(),
                    handle.state::<archive::ArchiveState>(),
                    3_000,
                )
                .await
            } else {
                archive::start_feed_archive(
                    handle.clone(),
                    handle.state::<qlogin::QLoginState>(),
                    handle.state::<archive::ArchiveState>(),
                    3_000,
                    Some(archive::HistoryScanOptions::full_default()),
                )
                .await
            };
            let after = archive::archive_activity_snapshot(&handle).ok();
            let made_progress = before
                .as_ref()
                .zip(after.as_ref())
                .is_some_and(|(before, after)| after.changed_since(before));
            let can_continue_interactions = after.as_ref().is_some_and(|snapshot| {
                snapshot.can_resume_interactions_only() && snapshot.has_checkpoint()
            });
            let interactions_finished_with_gaps = after.as_ref().is_some_and(|snapshot| {
                snapshot.can_resume_interactions_only() && !snapshot.has_checkpoint()
            });
            let wait_seconds = match &result {
                Ok(progress) => match progress.status() {
                    "limited" => {
                        waiting_for_credentials = false;
                        no_progress_retries = 0;
                        resume_interactions_only = can_continue_interactions;
                        let now = SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_secs() as i64;
                        progress
                            .retry_timestamp()
                            .map(|retry_at| ((retry_at - now).max(10) + 2) as u64)
                            .unwrap_or(60)
                    }
                    "partial" => {
                        waiting_for_credentials = false;
                        if made_progress {
                            no_progress_retries = 0;
                        } else {
                            no_progress_retries = no_progress_retries.saturating_add(1);
                        }
                        if interactions_finished_with_gaps {
                            eprintln!(
                                "[QZONE AUTO ARCHIVE] 互动分页已扫描到末尾，仍有异常位置需单独重试，已暂停自动续跑"
                            );
                            break;
                        }
                        if no_progress_retries > 8 {
                            eprintln!("[QZONE AUTO ARCHIVE] 连续部分完成但无进展，已停止自动续跑");
                            break;
                        }
                        resume_interactions_only = can_continue_interactions;
                        u64::from(no_progress_retries.max(1)) * 30
                    }
                    "completed" | "cancelled" => {
                        eprintln!(
                            "[QZONE AUTO ARCHIVE] 归档任务结束：{}",
                            if progress.status() == "completed" {
                                "已完成"
                            } else {
                                "已取消"
                            }
                        );
                        break;
                    }
                    _ => 60,
                },
                Err(error) if error.contains("读取系统凭据超时") => {
                    if !waiting_for_credentials {
                        eprintln!(
                            "[QZONE AUTO ARCHIVE] 正在等待系统钥匙串授权；授权后会自动继续，不会重复弹窗"
                        );
                        waiting_for_credentials = true;
                    }
                    30
                }
                Err(error)
                    if error.contains("尚未登录")
                        || error.contains("登录已失效")
                        || error.contains("请先登录") =>
                {
                    eprintln!("[QZONE AUTO ARCHIVE] 登录状态不可用，已停止自动续跑：{error}");
                    break;
                }
                Err(error) => {
                    waiting_for_credentials = false;
                    if made_progress {
                        no_progress_retries = 0;
                    } else {
                        no_progress_retries = no_progress_retries.saturating_add(1);
                    }
                    eprintln!("[QZONE AUTO ARCHIVE] 本轮失败（{no_progress_retries}/9）：{error}");
                    if no_progress_retries > 8 {
                        break;
                    }
                    resume_interactions_only = can_continue_interactions;
                    u64::from(no_progress_retries.max(1)) * 30
                }
            };
            if wait_seconds > 0 {
                eprintln!("[QZONE AUTO ARCHIVE] 等待 {wait_seconds} 秒后自动继续…");
                tokio::time::sleep(Duration::from_secs(wait_seconds)).await;
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let auto_archive = std::env::var("QZONE_ARCHIVE_AUTORUN").as_deref() == Ok("1");
    tauri::Builder::default()
        .setup(move |app| {
            if auto_archive {
                spawn_auto_archive(app.handle().clone());
                let image_handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_secs(3)).await;
                    if let Err(error) = archive::prefetch_available_images(image_handle).await {
                        eprintln!("[QZONE IMAGE CACHE] 后台缓存图片未完成：{error}");
                    }
                });
            }
            Ok(())
        })
        .manage(archive::ArchiveState::new())
        .manage(qlogin::QLoginState::new())
        .manage(qzone::RecycleAuthState::default())
        .manage(qzone::QzonePageTokenState::default())
        .plugin(tauri_plugin_http::init())
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            exit_app,
            qlogin::start_qr_login,
            qlogin::poll_qr_login,
            qlogin::get_login_status,
            qlogin::logout_qzone,
            qlogin::open_web_login,
            qlogin::check_web_login,
            qlogin::sync_cookies_to_webview,
            qzone::fetch_first_feeds,
            qzone::fetch_more_feeds,
            qzone::open_recycle_password_window,
            qzone::prepare_recycle_password_window,
            qzone::check_recycle_password,
            qzone::close_recycle_password_window,
            qzone::list_recycle_albums,
            qzone::list_recycle_photos,
            qzone::load_recycle_photo_preview,
            qzone::list_qzone_albums,
            qzone::create_qzone_album,
            qzone::recover_recycle_album,
            qzone::recover_recycle_photos,
            archive::start_feed_archive,
            archive::get_archive_progress,
            archive::cancel_feed_archive,
            archive::list_archive_skips,
            archive::retry_archive_skip,
            archive::list_archived_feeds,
            archive::list_archive_years,
            archive::list_archived_media,
            archive::get_archived_feed,
            archive::count_archived_feeds,
            archive::export_archived_html,
            archive::load_archived_image,
            archive::load_archived_video,
            archive::get_archive_overview,
            archive::list_interactors,
            archive::list_contact_comment_threads,
            archive::sync_qzone_library,
            archive::list_qzone_library,
            archive::list_qzone_library_years,
            archive::get_interaction_ranking,
            archive::delete_archived_feeds,
            archive::clear_archived_feeds,
            archive::delete_all_app_data,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
