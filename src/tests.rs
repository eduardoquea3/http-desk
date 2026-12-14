use crate::{
    app::{clamp_sidebar_width, folder_grid_columns, visible_text_range},
    folders::{
        http_files_in, load_saved_appearance, load_saved_folder_view, load_saved_folders,
        load_saved_sidebar_width, project_folder_in, save_folder_config, save_folder_paths,
    },
    http_requests::{
        http_request_count, parse_http_requests, replace_request_line, requests_for_file,
        update_request,
    },
    models::{AppearanceSettings, FolderView, Theme},
};
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn lists_sorted_http_files_recursively_and_ignores_other_entries() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!("http-desk-test-{unique}"));
    fs::create_dir(&directory).unwrap();
    fs::write(directory.join("z.http"), "").unwrap();
    fs::write(directory.join("a.http"), "").unwrap();
    fs::write(directory.join("ignore.txt"), "").unwrap();
    fs::write(directory.join(".gitignore"), "ignored.http\nignored-dir/\n").unwrap();
    fs::write(directory.join("ignored.http"), "").unwrap();
    let git = directory.join(".git");
    fs::create_dir(&git).unwrap();
    fs::write(git.join("internal.http"), "").unwrap();
    let ignored_dir = directory.join("ignored-dir");
    fs::create_dir(&ignored_dir).unwrap();
    fs::write(ignored_dir.join("secret.http"), "").unwrap();
    let nested = directory.join("requests");
    fs::create_dir(&nested).unwrap();
    fs::write(nested.join("users.http"), "").unwrap();

    let result = http_files_in(&directory).unwrap();
    assert_eq!(
        result,
        vec![
            "a.http".to_string(),
            PathBuf::from("requests")
                .join("users.http")
                .display()
                .to_string(),
            "z.http".to_string(),
        ]
    );

    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn counts_http_request_lines_in_selected_folder() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!("http-desk-count-test-{unique}"));
    fs::create_dir(&directory).unwrap();
    fs::write(
        directory.join("requests.http"),
        "### list users\nGET https://example.test/users\n\n### create user\nPOST /users\n{}\nGET",
    )
    .unwrap();

    let files = vec!["requests.http".to_string()];
    assert_eq!(http_request_count(&directory, &files).unwrap(), 2);

    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn selects_grid_column_count_from_window_width() {
    assert_eq!(folder_grid_columns(1920.0), 3);
    assert_eq!(folder_grid_columns(1200.0), 3);
    assert_eq!(folder_grid_columns(1199.0), 2);
    assert_eq!(folder_grid_columns(1000.0), 2);
}

#[test]
fn clamps_sidebar_width_to_supported_and_responsive_bounds() {
    assert_eq!(clamp_sidebar_width(120.0, 1000.0), 200.0);
    assert_eq!(clamp_sidebar_width(600.0, 1000.0), 520.0);
    assert_eq!(clamp_sidebar_width(600.0, 700.0), 380.0);
    assert_eq!(clamp_sidebar_width(600.0, 300.0), 200.0);
}

#[test]
fn persists_sidebar_width_and_accepts_legacy_folder_config() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!("http-desk-sidebar-config-{unique}"));
    let config_path = directory.join("folders.json");

    save_folder_config(
        &config_path,
        &[],
        Some(412.0),
        FolderView::Grid,
        &AppearanceSettings::default(),
    )
    .unwrap();
    assert_eq!(load_saved_sidebar_width(&config_path).unwrap(), Some(412.0));
    assert_eq!(
        load_saved_folder_view(&config_path).unwrap(),
        FolderView::Grid
    );

    fs::write(&config_path, r#"{"folders":[],"sidebar_width":640}"#).unwrap();
    assert_eq!(load_saved_sidebar_width(&config_path).unwrap(), None);
    assert_eq!(
        load_saved_folder_view(&config_path).unwrap(),
        FolderView::List
    );

    fs::write(&config_path, r#"{"folders":[]}"#).unwrap();
    assert_eq!(load_saved_sidebar_width(&config_path).unwrap(), None);

    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn keeps_url_cursor_visible_inside_long_unicode_values() {
    let url = "abçdefghij";
    let cursor = "abçd".len();
    let (start, end) = visible_text_range(url, cursor, 4);

    assert_eq!(&url[start..end], "çdef");
    assert_eq!(&url[start..cursor], "çd");
}

#[test]
fn saves_and_restores_folder_order_with_fresh_http_metadata() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!("http-desk-config-test-{unique}"));
    let first = directory.join("first");
    let second = directory.join("second");
    fs::create_dir_all(&first).unwrap();
    fs::create_dir_all(&second).unwrap();
    fs::write(first.join("users.http"), "GET /users\n").unwrap();
    fs::write(second.join("orders.http"), "GET /orders\n").unwrap();

    let folders = vec![
        project_folder_in(&second).unwrap(),
        project_folder_in(&first).unwrap(),
    ];
    let config_path = directory.join("config/folders.json");
    save_folder_paths(&config_path, &folders).unwrap();

    fs::write(first.join("users.http"), "GET /users\nPOST /users\n").unwrap();
    let (restored, unavailable) = load_saved_folders(&config_path).unwrap();

    assert_eq!(unavailable, 0);
    assert_eq!(restored.len(), 2);
    assert_eq!(restored[0].path, second);
    assert_eq!(restored[1].path, first);
    assert_eq!(restored[1].request_count, 2);

    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn missing_folder_config_starts_with_an_empty_list() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let config_path =
        std::env::temp_dir().join(format!("http-desk-missing-config-{unique}/folders.json"));

    let (folders, unavailable) = load_saved_folders(&config_path).unwrap();

    assert!(folders.is_empty());
    assert_eq!(unavailable, 0);
}

