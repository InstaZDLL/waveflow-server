use super::*;

/// An account inserted as a row, with a hash nobody can sign in with: these
/// tests act through the services, never through a sign-in.
async fn account(state: &crate::AppState, username: &str, role: &str) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO account (id, username, password_hash, role, disabled, created_at, updated_at) \
         VALUES (?, ?, 'not a hash', ?, 0, 0, 0)",
    )
    .bind(id.to_string())
    .bind(username)
    .bind(role)
    .execute(state.db.pool())
    .await
    .unwrap();
    id
}

async fn disabled(state: &crate::AppState, id: Uuid) -> bool {
    sqlx::query_scalar::<_, i64>("SELECT disabled FROM account WHERE id = ?")
        .bind(id.to_string())
        .fetch_one(state.db.pool())
        .await
        .unwrap()
        != 0
}

/// Two administrators, A and B. A asks to disable B and passes the first
/// check; while A's request waits for the writer gate, a sign-in through the
/// provider demotes A — the group sync allows it, B being still an
/// administrator. Once through the gate, A's request must be refused: written,
/// it would leave the instance with no enabled administrator.
#[tokio::test]
async fn an_administrator_demoted_while_waiting_for_the_gate_changes_nothing() {
    let temp = tempfile::tempdir().unwrap();
    let config = crate::Config::for_data_dir(temp.path().join("data"));
    let state = crate::initialize(&config).await.unwrap();
    let a = account(&state, "admin-a", "admin").await;
    let b = account(&state, "admin-b", "admin").await;
    let c = account(&state, "listener-c", "user").await;

    for (target, disable) in [("admin-b", true), ("listener-c", false)] {
        // Cloned before the count is read: a clone of the services holds the
        // gate's `Arc` too.
        let services = state.services.clone();
        let gate = state.db.writer_guard().await;
        let before = state.db.writer_handles();
        let request = tokio::spawn({
            async move {
                if disable {
                    services
                        .update_user(
                            a,
                            target,
                            UserUpdate {
                                admin: None,
                                disabled: Some(true),
                                folder_ids: None,
                                subsonic_password: None,
                                web_password: None,
                            },
                        )
                        .await
                        .map(|_| ())
                } else {
                    services.delete_user(a, target).await
                }
            }
        });
        // The request has passed its first check once it waits for the gate:
        // `writer_guard` clones the gate's `Arc` before awaiting it. A
        // request refused by that first check would never get there, and the
        // wait below would time out rather than let the test pass without the
        // second check running.
        tokio::time::timeout(std::time::Duration::from_secs(10), async {
            while state.db.writer_handles() == before {
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("the request reaches the writer gate");
        assert!(!request.is_finished(), "{target}");
        sqlx::query("UPDATE account SET role = 'user' WHERE id = ?")
            .bind(a.to_string())
            .execute(state.db.pool())
            .await
            .unwrap();
        drop(gate);
        assert!(
            matches!(request.await.unwrap(), Err(ServiceError::Forbidden)),
            "{target}"
        );
        // Promoted again for the next round.
        sqlx::query("UPDATE account SET role = 'admin' WHERE id = ?")
            .bind(a.to_string())
            .execute(state.db.pool())
            .await
            .unwrap();
    }
    assert!(!disabled(&state, b).await);
    let kept: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM account WHERE id = ?")
        .bind(c.to_string())
        .fetch_one(state.db.pool())
        .await
        .unwrap();
    assert_eq!(kept, 1, "the deletion is refused too");
}
