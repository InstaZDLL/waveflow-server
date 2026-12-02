//! Signing in through an OpenID Connect provider (RFC-031 decision 2).

use super::env::read_trimmed_env;

/// The label on the sign-in button when the operator names none.
pub const DEFAULT_OIDC_NAME: &str = "single sign-on";

/// How the client secret reaches the token endpoint (RFC-031 decision 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenAuthMethod {
    /// HTTP Basic, the specification's default.
    ClientSecretBasic,
    /// The secret in the form body.
    ClientSecretPost,
}

impl TokenAuthMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ClientSecretBasic => "client_secret_basic",
            Self::ClientSecretPost => "client_secret_post",
        }
    }
}

/// The provider, when one is configured. `None` on `Config` means OIDC is off
/// and nothing in RFC-031 happens but `WAVEFLOW_SUBSONIC_ENABLED`.
#[derive(Clone)]
pub struct OidcSettings {
    /// `WAVEFLOW_OIDC_ISSUER`, exactly as typed: the comparison with the
    /// discovery document's `issuer` and the ID token's `iss` is exact.
    pub issuer: String,
    /// `WAVEFLOW_OIDC_CLIENT_ID`.
    pub client_id: String,
    /// `WAVEFLOW_OIDC_CLIENT_SECRET`. Never logged: `Debug` prints a
    /// placeholder.
    pub client_secret: String,
    /// `WAVEFLOW_OIDC_SCOPES`, `openid profile` by default, `openid` always
    /// among them.
    pub scopes: Vec<String>,
    /// `WAVEFLOW_OIDC_NAME`: the provider's name on the sign-in button.
    pub name: String,
    /// `WAVEFLOW_OIDC_USERNAME_CLAIM`, `preferred_username` by default: the
    /// claim a new account takes its username from.
    pub username_claim: String,
    /// `WAVEFLOW_OIDC_GROUPS_CLAIM`, `groups` by default.
    pub groups_claim: String,
    /// `WAVEFLOW_OIDC_ALLOWED_GROUPS`: when not empty, a person in none of
    /// them is refused at every sign-in through the provider.
    pub allowed_groups: Vec<String>,
    /// `WAVEFLOW_OIDC_ADMIN_GROUP`: when set, a linked account's role follows
    /// this group at each sign-in through the provider.
    pub admin_group: Option<String>,
    /// `WAVEFLOW_OIDC_AUTO_CREATE`, on by default: whether an identity linked
    /// to no account creates one.
    pub auto_create: bool,
    /// `WAVEFLOW_OIDC_TOKEN_AUTH_METHOD`, `client_secret_basic` by default:
    /// the method registered for this client at the provider.
    pub token_auth_method: TokenAuthMethod,
    /// `WAVEFLOW_OIDC_ONLY`, off by default: the provider-only mode (RFC-031
    /// decision 7). No password signs anyone in or is set, and every way in
    /// that opens a new credential needs a session the provider opened.
    pub only: bool,
    /// `WAVEFLOW_OIDC_AUTOSTART`, off by default: when `WAVEFLOW_OIDC_ONLY` is
    /// true, the sign-in page redirects to the provider immediately instead of
    /// showing its button. Has no effect when passwords are still on.
    pub autostart: bool,
    /// `WAVEFLOW_OIDC_END_SESSION`, off by default: signing out of a web
    /// session the provider opened signs out of the provider too (RFC-031
    /// decision 13). Keeps each such session's ID token, encrypted, to name it.
    pub end_session: bool,
    /// Where the provider sends the browser after signing it out:
    /// `<WAVEFLOW_PUBLIC_URL>/login`, which the operator registers beside the
    /// redirect address. Built, never configured, as that one is.
    pub post_logout_redirect_uri: String,
    /// The redirect address the operator registers at the provider:
    /// `<WAVEFLOW_PUBLIC_URL>/login/oidc`, a page of the web client. Built,
    /// never configured, so it cannot disagree with the public URL.
    pub redirect_uri: String,
}

