//! How a session began, and what a request arrived on (RFC-031 decision 7).

/// How a session began, recorded on its row and on the authorization code it
/// was redeemed from.
///
/// The origin travels and is never upgraded on the way: a grant records the
/// origin of whatever consented to it, the session it is redeemed for inherits
/// it, and a refresh keeps it, since a refresh rotates the same row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionOrigin {
    /// A person signed in with a password, on the web or in a native app.
    Password,
    /// A person signed in through the OpenID Connect provider.
    Oidc,
    /// No person signed in: an API token authorized the session through the
    /// native consent, or a session that was itself delegated did.
    Delegated,
    /// Made before origins were recorded. The server has long let an API
    /// token authorize a native session, and nothing kept which sessions began
    /// that way, so such a row may be either. It keeps its rights; it is never
    /// taken as proof that a person signed in.
    Legacy,
}

impl SessionOrigin {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Password => "password",
            Self::Oidc => "oidc",
            Self::Delegated => "delegated",
            Self::Legacy => "legacy",
        }
    }

    /// Whether a person signed in to make this session: `password` and
    /// `oidc`, and nothing else.
    pub fn is_interactive(self) -> bool {
        matches!(self, Self::Password | Self::Oidc)
    }

    pub(super) fn parse(value: &str) -> Result<Self, sqlx::Error> {
        match value {
            "password" => Ok(Self::Password),
            "oidc" => Ok(Self::Oidc),
            "delegated" => Ok(Self::Delegated),
            "legacy" => Ok(Self::Legacy),
            other => Err(sqlx::Error::Decode(
                format!("unknown session origin {other:?}").into(),
            )),
        }
    }
}

/// The kind of credential a request arrived on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialKind {
    /// A session, web or native, with how it began.
    Session(SessionOrigin),
    /// A long-lived API token handed to a script.
    ApiToken,
}

impl CredentialKind {
    /// Whether a person signed in to make this credential. An API token is
    /// never one: it is handed to a script, and proves no person.
    pub fn is_interactive(self) -> bool {
        matches!(self, Self::Session(origin) if origin.is_interactive())
    }

    /// The origin of a grant this credential consents to. A session hands on
    /// its own, so a delegated or `legacy` session's consent is delegated or
    /// `legacy` in turn; an API token's consent is delegated.
    pub fn consent_origin(self) -> SessionOrigin {
        match self {
            Self::Session(origin) => origin,
            Self::ApiToken => SessionOrigin::Delegated,
        }
    }
}
