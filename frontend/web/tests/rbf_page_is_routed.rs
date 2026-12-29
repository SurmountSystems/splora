//! `/rbf` is a routed explorer page. `RbfPage` paints `rbf_page_initial`.

fn views_source() -> &'static str {
    include_str!("../src/views.rs")
}

/// Body inside the function braces, not the next function.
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
fn rbf_page_is_routed_and_calls_rbf_page_initial() {
    let opening = splora_frontend_shared::rbf_page_initial();
    assert!(opening.shows_no_replacements);
    assert_eq!(opening.replacement_tree_len, Some(0));
    assert_eq!(
        opening.requests.as_slice(),
        [
            "GET /api/v1/replacements",
            "GET /api/v1/fullrbf/replacements",
        ]
    );

    let src = views_source();
    let app = component_body(src, "App");
    assert!(
        code_has_call(app, "path!(\"rbf\")"),
        "App dropped path!(\"rbf\")"
    );
    assert!(
        code_has_call(app, "view=RbfPage"),
        "App does not route RbfPage: {app}"
    );

    let page = component_body(src, "RbfPage");
    assert!(
        code_has_call(page, "rbf_page_initial("),
        "RbfPage must call splora_frontend_shared::rbf_page_initial: {page}"
    );
}