impl std::fmt::Debug for OidcSettings {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OidcSettings")
            .field("issuer", &self.issuer)
            .field("client_id", &self.client_id)
            .field("client_secret", &"<redacted>")
            .field("scopes", &self.scopes)
            .field("name", &self.name)
            .field("username_claim", &self.username_claim)
            .field("groups_claim", &self.groups_claim)
            .field("allowed_groups", &self.allowed_groups)
            .field("admin_group", &self.admin_group)
            .field("auto_create", &self.auto_create)
            .field("token_auth_method", &self.token_auth_method)
            .field("only", &self.only)
            .field("autostart", &self.autostart)
            .field("end_session", &self.end_session)
            .field("post_logout_redirect_uri", &self.post_logout_redirect_uri)
            .field("redirect_uri", &self.redirect_uri)
            .finish()
    }
}

pub(super) fn parse_oidc_settings(
    public_url: Option<&str>,
) -> anyhow::Result<Option<OidcSettings>> {
    settings_from(&|name| read_trimmed_env(name), public_url)
}

/// The settings from a lookup, so the rules are tested without touching the
/// process environment. The boot refuses rather than half-enabling.
pub(super) fn settings_from(
    lookup: &dyn Fn(&str) -> Option<String>,
    public_url: Option<&str>,
) -> anyhow::Result<Option<OidcSettings>> {
    let issuer = lookup("WAVEFLOW_OIDC_ISSUER");
    let client_id = lookup("WAVEFLOW_OIDC_CLIENT_ID");
    let client_secret = lookup("WAVEFLOW_OIDC_CLIENT_SECRET");
    let only = super::env::parse_bool_value(
        "WAVEFLOW_OIDC_ONLY",
        lookup("WAVEFLOW_OIDC_ONLY").as_deref(),
        false,
    )?;
    let Some(issuer) = issuer else {
        if client_id.is_some() || client_secret.is_some() {
            anyhow::bail!(
                "WAVEFLOW_OIDC_CLIENT_ID or WAVEFLOW_OIDC_CLIENT_SECRET is set without WAVEFLOW_OIDC_ISSUER"
            );
        }
        // Read as "no password, and no provider either": nobody could sign
        // in. Refused rather than taken as off.
        if only {
            anyhow::bail!("WAVEFLOW_OIDC_ONLY needs WAVEFLOW_OIDC_ISSUER");
        }
        return Ok(None);
    };
    let (Some(client_id), Some(client_secret)) = (client_id, client_secret) else {
        anyhow::bail!(
            "WAVEFLOW_OIDC_ISSUER needs WAVEFLOW_OIDC_CLIENT_ID and WAVEFLOW_OIDC_CLIENT_SECRET"
        );
    };
    require_https("WAVEFLOW_OIDC_ISSUER", &issuer)?;
    // Discovery §2: an issuer has no query and no fragment. With one, the
    // discovery path would be appended to the query rather than the path.
    if issuer.contains(['?', '#']) {
        anyhow::bail!("WAVEFLOW_OIDC_ISSUER must have no query and no fragment");
    }
    let Some(public_url) = public_url else {
        anyhow::bail!(
            "WAVEFLOW_OIDC_ISSUER needs WAVEFLOW_PUBLIC_URL: a provider sends the browser back to a fixed address"
        );
    };
    // The provider brings the code and the `state` back there, and the page
    // sends them on with the sealed attempt: in clear text, whoever sees the
    // requests can present them first.
    require_https("WAVEFLOW_PUBLIC_URL", public_url)?;

    let mut scopes: Vec<String> = lookup("WAVEFLOW_OIDC_SCOPES")
        .unwrap_or_else(|| "openid profile".into())
        .split(|character: char| character == ',' || character.is_whitespace())
        .filter(|scope| !scope.is_empty())
        .map(str::to_owned)
        .collect();
    if !scopes.iter().any(|scope| scope == "openid") {
        scopes.insert(0, "openid".into());
    }
    scopes.dedup();

    let allowed_groups = match lookup("WAVEFLOW_OIDC_ALLOWED_GROUPS") {
        None => Vec::new(),
        Some(list) => {
            let groups: Vec<String> = list
                .split(',')
                .map(|group| group.trim().to_owned())
                .collect();
            if groups.iter().any(String::is_empty) {
                anyhow::bail!("WAVEFLOW_OIDC_ALLOWED_GROUPS names an empty group");
            }
            groups
        }
    };
    // `read_trimmed_env` already drops an empty value, so an admin group that
    // is only spaces reads as unset; one that is set is not empty.
    let admin_group = lookup("WAVEFLOW_OIDC_ADMIN_GROUP");

    let auto_create = super::env::parse_bool_value(
        "WAVEFLOW_OIDC_AUTO_CREATE",
        lookup("WAVEFLOW_OIDC_AUTO_CREATE").as_deref(),
        true,
    )?;
    let autostart = super::env::parse_bool_value(
        "WAVEFLOW_OIDC_AUTOSTART",
        lookup("WAVEFLOW_OIDC_AUTOSTART").as_deref(),
        false,
    )?;
    let end_session = super::env::parse_bool_value(
        "WAVEFLOW_OIDC_END_SESSION",
        lookup("WAVEFLOW_OIDC_END_SESSION").as_deref(),
        false,
    )?;
    let token_auth_method = match lookup("WAVEFLOW_OIDC_TOKEN_AUTH_METHOD").as_deref() {
        None | Some("client_secret_basic") => TokenAuthMethod::ClientSecretBasic,
        Some("client_secret_post") => TokenAuthMethod::ClientSecretPost,
        Some(other) => anyhow::bail!(
            "WAVEFLOW_OIDC_TOKEN_AUTH_METHOD must be client_secret_basic or client_secret_post, not {other:?}"
        ),
    };

    Ok(Some(OidcSettings {
        issuer,
        client_id,
        client_secret,
        scopes,
        name: lookup("WAVEFLOW_OIDC_NAME").unwrap_or_else(|| DEFAULT_OIDC_NAME.into()),
        username_claim: lookup("WAVEFLOW_OIDC_USERNAME_CLAIM")
            .unwrap_or_else(|| "preferred_username".into()),
        groups_claim: lookup("WAVEFLOW_OIDC_GROUPS_CLAIM").unwrap_or_else(|| "groups".into()),
        allowed_groups,
        admin_group,
        auto_create,
        token_auth_method,
        only,
        autostart,
        end_session,
        post_logout_redirect_uri: format!("{}/login", public_url.trim_end_matches('/')),
        redirect_uri: format!("{}/login/oidc", public_url.trim_end_matches('/')),
    }))
}

/// `https`, or `http` on a loopback host — `localhost`, `127.0.0.0/8` or
/// `::1`, written as such.
fn require_https(name: &str, value: &str) -> anyhow::Result<()> {
    let url = url::Url::parse(value).map_err(|_| anyhow::anyhow!("invalid {name} {value:?}"))?;
    match url.scheme() {
        "https" => Ok(()),
        "http" if is_loopback(&url) => Ok(()),
        _ => anyhow::bail!("{name} must be https, except on a loopback host"),
    }
}

/// Whether a URL names a loopback host as such: `localhost`, an address in
/// `127.0.0.0/8`, or `::1`. A name that merely resolves to one is not.
pub fn is_loopback(url: &url::Url) -> bool {
    match url.host() {
        Some(url::Host::Domain(domain)) => domain.eq_ignore_ascii_case("localhost"),
        Some(url::Host::Ipv4(address)) => address.is_loopback(),
        Some(url::Host::Ipv6(address)) => address.is_loopback(),
        None => false,
    }
}

#[cfg(test)]
mod tests;
