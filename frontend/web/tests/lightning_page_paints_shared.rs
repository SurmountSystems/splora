//! Lightning page paints the shared lightning availability shell.
//! ChannelBox is not in shared. This is not a transaction-input badge.

fn views_source() -> &'static str {
    include_str!("../src/views.rs")
}

fn component_body<'a>(src: &'a str, name: &str) -> &'a str {
    let marker = format!("fn {name}(");
    let start = src
        .find(&marker)
        .unwrap_or_else(|| panic!("{name} is missing from views.rs"));
    let after_name = &src[start..];
    let brace_rel = after_name
        .find('{')
        .unwrap_or_else(|| panic!("{name} has no body"));
    let body_start = start + brace_rel + 1;
    let mut depth = 1i32;
    for (offset, ch) in src[body_start..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &src[body_start..body_start + offset];
                }
            }
            _ => {}
        }
    }
    panic!("{name} body is not closed");
}

fn code_has_call(body: &str, call: &str) -> bool {
    body.lines().any(|line| {
        let code = line.split("//").next().unwrap_or(line);
        code.contains(call)
    })
}

#[test]
fn lightning_page_paints_shared() {
    let availability = splora_frontend_shared::route_availability("/lightning");
    assert_eq!(availability, splora_web::lightning_page_text());

    let markup = splora_web::lightning_page_markup();
    assert!(
        markup.contains(availability),
        "lightning page must paint shared route_availability: {markup}"
    );
    assert!(
        markup.to_ascii_lowercase().contains("lightning"),
        "lightning page must name the lightning screen: {markup}"
    );

    let lightning = component_body(views_source(), "LightningPage");
    assert!(
        code_has_call(lightning, "lightning_page_markup("),
        "LightningPage must paint lightning_page_markup: {lightning}"
    );
    assert!(
        !code_has_call(lightning, "transaction_row_markup("),
        "LightningPage must not paint a transaction-input badge: {lightning}"
    );
}
