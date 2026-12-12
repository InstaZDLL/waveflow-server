use super::*;

/// The desktop's rule: a too-large answer and a refused query belong to the
/// album; a block, a failure of the service or a change of format do not.
#[test]
fn only_a_refusal_of_the_query_is_the_albums() {
    assert!(is_refusal(&LookupError::TooLarge { limit: 1 }));
    for status in [400, 413, 414, 422] {
        assert!(is_refusal(&LookupError::Status { status }), "{status}");
    }
    for status in [401, 403, 404, 429, 500, 502, 503, 504] {
        assert!(!is_refusal(&LookupError::Status { status }), "{status}");
    }
    assert!(!is_refusal(&LookupError::Refused { code: 1 }));
    let decode = serde_json::from_str::<u8>("not json").unwrap_err();
    assert!(!is_refusal(&LookupError::Decode(decode)));
    assert_eq!(
        MusicBrainzError::from(LookupError::Status { status: 422 }),
        MusicBrainzError::Refused
    );
    assert_eq!(
        MusicBrainzError::from(LookupError::Status { status: 503 }),
        MusicBrainzError::Unreached
    );
}

#[test]
fn the_agent_names_this_server_and_how_to_reach_it() {
    assert_eq!(
        USER_AGENT,
        format!(
            "WaveFlowServer/{} ( https://github.com/InstaZDLL/waveflow-server )",
            env!("CARGO_PKG_VERSION")
        )
    );
}

#[test]
fn the_server_is_paced_like_the_desktop() {
    assert!(MIN_INTERVAL >= Duration::from_secs(1), "{MIN_INTERVAL:?}");
}
