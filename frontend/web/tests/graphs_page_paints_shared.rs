//! Graphs page and graphs screen paint shared graphs shells, not a stub section.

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
fn graphs_page_paints_shared() {
    let screen = splora_frontend_shared::after_graphs_button_loads_the_graphs_screen();
    let loaded = splora_frontend_shared::loads_the_graphs_page();
    assert!(screen.graphs_screen_active);
    assert_eq!(screen.button_id, loaded.button_id);
    assert_eq!(screen.route, loaded.route.as_str());
    assert_eq!(loaded.skeleton_loader_count, 0);

    let markup = splora_web::graphs_page_markup();
    assert!(
        markup.contains(screen.button_id),
        "graphs page must paint shared button_id: {markup}"
    );
    assert!(
        markup.contains(screen.route),
        "graphs page must paint shared route: {markup}"
    );
    assert!(
        markup.contains(&loaded.route),
        "graphs page must paint loaded graphs route: {markup}"
    );
    assert!(
        markup.contains(splora_web::graphs_page_text()),
        "graphs page must paint graphs_page_text: {markup}"
    );
    assert!(
        !markup.contains("<section>graphs screen</section>"),
        "graphs page must not keep the stub section: {markup}"
    );
    assert_ne!(markup.trim(), "not-served");

    let screen_markup = splora_web::graphs_screen_markup();
    assert!(
        screen_markup.contains(screen.button_id),
        "graphs screen must paint shared button_id: {screen_markup}"
    );
    assert!(
        screen_markup.contains(splora_web::graphs_page_text()),
        "graphs screen must paint graphs_page_text: {screen_markup}"
    );
    assert!(
        !screen_markup.contains("<section>graphs screen</section>"),
        "graphs screen must not keep the stub section: {screen_markup}"
    );

    let graphs = component_body(views_source(), "GraphsPage");
    assert!(
        code_has_call(graphs, "graphs_page_markup("),
        "GraphsPage must paint graphs_page_markup: {graphs}"
    );
}
