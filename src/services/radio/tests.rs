use super::*;

#[test]
fn a_station_address_is_absolute_http_and_nothing_else() {
    assert!(validated_url("http://radio.example.org/stream").is_ok());
    assert!(validated_url("https://radio.example.org:8000/stream.mp3?x=1").is_ok());
    // Trimmed, and the trimming is what is stored.
    assert_eq!(
        validated_url("  https://radio.example.org/s  ").unwrap(),
        "https://radio.example.org/s"
    );
    // Stored as typed: no trailing slash the caller did not write.
    assert_eq!(
        validated_url("https://radio.example.org").unwrap(),
        "https://radio.example.org"
    );

    // Nothing the server could later be made to read off its own disk, and
    // nothing that names no host.
    //
    // **`mms://` is the one that proves the scheme line**, and it is here
    // for that reason: measured by inversion, `file:` and `data:` are
    // already refused for carrying no host, so widening the scheme list to
    // admit them changes no verdict. A scheme with an authority is the only
    // case where the two rules can be told apart.
    assert!(validated_url("mms://radio.example.org/stream").is_err());
    assert!(validated_url("file:///etc/passwd").is_err());
    assert!(validated_url("data:audio/mpeg;base64,AAAA").is_err());
    assert!(validated_url("/stream.mp3").is_err());
    assert!(validated_url("radio.example.org/stream").is_err());
    // An address with no host at all does not reach this function's
    // judgement: the parser refuses it first.
    assert!(validated_url("http://").is_err());
    assert!(validated_url("http://:8000/stream").is_err());
    // And one that looks hostless is not. The WHATWG parser collapses the
    // slashes after a special scheme, so this is a URL whose host is
    // `stream` — surprising enough to be written down rather than
    // discovered by whoever reads the column next.
    assert_eq!(validated_url("http:///stream").unwrap(), "http:///stream");
    assert!(validated_url("").is_err());
    assert!(validated_url(&format!("https://e.org/{}", "a".repeat(2_048))).is_err());
}

#[test]
fn a_blank_homepage_means_none_and_a_blank_address_never_does() {
    assert_eq!(validated_homepage(None).unwrap(), None);
    assert_eq!(validated_homepage(Some("")).unwrap(), None);
    assert_eq!(validated_homepage(Some("   ")).unwrap(), None);
    assert_eq!(
        validated_homepage(Some("https://radio.example.org/")).unwrap(),
        Some("https://radio.example.org/".to_owned())
    );
    // Still judged when it says something.
    assert!(validated_homepage(Some("javascript:alert(1)")).is_err());
    // And the address it sits beside gets no such reading: it is required.
    assert!(validated_url("").is_err());
}

#[test]
fn a_name_is_trimmed_and_cannot_be_blank() {
    assert_eq!(validated_name("  Radio Nova ").unwrap(), "Radio Nova");
    assert!(validated_name("   ").is_err());
    assert!(validated_name("").is_err());
    assert!(validated_name(&"n".repeat(MAX_RADIO_NAME_CHARS)).is_ok());
    assert!(validated_name(&"n".repeat(MAX_RADIO_NAME_CHARS + 1)).is_err());
}

fn listed(
    id: &str,
    name: &str,
    url: &str,
    url_resolved: &str,
) -> crate::remote::radio_browser::Station {
    crate::remote::radio_browser::Station {
        id: id.to_owned(),
        name: name.to_owned(),
        url: url.to_owned(),
        url_resolved: url_resolved.to_owned(),
        ..Default::default()
    }
}

const STATION_ID: &str = "96062a7b-0601-11e8-ae97-52543be04c81";

