//! Hashrate page paints the shared hashrate-graph host, not only not-served.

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
fn hashrate_page_paints_shared() {
    let host = splora_frontend_shared::shows_the_hashrate_graph();
    assert_eq!(host, splora_web::paint_shows_the_hashrate_graph());
    assert_eq!(host, "hashrate-graph");

    let markup = splora_web::hashrate_page_markup();
    assert!(
        markup.contains(host),
        "hashrate page must paint shared hashrate-graph: {markup}"
    );
    assert_ne!(markup.trim(), "not-served");

    let hashrate = component_body(views_source(), "HashratePage");
    assert!(
        code_has_call(hashrate, "hashrate_page_markup("),
        "HashratePage must paint hashrate_page_markup: {hashrate}"
    );
}
