#!/bin/sh
# Holds every handler that takes a body to knowing its caller first.
#
# axum runs a handler's extractors in the order its signature names them, and
# the one that reads the body comes last. A handler that names `Json<T>` or
# `Bytes` and only then calls `authenticated` in its first line has had the
# body read, and parsed, for a caller nobody has looked at: the JSON parser is
# reachable without a session, and a route with a raised limit holds its
# megabytes for a stranger on the way to a 401.
#
# So a handler under `src/` (an `async fn` that takes `State<AppState>`) whose
# parameters name a body extractor must also name one of the extractors that
# resolve the caller from the request's head: `Caller<…>`, `WorkerCaller` or
# `MediaCaller`. Being extractors of the head they cannot come after the body,
# the compiler sees to that, so naming one is enough.
#
# `sh scripts/check-auth-before-body.sh`, from anywhere. POSIX sh and awk only.

set -eu

cd "$(dirname "$0")/.."

# Handlers that read a body from a caller they cannot know yet, as
# `path:function`, each with its reason. A new entry is a route whose body
# *is* the credential, or carries it; anything else takes an extractor.
#
# src/api/auth.rs:login, web_login: the body is the password.
# src/api/auth.rs:refresh: the body is the refresh token.
# src/api/setup/mod.rs:setup: the first account; the body is the setup token.
# src/api/oauth.rs:oauth_token: the body is the code and its verifier.
# src/api/oidc.rs:oidc_start, oidc_complete: sign-in through the provider;
#   whoever starts it has no session, and the one purpose that needs one
#   checks it once the body has said so.
# src/subsonic/mod.rs:handle: under `formPost` the credentials arrive in the
#   form body, which is read under its own ceiling by a parser of ours.
ALLOWLIST="
src/api/auth.rs:login
src/api/auth.rs:web_login
src/api/auth.rs:refresh
src/api/setup/mod.rs:setup
src/api/oauth.rs:oauth_token
src/api/oidc.rs:oidc_start
src/api/oidc.rs:oidc_complete
src/subsonic/mod.rs:handle
"

failed=0

for file in $(find src -name '*.rs' ! -name 'tests.rs' | sort); do
    # One line per offending handler: its name and the line it starts on.
    found=$(awk '
        /async fn [a-z_0-9]+ *[(<]/ && !collecting {
            collecting = 1; signature = ""; start = NR
            name = $0; sub(/.*async fn /, "", name); sub(/[^a-z_0-9].*/, "", name)
        }
        collecting {
            signature = signature " " $0
            if ($0 ~ /[{;] *$/) {
                collecting = 0
                params = signature
                sub(/\) *(->.*)?[{;] *$/, "", params)
                if (params ~ /State<AppState>/ && params !~ /: *Next/ \
                    && params ~ /: *((Option|Result)<)?(axum::(extract|body)::)?((Json|Form)<|(Bytes|Multipart|Request|Body|String)([ ,]|$))/ \
                    && params !~ /Caller/)
                    print name ":" start
            }
        }
    ' "$file")
    for hit in $found; do
        name=${hit%%:*}
        line=${hit##*:}
        case "$ALLOWLIST" in
            *"
$file:$name
"*) continue ;;
        esac
        # `::error` is a GitHub annotation; elsewhere it reads as a plain line.
        echo "::error file=$file,line=$line::$name reads a body before it knows its caller: name Caller<…>, WorkerCaller or MediaCaller ahead of the body, or list it in scripts/check-auth-before-body.sh with its reason."
        failed=1
    done
done

# An entry that names nothing is a handler renamed or removed, and a name
# left here would excuse the next function to take it.
for entry in $ALLOWLIST; do
    file=${entry%%:*}
    name=${entry##*:}
    if ! grep -q "async fn $name(" "$file" 2>/dev/null; then
        echo "::error file=scripts/check-auth-before-body.sh::$entry is allowed and no longer exists."
        failed=1
    fi
done

if [ "$failed" -ne 0 ]; then
    exit 1
fi
echo "Body order: every handler that takes a body names its caller first."
