//! Accounts and the credentials minted for them: `account`, `credential` and
//! `token`.

use anyhow::Context;

use super::{
    read_secret_env, require_admin, validate_username, CreateAccountArgs, CreateTokenArgs,
    LinkOidcArgs, OidcAccountArgs, RevokeCredentialArgs, SetCredentialArgs,
};
use crate::{
    auth::authentication::now_ms,
    auth::security,
    storage::database::{AccountRole, Database},
    AppState,
};

pub(super) async fn create_account(
    db: &Database,
    args: CreateAccountArgs,
    role: AccountRole,
) -> anyhow::Result<()> {
    validate_username(&args.username)?;
    let password = read_secret_env(&args.password_env)?;
    let password_hash = tokio::task::spawn_blocking(move || security::hash_password(&password))
        .await
        .context("password worker failed")??;
    let id = db
        .create_account(&args.username, &password_hash, role, now_ms())
        .await
        .context("create account")?;
    println!("Created {} account {} ({id})", role.as_str(), args.username);
    Ok(())
}

pub(super) async fn set_credential(
    db: &Database,
    secret_box: &security::SecretBox,
    args: SetCredentialArgs,
) -> anyhow::Result<()> {
    let actor = require_admin(db, &args.actor).await?;
    let user = db
        .account_by_username(&args.username)
        .await?
        .with_context(|| format!("account not found: {}", args.username))?;
    let password = read_secret_env(&args.password_env)?;
    if password.len() < 12 {
        anyhow::bail!("Subsonic password must contain at least 12 characters");
    }
    let encrypted = secret_box.encrypt(password.as_bytes())?;
    let api_key = security::generate_token("wfsk_");
    let api_key_hash = security::token_hash(&api_key);
    db.set_subsonic_credential(actor.id, user.id, &encrypted, &api_key_hash, now_ms())
        .await?;
    // The API key goes to standard output on its own, and everything a person
    // reads goes to standard error. That way `set-credential … > key` yields the
    // key and nothing else, and an operator never has to lift a secret out of a
    // scrollback that then keeps it. Interactively both streams still land on
    // the same terminal, so this reads the way it always did.
    eprintln!("Subsonic credential updated for {}", args.username);
    eprintln!("API key (shown once, on standard output):");
    println!("{api_key}");
    Ok(())
}

pub(super) async fn revoke_credential(
    db: &Database,
    args: RevokeCredentialArgs,
) -> anyhow::Result<()> {
    let actor = require_admin(db, &args.actor).await?;
    let user = db
        .account_by_username(&args.username)
        .await?
        .with_context(|| format!("account not found: {}", args.username))?;
    if !db
        .revoke_subsonic_credential(actor.id, user.id, now_ms())
        .await?
    {
        anyhow::bail!("no Subsonic credential exists for {}", args.username);
    }
    println!("Revoked Subsonic credential for {}", args.username);
    Ok(())
}

/// Bootstraps a token on an instance with no administrator session yet.
///
/// Issuing one is also an HTTP route now, so this goes through the same
/// domain service rather than writing the row itself: a token minted here and
/// one minted over the API must carry the same validation and the same audit
/// trail, which is exactly what two copies of the insert would not guarantee.
pub(super) async fn create_token(state: &AppState, args: CreateTokenArgs) -> anyhow::Result<()> {
    let actor = require_admin(&state.db, &args.actor).await?;
    let (record, token) = state
        .services
        .create_api_token(
            actor.id,
            // The command line holds the whole account authority: it is a
            // shell on the host, not a credential that could have been
            // narrowed.
            &[],
            &args.username,
            &args.name,
            &args.scopes,
        )
        .await?;
    // Standard output carries the token alone; see `set_credential` for why.
    eprintln!("Created API token {} for {}", record.id, args.username);
    eprintln!("Token (shown once, on standard output):");
    println!("{token}");
    Ok(())
}

/// The administrator the command acts as, and the provider's issuer.
async fn oidc_actor(state: &AppState, actor: &str) -> anyhow::Result<uuid::Uuid> {
    if state.oidc.is_none() {
        anyhow::bail!("no identity provider is configured: set WAVEFLOW_OIDC_ISSUER");
    }
    Ok(require_admin(&state.db, actor).await?.id)
}

/// What a refusal of the services means here. The account is the one the
/// operator just named, so it is not repeated.
fn oidc_refusal(error: crate::services::ServiceError) -> anyhow::Error {
    use crate::services::ServiceError;
    match error {
        ServiceError::NotFound => anyhow::anyhow!("no such account, or it is not linked"),
        ServiceError::Conflict => {
            anyhow::anyhow!("the account is already linked, or that identity is another account's")
        }
        ServiceError::Invalid => {
            anyhow::anyhow!("a subject is 1 to 255 bytes, with no control character")
        }
        other => anyhow::anyhow!("{other}"),
    }
}

pub(super) async fn oidc_invite(state: &AppState, args: OidcAccountArgs) -> anyhow::Result<()> {
    let actor = oidc_actor(state, &args.actor).await?;
    let public_url = state
        .public_url
        .as_deref()
        .context("WAVEFLOW_PUBLIC_URL is required to write the invitation's address")?;
    let invitation = state
        .services
        .issue_oidc_invitation(actor, &args.username)
        .await
        .map_err(oidc_refusal)?;
    // As for a Subsonic API key: the secret on standard output alone, the
    // words a person reads on standard error.
    eprintln!("Invitation issued; it replaces any earlier one and expires in 24 hours.");
    eprintln!("Address (shown once, on standard output):");
    println!(
        "{}",
        crate::api::invitation_address(public_url, &invitation.token)
    );
    Ok(())
}

pub(super) async fn link_oidc(state: &AppState, args: LinkOidcArgs) -> anyhow::Result<()> {
    let actor = oidc_actor(state, &args.actor).await?;
    state
        .services
        .link_oidc_subject(actor, &args.username, &args.subject)
        .await
        .map_err(oidc_refusal)?;
    println!("Linked to the identity provider");
    Ok(())
}

pub(super) async fn unlink_oidc(state: &AppState, args: OidcAccountArgs) -> anyhow::Result<()> {
    let actor = oidc_actor(state, &args.actor).await?;
    state
        .services
        .unlink_oidc(actor, &args.username)
        .await
        .map_err(oidc_refusal)?;
    println!("Unlinked from the identity provider");
    Ok(())
}
