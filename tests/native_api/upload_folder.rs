use super::libraries::account_with_token;
use super::*;

/// The command line is another account than the server's, often root: it
/// moves an open library without trying the folder, and so without making in
/// it a folder the server could not write in (RFC-036 decision 1). The boot
/// check is the one that covers a library moved this way.
#[tokio::test]
async fn the_command_line_moves_an_open_library_without_trying_the_folder() {
    let (_temp, config, state) = test_app().await;
    let (admin, _) = account_with_token(&state, "operator-admin", "admin").await;
    let folder = |name: &str| {
        let folder = config.data_dir.join(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::canonicalize(folder).unwrap()
    };
    let music = folder("operator-music");
    let elsewhere = folder("operator-elsewhere");
    let library_id = state
        .db
        .create_library(
            admin,
            "Operated",
            &music,
            LibraryVisibility::Private,
            now_ms(),
        )
        .await
        .unwrap();
    state
        .db
        .set_library_accepts_uploads(admin, library_id, true, now_ms())
        .await
        .unwrap();

    state
        .services
        .update_library(
            waveflow_server::services::LibraryActor::operator(admin),
            library_id,
            waveflow_server::services::LibraryUpdate {
                path: Some(elsewhere.to_string_lossy().into_owned()),
                ..Default::default()
            },
        )
        .await
        .unwrap();

    let root: String = sqlx::query_scalar("SELECT root_path FROM library WHERE id = ?")
        .bind(library_id.to_string())
        .fetch_one(state.db.pool())
        .await
        .unwrap();
    assert_eq!(root, elsewhere.to_string_lossy());
    assert!(
        !elsewhere.join(".waveflow-managed").exists(),
        "nothing was made in the folder under the command line's account"
    );
}