#[test]
fn a_directory_station_is_listed_only_if_it_could_be_saved() {
    use directory::directory_station;

    // The checked address wins over the submitted one.
    let station = directory_station(&crate::remote::radio_browser::Station {
        homepage: "https://www.radiofrance.fr/fip".to_owned(),
        favicon: "javascript:alert(1)".to_owned(),
        countrycode: "fr".to_owned(),
        tags: " jazz ,, rock,pop,electro,world,ambient,x".to_owned(),
        codec: "AAC".to_owned(),
        bitrate: 128,
        ..listed(
            STATION_ID,
            "  FIP\u{7}  ",
            "http://direct.fip.fr/live/fip-midfi.mp3",
            "https://icecast.radiofrance.fr/fip-hifi.aac",
        )
    })
    .unwrap();
    assert_eq!(station.id.to_string(), STATION_ID);
    assert_eq!(station.name, "FIP");
    assert_eq!(
        station.stream_url,
        "https://icecast.radiofrance.fr/fip-hifi.aac"
    );
    assert_eq!(
        station.homepage_url.as_deref(),
        Some("https://www.radiofrance.fr/fip")
    );
    // An image address the rules refuse is dropped, not the station.
    assert_eq!(station.image_url, None);
    assert_eq!(station.country_code.as_deref(), Some("FR"));
    assert_eq!(station.tags, ["jazz", "rock", "pop", "electro", "world"]);
    assert_eq!(station.codec.as_deref(), Some("AAC"));
    assert_eq!(station.bitrate, Some(128));
    assert!(!station.hls);

    // Without a checked address, the submitted one; HLS from the flag or the
    // address.
    let hls = directory_station(&listed(
        STATION_ID,
        "Live",
        "https://x.example/live/index.M3U8",
        "",
    ))
    .unwrap();
    assert_eq!(hls.stream_url, "https://x.example/live/index.M3U8");
    assert!(hls.hls);
    let flagged = directory_station(&crate::remote::radio_browser::Station {
        hls: 1,
        ..listed(STATION_ID, "Live", "https://x.example/live", "")
    })
    .unwrap();
    assert!(flagged.hls);

    // A name past the ceiling is shortened to it.
    let long = directory_station(&listed(
        STATION_ID,
        &"n".repeat(300),
        "https://x.example/s",
        "",
    ))
    .unwrap();
    assert_eq!(long.name.chars().count(), MAX_RADIO_NAME_CHARS);

    // Left out: no id, no name, no address a station could be saved with.
    for refused in [
        listed("not-a-uuid", "A", "https://x.example/s", ""),
        listed(STATION_ID, " \u{0} ", "https://x.example/s", ""),
        listed(STATION_ID, "A", "", ""),
        listed(STATION_ID, "A", "mms://x.example/s", ""),
        listed(STATION_ID, "A", "http://x.example/s", "file:///etc/passwd"),
        listed(
            STATION_ID,
            "A",
            &format!("https://x.example/{}", "s".repeat(2_100)),
            "",
        ),
    ] {
        assert!(directory_station(&refused).is_none(), "{refused:?}");
    }
}

#[test]
fn a_directory_request_is_read_or_refused_before_anything_is_asked() {
    use crate::remote::radio_browser::Order;
    use directory::directory_query;

    let query = directory_query(DirectoryRequest {
        order: Some("trending"),
        tag: Some("  jazz "),
        country: Some("fr"),
        search: Some(""),
        offset: Some(50),
    })
    .unwrap();
    assert_eq!(query.order, Order::Trending);
    assert_eq!(query.tag.as_deref(), Some("jazz"));
    assert_eq!(query.country.as_deref(), Some("FR"));
    assert_eq!(query.name, None);
    assert_eq!(query.offset, 50);
    assert_eq!(
        directory_query(DirectoryRequest::default()).unwrap().order,
        Order::Popular
    );

    for refused in [
        DirectoryRequest {
            order: Some("newest"),
            ..Default::default()
        },
        DirectoryRequest {
            country: Some("FRA"),
            ..Default::default()
        },
        DirectoryRequest {
            country: Some("F1"),
            ..Default::default()
        },
        DirectoryRequest {
            search: Some(&"a".repeat(101)),
            ..Default::default()
        },
        DirectoryRequest {
            tag: Some("jazz\nrock"),
            ..Default::default()
        },
        DirectoryRequest {
            offset: Some(1_001),
            ..Default::default()
        },
    ] {
        assert!(
            matches!(directory_query(refused), Err(ServiceError::Invalid)),
            "{refused:?}"
        );
    }
}