#[test]
fn parses_named_http_requests_with_headers_and_body() {
    let requests = parse_http_requests(
        "users.http",
        "# @baseUrl = https://example.test\n### List users\nGET {{baseUrl}}/users\nAccept: application/json\n\n### Create user\nPOST /users\nContent-Type: application/json\n\n{\"name\":\"Ada\"}\n",
    );

    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].file, "users.http");
    assert_eq!(requests[0].method, "GET");
    assert_eq!(requests[0].label, "List users");
    assert_eq!(requests[0].line, 3);
    assert_eq!(requests[0].headers, vec!["Accept: application/json"]);
    assert!(requests[0].body.is_empty());
    assert_eq!(requests[1].method, "POST");
    assert_eq!(requests[1].label, "Create user");
    assert_eq!(requests[1].headers, vec!["Content-Type: application/json"]);
    assert_eq!(requests[1].body, vec![r#"{"name":"Ada"}"#]);
}

#[test]
fn keeps_sidebar_requests_grouped_by_their_source_file() {
    let mut requests = parse_http_requests(
        "auth.http",
        "### Login\nPOST /login\n\n### Logout\nPOST /logout\n",
    );
    requests.extend(parse_http_requests(
        "users.http",
        "### List users\nGET /users\n",
    ));

    assert_eq!(requests_for_file("auth.http", &requests, "").len(), 2);
    assert_eq!(requests_for_file("users.http", &requests, "").len(), 1);
    assert_eq!(requests_for_file("auth.http", &requests, "logout").len(), 1);
    assert!(requests_for_file("users.http", &requests, "logout").is_empty());
}

#[test]
fn replace_request_line_keeps_suffix_and_line_endings() {
    let source = "### Login\r\nPOST {{base}}/login HTTP/1.1\r\nAccept: */*\r\n";
    let updated = replace_request_line(source, 2, "PUT", "{{base}}/session").unwrap();

    assert_eq!(
        updated,
        "### Login\r\nPUT {{base}}/session HTTP/1.1\r\nAccept: */*\r\n"
    );
    assert!(replace_request_line(source, 9, "GET", "x").is_none());
}

#[test]
fn update_request_renames_existing_label_or_inserts_one() {
    let labeled = "### Old\nGET /a\nAccept: */*\n";
    let (updated, line) = update_request(labeled, 2, 1, Some("New"), "POST", "/b").unwrap();
    assert_eq!(updated, "### New\nPOST /b\nAccept: */*\n");
    assert_eq!(line, 2);

    let bare = "GET /a\nAccept: */*\n";
    let (updated, line) = update_request(bare, 1, 1, Some("Named"), "GET", "/a").unwrap();
    assert_eq!(updated, "### Named\nGET /a\nAccept: */*\n");
    assert_eq!(line, 2);

    let (unchanged, line) = update_request(labeled, 2, 1, None, "GET", "/a").unwrap();
    assert_eq!(unchanged, labeled);
    assert_eq!(line, 2);
}

#[test]
fn appearance_round_trips_and_legacy_configs_use_defaults() {
    let directory = std::env::temp_dir().join(format!(
        "http-desk-appearance-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&directory).unwrap();
    let config_path = directory.join("folders.json");

    let appearance = AppearanceSettings {
        theme: Theme::Light,
        font_size: 18,
        font_family: Some("Georgia".to_string()),
    };
    save_folder_config(&config_path, &[], None, FolderView::List, &appearance).unwrap();
    assert_eq!(load_saved_appearance(&config_path).unwrap(), appearance);

    fs::write(
        &config_path,
        r#"{"folders": [], "appearance": {"theme": "light", "font_size": "large"}}"#,
    )
    .unwrap();
    let legacy = load_saved_appearance(&config_path).unwrap();
    assert_eq!((legacy.theme, legacy.font_size), (Theme::Light, 16));

    fs::write(&config_path, r#"{"folders": []}"#).unwrap();
    assert_eq!(
        load_saved_appearance(&config_path).unwrap(),
        AppearanceSettings::default()
    );

    fs::remove_dir_all(&directory).unwrap();
}
