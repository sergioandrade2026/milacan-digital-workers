use super::security::*;
#[test]
fn untrusted_text_is_escaped_in_rendered_html() {
    use dioxus::prelude::*;
    fn malicious() -> Element {
        rsx! { numamatsu_ui::Notice { message: "<img src=x onerror=alert(1)><script>alert(2)</script>" } }
    }
    let mut dom = VirtualDom::new(malicious);
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    assert!(!html.contains("<script>"));
    assert!(!html.contains("<img"));
    assert!(html.contains("alert(1)"), "Rendered HTML: {html}");
}
fn request(origin: Option<&str>, csrf: &str) -> dioxus::fullstack::FullstackContext {
    let mut req = http::Request::builder()
        .uri("/api/test")
        .header("cookie", format!("{}={csrf}", name("csrf")));
    if let Some(o) = origin {
        req = req.header("origin", o);
    }
    dioxus::fullstack::FullstackContext::new(req.body(()).unwrap().into_parts().0)
}
#[test]
fn csrf_requires_exact_origin_and_random_token() {
    let t = "a".repeat(64);
    let o = origin();
    assert!(validate(&request(Some(&o), &t), &t).is_ok());
    assert!(validate(&request(None, &t), &t).is_err());
    assert!(validate(&request(Some("https://attacker.invalid"), &t), &t).is_err());
    assert!(validate(&request(Some(&o), &t), &"b".repeat(64)).is_err());
    assert!(validate(&request(Some(&o), ""), "").is_err());
    assert!(validate(&request(Some(&o), &"z".repeat(64)), &"z".repeat(64)).is_err());
}
#[test]
fn cookies_are_private_host_only_and_injection_rejected() {
    let c = request(None, "");
    set(&c, "session", &"a".repeat(64), 28800).unwrap();
    let headers = c.take_response_headers().unwrap();
    let cookie = headers.get("set-cookie").unwrap().to_str().unwrap();
    assert!(cookie.contains("HttpOnly"));
    assert!(cookie.contains("SameSite=Strict"));
    assert!(!cookie.contains("Domain="));
    assert_eq!(headers.get("cache-control").unwrap(), "no-store");
    assert!(set(&c, "session", "bad; Domain=evil", 1).is_err());
}
#[tokio::test]
async fn private_api_without_session_or_csrf_is_denied() {
    let c = request(Some(&origin()), "");
    c.scope(async {
        assert!(crate::accounts::api::profile().await.is_err());
        assert!(crate::administration::api::users(String::new(), 0)
            .await
            .is_err());
        assert!(
            crate::modules::api::toggle("portfolio".into(), true, String::new())
                .await
                .is_err()
        );
        assert!(crate::identity::api::login(
            "a@example.com".into(),
            "some password".into(),
            String::new()
        )
        .await
        .is_err());
    })
    .await;
}
